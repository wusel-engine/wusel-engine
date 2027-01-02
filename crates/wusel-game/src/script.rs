//! Map scripts: script source per game, the Lua state's life cycle, the
//! event model and tick dispatch, victory/defeat and the start resources of
//! empty maps. The engine functions are in `script_api.rs`; the interpreter
//! is the `wusel-script` crate.
//!
//! The whole Lua state is part of [`Game`] (serde): savegames and
//! multiplayer snapshots restore it exactly, so nothing is re-executed after
//! loading (deliberate deviation from the original, which keeps only
//! `Vars.Save1..9` and the event lists and re-runs the script text — that
//! would draw from the shared RNG again and desync a resynced peer).
//!
//! Results for the rest of the game: the military state's per-player lost
//! flag (`Game::defeated`) and winning alliance (`Game::winner`, 0 = nobody)
//! — scripts and the default victory check are the only writers — and the
//! `outbox` of messages/effects for the client.

use crate::entity::{Id, Kind, PileRole};
use crate::game::Game;
use crate::grid::{Pos, Spiral};
use crate::ids::house;
use crate::start_goods::Least;
use crate::world::{flag, ground};
use wusel_formats::map::MapFile;
use wusel_script::{Host, Lua, LuaError, Value};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

/// Event ids.
pub mod event {
    pub const FIRST_TICK_OF_NEW_GAME: u8 = 1;
    pub const FIRST_TICK_OF_NEW_OR_LOADED_GAME: u8 = 2;
    pub const VICTORY_CONDITION_CHECK: u8 = 3;
    pub const TICK: u8 = 4;
    pub const FIVE_TICKS: u8 = 5;
    pub const SPACE: u8 = 7;
    pub const DRAG_BUILDING: u8 = 8;
    pub const WARRIOR_SENT: u8 = 9;
    pub const CRUSH_BUILDING: u8 = 10;
    pub const BUILD_PRIO: u8 = 11;
    pub const WORK_STATUS: u8 = 12;
    pub const WORK_AREA: u8 = 13;
    pub const SHOW_WORK_AREA: u8 = 14;
    pub const ZOOM_FACTOR_CHANGED: u8 = 15;
    pub const COMMAND: u8 = 16;
    pub const GOODARRIVE: u8 = 17;
    pub const SETTLER_CHANGE_TYPE: u8 = 18;
    pub const MENUCLICK: u8 = 19;
    pub const CREATE_FOUNDATION_CART: u8 = 20;
    pub const PRODUCTION: u8 = 21;
    pub const MAGIC_SPELL_CAST: u8 = 22;
    /// Lists 0..22.
    pub const LISTS: usize = 23;
}

/// Free entry of an event list.
const FREE: u8 = 255;
/// Max registered functions / entries per event list.
const MAX_FUNCS: usize = 64;

/// One player slot of the game (lobby result).
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Slot {
    /// Alliance id; 0 = the slot does not take part ("not used").
    pub team: u8,
    /// Player type: 0 closed, 1 human, 2 computer (easy), 3 computer (hard),
    /// [`Slot::GUEST`], [`Slot::PLAIN`].
    pub kind: u8,
}

impl Slot {
    /// Plays another game on the same map ([`guests`](crate::guests)).
    pub const GUEST: u8 = 4;
    /// A computer player that begins with what a person begins with.
    pub const PLAIN: u8 = 5;

    /// What the scripts for the start give it: 0 like a person, 1 like an easy computer player, 2 like a hard one.
    pub fn more_at_start(self) -> u8 {
        if matches!(self.kind, 2 | 3) { self.kind - 1 } else { 0 }
    }

    pub fn is_computer(self) -> bool {
        matches!(self.kind, 2 | 3 | Slot::PLAIN)
    }
}

/// Game set-up the scripts see (mode, difficulty, slots, script text).
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct GameSetup {
    /// Per player 1..N (index 0 = player 1).
    pub slots: Vec<Slot>,
    /// Lobby tribe per player for map slots with a free tribe choice.
    #[serde(default)]
    pub tribes: Vec<u8>,
    /// Campaign difficulty: 0 easy, 1 hard.
    pub difficulty: u8,
    /// Game mode (3 = economy mode, 5 = no winner handling).
    pub mode: u8,
    pub campaign: bool,
    pub tutorial: bool,
    /// Start resources 1 few, 2 medium, 3 many.
    pub start_resources: u8,
    /// The seven goods of an economy-mode game.
    pub economy_goods: [u8; 7],
    /// Name of the script (error messages) and its text.
    pub script_name: String,
    pub script: Option<Vec<u8>>,
    /// The players' names on the map (mostly empty).
    #[serde(default)]
    pub names: Vec<String>,
    /// `Tweaks::united_scripts`: the script is read before the match gets its options.
    #[serde(default)]
    pub united: bool,
    /// `Tweaks::dark_full`: the start is made before the match gets its options.
    #[serde(default)]
    pub dark_full: bool,
    /// Not kept: a script that asks for it has it in its own state from the beginning on.
    #[serde(skip)]
    pub began: Began,
}

