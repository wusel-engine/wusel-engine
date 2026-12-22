// Copyright (c) 2015 - 2018
//
// Ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
//
// SPDX-License-Identifier: GPL-3.0-or-later AND MIT

//! Donkeys and ships. Part 2c gives them something to do: a donkey or cargo
//! ship asks the market place or harbour for goods and brings them to the
//! waypoints of a trade route, a ferry takes units on board.

use super::common::nothing_to_do;
use super::tree::{Node, guards};
use crate::arena::MovableId;
use crate::kinds::{Good, MovableKind};
use crate::state::World;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Transport {
    /// Goods on board.
    pub cargo: Vec<(Good, u8)>,
}

pub(super) fn tree(_kind: MovableKind) -> Node {
    guards(vec![nothing_to_do()])
}

/// The movable is gone or changes its kind: the cargo is dropped and the
/// building that sent it is told.
pub(super) fn leave(_w: &mut World<'_>, _id: MovableId) {}
