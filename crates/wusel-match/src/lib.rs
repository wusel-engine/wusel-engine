//! A match: the state of every game that takes part in it, stepped together.
//! Each game's rules are a crate of their own (`wusel-game` is Settlers IV,
//! `wusel-s2` and `wusel-s3` are the two before it); network play,
//! savegames, replays and the client's sessions work on a [`Match`] and need
//! to know nothing about any of them.
//!
//! Adding a game: a variant in `Part` and in [`Order`], a number in
//! [`GameId`], its files in [`Rulebook`], and an arm wherever the compiler asks.
//! Several games on one map: see [`mixed`].
//!
//! Adding a computer player: see [`ai`].

pub mod agreed;
pub mod accord;
pub mod adopted;
pub mod again;
pub mod ai;
pub mod cheats;
pub mod chronicle;
pub mod copies;
pub mod crew;
pub mod duel;
pub mod figures;
pub mod files;
pub mod folders;
pub mod guise;
pub mod houses;
pub mod lends;
mod tongues;
pub mod live;
pub mod load;
pub mod mixed;
pub mod modes;
mod one_dark;
pub mod options;
pub mod plans;
pub mod race;
pub mod repeat;
pub mod same_tribes;
pub mod sandbox;
pub mod save_layout;
pub mod script;
pub mod season;
pub mod setup;
pub mod signals;
pub mod spot;
pub mod starts;
pub mod stats;
pub mod touched;
mod track;
pub mod typed;
pub mod until;
pub mod words;

use wusel_game::beat::Beat;
use ai::{Cheat, Computer, Temper};
use chronicle::Chronicle;
use cheats::{Cheats, Trick};
use mixed::Mixed;
use race::Race;
use script::state::{Note, Scripts};
use serde::{Deserialize, Serialize};
use setup::{S2_NATIONS, S3_PEOPLES, Tribe, WL_TRIBES};
use signals::{Drawn, Shown, Signal};
use std::collections::{BTreeMap, VecDeque};
use std::sync::Arc;
use wusel_game::ai::steer::dial;
use wusel_game::game::{Command as S4Command, Game, BEAT};
use wusel_formats_s2::terrain::Landscape;
use wusel_game::rules::Rules;
use wusel_game::script::Slot;
pub use wusel_players::Handicap;
use wusel_s2::{State as S2, commands::Command as S2Command, notes::Note as S2Note};
use wusel_formats_wl::model::Data as WlData;
use wusel_wl::diary::Diary;
use wusel_wl::{Note as WlNote, Order as WlOrder, State as Wl};
use wusel_s3::{command::Command as S3Command, notify::Notice as S3Note, state::State as S3};
use wusel_threads::fnv::{START as FNV, fnv};
/// As many players as a match can have, see there.
pub use wusel_players::MOST as MOST_PLAYERS;
pub use wusel_stats::Changes;

/// The games, by the number that files and network messages use for them.
/// Never change a number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize)]
#[repr(u8)]
pub enum GameId {
    #[default]
    S4 = 0,
    S1 = 1,
    S2 = 2,
    S3 = 3,
    /// Widelands, whose files are free: extra tribes and maps next to Settlers II.
    Wl = 5,
}

impl GameId {
    /// In the order of their release.
    pub const ALL: [GameId; 5] = [GameId::S1, GameId::S2, GameId::S3, GameId::S4, GameId::Wl];

    pub fn from_number(n: u8) -> Option<GameId> {
        Self::ALL.into_iter().find(|&g| g as u8 == n)
    }

    pub fn title(self) -> &'static str {
        match self {
            GameId::S1 => "The Settlers",
            GameId::S2 => "The Settlers II",
            GameId::S3 => "The Settlers III",
            GameId::S4 => "The Settlers IV",
            GameId::Wl => "Widelands",
        }
    }
}

/// An order of a player (or, from player 0, of the game itself).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Order {
    S4(S4Command),
    S2(S2Command),
    S3(S3Command),
    /// The game itself only: a computer player takes a seat, or leaves it to
    /// people.
    Computer { player: u8, computer: Option<Computer> },
    Wl(WlOrder),
    /// Nothing for the rules: see [`signals`]. The place counts as in the only
    /// game of the match, with several games as in Settlers IV.
    Signal { signal: Signal, at: [u16; 2] },
    /// Only where the match allows it: see [`cheats`].
    Cheat(Trick),
    /// The answer to a question of a script, all by number: see [`script::state::Question`].
    Answer { script: u8, question: u32, choice: u8 },
    /// A line on the land for the allies, as [`Order::Signal`] nothing for the rules. The places
    /// count as there. `goes_on`: from the end of this player's last one. No points: the lines of
    /// this player go away.
    Draw { points: Vec<[u16; 2]>, goes_on: bool },
}

impl From<S4Command> for Order {
    fn from(c: S4Command) -> Order {
        Order::S4(c)
    }
}

impl From<S2Command> for Order {
    fn from(c: S2Command) -> Order {
        Order::S2(c)
    }
}

impl From<S3Command> for Order {
    fn from(c: S3Command) -> Order {
        Order::S3(c)
    }
}

impl From<WlOrder> for Order {
    fn from(o: WlOrder) -> Order {
        Order::Wl(o)
    }
}

/// What the rules read from the players' installations: needed to load a
/// match, never part of it. The rules of Settlers II and III bring everything
/// they need along.
#[derive(Clone, Default)]
pub struct Rulebook {
    pub s4: Option<Arc<Rules>>,
    /// Tribes and land of Widelands; `None`: read when they are needed.
    pub wl: Option<Arc<WlData>>,
}

/// The changed numbers of buildings and units by game, as far as there are any.
pub type AllChanges = BTreeMap<GameId, Changes>;

/// The rules of Settlers IV with exactly these numbers changed, whatever
/// `rules` had changed before.
pub fn changed_rules(rules: &Arc<Rules>, changes: &Changes) -> Arc<Rules> {
    if rules.changes == *changes { rules.clone() } else { Arc::new(rules.with_changes(changes)) }
}

impl From<Arc<Rules>> for Rulebook {
    fn from(r: Arc<Rules>) -> Rulebook {
        Rulebook { s4: Some(r), wl: None }
    }
}

impl Rulebook {
    /// `scenario`: the folder of one that can have units of its own.
    pub(crate) fn wl(&self, scenario: &str) -> Result<Arc<WlData>, String> {
        match &self.wl {
            Some(data) if scenario.is_empty() => Ok(data.clone()),
            _ => Ok(files::widelands_with(scenario)?.data.clone()),
        }
    }

    /// The rules of Settlers IV for a match with these changes.
    fn s4_with(&self, changes: Option<&Changes>) -> Result<Arc<Rules>, String> {
        let rules = self.s4.as_ref().ok_or("the files of Settlers IV are missing")?;
        if let Some(n) = changes.and_then(|c| wusel_balance::unknown("s4", c)) {
            return Err(format!("balance {n} came with a later version"));
        }
        Ok(changed_rules(rules, changes.unwrap_or(&Changes::default())))
    }
}

