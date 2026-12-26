// Copyright (C) 2002-2026 by the Widelands Development Team
//
// Ported from Widelands (https://github.com/widelands/widelands), commit 9746dcea8b5c
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! What Lua scripts of Widelands can do with a match: win conditions, and
//! the scripts of maps and campaigns. They run inside the rules, on every
//! machine at the same moment, and are saved with the match.
//!
//! | Here | In Widelands |
//! |---|---|
//! | [`mod@self`] | `lua_root.cc`, `lua_globals.cc`, `CmdLuaScript`, `CmdLuaCoroutine` |
//! | `people` | `lua_game.cc`, `lua_bases.cc`: players, objectives, messages |
//! | `land` | `LuaMap`, `LuaField` |
//! | `things` | `LuaMapObject` and everything that is one |
//! | `trade` | `LuaMarket`, the trades of `LuaGame` and `LuaPlayer` |
//! | `kinds` | `Lua…Description` |
//! | [`screen`] | `lua_ui.cc`: what the player of a campaign sees |
//! | [`words`] | `i18n`, but the words come in only where somebody reads them |
//!
//! What is different: `print` is kept in [`Script::said`]; `pairs` goes by the
//! order in which things were put in; the buttons of a window are not known,
//! so that a script which looks for one always finds it.

mod kinds;
mod land;
mod people;
pub mod screen;
mod sea;
mod things;
mod trade;
pub mod words;

pub use kinds::thing_name;

use crate::arena::Id;
use crate::ground::Pt;
use crate::player::News;
use crate::state::{Event, State};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use wusel_formats_wl::Files;
use wusel_lua::{Args, Error, Host, Lua, Object, Resumed, Table, Value};

pub(crate) type Result<T> = wusel_lua::Result<T>;
type Function = fn(&mut State, &mut Lua, &Args) -> Result<Vec<Value>>;

/// The classes of the objects that scripts hold.
mod class {
    pub const GAME: u32 = 0;
    pub const MAP: u32 = 1;
    pub const PLAYER: u32 = 2;
    /// By position on the map.
    pub const FIELD: u32 = 3;
    /// By [`crate::Id`].
    pub const THING: u32 = 4;
    pub const ECONOMY: u32 = 5;
    pub const OBJECTIVE: u32 = 6;
    /// Player and number.
    pub const MESSAGE: u32 = 7;
    pub const SLOT: u32 = 8;
    pub const DESCRIPTIONS: u32 = 9;
    // the kinds, by their numbers in the data
    pub const TRIBE: u32 = 10;
    pub const WARE: u32 = 11;
    pub const WORKER: u32 = 12;
    pub const BUILDING: u32 = 13;
    pub const IMMOVABLE: u32 = 14;
    pub const TERRAIN: u32 = 15;
    pub const RESOURCE: u32 = 16;
    pub const SHIP: u32 = 17;
    pub const CRITTER: u32 = 18;
}

/// Something that a script wants from the players.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Objective {
    pub name: String,
    pub title: String,
    pub text: String,
    pub visible: bool,
    pub done: bool,
}

/// How it ended for a player.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ending {
    pub player: u8,
    pub won: bool,
    pub time: u32,
    /// `key=value` for points and the like.
    pub about: String,
}

/// What a win condition counts for the statistics.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Points {
    /// In English, to be translated as a text of the win conditions.
    pub name: String,
    pub picture: String,
}

/// Texts by path, as `include` wants them: `scripting/…` of the data folder
/// and `map:scripting/…` of the map.
pub type Sources = BTreeMap<String, String>;

