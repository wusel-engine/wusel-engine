//! A match being arranged: the map, who plays where with which tribe, the
//! rules. The free play screen shows it, a network lobby shares it: the host
//! holds the [`Setup`], everybody else sends [`Wish`]es and gets the whole
//! setup back after every change.
//!
//! People and tribes are counted separately: a machine can bring several
//! people (split screen), several people can play one tribe together, and
//! people without a place watch.

pub mod lessons;
pub mod random;

use crate::ai::{self, Computer, Temper};
use crate::cheats::{MARK, is_marked, marked};
use crate::mixed::{Mixed, PartS2, PartS3};
use crate::modes::{Mode, Unfit};
use crate::repeat::{Repeat, most_players};
use crate::starts::{Node, Starts};
use crate::{AllChanges, Changes, GameId, Match, Rulebook, Scenery, files, options};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;
use wusel_formats::map::MapFile;
use wusel_formats_s1::map::{Map as S1Map, World};
use wusel_formats_s2::Map as S2Map;
use wusel_formats_s3::map::{MapFile as S3Map, StartGoods};
use wusel_formats_wl::map::Map as WlMap;
use wusel_game::game::Game;
use wusel_game::grid::Pos as S4Pos;
use wusel_game::script::{GameSetup, Slot};
use wusel_map::doc::{Document, Game as Ground};
use wusel_players::Handicap;
use wusel_s2::first::Level;
use wusel_s2::geometry::Pt;
use wusel_s2::settings as s2;
use wusel_s3::kinds::People as S3People;

mod take;

pub use take::Keeper;

/// The smallest start: hardly more than the first houses need.
pub const MINIMAL: u8 = 4;
/// The same with a small reserve.
pub const MINIMAL_PLUS: u8 = 5;
/// The values of [`Setup::goods`], from the smallest start to the richest. (The two smallest came
/// later, and saved numbers keep their meaning.)
pub const GOODS: [u8; 5] = [MINIMAL, MINIMAL_PLUS, 1, 2, 3];

/// This value of [`Setup::goods`], or the nearest there is.
pub fn known_goods(goods: u8) -> u8 {
    if GOODS.contains(&goods) { goods } else { goods.clamp(1, 3) }
}

/// What computer players have at this value of [`Setup::goods`]: they do not know how to get by with less than
/// few. (The other games do this by themselves.)
fn computers_goods(goods: u8) -> u8 {
    if [MINIMAL, MINIMAL_PLUS].contains(&goods) { 1 } else { goods }
}

/// The supplies of a castle of Settlers I, from 0 to [`Level::MOST`]: the smallest start is the
/// smallest the game knows.
fn s1_supplies(goods: u8) -> u8 {
    match known_goods(goods) {
        MINIMAL => 0,
        MINIMAL_PLUS => 5,
        n => 10 * n,
    }
}

/// Most people of one machine: one screen shows no more views.
pub const MAX_LOCAL: usize = 12;
/// Numbers of colours (`wusel_formats::gfx::player_color`): one for everybody. How many of them
/// people choose from tells [`Setup::colors`].
pub const COLORS: u8 = crate::MOST_PLAYERS as u8;
/// Names are cut to this many characters.
const NAME: usize = 32;

/// What a colour is for a player who may choose it ([`Setup::wear`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wear {
    Free,
    /// They have it already.
    Own,
    /// This computer player has it, and takes the old one in exchange.
    Swap(u8),
    /// This player has it: people, who keep it.
    Taken(u8),
    /// This player has one that would be mixed up with it.
    Alike(u8),
}

/// A tribe of one of the games, by its number there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Tribe {
    pub game: GameId,
    pub number: u8,
}

/// The Dark Tribe of Settlers IV. The original has it as the enemy of its
/// campaigns only; the option `dark_tribe` makes it a tribe to choose
/// ([`Setup::offered`]). Chance never draws it.
pub const DARK_TRIBE: Tribe = Tribe { game: GameId::S4, number: 3 };

impl GameId {
    /// The numbers of the game's own tribes that people can choose. (Those of other games
    /// follow in [`GameId::adopted`].)
    pub fn tribes(self) -> &'static [u8] {
        match self {
            GameId::S1 => &[0],
            GameId::S2 | GameId::S3 => &[0, 1, 2, 3],
            // 3 is the Dark Tribe ([`DARK_TRIBE`])
            GameId::S4 => &[0, 1, 2, 4],
            GameId::Wl => &[0, 1, 2, 3, 4],
        }
    }

    /// The games whose tribes can play on a map of this one, its own first. See
    /// [`mixed`](crate::mixed).
    pub fn guests(self) -> &'static [GameId] {
        match self {
            GameId::S4 => &[GameId::S4, GameId::S2, GameId::S3],
            GameId::S1 => &[GameId::S1],
            GameId::S2 => &[GameId::S2],
            GameId::S3 => &[GameId::S3, GameId::S4, GameId::S2],
            GameId::Wl => &[GameId::Wl],
        }
    }

    /// The games whose rules a map of this one can be played by, its own first: then all tribes
    /// of the match are of that game ([`Setup::set_rules`]).
    pub fn rules(self) -> &'static [GameId] {
        match self {
            GameId::S1 => &[GameId::S1],
            // (Widelands reads these maps, too)
            GameId::S2 => &[GameId::S2, GameId::Wl],
            GameId::S3 => &[GameId::S3],
            GameId::S4 => &[GameId::S4],
            GameId::Wl => &[GameId::Wl],
        }
    }
}

/// The map to play. Only the host needs its file: everybody else gets the
/// whole match when it starts. The checksum says which map it is, never the
/// name: two maps may be called the same, and one map differently. 0: an older
/// release did not say.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Map {
    pub game: GameId,
    pub name: String,
    pub checksum: u64,
}

/// A start position, the player number of the match.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Place {
    /// `None`: drawn at random when the match starts.
    pub tribe: Option<Tribe>,
    /// The map decides about the tribe.
    pub fixed: bool,
    /// Players of the same team are allies; 0: nobody's.
    pub team: u8,
    pub color: u8,
    /// The computer player here; `None`: people, if any.
    pub computer: Option<Computer>,
    /// Nobody may take it.
    pub closed: bool,
    /// Where the settlement begins; `None`: where the map says, or not chosen
    /// yet ([`Starts`]).
    pub at: Option<Node>,
    /// Whose pictures it has; `None`: those of its own tribe ([`crate::guise`]).
    pub guise: Option<Tribe>,
    /// Of the computer player here.
    #[serde(default)]
    pub temper: Temper,
    /// The computer player here has its tribe from the option [`crate::same_tribes`]; nobody chose it.
    #[serde(default)]
    pub given: bool,
    /// As the host wants it; what counts is [`Setup::handicap`].
    #[serde(default)]
    pub handicap: Handicap,
    /// The computer player here begins with what a person begins with ([`Setup::has_start_goods`]).
    #[serde(default)]
    pub plain_start: bool,
    /// The computer player here has no more soldiers than this until the peace is over, 0: as many as it can
    /// ([`Setup::most_soldiers`]).
    #[serde(default)]
    pub most_soldiers: u16,
}

impl Place {
    /// The highest limit of soldiers a host can set.
    pub const MOST_SOLDIERS: u16 = 500;
}

/// A machine that takes part. The host is number 0.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Machine {
    pub number: u32,
    pub name: String,
    /// The games whose files it has.
    pub games: Vec<GameId>,
    /// What it can give to a match, in MB; 0: not known.
    pub memory: u32,
    /// The release that runs there, if some of its rules are not the host's.
    #[serde(default)]
    pub release: String,
    /// The games whose files it has, but that go another way there. (They are not in `games`.)
    #[serde(default)]
    pub apart: Vec<GameId>,
    /// The same for what holds several games in one match together.
    #[serde(default)]
    pub unmixed: bool,
    /// When the account of its first person was made (Unix time); 0: not known, or it has none.
    #[serde(default)]
    pub since: i64,
    /// And for the scripts of maps and modes.
    #[serde(default)]
    pub unscripted: bool,
    /// Its release knows nothing of secret matches ([`Setup::is_secret`]): it would write everything down in the open.
    #[serde(default)]
    pub keyless: bool,
}

/// How somebody plays (shown next to the name).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Device {
    #[default]
    Mouse,
    Controller,
    Touch,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Person {
    pub machine: u32,
    /// Which of the machine's people (0: its first).
    pub local: u8,
    pub name: String,
    pub device: Device,
    /// Player number; `None`: watches.
    pub place: Option<u8>,
    pub ready: bool,
}

/// Releases that differ send this to each other, field by field with its name: whoever adds one,
/// here or in anything it contains, writes `#[serde(default)]` above it.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Setup {
    pub map: Map,
    /// Place `i` is player `i + 1`.
    pub places: Vec<Place>,
    pub machines: Vec<Machine>,
    pub people: Vec<Person>,
    /// Goods at the start: 1 few, 2 medium, 3 many, 4 minimal, 5 minimal with a small reserve, see [`GOODS`]
    /// (maps that leave it open).
    pub goods: u8,
    /// Several people may play one tribe together.
    pub shared: bool,
    /// A campaign mission: everybody plays the player's tribe, the others are
    /// the mission's own.
    pub campaign: bool,
    /// Which one: the names of the campaign and the mission in the list of
    /// campaigns (`s2:roman`, `1`). Settlers II finds the script by it.
    pub mission: Option<(String, String)>,
    /// Of a campaign mission: 0 easy, 1 hard.
    pub difficulty: u8,
    /// The options everybody shares (key, value), from the host's preset: the
    /// match begins with them ([`crate::options`]).
    #[serde(deserialize_with = "options_of_today")]
    pub options: Vec<(String, i32)>,
    /// The changed numbers of buildings and units, from the host's preset. A
    /// campaign mission is played with the original ones.
    pub changes: AllChanges,
    /// What a match of Widelands is about; those of other games have none.
    pub wl: Option<WlGame>,
    /// Where the settlements begin.
    pub starts: Starts,
    /// How often the map is there side by side.
    pub repeat: Repeat,
    /// Whose rules and tribes the match has, if not those of the map's game: see [`Setup::rules`].
    pub rules: Option<GameId>,
    /// What the map's script says about itself, if it has one ([`crate::modes`]).
    pub script: Option<Mode>,
    /// In the order in which they were chosen.
    pub modes: Vec<Mode>,
    /// No new match: the people here watch a replay together.
    pub show: Option<Show>,
    /// What the host calls the rules, for the others to read.
    pub called: RulesName,
    /// The tag of the host's language: scripts that ask for one get this, on every machine.
    pub language: String,
    /// What the host's clock shows, in seconds since the beginning of 1970, for scripts that ask.
    pub clock: i64,
}

/// Kept matches and other releases may have written options that are something else now.
fn options_of_today<'de, D: serde::Deserializer<'de>>(from: D) -> Result<Vec<(String, i32)>, D::Error> {
    let mut all: Vec<(String, i32)> = Vec::deserialize(from)?;
    wusel_options::renew_rules(&mut all);
    Ok(all)
}

/// The preset a host plays with. It says nothing about the rules: they are in [`Setup::options`].
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct RulesName {
    /// Of a built-in one, or of the changed version of one: everybody reads its name in their language.
    pub id: String,
    /// Any other: what its owner calls it.
    pub name: String,
    /// The match has something else in places.
    pub changed: bool,
}

/// A replay that the people of a room watch together. As long as they only do that, nobody has a
/// place; to play on, everybody takes one of the settlements as they are at [`Show::from`].
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Show {
    /// All games in the match, whatever its map is from.
    pub games: Vec<GameId>,
    /// In seconds.
    pub length: u32,
    /// What everybody gets from the host: how many bytes, and their checksum.
    pub size: u32,
    pub checksum: u64,
    /// Pausing, the speed and jumps are the host's alone.
    pub host_steers: bool,
    /// Now everybody chooses with which settlement to play on, from this tick on
    /// ([`Setup::take_over`]).
    pub from: Option<u32>,
    /// By this number the room is found again when its host has gone away.
    pub token: u64,
    /// The match that was recorded may still be going on, and this is its number: whoever plays it
    /// must not see this. 0: it is over.
    pub of: u64,
    /// The settlements that have lost by then: nobody can go on with them.
    pub lost: Vec<u8>,
}

/// What a match of Widelands is about, and what everybody begins with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct WlGame {
    /// A number of [`WL_GOALS`].
    pub goal: u8,
    /// A number of [`WL_STARTS`].
    pub start: u8,
    /// For the goals that end after a time.
    pub minutes: u16,
    /// Nobody can attack anybody.
    pub peaceful: bool,
    /// The map has artifacts to find, and ports with a sea between them.
    pub artifacts: bool,
    pub seafaring: bool,
}

/// The files of Widelands' win conditions, in its own order. Never change it.
pub const WL_GOALS: [&str; 8] =
    ["collectors", "wood_gnome", "artifacts", "territorial_time", "territorial_lord", "hq_hunter", "defeat_all", "endless_game"];

/// The files of what a tribe begins with. Never change the order.
pub const WL_STARTS: [&str; 8] =
    ["headquarters", "village", "fortified_village", "trading_outpost", "struggling_outpost", "poor_hamlet", "discovery", "new_world"];

impl Default for WlGame {
    /// Until one is left, with a headquarters.
    fn default() -> WlGame {
        WlGame { goal: 6, start: 0, minutes: 240, peaceful: false, artifacts: false, seafaring: false }
    }
}

impl WlGame {
    fn name(all: &[&'static str], n: u8) -> &'static str {
        all.get(usize::from(n)).copied().unwrap_or(all[0])
    }

    pub fn goal_name(&self) -> &'static str {
        WlGame::name(&WL_GOALS, self.goal)
    }

    pub fn start_name(&self) -> &'static str {
        WlGame::name(&WL_STARTS, self.start)
    }

    /// The numbers of the goals this map allows.
    pub fn goals(&self) -> Vec<u8> {
        (0u8..).zip(WL_GOALS).filter(|g| g.1 != "artifacts" || self.artifacts).map(|g| g.0).collect()
    }

    /// What everybody can begin with here. (Those with ships are not there
    /// yet.)
    pub fn starts(&self) -> Vec<u8> {
        let no_headquarters = ["fortified_village", "poor_hamlet"];
        let fits = |s: &&str| !["discovery", "new_world"].contains(s) && (self.goal_name() != "hq_hunter" || !no_headquarters.contains(s));
        (0u8..).zip(WL_STARTS).filter(|s| fits(&s.1)).map(|s| s.0).collect()
    }

    /// Whether the goal ends after [`WlGame::minutes`].
    pub fn timed(&self) -> bool {
        ["collectors", "wood_gnome", "territorial_time"].contains(&self.goal_name())
    }

    /// Whether nobody needs to fight for the goal.
    pub fn can_be_peaceful(&self) -> bool {
        !["hq_hunter", "defeat_all"].contains(&self.goal_name())
    }

    /// Without what does not go together.
    pub fn fitting(mut self) -> WlGame {
        if !self.goals().contains(&self.goal) {
            self.goal = WlGame::default().goal;
        }
        if !self.starts().contains(&self.start) {
            self.start = 0;
        }
        self.minutes = self.minutes.clamp(10, 24 * 60);
        self.peaceful &= self.can_be_peaceful();
        self
    }

