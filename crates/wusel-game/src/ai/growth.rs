//! What a sturdy computer player ([`PlayerAi::sturdy`]) builds when it has all it asked for: its
//! economy goes on growing, everything in proportion, as long as boards and stones are left over.
//! The original's has a fixed number of everything. From then on its stores are full, its people
//! stand about, and nothing happens in its town for the rest of the match.

use super::desk::Desk;
use super::eco::{EcoAi, Entry, HOMES, MUCH_WOOD, b, prod};
use super::plan::{Town, town};
use super::steer::{SCARCE, begins};
use super::{PlayerAi, info};
use crate::game::{Command, Game};
use crate::ids::{building, good};
use crate::military::bt;

/// It grows by so many percent of what it wants ([`super::plan`]), one step after the other.
const STEP: i64 = 10;
/// Boards and stones that have to be left for every building that is planned or begun, besides
/// what is little ([`SCARCE`]).
const FOR_EACH: u32 = 4;
/// So many boards and as many stones without a purpose are a heap.
const HEAP: i32 = 16;

impl PlayerAi {
    /// So many buildings of a kind it begins at the same time once it has grown.
    pub(super) fn together(&self, g: &Game) -> usize {
        if self.sturdy(g) { self.skill().together.max(1) as usize } else { 1 }
    }
}

impl EcoAi {
    /// The town it wants to have, step by step.
    fn steps(&self, g: &Game, pa: &PlayerAi, tribe: u8) -> impl Iterator<Item = Town> {
        let place = self.place(g, pa);
        (1..=pa.grows_to(g) / STEP).map(move |n| town(pa, tribe, place, n * STEP))
    }

    /// Its army is complete: the town is big enough.
    fn is_content(&self, g: &Game, player: u8, pa: &PlayerAi) -> bool {
        let army = g.ai.eval.get(usize::from(player) - 1).map_or(0, |e| e.swordsmen + e.bowmen + e.specialists + e.leaders);
        let enough = pa.enough_soldiers(g, self.room);
        enough > 0 && army >= enough
    }

    /// The next building of an economy that goes on growing, if there is something left for it.
    pub(super) fn next_to_grow(&self, g: &mut Desk, player: u8, pa: &PlayerAi) -> Option<u16> {
        if begins(pa) || self.alert != 0 {
            return None;
        }
        let (tribe, at_once) = (g.tribe_of(player), pa.together(g));
        if at_once > 1 {
            // (exactly: whatever nobody has to bring to a site and is not little)
            if self.unused(g, player, pa).iter().any(|n| *n < FOR_EACH as i32) {
                return None;
            }
        } else {
            let open = (pa.census.sites() + self.unplaced()) as u32;
            if [good::BOARD, good::STONE].iter().any(|k| pa.census.stock(*k) < SCARCE + FOR_EACH * (open + 1)) {
                return None;
            }
        }
        if let Some(ornament) = self.next_ornament(g, player, pa) {
            return Some(ornament);
        }
        if self.is_content(g, player, pa) {
            return None;
        }
        let brewing = super::eco::chain(super::eco::drink(tribe).0, tribe);
        let fits = |t: u16| {
            let wood = matches!(t, b::WOODCUTTER | b::FORESTER) && at_once > 1 && pa.census.stock(good::LOG) >= MUCH_WOOD;
            // (what it brews is for the temples, and those want gold first)
            let early = t != b::GRAINFARM && brewing.contains(&t) && !Self::prerequisite(g, pa, b::SMALLTEMPLE);
            !wood && !early && info(g, tribe, t).is_some() && !self.no_place.iter().any(|x| x.0 == t) && Self::prerequisite(g, pa, t) && Self::work_for(pa, t, at_once) > 0 && !Self::lacks_food(pa, t)
        };
        let there: Vec<(u16, usize)> = town(pa, tribe, self.place(g, pa), 100).into_iter().filter(|k| fits(k.0)).map(|k| (k.0, self.count_all(pa, k.0))).collect();
        let mut tools = Vec::new();
        let next = self.steps(g, pa, tribe).flatten().find(|&(t, n)| {
            // (one that costs more than there is does not hold the smaller ones up)
            if there.iter().find(|k| k.0 == t).is_none_or(|k| k.1 >= n) || at_once > 1 && self.enough_for(g, player, pa, t) == 0 {
                return false;
            }
            // (without its tool it would only stand in the way of the others)
            if Self::hands_left(g, player, pa, t) > 0 {
                return true;
            }
            let tool = prod(t).map_or(0, |p| p.tool);
            if !tools.contains(&tool) {
                tools.push(tool);
            }
            false
        });
        if pa.census.built(b::TOOLSMITH) > 0 {
            for good in tools {
                if g.players[usize::from(player) - 1].tool_orders[usize::from(good)] == 0 {
                    g.ai_cmd(player, Command::SetToolOrder { player, good, count: 1 });
                }
            }
        }
        next.map(|n| n.0)
    }