/// Where a script begins.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Main {
    /// A win condition; `minutes`: for those that end after a time.
    Win { path: String, minutes: u32 },
    /// The script of a map; `player`: who sits at the screen. `kept`: what
    /// earlier scenarios left, by `campaign/scenario`.
    Map { path: String, player: u8, difficulty: u32, kept: BTreeMap<String, String> },
    /// The same for several players: there is no screen that it could mean.
    Shared { path: String },
}

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Script {
    /// Gone while it runs.
    lua: Option<Box<Lua>>,
    sources: Sources,
    /// Where translations are looked for: the last one counts. With whether it
    /// is an add-on.
    domains: Vec<(String, bool)>,
    /// The name of the win condition, in English.
    pub win_condition: String,
    pub minutes: u32,
    pub campaign: bool,
    pub player: u8,
    pub difficulty: u32,
    pub objectives: Vec<Objective>,
    pub endings: Vec<Ending>,
    pub points: Option<Points>,
    /// How many of them each player had last, the first one is nobody.
    pub counted: Vec<u32>,
    /// The land that counts, sorted.
    valuable: Vec<u32>,
    /// The script does not want it.
    pub no_saving: bool,
    pub no_diplomacy: bool,
    pub no_naval_warfare: bool,
    /// It wants to leave the match.
    pub left: bool,
    pub screen: screen::Screen,
    /// The part of the story that is open, and how many there were.
    pub tale: Option<screen::Tale>,
    pub(crate) tales: u32,
    /// The view is on its way until then.
    moving: u32,
    /// The script shows something: nothing that the player does counts.
    pub hands_off: bool,
    /// What scenarios leave for later ones, by `campaign/scenario`.
    kept: BTreeMap<String, String>,
    /// Scenarios that are won.
    pub solved: Vec<String>,
    /// What went wrong.
    pub trouble: Vec<String>,
    /// What `print` wrote. Nobody sees it but who writes scripts.
    #[serde(skip)]
    pub said: Vec<String>,
    /// Properties that a script asked for and that are not there: some look
    /// this way whether they are, but it may also be something we lack.
    #[serde(skip)]
    pub missing: BTreeSet<String>,
}

const TABLES: [&[(&str, Function)]; 8] =
    [GLOBALS, people::METHODS, land::METHODS, things::METHODS, kinds::METHODS, sea::METHODS, screen::METHODS, trade::METHODS];

fn functions() -> impl Iterator<Item = &'static (&'static str, Function)> {
    TABLES.into_iter().flatten()
}

fn number_of(name: &str) -> Option<u32> {
    functions().position(|f| f.0 == name).map(|n| n as u32)
}

/// `Class.name` as a function, if there is one.
fn method(lua: &mut Lua, class: &str, name: &str) -> Option<Value> {
    let Some(n) = functions().position(|f| f.0.split_once('.') == Some((class, name))) else {
        // those that are written in Lua themselves
        let Value::Table(wl) = lua.global("wl") else { return None };
        let Value::Table(own) = lua.table(wl).field("methods") else { return None };
        return Some(lua.table(own).field(&format!("{class}.{name}"))).filter(|f| !f.is_nil());
    };
    let full = functions().nth(n)?.0;
    Some(lua.add(full, n as u32))
}

fn wrong<T>(text: impl Into<String>) -> Result<T> {
    Err(Error::new(text))
}

fn one(v: impl Into<Value>) -> Result<Vec<Value>> {
    Ok(vec![v.into()])
}

fn object(class: u32, id: u64) -> Value {
    Value::Object(Object { class, id })
}

fn list(lua: &mut Lua, items: impl IntoIterator<Item = Value>) -> Value {
    lua.add_table(items.into_iter().collect::<Vec<_>>())
}

fn table(lua: &mut Lua, items: impl IntoIterator<Item = (Value, Value)>) -> Value {
    let mut t = Table::default();
    for (k, v) in items {
        t.set(k, v);
    }
    lua.add_table(t)
}

fn int(n: impl Into<i64>) -> Value {
    Value::Int(n.into())
}

/// A list or the values of a table as texts.
fn names(lua: &Lua, v: &Value) -> Result<Vec<String>> {
    let Value::Table(t) = v else { return wrong(format!("a table was expected, not {}", v.kind())) };
    lua.table(*t).iter().map(|(_, v)| v.text().map(|t| t.to_string()).ok_or_else(|| Error::new("a table of names was expected"))).collect()
}

