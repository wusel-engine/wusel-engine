// SPDX-License-Identifier: GPL-3.0-or-later

//! Scripts of maps and modes: one language ([`wusel_lua`], Lua 5.3) and one set of functions for
//! all games. They run in the match, on every machine in the same tick, and are saved with it, so
//! a line that waits goes on after loading.
//!
//! * [`api`] has a row for every function and property.
//! * [`words`] are the names of goods, buildings and people in all games.
//! * [`check`] finds mistakes before a match.
//! * `desk` answers a running script, `objects` asks and tells the rules of the games, `events`
//!   turns their news into what scripts hear, `lines` lets everything run.
//!
//! Scripts for one game that its own engine could run (Settlers IV's in Lua 3.2, Widelands'
//! scenarios) are something else: they belong to the rules of that game.

pub mod api;
pub mod blocks;
pub mod check;
mod desk;
pub mod events;
pub mod head;
pub mod help;
pub mod hints;
mod in_s2;
mod in_wl;
pub mod lines;
pub mod names_wl;
mod objects;
pub mod reference;
pub mod state;
pub mod texts;
pub mod words;

use crate::{GameId, Match, Order, Part, WlNote, add_news, later};
/// What is written in Lua itself: its name, and its text.
pub use desk::PRELUDE;
use objects::class;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use state::{Area, Kind, Metas, Note, One, Own, Purpose, Scripts, Setting, Shared, Wait};
use std::collections::BTreeMap;
use std::sync::Arc;
use wusel_lua::{Lua, Object, Table, Value};
pub use wusel_lua::{Paint, paints};
use wusel_s2::notes::Note as Note2;
use wusel_s3::notify::Notice;

/// A script as it lies in a map or a file.
#[derive(Clone, Debug)]
pub struct Source {
    pub kind: Kind,
    /// As in messages about it.
    pub name: String,
    pub text: String,
    pub settings: BTreeMap<String, Setting>,
}

/// What scripts begin with.
#[derive(Clone, Debug, Default)]
pub struct Start {
    /// The map's first.
    pub scripts: Vec<Source>,
    /// Those of the map, by name.
    pub areas: BTreeMap<String, Area>,
    /// Players whose seats the lobby keeps for a script, by the name of the seat.
    pub seats: BTreeMap<String, u8>,
    /// Players with somebody at a machine.
    pub people: Vec<u8>,
    pub difficulty: u8,
    pub seed: u64,
}

/// Bytes of a script with all its languages.
pub const LONGEST: usize = 1 << 20;

/// The first of the games of a match in which scripts do not run: they know every game, but on
/// one map The Settlers II goes only with the first game.
pub fn not_among(games: &[GameId]) -> Option<GameId> {
    let is_old = |g: &GameId| matches!(g, GameId::S1 | GameId::S2);
    games.iter().find(|g| is_old(g)).filter(|_| !games.iter().all(is_old)).copied()
}

/// The script that belongs to a map: `<map>.lua` in the same folder. (Beside maps of the other
/// games those of other programs lie there.)
pub fn beside(game: GameId, map: &std::path::Path) -> Option<std::path::PathBuf> {
    place_beside(game, map).filter(|f| f.is_file())
}

/// Where [`beside`] looks, if it does for maps of this game.
pub fn place_beside(game: GameId, map: &std::path::Path) -> Option<std::path::PathBuf> {
    matches!(game, GameId::S3 | GameId::S4).then(|| map.with_extension("lua"))
}

