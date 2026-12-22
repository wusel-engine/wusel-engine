// Copyright (c) 2015 - 2018
//
// Ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
//
// SPDX-License-Identifier: GPL-3.0-or-later AND MIT

//! Donkeys and ships. What they have in common is here: their memory and
//! ships that go where the player sends them. [`super::cargo`] is about
//! donkeys and trade ships, [`super::ferry`] about ferries.

use super::common::*;
use super::tree::*;
use super::{Job, Movable, cargo, ferry, me, me_mut, units};
use crate::arena::MovableId;
use crate::geo::Pos;
use crate::kinds::{Good, MovableKind};
use crate::state::World;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Transport {
    /// Goods on board, stack by stack.
    pub cargo: Vec<(Good, u8)>,
    /// Units on board of a ferry.
    pub passengers: Vec<MovableId>,
    /// Units that were told to come on board and are still on the way.
    pub expects: Vec<MovableId>,
    /// A journey for a market place or harbour.
    pub trip: Option<cargo::Trip>,
    /// A new order: go there.
    pub order: Option<Pos>,
    /// The order that is carried out.
    pub goes_to: Option<Pos>,
    /// Where a ship goes after that.
    pub waypoints: [Option<Pos>; units::WAYPOINTS],
    /// Enemies stopped the donkey: it drops everything.
    pub(super) robbed: bool,
}

impl Movable {
    /// Goods and passengers of a donkey or ship.
    pub fn transport(&self) -> Option<&Transport> {
        match &self.job {
            Job::Transport(t) => Some(t),
            _ => None,
        }
    }

    pub(super) fn transport_mut(&mut self) -> Option<&mut Transport> {
        match &mut self.job {
            Job::Transport(t) => Some(t),
            _ => None,
        }
    }

    /// Enemies may strike at soldiers and specialists, and at donkeys that
    /// carry something. For those there is [`cargo::rob`] instead of a wound.
    pub fn is_attackable(&self) -> bool {
        self.kind.is_attackable() && self.transport().is_none_or(|t| !t.cargo.is_empty())
    }
}

pub(super) fn state<'a>(w: &'a World<'_>, id: MovableId) -> &'a Transport {
    me(w, id).transport().expect("only donkeys and ships run this tree")
}

pub(super) fn state_mut<'a>(w: &'a mut World<'_>, id: MovableId) -> &'a mut Transport {
    me_mut(w, id).transport_mut().expect("only donkeys and ships run this tree")
}

pub(super) fn tree(kind: MovableKind) -> Node {
    if kind.is_trader() { cargo::tree() } else { ferry::tree() }
}

/// A new order interrupts everything.
pub(super) fn take_order() -> Guard {
    guard(
        |w, id| state(w, id).order.is_some(),
        act(|w, id| {
            let ship = state_mut(w, id);
            ship.goes_to = ship.order.take();
        }),
    )
}

pub(super) fn carry_out_order() -> Guard {
    guard(
        |w, id| state(w, id).goes_to.is_some(),
        after(
            |w, id| {
                if let Some(ship) = w.s.movables.get_mut(id).and_then(|m| m.transport_mut()) {
                    ship.goes_to = ship.waypoints[0].take();
                    ship.waypoints.rotate_left(1);
                }
            },
            go_to(|w, id| state(w, id).goes_to),
        ),
    )
}

/// Whether the player can send it somewhere. Donkeys only go for market
/// places, and a trade ship with goods on board finishes its journey first.
pub(crate) fn can_be_sent(m: &Movable) -> bool {
    m.kind.is_ship() && m.transport().is_some_and(|t| t.cargo.is_empty())
}

/// Orders a ship to go somewhere.
pub(crate) fn send(w: &mut World<'_>, id: MovableId, to: Pos) {
    if let Some(ship) = w.s.movables.get_mut(id).and_then(|m| m.transport_mut()) {
        ship.order = Some(to);
        ship.waypoints = Default::default();
    }
}

/// One more place to go to after the others.
pub(crate) fn send_further(w: &mut World<'_>, id: MovableId, to: Pos) {
    let Some(ship) = w.s.movables.get_mut(id).and_then(|m| m.transport_mut()) else { return };
    if ship.order.is_none() && ship.goes_to.is_none() {
        send(w, id, to);
    } else if let Some(free) = ship.waypoints.iter_mut().find(|p| p.is_none()) {
        *free = Some(to);
    }
}

/// The movable is gone or changes its kind: the cargo is dropped, passengers
/// drown, and the building that sent it is told.
pub(super) fn leave(w: &mut World<'_>, id: MovableId) {
    cargo::end_trip(w, id);
    ferry::sink(w, id);
}
