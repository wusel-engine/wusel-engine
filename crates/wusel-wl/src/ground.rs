// Copyright (C) 2002-2026 by the Widelands Development Team
//
// Ported from Widelands (https://github.com/widelands/widelands), commit 9746dcea8b5c
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! The land: heights, terrains, resources, what stands where, and what that
//! allows. Also the search for ways and places.

use crate::arena::Id;
use crate::ports::Ports;
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashSet};
use wusel_formats_wl::model::{Data, ResourceId, TerrainId, TerrainKind};
use wusel_threads::pieces::Pieces;
pub use wusel_s2::geometry::{Dir, Pt, Size};

/// What a node allows: bits of [`Node::caps`]. The two lowest are a number,
/// the size of the building that fits.
pub mod caps {
    pub const SMALL: u8 = 1;
    pub const MEDIUM: u8 = 2;
    pub const BIG: u8 = 3;
    pub const SIZE: u8 = 3;
    pub const FLAG: u8 = 4;
    pub const MINE: u8 = 8;
    pub const PORT: u8 = 16;
    pub const WALK: u8 = 32;
    pub const SWIM: u8 = 64;
    /// Any building.
    pub const BUILDING: u8 = SIZE | MINE | PORT;
}

/// What stands on a node, as far as the land cares.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    /// Trees, rocks, fields …
    Nature,
    Flag,
    Road,
    Waterway,
    Building,
    Dock,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Standing {
    pub id: Id,
    pub kind: Kind,
    /// 0 to 3. Things without a size are in nobody's way.
    pub size: u8,
    pub passable: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Node {
    pub height: u8,
    /// The right and the lower triangle, numbers of `Data::terrains`.
    pub terrains: [u16; 2],
    pub resource: Option<ResourceId>,
    pub amount: u8,
    /// Before anybody took some.
    pub at_first: u8,
    /// 0: nobody.
    pub owner: u8,
    /// Belongs to its owner, but a neighbour does not.
    pub border: bool,
    pub caps: u8,
    /// If nothing stood anywhere.
    pub max_caps: u8,
    pub standing: Option<Standing>,
    /// Who walks here, the last one that came first.
    pub bobs: Vec<Id>,
}

const WATER: u8 = 1;
const UNWALKABLE: u8 = 2;
const UNREACHABLE: u8 = 4;
const MINEABLE: u8 = 8;
/// Land for roads, but not for buildings.
const WALKABLE: u8 = 16;

pub const MAX_HEIGHT: u8 = 60;
/// Milliseconds for a step on flat ground.
pub const STEP: i32 = 1800;

/// Milliseconds for a step that leads up by `slope`.
pub fn step_time(slope: i32) -> i32 {
    let d = |s: i32| (s + 8) * (s + 7);
    STEP * (100 + d(slope.max(-8)) - d(0)) / 100
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Ground {
    pub size: Size,
    nodes: Pieces<Node, 64>,
    /// By terrain: bits.
    is: Vec<u8>,
    pub port_spaces: Ports,
    /// How much neighbours may differ when somebody changes the land.
    pub steepest: u8,
}

/// Which steps are allowed on a way.
#[derive(Clone, Copy)]
pub enum Steps<'a> {
    /// Where one of these bits is. Who swims may get out at the end.
    Usual(u8),
    /// Also onto a node that is blocked, and from there out again; `last`:
    /// only at the end of the way.
    Onto { caps: u8, last: bool },
    /// For a new road of the player.
    Road { player: u8, caps: u8 },
    Ferry,
    /// Like the first, and only on these nodes.
    Within(u8, &'a HashSet<Pt>),
    /// Like the first, but not over these nodes.
    Except(u8, &'a HashSet<Pt>),
    /// A road that keeps off these nodes.
    RoadExcept { player: u8, caps: u8, not: &'a HashSet<Pt> },
    /// The same for a waterway.
    Waterway { player: u8, not: &'a HashSet<Pt> },
}

#[derive(Clone, Copy, PartialEq)]
enum At {
    First,
    Usual,
    Last,
}

/// How a way is chosen.
#[derive(Clone, Copy, Default)]
pub struct Wish {
    /// Give up when it takes longer than so many times the flat, straight
    /// way; 0: never.
    pub persist: i32,
    /// There and back count the same.
    pub both_ways: bool,
    /// Milliseconds more for each size of building that would fit there.
    pub spare_places: i32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Path {
    pub dirs: Vec<Dir>,
    /// Milliseconds.
    pub cost: i32,
}

#[derive(Clone, Copy, Default)]
struct Cell {
    round: u32,
    cost: i32,
    from: u8,
    closed: bool,
}

thread_local! {
    static CELLS: RefCell<(u32, Vec<Cell>)> = const { RefCell::new((0, Vec::new())) };
}

impl std::ops::Index<Pt> for Ground {
    type Output = Node;

    fn index(&self, p: Pt) -> &Node {
        &self.nodes[self.size.index(p)]
    }
}

impl std::ops::IndexMut<Pt> for Ground {
    fn index_mut(&mut self, p: Pt) -> &mut Node {
        let i = self.size.index(p);
        &mut self.nodes[i]
    }
}

/// For the order of nodes.
fn row(p: &Pt) -> (u16, u16) {
    (p.y, p.x)
}

impl Ground {
    /// Land where every node has its height and terrains. The nodes' caps are
    /// there after [`Ground::recalc_all`].
    pub fn new(size: Size, nodes: Vec<Node>, data: &Data, steepest: u8) -> Ground {
        let is = |k: &TerrainKind| match k {
            TerrainKind::Arable => 0,
            TerrainKind::Walkable => WALKABLE,
            TerrainKind::Water => WATER | UNWALKABLE,
            TerrainKind::Unreachable => UNREACHABLE | UNWALKABLE,
            TerrainKind::Mineable => MINEABLE,
            TerrainKind::Unwalkable => UNWALKABLE,
        };
        assert_eq!(nodes.len(), size.count());
        Ground { size, nodes: nodes.into(), is: data.terrains.iter().map(|t| is(&t.kind)).collect(), port_spaces: Ports::default(), steepest: steepest.max(1) }
    }

    pub fn next(&self, p: Pt, dir: Dir) -> Pt {
        self.size.neighbour(p, dir)
    }

    pub fn distance(&self, a: Pt, b: Pt) -> u32 {
        self.size.distance(a, b)
    }

    /// The node and all up to `radius` steps away.
    pub fn region(&self, center: Pt, radius: u32) -> impl Iterator<Item = Pt> + use<> {
        std::iter::once(center).chain(self.size.around(center, radius))
    }

    fn bits(&self, p: Pt, triangle: usize) -> u8 {
        self.is.get(usize::from(self[p].terrains[triangle])).copied().unwrap_or(UNREACHABLE | UNWALKABLE)
    }

    pub fn unwalkable(&self, p: Pt, triangle: usize) -> bool {
        self.bits(p, triangle) & UNWALKABLE != 0
    }

    /// The six triangles around a node, as (node, right or lower one).
    pub fn triangles(&self, p: Pt) -> [(Pt, usize); 6] {
        let (nw, ne, w) = (self.next(p, Dir::NW), self.next(p, Dir::NE), self.next(p, Dir::W));
        [(ne, 1), (nw, 0), (nw, 1), (w, 0), (p, 1), (p, 0)]
    }

    pub fn terrains_around(&self, p: Pt) -> [TerrainId; 6] {
        self.triangles(p).map(|(q, t)| TerrainId(self[q].terrains[t]))
    }

    fn around(&self, p: Pt) -> [u8; 6] {
        self.triangles(p).map(|(q, t)| self.bits(q, t))
    }

    pub fn beside_water(&self, p: Pt) -> bool {
        self.around(p).iter().any(|b| b & WATER != 0)
    }

    pub fn walkable(&self, p: Pt) -> bool {
        self[p].caps & caps::WALK != 0
    }

    pub fn swimmable(&self, p: Pt) -> bool {
        self[p].caps & caps::SWIM != 0
    }

    /// Belongs to the player and is no border.
    pub fn inside(&self, p: Pt, player: u8) -> bool {
        self[p].owner == player && !self[p].border
    }

    // ------------------------------------------------------------ caps

    /// First what does not depend on the caps of others.
    fn caps_alone(&self, p: Pt, real: bool) -> u8 {
        let around = self.around(p);
        let count = |bit: u8| around.iter().filter(|b| *b & bit != 0).count();
        let mut c = 0;
        if count(UNWALKABLE) < 6 {
            c |= caps::WALK;
        }
        if count(WATER) == 6 {
            c |= caps::SWIM;
        }
        if count(UNREACHABLE) > 0 {
            c = 0;
        }
        if real
            && let Some(s) = self[p].standing
            && !matches!(s.kind, Kind::Road | Kind::Waterway)
            && s.size > 0
        {
            return if s.passable { c } else { 0 };
        }
        // two flags are never neighbours
        let flag_near = || self.size.neighbours(p).iter().any(|q| self.flag(*q).is_some());
        if c & caps::WALK != 0 && !(real && flag_near()) {
            c |= caps::FLAG;
        }
        c
    }

    pub fn flag(&self, p: Pt) -> Option<Id> {
        self[p].standing.filter(|s| s.kind == Kind::Flag).map(|s| s.id)
    }

    /// Then which buildings fit; `alone` is from the first function.
    /// `ports`: the places for ports that are asked for, in order of [`row`].
    fn caps_full(&self, p: Pt, real: bool, alone: u8, ports: &[Pt]) -> u8 {
        let door = self.next(p, Dir::SE);
        let door_fine = if real {
            self[door].caps & caps::FLAG != 0 || self.flag(door).is_some()
        } else {
            self.caps_alone(door, false) & caps::FLAG != 0
        };
        if !door_fine {
            return alone;
        }
        let (mut fits, mine) = self.fits(p, true, real, alone);
        if fits == 0 {
            return alone;
        }
        if fits == caps::BIG && [Dir::W, Dir::NW, Dir::NE].iter().any(|d| self.fits(self.next(p, *d), false, real, alone).0 < caps::BIG) {
            fits = caps::MEDIUM;
        }
        // people can still walk around it
        use Dir::*;
        if fits == caps::BIG && !self.ring_open(door, &[NE, NE, NW, W, W, SW, SW, SE, E, E]) {
            fits = caps::MEDIUM;
        }
        if fits < caps::BIG && !self.ring_open(door, &[NE, NW, W, SW, SE, E]) {
            return alone;
        }
        let up = |q: Pt| i32::from(self[q].height) - i32::from(self[p].height);
        if mine {
            return if up(door) < 4 { alone | caps::MINE } else { alone };
        }
        let slope = self.size.neighbours(p).into_iter().map(|q| up(q).abs()).max().unwrap_or(0);
        if slope >= 4 || up(door).abs() >= 2 {
            return alone;
        }
        if slope >= 3 || (fits >= caps::MEDIUM && self.size.rings(p, 2).any(|(q, r)| r == 2 && up(q).abs() >= 3)) {
            fits = caps::SMALL;
        }
        let port = fits == caps::BIG && ports.binary_search_by_key(&row(&p), row).is_ok() && !self.docks(p, !real).is_empty();
        alone | fits | if port { caps::PORT } else { 0 }
    }

    /// The size that terrain and neighbours allow, and whether it is a mine.
    /// `nature`: trees and rocks need more distance.
    fn fits(&self, p: Pt, nature: bool, real: bool, alone: u8) -> (u8, bool) {
        let walk = if real { self[p].caps } else { alone } & caps::WALK != 0;
        if !walk || (real && self[p].standing.is_some_and(|s| s.size > 0)) {
            return (0, false);
        }
        let around = self.around(p);
        let mines = around.iter().filter(|b| *b & MINEABLE != 0).count();
        if around.iter().any(|b| b & (WATER | UNWALKABLE | WALKABLE) != 0) || (mines > 0 && mines < 6) {
            return (0, mines == 6);
        }
        let mut fits = caps::BIG;
        if real {
            for q in self.size.neighbours(p) {
                if let Some(s) = self[q].standing.filter(|s| s.size > 0) {
                    let size = s.size + u8::from(nature && s.kind == Kind::Nature);
                    fits = fits.min((caps::BIG + 1).saturating_sub(size));
                }
            }
        }
        (fits, mines == 6)
    }

    fn ring_open(&self, start: Pt, way: &[Dir]) -> bool {
        let mut at = start;
        let open = |p: Pt| self[p].max_caps & caps::WALK != 0;
        open(start)
            && way.iter().all(|d| {
                at = self.next(at, *d);
                open(at)
            })
    }

    /// Where the docks of a port at `p` lie: two at most. `anyway`: without
    /// looking at who and what is there.
    pub fn docks(&self, p: Pt, anyway: bool) -> Vec<Pt> {
        use Dir::*;
        const AROUND: [Dir; 16] = [NE, NE, NE, NW, NW, W, W, W, SW, SW, SW, SE, SE, E, E, E];
        let mut at = self.next(self.next(p, SE), SE);
        let owner = self[at].owner;
        let mut out = Vec::new();
        for d in AROUND {
            let n = &self[at];
            if anyway {
                if n.max_caps & caps::SWIM != 0 {
                    return vec![at];
                }
            } else if n.caps & (caps::SWIM | caps::WALK) == caps::SWIM && n.standing.is_none() && (owner == 0 || (n.owner == owner && !n.border)) {
                out.push(at);
                if out.len() == 2 {
                    break;
                }
            }
            at = self.next(at, d);
        }
        out
    }

    /// After something was put up, taken away or changed within `radius`.
    pub fn recalc(&mut self, center: Pt, radius: u32) {
        let all: Vec<Pt> = self.region(center, radius).collect();
        // (a large land repeated many times has thousands of them: not one search for every node)
        let ports = all.iter().copied().filter(|p| self.port_spaces.contains(*p)).collect();
        self.recalc_nodes(&all, ports);
    }

    pub fn recalc_all(&mut self) {
        let all: Vec<Pt> = self.size.points().collect();
        self.recalc_nodes(&all, self.port_spaces.to_vec());
    }

    /// `ports`: which of `all` are places for ports.
    fn recalc_nodes(&mut self, all: &[Pt], mut ports: Vec<Pt>) {
        ports.sort_unstable_by_key(row);
        let mut alone = Vec::with_capacity(all.len());
        for &p in all {
            let owner = self[p].owner;
            let border = owner != 0 && self.size.neighbours(p).iter().any(|q| self[*q].owner != owner);
            let max = self.caps_alone(p, false);
            let real = self.caps_alone(p, true);
            let n = &mut self[p];
            (n.border, n.caps, n.max_caps) = (border, real, max);
            alone.push(max);
        }
        for (&p, alone) in all.iter().zip(alone) {
            let real = self.caps_full(p, true, self[p].caps, &ports);
            let max = self.caps_full(p, false, alone, &ports);
            let n = &mut self[p];
            (n.caps, n.max_caps) = (real, max);
        }
    }

    pub fn put(&mut self, p: Pt, s: Standing) {
        self[p].standing = Some(s);
        if s.size > 0 {
            self.recalc(p, 2);
        }
    }

    /// Only if it is still there.
    pub fn take(&mut self, p: Pt, id: Id) {
        if let Some(s) = self[p].standing.filter(|s| s.id == id) {
            self[p].standing = None;
            if s.size > 0 {
                self.recalc(p, 2);
            }
        }
    }

    /// What the player may build here.
    pub fn caps_for(&self, player: u8, p: Pt) -> u8 {
        if !self.inside(p, player) {
            return 0;
        }
        let mut c = self[p].caps;
        if c & caps::BUILDING != 0 {
            if !self.inside(self.next(p, Dir::SE), player) {
                c &= !caps::BUILDING;
            }
            // (big ones would reach over the border)
            if c & caps::SIZE == caps::BIG && [Dir::NE, Dir::NW, Dir::W].iter().any(|d| !self.inside(self.next(p, *d), player)) {
                c &= !(caps::SMALL | caps::PORT);
            }
        }
        c
    }

    // ------------------------------------------------------------ height

    /// Brings the node to `height`, and those around it as near as they have
    /// to be.
    pub fn set_height(&mut self, p: Pt, height: u8) {
        self[p].height = height.min(MAX_HEIGHT);
        let mut radius = 2;
        let mut todo = vec![p];
        while let Some(p) = todo.pop() {
            let h = self[p].height;
            for q in self.size.neighbours(p) {
                let new = self[q].height.clamp(h.saturating_sub(self.steepest), h.saturating_add(self.steepest));
                if new != self[q].height {
                    self[q].height = new;
                    radius += 1;
                    todo.push(q);
                }
            }
        }
        let radius = radius.min(u32::from(self.size.w.min(self.size.h)) / 2 - 1);
        self.recalc(p, radius);
    }

    pub fn slope(&self, from: Pt, dir: Dir) -> i32 {
        i32::from(self[self.next(from, dir)].height) - i32::from(self[from].height)
    }

    /// Milliseconds for the step.
    pub fn cost(&self, from: Pt, dir: Dir) -> i32 {
        step_time(self.slope(from, dir))
    }

    pub fn cost_both(&self, from: Pt, dir: Dir) -> i32 {
        let s = self.slope(from, dir);
        (step_time(s) + step_time(-s)) / 2
    }

    // ------------------------------------------------------------ ways

    fn may_step(&self, steps: Steps, from: Pt, to: Pt, dir: Dir, at: At) -> bool {
        let (here, there) = (self[from].caps, self[to].caps);
        match steps {
            Steps::Usual(c) => there & c != 0 || (at == At::Last && there & caps::WALK != 0 && here & c & caps::SWIM != 0),
            Steps::Within(c, nodes) => nodes.contains(&to) && self.may_step(Steps::Usual(c), from, to, dir, at),
            Steps::Except(c, nodes) => (at == At::Last || !nodes.contains(&to)) && self.may_step(Steps::Usual(c), from, to, dir, at),
            Steps::Onto { caps: c, last } => {
                if !last && at != At::First && here & c == 0 {
                    return false;
                }
                there & c != 0 || ((!last || at == At::Last) && here & c != 0)
            }
            Steps::RoadExcept { player, caps, not } => !not.contains(&to) && self.may_step(Steps::Road { player, caps }, from, to, dir, at),
            Steps::Waterway { player, not } => {
                let road = Steps::RoadExcept { player, caps: caps::SWIM | caps::WALK, not };
                self.may_step(Steps::Ferry, from, to, dir, at) && self.may_step(road, from, to, dir, at)
            }
            Steps::Road { player, caps: c } => {
                let there = self.caps_for(player, to);
                if there & c == 0 && (there & caps::WALK == 0 || self.caps_for(player, from) & c & caps::SWIM == 0) {
                    return false;
                }
                match self[to].standing.filter(|s| s.size > 0) {
                    None => true,
                    Some(s) => at == At::Last && (s.kind == Kind::Flag || (s.kind == Kind::Road && there & caps::FLAG != 0)),
                }
            }
            Steps::Ferry => {
                if there & (caps::WALK | caps::SWIM) == 0 {
                    return false;
                }
                if (here | there) & caps::SWIM != 0 {
                    return true;
                }
                // between two triangles of water
                let (d, r) = match dir {
                    Dir::NE => (to, self.next(from, Dir::NW)),
                    Dir::SW => (from, self.next(from, Dir::W)),
                    Dir::NW => (to, to),
                    Dir::SE => (from, from),
                    Dir::E => (self.next(from, Dir::NE), from),
                    Dir::W => (self.next(from, Dir::NW), to),
                };
                self.bits(d, 1) & WATER != 0 && self.bits(r, 0) & WATER != 0
            }
        }
    }

    pub fn reach_by_water(&self, p: Pt) -> bool {
        self.swimmable(p) || (self.walkable(p) && self.size.neighbours(p).iter().any(|q| self.swimmable(*q)))
    }

    /// A ferry can go this way.
    pub fn ferry_steps(&self, from: Pt, dir: Dir) -> bool {
        self.may_step(Steps::Ferry, from, self.next(from, dir), dir, At::Usual)
    }

    pub fn reach_by_ferry(&self, p: Pt) -> bool {
        self.may_end(Steps::Ferry, p)
    }

    /// Whether it makes sense to look for a way there.
    fn may_end(&self, steps: Steps, p: Pt) -> bool {
        match steps {
            Steps::Usual(c) | Steps::Except(c, _) | Steps::Road { caps: c, .. } | Steps::RoadExcept { caps: c, .. } => {
                self[p].caps & c != 0 || (c & caps::SWIM != 0 && self.walkable(p) && self.reach_by_water(p))
            }
            Steps::Within(c, nodes) => nodes.contains(&p) && self.may_end(Steps::Usual(c), p),
            Steps::Onto { .. } => true,
            Steps::Ferry | Steps::Waterway { .. } => self.swimmable(p) || (self.walkable(p) && Dir::ALL.iter().any(|d| self.may_step(Steps::Ferry, p, self.next(p, *d), *d, At::Usual))),
        }
    }

    /// The fastest way, if there is one.
    pub fn path(&self, from: Pt, to: Pt, steps: Steps, wish: Wish) -> Option<Path> {
        if from == to {
            return Some(Path::default());
        }
        if !self.may_end(steps, to) {
            return None;
        }
        let least = |p: Pt| self.distance(p, to) as i32 * step_time(-8);
        let limit = if wish.persist > 0 { wish.persist * self.distance(from, to) as i32 * STEP } else { i32::MAX };
        CELLS.with_borrow_mut(|(round, cells)| {
            if cells.len() < self.nodes.len() {
                cells.resize(self.nodes.len(), Cell::default());
            }
            *round = round.wrapping_add(1);
            if *round == 0 {
                cells.fill(Cell::default());
                *round = 1;
            }
            let round = *round;
            let mut open = BinaryHeap::new();
            cells[self.size.index(from)] = Cell { round, cost: 0, from: 6, closed: false };
            // (the running number makes the order the same everywhere)
            let mut n = 0u32;
            open.push(Reverse((least(from), n, from.y, from.x)));
            while let Some(Reverse((_, _, y, x))) = open.pop() {
                let here = Pt::new(x, y);
                let i = self.size.index(here);
                if std::mem::replace(&mut cells[i].closed, true) {
                    continue;
                }
                let cost = cells[i].cost;
                if cost > limit {
                    return None;
                }
                if here == to {
                    let mut dirs = Vec::new();
                    let mut at = to;
                    while at != from {
                        let d = Dir::from_index(cells[self.size.index(at)].from.into());
                        dirs.push(d);
                        at = self.next(at, d.opposite());
                    }
                    dirs.reverse();
                    return Some(Path { dirs, cost });
                }
                // not always the same direction first
                use Dir::*;
                let order = if (x + y) & 1 != 0 { [NW, NE, E, SE, SW, W] } else { [NW, W, SW, SE, E, NE] };
                for d in order {
                    let q = self.next(here, d);
                    let j = self.size.index(q);
                    let known = cells[j].round == round;
                    if known && cells[j].closed {
                        continue;
                    }
                    let at = if q == to {
                        At::Last
                    } else if here == from {
                        At::First
                    } else {
                        At::Usual
                    };
                    if !self.may_step(steps, here, q, d, at) {
                        continue;
                    }
                    let mut c = cost + if wish.both_ways { self.cost_both(here, d) } else { self.cost(here, d) };
                    if wish.spare_places > 0 {
                        let k = self[q].caps;
                        let score = i32::from(k & caps::SIZE) + i32::from(k & caps::MINE != 0) + 9 * i32::from(k & caps::PORT != 0);
                        c += score * wish.spare_places;
                    }
                    if !known || c < cells[j].cost {
                        cells[j] = Cell { round, cost: c, from: d as u8, closed: false };
                        n += 1;
                        open.push(Reverse((c + least(q), n, q.y, q.x)));
                    }
                }
            }
            None
        })
    }

    /// Everything that can be reached without leaving the circle, from its
    /// middle outwards.
    pub fn reachable(&self, center: Pt, radius: u32, steps: Steps) -> Vec<Pt> {
        let mut seen = HashSet::from([center]);
        let mut out = vec![center];
        let mut i = 0;
        while i < out.len() {
            let p = out[i];
            i += 1;
            for d in Dir::ALL {
                let q = self.next(p, d);
                if !seen.contains(&q) && self.distance(center, q) <= radius && self.may_step(steps, p, q, d, if p == center { At::First } else { At::Usual }) {
                    seen.insert(q);
                    out.push(q);
                }
            }
        }
        out
    }

    /// The nodes in the order in which Widelands' own search comes past them:
    /// always onwards from the newest one, and some nodes several times. Who
    /// takes any of these at random finds those more often, which farms and
    /// foresters have their yields from.
    pub fn visits(&self, center: Pt, radius: u32, steps: Steps) -> Vec<Pt> {
        const AROUND: [Dir; 6] = [Dir::NE, Dir::E, Dir::SE, Dir::SW, Dir::W, Dir::NW];
        let mut done = HashSet::new();
        let mut open = vec![center];
        let mut out = Vec::new();
        while let Some(p) = open.pop() {
            out.push(p);
            done.insert(p);
            let at = if p == center { At::First } else { At::Usual };
            for d in AROUND {
                let q = self.next(p, d);
                if !done.contains(&q) && self.distance(center, q) <= radius && self.may_step(steps, p, q, d, at) {
                    open.push(q);
                }
            }
        }
        out
    }

    /// For animals and trees that need room: a worker can stand there, and
    /// all neighbours stay land. Without `land` it is the shore instead.
    pub fn has_space(&self, p: Pt, land: bool) -> bool {
        self.walkable(p)
            && self.size.neighbours(p).iter().fold(land, |out, q| if land { out && self[*q].max_caps & caps::WALK != 0 } else { out || self.swimmable(*q) })
    }

    /// Military influence of a building at `center` on a node.
    pub fn influence(&self, p: Pt, center: Pt, radius: u32) -> u32 {
        let near = |a: u16, b: u16, size: u16| {
            let d = u32::from(a.abs_diff(b));
            d.min(u32::from(size).abs_diff(d))
        };
        let far = near(p.x, center.x, self.size.w).max(near(p.y, center.y, self.size.h));
        const MOST: u32 = 32;
        let i = match far {
            f if f > radius => 0,
            0 => MOST,
            f => MOST.saturating_sub(f),
        };
        i * i
    }
}
