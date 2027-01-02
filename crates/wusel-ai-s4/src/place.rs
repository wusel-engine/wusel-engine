// SPDX-License-Identifier: GPL-3.0-or-later

//! Where a building stands best. The land is looked at in squares first, which is quick; only the
//! best places are asked for in earnest.

use serde::{Deserialize, Serialize};
use crate::groups::Groups;
use crate::fishing;
use crate::ground;
use crate::grove;
use crate::plan::{self, Plan};
use crate::order::b;
use crate::quarry::Quarry;
use crate::view::View;
use wusel_game::game::Game;
use wusel_game::grid::{Pos, Spiral};
use wusel_game::ids::good;
use wusel_game::nature::Search;

/// Edge of a square, in fields.
const SQUARE: i32 = 8;
/// Places that are compared in earnest.
const FINALISTS: usize = 14;
/// Places that are tried before it gives up.
const TRIES: usize = 900;

/// What lies on the land, square by square.
#[derive(Default, Serialize, Deserialize)]
pub struct Land {
    w: i32,
    h: i32,
    pub made: u32,
    /// Stones on its own land.
    pub own_rocks: i32,
    /// Coal, iron and gold in the mountains on its own land.
    pub own_ore: [i32; 3],
    /// The middles of the squares that are its own.
    own: Vec<Pos>,
    trees: Vec<i32>,
    /// Trees and stones outside its own land.
    new_trees: Vec<i32>,
    new_rocks: Vec<i32>,
    rocks: Vec<i32>,
    river: Vec<i32>,
    fish: Vec<i32>,
    /// Coal, iron, gold, sulphur, stone in the mountain.
    ore: [Vec<i32>; 5],
    /// Land that one can live on and nobody has, and that of others.
    free: Vec<i32>,
    others: Vec<i32>,
    /// Goals no tower brings its border nearer to: for the pioneers.
    pub blocked: Vec<Pos>,
    /// Where its towers stood, those that are gone again as well.
    pub stood: Vec<Pos>,
}

/// The kind of ore a mine digs for, as the map names it.
fn ore_of(btype: u16) -> Option<usize> {
    match btype {
        b::COALMINE => Some(0),
        b::IRONMINE => Some(1),
        b::GOLDMINE => Some(2),
        b::STONEMINE => Some(4),
        _ => None,
    }
}

/// The bank of the river away from the wood of the start is kept free for waterworks and fishers.
/// Stonecutters may stand on both sides: where they work the rocks go away, and there is room again.
#[derive(Default, Serialize, Deserialize)]
pub struct Shore {
    /// The middle of the wood at the start.
    wood: Option<(i32, i32)>,
    /// The middle of the big wood the forestry is to grow in, which may lie farther off.
    pub main: Option<Pos>,
    river: Vec<Pos>,
    /// For each field, how much of the ground around it is the wood that stood there at the start, in percent.
    forest: Vec<u8>,
    width: i32,
}

/// The wood reaches so many fields around each of its trees.
const TREE: i32 = 3;
/// Half the side of the piece of ground that is looked at around a field.
const GROUND: i32 = 7;

/// How much of the ground around each field is wood, in percent.
fn forest(g: &Game) -> Vec<u8> {
    let (w, h) = (g.world.w, g.world.h);
    // (how often each field lies near a tree, then sums from the corner, so that any square is quick)
    let sums = |of: &dyn Fn(i32, i32) -> i32| {
        let mut sum = vec![0i32; ((w + 1) * (h + 1)) as usize];
        for y in 0..h {
            for x in 0..w {
                let at = |x: i32, y: i32| (y * (w + 1) + x) as usize;
                sum[at(x + 1, y + 1)] = of(x, y) + sum[at(x, y + 1)] + sum[at(x + 1, y)] - sum[at(x, y)];
            }
        }
        sum
    };
    let square = |sum: &[i32], x: i32, y: i32, r: i32| {
        let (l, t, r, b) = ((x - r).max(0), (y - r).max(0), (x + r + 1).min(w), (y + r + 1).min(h));
        let at = |x: i32, y: i32| sum[(y * (w + 1) + x) as usize];
        at(r, b) - at(l, b) - at(r, t) + at(l, t)
    };
    let trees = sums(&|x, y| i32::from(g.stands_at(g.world.idx(Pos::new(x, y))) >> 4 == 7));
    let wood = sums(&|x, y| i32::from(square(&trees, x, y, TREE) > 0));
    let all = (2 * GROUND + 1) * (2 * GROUND + 1);
    (0..w * h).map(|i| (square(&wood, i % w, i / w, GROUND) * 100 / all) as u8).collect()
}

impl Shore {
    /// Fields around the start whose river and wood count.
    const REACH: i32 = 60;

