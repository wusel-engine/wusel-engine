// SPDX-License-Identifier: GPL-3.0-or-later

//! The clockwork: after every tick of the games it wakes the lines that waited long enough, tells
//! everybody what has happened, and lets them run for a counted number of steps. Everything goes
//! in a fixed order, so it is the same on every machine.

use super::desk::{self, Common, Desk, object, player};
use super::events::{Event, EventKind};
use super::objects::{House, Unit, class};
use super::state::{Area, At, GoalState, Handle, Note, One, Own, Purpose, Raid, Scripts, Shared, Target, Wait, Watch};
use super::words::{self, find};
use crate::Match;
use std::collections::BTreeSet;
use wusel_lua::{Error, Lua, Table, Value, Went};

/// Steps of all scripts of a match in a tick. What is left goes on in the next one. (A slow phone
/// needs up to 50 ms for that many.)
pub const STEPS: u64 = 50_000;
/// Steps more than those for what cannot be interrupted, such as sorting with a function of the
/// script. They are missing in the next ticks.
pub const IN_ONE_GO: u64 = 500_000;
/// Steps of a line that never waits: longer than that is a mistake.
pub const WITHOUT_WAITING: u64 = 2_000_000;
/// Bytes of the map's script, and of a mode. All of it is in every savegame and in the sums that
/// machines compare.
pub const MEMORY: u64 = 8 << 20;
pub const MEMORY_OF_A_MODE: u64 = 2 << 20;
/// What a script has not heard of yet.
const MOST_NEWS: usize = 10_000;
/// Errors until a handler is switched off.
const PATIENCE: u32 = 10;
/// Seconds between two looks whether attackers stand around.
const RAID_SECONDS: u64 = 5;

impl Scripts {
    /// After a tick of the games. Answers what the screens shall show.
    pub(super) fn step(&mut self, m: &mut Match, now: u64) -> Vec<Note> {
        let Scripts { all, shared } = self;
        let mut common = Common { notes: std::mem::take(&mut shared.greeting), ..Common::default() };
        let mut news = std::mem::take(&mut shared.pending);
        shared.match_towers(m);
        let notices: Vec<_> = m.s3_news(m.tick().saturating_sub(1)).copied().collect();
        news.extend(shared.collect(m, &notices, now));
        news.extend(shared.of_s2(m, m.s2_news(m.tick().saturating_sub(1)), now));
        news.extend(shared.of_wl(m, m.wl_news(m.tick().saturating_sub(1)), now));
        // (who has left cannot answer any more, and a computer player never could)
        let is_silent = |p: u8| m.computer(p).is_some() || m.defeated(p);
        let silent: Vec<u8> = shared.people.iter().copied().filter(|&p| is_silent(p)).collect();
        let second = now / 1000;
        let new_second = second > shared.second;
        if new_second {
            shared.second = second;
            news.extend(shared.look_at_areas(m, all));
            news.extend(shared.look_for_losers(m));
            if second.is_multiple_of(RAID_SECONDS) {
                shared.lead_raids(m);
            }
        }
        for one in all.iter_mut() {
            one.steps = 0;
            one.hear(&news, now);
            one.wake(now, &silent);
            if new_second {
                one.every_second(shared);
            }
        }
        // everybody gets the same share, and what others leave
        let steps = STEPS.saturating_sub(shared.debt);
        shared.debt = shared.debt.saturating_sub(STEPS);
        let count = all.len().max(1);
        let share = steps / count as u64;
        let mut used = 0;
        let first = usize::from(shared.first);
        'rounds: for most in [share, STEPS] {
            for i in (0..all.len()).map(|i| (first + i) % count) {
                let left = steps.saturating_sub(used);
                if left == 0 {
                    // (somebody did a lot in one go: the next one begins when that is paid for)
                    if most == share {
                        shared.first = i as u8;
                    }
                    break 'rounds;
                }
                let more = all[i].run(m, shared, &mut common, now, most.min(left));
                all[i].steps += more;
                used += more;
            }
            shared.first = 0;
        }
        shared.debt += used.saturating_sub(steps);
        // what they did themselves is news of the next tick
        let done = m.script_notices();
        let mine = shared.collect(m, &done.s3, now);
        shared.pending.extend(mine);
        let mine = shared.of_s2(m, done.s2.iter(), now);
        shared.pending.extend(mine);
        let mine = shared.of_wl(m, done.wl.iter(), now);
        shared.pending.extend(mine);
        common.notes
    }

    /// The scripts run for the first time, before the first tick. The first reason not to run here
    /// ends it.
    pub(super) fn first_run(&mut self, m: &mut Match) -> Result<(), String> {
        // (how the match has come about is no news)
        let _ = m.script_notices();
        m.s4_mut().into_iter().for_each(|g| _ = g.take_happened());
        let mut common = Common::default();
        for one in &mut self.all {
            one.run(m, &mut self.shared, &mut common, 0, WITHOUT_WAITING + 1);
            if let Some(why) = common.refused.take() {
                return Err(format!("{}: {why}", one.own.name));
            }
        }
        self.shared.greeting = common.notes;
        self.shared.match_towers(m);
        let done = m.script_notices();
        self.shared.pending = self.shared.collect(m, &done.s3, 0);
        let mine = self.shared.of_s2(m, done.s2.iter(), 0);
        self.shared.pending.extend(mine);
        let mine = self.shared.of_wl(m, done.wl.iter(), 0);
        self.shared.pending.extend(mine);
        Ok(())
    }
}

