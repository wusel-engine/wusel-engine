// Copyright (c) 2015 - 2018
//
// Ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
//
// SPDX-License-Identifier: GPL-3.0-or-later AND MIT

//! Barracks: carriers fetch weapons here and become soldiers. Stub for part 2b.
//!
//! The carrier's side is complete: `World::call_soldier` asks the partition
//! for one, who comes to the door and calls `take_weapon`. Part 2b lets the
//! barrack call for one soldier per weapon that arrives.

use super::Building;
use crate::arena::BuildingId;
use crate::geo::Pos;
use crate::kinds::MovableKind;
use crate::state::World;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Barrack {
    /// Where new soldiers go; `None`: in front of the door.
    pub meeting_place: Option<Pos>,
}

pub(super) fn finished(_w: &mut World<'_>, _id: BuildingId) -> Option<u32> {
    None
}

pub(super) fn turn(_w: &mut World<'_>, _id: BuildingId) -> Option<u32> {
    None
}

pub(super) fn removed(_w: &mut World<'_>, _b: &Building) {}

/// Takes a weapon from the barrack; returns what kind of soldier it makes.
pub(crate) fn take_weapon(_w: &mut World<'_>, _id: BuildingId) -> Option<MovableKind> {
    None
}

/// Where the new soldier goes.
pub(crate) fn meeting_place(_w: &World<'_>, _id: BuildingId) -> Option<Pos> {
    None
}

/// The carrier who was called will not come: call another one.
pub(crate) fn recruit_failed(_w: &mut World<'_>, _id: BuildingId) {}
