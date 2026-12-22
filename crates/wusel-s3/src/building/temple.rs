// Copyright (c) 2015 - 2018
//
// Ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
//
// SPDX-License-Identifier: GPL-3.0-or-later AND MIT

//! Temples: wine and other gifts become mana, and big temples train mages.
//! Stub for part 2b.

use crate::arena::BuildingId;
use crate::state::World;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Temple {}

pub(super) fn finished(_w: &mut World<'_>, _id: BuildingId) -> Option<u32> {
    None
}

/// Uses up one gift and gives the player mana.
pub(super) fn turn(_w: &mut World<'_>, _id: BuildingId) -> Option<u32> {
    None
}