/// What a match knows of those who began it, the same on every machine.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Began {
    /// The tag of the host's language (`de`).
    pub language: String,
    /// Player 1 and so on; empty: nobody in particular.
    pub names: Vec<String>,
    /// What the host's clock showed, in seconds since the beginning of 1970; 0: nobody knows.
    pub clock: i64,
}

/// Read `Script/<rel>` from the game directory, case-insensitively per
/// path component.
pub fn read_script_file(game_dir: &Path, rel: &str) -> Option<Vec<u8>> {
    let mut p = wusel_formats::text::find_ci(game_dir, "Script")?;
    for part in rel.split(['/', '\\']).filter(|s| !s.is_empty()) {
        p = wusel_formats::text::find_ci(&p, part)?;
    }
    std::fs::read(p).ok()
}

/// Chunk-16 text of a map (without the NUL), `None` if shorter than 4.
fn embedded_script(map: &MapFile) -> Option<Vec<u8>> {
    let c = map.chunk(16)?;
    let mut d = map.unpack(c).ok()?;
    if let Some(z) = d.iter().position(|&b| b == 0) {
        d.truncate(z);
    }
    (d.len() >= 4).then_some(d)
}

/// `$dir\$` redirect of a chunk-16 script: the sub-directory.
fn redirect(text: &[u8]) -> Option<String> {
    let t = String::from_utf8_lossy(text);
    let t = t.trim();
    let inner = t.strip_prefix('$')?.strip_suffix('$')?;
    if inner.len() >= 64 {
        return Some(String::new());
    }
    let mut d = inner.replace('\\', "/");
    // `Surrounded.map` lacks the trailing backslash; add it.
    if !d.is_empty() && !d.ends_with('/') {
        d.push('/');
    }
    Some(d)
}

/// Goods only some tribes make or need: no goods of an economic contest.
const OF_SOME_TRIBES: [u8; 18] = [0, 1, 2, 5, 6, 13, 17, 19, 23, 26, 30, 35, 37, 38, 39, 40, 41, 42];

impl GameSetup {
    /// Draws the seven goods an economic contest is about, each once and
    /// known to every tribe.
    pub fn draw_economy_goods(&mut self, seed: u32) {
        let mut rng = crate::rng::Rand16::new(seed);
        // (the engine's own tribes have goods of their own after these)
        let count = crate::ids::good::ORIGINAL as u32;
        for i in 0..self.economy_goods.len() {
            let good = loop {
                let g = rng.modulo(count) as u8;
                if !OF_SOME_TRIBES.contains(&g) && !self.economy_goods[..i].contains(&g) {
                    break g;
                }
            };
            self.economy_goods[i] = good;
        }
    }

    /// Set-up from the map alone: slots from team setup 0 (chunk 3), the
    /// embedded script (campaign maps and redirects need the map path, see
    /// [`GameSetup::for_map_path`]).
    pub fn from_map(map: &MapFile) -> GameSetup {
        let n = map.players().map(|p| p.len()).unwrap_or(0);
        let general = map.general().ok();
        let setup0 = map
            .chunks
            .iter()
            .find(|c| c.kind == 3 && c.subtype == 0)
            .and_then(|c| map.unpack(c).ok());
        let slots = (0..n)
            .map(|i| {
                let (team, control) = match &setup0 {
                    Some(d) if d.len() > 0x22 + 2 * i => (d[0x21 + 2 * i], d[0x22 + 2 * i]),
                    _ => (i as u8, 1),
                };
                let team = if team as usize > n.max(8) { 0 } else { team };
                let kind = if i > 0 && control == 2 { 2 } else { 1 };
                Slot {
                    team: team + 1,
                    kind,
                }
            })
            .collect();
        let campaign_marker = map.chunk(65).is_some();
        let text = embedded_script(map);
        let script = match &text {
            Some(t) if redirect(t).is_none() && !campaign_marker => Some(t.clone()),
            _ => None,
        };
        GameSetup {
            slots,
            tribes: Vec::new(),
            difficulty: 0,
            mode: 0,
            campaign: campaign_marker,
            tutorial: false,
            start_resources: general.map_or(2, |g| g.start_resources.clamp(1, 3) as u8),
            economy_goods: [0; 7],
            script_name: "map script".into(),
            script,
            names: map.players().map(|p| p.into_iter().map(|p| p.name).collect()).unwrap_or_default(),
            united: false,
            dark_full: false,
            began: Began::default(),
        }
    }

    /// Set-up for a map file: also resolves external scripts (campaign and
    /// tutorial games, `$dir\$` redirects) from `Script/`.
    pub fn for_map_path(map: &MapFile, path: &Path, game_dir: &Path) -> GameSetup {
        let mut s = GameSetup::from_map(map);
        let dir = path
            .parent()
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().to_ascii_lowercase())
            .unwrap_or_default();
        s.campaign |= dir == "campaign";
        s.tutorial = dir == "tutorial";
        let stem = path
            .file_stem()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        let sub = embedded_script(map).and_then(|t| redirect(&t));
        if s.campaign || s.tutorial || sub.is_some() {
            let rel = format!("{}{stem}.txt", sub.unwrap_or_default());
            s.script = read_script_file(game_dir, &rel);
            s.script_name = format!("Script/{rel}");
            if s.script.is_none() {
                log::warn!("map script Script/{rel} not found");
            }
        } else if !stem.is_empty() {
            s.script_name = format!("{stem}.map");
        }
        s
    }
}

