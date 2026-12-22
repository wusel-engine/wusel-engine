// Copyright (c) 2015 - 2018
//
// Ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
//
// SPDX-License-Identifier: GPL-3.0-or-later AND MIT

//! Harbours and dockyards. Stub for part 2c. Both have a dock in the water:
//! `Ground::set_passage` makes its tiles walkable, and `Goal::Shore` finds a
//! place for it.

use super::Building;
use super::market::Trade;
use crate::arena::BuildingId;
use crate::geo::{Dir, Pos};
use crate::kinds::MovableKind;
use crate::state::World;
use serde::{Deserialize, Serialize};

/// The pier of a harbour or dockyard.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Dock {
    pub at: Pos,
    pub dir: Dir,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Harbor {
    pub dock: Option<Dock>,
    pub trade: Trade,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Dockyard {
    pub dock: Option<Dock>,
    /// The ship that is built.
    pub order: Option<MovableKind>,
}

pub(super) fn finished(_w: &mut World<'_>, _id: BuildingId) -> Option<u32> {
    None
}

pub(super) fn turn(_w: &mut World<'_>, _id: BuildingId) -> Option<u32> {
    None
}

/// Gives the water its tiles back.
pub(super) fn removed(_w: &mut World<'_>, _b: &Building) {}