    /// The same wishes for another map.
    pub fn on(self, map: WlGame) -> WlGame {
        WlGame { artifacts: map.artifacts, seafaring: map.seafaring, ..self }.fitting()
    }
}

/// A map's file, read by its game's reader.
pub enum MapData {
    S4(Box<MapFile>),
    S2(Box<S2Map>),
    S3(Box<S3Map>),
    Wl(Box<WlMap>),
    S1(Box<FirstWorld>),
}

/// A world of Settlers I.
pub enum FirstWorld {
    /// Made by a number, see [`World::path`].
    Numbered(World),
    /// Drawn by somebody: the game itself has no files for that, so it is one of the map editor.
    Drawn(Document),
}

/// Where a point of a map drawn for Settlers I is in a match: its rows lean, those of a match go to
/// and fro.
pub(crate) fn first_node((w, h): (u16, u16), (x, y): (u16, u16)) -> (u16, u16) {
    let (w, h) = (u32::from(w.max(1)), u32::from(h));
    (((u32::from(x) + w * h - u32::from(y.div_ceil(2))) % w) as u16, y)
}

impl FirstWorld {
    pub fn open(path: &Path) -> Result<FirstWorld, String> {
        if let Some(world) = World::from_path(path) {
            return Ok(FirstWorld::Numbered(world));
        }
        if path.extension().is_none_or(|e| e != wusel_map::file::EXTENSION) {
            return Err("no world number".into());
        }
        let doc = wusel_map::file::load(path).map_err(|e| e.to_string())?;
        if doc.ground() != Ground::S1 {
            return Err("the land of another game".into());
        }
        Ok(FirstWorld::Drawn(doc))
    }

    /// The land.
    pub fn map(&self) -> Result<S1Map, String> {
        match self {
            FirstWorld::Numbered(world) => Ok(world.map()),
            FirstWorld::Drawn(doc) => wusel_map::s1::world(doc).map_err(|e| e.to_string()),
        }
    }

    /// Columns and rows.
    pub fn sides(&self) -> (u16, u16) {
        match self {
            FirstWorld::Numbered(world) => (world.size.columns() as u16, world.size.rows() as u16),
            FirstWorld::Drawn(doc) => doc.size(),
        }
    }

    /// How many can play.
    pub fn parties(&self) -> u8 {
        match self {
            FirstWorld::Numbered(world) => s1_parties(world),
            FirstWorld::Drawn(doc) => doc.info().players.len().clamp(1, most_players(GameId::S1)) as u8,
        }
    }

    /// Where the map has the castles; whoever has none there looks for a place.
    pub fn castles(&self) -> Vec<Option<Node>> {
        let FirstWorld::Drawn(doc) = self else { return Vec::new() };
        let node = |at| first_node(doc.size(), at);
        doc.info().players.iter().take(self.parties().into()).map(|p| p.start.map(node)).collect()
    }
}

impl MapData {
    /// Which game a file is made for tells the catalogue of maps
    /// (`wusel-catalog`).
    pub fn open(game: GameId, path: &Path) -> Result<MapData, String> {
        let text = |e: &dyn std::fmt::Display| format!("{}: {e}", path.display());
        if game != GameId::S1 && path.extension().is_some_and(|e| e.eq_ignore_ascii_case(wusel_map::file::EXTENSION)) {
            let map = wusel_map::file::load(path).map_err(|e| text(&e)).and_then(MapData::drawn)?;
            return if map.game() == game { Ok(map) } else { Err(text(&"the land of another game")) };
        }
        Ok(match game {
            // (also a random map, which has no file)
            GameId::S4 => MapData::S4(Box::new(random::settlers_iv(path).map_err(|e| text(&e))?)),
            // (the lands of the lessons have no file either)
            GameId::S2 => MapData::S2(Box::new(lessons::open(path).unwrap_or_else(|| S2Map::open(path)).map_err(|e| text(&e))?)),
            GameId::S3 => MapData::S3(Box::new(random::settlers_iii(path).map_err(|e| text(&e))?)),
            GameId::Wl => {
                let mut files = wusel_formats_wl::Files::new();
                files.mount("map", path).map_err(|e| text(&e))?;
                MapData::Wl(Box::new(WlMap::read(&files, "map").map_err(|e| text(&e))?))
            }
            GameId::S1 => MapData::S1(Box::new(FirstWorld::open(path).map_err(|e| text(&e))?)),
        })
    }

    /// A map of the editor. It is played like the file its own game would get, so that it is the
    /// same match with either of them.
    pub fn drawn(doc: Document) -> Result<MapData, String> {
        let text = |e: &dyn std::fmt::Display| e.to_string();
        let file = || wusel_map::formats::for_playing(&doc).map_err(|e| text(&e));
        Ok(match doc.ground() {
            Ground::S4 => MapData::S4(Box::new(MapFile::parse(file()?).map_err(|e| text(&e))?)),
            Ground::S2 => MapData::S2(Box::new(S2Map::parse(&file()?).map_err(|e| text(&e))?)),
            Ground::S3 => MapData::S3(Box::new(S3Map::parse(file()?).map_err(|e| text(&e))?)),
            Ground::Widelands => {
                let mut files = wusel_formats_wl::Files::new();
                files.mount_zip("map", file()?).map_err(|e| text(&e))?;
                MapData::Wl(Box::new(WlMap::read(&files, "map").map_err(|e| text(&e))?))
            }
            Ground::S1 => MapData::S1(Box::new(FirstWorld::Drawn(doc))),
        })
    }

    pub fn game(&self) -> GameId {
        match self {
            MapData::S4(_) => GameId::S4,
            MapData::S2(_) => GameId::S2,
            MapData::S3(_) => GameId::S3,
            MapData::Wl(_) => GameId::Wl,
            MapData::S1(_) => GameId::S1,
        }
    }
}

/// What a machine asks of the host. It speaks for its own people only.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Wish {
    /// Another person sits down here (gets a free place if there is one).
    Join { local: u8, name: String, device: Device },
    Leave { local: u8 },
    Sit { local: u8, place: Option<u8> },
    Ready { local: u8, on: bool },
    Tribe { local: u8, tribe: Option<Tribe> },
    Team { local: u8, team: u8 },
    Color { local: u8, color: u8 },
    /// The games whose files the machine has.
    Files { games: Vec<GameId> },
    /// Begin there; `None`: no choice yet.
    Start { local: u8, at: Option<Node> },
    /// This tribe with the pictures of another one ([`crate::guise`]). [`Wish::Tribe`] is the
    /// tribe as it is.
    Guise { local: u8, tribe: Option<Tribe>, guise: Option<Tribe> },
    /// What the machine can give to a match, in MB; 0: it does not know.
    Memory { mb: u32 },
}

/// Why the match cannot start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Problem {
    /// Nobody plays.
    Empty,
    /// This machine lacks the files of a game that the match touches ([`crate::touched`]).
    Files { machine: u32, game: GameId },
    /// Its release plays the game by other rules; `None`: matches of several games.
    Release { machine: u32, game: Option<GameId> },
    /// Scripts go another way with its release.
    Scripts { machine: u32 },
    /// This mode, or the script of the map.
    Mode { id: String, why: Unfit },
    /// Two people at one machine whose games cannot be shown side by side.
    Screens { machine: u32 },
    /// Somebody is not ready.
    Waiting { machine: u32, local: u8 },
    /// The repeated map is more than this machine can bear. Both in MB.
    Memory { machine: u32, need: u32, have: u32 },
    /// It is to be a secret match ([`Setup::is_secret`]), and cannot be one.
    Secret(NoSecret),
}

/// Why a match cannot be a secret one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoSecret {
    /// Only one team has people in it: from whom would it be a secret?
    OneTeam,
    /// People of two teams are at this machine: one of them could open the savegame with the keys of both.
    Shared { machine: u32 },
    /// Somebody at this machine only watches, and would see everything at once.
    Watched { machine: u32 },
    /// Its release cannot do it.
    Release { machine: u32 },
}

/// Whether a match of these games needs what holds several together ([`crate::mixed`]): Settlers I
/// and II do not, one plays by the rules of the other.
pub fn is_mix(games: &[GameId]) -> bool {
    let first = |g: &GameId| if *g == GameId::S1 { GameId::S2 } else { *g };
    games.iter().any(|g| first(g) != first(&games[0]))
}

/// The colour of a place as long as nobody chooses another: the game's own order.
pub(crate) fn usual_color(game: GameId, place: usize) -> u8 {
    // Settlers II: blue, yellow, red, violet, black, green, orange, white, then all others.
    const S2: [u8; 8] = [1, 3, 0, 4, 11, 2, 5, 7];
    // Settlers I: light blue, red, violet, yellow.
    const S1: [u8; 4] = [6, 0, 4, 3];
    // Settlers III: red, blue, yellow, green, orange, turquoise, violet, black, white and so on.
    const S3: [u8; 20] = [0, 1, 3, 2, 5, 6, 4, 19, 7, 15, 9, 11, 18, 14, 8, 10, 13, 17, 16, 12];
    let own: &[u8] = match game {
        GameId::S1 => &S1,
        GameId::S2 => &S2,
        GameId::S3 => &S3,
        _ => &[],
    };
    let others = (0..COLORS).filter(|c| !own.contains(c));
    own.iter().copied().chain(others).nth(place % COLORS as usize).unwrap_or(0)
}

impl Setup {
    /// A setup for `map` with a place for each start position (its tribe if
    /// the map decides about that), and the host's machine.
    pub fn new(map: Map, places: Vec<Option<Tribe>>, host: &str, games: Vec<GameId>) -> Setup {
        let mut s = Setup { machines: vec![Machine { name: name(host), games, memory: wusel_map::memory::here(), ..Machine::default() }], goods: 2, ..Default::default() };
        s.set_map(map, places);
        s
    }

    /// A setup for any map, with what the map suggests.
    pub fn for_map(map: &MapData, title: &str, host: &str, games: Vec<GameId>) -> Result<Setup, String> {
        let mut setup = Setup::of_map(map, title, host, games)?;
        setup.know_map(map);
        Ok(setup)
    }

    fn of_map(map: &MapData, title: &str, host: &str, games: Vec<GameId>) -> Result<Setup, String> {
        let about = Map { game: map.game(), name: title.into(), checksum: 0 };
        match map {
            MapData::S4(m) => Setup::for_s4(m, title, host, games).map_err(|e| e.to_string()),
            MapData::S2(m) => {
                // everybody chooses; the peoples in the file are those of the editor
                let starts = m.start_positions();
                let mut s = Setup::new(about, vec![None; starts.len()], host, games);
                for (p, start) in s.places.iter_mut().zip(starts) {
                    p.closed = start.is_none();
                }
                Ok(s)
            }
            MapData::S3(m) => {
                let players = m.players().map_err(|e| e.to_string())?;
                let info = m.info().map_err(|e| e.to_string())?;
                // hardly a building has the same ground plan with two peoples: a town stands
                // only with those it was drawn for
                let towns: Vec<u8> = m.buildings().map_err(|e| e.to_string())?.iter().map(|b| b.player).collect();
                let people = |(n, p): (u8, &wusel_formats_s3::map::Player)| {
                    let number = s3_number(p)?;
                    (info.single_player || towns.contains(&n)).then_some(Tribe { game: GameId::S3, number })
                };
                let mut s = Setup::new(about, (0..).zip(&players).map(people).collect(), host, games);
                s.goods = match info.start_goods {
                    // (no file says less)
                    StartGoods::Low | StartGoods::Minimal | StartGoods::MinimalPlus => 1,
                    StartGoods::Medium => 2,
                    StartGoods::High => 3,
                };
                Ok(s)
            }
            MapData::S1(world) => {
                let mut s = Setup::new(about, vec![None; world.parties().into()], host, games);
                if let FirstWorld::Drawn(doc) = &**world
                    && let Some(of_map) = doc.info().setups.first()
                {
                    let team = |n: usize| of_map.places.get(n).map_or(0, |p| p.0);
                    for n in 0..s.places.len() {
                        // (a team of one is none)
                        let is_shared = (0..s.places.len()).any(|other| other != n && team(other) == team(n));
                        s.places[n].team = if is_shared { team(n) } else { 0 };
                    }
                }
                Ok(s)
            }
            // (the tribes in the file are proposals)
            MapData::Wl(m) => {
                let mut s = Setup::new(about, vec![None; m.info.players.len()], host, games);
                let has = |tag: &str| m.info.tags.iter().any(|t| t == tag);
                s.wl = Some(WlGame { artifacts: has("artifacts"), seafaring: has("seafaring"), ..WlGame::default() });
                Ok(s)
            }
        }
    }

    /// A setup for a map of Settlers IV, with the teams and goods it suggests. (Maps of the
    /// editor may have the tribes of Settlers III.)
    pub fn for_s4(map: &MapFile, title: &str, host: &str, games: Vec<GameId>) -> wusel_formats::Result<Setup> {
        let of_map = GameSetup::from_map(map);
        let players = map.players()?;
        let tribes = players.iter().map(|p| {
            let number = u8::try_from(p.tribe).ok().filter(|&t| GameId::S4.all_tribes().any(|o| o == t))?;
            Some(Tribe { game: GameId::S4, number })
        });
        let mut s = Setup::new(Map { game: GameId::S4, name: title.into(), checksum: 0 }, tribes.collect(), host, games);
        // (random maps of older versions begin with the second team)
        let least = of_map.slots.iter().map(|s| s.team).min().filter(|_| !of_map.campaign).unwrap_or(1).max(1) - 1;
        for (p, slot) in s.places.iter_mut().zip(&of_map.slots) {
            p.team = slot.team - least;
        }
        s.goods = of_map.start_resources.clamp(1, 3);
        Ok(s)
    }