/// What scripts tell the player or the client (not simulation state).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum ScriptOutput {
    /// `Game.ShowText`: text name, map position.
    Text {
        name: String,
        x: i32,
        y: i32,
    },
    /// `dbg.stm`: literal text.
    Literal(String),
    /// `Tutorial.ShowText`: text name, line 0/1.
    TutorialText {
        name: String,
        line: i32,
    },
    /// Countdown to game second `n` (0 = normal clock).
    Clock(i32),
    PlayerLost(u8),
    TeamWon {
        team: u8,
        win: Option<String>,
        lose: Option<String>,
    },
    ScreenPos(i32, i32),
    Effect {
        effect: i32,
        sound: i32,
        x: i32,
        y: i32,
        delay: i32,
    },
    Sound(i32),
    Marker(Option<(i32, i32)>),
    WorldCursor(Option<(i32, i32)>),
    Zoom(i32),
    PressButton(i32, i32),
    /// Control mask: `None` = all enabled, else only these.
    EnableOnly(Option<Vec<i32>>),
    EnableControls(Vec<i32>),
    SelectNextBuilding(i32),
    RevealMap(bool),
    ResetFog,
    Exit,
    Error(String),
    /// A line of a script's own with a picture beside it.
    Message(Told),
    /// A place that is shown on the land and on the small map for some seconds; `to`: players,
    /// nobody named = everybody.
    Point {
        x: i32,
        y: i32,
        seconds: i32,
        to: Vec<u8>,
    },
}

/// See [`ScriptOutput::Message`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Told {
    pub text: String,
    /// The original's number of the picture.
    pub icon: i32,
    pub seconds: i32,
    pub place: Option<(i32, i32)>,
    /// Players; nobody named = everybody.
    pub to: Vec<u8>,
}

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct ScriptState {
    pub setup: GameSetup,
    /// The interpreter (taken out while a call runs).
    pub lua: Option<Box<Lua>>,
    /// Event request lists 0..22: indices into the registered functions
    /// (`Lua::registry`), 255 = free entry.
    pub events: Vec<Vec<u8>>,
    /// `reg_func` is accepted only while `register_functions` runs.
    pub registering: bool,
    /// The first script update of the new game happened.
    pub started: bool,
    /// Just loaded from a savegame: the next update sends event 2 (not
    /// serialised, so a loaded state hashes like the saved one).
    #[serde(skip)]
    pub just_loaded: bool,
    /// `Tutorial.Exit()` was called.
    pub exit_requested: bool,
    /// `Game.DisableLastNPlayersInStatistic`.
    pub hidden_in_statistic: u8,
    /// AI tuning variables set by scripts: (player, name) → per difficulty.
    pub ai_vars: BTreeMap<(u8, String), [i32; 3]>,
    /// Computer players switched off by scripts (per player id).
    pub ai_off: Vec<bool>,
    pub allies_dont_reveal_fog: bool,
    pub land_explored_check: bool,
    /// Events raised while the interpreter was busy (sent afterwards).
    pub pending: Vec<(u8, Vec<i32>)>,
    /// What the script wants to know of the screens (`screen.rs`).
    pub asked: Vec<crate::screen::Asked>,
    /// What a lesson has on the screen (`screen.rs`).
    pub lesson: crate::screen::Lesson,
    /// Messages for the client; drained by it.
    #[serde(skip)]
    pub outbox: Vec<ScriptOutput>,
    /// What it has set for the rest of the match, as the rules read it (it lies in `lua`).
    #[serde(skip)]
    pub kept: crate::script_api::su::Kept,
    /// Script errors (also logged).
    #[serde(skip)]
    pub errors: Vec<String>,
    /// The local player (differs per machine; 0 = player 1).
    #[serde(skip)]
    pub local_player: u8,
}

impl ScriptState {
    pub fn new(setup: GameSetup) -> ScriptState {
        let mut lua = Lua::new();
        crate::script_api::install(&mut lua);
        ScriptState {
            // room for player numbers up to 8 in every match, as scripts may use them
            ai_off: vec![false; setup.slots.len().max(8) + 1],
            setup,
            lua: Some(Box::new(lua)),
            events: vec![Vec::new(); event::LISTS],
            ..Default::default()
        }
    }

    pub fn local_player(&self) -> u8 {
        self.local_player.max(1)
    }

    /// Whether a lesson goes on now if somebody asks for it. The scripts of all twelve hold that in
    /// a variable of their own, and hear nothing while a house is being built, for example.
    pub fn lesson_listens(&self) -> bool {
        !self.lua.as_ref().is_some_and(|l| matches!(l.get_global("gSpaceOk"), Value::Num(n) if n == 0.0))
    }

    /// Number of player slots N.
    pub fn players(&self) -> u8 {
        self.setup.slots.len() as u8
    }

    /// Alliance of player p from the set-up (0 = not used); the game's
    /// current alliances are `Game::alliance`.
    pub fn team(&self, p: i32) -> u8 {
        if p < 1 {
            return 0;
        }
        self.setup.slots.get(p as usize - 1).map_or(0, |s| s.team)
    }

