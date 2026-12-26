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
use crate::numbers::Numbers;
use crate::state::World;
use serde::{Deserialize, Serialize};

/// Nothing to sacrifice: look again after this time.
const WAIT: u32 = 1500;
const FIRST_PRIEST: u32 = 2000;
/// Somebody stands at the door.
const RETRY: u32 = 100;
/// No turn is farther away than this.
const LONGEST: u32 = 30_000;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Temple {
    /// Priests who came out of a big temple so far.
    pub priests: u8,
    /// When the next one comes. A small temple goes on at this time after an
    /// offering that takes very long.
    pub next_priest: u32,
}

impl Temple {
    /// Milliseconds until the next priest comes; `None` if there will be none.
    pub fn time_left(&self, now: u32, numbers: &Numbers) -> Option<u32> {
        (self.priests < numbers.priests).then(|| self.next_priest.saturating_sub(now))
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
    // the gods are pleased with a big temple, but nobody gets mana by building one
    // out of the ruins of another
    let mana = &mut w.s.players[b.player as usize].mana;
    if !mana.temple_lost {
        mana.add(w.s.numbers.temple_mana);
    }
    Some(FIRST_PRIEST)
}

pub(super) fn turn(w: &mut World<'_>, id: BuildingId) -> Option<u32> {
    let b = w.s.buildings.get(id)?;
    if b.kind == BuildingKind::BigTemple {
        return next_priest(w, id);
    }
    let (player, people, stack) = (b.player, b.people, b.requests().next());
    if let Part::Temple(temple) = &b.part
        && temple.next_priest > w.s.now
    {
        return Some((temple.next_priest - w.s.now).min(LONGEST));
    }
    if !stack.is_some_and(|key| w.use_good(key)) {
        return Some(WAIT);
    }
    w.s.players[player as usize].mana.add(w.s.numbers.offering_mana(people));
    let time = w.s.numbers.house(BuildingKind::Temple).time;
    if time > LONGEST
        && let Some(Part::Temple(temple)) = w.s.buildings.get_mut(id).map(|b| &mut b.part)
    {
        temple.next_priest = w.s.now + time;
    }
    Some(time.min(LONGEST))
}

fn next_priest(w: &mut World<'_>, id: BuildingId) -> Option<u32> {
    let now = w.s.now;
    let b = w.s.buildings.get(id)?;
    let Part::Temple(temple) = &b.part else { return None };
    let left = temple.time_left(now, &w.s.numbers)?;
    if left > 0 {
        return Some(left.min(LONGEST));
    }
    let (door, player) = (b.door(), b.player);
    if !w.s.players[usize::from(player)].may_have(MovableKind::Mage) {
        return Some(LONGEST);
    }
    if w.g.standing(door) != Standing::Nobody {
        if let Some(there) = w.movable_at(door).map(|m| m.id) {
            w.ask_to_leave(there);
        }
        return Some(RETRY);
    }
    let priest = w.add_movable(MovableKind::Mage, player, door);
    w.ask_to_leave(priest);
    w.made(priest);
    w.notify(Notice::NewPriest { player, movable: priest, at: door });
    let pause = w.s.numbers.house(BuildingKind::BigTemple).pause;
    if let Some(Part::Temple(temple)) = w.s.buildings.get_mut(id).map(|b| &mut b.part) {
        temple.priests += 1;
        temple.next_priest = now + pause;
    }
    Some(pause.min(LONGEST))
}

pub(super) fn removed(w: &mut World<'_>, b: &Building) {
    if b.kind == BuildingKind::BigTemple && b.is_finished() {
        w.s.players[b.player as usize].mana.temple_lost = true;
    }
}