/// The script with places that are drawn in its map, for a file that lies [`beside`] another one,
/// which knows nothing of them. The script's own of the same name count. No line gets another
/// number.
pub fn with_areas<'a>(text: &str, areas: impl IntoIterator<Item = (&'a str, state::Area)>) -> String {
    let all = wusel_lua::placed(text).unwrap_or_default();
    let open = all.windows(2).position(|w| w[0].0.name() == Some("map") && ["{", "("].iter().any(|s| w[1].0.is(s))).map(|n| n + 1);
    // (the braces of the head, with what is in them)
    let mut depth = 0;
    let head = open.map(|from| {
        let end = all[from..].iter().position(|(w, _)| {
            depth += i32::from(["{", "(", "["].iter().any(|s| w.is(s))) - i32::from(["}", ")", "]"].iter().any(|s| w.is(s)));
            depth == 0
        });
        &all[from..end.map_or(all.len(), |n| from + n + 1)]
    });
    let has = |name: &str| {
        let is_key = |w: &[(wusel_lua::Word, std::ops::Range<usize>)]| {
            let same = matches!(&w[0].0, wusel_lua::Word::Name(n) | wusel_lua::Word::Text(n) if n == name);
            same && (w[1].0.is("=") || w[1].0.is("]") && w[2].0.is("="))
        };
        head.is_some_and(|h| h.windows(3).any(is_key))
    };
    let one = |(name, a): (&str, state::Area)| format!("[{}] = {{ {}, {}, {} }}", blocks::quote(name), a.at[0], a.at[1], a.radius);
    let areas: Vec<String> = areas.into_iter().filter(|a| !has(a.0)).map(one).collect();
    if areas.is_empty() {
        return text.into();
    }
    let areas = format!("map{{ areas = {{ {} }} }};", areas.join(", "));
    // (whoever only wants to know what a map says about itself reads the first head)
    match head.and_then(|h| h.last()) {
        Some((_, last)) => format!("{} {areas}{}", &text[..last.end], &text[last.end..]),
        None => format!("{areas} {text}"),
    }
}

/// A script as text, unless it is too long.
pub fn text_of(file: &std::path::Path) -> Result<String, String> {
    use std::io::Read;
    let wrong = |e: std::io::Error| format!("{}: {e}", file.display());
    let mut text = Vec::new();
    std::fs::File::open(file).map_err(wrong)?.take(LONGEST as u64 + 1).read_to_end(&mut text).map_err(wrong)?;
    if text.len() > LONGEST {
        return Err(format!("{}: a script cannot be longer than {} KB", file.display(), LONGEST >> 10));
    }
    Ok(String::from_utf8_lossy(&text).into_owned())
}

/// What a match begins with that has only this script of its map.
pub fn of_map(file: &std::path::Path) -> Result<Start, String> {
    let name = file.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    let map = Source { kind: Kind::Map, name, text: text_of(file)?, settings: Default::default() };
    Ok(Start { scripts: vec![map], ..Start::default() })
}

/// Most scripts of a match: that of the map and eight modes.
pub const MOST: usize = 9;

impl Match {
    /// Gives a match its scripts, before its first tick. They run at once until they wait.
    pub fn begin_scripts(&mut self, start: Start) -> Result<(), String> {
        if start.scripts.is_empty() {
            return Ok(());
        }
        if start.scripts.len() > MOST {
            return Err(format!("a match cannot have more than {MOST} scripts"));
        }
        let games = self.games();
        if let Some(g) = not_among(&games) {
            return Err(format!("scripts do not know {} beside other games yet", g.title()));
        }
        let mut teams: Vec<Vec<u8>> = Vec::new();
        for p in (1..=self.players()).filter(|&p| self.plays(p)) {
            match teams.iter_mut().find(|t| self.wins_with(t[0], p)) {
                Some(t) => t.push(p),
                None => teams.push(vec![p]),
            }
        }
        let Start { scripts, areas, seats, people, difficulty, seed } = start;
        let mut all = Vec::new();
        for (n, source) in (0u64..).zip(scripts) {
            let found = check::check(&source.text, &areas.keys().cloned().collect::<Vec<_>>());
            if let Some(f) = found.iter().find(|f| f.is_error) {
                return Err(format!("{}, line {}: {}", source.name, f.line, f.text));
            }
            all.push(One::new(source, seed.wrapping_add(n.wrapping_mul(0x9e37_79b9_7f4a_7c15)), &teams)?);
        }
        let shared = Shared { teams, people, areas, seats, difficulty, ..Shared::default() };
        let mut scripts = Scripts { all, shared };
        scripts.first_run(self)?;
        self.scripts = Some(Arc::new(scripts));
        Ok(())
    }

    /// The scripts of the match with their goals, clocks and scores.
    pub fn scripts(&self) -> Option<&Scripts> {
        self.scripts.as_deref()
    }

    /// What scripts said after this tick.
    pub fn script_news(&self, after: u32) -> impl Iterator<Item = &Note> {
        later(&self.script_news, after)
    }

    /// Milliseconds of the match, as its scripts count them.
    pub fn script_time(&self) -> u64 {
        u64::from(self.tick()) * u64::from(self.tick_ms())
    }

