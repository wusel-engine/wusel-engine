// SPDX-License-Identifier: GPL-3.0-or-later

//! What the scripts of a match keep. All of it is saved with the match and part of its hash.

use super::events::{Event, EventKind, Filter};
use super::texts::Say;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use wusel_lua::{Lua, Memory, Ref, Value};
use wusel_s3::arena::BuildingId;

/// A place of the match: as in its only game, with several games as in Settlers IV.
pub type At = [u16; 2];
/// Class and number of an object in Lua, see [`super::objects`].
pub type Handle = (u32, u64);

/// Middle and radius.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename = "ScriptArea")]
pub struct Area {
    pub at: At,
    pub radius: u16,
}

/// How far places of a match are from each other, in points of its map.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Measure {
    /// As it looks on the screen: Settlers III and IV have the same grid.
    #[default]
    Slanted,
    /// Steps on the maps of The Settlers II, which go on at the other side.
    Steps(wusel_s2::geometry::Size),
}

impl Measure {
    fn square(a: At, b: At) -> u64 {
        let far = |i: usize| i64::from(b[i]) - i64::from(a[i]);
        let (dx, dy) = (far(0), far(1));
        (dx * dx - dx * dy + dy * dy) as u64
    }

    pub fn distance(self, a: At, b: At) -> u32 {
        let pt = super::in_s2::pos2;
        match self {
            Measure::Slanted => {
                let square = Measure::square(a, b);
                let root = square.isqrt();
                (root + u64::from(root * root < square)) as u32
            }
            Measure::Steps(size) => size.distance(pt(a), pt(b)),
        }
    }

    pub fn has(self, area: Area, p: At) -> bool {
        match self {
            Measure::Slanted => Measure::square(area.at, p) <= u64::from(area.radius).pow(2),
            Measure::Steps(_) => self.distance(area.at, p) <= area.radius.into(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename = "ScriptKind")]
pub enum Kind {
    /// It belongs to the map.
    Map,
    /// Chosen for the match.
    Mode,
}

/// What a script can be set to before a match.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename = "ScriptSetting")]
pub enum Setting {
    Switch(bool),
    Number(i64),
    Text(String),
}

impl Default for Setting {
    fn default() -> Setting {
        Setting::Switch(false)
    }
}

/// One script with everything it has made.
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename = "ScriptOne")]
pub struct One {
    pub(super) lua: Lua,
    /// (it is not part of `lua`)
    pub(super) memory: Memory,
    pub(super) own: Own,
    /// The functions of [`super::api`] as Lua has them.
    #[serde(skip)]
    pub(super) natives: Vec<Value>,
    /// What it did in the last tick.
    #[serde(skip)]
    pub(super) steps: u64,
}

/// Tables of Lua that belong to the interface.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
#[serde(rename = "ScriptMetas")]
pub(super) struct Metas {
    pub list: Ref,
    /// Of `players`, which knows `people` and `computers`.
    pub players: Ref,
    pub text: Ref,
    /// Of a text whose gaps are filled.
    pub filled: Ref,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename = "ScriptOwn")]
pub struct Own {
    pub kind: Kind,
    /// As in messages about it.
    pub name: String,
    pub settings: BTreeMap<String, Setting>,
    pub(super) metas: Metas,
    /// The state of its random numbers.
    pub dice: u64,
    /// The next number for whatever has one here. None is used twice.
    pub(super) next: u32,
    /// In the order in which they began.
    pub(super) lines: BTreeMap<u32, Line>,
    pub(super) handlers: BTreeMap<u32, Handler>,
    pub(super) timers: BTreeMap<u32, Timer>,
    pub(super) clocks: BTreeMap<u32, Clock>,
    pub(super) goals: BTreeMap<u32, Goal>,
    pub(super) scores: BTreeMap<u32, Score>,
    /// Nobody has answered them yet.
    pub(super) questions: BTreeMap<u32, Question>,
    /// What it has not heard of yet.
    pub(super) queue: VecDeque<Event>,
    /// What only it hears of, in the next tick.
    pub(super) later: Vec<Event>,
    /// The last lines it wrote, and what went wrong.
    pub log: VecDeque<Entry>,
    /// What it was told already: once is enough.
    pub(super) told: BTreeSet<String>,
    /// Messages in this second, by player.
    pub(super) said: BTreeMap<u8, u32>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename = "ScriptEntry")]
