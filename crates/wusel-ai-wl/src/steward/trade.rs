// Copyright (C) 2004-2026 by the Widelands Development Team
//
// Ported from Widelands (https://github.com/widelands/widelands), commit 9746dcea8b5c
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Offers of others: what they are worth is reckoned as the original's
//! computer players do it, so a trade that they like is one that this one
//! likes, too.

use super::land::Look;
use wusel_formats_wl::model::WareId;
use wusel_wl::market::{Deal, MOST, Trade};
use wusel_wl::{Id, Order};

fn worth(look: Look, ware: WareId, amount: i64, comes: bool) -> i64 {
    /// Of wares that nobody sets a target for.
    const USUAL: i64 = 30;
    let entry = look.s.tribe(look.player).wares.iter().flatten().find(|w| w.ware == ware);
    let asked = entry.is_some_and(|w| w.target_quantity.is_some());
    let target = if asked { look.town.targets.get(ware.index()).map_or(0, |t| i64::from(*t)) } else { USUAL };
    let stock = i64::from(look.town.ware(ware));
    let mut n = entry.map_or(0, |w| i64::from(w.preciousness));
    let (short, spare) = (target - stock, stock - target);
    match comes {
        true if short >= 0 => n += if amount <= short { short / 2 } else { 0 },
        true => n -= spare + (amount - target).max(0),
        false if short >= 0 => n += short,
        false => n -= if spare > amount { spare / 2 } else { 0 },
    }
    if !comes && amount >= stock {
        n += amount * 2;
    }
    n.max(0)
}

/// More comes than goes, for so many batches.
fn good(look: Look, t: &Trade, side: usize, batches: u32) -> bool {
    let sum = |list: &[(WareId, u32)], comes: bool| -> i64 {
        let amounts = list.iter().map(|(w, n)| (*w, i64::from(n * batches)));
        amounts.map(|(w, n)| n * worth(look, w, n, comes)).sum()
    };
    sum(&t.gives[1 - side], true) > sum(&t.gives[side], false)
}

/// The nearest of its markets from which somebody can walk there.
fn nearest(look: Look, there: Id) -> Option<Id> {
    let at = look.s.as_building(there)?.at;
    let own = look.town.houses.iter().filter(|h| h.done && look.s.as_market(h.id).is_some() && look.s.can_trade(h.id, there));
    own.min_by_key(|h| look.s.ground.size.distance(h.at, at)).map(|h| h.id)
}

/// Somebody offers something that would be good, but there is no market.
pub fn needs_market(look: Look) -> bool {
    let offers = look.s.trades().iter().filter(|t| !t.runs && t.players[1] == look.player);
    offers.filter_map(|t| Some((t, t.batches?))).any(|(t, n)| good(look, t, 1, n))
}

/// What to say to the first of the others' offers.
pub fn answer(look: Look) -> Option<Order> {
    let me = look.player;
    for t in look.s.trades() {
        let Some(side) = t.side(me) else { continue };
        if !t.runs {
            if side == 0 {
                continue;
            }
            // (nobody knows what a trade without an end will cost)
            if !t.batches.is_some_and(|n| good(look, t, side, n)) {
                return Some(Order::Deal { trade: t.id, deal: Deal::Reject });
            }
            if let Some(m) = t.markets[0].and_then(|m| nearest(look, m)) {
                return Some(Order::Deal { trade: t.id, deal: Deal::Accept(m) });
            }
            continue;
        }
        let Some(all) = t.batches else { continue };
        let left = all.saturating_sub(t.sides[side].done);
        // first it has to be seen that it can deliver
        if left > all.min(MOST) / 2 {
            continue;
        }
        if let Some(e) = look.s.trade_extensions().iter().find(|e| e.trade == t.id && e.player != me) {
            let yes = e.batches.is_some_and(|n| good(look, t, side, left + n));
            let deal = if yes { Deal::AcceptMore(e.batches) } else { Deal::RejectMore(e.batches) };
            return Some(Order::Deal { trade: t.id, deal });
        }
    }
    None
}