impl Scripts {
    /// Somebody chose an answer. It counts if the question is theirs and still open.
    pub(super) fn answer(&mut self, player: u8, script: u8, question: u32, choice: u8) {
        let Some(one) = self.all.get_mut(usize::from(script)) else { return };
        let choice = usize::from(choice);
        if one.own.questions.get(&question).is_some_and(|q| q.player == player && choice < q.answers.len()) {
            desk::answered(&mut one.lua, &mut one.own, question, Some(choice));
        }
    }
}

impl One {
    fn hear(&mut self, news: &[Event], now: u64) {
        let own = &mut self.own;
        own.queue.extend(std::mem::take(&mut own.later));
        let listens = |kind: EventKind| {
            let waits = |w: &Wait| matches!(w, Wait::Event { kind: k, .. } if *k == kind);
            own.handlers.values().any(|h| h.kind == kind) || own.lines.values().any(|l| waits(&l.wait))
        };
        let wanted: BTreeSet<EventKind> = news.iter().map(|e| e.kind).collect::<BTreeSet<_>>().into_iter().filter(|k| listens(*k)).collect();
        for e in news.iter().filter(|e| wanted.contains(&e.kind)) {
            if own.queue.len() >= MOST_NEWS {
                own.remark(now, format!("more than {MOST_NEWS} events are waiting: some were left out"));
                break;
            }
            own.queue.push_back(e.clone());
        }
    }

    /// Whoever waited for a time, a clock, goals or an answer that will not come.
    fn wake(&mut self, now: u64, silent: &[u8]) {
        let own = &mut self.own;
        let late: Vec<u32> = own.questions.iter().filter(|(_, q)| q.ends.is_some_and(|e| e <= now) || silent.contains(&q.player)).map(|(n, _)| *n).collect();
        late.into_iter().for_each(|n| desk::answered(&mut self.lua, own, n, None));
        let over: Vec<u32> = own.clocks.iter().filter(|(_, c)| c.ends.is_some_and(|e| e <= now)).map(|(n, _)| *n).collect();
        for n in over {
            own.clocks.remove(&n);
            own.queue.push_back(Event { thing: Some((class::CLOCK, n.into())), ..Event::new(EventKind::ClockOver) });
        }
        let (clocks, goals) = (&own.clocks, &own.goals);
        for line in own.lines.values_mut() {
            let ready = match &line.wait {
                Wait::Ready(_) | Wait::Question(_) => false,
                Wait::Until(t) | Wait::Event { until: Some(t), .. } => *t <= now,
                Wait::Event { until: None, .. } => false,
                Wait::Clock(n) => !clocks.contains_key(n),
                Wait::Goals(all) => {
                    let mut states = all.iter().map(|n| goals.get(n).map_or(GoalState::Done, |g| g.state));
                    let failed = states.clone().any(|s| s == GoalState::Failed);
                    if failed || states.all(|s| s == GoalState::Done) {
                        let answer = self.lua.keep((!failed).into());
                        line.wait = Wait::Ready(Some(answer));
                    }
                    false
                }
            };
            if ready {
                line.wait = Wait::Ready(None);
            }
        }
        let due: Vec<u32> = own.timers.iter().filter(|(_, t)| t.next <= now).map(|(n, _)| *n).collect();
        for n in due {
            let waits = own.lines.values().any(|l| l.is_for == Purpose::Timer(n));
            let Some(t) = own.timers.get_mut(&n) else { continue };
            t.next = (t.next + t.every).max(now + 1);
            let function = self.lua.kept(t.function).clone();
            if !waits {
                desk::start(&mut self.lua, own, function, Purpose::Timer(n), Wait::Ready(None));
            }
        }
    }