    /// Make it a mission of a campaign: the people play the first player
    /// together, the others are the mission's own. `difficulty`: 0 easy, 1 as the original's
    /// harder one, 2 harder than that; in Settlers II and III the computer players are so many
    /// levels better. In Settlers IV those of 2 are hard ones who start with more.
    pub fn set_mission(&mut self, map: &MapData, campaign: &str, mission: &str, difficulty: u8) -> Result<(), String> {
        let others = |game| move |i: usize, number: u8| -> (Tribe, Option<Computer>) {
            let tribe = Tribe { game, number };
            (tribe, (i > 0).then(|| ai::opponent(tribe, difficulty)).flatten())
        };
        let players: Vec<_> = match map {
            MapData::S4(m) => {
                self.set_campaign(m);
                // (it has two levels, as the original)
                (self.mission, self.difficulty) = (Some((campaign.into(), mission.into())), difficulty.min(1));
                return Ok(());
            }
            MapData::S2(m) => {
                let number = |c: wusel_s2::campaign::Character| S2_NATIONS.iter().position(|n| *n == c.nation()).unwrap_or(0) as u8;
                if campaign == lessons::CAMPAIGN {
                    let number = |n: wusel_s2::data::Nation| S2_NATIONS.iter().position(|s| *s == n).unwrap_or(0) as u8;
                    lessons::nations(mission)?.into_iter().map(|n| (Tribe { game: GameId::S2, number: number(n) }, None)).collect()
                } else if by_players(campaign) {
                    // who plays stands in the map; what else its script says is not known here
                    let starts = m.start_positions();
                    let who = |i: usize| m.header.faces.get(i).and_then(|f| wusel_s2::campaign::Character::numbered(*f));
                    let seat = |(i, start): (usize, &Option<(u16, u16)>)| {
                        let (tribe, computer) = others(GameId::S2)(i, who(i).map_or(0, number));
                        (tribe, computer.filter(|_| start.is_some()))
                    };
                    starts.iter().enumerate().map(seat).collect()
                } else {
                    let script = s2_mission(campaign, mission)?;
                    script.seats.iter().enumerate().map(|(i, s)| others(GameId::S2)(i, number(s.character))).collect()
                }
            }
            MapData::S3(m) => {
                let players = m.players().map_err(|e| e.to_string())?;
                let number = |p: &wusel_formats_s3::map::Player| s3_number(p).unwrap_or(0);
                let seat = |(i, p): (usize, &wusel_formats_s3::map::Player)| {
                    let (tribe, computer) = others(GameId::S3)(i, number(p));
                    (tribe, computer.map(|c| Computer { name: person(&p.name), ..c }))
                };
                players.iter().enumerate().map(seat).collect()
            }
            MapData::S1(_) => {
                let intelligence = |o: &wusel_formats_s1::mission::Opponent| match o.intelligence {
                    0..=17 => 1,
                    18..=27 => 2,
                    28..=35 => 3,
                    _ => 4,
                };
                let tribe = Tribe { game: GameId::S1, number: 0 };
                let mut players = vec![(tribe, None)];
                for o in s1_mission(campaign, mission)?.opponents {
                    let most = |c: &Computer| ai::find(c).map_or(1, |a| a.about().levels.len() as u8);
                    let computer = ai::stand_in(tribe).map(|c| Computer { level: (intelligence(o) + difficulty).min(most(&c)), ..c });
                    players.push((tribe, computer));
                }
                players
            }
            MapData::Wl(m) => {
                // the first place is the player's, the others have a computer player or stand there
                files::scenario_folder(mission)?;
                let tribe = |p: &wusel_formats_wl::map::Player| {
                    let number = p.tribe.as_deref().and_then(|name| WL_TRIBES.iter().position(|t| *t == name)).unwrap_or(0);
                    Tribe { game: GameId::Wl, number: number as u8 }
                };
                self.set_map(self.map.clone(), m.info.players.iter().map(|p| Some(tribe(p))).collect());
                for (i, (place, p)) in self.places.iter_mut().zip(&m.info.players).enumerate() {
                    let level = |n: u8| ai::opponent(tribe(p), 0).map(|c| Computer { level: n.min(c.level), ..c });
                    place.computer = match p.ai.as_deref() {
                        _ if i == 0 => None,
                        Some("empty") => None,
                        Some("very_weak") => level(1),
                        Some("weak") => level(2),
                        _ => ai::opponent(tribe(p), 0),
                    };
                    (place.fixed, place.closed) = (true, false);
                }
                (self.campaign, self.shared) = (true, true);
                (self.mission, self.difficulty) = (Some((campaign.into(), mission.into())), difficulty);
                for p in &mut self.people {
                    p.place = Some(1);
                }
                return Ok(());
            }
        };
        self.set_map(self.map.clone(), players.iter().map(|p| Some(p.0)).collect());
        for (p, (_, computer)) in self.places.iter_mut().zip(players).skip(1) {
            // without a computer player for it the place stands there, unused
            (p.closed, p.computer) = (computer.is_none(), computer);
        }
        (self.campaign, self.shared) = (true, true);
        (self.mission, self.difficulty) = (Some((campaign.into(), mission.into())), difficulty);
        for p in &mut self.people {
            p.place = Some(1);
        }
        Ok(())
    }

    /// Make it a campaign mission of Settlers IV: the people play the first
    /// tribe together, the mission's own players stay as they are.
    pub fn set_campaign(&mut self, map: &MapFile) {
        let of_map = GameSetup::from_map(map);
        self.campaign = true;
        self.shared = true;
        for i in 0..self.places.len() {
            // (Romans where the map says nothing)
            self.places[i].tribe.get_or_insert(Tribe { game: GameId::S4, number: 0 });
            self.places[i].fixed = true;
            if i > 0 {
                let computer = of_map.slots.get(i).is_some_and(|s| s.kind != 0);
                // (how well they play is up to the mission)
                self.places[i].computer = computer.then(|| Computer::new(ai::S4_OWN, 2));
                self.places[i].closed = !computer;
            }
        }
        for p in &mut self.people {
            p.place = Some(1);
        }
    }

    /// The options say how people begin. Places that were chosen under other rules are gone.
    pub fn starts_as_optioned(&mut self) {
        let before = self.starts.kind;
        crate::options::apply_starts(&self.options, &mut self.starts);
        if self.campaign {
            self.starts.kind = crate::starts::Kind::Map;
        }
        if self.starts.kind != before {
            self.places.iter_mut().for_each(|p| p.at = None);
        }
    }

    /// Another map: people keep their places as far as there are any, with
    /// tribe, team and colour. Computer players who cannot play it, or whose
    /// tribe was left to chance and who play another game, make room for one
    /// of the map's game.
    pub fn set_map(&mut self, map: Map, places: Vec<Option<Tribe>>) {
        let before = std::mem::replace(&mut self.map, map).game;
        (self.campaign, self.mission, self.script) = (false, None, None);
        let before_rules = self.rules.filter(|r| self.map.game.rules().contains(r) && self.map.game == before);
        self.rules = before_rules;
        self.wl = (self.rules() == GameId::Wl).then(|| self.wl.unwrap_or_default());
        self.repeat = Repeat::default();
        (self.starts.now, self.starts.areas) = (None, Vec::new());
        let mut old = std::mem::take(&mut self.places);
        // Nobody has chosen a colour yet: those of the other game then.
        if old.iter().enumerate().all(|(i, p)| p.color == usual_color(before, i)) {
            old.iter_mut().enumerate().for_each(|(i, p)| p.color = usual_color(self.map.game, i));
        }
        for (i, fixed) in places.into_iter().take(wusel_game::MAX_PLAYERS).enumerate() {
            let mut p = old.get(i).cloned().unwrap_or(Place {
                tribe: None,
                fixed: false,
                team: 0,
                color: usual_color(self.map.game, i),
                computer: None,
                closed: false,
                at: None,
                guise: None,
                temper: Temper::Usual,
                given: false,
                handicap: Handicap::NONE,
                plain_start: false,
                most_soldiers: 0,
            });
            // (whoever was adopted elsewhere is at home here)
            let moves = |t: Tribe| !self.playable().contains(&t.game) || t.is_adopted() && t.home().game == self.rules();
            if p.fixed || fixed.is_some() || p.tribe.is_some_and(moves) {
                // (here it can be the tribe whose pictures it had, or the same one by this game's rules)
                let was = p.tribe.filter(|_| !p.fixed);
                p.tribe = fixed.or(p.guise.filter(|g| self.playable().contains(&g.game))).or_else(|| self.moved(was?));
            }
            p.fixed = fixed.is_some();
            p.at = None;
            self.check_computer(&mut p);
            self.places.push(p);
        }
        self.check_tribes();
        let n = self.places.len() as u8;
        for p in &mut self.people {
            p.ready = false;
            if p.place.is_some_and(|at| at > n) {
                p.place = None;
            }
        }
        for i in 0..self.people.len() {
            if self.people[i].place.is_none() {
                self.people[i].place = self.place_for_new();
            }
        }
        self.keep_seats();
    }

    /// A computer player who cannot play the tribe here makes room for one who can.
    pub(crate) fn check_computer(&self, p: &mut Place) {
        let Some(old) = &p.computer else { return };
        let game = self.rules();
        let can = ai::find(old).is_some_and(|a| match p.tribe {
            Some(tribe) => a.about().plays(tribe),
            None => a.about().tribes.iter().any(|t| t.game == game),
        });
        if !can {
            let tribe = p.tribe.or_else(|| ai::tribes_of(&[game]).into_iter().next());
            p.computer = tribe.and_then(ai::stand_in).map(|new| Computer::like(&new.ai, old));
        }
    }

    /// Whose rules the match has: those of the map's game, or on a map of Settlers II those of
    /// Widelands, if its tribes play there.
    pub fn rules(&self) -> GameId {
        self.rules.filter(|_| !self.campaign).unwrap_or(self.map.game)
    }

