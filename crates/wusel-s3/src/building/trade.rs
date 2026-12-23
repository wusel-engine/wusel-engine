// Copyright (c) 2015 - 2018
//
// Ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
//
// SPDX-License-Identifier: GPL-3.0-or-later AND MIT

//! Trade: what market places and harbours have in common. The player orders
//! goods and sets a destination; carriers bring the goods to the stacks of the
//! building, and it calls donkeys or trade ships to fetch them. How those
//! travel is in [`crate::movable::cargo`].

use super::piles::{self, Piles};
use super::{Building, Part, harbor};
use crate::arena::{BuildingId, MovableId};
use crate::command::CommandError;
use crate::geo::{Pos, rings};
use crate::kinds::{Good, MovableKind, Passage, People, Priority, STACK_SIZE};
use crate::movable::cargo;
use crate::path::Walker;
use crate::read::Reader;
use crate::state::World;
use serde::{Deserialize, Serialize};

/// Places on the way: the last one is the destination.
pub const WAYPOINTS: usize = 4;
/// The amount of an order that never ends.
pub const UNLIMITED: u32 = u32::MAX;
/// Most goods of a kind in an order with an end.
pub const MOST_ORDERED: u32 = 9999;
/// Time between two looks whether somebody has to fetch goods. JSettlers
/// looks ten times a second.
pub(super) const PERIOD: u32 = 500;
/// A waypoint may be this far from where the player wants it.
const WAYPOINT_RADIUS: i32 = 20;
/// A ship can unload when land is this close to the destination.
const COAST_RADIUS: i32 = 3;

/// Where goods are sent to, and which.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Trade {
    /// The last one is the destination.
    pub waypoints: [Option<Pos>; WAYPOINTS],
    /// Goods still to be sent, or [`UNLIMITED`]; ordered by good.
    pub orders: Vec<(Good, u32)>,
    pub(super) piles: Piles,
    /// Donkeys or ships on the way here to fetch goods.
    pub traders: Vec<MovableId>,
}

/// A change of an order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Amount {
    Set(u32),
    /// So many more or less. Does nothing to an order without end.
    Add(i32),
    Unlimited,
}

impl Trade {
    pub fn ordered(&self, good: Good) -> u32 {
        self.orders.iter().find(|o| o.0 == good).map_or(0, |o| o.1)
    }

    pub fn destination(&self) -> Option<Pos> {
        self.waypoints[WAYPOINTS - 1]
    }

    /// All places the goods are brought through, the destination last.
    pub fn route(&self) -> Vec<Pos> {
        self.waypoints.iter().copied().flatten().collect()
    }

    /// Goods on their way to the stacks of the building.
    pub fn coming(&self, good: Good) -> u32 {
        self.piles.coming(good)
    }

    fn set(&mut self, good: Good, amount: u32) {
        self.orders.retain(|o| o.0 != good);
        if amount > 0 {
            self.orders.push((good, amount));
            self.orders.sort_by_key(|o| o.0.index());
        }
    }

    pub(crate) fn forget_trader(&mut self, id: MovableId) {
        self.traders.retain(|&t| t != id);
    }
}

impl Part {
    pub fn trade(&self) -> Option<&Trade> {
        match self {
            Part::Market(m) => Some(&m.trade),
            Part::Harbor(h) => Some(&h.trade),
            _ => None,
        }
    }

    pub(crate) fn trade_mut(&mut self) -> Option<&mut Trade> {
        match self {
            Part::Market(m) => Some(&mut m.trade),
            Part::Harbor(h) => Some(&mut h.trade),
            _ => None,
        }
    }
}

impl Building {
    /// Orders and route of a market place or harbour.
    pub fn trade(&self) -> Option<&Trade> {
        self.part.trade()
    }

    /// Where donkeys or ships fetch the goods. A harbour without a dock has
    /// no such place.
    pub fn loading_place(&self) -> Option<Pos> {
        match &self.part {
            Part::Market(_) if self.is_finished() => Some(self.door()),
            Part::Harbor(h) if self.is_finished() => Some(h.dock?.ship_place(harbor::LOADING_DISTANCE)),
            _ => None,
        }
    }

