// Copyright (c) 2015 - 2018
//
// Ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
//
// SPDX-License-Identifier: GPL-3.0-or-later AND MIT

//! Ferries carry soldiers and specialists over the water. Units that are told
//! to go on board walk to the shore next to the ship, and the ship takes them
//! in when they are there. Until they land again they are in no place of the
//! map and have no turns.

use super::common::nothing_to_do;
use super::transport::{carry_out_order, state, state_mut, take_order};
use super::tree::*;
use super::{Action, Job, Memory, tree_of, units};
use crate::arena::MovableId;
use crate::command::CommandError;
use crate::geo::{Pos, rings};
use crate::kinds::{MovableKind, Passage, People};
use crate::search::Goal;
use crate::read::Reader;
use crate::state::World;

/// A click on the water means the nearest ferry within this distance, and the
/// shore has to be this close to it.
const SEARCH_RADIUS: i32 = 10;
/// Units get on board from this far away.
const ENTRANCE_RADIUS: i32 = 6;
/// Where passengers are put on land.
const LANDING_RADII: (i32, i32) = (2, 8);

/// How many units usually fit on a ferry; a game asks
/// [`crate::numbers::Numbers::seats`]. JSettlers has 7 for everybody; these are
/// the numbers of the original manual.
pub fn seats(people: People) -> usize {
    match people {
        People::Roman | People::Mayan | People::RomanFour => 7,
        People::Egyptian | People::Trojan => 9,
        People::Asian => 6,
        People::Amazon | People::Viking => 8,
    }
}

pub(super) fn tree() -> Node {
    guards(vec![guard(somebody_waits, act(take_on_board)), take_order(), carry_out_order(), nothing_to_do()])
}

/// The ferry lies still, and one of those it expects has nowhere to go any
/// more.
fn somebody_waits(w: &mut World<'_>, id: MovableId) -> bool {
    let ship = state(w, id);
    let lies_still = ship.order.is_none() && ship.goes_to.is_none();
    lies_still && ship.expects.iter().any(|&u| has_stopped(w, u))
}

/// The unit is where it was sent, or gone.
fn has_stopped(w: &World<'_>, id: MovableId) -> bool {
    !w.s.movables.get(id).is_some_and(units::has_order)
}

/// Those who are close enough get on board, the others have given up or went
/// into a tower.
fn take_on_board(w: &mut World<'_>, id: MovableId) {
    let arrived: Vec<MovableId> = state(w, id).expects.iter().copied().filter(|&u| has_stopped(w, u)).collect();
    state_mut(w, id).expects.retain(|u| !arrived.contains(u));
    for unit in arrived {
        let Some(ship) = w.s.movables.get(id) else { return };
        let (pos, player) = (ship.pos, ship.player);
        let near = |m: &super::Movable| {
            w.may_board(m.player, player) && m.visible && units::obeys(m) && m.pos.distance(pos) <= ENTRANCE_RADIUS
        };
        if state(w, id).passengers.len() < w.read().seats(player) && w.s.movables.get(unit).is_some_and(near) {
            w.take_off_map(unit, id);
            state_mut(w, id).passengers.push(unit);
        }
    }
}

/// The ship goes down with everybody on board.
pub(super) fn sink(w: &mut World<'_>, id: MovableId) {
    let Some(m) = w.s.movables.get_mut(id) else { return };
    let pos = m.pos;
    let passengers = m.transport_mut().map_or(Vec::new(), |t| std::mem::take(&mut t.passengers));
    for passenger in passengers {
        if let Some(m) = w.s.movables.get_mut(passenger) {
            (m.aboard, m.pos) = (None, pos);
        }
        w.kill(passenger);
    }
}

/// A passenger dies or changes its kind.
pub(super) fn forget_passenger(w: &mut World<'_>, id: MovableId) {
    let Some(ship) = w.s.movables.get_mut(id).and_then(|m| m.aboard.take()) else { return };
    if let Some(t) = w.s.movables.get_mut(ship).and_then(|m| m.transport_mut()) {
        t.passengers.retain(|&p| p != id);
    }
}

/// These units have other orders now and will not come on board.
pub(crate) fn expect_no_more(w: &mut World<'_>, units: &[MovableId]) {
    for id in w.s.movables.ids::<MovableId>() {
        let ship = w.s.movables.get_mut(id).and_then(|m| m.transport_mut());
        if let Some(t) = ship.filter(|t| !t.expects.is_empty()) {
            t.expects.retain(|u| !units.contains(u));
        }
    }
}