/// Players count from 1 here (0 is the game itself), but from 0 in the rules of
/// Settlers II and III.
#[derive(Clone)]
pub struct Match {
    part: Part,
    /// Everybody's colour, a number of [`setup::COLORS`]; empty: by player
    /// number. No rule asks for it.
    colors: Vec<u8>,
    /// Whose pictures everybody has, if not their own tribe's ([`guise`]). No
    /// rule asks for it either.
    guises: Vec<Option<Tribe>>,
    /// The computer players that give orders like people do, by player.
    computers: Vec<Option<Computer>>,
    /// How quick the computer players are to go to war, by player.
    tempers: Vec<Temper>,
    /// The numbers it is played with where they are not the original ones:
    /// fixed when it begins, the same on every machine.
    changes: AllChanges,
    /// How the land looks, where the rules do not know it.
    scenery: Scenery,
    /// The folder of a scenario of Widelands, whose files belong to the match.
    scenario: String,
    /// Shared, because matches are copied often.
    chronicle: Arc<Chronicle>,
    /// Every half minute of a match of Widelands, for its own statistics.
    diary: Arc<Diary>,
    /// Another goal than the usual one, and how far everybody is ([`race`]).
    race: Option<Race>,
    cheats: Cheats,
    /// Whether the people have agreed on them while they played.
    accord: accord::Accord,
    /// Shared, too.
    scripts: Option<Arc<Scripts>>,
    s2_news: News<S2Note>,
    s3_news: News<S3Note>,
    wl_news: News<WlNote>,
    refused: News<Refusal>,
    signals: News<Shown>,
    script_news: News<Note>,
    lines: News<Drawn>,
}

/// An order that the rules of Settlers II or III did not allow.
#[derive(Debug, Clone, PartialEq)]
pub struct Refusal {
    pub player: u8,
    pub order: Order,
    pub why: Why,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Why {
    S2(wusel_s2::commands::Refused),
    S3(wusel_s3::command::CommandError),
    /// (its rules do not say more)
    Wl,
}

/// The pictures of the ground that a map of Settlers II has chosen. Its rules
/// only know what can be done there, so this lies next to them: fixed when the
/// match begins, saved with it, never part of the hash. Also where Widelands'
/// tribes play on such a map. Empty for the other games, whose rules know it.
#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Scenery {
    landscape: u8,
    /// The two triangles of each node, row by row. Shared, because matches are
    /// copied often.
    #[serde(serialize_with = "shared::write", deserialize_with = "shared::read")]
    triangles: Arc<Vec<[u8; 2]>>,
    /// Since format 5. What stands on the map and the rules of Widelands do not know like that:
    /// node, type and number as the map's file has them, in the order of the nodes. Empty for a
    /// match of Settlers II.
    #[serde(serialize_with = "shared::write", deserialize_with = "shared::read")]
    objects: Arc<Vec<(u32, u8, u8)>>,
}

impl Scenery {
    fn of(map: &wusel_formats_s2::Map) -> wusel_formats_s2::Result<Scenery> {
        let landscape = map.landscape()?;
        let (width, height) = (map.header.width, map.header.height);
        let nodes = (0..height).flat_map(|y| (0..width).map(move |x| (x, y)));
        let triangles = Arc::new(nodes.map(|(x, y)| map.terrains(x, y).into()).collect());
        let landscape = LANDSCAPES.iter().position(|&l| l == landscape).unwrap_or(0) as u8;
        Ok(Scenery { landscape, triangles, objects: Arc::default() })
    }

    /// The same for a match of Widelands on the map.
    fn beside_widelands(map: &wusel_formats_s2::Map) -> wusel_formats_s2::Result<Scenery> {
        use wusel_formats_s2::map::{Layer, Object};
        let (width, height) = (map.header.width, map.header.height);
        let nodes = (0..height).flat_map(|y| (0..width).map(move |x| (x, y)));
        // (all other trees are known by their kind)
        let unknown = |o: Object| match o {
            Object::Granite { .. } | Object::Decoration { .. } => true,
            Object::Tree { kind, .. } => kind == 5,
            Object::Headquarters { .. } | Object::Unknown { .. } => false,
        };
        let stands = (0u32..).zip(nodes).filter(|(_, (x, y))| map.object(*x, *y).is_some_and(unknown));
        let objects = stands.map(|(i, (x, y))| (i, map.at(Layer::ObjectType, x, y), map.at(Layer::ObjectIndex, x, y)));
        Ok(Scenery { objects: Arc::new(objects.collect()), ..Scenery::of(map)? })
    }

    /// Rocks, plants, ruins and so on where they were at the beginning: number of the node, type
    /// and index of [`wusel_formats_s2::map::Object::read`]. Only for a match of Widelands.
    pub fn objects(&self) -> impl Iterator<Item = (usize, u8, u8)> {
        self.objects.iter().map(|(i, kind, index)| (*i as usize, *kind, *index))
    }

    pub fn landscape(&self) -> Landscape {
        LANDSCAPES[usize::from(self.landscape) % LANDSCAPES.len()]
    }

    /// The match is on a map of Settlers II, whoever plays there.
    pub fn is_there(&self) -> bool {
        !self.triangles.is_empty()
    }

    /// For a map with this many nodes; `None` if there is nothing about it.
    pub fn triangles(&self, nodes: usize) -> Option<&[[u8; 2]]> {
        (nodes > 0 && self.triangles.len() == nodes).then_some(&self.triangles[..])
    }
}

/// By the number in files; never change the order.
const LANDSCAPES: [Landscape; 3] = [Landscape::Greenland, Landscape::Wasteland, Landscape::Winterworld];

mod shared {
    use serde::{Deserialize, Deserializer, Serialize, Serializer};
    use std::sync::Arc;

    pub fn write<T: Serialize, S: Serializer>(v: &Arc<Vec<T>>, s: S) -> Result<S::Ok, S::Error> {
        v.as_ref().serialize(s)
    }

    pub fn read<'de, T: Deserialize<'de>, D: Deserializer<'de>>(d: D) -> Result<Arc<Vec<T>>, D::Error> {
        Vec::deserialize(d).map(Arc::new)
    }
}

/// What has happened in the last [`NEWS_TICKS`] ticks, with the tick. Never
/// saved, never part of the hash.
type News<T> = VecDeque<(u32, T)>;

/// The news after a tick. They lie in the order in which they happened, and in every tick every
/// computer player asks for the last ones.
fn later<T>(news: &News<T>, after: u32) -> impl Iterator<Item = &T> {
    news.range(news.partition_point(|(tick, _)| *tick <= after)..).map(|(_, note)| note)
}

/// How long a match remembers its news: about five seconds.
pub const NEWS_TICKS: u32 = 100;

fn add_news<T>(news: &mut News<T>, tick: u32, more: Vec<T>) {
    news.extend(more.into_iter().map(|n| (tick, n)));
    while news.front().is_some_and(|(t, _)| t + NEWS_TICKS <= tick) {
        news.pop_front();
    }
}

/// What belongs to a match besides the state of its games.
#[derive(Serialize, Deserialize)]
struct Extras {
    colors: Vec<u8>,
    computers: Vec<Option<Computer>>,
    changes: AllChanges,
    scenery: Scenery,
    scenario: String,
    /// Since format 3.
    guises: Vec<Option<Tribe>>,
    /// Since format 4.
    race: Option<Race>,
    /// Since format 5.
    cheats: Cheats,
    /// Since format 6.
    tempers: Vec<Temper>,
    scripts: script::Saved,
    /// Since format 8 ([`Game::set_steeper`]). Matches from before go on as they have begun.
    steeper: u32,
    /// Since format 14.
    accord: accord::Accord,
}