    /// The next ornament: its share of the gold that was made is not used up. The more of them the
    /// better its soldiers fight abroad, and every set of all kinds counts once more, so it is the
    /// kind it has the fewest of.
    fn next_ornament(&self, g: &Game, player: u8, pa: &PlayerAi) -> Option<u16> {
        let share = pa.gold_for_ornaments(self.room);
        if !pa.has_ways_of_its_own(g) || share == 0 || Self::working(pa, b::SMELTGOLD) == 0 {
            return None;
        }
        let tribe = g.tribe_of(player);
        let all = bt::EYECATCHER_FIRST..=bt::EYECATCHER_LAST;
        let kinds: Vec<(usize, u16, i64)> = all.filter_map(|t| info(g, tribe, t).map(|i| (self.count_all(pa, t), t, i64::from(i.gold)))).collect();
        let spent: i64 = kinds.iter().map(|(n, _, gold)| *n as i64 * gold).sum();
        let made = i64::from(g.players.get(usize::from(player) - 1)?.produced[usize::from(good::GOLDBAR)]);
        let next = kinds.into_iter().filter(|k| !self.no_place.iter().any(|x| x.0 == k.1)).min()?;
        (spent + next.2 <= made * share / 100).then_some(next.1)
    }

    /// Logs lie about in heaps while there is no place for something else: a forester in the middle
    /// of the town who is not needed goes, and the woodcutters make room.
    pub(super) fn clear_wood(&self, g: &mut Desk, player: u8, pa: &PlayerAi) {
        let c = &pa.census;
        let needed = c.built(b::SAWMILL) + 1;
        if pa.together(g) < 2 || self.no_place.is_empty() || self.alert != 0 || c.stock(good::LOG) < MUCH_WOOD || c.stock(good::BOARD) < 2 * SCARCE || c.built(b::FORESTER) <= needed {
            return;
        }
        let middle = Self::mean_pos(pa, b::SAWMILL).unwrap_or(pa.base);
        let next = c.buildings.iter().filter(|x| x.btype == b::FORESTER && x.built).min_by_key(|x| (x.pos.dist(middle), x.id));
        if let Some(id) = next.map(|x| x.id) {
            g.ai_cmd(player, Command::Demolish { id });
        }
    }

    /// Boards and stones that lie about without a purpose: neither does a site still wait for
    /// them, begun or planned, nor would there be little left.
    fn unused(&self, g: &Game, player: u8, pa: &PlayerAi) -> [i32; 2] {
        let mut left = [good::BOARD, good::STONE].map(|k| pa.census.stock(k) as i32 - SCARCE as i32);
        for s in pa.census.buildings.iter().filter(|x| !x.built).filter_map(|x| g.entities.building(x.id)?.site.as_ref()) {
            left.iter_mut().enumerate().for_each(|(k, n)| *n -= i32::from(Self::lacks(g, s, k)));
        }
        let planned = self.entries.iter().filter_map(|(_, e)| match e {
            Entry::Site(s) if s.state <= 2 => Some(Self::cost(g, player, s.btype)),
            _ => None,
        });
        planned.for_each(|c| left.iter_mut().zip(c).for_each(|(n, c)| *n -= c));
        left
    }

