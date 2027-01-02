// SPDX-License-Identifier: GPL-3.0-or-later

//! The wood of the start is divided into pieces of ground, and each belongs to a group of two
//! woodcutters and one forester. The forester plants there and nowhere else, and his two woodcutters
//! cut there. Above the wood they stand in a row, woodcutter, forester, woodcutter, and look down on
//! their ground; at its side they stand as far in as there is room.

use serde::{Deserialize, Serialize};
use crate::order::b;
use crate::place::{Land, Shore};
use crate::view::View;
use wusel_game::game::Game;
use wusel_game::grid::{Pos, Spiral};

/// The ground of a group reaches so many fields around its middle: room for about ten trees.
pub const GROUND: i32 = 8;
/// Woodcutters of a group.
const CUTTERS: usize = 2;
/// How far from the middle of his ground somebody may live.
const NEAR: i32 = 16;
/// How far from the middle between two grounds the woodcutter of both may live.
const SHARED: i32 = 18;

/// How a group stands around the middle of its ground, measured on flat grass with all logs taken away.
pub struct Layout {
    pub cutters: [(i32, i32); CUTTERS],
    pub forester: (i32, i32),
    /// Logs in a hundred minutes.
    pub logs: i32,
    /// How much more the forester could plant than his two woodcutters cut, in percent.
    pub spare: i32,
}

pub const LAYOUTS: [Layout; 5] = [
    // the wood below: woodcutter, forester, woodcutter in a row above it
    Layout { cutters: [(-14, -8), (1, -8)], forester: (-7, -8), logs: 268, spare: -7 },
    // the woodcutters side by side above the wood, the forester below the left one
    Layout { cutters: [(-9, -11), (-1, -11)], forester: (-9, -3), logs: 262, spare: -2 },
    // the wood above: the woodcutters below it, the forester inside
    Layout { cutters: [(1, 12), (9, 12)], forester: (-6, -6), logs: 238, spare: 24 },
    // the wood on the left: the forester inside, the woodcutters at its right edge
    Layout { cutters: [(7, -8), (13, 4)], forester: (-6, -6), logs: 243, spare: 13 },
    // the wood on the right: one below the other, the forester in the middle
    Layout { cutters: [(-13, -10), (-5, 7)], forester: (-7, -2), logs: 258, spare: 0 },
];

#[derive(Clone, Serialize, Deserialize)]
pub struct Group {
    pub ground: Pos,
    /// Index into [`LAYOUTS`]. None: there was only room for houses here and there.
    pub layout: Option<usize>,
    /// By their `uid`.
    pub forester: Option<u32>,
    pub cutters: Vec<u32>,
    /// The ground lies where it stays, right at the doors.
    pub settled: bool,
    /// Another wood far from the big one: it is only cut down, and never has a forester (RobS4).
    pub wild: bool,
}

/// So many woodcutters begin before their forester comes. In a wood that stands already he may be five
/// minutes late, and at first every board counts.
pub fn before_forester(v: &View) -> usize {
    if v.count(b::WOODCUTTER) < 6 { CUTTERS } else { 1 }
}

impl Group {
    /// Where its houses were planned.
    fn spots(&self) -> impl Iterator<Item = Pos> {
        let l = self.layout.map(|i| &LAYOUTS[i]);
        l.into_iter().flat_map(|l| [l.cutters[0], l.cutters[1], l.forester]).map(|q| self.ground.offset(q.0, q.1))
    }

    /// The same as long as one of them is still to come.
    pub fn awaits(&self) -> impl Iterator<Item = Pos> {
        self.spots().filter(|_| self.forester.is_none() || self.cutters.len() < CUTTERS)
    }
}

/// Two groups whose foresters plant more than their woodcutters cut share a fifth one.
#[derive(Clone, Serialize, Deserialize)]
pub struct Pair {
    pub groups: (usize, usize),
    /// Between both grounds.
    pub middle: Pos,
    pub cutter: Option<u32>,
}

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Groups {
    pub all: Vec<Group>,
    pub pairs: Vec<Pair>,
    /// Woodcutters who clear the land for houses and move on. They never have a forester (RobS4).
    pub wanderers: Vec<u32>,
    /// The middles of the fields before the farms: nothing at all is built there, and nobody plants there.
    pub fields: Vec<Pos>,
    /// The ground kept for the first barracks and the store below them, and where they are to stand.
    pub yard: Vec<Pos>,
    /// The best places for waterworks, kept for them.
    pub wells: Vec<Pos>,
    pub yard_at: Option<Pos>,
    /// Where the barracks of the yard go, the first one first.
    pub yard_spots: Vec<Pos>,
    /// The middle of the big wood.
    pub main: Option<Pos>,
    /// Where the next of them has been ordered.
    pub wanderer_at: Option<Pos>,
}

