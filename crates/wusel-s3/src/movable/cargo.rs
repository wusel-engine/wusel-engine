// Copyright (c) 2015 - 2018
//
// Ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
//
// SPDX-License-Identifier: GPL-3.0-or-later AND MIT

//! Donkeys and trade ships. A market place or harbour with goods to send
//! calls one; it fetches the goods, brings them from waypoint to waypoint and
//! puts them down at the destination, for whoever owns the land there. Then it
//! is free for the next journey.

use super::common::*;
use super::transport::{carry_out_order, state, state_mut, take_order};
use super::tree::*;
use super::{Movable, me, units};
use crate::arena::{BuildingId, MovableId};
use crate::building::trade;
use crate::geo::Pos;
use crate::notify::Notice;
use crate::search::Goal;
use crate::state::World;
use serde::{Deserialize, Serialize};

/// How close to a waypoint donkeys and ships have to come.
const DONKEY_RADIUS: i32 = 20;
const SHIP_RADIUS: i32 = 50;
/// Rest when there is no way to the goods.
const PAUSE: u32 = 5000;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Trip {
    /// Where the goods come from.
    pub building: BuildingId,
    /// The goods are on board; `route` is known.
    pub loaded: bool,
    /// The waypoints when the goods were loaded, the destination last.
    pub route: Vec<Pos>,
    /// The waypoint it goes to.
    pub next: u8,
}

/// Has nothing to do and nothing on board.
pub(crate) fn is_free(m: &Movable) -> bool {
    m.transport().is_some_and(|t| t.trip.is_none() && t.cargo.is_empty() && t.order.is_none() && t.goes_to.is_none())
}

/// A building calls a free trader, and remembers it.
pub(crate) fn call(w: &mut World<'_>, id: MovableId, building: BuildingId) {
    if let Some(t) = w.s.movables.get_mut(id).and_then(|m| m.transport_mut()) {
        t.trip = Some(Trip { building, loaded: false, route: Vec::new(), next: 0 });
    }
}

/// Enemies stop a donkey with goods: it is not hurt, but loses everything.
/// False when it has nothing to lose.
pub fn rob(w: &mut World<'_>, id: MovableId) -> bool {
    let Some(m) = w.s.movables.get_mut(id).filter(|m| m.is_attackable()) else { return false };
    let (player, at) = (m.player, m.pos);
    let Some(t) = m.transport_mut().filter(|t| !t.robbed) else { return false };
    t.robbed = true;
    w.notify(Notice::TradeAttacked { player, movable: id, at });
    true
}

pub(super) fn tree() -> Node {
    guards(vec![
        guard(
            |w, id| state(w, id).robbed,
            act(|w, id| {
                end_trip(w, id);
                state_mut(w, id).robbed = false;
            }),
        ),
        take_order(),
        carry_out_order(),
        guard(is_needed, after(end_trip, seq(vec![fetch_goods(), travel()]))),
        // the building does not need it any more
        guard(|w, id| state(w, id).trip.is_some(), act(end_trip)),
        nothing_to_do(),
    ])
}

/// On a journey that still makes sense.
fn is_needed(w: &mut World<'_>, id: MovableId) -> bool {
    state(w, id).trip.as_ref().is_some_and(|t| t.loaded || trade::has_work(w, t.building))
}

fn trip<'a>(w: &'a World<'_>, id: MovableId) -> Option<&'a Trip> {
    state(w, id).trip.as_ref()
}

fn is_loaded(w: &mut World<'_>, id: MovableId) -> bool {
    trip(w, id).is_some_and(|t| t.loaded)
}

fn loading_place(w: &World<'_>, id: MovableId) -> Option<Pos> {
    w.s.buildings.get(trip(w, id)?.building)?.loading_place()
}

fn is_there(w: &mut World<'_>, id: MovableId) -> bool {
    loading_place(w, id) == Some(me(w, id).pos)
}

fn fetch_goods() -> Node {
    select(vec![
        test(is_loaded),
        seq(vec![
            select(vec![
                test(is_there),
                // the dock may have moved in the meantime
                seq(vec![go_to(loading_place), test(is_there)]),
                seq(vec![sleep(PAUSE), fail()]),
            ]),
            test(load),
        ]),
    ])
}

fn load(w: &mut World<'_>, id: MovableId) -> bool {
    let Some(building) = trip(w, id).map(|t| t.building) else { return false };
    let route = w.s.buildings.get(building).and_then(|b| b.trade()).map_or(Vec::new(), |t| t.route());
    let kind = me(w, id).kind;
    let cargo = trade::load(w, building, kind);
    if cargo.is_empty() {
        return false;
    }
    let t = state_mut(w, id);
    t.cargo = cargo;
    t.trip = Some(Trip { building, loaded: true, route, next: 0 });
    forget(w, id, building);
    if me(w, id).is_attackable() {
        units::seen(w, id, true);
    }
    true
}

/// Goes from one waypoint to the next. One that cannot be reached is left out.
fn travel() -> Node {
    let next = |w: &World<'_>, id| trip(w, id).and_then(|t| t.route.get(t.next as usize)).copied();
    seq(vec![
        repeat(
            move |w, id| next(w, id).is_some(),
            seq(vec![
                anyway(seq(vec![
                    test(move |w, id| {
                        let radius = if me(w, id).kind.is_ship() { SHIP_RADIUS } else { DONKEY_RADIUS };
                        next(w, id).is_some_and(|p| w.plan_near(id, p, radius, Goal::FreePlace))
                    }),
                    follow_path(),
                ])),
                act(|w, id| {
                    if let Some(t) = &mut state_mut(w, id).trip {
                        t.next = t.next.saturating_add(1);
                    }
                }),
            ]),
        ),
        act(end_trip),
    ])
}

fn forget(w: &mut World<'_>, id: MovableId, building: BuildingId) {
    if let Some(trade) = w.s.buildings.get_mut(building).and_then(|b| b.part.trade_mut()) {
        trade.forget_trader(id);
    }
}

/// The journey ends here, wherever that is: goods on board are put on the
/// nearest free places on land.
pub(super) fn end_trip(w: &mut World<'_>, id: MovableId) {
    let Some(m) = w.s.movables.get_mut(id) else { return };
    let pos = m.pos;
    let Some(t) = m.transport_mut() else { return };
    let (cargo, trip) = (std::mem::take(&mut t.cargo), t.trip.take());
    if let Some(trip) = trip {
        forget(w, id, trip.building);
    }
    for (good, amount) in cargo {
        for _ in 0..amount {
            w.drop_good_near(pos, good);
        }
    }
}