/// What [`Match::extras`] writes.
#[derive(Serialize, Deserialize)]
struct Beside(Extras, Chronicle, Diary);

impl Extras {
    /// The last value is the format they were written in.
    fn read(bytes: &[u8]) -> Result<(Extras, Chronicle, Diary, u32), String> {
        let (bytes, checksum) = bytes.split_last_chunk::<8>().ok_or("the players are cut short")?;
        if fnv(FNV, bytes).to_le_bytes() != *checksum {
            return Err("the players are damaged".into());
        }
        let (format, bytes) = bytes.split_first_chunk::<4>().ok_or("the players are cut short")?;
        let format = u32::from_le_bytes(*format);
        let (Beside(extras, chronicle, diary), _) = save_layout::BESIDE.read(bytes, format)?;
        Ok((extras, chronicle, diary, format))
    }
}

#[derive(Clone)]
enum Part {
    S4(Box<Game>),
    S2(Box<S2>),
    S3(Box<S3>),
    Wl(Box<Wl>),
    Mixed(Box<Mixed>),
}

impl From<Part> for Match {
    fn from(part: Part) -> Match {
        Match {
            part,
            colors: Vec::new(),
            guises: Vec::new(),
            computers: Vec::new(),
            tempers: Vec::new(),
            changes: AllChanges::new(),
            scenery: Scenery::default(),
            scenario: String::new(),
            chronicle: Arc::default(),
            diary: Arc::default(),
            race: None,
            cheats: Cheats::default(),
            accord: accord::Accord::default(),
            scripts: None,
            s2_news: News::new(),
            s3_news: News::new(),
            wl_news: News::new(),
            refused: News::new(),
            signals: News::new(),
            script_news: News::new(),
            lines: News::new(),
        }
    }
}

impl From<Game> for Match {
    fn from(g: Game) -> Match {
        let changes = g.rules().changes.clone();
        let mut m: Match = Part::S4(Box::new(g)).into();
        m.note_changes(GameId::S4, changes);
        m
    }
}

impl From<S2> for Match {
    fn from(g: S2) -> Match {
        let changes = g.numbers().changes().clone();
        let mut m: Match = Part::S2(Box::new(g)).into();
        let first = m.s2().map(|g| g.first_numbers().changes().clone()).unwrap_or_default();
        m.note_changes(GameId::S2, changes);
        m.note_changes(GameId::S1, first);
        m
    }
}

impl From<Mixed> for Match {
    fn from(m: Mixed) -> Match {
        let s4 = m.s4.rules().changes.clone();
        let s2 = m.s2().map(|g| g.numbers().changes().clone()).unwrap_or_default();
        let s3 = m.s3().map(|g| g.numbers().changes().clone()).unwrap_or_default();
        let mut m: Match = Part::Mixed(Box::new(m)).into();
        m.note_changes(GameId::S4, s4);
        m.note_changes(GameId::S2, s2);
        m.note_changes(GameId::S3, s3);
        m
    }
}

impl From<S3> for Match {
    fn from(g: S3) -> Match {
        let changes = g.numbers().changes().clone();
        let mut m: Match = Part::S3(Box::new(g)).into();
        m.note_changes(GameId::S3, changes);
        m
    }
}

impl From<Wl> for Match {
    fn from(g: Wl) -> Match {
        Part::Wl(Box::new(g)).into()
    }
}

/// Settlers II counts "game frames" of 50 ms.
const S2_MS: u32 = 50;
/// Settlers III thinks every 25 ms; two of these steps are a tick here, which
/// halves the number of network messages.
const S3_STEPS: u32 = 2;
const S3_MS: u32 = S3_STEPS * wusel_s3::timer::SLICE;

impl Match {
    /// The Settlers IV part, if that game takes part.
    pub fn s4(&self) -> Option<&Game> {
        match &self.part {
            Part::S4(g) => Some(g),
            Part::Mixed(m) => Some(&m.s4),
            _ => None,
        }
    }

    /// Settlers IV if it is the only game here: only then its own savegames and screens do.
    pub fn only_s4(&self) -> Option<&Game> {
        if let Part::S4(g) = &self.part { Some(g) } else { None }
    }

    pub fn s4_mut(&mut self) -> Option<&mut Game> {
        match &mut self.part {
            Part::S4(g) => Some(g),
            Part::Mixed(m) => Some(&mut m.s4),
            _ => None,
        }
    }

    /// Several games on one map, and what connects them.
    pub fn mixed(&self) -> Option<&Mixed> {
        if let Part::Mixed(m) = &self.part { Some(m) } else { None }
    }

    /// For comparisons: beside another game so much more time than in the match passes for
    /// Settlers IV, in percent, instead of the usual lead.
    pub fn set_lead_of_s4(&mut self, percent: u32) {
        if let Part::Mixed(m) = &mut self.part {
            m.set_ahead(percent);
        }
    }

    pub fn into_s4(self) -> Option<Game> {
        if let Part::S4(g) = self.part { Some(*g) } else { None }
    }

    /// The Settlers II part.
    pub fn s2(&self) -> Option<&S2> {
        match &self.part {
            Part::S2(g) => Some(g),
            Part::Mixed(m) => m.s2(),
            _ => None,
        }
    }

    /// What has happened in Settlers II after a tick: for the picture, the
    /// sound, the messages and the computer players. Only the last
    /// [`NEWS_TICKS`] ticks are known.
    pub fn s2_news(&self, after: u32) -> impl Iterator<Item = &S2Note> {
        later(&self.s2_news, after)
    }

    /// The Settlers III part.
    pub fn s3(&self) -> Option<&S3> {
        match &self.part {
            Part::S3(g) => Some(g),
            Part::Mixed(m) => m.s3(),
            _ => None,
        }
    }

    /// The same for Settlers III.
    pub fn s3_news(&self, after: u32) -> impl Iterator<Item = &S3Note> {
        later(&self.s3_news, after)
    }

    /// The Widelands part.
    pub fn wl(&self) -> Option<&Wl> {
        if let Part::Wl(g) = &self.part { Some(g) } else { None }
    }

    /// How everybody was doing in a match of Widelands.
    pub fn diary(&self) -> &Arc<Diary> {
        &self.diary
    }

    /// The same for Widelands.
    pub fn wl_news(&self, after: u32) -> impl Iterator<Item = &WlNote> {
        later(&self.wl_news, after)
    }

    /// Orders that the rules of Settlers II, III and Widelands refused after a tick, as far
    /// back as [`NEWS_TICKS`].
    pub fn refused(&self, after: u32) -> impl Iterator<Item = &Refusal> {
        later(&self.refused, after)
    }

    /// See [`files::widelands_with`].
    pub fn scenario(&self) -> &str {
        &self.scenario
    }

    pub fn scenery(&self) -> &Scenery {
        &self.scenery
    }