impl Groups {
    /// Whoever is gone leaves his group, and whoever is new belongs to the nearest one with room for him.
    pub fn look(&mut self, v: &View) {
        for group in &mut self.all {
            let there = |uid: &u32| v.houses.iter().any(|h| h.uid == *uid);
            group.cutters.retain(there);
            group.forester = group.forester.filter(there);
        }
        for x in &mut self.pairs {
            x.cutter = x.cutter.filter(|uid| v.houses.iter().any(|h| h.uid == *uid));
        }
        self.wanderers.retain(|uid| v.houses.iter().any(|h| h.uid == *uid));
        if let Some(h) = v.houses.iter().find(|h| h.btype == b::WOODCUTTER && Some(h.pos) == self.wanderer_at) {
            self.wanderers.push(h.uid);
            self.wanderer_at = None;
        }
        for h in v.houses.iter().filter(|h| matches!(h.btype, b::WOODCUTTER | b::FORESTER) && !self.wanderers.contains(&h.uid)) {
            if self.ground(h.uid).is_some() {
                continue;
            }
            if h.btype == b::WOODCUTTER && let Some(x) = self.pairs.iter_mut().find(|x| x.cutter.is_none() && x.middle.dist(h.pos) <= SHARED) {
                x.cutter = Some(h.uid);
                continue;
            }
            let forester = h.btype == b::FORESTER;
            let room = |x: &&mut Group| x.ground.x >= 0 && x.ground.dist(h.pos) <= NEAR + 4 && if forester { x.forester.is_none() && !x.wild } else { x.cutters.len() < CUTTERS };
            if let Some(x) = self.all.iter_mut().filter(room).min_by_key(|x| x.ground.dist(h.pos)) {
                if forester { x.forester = Some(h.uid) } else { x.cutters.push(h.uid) }
            }
        }
    }

    /// Once all three houses are begun, their ground moves as near to the doors as trees have room.
    pub fn settle(&mut self, g: &Game, v: &View, land: &Land, shore: &Shore) {
        let reach = 8;
        let Some(i) = self.all.iter().position(|x| !x.settled && x.forester.is_some() && x.cutters.len() == CUTTERS) else { return };
        let door = |uid: &u32| {
            let h = v.houses.iter().find(|h| h.uid == *uid)?;
            let info = g.building_info(v.tribe, h.btype)?;
            Some(h.pos.offset(info.door.0, info.door.1))
        };
        let least = Self::owned(g, v, self.all[i].ground).min(90);
        let old = self.all[i].ground;
        let forester = self.all[i].forester.as_ref().and_then(door);
        let around = Spiral::get().up_to(reach as usize).iter().map(|e| old.offset(e.dx.into(), e.dy.into()));
        let mut best: Option<(i32, Pos)> = None;
        for p in around {
            if !g.world.inside(p) || shore.across(p) || shore.forest_at(p) < 60.min(shore.forest_at(old)) {
                continue;
            }
            let near = |q: Pos| q.dist(p) < 16.min(q.dist(old));
            if self.all.iter().enumerate().any(|(k, x)| k != i && near(x.ground)) || self.under_grain_of(p) && !self.under_grain_of(old) {
                continue;
            }
            if Self::owned(g, v, p) < least {
                continue;
            }
            // (a tree takes the room of twenty fields)
            let room = crate::place::places(g, v.eco, p, GROUND, wusel_game::nature::Search::TreeSeedPos) / 20 + land.trees_near(g, p, GROUND);
            let way = forester.map_or(0, |d| d.dist(p)) * 30;
            let good = room.min(10) * 20 - way;
            if best.is_none_or(|x| good > x.0) {
                best = Some((good, p));
            }
        }
        if let Some((_, p)) = best {
            self.all[i].ground = p;
        }
        self.all[i].settled = true;
    }