    /// What people have answered.
    pub(crate) fn take_answers(&mut self, orders: &[(u8, Order)]) {
        let Some(scripts) = &mut self.scripts else { return };
        for (player, order) in orders {
            if let Order::Answer { script, question, choice } = order {
                Arc::make_mut(scripts).answer(*player, *script, *question, *choice);
            }
        }
    }

    /// After every tick.
    pub(crate) fn run_scripts(&mut self) {
        let Some(mut scripts) = self.scripts.take() else { return };
        let now = self.script_time();
        let notes = Arc::make_mut(&mut scripts).step(self, now);
        self.scripts = Some(scripts);
        let tick = self.tick();
        add_news(&mut self.script_news, tick, notes);
    }

    /// What scripts have made the rules say (Settlers IV keeps it itself). The screens hear it, too.
    fn script_notices(&mut self) -> Said {
        let s2 = if let Part::S2(g) = &mut self.part { g.take_notes() } else { Vec::new() };
        let wl = if let Part::Wl(g) = &mut self.part { g.take_notes() } else { Vec::new() };
        let s3 = match &mut self.part {
            Part::S3(g) => g.take_notices(),
            Part::Mixed(m) => m.s3.as_mut().map(|(g, _)| g.take_notices()).unwrap_or_default(),
            _ => Vec::new(),
        };
        let tick = self.tick();
        add_news(&mut self.s3_news, tick, s3.clone());
        add_news(&mut self.s2_news, tick, s2.clone());
        add_news(&mut self.wl_news, tick, wl.clone());
        Said { s3, s2, wl }
    }
}

struct Said {
    s3: Vec<Notice>,
    s2: Vec<Note2>,
    wl: Vec<WlNote>,
}

impl One {
    fn new(source: Source, seed: u64, teams: &[Vec<u8>]) -> Result<One, String> {
        let mut lua = Lua::new();
        for gone in ["coroutine", "load", "collectgarbage"] {
            lua.set_global(gone, Value::Nil);
        }
        let mut meta = |fields: Vec<(&str, Value)>| {
            let mut t = Table::from(Vec::new());
            fields.into_iter().for_each(|(k, v)| t.set(k.into(), v));
            let v = lua.add_table(t);
            lua.keep(v.clone());
            if let Value::Table(r) = v { r } else { 0 }
        };
        let list_of = |id| Value::Object(Object { class: class::LIST, id });
        let (list, players) = (meta(vec![("__index", list_of(0))]), meta(vec![("__index", list_of(1))]));
        let (text, filled) = (meta(vec![]), meta(vec![]));
        let own = Own {
            kind: source.kind,
            name: source.name,
            settings: source.settings,
            metas: Metas { list, players, text, filled },
            dice: seed,
            next: 0,
            lines: BTreeMap::new(),
            handlers: BTreeMap::new(),
            timers: BTreeMap::new(),
            clocks: BTreeMap::new(),
            goals: BTreeMap::new(),
            scores: BTreeMap::new(),
            questions: BTreeMap::new(),
            queue: Default::default(),
            later: Vec::new(),
            log: Default::default(),
            told: Default::default(),
            said: BTreeMap::new(),
        };
        let mut one = One { lua, memory: Default::default(), own, natives: Vec::new(), steps: 0 };
        one.wake_up();
        one.lua.table_mut(text).set("__call".into(), one.natives[0].clone());
        for (i, n) in api::natives().iter().enumerate() {
            if n.rows.first().is_some_and(|r| r.of == api::Of::Global) {
                one.lua.set_global(&n.name, one.natives[i].clone());
            }
        }
        let mut listed = |all: Vec<Value>, meta| {
            let v = one.lua.add_table(all);
            if let Value::Table(t) = v {
                one.lua.table_mut(t).meta = Some(meta);
            }
            v
        };
        let mut everybody: Vec<u8> = teams.iter().flatten().copied().collect();
        everybody.sort_unstable();
        let players = listed(everybody.into_iter().map(desk::player).collect(), players);
        let teams = listed((0..teams.len() as u64).map(|t| desk::object((class::TEAM, t))).collect(), list);
        let random = match one.lua.global("math") {
            Value::Table(math) => one.lua.table(math).field("random"),
            _ => Value::Nil,
        };
        let (setting, store) = (one.lua.add_table(Vec::new()), one.lua.add_table(Vec::new()));
        let rest = [
            ("match", desk::object((class::MATCH, 0))),
            ("players", players),
            ("teams", teams),
            ("minute", 60i64.into()),
            ("setting", setting),
            ("store", store),
            ("random", random),
        ];
        rest.into_iter().for_each(|(name, v)| one.lua.set_global(name, v));
        let prelude = one.lua.compile(PRELUDE.0, PRELUDE.1.as_bytes()).map_err(|e| lines::explain(&e))?;
        one.lua.call(&mut wusel_lua::Nobody, prelude, Vec::new()).map_err(|e| lines::explain(&e))?;
        let script = one.lua.compile(&one.own.name, source.text.as_bytes()).map_err(|e| wusel_lua::written(&e.value))?;
        desk::start(&mut one.lua, &mut one.own, script, Purpose::Free, Wait::Ready(None));
        Ok(one)
    }

