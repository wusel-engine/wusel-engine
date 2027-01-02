// SPDX-License-Identifier: GPL-3.0-or-later

//! The stones: how many the stonecutters are going to bring, when one more is needed, and what he is
//! worth at a place. RobS4's rule: boards are never to lie about, stones may; so the next stonecutter
//! comes before the stones a minute fall below what the boards need.

use serde::{Deserialize, Serialize};
use crate::SECOND;
use crate::order::b;
use crate::rocks::{self, Cutter, P, Pick, Times};
use crate::view::View;
use wusel_game::game::Game;
use wusel_game::grid::Pos;
use wusel_game::ids::good;
use wusel_game::nature::Search;

/// From the order until he goes for the first stone, about.
const BUILDING: u32 = 120 * SECOND;
/// Heaps farther away from him than this do not matter to anybody.
const NEAR: i32 = 45;

#[derive(Default, Serialize, Deserialize)]
pub struct Quarry {
    pub made: u32,
    heaps: Vec<(P, u8)>,
    there: Vec<Cutter>,
    /// The heaps that lie on land nobody has.
    wild: Vec<(P, u8)>,
}

/// A field of rocks outside of its land.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Beyond {
    pub at: Pos,
    /// So many towers lead there.
    pub towers: u32,
    /// More stones a minute with three stonecutters there, as an average over the twenty minutes from now.
    pub rate: f64,
}

impl Quarry {
    pub fn of(g: &Game, v: &View) -> Quarry {
        let world = &g.world;
        let heap = |i: usize| g.stands_at(i) >> 4 == 6;
        let (mut heaps, mut wild) = (Vec::new(), Vec::new());
        for i in (0..world.owner.len()).filter(|i| heap(*i)) {
            let p = world.pos(i);
            if world.owner[i] == 0 {
                wild.push(((p.x, p.y), (g.stands_at(i) & 15).max(1)));
            }
            // (he stands beside it; where only another heap is in the way, that one is gone some day)
            let beside = p.offset(rocks::WORK.0, rocks::WORK.1);
            let hidden = || world.inside(beside) && world.owner_at(beside) == v.player && blocked_by_heap(g, beside);
            if g.search_target_ok(Search::Stone, p, v.eco) || hidden() {
                heaps.push(((p.x, p.y), (g.stands_at(i) & 15).max(1)));
            }
        }
        let there = v.houses.iter().filter(|h| h.btype == b::STONECUTTER).map(|h| {
            let area = g.entities.building(h.id).map_or((0, 0), |x| x.work_center);
            Cutter { at: (h.pos.x, h.pos.y), area, from: if h.manned { 0 } else if h.built { 20 * SECOND } else { BUILDING }, follow: true }
        });
        Quarry { made: g.tick, heaps, there: there.collect(), wild }
    }

    fn near(&self, at: &[P]) -> Vec<(P, u8)> {
        self.heaps.iter().filter(|h| at.iter().any(|p| rocks::dist(*p, h.0) <= NEAR)).copied().collect()
    }

    /// Stones a minute between these two minutes from now.
    pub fn rate(&self, from: u32, to: u32) -> f64 {
        if self.there.is_empty() {
            return 0.;
        }
        let at: Vec<P> = self.there.iter().map(|c| c.at).collect();
        let all = rocks::replay(&self.near(&at), &self.there, &Times::default(), Pick::Game, f64::from(to) * rocks::MINUTE);
        let n = rocks::sums(&all, None, &[f64::from(from), f64::from(to)]);
        (n[1] - n[0]) as f64 / f64::from(to - from)
    }

    /// RobS4, 2 January: where the rocks of its own land give no more, the field outside that adds most to the stones a
    /// minute, by the same reckoning, as far as one or two towers lead there.
    pub fn beyond(&self, near: impl Fn(Pos) -> i32, reach: i32, but: &[Pos]) -> Option<Beyond> {
        const SQUARE: i32 = 10;
        let mut fields = std::collections::BTreeMap::<(i32, i32), (i32, i32, i32, i32)>::new();
        for ((x, y), stones) in &self.wild {
            let f = fields.entry((y / SQUARE, x / SQUARE)).or_default();
            *f = (f.0 + x, f.1 + y, f.2 + 1, f.3 + i32::from(*stones));
        }
        let mut fields: Vec<(i32, Pos, u32)> = fields.values().filter_map(|f| {
            let at = Pos::new(f.0 / f.2, f.1 / f.2);
            let towers = match near(at) { d if d <= reach - 7 => 1, d if d <= 2 * (reach - 7) => 2, _ => return None };
            let all: i32 = self.wild.iter().filter(|h| rocks::dist(h.0, (at.x, at.y)) <= 15).map(|h| i32::from(h.1)).sum();
            (all >= 60 && !but.iter().any(|q| q.dist(at) < 20)).then_some((all / towers as i32, at, towers))
        }).collect();
        fields.sort_unstable_by_key(|x| (-x.0, x.1.y, x.1.x));
        // (the towers take three minutes each)
        fields.into_iter().take(6).map(|(_, at, towers)| {
            let men = [(4, 4), (-4, 4), (8, 0), (0, 8), (-8, 0)].into_iter().take(3).map(|d| Cutter { at: (at.x + d.0, at.y + d.1), area: (0, 0), from: BUILDING + towers * 180 * SECOND, follow: true }).collect::<Vec<_>>();
            let heaps: Vec<(P, u8)> = self.wild.iter().filter(|h| rocks::dist(h.0, (at.x, at.y)) <= NEAR).copied().collect();
            let got = rocks::replay(&heaps, &men, &Times::default(), Pick::Game, 20. * rocks::MINUTE).iter().filter(|s| s.done <= 20. * rocks::MINUTE).count();
            Beyond { at, towers, rate: got as f64 / 20. }
        }).max_by(|x, y| (x.rate / f64::from(x.towers + 2)).total_cmp(&(y.rate / f64::from(y.towers + 2))))
    }

