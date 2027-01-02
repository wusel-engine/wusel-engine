// SPDX-License-Identifier: GPL-3.0-or-later

//! A start with few goods: two axes, a saw, a pickaxe or two, but neither a rod nor a scythe, and one iron bar
//! with one coal. Whoever waits there for a tool waits for ever, for nobody makes one. So the smith is the first
//! after wood and stones: his one tool brings something to eat, that feeds the first mines (their people are there
//! from the beginning), and these bring the iron for all other tools.

use super::desk::Desk;
use super::eco::{EcoAi, b, sq_amount};
use super::PlayerAi;
use super::steer::begins;
use crate::game::{Command, Game};
use crate::ids::good;

/// What it builds first, one after the other: where the tools come from, and the iron for them.
const FIRST: [u16; 4] = [b::TOOLSMITH, b::COALMINE, b::IRONMINE, b::SMELTIRON];
/// Raw material number of fish.
const FISH: i32 = 0;

impl EcoAi {
    /// Nobody brings anything to eat, and there is no tool for it either.
    pub(super) fn is_poor(&self, g: &Game, player: u8, pa: &PlayerAi) -> bool {
        let c = &pa.census;
        pa.sturdy(g) && [b::FISHER, b::GRAINFARM].iter().all(|t| c.count(*t) == 0 && self.hands_left(g, player, pa, *t) <= 0)
    }

    /// It does not wait until the usual order of things allows it.
    pub(super) fn is_for_the_poor(&self, g: &Game, player: u8, pa: &PlayerAi, btype: u16) -> bool {
        FIRST.contains(&btype) && self.is_poor(g, player, pa) || btype == b::TOOLSMITH && self.lacks_a_pickaxe(g, player, pa)
    }

    /// An easy or a normal one that has something to eat, but nobody for its first coal or iron mine: the last pickaxe is at the rocks.
    /// Without these mines there is no iron, without iron no toolsmith, and without him no pickaxe, for ever. A bar of
    /// iron and a coal are enough for one.
    pub(super) fn lacks_a_pickaxe(&self, g: &Game, player: u8, pa: &PlayerAi) -> bool {
        let c = &pa.census;
        let nobody = |t: &u16| c.count(*t) == 0 && self.hands_left(g, player, pa, *t) <= 0;
        pa.is_original() && pa.sturdy(g) && c.stock(good::IRONBAR) > 0 && c.stock(good::COAL) > 0 && [b::COALMINE, b::IRONMINE].iter().any(nobody)
    }

    /// What a poor town builds next.
    pub(super) fn next_of_the_poor(&self, g: &Game, player: u8, pa: &PlayerAi) -> Option<u16> {
        let c = &pa.census;
        if !pa.sturdy(g) || begins(pa) || self.alert != 0 {
            return None;
        }
        let room = |t: &u16| self.count_all(pa, *t) == 0 && !self.no_place.iter().any(|x| x.0 == *t);
        if self.is_poor(g, player, pa) {
            // (without that one bar of iron his house would stand empty until the mines are there)
            let one_tool = c.stock(good::IRONBAR) > 0 && c.stock(good::COAL) > 0;
            let turned = if one_tool { 0 } else { 1 };
            return FIRST.into_iter().cycle().skip(turned).take(FIRST.len()).find(room).filter(|t| self.hands_left(g, player, pa, *t) > 0);
        }
        if room(&b::TOOLSMITH) && self.lacks_a_pickaxe(g, player, pa) && self.hands_left(g, player, pa, b::TOOLSMITH) > 0 {
            return Some(b::TOOLSMITH);
        }
        // (where no ore was in reach at first: without iron all that is planned waits for him, and he for iron)
        if c.built(b::TOOLSMITH) > 0 && c.stock(good::IRONBAR) == 0 {
            let comes = [b::COALMINE, b::IRONMINE, b::SMELTIRON].into_iter().find(room).filter(|t| self.hands_left(g, player, pa, *t) > 0);
            if comes.is_some() {
                return comes;
            }
        }
        // his first tool is for that
        let first = c.built(b::TOOLSMITH) > 0 && self.count_all(pa, b::FISHER) + self.count_all(pa, b::GRAINFARM) == 0;
        [b::FISHER, b::GRAINFARM].into_iter().filter(|_| first).find(|t| room(t) && self.hands_left(g, player, pa, *t) > 0)
    }

    /// The only tool the smith of a poor town makes: a rod where there is fish, otherwise a scythe. (And the first mines come before
    /// everybody else who waits for a tool.)
    pub(super) fn first_tool(&self, g: &Game, player: u8, pa: &PlayerAi) -> Option<u8> {
        if pa.census.built(b::TOOLSMITH) == 0 {
            return None;
        }
        if !self.is_poor(g, player, pa) {
            return self.lacks_a_pickaxe(g, player, pa).then_some(good::PICKAXE);
        }
        let res = &g.ai.res;
        let ours = |x: i32, y: i32| self.border.contains(&(x, y)) || res.get(x, y).is_some_and(|s| s.owned_by(player) > 0);
        let fish = (0..res.h).flat_map(|y| (0..res.w).map(move |x| (x, y))).any(|(x, y)| ours(x, y) && sq_amount(g, x, y, FISH) > 0);
        let fish = fish && !self.no_place.iter().any(|x| x.0 == b::FISHER);
        Some(if fish { super::eco::gd::ROD } else { super::eco::gd::SCYTHE })
    }

    /// The smith makes nothing else before.
    pub(super) fn order_the_first(&self, g: &mut Desk, player: u8, first: u8) {
        let orders = g.players[usize::from(player) - 1].tool_orders.clone();
        for (k, now) in (0u8..).zip(orders) {
            let count = u8::from(k == first);
            if now != count {
                g.ai_cmd(player, Command::SetToolOrder { player, good: k, count });
            }
        }
    }
}