/// Everything that a script and what it includes can ask for.
pub fn sources(files: &Files, map: Option<&str>, main: &str) -> Sources {
    let mut out = Sources::new();
    let mut wanted = vec![main.to_string()];
    while let Some(path) = wanted.pop() {
        let place = match (path.strip_prefix("map:"), map) {
            (Some(p), Some(map)) => format!("{map}/{p}"),
            (Some(_), None) => continue,
            _ => path.clone(),
        };
        if out.contains_key(&path) {
            continue;
        }
        let Ok(text) = files.read_text(&place) else { continue };
        // (names that are put together at run time are not found this way)
        for line in text.lines().map(str::trim).filter(|l| !l.starts_with("--")) {
            for part in line.split("include").skip(1) {
                let part = part.trim_start_matches([' ', '(']);
                let quote = part.chars().next().filter(|c| matches!(c, '"' | '\''));
                if let Some(name) = quote.and_then(|q| part[1..].split(q).next()) {
                    wanted.push(name.to_string());
                }
            }
        }
        out.insert(path, text);
    }
    out
}

impl Script {
    pub fn ending(&self, player: u8) -> Option<&Ending> {
        self.endings.iter().find(|e| e.player == player)
    }

    /// Somebody won, or nobody is left who could.
    pub fn over(&self) -> bool {
        !self.endings.is_empty()
    }
}

impl State {
    pub(crate) fn script_mut(&mut self) -> &mut Script {
        self.script.get_or_insert_default()
    }

    /// Sets a script up. A win condition runs from the next moments on.
    pub fn begin_script(&mut self, sources: Sources, main: &Main) -> std::result::Result<(), String> {
        let mut lua = Box::new(Lua::new());
        let path = match main {
            Main::Win { path, .. } | Main::Map { path, .. } | Main::Shared { path } => path.clone(),
        };
        let mut script = Script { sources, ..Default::default() };
        match main {
            Main::Win { minutes, .. } => script.minutes = *minutes,
            Main::Map { player, difficulty, kept, .. } => {
                (script.campaign, script.player, script.difficulty, script.kept) = (true, *player, *difficulty, kept.clone());
            }
            Main::Shared { .. } => {}
        }
        if let Some(p) = self.players.get(usize::from(script.player)).and_then(|p| p.home) {
            (script.screen.x, script.screen.y) = self.pixel(p);
        }
        self.script = Some(Box::new(script));
        prepare(&mut lua);
        let done = match main {
            Main::Map { .. } | Main::Shared { .. } => {
                // it begins with the match, not before it
                let source = self.source(&path).map_err(|e| e.to_string())?;
                let f = lua.compile(&path, source.as_bytes()).map_err(|e| e.to_string())?;
                let t = lua.thread(f);
                let kept = lua.keep(Value::Thread(t));
                self.schedule(1, Event::Script(kept));
                Ok(())
            }
            Main::Win { .. } => self.begin_win_condition(&mut lua, &path),
        };
        self.script_mut().lua = Some(lua);
        done.map_err(|e| e.to_string())
    }

    fn begin_win_condition(&mut self, lua: &mut Lua, path: &str) -> Result<()> {
        let source = self.source(path)?;
        let f = lua.compile(path, source.as_bytes())?;
        let answer = lua.call(self, f, Vec::new())?;
        let Some(Value::Table(t)) = answer.first() else { return wrong(format!("{path} gives no win condition")) };
        let t = *t;
        if let Some(name) = lua.table(t).field("name").text() {
            self.script_mut().win_condition = name.to_string();
        }
        let init = lua.table(t).field("init");
        if !init.is_nil() {
            lua.call(self, init, Vec::new())?;
        }
        let f = lua.table(t).field("func");
        if f.is_nil() {
            return wrong(format!("{path} has nothing to do"));
        }
        let t = lua.thread(f);
        let kept = lua.keep(Value::Thread(t));
        self.schedule(100, Event::Script(kept));
        Ok(())
    }

    fn source(&self, path: &str) -> Result<String> {
        let script = self.script.as_ref().ok_or_else(|| Error::new("no script"))?;
        script.sources.get(path).cloned().ok_or_else(|| Error::new(format!("there is no script {path}")))
    }

