// Copyright (c) 2015 - 2018
//
// Ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
//
// SPDX-License-Identifier: GPL-3.0-or-later AND MIT

//! Soldiers and specialists: whoever the player sends around.
//!
//! In this part they go where they are sent and stand there. Part 2b puts the
//! fighting of soldiers between the guard for orders and the one for doing
//! nothing, part 2a the work of geologists, pioneers and thieves. A new kind of
//! behaviour gets its own function, chosen in `tree`, and its state goes
//! into [`Unit`].

use super::common::*;
use super::tree::*;
use super::{Job, me, me_mut};
use crate::arena::MovableId;
use crate::geo::Pos;
use crate::kinds::MovableKind;
use crate::state::World;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Unit {
    /// A new order: go there.
    pub order: Option<Pos>,
    /// The order that is carried out.
    pub goes_to: Option<Pos>,
}

fn state<'a>(w: &'a World<'_>, id: MovableId) -> &'a Unit {
    match &me(w, id).job {
        Job::Unit(u) => u,
        _ => unreachable!("only units run this tree"),
    }
}

fn state_mut<'a>(w: &'a mut World<'_>, id: MovableId) -> &'a mut Unit {
    match &mut me_mut(w, id).job {
        Job::Unit(u) => u,
        _ => unreachable!("only units run this tree"),
    }
}

pub(super) fn tree(_kind: MovableKind) -> Node {
    guards(vec![take_order(), carry_out_order(), nothing_to_do()])
}

/// A new order interrupts everything.
fn take_order() -> Guard {
    guard(
        |w, id| state(w, id).order.is_some(),
        act(|w, id| {
            let unit = state_mut(w, id);
            unit.goes_to = unit.order.take();
        }),
    )
}

fn carry_out_order() -> Guard {
    guard(
        |w, id| state(w, id).goes_to.is_some(),
        after(
            |w, id| {
                if let Some(Job::Unit(unit)) = w.s.movables.get_mut(id).map(|m| &mut m.job) {
                    unit.goes_to = None;
                }
            },
            go_to(|w, id| state(w, id).goes_to),
        ),
    )
}

/// Orders a unit to go somewhere.
pub(crate) fn send(w: &mut World<'_>, id: MovableId, to: Pos) {
    if let Some(Job::Unit(unit)) = w.s.movables.get_mut(id).map(|m| &mut m.job) {
        unit.order = Some(to);
    }
}

/// Whether a unit is on the way to where it was sent. False if it is gone.
pub(super) fn has_order(w: &World<'_>, id: MovableId) -> bool {
    match w.s.movables.get(id).map(|m| &m.job) {
        Some(Job::Unit(unit)) => unit.order.is_some() || unit.goes_to.is_some(),
        _ => false,
    }
}

pub(super) fn leave(_w: &mut World<'_>, _id: MovableId) {}

/// Called with every step of somebody who can be attacked, and with
/// `appears` when they come out of nowhere. Part 2b tells the enemies nearby.
pub(super) fn seen(_w: &mut World<'_>, _id: MovableId, _appears: bool) {}