    /// Goals and scores are counted.
    fn every_second(&mut self, shared: &Shared) {
        let own = &mut self.own;
        own.said.clear();
        let mut due = Vec::new();
        for (n, g) in own.goals.iter().filter(|(_, g)| g.state == GoalState::Open) {
            due.extend(g.count.map(|f| (f, Purpose::Goal(*n), None)));
        }
        for (n, s) in own.scores.iter().filter(|(_, s)| s.failed < PATIENCE) {
            due.extend((0..shared.teams.len() as u32).map(|t| (s.count, Purpose::Score(*n, t), Some(object((class::TEAM, t.into()))))));
        }
        for (function, is_for, team) in due {
            if own.lines.values().any(|l| l.is_for == is_for) {
                continue;
            }
            let function = self.lua.kept(function).clone();
            let team = team.map(|t| self.lua.keep(t));
            if desk::start(&mut self.lua, own, function, is_for, Wait::Ready(team)).is_none() {
                team.map(|t| self.lua.let_go(t));
            }
        }
    }

    /// Lines run and events are told until nothing is left to do or the steps are used up. Answers
    /// how many it were.
    fn run(&mut self, m: &mut Match, shared: &mut Shared, common: &mut Common, now: u64, most: u64) -> u64 {
        let mut used = 0;
        while used < most {
            let ready: Vec<u32> = self.own.lines.iter().filter(|(_, l)| matches!(l.wait, Wait::Ready(_))).map(|(n, _)| *n).collect();
            if ready.is_empty() {
                let Some(e) = self.own.queue.pop_front() else { break };
                used += 20;
                self.tell(m, shared, common, now, &e);
            }
            for n in ready {
                if used >= most {
                    break;
                }
                used += self.go_on(m, shared, common, now, n, most - used);
            }
        }
        self.memory = self.lua.memory();
        used
    }

    /// One line goes on, for so many steps at most.
    fn go_on(&mut self, m: &mut Match, shared: &mut Shared, common: &mut Common, now: u64, n: u32, most: u64) -> u64 {
        let Some(line) = self.own.lines.get_mut(&n) else { return 1 };
        let Wait::Ready(value) = std::mem::replace(&mut line.wait, Wait::Ready(None)) else { return 1 };
        let (thread, is_for) = (line.thread, line.is_for);
        let mut args: Vec<Value> = value.map(|v| self.lua.let_go(v)).into_iter().collect();
        let (mut used, mut asked);
        used = 0;
        let went = loop {
            let mut desk = Desk { m: &mut *m, shared: &mut *shared, own: &mut self.own, common: &mut *common, natives: &self.natives, now, asked: None };
            self.lua.patience = (most - used).saturating_add(IN_ONE_GO);
            let went = self.lua.go_on(&mut desk, thread, std::mem::take(&mut args), most - used);
            asked = desk.asked.take();
            used += self.lua.steps().max(1);
            if !self.own.lines.contains_key(&n) {
                // (it has stopped itself, and Lua may forget it)
                return used;
            }
            if common.refused.is_some() {
                desk::end(&mut self.lua, &mut self.own, n);
                return used;
            }
            if !matches!(went, Ok(Went::Paused)) || used >= most {
                break went;
            }
            self.lua.tidy();
        };
        let Some(line) = self.own.lines.get_mut(&n) else { return used };
        line.steps += used;
        match went {
            Ok(Went::Paused) if line.steps <= WITHOUT_WAITING => {}
            Ok(Went::Paused) => {
                let places = self.lua.places(thread);
                let e = Error { value: "this runs for too long without waiting".into(), places };
                self.over(now, common, n, is_for, Err(e));
            }
            Ok(Went::Waits(_)) => {
                line.steps = 0;
                line.wait = asked.unwrap_or(Wait::Ready(None));
            }
            Ok(Went::Over(values)) => self.over(now, common, n, is_for, Ok(values)),
            Err(e) => self.over(now, common, n, is_for, Err(e)),
        }
        used
    }

