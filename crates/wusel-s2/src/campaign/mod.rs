// Copyright (C) 2005 - 2025 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! The campaigns of The Settlers II: ten chapters of the Romans and the nine continents of
//! the Mission CD.
//!
//! What a mission is stands in tables ([`roman`], [`world`]): who plays, what everybody has
//! at the start, which kinds of buildings wait for a discovery, and the [`Event`]s. They come
//! from the campaign scripts of Return to the Roots; where these differ from the game's own
//! mission files (`DATA/MISSIONS/MIS_000?.RTX`), the game is followed, and a test compares
//! both. How far a match has come is its [`Progress`], a part of the [`State`](crate::State).
//!
//! ```no_run
//! use wusel_s2::campaign::{self, Outcome, Preset};
//! use wusel_s2::notes::Note;
//!
//! # fn main() -> Result<(), Box<dyn std::error::Error>> {
//! let mission = campaign::find("s2:roman", "1").expect("the first chapter");
//! let map = wusel_formats_s2::Map::open(std::path::Path::new(mission.map))?;
//! let mut game = campaign::start(&map, mission, Preset::Vanilla, 1)?;
//! game.step();
//! for note in game.take_notes() {
//!     if let Note::Mission(page) = note {
//!         // Show text page.text, below it page.hint; the list so far is in game.diary().
//!         println!("{:?}: {} {}", page.kind, page.text.unwrap().file(), page.text.unwrap().number);
//!     }
//! }
//! assert_eq!(game.mission.as_ref().unwrap().outcome, Outcome::Open);
//! # Ok(())
//! # }
//! ```
//!
//! The rules hold no words of the game. A [`TextId`] says in which of its text files the
//! client finds them.

mod events;
pub mod roman;
mod setup;
pub mod world;

use crate::animals::Species;
use crate::data::{BuildingType, Good, Job, Nation};
use crate::geometry::Pt;
use crate::ground::ResourceKind;
use crate::settings::Options;
use serde::{Deserialize, Serialize};
pub use setup::{start, start_with};

/// The human player of every mission; the others are computer players.
pub const HUMAN: u8 = 0;

/// `ONGAME`: "You have successfully completed chapter %d."
pub const CHAPTER_COMPLETED: TextId = TextId { file: TextFile::Game, number: 422 };
/// `ONGAME`: "New building type:"
pub const NEW_BUILDING_TYPE: TextId = TextId { file: TextFile::Game, number: 477 };
/// `ONGAME`: for the last of the nine continents. A match does not know of the others.
pub const WORLD_CONQUERED: TextId = TextId { file: TextFile::Game, number: 582 };

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Campaign {
    Roman,
    World,
}

impl Campaign {
    pub const ALL: [Self; 2] = [Self::Roman, Self::World];

    /// The name in the list of campaigns.
    pub fn name(self) -> &'static str {
        match self {
            Self::Roman => "s2:roman",
            Self::World => "s2:world",
        }
    }

    pub fn missions(self) -> &'static [Mission] {
        match self {
            Self::Roman => &roman::MISSIONS,
            Self::World => &world::MISSIONS,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct MissionId {
    pub campaign: Campaign,
    /// From 1.
    pub number: u8,
}

impl MissionId {
    pub fn mission(self) -> Option<&'static Mission> {
        self.campaign.missions().iter().find(|m| m.id == self)
    }
}

/// All missions of both campaigns.
pub fn missions() -> impl Iterator<Item = &'static Mission> {
    Campaign::ALL.into_iter().flat_map(|c| c.missions())
}

/// A mission by its names in the list of campaigns: `s2:roman` and `1`, `s2:world` and
/// `europe`.
pub fn find(campaign: &str, mission: &str) -> Option<&'static Mission> {
    missions().find(|m| m.id.campaign.name() == campaign && m.name == mission)
}

/// A place on the map of a mission.
pub type Place = (u16, u16);

/// The script of a mission.
#[derive(Debug)]
pub struct Mission {
    pub id: MissionId,
    /// The name in the list of campaigns.
    pub name: &'static str,
    /// The map, below the folder of the game.
    pub map: &'static str,
    /// The human player, then the computer players.
    pub seats: &'static [Seat],
    /// Nobody can build these at the start. The original has one list for everybody.
    pub forbidden: &'static [BuildingType],
    /// More animals than there are on the map: kind, how many, where.
    pub animals: &'static [(Species, u8, Place)],
    /// The gate to the next chapter.
    pub gate: Option<Place>,
    /// Computer players do not build this many nodes around these places.
    pub barriers: &'static [(u8, Place)],
    /// The first headquarters is a tent. Only a matter of looks.
    pub tent: bool,
    pub events: &'static [Event],
}

