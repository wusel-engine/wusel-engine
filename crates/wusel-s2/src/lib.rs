// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! The rules of The Settlers II as a deterministic simulation: the whole match is one
//! [`State`], changed only by [`State::step`] (one game frame) and [`State::command`] (an
//! order of a player). There is no drawing, sound or network here; what they need is kept in
//! the state or handed out as [`notes`].
//!
//! ```no_run
//! use wusel_s2::commands::Command;
//! use wusel_s2::data::{BuildingType, Nation};
//! use wusel_s2::geometry::Pt;
//! use wusel_s2::settings::{PlayerSetup, Settings};
//! use wusel_s2::State;
//!
//! # fn main() -> Result<(), Box<dyn std::error::Error>> {
//! let map = wusel_formats_s2::Map::open(std::path::Path::new("DATA/MAPS/MISS200.WLD"))?;
//! let mut game = State::from_map(&map, &[PlayerSetup::human(Nation::Romans)], Settings::default())?;
//! let _ = game.command(0, &Command::Build { building: BuildingType::Woodcutter, at: Pt::new(20, 31) });
//! for _ in 0..1000 {
//!     game.step();
//! }
//! let saved = game.save()?;
//! assert_eq!(State::load(&saved)?.hash(), game.hash());
//! # Ok(())
//! # }
//! ```
//!
//! # Where things are
//!
//! | Here | In Return to the Roots |
//! |---|---|
//! | [`data`] | `gameTypes/`, `gameData/` |
//! | [`settings`] | `GlobalGameSettings`, `addons/` |
//! | [`event`], [`arena`], [`rng`] | `EventManager`, `GameObject`, `random/` |
//! | [`ground`], [`world`], [`seas`], [`geometry`] | `World`, `GameWorldBase`, `MapGeometry` |
//! | [`bq`], [`territory`], [`visibility`] | `BQCalculator`, `TerritoryRegion`, `GameWorld` |
//! | [`path`] | `pathfinding/` |
//! | [`construct`], [`commands`] | `GameWorld::BuildRoad` …, `GameCommands` |
//! | [`object`], [`nature`], [`animals`], [`pile`] | `noBase`, the other `nodeObjs/` |
//! | [`flags`], [`roads`], [`wares`] | `noFlag`, `RoadSegment`, `Ware` |
//! | [`player`], [`economy`], [`pacts`], [`statistics`] | `GamePlayer` |
//! | [`walking`], [`figures`] | `figures/` |
//! | [`figures::soldier`], [`figures::attacker`], [`figures::defender`] | `nofActiveSoldier`, `nofPassiveSoldier`, `nofAttacker`, `nofDefender`, `nofAggressiveDefender` |
//! | [`fights`], [`catapults`] | `noFighting`; `nofCatapultMan`, `CatapultStone` |
//! | [`buildings`] | `buildings/` |
//! | [`buildings::military`], [`buildings::siege`] | `nobMilitary`; `nobBaseMilitary`, `GameWorld::Attack` |
//! | [`ships::sea_attack`], [`figures::sea_attacker`] | `GameWorld::AttackViaSea`; what `nofAttacker` does for it |
//! | [`ships`], [`buildings::harbor`] | `noShip`, `nobHarborBuilding`, the ships of `GamePlayer` |
//! | [`trade`] | `nofTradeLeader`, `nofTradeDonkey`, `TradeRoute` |
//! | [`queries`] | `AIInterface`, and what `AIConstruction` and `AIPlayerJH` look up themselves |
//! | [`appearance`] | what the `Draw` functions find out about people and buildings |
//! | [`loader`] | `MapLoader`, `GameLoader` |
//! | [`campaign`] | `data/RTTR/campaigns/`, `lua/` |
//! | [`numbers`] | not there: the costs, times and so on that players can change |
//!
//! Objects refer to each other by [`ObjId`]. What an object does is a set of functions of
//! [`State`], because nearly everything touches something else. An object's events come to
//! `State::handle_event`; at its end `State::destroy` tells everybody who has to know.
//!
//! # Differences
//!
//! To the original game, taken over from Return to the Roots:
//!
//! | What | Here |
//! |---|---|
//! | Decorations that block their node | no castle next to them; the original let one be built |
//! | Water with reefs | cannot be walked on; the original also keeps flags and buildings from its shore |
//! | All tools at priority zero | the metalworks makes a random tool, as in the original; the option `idle_metalworks` makes it rest |
//!
//! To Return to the Roots:
//!
//! | What | Here |
//! |---|---|
//! | Map scripts (Lua) and their restricted areas | not there; the missions of the campaigns are written in Rust ([`campaign`]), other callers can set [`Player::forbidden`](player::Player::forbidden) |
//! | The Babylonians | not there, the original has four nations |
//! | The economy mode ([`contest`]) without gold on the map (option) | does not draw gold and coins |
//! | The economy mode after its end | the whole map stays visible |
//! | Options that only show something (hit points, military aid, building radius) | not there, they are the client's business |
//! | A road back to its own start, or across itself | refused; there it is built and breaks |
//! | Length of waterways | checked with the command too, not only in the window |
//! | A new building | is on the map before the land is given out, not after it |
//! | A warehouse burns down with soldiers in reserve | the highest rank gets out too |
//! | A carrier who finds no ware at the flag any more | walks back to the middle of his road |
//! | A helper at the door of a warehouse that burns down, who finds another one | is taken off the player's stock; there it counts one too many from then on |
//! | A new flag in a donkey road | is large at once (looks only) |
//! | A geologist who cannot get to the place he has reserved | gives it back; there nobody can use the node for the rest of the match |
//! | Animal, tree or field of somebody whose house is torn down | free for others in every case |
//! | People behind somebody who stands on the road and then loses his way | go on when he leaves; there they stand until something else happens on that node |
//! | An attacker who waits and cannot get to the flag when it is his turn | is not asked a second time; there the search for the next one can go on for ever |
//! | A helper face to face with his enemy where they cannot fight | goes home; there it is not expected to happen |
//! | Promotion of a soldier with armour after a fight (option) | counted with his new rank; there the numbers of soldiers with armour go wrong |
//! | Fixed number of defenders (option) | the rules leave the setting as it is; there it is only missing in the window |
//! | Pulling down exhausted buildings (option) | a rule for all players; there each client orders it for its own |
//! | Unknown terrain numbers in a map | become land nobody can use; there the map does not load |
//! | Maps with an odd height | do not load |
//! | The way of a ship between two points | always the same; there it can change from call to call, or is the stored one between two harbour places |
//! | Traders at the door of a warehouse that burns down | become ordinary people of their player again and are counted, their goods are lost |
//! | Somebody waiting in a harbour who joins an expedition or exploration | is counted once in the shown stock |
//! | Light and shadow of the land | left to the renderer |
//! | Random numbers | the same generator, but other parts of the program do not use it |
//!
//! In the campaigns, to the original. Its scripts were read as data; what the program does with
//! them was not looked at, so some lines are open questions:
//!
//! | What | Here |
//! |---|---|
//! | A condition that is true before its event waits for it (iron found before the hint asks for it) | counts; not known for the original |
//! | Which player may build what | one list for everybody, and a discovery opens a building for everybody: the scripts name no player |
//! | Treaties of computer players with the human player | kept in [`Seat::friends`](campaign::Seat::friends) without effect; what they mean is not known |
//! | The last numbers of the events (perhaps sounds) and of the places (0 or 1) | not used |
//! | Editions that differ (chapters 1 and 9) | all are played like the latest one |
//! | Houses that stand at the start | have a road to the headquarters, so that people move in |
//! | Continents of the Mission CD: players, goods, treaties | as in Return to the Roots, the game has no scripts for them |
//! | The preset Vanilla | with [`border_must_be_reachable`](settings::Options::border_must_be_reachable), as in all missions of Return to the Roots |
//!
//! In the campaigns, to Return to the Roots, always because the game's own scripts say so:
//!
//! | What | Here |
//! |---|---|
//! | Headquarters in chapters 1, 4, 6, 7 and 9 | where the script has them, not the map; the map of chapter 7 has none for the third player |
//! | Chapter 1 | barracks stay allowed; the geologists are there from the start; a finished barracks is enough; coins and a farm are noticed whenever they come |
//! | Chapters 2, 7 and 10 | houses of the computer players stand from the start; there they are ordered to build them |
//! | Chapter 3 | two animals are other ones or elsewhere |
//! | Chapter 5 | the second player has no wood, the third one no boats |
//! | Chapter 6 | the computer players are no allies |
//! | Chapters 8 and 9 | the computer players may build harbours and shipyards |
//! | First contact | also when land grows to a place that was seen before |
//! | A continent is won | as soon as nobody else owns land, not at the next point of the statistics |