    /// For tests: the layout of every group, its ground and who lives there.
    pub fn says(&self) -> Vec<String> {
        self.all.iter().map(|x| format!("GROUP {:?} {} {} {:?} {:?}", x.layout, x.ground.x, x.ground.y, x.forester, x.cutters)).collect()
    }

    /// The middle of the ground somebody works on.
    pub fn ground(&self, uid: u32) -> Option<Pos> {
        let own = self.all.iter().find(|x| x.forester == Some(uid) || x.cutters.contains(&uid)).map(|x| x.ground);
        own.or_else(|| self.pairs.iter().find(|x| x.cutter == Some(uid)).map(|x| x.middle))
    }

    /// A place for a fifth woodcutter, where two whole groups have foresters with time left.
    fn fifth(&mut self, g: &Game, v: &View, land: &Land, shore: &Shore) -> Option<Pos> {
        let whole = |x: &Group| x.forester.is_some() && x.cutters.len() == CUTTERS;
        let spare = |x: &Group| x.layout.map_or(0, |i| LAYOUTS[i].spare);
        for i in 0..self.all.len() {
            for j in i + 1..self.all.len() {
                let (one, two) = (&self.all[i], &self.all[j]);
                if !whole(one) || !whole(two) || one.ground.dist(two.ground) > 30 || spare(one) + spare(two) < 24 {
                    continue;
                }
                // (what counts is this ground, not the flat grass: ripe trees are left standing on both)
                if [one, two].iter().any(|x| land.trees_near(g, x.ground, GROUND) < 8) {
                    continue;
                }
                if self.pairs.iter().any(|x| x.cutter.is_some() && [x.groups.0, x.groups.1].iter().any(|k| [i, j].contains(k))) {
                    continue;
                }
                let middle = Pos::new((one.ground.x + two.ground.x) / 2, (one.ground.y + two.ground.y) / 2);
                if let Some(at) = self.shared(g, v, shore, one.ground, two.ground, middle) {
                    self.pairs.retain(|x| x.cutter.is_some());
                    self.pairs.push(Pair { groups: (i, j), middle, cutter: None });
                    return Some(at);
                }
            }
        }
        None
    }

    /// The site between two grounds from which the ways to both are short.
    fn shared(&self, g: &Game, v: &View, shore: &Shore, one: Pos, two: Pos, middle: Pos) -> Option<Pos> {
        let info = g.building_info(v.tribe, b::WOODCUTTER)?;
        let cells: Vec<(i32, i32)> = info.footprint.cells(info.hotspot).collect();
        let cost = |p: Pos| {
            let door = p.offset(info.door.0, info.door.1);
            door.dist(one).max(door.dist(two)) * 12 + (100 - shore.forest_at(p)) / 5
        };
        let around = Spiral::get().up_to(SHARED as usize).iter().map(|e| middle.offset(e.dx.into(), e.dy.into()));
        let mine = |p: &Pos| g.world.inside(*p) && g.world.owner_at(*p) == v.player && !g.world.blocked(*p) && g.eco_of(p.offset(info.flag.0, info.flag.1)) == v.eco && !shore.across(*p) && !self.on_grain(&cells, *p);
        let free = |p: &Pos| self.all.iter().all(|x| x.ground.dist(*p) >= 7);
        let mut all: Vec<(i32, Pos)> = around.filter(mine).filter(free).map(|p| (cost(p), p)).collect();
        all.sort_unstable_by_key(|(s, p)| (*s, p.y, p.x));
        let fits = all.into_iter().filter_map(|(s, p)| g.check_build(v.player, b::WOODCUTTER, p).map(|c| (p, s + (i32::from(c.level) - 1) * 15))).take(8);
        fits.min_by_key(|(p, s)| (*s, p.y, p.x)).map(|(p, _)| p)
    }

    /// So much of the ground around this middle is its own land, in percent, with what towers that are being
    /// built will bring. (RobS4, 31 December: the wood has to grow on our land, or first comes a tower.)
    pub fn owned(g: &Game, v: &View, middle: Pos) -> i32 {
        let towers: Vec<Pos> = v.sites().filter(|h| crate::place::is_tower(h.btype)).map(|h| h.pos).collect();
        let ours = |q: Pos| g.world.inside(q) && (g.world.owner_at(q) == v.player || g.world.owner_at(q) == 0 && towers.iter().any(|t| t.dist(q) < 28));
        let around = Spiral::get().up_to(GROUND as usize);
        let n = around.iter().filter(|e| ours(middle.offset(e.dx.into(), e.dy.into()))).count();
        (n * 100 / around.len().max(1)) as i32
    }

