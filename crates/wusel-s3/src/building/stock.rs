// Copyright (c) 2015 - 2018
//
// Ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
//
// SPDX-License-Identifier: GPL-3.0-or-later AND MIT

//! Storage areas. Every stack waits for all kinds of goods and stays with the
//! first one that comes until it is empty again.

use super::piles::{self, Piles};
use super::{Building, Part};
use crate::arena::BuildingId;
use crate::economy::goods::OfferPriority;
use crate::geo::Pos;
use crate::kinds::Good;
use crate::read::Reader;
use crate::state::{State, World};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stock {
    /// For every good: whether this stock takes it. `None`: as set for the
    /// partition.
    accepts: Vec<Option<bool>>,
    pub(super) piles: Piles,
}

impl Stock {
    /// Saved by a version with fewer goods.
    pub(crate) fn add_goods(&mut self) {
        self.accepts.resize(Good::DROPPABLE, None);
    }
}

impl Default for Stock {
    fn default() -> Self {
        Stock { accepts: vec![None; Good::DROPPABLE], piles: Piles::default() }
    }
}

fn state<'a>(s: &'a State, id: BuildingId) -> Option<(&'a Building, &'a Stock)> {
    let b = s.buildings.get(id)?;
    match &b.part {
        Part::Stock(stock) => Some((b, stock)),
        _ => None,
    }
}

fn state_mut<'a>(w: &'a mut World<'_>, id: BuildingId) -> Option<&'a mut Stock> {
    match &mut w.s.buildings.get_mut(id)?.part {
        Part::Stock(stock) => Some(stock),
        _ => None,
    }
}

/// Whether the stock takes the good.
pub fn accepts(w: Reader<'_>, id: BuildingId, good: Good) -> bool {
    let Some((b, stock)) = state(w.s, id) else { return false };
    let own = stock.accepts.get(good.slot()).copied().flatten();
    own.unwrap_or_else(|| {
        let home = w.partition(w.partition_at(b.pos));
        home.is_some_and(|p| p.settings.stock.get(good.slot()).copied().unwrap_or(false))
    })
}

pub(super) fn open(w: &mut World<'_>, id: BuildingId) {
    piles::open(w, id);
    for &good in Good::droppable() {
        update_offers(w, id, good);
    }
}

/// A good arrived: it is offered to those who need it more.
pub(super) fn received(w: &mut World<'_>, id: BuildingId, at: Pos, good: Good) {
    let priority = if accepts(w.read(), id, good) { OfferPriority::Low } else { OfferPriority::Normal };
    w.offer(at, good, priority);
}

/// After a change of the settings: goods the stock does not want any more may
/// go to other stocks.
pub(crate) fn update_offers(w: &mut World<'_>, id: BuildingId, good: Good) {
    let priority = if accepts(w.read(), id, good) { OfferPriority::Low } else { OfferPriority::Normal };
    let Some((b, _)) = state(w.s, id) else { return };
    let places: Vec<Pos> = b.data().wants.iter().map(|s| b.pos.plus(s.at)).collect();
    for at in places {
        w.set_offer_priority(at, good, priority);
    }
}

/// `accept` for this stock only. When that is the same as for the whole
/// partition, it follows the partition again.
pub(crate) fn set_accepted(w: &mut World<'_>, id: BuildingId, good: Good, accept: bool) -> bool {
    let Some((b, _)) = state(w.s, id) else { return false };
    let home = w.partition(w.partition_at(b.pos));
    let usual = home.and_then(|p| p.settings.stock.get(good.slot()).copied());
    let own = (usual != Some(accept)).then_some(accept);
    let Some(entry) = state_mut(w, id).and_then(|s| s.accepts.get_mut(good.slot())) else { return false };
    *entry = own;
    update_offers(w, id, good);
    true
}

pub(super) fn removed(w: &mut World<'_>, b: &Building) {
    for stack in &b.data().wants {
        for &good in Good::droppable() {
            w.set_offer_priority(b.pos.plus(stack.at), good, OfferPriority::Normal);
        }
    }
}
