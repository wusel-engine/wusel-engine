// SPDX-License-Identifier: GPL-3.0-or-later

//! Where a running script asks: it finds the row for what was called, and turns values of Lua into
//! players, places and words, with an answer one can use if they are none.

use super::api::{self, Gives, Of, Run, handle};
use super::events::{Event, EventKind, Filter};
use super::head;
use super::objects::{HouseInfo, Unit, UnitInfo, Why, class};
use super::state::{Area, At, GoalState, Handle, Line, Note, Own, Purpose, Setting, Shared, Wait};
use super::texts::{Gap, Say};
use super::words::{self, What, Word};
use crate::Match;
use std::borrow::Cow;
use std::collections::BTreeMap;
use wusel_lua::{Args, Error, Host, Lua, Object, Ref, Result, Table, Value};

pub(super) type Answer = Result<Vec<Value>>;

/// What the scripts of a tick have in common and nobody saves.
#[derive(Default)]
pub(super) struct Common {
    pub notes: Vec<Note>,
    /// Land of the whole map by player: it takes long to count.
    pub land: Option<Vec<i64>>,
    /// Why a script does not want to run here.
    pub refused: Option<String>,
}

pub(super) struct Desk<'a> {
    pub m: &'a mut Match,
    pub shared: &'a mut Shared,
    pub own: &'a mut Own,
    pub common: &'a mut Common,
    /// The functions of [`api::natives`] as Lua has them.
    pub natives: &'a [Value],
    /// Milliseconds of the match.
    pub now: u64,
    /// What the line that runs waits for from now on.
    pub asked: Option<Wait>,
}

/// Written in Lua, because it calls back and waits. `wait` is captured: a script may have a
/// variable of that name.
pub(super) const PRELUDE: (&str, &str) = (
    "wusel",
    "local wait = wait
function wait_until(ready, seconds)
  local n = 0
  while true do
    local answer = ready()
    if answer then return answer end
    if seconds and n >= seconds then return nil end
    wait(1)
    n = n + 1
  end
end",
);

/// Longer than any match, in milliseconds.
const LONGEST: f64 = 1e12;
/// Messages in a second for one player.
const MESSAGES: u32 = 10;
/// Bytes of a text in one language.
const MOST_TEXT: usize = 4_000;

pub(super) fn object(h: Handle) -> Value {
    Value::Object(Object { class: h.0, id: h.1 })
}

pub(super) fn player(p: u8) -> Value {
    object((class::PLAYER, p.into()))
}

pub(super) fn place(p: At) -> Value {
    object((class::PLACE, u64::from(p[0]) << 16 | u64::from(p[1])))
}

pub(super) fn place_at(id: u64) -> At {
    [(id >> 16) as u16, id as u16]
}

pub(super) fn area(a: Area) -> Value {
    object((class::AREA, u64::from(a.at[0]) << 32 | u64::from(a.at[1]) << 16 | u64::from(a.radius)))
}

pub(super) fn area_at(id: u64) -> Area {
    Area { at: [(id >> 32) as u16, (id >> 16) as u16], radius: id as u16 }
}

/// Whole numbers look like that.
pub(super) fn number(n: f64) -> Value {
    if n.fract() == 0.0 && n.abs() < 9e15 { Value::Int(n as i64) } else { Value::Num(n) }
}

/// Seconds as milliseconds.
pub(super) fn time(v: &Value) -> Result<u64> {
    let n = v.number().ok_or_else(|| Error::new(format!("a number of seconds is wanted, not a {}", v.kind())))?;
    if n >= 0.0 { Ok((n * 1000.0).min(LONGEST).round() as u64) } else { Err(Error::new("a time cannot be less than nothing")) }
}