pub mod animals;
pub mod appearance;
pub mod arena;
pub mod bq;
pub mod buildings;
pub mod campaign;
pub mod catapults;
mod check;
pub mod commands;
pub mod construct;
pub mod contest;
pub mod data;
pub mod economy;
pub mod event;
pub mod fights;
pub mod first;
pub mod first_charts;
pub mod first_land;
pub mod figures;
pub mod flags;
pub mod geometry;
pub mod gift;
pub mod ground;
pub mod guests;
pub mod loader;
pub mod nature;
pub mod notes;
pub mod numbers;
pub mod object;
pub mod opening;
pub mod pace;
pub mod pacts;
pub mod path;
pub mod pile;
pub mod player;
pub mod queries;
pub mod rng;
pub mod roads;
pub mod sandbox;
pub mod save_layout;
pub mod scripted;
pub mod seas;
pub mod settings;
pub mod ships;
pub mod statistics;
pub mod table;
#[cfg(test)]
mod tests;
pub mod territory;
pub mod trade;
pub mod visibility;
pub mod walking;
pub mod wares;
pub mod world;

use crate::arena::Arena;
pub use crate::arena::ObjId;
use crate::event::{Event, Events};
use crate::geometry::Pt;
use crate::notes::Note;
use crate::numbers::Numbers;
use crate::object::Kind;
use crate::path::Finder;
use crate::player::Player;
use crate::rng::Rng;
use crate::settings::Settings;
use crate::statistics::STATISTICS_INTERVAL;
use crate::world::World;
use serde::{Deserialize, Serialize};
use thiserror::Error;
pub use wusel_players::Players;