    /// A line has come to its end.
    fn over(&mut self, now: u64, common: &mut Common, n: u32, is_for: Purpose, done: Result<Vec<Value>, Error>) {
        desk::end(&mut self.lua, &mut self.own, n);
        let own = &mut self.own;
        let value = done.as_ref().ok().and_then(|v| v.first().cloned()).unwrap_or_default();
        let why = done.as_ref().err().map(explain).unwrap_or_default();
        if done.is_err() {
            tell_error(own, now, common, &why);
        }
        let failed = done.is_err();
        let broken = match is_for {
            Purpose::Free => false,
            Purpose::Handler(n) => own.handlers.get_mut(&n).is_some_and(|h| {
                h.failed += u32::from(failed);
                h.failed >= PATIENCE
            }),
            Purpose::Timer(n) => own.timers.get_mut(&n).is_some_and(|t| {
                t.failed += u32::from(failed);
                t.failed >= PATIENCE
            }),
            Purpose::Goal(n) => {
                if !failed {
                    let now = match value {
                        Value::Bool(b) => i64::from(b),
                        v => v.number().map_or(0, |n| n as i64),
                    };
                    own.reach(n, now);
                }
                let stops = own.goals.get_mut(&n).filter(|_| failed).and_then(|g| {
                    g.failed += 1;
                    if g.failed >= PATIENCE { g.count.take() } else { None }
                });
                stops.map(|f| self.lua.let_go(f)).is_some()
            }
            Purpose::Score(n, team) => own.scores.get_mut(&n).is_some_and(|s| {
                let points = value.number().filter(|n| n.is_finite());
                if let Some(p) = s.points.get_mut(team as usize).filter(|_| !failed) {
                    *p = points;
                }
                s.failed += u32::from(failed);
                failed && s.failed == PATIENCE
            }),
        };
        if broken {
            if let Purpose::Handler(n) | Purpose::Timer(n) = is_for {
                let function = own.handlers.remove(&n).map(|h| h.function).or_else(|| own.timers.remove(&n).map(|t| t.function));
                function.map(|f| self.lua.let_go(f));
            }
            own.write(now, true, format!("{why} – it failed {PATIENCE} times and is switched off"));
        }
    }

    /// Everybody who listens hears of it, each with a table of their own.
    fn tell(&mut self, m: &Match, shared: &mut Shared, common: &mut Common, now: u64, e: &Event) {
        let measure = m.measure();
        let waiting: Vec<u32> = self.own.lines.iter().filter(|(_, l)| matches!(&l.wait, Wait::Event { kind, filter, .. } if *kind == e.kind && filter.fits(e, measure))).map(|(n, _)| *n).collect();
        for n in waiting {
            let told = as_table(&mut self.lua, &self.own, shared, m, e);
            let told = self.lua.keep(told);
            if let Some(l) = self.own.lines.get_mut(&n) {
                l.wait = Wait::Ready(Some(told));
            }
        }
        let handlers: Vec<u32> = self.own.handlers.iter().filter(|(_, h)| h.kind == e.kind && h.filter.fits(e, measure)).map(|(n, _)| *n).collect();
        for n in handlers {
            let Some(h) = self.own.handlers.get(&n) else { continue };
            let (function, once) = (self.lua.kept(h.function).clone(), h.once);
            let told = as_table(&mut self.lua, &self.own, shared, m, e);
            let told = self.lua.keep(told);
            if desk::start(&mut self.lua, &mut self.own, function, Purpose::Handler(n), Wait::Ready(Some(told))).is_none() {
                self.lua.let_go(told);
                tell_error(&mut self.own, now, common, "more than 1000 lines wait: a handler was left out");
                break;
            }
            if once && let Some(h) = self.own.handlers.remove(&n) {
                self.lua.let_go(h.function);
            }
        }
    }
}