    /// Player 1..N taking part in the game.
    pub fn used(&self, p: i32) -> bool {
        self.team(p) > 0
    }

    pub fn is_computer(&self, p: i32) -> bool {
        p >= 1
            && self
                .setup
                .slots
                .get(p as usize - 1)
                .is_some_and(|s| s.is_computer())
    }

    fn report(&mut self, e: &LuaError) {
        log::warn!("script error: {e}");
        if self.errors.len() < 200 {
            self.errors.push(e.to_string());
        }
        self.outbox.push(ScriptOutput::Error(e.msg.clone()));
    }

    /// Append `f` to event `ev`.
    pub(crate) fn request(&mut self, f: u8, ev: usize) {
        let list = &mut self.events[ev];
        if list.contains(&f) {
            return;
        }
        if let Some(slot) = list.iter_mut().find(|e| **e == FREE) {
            *slot = f;
        } else if list.len() < MAX_FUNCS {
            list.push(f);
        }
    }

    pub(crate) fn unrequest(&mut self, f: u8, ev: usize) {
        let list = &mut self.events[ev];
        for e in list.iter_mut() {
            if *e == f {
                *e = FREE;
            }
        }
        while list.last() == Some(&FREE) {
            list.pop();
        }
    }
}

/// The host side of script calls: dispatches `Value::Host(id)` to the API.
pub(crate) struct ScriptHost<'a> {
    pub g: &'a mut Game,
}

impl Host for ScriptHost<'_> {
    fn call(&mut self, lua: &mut Lua, id: u32, args: &[Value]) -> Result<Vec<Value>, String> {
        crate::script_api::call(self.g, lua, id, args)
    }
}

impl Game {
    /// Run `f` with the interpreter; `None` if it is busy (re-entrant call).
    fn with_lua<R>(&mut self, f: impl FnOnce(&mut Lua, &mut ScriptHost) -> R) -> Option<R> {
        let mut lua = self.script.lua.take()?;
        let r = f(&mut lua, &mut ScriptHost { g: self });
        lua.maybe_collect(&[]);
        for line in lua.output.drain(..) {
            log::info!("script: {line}");
        }
        self.script.lua = Some(lua);
        if !self.script.pending.is_empty() {
            for (ev, args) in std::mem::take(&mut self.script.pending) {
                self.script_event(ev, &args);
            }
        }
        Some(r)
    }

    /// Execute the script text once (top-level statements).
    fn script_exec_text(&mut self) {
        let Some(text) = self.script.setup.script.clone() else {
            return;
        };
        let name = self.script.setup.script_name.clone();
        if let Some(Err(e)) = self.with_lua(|l, h| l.exec(h, &name, &text)) {
            self.script.report(&e);
        }
    }

    /// Call a global function if it exists; errors are reported.
    fn script_call_global(&mut self, name: &str, args: Vec<Value>) {
        if let Some(Err(e)) = self.with_lua(|l, h| l.call_global(h, name, args)) {
            self.script.report(&e);
        }
    }

    /// New game, step 4 of (after the map's objects): execute the
    /// script text, then clear all event requests.
    pub(crate) fn script_load_map(&mut self) {
        if self.script.setup.united && self.script.setup.script.as_deref().is_some_and(crate::script_api::su::is_wanted) {
            if let Some(l) = self.script.lua.as_mut() {
                crate::script_api::su::install(l, &self.script.setup.began);
            }
        }
        self.script_exec_text();
        for l in &mut self.script.events {
            l.clear();
        }
    }

    /// Step 6: start resources for every non-closed slot of an empty map,
    /// or for those who begin elsewhere than the map says.
    pub(crate) fn script_start_resources(&mut self, who: impl Fn(usize) -> bool) {
        if !(0..self.script.setup.slots.len()).any(&who) {
            return;
        }
        if let Some(least) = Least::of(self.script.setup.start_resources) {
            for i in (0..self.script.setup.slots.len()).filter(|&i| who(i)) {
                let kind = self.script.setup.slots[i].kind;
                let p = i as u8 + 1;
                if matches!(kind, 1 | Slot::PLAIN) && !self.dark_playable(p) {
                    self.least_start(p, least);
                }
            }
        }
        let Some(src) = self
            .rules
            .as_ref()
            .and_then(|r| r.start_resources_script.clone())
        else {
            log::warn!("Script/Internal/StartResources.txt not available: no start resources");
            self.rebuild_tiling();
            return;
        };
        // (computer players have few goods at the two smallest starts)
        let least = Least::of(self.script.setup.start_resources).is_some();
        let func = match self.script.setup.start_resources {
            1 | 4 | 5 => "CreateStartResourcesFew",
            3 => "CreateStartResourcesMany",
            _ => "CreateStartResourcesMedium",
        };
        for i in 0..self.script.setup.slots.len() {
            let slot = self.script.setup.slots[i];
            // (whoever plays the Dark Tribe gets other things: `start_dark_players`)
            if slot.kind == 0 || slot.kind == Slot::GUEST || !who(i) || self.dark_playable(i as u8 + 1) || (least && matches!(slot.kind, 1 | Slot::PLAIN)) {
                continue;
            }
            let p = i as u8 + 1;
            let start = self.players[i].start;
            let ai = slot.more_at_start();
            let r = self.with_lua(|l, h| {
                l.exec(h, "Script/Internal/StartResources.txt", &src)?;
                l.call_global(
                    h,
                    func,
                    vec![
                        Value::Num(start.x as f64),
                        Value::Num(start.y as f64),
                        Value::Num(p as f64),
                        Value::Num(ai as f64),
                    ],
                )
            });
            if let Some(Err(e)) = r {
                self.script.report(&e);
            }
        }
        self.rebuild_tiling();
    }

