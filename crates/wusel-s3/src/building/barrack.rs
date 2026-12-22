// Copyright (c) 2015 - 2018
//
// Ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
//
// SPDX-License-Identifier: GPL-3.0-or-later AND MIT

//! Barracks: carriers fetch weapons here and become soldiers.
//!
//! For every weapon that arrives the barrack asks the partition for one
//! carrier (`World::call_soldier`), who comes to the door and calls
//! `take_weapon`. How good the new soldier is depends on what the priests
//! have reached ([`crate::magic::Mana`]).

use crate::arena::{BuildingId, Key};
use crate::geo::Pos;
use crate::kinds::{Arm, Good, MovableKind};
use crate::state::World;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Barrack {}

fn arm_of(weapon: Good) -> Option<Arm> {
    Some(match weapon {
        Good::Sword => Arm::Swordsman,
        Good::Bow => Arm::Bowman,
        Good::Spear => Arm::Pikeman,
        _ => return None,
    })
}

/// A weapon was brought: somebody shall take it.
pub(crate) fn weapon_arrived(w: &mut World<'_>, id: BuildingId) {
    if let Some(door) = w.s.buildings.get(id).filter(|b| b.is_finished()).map(|b| b.door()) {
        w.call_soldier(id, door);
    }
}

/// Takes a weapon from the barrack; returns what kind of soldier it makes.
pub(crate) fn take_weapon(w: &mut World<'_>, id: BuildingId) -> Option<MovableKind> {
    let b = w.s.buildings.get(id)?;
    let player = b.player as usize;
    let weapon = |w: &World<'_>, key: Key| {
        let r = w.s.economy.requests.get(key)?;
        arm_of(r.good).filter(|_| w.has_good(r.at, r.good))
    };
    let (key, arm) = b.requests().find_map(|k| weapon(w, k).map(|arm| (k, arm)))?;
    if !w.use_good(key) {
        return None;
    }
    let p = w.s.players.get_mut(player)?;
    p.statistics.soldiers += 1;
    Some(MovableKind::soldier(arm, p.mana.level(arm)))
}

/// Where the new soldier goes: the middle of the barrack's work area, which
/// the player can move.
pub(crate) fn meeting_place(w: &World<'_>, id: BuildingId) -> Option<Pos> {
    w.s.buildings.get(id).map(|b| b.work_center)
}

/// The carrier who was called will not come: call another one.
pub(crate) fn recruit_failed(w: &mut World<'_>, id: BuildingId) {
    let is_there = |k: Key| w.s.economy.requests.get(k).is_some_and(|r| w.has_good(r.at, r.good));
    if w.s.buildings.get(id).is_some_and(|b| b.requests().any(is_there)) {
        weapon_arrived(w, id);
    }
}