    /// RobS4, 31 December: foresters only in the big wood.
    fn far_from_wood(&self, p: Pos) -> bool {
        // (the first few may stand at a small wood beside the start, but that does not make it the big one)
        if self.main.is_some_and(|m| m.dist(p) <= 40) {
            return false;
        }
        // (RobS4, 31 December: the first 14 belong to the lasting forestry, each group with its forester)
        if self.lasting() < 14 {
            return false;
        }
        self.beyond(p)
    }

    /// Woodcutters of groups that have or get a forester.
    fn lasting(&self) -> usize {
        self.all.iter().filter(|x| !x.wild && x.ground.x >= 0).map(|x| x.cutters.len().max(1)).sum()
    }

    fn beyond(&self, p: Pos) -> bool {
        !self.all.is_empty() && self.all.iter().filter(|x| !x.wild).all(|x| x.ground.dist(p) > 34)
    }

    /// Another wood that is cut down: its woodcutters move on, and those of the big wood are counted without them.
    pub fn felled(&mut self, g: &Game, land: &Land) {
        while let Some(i) = self.all.iter().position(|x| x.wild && !x.cutters.is_empty() && land.trees_near(g, x.ground, GROUND + 2) < 4) {
            let gone = std::mem::take(&mut self.all[i].cutters);
            self.wanderers.extend(gone);
            self.all[i].settled = true;
            // (the place in the list stays, for the pairs know it by its number)
            self.all[i].ground = Pos::new(-999, -999);
            self.all[i].layout = None;
        }
    }

    /// Whether any of the fields a house at `p` takes (seen from there) lies where one of the groups plants.
    pub fn covered(&self, cells: &[(i32, i32)], p: Pos) -> bool {
        let reach = 8;
        let near = self.all.iter().filter(|x| x.ground.dist(p) < reach + 14).map(|x| x.ground).collect::<Vec<_>>();
        !near.is_empty() && cells.iter().any(|c| near.iter().any(|q| q.dist(p.offset(c.0, c.1)) < reach))
    }

    /// Whether any of these fields of a house at `p` is one where the grain of a farm grows.
    pub fn on_grain(&self, cells: &[(i32, i32)], p: Pos) -> bool {
        let reach = crate::ground::FIELD;
        self.fields.iter().any(|q| q.dist(p) < reach + 14 && cells.iter().any(|c| q.dist(p.offset(c.0, c.1)) <= reach))
    }

    /// Whether a house at `p` would stand where the barracks are to come.
    pub fn in_yard(&self, cells: &[(i32, i32)], p: Pos) -> bool {
        self.yard_at.is_some_and(|q| q.dist(p) < 40) && cells.iter().any(|c| self.yard.contains(&p.offset(c.0, c.1)))
    }

    /// Whether trees around this place would grow into the grain.
    fn under_grain_of(&self, middle: Pos) -> bool {
        self.fields.iter().any(|q| q.dist(middle) < GROUND + crate::ground::FIELD)
    }

    /// Whether the grain of a farm would grow there.
    pub fn under_grain(&self, middle: Pos) -> bool {
        self.all.iter().any(|x| x.ground.dist(middle) < GROUND + crate::ground::FIELD - 2)
    }