    /// A script goes on.
    pub(crate) fn wake_script(&mut self, kept: u32) {
        let Some(mut lua) = self.script.as_mut().and_then(|s| s.lua.take()) else { return };
        if let Value::Thread(t) = lua.let_go(kept) {
            match lua.resume(self, t, Vec::new()) {
                Ok(Resumed::Waits(values)) => {
                    let at = values.first().and_then(|v| v.integer()).unwrap_or(0);
                    // (a script that never sleeps would stop the time)
                    let delay = (at - i64::from(self.time)).clamp(1, i64::from(u32::MAX)) as u32;
                    let kept = lua.keep(Value::Thread(t));
                    self.schedule(delay, Event::Script(kept));
                }
                Ok(Resumed::Over(_)) => {}
                Err(e) => self.script_fails(&e),
            }
            self.take_points(&mut lua);
        }
        lua.clean();
        self.script_mut().lua = Some(lua);
    }

    fn script_fails(&mut self, e: &Error) {
        let text = e.to_string();
        self.script_mut().trouble.push(text.clone());
        for p in 1..self.players.len() as u8 {
            if self.players[usize::from(p)].plays {
                self.tell(p, News::Text { title: words::text("widelands", "", "Coroutine"), text: text.clone(), popup: true }, None);
            }
        }
    }

    /// `hooks.custom_statistic`
    fn take_points(&mut self, lua: &mut Lua) {
        let Value::Table(hooks) = lua.global("hooks") else { return };
        let Value::Table(t) = lua.table(hooks).field("custom_statistic") else { return };
        let field = |name: &str| lua.table(t).field(name).text().map(|t| t.to_string()).unwrap_or_default();
        let points = Some(Points { name: field("name"), picture: field("pic") });
        if self.script_mut().points != points {
            self.script_mut().points = points;
        }
    }

    /// Asks the win condition for the points of everybody.
    pub(crate) fn count_points(&mut self) {
        let mut out = vec![0; self.players.len()];
        let Some(mut lua) = self.script.as_mut().filter(|s| s.points.is_some()).and_then(|s| s.lua.take()) else { return };
        if let Value::Table(hooks) = lua.global("hooks")
            && let Value::Table(t) = lua.table(hooks).field("custom_statistic")
        {
            let f = lua.table(t).field("calculator");
            for (p, n) in out.iter_mut().enumerate().skip(1) {
                if !self.players[p].plays {
                    continue;
                }
                match lua.call(self, f.clone(), vec![object(class::PLAYER, p as u64)]) {
                    Ok(v) => *n = v.first().and_then(|v| v.number()).unwrap_or(0.0).clamp(0.0, f64::from(u32::MAX)) as u32,
                    Err(e) => {
                        self.script_mut().trouble.push(e.to_string());
                        break;
                    }
                }
            }
        }
        lua.clean();
        self.script_mut().lua = Some(lua);
        self.script_mut().counted = out;
    }

    /// After loading: functions could have other numbers now.
    pub(crate) fn know_script(&mut self) {
        if let Some(lua) = self.script.as_mut().and_then(|s| s.lua.as_mut()) {
            lua.renumber(number_of);
        }
    }

    fn at(&self, v: &Value) -> Result<Pt> {
        match v {
            Value::Object(o) if o.class == class::FIELD && (o.id as usize) < self.ground.size.count() => Ok(self.ground.size.point(o.id as usize)),
            _ => wrong(format!("a field was expected, not {}", v.kind())),
        }
    }

    fn field(&self, p: Pt) -> Value {
        object(class::FIELD, self.ground.size.index(p) as u64)
    }
}