    /// The stonecutters who bring hardly a stone in the next ten minutes, by where their huts stand.
    pub fn idle(&self) -> Vec<Pos> {
        let all = rocks::replay(&self.heaps, &self.there, &Times::default(), Pick::Game, 10. * rocks::MINUTE);
        let brings = |k: usize| all.iter().filter(|s| s.who == k).count() as i32;
        self.there.iter().enumerate().filter(|(k, c)| c.from == 0 && brings(*k) <= 4).map(|(_, c)| Pos::new(c.at.0, c.at.1)).collect()
    }

    /// How many more stones there are until these minutes with one more stonecutter at `p`.
    pub fn gain(&self, p: Pos, minutes: u32) -> i32 {
        let new = Cutter { at: (p.x, p.y), area: (0, 0), from: BUILDING, follow: true };
        let mates: Vec<Cutter> = self.there.iter().filter(|c| rocks::dist(c.at, new.at) <= 2 * NEAR).copied().collect();
        rocks::gain(&self.near(&[new.at]), &mates, new, f64::from(minutes))
    }

    /// The stones a minute the town is going to use up: about as many as boards, and those come from the
    /// trees of its woodcutters.
    pub fn need(v: &View) -> f64 {
        let cutters = v.count(b::WOODCUTTER).min(3 * v.count(b::SAWMILL)) as f64;
        cutters * 1.4
    }

    /// The stones a minute that will be lacking between these two minutes from now, with all that lies there used up by then.
    pub fn lacking(&self, v: &View, from: u32, to: u32) -> f64 {
        let store = f64::from((v.has(good::STONE) as i32 - 10).max(0)) / f64::from(to);
        Quarry::need(v) - self.rate(from, to) - store - v.count(b::STONEMINE) as f64 * 2.5
    }

    /// Whether the next stonecutter should be ordered now.
    pub fn short(&self, v: &View) -> bool {
        let store = f64::from((v.has(good::STONE) as i32 - 10).max(0)) / 8.;
        let mines = v.built(b::STONEMINE) as f64;
        self.rate(3, 7) + store + mines < Quarry::need(v)
    }
}

fn blocked_by_heap(g: &Game, p: Pos) -> bool {
    (-2..=2).flat_map(|y| (-2..=2).map(move |x| p.offset(x, y))).any(|q| g.world.inside(q) && g.stands_at(g.world.idx(q)) >> 4 == 6)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn field(x: i32, y: i32) -> impl Iterator<Item = (P, u8)> {
        (0..16).map(move |i| ((x + i % 4 * 2, y + i / 4 * 2), 10))
    }

    /// Of two fields alike the one a single tower gets to, and none where enough towers went already or that is too far away.
    #[test]
    fn the_nearer_field_of_rocks_is_worth_a_tower() {
        let quarry = Quarry { wild: field(40, 100).chain(field(140, 100)).collect(), ..Quarry::default() };
        let near = |p: Pos| p.x - 20;
        let first = quarry.beyond(near, 77, &[]).unwrap();
        assert!(first.at.x < 60 && first.towers == 1 && first.rate > 1., "{first:?}");
        let next = quarry.beyond(near, 77, &[first.at]).unwrap();
        assert!(next.at.x > 120 && next.towers == 2, "{next:?}");
        assert!(quarry.beyond(near, 40, &[first.at]).is_none());
    }

    /// Without any stones in reach he only holds a pickaxe.
    #[test]
    fn who_has_no_stones_left_is_idle() {
        let cutter = |x: i32| Cutter { at: (x, 50), area: (0, 0), from: 0, follow: true };
        let quarry = Quarry { heaps: field(50, 50).collect(), there: vec![cutter(45), cutter(300)], ..Quarry::default() };
        assert_eq!(quarry.idle(), [Pos::new(300, 50)]);
    }
}