    /// The games among whose rules the host can choose; more than one only on some maps.
    pub fn all_rules(&self) -> &'static [GameId] {
        let all = self.map.game.rules();
        if self.campaign { &all[..1] } else { all }
    }

    /// Host: whose rules and tribes the match has. Everybody who has chosen a tribe gets the most
    /// similar one, computer players one of the new game. False if the map cannot be played so.
    pub fn set_rules(&mut self, game: GameId) -> bool {
        if !self.all_rules().contains(&game) {
            return false;
        }
        if game == self.rules() {
            return true;
        }
        self.rules = (game != self.map.game).then_some(game);
        self.wl = (game == GameId::Wl).then(WlGame::default);
        let mut places = std::mem::take(&mut self.places);
        for p in &mut places {
            p.tribe = p.tribe.and_then(|t| same_kind(t, game));
            (p.guise, p.at) = (None, None);
            self.check_computer(p);
        }
        self.places = places;
        self.check_tribes();
        self.people.iter_mut().for_each(|p| p.ready = false);
        true
    }

    /// The map as the match reads it, if that is not as the map's own game does.
    pub(crate) fn converted(&self, map: &MapData, book: &Rulebook) -> Result<Option<MapData>, String> {
        let (MapData::S2(m), GameId::Wl) = (map, self.rules()) else { return Ok(None) };
        let stone_for = if wusel_options::value_in(&self.options, "mountain_stone") != 0 { self.players().len().max(1) } else { 0 };
        let map = wusel_wl::from_s2::convert(m, &*book.wl("")?, stone_for as u32)?;
        Ok(Some(MapData::Wl(Box::new(map))))
    }

    /// Host: more places than the map has, or fewer again. Only where people
    /// choose where to begin; before that is over again, the host has to set the
    /// number of the map ([`Spots::own`](crate::starts::Spots::own)). At most
    /// [`MOST_PLAYERS`](crate::MOST_PLAYERS): what the land and the machine can bear is for the
    /// host to say.
    pub fn set_places(&mut self, count: usize) {
        let count = count.clamp(1, crate::MOST_PLAYERS);
        self.places.truncate(count);
        while self.places.len() < count {
            let color = self.free_color(self.places.len());
            self.places.push(Place { tribe: None, fixed: false, team: 0, color, computer: None, closed: false, at: None, guise: None, temper: Temper::Usual, given: false, handicap: Handicap::NONE, plain_start: false, most_soldiers: 0 });
        }
        for p in self.people.iter_mut().filter(|p| p.place.is_some_and(|at| usize::from(at) > count)) {
            (p.place, p.ready) = (None, false);
        }
        self.keep_seats();
    }

    pub fn place(&self, player: u8) -> Option<&Place> {
        self.places.get((player as usize).checked_sub(1)?)
    }

    pub fn place_mut(&mut self, player: u8) -> Option<&mut Place> {
        self.places.get_mut((player as usize).checked_sub(1)?)
    }

    /// The people who play as `player`.
    pub fn at(&self, player: u8) -> impl Iterator<Item = &Person> {
        self.people.iter().filter(move |p| p.place == Some(player))
    }

    pub fn person(&self, machine: u32, local: u8) -> Option<&Person> {
        self.people.iter().find(|p| (p.machine, p.local) == (machine, local))
    }

    fn person_mut(&mut self, machine: u32, local: u8) -> Option<&mut Person> {
        self.people.iter_mut().find(|p| (p.machine, p.local) == (machine, local))
    }

    /// First place without people, computer or lock.
    pub fn free_place(&self) -> Option<u8> {
        (1..=self.places.len() as u8)
            .find(|&n| self.place(n).is_some_and(|p| !p.closed && p.computer.is_none()) && self.at(n).next().is_none())
    }

    /// Where somebody new sits down: a free place, else (if tribes may be
    /// shared) with the fewest people.
    fn place_for_new(&self) -> Option<u8> {
        if self.campaign {
            return Some(1);
        }
        self.free_place().or_else(|| {
            let open = (1..=self.places.len() as u8).filter(|&n| self.shared && self.at(n).next().is_some());
            open.min_by_key(|&n| (self.at(n).count(), n))
        })
    }

    /// Whoever comes wants to play: with no place left, the first computer
    /// player goes. The place keeps its tribe if people can play it.
    fn computer_makes_room(&mut self) -> Option<u8> {
        let can_go = |p: &Place| {
            let playable = p.tribe.is_none_or(|t| t.game.all_tribes().any(|n| n == t.number));
            let is_somebody = p.computer.as_ref().is_some_and(|c| c.ai != ai::SCRIPT);
            !p.closed && is_somebody && (playable || !p.fixed)
        };
        let at = self.places.iter().position(can_go)?;
        let offered = self.offered();
        let p = &mut self.places[at];
        p.computer = None;
        p.tribe = p.tribe.filter(|t| p.fixed || offered.contains(t));
        self.check_guises();
        Some(at as u8 + 1)
    }

    /// Somebody plays here.
    pub fn taken(&self, player: u8) -> bool {
        self.place(player).is_some_and(|p| !p.closed && (p.computer.is_some() || self.at(player).next().is_some()))
    }

    /// Players of the match, in order.
    pub fn players(&self) -> Vec<u8> {
        (1..=self.places.len() as u8).filter(|&n| self.taken(n)).collect()
    }

    /// A machine arrives. Its people follow with [`Wish::Join`].
    pub fn add_machine(&mut self, number: u32, machine: &str) {
        if !self.machines.iter().any(|m| m.number == number) {
            self.machines.push(Machine { number, name: name(machine), ..Machine::default() });
        }
    }

    /// A machine is gone, and its people with it.
    pub fn remove_machine(&mut self, number: u32) {
        self.machines.retain(|m| m.number != number);
        self.people.retain(|p| p.machine != number);
        self.fit_repeat(0);
        self.free_starts();
    }

    /// Do what `machine` asks, if it may. False if nothing changed.
    pub fn apply(&mut self, machine: u32, wish: Wish) -> bool {
        if !self.machines.iter().any(|m| m.number == machine) {
            return false;
        }
        // (the settlements of a replay are as they are; the host may change the teams)
        let of_place = matches!(wish, Wish::Tribe { .. } | Wish::Guise { .. } | Wish::Team { .. } | Wish::Color { .. } | Wish::Start { .. });
        if of_place && self.show.is_some() {
            return false;
        }
        let before = self.clone();
        let chooses = match wish {
            Wish::Tribe { local, .. } | Wish::Guise { local, .. } => self.person(machine, local).and_then(|p| p.place),
            _ => None,
        };
        match wish {
            Wish::Join { local, name: n, device } => {
                if (local as usize) < MAX_LOCAL && self.person(machine, local).is_none() {
                    if self.free_place().is_none() {
                        self.fit_repeat(1);
                    }
                    let place = match self.show {
                        Some(_) => None,
                        None => self.place_for_new().or_else(|| self.computer_makes_room()),
                    };
                    self.people.push(Person { machine, local, name: name(&n), device, place, ready: false });
                    self.people.sort_by_key(|p| (p.machine, p.local));
                } else if is_marked(&n)
                    && let Some(p) = self.person_mut(machine, local)
                {
                    // (the name an account gives them comes without it)
                    p.name = marked(&p.name);
                }
            }
            Wish::Leave { local } => self.people.retain(|p| (p.machine, p.local) != (machine, local)),
            Wish::Sit { local, place } => {
                let open = |n: u8| match &self.show {
                    None => self.place(n).is_some_and(|p| !p.closed && p.computer.is_none()) && (self.shared || self.at(n).next().is_none()),
                    // (whoever plays on from a replay takes a settlement over, whoever has it)
                    Some(show) => show.from.is_some() && self.keeper(n) != Keeper::Lost,
                };
                let choosing = self.starts.now.is_some();
                let from = self.person(machine, local).and_then(|p| p.place);
                if !self.campaign
                    && place.is_none_or(open)
                    && let Some(p) = self.person_mut(machine, local)
                    && p.place != place
                    // (while the land is being chosen everybody keeps his team and its land)
                    && (!choosing || p.place.is_none() || place.is_none())
                {
                    let left = std::mem::replace(&mut p.place, place);
                    p.ready = false;
                    self.take_handicap_along(left, place);
                    self.carry_tribe(from, place);
                }
            }
            Wish::Ready { local, on } => {
                if let Some(p) = self.person_mut(machine, local) {
                    p.ready = on;
                }
            }
            Wish::Tribe { local, tribe } => {
                let offered = self.offered();
                if let Some(p) = self.own_place(machine, local)
                    && !p.fixed
                    && tribe.is_none_or(|t| offered.contains(&t))
                {
                    (p.tribe, p.guise, p.given) = (tribe, None, false);
                }
            }
            Wish::Guise { local, tribe, guise } => {
                let offered = self.offered();
                let can = |p: &Place| match p.fixed {
                    true => tribe == p.tribe,
                    false => tribe.is_none_or(|t| offered.contains(&t)),
                };
                if let Some(p) = self.own_place(machine, local).filter(|p| can(p)) {
                    (p.tribe, p.guise, p.given) = (tribe, guise, false);
                    self.check_guises();
                    // (one that does not go with the tribe changes nothing at all)
                    if self.own_place(machine, local).is_some_and(|p| p.guise != guise) {
                        *self = before;
                        return false;
                    }
                }
            }
            Wish::Team { local, team } => {
                let open = self.starts.now.is_none();
                if let Some(p) = self.own_place(machine, local).filter(|_| open)
                    && team as usize <= wusel_game::MAX_PLAYERS
                {
                    p.team = team;
                }
            }
            Wish::Color { local, color } => {
                if let Some(player) = self.person(machine, local).and_then(|p| p.place) {
                    self.set_color(player, color);
                }
            }
            // (whoever has the map asks `may_start` before)
            Wish::Start { local, at } => {
                let open = self.starts_chosen();
                if let Some(p) = self.own_place(machine, local).filter(|_| open) {
                    p.at = at;
                }
            }
            Wish::Files { mut games } => {
                games.sort();
                games.dedup();
                if let Some(m) = self.machines.iter_mut().find(|m| m.number == machine) {
                    m.games = games;
                }
            }
            Wish::Memory { mb } => {
                if let Some(m) = self.machines.iter_mut().find(|m| m.number == machine) {
                    m.memory = mb;
                }
            }
        }
        self.fit_repeat(0);
        self.free_starts();
        self.share_tribes(chooses);
        *self != before
    }

    /// While people choose where to begin: whoever has gone away does not keep
    /// his place on the land.
    fn free_starts(&mut self) {
        for n in 1..=self.places.len() as u8 {
            if self.starts.now.is_some() && !self.taken(n) {
                self.places[n as usize - 1].at = None;
            }
        }
    }

    fn own_place(&mut self, machine: u32, local: u8) -> Option<&mut Place> {
        let at = self.person(machine, local)?.place?;
        self.place_mut(at)
    }

    /// How many colours there are to choose from ([`wusel_players::color::CHOICE`]), and more if there are
    /// more players.
    pub fn colors(&self) -> u8 {
        let named = wusel_players::color::CHOICE;
        let worn = self.places.iter().map(|p| usize::from(p.color) + 1).max().unwrap_or(0);
        named.max(self.places.len()).max(worn).min(COLORS.into()) as u8
    }

    /// What stands in the way of this colour for `player`. Only what somebody plays with counts; who sits at a
    /// place that is still free gets out of the way ([`Setup::set_color`]).
    pub fn wear(&self, player: u8, color: u8) -> Wear {
        use wusel_players::color::{color as rgb, too_alike};
        let others = || (1..=self.places.len() as u8).filter(|n| *n != player).map(|n| (n, &self.places[n as usize - 1]));
        let people = |n: u8| self.at(n).next().is_some();
        let plays = |n: u8, p: &Place| !p.closed && (people(n) || p.computer.is_some());
        if self.place(player).is_some_and(|p| p.color == color) {
            return Wear::Own;
        }
        if let Some((n, _)) = others().find(|(n, p)| p.color == color && plays(*n, p)) {
            return if people(n) { Wear::Taken(n) } else { Wear::Swap(n) };
        }
        let alike = |p: &Place| too_alike(rgb(p.color.into()), rgb(color.into()));
        others().find(|(n, p)| plays(*n, p) && alike(p)).map_or(Wear::Free, |(n, _)| Wear::Alike(n))
    }

    /// Give `player` a colour. A colour has one owner: whoever had it takes
    /// the player's old one, unless people play there.
    pub fn set_color(&mut self, player: u8, color: u8) -> bool {
        let Some(old) = self.place(player).map(|p| p.color) else { return false };
        if color >= COLORS {
            return false;
        }
        if let Some(other) = (1..=self.places.len() as u8).find(|&n| n != player && self.places[n as usize - 1].color == color) {
            if self.at(other).next().is_some() {
                return false;
            }
            self.places[other as usize - 1].color = old;
        }
        self.places[player as usize - 1].color = color;
        true
    }

    /// Host: whether several people may play one tribe. Without it, only the
    /// first of them keeps the place.
    pub fn set_shared(&mut self, on: bool) {
        self.shared = on || self.campaign;
        if self.shared {
            return;
        }
        for i in 0..self.people.len() {
            let at = self.people[i].place;
            if at.is_some() && self.people[..i].iter().any(|p| p.place == at) {
                self.people[i].place = self.free_place();
                self.people[i].ready = false;
            }
        }
    }

    /// Host: a computer player for this place, or nobody. People who sat
    /// there watch until they choose another place. False if it cannot play
    /// here or like this ([`Computer::is_possible`]); a tribe it does not play
    /// is left to chance.
    pub fn set_computer(&mut self, player: u8, computer: Option<Computer>) -> bool {
        let Some(place) = self.place(player) else { return false };
        let mut tribe = place.tribe;
        if let Some(c) = &computer {
            let Some(ai) = ai::find(c).filter(|_| c.is_possible()) else { return false };
            if tribe.is_some_and(|t| !ai.about().plays(t)) {
                if place.fixed {
                    return false;
                }
                tribe = None;
            }
            self.clear(player);
        }
        let plain = computer.as_ref().map(|c| self.begins_plain(c));
        let before = self.place(player).and_then(|p| p.computer.as_ref()).map(|c| self.begins_plain(c));
        if let Some(p) = self.place_mut(player) {
            if computer.is_none() {
                // (for whoever was here, not for whoever comes)
                (p.handicap, p.most_soldiers) = (Handicap::NONE, 0);
            }
            // (another one begins as it wants to, also at another level if that one wants something else; the same one as the
            // host has chosen)
            if let Some(plain) = plain.filter(|now| p.computer.as_ref().map(|c| &c.ai) != computer.as_ref().map(|c| &c.ai) || before != Some(*now)) {
                p.plain_start = plain;
            }
            (p.computer, p.tribe, p.closed) = (computer, tribe, false);
        }
        self.keep_seats();
        self.check_guises();
        true
    }

    /// How quick the computer player of a place is to go to war; usual if it knows no other way.
    pub fn temper(&self, player: u8) -> Temper {
        let place = self.place(player).filter(|p| p.computer.as_ref().and_then(ai::find).is_some_and(|a| a.has_tempers()));
        place.map_or(Temper::Usual, |p| p.temper)
    }

    /// Host: the temper of a place. It stays with the place whoever plays there. False if the
    /// computer player there has only its own.
    pub fn set_temper(&mut self, player: u8, temper: Temper) -> bool {
        if let Some(p) = self.place_mut(player) {
            p.temper = temper;
        }
        self.temper(player) == temper
    }

    /// Whether the computer player of this place begins with more boards, stones, people and soldiers than
    /// a person, as the script for the start of Settlers IV and [`Computer::own_head`] say. `None`: there is
    /// none, or nothing here gives it more (another game, a mission).
    pub fn has_start_goods(&self, player: u8) -> Option<bool> {
        let place = self.place(player).filter(|p| p.computer.is_some() && !self.campaign)?;
        let game = place.tribe.map_or(self.map.game, |t| t.game);
        (game == GameId::S4).then_some(!place.plain_start)
    }

    /// Whether this computer player begins like a person here as long as the host says nothing: all of Settlers IV do
    /// but those that play as in the original.
    pub fn begins_plain(&self, computer: &Computer) -> bool {
        self.map.game == GameId::S4 && !self.campaign && ai::find(computer).is_some_and(|a| !a.wants_start_goods(computer.level))
    }

    /// Whether the computer player of this place begins as it does while the host says nothing ([`Setup::begins_plain`]).
    pub(crate) fn begins_as_usual(&self, p: &Place) -> bool {
        p.computer.as_ref().is_some_and(|c| self.begins_plain(c) == p.plain_start)
    }

    /// Host: with them, or like a person. False if it makes no difference there.
    pub fn set_start_goods(&mut self, player: u8, on: bool) -> bool {
        if self.has_start_goods(player).is_none() {
            return false;
        }
        if let Some(p) = self.place_mut(player) {
            p.plain_start = !on;
        }
        true
    }

    /// How many soldiers the computer player of this place has at most until the agreed peace is over; 0: as many as
    /// it can. `None`: nothing to choose, as it is not the hard one of Settlers IV, or there is no peace.
    pub fn most_soldiers(&self, player: u8) -> Option<u16> {
        let value = |key| wusel_options::value_in(&self.options, key);
        let place = self.place(player).filter(|_| !self.campaign && (value("peace_time") != 0 || value("peaceful") != 0))?;
        let game = place.tribe.map_or(self.map.game, |t| t.game);
        let ours = place.computer.as_ref().is_some_and(|c| c.as_chosen().is_ours());
        (ours && game == GameId::S4).then_some(place.most_soldiers.min(Place::MOST_SOLDIERS))
    }

    /// Host: that limit. False if there is nothing to choose.
    pub fn set_most_soldiers(&mut self, player: u8, most: u16) -> bool {
        let can = self.most_soldiers(player).is_some();
        self.place_mut(player).filter(|_| can).map(|p| p.most_soldiers = most.min(Place::MOST_SOLDIERS)).is_some()
    }

    /// The temper of all computer players here, `None` if they differ. Without any: of all places.
    pub fn temper_of_all(&self) -> Option<Temper> {
        let there = self.computer_places();
        let mut all: Vec<Temper> = there.iter().map(|n| self.temper(*n)).collect();
        if there.is_empty() {
            all = self.places.iter().map(|p| p.temper).collect();
        }
        all.dedup();
        (all.len() < 2).then(|| all.first().copied().unwrap_or_default())
    }

    /// Host: the same temper for every computer player, also those that come later.
    pub fn set_temper_of_all(&mut self, temper: Temper) {
        self.places.iter_mut().for_each(|p| p.temper = temper);
    }

    /// Who the host can choose for this place, every one at all its levels:
    /// those that can play the place's tribe, or one of the match's if the
    /// map leaves it open.
    pub fn computers(&self, player: u8) -> Vec<Computer> {
        let fixed = self.place(player).filter(|p| p.fixed).and_then(|p| p.tribe);
        let playable = self.playable();
        let fits = |t: &Tribe| fixed.map_or(playable.contains(&t.game), |f| f == *t);
        let mut found = Vec::new();
        let all = ai::all();
        let mut all: Vec<_> = all.iter().map(|a| a.about()).filter(|a| a.tribes.iter().any(fits)).collect();
        // whoever plays the match's own game comes first, and before all others the one that is
        // like the original's
        all.sort_by_key(|a| (!a.tribes.iter().any(|t| t.game == self.rules()), !a.original));
        for ai in all {
            found.extend((1..=ai.levels.len() as u8).map(|level| Computer::new(&ai.id, level)));
        }
        found
    }

    /// Somebody for this place if nobody has chosen: the first of
    /// [`Setup::computers`] at the middle level.
    pub fn usual_computer(&self, player: u8) -> Option<Computer> {
        let mut all = self.computers(player);
        let levels = all.iter().filter(|c| c.ai == all[0].ai).count();
        (levels > 0).then(|| all.swap_remove(levels.div_ceil(2) - 1))
    }

    /// Host: this computer player on every free place, as many as there are; where it cannot play,
    /// one that can, about as strong. Says how many came.
    pub fn fill(&mut self, computer: &Computer) -> usize {
        let free = self.free_places();
        self.fill_places(&free, computer)
    }

    /// Host: the same for these places.
    pub fn fill_places(&mut self, places: &[u8], computer: &Computer) -> usize {
        places.iter().filter(|n| self.set_like(**n, computer)).count()
    }

    /// Open places where nobody plays yet.
    pub fn free_places(&self) -> Vec<u8> {
        (1..=self.places.len() as u8).filter(|n| self.place(*n).is_some_and(|p| !p.closed) && !self.taken(*n)).collect()
    }

    /// Host: this one for all computer players that are there.
    pub fn set_computers(&mut self, computer: &Computer) {
        for n in self.computer_places() {
            self.set_like(n, computer);
        }
    }

    /// Host: every computer player stays who it is and becomes as strong as this one.
    pub fn set_strength(&mut self, like: &Computer) {
        self.set_strength_at(&self.computer_places(), like);
    }

    /// Host: the same for the computer players of these places.
    pub fn set_strength_at(&mut self, places: &[u8], like: &Computer) {
        for &n in places {
            let Some(old) = self.place(n).and_then(|p| p.computer.clone()) else { continue };
            // (the original's of Settlers IV and the usual one are chosen from one list)
            let one_list = |c: &Computer| [ai::S4_OWN, ai::S4_CLASSIC].contains(&&*c.ai);
            let same = old.ai == like.ai || one_list(&old) && one_list(like);
            self.set_computer(n, Some(if same { like.clone() } else { Computer::like(&old.ai, like) }));
        }
    }

    /// How strong the strongest computer player is: 0 easy, 1 normal, 2 hard. `None`: there is none.
    pub fn strongest(&self) -> Option<u8> {
        self.places.iter().filter_map(|p| p.computer.as_ref()).map(of_three).max()
    }

    /// Places with a computer player. (Those of scripts are no computer players.)
    pub fn computer_places(&self) -> Vec<u8> {
        let plays = |p: &Place| p.computer.as_ref().is_some_and(|c| c.ai != ai::SCRIPT);
        (1..=self.places.len() as u8).filter(|n| self.place(*n).is_some_and(plays)).collect()
    }

    fn set_like(&mut self, player: u8, computer: &Computer) -> bool {
        let fixed = self.place(player).filter(|p| p.fixed).and_then(|p| p.tribe);
        let plays = ai::find(computer).is_some_and(|a| fixed.is_none_or(|t| a.about().plays(t)));
        let other = || self.usual_computer(player).map(|c| Computer::like(&c.ai, computer));
        let Some(c) = (if plays { Some(computer.clone()) } else { other() }) else { return false };
        self.set_computer(player, Some(c))
    }

    /// Host: this many teams, all about as large; 0: nobody is in one. The players take turns,
    /// after them the empty places, so that whoever comes later goes where somebody is missing.
    pub fn share_teams(&mut self, teams: u8) {
        for (place, team) in self.shared_teams(teams) {
            self.places[place].team = team;
        }
    }

    /// The number of teams if they are as [`Setup::share_teams`] makes them.
    pub fn teams_shared(&self) -> Option<u8> {
        let most = self.places.iter().map(|p| p.team).max()?;
        self.shared_teams(most).into_iter().all(|(place, team)| self.places[place].team == team).then_some(most)
    }

    fn shared_teams(&self, teams: u8) -> Vec<(usize, u8)> {
        let mut order: Vec<usize> = (0..self.places.len()).collect();
        order.sort_by_key(|i| !self.taken(*i as u8 + 1));
        order.into_iter().enumerate().map(|(turn, place)| (place, if teams == 0 { 0 } else { (turn % usize::from(teams)) as u8 + 1 })).collect()
    }

    /// Host: whoever begins on the same copy of a repeated map is in one team.
    pub fn team_copies(&mut self) {
        let of_map = self.repeat.places.len().max(1);
        self.places.iter_mut().enumerate().for_each(|(i, p)| p.team = (i / of_map) as u8 + 1);
    }

    /// Whether teams could be ([`Some`]) and are as [`Setup::team_copies`] makes them.
    pub fn copies_teamed(&self) -> Option<bool> {
        let of_map = self.repeat.places.len();
        let can = !self.repeat.is_once() && of_map > 1;
        can.then(|| self.places.iter().enumerate().all(|(i, p)| usize::from(p.team) == i / of_map + 1))
    }

    /// The games whose tribes can take part on this map.
    pub(crate) fn playable(&self) -> &'static [GameId] {
        let all = self.rules().guests();
        if self.campaign { &all[..1] } else { all }
    }

    /// Like [`Setup::tribes`], if another computer player may take the place over
    /// ([`Setup::give_tribe`]).
    pub fn all_tribes(&self, player: u8) -> Vec<Tribe> {
        match self.place(player) {
            Some(p) if p.computer.is_some() && !p.fixed => {
                let mut all = self.offered();
                all.retain(|t| !ai::for_tribe(*t).is_empty());
                all
            }
            _ => self.tribes(player),
        }
    }

    /// Host: the tribe of a computer player. If it does not play that one, somebody who
    /// does takes its place.
    pub fn give_tribe(&mut self, player: u8, tribe: Option<Tribe>) -> bool {
        if self.set_tribe(player, tribe) {
            return true;
        }
        let Some(p) = self.place(player).filter(|_| self.all_tribes(player).iter().any(|t| Some(*t) == tribe)) else { return false };
        let (Some(old), Some(new)) = (&p.computer, tribe.and_then(ai::stand_in)) else { return false };
        let new = Computer::like(&new.ai, old);
        self.set_computer(player, Some(new)) && self.set_tribe(player, tribe)
    }

    /// The tribes to choose from for a place, those of the map's game first: a
    /// computer player offers those it can play.
    pub fn tribes(&self, player: u8) -> Vec<Tribe> {
        let Some(place) = self.place(player) else { return Vec::new() };
        if let Some(t) = place.tribe.filter(|_| place.fixed) {
            return vec![t];
        }
        match place.computer.as_ref().and_then(ai::find) {
            Some(ai) => {
                let plays = |t: &Tribe| ai.about().plays(*t);
                self.offered().into_iter().filter(plays).collect()
            }
            None => self.offered(),
        }
    }

    /// Host: the tribe of a computer player's place; `None`: by chance.
    pub fn set_tribe(&mut self, player: u8, tribe: Option<Tribe>) -> bool {
        let fits = tribe.is_none_or(|t| self.tribes(player).contains(&t));
        match self.place_mut(player) {
            Some(p) if fits && !p.fixed && p.computer.is_some() => {
                (p.tribe, p.guise, p.given) = (tribe, None, false);
                true
            }
            _ => false,
        }
    }

    /// Host: nobody may play here.
    pub fn set_closed(&mut self, player: u8, closed: bool) {
        if let Some(p) = self.place_mut(player) {
            p.closed = closed;
            p.computer = None;
            (p.handicap, p.most_soldiers) = (Handicap::NONE, 0);
        }
        if closed {
            self.clear(player);
        }
        self.keep_seats();
    }

    /// Whether this player can have a handicap: the option allows it, and the rules of the game
    /// they play by know it.
    pub fn can_have_handicap(&self, player: u8) -> bool {
        let game = self.place(player).and_then(|p| p.tribe).map_or(self.map.game, |t| t.game);
        let knows = matches!(game, GameId::S3 | GameId::S4);
        knows && !self.campaign && self.taken(player) && wusel_options::value_in(&self.options, "handicap") != 0
    }

    /// The advantage or burden this player begins with.
    pub fn handicap(&self, player: u8) -> Handicap {
        self.place(player).filter(|_| self.can_have_handicap(player)).map_or(Handicap::NONE, |p| p.handicap.limited())
    }

    /// Host: an advantage or a burden, for people and computer players.
    pub fn set_handicap(&mut self, player: u8, handicap: Handicap) -> bool {
        let can = self.can_have_handicap(player);
        self.place_mut(player).filter(|_| can).map(|p| p.handicap = handicap.limited()).is_some()
    }

    /// Whoever changes their place keeps what the host has given them. (Not if others stay at the
    /// old place or are at the new one already: theirs stays theirs.)
    fn take_handicap_along(&mut self, from: Option<u8>, to: Option<u8>) {
        let (Some(from), Some(to)) = (from, to) else { return };
        if self.at(from).next().is_some() || self.at(to).count() != 1 {
            return;
        }
        let kept = self.place_mut(from).map(|p| std::mem::take(&mut p.handicap)).unwrap_or_default();
        if let Some(p) = self.place_mut(to) {
            p.handicap = kept;
        }
    }

    fn clear(&mut self, player: u8) {
        for p in self.people.iter_mut().filter(|p| p.place == Some(player)) {
            p.place = None;
            p.ready = false;
        }
    }

    /// The games whose rules every machine needs: those of the match and of all tribes in play
    /// (every machine computes the whole match). [`Setup::touched`] are those that have to be
    /// installed.
    pub fn games(&self) -> Vec<GameId> {
        let mut g = vec![self.rules()];
        g.extend(self.show.iter().flat_map(|s| s.games.iter().copied()));
        g.extend(self.players().iter().filter_map(|&n| self.place(n)?.tribe).map(|t| t.game));
        g.sort();
        g.dedup();
        g
    }

    /// What is in the way of the start; people who only watch need not be
    /// ready, and neither does the host.
    pub fn problems(&self) -> Vec<Problem> {
        let mut v = Vec::new();
        if self.players().is_empty() {
            v.push(Problem::Empty);
        }
        let (games, touched) = (self.games(), self.touched());
        for m in &self.machines {
            v.extend(touched.iter().filter(|g| !m.has(**g)).map(|&game| Problem::Files { machine: m.number, game }));
            let apart = games.iter().filter(|g| m.apart.contains(g));
            v.extend(apart.map(|&game| Problem::Release { machine: m.number, game: Some(game) }));
            if m.unmixed && is_mix(&games) {
                v.push(Problem::Release { machine: m.number, game: None });
            }
            if m.unscripted && self.scripted() {
                v.push(Problem::Scripts { machine: m.number });
            }
        }
        v.extend(self.mode_problems());
        v.extend(self.too_large(&self.repeat));
        if self.is_secret() {
            v.extend(self.no_secret().into_iter().map(Problem::Secret));
        }
        for m in &self.machines {
            let game = |n: u8| self.place(n).and_then(|p| p.tribe).map_or(self.rules(), |t| t.game);
            let mut screens = self.people.iter().filter(|p| p.machine == m.number).filter_map(|p| p.place).map(game);
            if screens.next().is_some_and(|first| screens.any(|other| !share_a_screen(first, other))) {
                v.push(Problem::Screens { machine: m.number });
            }
        }
        v.extend(
            self.people
                .iter()
                .filter(|p| p.machine != 0 && p.place.is_some() && !p.ready)
                .map(|p| Problem::Waiting { machine: p.machine, local: p.local }),
        );
        v
    }

    /// Draw the tribes left to chance, from `choices` (those of the games
    /// everybody has). `random` comes from the host, so do the results. Tribes
    /// of another game than the map's are only drawn where no other will do.
    pub fn draw_tribes(&mut self, choices: &[Tribe], mut random: u64) {
        let rules = self.rules();
        for n in self.players() {
            if self.place(n).is_some_and(|p| p.tribe.is_none()) && self.takes_from_others(n) {
                continue;
            }
            // a computer player gets one it can play
            let own = self.tribes(n);
            let computer = self.places[n as usize - 1].computer.is_some();
            let mut choices: Vec<Tribe> = choices.iter().copied().filter(|t| !computer || own.contains(t)).collect();
            if choices.is_empty() && computer {
                choices = own;
            }
            // (and nobody one whose games somebody lacks)
            if choices.iter().any(|t| self.everybody_has(*t)) {
                choices.retain(|t| self.everybody_has(*t));
            }
            self.for_all_alike(n, &mut choices);
            let p = &mut self.places[n as usize - 1];
            // (first the guise: on a map of its own game only tribes of the other one can have it)
            if let Some(guise) = p.guise
                && choices.iter().any(|t| t.can_look_like(guise))
            {
                choices.retain(|t| t.can_look_like(guise));
            }
            if choices.iter().any(|t| t.game == rules) {
                choices.retain(|t| t.game == rules);
            }
            if choices.iter().any(|t| *t != DARK_TRIBE) {
                choices.retain(|t| *t != DARK_TRIBE);
            }
            if p.tribe.is_none() && !choices.is_empty() {
                // splitmix64
                random = random.wrapping_add(0x9e37_79b9_7f4a_7c15);
                let mut z = random;
                z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
                z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
                p.tribe = Some(choices[((z ^ (z >> 31)) % choices.len() as u64) as usize]);
                // (where each team has every tribe somebody may have had this one)
                self.spread_tribes(Some(n));
            }
        }
    }

    /// The games that every machine has: what a tribe can be chosen from.
    pub fn common_games(&self) -> Vec<GameId> {
        GameId::ALL.into_iter().filter(|g| self.machines.iter().all(|m| m.games.contains(g))).collect()
    }

    /// The player number of each of a machine's people in their order there
    /// (0: watches).
    pub fn players_of(&self, machine: u32) -> Vec<u8> {
        self.people.iter().filter(|p| p.machine == machine).map(|p| p.place.unwrap_or(0)).collect()
    }

    /// Host: the changed numbers of a game.
    pub fn set_changes(&mut self, game: GameId, changes: Changes) {
        self.changes.remove(&game);
        if !changes.is_empty() {
            self.changes.insert(game, changes);
        }
    }

    /// The changes that a match of `game` begins with.
    pub fn changes_for(&self, game: GameId) -> Option<&Changes> {
        self.changes.get(&game).filter(|_| !self.campaign)
    }

    /// Whether the time decides a match with these options ([`crate::race`]).
    pub fn has_timed_goal(&self) -> bool {
        crate::options::race(&self.options).is_some_and(|r| r.goal.is_timed())
    }

    /// Begin the match. `path` is the map's file, `seed` the beginning of all
    /// chance in it (Settlers IV always begins the same way).
    pub fn begin(&self, map: &MapData, path: Option<&Path>, book: &Rulebook, seed: u64) -> Result<Match, String> {
        let mut s = self.clone();
        if s.is_secret() {
            s.tell_only_allies();
        }
        s.check_tribes();
        let (of_map, converted) = (map, s.converted(map, book)?);
        let map = converted.as_ref().unwrap_or(map);
        for i in 0..s.places.len() {
            // people without a tribe play the first one
            if s.places[i].computer.is_none() && s.places[i].tribe.is_none() {
                let tribes = s.tribes(i as u8 + 1);
                let usual = s.places[i].guise.and_then(|g| tribes.iter().copied().find(|t| t.usual_variant(g.game) == Some(g)));
                s.places[i].tribe = usual.or_else(|| tribes.first().copied());
            }
        }
        s.draw_tribes(&[], seed);
        s.complete_starts(map, book, seed)?;
        s.mirrored_starts(map, book)?;
        // (a script next to the map's file counts on the one map)
        let path = path.filter(|_| s.repeat.is_once());
        let mut m = match map {
            MapData::S4(m) => s.begin_s4(m, path, book, seed),
            MapData::S2(m) => s.begin_s2(m, seed),
            MapData::S3(m) if !s.campaign && s.other_games(GameId::S3) => {
                s.begin_s4(&crate::mixed::map_of_s3(m)?, None, book, seed).map(|mut m| {
                    m.s4_mut().expect("begun on a map of Settlers IV").set_steeper(crate::mixed::STEEPER);
                    m
                })
            }
            MapData::S3(m) => s.begin_s3(m, seed),
            MapData::Wl(m) => s.begin_wl(m, book, seed),
            MapData::S1(world) => s.begin_s1(world, seed),
        }?;
        if let (MapData::S2(land), Some(_)) = (of_map, &converted) {
            m.scenery = Scenery::beside_widelands(land).map_err(|e| e.to_string())?;
        }
        m.set_colors(s.places.iter().map(|p| p.color).collect());
        s.check_guises();
        m.set_guises(s.places.iter().map(|p| p.guise).collect());
        m.agree_on_cheats(wusel_options::value_in(&s.options, "cheats") != 0);
        m.mark(s.people.iter().filter(|p| is_marked(&p.name)).filter_map(|p| p.place));
        if !s.campaign && matches!(map.game(), GameId::S3 | GameId::S4) {
            m.set_goal(&s.options);
        }
        for n in s.players() {
            let handicap = s.handicap(n);
            if !handicap.is_none() {
                m.set_handicap(n, handicap);
            }
        }
        // the missions of Settlers IV have their own
        if !(s.campaign && map.game() == GameId::S4) {
            for n in s.players() {
                let place = &s.places[n as usize - 1];
                if let Some(c) = &place.computer {
                    let builder = place.tribe.and_then(|t| s.builder(c, t));
                    m.set_computer(n, Some(builder.unwrap_or_else(|| c.clone())));
                }
            }
        }
        if let Some(start) = s.start_of_scripts(seed)? {
            m.begin_scripts(start)?;
        }
        m.set_tempers((1..=s.places.len() as u8).map(|n| s.temper(n)).collect());
        for n in s.players() {
            m.limit_soldiers(n, s.most_soldiers(n).unwrap_or(0));
        }
        Ok(m)
    }

    /// Whose order this computer player builds by in this match, with this tribe ([`ai::builder`]).
    pub fn builder(&self, computer: &Computer, tribe: Tribe) -> Option<Computer> {
        // (building orders are made for a war with goods to begin with, and the original's computer players have none)
        let value = |key| wusel_options::value_in(&self.options, key);
        let orders = !self.campaign && self.map.game == GameId::S4 && matches!(self.goods, 2 | 3) && (value("sturdy_computers") != 0 || computer.is_ours()) && value("goal") == 0;
        ai::builder(computer, tribe, random::is_name(Path::new(&self.map.name))).filter(|_| orders)
    }

    /// The usual computer player of Settlers IV plays this tribe in this match better than it used to: by an order
    /// ([`Setup::builder`]), or, of the Mayans and the Trojans, without what only an order can use.
    pub fn plays_improved(&self, computer: &Computer, tribe: Tribe) -> bool {
        // (`wusel_game::ai::PlayerAi::plain`; `tests/improved.rs` compares both)
        const WITHOUT_ORDER: [u8; 2] = [2, 4];
        let plain = !self.campaign && self.map.game == GameId::S4 && computer.is_ours() && tribe.game == GameId::S4 && WITHOUT_ORDER.contains(&tribe.number);
        plain || self.builder(computer, tribe).is_some()
    }

    /// Does anybody play another game than this one?
    fn other_games(&self, than: GameId) -> bool {
        self.players().iter().filter_map(|&n| self.place(n)?.tribe).any(|t| t.game != than)
    }

    /// The tribes' numbers by place, if everybody's belongs to `game`; 0 for
    /// places nobody chose anything for.
    fn numbers(&self, game: GameId) -> Result<Vec<u8>, String> {
        match self.players().iter().filter_map(|&n| self.place(n)?.tribe).find(|t| t.game != game) {
            Some(t) => Err(format!("this version cannot play {} on a map of {} yet", t.game.title(), game.title())),
            None => Ok(self.places.iter().map(|p| p.tribe.filter(|t| t.game == game).map_or(0, |t| t.number)).collect()),
        }
    }

    /// The players as Settlers II has them. Who plays another game is a guest there.
    fn s2_players(&self) -> Vec<s2::PlayerSetup> {
        let of_place = |(n, p): (u8, &Place)| {
            let first = p.tribe.is_some_and(|t| t.game == GameId::S1);
            let of_s2 = first || p.tribe.is_none_or(|t| t.game == GameId::S2);
            s2::PlayerSetup {
                control: match (self.taken(n), &p.computer) {
                    (false, _) => s2::Control::Nobody,
                    _ if !of_s2 => s2::Control::Guest,
                    (true, None) => s2::Control::Human,
                    (true, _) => s2::Control::Computer,
                },
                nation: p.tribe.map_or(S2_NATIONS[0], |t| nation_of(t)),
                team: p.team.checked_sub(1),
                first: first.then_some(Level { supplies: s1_supplies(if p.computer.is_some() { computers_goods(self.goods) } else { self.goods }), growth: 20 }),
            }
        };
        (1..).zip(&self.places).map(of_place).collect()
    }

    fn s2_settings(&self, seed: u64) -> s2::Settings {
        let mut teams = self.teams();
        teams = self.players().iter().map(|&n| teams[n as usize - 1]).collect();
        teams.sort();
        teams.dedup();
        let mut settings = s2::Settings {
            start_wares: match self.goods {
                0 | 1 => s2::StartWares::Low,
                2 => s2::StartWares::Normal,
                MINIMAL => s2::StartWares::Minimal,
                MINIMAL_PLUS => s2::StartWares::MinimalPlus,
                _ => s2::StartWares::Alot,
            },
            // nothing to win for somebody alone
            objective: if teams.len() > 1 { s2::Objective::TotalDomination } else { s2::Objective::None },
            seed,
            ..Default::default()
        };
        options::apply_s2(&self.options, &mut settings);
        if self.campaign {
            settings.options.peace = 0;
        }
        settings.random_start &= !self.starts_chosen();
        settings
    }

    fn begin_s2(&self, map: &S2Map, seed: u64) -> Result<Match, String> {
        self.numbers(GameId::S2)?;
        let (players, settings) = (self.s2_players(), self.s2_settings(seed));
        if let Some((_, mission)) = self.mission.as_ref().filter(|(campaign, _)| self.campaign && campaign == lessons::CAMPAIGN) {
            let mut m = Match::from(lessons::begin(map, mission, seed)?);
            m.scenery = Scenery::of(map).map_err(|e| e.to_string())?;
            return Ok(m);
        }
        let game = match &self.mission {
            Some((campaign, mission)) if self.campaign && !by_players(campaign) => {
                wusel_s2::campaign::start_with(map, s2_mission(campaign, mission)?, settings.options, seed)
            }
            _ => {
                let changes = self.changes_for(GameId::S2).cloned().unwrap_or_default();
                let places: Vec<_> = self.begins(&map.start_positions()).into_iter().map(|p| p.map(|(x, y)| Pt::new(x, y))).collect();
                wusel_s2::State::from_map_at(map, &places, &players, settings, &changes)
            }
        };
        let game = game.map_err(|e| e.to_string())?;
        let mut m = Match::from(game);
        m.scenery = Scenery::of(map).map_err(|e| e.to_string())?;
        Ok(m)
    }

    fn begin_s1(&self, world: &FirstWorld, seed: u64) -> Result<Match, String> {
        use wusel_s2::first_land::node;
        let map = world.map()?;
        self.numbers(GameId::S1)?;
        let (mut players, mut settings) = (self.s2_players(), self.s2_settings(seed));
        settings.options.influence = true;
        // trees and fields have the first game's own times, which are made for this pace
        settings.options.pace = s2::Pace::Roots;
        // there is no fog in the first game
        if wusel_options::value_in(&self.options, "first_fog") == 0 {
            settings.exploration = s2::Exploration::Disabled;
        }
        let mut castles = vec![None; players.len()];
        if let Some((campaign, name)) = self.mission.as_ref().filter(|_| self.campaign) {
            let mission = s1_mission(campaign, name)?;
            let own = (mission.supplies, mission.growth, mission.castle);
            let all = std::iter::once(own).chain(mission.opponents.iter().map(|o| (o.supplies, o.growth, o.castle)));
            for (i, (supplies, growth, castle)) in all.enumerate().take(players.len()) {
                players[i].first = Some(Level { supplies, growth });
                castles[i] = castle.map(|(column, row)| node(map.size, column.into(), row.into()));
            }
            let task = if campaign == "s1:training" { S1_TASKS.get(name.parse::<usize>().unwrap_or(0).wrapping_sub(1)) } else { None };
            settings.objective = task.map_or(s2::Objective::Superiority, |t| s2::Objective::Task(*t));
        }
        let changes = |game| self.changes_for(game).cloned().unwrap_or_default();
        let (second, first) = (changes(GameId::S2), changes(GameId::S1));
        let mut state = wusel_s2::State::from_world(&map, &castles, &players, settings, &second, &first)
            .map_err(|e| e.to_string())?;
        for (player, at) in (0..).zip(self.begins(&[])) {
            if let Some((x, y)) = at.filter(|_| state.wants_castle(player)) {
                state.place_castle(player, Pt::new(x, y)).map_err(|e| format!("a castle: {e:?}"))?;
            }
        }
        // (a bad place on a map that somebody has drawn is as good as none)
        let of_map = if self.starts_chosen() { Vec::new() } else { world.castles() };
        for (player, at) in (0..).zip(self.begins(&of_map)) {
            if let Some((x, y)) = at.filter(|_| state.wants_castle(player)) {
                _ = state.place_castle(player, Pt::new(x, y));
            }
        }
        // computer players choose at once, people see where the others are
        let mut free = wusel_s2::first_land::Places::new(&state);
        for player in 0..players.len() as u8 {
            if state.players[usize::from(player)].control == s2::Control::Computer && state.wants_castle(player) {
                let place = state.best_castle_of(&mut free).ok_or("no room for a castle in this world")?;
                state.place_castle(player, place).map_err(|e| format!("a castle: {e:?}"))?;
            }
        }
        Ok(state.into())
    }

    fn begin_s3(&self, map: &S3Map, seed: u64) -> Result<Match, String> {
        use wusel_s3::load;
        let peoples = self.numbers(GameId::S3)?;
        let teams = self.teams();
        let seat = |i: usize| {
            let people = S3_PEOPLES[peoples[i] as usize];
            self.taken(i as u8 + 1).then_some(load::Seat { people, team: teams[i] })
        };
        if let Some(n) = peoples.iter().find(|&&n| usize::from(n) >= S3_PEOPLES.len()) {
            return Err(format!("this version does not know tribe {n} of {}", GameId::S3.title()));
        }
        // (of a mission: also who plays, and with whom)
        let mut setup = load::Setup::of_map(map).map_err(|e| e.to_string())?;
        options::apply_s3(&self.options, &mut setup.options);
        if self.campaign {
            // missions are made for the original numbers, and nobody has agreed on anything
            setup.options.without_bases();
            setup.options.agreed = Default::default();
        }
        setup.numbers = self.changes_for(GameId::S3).cloned().unwrap_or_default();
        (setup.seed, setup.mission) = (seed, self.campaign);
        if !self.campaign {
            setup.seats = (0..self.places.len()).map(seat).collect();
            setup.starts = self.begins(&[]).into_iter().map(|at| at.map(|(x, y)| wusel_s3::geo::at(x.into(), y.into()))).collect();
            setup.start_goods = Some(self.s3_goods());
            setup.computers = self.s3_computers();
        }
        let (game, left_out) = load::start(map, &setup).map_err(|e| e.to_string())?;
        if !left_out.is_empty() {
            log::info!("no room for {} things of the map: {left_out:?}", left_out.len());
        }
        Ok(game.into())
    }

    /// A scenario of Widelands: everybody is there, its script does the rest.
    fn begin_scenario(&self, map: &WlMap, name: &str, book: &Rulebook, seed: u64) -> Result<Match, String> {
        use wusel_wl::script::{Main, sources};
        let folder = files::scenario_folder(name)?;
        let data = book.wl(&folder)?;
        let tribe = |n: u8| data.tribes.iter().position(|t| t.name == WL_TRIBES[usize::from(n) % WL_TRIBES.len()]).unwrap_or(0) as u16;
        let seat = |n: &u8| Some(wusel_wl::Seat { tribe: tribe(*n), start: wusel_wl::start::NO_START, team: 0 });
        let seats: Vec<_> = self.numbers(GameId::Wl)?.iter().map(seat).collect();
        let mut state = wusel_wl::State::new(data, map, &seats, seed)?;
        let path = "map:scripting/init.lua".to_string();
        let sources = sources(&files::widelands()?.files, Some(&folder), &path);
        state.begin_script(sources, &Main::Map { path, player: 1, difficulty: u32::from(self.difficulty) + 1, kept: files::kept() })?;
        let mut m = Match::from(state);
        m.scenario = folder;
        Ok(m)
    }

    fn begin_wl(&self, map: &WlMap, book: &Rulebook, seed: u64) -> Result<Match, String> {
        if let Some((_, name)) = self.mission.as_ref().filter(|_| self.campaign) {
            return self.begin_scenario(map, name, book, seed);
        }
        let data = book.wl("")?;
        let (numbers, teams) = (self.numbers(GameId::Wl)?, self.teams());
        let rules = self.wl.unwrap_or_default().fitting();
        let begins = format!("/{}.lua", rules.start_name());
        // everybody in their own team is nobody's friend
        let team = |i: usize| if teams.iter().filter(|t| **t == teams[i]).count() > 1 { teams[i] } else { 0 };
        let seat = |i: usize| {
            let name = WL_TRIBES[usize::from(numbers[i]) % WL_TRIBES.len()];
            let tribe = data.tribes.iter().position(|t| t.name == name).ok_or_else(|| format!("Widelands' files have no {name}"))?;
            let start = data.tribes[tribe].starting_conditions.iter().position(|c| c.script.ends_with(&begins)).unwrap_or(0);
            Ok(wusel_wl::Seat { tribe: tribe as u16, start: start as u16, team: team(i) })
        };
        let seats = (0..self.places.len()).map(|i| self.taken(i as u8 + 1).then(|| seat(i)).transpose()).collect::<Result<Vec<_>, String>>()?;
        let mut state = wusel_wl::State::new_at(data, map, &self.begins(&map.starting_positions), &seats, seed)?;
        if rules.peaceful {
            state.forbid_war();
        }
        // (without the files the last one left still wins)
        if let Ok(own) = crate::files::widelands() {
            let path = format!("scripting/win_conditions/{}.lua", rules.goal_name());
            let sources = wusel_wl::script::sources(&own.files, None, &path);
            state.begin_script(sources, &wusel_wl::script::Main::Win { path, minutes: rules.minutes.into() })?;
        }
        Ok(state.into())
    }

    /// By place; empty where nobody sits.
    fn names_of_people(&self) -> Vec<String> {
        let here = |p: usize| self.people.iter().find(|who| who.place == Some(p as u8 + 1)).map(|who| who.name.clone());
        (0..self.places.len()).map(|p| here(p).unwrap_or_default()).collect()
    }

    /// Begin the match on a map of Settlers IV. `path` is the map's file: a
    /// campaign mission finds its script by it.
    fn begin_s4(&self, map: &MapFile, path: Option<&Path>, book: &Rulebook, seed: u64) -> Result<Match, String> {
        let rules = book.s4_with(self.changes_for(GameId::S4))?;
        // (not the map's: the land can be that of Settlers III, and nobody play it)
        let played = |g: &GameId| self.players().iter().any(|&n| self.place(n).and_then(|p| p.tribe).is_some_and(|t| t.game == *g));
        let others: Vec<GameId> = GameId::ALL.into_iter().filter(|g| *g != GameId::S4 && !self.campaign && played(g)).collect();
        let mixed = !others.is_empty();
        // (in Settlers IV a tribe of another game gets the towers of the one most like it)
        let tribes = if mixed { self.places.iter().map(|p| p.tribe.map_or(0, tribe_like)).collect() } else { self.numbers(GameId::S4)? };
        let mut setup;
        if self.campaign {
            setup = GameSetup::for_map_path(map, path.ok_or("a campaign mission without its file")?, &rules.game_dir);
            setup.campaign = !setup.tutorial;
            setup.difficulty = self.difficulty.min(1);
            if self.difficulty > 0 {
                // hard computer players are kind 3 (as in single player)
                for s in setup.slots.iter_mut().filter(|s| s.kind == 2) {
                    s.kind = 3;
                }
            }
        } else {
            // (some maps have their script in a file of its own)
            setup = match path {
                Some(p) => GameSetup::for_map_path(map, p, &rules.game_dir),
                None => GameSetup::from_map(map),
            };
            setup.tribes = tribes;
            setup.start_resources = known_goods(self.goods);
            setup.slots = self.s4_slots();
        }
        let tweaks = options::s4(&self.options);
        setup.united = tweaks.united_scripts;
        if setup.united && setup.script_name.ends_with(".map") && !self.map.name.is_empty() {
            // (such a script can ask for it, and the file may be called something else elsewhere)
            setup.script_name = format!("{}.map", self.map.name);
        }
        setup.began = wusel_game::script::Began { language: self.language.clone(), names: self.names_of_people(), clock: self.clock };
        let starts: Vec<_> = self.begins(&[]).into_iter().map(|at| at.map(|(x, y)| S4Pos::new(x.into(), y.into()))).collect();
        let mut game = Game::from_map_at(map, rules, setup, &starts).map_err(|e| e.to_string())?;
        game.tweaks = tweaks;
        if self.campaign {
            game.tweaks.agreed = Default::default();
            // (a mission is made for the towers it begins with, and its script says who attacks)
            (game.tweaks.keeps_towers, game.tweaks.never_provoked) = (true, true);
            // (they are played against the computer players of the original)
            game.tweaks.sturdy_computers = false;
            game.tweaks.quarter_strength = false;
        }
        // (a lesson has the numbers it was written for)
        game.tweaks.quarter_strength &= !game.script.setup.tutorial;
        // (missions are as they are, and Settlers IV by itself has all it needs)
        let stone_mine = game.tweaks.stone_mine && !self.campaign && others.contains(&GameId::S3);
        if stone_mine {
            game.enrich_rock(self.players().len() as u32);
        }
        if mixed {
            let changes = |g| self.changes_for(g).cloned().unwrap_or_default();
            let s2 = || {
                let mut settings = self.s2_settings(seed);
                // A contest of goods is for a match in which everybody makes the same ones.
                if matches!(settings.objective, s2::Objective::Economy { .. }) {
                    settings.objective = s2::Objective::TotalDomination;
                }
                PartS2 { players: self.s2_players(), settings, changes: changes(GameId::S2) }
            };
            let s3 = || PartS3 {
                players: self.s3_players(),
                options: wusel_s3::state::Options { stone_mine, ..self.s3_options() },
                seed,
                goods: self.s3_goods(),
                computers: self.s3_computers(),
                changes: changes(GameId::S3),
            };
            let plays = |g| others.contains(&g);
            return Ok(Mixed::new(game, &starts, plays(GameId::S2).then(s2), plays(GameId::S3).then(s3))?.into());
        }
        Ok(game.into())
    }

    /// The players as Settlers III has them. Who plays another game does not play there.
    fn s3_players(&self) -> Vec<wusel_s3::player::Player> {
        let of_place = |(n, (p, team)): (u8, (&Place, u8))| {
            let people = p.tribe.map_or(S3_PEOPLES[0], people_of);
            let mut player = wusel_s3::player::Player::new(people, team);
            player.playing = self.taken(n) && p.tribe.is_none_or(|t| t.game == GameId::S3);
            player
        };
        (1..).zip(self.places.iter().zip(self.teams())).map(of_place).collect()
    }

    fn s3_options(&self) -> wusel_s3::state::Options {
        let mut settings = wusel_s3::state::Options::default();
        options::apply_s3(&self.options, &mut settings);
        settings
    }

    /// The computer players, by the numbers of the game of Settlers III.
    fn s3_computers(&self) -> Vec<u8> {
        (0..).zip(&self.places).filter(|(_, p)| p.computer.is_some()).map(|(n, _)| n).collect()
    }

    fn s3_goods(&self) -> StartGoods {
        match self.goods {
            0 | 1 => StartGoods::Low,
            2 => StartGoods::Medium,
            MINIMAL => StartGoods::Minimal,
            MINIMAL_PLUS => StartGoods::MinimalPlus,
            _ => StartGoods::High,
        }
    }

    /// The places as Settlers IV has them.
    pub fn s4_slots(&self) -> Vec<Slot> {
        let slot = |(n, team): (u8, u8)| match (self.taken(n), &self.places[n as usize - 1].computer) {
            // empty places are closed: no settlement nobody plays
            (false, _) => Slot { team: 0, kind: 0 },
            _ if self.places[n as usize - 1].tribe.is_some_and(|t| t.game != GameId::S4) => Slot { team, kind: Slot::GUEST },
            (true, None) => Slot { team, kind: 1 },
            (true, Some(_)) if self.has_start_goods(n) == Some(false) => Slot { team, kind: Slot::PLAIN },
            // (the goods at the start know two kinds of computer players: easy ones get some more
            // than people, all others twice that and a few soldiers)
            (true, Some(c)) => Slot { team, kind: if of_three(c) == 0 { 2 } else { 3 } },
        };
        (1..).zip(self.teams()).map(slot).collect()
    }

    /// The host wants that the savegame and the recording of the match open only with the keys of all its teams.
    pub fn wants_secret(&self) -> bool {
        wusel_options::value_in(&self.options, "secret_match") != 0
    }

    /// It is such a match. (With nobody else in the room there is nobody to have a secret from, and what goes on from a
    /// recording was seen by everybody.)
    pub fn is_secret(&self) -> bool {
        self.wants_secret() && self.show.is_none() && self.machines.len() > 1
    }

    /// Nobody gets to know the numbers of other teams, and nothing that shows them can be switched on.
    fn tell_only_allies(&mut self) {
        let numbers = wusel_options::value_in(&self.options, "statistics_of_others").max(1);
        for (key, value) in [("cheats", 0), ("statistics_of_others", numbers)] {
            self.options.retain(|o| o.0 != key);
            self.options.push((key.into(), value));
        }
    }

    /// The teams that have people in them: what the team is called (0: it is one place without a team), and its people
    /// with their places. Those who have a place together are one team in any case.
    pub fn sides(&self) -> Vec<(u8, Vec<(u8, String)>)> {
        let teams = self.teams();
        let mut sides: BTreeMap<u8, Vec<(u8, String)>> = BTreeMap::new();
        for player in 1..=self.places.len() as u8 {
            let people = self.at(player).map(|p| (player, p.name.clone()));
            let people: Vec<_> = people.collect();
            if !people.is_empty() {
                sides.entry(teams[usize::from(player) - 1]).or_default().extend(people);
            }
        }
        let called = |people: &[(u8, String)]| people.first().and_then(|p| self.place(p.0)).map_or(0, |p| p.team);
        sides.into_values().map(|people| (called(&people), people)).collect()
    }

    /// Everything that is in the way of a secret match.
    pub fn no_secret(&self) -> Vec<NoSecret> {
        let sides = self.sides();
        let mut all = Vec::new();
        if sides.len() < 2 {
            all.push(NoSecret::OneTeam);
        }
        for machine in self.machines.iter().map(|m| m.number) {
            let own = self.players_of(machine);
            let plays = |side: &&(u8, Vec<(u8, String)>)| side.1.iter().any(|p| own.contains(&p.0));
            if sides.iter().filter(plays).count() > 1 {
                all.push(NoSecret::Shared { machine });
            } else if own.contains(&0) && (machine == 0 || own.iter().any(|p| *p > 0)) {
                all.push(NoSecret::Watched { machine });
            }
        }
        all.extend(self.machines.iter().filter(|m| m.keyless).map(|m| NoSecret::Release { machine: m.number }));
        all
    }

    /// The teams by place, with a number of its own for everybody without one.
    pub fn teams(&self) -> Vec<u8> {
        let mut unused = (1..=u8::MAX).filter(|t| self.places.iter().all(|p| p.team != *t));
        self.places.iter().map(|p| if p.team > 0 { p.team } else { unused.next().unwrap_or(0) }).collect()
    }
}