impl Desk<'_> {
    pub fn everybody(&self) -> Vec<u8> {
        (1..=self.m.players()).filter(|&p| self.m.plays(p)).collect()
    }

    pub fn is_in(&self, p: u8) -> bool {
        self.m.plays(p) && !self.m.defeated(p) && !self.shared.lost.contains(&p)
    }

    pub fn team(&self, n: u64) -> Vec<u8> {
        self.shared.teams.get(n as usize).cloned().unwrap_or_default()
    }

    pub fn list(&self, lua: &mut Lua, all: Vec<Value>) -> Value {
        let list = lua.add_table(all);
        if let Value::Table(t) = list {
            lua.table_mut(t).meta = Some(self.own.metas.list);
        }
        list
    }

    pub fn players_list(&self, lua: &mut Lua, all: Vec<u8>, fits: impl Fn(&Self, u8) -> bool) -> Value {
        let all = all.into_iter().filter(|&p| fits(self, p)).map(player).collect();
        self.list(lua, all)
    }

    /// Notes once what a game lacks, and tells the script.
    pub fn answer(&mut self, p: u8, what: &str, done: Result<Value, Why>) -> Answer {
        done.map(|v| vec![v]).or_else(|why| {
            self.own.remark(self.now, format!("{what} did nothing for player {p}: {why}"));
            Ok(vec![Value::Nil, why.as_ref().into()])
        })
    }

    /// The script is not for this match.
    pub fn refuse(&mut self, why: String) {
        self.common.refused.get_or_insert(why);
    }

    /// Whether one more is too much.
    pub fn room(&self, there: usize, most: usize, what: &str) -> Result<()> {
        if there < most { Ok(()) } else { Err(Error::new(format!("a script cannot have more than {most} {what}"))) }
    }

    pub fn wait(&mut self, lua: &mut Lua, wait: Wait) -> Answer {
        self.asked = Some(wait);
        lua.wait(Vec::new());
        Ok(Vec::new())
    }

    // ------------------------------------------------------------ lines

    /// Lets a function run beside the others.
    pub fn start(&mut self, lua: &mut Lua, function: Value, is_for: Purpose, wait: Wait) -> Result<u32> {
        start(lua, self.own, function, is_for, wait).ok_or_else(|| Error::new("a script cannot have more than 1000 waiting lines"))
    }

    pub fn stop(&mut self, lua: &mut Lua, n: u32) {
        if let Some(h) = self.own.handlers.remove(&n) {
            lua.let_go(h.function);
        }
        if let Some(t) = self.own.timers.remove(&n) {
            lua.let_go(t.function);
        }
        end(lua, self.own, n);
    }

    // ------------------------------------------------------------ what was meant

    pub fn time(&self, a: &Args, i: usize) -> Result<u64> {
        time(a.get(i))
    }

    pub fn amount(&self, a: &Args, i: usize, most: u32) -> Result<u32> {
        let n = a.integer(i)?;
        if n < 0 {
            return Err(Error::new(format!("{n} is less than nothing")));
        }
        Ok(n.min(most.into()) as u32)
    }

    pub fn amount_or(&self, a: &Args, i: usize, other: u32, most: u32) -> Result<u32> {
        if a.get(i).is_nil() { Ok(other) } else { self.amount(a, i, most) }
    }

    pub fn function(&self, lua: &Lua, a: &Args, i: usize) -> Result<Value> {
        let v = a.get(i);
        let calls = matches!(v, Value::Function(_) | Value::Native(_)) || matches!(v, Value::Table(t) if lua.table(*t).meta.is_some_and(|m| !lua.table(m).field("__call").is_nil()));
        if calls { Ok(v.clone()) } else { Err(Error::new(format!("a function is wanted, not a {}", v.kind()))) }
    }

    pub fn keep_function(&self, lua: &mut Lua, v: &Value, name: &str) -> Result<Ref> {
        match v {
            Value::Function(_) | Value::Native(_) => Ok(lua.keep(v.clone())),
            v => Err(Error::new(format!("`{name}` is a function, not a {}", v.kind()))),
        }
    }

    /// All in lists and in lists of them, teams as their players.
    pub fn spread(&self, lua: &Lua, v: &Value, all: &mut Vec<Value>) -> Result<()> {
        match v {
            Value::Table(t) => {
                for v in lua.table(*t).list() {
                    if all.len() > 100_000 {
                        return Err(Error::new("this list has no end"));
                    }
                    // (a list may be in itself)
                    match v {
                        Value::Table(inner) => all.extend(lua.table(*inner).list().iter().filter(|v| !matches!(v, Value::Table(_))).cloned()),
                        v => all.push(v.clone()),
                    }
                }
            }
            Value::Nil => return Err(Error::new("nil is no list")),
            v => all.push(v.clone()),
        }
        let is_team = |v: &Value| handle(v).is_some_and(|h| h.0 == class::TEAM);
        if all.iter().any(is_team) {
            let one = |v: Value| match handle(&v) {
                Some((class::TEAM, t)) => self.team(t).into_iter().map(player).collect(),
                _ => vec![v],
            };
            *all = std::mem::take(all).into_iter().flat_map(one).collect();
        }
        Ok(())
    }

    /// A player, a team or a list of them.
    pub fn players_of(&self, lua: &Lua, v: &Value) -> Result<Vec<u8>> {
        let mut all = Vec::new();
        self.spread(lua, v, &mut all)?;
        let mut players = Vec::new();
        for v in &all {
            match handle(v) {
                Some((class::PLAYER, p)) if !players.contains(&(p as u8)) => players.push(p as u8),
                Some((class::PLAYER, _)) => {}
                _ => return Err(Error::new(format!("a player, a team or a list of them is wanted, not {}", shown(v)))),
            }
        }
        Ok(players)
    }

    pub fn one_player(&self, lua: &Lua, v: &Value) -> Result<u8> {
        match self.players_of(lua, v)?[..] {
            [p] => Ok(p),
            _ => Err(Error::new("one player is wanted")),
        }
    }

    /// Everybody if nobody is named.
    pub fn whose(&self, lua: &Lua, v: &Value) -> Result<Vec<u8>> {
        if v.is_nil() { Ok(self.everybody()) } else { self.players_of(lua, v) }
    }

    pub fn texts(&self, lua: &Lua, v: &Value) -> Result<Vec<String>> {
        match v {
            Value::Table(t) => lua.table(*t).list().iter().map(api::a_text).collect(),
            v => Ok(vec![api::a_text(v)?]),
        }
    }

    /// One word for things, or a list of them.
    pub fn words(&self, lua: &Lua, v: &Value) -> Result<Vec<&'static Word>> {
        if !matches!(v, Value::Text(_) | Value::Table(_)) {
            return Err(Error::new(format!("a word like \"board\" is wanted, not {}", shown(v))));
        }
        let all = self.texts(lua, v)?;
        all.iter().map(|w| words::find(w).ok_or_else(|| Error::new(words::unknown(w)))).collect()
    }

    pub fn what(&self, lua: &Lua, v: &Value) -> Result<Cow<'static, What>> {
        Ok(match self.words(lua, v)?[..] {
            [one] => Cow::Borrowed(&one.what),
            ref all => Cow::Owned(words::together(all)),
        })
    }

    pub fn what_or(&self, lua: &Lua, v: &Value, other: &str) -> Result<Cow<'static, What>> {
        match words::find(other) {
            Some(w) if v.is_nil() => Ok(Cow::Borrowed(&w.what)),
            _ => self.what(lua, v),
        }
    }

    /// No group: one of it shall be made.
    pub fn single(&self, lua: &Lua, v: &Value) -> Result<&'static What> {
        match self.words(lua, v)?[..] {
            [w] if !w.is_group => Ok(&w.what),
            [w] => Err(Error::new(format!("\"{}\" is several things; say which one", w.name))),
            _ => Err(Error::new("one thing is wanted, not a list")),
        }
    }

    /// Of soldiers.
    pub fn level(&self, lua: &Lua, v: &Value) -> Result<u8> {
        let more = fields(lua, v, &["level"])?;
        let Some((_, level)) = more.first() else { return Ok(1) };
        let level = level.integer().ok_or_else(|| Error::new("`level` is a whole number"))?;
        Ok(level.clamp(1, 5) as u8)
    }

    /// `None`: it is gone, or nothing was said.
    pub fn at(&mut self, _: &Lua, v: &Value) -> Result<Option<At>> {
        if v.is_nil() {
            return Ok(None);
        }
        let Some(h) = handle(v) else { return Err(Error::new(format!("a place is wanted, not {}", shown(v)))) };
        Ok(match Of::class(h.0) {
            Some(Of::Place) => Some(place_at(h.1)),
            Some(Of::Area) => Some(area_at(h.1).at),
            Some(Of::Building) => self.shared.house_of(self.m, h).and_then(|b| self.m.door(b)),
            Some(Of::Unit) => self.unit(h).map(|u| u.at),
            Some(Of::Player) => self.m.home(h.1 as u8),
            _ => return Err(Error::new(format!("a place is wanted, not {}", shown(v)))),
        })
    }

    /// By name, or a circle.
    pub fn area_of(&mut self, lua: &Lua, v: &Value, radius: &Value) -> Result<Area> {
        if let Value::Text(name) = v {
            let name = name.to_string();
            let known = self.shared.areas.get(&name).copied();
            return known.ok_or_else(|| {
                let like = words::did_you_mean(&name, self.shared.areas.keys().map(String::as_str));
                Error::new(format!("this map has no area \"{name}\"{like}"))
            });
        }
        if radius.is_nil() && handle(v).is_some_and(|h| h.0 == class::AREA) {
            return self.around(lua, v, 0);
        }
        let radius = radius.integer().filter(|r| *r >= 0).ok_or_else(|| Error::new("a circle needs a middle and a radius"))?;
        let at = self.at(lua, v)?.ok_or_else(|| Error::new("the middle of the circle is not there any more"))?;
        Ok(Area { at, radius: radius.min(5_000) as u16 })
    }

    /// An area, or this much around a place.
    pub fn around(&mut self, lua: &Lua, v: &Value, radius: u16) -> Result<Area> {
        match handle(v) {
            Some((class::AREA, id)) => Ok(area_at(id)),
            _ if matches!(v, Value::Text(_)) => self.area_of(lua, v, &Value::Nil),
            _ => {
                let at = self.at(lua, v)?.ok_or_else(|| Error::new("this place is not there any more"))?;
                Ok(Area { at, radius })
            }
        }
    }

    pub fn area_or_all(&mut self, lua: &Lua, v: &Value) -> Result<Option<Area>> {
        if v.is_nil() { Ok(None) } else { self.around(lua, v, 0).map(Some) }
    }

    // ------------------------------------------------------------ asking the games

    pub fn house(&self, h: Handle) -> Option<HouseInfo> {
        self.shared.house_of(self.m, h).and_then(|b| self.m.house(b))
    }

    pub fn unit(&self, h: Handle) -> Option<UnitInfo> {
        Unit::of(h).and_then(|u| self.m.unit(u))
    }

    pub fn count(&mut self, lua: &mut Lua, p: u8, what: &What, area: Option<Area>) -> i64 {
        if !self.m.plays(p) {
            return 0;
        }
        if what.land && area.is_none() {
            if self.common.land.is_none() {
                let [w, h] = self.m.extent().map(u64::from);
                lua.charge(w * h / 16);
            }
            let m = &*self.m;
            let land = self.common.land.get_or_insert_with(|| m.land(None).1);
            return land.get(usize::from(p) - 1).copied().unwrap_or(0);
        }
        if let Some(a) = area.filter(|_| what.land) {
            lua.charge(u64::from(a.radius).pow(2) * 3);
        }
        lua.charge(self.m.steps_through(p));
        self.charge_nature(lua, what, area);
        self.m.count(p, what, area)
    }

    fn charge_nature(&self, lua: &mut Lua, what: &What, area: Option<Area>) {
        if what.has_nature() {
            let [w, h] = self.m.extent().map(u64::from);
            lua.charge(area.map_or(w * h / 8, |a| u64::from(a.radius).pow(2) * 3));
        }
    }

    /// How many there are in an area, of everybody.
    pub fn count_all(&mut self, lua: &mut Lua, what: &What, area: Area) -> i64 {
        // (trees stand on land of nobody, too)
        self.charge_nature(lua, what, Some(area));
        let nature = if what.has_nature() { self.m.nature(what, Some(area), None) } else { 0 };
        let rest = What { trees: false, rocks: false, ..what.clone() };
        nature + self.everybody().into_iter().map(|p| self.count(lua, p, &rest, Some(area))).sum::<i64>()
    }

    pub fn houses(&mut self, lua: &mut Lua, p: u8, what: &What, area: Option<Area>) -> Vec<Value> {
        lua.charge(self.m.steps_through(p));
        let all = self.m.houses(p, what, area, true);
        all.into_iter().map(|h| object(self.shared.house(self.m, h))).collect()
    }

    pub fn units(&mut self, lua: &mut Lua, p: u8, what: &What, area: Option<Area>) -> Vec<Value> {
        lua.charge(self.m.steps_through(p));
        self.m.units(p, what, area).into_iter().map(|u| object(u.handle())).collect()
    }

    /// An ability, or a thing the player's people have.
    pub fn has(&self, p: u8, a: &Args) -> Result<bool> {
        let word = a.text(0)?.to_string();
        let plain = words::plain(&word);
        if words::ABILITIES.contains(&plain.as_str()) {
            return Ok(self.m.has_ability(p, &plain));
        }
        let word = words::find(&word).ok_or_else(|| Error::new(words::unknown(&word)))?;
        Ok(self.m.can_have(p, &word.what))
    }

    /// How many of so many new people there may be.
    pub fn room_for_people(&mut self, wanted: u32) -> usize {
        const AT_ONCE: usize = 500;
        const ALIVE: usize = 5_000;
        let wanted = (wanted as usize).min(AT_ONCE);
        if self.shared.made.len() + wanted > ALIVE {
            let m = &*self.m;
            self.shared.made.retain(|h| Unit::of(*h).and_then(|u| m.unit(u)).is_some());
        }
        wanted.min(ALIVE.saturating_sub(self.shared.made.len()))
    }

    // ------------------------------------------------------------ telling the players

    fn may_tell(&mut self, p: u8) -> bool {
        if !self.shared.people.contains(&p) {
            return false;
        }
        let said = self.own.said.entry(p).or_default();
        *said += 1;
        let fine = *said <= MESSAGES;
        if !fine {
            self.own.remark(self.now, format!("more than {MESSAGES} messages in a second for player {p}: the others were left out"));
        }
        fine
    }

    pub fn say(&mut self, player: u8, text: Say, at: Option<At>) {
        if self.may_tell(player) {
            self.common.notes.push(Note::Say { player, text, at });
        }
    }

    pub fn look(&mut self, player: u8, at: At) {
        if self.may_tell(player) {
            self.common.notes.push(Note::Look { player, at });
        }
    }

    pub fn point(&mut self, player: u8, at: At) {
        if self.may_tell(player) {
            self.common.notes.push(Note::Point { player, at });
        }
    }

    /// A text with everything that belongs into its gaps.
    pub fn say_of(&self, lua: &Lua, v: &Value) -> Result<Say> {
        let wrong = || Err(Error::new(format!("a text is wanted, not {}", shown(v))));
        let t = match v {
            Value::Table(t) => *t,
            Value::Text(t) => return Ok(Say::plain(&fits(t.to_string())?)),
            Value::Int(_) | Value::Num(_) => return Ok(Say::plain(&wusel_lua::written(v))),
            _ => return wrong(),
        };
        if lua.table(t).meta == Some(self.own.metas.filled) {
            let (Value::Table(of), Value::Table(gaps)) = (lua.table(t).field("of"), lua.table(t).field("gaps")) else { return wrong() };
            let mut say = Say { text: forms(lua, of)?, gaps: Vec::new() };
            for (key, v) in lua.table(gaps).iter() {
                let key = key.text().map(|t| t.to_string()).unwrap_or_else(|| wusel_lua::written(&key));
                say.gaps.push((key, self.gap(lua, v)?));
            }
            return Ok(say);
        }
        if lua.table(t).meta == Some(self.own.metas.list) {
            return wrong();
        }
        Ok(Say { text: forms(lua, t)?, gaps: Vec::new() })
    }

    fn gap(&self, lua: &Lua, v: &Value) -> Result<Gap> {
        Ok(match v {
            Value::Int(n) => Gap::Number(*n),
            Value::Num(n) => match number(*n) {
                Value::Int(n) => Gap::Number(n),
                _ => Gap::Part(*n),
            },
            // (names of things are translated)
            Value::Text(t) => match words::find(&t.to_string()) {
                Some(w) => Gap::Thing(w.name.clone()),
                None => Gap::Text(vec![(String::new(), fits(t.to_string())?)]),
            },
            Value::Table(t) if lua.table(*t).meta == Some(self.own.metas.text) => {
                let forms = forms(lua, *t)?;
                Gap::Text(forms.into_iter().filter_map(|(l, forms)| Some((l, forms.into_iter().next_back()?.1))).collect())
            }
            Value::Object(o) if o.class == class::PLAYER => Gap::Player(o.id as u8),
            Value::Object(o) if matches!(Of::class(o.class), Some(Of::Building | Of::Unit)) => {
                let h = (o.class, o.id);
                let thing = self.house(h).map(|i| i.thing).or_else(|| self.unit(h).map(|i| i.thing));
                Gap::Thing(thing.map_or("", words::name_of).into())
            }
            Value::Object(_) | Value::Table(_) => match self.players_of(lua, v)?[..] {
                [p] => Gap::Player(p),
                ref all => Gap::Team(all.to_vec()),
            },
            Value::Nil => Gap::Text(Vec::new()),
            v => return Err(Error::new(format!("a {} cannot stand in a text", v.kind()))),
        })
    }

    // ------------------------------------------------------------ events

    pub fn event_kind(&self, a: &Args) -> Result<EventKind> {
        let name = a.text(0)?.to_string();
        EventKind::named(&name).ok_or_else(|| {
            let like = words::did_you_mean(&words::plain(&name), EventKind::ALL.iter().map(|k| k.name()));
            Error::new(format!("there is no event \"{name}\"{like}"))
        })
    }

    /// The middle part of `on`, and how long to wait if that can be said.
    pub fn filter(&mut self, lua: &Lua, kind: EventKind, v: &Value, may_end: bool) -> Result<(Filter, Option<u64>)> {
        let mut known: Vec<&str> = kind.fields().iter().copied().filter(|f| *f != "teams").collect();
        known.push("area");
        if may_end {
            known.push("seconds");
        }
        let (mut filter, mut until) = (Filter::default(), None);
        for (key, v) in fields(lua, v, &known)? {
            match key.as_str() {
                "player" => filter.player = Some(self.players_of(lua, &v)?),
                "team" => filter.team = Some(self.one_team(&v)?),
                "from" if kind == EventKind::AreaTaken => filter.from_team = Some(self.one_team(&v)?),
                "by" | "from" => filter.other = Some(self.players_of(lua, &v)?),
                "what" => filter.what = Some(self.words(lua, &v)?.into_iter().map(|w| w.name.clone()).collect()),
                "area" | "place" => filter.area = Some(self.around(lua, &v, 0)?),
                "seconds" => until = Some(time(&v)?),
                _ => filter.thing = Some(handle(&v).ok_or_else(|| Error::new(format!("`{key}` is not {}", shown(&v))))?),
            }
        }
        if kind.is_about_areas() && filter.area.is_none() {
            return Err(Error::new(format!("\"{}\" wants to know which one: {{ area = … }}", kind.name())));
        }
        Ok((filter, until))
    }

    fn one_team(&self, v: &Value) -> Result<u32> {
        match handle(v) {
            Some((class::TEAM, t)) => Ok(t as u32),
            Some((class::PLAYER, p)) => self.shared.teams.iter().position(|t| t.contains(&(p as u8))).map(|t| t as u32).ok_or_else(|| Error::new("this player has no team")),
            _ => Err(Error::new(format!("a team is wanted, not {}", shown(v)))),
        }
    }

    // ------------------------------------------------------------ heads

    pub fn name_areas(&mut self, lua: &Lua, v: &Value) -> Result<()> {
        const HOW: &str = "areas are written like this: { hill = { x, y, radius } }";
        let Value::Table(t) = v else { return Err(Error::new(HOW)) };
        for (name, v) in lua.table(*t).iter() {
            let area = match v {
                Value::Table(a) => match lua.table(*a).list().iter().map(Value::integer).collect::<Option<Vec<_>>>().as_deref() {
                    Some(&[x, y, r]) => Some(Area { at: [x.clamp(0, 5_000) as u16, y.clamp(0, 5_000) as u16], radius: r.clamp(0, 5_000) as u16 }),
                    _ => None,
                },
                v => handle(v).filter(|h| h.0 == class::AREA).map(|h| area_at(h.1)),
            };
            let (Value::Text(name), Some(area)) = (&name, area) else { return Err(Error::new(HOW)) };
            self.shared.areas.insert(name.to_string(), area);
        }
        Ok(())
    }

    pub fn name_things(&mut self, lua: &Lua, v: &Value) -> Result<()> {
        const HOW: &str = "names are written like this: { [\"old castle\"] = { x, y } }";
        let Value::Table(t) = v else { return Err(Error::new(HOW)) };
        for (name, v) in lua.table(*t).iter() {
            let at = match v {
                Value::Table(a) => match lua.table(*a).list().iter().map(Value::integer).collect::<Option<Vec<_>>>().as_deref() {
                    Some(&[x, y]) => Some([x.clamp(0, 5_000) as u16, y.clamp(0, 5_000) as u16]),
                    _ => None,
                },
                _ => None,
            };
            let (Value::Text(name), Some(at)) = (&name, at) else { return Err(Error::new(HOW)) };
            match self.m.thing_at(at) {
                Some(Ok(house)) => {
                    let h = self.shared.house(self.m, house);
                    self.shared.names.insert(name.to_string(), h);
                }
                Some(Err(unit)) => _ = self.shared.names.insert(name.to_string(), unit.handle()),
                None => return Err(Error::new(format!("there is nothing at {}, {} that could be called \"{name}\"", at[0], at[1]))),
            }
        }
        Ok(())
    }

    /// The settings of a mode with what was chosen for them.
    pub fn settings(&self, lua: &Lua, v: &Value) -> Result<BTreeMap<String, Setting>> {
        let Value::Table(t) = v else { return Err(Error::new("settings are written like this: { minutes = { default = 20, from = 5, to = 60, text = … } }")) };
        // (only the lobby reads their texts)
        let texts = |v: &Value| self.say_of(lua, v).map(|_| Vec::new());
        let one = |(key, v): (Value, &Value)| {
            let choice = head::setting(lua, api::a_text(&key)?, v, &texts)?;
            let value = self.own.settings.get(&choice.key).map_or(choice.usual.clone(), |s| choice.fit(s));
            Ok((choice.key, value))
        };
        lua.table(*t).iter().map(one).collect()
    }

    /// Areas a mode needs; where the map has none, some are a circle in its middle.
    pub fn need_areas(&mut self, lua: &Lua, v: &Value) -> Result<()> {
        for (name, radius) in head::needed(lua, v)? {
            if self.shared.areas.contains_key(&name) {
                continue;
            }
            match radius.and_then(|radius| Some(Area { at: self.m.middle()?, radius })) {
                Some(area) => _ = self.shared.areas.insert(name, area),
                None => self.refuse(format!("the map has no area \"{name}\", and this script needs it")),
            }
        }
        Ok(())
    }

    // ------------------------------------------------------------ calls

    /// A method of one thing, of a team, or of everything in a list.
    fn method(&mut self, lua: &mut Lua, native: &'static api::Native, args: Args) -> Answer {
        let name = native.rows[0].name;
        let mut args = args.0;
        let me = if args.is_empty() { Value::Nil } else { args.remove(0) };
        let args = Args(args);
        let row_of = |v: &Value| {
            let of = handle(v).and_then(|h| Of::class(h.0));
            native.rows.iter().find(|r| Some(r.of) == of)
        };
        let row = row_of(&me);
        let done = match row.map(|r| &r.run) {
            Some(Run::Do(f) | Run::Together(f)) => f(self, lua, std::slice::from_ref(&me), &args)?,
            _ if !matches!(me, Value::Table(_)) && handle(&me).is_none_or(|h| h.0 != class::TEAM) => {
                let of = native.rows[0].of.word();
                return Err(Error::new(match &me {
                    Value::Object(_) => format!("{} has no {name}", shown(&me)),
                    _ => format!("write it with a colon: {of}:{name}(…)"),
                }));
            }
            _ => {
                let mut all = Vec::new();
                self.spread(lua, &me, &mut all)?;
                if let Some(v) = all.iter().find(|v| row_of(v).is_none()) {
                    return Err(Error::new(format!("{} in this list has no {name}", shown(v))));
                }
                self.each(lua, native, &all, &args, row_of)?
            }
        };
        // (whoever has nothing to say answers with itself)
        Ok(if done.is_empty() { vec![me] } else { done })
    }

    fn each<'r>(&mut self, lua: &mut Lua, native: &api::Native, all: &[Value], args: &Args, row_of: impl Fn(&Value) -> Option<&'r &'static api::Row>) -> Answer {
        let row = all.first().and_then(&row_of).map_or(native.rows[0], |r| r);
        let f = match row.run {
            Run::Together(f) => return if all.is_empty() { Ok(vec![]) } else { f(self, lua, all, args) },
            Run::Do(f) => f,
            _ => return Ok(vec![]),
        };
        if matches!(row.gives, Gives::Other) {
            return Err(Error::new(format!("ask one of them for {}, not the whole list", row.name)));
        }
        let (mut sum, mut list, mut truth) = (0i64, Vec::new(), false);
        for v in all {
            lua.charge(5);
            // (different things may be in one list)
            let f = match row_of(v).map(|r| &r.run) {
                Some(Run::Do(f)) => *f,
                _ => f,
            };
            let done = f(self, lua, std::slice::from_ref(v), args)?;
            match done.first() {
                Some(Value::Int(n)) => sum = sum.saturating_add(*n),
                Some(Value::Table(t)) => list.extend(lua.table(*t).list().iter().cloned()),
                Some(v) => truth |= v.truthy(),
                None => {}
            }
        }
        Ok(match row.gives {
            Gives::Number => vec![sum.into()],
            Gives::List => vec![self.list(lua, list)],
            Gives::Truth => vec![truth.into()],
            Gives::Nothing | Gives::Other => vec![],
        })
    }

    fn native(&self, n: usize) -> Value {
        self.natives.get(n).cloned().unwrap_or_default()
    }
}