    /// Whether it trades by sea.
    fn by_sea(&self) -> bool {
        matches!(self.part, Part::Harbor(_))
    }

    fn may_trade(&self) -> bool {
        self.priority != Priority::Stopped && self.trade().is_some_and(|t| t.destination().is_some())
    }
}

/// What a donkey usually carries: stacks and goods on each. A game asks
/// [`crate::numbers::Numbers::trade_load`].
pub const DONKEY_LOAD: (usize, u8) = (2, 1);

/// The same for trade ships, which differ between the peoples.
pub fn ship_load(people: People) -> (usize, u8) {
    let stacks = match people {
        People::Roman | People::Amazon | People::Mayan | People::RomanFour => 3,
        People::Egyptian | People::Viking | People::Trojan => 4,
        People::Asian => 2,
    };
    (stacks, STACK_SIZE)
}

/// What lies on the stacks of the building.
pub fn goods_here(w: Reader<'_>, b: &Building) -> Vec<(Good, u32)> {
    let mut goods: Vec<(Good, u32)> = Vec::new();
    for (good, amount) in piles::places(b).flat_map(|p| w.stacks_at(p)) {
        match goods.iter_mut().find(|g| g.0 == good) {
            Some(g) => g.1 += amount as u32,
            None => goods.push((good, amount as u32)),
        }
    }
    goods
}

/// How many donkeys or ships are needed for what lies here.
fn traders_needed(w: &World<'_>, b: &Building) -> usize {
    if !b.may_trade() || b.loading_place().is_none() {
        return 0;
    }
    let (stacks, size) = w.s.numbers.trade_load(b.people, b.by_sea());
    let loads: u32 = goods_here(w.read(), b).iter().map(|g| g.1.div_ceil(size as u32)).sum();
    (loads as usize).div_ceil(stacks)
}

/// Whether a trader on the way here still finds something.
pub(crate) fn has_work(w: &World<'_>, id: BuildingId) -> bool {
    w.s.buildings.get(id).is_some_and(|b| traders_needed(w, b) > 0)
}

/// Calls the nearest free donkeys or ships until there are enough.
pub(super) fn turn(w: &mut World<'_>, id: BuildingId) -> Option<u32> {
    let b = w.s.buildings.get(id)?;
    let needed = traders_needed(w, b);
    let missing = needed.saturating_sub(b.trade()?.traders.len());
    if missing > 0
        && let Some(place) = b.loading_place()
    {
        let (player, by_sea) = (b.player, b.by_sea());
        let mut free: Vec<(i32, MovableId)> =
            w.s.movables
                .iter()
                .filter(|m| m.player == player && m.kind.is_trader() && m.kind.is_ship() == by_sea)
                .filter(|m| cargo::is_free(m) && w.g.connected(m.pos, place, by_sea))
                .map(|m| (m.pos.square(place), m.id))
                .collect();
        free.sort();
        for (_, trader) in free.into_iter().take(missing) {
            cargo::call(w, trader, id);
            w.s.buildings.get_mut(id)?.part.trade_mut()?.traders.push(trader);
        }
    }
    Some(PERIOD)
}

/// A trader of `kind` takes as much as it can carry from the stacks.
pub(crate) fn load(w: &mut World<'_>, id: BuildingId, kind: MovableKind) -> Vec<(Good, u8)> {
    let Some(b) = w.s.buildings.get(id).filter(|b| b.may_trade()) else { return Vec::new() };
    let (stacks, size) = w.s.numbers.trade_load(b.people, kind.is_ship());
    let places: Vec<Pos> = piles::places(b).collect();
    let mut cargo = Vec::new();
    for _ in 0..stacks {
        let Some(good) = places.iter().find_map(|&p| w.stacks_at(p).next()).map(|s| s.0) else { break };
        let mut taken = 0;
        for &p in &places {
            while taken < size && w.take_good(p, good) {
                taken += 1;
            }
        }
        cargo.push((good, taken));
    }
    cargo
}

/// A carrier brought a good to one of the stacks: one less to be sent.
pub(super) fn received(w: &mut World<'_>, id: BuildingId, good: Good) {
    let Some(trade) = w.s.buildings.get_mut(id).and_then(|b| b.part.trade_mut()) else { return };
    let left = trade.ordered(good);
    if left != UNLIMITED {
        trade.set(good, left.saturating_sub(1));
    }
}