    /// The games whose rules it has. [`Match::touched`] are all it takes anything from.
    pub fn games(&self) -> Vec<GameId> {
        match &self.part {
            Part::S4(_) => vec![GameId::S4],
            // (the first game runs on the rules of the second one)
            Part::S2(g) => {
                let of = |first: bool| if first { GameId::S1 } else { GameId::S2 };
                let mut games: Vec<GameId> = g.players.iter().filter(|p| p.is_used()).map(|p| of(p.is_first())).collect();
                games.sort();
                games.dedup();
                if games.is_empty() {
                    // nobody plays: whom the places are meant for
                    games.push(of(g.players.iter().any(|p| p.is_first())));
                }
                games
            }
            Part::S3(_) => vec![GameId::S3],
            Part::Wl(_) => vec![GameId::Wl],
            Part::Mixed(m) => {
                let others = [m.s2().map(|_| GameId::S2), m.s3().map(|_| GameId::S3)];
                std::iter::once(GameId::S4).chain(others.into_iter().flatten()).collect()
            }
        }
    }

    /// The game a player (counted from 1) plays by the rules of.
    pub fn game_of(&self, player: u8) -> GameId {
        match &self.part {
            Part::Mixed(m) if m.plays_s2(player) => GameId::S2,
            Part::Mixed(m) if m.plays_s3(player) => GameId::S3,
            Part::S2(_) => self.tribe(player).game,
            _ => self.games()[0],
        }
    }

    /// The colour of a player, a number of [`setup::COLORS`].
    pub fn color(&self, player: u8) -> u8 {
        let at = usize::from(player).saturating_sub(1);
        self.colors.get(at).copied().unwrap_or(at as u8) % setup::COLORS
    }

    /// In the order of the players.
    pub fn set_colors(&mut self, colors: Vec<u8>) {
        self.colors = colors;
    }

    /// The tribe whose pictures a player has, if it is not their own. (Where its files cannot be
    /// read after all, the player's own tribe is shown.)
    pub fn guise(&self, player: u8) -> Option<Tribe> {
        self.guises.get(usize::from(player).checked_sub(1)?).copied().flatten()
    }

    /// The tribe whose name and pictures a player has, if everything is there to show them.
    pub fn looks_like(&self, player: u8) -> Tribe {
        self.guise(player).unwrap_or_else(|| self.tribe(player).home())
    }

    /// In the order of the players.
    pub fn set_guises(&mut self, guises: Vec<Option<Tribe>>) {
        self.guises = guises;
    }

    /// An advantage or a burden for a player, before the match begins. With tribes of several games
    /// on one map their rules all know it: each shows the soldiers of the others.
    pub fn set_handicap(&mut self, player: u8, handicap: Handicap) {
        let (s4, s3) = match &mut self.part {
            Part::S4(g) => (Some(&mut **g), None),
            Part::S3(g) => (None, Some(&mut **g)),
            Part::Mixed(m) => (Some(&mut m.s4), m.s3.as_mut().map(|(g, _)| g)),
            Part::S2(_) | Part::Wl(_) => (None, None),
        };
        if let Some(g) = s4 {
            g.set_handicap(player, handicap);
        }
        if let (Some(g), Some(n)) = (s3, player.checked_sub(1)) {
            g.set_handicap(n, handicap);
        }
    }

    /// What this player has got, see [`Match::set_handicap`].
    pub fn handicap(&self, player: u8) -> Handicap {
        match (self.s4(), self.s3()) {
            (Some(g), _) => g.handicap(player),
            (_, Some(g)) => g.players.get(usize::from(player).wrapping_sub(1)).map_or(Handicap::NONE, |p| p.handicap()),
            _ => Handicap::NONE,
        }
    }

    /// How quick a computer player here is to go to war.
    pub fn temper(&self, player: u8) -> Temper {
        usize::from(player).checked_sub(1).and_then(|i| self.tempers.get(i)).copied().unwrap_or_default()
    }

    /// In the order of the players, when the match begins.
    pub fn set_tempers(&mut self, tempers: Vec<Temper>) {
        for (player, temper) in (1..).zip(&tempers) {
            if let Some(g) = self.s4_mut().filter(|g| *temper != Temper::Usual && !g.is_guest(player)) {
                g.set_ai_temper(player, *temper == Temper::Aggressive);
            }
        }
        self.tempers = tempers;
    }

    /// The hard computer player of Settlers IV has no more soldiers than this until the peace is over (0: as many as it can).
    /// Once, when the match begins.
    pub(crate) fn limit_soldiers(&mut self, player: u8, most: u16) {
        if let Some(g) = self.s4_mut().filter(|g| most > 0 && !g.is_guest(player)) {
            g.set_ai_soldier_limit(player, most);
        }
    }

    /// The numbers of a game that are changed in this match, for its whole
    /// length. (The rules of the running game have them applied already.)
    pub fn changes(&self, game: GameId) -> &Changes {
        static NONE: Changes = Changes(BTreeMap::new());
        self.changes.get(&game).unwrap_or(&NONE)
    }

    /// Remember which changes the rules of `game` were made with.
    fn note_changes(&mut self, game: GameId, changes: Changes) {
        self.changes.remove(&game);
        if !changes.is_empty() {
            self.changes.insert(game, changes);
        }
    }

    /// Ticks since the match began.
    pub fn tick(&self) -> u32 {
        match &self.part {
            Part::S4(g) => g.tick,
            Part::S2(g) => g.now(),
            Part::S3(g) => g.now / S3_MS,
            Part::Wl(g) => g.time / wusel_wl::STEP_MS,
            Part::Mixed(m) => m.tick(),
        }
    }

    /// How long its ticks are at normal speed.
    pub fn beat(&self) -> Beat {
        match &self.part {
            Part::S4(_) => BEAT,
            Part::S2(_) | Part::Mixed(_) => Beat::new(1000 / S2_MS),
            Part::S3(_) => Beat::new(1000 / S3_MS),
            Part::Wl(_) => Beat::new(1000 / wusel_wl::STEP_MS),
        }
    }

    /// Run one tick with everybody's orders (issuing player, order). What the
    /// rules forbid does nothing, on every machine alike; so do orders for
    /// another game.
    pub fn step(&mut self, orders: &[(u8, Order)]) {
        let mut refused = Vec::new();
        for (issuer, order) in orders {
            match order {
                Order::Computer { player, computer } if *issuer == 0 => self.set_computer(*player, computer.clone()),
                // the game's own way to say it
                Order::S4(S4Command::SetAi { player, .. }) if *issuer == 0 => self.set_guest_computer(*player, None),
                _ => {}
            }
        }
        match &mut self.part {
            Part::S4(g) => g.step(&s4_orders(&self.computers, orders)),
            Part::S2(g) => {
                refused = s2_orders(g, orders);
                g.step();
                add_news(&mut self.s2_news, g.now(), g.take_notes());
            }
            Part::Mixed(m) => {
                if let Some(g) = &mut m.s2 {
                    refused = s2_orders(g, orders);
                }
                if let Some((g, _)) = &mut m.s3 {
                    refused.extend(s3_orders(g, orders));
                }
                let news = m.step(s4_orders(&self.computers, orders));
                let tick = m.tick();
                add_news(&mut self.s2_news, tick, news.s2);
                add_news(&mut self.s3_news, tick, news.s3);
            }
            Part::S3(g) => {
                refused = s3_orders(g, orders);
                for _ in 0..S3_STEPS {
                    g.step();
                }
                add_news(&mut self.s3_news, g.now / S3_MS, g.take_notices());
            }
            Part::Wl(g) => {
                for (player, order) in orders {
                    if let Order::Wl(o) = order
                        && !g.obey(*player, o)
                    {
                        log::debug!("player {player}: {o:?} is not possible");
                        refused.push(Refusal { player: *player, order: order.clone(), why: Why::Wl });
                    }
                }
                g.step();
                add_news(&mut self.wl_news, g.time / wusel_wl::STEP_MS, g.take_notes());
            }
        }
        let tick = self.tick();
        add_news(&mut self.refused, tick, refused);
        self.take_signals(orders);
        self.take_lines(orders);
        self.take_votes(orders);
        self.take_cheats(orders);
        self.give_gifts(tick);
        self.take_answers(orders);
        self.run_scripts();
        self.run_race();
        let minute = (self.seconds() / 60) as u32;
        if self.chronicle.wants(minute) {
            let all = self.figures();
            Arc::make_mut(&mut self.chronicle).add(minute, &all);
        }
        if tick % self.beat().per_second() == 0 {
            self.write_ends(false);
        }
        if let Part::Wl(g) = &self.part
            && self.diary.wants(g.time)
        {
            Arc::make_mut(&mut self.diary).look(g);
        }
    }