/// As in "a place is wanted, not …".
pub(super) fn shown(v: &Value) -> String {
    match v {
        Value::Object(o) => format!("a {}", Of::class(o.class).map_or("thing", Of::word)),
        Value::Text(t) => format!("\"{t}\""),
        Value::Nil => "nil".into(),
        v => format!("a {}", v.kind()),
    }
}

/// Fields of a table that may have only these.
pub(super) fn fields(lua: &Lua, v: &Value, known: &[&str]) -> Result<Vec<(String, Value)>> {
    let t = match v {
        Value::Nil => return Ok(Vec::new()),
        Value::Table(t) => *t,
        v => return Err(Error::new(format!("braces with {} are wanted, not {}", known.join(", "), shown(v)))),
    };
    let mut all = Vec::new();
    for (key, v) in lua.table(t).iter() {
        let key = key.text().map(|t| t.to_string()).unwrap_or_else(|| wusel_lua::written(&key));
        if !known.contains(&key.as_str()) {
            return Err(Error::new(format!("there is no `{key}` here{}", words::did_you_mean(&key, known.iter().copied()))));
        }
        all.push((key, v.clone()));
    }
    Ok(all)
}

/// The languages of a text, each with its forms.
pub(super) fn forms(lua: &Lua, t: Ref) -> Result<Vec<(String, Vec<(String, String)>)>> {
    let mut all = Vec::new();
    for (language, v) in lua.table(t).iter() {
        let Value::Text(language) = &language else { return Err(Error::new("a text is written like this: text{ en = \"Hello!\", de = \"Hallo!\" }")) };
        let forms = match v {
            Value::Text(t) => vec![(String::new(), fits(t.to_string())?)],
            Value::Table(forms) => {
                let one = |(k, v): (Value, &Value)| Ok((api::a_text(&k)?, fits(api::a_text(v)?)?));
                lua.table(*forms).iter().map(one).collect::<Result<_>>()?
            }
            v => return Err(Error::new(format!("the text for \"{language}\" is a {}", v.kind()))),
        };
        all.push((language.to_string(), forms));
    }
    if all.is_empty() { Err(Error::new("this text has no language")) } else { Ok(all) }
}

