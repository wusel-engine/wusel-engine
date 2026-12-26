// Copyright (c) 2015 - 2018
//
// Ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
//
// SPDX-License-Identifier: GPL-3.0-or-later AND MIT

//! Residences: new carriers come out of the door until the house is full.
//! Every settler has a bed here; without it they sit around homeless.

use super::{Building, Part};
use crate::arena::BuildingId;
use crate::kinds::{BuildingKind, MovableKind};
use crate::state::World;
use serde::{Deserialize, Serialize};

/// Somebody stands at the door.
const RETRY: u32 = 100;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Residence {
    /// Settlers that came out so far.
    pub settlers: u8,
}

/// Settlers that usually live in a residence. A game has its own number:
/// [`crate::numbers::House::residents`].
pub fn room(kind: BuildingKind) -> u8 {
    match kind {
        BuildingKind::SmallResidence => 10,
        BuildingKind::MediumResidence => 30,
        BuildingKind::BigResidence => 100,
        _ => 0,
    }
}

pub(super) fn finished(w: &World<'_>, id: BuildingId) -> Option<u32> {
    w.s.buildings.get(id).map(|b| w.s.numbers.house_of(b.people, b.kind).pause)
}

pub(super) fn turn(w: &mut World<'_>, id: BuildingId) -> Option<u32> {
    let b = w.s.buildings.get(id)?;
    let (door, player) = (b.door(), b.player);
    let (room, pause) = (w.s.residents(player, b.people, b.kind), w.s.numbers.house_of(b.people, b.kind).pause);
    let Part::Residence(residence) = &b.part else { return None };
    if residence.settlers >= room {
        return None;
    }
    if w.g.standing(door) != crate::ground::Standing::Nobody {
        if let Some(there) = w.movable_at(door).map(|m| m.id) {
            w.ask_to_leave(there);
        }
        return Some(RETRY);
    }
    let settler = w.add_movable(MovableKind::Bearer, player, door);
    w.ask_to_leave(settler);
    w.made(settler);
    let Some(Part::Residence(residence)) = w.s.buildings.get_mut(id).map(|b| &mut b.part) else { return None };
    residence.settlers += 1;
    (residence.settlers < room).then_some(pause)
}

pub(super) fn removed(w: &mut World<'_>, b: &Building, residence: &Residence) {
    w.s.players[b.player as usize].beds.remove(residence.settlers as u32);
}