/// How strong a computer player is among its own: 0 easy, 1 normal, 2 hard.
fn of_three(c: &Computer) -> u8 {
    match ai::find(c).map_or(1, |a| a.about().levels.len()) {
        0 | 1 => 1,
        all => ((usize::from(c.level).clamp(1, all) * 3).div_ceil(all) - 1) as u8,
    }
}

/// The peoples of Settlers II and III by the number of their [`Tribe`].
/// Never change the order.
pub const S2_NATIONS: [wusel_s2::data::Nation; 4] = {
    use wusel_s2::data::Nation::*;
    [Romans, Vikings, Japanese, Africans]
};
pub const S3_PEOPLES: [S3People; 8] = {
    use S3People::*;
    [Roman, Egyptian, Asian, Amazon, Viking, Mayan, Trojan, RomanFour]
};

/// The tribes of Widelands in the same way, by their names in its files.
pub const WL_TRIBES: [&str; 5] = ["barbarians", "empire", "atlanteans", "frisians", "amazons"];

/// The window can have the views of both games.
fn share_a_screen(a: GameId, b: GameId) -> bool {
    let both = |of: [GameId; 2]| of.contains(&a) && of.contains(&b);
    a == b || both([GameId::S2, GameId::S4]) || both([GameId::S3, GameId::S4]) || both([GameId::S1, GameId::S2])
}