    /// What is not saved, or has another number in this version.
    fn wake_up(&mut self) {
        self.lua.set_memory(self.memory);
        self.lua.set_most(if self.own.kind == Kind::Map { lines::MEMORY } else { lines::MEMORY_OF_A_MODE });
        let number = |name: &str| api::natives().iter().position(|n| n.name == name).map(|n| n as u32);
        self.lua.renumber(|name| Some(number(name).unwrap_or(u32::MAX)));
        self.natives = (0u32..).zip(api::natives()).map(|(i, n)| self.lua.add(&n.name, i)).collect();
    }
}

/// For the test that writes down how all of this is stored: the kinds of everything in it.
#[cfg(test)]
pub(crate) fn trace(t: &mut serde_reflection::Tracer) {
    use state::{GoalState, Target};
    macro_rules! enums {
        ($($t:ty),* $(,)?) => { $( t.trace_simple_type::<$t>().unwrap(); )* };
    }
    enums!(
        wusel_lua::Status,
        wusel_lua::saved::Cell,
        wusel_lua::saved::One,
        wusel_lua::saved::Op,
        wusel_lua::saved::Two,
        wusel_lua::saved::Up,
        wusel_lua::Value,
        texts::Gap,
        events::EventKind,
        GoalState,
        Kind,
        Setting,
        Purpose,
        Wait,
        Target,
        Note,
    );
}

/// The scripts as they lie in savegames. Matches are copied often, so they are shared.
#[derive(Clone, Default)]
pub(crate) struct Saved(pub Option<Arc<Scripts>>);

impl Serialize for Saved {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        self.0.as_deref().serialize(s)
    }
}

impl<'de> Deserialize<'de> for Saved {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let scripts = Option::<Scripts>::deserialize(d)?;
        Ok(Saved(scripts.map(|mut s| {
            s.all.iter_mut().for_each(One::wake_up);
            Arc::new(s)
        })))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn areas_of_a_map_go_into_the_script() {
        let area = |n: u16| state::Area { at: [n, n + 1], radius: 5 };
        let all = [("hill", area(1)), ("old \"mill\"", area(7))];
        let text = |t: &str| with_areas(t, all);
        assert_eq!(with_areas("print(1)", []), "print(1)");
        assert_eq!(text("print(1)"), "map{ areas = { [\"hill\"] = { 1, 2, 5 }, [\"old \\\"mill\\\"\"] = { 7, 8, 5 } } }; print(1)");
        // the head comes first, and its own areas count
        let own = "-- mine\nmap{\n  about = 'x', areas = { hill = { 9, 9, 9 } } }\nprint(1)";
        assert_eq!(text(own), own.replace("} }\n", "} } map{ areas = { [\"old \\\"mill\\\"\"] = { 7, 8, 5 } } };\n"));
        assert!(text("map({ areas = { ['hill'] = { 9, 9, 9 } } })\nprint(1)").starts_with("map({ areas = { ['hill'] = { 9, 9, 9 } } }) map{ areas = { [\"old "));
        for t in [own, "print(area('hill'), area('old \"mill\"'))"] {
            assert_eq!(check::check(&text(t), &[]), [], "{}", text(t));
        }
        // whatever is no Lua is left to those who read it
        assert!(text("x = 'open").ends_with("x = 'open"));
    }
}