/// A whole match.
#[derive(Clone, Serialize, Deserialize)]
pub struct State {
    pub settings: Settings,
    pub events: Events,
    pub(crate) objects: Arena,
    pub rng: Rng,
    pub world: World,
    pub players: Vec<Player>,
    /// Sites of harbours that were founded by an expedition; they hold land already.
    pub(crate) harbor_sites_from_sea: Vec<ObjId>,
    /// The objective is reached.
    pub decided: bool,
    /// Who has reached it.
    pub winners: Players,
    /// Only in a campaign.
    pub mission: Option<campaign::Progress>,
    /// Only with [`Objective::Economy`](settings::Objective::Economy).
    pub contest: Option<contest::Contest>,
    /// Costs, times, health …: the usual ones with the changes of this match.
    pub(crate) numbers: Numbers,
    /// Those of players who run their towns like in the first game.
    pub(crate) first_numbers: Numbers,
    /// What a script shows somebody for a while.
    pub(crate) lookouts: Vec<scripted::Lookout>,
    /// A script says who wins and loses, not the rules.
    pub(crate) script_decides: bool,
    #[serde(skip)]
    pub(crate) parts: scripted::Parts,
    #[serde(skip)]
    pub(crate) notes: Vec<Note>,
    #[serde(skip)]
    pub(crate) finder: Finder,
}

#[derive(Debug, Error)]
pub enum SaveError {
    #[error("the saved game is damaged")]
    Damaged,
    #[error("the saved game cannot be read: {0}")]
    Format(String),
}

/// Bytes of the checksum at the end of a saved game.
const CHECKSUM: usize = 8;

impl State {
    /// One game frame.
    pub fn step(&mut self) {
        let in_the_game = |s: &Self| s.players.iter().filter(|p| !p.defeated).count();
        let before = in_the_game(self);
        self.events.begin_frame();
        while let Some(event) = self.events.next() {
            self.handle_event(event);
        }
        while let Some(id) = self.events.kill.pop_front() {
            self.destroy(id);
        }
        for player in 0..self.players.len() as u8 {
            if self.player(player).is_used() && !self.is_guest(player) {
                self.test_emergency(player);
                self.test_pacts(player);
            }
        }
        self.first_step();
        if self.events.now().is_multiple_of(STATISTICS_INTERVAL) {
            self.statistics_step();
        }
        if in_the_game(self) < before {
            self.check_objective();
        }
        self.mission_step();
        self.contest_step();
        self.lookouts_step();
    }

    /// Everything there is, in no useful order; what stands where is in [`State::world`].
    pub fn objects(&self) -> impl Iterator<Item = (ObjId, &object::Object)> {
        self.objects.iter()
    }

    /// Costs, times, health …: all numbers this match is played with. See also
    /// [`State::book`].
    pub fn numbers(&self) -> &Numbers {
        &self.numbers
    }

    /// The numbers of players who run their towns like in the first game.
    pub fn first_numbers(&self) -> &Numbers {
        &self.first_numbers
    }

    /// The current game frame.
    pub fn now(&self) -> u32 {
        self.events.now()
    }

    fn handle_event(&mut self, event: Event) {
        let Event { obj, id, .. } = event;
        let Some(object) = self.obj(obj) else {
            debug_assert!(false, "an event for {obj:?}, which is gone");
            return;
        };
        match object.kind {
            Kind::Tree(_) => self.tree_event(obj, id),
            Kind::Field(_) => self.field_event(obj),
            Kind::Fading(_) | Kind::Sign(..) => self.fading_event(obj),
            Kind::Skeleton(_) => self.skeleton_event(obj),
            Kind::Fire(_) => self.fire_event(obj),
            Kind::Pile(_) => self.pile_event(obj),
            Kind::Animal(_) => self.animal_event(obj, id),
            Kind::Figure(_) => self.figure_event(obj, id),
            Kind::Ship(_) => self.ship_event(obj, id),
            Kind::Building(_) => self.building_event(obj, id),
            Kind::BurnedWarehouse(_) => self.burned_warehouse_event(obj),
            Kind::Fight(_) => self.fight_event(obj),
            Kind::Stone(_) => self.stone_event(obj),
            Kind::Granite(_)
            | Kind::Decoration(_)
            | Kind::ShipSite(_)
            | Kind::Extension(_)
            | Kind::Flag(_)
            | Kind::Site(_)
            | Kind::Road(_)
            | Kind::Ware(_) => {}
        }
    }

