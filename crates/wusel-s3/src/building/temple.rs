// Copyright (c) 2015 - 2018
//
// Ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
//
// SPDX-License-Identifier: GPL-3.0-or-later AND MIT

//! Temples. In a small one gifts (wine, beer, liquor or mead) become mana;
//! what lies on its stack is what a renderer shows in the bowl at the door.
//! Out of a big one comes a priest now and then.

use super::{Building, Part};
use crate::arena::BuildingId;
use crate::ground::Standing;
use crate::kinds::{BuildingKind, MovableKind};
use crate::notify::Notice;
use crate::state::World;
use serde::{Deserialize, Serialize};

/// Nothing to sacrifice: look again after this time.
const WAIT: u32 = 1500;
const SACRIFICE_TIME: u32 = 30_000;
/// The gods are pleased with a big temple and give so much mana.
const TEMPLE_MANA: u32 = 8;
const FIRST_PRIEST: u32 = 2000;
/// As the manual says; in JSettlers it is twice as long.
const PRIEST_TIME: u32 = 300_000;
const MOST_PRIESTS: u8 = 100;
/// Somebody stands at the door.
const RETRY: u32 = 100;
/// No turn is farther away than this.
const LONGEST: u32 = 30_000;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Temple {
    /// Priests who came out of a big temple so far.
    pub priests: u8,
    /// When the next one comes.
    pub next_priest: u32,
}

impl Temple {
    /// Milliseconds until the next priest comes; `None` if there will be none.
    pub fn time_left(&self, now: u32) -> Option<u32> {
        (self.priests < MOST_PRIESTS).then(|| self.next_priest.saturating_sub(now))
    }
}

pub(super) fn finished(w: &mut World<'_>, id: BuildingId) -> Option<u32> {
    let now = w.s.now;
    let b = w.s.buildings.get_mut(id)?;
    if b.kind != BuildingKind::BigTemple {
        return Some(WAIT);
    }
    if let Part::Temple(t) = &mut b.part {
        t.next_priest = now + FIRST_PRIEST;
    }
    let mana = &mut w.s.players[b.player as usize].mana;
    // nobody gets mana by building one temple out of the ruins of another
    if !mana.temple_lost {
        mana.add(TEMPLE_MANA);
    }
    Some(FIRST_PRIEST)
}

pub(super) fn turn(w: &mut World<'_>, id: BuildingId) -> Option<u32> {
    let b = w.s.buildings.get(id)?;
    if b.kind == BuildingKind::BigTemple {
        return next_priest(w, id);
    }
    let (player, stack) = (b.player, b.requests().next());
    if !stack.is_some_and(|key| w.use_good(key)) {
        return Some(WAIT);
    }
    w.s.players[player as usize].mana.add(1);
    Some(SACRIFICE_TIME)
}

fn next_priest(w: &mut World<'_>, id: BuildingId) -> Option<u32> {
    let now = w.s.now;
    let b = w.s.buildings.get(id)?;
    let Part::Temple(temple) = &b.part else { return None };
    let left = temple.time_left(now)?;
    if left > 0 {
        return Some(left.min(LONGEST));
    }
    let (door, player) = (b.door(), b.player);
    if w.g.standing(door) != Standing::Nobody {
        if let Some(there) = w.movable_at(door).map(|m| m.id) {
            w.ask_to_leave(there);
        }
        return Some(RETRY);
    }
    let priest = w.add_movable(MovableKind::Mage, player, door);
    w.ask_to_leave(priest);
    w.notify(Notice::NewPriest { player, movable: priest, at: door });
    if let Some(Part::Temple(temple)) = w.s.buildings.get_mut(id).map(|b| &mut b.part) {
        temple.priests += 1;
        temple.next_priest = now + PRIEST_TIME;
    }
    Some(LONGEST)
}

pub(super) fn removed(w: &mut World<'_>, b: &Building) {
    if b.kind == BuildingKind::BigTemple && b.is_finished() {
        w.s.players[b.player as usize].mana.temple_lost = true;
    }
}