    /// What computer players get for nothing. It depends on nothing but the state of the match,
    /// so it goes on when the host changes.
    fn give_gifts(&mut self, tick: u32) {
        let beat = self.beat();
        let seats = (0u8..).zip(&self.computers);
        let due: Vec<(u8, ai::Gift)> = seats.flat_map(|(i, c)| c.iter().flat_map(move |c| c.gifts_at(tick, beat).map(move |g| (i, g)))).collect();
        for (i, gift) in due {
            self.give(i, gift.cheat, gift.amount);
        }
        if tick == 1 {
            let heads: Vec<(u8, ai::Head)> = (0u8..).zip(&self.computers).filter_map(|(i, c)| Some((i, c.as_ref()?.head()?))).collect();
            let free = self.s4().is_some_and(|g| !g.script.setup.campaign);
            let better = |c: &Computer| self.s4().is_some_and(|g| g.tweaks.sturdy_computers) || c.is_ours();
            let plain = |i: &u8| self.s4().and_then(|g| g.script.setup.slots.get(usize::from(*i))).is_some_and(|s| s.kind == Slot::PLAIN);
            let own: Vec<(u8, ai::Head)> = (0..self.players()).filter(|i| free && !plain(i)).filter_map(|i| Some((i, self.computer(i + 1).filter(better)?.own_head()?))).collect();
            heads.into_iter().chain(own).for_each(|(i, head)| self.give_head(i, head));
        }
    }

    fn give_head(&mut self, i: u8, head: ai::Head) {
        // (in Settlers IV there are builders and tools among it, and beds for all of them)
        if self.game_of(i + 1) == GameId::S4
            && let Some(g) = self.s4_mut()
        {
            // (the tower first: later the goods lie where it could stand)
            if head.tower {
                g.gift_tower(i + 1);
            }
            return g.gift_start(i + 1, head.goods, head.people, head.soldiers);
        }
        for (what, n) in [(Cheat::Goods, head.goods), (Cheat::Settlers, head.people), (Cheat::Soldiers, head.soldiers)] {
            self.give(i, what, n);
        }
    }

    /// Player `i`, counted from 0, gets so much for nothing. (In Widelands nobody does.)
    pub(crate) fn give(&mut self, i: u8, what: Cheat, n: u16) {
        let game = self.game_of(i + 1);
        let (mut s4, mut s2, mut s3) = (None, None, None);
        match &mut self.part {
            Part::S4(g) => s4 = Some(&mut **g),
            Part::S2(g) => s2 = Some(&mut **g),
            Part::S3(g) => s3 = Some(&mut **g),
            Part::Wl(_) => {}
            // (only by the rules the player plays by)
            Part::Mixed(m) => match game {
                GameId::S2 => s2 = m.s2.as_mut(),
                GameId::S3 => s3 = m.s3.as_mut().map(|(g, _)| g),
                _ => s4 = Some(&mut m.s4),
            },
        }
        match what {
            Cheat::Goods => {
                s4.into_iter().for_each(|g| g.gift_goods(i + 1, n));
                s2.into_iter().for_each(|g| g.gift_goods(i, n));
                s3.into_iter().for_each(|g| g.gift_goods(i, n));
            }
            Cheat::Soldiers => {
                s4.into_iter().for_each(|g| g.gift_soldiers(i + 1, n));
                s2.into_iter().for_each(|g| g.gift_soldiers(i, n));
                s3.into_iter().for_each(|g| g.gift_soldiers(i, n));
            }
            Cheat::Settlers => {
                s4.into_iter().for_each(|g| g.gift_settlers(i + 1, n));
                s2.into_iter().for_each(|g| g.gift_settlers(i, n));
                s3.into_iter().for_each(|g| g.gift_settlers(i, n));
            }
            Cheat::Sight | Cheat::Mines | Cheat::Strength | Cheat::Start => {}
        }
    }

    /// Number of players (tribes, not people).
    pub fn players(&self) -> u8 {
        let n = match &self.part {
            Part::S4(g) => g.players.len(),
            Part::S2(g) => g.players.len(),
            Part::S3(g) => g.players.len(),
            // (its first one is nobody)
            Part::Wl(g) => g.players.len() - 1,
            Part::Mixed(m) => m.s4.players.len(),
        };
        n as u8
    }

    /// Somebody plays here, people or a computer player: no closed place.
    pub fn plays(&self, player: u8) -> bool {
        let at = usize::from(player).wrapping_sub(1);
        match &self.part {
            // (old savegames do not say)
            Part::S4(g) => {
                let slots = &g.script.setup.slots;
                at < g.players.len() && (slots.is_empty() || slots.get(at).is_some_and(|s| s.kind != 0))
            }
            Part::S2(g) => g.players.get(at).is_some_and(|p| p.is_used()),
            Part::S3(g) => g.players.get(at).is_some_and(|p| p.playing),
            Part::Wl(g) => player > 0 && g.players.get(usize::from(player)).is_some_and(|p| p.plays),
            Part::Mixed(m) => {
                m.plays_s2(player) || m.plays_s3(player) || m.s4.script.setup.slots.get(at).is_some_and(|s| s.kind != 0)
            }
        }
    }

    /// What a player plays.
    pub fn tribe(&self, player: u8) -> Tribe {
        let at = usize::from(player).wrapping_sub(1);
        let of_s2 = |g: &S2| {
            if g.players.get(at).is_some_and(|p| p.is_first()) {
                return (GameId::S1, Some(0));
            }
            let nation = g.players.get(at).map(|p| p.nation);
            (GameId::S2, S2_NATIONS.iter().position(|n| Some(*n) == nation).map(|i| i as u8))
        };
        let of_s3 = |g: &S3| {
            let people = g.players.get(at).map(|p| p.people);
            (GameId::S3, S3_PEOPLES.iter().position(|n| Some(*n) == people).map(|i| i as u8))
        };
        let (game, number) = match &self.part {
            Part::S4(g) => (GameId::S4, Some(g.tribe_of(player))),
            Part::S2(g) => of_s2(g),
            Part::S3(g) => of_s3(g),
            Part::Mixed(m) => match (m.s2(), m.s3()) {
                (Some(g), _) if m.plays_s2(player) => of_s2(g),
                (_, Some(g)) if m.plays_s3(player) => of_s3(g),
                _ => (GameId::S4, Some(m.s4.tribe_of(player))),
            },
            Part::Wl(g) => {
                let name = g.players.get(usize::from(player)).map(|p| g.data.tribes[usize::from(p.tribe)].name.as_str());
                (GameId::Wl, WL_TRIBES.iter().position(|n| Some(*n) == name).map(|i| i as u8))
            }
        };
        Tribe { game, number: number.unwrap_or_default() }
    }