    pub fn of(g: &Game, base: Pos) -> Shore {
        let world = &g.world;
        let near = || (0..world.owner.len()).map(|i| (i, world.pos(i))).filter(|x| x.1.dist(base) <= Self::REACH);
        let trees: Vec<Pos> = near().filter(|x| g.stands_at(x.0) >> 4 == 7).map(|x| x.1).collect();
        // (the thickest wood, and rather one near by)
        let thick = |p: &Pos| trees.iter().filter(|q| q.dist(*p) <= 20).count() as i32 * 2 - p.dist(base) * 3;
        let wood = trees.iter().max_by_key(|p| (thick(p), p.y, p.x)).map(|p| (p.x, p.y));
        let forest = forest(g);
        // (most wood within reach of one forestry, and rather one near by)
        let thick: Vec<Pos> = (0..world.owner.len()).filter(|i| forest[*i] >= 60).map(|i| world.pos(i)).filter(|p| p.x % 4 == 0 && p.y % 4 == 0 && p.dist(base) <= 110).collect();
        let good = |p: &Pos| thick.iter().filter(|q| q.dist(*p) <= 30).count() as i32 * 4 - (p.dist(base) - 30).max(0) * 4;
        let main = thick.iter().max_by_key(|p| (good(p), p.y, p.x)).copied();
        Shore { wood, main, forest, width: world.w, river: near().filter(|x| world.ground[x.0] >> 4 == 6).map(|x| x.1).collect() }
    }

    /// How much of the ground before the door of a house at `p` was wood at the start, in percent.
    pub fn in_forest(&self, p: Pos) -> i32 {
        let door = p.offset(1, 2);
        // (a hut may stand at the edge, as long as the wood begins right before its door)
        let near = [(0, 0), (4, 0), (-4, 0), (0, 5), (4, 5), (-4, 5), (0, 9)];
        near.iter().map(|d| self.forest_at(door.offset(d.0, d.1))).max().unwrap_or(0)
    }

    pub fn forest_at(&self, p: Pos) -> i32 {
        let there = p.x >= 0 && p.x < self.width && p.y >= 0;
        if there { self.forest.get((p.y * self.width + p.x) as usize).map_or(0, |n| i32::from(*n)) } else { 0 }
    }

    /// How far a place is from the part of the land that is for wood: around the wood of the start and
    /// whoever works in it already.
    pub fn from_wood(&self, v: &View, p: Pos) -> i32 {
        let theirs = v.houses.iter().filter(|h| matches!(h.btype, b::WOODCUTTER | b::FORESTER)).map(|h| h.pos);
        theirs.chain(self.wood.map(|w| Pos::new(w.0, w.1))).map(|q| q.dist(p)).min().unwrap_or(0)
    }

    fn nearest(&self, p: Pos) -> Option<Pos> {
        self.river.iter().min_by_key(|q| q.dist(p)).copied()
    }

    /// The bank on the side away from the wood.
    pub fn keeps_free(&self, p: Pos) -> bool {
        self.across(p) && self.nearest(p).is_some_and(|q| q.dist(p) <= 8)
    }

    /// The fields that may be kept free along the river.
    pub fn bank(&self) -> std::collections::BTreeSet<Pos> {
        let near = |q: &Pos| Spiral::get().up_to(8 + 3).iter().map(|e| q.offset(e.dx.into(), e.dy.into())).collect::<Vec<_>>();
        self.river.iter().flat_map(near).collect()
    }

    /// How far an area of the wood reaches over the river, in fields.
    pub fn over(&self, middle: Pos, radius: i32) -> i32 {
        let Some(q) = self.nearest(middle) else { return 0 };
        if self.across(middle) { radius + q.dist(middle) } else { (radius - q.dist(middle)).max(0) }
    }

    /// Beyond the river, seen from the wood: no new wood is grown there.
    pub fn across(&self, p: Pos) -> bool {

        let Some(wood) = self.wood else { return false };
        let Some(q) = self.nearest(p).filter(|q| q.dist(p) <= Self::REACH / 2) else { return false };
        let away = |to: (i32, i32)| (to.0 - q.x, to.1 - q.y);
        let (a, b) = (away((p.x, p.y)), away(wood));
        a.0 * b.0 + a.1 * b.1 < 0
    }
}

impl Land {
    pub fn of(g: &Game, player: u8) -> Land {
        let world = &g.world;
        let (w, h) = ((world.w + SQUARE - 1) / SQUARE, (world.h + SQUARE - 1) / SQUARE);
        let none = || vec![0; (w * h) as usize];
        let ore = std::array::from_fn(|_| none());
        let mut l = Land { w, h, made: g.tick, blocked: Vec::new(), stood: Vec::new(), own_rocks: 0, own_ore: [0; 3], own: Vec::new(), trees: none(), new_trees: none(), new_rocks: none(), rocks: none(), river: none(), fish: none(), ore, free: none(), others: none() };
        for i in 0..world.owner.len() {
            let p = world.pos(i);
            let s = (p.y / SQUARE * w + p.x / SQUARE) as usize;
            let stands = g.stands_at(i);
            match stands >> 4 {
                6 => {
                    let n = i32::from(stands & 15).max(1);
                    l.rocks[s] += n;
                    l.new_rocks[s] += if world.owner[i] == player { 0 } else { n };
                    l.own_rocks += if world.owner[i] == player { n } else { 0 };
                }
                7 => {
                    l.trees[s] += 1;
                    l.new_trees[s] += i32::from(world.owner[i] != player);
                }
                _ => {}
            }
            let (ground, res) = (world.ground[i] >> 4, world.resource[i]);
            match ground {
                6 => l.river[s] += 1,
                2 if (1..=5).contains(&(res >> 4)) => {
                    let (kind, n) = (usize::from(res >> 4) - 1, i32::from(res & 15));
                    l.ore[kind][s] += n;
                    if kind < 3 && world.owner[i] == player {
                        l.own_ore[kind] += n;
                    }
                }
                0 if res >> 4 == 0 => l.fish[s] += i32::from(res & 15),
                _ => {}
            }
            if p.x % SQUARE == SQUARE / 2 && p.y % SQUARE == SQUARE / 2 && world.owner[i] == player {
                l.own.push(p);
            }
            if ground != 0 {
                let owner = world.owner[i];
                l.free[s] += i32::from(owner == 0);
                l.others[s] += i32::from(owner != 0 && owner != player);
            }
        }
        l
    }