    /// The trees that are most in the way: near the town, on ground that no group needs and that never
    /// belonged to the big wood. `from`: only what somebody living there gets to.
    pub fn to_clear(&self, g: &Game, v: &View, land: &Land, shore: &Shore, from: Option<Pos>) -> Option<Pos> {
        let town = v.middle(&[b::SAWMILL, b::TOOLSMITH, b::FARM, b::BAKERY]).unwrap_or(v.base);
        let theirs = |uid: &u32| v.houses.iter().find(|h| h.uid == *uid).map(|h| h.pos);
        let others: Vec<Pos> = self.wanderers.iter().filter_map(theirs).filter(|p| Some(*p) != from).collect();
        let mut best: Option<(i32, Pos)> = None;
        for i in 0..g.world.owner.len() {
            let p = g.world.pos(i);
            if p.x % 4 != 0 || p.y % 4 != 0 || g.world.owner[i] != v.player || g.eco_of(p) != v.eco || shore.forest_at(p) >= 50 {
                continue;
            }
            if from.is_some_and(|q| q.dist(p) > 30) || others.iter().any(|q| q.dist(p) < 24) || self.all.iter().any(|x| x.ground.dist(p) < 2 * GROUND + 2) {
                continue;
            }
            let trees = land.trees_near(g, p, 7);
            // (RobS4, 31 December: a hut of its own only for a whole field of trees that has to go, and then it stays a while)
            if from.is_none() && land.trees_near(g, p, 14) < 25 {
                continue;
            }
            // (first of all where grain is to grow)
            let grain = self.fields.iter().any(|q| q.dist(p) < 8);
            let good = trees * 5 - town.dist(p) + i32::from(grain) * 60;
            if trees >= (if grain { 1 } else { 5 }) && best.is_none_or(|x| good > x.0) {
                best = Some((good, p));
            }
        }
        best.map(|x| x.1)
    }

    /// A hut for somebody who clears the land around `middle`.
    pub fn wander(&mut self, g: &Game, v: &View, middle: Pos) -> Option<Pos> {
        let info = g.building_info(v.tribe, b::WOODCUTTER)?;
        let cells: Vec<(i32, i32)> = info.footprint.cells(info.hotspot).collect();
        let around = Spiral::get().up_to(14).iter().map(|e| middle.offset(e.dx.into(), e.dy.into()));
        let free = |p: &Pos| g.world.inside(*p) && g.world.owner_at(*p) == v.player && !g.world.blocked(*p) && g.eco_of(p.offset(info.flag.0, info.flag.1)) == v.eco && !self.covered(&cells, *p) && !self.on_grain(&cells, *p) && !self.in_yard(&cells, *p);
        let fits = around.filter(free).filter_map(|p| g.check_build(v.player, b::WOODCUTTER, p).map(|c| (p.dist(middle) + i32::from(c.level) * 3, p)));
        let at = fits.min_by_key(|(s, p)| (*s, p.y, p.x))?.1;
        self.wanderer_at = Some(at);
        Some(at)
    }

    /// How many more woodcutters find a place on its land as it is now, counted up to `most`.
    pub fn room(&self, g: &Game, v: &View, land: &Land, shore: &Shore, most: usize) -> usize {
        let mut thought = self.clone();
        for n in 0..most {
            let had = thought.all.len();
            if thought.place(g, v, land, shore, b::WOODCUTTER).is_none() {
                return n;
            }
            // (somebody who is only thought of takes the place)
            let nobody = u32::MAX - n as u32;
            if let Some(x) = thought.pairs.iter_mut().find(|x| x.cutter.is_none()) {
                x.cutter = Some(nobody);
            } else if thought.all.len() > had {
                thought.all[had].cutters.push(nobody);
            } else if let Some(x) = thought.all.iter_mut().find(|x| x.cutters.len() < CUTTERS) {
                x.cutters.push(nobody);
            }
        }
        most
    }