    /// Step 8: execute the script a second time, `register_functions()`,
    /// then `new_game()`.
    pub(crate) fn script_start(&mut self) {
        if self.script.setup.script.is_none() {
            return;
        }
        self.script_exec_text();
        self.script.registering = true;
        self.script_call_global("register_functions", Vec::new());
        self.script.registering = false;
        self.script_call_global("new_game", Vec::new());
    }

    /// Call after loading a savegame: the next update sends
    /// `FIRST_TICK_OF_NEW_OR_LOADED_GAME` (not for multiplayer resyncs).
    pub fn script_loaded_from_save(&mut self) {
        self.script.just_loaded = true;
    }

    /// A line that a player gives to the script of the map (the cheats of the original).
    /// "The local player" is this one on every machine.
    pub fn run_line(&mut self, player: u8, line: &str) {
        let here = std::mem::replace(&mut self.script.local_player, player);
        if let Some(Err(e)) = self.with_lua(|l, h| l.exec(h, "line", line.as_bytes())) {
            self.script.report(&e);
        }
        self.script.local_player = here;
    }

    /// Send event `ev` with integer arguments to its callbacks.
    pub fn script_event(&mut self, ev: u8, args: &[i32]) {
        let e = ev as usize;
        if e >= event::LISTS || self.script.events[e].is_empty() {
            return;
        }
        if self.script.lua.is_none() {
            self.script.pending.push((ev, args.to_vec()));
            return;
        }
        let n = self.script.events[e].len();
        let vals: Vec<Value> = args.iter().map(|&a| Value::Num(a as f64)).collect();
        for i in 0..n {
            let Some(&idx) = self.script.events[e].get(i) else {
                break;
            };
            if idx == FREE {
                continue;
            }
            let vals = vals.clone();
            let r = self.with_lua(|l, h| {
                let f = l.registry.get(idx as usize).cloned().unwrap_or_default();
                l.call(h, &f, vals)
            });
            if let Some(Err(e)) = r {
                self.script.report(&e);
            }
        }
    }

    /// Script update, step 4 of the tick.
    pub fn script_update(&mut self) {
        let t = self.tick;
        // Bounded if the client does not drain it.
        if self.script.outbox.len() > 4096 {
            self.script.outbox.drain(..2048);
        }
        if !self.script.started {
            self.script.started = true;
            self.script.just_loaded = false;
            self.script_event(event::FIRST_TICK_OF_NEW_GAME, &[]);
            self.script_event(event::FIRST_TICK_OF_NEW_OR_LOADED_GAME, &[]);
        } else if self.script.just_loaded {
            self.script.just_loaded = false;
            self.script_event(event::FIRST_TICK_OF_NEW_OR_LOADED_GAME, &[]);
        }
        self.tend_mission();
        self.script_event(event::TICK, &[]);
        if t.is_multiple_of(5) {
            self.script_event(event::FIVE_TICKS, &[]);
        }
        if t.is_multiple_of(8) && t > 140 && self.mil.winner.is_none() && !self.tweaks.script_decides {
            if self.script.setup.mode == 3 {
                self.economy_victory_check();
            } else if !self.script.events[event::VICTORY_CONDITION_CHECK as usize].is_empty() {
                self.script_event(event::VICTORY_CONDITION_CHECK, &[]);
            } else if self.asks_by_itself() {
                self.script_call_global("VictoryConditionCheck", Vec::new());
            } else {
                self.default_victory_check();
            }
        } else if t.is_multiple_of(8) && self.mil.winner.is_some() && self.tweaks.agreed.town_rests() && !self.tweaks.script_decides {
            self.lost_later();
        }
    }

    /// Who loses the last tower after the match was decided (it goes on for whoever watches):
    /// the original doesn't look at it any more, but then his town would never come to rest.
    fn lost_later(&mut self) {
        if !self.script.events[event::VICTORY_CONDITION_CHECK as usize].is_empty() {
            return;
        }
        for p in (1..=self.script.players() as i32).filter(|&p| Some(self.alliance(p as u8)) != self.mil.winner).collect::<Vec<_>>() {
            self.default_player_lost_check(p);
        }
    }

    /// Game time in whole seconds.
    pub fn game_seconds(&self) -> i64 {
        crate::game::BEAT.seconds(self.tick) as i64
    }

    // ---- victory and defeat ----