    /// The sum over the squares up to `r` away.
    fn around(&self, what: &[i32], p: Pos, r: i32) -> i32 {
        let (x, y) = (p.x / SQUARE, p.y / SQUARE);
        // (a circle on this grid is a hexagon: the two far corners of a square of squares are twice as far away)
        let far = |dx: i32, dy: i32| (dx.abs() + dy.abs() + (dx - dy).abs()) / 2 > r;
        let all = (-r..=r).flat_map(|dy| (-r..=r).map(move |dx| (dx, dy))).filter(|d| !far(d.0, d.1));
        let sum: i32 = all.map(|(dx, dy)| (x + dx, y + dy)).filter(|c| c.0 >= 0 && c.0 < self.w && c.1 >= 0 && c.1 < self.h).map(|c| what[(c.1 * self.w + c.0) as usize]).sum();
        // (as much as on a whole square)
        (i64::from(sum) * i64::from((2 * r + 1) * (2 * r + 1)) / i64::from(3 * r * (r + 1) + 1)) as i32
    }

    /// What a tower brings with its land, the nearest counted most.
    fn gathered(&self, what: &[i32], p: Pos) -> i32 {
        (0..what.len())
            .filter(|i| what[*i] > 0)
            .map(|i| {
                let middle = Pos::new(i as i32 % self.w * SQUARE + SQUARE / 2, i as i32 / self.w * SQUARE + SQUARE / 2);
                what[i] * (40 - (middle.dist(p) - 24).max(0) * 3).max(0) / 40
            })
            .sum()
    }

    /// Free land that a tower with this reach takes in.
    fn won(&self, p: Pos, reach: i32) -> i32 {
        let r = reach / SQUARE + 1;
        let (x, y) = (p.x / SQUARE, p.y / SQUARE);
        let mut n = 0;
        for sy in (y - r).max(0)..=(y + r).min(self.h - 1) {
            for sx in (x - r).max(0)..=(x + r).min(self.w - 1) {
                let middle = Pos::new(sx * SQUARE + SQUARE / 2, sy * SQUARE + SQUARE / 2);
                n += if middle.dist(p) <= reach { self.free[(sy * self.w + sx) as usize] } else { 0 };
            }
        }
        n
    }

    /// Coal, iron and gold that nobody has yet and a tower at `p` would take in.
    fn won_ore(&self, p: Pos, reach: i32) -> i32 {
        let middle = |i: usize| Pos::new(i as i32 % self.w * SQUARE + SQUARE / 2, i as i32 / self.w * SQUARE + SQUARE / 2);
        (0..self.free.len()).filter(|i| self.free[*i] > SQUARE * SQUARE / 2 && middle(*i).dist(p) <= reach).map(|i| self.ore[..3].iter().map(|o| o[i]).sum::<i32>()).sum()
    }

    /// What towers that are still being built are going to take in is not free for the next one.
    pub fn claim(&mut self, g: &Game, v: &View) {
        for t in v.houses.iter().filter(|h| is_tower(h.btype) && !g.mil.towers.get(&h.id).is_some_and(|t| t.occupied)) {
            let reach = g.numbers().territory_reach(t.btype);
            for i in 0..self.free.len() {
                let middle = Pos::new(i as i32 % self.w * SQUARE + SQUARE / 2, i as i32 / self.w * SQUARE + SQUARE / 2);
                if middle.dist(t.pos) <= reach {
                    (self.free[i], self.new_trees[i], self.new_rocks[i]) = (0, 0, 0);
                }
            }
        }
    }

    pub fn trees_near(&self, g: &Game, p: Pos, radius: i32) -> i32 {
        let around = Spiral::get().up_to(radius as usize).iter().map(|e| p.offset(e.dx.into(), e.dy.into()));
        around.filter(|q| g.world.inside(*q) && g.stands_at(g.world.idx(*q)) >> 4 == 7).count() as i32
    }

    /// How far its own land is from there.
    pub fn near_goal(&self, p: Pos) -> i32 {
        self.own.iter().map(|q| q.dist(p)).min().unwrap_or(999)
    }

    /// Where the towers go for this kind of ore: a good piece of mountain nobody has yet, near its own land.
    pub fn goal(&self, kind: usize, base: Pos) -> Option<Pos> {
        self.goal_but(kind, base, &self.blocked)
    }

    /// The same for the pioneers, who get everywhere.
    pub fn any_goal(&self, kind: usize, base: Pos) -> Option<Pos> {
        self.goal_but(kind, base, &[])
    }

