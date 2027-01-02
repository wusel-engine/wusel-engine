// SPDX-License-Identifier: GPL-3.0-or-later

//! Whoever follows a plan looks into its stores, too. Of what lies about in heaps it makes no more for now, what
//! everybody waits for comes before the next thing in the plan, and a wood of its own is as important as coal: a
//! town that fells the last trees around it and has the next wood right behind its border goes and gets it.

use super::PlayerAi;
use super::desk::Desk;
use super::eco::{EcoAi, b, prod, sq_amount};
use super::needs::GOLD;
use super::steer::dial;
use crate::game::{Command, Game};
use crate::ids::good;
use crate::military::bt;

const FLOUR: u8 = 12;

/// So much of a good lies about in heaps: nobody needs more of it for now.
const HEAP: u32 = 40;
/// With less than this somebody waits for it.
const WAITED_FOR: u32 = 4;
/// So much of what it is made with is enough to begin another workshop.
const READY: u32 = 12;
/// So many weapons without a soldier wait for gold.
const ARMS: u32 = 8;
/// So many of its mines eat before food counts.
const EATERS: usize = 3;
/// So many fishers' huts are built at the same time when the gold miners have nothing to eat.
const FLEET: usize = 3;
/// More than so many of a kind it never has because something is short.
const MOST: [(u16, usize); 12] = [
    (b::FISHER, 14),
    (b::BAKERY, 9),
    (b::MILL, 5),
    (b::GRAINFARM, 14),
    (b::WATERWORKS, 6),
    (b::GOLDMINE, 14),
    (b::SMELTGOLD, 14),
    (b::WEAPONSMITH, 12),
    (b::SMELTIRON, 10),
    (b::IRONMINE, 10),
    (b::COALMINE, 18),
    (b::BARRACKS, 4),
];
/// Ornaments come so late, only of gold no soldier waits for, and one after the other. (Ticks; gold bars.)
const ORNAMENTS_FROM: u32 = 70 * 840;
const SPARE_GOLD: u32 = 10;
/// The same when there is no more gold to be had.
const LAST_GOLD_FROM: u32 = 45 * 840;
const LITTLE_GOLD: u32 = 4;
/// With less in the ground for each of its gold mines it is nearly used up.
const FOR_A_MINE: u32 = 40;
/// The most the strength of soldiers abroad can be, of 256.
const STRONGEST: i32 = 384;
/// Trees in the squares around a forester's hut that count, and each of them as so many tenths of a field of way.
const TREES_THAT_COUNT: i64 = 90;
const EACH_TREE: i64 = 12;

/// What is made in a workshop, a mine or a farm.
fn makes(btype: u16) -> Option<u8> {
    Some(match btype {
        b::COALMINE => good::COAL,
        b::IRONMINE => good::IRONORE,
        b::GOLDMINE => good::GOLDORE,
        b::SMELTIRON => good::IRONBAR,
        b::SMELTGOLD => good::GOLDBAR,
        b::WEAPONSMITH => good::SWORD,
        b::WATERWORKS => good::WATER,
        b::GRAINFARM => good::GRAIN,
        b::MILL => FLOUR,
        b::BAKERY => good::BREAD,
        b::FISHER => good::FISH,
        b::RANCH | b::SLAUGHTER => good::MEAT,
        _ => return None,
    })
}

impl PlayerAi {
    /// It follows a plan, or did until everything in it stood.
    pub(super) fn has_a_plan(&self) -> bool {
        self.dial(dial::PLAN).is_some_and(|p| p != 0)
    }

    /// It looks into its stores before it builds the next thing.
    pub(super) fn looks_at_stores(&self) -> bool {
        self.has_a_plan() && self.skill().needs > 0
    }

    /// Of what is made there it has heaps.
    pub(super) fn has_heaps(&self, btype: u16) -> bool {
        self.looks_at_stores() && makes(btype).is_some_and(|k| self.census.stock(k) >= HEAP)
    }

