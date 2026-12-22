// Copyright (c) 2015 - 2018
//
// Ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
//
// SPDX-License-Identifier: GPL-3.0-or-later AND MIT

//! Towers and castles. A tower with a soldier inside holds the land around it.
//!
//! In this part only towers of the map (and of the start) hold land; they do so
//! from the beginning. Part 2b adds the garrison: a finished tower looks for
//! soldiers in its `turn`, the first one inside calls `take_land`, enemies
//! who conquer it call `World::hand_over_tower`. The places inside are
//! `BuildingData::garrison`.

use super::{Building, Part};
use crate::arena::BuildingId;
use crate::state::World;
use serde::{Deserialize, Serialize};

/// All towers hold the same area.
pub const RADIUS: i32 = 40;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tower {
    /// Somebody was inside, so the land belongs to the owner.
    pub holds_land: bool,
}

pub(super) fn finished(_w: &mut World<'_>, _id: BuildingId) -> Option<u32> {
    None
}

pub(super) fn turn(_w: &mut World<'_>, _id: BuildingId) -> Option<u32> {
    None
}

/// The tower takes the land around it.
pub(crate) fn take_land(w: &mut World<'_>, id: BuildingId) {
    let Some(b) = w.s.buildings.get_mut(id) else { return };
    let (player, at, ground) = (b.player, b.pos, b.data().area_at(b.pos).collect());
    if let Part::Tower(tower) = &mut b.part
        && !std::mem::replace(&mut tower.holds_land, true)
    {
        w.add_tower(player, at, RADIUS, ground);
    }
}

pub(super) fn removed(w: &mut World<'_>, b: &Building, tower: &Tower) {
    if tower.holds_land {
        w.remove_tower(b.pos);
    }
}
