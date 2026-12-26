// Copyright (c) 2015 - 2018
//
// Ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
//
// SPDX-License-Identifier: GPL-3.0-or-later AND MIT

//! Soldiers and specialists: whoever the player sends around.
//!
//! Here is what all of them do: they go where they are sent and stand there.
//! What only some do has a file of its own, chosen in `tree`:
//! [`super::soldier`], [`super::mage`], [`super::specialists`]. Their state
//! goes into [`Unit`].

use super::common::*;
use super::tree::*;
use super::{Job, Movable, machine, mage, me, me_mut, route, soldier, specialists};
use crate::arena::MovableId;
use crate::geo::Pos;
use crate::kinds::MovableKind;
use crate::magic::Influence;
use crate::state::World;
use serde::{Deserialize, Serialize};

/// Most places units go to one after the other.
pub const WAYPOINTS: usize = 4;

/// How soldiers carry out an order to go somewhere. For everybody else it
/// makes no difference.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mode {
    /// They attack enemies on the way.
    #[default]
    Attack,
    /// They look at nobody until they are there.
    Walk,
    /// They go back and forth and attack whoever they see.
    Patrol,
    /// They go there and stay: they fight only with those they can reach
    /// from their place.
    Stand,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Unit {
    /// A new order: go there.
    pub order: Option<Pos>,
    /// How to carry it out.
    pub mode: Mode,
    /// The order that is carried out.
    pub goes_to: Option<Pos>,
    /// Where to go after that.
    pub waypoints: [Option<Pos>; WAYPOINTS],
    /// A healer called.
    to_healer: bool,
    /// Teams whose bowmen know that this is a thief, by bits.
    uncovered: u32,
    pub soldier: soldier::Soldier,
    pub mage: mage::Mage,
    pub work: specialists::Work,
    pub(super) follow: Option<route::Follow>,
    pub machine: machine::Machine,
}

pub(super) fn state<'a>(w: &'a World<'_>, id: MovableId) -> &'a Unit {
    match &me(w, id).job {
        Job::Unit(u) => u,
        _ => unreachable!("only units run this tree"),
    }
}

pub(super) fn state_mut<'a>(w: &'a mut World<'_>, id: MovableId) -> &'a mut Unit {
    match &mut me_mut(w, id).job {
        Job::Unit(u) => u,
        _ => unreachable!("only units run this tree"),
    }
}

pub(super) fn unit<'a>(w: &'a mut World<'_>, id: MovableId) -> Option<&'a mut Unit> {
    match &mut w.s.movables.get_mut(id)?.job {
        Job::Unit(u) => Some(u),
        _ => None,
    }
}

pub(super) fn tree(kind: MovableKind) -> Node {
    if kind.is_soldier() {
        return soldier::tree(kind);
    }
    if kind == MovableKind::Mage {
        return mage::tree();
    }
    if kind.is_machine() {
        return machine::tree();
    }
    let mut all = vec![frozen(), take_order(), carry_out_order()];
    all.extend(specialists::work_of(kind));
    all.push(nothing_to_do());
    guards(all)
}

/// The first guard of everyone a spell can freeze.
pub(super) fn frozen() -> Guard {
    guard(
        |w, id| me(w, id).influences.has(Influence::Frozen, w.s.now),
        sleep_for(|w, id| me(w, id).influences.left(Influence::Frozen, w.s.now)),
    )
}

/// A new order interrupts everything.
pub(super) fn take_order() -> Guard {
    guard(
        |w, id| state(w, id).order.is_some(),
        act(|w, id| {
            let (pos, is_soldier) = (me(w, id).pos, me(w, id).kind.is_soldier());
            let unit = state_mut(w, id);
            unit.goes_to = unit.order.take();
            unit.mage.spell = unit.mage.order.take();
            unit.machine.collects = None;
            if is_soldier && let Some(to) = unit.goes_to {
                unit.goes_to = unit.soldier.order(pos, to, unit.mode);
                unit.soldier.break_off();
            }
            specialists::take_order(w, id);
        }),
    )
}

pub(super) fn carry_out_order() -> Guard {
    guard(
        |w, id| state(w, id).goes_to.is_some(),
        seq(vec![
            // whoever is interrupted goes on later
            anyway(route::go_far(|w, id| state(w, id).goes_to)),
            act(next_waypoint),
        ]),
    )
}

/// The unit is where it should be and goes on to the next place, if any.
pub(super) fn next_waypoint(w: &mut World<'_>, id: MovableId) {
    let unit = state_mut(w, id);
    unit.goes_to = unit.waypoints[0].take();
    unit.waypoints.rotate_left(1);
    // whoever has arrived looks around
    unit.soldier.alert |= unit.goes_to.is_none();
}

/// Orders a unit to go somewhere. Soldiers of a tower do not listen.
pub(crate) fn send(w: &mut World<'_>, id: MovableId, to: Pos) {
    send_as(w, id, to, Mode::Attack);
}

pub(crate) fn send_as(w: &mut World<'_>, id: MovableId, to: Pos, mode: Mode) {
    if !w.s.movables.get(id).is_some_and(obeys) {
        return;
    }
    if let Some(unit) = unit(w, id) {
        (unit.order, unit.mode) = (Some(to), mode);
        unit.waypoints = Default::default();
        unit.to_healer = false;
        unit.mage.order = None;
        unit.machine.collects = None;
        unit.work.next = None;
    }
}