/// A text that is not too long.
fn fits(text: String) -> Result<String> {
    if text.len() <= MOST_TEXT { Ok(text) } else { Err(Error::new(format!("a text cannot be longer than {MOST_TEXT} letters"))) }
}

const MOST_LINES: usize = 1_000;

/// A new line of its own. `None`: there are too many.
pub(super) fn start(lua: &mut Lua, own: &mut Own, function: Value, is_for: Purpose, wait: Wait) -> Option<u32> {
    if own.lines.len() >= MOST_LINES {
        return None;
    }
    let thread = lua.thread(function);
    let kept = lua.keep(Value::Thread(thread));
    let n = own.number();
    own.lines.insert(n, Line { thread, kept, is_for, wait, steps: 0 });
    Some(n)
}

/// Lua forgets a line.
pub(super) fn end(lua: &mut Lua, own: &mut Own, n: u32) {
    if let Some(line) = own.lines.remove(&n) {
        lua.let_go(line.kept);
        match line.wait {
            Wait::Ready(Some(value)) => _ = lua.let_go(value),
            Wait::Question(q) => _ = own.questions.remove(&q),
            _ => {}
        }
    }
}

/// A question is over; `None`: nobody has answered. Who asked goes on.
pub(super) fn answered(lua: &mut Lua, own: &mut Own, question: u32, choice: Option<usize>) {
    let Some(q) = own.questions.remove(&question) else { return };
    let word = match choice {
        Some(n) => q.answers.get(n).map(|a| a.0.as_str()),
        None => q.otherwise.as_deref(),
    };
    let value: Value = word.map_or(Value::Nil, Into::into);
    for line in own.lines.values_mut().filter(|l| l.wait == Wait::Question(question)) {
        line.wait = Wait::Ready(Some(lua.keep(value.clone())));
    }
}

