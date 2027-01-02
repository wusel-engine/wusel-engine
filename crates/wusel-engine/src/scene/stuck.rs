// SPDX-License-Identifier: GPL-3.0-or-later

//! Own building sites of Settlers IV on which nothing has happened for five minutes: a message
//! says so and leads there (option `message_kinds`). The original has a switch for such messages,
//! but never sends one.

use std::collections::HashMap;

use crate::ui::news::{About, Spot};
use wusel_game::entity::{Id, Kind, Site};
use wusel_game::game::{Game, TICKS_PER_SECOND};
use wusel_game::grid::Pos;
use wusel_game::ids::good;

/// They are looked at so often, and so long nothing may happen.
const LOOK: u32 = 5 * TICKS_PER_SECOND;
const LONG: u32 = 5 * 60 * TICKS_PER_SECOND;

/// Boards, stone, gold.
const GOODS: [u8; 3] = [good::BOARD, good::STONE, good::GOLDBAR];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Why {
    /// This good is not there, and none is on its way.
    Missing(u8),
    /// No digger or builder is there.
    Nobody,
    Unknown,
}

/// How far a site is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Work {
    stage: u8,
    to_level: u32,
    done: u32,
    consumed: [u8; 3],
}

impl Work {
    pub fn of(site: &Site) -> Self {
        Self { stage: site.stage, to_level: site.level_left, done: site.work_done, consumed: site.consumed }
    }
}

/// What changes as long as somebody works on a site: that, and what lies there.
type State = (Work, [u8; 3]);

/// A site that has stood still for long enough.
pub struct Stuck {
    pub at: Pos,
    /// Its id, and what tells it from a later one with the same.
    pub house: (Id, u32),
    pub why: Why,
    pub work: Work,
}

struct Seen {
    uid: u32,
    state: State,
    since: u32,
    told: bool,
}

#[derive(Default)]
pub struct Sites {
    seen: HashMap<Id, Seen>,
    looked: u32,
}

fn why(site: &Site, here: [u8; 3], coming: [u8; 3]) -> Why {
    let level = site.level_left == 0;
    if !level && site.diggers.is_empty() {
        return Why::Nobody;
    }
    let missing = (0..3).find(|&m| site.cost[m] > site.consumed[m] + here[m] && here[m] == 0 && coming[m] == 0);
    match missing {
        Some(m) if level => Why::Missing(GOODS[m]),
        _ if level && site.builders.is_empty() => Why::Nobody,
        _ => Why::Unknown,
    }
}

impl Sites {
    /// The sites of `player` that have stood still for long enough by now, once each until
    /// something happens there.
    pub fn look(&mut self, g: &Game, player: u8) -> Vec<Stuck> {
        // (a match can be wound back)
        if (self.looked..self.looked + LOOK).contains(&g.tick) && self.looked > 0 {
            return Vec::new();
        }
        self.looked = g.tick;
        let (mut stuck, mut seen) = (Vec::new(), HashMap::new());
        for e in g.entities.iter().filter(|e| e.alive && e.owner == player) {
            let Kind::Building(b) = &e.kind else { continue };
            // (one that shall only be levelled waits for its player)
            let Some(site) = b.site.as_ref().filter(|s| b.working && !(s.only_level && s.level_left == 0)) else { continue };
            let pile = |of: fn(&wusel_game::entity::Pile) -> u8| site.piles.map(|p| g.entities.pile(p).map_or(0, of));
            let here = pile(|p| p.amount);
            let work = Work::of(site);
            let state = (work, here);
            let before = self.seen.remove(&e.id).filter(|s| s.uid == e.uid && s.state == state && s.since <= g.tick);
            let mut now = before.unwrap_or(Seen { uid: e.uid, state, since: g.tick, told: false });
            if !now.told && g.tick - now.since >= LONG {
                now.told = true;
                stuck.push(Stuck { at: e.pos, house: (e.id, e.uid), why: why(site, here, pile(|p| p.coming)), work });
            }
            seen.insert(e.id, now);
        }
        self.seen = seen;
        stuck
    }
}

impl super::Scene {
    /// Tells the player about them.
    pub(super) fn tell_stuck_sites(&mut self) {
        if !crate::options::on("message_kinds") || self.viewer() != Some(self.player) {
            return;
        }
        let tick = self.session.game().tick;
        for Stuck { at, house, why, work } in self.stuck.look(self.session.game(), self.player) {
            let text = match why {
                Why::Missing(good) => tr!("ui-site-missing", good = &self.ui.name_of_good(good)),
                Why::Nobody => tr!("ui-site-nobody"),
                Why::Unknown => tr!("ui-site-still"),
            };
            if crate::warnings::Wishes::now().lets(crate::warnings::kind::SITE) {
                let spot = Spot { at, house: Some(house), what: About::Site(work), tick };
                self.ui.push_kind(text, crate::warnings::kind::SITE, spot);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn site() -> Site {
        Site {
            stage: 5, dig: Vec::new(), level_total: 0, level_left: 0, max_diggers: 1, diggers: Vec::new(), builders: vec![(0, 7)],
            work_total: 100, work_done: 10, consumed: [1, 0, 0], cost: [3, 2, 0], piles: [1, 2, 0], digger_came: true,
            only_level: false,
        }
    }

    #[test]
    fn what_a_site_lacks() {
        assert_eq!(why(&site(), [0, 1, 0], [0, 0, 0]), Why::Missing(good::BOARD));
        assert_eq!(why(&site(), [2, 0, 0], [0, 0, 0]), Why::Missing(good::STONE));
        // (it will come)
        assert_eq!(why(&site(), [2, 0, 0], [0, 2, 0]), Why::Unknown);
        let alone = Site { builders: Vec::new(), ..site() };
        assert_eq!(why(&alone, [2, 2, 0], [0; 3]), Why::Nobody);
        let uneven = Site { level_left: 4, ..site() };
        assert_eq!(why(&uneven, [0; 3], [0; 3]), Why::Nobody);
        assert_eq!(why(&Site { diggers: vec![3], ..uneven }, [0; 3], [0; 3]), Why::Unknown);
    }
}