    /// The computer player on a seat; `None`: people play there, or nobody.
    pub fn computer(&self, player: u8) -> Option<Computer> {
        self.guest_computer(player).cloned().or_else(|| match self.s4() {
            Some(g) if g.ai_level(player) > 0 => {
                let level = g.ai_level(player);
                let chosen = self.seat(player).filter(|c| c.level_by_rules() == Some(level)).cloned();
                Some(chosen.unwrap_or_else(|| Computer::new(ai::S4_OWN, level)))
            }
            _ => None,
        })
    }

    /// Its level, 0 for people.
    pub fn ai_level(&self, player: u8) -> u8 {
        self.computer(player).map_or(0, |c| c.level)
    }

    /// The computer player on a seat if it is not part of the rules, but
    /// somebody has to run it (see [`ai::Crew`]).
    pub fn guest_computer(&self, player: u8) -> Option<&Computer> {
        self.seat(player).filter(|c| c.level_by_rules().is_none())
    }

    /// What was chosen for a seat, if it is more than the rules know themselves.
    fn seat(&self, player: u8) -> Option<&Computer> {
        self.computers.get(usize::from(player).checked_sub(1)?)?.as_ref()
    }

    fn set_guest_computer(&mut self, player: u8, computer: Option<Computer>) {
        let Some(at) = usize::from(player).checked_sub(1).filter(|&at| at < usize::from(self.players())) else { return };
        if self.computers.len() <= at && computer.is_some() {
            self.computers.resize(at + 1, None);
        }
        if let Some(c) = self.computers.get_mut(at) {
            *c = computer;
        }
    }

    /// Let a computer player have a seat, or give it to people (`None`),
    /// before the match runs. Afterwards it takes an [`Order::Computer`].
    pub fn set_computer(&mut self, player: u8, computer: Option<Computer>) {
        let own = computer.as_ref().and_then(Computer::level_by_rules);
        let classic = computer.as_ref().is_some_and(|c| c.ai == ai::S4_CLASSIC);
        if let Some(g) = self.s4_mut().filter(|g| !g.is_guest(player)) {
            g.set_ai_classic(player, classic);
            g.set_ai(player, own.unwrap_or(0));
        }
        // (the rules know their own by its level; only the match knows about gifts)
        self.set_guest_computer(player, computer.filter(|c| own.is_none() || classic || !c.gifts.is_empty() || c.head().is_some()));
    }

    /// The order for a seat whose people are gone: some computer player that
    /// can plays on. (No order will do if there is none for the tribe.)
    pub fn computer_takes(&self, player: u8) -> Order {
        Order::Computer { player, computer: ai::stand_in(self.tribe(player)) }
    }

    /// The order that gives a seat back to people.
    pub fn people_take(player: u8) -> Order {
        Order::Computer { player, computer: None }
    }

    pub fn defeated(&self, player: u8) -> bool {
        let at = usize::from(player).wrapping_sub(1);
        match &self.part {
            Part::S4(g) => g.defeated(player),
            Part::S2(g) => g.players.get(at).is_some_and(|p| p.defeated),
            Part::S3(g) => g.players.get(at).is_some_and(|p| p.lost),
            Part::Wl(g) => self.plays(player) && g.is_out(player),
            // (each game is told about the players of the others)
            Part::Mixed(m) => match (m.s2(), m.s3()) {
                (Some(g), _) if m.plays_s2(player) => g.players.get(at).is_some_and(|p| p.defeated),
                (_, Some(g)) if m.plays_s3(player) => g.players.get(at).is_some_and(|p| p.lost),
                _ => m.s4.defeated(player),
            },
        }
    }

    /// The rules have made this player a winner. Only those of Settlers I to III do
    /// it by themselves, and the win conditions of Widelands; Settlers II's missions
    /// and Settlers IV's scripts have their own words for it.
    pub fn won(&self, player: u8) -> bool {
        let at = usize::from(player).wrapping_sub(1);
        match &self.part {
            Part::S3(g) => g.players.get(at).is_some_and(|p| p.won),
            Part::S2(g) => g.winners.contains(at),
            Part::Wl(g) => {
                // (a scenario goes on after it is won)
                let solved = |s: &wusel_wl::script::Script| s.campaign && s.player == player && !s.solved.is_empty();
                g.script.as_ref().is_some_and(|s| solved(s) || s.ending(player).is_some_and(|e| e.won))
            }
            // (it knows who is left in the other games)
            Part::Mixed(m) if m.plays_s3(player) => m.s3().and_then(|g| g.players.get(at)).is_some_and(|p| p.won),
            _ => false,
        }
    }

    /// Which player sits at this machine. Scripts ask for it; it is not part
    /// of the shared state and is lost with every state that is loaded.
    pub fn set_local_player(&mut self, player: u8) {
        if let Some(g) = self.s4_mut() {
            g.script.local_player = player;
        }
    }

    /// The player who was set last. Nothing without Settlers IV: only its scripts ask.
    pub fn local_player(&self) -> Option<u8> {
        self.s4().map(|g| g.script.local_player)
    }

    /// Hash of the whole state: equal on every machine.
    pub fn state_hash(&self) -> u64 {
        let hash = match &self.part {
            Part::S4(g) => g.state_hash(),
            Part::S2(g) => g.hash(),
            Part::S3(g) => g.hash(),
            Part::Wl(g) => g.hash(),
            Part::Mixed(m) => m.hash(),
        };
        let hash = match &self.race {
            Some(race) => fnv(hash, &bincode::serialize(race).unwrap_or_default()),
            None => hash,
        };
        let hash = match self.cheats.used() {
            true => fnv(hash, &bincode::serialize(&self.cheats).unwrap_or_default()),
            false => hash,
        };
        let hash = match self.accord.is_empty() {
            true => hash,
            false => fnv(hash, &bincode::serialize(&self.accord).unwrap_or_default()),
        };
        match &self.scripts {
            Some(scripts) => fnv(hash, &bincode::serialize(&**scripts).unwrap_or_default()),
            None => hash,
        }
    }

    /// Hash of the tick and the random generator only: cheap enough for
    /// every second of a big match, and any difference reaches the generator
    /// soon.
    pub fn quick_hash(&self) -> u64 {
        fnv(FNV ^ self.tick() as u64, &self.dice())
    }