/// The building is gone: what waited there is for everybody. Those who were on
/// the way notice it themselves.
pub(super) fn removed(w: &mut World<'_>, b: &Building) {
    if !b.is_finished() {
        return;
    }
    for p in piles::places(b) {
        for (good, _) in w.stacks_at(p).collect::<Vec<_>>() {
            w.offer_rest(p, good);
        }
    }
}

// --- orders of the player ---

pub(crate) fn order(w: &mut World<'_>, id: BuildingId, good: Good, amount: Amount) -> Result<(), CommandError> {
    if !good.is_droppable() {
        return Err(CommandError::BadValue);
    }
    let trade = w.s.buildings.get_mut(id).and_then(|b| b.part.trade_mut()).ok_or(CommandError::BadValue)?;
    let old = trade.ordered(good);
    let new = match amount {
        Amount::Set(n) => n.min(MOST_ORDERED),
        Amount::Unlimited => UNLIMITED,
        Amount::Add(_) if old == UNLIMITED => UNLIMITED,
        Amount::Add(n) => old.saturating_add_signed(n).min(MOST_ORDERED),
    };
    trade.set(good, new);
    Ok(())
}

/// Sets a waypoint, or removes it. A new destination, and a removed one,
/// clears the whole route. As long as there is no destination, every waypoint
/// becomes one.
pub(crate) fn set_waypoint(
    w: &mut World<'_>,
    id: BuildingId,
    number: usize,
    to: Option<Pos>,
) -> Result<(), CommandError> {
    const LAST: usize = WAYPOINTS - 1;
    if number > LAST {
        return Err(CommandError::BadValue);
    }
    let b = w.s.buildings.get(id).ok_or(CommandError::NoBuilding)?;
    let old = b.trade().ok_or(CommandError::BadValue)?.waypoints;
    let Some(to) = to else {
        let mut waypoints = if number == LAST { [None; WAYPOINTS] } else { old };
        waypoints[number] = None;
        return store(w, id, waypoints);
    };
    let number = if old[LAST].is_none() { LAST } else { number };
    let mut waypoints = if number == LAST { [None; WAYPOINTS] } else { old };
    let place = waypoint_near(w, b, to, number == LAST).ok_or(CommandError::BadPlace)?;
    waypoints[number] = Some(place);
    store(w, id, waypoints)
}

fn store(w: &mut World<'_>, id: BuildingId, waypoints: [Option<Pos>; WAYPOINTS]) -> Result<(), CommandError> {
    let trade = w.s.buildings.get_mut(id).and_then(|b| b.part.trade_mut()).ok_or(CommandError::BadValue)?;
    trade.waypoints = waypoints;
    Ok(())
}

/// The place closest to `to` that donkeys or ships can reach.
fn waypoint_near(w: &World<'_>, b: &Building, to: Pos, is_destination: bool) -> Option<Pos> {
    let start = b.loading_place()?;
    let who = Walker { pos: start, player: b.player, own_ground: false, ship: b.by_sea(), large: false };
    let is_reached = |p: &Pos| !who.is_blocked(&*w.g, *p) && w.g.connected(start, *p, who.ship);
    let has_coast = |p: &Pos| rings(*p, 1, COAST_RADIUS).any(|q| w.g.passage(q) == Passage::Land);
    w.g.inside(to).then_some(())?;
    rings(to, 0, WAYPOINT_RADIUS).find(|p| is_reached(p) && (!who.ship || !is_destination || has_coast(p)))
}

/// The dock was moved: places that cannot be reached any more are dropped.
pub(super) fn start_moved(w: &mut World<'_>, id: BuildingId) {
    let Some(b) = w.s.buildings.get(id) else { return };
    let (Some(trade), Some(start)) = (b.trade(), b.loading_place()) else { return };
    let mut waypoints = trade.waypoints;
    for place in &mut waypoints {
        *place = place.filter(|&p| w.g.connected(start, p, b.by_sea()));
    }
    if waypoints[WAYPOINTS - 1].is_none() {
        waypoints = [None; WAYPOINTS];
    }
    let _ = store(w, id, waypoints);
}