impl Own {
    /// So many are there; that may be enough.
    pub(super) fn reach(&mut self, n: u32, now: i64) {
        if let Some(g) = self.goals.get_mut(&n).filter(|g| g.state == GoalState::Open) {
            g.now = now;
            if g.of > 0 && now >= g.of {
                self.end_goal(n, GoalState::Done);
            }
        }
    }

    pub(super) fn end_goal(&mut self, n: u32, state: GoalState) {
        if let Some(g) = self.goals.get_mut(&n).filter(|g| g.state == GoalState::Open) {
            g.state = state;
            if state == GoalState::Done {
                self.later.push(Event { thing: Some((class::GOAL, n.into())), ..Event::new(EventKind::GoalDone) });
            }
        }
    }
}

impl Host for Desk<'_> {
    fn call(&mut self, lua: &mut Lua, n: u32, mut args: Args) -> Answer {
        let Some(native) = api::natives().get(n as usize) else { return Err(Error::new("this version does not have this function")) };
        lua.charge(10);
        let Some(row) = native.rows.first() else {
            // a text gets what belongs into its gaps
            let (Value::Table(of), Value::Table(gaps)) = (args.get(0), args.get(1)) else {
                return Err(Error::new("the gaps of a text are filled like this: hello{ who = … }"));
            };
            let mut filled = Table::from(Vec::new());
            filled.set("of".into(), Value::Table(*of));
            filled.set("gaps".into(), Value::Table(*gaps));
            filled.meta = Some(self.own.metas.filled);
            return Ok(vec![lua.add_table(filled)]);
        };
        match (row.of, &row.run) {
            (Of::Match, Run::Do(f) | Run::Together(f)) => {
                // (`match:win(…)` is as good as `match.win(…)`)
                if args.0.first().and_then(handle).is_some_and(|h| h.0 == class::MATCH) {
                    args.0.remove(0);
                }
                f(self, lua, &[], &args)
            }
            (Of::Global, Run::Do(f) | Run::Together(f)) => f(self, lua, &[], &args),
            _ => self.method(lua, native, args),
        }
    }

    fn get(&mut self, lua: &mut Lua, o: Object, key: &Value) -> Result<Value> {
        let h = (o.class, o.id);
        let Some(of) = Of::class(o.class) else { return Err(Error::new("this version does not know this thing")) };
        let name = match key {
            Value::Text(t) => t.to_string(),
            // (a list that is not that long)
            _ => return Ok(Value::Nil),
        };
        match api::row(of, &name).map(|r| &r.run) {
            Some(Run::Read(f) | Run::Both(f, _)) => {
                if of == Of::List && o.id != 1 {
                    return Err(Error::new(format!("only `players` has {name}")));
                }
                return f(self, lua, h);
            }
            Some(Run::Do(_) | Run::Together(_)) => {
                let n = if of == Of::Match { api::native(of, &name) } else { api::method(&name) };
                return Ok(n.map_or(Value::Nil, |n| self.native(n)));
            }
            _ => {}
        }
        // teams have what players have, and lists what is in them
        let has = |of| api::native(of, &name).is_some();
        if let Some(n) = api::method(&name).filter(|_| of == Of::List || of == Of::Team && has(Of::Player)) {
            return Ok(self.native(n));
        }
        let names = api::rows().iter().filter(|r| r.of == of || of == Of::Team && r.of == Of::Player).map(|r| r.name);
        Err(Error::new(format!("a {} has no `{name}`{}", of.word(), words::did_you_mean(&name, names))))
    }

    fn set(&mut self, lua: &mut Lua, o: Object, key: &Value, value: Value) -> Result<()> {
        let of = Of::class(o.class).unwrap_or(Of::Global);
        let name = wusel_lua::written(key);
        match api::row(of, &name).map(|r| &r.run) {
            Some(Run::Both(_, f)) => f(self, lua, (o.class, o.id), &value),
            Some(_) => Err(Error::new(format!("`{name}` of a {} cannot be changed", of.word()))),
            None => Err(Error::new(format!("a {} has no `{name}`", of.word()))),
        }
    }

    fn name(&mut self, o: Object) -> String {
        let h = (o.class, o.id);
        match Of::class(o.class) {
            Some(Of::Player) => format!("player {}", o.id),
            Some(Of::Team) => format!("team {}", o.id + 1),
            Some(Of::Place) => format!("place {}, {}", place_at(o.id)[0], place_at(o.id)[1]),
            Some(Of::Area) => {
                let a = area_at(o.id);
                format!("area {}, {}, {}", a.at[0], a.at[1], a.radius)
            }
            Some(Of::Building) => self.house(h).map_or("a building that is gone".into(), |i| words::name_of(i.thing).to_owned()),
            Some(Of::Unit) => self.unit(h).map_or("somebody who is gone".into(), |i| words::name_of(i.thing).to_owned()),
            Some(of) => of.word().into(),
            None => "thing".into(),
        }
    }

    fn print(&mut self, line: &str) {
        self.own.write(self.now, false, line);
    }

    fn random(&mut self) -> u32 {
        // (splitmix64)
        self.own.dice = self.own.dice.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.own.dice;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((z ^ (z >> 31)) >> 32) as u32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_and_areas_are_numbers() {
        for at in [[0, 0], [1023, 7], [u16::MAX, u16::MAX]] {
            assert_eq!(handle(&place(at)).map(|h| place_at(h.1)), Some(at));
            let a = Area { at, radius: 500 };
            assert_eq!(handle(&area(a)).map(|h| area_at(h.1)), Some(a));
        }
    }

    #[test]
    fn times() {
        assert_eq!([time(&Value::Int(3)).unwrap(), time(&Value::Num(0.25)).unwrap()], [3000, 250]);
        assert_eq!(time(&Value::Num(f64::INFINITY)).unwrap(), LONGEST as u64);
        assert!(time(&Value::Num(f64::NAN)).is_err() && time(&Value::Int(-1)).is_err() && time(&Value::Nil).is_err());
    }
}