/// One more place to go to after the others; false when there are too many.
pub(crate) fn send_further(w: &mut World<'_>, id: MovableId, to: Pos) -> bool {
    if !w.s.movables.get(id).is_some_and(obeys) {
        return false;
    }
    let Some(unit) = unit(w, id) else { return false };
    if unit.order.is_none() && unit.goes_to.is_none() && unit.soldier.forced.is_none() {
        send(w, id, to);
        return true;
    }
    let free = unit.waypoints.iter_mut().find(|p| p.is_none());
    free.map(|p| *p = Some(to)).is_some()
}

/// A healer calls. Nobody stops for a fight on the way.
pub(crate) fn send_to_healer(w: &mut World<'_>, id: MovableId, place: Pos) {
    send_as(w, id, place, Mode::Walk);
    if let Some(unit) = unit(w, id) {
        unit.to_healer = true;
    }
}

/// Soldiers, priests and specialists; donkeys and machines are none.
pub(crate) fn is_person(m: &Movable) -> bool {
    matches!(m.job, Job::Unit(_)) && !m.kind.is_machine()
}

/// Where a unit goes on the player's order, for whoever draws it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Way {
    /// One place after the other.
    pub places: Vec<Pos>,
    /// It looks at no enemy on the way to the first one.
    pub blind: bool,
    /// It goes back and forth between two places, which are then the only ones.
    pub patrols: bool,
}

/// Nothing: it has no such order.
pub(super) fn way(m: &Movable) -> Option<Way> {
    let Job::Unit(u) = &m.job else { return None };
    let new = |mode| u.order.is_some() && u.mode == mode;
    if u.order.is_none() && let Some((a, b)) = u.soldier.rounds() {
        return Some(Way { places: vec![a, b], blind: false, patrols: true });
    }
    if new(Mode::Patrol) && m.kind.is_soldier() {
        return u.order.map(|to| Way { places: vec![m.pos, to], blind: false, patrols: true });
    }
    let blind = new(Mode::Walk) || new(Mode::Stand) || u.order.is_none() && u.soldier.forced.is_some();
    let first = u.order.or(u.soldier.forced).or(u.goes_to)?;
    let places = std::iter::once(first).chain(u.waypoints.iter().copied().flatten()).collect();
    Some(Way { places, blind: blind && m.kind.is_soldier(), patrols: false })
}

/// Whether a unit still has something to do that the player ordered.
pub(crate) fn has_order(m: &Movable) -> bool {
    let Job::Unit(u) = &m.job else { return false };
    u.order.is_some() || u.goes_to.is_some() || u.soldier.has_order() || u.mage.has_order() || u.work.has_order() || u.machine.collects.is_some()
}

/// On the way to a healer who called. Any other order ends this.
pub(super) fn seeks_healer(m: &Movable) -> bool {
    matches!(&m.job, Job::Unit(u) if u.to_healer) && has_order(m)
}

pub(crate) fn was_healed(m: &mut Movable) {
    if let Job::Unit(u) = &mut m.job {
        (u.to_healer, u.uncovered) = (false, 0);
    }
}

/// Somebody of `team` hit this unit.
pub(crate) fn was_hit(m: &mut Movable, team: u8) {
    if let Job::Unit(u) = &mut m.job {
        u.soldier.alert = true;
        u.uncovered |= 1u32.checked_shl(team as u32).unwrap_or(0);
    }
}

/// Whether bowmen of `team` shoot at this thief.
pub(crate) fn is_uncovered(m: &Movable, team: u8) -> bool {
    matches!(&m.job, Job::Unit(u) if u.uncovered & 1u32.checked_shl(team as u32).unwrap_or(0) != 0)
}

/// Whether the player can give orders: soldiers of a tower take none.
pub(crate) fn obeys(m: &Movable) -> bool {
    !matches!(&m.job, Job::Unit(u) if u.soldier.duty != soldier::Duty::Free)
}

/// Whether somebody was told to stay in place. Machines always do.
pub(super) fn stands(m: &Movable) -> bool {
    matches!(&m.job, Job::Unit(u) if u.soldier.stands) || m.kind.is_machine()
}

/// Whether somebody is in a tower.
pub(super) fn is_inside(m: &Movable) -> bool {
    use soldier::Duty::{AtDoor, Inside};
    matches!(&m.job, Job::Unit(u) if matches!(u.soldier.duty, Inside(_) | AtDoor(_)))
}

pub(super) fn forget_orders(w: &mut World<'_>, id: MovableId) {
    if let Some(unit) = unit(w, id) {
        let (soldier, machine) = (unit.soldier, unit.machine);
        *unit = Unit { uncovered: unit.uncovered, soldier, machine, ..Default::default() };
        unit.machine.collects = None;
        unit.soldier.clear();
    }
}

pub(super) fn leave(w: &mut World<'_>, id: MovableId) {
    if me(w, id).kind.is_soldier() {
        soldier::leave(w, id);
    }
    specialists::leave(w, id);
}

/// Called with every step of somebody who can be attacked, and with
/// `appears` when they come out of nowhere.
pub(super) fn seen(w: &mut World<'_>, id: MovableId, appears: bool) {
    w.seen(id, appears);
}
