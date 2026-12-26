//! What a sturdy computer player ([`PlayerAi::sturdy`]) builds when it has all it asked for: its
//! economy goes on growing, everything in proportion, as long as boards and stones are left over.
//! The original's has a fixed number of everything. From then on its stores are full, its people
//! stand about, and nothing happens in its town for the rest of the match.

use super::desk::Desk;
use super::eco::{EcoAi, b, prod};
use super::steer::{SCARCE, begins, dial};
use super::{PlayerAi, info};
use crate::game::{Command, Game};
use crate::ids::{building, good};

/// A big economy, in the order in which a tenth of it is built after the other.
const BIG: [(u16, usize); 20] = [
    (b::WOODCUTTER, 14),
    (b::FORESTER, 14),
    (b::SAWMILL, 7),
    (b::RES_BIG, 8),
    (b::STONEMINE, 4),
    (b::GRAINFARM, 12),
    (b::WATERWORKS, 8),
    (b::MILL, 5),
    (b::BAKERY, 9),
    (b::FISHER, 5),
    (b::RANCH, 5),
    (b::SLAUGHTER, 4),
    (b::COALMINE, 15),
    (b::IRONMINE, 5),
    (b::SMELTIRON, 10),
    (b::TOOLSMITH, 1),
    (b::WEAPONSMITH, 10),
    (b::BARRACKS, 3),
    (b::GOLDMINE, 20),
    (b::SMELTGOLD, 20),
];
/// It grows in so many steps.
const STEPS: usize = 10;
/// Boards and stones that have to be left for every building that is planned or begun, besides
/// what is little ([`SCARCE`]).
const FOR_EACH: u32 = 4;

/// So many buildings of a kind make a step of an economy of `size` percent.
fn share(all: usize, size: usize, step: usize) -> usize {
    (all * size * step).div_ceil(100 * STEPS)
}

impl PlayerAi {
    /// How big its economy shall become, in percent of [`BIG`]. 0: it has what was asked for, and
    /// that is all.
    pub(super) fn grows_to(&self, g: &Game) -> usize {
        if !self.sturdy(g) {
            return 0;
        }
        (self.skill().economy * self.dial(dial::GROWTH).unwrap_or(100) / 100).max(0) as usize
    }
}

impl EcoAi {
    /// The next building of an economy that goes on growing, if there is something left for it.
    pub(super) fn next_to_grow(&self, g: &mut Desk, player: u8, pa: &PlayerAi) -> Option<u16> {
        let size = pa.grows_to(g);
        if size == 0 || begins(pa) || self.alert != 0 {
            return None;
        }
        let open = (pa.census.sites() + self.unplaced()) as u32;
        if [good::BOARD, good::STONE].iter().any(|k| pa.census.stock(*k) < SCARCE + FOR_EACH * (open + 1)) {
            return None;
        }
        let tribe = g.tribe_of(player);
        let fits = |t: u16| {
            info(g, tribe, t).is_some() && !self.no_place.iter().any(|x| x.0 == t) && Self::prerequisite(pa, t) && !Self::lacks_work(pa, t) && !Self::lacks_food(pa, t)
        };
        let kinds: Vec<(u16, usize)> = BIG.into_iter().filter(|k| fits(k.0)).collect();
        let mut tools = Vec::new();
        let next = (1..=STEPS).flat_map(|step| kinds.iter().map(move |&(t, n)| (t, share(n, size, step)))).find(|&(t, n)| {
            if self.count_all(pa, t) >= n {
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Every step wants a little more of something, never less of anything, and the last one all.
    #[test]
    fn it_grows_in_steps() {
        for size in [1, 30, 60, 100, 160] {
            let all = |step| -> Vec<usize> { BIG.iter().map(|k| share(k.1, size, step)).collect() };
            assert!(all(1).iter().all(|n| *n > 0), "one of each at first");
            for step in 2..=STEPS {
                assert!(all(step).iter().zip(all(step - 1)).all(|(now, before)| *now >= before));
            }
            assert!(BIG.iter().zip(all(STEPS)).all(|(k, n)| n == (k.1 * size).div_ceil(100)));
        }
    }
}