    /// Copy the set-up's alliances to the military state (used slots).
    pub(crate) fn script_init_alliances(&mut self) {
        for (i, slot) in self.script.setup.slots.iter().enumerate() {
            if slot.team > 0 {
                if let Some(mp) = self.mil.players.get_mut(i) {
                    mp.alliance = slot.team;
                }
            }
        }
    }

    /// p is a used player whose lost flag is set.
    pub fn has_lost(&self, p: i32) -> bool {
        self.script.used(p) && self.defeated(p as u8)
    }

    /// Mark p lost (if used and not lost yet) and post *player lost*.
    pub fn mark_player_lost(&mut self, p: i32) {
        if !self.script.used(p) || self.has_lost(p) {
            return;
        }
        let Some(mp) = self.mil_player(p as u8) else {
            return;
        };
        mp.lost = true;
        self.happens(crate::happened::Happened::PlayerLost { player: p as u8 });
        self.mil
            .events
            .push(crate::military::MilEvent::Lost { player: p as u8 });
        if let Some(v) = self.script.ai_off.get_mut(p as usize) {
            *v = true;
        }
        self.script.outbox.push(ScriptOutput::PlayerLost(p as u8));
        // All its buildings except towers and the castle stop as if he had switched them off
        // himself: carriers on their way there put down what they have, sites let their people go.
        let stops = |e: &crate::entity::Entity| {
            e.alive && e.owner == p as u8 && matches!(&e.kind, Kind::Building(b) if b.working && !crate::military::bt::is_tower(b.btype))
        };
        let houses: Vec<crate::entity::Id> = self.entities.of(p as u8).filter(|e| stops(e)).map(|e| e.id).collect();
        for id in houses {
            self.set_working(id, false);
        }
    }

    /// Post *team won* (team = alliance, 0 = nobody); ignored once a team
    /// has won and in mode 5.
    pub fn team_won(&mut self, team: u8, win: Option<String>, lose: Option<String>) {
        if self.mil.winner.is_some() || self.script.setup.mode == 5 {
            return;
        }
        self.mil.winner = Some(team);
        self.mission_won(team);
        self.mil
            .events
            .push(crate::military::MilEvent::Won { alliance: team });
        self.script
            .outbox
            .push(ScriptOutput::TeamWon { team, win, lose });
    }

    /// Building is finished and its inhabitant flag set: military buildings
    /// when occupied by soldiers, others when they have a worker.
    pub fn building_inhabited(&self, id: crate::entity::Id) -> bool {
        let Some(e) = self.entities.get(id) else {
            return false;
        };
        let Kind::Building(b) = &e.kind else {
            return false;
        };
        if !e.alive || b.site.is_some() {
            return false;
        }
        if crate::dark::is_dark_temple(e.tribe, b.btype) {
            // a standing dark temple / fortress is always "occupied" (dark/)
            return true;
        }
        if self.is_military_type(e.tribe, b.btype) {
            self.mil
                .towers
                .get(&id)
                .is_some_and(|t| t.occupied && t.uid == e.uid)
        } else {
            b.worker != 0
        }
    }

    pub fn is_military_type(&self, tribe: u8, btype: u16) -> bool {
        if crate::military::bt::is_tower(btype) || matches!(btype, 50 | 51) {
            return true;
        }
        self.building_info(tribe, btype)
            .is_some_and(|i| i.house_kind == house::MILITARY || i.house_kind == house::CASTLE)
    }

    /// Loss rule: no finished, occupied small/big tower, castle, dark temple
    /// or fortress. Whoever plays the Dark Tribe as a tribe of its own needs the temple.
    pub fn loss_rule(&self, p: i32) -> bool {
        if let Some(p) = u8::try_from(p).ok().filter(|&p| self.dark_full(p)) {
            return !self.dark_has(p, crate::dark::bt::DARK_TEMPLE);
        }
        !self.entities.of(u8::try_from(p).unwrap_or(0)).any(|e| {
            e.owner as i32 == p
                && matches!(&e.kind, Kind::Building(b) if matches!(b.btype, 46 | 47 | 48 | 50 | 51))
                && self.building_inhabited(e.id)
        })
    }

    pub fn default_player_lost_check(&mut self, p: i32) {
        // (whether a guest has lost, his own game says)
        if !self.tweaks.towers_decide_later
            && self.script.used(p)
            && !self.has_lost(p)
            && !self.is_guest(p as u8)
            && self.loss_rule(p)
        {
            self.mark_player_lost(p);
        }
    }

    pub fn default_players_lost_check(&mut self) {
        for p in 1..=self.script.players() as i32 {
            self.default_player_lost_check(p);
        }
    }

