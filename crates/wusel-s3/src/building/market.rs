// Copyright (c) 2015 - 2018
//
// Ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
//
// SPDX-License-Identifier: GPL-3.0-or-later AND MIT

//! Market places send goods by donkey. What they have in common with
//! harbours is in [`super::trade`].

use super::Building;
use super::trade::{self, Trade};
use crate::arena::BuildingId;
use crate::state::World;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Market {
    pub trade: Trade,
}

pub(super) fn finished(_w: &mut World<'_>, _id: BuildingId) -> Option<u32> {
    Some(trade::PERIOD)
}

pub(super) fn turn(w: &mut World<'_>, id: BuildingId) -> Option<u32> {
    trade::turn(w, id)
}

pub(super) fn removed(w: &mut World<'_>, b: &Building) {
    trade::removed(w, b);
}