    /// Its foresters work at the edge of a wood, not in the middle of the town.
    pub(super) fn keeps_a_wood(&self) -> bool {
        self.has_a_plan() && self.skill().grove > 0
    }

    /// Whether its barracks stand near its weaponsmiths and gold smelters.
    pub(super) fn short_ways(&self) -> bool {
        self.has_a_plan() && self.skill().ways > 0
    }
}

impl EcoAi {
    /// There are fewer trees on its land than its woodcutters should have: the next land is a wood.
    pub(super) fn lacks_a_wood(&self, g: &Game, player: u8, pa: &PlayerAi) -> bool {
        let each = pa.skill().grove.max(0) as u32;
        if !pa.keeps_a_wood() || pa.census.count(b::WOODCUTTER) == 0 {
            return false;
        }
        // (a wood behind the border is not its own because a corner of it is)
        let own = |q: &(i32, i32)| g.ai.res.get(q.0, q.1).map_or(0, |s| u32::from(s.res[7]) * u32::from(s.owned_by(usize::from(player))) / 256);
        self.own_squares(g, player).iter().map(own).sum::<u32>() < each * pa.census.count(b::WOODCUTTER) as u32
    }

    /// What everybody waits for: food for the mines, then whatever stands between the ore and a soldier of the best
    /// kind. One of a kind at a time.
    pub(super) fn next_by_need(&self, g: &mut Desk, player: u8, pa: &PlayerAi) -> Option<u16> {
        let c = &pa.census;
        if !pa.looks_at_stores() || c.built(b::BARRACKS) == 0 || self.alert != 0 {
            return None;
        }
        let (few, much) = (|k: u8| c.stock(k) < WAITED_FOR, |k: u8| c.stock(k) >= READY);
        let mut all = Vec::new();
        let eaters: usize = [b::COALMINE, b::IRONMINE, b::GOLDMINE].iter().map(|t| c.built(*t)).sum();
        if eaters >= EATERS && [good::FISH, good::MEAT, good::BREAD].iter().all(|k| few(*k)) {
            let bread = match () {
                _ if few(good::WATER) && much(FLOUR) => b::WATERWORKS,
                _ if much(FLOUR) => b::BAKERY,
                _ if much(good::GRAIN) => b::MILL,
                _ => b::GRAINFARM,
            };
            all.extend([b::FISHER, bread]);
        }
        // (flour nobody bakes for want of water, whatever else there is to eat)
        if few(good::WATER) && much(FLOUR) && !all.contains(&b::WATERWORKS) {
            all.push(b::WATERWORKS);
        }
        // (whoever digs for gold eats fish: a whole fleet goes out if it must, and more of them the longer their ways)
        if c.built(b::GOLDMINE) > 0 && few(good::FISH) && !all.contains(&b::FISHER) {
            all.push(b::FISHER);
        }
        let arms = c.stock(good::SWORD) + c.stock(good::BOW);
        if arms >= ARMS {
            // (swords without gold are soldiers of the first kind)
            all.push(match () {
                _ if !few(good::GOLDBAR) => b::BARRACKS,
                _ if much(good::GOLDORE) && much(good::COAL) => b::SMELTGOLD,
                _ if much(good::GOLDORE) => b::COALMINE,
                _ => b::GOLDMINE,
            });
        } else if arms < WAITED_FOR {
            all.push(match () {
                _ if few(good::COAL) => b::COALMINE,
                _ if much(good::IRONBAR) => b::WEAPONSMITH,
                _ if much(good::IRONORE) => b::SMELTIRON,
                _ => b::IRONMINE,
            });
        }
        let at_once = |t: u16| if t == b::FISHER { FLEET } else { 1 };
        let begun = |t: u16| self.planned(t) + c.buildings.iter().filter(|x| !x.built && x.btype == t).count() >= at_once(t);
        let room = |t: u16| MOST.iter().any(|m| m.0 == t && self.count_all(pa, t) < m.1) && !self.no_place.iter().any(|x| x.0 == t);
        all.retain(|t| !begun(*t) && room(*t) && !Self::lacks_food(pa, *t) && Self::is_of_use(g, pa, *t));
        let next = all.iter().copied().find(|t| self.hands_left(g, player, pa, *t) > 0);
        if next.is_none() && c.built(b::TOOLSMITH) > 0 {
            // (their people need a tool first)
            for tool in all.into_iter().filter_map(|t| prod(t)).map(|p| p.tool).filter(|k| *k != 0) {
                if g.players[usize::from(player) - 1].tool_orders[usize::from(tool)] == 0 {
                    g.ai_cmd(player, Command::SetToolOrder { player, good: tool, count: 1 });
                }
            }
        }
        next
    }

