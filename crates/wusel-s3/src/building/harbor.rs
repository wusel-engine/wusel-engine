// Copyright (c) 2015 - 2018
//
// Ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
//
// SPDX-License-Identifier: GPL-3.0-or-later AND MIT

//! Harbours send goods by ship. Without a dock they cannot. What they have in
//! common with market places is in [`super::trade`].

use super::Building;
use super::dock::{self, Dock};
use super::trade::{self, Trade};
use crate::arena::BuildingId;
use crate::state::World;
use serde::{Deserialize, Serialize};

/// Ships load this far from the shore.
pub const LOADING_DISTANCE: i32 = 3;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Harbor {
    pub dock: Option<Dock>,
    pub trade: Trade,
}

pub(super) fn finished(_w: &mut World<'_>, _id: BuildingId) -> Option<u32> {
    Some(trade::PERIOD)
}

pub(super) fn turn(w: &mut World<'_>, id: BuildingId) -> Option<u32> {
    dock::look_after(w, id);
    trade::turn(w, id)
}

pub(super) fn removed(w: &mut World<'_>, b: &Building) {
    trade::removed(w, b);
    dock::removed(w, b);
}
