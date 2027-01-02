//! Goods that are short are red: what a building site still waits for (as in the original), and what
//! the house below the pointer costs on the pages for building (option `missing_goods`). With the
//! option there is a mark beside the red number too, for whoever does not see its colour.

use super::Ui;
use std::collections::BTreeMap;
use wusel_game::entity::{Id, Kind, Site};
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
/// than that. (What is on its way to the site is not lying there, but it is not short.) Where the number of those
/// that lie there says how many are coming ([`Ui::show_on_the_way`]) these are not named a second time: it is what
/// nobody is bringing yet.
pub(super) fn waits_for(g: &Game, id: Id, site: &Site) -> [(u32, bool); 3] {
    let (owner, eco) = (g.entities.get(id).map_or(0, |e| e.owner), g.entity_eco(id));
    std::array::from_fn(|m| {
        let [missing, to_find] = lacks(g, site, m);
        let named = if super::reasons::names_the_way() { to_find } else { missing };
        (named, to_find > 0 && g.free_stock(owner, eco, MATERIAL[m]) < to_find)
    })
}

/// What of its material `m` a site has not got, and what of that nobody is bringing yet.
fn lacks(g: &Game, site: &Site, m: usize) -> [u32; 2] {
    let (here, coming) = g.entities.pile(site.piles[m]).map_or((0, 0), |p| (p.amount, p.coming));
    let missing = u32::from(site.cost[m]).saturating_sub(u32::from(site.consumed[m]) + u32::from(here));
    [missing, missing.saturating_sub(coming.into())]
}

/// What `player` has left of a good, or how much of it is missing (less than nothing): what lies free,
/// without what carriers are fetching, less what building sites still have to be brought. Each part
/// of the land has to do with its own; if one of them lacks something, that is what counts. (A site
/// that was stopped or is only levelled asks for nothing; whoever works up a good always asks for more of
/// it, and that is no lack.)
pub(super) fn left_of(g: &Game, player: u8, good: u8) -> i64 {
    let free = g.free_goods(player, good);
    let mut asked: BTreeMap<u32, u32> = BTreeMap::new();
    if let Some(m) = MATERIAL.iter().position(|&x| x == good) {
        for e in g.entities.of(player).filter(|e| e.alive && e.owner == player) {
            let Kind::Building(b) = &e.kind else { continue };
            if let Some(site) = b.site.as_ref().filter(|s| b.working && !s.only_level) {
                *asked.entry(g.entity_eco(e.id)).or_default() += lacks(g, site, m)[1];
            }
        }
    }
    let parts: Vec<[u32; 2]> = asked.into_iter().filter(|a| a.1 > 0).map(|(eco, asked)| [g.free_stock(player, eco, good), asked]).collect();
    balance(free, &parts)
}

/// `free`: on all of the land. `parts`: what is free in a part of it, and what is asked for there.
fn balance(free: u32, parts: &[[u32; 2]]) -> i64 {
    let missing: u32 = parts.iter().map(|[free, asked]| asked.saturating_sub(*free)).sum();
    let given: u32 = parts.iter().map(|[free, asked]| *asked.min(free)).sum();
    if missing > 0 { -i64::from(missing) } else { i64::from(free.saturating_sub(given)) }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_left_or_missing() {
        assert_eq!(balance(4, &[]), 4);
        assert_eq!(balance(12, &[[12, 8]]), 4);
        assert_eq!(balance(8, &[[8, 8]]), 0);
        assert_eq!(balance(4, &[[4, 8]]), -4);
        assert_eq!(balance(0, &[]), 0);
        // four lie on an island where nobody builds, and four are missing on the other one
        assert_eq!(balance(4, &[[0, 4]]), -4);
        assert_eq!(balance(10, &[[6, 2], [1, 3]]), -2);
        assert_eq!(balance(10, &[[6, 2], [4, 3]]), 5);
    }
}
