// Copyright (c) 2015 - 2018
//
// Ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
//
// SPDX-License-Identifier: GPL-3.0-or-later AND MIT

//! Storage areas. Every stack waits for all kinds of goods and stays with the
//! first one that comes until it is empty again.

use super::{Building, NewStack, Part};
use crate::arena::BuildingId;
use crate::economy::goods::OfferPriority;
use crate::geo::Pos;
use crate::kinds::{Good, STACK_SIZE};
use crate::state::World;
use serde::{Deserialize, Serialize};

/// Goods wanted when there is no limit.
const MANY: i32 = i16::MAX as i32;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stock {
    /// For every good: whether this stock takes it. `None`: as set for the
    /// partition.
    accepts: Vec<Option<bool>>,
    /// Goods on the way to every stack.
    coming: Vec<Option<(Good, u16)>>,
}

impl Default for Stock {
    fn default() -> Self {
        Stock { accepts: vec![None; Good::DROPPABLE], coming: Vec::new() }
    }
}

fn state<'a>(w: &'a World<'_>, id: BuildingId) -> Option<(&'a Building, &'a Stock)> {
    let b = w.s.buildings.get(id)?;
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
pub fn accepts(w: &World<'_>, id: BuildingId, good: Good) -> bool {
    let Some((b, stock)) = state(w, id) else { return false };
    let own = stock.accepts.get(good.index()).copied().flatten();
    own.unwrap_or_else(|| {
        let home = w.partition(w.partition_at(b.pos));
        home.is_some_and(|p| p.settings.stock.get(good.index()).copied().unwrap_or(false))
    })
}

/// The good a stack is used for, and how many are on the way.
fn used_for(w: &World<'_>, b: &Building, stock: &Stock, stack: u8) -> Option<(Good, u16)> {
    let coming = stock.coming.get(stack as usize).copied().flatten().filter(|c| c.1 > 0);
    coming.or_else(|| {
        let at = b.pos.plus(b.data().wants.get(stack as usize)?.at);
        w.stacks_at(at).next().map(|s| (s.0, 0))
    })
}

fn place(b: &Building, stack: u8) -> Option<Pos> {
    Some(b.pos.plus(b.data().wants.get(stack as usize)?.at))
}

pub(super) fn open(w: &mut World<'_>, id: BuildingId) {
    let Some(b) = w.s.buildings.get(id) else { return };
    let (pos, stacks) = (b.pos, &b.data().wants);
    if let Some(stock) = state_mut(w, id) {
        stock.coming = vec![None; stacks.len()];
    }
    for (i, stack) in stacks.iter().enumerate() {
        for &good in Good::droppable() {
            w.add_stack(id, NewStack { at: pos.plus(stack.at), good, amount: None, stock: Some(i as u8) });
        }
    }
    for &good in Good::droppable() {
        update_offers(w, id, good);
    }
}

/// How many of `good` the stack still wants, less those on the way. Below 0
/// they should not even come.
pub(crate) fn still_needed(w: &World<'_>, id: BuildingId, stack: u8, good: Good) -> i32 {
    let Some((b, stock)) = state(w, id) else { return -1 };
    let used = used_for(w, b, stock, stack);
    if used.is_some_and(|u| u.0 != good) {
        return 0;
    }
    let coming: i32 = stock.coming.iter().flatten().filter(|c| c.0 == good).map(|c| c.1 as i32).sum();
    let wanted = if accepts(w, id, good) { MANY } else { 0 } - coming;
    match used {
        Some(_) => wanted,
        None if wanted == 0 => 0,
        None => {
            // stacks that are begun come first
            let begun = (0..stock.coming.len() as u8).any(|other| {
                let Some((other_good, coming)) = used_for(w, b, stock, other) else { return false };
                let size = place(b, other).map_or(STACK_SIZE, |p| w.stack_size(p, good));
                other_good == good && size as u16 + coming < STACK_SIZE as u16
            });
            if begun { 0 } else { wanted }
        }
    }
}

/// Somebody will bring one.
pub(crate) fn expect(w: &mut World<'_>, id: BuildingId, stack: u8, good: Good) {
    let Some(coming) = state_mut(w, id).and_then(|s| s.coming.get_mut(stack as usize)) else { return };
    match coming {
        Some((g, count)) if *g == good => *count += 1,
        _ => *coming = Some((good, 1)),
    }
}

/// Nobody will come after all.
pub(crate) fn expect_no_more(w: &mut World<'_>, id: BuildingId, stack: u8, good: Good) {
    let Some(coming) = state_mut(w, id).and_then(|s| s.coming.get_mut(stack as usize)) else { return };
    if let Some((g, count)) = coming
        && *g == good
    {
        *count = count.saturating_sub(1);
        if *count == 0 {
            *coming = None;
        }
    }
}

/// A good arrived: it is offered to those who need it more.
pub(crate) fn received(w: &mut World<'_>, id: BuildingId, stack: u8, good: Good) {
    expect_no_more(w, id, stack, good);
    let priority = if accepts(w, id, good) { OfferPriority::Low } else { OfferPriority::Normal };
    if let Some(at) = state(w, id).and_then(|(b, _)| place(b, stack)) {
        w.offer(at, good, priority);
    }
}

/// After a change of the settings: goods the stock does not want any more may
/// go to other stocks.
pub(crate) fn update_offers(w: &mut World<'_>, id: BuildingId, good: Good) {
    let priority = if accepts(w, id, good) { OfferPriority::Low } else { OfferPriority::Normal };
    let Some((b, _)) = state(w, id) else { return };
    let places: Vec<Pos> = b.data().wants.iter().map(|s| b.pos.plus(s.at)).collect();
    for at in places {
        w.set_offer_priority(at, good, priority);
    }
}

/// `accept` for this stock only. When that is the same as for the whole
/// partition, it follows the partition again.
pub(crate) fn set_accepted(w: &mut World<'_>, id: BuildingId, good: Good, accept: bool) -> bool {
    let Some((b, _)) = state(w, id) else { return false };
    let home = w.partition(w.partition_at(b.pos));
    let usual = home.and_then(|p| p.settings.stock.get(good.index()).copied());
    let own = (usual != Some(accept)).then_some(accept);
    let Some(entry) = state_mut(w, id).and_then(|s| s.accepts.get_mut(good.index())) else { return false };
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