/// Everything that a script finds there.
fn prepare(lua: &mut Lua) {
    for (n, (name, _)) in functions().enumerate() {
        let f = lua.add(name, n as u32);
        match name.split_once('.') {
            None => lua.set_global(name, f),
            Some((group @ ("string" | "styles"), name)) => {
                let t = group_of(lua, group);
                lua.table_mut(t).set(name.into(), f);
            }
            Some(("wl", path)) => {
                let mut t = group_of(lua, "wl");
                let mut parts: Vec<&str> = path.split('.').collect();
                let name = parts.pop().unwrap_or_default();
                for part in parts {
                    t = match lua.table(t).field(part) {
                        Value::Table(t) => t,
                        _ => {
                            let new = lua.add_table(Table::default());
                            lua.table_mut(t).set(part.into(), new.clone());
                            let Value::Table(new) = new else { return };
                            new
                        }
                    };
                }
                lua.table_mut(t).set(name.into(), f);
            }
            Some(_) => {}
        }
    }
    let hooks = lua.add_table(Table::default());
    lua.set_global("hooks", hooks);
    let f = lua.compile("beginning", include_bytes!("prelude.lua")).expect("it compiles");
    lua.call(&mut wusel_lua::Nobody, f, Vec::new()).expect("it runs");
}

fn group_of(lua: &mut Lua, name: &str) -> u32 {
    if let Value::Table(t) = lua.global(name) {
        return t;
    }
    let t = lua.add_table(Table::default());
    lua.set_global(name, t);
    group_of(lua, name)
}

impl Host for State {
    fn call(&mut self, lua: &mut Lua, n: u32, args: Args) -> Result<Vec<Value>> {
        let f = functions().nth(n as usize).ok_or_else(|| Error::new("this function is gone"))?;
        (f.1)(self, lua, &args)
    }

    fn get(&mut self, lua: &mut Lua, object: Object, key: &Value) -> Result<Value> {
        let name = key.text().map(|t| t.to_string()).unwrap_or_default();
        let (kind, found) = match object.class {
            class::GAME => ("Game", self.game_get(lua, &name)?),
            class::MAP => ("Map", self.map_get(lua, &name)?),
            class::PLAYER | class::SLOT => ("Player", self.player_get(lua, object, &name)?),
            class::FIELD => ("Field", self.field_get(lua, object, &name)?),
            class::THING => ("MapObject", self.thing_get(lua, object, &name)?),
            class::ECONOMY => ("Economy", None),
            class::OBJECTIVE => ("Objective", self.objective_get(object, &name)?),
            class::MESSAGE => ("InboxMessage", self.message_get(object, &name)?),
            _ => ("Description", self.kind_get(lua, object, &name)?),
        };
        match found.or_else(|| method(lua, kind, &name)) {
            Some(v) => Ok(v),
            None => {
                // (as in the original: many scripts look this way what they have)
                self.script_mut().missing.insert(format!("{kind}.{name}"));
                Ok(Value::Nil)
            }
        }
    }

    fn set(&mut self, lua: &mut Lua, object: Object, key: &Value, value: Value) -> Result<()> {
        let name = key.text().map(|t| t.to_string()).unwrap_or_default();
        let known = match object.class {
            class::GAME => self.game_set(&name, &value)?,
            class::MAP => self.map_set(&name, &value)?,
            class::PLAYER => self.player_set(object, &name, &value)?,
            class::FIELD => self.field_set(object, &name, &value)?,
            class::THING => self.thing_set(lua, object, &name, &value)?,
            class::OBJECTIVE => self.objective_set(object, &name, &value)?,
            class::MESSAGE => name == "status",
            _ => false,
        };
        if known { Ok(()) } else { wrong(format!("{name} of {} cannot be changed", self.name(object))) }
    }

    fn name(&mut self, object: Object) -> String {
        match object.class {
            class::GAME => "Game".into(),
            class::MAP => "Map".into(),
            class::PLAYER => format!("Player({})", object.id),
            class::FIELD => {
                let p = self.ground.size.point(object.id as usize);
                format!("Field({},{})", p.x, p.y)
            }
            class::THING => match Id::unpacked(object.id) {
                id if self.things.get(id).is_some() => format!("{}({})", self.type_of(id), id.number),
                _ => "nothing (it is gone)".into(),
            },
            class::OBJECTIVE => "Objective".into(),
            class::ECONOMY => "Economy".into(),
            class::DESCRIPTIONS => "Descriptions".into(),
            _ => self.kind_name(object).unwrap_or_default(),
        }
    }