/// How the buildings of a tribe look in Settlers III: its own people, or the one most like it.
pub(crate) fn people_of(tribe: Tribe) -> S3People {
    use S3People::*;
    // (who lives by the rules of Settlers III has a number there, wherever they are at home)
    let tribe = if tribe.game == GameId::S3 { tribe } else { tribe.home() };
    match (tribe.game, tribe.number) {
        (GameId::S3, n) => S3_PEOPLES[usize::from(n) % S3_PEOPLES.len()],
        // Vikings
        (GameId::S2 | GameId::S4, 1) => Amazon,
        // Japanese, Mayans
        (GameId::S2 | GameId::S4, 2) => Asian,
        // Nubians, the Dark Tribe with their pyramids
        (GameId::S2 | GameId::S4, 3) => Egyptian,
        _ => Roman,
    }
}

/// How the buildings of a tribe look in Settlers II: its own nation, or the one most like it.
fn nation_of(tribe: Tribe) -> wusel_s2::data::Nation {
    use wusel_s2::data::Nation::*;
    let tribe = tribe.home();
    match (tribe.game, tribe.number) {
        (GameId::S2, n) => S2_NATIONS[usize::from(n) % S2_NATIONS.len()],
        // Egyptians, Asians, Amazons
        (GameId::S3, 1) => Africans,
        (GameId::S3, 2) => Japanese,
        (GameId::S3, 3) => Vikings,
        (_, 1) => Vikings,
        // Mayans, and the Dark Tribe with their pyramids
        (GameId::S4, 2 | 3) => Africans,
        _ => Romans,
    }
}