/// It stands in the log, and on the screen the first time.
fn tell_error(own: &mut Own, now: u64, common: &mut Common, text: &str) {
    if own.told.len() < 500 && own.told.insert(text.to_owned()) {
        common.notes.push(Note::Error { script: own.name.clone(), text: text.to_owned() });
    }
    own.write(now, true, text);
}

/// Where and what, as an author wants to read it.
pub fn explain(e: &Error) -> String {
    // (what the engine brings along is not the author's)
    let own = e.places.iter().find(|p| !p.starts_with("library, ") && !p.starts_with(concat!("wusel", ", ")));
    let line = own.and_then(|p| p.rsplit_once(", line ")).map(|(_, line)| format!("line {line}: ")).unwrap_or_default();
    format!("{line}{}", wusel_lua::written(&e.value))
}

/// An event as a script sees it.
fn as_table(lua: &mut Lua, own: &Own, shared: &Shared, m: &Match, e: &Event) -> Value {
    let mut t = Table::from(Vec::new());
    t.set("event".into(), e.kind.name().into());
    for field in e.kind.fields() {
        let v = match *field {
            "player" if e.player > 0 => player(e.player),
            "place" => e.at.map_or(Value::Nil, desk::place),
            "what" if !e.what.is_empty() => words::common_name(&e.what).into(),
            "from" if e.kind == EventKind::AreaTaken => e.from_team.map_or(Value::Nil, |t| object((class::TEAM, t.into()))),
            "by" | "from" if e.other > 0 => player(e.other),
            "area" => e.area.map_or(Value::Nil, desk::area),
            "team" => e.team.map_or(Value::Nil, |t| object((class::TEAM, t.into()))),
            "teams" => {
                let won = m.winners();
                let teams = (0u64..).zip(&shared.teams).filter(|(_, t)| t.iter().any(|p| won.contains(p)));
                let list = lua.add_table(teams.map(|(n, _)| object((class::TEAM, n))).collect::<Vec<_>>());
                if let Value::Table(l) = list {
                    lua.table_mut(l).meta = Some(own.metas.list);
                }
                list
            }
            "building" | "unit" | "clock" | "goal" => e.thing.map_or(Value::Nil, object),
            _ => Value::Nil,
        };
        t.set((*field).into(), v);
    }
    lua.add_table(t)
}

impl Shared {
    /// The team that owns more than half of the land of an area.
    pub(super) fn holder(&self, m: &Match, area: Area) -> Option<u32> {
        let (land, owned) = m.land(Some(area));
        let of = |t: &Vec<u8>| t.iter().filter_map(|p| owned.get(usize::from(*p) - 1)).sum::<i64>();
        self.teams.iter().position(|t| of(t) * 2 > land).map(|t| t as u32)
    }

    /// Who came, who went and who took what since the last second.
    fn look_at_areas(&mut self, m: &Match, all: &[One]) -> Vec<Event> {
        let filters = |o: &One| -> Vec<(EventKind, Option<Area>)> {
            let of_lines = o.own.lines.values().filter_map(|l| if let Wait::Event { kind, filter, .. } = &l.wait { Some((*kind, filter.area)) } else { None });
            o.own.handlers.values().map(|h| (h.kind, h.filter.area)).chain(of_lines).collect()
        };
        let wanted: Vec<(EventKind, Area)> = all.iter().flat_map(filters).filter(|(k, _)| k.is_about_areas()).filter_map(|(k, a)| Some((k, a?))).collect();
        let areas: BTreeSet<Area> = wanted.iter().map(|w| w.1).collect();
        self.watched.retain(|a, _| areas.contains(a));
        let mut news = Vec::new();
        // everybody on the map, once for all areas
        let looks_inside = wanted.iter().any(|(k, _)| *k != EventKind::AreaTaken);
        let mut people: Vec<(Handle, u8, At)> = Vec::new();
        if looks_inside && let Some(units) = find("units") {
            for p in (1..=m.players()).filter(|&p| m.plays(p)) {
                let all = m.units(p, &units.what, None).into_iter();
                people.extend(all.filter_map(|u| Some((u.handle(), p, m.unit(u)?.at))));
            }
        }
        for area in areas {
            let is_new = !self.watched.contains_key(&area);
            let old = self.watched.get(&area).cloned().unwrap_or_default();
            let of = |kind| wanted.iter().any(|w| *w == (kind, area));
            let mut now = Watch::default();
            if of(EventKind::AreaEntered) || of(EventKind::AreaLeft) {
                let own_name = |h: Handle| Unit::of(h).and_then(|u| m.unit(u)).map_or("", |i| words::own_name(i.thing)).to_owned();
                let told = |kind, h: Handle, player, at| Event { player, at: Some(at), what: own_name(h), thing: Some(h), area: Some(area), ..Event::new(kind) };
                for &(h, player, at) in people.iter().filter(|(_, _, at)| m.measure().has(area, *at)) {
                    if !old.inside.contains(&h) && !is_new {
                        news.push(told(EventKind::AreaEntered, h, player, at));
                    }
                    now.inside.insert(h);
                }
                for &h in old.inside.difference(&now.inside) {
                    // (whoever died there has not left it)
                    if let Some(i) = Unit::of(h).and_then(|u| m.unit(u)) {
                        news.push(told(EventKind::AreaLeft, h, i.player, i.at));
                    }
                }
            }
            if of(EventKind::AreaTaken) {
                now.holder = self.holder(m, area);
                if now.holder != old.holder {
                    news.push(Event { at: Some(area.at), area: Some(area), team: now.holder, from_team: old.holder, ..Event::new(EventKind::AreaTaken) });
                }
            }
            self.watched.insert(area, now);
        }
        news
    }