    /// Where the next woodcutter or forester is built: in a group that still lacks one, else on a new
    /// piece of ground. None: there is no more wood on its land.
    pub fn place(&mut self, g: &Game, v: &View, land: &Land, shore: &Shore, btype: u16) -> Option<Pos> {
        for x in &self.all {
            let lacks = if btype == b::FORESTER { x.forester.is_none() && !x.wild && x.cutters.len() >= before_forester(v) } else { x.cutters.len() < CUTTERS };
            if !lacks || x.ground.x < 0 {
                continue;
            }
            // (as it was planned, else wherever there is room at the ground)
            let mates: Vec<Pos> = v.houses.iter().filter(|h| x.forester == Some(h.uid) || x.cutters.contains(&h.uid)).map(|h| h.pos).collect();
            if let Some(l) = x.layout.map(|i| &LAYOUTS[i]) {
                let spots: &[(i32, i32)] = if btype == b::FORESTER { std::slice::from_ref(&l.forester) } else { &l.cutters };
                if let Some((at, _)) = spots.iter().find_map(|q| self.near(g, v, shore, x.ground, x.ground.offset(q.0, q.1), btype, &mates)) {
                    return Some(at);
                }
            }
            if let Some((at, _)) = self.site(g, v, shore, x.ground, Some(x), btype) {
                return Some(at);
            }
        }
        if btype == b::FORESTER {
            return None;
        }
        if let Some(at) = self.fifth(g, v, land, shore) {
            return Some(at);
        }
        // (pieces of ground side by side, and first where many trees stand and the ways are short)
        let world = &g.world;
        let mut grounds: Vec<(i32, Pos)> = Vec::new();
        for i in 0..world.owner.len() {
            let p = world.pos(i);
            if p.x % 2 != 0 || p.y % 2 != 0 || world.owner[i] != v.player || shore.across(p) || shore.forest_at(p) < 60 {
                continue;
            }
            if self.all.iter().any(|x| x.ground.dist(p) < 16) || self.under_grain_of(p) {
                continue;
            }
            let trees = land.trees_near(g, p, GROUND);
            if trees < 4 || Self::owned(g, v, p) < 90 {
                continue;
            }
            let beside = self.all.iter().map(|x| x.ground.dist(p)).min().unwrap_or(16);
            let town = v.houses.iter().filter(|h| h.btype == b::SAWMILL).map(|h| h.pos.dist(p)).min().unwrap_or_else(|| v.base.dist(p));
            grounds.push((trees * 6 + shore.forest_at(p) - beside * 2 - town * 2 + if self.beyond(p) && self.main.is_none_or(|m| m.dist(p) > 40) { 0 } else { 60 }, p));
        }
        grounds.sort_unstable_by_key(|(s, p)| (-s, p.y, p.x));
        let mut looked: Vec<Pos> = Vec::new();
        let mut best: Option<(i32, Pos, Pos, Option<usize>)> = None;
        for (s, ground) in grounds {
            if looked.len() >= 30 {
                break;
            }
            if looked.iter().any(|q| q.dist(ground) < 4) {
                continue;
            }
            looked.push(ground);
            for i in 0..LAYOUTS.len() {
                if let Some((at, cost)) = self.plan(g, v, shore, ground, &LAYOUTS[i]) {
                    let good = s + LAYOUTS[i].logs * 3 - cost;
                    if best.is_none_or(|x| good > x.0) {
                        best = Some((good, at, ground, Some(i)));
                    }
                }
            }
            // (houses here and there bring less than any plan)
            if let Some((at, cost)) = self.site(g, v, shore, ground, None, btype) && best.is_none_or(|x| s - cost + 500 > x.0) {
                best = Some((s - cost + 500, at, ground, None));
            }
        }
        let (_, at, ground, layout) = best?;
        self.all.push(Group { ground, layout, forester: None, cutters: Vec::new(), settled: false, wild: self.far_from_wood(ground) });
        Some(at)
    }

    /// Where a group of this layout begins, and what is wrong with the places of all three. Land that
    /// is not taken yet may come with a tower, but the first woodcutter needs his place now.
    fn plan(&self, g: &Game, v: &View, shore: &Shore, ground: Pos, l: &Layout) -> Option<(Pos, i32)> {
        let mut taken: Vec<Pos> = Vec::new();
        let (mut first, mut cost) = (None, 0);
        for (btype, q) in [(b::WOODCUTTER, l.cutters[0]), (b::FORESTER, l.forester), (b::WOODCUTTER, l.cutters[1])] {
            let ideal = ground.offset(q.0, q.1);
            if let Some((at, wrong)) = self.near(g, v, shore, ground, ideal, btype, &taken) {
                taken.push(at);
                cost += wrong;
                if btype == b::WOODCUTTER && first.is_none() {
                    first = Some(at);
                }
            } else if g.world.inside(ideal) && g.world.owner_at(ideal) != v.player && !g.world.blocked(ideal) {
                cost += 80;
            } else {
                cost += 200;
            }
        }
        first.map(|at| (at, cost))
    }

    /// Huts stand at the edge of the grounds, for these are there for trees; only the forester may live
    /// well inside his own. Where another one's forester is still to come, nobody takes his place.
    fn clear(&self, p: Pos, own: Pos, forester: bool) -> bool {
        let edge = 7;
        let kept = |x: &Group| x.ground != own || !forester;
        let coming = self.all.iter().filter(|x| x.forester.is_none() && kept(x)).filter_map(|x| x.layout.map(|i| x.ground.offset(LAYOUTS[i].forester.0, LAYOUTS[i].forester.1)));
        own.dist(p) >= if forester { 4 } else { edge }
            && self.all.iter().filter(|x| x.ground != own).all(|x| x.ground.dist(p) >= edge)
            && coming.into_iter().all(|q| q.dist(p) >= 7)
    }