/// Somebody who plays in a mission.
#[derive(Debug)]
pub struct Seat {
    pub character: Character,
    /// Players he has a treaty with in the original script. Two computer players who name each
    /// other are allies here. The human player is named too, by some; what that means is not
    /// known, probably that they do not begin the war.
    pub friends: &'static [u8],
    /// The headquarters in the script. It counts only if the map has none for the player; some maps
    /// have it a few nodes away.
    pub hq: Option<Place>,
    /// Buildings that stand there already, besides the headquarters.
    pub houses: &'static [(BuildingType, Place)],
    /// What is in the headquarters; `None`: the usual things.
    pub stock: Option<Goods>,
}

#[derive(Debug)]
pub struct Goods {
    pub goods: &'static [(Good, u32)],
    pub people: &'static [(Job, u32)],
}

/// The persons of the original, in its order: three of each tribe.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Character {
    /// The player himself.
    Octavius,
    Julius,
    Brutus,
    Erik,
    Knut,
    Olof,
    Yamauchi,
    Tsunami,
    Hakirawashi,
    Shaka,
    Todo,
    MngaTscha,
}

impl Character {
    pub fn name(self) -> &'static str {
        match self {
            Self::Octavius => "Octavius",
            Self::Julius => "Julius",
            Self::Brutus => "Brutus",
            Self::Erik => "Erik",
            Self::Knut => "Knut",
            Self::Olof => "Olof",
            Self::Yamauchi => "Yamauchi",
            Self::Tsunami => "Tsunami",
            Self::Hakirawashi => "Hakirawashi",
            Self::Shaka => "Shaka",
            Self::Todo => "Todo",
            Self::MngaTscha => "Mnga Tscha",
        }
    }

    const ALL: [Self; 12] = [
        Self::Octavius,
        Self::Julius,
        Self::Brutus,
        Self::Erik,
        Self::Knut,
        Self::Olof,
        Self::Yamauchi,
        Self::Tsunami,
        Self::Hakirawashi,
        Self::Shaka,
        Self::Todo,
        Self::MngaTscha,
    ];

    /// A leader of the tribe; after the third the first comes again.
    pub fn of(nation: Nation, nth: usize) -> Self {
        let mut own = Self::ALL.into_iter().filter(|c| c.nation() == nation);
        own.nth(nth % 3).unwrap_or(Self::Octavius)
    }

    /// By its number in maps and scripts.
    pub fn numbered(number: u8) -> Option<Self> {
        Self::ALL.get(usize::from(number)).copied()
    }

    /// The number of the portrait, from the first one in the game's file.
    pub fn portrait(self) -> u8 {
        [12, 0, 1, 10, 5, 4, 3, 2, 9, 7, 11, 6][self as usize]
    }

    pub fn nation(self) -> Nation {
        match self as u8 / 3 {
            0 => Nation::Romans,
            1 => Nation::Vikings,
            2 => Nation::Japanese,
            _ => Nation::Africans,
        }
    }
}

/// Something that has to become true, always for the human player.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trigger {
    /// A finished building of this kind stands.
    Built(BuildingType),
    Occupied(Place),
    Explored(Place),
    /// He has seen land of this player, or the other way round.
    Contact(u8),
    /// He owns so many nodes.
    Land(u32),
    Stock(Good, u32),
    /// One of his geologists has found this.
    Found(ResourceKind),
    /// Nobody else owns land.
    AllLand,
}

/// Happens once, when everything in `when` has been true; not necessarily at the same time.
#[derive(Clone, Copy, Debug)]
pub struct Event {
    /// The number in the original script; a match remembers events by it.
    pub id: u8,
    /// Waits until this other event has happened.
    pub after: Option<u8>,
    /// Without any it happens at the start.
    pub when: &'static [Trigger],
    /// Number of the text that is shown. In the mission's own file the hint belonging to it is
    /// the next one.
    pub text: Option<u16>,
    /// There is a hint; some are empty.
    pub hint: bool,
    /// Kinds of buildings that can be built from now on.
    pub allows: &'static [BuildingType],
    /// Number of the hint that has asked for this.
    pub task: Option<u16>,
    /// The goal of the mission.
    pub wins: bool,
}