    fn goal_but(&self, kind: usize, base: Pos, but: &[Pos]) -> Option<Pos> {
        let middle = |i: usize| Pos::new(i as i32 % self.w * SQUARE + SQUARE / 2, i as i32 / self.w * SQUARE + SQUARE / 2);
        let far = |p: Pos| self.own.iter().map(|q| q.dist(p)).min().unwrap_or(999);
        let good = |i: usize| {
            let p = middle(i);
            // (kind 5: rocks for the stonecutters; a heap has twelve stones)
            let of = if kind == 5 { &self.rocks } else { &self.ore[kind] };
            let (much, one, all) = if kind == 5 { (self.around(of, p, 1) * 8, 6, 200) } else { (self.around(of, p, 1), 60, 150) };
            (!but.iter().any(|q| q.dist(p) < 2 * SQUARE) && of[i] >= one && much >= all && self.free[i] > SQUARE * SQUARE / 2 && p.dist(base) <= 350)
                .then(|| (far(p) * 12 + p.dist(base) * 3 - much.min(1500) / 2, p))
        };
        (0..self.free.len()).filter_map(good).min_by_key(|(s, p)| (*s, p.y, p.x)).map(|x| x.1)
    }

    /// The middles of all squares with coal, iron or gold worth a mine.
    fn mountain(&self) -> Vec<Pos> {
        let middle = |i: usize| Pos::new(i as i32 % self.w * SQUARE + SQUARE / 2, i as i32 / self.w * SQUARE + SQUARE / 2);
        (0..self.free.len()).filter(|i| self.ore[..3].iter().map(|o| o[*i]).sum::<i32>() >= 200).map(middle).collect()
    }

    /// Trees within about 20 fields.
    pub fn trees(&self, p: Pos) -> i32 {
        self.around(&self.trees, p, 2)
    }

    /// The most trees that stand close together where two towers get to.
    pub fn best_wood(&self, base: Pos) -> i32 {
        let middle = |i: usize| Pos::new(i as i32 % self.w * SQUARE + SQUARE / 2, i as i32 / self.w * SQUARE + SQUARE / 2);
        (0..self.trees.len()).map(middle).filter(|p| p.dist(base) <= 80).map(|p| self.around(&self.trees, p, 1)).max().unwrap_or(0)
    }

    pub fn rocks(&self, p: Pos) -> i32 {
        self.around(&self.rocks, p, 2)
    }

    /// The middles of all squares outside its land that have much of what is wished for, kind by kind,
    /// and how much it matters: without coal nothing works.
    fn wished(&self, wish: &Wish) -> Vec<(i32, Vec<Pos>)> {
        let mut all: Vec<(&[i32], i32, i32)> = Vec::new();
        all.extend((0..5).filter(|k| wish.ore[*k]).map(|k| (&self.ore[k][..], 350, [18, 10, 14, 0, 5][k])));
        all.extend(wish.rocks.then_some((&self.rocks[..], 12, if wish.no_rocks { 40 } else { 8 })));
        all.extend(wish.trees.then_some((&self.trees[..], 5, 8)));
        all.extend(wish.river.then_some((&self.river[..], 3, 8)));
        let middle = |i: usize| Pos::new(i as i32 % self.w * SQUARE + SQUARE / 2, i as i32 / self.w * SQUARE + SQUARE / 2);
        let free = |i: &usize| self.free[*i] > SQUARE * SQUARE / 2;
        all.into_iter().map(|(what, least, weight)| (weight, (0..what.len()).filter(free).filter(|i| what[*i] >= least).map(middle).collect())).collect()
    }
}

/// Who stands before the mountain.
const HEAVY: [u16; 6] = [b::SMELTIRON, b::SMELTGOLD, b::WEAPONSMITH, b::TOOLSMITH, b::BARRACKS, b::STORE];

/// Buildings it has much to do with: short ways to them.
fn friends(btype: u16) -> &'static [u16] {
    match btype {
        b::SAWMILL => &[b::WOODCUTTER, b::FORESTER],
        b::MILL => &[b::FARM, b::BAKERY],
        b::BAKERY => &[b::MILL, b::WATERWORKS, b::COALMINE],
        b::RANCH => &[b::FARM, b::WATERWORKS, b::SLAUGHTER],
        b::SLAUGHTER => &[b::RANCH, b::IRONMINE],
        b::SMELTIRON => &[b::COALMINE, b::IRONMINE],
        b::SMELTGOLD => &[b::COALMINE, b::GOLDMINE],
        b::TOOLSMITH | b::WEAPONSMITH => &[b::COALMINE, b::SMELTIRON],
        b::BARRACKS => &[b::WEAPONSMITH, b::SMELTGOLD],
        _ => &[],
    }
}