    fn print(&mut self, line: &str) {
        let said = &mut self.script_mut().said;
        if said.len() < 100_000 {
            said.push(line.to_string());
        }
    }

    fn random(&mut self) -> u32 {
        self.rng.rand(u32::MAX)
    }
}

// ---------------------------------------------------------------- functions

const GLOBALS: &[(&str, Function)] = &[
    ("_", |s, _, a| one(s.translated("", &a.text(0)?.to_string()))),
    ("pgettext", |s, _, a| one(s.translated(&a.text(0)?.to_string(), &a.text(1)?.to_string()))),
    ("ngettext", |s, _, a| s.counted("", a, 0)),
    ("npgettext", |s, _, a| s.counted(&a.text(0)?.to_string(), a, 1)),
    ("push_textdomain", |s, _, a| {
        let domain = (a.text(0)?.to_string(), a.get(1).truthy());
        s.script_mut().domains.push(domain);
        Ok(Vec::new())
    }),
    ("pop_textdomain", |s, _, _| {
        s.script_mut().domains.pop();
        Ok(Vec::new())
    }),
    ("include", |s, lua, a| {
        let path = a.text(0)?.to_string();
        let source = s.source(&path)?;
        let f = lua.compile(&path, source.as_bytes())?;
        lua.call(s, f, Vec::new())
    }),
    ("get_build_id", |_, _, _| one("1.4~git")),
    ("ticks", |s, _, _| one(int(s.time))),
    ("play_sound", |_, _, _| Ok(Vec::new())),
    ("string.bformat", |_, _, a| one(words::format(&a.text(0)?.to_string(), &values(a)?, true).map_err(Error::new)?)),
    ("string.marked", |_, _, a| one(words::format(&a.text(0)?.to_string(), &values(a)?, false).map_err(Error::new)?)),
    ("styles.get_size", |_, _, a| one(int(size_of(&a.text(0)?.to_string())))),
    ("wl.Game", |_, _, _| one(object(class::GAME, 0))),
    ("wl.leave", |s, _, _| {
        s.script_mut().left = true;
        Ok(Vec::new())
    }),
    ("wl.Descriptions", |_, _, _| one(object(class::DESCRIPTIONS, 0))),
    ("wl.game.report_result", |s, _, a| {
        let Value::Object(o) = a.get(0) else { return wrong("a player was expected") };
        let about = if a.get(2).is_nil() { String::new() } else { a.text(2)?.to_string() };
        let ending = Ending { player: o.id as u8, won: a.number(1)? > 0.0, time: s.time, about };
        s.end_for(ending);
        Ok(Vec::new())
    }),
    ("Game.launch_coroutine", |s, lua, a| {
        let co = a.get(1).clone();
        if !matches!(co, Value::Thread(_)) {
            return wrong("a coroutine was expected");
        }
        let at = a.integer_or(2, i64::from(s.time))?;
        let kept = lua.keep(co);
        s.schedule((at - i64::from(s.time)).clamp(0, i64::from(u32::MAX)) as u32, Event::Script(kept));
        Ok(Vec::new())
    }),
    ("Game.save", |_, _, _| Ok(Vec::new())),
];

/// Those of the default template.
fn size_of(name: &str) -> i64 {
    match name {
        "fs_text_space_before_inline_header" | "wui_text_space_before_inline_header" | "win_condition_message_gap" => 8,
        "wui_space_before_immovable_icon" => 14,
        "help_terrain_tree_header_space_before" => 12,
        "help_terrain_tree_header_space_after" => 3,
        "editor_tooltip_icon_gap" => 2,
        "campaign_message_box_default_h" => 400,
        "campaign_message_box_default_w" => 450,
        "campaign_message_box_top_pos_y" => 25,
        "campaign_message_box_size_step" => 50,
        "campaign_message_box_h_min" => 150,
        "campaign_message_box_h_max" => 600,
        "campaign_message_box_w_min" => 200,
        "campaign_message_box_w_max" => 500,
        "campaign_fri02_poem_indent" => 10,
        "map_plateau_message_pos_y" => 1,
        _ => 6,
    }
}