/// Who plays instead of a tribe when the whole match gets other rules: between Settlers II and
/// Widelands the most similar one, all others are left to chance.
fn same_kind(tribe: Tribe, game: GameId) -> Option<Tribe> {
    // (numbers of Settlers II and of Widelands: the empire stands for the Romans, the barbarians
    // for the Vikings, the atlanteans for the Japanese and the amazons for the Nubians)
    const SAME: [(u8, u8); 4] = [(0, 1), (1, 0), (2, 2), (3, 4)];
    let number = match (tribe.game, game) {
        (a, b) if a == b => Some(tribe.number),
        (GameId::S2, GameId::Wl) => SAME.iter().find(|s| s.0 == tribe.number).map(|s| s.1),
        (GameId::Wl, GameId::S2) => SAME.iter().find(|s| s.1 == tribe.number).map(|s| s.0),
        _ => None,
    };
    number.map(|number| Tribe { game, number })
}

/// The tribe of Settlers IV that is most like another game's.
fn tribe_like(tribe: Tribe) -> u8 {
    // (who lives by the rules of Settlers IV has a number there, wherever they are at home)
    let tribe = if tribe.game == GameId::S4 { tribe } else { tribe.home() };
    match (tribe.game, tribe.number) {
        (GameId::S4, n) => n,
        // Vikings
        (GameId::S2, 1) => 1,
        // Japanese and Nubians: Mayans
        (GameId::S2, 2 | 3) => 2,
        // Egyptians: Trojans; Asians: Mayans; Amazons: Vikings
        (GameId::S3, 1) => 4,
        (GameId::S3, 2) => 2,
        (GameId::S3, 3) => 1,
        _ => 0,
    }
}

/// A campaign that players made (`library:s2/…`), not one of the game's own.
fn by_players(campaign: &str) -> bool {
    !campaign.starts_with("s2:")
}

fn s2_mission(campaign: &str, mission: &str) -> Result<&'static wusel_s2::campaign::Mission, String> {
    wusel_s2::campaign::find(campaign, mission).ok_or_else(|| format!("no mission {mission} in {campaign}"))
}

/// Four as in the original, more where there is room.
pub fn s1_parties(world: &World) -> u8 {
    let (across, down) = world.size.repeat();
    let once = if world.size.number() < 5 { 4 } else { 8 };
    u8::try_from(once * usize::from(across) * usize::from(down)).unwrap_or(u8::MAX).min(most_players(GameId::S1) as u8)
}

/// What is to be done in the first training games of Settlers I; in the last one there is
/// somebody to conquer.
const S1_TASKS: [s2::Task; 5] =
    [s2::Task::Fortresses, s2::Task::BoardsAndStones, s2::Task::FishMeatAndBread, s2::Task::SteelAndGold, s2::Task::WeaponsAndTools];

/// The missions by number, and the training games.
fn s1_mission(campaign: &str, mission: &str) -> Result<wusel_formats_s1::mission::Mission, String> {
    use wusel_formats_s1::mission::{MISSIONS, Mission, TRAINING, TRAINING_LEVEL};
    let unknown = || format!("no mission {mission} in {campaign}");
    let i = mission.parse::<usize>().ok().and_then(|n| n.checked_sub(1)).ok_or_else(unknown)?;
    if campaign == "s1:training" {
        let map = *TRAINING.get(i).ok_or_else(unknown)?;
        let level = TRAINING_LEVEL;
        // (the weakest one of the missions; what the original takes is not known)
        let opponents = if i < S1_TASKS.len() { &[] } else { MISSIONS[0].opponents };
        return Ok(Mission { password: "", map, supplies: level, growth: level, castle: None, opponents });
    }
    MISSIONS.get(i).copied().ok_or_else(unknown)
}

fn s3_people(name: &str) -> Option<u8> {
    S3_PEOPLES.iter().position(|p| p.name() == name).map(|i| i as u8)
}

/// The people a map gives a player.
fn s3_number(p: &wusel_formats_s3::map::Player) -> Option<u8> {
    p.people.and_then(|p| s3_people(p.name())).or(p.guest.filter(|g| usize::from(*g) < S3_PEOPLES.len()))
}

/// Somebody's name in a mission of Settlers III: the maps have some in small letters ("tsu-tang outpost").
fn person(s: &str) -> String {
    let word = |w: &str| w.chars().take(1).flat_map(char::to_uppercase).chain(w.chars().skip(1)).collect::<String>();
    name(&s.split_whitespace().map(word).collect::<Vec<_>>().join(" "))
}

/// Whether `path` is a campaign mission of Settlers IV (in `Map/Campaign`).
pub fn is_campaign_map(path: &Path) -> bool {
    path.parent().and_then(|p| p.file_name()).is_some_and(|n| n.eq_ignore_ascii_case("campaign"))
}