    /// Attackers who stand around get a new aim.
    fn lead_raids(&mut self, m: &mut Match) {
        let mut raids = std::mem::take(&mut self.raids);
        raids.retain_mut(|r| self.lead(m, r));
        self.raids = raids;
    }

    /// `false`: nobody or nothing is left.
    pub(super) fn lead(&self, m: &mut Match, raid: &mut Raid) -> bool {
        raid.units.retain(|u| Unit::of(*u).and_then(|u| m.unit(u)).is_some_and(|i| i.player == raid.player));
        let units: Vec<Unit> = raid.units.iter().copied().filter_map(Unit::of).collect();
        let Some(from) = units.first().and_then(|u| m.unit(*u)).map(|i| i.at) else { return false };
        let Some(to) = self.aim(m, raid, from) else { return false };
        let same = raid.to == Some(to);
        let going: Vec<Unit> = units.into_iter().filter(|u| !same || m.is_idle(*u)).collect();
        if !going.is_empty() {
            m.send(raid.player, &going, to);
        }
        raid.to = Some(to);
        !matches!(raid.target, Target::Place(_))
    }

    fn aim(&self, m: &Match, raid: &Raid, from: At) -> Option<At> {
        let foes: Vec<u8> = (1..=m.players()).filter(|&p| m.plays(p) && !m.wins_with(raid.player, p)).collect();
        let soldiers = find("soldiers")?;
        let players = match &raid.target {
            Target::Place(at) => return Some(*at),
            Target::Thing(c, n) => {
                let h = (*c, *n);
                if let Some(house) = self.house_of(m, h) {
                    return m.house(house).filter(|i| i.player != raid.player).and_then(|_| m.door_for(raid.player, house));
                }
                return Unit::of(h).and_then(|u| m.unit(u)).map(|i| i.at);
            }
            Target::Player(p) => vec![*p],
            Target::Players(all) => all.clone(),
            Target::Nearest => foes,
            Target::Weakest => foes.into_iter().filter(|&p| m.has_tower(p)).min_by_key(|&p| m.count(p, &soldiers.what, None)).into_iter().collect(),
        };
        let towers = &find("towers")?.what;
        let doors = players.iter().flat_map(|&p| m.houses(p, towers, None, true)).filter_map(|h: House| m.door_for(raid.player, h));
        let doors: Vec<At> = doors.filter(|&d| m.can_go(raid.player, from, d)).collect();
        // (once chosen it stays the aim, whatever is nearer on the way)
        if let Some(to) = raid.to.filter(|to| doors.contains(to)) {
            return Some(to);
        }
        let near = |all: Vec<At>| all.into_iter().min_by_key(|&p| (m.measure().distance(from, p), p));
        near(doors).or_else(|| {
            let people = players.iter().flat_map(|&p| m.units(p, &soldiers.what, None)).filter_map(|u| m.unit(u)).map(|i| i.at);
            near(people.filter(|&p| m.can_go(raid.player, from, p)).collect())
        })
    }
}