impl<'a> Reader<'a> {
    fn seats(self, player: u8) -> usize {
        self.s.players.get(player as usize).map_or(0, |p| self.s.numbers.seats(p.people))
    }

    /// The ferry a click at `p` means: one the player may board.
    pub fn ferry_near(self, player: u8, p: Pos) -> Option<MovableId> {
        let ferries = self.s.movables.iter().filter(|m| m.kind == MovableKind::Ferry && self.may_board(player, m.player));
        let near = ferries.map(|m| (m.pos.distance(p), m.id)).filter(|f| f.0 <= SEARCH_RADIUS);
        near.min().map(|f| f.1)
    }
}

impl World<'_> {
    /// Sends units to the shore next to a ferry, from where they get on board.
    pub(crate) fn board(&mut self, player: u8, units: &[MovableId], ferry: MovableId) -> Result<(), CommandError> {
        let is_ferry = |m: &&super::Movable| m.kind == MovableKind::Ferry && self.may_board(player, m.player);
        let ship = self.s.movables.get(ferry).filter(is_ferry).ok_or(CommandError::NoMovable)?;
        let (at, on_board) = (ship.pos, ship.transport().map_or(0, |t| t.passengers.len()));
        if on_board >= self.read().seats(ship.player) {
            return Err(CommandError::NoRoom);
        }
        let can_go = |id: &MovableId, p: Pos| {
            let m = self.s.movables.get(*id);
            m.is_some_and(|m| matches!(m.job, Job::Unit(_)) && self.g.connected(m.pos, p, false))
        };
        let is_open = |p: &Pos| self.g.passage(*p) == Passage::Land && !self.g.is_blocked(*p);
        let mut shore = rings(at, 1, SEARCH_RADIUS).filter(is_open);
        let entrance = shore.find(|&p| units.iter().any(|u| can_go(u, p))).ok_or(CommandError::BadPlace)?;
        let units: Vec<MovableId> = units.iter().copied().filter(|u| can_go(u, entrance)).collect();
        expect_no_more(self, &units);
        self.send_units(&units, entrance, units::send);
        if let Some(t) = self.s.movables.get_mut(ferry).and_then(|m| m.transport_mut()) {
            t.expects.extend(units);
        }
        Ok(())
    }

    /// Puts the passengers on land around the ferry. Those who find no place
    /// stay on board. Returns how many left.
    pub(crate) fn unload(&mut self, ferry: MovableId) -> usize {
        let Some(ship) = self.s.movables.get(ferry) else { return 0 };
        let (at, passengers) = (ship.pos, ship.transport().map_or(Vec::new(), |t| t.passengers.clone()));
        let mut shore = rings(at, LANDING_RADII.0, LANDING_RADII.1);
        let mut landed = 0;
        for id in passengers.into_iter().rev() {
            let Some(who) = self.s.movables.get(id).map(|m| m.walker()) else { continue };
            let is_free = |p: &Pos| self.g.passage(*p) == Passage::Land && self.fits(Goal::FreePlace, *p, who);
            let Some(place) = shore.find(is_free) else { break };
            forget_passenger(self, id);
            self.put_down_at(id, place);
            landed += 1;
        }
        landed
    }

    /// The movable goes on board of a ship.
    fn take_off_map(&mut self, id: MovableId, ship: MovableId) {
        self.stop_working(id);
        self.set_visible(id, false);
        if let Some(m) = self.s.movables.get_mut(id) {
            m.aboard = Some(ship);
            m.turn += 1; // the turn that is planned does not count
        }
    }

    /// The movable is at `p` from now on, without having walked there.
    pub(crate) fn put_down_at(&mut self, id: MovableId, p: Pos) {
        self.stop_working(id);
        let Some(m) = self.s.movables.get_mut(id) else { return };
        let old = std::mem::replace(&mut m.pos, p);
        let runs = m.runs;
        m.visible = true;
        self.unstand(id, old);
        if runs { self.stand(id, p, true) } else { self.enter_map(id) }
    }

    /// Interrupts whatever the movable is doing. One in the middle of its turn
    /// notices by itself that its path is gone.
    fn stop_working(&mut self, id: MovableId) {
        let Some(m) = self.s.movables.get_mut(id) else { return };
        if !m.runs {
            let mut memory: Memory = std::mem::take(&mut m.memory);
            let tree = tree_of(m.kind);
            interrupt(tree, self, id, &mut memory);
        }
        if let Some(m) = self.s.movables.get_mut(id) {
            m.path = None;
            m.action = Action::None;
        }
    }
}