    /// Where the random numbers of the match are now.
    pub fn dice(&self) -> Vec<u8> {
        let rng = match &self.part {
            Part::S4(g) => bincode::serialize(&g.rng),
            Part::S2(g) => bincode::serialize(&g.rng),
            Part::S3(g) => bincode::serialize(&g.quick_hash()),
            Part::Wl(g) => bincode::serialize(&g.rng),
            Part::Mixed(m) => match (m.s2(), m.s3()) {
                (Some(s2), None) => bincode::serialize(&(&s2.rng, &m.s4.rng)),
                (s2, s3) => bincode::serialize(&(s2.map(|g| &g.rng), &m.s4.rng, s3.map(S3::quick_hash))),
            },
        };
        let mut dice = rng.unwrap_or_default();
        for s in self.scripts.iter().flat_map(|s| s.all()) {
            dice.extend(s.dice.to_le_bytes());
        }
        dice
    }

    /// Hashes of the state's parts by name, to tell where two machines began
    /// to differ.
    pub fn part_hashes(&self) -> Vec<(&'static str, u64)> {
        fn h<T: Serialize>(name: &'static str, v: &T) -> (&'static str, u64) {
            (name, fnv(FNV, &bincode::serialize(v).unwrap_or_default()))
        }
        match &self.part {
            Part::Mixed(m) => vec![
                ("Settlers II", m.s2().map_or(0, S2::hash)),
                ("Settlers III", m.s3().map_or(0, S3::hash)),
                h("rng", &m.s4.rng),
                h("world", &m.s4.world),
                h("entities", &m.s4.entities),
                h("military", &m.s4.mil),
                ("Settlers IV", m.s4.state_hash()),
                h("link", &m.rest),
                h("link of Settlers III", &m.s3.as_ref().map(|(_, link)| link)),
            ],
            Part::S4(g) => vec![
                h("rng", &g.rng),
                h("world", &g.world),
                h("entities", &g.entities),
                h("scheduler", &g.sched),
                h("players", &g.players),
                h("requests", &g.requests),
                h("script", &g.script),
                h("military", &g.mil),
            ],
            Part::S2(g) => vec![
                h("rng", &g.rng),
                h("world", &g.world),
                h("events", &g.events),
                h("players", &g.players),
                ("everything", g.hash()),
            ],
            Part::S3(g) => vec![
                h("movables", &g.movables),
                h("buildings", &g.buildings),
                h("objects", &g.objects),
                h("economy", &g.economy),
                h("players", &g.players),
                ("everything", g.hash()),
            ],
            Part::Wl(g) => vec![h("rng", &g.rng), h("ground", &g.ground), h("players", &g.players), ("everything", g.hash())],
        }
    }

    /// The state for other machines and replays of this very version (for
    /// savegames see the client's `savegame`): the game's number, length and
    /// state, then [`Match::extras`].
    pub fn to_bytes(&self) -> Vec<u8> {
        let (id, state) = match &self.part {
            Part::S4(g) => {
                let mut state = wusel_game::SAVE_FORMAT.to_le_bytes().to_vec();
                bincode::serialize_into(&mut state, g).expect("serialize game");
                (GameId::S4 as u8, state)
            }
            Part::S2(g) => (GameId::S2 as u8, g.save().expect("serialize game")),
            Part::S3(g) => (GameId::S3 as u8, g.save()),
            Part::Wl(g) => (GameId::Wl as u8, g.save()),
            Part::Mixed(m) if m.is_of_two() => (MIXED, m.to_bytes()),
            Part::Mixed(m) => (MANY, m.to_bytes()),
        };
        let mut out = vec![id];
        out.extend_from_slice(&(state.len() as u64).to_le_bytes());
        out.extend_from_slice(&state);
        out.extend(self.extras());
        out
    }

    /// Everything but the state of the games: colours, computer players,
    /// changed numbers, the look of the land and how everybody was doing. (A savegame of Settlers IV has the game's state in its
    /// own format.)
    pub fn extras(&self) -> Vec<u8> {
        let extras = Extras {
            colors: self.colors.clone(),
            computers: self.computers.clone(),
            changes: self.changes.clone(),
            scenery: self.scenery.clone(),
            scenario: self.scenario.clone(),
            guises: self.guises.clone(),
            race: self.race.clone(),
            cheats: self.cheats.clone(),
            tempers: self.tempers.clone(),
            scripts: script::Saved(self.scripts.clone()),
            steeper: self.s4().map_or(0, Game::steeper),
            accord: self.accord.clone(),
        };
        let mut out = save_layout::SAVE_FORMAT.to_le_bytes().to_vec();
        bincode::serialize_into(&mut out, &(extras, &*self.chronicle, &*self.diary)).expect("serialize extras");
        let checksum = fnv(FNV, &out);
        out.extend_from_slice(&checksum.to_le_bytes());
        out
    }

    /// Give a match whose state was read by itself what [`Match::extras`] had.
    /// Its rules get the changed numbers.
    pub fn set_extras(&mut self, bytes: &[u8]) -> Result<(), String> {
        let (extras, chronicle, diary, format) = Extras::read(bytes)?;
        self.add(extras);
        (self.chronicle, self.diary) = (Arc::new(chronicle), Arc::new(diary));
        self.begin_late(format);
        Ok(())
    }

    fn add(&mut self, extras: Extras) {
        (self.colors, self.computers) = (extras.colors, extras.computers);
        (self.scenery, self.scenario, self.guises) = (extras.scenery, extras.scenario, extras.guises);
        self.accord = extras.accord;
        (self.race, self.cheats, self.tempers, self.scripts) = (extras.race, extras.cheats, extras.tempers, extras.scripts.0);
        self.tell_cheats();
        // (nobody relies on the length)
        self.computers.truncate(usize::from(self.players()));
        self.changes = extras.changes;
        self.changes.retain(|_, c| !c.is_empty());
        // (the states of Settlers II and III know their changes themselves)
        if let Some(g) = self.s2() {
            let (changes, first) = (g.numbers().changes().clone(), g.first_numbers().changes().clone());
            self.note_changes(GameId::S2, changes);
            self.note_changes(GameId::S1, first);
        }
        if let Some(g) = self.s3() {
            let changes = g.numbers().changes().clone();
            self.note_changes(GameId::S3, changes);
        }
        let changes = self.changes.get(&GameId::S4).cloned().unwrap_or_default();
        if let Some(g) = self.s4_mut() {
            g.set_steeper(extras.steeper);
            let rules = g.rules();
            if rules.changes != changes {
                g.rebuild_derived(changed_rules(&rules, &changes));
            }
        }
    }

    /// The rules that its states need ([`Match::from_bytes`]).
    pub fn book(&self) -> Rulebook {
        Rulebook { s4: self.s4().and_then(|g| g.rules.clone()), wl: self.wl().map(|g| g.data.clone()) }
    }