    /// How long it looks for a place, in percent of the original's time: with a heap of goods lying
    /// about it does not think twice.
    pub(super) fn thinks(&self, g: &Game, player: u8, pa: &PlayerAi) -> u32 {
        let usual = pa.skill_if_sturdy(g).think as u32;
        let heap = pa.together(g) > 1 && self.unused(g, player, pa).iter().all(|n| *n >= HEAP);
        if heap { usual / 2 } else { usual }
    }

    /// Boards and stones a building takes.
    fn cost(g: &Game, player: u8, btype: u16) -> [i32; 2] {
        info(g, g.tribe_of(player), btype).map_or([0; 2], |i| [i.boards, i.stone])
    }

    /// The unused boards and stones are enough for so many buildings of a type.
    fn enough_for(&self, g: &Game, player: u8, pa: &PlayerAi, btype: u16) -> usize {
        let each = self.unused(g, player, pa).into_iter().zip(Self::cost(g, player, btype));
        each.map(|(n, cost)| (n / cost.max(1)).max(0) as usize).min().unwrap_or(0)
    }

    /// One building of a type has a place: so many more like it are put down with it, beside the
    /// search for the next one, since a big town has goods and builders for several at once.
    pub(super) fn more_like_it(&self, g: &Game, player: u8, pa: &PlayerAi, btype: u16) -> usize {
        let at_once = pa.together(g);
        if at_once < 2 || self.alert != 0 || begins(pa) {
            return 0;
        }
        let there = self.count_all(pa, btype);
        let wanted = if HOMES.contains(&btype) {
            (pa.skill().homes.max(0) as usize).saturating_sub(self.homes_underway(pa))
        } else {
            let told = pa.steer.iter().flat_map(|s| &s.wants).filter(|w| w.0 == btype).map(|w| usize::from(w.1)).max().unwrap_or(0);
            // (what the next step but one wants)
            let steps = self.steps(g, pa, g.tribe_of(player)).filter_map(|town| town.iter().find(|k| k.0 == btype).map(|k| k.1));
            let grown = steps.skip_while(|n| *n <= there).take(2).last().unwrap_or(0);
            told.max(grown).saturating_sub(there)
        };
        let limits = [
            at_once,
            Self::work_for(pa, btype, at_once),
            Self::food_for(pa, btype, at_once),
            Self::hands_left(g, player, pa, btype).max(0) as usize,
            self.enough_for(g, player, pa, btype),
            super::steer::most_sites(g, pa).saturating_sub(pa.census.sites() + self.unplaced()),
        ];
        limits.into_iter().fold(wanted, usize::min).saturating_sub(1)
    }

    /// Next to which buildings a building of a kind belongs, the best first.
    pub(super) fn beside(tribe: u8, btype: u16) -> Vec<u16> {
        let (drink, brewery) = super::eco::drink(tribe);
        let of: &[u16] = match btype {
            b::FORESTER | b::SAWMILL => &[b::WOODCUTTER],
            b::MILL | b::RANCH => &[b::GRAINFARM],
            b::BAKERY => &[b::MILL],
            b::SLAUGHTER => &[b::RANCH],
            b::WATERWORKS => &[b::BAKERY, b::RANCH, b::GRAINFARM],
            b::SMELTIRON | b::SMELTGOLD => &[b::COALMINE],
            b::WEAPONSMITH | b::TOOLSMITH => &[b::SMELTIRON],
            b::BARRACKS => &[b::WEAPONSMITH],
            b::RES_BIG => &[b::SAWMILL],
            b::SMALLTEMPLE => &[brewery],
            b::BIGTEMPLE => &[b::SMALLTEMPLE, brewery],
            building::VEHICLEHALL => &[b::WEAPONSMITH, b::SMELTIRON],
            b::AMMOMAKER => &[building::VEHICLEHALL, b::COALMINE],
            building::LABORATORY => &[b::SULFURMINE, b::COALMINE],
            building::HEALERHUT => &[b::BARRACKS],
            // where it brews (a brewery next to its farm)
            t if t == brewery => return super::eco::chain(drink, tribe)[..1].to_vec(),
            _ => return vec![btype],
        };
        of.to_vec()
    }
}