    /// Game-end rule, over the used players and their current
    /// alliances.
    pub fn default_game_end_check(&mut self, win: Option<String>, lose: Option<String>) {
        let n = self.script.players() as i32;
        let used: Vec<i32> = (1..=n).filter(|&p| self.script.used(p)).collect();
        let mut alliances: Vec<u8> = used.iter().map(|&p| self.alliance(p as u8)).collect();
        alliances.sort_unstable();
        alliances.dedup();
        let alive: Vec<u8> = alliances
            .iter()
            .copied()
            .filter(|&a| {
                used.iter()
                    .any(|&p| self.alliance(p as u8) == a && !self.has_lost(p))
            })
            .collect();
        let lost = used.iter().filter(|&&p| self.has_lost(p)).count();
        let s = &self.script;
        let ai_running = used.iter().any(|&p| s.is_computer(p));
        // (where only computer players are and somebody watches them, nobody is out yet)
        let humans_out = used.iter().any(|&p| !s.is_computer(p)) && used.iter().all(|&p| s.is_computer(p) || self.has_lost(p));
        // A game of a single alliance never "wins" by this rule (a
        // cooperative map without script would end at once otherwise).
        if alive.len() == 1 && alliances.len() > 1 {
            self.team_won(alive[0], win, lose);
        } else if (ai_running && humans_out) || (!used.is_empty() && lost == used.len()) {
            // All humans lost, or everybody lost: no winner.
            self.team_won(0, win, lose);
        }
    }

    /// last alliance standing.
    pub fn default_victory_check(&mut self) {
        self.default_players_lost_check();
        self.default_game_end_check(None, None);
    }

    /// The goods of an economic contest: what the first team has of each, and
    /// what all others have.
    pub fn economy_race(&self) -> [(u8, u32, u32); 7] {
        let players = 1..=self.script.players() as i32;
        let stocks: Vec<(u8, Vec<u32>)> =
            players.filter(|&p| self.script.used(p)).map(|p| (self.alliance(p as u8), self.stock(p as u8))).collect();
        self.script.setup.economy_goods.map(|g| {
            let sum = |first: bool| {
                let of = |(_, s): &(u8, Vec<u32>)| s.get(usize::from(g)).copied().unwrap_or(0);
                stocks.iter().filter(|(team, _)| (*team == 1) == first).map(of).sum()
            };
            (g, sum(true), sum(false))
        })
    }

    /// economy mode.
    fn economy_victory_check(&mut self) {
        self.default_victory_check();
        if self.mil.winner.is_some() || self.game_seconds() < 3600 {
            return;
        }
        let (mut cat1, mut cat2, mut tot1, mut tot2) = (0, 0, 0u64, 0u64);
        for (_, a, b) in self.economy_race() {
            let (a, b) = (u64::from(a), u64::from(b));
            if a > b {
                cat1 += 1;
            } else if b > a {
                cat2 += 1;
            }
            tot1 += a;
            tot2 += b;
        }
        let team = if cat1 != cat2 {
            if cat1 > cat2 { 1 } else { 2 }
        } else if tot1 != tot2 {
            if tot1 > tot2 { 1 } else { 2 }
        } else {
            (self.rng.next() & 1) as u8 + 1
        };
        self.team_won(team, None, None);
    }

    // ---- helpers shared by the API ----

    /// Cells of the spiral area (x, y, r): entries 0..=Last(r) on the map.
    pub fn spiral_area(&self, x: i32, y: i32, r: i32) -> Vec<Pos> {
        let r = r.clamp(0, crate::grid::SPIRAL_MAX_RING) as usize;
        Spiral::get()
            .up_to(r)
            .iter()
            .map(|e| Pos::new(x + e.dx as i32, y + e.dy as i32))
            .filter(|&p| self.world.inside(p))
            .collect()
    }

    /// `AddBuilding(Ex)`: first suitable site in spiral entries
    /// 0..Last(ring)−1; finished building; military buildings claim land. `by_rules`: only where
    /// the player could build it, too.
    pub fn script_add_building(&mut self, x: i32, y: i32, p: u8, btype: u16, ring: usize, by_rules: bool) -> Id {
        let tribe = self.tribe_of(p);
        let military = self.is_military_type(tribe, btype);
        let sp = Spiral::get();
        let end = sp.last(ring);
        for e in &sp.entries[..end] {
            let at = Pos::new(x + e.dx as i32, y + e.dy as i32);
            let fits = if by_rules { self.can_place_script(p, btype, at, military) } else { self.script_takes(p, btype, at, military) };
            let id = if fits { self.script_puts(p, btype, at) } else { 0 };
            if id != 0 {
                return id;
            }
        }
        0
    }

    /// Whether a map's script gets its house at this very place. The original's scripts ask the
    /// rules for building, but only hear "no" where everything is right and the ground is too
    /// steep: on wrong ground, on foreign land and where something stands, the house comes to stand
    /// all the same.
    fn script_takes(&mut self, p: u8, btype: u16, at: Pos, military: bool) -> bool {
        if !self.world.inside(at) || self.entities.building(self.world.map_obj[self.world.idx(at)]).is_some() {
            return false;
        }
        let tribe = self.tribe_of(p);
        // (the water says which way "a port" and "a shipyard" face)
        if self.dark_playable(p) || matches!(btype, 31 | 32) {
            return self.can_place_script(p, btype, at, military);
        }
        let Some(info) = self.building_info(tribe, btype) else { return false };
        if tribe == crate::military::DARK_TRIBE {
            return self.script_takes_dark(p, &info, at);
        }
        // (a first tower stands on nobody's land)
        let owner = if military { 0 } else { p };
        self.world.near_edge(at, 16)
            || crate::build::is_mine(&info)
            || !self.may_stand(p, owner, &info, at)
            || self.levelling(p, owner, &info, at).is_some()
    }

