//! Goods that are short are red: what a building site still waits for (as in the original), and what
//! the house below the pointer costs on the pages for building (option `missing_goods`). With the
//! option there is a mark beside the red number too, for whoever does not see its colour.

use super::Ui;
use wusel_game::entity::{Id, Site};
use wusel_game::game::Game;
use wusel_game::ids::good;

/// What houses are built of, in the order of their costs.
pub(super) const MATERIAL: [u8; 3] = [good::BOARD, good::STONE, good::GOLDBAR];

/// The red letters like the white ones of a site's numbers, and larger ones than those of the costs.
const ON_SITE: u8 = 18;
const IN_COSTS: u8 = 13;

fn marked() -> bool {
    crate::options::on("missing_goods")
}

fn number(n: u32) -> String {
    if marked() { format!("{n}!") } else { n.to_string() }
}

/// What site `id` still waits for of each material; and whether its own part of the land has less
/// than that. (What is on its way to the site is not lying there, but it is not short.)
pub(super) fn waits_for(g: &Game, id: Id, site: &Site) -> [(u32, bool); 3] {
    let (owner, eco) = (g.entities.get(id).map_or(0, |e| e.owner), g.entity_eco(id));
    std::array::from_fn(|m| {
        let (here, coming) = g.entities.pile(site.piles[m]).map_or((0, 0), |p| (p.amount, p.coming));
        let missing = u32::from(site.cost[m]).saturating_sub(u32::from(site.consumed[m]) + u32::from(here));
        let to_find = missing.saturating_sub(coming.into());
        (missing, to_find > 0 && g.free_stock(owner, eco, MATERIAL[m]) < to_find)
    })
}

/// A number on a site's page, and its letters if they are not the usual ones.
pub(super) fn on_site(missing: u32, short: bool) -> (String, Option<u8>) {
    if short { (number(missing), Some(ON_SITE)) } else { (missing.to_string(), None) }
}

impl Ui {
    /// The costs on a page for building: red is what `player` does not have, on all of the land or,
    /// if the page counts only one part of it, there.
    pub(super) fn show_costs(&mut self, g: &Game, player: u8, page: usize, labels: [u16; 3], cost: [u32; 3], part: Option<u32>) {
        for ((id, n), good) in labels.into_iter().zip(cost).zip(MATERIAL) {
            let stock = || part.map_or_else(|| g.free_goods(player, good), |eco| g.free_stock(player, eco, good));
            let short = n > 0 && marked() && stock() < n;
            self.set_text(page, id, if short { number(n) } else { n.to_string() });
            if let Some(label) = self.ctl(page, id) {
                label.font = short.then_some(IN_COSTS);
            }
        }
    }
}