    pub fn from_bytes(b: &[u8], book: &Rulebook) -> Result<Match, String> {
        let (&id, r) = b.split_first().ok_or("the state is empty")?;
        let (len, r) = r.split_first_chunk::<8>().ok_or("the state is cut short")?;
        let len = usize::try_from(u64::from_le_bytes(*len)).map_err(|e| e.to_string())?;
        let (state, extras) = r.split_at_checked(len).ok_or("the state is cut short")?;
        let (extras, chronicle, diary, format) = Extras::read(extras)?;
        let mut m: Match = match GameId::from_number(id) {
            _ if id == MIXED || id == MANY => {
                let rules = book.s4_with(extras.changes.get(&GameId::S4))?;
                Mixed::from_bytes(state, id == MIXED, |g| g.rebuild_derived(rules))?.into()
            }
            Some(GameId::S4) => {
                let rules = book.s4_with(extras.changes.get(&GameId::S4))?;
                // the first format did not say how the state was written: always in the fifth way
                let (format, state) = match format {
                    1 => (5, state),
                    _ => {
                        let (format, state) = state.split_first_chunk::<4>().ok_or("the state is cut short")?;
                        (u32::from_le_bytes(*format), state)
                    }
                };
                let (mut g, from) = wusel_game::save_layout::HISTORY.read::<Game>(state, format)?;
                if let Some(from) = from {
                    wusel_game::save_layout::upgrade(&mut g, from.format);
                }
                g.rebuild_derived(rules);
                g.into()
            }
            Some(GameId::S2) => S2::load(state).map_err(|e| e.to_string())?.into(),
            Some(GameId::S3) => S3::load(state).map_err(|e| e.to_string())?.into(),
            Some(GameId::Wl) => Wl::load(state, book.wl(&extras.scenario)?)?.into(),
            // (those states have the number of the second game)
            Some(GameId::S1) => return Err("a state of The Settlers of no version".into()),
            None => return Err(format!("the match needs a game this version does not know ({id})")),
        };
        m.add(extras);
        (m.chronicle, m.diary) = (Arc::new(chronicle), Arc::new(diary));
        m.begin_late(format);
        Ok(m)
    }
}

/// In place of a game's number: a state of Settlers II and IV on one map.
const MIXED: u8 = 24;
/// The same with Settlers III, or any other games besides Settlers IV.
const MANY: u8 = 25;

/// Gives the orders for Settlers III. Answers with those that its rules do not allow.
fn s3_orders(g: &mut S3, orders: &[(u8, Order)]) -> Vec<Refusal> {
    let mut refused = Vec::new();
    for (p, o) in orders {
        if let (Order::S3(c), Some(player)) = (o, p.checked_sub(1))
            && let Err(why) = g.apply(player, c)
        {
            log::debug!("player {p}: {c:?}: {why:?}");
            refused.push(Refusal { player: *p, order: o.clone(), why: Why::S3(why) });
        }
    }
    refused
}

/// Gives the orders for Settlers II. Answers with those that its rules do not allow.
fn s2_orders(g: &mut S2, orders: &[(u8, Order)]) -> Vec<Refusal> {
    let mut refused = Vec::new();
    for (p, o) in orders {
        if let (Order::S2(c), Some(player)) = (o, p.checked_sub(1))
            && let Err(why) = g.command(player, c)
        {
            log::debug!("player {p}: {c:?}: {why:?}");
            refused.push(Refusal { player: *p, order: o.clone(), why: Why::S2(why) });
        }
    }
    refused
}

/// The orders for Settlers IV.
fn s4_orders(computers: &[Option<Computer>], orders: &[(u8, Order)]) -> Vec<(u8, S4Command)> {
    let own = |(p, o): &(u8, Order)| if let Order::S4(c) = o { Some((*p, allowed(computers, c)?)) } else { None };
    orders.iter().filter_map(own).collect()
}

/// An order for Settlers IV as the match lets it pass. How a computer player from outside may
/// steer the one of the rules depends on the cheats that its seat shows to everybody, not on
/// what its host says.
fn allowed(computers: &[Option<Computer>], c: &S4Command) -> Option<S4Command> {
    let seat = |player: u8| computers.get(usize::from(player).checked_sub(1)?)?.as_ref().filter(|c| c.level_by_rules().is_none());
    let mut c = c.clone();
    match &mut c {
        S4Command::SteerAi { player, steer, .. } => {
            let has = &seat(*player)?.cheats;
            let without = [(Cheat::Mines, dial::FAIR_MINES), (Cheat::Strength, dial::FAIR_STRENGTH), (Cheat::Sight, dial::FAIR_SIGHT)];
            let fair = without.iter().filter(|(cheat, _)| !has.contains(cheat)).map(|(_, f)| f).sum();
            steer.dials.retain(|d| d.0 != dial::FAIR);
            steer.dials.insert(0, (dial::FAIR, fair));
        }
        S4Command::AiAttack { player, .. } => {
            seat(*player)?;
        }
        _ => {}
    }
    Some(c)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn small_match() -> Option<(Match, Rulebook)> {
        let d = wusel_formats::install::find()?;
        let rules = Arc::new(Rules::load(&d, false).unwrap());
        let map = wusel_formats::map::MapFile::open(&d.join("Map/Campaign/roman01.map")).unwrap();
        Some((Game::from_map(&map, rules.clone()).unwrap().into(), rules.into()))
    }

    /// A state written and read back is the same and runs on the same.
    #[test]
    fn bytes_and_back() {
        let Some((mut a, book)) = small_match() else { return };
        for _ in 0..50 {
            a.step(&[]);
        }
        let mut b = Match::from_bytes(&a.to_bytes(), &book).unwrap();
        assert_eq!(a.state_hash(), b.state_hash());
        let order = [(1, Order::from(S4Command::Wander { player: 1, on: true }))];
        a.step(&order);
        b.step(&order);
        for _ in 0..200 {
            a.step(&[]);
            b.step(&[]);
        }
        assert_eq!((a.tick(), a.state_hash(), a.quick_hash()), (251, b.state_hash(), b.quick_hash()));
        assert_eq!(a.part_hashes(), b.part_hashes());
    }

    /// What is written down for the statistics is never read by the rules: a machine that has
    /// lost all of it plays the same match, with the same check sums.
    #[test]
    fn the_chronicle_changes_nothing() {
        let Some((mut a, book)) = small_match() else { return };
        let mut b = Match::from_bytes(&a.to_bytes(), &book).unwrap();
        let minutes = a.beat().minutes(3);
        for _ in 0..=minutes {
            a.step(&[]);
            b.step(&[]);
            b.chronicle = Arc::default();
        }
        assert!(a.chronicle().curve(1, chronicle::Number::Land).count() > 2, "nothing was written down");
        assert_eq!((a.state_hash(), a.quick_hash()), (b.state_hash(), b.quick_hash()));
        assert_eq!(a.part_hashes(), b.part_hashes());
    }

    /// Damaged states, unknown games and missing files are errors, never
    /// panics: these bytes come from the network.
    #[test]
    fn bad_bytes_are_refused() {
        let Some((m, book)) = small_match() else { return };
        let b = m.to_bytes();
        assert!(Match::from_bytes(&[], &book).is_err());
        assert!(Match::from_bytes(&b[..5], &book).is_err());
        assert!(Match::from_bytes(&b[..b.len() - 1], &book).is_err());
        let e = Match::from_bytes(&b, &Rulebook::default()).err().unwrap();
        assert!(e.contains("Settlers IV"), "{e}");
        let mut unknown = b.clone();
        unknown[0] = 250;
        assert!(Match::from_bytes(&unknown, &book).err().unwrap().contains("250"));
        let mut huge = b;
        huge[1..9].copy_from_slice(&u64::MAX.to_le_bytes());
        assert!(Match::from_bytes(&huge, &book).is_err());
    }
}