    /// `AddSettlers`: `n` people around the place, as many as there is room for. The last of them.
    pub(crate) fn script_add_settlers(&mut self, p: u8, stype: u16, at: Pos, n: u32) -> Id {
        let (mut left, mut last) = (n, 0);
        for e in Spiral::get().entries.iter().take(20000) {
            if left == 0 {
                break;
            }
            let c = at.offset(e.dx as i32, e.dy as i32);
            if !self.world.inside(c) {
                continue;
            }
            let i = self.world.idx(c);
            if self.world.map_obj[i] != 0 || self.world.flags[i] & (flag::BLOCKED | flag::BUILDING | flag::DIG | flag::WORK) != 0 {
                continue;
            }
            let Some(id) = self.spawn_settler(p, stype, c) else {
                break; // entity limit
            };
            if crate::military::is_unit(stype) {
                self.make_unit(id);
                // announced to a computer player as a "new unit" (AI.NewSquad)
                let w = crate::military::warrior_type(stype);
                if w != 0 && w != crate::military::wt::DOOR && self.script.is_computer(p.into()) {
                    self.script_new_unit(p, id);
                }
            }
            self.put_down(id);
            (left, last) = (left - 1, id);
        }
        last
    }

    /// `AddPileEx`: `n` of a good around the place, as the people whose land it is know it.
    pub(crate) fn script_add_pile(&mut self, good: u8, at: Pos, n: u8) {
        let (mut left, limit) = (n, self.numbers().pile as u8);
        for e in Spiral::get().entries.iter() {
            if left == 0 {
                break;
            }
            let c = at.offset(e.dx as i32, e.dy as i32);
            if !self.world.inside(c) {
                continue;
            }
            let i = self.world.idx(c);
            let owner = self.world.owner[i];
            let good = crate::script_api::convert_good(if owner == 0 { 255 } else { self.tribe_of(owner) }, good);
            let pile = self.world.pile[i];
            if pile != 0 {
                if let Some(p) = self.entities.pile_mut(pile)
                    && p.role == PileRole::Anywhere
                    && p.good == good
                    && p.has_space(limit)
                {
                    let k = left.min(limit - p.amount - p.coming);
                    p.amount += k;
                    left -= k;
                }
                continue;
            }
            let closed = flag::BLOCKED | flag::BUILDING | flag::DIG | flag::WORK | flag::REPELLING;
            if self.world.deco[i] != 0 || self.world.map_obj[i] != 0 || ground::is_water(self.world.ground[i]) || self.world.flags[i] & closed != 0 {
                continue;
            }
            let k = left.min(limit);
            if self.create_pile(c, good, k, PileRole::Anywhere, 0).is_some() {
                left -= k;
            }
        }
    }

    /// The building if it can stand at this very place, else 0.
    pub(crate) fn script_building_at(&mut self, p: u8, btype: u16, at: Pos, military: bool) -> Id {
        if self.can_place_script(p, btype, at, military) { self.script_puts(p, btype, at) } else { 0 }
    }

    fn script_puts(&mut self, p: u8, btype: u16, at: Pos) -> Id {
        let info = self.building_info(self.tribe_of(p), btype);
        // (trees and stones in its place are gone, and with them what they take around them)
        for c in info.iter().flat_map(|i| i.footprint.cells(i.hotspot)).map(|(dx, dy)| at.offset(dx, dy)) {
            if self.world.inside(c) && self.object_reach(self.world.deco[self.world.idx(c)]) > 0 {
                self.remove_object(c);
            }
        }
        let Some(id) = self.place_finished_building(p, btype, at) else {
            return 0;
        };
        if crate::military::bt::is_tower(btype) && self.ensure_tower(id) {
            // One start soldier; entering occupies the tower and
            // claims the land.
            self.add_soldier_to_start_tower(id, 29); // swordsman L1
        }
        id
    }

    /// Normal placement rules; in the military placement mode unowned land
    /// is accepted too (assumption: the original's military mode lets the
    /// start tower stand on the neutral land of an empty map).
    pub(crate) fn can_place_script(&mut self, p: u8, btype: u16, at: Pos, military: bool) -> bool {
        if self.world.near_edge(at, 16) {
            return false;
        }
        let i = self.world.idx(at);
        let owner = self.world.owner[i];
        // (the Dark Tribe builds on trees: `check_build`)
        if self.world.flags[i] & flag::PLACEMENT != 0 && !self.dark_playable(p) || !(owner == p || (military && owner == 0)) {
            return false;
        }
        if !military {
            return self.check_build(p, btype, at).is_some();
        }
        let mut lent = Vec::new();
        for dy in -16..=16 {
            for dx in -16..=16 {
                let c = at.offset(dx, dy);
                if !self.world.inside(c) {
                    continue;
                }
                let ci = self.world.idx(c);
                if self.world.owner[ci] == 0 && !ground::is_water(self.world.ground[ci]) {
                    self.world.owner[ci] = p;
                    lent.push(ci);
                }
            }
        }
        let ok = self.check_build(p, btype, at).is_some();
        for ci in lent {
            self.world.owner[ci] = 0;
        }
        ok
    }
}
