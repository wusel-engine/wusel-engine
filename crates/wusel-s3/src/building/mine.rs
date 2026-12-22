// Copyright (c) 2015 - 2018
//
// Ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
//
// SPDX-License-Identifier: GPL-3.0-or-later AND MIT

//! Mines. The work of the miner is in [`crate::movable::crafts`].

use super::Part;
use crate::arena::BuildingId;
use crate::notify::Notice;
use crate::read::Reader;
use crate::state::World;
use serde::{Deserialize, Serialize};

/// Pieces of work a miner can do after the favourite food, and after any
/// other: five times as many, says the game's manual. (JSettlers: 10, 4, 2.)
const MEALS: [u8; 3] = [10, 2, 2];
/// The productivity is counted over so many pieces of work.
const COUNTED: usize = 12;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mine {
    /// Pieces of work until the next meal.
    meals: u8,
    /// Whether something was found, the last one first.
    found: Vec<bool>,
}

impl Default for Mine {
    fn default() -> Self {
        Mine { meals: MEALS[0], found: Vec::new() }
    }
}

impl Mine {
    /// How often something was found lately, in percent.
    pub fn productivity(&self) -> u32 {
        (self.found.iter().filter(|&&f| f).count() * 100 / COUNTED) as u32
    }
}

/// Whether the miner has eaten enough for one more piece of work.
pub(crate) fn eat(w: &mut World<'_>, id: BuildingId) -> bool {
    let Some(b) = w.s.buildings.get(id) else { return false };
    let Part::Mine(Mine { meals, .. }) = b.part else { return false };
    let mut meals = meals;
    if meals == 0 {
        let foods = b.data().mine_work.iter().flat_map(|m| &m.foods).zip(MEALS);
        for (&food, value) in foods {
            let stack = w.s.buildings.get(id).and_then(|b| {
                let requests = &w.s.economy.requests;
                b.stacks.iter().copied().find(|&k| requests.get(k).is_some_and(|r| r.good == food))
            });
            if stack.is_some_and(|key| w.use_good(key)) {
                meals = value;
                break;
            }
        }
    }
    if let Some(Part::Mine(mine)) = w.s.buildings.get_mut(id).map(|b| &mut b.part) {
        mine.meals = meals.saturating_sub(1);
    }
    meals > 0
}

/// Looks for the resource at any place under the mine and takes one unit.
pub(crate) fn dig(w: &mut World<'_>, id: BuildingId) -> bool {
    let Some(b) = w.s.buildings.get(id) else { return false };
    let Some((resource, _)) = b.kind.mined() else { return false };
    let (blocked, pos) = (&b.data().blocked, b.pos);
    let place = w.s.rng.below(blocked.len() as u32) as usize;
    let found = blocked.get(place).is_some_and(|&o| w.g.take_resource(pos.plus(o), resource));
    // the miner goes on, in case a priest makes new ore, but the player should know
    let is_empty = !found && left(w.read(), id) == 0;
    let Some(b) = w.s.buildings.get_mut(id) else { return found };
    let was_empty = std::mem::replace(&mut b.cannot_work, is_empty);
    if let Part::Mine(mine) = &mut b.part {
        mine.found.insert(0, found);
        mine.found.truncate(COUNTED);
    }
    if is_empty && !was_empty {
        let notice = Notice::NoWork { player: b.player, building: id, at: b.pos };
        w.notify(notice);
    }
    found
}

/// What is left under the mine.
pub fn left(w: Reader<'_>, id: BuildingId) -> u32 {
    let Some(b) = w.s.buildings.get(id) else { return 0 };
    let Some((resource, _)) = b.kind.mined() else { return 0 };
    b.data().blocked_at(b.pos).map(|p| w.g.resource(p)).filter(|r| r.0 == resource).map(|r| r.1 as u32).sum()
}
