// Copyright (c) 2015 - 2018
//
// Ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
//
// SPDX-License-Identifier: GPL-3.0-or-later AND MIT

//! Stacks that take any good: those of stocks, market places and harbours. A
//! stack asks for every good and stays with the first one that comes until it
//! is empty again. The economy calls the functions here for requests with a
//! `stock` number.

use super::{Building, NewStack, Part, stock, trade};
use crate::arena::BuildingId;
use crate::geo::Pos;
use crate::kinds::{Good, STACK_SIZE};
use crate::state::World;
use serde::{Deserialize, Serialize};

/// Goods wanted when there is no limit.
pub(super) const MANY: i32 = i16::MAX as i32;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Piles {
    /// Goods on the way to every stack.
    coming: Vec<Option<(Good, u16)>>,
}

impl Piles {
    /// How many of a good are on the way.
    pub fn coming(&self, good: Good) -> u32 {
        self.coming.iter().flatten().filter(|c| c.0 == good).map(|c| c.1 as u32).sum()
    }
}

fn state<'a>(w: &'a World<'_>, id: BuildingId) -> Option<(&'a Building, &'a Piles)> {
    let b = w.s.buildings.get(id)?;
    let piles = match &b.part {
        Part::Stock(stock) => &stock.piles,
        part => &part.trade()?.piles,
    };
    Some((b, piles))
}

fn state_mut<'a>(w: &'a mut World<'_>, id: BuildingId) -> Option<&'a mut Piles> {
    match &mut w.s.buildings.get_mut(id)?.part {
        Part::Stock(stock) => Some(&mut stock.piles),
        part => Some(&mut part.trade_mut()?.piles),
    }
}

/// How many of a good the whole building wants, with those on the way.
fn wanted(w: &World<'_>, id: BuildingId, good: Good) -> i32 {
    match w.s.buildings.get(id).and_then(|b| b.part.trade()) {
        Some(trade) => trade.ordered(good).min(MANY as u32) as i32,
        None if stock::accepts(w.read(), id, good) => MANY,
        None => 0,
    }
}

/// The places of the stacks.
pub(super) fn places(b: &Building) -> impl Iterator<Item = Pos> + use<> {
    let pos = b.pos;
    b.data().wants.iter().map(move |s| pos.plus(s.at))
}

fn place(b: &Building, stack: u8) -> Option<Pos> {
    places(b).nth(stack as usize)
}

/// The good a stack is used for, and how many are on the way.
fn used_for(w: &World<'_>, b: &Building, piles: &Piles, stack: u8) -> Option<(Good, u16)> {
    let coming = piles.coming.get(stack as usize).copied().flatten().filter(|c| c.1 > 0);
    coming.or_else(|| w.stacks_at(place(b, stack)?).next().map(|s| (s.0, 0)))
}

/// Every stack asks for every good.
pub(super) fn open(w: &mut World<'_>, id: BuildingId) {
    let Some(b) = w.s.buildings.get(id) else { return };
    let places: Vec<Pos> = places(b).collect();
    if let Some(piles) = state_mut(w, id) {
        piles.coming = vec![None; places.len()];
    }
    for (i, &at) in places.iter().enumerate() {
        for &good in Good::droppable() {
            w.add_stack(id, NewStack { at, good, amount: None, stock: Some(i as u8) });
        }
    }
}

/// How many of `good` the stack still wants, less those on the way. Below 0
/// they should not even come.
pub(crate) fn still_needed(w: &World<'_>, id: BuildingId, stack: u8, good: Good) -> i32 {
    let Some((b, piles)) = state(w, id) else { return -1 };
    let used = used_for(w, b, piles, stack);
    // asked very often, and most stacks hold something else
    if used.is_some_and(|u| u.0 != good) {
        return 0;
    }
    let wanted = wanted(w, id, good) - piles.coming(good) as i32;
    match used {
        Some(_) => wanted,
        None if wanted == 0 => 0,
        None => {
            // stacks that are begun come first
            let begun = (0..piles.coming.len() as u8).any(|other| {
                let Some((other_good, coming)) = used_for(w, b, piles, other) else { return false };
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

/// A good arrived.
pub(crate) fn received(w: &mut World<'_>, id: BuildingId, stack: u8, good: Good) {
    expect_no_more(w, id, stack, good);
    let Some((b, _)) = state(w, id) else { return };
    if b.part.trade().is_some() {
        trade::received(w, id, good);
    } else if let Some(at) = place(b, stack) {
        stock::received(w, id, at, good);
    }
}
