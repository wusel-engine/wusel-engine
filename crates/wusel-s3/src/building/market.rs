// Copyright (c) 2015 - 2018
//
// Ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
//
// SPDX-License-Identifier: GPL-3.0-or-later AND MIT

//! Market places: donkeys bring goods to other partitions. Stub for part 2c.
//!
//! The stacks of a market place take any good that was ordered, like those of
//! a [`super::stock`]: part 2c gives `World::open_stacks` and the functions
//! called by `economy::goods` for requests with a `stock` number a case for it.

use super::Building;
use crate::arena::BuildingId;
use crate::geo::Pos;
use crate::kinds::Good;
use crate::state::World;
use serde::{Deserialize, Serialize};

/// Places on the way to the destination.
pub const WAYPOINTS: usize = 4;

/// Where goods are sent to, and which.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Trade {
    /// The last one is the destination.
    pub waypoints: [Option<Pos>; WAYPOINTS],
    /// Goods still to be sent.
    pub orders: Vec<(Good, u32)>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Market {
    pub trade: Trade,
}

pub(super) fn finished(_w: &mut World<'_>, _id: BuildingId) -> Option<u32> {
    None
}

pub(super) fn turn(_w: &mut World<'_>, _id: BuildingId) -> Option<u32> {
    None
}

pub(super) fn removed(_w: &mut World<'_>, _b: &Building) {}