pub(crate) fn name(s: &str) -> String {
    let most = NAME + if is_marked(s) { MARK.len() } else { 0 };
    let s: String = s.chars().filter(|c| !c.is_control()).take(most).collect();
    s.trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    const S2: Tribe = Tribe { game: GameId::S2, number: 1 };
    const S4: Tribe = Tribe { game: GameId::S4, number: 0 };

    fn setup(places: usize) -> Setup {
        let map = Map { game: GameId::S4, name: "Test".into(), checksum: 1 };
        Setup::new(map, vec![None; places], "Host", GameId::ALL.to_vec())
    }

    #[test]
    fn amounts_of_goods() {
        assert_eq!([0, 1, 2, 3, 4, 5, 6, 255].map(known_goods), [1, 1, 2, 3, 4, 5, 3, 3]);
        assert_eq!(GOODS.map(s1_supplies), [0, 5, 10, 20, 30]);
    }

    fn join(s: &mut Setup, machine: u32, local: u8) -> bool {
        s.apply(machine, Wish::Join { local, name: format!("P{machine}.{local}"), device: Device::Controller })
    }

    /// The keys of a secret match go to these teams: one person too many in a team, or two teams at one machine, and
    /// somebody could open what is not theirs.
    #[test]
    fn who_can_play_a_secret_match() {
        let mut s = setup(5);
        s.options = vec![("secret_match".into(), 1)];
        assert!(join(&mut s, 0, 0));
        assert_eq!((s.sides().len(), s.no_secret()), (1, vec![NoSecret::OneTeam]));
        assert!(s.wants_secret() && !s.is_secret(), "whoever plays alone is not held up by it");
        for machine in 1..=2 {
            s.add_machine(machine, "Other");
            assert!(join(&mut s, machine, 0));
        }
        assert!(s.is_secret());
        // everybody against everybody, and a computer player, who needs no key
        assert!(s.set_computer(4, Some(Computer::new(ai::S4_OWN, 2))));
        let of = |player: u8, machine: u32| (player, format!("P{machine}.0"));
        assert_eq!(s.sides(), [(0, vec![of(1, 0)]), (0, vec![of(2, 1)]), (0, vec![of(3, 2)])]);
        assert!(s.no_secret().is_empty());
        // the second and the third are a team, and so is the computer player with the first
        for (player, team) in [(1, 4), (2, 2), (3, 2), (4, 4)] {
            s.place_mut(player).unwrap().team = team;
        }
        assert_eq!(s.sides(), [(2, vec![of(2, 1), of(3, 2)]), (4, vec![of(1, 0)])]);
        assert!(s.no_secret().is_empty() && !s.problems().iter().any(|p| matches!(p, Problem::Secret(_))));

        // two people of one team at a machine are no secret to each other, those of two teams are
        assert!(join(&mut s, 2, 1));
        assert_eq!(s.person(2, 1).unwrap().place, Some(5));
        s.place_mut(5).unwrap().team = 2;
        assert!(s.no_secret().is_empty());
        s.place_mut(5).unwrap().team = 0;
        assert_eq!(s.no_secret(), [NoSecret::Shared { machine: 2 }]);
        assert!(s.problems().contains(&Problem::Secret(NoSecret::Shared { machine: 2 })));
        // nobody watches beside somebody who plays
        assert!(s.apply(2, Wish::Sit { local: 1, place: None }));
        assert_eq!(s.no_secret(), [NoSecret::Watched { machine: 2 }]);
        assert!(s.apply(2, Wish::Leave { local: 1 }));
        s.machines[1].keyless = true;
        assert_eq!(s.no_secret(), [NoSecret::Release { machine: 1 }]);
        // what would show the others is off in the match, whatever the room says
        let value = |s: &Setup, key| wusel_options::value_in(&s.options, key);
        for (statistics, then) in [(0, 1), (1, 1), (2, 2)] {
            s.options = vec![("secret_match".into(), 1), ("cheats".into(), 1), ("statistics_of_others".into(), statistics)];
            s.tell_only_allies();
            assert_eq!((value(&s, "cheats"), value(&s, "statistics_of_others"), s.wants_secret()), (0, then, true));
        }
        s.options.clear();
        assert!(!s.problems().iter().any(|p| matches!(p, Problem::Secret(_))), "nobody asks in an ordinary match");
    }

    #[test]
    fn colours_that_are_left() {
        let mut s = setup(3);
        assert!(s.set_computer(3, Some(Computer::new(ai::S4_OWN, 2))));
        s.add_machine(1, "Other");
        assert!(join(&mut s, 0, 0) && join(&mut s, 1, 0));
        assert_eq!((s.person(0, 0).unwrap().place, s.person(1, 0).unwrap().place), (Some(1), Some(2)));
        let (people, computer) = (s.places[1].color, s.places[2].color);
        assert_eq!((s.wear(1, 0), s.wear(1, people), s.wear(1, computer)), (Wear::Own, Wear::Taken(2), Wear::Swap(3)));
        // red and blue have others beside them
        (s.places[0].color, s.places[1].color, s.places[2].color) = (9, 0, 1);
        let near = |s: &Setup, n: u8| (0..s.colors()).find(|c| s.wear(1, *c) == Wear::Alike(n));
        assert!(near(&s, 2).is_some() && near(&s, 3).is_some() && s.colors() == 64);
        assert!((0..64).filter(|c| s.wear(1, *c) == Wear::Free).count() > 40);
        // whoever is not there yet is no reason
        assert!(s.set_computer(3, None) && near(&s, 3).is_none() && s.wear(1, computer) == Wear::Free);
    }

    /// A limit of soldiers is there for the hard one of Settlers IV and with a peace only: nobody else would keep to it.
    #[test]
    fn a_hard_one_can_be_held_back_in_the_peace() {
        let mut s = setup(3);
        assert!(s.set_computer(2, Some(Computer::new(ai::S4_OWN, 3))));
        assert!(s.most_soldiers(2).is_none() && !s.set_most_soldiers(2, 100), "no peace");
        s.options = vec![("peace_time".into(), 1)];
        assert_eq!((s.most_soldiers(2), s.most_soldiers(1)), (Some(0), None));
        assert!(s.set_most_soldiers(2, 100) && s.most_soldiers(2) == Some(100));
        assert!(s.set_most_soldiers(2, u16::MAX) && s.most_soldiers(2) == Some(Place::MOST_SOLDIERS));
        assert!(s.set_computer(2, Some(Computer::new(ai::S4_OWN, 2))) && s.most_soldiers(2).is_none(), "normal");
        assert!(s.set_computer(2, Some(Computer::new(ai::S4_OWN, 3))) && s.most_soldiers(2).is_some(), "it waits for a hard one");
        // the next match has it, too; whoever comes instead does not
        let mut next = setup(3);
        next.arrange_like(&s, s.options.clone());
        assert_eq!(next.most_soldiers(2), Some(Place::MOST_SOLDIERS));
        assert!(s.set_computer(2, None) && s.set_computer(2, Some(Computer::new(ai::S4_OWN, 3))));
        assert_eq!(s.most_soldiers(2), Some(0));
        // an older release says nothing about it
        let mut old = serde_json::to_value(&s).unwrap();
        old["places"].as_array_mut().unwrap().iter_mut().for_each(|p| assert!(p.as_object_mut().unwrap().remove("most_soldiers").is_some()));
        assert_eq!(serde_json::from_value::<Setup>(old).unwrap(), s);
    }

    #[test]
    fn computers_make_room_for_people() {
        let mut s = setup(3);
        for n in 2..=3 {
            assert!(s.set_computer(n, Some(Computer::new(ai::S4_OWN, 2))));
        }
        s.places[1].tribe = Some(Tribe { game: GameId::S4, number: 3 });
        s.add_machine(1, "Other");
        assert!(join(&mut s, 0, 0) && join(&mut s, 1, 0));
        assert_eq!(s.players_of(1), [2]);
        let place = s.place(2).unwrap();
        assert!(place.computer.is_none() && place.tribe.is_none(), "people do not play the Dark Tribe");
        assert!(s.place(3).unwrap().computer.is_some());
        // who has gone leaves the place to the next one
        s.remove_machine(1);
        assert_eq!((s.free_place(), s.players()), (Some(2), vec![1, 3]));
        // where a tribe may be shared nobody has to go
        s.set_shared(true);
        s.add_machine(2, "Third");
        assert!(join(&mut s, 2, 0) && join(&mut s, 2, 1));
        assert_eq!(s.players_of(2), [2, 1]);
        s.set_shared(false);
        assert!(s.place(3).unwrap().computer.is_some());
    }

    #[test]
    fn people_and_tribes_are_separate() {
        let mut s = setup(3);
        s.add_machine(1, "Other");
        assert!(join(&mut s, 0, 0) && join(&mut s, 0, 1) && join(&mut s, 1, 0) && join(&mut s, 1, 1));
        assert!(!join(&mut s, 1, 1), "joined already");
        assert!(!join(&mut s, 7, 0), "a machine nobody knows");
        let places: Vec<_> = s.people.iter().map(|p| p.place).collect();
        assert_eq!(places, [Some(1), Some(2), Some(3), None], "the fourth person watches");
        // two people, one tribe
        assert!(!s.apply(1, Wish::Sit { local: 1, place: Some(3) }), "tribes are not shared");
        s.set_shared(true);
        assert!(s.apply(1, Wish::Sit { local: 1, place: Some(3) }));
        assert_eq!(s.at(3).count(), 2);
        assert_eq!(s.players_of(1), [3, 3]);
        assert!(s.apply(1, Wish::Tribe { local: 1, tribe: Some(S2) }));
        assert_eq!(s.place(3).unwrap().tribe, Some(S2));
        let dark = Tribe { game: GameId::S4, number: 3 };
        assert!(!s.apply(1, Wish::Tribe { local: 1, tribe: Some(dark) }), "not for people");
        s.set_shared(false);
        assert_eq!(s.players_of(1), [3, 0], "one of them has to go");
        assert!(!s.apply(1, Wish::Sit { local: 1, place: Some(4) }), "no such place");
        s.remove_machine(1);
        assert_eq!(s.players(), [1, 2]);
        assert_eq!(s.people.len(), 2);
    }

    #[test]
    fn computers_and_closed_places() {
        let mut s = setup(3);
        join(&mut s, 0, 0);
        let own = |level| Some(Computer::new(ai::S4_OWN, level));
        assert!(s.set_computer(1, own(2)));
        assert_eq!(s.person(0, 0).unwrap().place, None, "the computer took the place");
        assert!(!s.apply(0, Wish::Sit { local: 0, place: Some(1) }));
        s.set_closed(2, true);
        assert_eq!(s.free_place(), Some(3));
        assert_eq!(s.players(), [1]);
        s.set_closed(1, true);
        assert_eq!(s.problems(), [Problem::Empty]);
    }

    /// The host's option decides whether anybody can choose the Dark Tribe.
    #[test]
    fn the_dark_tribe_is_an_option() {
        let on = |v| vec![("dark_tribe".to_string(), v)];
        let mut s = setup(3);
        join(&mut s, 0, 0);
        assert!(s.set_computer(2, Some(Computer::new(ai::S4_OWN, 2))) && s.set_computer(3, Some(Computer::new(ai::S4_OWN, 2))));
        let choose = |s: &mut Setup| s.apply(0, Wish::Tribe { local: 0, tribe: Some(DARK_TRIBE) });
        assert!(!choose(&mut s) && !s.give_tribe(2, Some(DARK_TRIBE)));
        s.set_options(on(1));
        assert!(s.tribes(1).contains(&DARK_TRIBE) && s.all_tribes(2).contains(&DARK_TRIBE));
        assert!(choose(&mut s) && s.give_tribe(2, Some(DARK_TRIBE)));
        // only whoever wants it gets it
        for seed in 0..40 {
            let mut drawn = s.clone();
            drawn.draw_tribes(&s.tribes(1), seed);
            assert_eq!([0, 1].map(|p: usize| drawn.places[p].tribe), [Some(DARK_TRIBE); 2]);
            assert!(drawn.places[2].tribe.is_some_and(|t| t != DARK_TRIBE));
        }
        // another map of the game keeps it, another game or the option turned off does not
        s.set_map(s.map.clone(), vec![None; 3]);
        assert_eq!(s.places[0].tribe, Some(DARK_TRIBE));
        let mut other = s.clone();
        other.set_map(Map { game: GameId::S2, ..s.map.clone() }, vec![None; 3]);
        assert!(!other.offered().contains(&DARK_TRIBE) && other.places[0].tribe.is_none());
        s.set_options(on(0));
        assert_eq!([0, 1].map(|p: usize| s.places[p].tribe), [None; 2]);
        // a map with a Dark Tribe of its own has it either way
        s.set_map(s.map.clone(), vec![None, Some(DARK_TRIBE)]);
        assert_eq!((s.places[1].tribe, s.tribes(2)), (Some(DARK_TRIBE), vec![DARK_TRIBE]));
    }

    /// Somebody else plays another game at the same screen.
    #[test]
    fn two_games_at_one_screen() {
        let mut s = setup(3);
        join(&mut s, 0, 0);
        join(&mut s, 0, 1);
        s.apply(0, Wish::Tribe { local: 0, tribe: Some(S4) });
        assert_eq!(s.problems(), []);
        s.apply(0, Wish::Tribe { local: 1, tribe: Some(S2) });
        assert_eq!(s.problems(), []);
        assert!(share_a_screen(GameId::S3, GameId::S4) && !share_a_screen(GameId::S2, GameId::S3));
    }

    #[test]
    fn what_is_missing_where() {
        let mut s = setup(2);
        join(&mut s, 0, 0);
        s.apply(0, Wish::Tribe { local: 0, tribe: Some(S4) });
        assert_eq!(s.problems(), []);
        s.add_machine(5, "Other");
        s.apply(5, Wish::Files { games: vec![GameId::S4, GameId::S4] });
        assert_eq!(s.common_games(), [GameId::S4]);
        join(&mut s, 5, 0);
        s.apply(5, Wish::Tribe { local: 0, tribe: Some(S2) });
        assert_eq!(s.games(), [GameId::S4, GameId::S2]);
        let p = s.problems();
        assert!(p.contains(&Problem::Files { machine: 5, game: GameId::S2 }), "{p:?}");
        assert!(p.contains(&Problem::Waiting { machine: 5, local: 0 }), "{p:?}");
        s.apply(5, Wish::Files { games: GameId::ALL.to_vec() });
        assert!(!s.problems().iter().any(|p| matches!(p, Problem::Files { .. })));
        s.set_map(Map { name: "Other".into(), ..s.map.clone() }, vec![Some(S4)]);
        assert_eq!(s.person(5, 0).unwrap().place, None, "one place only");
        assert!(!s.apply(0, Wish::Tribe { local: 0, tribe: Some(S2) }), "the map decides");
    }

    #[test]
    fn a_newcomer_shares_the_emptiest_tribe() {
        let mut s = setup(2);
        s.set_shared(true);
        for local in 0..4 {
            join(&mut s, 0, local);
        }
        assert_eq!(s.players_of(0), [1, 2, 1, 2]);
        s.places[0].team = 2;
        assert_eq!(s.teams(), [2, 1], "nobody's team is a team of its own");
    }

    #[test]
    fn a_colour_has_one_owner() {
        let mut s = setup(4);
        join(&mut s, 0, 0);
        join(&mut s, 0, 1);
        assert!(!s.apply(0, Wish::Color { local: 0, color: 1 }), "somebody's");
        assert!(s.apply(0, Wish::Color { local: 0, color: 3 }), "an empty place gives it away");
        assert!(!s.apply(0, Wish::Color { local: 0, color: COLORS }));
        let mut c: Vec<_> = s.places.iter().map(|p| p.color).collect();
        c.sort();
        assert_eq!(c, [0, 1, 2, 3]);
    }

    #[test]
    fn chance_is_the_same_everywhere() {
        let mut a = setup(20);
        for n in 0..20 {
            a.add_machine(n, "Somebody");
            assert!(join(&mut a, n, 0));
        }
        a.places[4].tribe = Some(S2);
        let other = Tribe { number: S4.number + 1, ..S4 };
        let mut b = a.clone();
        a.draw_tribes(&[S2, S4, other], 99);
        b.draw_tribes(&[S2, S4, other], 99);
        assert_eq!(a, b);
        assert_eq!(a.places[4].tribe, Some(S2));
        let of = |t| a.places.iter().filter(|p| p.tribe == Some(t)).count();
        assert!(of(other) > 3 && of(S4) > 3 && of(other) + of(S4) == 19, "nobody gets into another game by chance");
    }
}
