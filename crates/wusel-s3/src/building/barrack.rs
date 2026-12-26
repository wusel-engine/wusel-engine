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
//!
//! A player can also have the weapons kept until soldiers are ordered
//! ([`Recruits`]). JSettlers does not have this. All barracks of the player
//! work on the same orders.

use crate::arena::{BuildingId, Key};
use crate::geo::Pos;
use crate::building::{Building, Part};
use crate::kinds::{Arm, Good, MovableKind};
use crate::movable::bearer;
use crate::player::Player;
use crate::state::World;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Barrack {}

fn arm_of(weapon: Good) -> Option<Arm> {
    Some(match weapon {
        Good::Sword => Arm::Swordsman,
        Good::Bow => Arm::Bowman,
        Good::Spear | Good::BattleAxe | Good::Blowgun | Good::BackpackCatapult | Good::MedicBag => Arm::Pikeman,
        _ => return None,
    })
}

fn may_train(player: &Player, arm: Arm) -> bool {
    player.may_have(player.people.soldier(arm, 0))
}

/// Most soldiers of an arm that can be ordered.
pub const MOST_ORDERED: u8 = 99;

/// Who becomes a soldier.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Recruits {
    /// Every weapon gets a soldier. Orders wait until this is off.
    pub automatic: bool,
    /// By [`Arm`]: so many shall still come.
    pub ordered: [u8; 3],
}

impl Default for Recruits {
    fn default() -> Self {
        Recruits { automatic: true, ordered: [0; 3] }
    }
}

/// The player sets how many of an arm shall still come.
pub(crate) fn order(w: &mut World<'_>, player: u8, arm: Arm, count: u8) -> bool {
    if count <= MOST_ORDERED {
        w.s.players[player as usize].recruits.ordered[arm as usize] = count;
        call_missing(w, player);
    }
    count <= MOST_ORDERED
}

pub(crate) fn set_automatic(w: &mut World<'_>, player: u8, on: bool) {
    if std::mem::replace(&mut w.s.players[player as usize].recruits.automatic, on) != on {
        call_missing(w, player);
    }
}

/// Calls carriers for all weapons that shall be taken and have nobody yet. If
/// there are too many now, those who come in vain go back to work.
pub(crate) fn call_missing(w: &mut World<'_>, player: u8) {
    let is_barrack = |b: &&Building| b.player == player && b.is_finished() && matches!(b.part, Part::Barrack(_));
    let barracks: Vec<BuildingId> = w.s.buildings.iter().filter(is_barrack).map(|b| b.id).collect();
    let Recruits { automatic, mut ordered } = w.s.players[player as usize].recruits;
    let may_have = |w: &World<'_>, arm| may_train(&w.s.players[player as usize], arm);
    for id in barracks {
        let Some(b) = w.s.buildings.get(id) else { continue };
        let door = b.door();
        let mut wanted = 0;
        for r in b.requests().filter_map(|k| w.s.economy.requests.get(k)) {
            let Some(arm) = arm_of(r.good).filter(|&arm| may_have(w, arm)) else { continue };
            let weapons = w.stack_size(r.at, r.good);
            let taken = if automatic { weapons } else { weapons.min(ordered[arm as usize]) };
            ordered[arm as usize] = ordered[arm as usize].saturating_sub(taken);
            wanted += taken as usize;
        }
        let comes = |m: &&crate::movable::Movable| bearer::enlists(m) == Some(id);
        let expected = w.s.movables.iter().filter(comes).count() + w.soldiers_called(id, door);
        for _ in expected..wanted {
            w.call_soldier(id, door);
        }
    }
}

/// A weapon was brought: somebody shall take it.
pub(crate) fn weapon_arrived(w: &mut World<'_>, id: BuildingId) {
    let Some(player) = w.s.buildings.get(id).map(|b| b.player) else { return };
    let p = &w.s.players[player as usize];
    // (a carrier would come in vain for a weapon nobody may carry)
    if !p.recruits.automatic || !p.forbidden.people.is_empty() {
        return call_missing(w, player);
    }
    if let Some(door) = w.s.buildings.get(id).filter(|b| b.is_finished()).map(|b| b.door()) {
        w.call_soldier(id, door);
    }
}

/// Takes a weapon from the barrack; returns what kind of soldier it makes.
pub(crate) fn take_weapon(w: &mut World<'_>, id: BuildingId) -> Option<MovableKind> {
    let b = w.s.buildings.get(id)?;
    let (player, people) = (b.player as usize, b.people);
    let p = w.s.players.get(player)?;
    let recruits = &p.recruits;
    let is_wanted = |arm: Arm| (recruits.automatic || recruits.ordered[arm as usize] > 0) && may_train(p, arm);
    let weapon = |w: &World<'_>, key: Key| {
        let r = w.s.economy.requests.get(key)?;
        arm_of(r.good).filter(|&arm| is_wanted(arm) && w.has_good(r.at, r.good))
    };
    let (key, arm) = b.requests().find_map(|k| weapon(w, k).map(|arm| (k, arm)))?;
    if !w.use_good(key) {
        return None;
    }
    let p = w.s.players.get_mut(player)?;
    p.statistics.soldiers += 1;
    if !p.recruits.automatic {
        p.recruits.ordered[arm as usize] -= 1;
    }
    Some(people.soldier(arm, p.mana.level(arm)))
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