pub fn is_tower(btype: u16) -> bool {
    matches!(btype, b::SMALL_TOWER | b::BIG_TOWER | b::CASTLE)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gather {
    Trees,
    Rocks,
}

/// What the player still looks for with a new tower: kinds of ore, rocks and trees.
#[derive(Debug, Clone, Copy, Default)]
pub struct Wish {
    /// A tower for the wood or the rocks has to bring some, or the border nearer to them.
    pub strict: bool,
    pub ore: [bool; 5],
    pub rocks: bool,
    /// Nobody brings any stones yet.
    pub no_rocks: bool,
    pub trees: bool,
    /// It is to bring as much as it can of one thing.
    pub gather: Option<Gather>,
    /// So many trees make a good place for one of the first woodcutters.
    pub good_wood: i32,
    /// So many percent of the ground before the door have to be wood of the start.
    pub in_wood: i32,
    pub river: bool,
    /// The way of the towers: straight to this place.
    pub goal: Option<Pos>,
    /// It has to bring the border nearer to the goal.
    pub nearer: bool,
}

/// How much of what is around a place is taken already, in percent: a house in a corner between others,
/// the border and what blocks the ground leaves the rest of the land in one piece.
fn snug(g: &Game, v: &View, p: Pos) -> i32 {
    let world = &g.world;
    let ring = || Spiral::get().up_to(7).iter().map(|e| p.offset(e.dx.into(), e.dy.into())).filter(|c| c.dist(p) >= 4);
    let taken = |c: &Pos| !world.inside(*c) || world.owner_at(*c) != v.player || world.blocked(*c);
    ring().filter(taken).count() as i32 * 100 / (ring().count().max(1) as i32)
}

/// How many fields it is from each field of its land to the next one that is not its own (and no water).
fn rim(g: &Game, player: u8) -> Vec<u8> {
    let world = &g.world;
    let mut far = vec![u8::MAX; world.owner.len()];
    let mut now: Vec<usize> = (0..far.len()).filter(|i| world.owner[*i] != player && world.ground[*i] >> 4 != 0).collect();
    now.iter().for_each(|i| far[*i] = 0);
    for d in 1..60 {
        let mut next = Vec::new();
        for i in now {
            for e in &Spiral::get().entries[1..7] {
                let p = world.pos(i).offset(e.dx.into(), e.dy.into());
                if world.inside(p) && world.owner_at(p) == player && far[world.idx(p)] == u8::MAX {
                    far[world.idx(p)] = d;
                    next.push(world.idx(p));
                }
            }
        }
        now = next;
    }
    far
}

/// The best place for it, or none if there is none that is worth it.
pub fn find(g: &Game, v: &View, land: &Land, shore: &Shore, groups: &Groups, plan: &Plan, btype: u16, wish: &Wish, quarry: &Quarry) -> Option<Pos> {
    let info = g.building_info(v.tribe, btype)?;
    let ore = ore_of(btype);
    // (the first smelter and the toolsmith stand at the tower of the start: the mines come only later)
    let middle = if v.count(b::TOOLSMITH) == 0 { v.base } else { v.middle(friends(btype)).or_else(|| v.middle(&[b::GOLDMINE, b::COALMINE, b::IRONMINE]).filter(|_| btype == b::BARRACKS)).unwrap_or(v.base) };
    let same: Vec<Pos> = v.houses.iter().filter(|h| h.btype == btype || is_tower(btype) && is_tower(h.btype)).map(|h| h.pos).collect();
    let nearest = |p: Pos| same.iter().map(|q| p.dist(*q)).min().unwrap_or(999);
    // (fields and young trees need the ground around them)
    let growers: Vec<Pos> = v.houses.iter().filter(|h| matches!(h.btype, b::FARM | b::FORESTER)).map(|h| h.pos).collect();
    let forestry = matches!(btype, b::WOODCUTTER | b::FORESTER);
    let step = if ore.is_some() || forestry {
        1
    } else {
        2
    };
    let second = v.count(b::WOODCUTTER) >= 8;
    let wished = if is_tower(btype) { land.wished(wish) } else { Vec::new() };
    let cells: Vec<(i32, i32)> = info.footprint.cells(info.hotspot).collect();
    // (the bars and bows were on their way to the barracks for a minute and longer, a hundred fields and more)
    let ways: Vec<Vec<Pos>> = if v.count(b::TOOLSMITH) > 0 {
        let of = |t: u16| {
            let there: Vec<Pos> = v.houses.iter().filter(|h| h.btype == t).map(|h| h.pos).collect();
            if there.is_empty() && t == b::BARRACKS { groups.yard_at.into_iter().collect() } else { there }
        };
        let kinds: &[u16] = match btype {
            b::SMELTGOLD => &[b::COALMINE, b::GOLDMINE, b::BARRACKS],
            b::WEAPONSMITH => &[b::COALMINE, b::SMELTIRON, b::BARRACKS],
            b::SMELTIRON => &[b::COALMINE, b::IRONMINE, b::WEAPONSMITH],
            _ => &[],
        };
        kinds.iter().map(|t| of(*t)).filter(|x| !x.is_empty()).collect()
    } else {
        Vec::new()
    };
    let rough = |p: Pos| -> Option<i32> {
        let far = p.dist(middle);
        // (goods are carried to the town, so every place far from it costs something)
        let home = p.dist(v.base);
        let near = nearest(p);
        Some(match btype {
            b::WOODCUTTER => return grove::cutter(g, v, land, p).map(|s| s + shore.in_forest(p) * 8),
            b::FORESTER => return grove::forester(g, v, land, p).map(|s| s + shore.in_forest(p) * 8),
            b::STONECUTTER => {
                let rocks = land.rocks(p);
                if rocks < 10 {
                    return None;
                }
                rocks.min(300) * 2 - home * 3 - (10 - near).max(0) * 8
            }
            b::FISHER => {
                // (two at the same water share its fish: the next one lives 16 fields further along)
                let fish = land.around(&land.fish, p, 1) + land.around(&land.river, p, 1).min(20);
                if fish < 10 || near < 16 {
                    return None;
                }
                fish.min(200) - home * 2
            }
            b::WATERWORKS => {
                if land.around(&land.river, p, 1) < 3 {
                    return None;
                }
                land.around(&land.river, p, 0).min(10) * 10 - home * 3
            }
            b::HUNTER => land.trees(p).min(100) - home - (40 - near).max(0) * 4,
            b::FARM => 300 - home * 2 - land.trees(p) - land.rocks(p) / 4,
            _ if is_tower(btype) => {
                if near < 20 {
                    return None;
                }
                let gain = land.around(&land.free, p, 4);
                if gain < 500 {
                    return None;
                }
                // (its land reaches about 37 fields: what is farther away comes with one of the next towers)
                let pull = |(weight, of): &(i32, Vec<Pos>)| weight * of.iter().map(|q| q.dist(p)).min().map_or(0, |d| (200 - (d - 25).max(0)).max(0));
                // (the first towers: how much of the wood or the rocks their land really brings)
                let bring = match wish.gather {
                    Some(Gather::Trees) => land.gathered(&land.new_trees, p) * 12,
                    Some(Gather::Rocks) => land.gathered(&land.new_rocks, p) * 2,
                    None => 0,
                };
                // (right at the border, where it takes in the most)
                let new = land.won(p, g.numbers().territory_reach(btype));
                if let Some(goal) = wish.goal {
                    return Some(new * 10 / 100 - p.dist(goal) * 20 - home);
                }
                bring + new * if wish.gather.is_some() { 10 } else { 40 } / 100 + wished.iter().map(pull).sum::<i32>() - home
            }
            _ if ore.is_some() => {
                // (exactly the fields the miner digs in: a poor place eats the meals and brings nothing)
                let kind = ore? as u8 + 1;
                let cells = Spiral::get().entries[..64].iter().map(|e| p.offset(e.dx.into(), e.dy.into())).filter(|c| g.world.inside(*c));
                let left: i32 = cells.map(|c| g.world.resource[g.world.idx(c)]).filter(|r| r >> 4 == kind).map(|r| i32::from(r & 15)).sum();
                if left < if btype == b::GOLDMINE { 50 } else { 200 } {
                    return None;
                }
                left * 2 - home
            }
            // (between the barracks and the gold mines nobody walks for nothing)
            b::STORE => 400 - v.middle(&[b::GOLDMINE]).unwrap_or(v.base).dist(p) * 5 - home,
            // (RobS4, 31 December: all barracks in one quarter, with their stores)
            b::BARRACKS if !same.is_empty() => 400 - near * 10,
            _ if !ways.is_empty() => {
                // (as far as each of the goods is carried: to it from the nearest three who bring one, and from it to who takes it)
                let each = ways.iter().map(|of| {
                    let mut d: Vec<i32> = of.iter().map(|q| q.dist(p)).collect();
                    d.sort_unstable();
                    d.truncate(3);
                    d.iter().sum::<i32>() / d.len() as i32
                });
                400 - each.sum::<i32>() * 4
            }
            _ => 400 - far * 3 - home * 2,
        })
    };
    let mountain = if ore.is_none() && !forestry && !is_tower(btype) && !HEAVY.contains(&btype) && !matches!(btype, b::STONECUTTER | b::WATERWORKS | b::FISHER) { land.mountain() } else { Vec::new() };
    let world = &g.world;
    let fields = ground::fields(g, v);
    let center = if btype == b::FARM { ground::GRAIN_MIDDLE } else { g.first_work_center(v.player, btype)? };
    let mut all: Vec<(i32, Pos)> = Vec::new();
    for i in 0..world.owner.len() {
        if world.owner[i] != v.player || (ore.is_some()) != (world.ground[i] >> 4 == 2) {
            continue;
        }
        let p = world.pos(i);
        if p.x % step != 0 || p.y % step != 0 || world.blocked(p) || g.eco_of(p.offset(info.flag.0, info.flag.1)) != v.eco {
            continue;
        }
        if !matches!(btype, b::WATERWORKS | b::FISHER | b::STONECUTTER) && !is_tower(btype) && ore.is_none() && plan.is(p, plan::BANK) {
            continue;
        }
        if btype != b::WATERWORKS && btype != b::FISHER && plan.takes(&cells, p, plan::WELL) {
            continue;
        }
        if matches!(btype, b::WOODCUTTER | b::FORESTER) && shore.across(p) {
            continue;
        }
        // (the wood of the start is kept for the forestry, and above all what is planted already)
        if !forestry && !is_tower(btype) && ore.is_none() && plan.is(p, plan::GROUP | plan::WOOD) {
            continue;
        }
        if !forestry && ore.is_none() && plan.takes(&cells, p, plan::TREES) {
            continue;
        }
        if btype == b::FARM && groups.under_grain(p.offset(center.0, center.1)) {
            continue;
        }
        // (RobS4, 31 December: no house in the field of a farm, and no farm with a house in its field)
        if btype == b::FARM && ground::in_the_grain(g, v, p.offset(center.0, center.1), None) > 0 {
            continue;
        }
        // (wood is grown where wood was, never on open ground: that is for the food)
        if forestry && wish.in_wood > 0 && shore.in_forest(p) < wish.in_wood {
            continue;
        }
        if btype != b::BARRACKS && plan.takes(&cells, p, plan::YARD) {
            continue;
        }
        // (before every farm there is grain, and nothing else)
        if plan.takes(&cells, p, plan::GRAIN) || btype == b::FARM && fields.iter().any(|q| q.dist(p.offset(center.0, center.1)) < 11) {
            continue;
        }
        if let Some(s) = rough(p) {
            // (a building in somebody's fields takes them away)
            let crowd = 9;
            let spoils: i32 = if ore.is_some() || forestry { 0 } else { growers.iter().map(|q| (crowd - p.dist(*q)).max(0) * 15).sum() };
            // (wood is grown in one part of the land, and nobody else builds there)
            let zone = match btype {
                _ if ore.is_some() || is_tower(btype) => 0,
                // (a second part of the land for a few more of them, where a good wood stands already)
                b::WOODCUTTER if second && land.trees(p) >= 40 && v.houses.iter().filter(|h| h.btype == btype && h.pos.dist(p) <= 25).count() < 5 => 0,
                b::WOODCUTTER | b::FORESTER => (shore.from_wood(v, p) - 12).clamp(0, 40) * 5,
                b::SAWMILL | b::STONECUTTER | b::WATERWORKS | b::FISHER | b::HUNTER => 0,
                _ => (13 - shore.from_wood(v, p)).max(0) * 12,
            };
            // (RobS4, 31 December: the ground before a mountain with ore is for smelters, smiths and barracks)
            let before = mountain.iter().map(|q| q.dist(p)).min().map_or(0, |d| (26 - d).max(0) * 12);
            all.push((s - spoils - zone - before, p));
        }
    }
    all.sort_unstable_by_key(|(s, p)| (-s, p.y, p.x));
    let exactly = btype == b::GOLDMINE;
    let apart = if exactly { 1 } else if ore.is_some() || forestry { 3 } else { 4 };
    let finalists = if exactly { 80 } else if forestry || btype == b::STONECUTTER { 24 } else { FINALISTS };
    let rim = if is_tower(btype) && v.count(b::WOODCUTTER) > 0 { rim(g, v.player) } else { Vec::new() };
    if is_tower(btype) && !rim.is_empty() {
        return at_border(g, v, land, btype, wish, &all, &rim);
    }
    let mut gold_field = ground::GoldField::new(g, v);
    let mut chosen: Vec<Pos> = Vec::new();
    let mut best: Option<(i32, Pos)> = None;
    for &(s, p) in all.iter().filter(|x| x.0 > if wish.goal.is_some() { -9000 } else { -2000 }).take(TRIES * 4) {
        if chosen.len() >= finalists {
            break;
        }
        if chosen.iter().any(|q| q.dist(p) < apart) {
            continue;
        }
        let Some(check) = g.check_build(v.player, btype, p) else { continue };
        chosen.push(p);
        let Some(fine) = fine(g, v, groups, btype, p, center, info.working_area_radius, wish.good_wood) else { continue };
        // (with few stones the next minutes count, else a whole hour)
        let fine = if btype == b::STONECUTTER {
            let soon = v.has(good::STONE) < 25;
            let first = v.count(btype) < 3;
            let (minutes, least) = if first || soon { (14, 12) } else { (60, 40) };
            let gain = quarry.gain(p, minutes);
            if gain < least {
                continue;
            }
            gain * if first { 25 } else if soon { 40 } else { 10 }
        } else {
            fine
        };
        // (a forester's young trees stay on the side of the wood)
        let over = if btype == b::FORESTER { shore.over(p.offset(center.0, center.1), info.working_area_radius) * 10 } else { 0 };
        // (RobS4, 1 January: all mines of a field together are to reach as much gold as they can)
        let fine = if btype == b::GOLDMINE { fine - gold_field.loss(p) * 8 } else { fine };
        let s = s - over + snug(g, v, p) * 3 + fine - (i32::from(check.level) - 1) * 40;
        if best.is_none_or(|x| s > x.0) {
            best = Some((s, p));
        }
    }
    best.map(|x| x.1)
}

/// RobS4, 1 January: a tower stands at the border, where it takes in new land. There are two exceptions: no place at the
/// border leads that way, and then it is the one nearest to the border; or only this tower takes in the ore.
fn at_border(g: &Game, v: &View, land: &Land, btype: u16, wish: &Wish, all: &[(i32, Pos)], rim: &[u8]) -> Option<Pos> {
    struct Spot {
        p: Pos,
        score: i32,
        inland: i32,
        new: i32,
        /// So many fields it brings the border nearer to the goal.
        nearer: i32,
        takes: bool,
    }
    let reach = g.numbers().territory_reach(btype);
    let spots: Vec<Spot> = all.iter().map(|&(score, p)| {
        let far = wish.goal.map_or(0, |goal| p.dist(goal));
        let nearer = wish.goal.map_or(99, |goal| land.near_goal(goal) - (far - reach).max(0));
        Spot { p, score, inland: i32::from(rim[g.world.idx(p)]), new: land.won(p, reach), nearer, takes: wish.goal.is_some() && far <= reach - 4 }
    }).collect();
    let (border, least) = (6, 1000);
    let again = 500;
    let gather = match wish.gather { Some(Gather::Trees) => Some(&land.new_trees), Some(Gather::Rocks) => Some(&land.new_rocks), None => None }.filter(|_| wish.strict);
    let sought: Vec<Pos> = gather.map_or(Vec::new(), |of| {
        let middle = |i: usize| Pos::new(i as i32 % land.w * SQUARE + SQUARE / 2, i as i32 / land.w * SQUARE + SQUARE / 2);
        (0..of.len()).filter(|i| of[*i] >= 4).map(middle).collect()
    });
    // (so near the next of it is to the land it has)
    let now = sought.iter().map(|q| land.near_goal(*q)).min().unwrap_or(0);
    let serves = |p: Pos| gather.is_none_or(|of| land.gathered(of, p) >= 15 || sought.iter().any(|q| q.dist(p) - reach <= now - 8));
    let spots: Vec<Spot> = spots.into_iter().filter(|s| serves(s.p)).collect();
    // (RobS4, 2 January: never almost the same place twice for a few more signs at the mountain)
    let beside = 14;
    let twice = |s: &Spot| s.new < 1700 && land.stood.iter().any(|q| q.dist(s.p) <= beside);
    let spots: Vec<Spot> = spots.into_iter().filter(|s| !twice(s)).collect();
    // (the best of those that can be built, where less ground has to be levelled)
    let best = |fits: &dyn Fn(&Spot) -> bool, worth: &dyn Fn(&Spot) -> i32| {
        let mut some: Vec<(i32, Pos)> = spots.iter().filter(|s| fits(s)).map(|s| (worth(s), s.p)).collect();
        some.sort_unstable_by_key(|(s, p)| (-s, p.y, p.x));
        let mut seen: Vec<(i32, Pos)> = Vec::new();
        for (s, p) in some.into_iter().take(TRIES * 4) {
            if seen.len() >= FINALISTS {
                break;
            }
            if seen.iter().any(|q| q.1.dist(p) < 4) {
                continue;
            }
            if let Some(check) = g.check_build(v.player, btype, p) {
                seen.push((s - (i32::from(check.level) - 1) * 40, p));
            }
        }
        seen.into_iter().max_by_key(|(s, p)| (*s, -p.y, -p.x)).map(|x| x.1)
    };
    let ore = wish.goal.is_some() && wish.nearer;
    let worth = |s: &Spot| if ore { s.nearer.min(land.near_goal(wish.goal.unwrap_or(s.p))) * 20 + s.new * 20 / 100 } else { s.score + s.new * 20 / 100 };
    best(&|s| s.inland <= border && s.new >= least && (!ore || s.nearer >= 3), &worth)
        // (only from here the ore can be had)
        // (RobS4, 2 January: and enough of it. For a few more signs beside an older tower the pioneers go.)
        .or_else(|| if ore { best(&|s| s.takes && s.nearer >= 1 && s.new >= again && (wish.rocks || land.won_ore(s.p, reach) >= 1500), &|s| worth(s) - s.inland * 40) } else { None })
        // (no other way leads there: as near to the border as it goes)
        .or_else(|| best(&|s| s.new >= least * 2 / 5 && (!ore || s.nearer >= 3), &|s| worth(s) / 10 - s.inland * 100))
}

/// How well it would work there. None: not at all.
fn fine(g: &Game, v: &View, groups: &Groups, btype: u16, p: Pos, center: (i32, i32), radius: i32, good: i32) -> Option<i32> {
    match btype {
        b::WOODCUTTER => grove::cutter_works(g, v, p, center, good),
        // (the first barracks only where a store fits right below them)
        b::BARRACKS => ground::below(g, v, groups, p).map(|q| 200 - (q.y - p.y) * 20).or((v.count(b::BARRACKS) > 0).then_some(0)),
        b::FISHER => {
            let fish = fishing::Land::new(g, v.player, p).fish(p, (2, 0), &[120])[0] as i32;
            (fish >= 90).then_some(fish * 4)
        }
        b::WATERWORKS => ground::water(g, v, p).map(|(ticks, _)| 1200 - ticks as i32 * 4),
        b::FORESTER => grove::forester_works(g, v, p, center, radius),
        b::STONECUTTER | b::COALMINE | b::IRONMINE | b::GOLDMINE | b::STONEMINE => {
            let e = g.expected_at(v.player, btype, p, center)?;
            let least = match btype {
                b::STONECUTTER => if v.count(b::STONECUTTER) == 0 { 6 } else { 20 },
                _ => return (e.percent() >= if btype == b::GOLDMINE { 8 } else { 35 }).then_some(e.percent() as i32 * 8),
            };
            // (stonecutters right at the rocks, or not yet)
            let near = if btype == b::STONECUTTER { 35 } else { 15 };
            (e.left >= least && e.percent() >= near).then_some(e.percent() as i32 * if btype == b::STONECUTTER { 8 } else { 4 })
        }
        b::FARM => {
            let middle = p.offset(center.0, center.1);
            let info = g.building_info(v.tribe, btype)?;
            let house: Vec<Pos> = info.footprint.cells(info.hotspot).map(|c| p.offset(c.0, c.1)).collect();
            if ground::sowable(g, v.eco, middle, &house) < 10 {
                return None;
            }
            let n = places(g, v.eco, middle, radius, Search::GrainSeedPos);
            (n >= 40).then_some(n.min(250) * 2)
        }
        _ => Some(0),
    }
}

/// So many places around are fit to sow or plant.
pub fn places(g: &Game, eco: u32, middle: Pos, radius: i32, what: Search) -> i32 {
    let around = Spiral::get().up_to(radius.clamp(1, 20) as usize).iter();
    around.filter(|e| g.search_target_ok(what, middle.offset(e.dx.into(), e.dy.into()), eco)).count() as i32
}