    /// The next ornament: they make its soldiers stronger, complete sets of them most of all. So it is always one of
    /// those it has the fewest of, as long as there is something to gain.
    pub(super) fn next_ornament(&self, g: &Game, player: u8, pa: &PlayerAi) -> Option<u16> {
        let c = &pa.census;
        // (when nobody can get at more gold it goes into what helps all soldiers, before the last of it is a soldier)
        let last = self.gold_is_taken(g, player, pa);
        let (from, spare, arms) = if last { (LAST_GOLD_FROM, LITTLE_GOLD, u32::MAX) } else { (ORNAMENTS_FROM, SPARE_GOLD, ARMS) };
        let calm = g.tick >= from && self.alert == 0 && c.stock(good::GOLDBAR) >= spare && c.stock(good::SWORD) + c.stock(good::BOW) < arms;
        if !pa.looks_at_stores() || !calm || g.offence(player) >= STRONGEST {
            return None;
        }
        let kinds = || bt::EYECATCHER_FIRST..=bt::EYECATCHER_LAST;
        if kinds().any(|t| self.planned(t) > 0 || c.buildings.iter().any(|x| !x.built && x.btype == t)) {
            return None;
        }
        let there = |t: &u16| super::info(g, g.tribe_of(player), *t).is_some() && !self.no_place.iter().any(|x| x.0 == *t);
        kinds().filter(there).min_by_key(|t| (self.count_all(pa, *t), *t))
    }

    /// All gold it can get at has its mines: there is none in nobody's land any more, or its own is nearly used up.
    pub(super) fn gold_is_taken(&self, g: &Game, player: u8, pa: &PlayerAi) -> bool {
        let res = &g.ai.res;
        let mines = pa.census.built(b::GOLDMINE) as u32;
        let free = || res.owned(0u8).iter().any(|q| sq_amount(g, q.0, q.1, GOLD) > 0);
        mines > 0 && (self.in_ground(g, player, GOLD) < mines * FOR_A_MINE || !free())
    }

    /// An ornament is being built and waits for its gold.
    pub(super) fn ornament_waits(g: &Game, pa: &PlayerAi) -> bool {
        let sites = pa.census.buildings.iter().filter(|x| !x.built && (bt::EYECATCHER_FIRST..=bt::EYECATCHER_LAST).contains(&x.btype));
        sites.filter_map(|x| g.entities.building(x.id)?.site.as_ref()).any(|s| Self::lacks(g, s, 2) > 0)
    }

    /// What speaks for a forester's hut at this place: the wood that stands there already.
    pub(super) fn wood_around(g: &Game, (sx, sy): (i32, i32)) -> i64 {
        let squares = (-1..=1).flat_map(|dx| (-1..=1).map(move |dy| (sx + dx, sy + dy)));
        let trees: i64 = squares.filter_map(|q| g.ai.res.get(q.0, q.1)).map(|s| i64::from(s.res[7])).sum();
        EACH_TREE * trees.min(TREES_THAT_COUNT)
    }
}