fn values(a: &Args) -> Result<Vec<words::Value>> {
    let value = |v: &Value| match v {
        Value::Int(n) => Ok(words::Value::Int(*n)),
        Value::Num(n) => Ok(words::Value::Num(*n)),
        Value::Nil | Value::Bool(_) | Value::Text(_) => Ok(words::Value::Text(wusel_lua::written(v))),
        _ => wrong(format!("a text cannot hold {}", v.kind())),
    };
    a.0.iter().skip(1).map(value).collect()
}

impl State {
    fn domain(&self) -> String {
        self.script.as_ref().and_then(|s| s.domains.last()).map(|d| d.0.clone()).unwrap_or_default()
    }

    fn translated(&self, context: &str, english: &str) -> String {
        // (it has been done already)
        if words::has_marks(english) { english.into() } else { words::text(&self.domain(), context, english) }
    }

    fn counted(&self, context: &str, a: &Args, from: usize) -> Result<Vec<Value>> {
        let n = a.integer(from + 2)?;
        if n < 0 {
            return wrong("no text for a number below zero");
        }
        one(words::count(&self.domain(), context, &a.text(from)?.to_string(), &a.text(from + 1)?.to_string(), n.min(i64::from(u32::MAX)) as u32))
    }

    /// The first time counts, and nothing if a script of the engine decides.
    pub(crate) fn end_for(&mut self, ending: Ending) {
        if !self.script_decides && self.script_mut().ending(ending.player).is_none() {
            self.script_mut().endings.push(ending);
        }
    }

    fn game_get(&mut self, lua: &mut Lua, name: &str) -> Result<Option<Value>> {
        match name {
            "trades" => return Ok(Some(self.trade_list(lua))),
            "trade_extension_proposals" => return Ok(Some(self.extension_list(lua))),
            _ => {}
        }
        let script = self.script_mut();
        Ok(Some(match name {
            "time" | "last_save_gametime" | "last_save_time" => int(if name == "time" { self.time } else { 0 }),
            "real_speed" | "desired_speed" => int(script.screen.speed),
            "allow_saving" => (!script.no_saving).into(),
            "type" => if script.campaign { "singleplayer" } else { "undefined" }.into(),
            "interactive_player" => int(script.player),
            "scenario_difficulty" => int(script.difficulty),
            "win_condition" => script.win_condition.clone().into(),
            "win_condition_duration" => int(script.minutes),
            "allow_diplomacy" => (!script.no_diplomacy).into(),
            "allow_naval_warfare" => (!script.no_naval_warfare).into(),
            "map" => object(class::MAP, 0),
            "players" => {
                let all: Vec<Value> = (1..self.players.len()).filter(|p| self.players[*p].plays).map(|p| object(class::PLAYER, p as u64)).collect();
                list(lua, all)
            }
            _ => return Ok(None),
        }))
    }

    fn game_set(&mut self, name: &str, v: &Value) -> Result<bool> {
        let script = self.script_mut();
        match name {
            "desired_speed" => {
                script.screen.speed = v.number().unwrap_or(1000.0).clamp(0.0, 1e6) as u32;
                let wish = screen::Wish::Speed(script.screen.speed);
                self.note(crate::state::Note::Wish(wish));
            }
            "allow_saving" => script.no_saving = !v.truthy(),
            "allow_diplomacy" => script.no_diplomacy = !v.truthy(),
            "allow_naval_warfare" => script.no_naval_warfare = !v.truthy(),
            _ => return Ok(false),
        }
        Ok(true)
    }

    /// The names of all scripts that are there, for tests.
    pub fn script_names(&self) -> BTreeSet<String> {
        self.script.iter().flat_map(|s| s.sources.keys().cloned()).collect()
    }
}