pub struct Entry {
    /// Seconds of the match.
    pub second: u32,
    pub is_error: bool,
    pub text: String,
}

/// Something of a script that runs beside the rest of it and may wait.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename = "ScriptLine")]
pub(super) struct Line {
    pub thread: Ref,
    /// Under this number Lua keeps it.
    pub kept: Ref,
    pub is_for: Purpose,
    pub wait: Wait,
    /// Since it waited the last time.
    pub steps: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename = "ScriptPurpose")]
pub(super) enum Purpose {
    /// The script itself, `start` and `after`.
    Free,
    Handler(u32),
    Timer(u32),
    /// It counts for this goal.
    Goal(u32),
    /// For this score and a team.
    Score(u32, u32),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename = "ScriptWait")]
pub(super) enum Wait {
    /// It goes on now, with this value that Lua keeps, if there is one.
    Ready(Option<Ref>),
    /// Milliseconds of the match.
    Until(u64),
    Event { kind: EventKind, filter: Filter, until: Option<u64> },
    Clock(u32),
    Goals(Vec<u32>),
    Question(u32),
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename = "ScriptHandler")]
pub(super) struct Handler {
    pub kind: EventKind,
    pub filter: Filter,
    /// Lua keeps it.
    pub function: Ref,
    pub once: bool,
    /// So many errors.
    pub failed: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename = "ScriptTimer")]
pub(super) struct Timer {
    pub function: Ref,
    /// Milliseconds.
    pub every: u64,
    pub next: u64,
    pub failed: u32,
}

/// It runs backwards, and everybody it is for sees it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename = "ScriptClock")]
pub struct Clock {
    pub text: Say,
    /// When it is over, in milliseconds of the match; `None`: it stands still.
    pub ends: Option<u64>,
    /// What was left when it stopped.
    pub left: u64,
    /// Whose screens show it.
    pub players: Vec<u8>,
}

impl Clock {
    /// Milliseconds left.
    pub fn left_at(&self, now: u64) -> u64 {
        self.ends.map_or(self.left, |e| e.saturating_sub(now))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename = "ScriptGoalState")]
pub enum GoalState {
    Open,
    Done,
    Failed,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename = "ScriptGoal")]
pub struct Goal {
    pub text: Say,
    pub state: GoalState,
    pub now: i64,
    /// Done with so many; 0: the script says when.
    pub of: i64,
    pub players: Vec<u8>,
    pub hidden: bool,
    pub(super) count: Option<Ref>,
    pub(super) failed: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename = "ScriptScore")]
pub struct Score {
    pub text: Say,
    /// By team; `None`: not counted yet.
    pub points: Vec<Option<f64>>,
    pub hidden: bool,
    pub(super) count: Ref,
    pub(super) failed: u32,
}

/// Somebody is asked, and a line waits for what they say.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename = "ScriptQuestion")]
pub struct Question {
    pub player: u8,
    /// Who asks.
    pub who: Option<Say>,
    pub text: Say,
    /// The word the script gets, and what somebody chooses. One without a text means "go on".
    pub answers: Vec<(String, Option<Say>)>,
    /// Milliseconds of the match: nobody waits longer.
    pub ends: Option<u64>,
    /// What counts then.
    pub(super) otherwise: Option<String>,
}

/// A tower of a match with Settlers III and IV stands in both.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename = "ScriptBoth")]
pub(super) struct Both {
    /// Its number there, and the one that is never used again.
    pub s4: Option<(u32, u32)>,
    pub s3: Option<BuildingId>,
}

/// Units that attack until nothing is left.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename = "ScriptRaid")]
pub(super) struct Raid {
    pub player: u8,
    pub units: Vec<Handle>,
    pub target: Target,
    /// Where they were sent the last time.
    pub to: Option<At>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename = "ScriptTarget")]
pub(super) enum Target {
    Player(u8),
    /// Any of them.
    Players(Vec<u8>),
    Nearest,
    Weakest,
    Place(At),
    Thing(u32, u64),
}

/// An area somebody wants to hear of.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename = "ScriptWatch")]
pub(super) struct Watch {
    pub inside: BTreeSet<Handle>,
    pub holder: Option<u32>,
}