    /// Ends an object: whoever deals with it is told, then it is gone. Nothing happens when
    /// it is gone already.
    pub(crate) fn destroy(&mut self, id: ObjId) {
        let Some(object) = self.obj(id) else { return };
        match object.kind {
            Kind::Flag(_) => self.end_flag(id),
            Kind::Site(_) => self.end_site(id),
            Kind::Building(_) => self.end_building(id),
            Kind::Road(_) => self.end_road(id),
            Kind::Figure(_) => self.end_figure(id),
            Kind::Ship(_) => self.end_ship(id),
            Kind::Pile(_) => self.end_pile(id),
            Kind::BurnedWarehouse(_) | Kind::Ware(_) | Kind::Fight(_) | Kind::Stone(_) => {}
            Kind::Animal(_) => {
                let timer = self.walk_mut(id).timer.take();
                self.events.remove(&mut { timer });
            }
            Kind::Tree(_)
            | Kind::Granite(_)
            | Kind::Field(_)
            | Kind::Decoration(_)
            | Kind::Fading(_)
            | Kind::Sign(..)
            | Kind::Skeleton(_)
            | Kind::Fire(_)
            | Kind::ShipSite(_)
            | Kind::Extension(_) => self.end_nature(id),
        }
        self.objects.remove(id);
    }

    /// Destroys what stands on a node, if anything.
    pub(crate) fn destroy_at(&mut self, p: Pt) {
        if let Some(id) = self.object_at(p) {
            self.world.set_object(p, None);
            self.destroy(id);
        }
    }

    /// News since the last call.
    pub fn take_notes(&mut self) -> Vec<Note> {
        std::mem::take(&mut self.notes)
    }

    pub fn save(&self) -> Result<Vec<u8>, SaveError> {
        let mut data = save_layout::SAVE_FORMAT.to_le_bytes().to_vec();
        bincode::serialize_into(&mut data, self).map_err(|e| SaveError::Format(e.to_string()))?;
        data.extend(Hasher::of(&data).to_le_bytes());
        Ok(data)
    }

    /// Reads what [`State::save`] wrote. The checksum finds damage, so that a match with
    /// impossible contents does not start and fail later on. Those of older versions are
    /// converted ([`save_layout`]).
    pub fn load(data: &[u8]) -> Result<Self, SaveError> {
        let (data, checksum) = data.split_last_chunk::<CHECKSUM>().ok_or(SaveError::Damaged)?;
        if Hasher::of(data).to_le_bytes() != *checksum {
            return Err(SaveError::Damaged);
        }
        let (format, body) = data.split_first_chunk::<4>().ok_or(SaveError::Damaged)?;
        let (mut state, from) = save_layout::HISTORY.read::<Self>(body, u32::from_le_bytes(*format)).map_err(SaveError::Format)?;
        state.take_pace();
        if let Some(from) = from {
            save_layout::upgrade(&mut state, from.format);
        }
        Ok(state)
    }

    /// The numbers follow the pace that the match's options name.
    pub(crate) fn take_pace(&mut self) {
        let (pace, first) = (self.settings.options.pace, self.settings.options.first_pace);
        for numbers in [&mut self.numbers, &mut self.first_numbers] {
            *numbers = std::mem::take(numbers).at_pace(pace, first);
        }
    }

    /// A number that is the same on all machines as long as the match is.
    pub fn hash(&self) -> u64 {
        let mut hasher = Hasher::new();
        // Writing into the hasher cannot fail.
        let _ = bincode::serialize_into(&mut hasher, self);
        hasher.0
    }
}

/// FNV-1a over 8 bytes at a time where possible.
struct Hasher(u64);

impl Hasher {
    fn new() -> Self {
        Self(0xcbf2_9ce4_8422_2325)
    }

    fn of(data: &[u8]) -> u64 {
        let mut hasher = Self::new();
        let _ = std::io::Write::write_all(&mut hasher, data);
        hasher.0
    }
}

impl std::io::Write for Hasher {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        for chunk in bytes.chunks(8) {
            let mut word = [0; 8];
            word[..chunk.len()].copy_from_slice(chunk);
            self.0 = (self.0 ^ u64::from_le_bytes(word)).wrapping_mul(0x0000_0100_0000_01b3);
            self.0 ^= self.0 >> 29;
        }
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}