/// These only make the tables shorter.
impl Event {
    const fn new(id: u8, when: &'static [Trigger]) -> Self {
        Self { id, after: None, when, text: None, hint: false, allows: &[], task: None, wins: false }
    }

    const fn after(self, event: u8) -> Self {
        Self { after: Some(event), ..self }
    }

    const fn says(self, text: u16) -> Self {
        Self { text: Some(text), ..self }
    }

    const fn with_hint(self) -> Self {
        Self { hint: true, ..self }
    }

    const fn allows(self, allows: &'static [BuildingType]) -> Self {
        Self { allows, ..self }
    }

    const fn task(self, hint: u16) -> Self {
        Self { task: Some(hint), ..self }
    }

    const fn wins(self) -> Self {
        Self { wins: true, ..self }
    }
}

/// Where a text of the game is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TextFile {
    /// `MISS_001` to `MISS_010`: the diary of a chapter.
    Chapter(u8),
    /// `ONGAME`: what is said during a match.
    Game,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TextId {
    pub file: TextFile,
    /// From 0.
    pub number: u16,
}

impl TextId {
    /// The name of the file without its ending. The editions keep it in different folders.
    pub fn file(self) -> String {
        match self.file {
            TextFile::Chapter(n) => format!("MISS_{n:03}"),
            TextFile::Game => "ONGAME".into(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PageKind {
    /// At the start.
    Briefing,
    Event,
    /// The goal is reached. The match can go on.
    Won,
    /// The human player has nothing left.
    Lost,
}

/// The picture next to a text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Picture {
    /// The Roman soldier of the message windows.
    Soldier,
    /// `GFX/PICS/MISSION/<name>.LBM`
    Continent(&'static str),
}

/// A page of the diary: something has happened in the mission.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Page {
    pub mission: MissionId,
    pub kind: PageKind,
    /// The frame in which it happened.
    pub frame: u32,
    pub text: Option<TextId>,
    /// What to do next. The latest one stands in the diary, see
    /// [`State::mission_task`](crate::State::mission_task).
    pub hint: Option<TextId>,
    pub picture: Picture,
    /// Where it happened, if it has a place.
    pub at: Option<Pt>,
    /// New kinds of buildings.
    pub allows: &'static [BuildingType],
}

/// Something to do, for a window with the goals.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Goal {
    /// The hint that asks for it. Without one the client needs its own words.
    pub text: Option<TextId>,
    /// This wins the mission.
    pub main: bool,
    pub done: bool,
    /// What it takes. Do not show places the player has not seen.
    pub parts: Vec<(Trigger, bool)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Outcome {
    #[default]
    Open,
    Won,
    Lost,
}

/// How far a match has come in its mission.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Progress {
    pub id: MissionId,
    pub outcome: Outcome,
    /// Events that have happened, with their frame.
    pub history: Vec<(u8, u32)>,
    /// For events with several conditions: a bit per condition that was true once.
    met: Vec<(u8, u8)>,
    /// First contact with other players, and where.
    contacts: Vec<(u8, Pt)>,
    /// What geologists have found first, and where.
    found: Vec<(ResourceKind, Pt)>,
}

impl Progress {
    pub fn has_happened(&self, event: u8) -> bool {
        self.history.iter().any(|&(id, _)| id == event)
    }
}

/// Which rules a campaign is played by, the same for all its missions.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Preset {
    /// Like the original.
    Vanilla,
    /// Small faults are gone, and people do what one would expect.
    #[default]
    VanillaPlus,
    /// The same rules as [`Preset::VanillaPlus`]; it differs in what the client shows.
    Recommended,
}

impl Preset {
    pub fn options(self) -> Options {
        // Return to the Roots plays all missions with this option.
        let vanilla = Options { border_must_be_reachable: true, ..Options::default() };
        match self {
            Self::Vanilla => vanilla,
            Self::VanillaPlus | Self::Recommended => Options {
                idle_metalworks: true,
                tool_ordering: true,
                foresters_avoid_farms: true,
                foresters_avoid_harbors: true,
                ..vanilla
            },
        }
    }
}
