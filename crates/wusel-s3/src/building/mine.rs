// Copyright (c) 2015 - 2018
//
// Ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
//
// SPDX-License-Identifier: GPL-3.0-or-later AND MIT

//! Mines. The work of the miner is in [`crate::movable::crafts`].

use super::{Building, Part};
use crate::agreed::{ENDLESS, SURELY};
use crate::arena::BuildingId;
use crate::data::BuildingData;
use crate::geo::{Pos, rings};
use crate::notify::Notice;
use crate::numbers::Numbers;
use crate::read::Reader;
use crate::state::World;
use serde::{Deserialize, Serialize};

/// The productivity is counted over so many pieces of work.
const COUNTED: usize = super::status::RUNS;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mine {
    /// Pieces of work until the next meal.
    meals: u8,
    /// Whether something was found, the last one first.
    found: Vec<bool>,
}

impl Mine {
    /// The miner brings some food along, usually his favourite one.
    pub(super) fn new(numbers: &Numbers) -> Self {
        Mine { meals: numbers.free_work, found: Vec::new() }
    }

    /// Whether something was found, the last one first.
    pub(super) fn found(&self) -> &[bool] {
        &self.found
    }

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
        // five times as many pieces of work after the favourite food, says the
        // game's manual; in JSettlers the third is worth half of the second
        let values = [w.s.numbers.favourite_food, w.s.numbers.other_food, w.s.numbers.other_food];
        let foods = b.data().mine_work.iter().flat_map(|m| &m.foods).zip(values);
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

/// The gods give the miner food for so many more pieces of work.
pub(crate) fn feed(w: &mut World<'_>, id: BuildingId, work: u32) {
    if let Some(Part::Mine(mine)) = w.s.buildings.get_mut(id).map(|b| &mut b.part) {
        mine.meals = mine.meals.max(work.min(250) as u8);
    }
}

/// Where the miners of a mine at `pos` dig: under it, or around its middle.
pub fn reach(data: &BuildingData, pos: Pos, numbers: &Numbers) -> Vec<Pos> {
    match numbers.mine_radius {
        0 => data.blocked_at(pos).collect(),
        radius => rings(pos, 0, radius).collect(),
    }
}

fn fields(b: &Building, numbers: &Numbers) -> Vec<Pos> {
    reach(b.data(), b.pos, numbers)
}

/// Looks for the resource at any of the places and takes one unit.
pub(crate) fn dig(w: &mut World<'_>, id: BuildingId) -> bool {
    let Some(b) = w.s.buildings.get(id) else { return false };
    let Some((resource, _)) = b.kind.mined() else { return false };
    let fields = fields(b, &w.s.numbers);
    let mines = w.s.options.agreed.mines;
    let has_some = |w: &World<'_>, p: Pos| matches!(w.g.resource(p), (r, 1..) if r == resource);
    let found = if mines == 0 {
        let place = fields.get(w.s.rng.below(fields.len() as u32) as usize).copied();
        place.is_some_and(|p| is_lucky(w, p) && w.g.take_resource(p, resource))
    } else {
        let mut fields = fields;
        if mines & SURELY != 0 {
            fields.retain(|&p| has_some(w, p));
        }
        let place = fields.get(w.s.rng.below(fields.len().max(1) as u32) as usize).copied();
        place.is_some_and(|p| {
            let is_lucky = mines & SURELY != 0 || is_lucky(w, p);
            is_lucky && if mines & ENDLESS != 0 { has_some(w, p) } else { w.g.take_resource(p, resource) }
        })
    };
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

/// The less there is, the harder it is to find, if the numbers say so.
fn is_lucky(w: &mut World<'_>, p: Pos) -> bool {
    let full = w.s.numbers.mine_full;
    full == 0 || w.s.rng.below(full) < w.g.resource(p).1 as u32
}

/// What is left for the mine.
pub fn left(w: Reader<'_>, id: BuildingId) -> u32 {
    let Some(b) = w.s.buildings.get(id) else { return 0 };
    let Some((resource, _)) = b.kind.mined() else { return 0 };
    fields(b, &w.s.numbers).into_iter().map(|p| w.g.resource(p)).filter(|r| r.0 == resource).map(|r| r.1 as u32).sum()
}
