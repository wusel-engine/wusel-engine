// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! What the outside may want to know: messages, sounds, changes to draw.
//!
//! Notes never influence the game. They are not saved and not part of the hash; whoever
//! shows the game takes them with [`State::take_notes`](crate::State::take_notes).

use crate::arena::ObjId;
use crate::data::{BuildingType, Good, Job};
use crate::geometry::Pt;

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
    /// For the messages of the other parts: expeditions and so on.
    Other(&'static str),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Sound {
    Hammer,
    Shovel,
    /// A figure has something to say (yawns, plays): the animation decides which sound fits.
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
    RoadBuilt { player: u8, at: Pt },
    /// The road could not be built (any more).
    RoadFailed { player: u8, at: Pt },
    Produced { building: ObjId, good: Good },
    Defeated { player: u8 },
    /// The match is decided. A bit per player who won.
    Won { players: u32 },
}