    /// The nearest site to where a house was planned, and what is wrong with it.
    fn near(&self, g: &Game, v: &View, shore: &Shore, ground: Pos, ideal: Pos, btype: u16, mates: &[Pos]) -> Option<(Pos, i32)> {
        let info = g.building_info(v.tribe, btype)?;
        let cells: Vec<(i32, i32)> = info.footprint.cells(info.hotspot).collect();
        // (everything hangs on the forester: with a long way he plants a quarter less, and nobody can cut it)
        let forester = btype == b::FORESTER;
        let shift = if forester { 6 } else { 3 };
        let around = Spiral::get().up_to(shift as usize).iter().map(|e| ideal.offset(e.dx.into(), e.dy.into()));
        let mine = |p: &Pos| g.world.inside(*p) && g.world.owner_at(*p) == v.player && !g.world.blocked(*p) && g.eco_of(p.offset(info.flag.0, info.flag.1)) == v.eco && !shore.across(*p) && !self.on_grain(&cells, *p);
        let free = |p: &Pos| mates.iter().all(|q| q.dist(*p) >= 7) && self.clear(*p, ground, forester);
        let fits = around.filter(mine).filter(free).filter_map(|p| g.check_build(v.player, btype, p).map(|c| (p, p.dist(ideal) * 12 + (i32::from(c.level) - 1) * 15 + if forester { p.offset(info.door.0, info.door.1).dist(ground) * 10 } else { 0 })));
        fits.min_by_key(|(p, s)| (*s, p.y, p.x))
    }

    /// The best site around a piece of ground, and what is wrong with it.
    fn site(&self, g: &Game, v: &View, shore: &Shore, ground: Pos, group: Option<&Group>, btype: u16) -> Option<(Pos, i32)> {
        let info = g.building_info(v.tribe, btype)?;
        let cells: Vec<(i32, i32)> = info.footprint.cells(info.hotspot).collect();
        let mates: Vec<Pos> = group.map_or(Vec::new(), |x| v.houses.iter().filter(|h| x.forester == Some(h.uid) || x.cutters.contains(&h.uid)).map(|h| h.pos).collect());
        let cost = |p: Pos| {
            let door = p.offset(info.door.0, info.door.1);
            // (the ground itself stays free, his own and that of the others)
            let on = |q: Pos| (6 - p.dist(q)).max(0) * if btype == b::FORESTER && q == ground { 5 } else { 30 };
            let taken: i32 = self.all.iter().map(|x| on(x.ground)).sum::<i32>() + on(ground);
            // (side by side with his mates; open ground is for the food)
            let row = mates.iter().map(|q| (q.y - p.y).abs() * 2 + (p.dist(*q) - 8).max(0)).min().unwrap_or(0);
            let open = 100 - shore.forest_at(p);
            // (every field of his way counts twice; the forester has time)
            let way = door.dist(ground) * if btype == b::FORESTER { 14 } else { 12 };
            way + taken + row * 3 + open * 20 / 100
        };
        let around = Spiral::get().up_to(NEAR as usize).iter().map(|e| ground.offset(e.dx.into(), e.dy.into()));
        let mine = |p: &Pos| g.world.inside(*p) && g.world.owner_at(*p) == v.player && !g.world.blocked(*p) && g.eco_of(p.offset(info.flag.0, info.flag.1)) == v.eco && !shore.across(*p) && !self.on_grain(&cells, *p);
        // (his hut stands at the edge: the ground is for trees)
        let free = |p: &Pos| self.clear(*p, ground, btype == b::FORESTER);
        let mut all: Vec<(i32, Pos)> = around.filter(mine).filter(free).map(|p| (cost(p), p)).collect();
        all.sort_unstable_by_key(|(s, p)| (*s, p.y, p.x));
        // (levelling the ground takes the diggers' time)
        let fits = all.into_iter().filter_map(|(s, p)| g.check_build(v.player, btype, p).map(|c| (p, s + (i32::from(c.level) - 1) * 15))).take(8);
        fits.min_by_key(|(p, s)| (*s, p.y, p.x))
    }
}
