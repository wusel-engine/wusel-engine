// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! What the outside may want to know: messages, sounds, changes to draw.
//!
//! Notes never influence the game. They are not saved and not part of the hash; whoever
//! shows the game takes them with [`State::take_notes`](crate::State::take_notes).
//!
//! A computer player reacts to notes as well. What Return to the Roots tells its own:
//!
//! | There | Here |
//! |---|---|
//! | building constructed, destroyed | [`Note::BuildingFinished`], [`Note::BuildingDestroyed`] |
//! | captured, conquered | [`Message::Occupied`] (new), [`Message::Captured`] (from somebody else) |
//! | lost | [`Message::Lost`]; headquarters and harbours: [`Message::Destroyed`] |
//! | lost land | [`Message::LostLand`] |
//! | border changed | [`Note::BorderChanged`]; there it is never sent |
//! | no more resources | [`Message::Exhausted`], [`Note::NothingToDo`] |
//! | resource found | [`Message::Found`] |
//! | tree chopped | [`Note::TreeFelled`]; there it is never sent |
//! | road constructed, failed | [`Note::RoadBuilt`], [`Note::RoadFailed`] |
//! | ship constructed | [`Note::ShipBuilt`] |
//! | expedition waiting, colony founded | [`Note::ExpeditionWaits`], [`Note::ColonyFounded`] |

use crate::Players;
use crate::arena::ObjId;
use crate::buildings::warehouse::Item;
use crate::data::{BuildingType, Good, Job};
use crate::geometry::{Dir, Pt};
use crate::ground::ResourceKind;

/// News for one player.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Message {
    /// A building of another player took land away.
    LostLand,
    BuildingFinished(BuildingType),
    /// No more ore, fish, stones or water around a building.
    Exhausted(BuildingType),
    /// Boards or stones run out and there is no woodcutter or sawmill.
    EmergencyStarted,
    EmergencyOver,
    /// The road has become busy enough for a donkey.
    DonkeyRoad,
    Pact { with: u8, kind: crate::pacts::PactKind, made: bool },
    PactOffered { by: u8, kind: crate::pacts::PactKind, id: u32, frames: Option<u32> },
    PactCancelRequest { by: u8, kind: crate::pacts::PactKind },
    LocationFromAlly { by: u8 },
    /// The first soldier has moved into a new military building.
    Occupied(BuildingType),
    /// Attackers have reached the flag of a building.
    UnderAttack(BuildingType),
    /// Taken from somebody else, and by somebody else.
    Captured(BuildingType),
    Lost(BuildingType),
    /// Headquarters and harbours cannot be captured.
    Destroyed(BuildingType),
    CatapultFires,
    /// A new ship swims.
    ShipReady { ship: ObjId },
    /// Everything is aboard: the ship waits for orders.
    ExpeditionReady { ship: ObjId },
    ExpeditionArrived { ship: ObjId },
    /// A ship has seen land of an enemy.
    EnemyLand,
    /// A caravan has arrived with goods or people of an ally.
    Caravan { from: u8, item: Item, count: u32 },
    /// The metalworks has made all tools that were ordered.
    ToolsFinished,
    TowerOccupied,
    /// A geologist found something for the first time.
    Found(ResourceKind),
    /// For the messages of the other parts: expeditions and so on.
    Other(&'static str),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Sound {
    Hammer,
    Shovel,
    /// Somebody begins to work. Which sounds fit, and when, depends on the pictures: see
    /// [`State::figure_look`](crate::State::figure_look) and
    /// [`State::building_look`](crate::State::building_look) for how far he is.
    Work(Job),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Note {
    Message { player: u8, message: Message, at: Option<Pt> },
    Sound { at: Pt, sound: Sound },
    /// The owner of these nodes changed.
    LandChanged { nodes: Vec<Pt> },
    /// Something was put up, finished or torn down on the node.
    NodeChanged { at: Pt },
    FlagChanged { at: Pt },
    /// It begins at the flag `at` and leaves it to `dir`.
    RoadBuilt { player: u8, at: Pt, dir: Dir },
    /// The road could not be built (any more). No `dir`: the order had no route.
    RoadFailed { player: u8, at: Pt, dir: Option<Dir> },
    /// Any building; for warehouses there is a message too.
    BuildingFinished { player: u8, at: Pt, building: BuildingType },
    /// A building or site is gone, whoever did it. Its roads are gone already.
    BuildingDestroyed { player: u8, at: Pt, building: BuildingType },
    /// An enemy is nearer to a military building than before, or farther away. See
    /// [`Military::border`](crate::buildings::military::Military::border).
    BorderChanged { player: u8, building: ObjId },
    /// A worker has put something down at his flag.
    Produced { player: u8, building: ObjId, good: Good },
    /// A woodcutter begins to fell the tree. The player is his.
    TreeFelled { player: u8, at: Pt },
    /// A woodcutter or hunter found nothing to do. He goes on looking.
    NothingToDo { player: u8, at: Pt, building: ObjId },
    /// The ship of an expedition has nothing to do until its player says something.
    ExpeditionWaits { player: u8, ship: ObjId },
    /// An expedition has gone ashore and begins to build a harbour.
    ColonyFounded { player: u8, at: Pt },
    ShipBuilt { player: u8, ship: ObjId },
    Defeated { player: u8 },
    /// The match is decided. A bit per player who won.
    Won { players: Players },
    /// Something has happened in a mission of a campaign: a text to show.
    Mission(crate::campaign::Page),
    /// Somebody is about to build here.
    SitePlaced { player: u8, at: Pt, building: BuildingType },
    /// An attacker has gone into a headquarters or a harbour of `player`, which nobody can take:
    /// it is destroyed next.
    CastleFalls { player: u8, by: u8, at: Pt },
    /// Helpers have become soldiers in the storehouse at this place.
    Recruited { player: u8, at: Pt, count: u32 },
    /// `by`: whose soldier has won the fight; nobody's: a stone hit him.
    SoldierDied { player: u8, by: Option<u8>, rank: usize, at: Pt },
}

impl Note {
    /// Whom it concerns. Nobody in particular: changes on the map, sounds, the end.
    pub fn player(&self) -> Option<u8> {
        match *self {
            Self::Message { player, .. }
            | Self::RoadBuilt { player, .. }
            | Self::RoadFailed { player, .. }
            | Self::BuildingFinished { player, .. }
            | Self::BuildingDestroyed { player, .. }
            | Self::BorderChanged { player, .. }
            | Self::Produced { player, .. }
            | Self::TreeFelled { player, .. }
            | Self::NothingToDo { player, .. }
            | Self::ExpeditionWaits { player, .. }
            | Self::ColonyFounded { player, .. }
            | Self::ShipBuilt { player, .. }
            | Self::SitePlaced { player, .. }
            | Self::CastleFalls { player, .. }
            | Self::Recruited { player, .. }
            | Self::SoldierDied { player, .. }
            | Self::Defeated { player } => Some(player),
            Self::Sound { .. }
            | Self::LandChanged { .. }
            | Self::NodeChanged { .. }
            | Self::FlagChanged { .. }
            | Self::Won { .. }
            | Self::Mission(_) => None,
        }
    }
}