/// A fight that was reported.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename = "ScriptFight")]
pub(super) struct Fight {
    pub player: u8,
    pub by: u8,
    pub at: At,
    pub last: u64,
}

/// What all scripts of a match share.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename = "ScriptShared")]
pub(super) struct Shared {
    /// As at the beginning; somebody without a team is one.
    pub teams: Vec<Vec<u8>>,
    pub people: Vec<u8>,
    pub areas: BTreeMap<String, Area>,
    pub names: BTreeMap<String, Handle>,
    pub seats: BTreeMap<String, u8>,
    pub difficulty: u8,
    /// Nobody wins or loses by the games' own rules.
    pub own_end: bool,
    pub towers: BTreeMap<u32, Both>,
    pub next_tower: u32,
    /// What scripts have done themselves; it is reported in the next tick.
    pub pending: Vec<Event>,
    /// Had a tower at some time.
    pub settled: BTreeSet<u8>,
    /// Was reported as lost.
    pub lost: BTreeSet<u8>,
    pub fights: Vec<Fight>,
    pub watched: BTreeMap<Area, Watch>,
    pub raids: Vec<Raid>,
    /// Who was created and may be alive.
    pub made: Vec<Handle>,
    /// Steps more than there were for the last ticks.
    pub debt: u64,
    /// The script that begins in the next tick, if there were no steps left for it.
    pub first: u8,
    /// The last second that was looked at.
    pub second: u64,
    /// The end of the match was reported.
    pub over: bool,
    /// What was said before the first tick: it is told with the first one, on every machine.
    pub greeting: Vec<Note>,
}

/// The scripts of a match, the map's first.
#[derive(Clone, Serialize, Deserialize)]
pub struct Scripts {
    pub(super) all: Vec<One>,
    pub(super) shared: Shared,
}

/// What a script wants from the screens. It lies in the news of the match, which nobody saves.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename = "ScriptNote")]
pub enum Note {
    Say { player: u8, text: Say, at: Option<At> },
    /// Move the view there.
    Look { player: u8, at: At },
    /// Something is wrong with the script itself.
    Error { script: String, text: String },
    /// A sign on the land and on the small map.
    Point { player: u8, at: At },
}

impl Scripts {
    pub fn all(&self) -> impl Iterator<Item = &Own> {
        self.all.iter().map(|s| &s.own)
    }

    /// The steps each script did in the last tick (none after loading).
    pub fn steps(&self) -> impl Iterator<Item = u64> {
        self.all.iter().map(|s| s.steps)
    }

    /// Steps of the last ticks beyond what there is for one: they are missing in the next ones.
    pub fn debt(&self) -> u64 {
        self.shared.debt
    }

    /// The players of each team, as at the beginning.
    pub fn teams(&self) -> &[Vec<u8>] {
        &self.shared.teams
    }
}

impl Own {
    /// With numbers that stay the same while they are there.
    pub fn clocks(&self) -> impl Iterator<Item = (u32, &Clock)> {
        self.clocks.iter().map(|(n, c)| (*n, c))
    }

    pub fn goals(&self) -> impl Iterator<Item = (u32, &Goal)> {
        self.goals.iter().map(|(n, g)| (*n, g))
    }

    pub fn scores(&self) -> impl Iterator<Item = (u32, &Score)> {
        self.scores.iter().map(|(n, s)| (*n, s))
    }

    /// The oldest first.
    pub fn questions(&self) -> impl Iterator<Item = (u32, &Question)> {
        self.questions.iter().map(|(n, q)| (*n, q))
    }

    pub(super) fn number(&mut self) -> u32 {
        self.next += 1;
        self.next
    }

    pub(super) fn write(&mut self, now: u64, is_error: bool, text: impl Into<String>) {
        const KEPT: usize = 200;
        const LONGEST: usize = 1000;
        let mut text = text.into();
        if text.len() > LONGEST {
            let end = (0..=LONGEST).rev().find(|&i| text.is_char_boundary(i)).unwrap_or(0);
            text.truncate(end);
        }
        self.log.push_back(Entry { second: (now / 1000) as u32, is_error, text });
        if self.log.len() > KEPT {
            self.log.pop_front();
        }
    }

    /// Something that is no mistake, but good to know: once.
    pub(super) fn remark(&mut self, now: u64, text: String) {
        if self.told.len() < 500 && self.told.insert(text.clone()) {
            self.write(now, false, text);
        }
    }
}
