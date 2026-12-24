// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Points, directions and distances on a map whose odd rows are shifted half a node to the
//! right and which wraps around at all four edges.
//!
//! The worlds of the first game lean: whoever leaves them at the lower edge comes in at the
//! upper one some nodes further on ([`Size::shift`]).

use crate::table::Key;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub struct Pt {
    pub x: u16,
    pub y: u16,
}

impl std::fmt::Debug for Pt {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "({}, {})", self.x, self.y)
    }
}

impl Pt {
    pub fn new(x: u16, y: u16) -> Self {
        Self { x, y }
    }
}

/// The six neighbours, clockwise from west.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Dir {
    W,
    NW,
    NE,
    E,
    SE,
    SW,
}

impl Dir {
    pub const ALL: [Self; 6] = [Self::W, Self::NW, Self::NE, Self::E, Self::SE, Self::SW];

    pub fn from_index(i: u32) -> Self {
        Self::ALL[(i % 6) as usize]
    }

    /// `steps` further clockwise.
    pub fn turn(self, steps: u32) -> Self {
        Self::from_index(self as u32 + steps)
    }

    pub fn opposite(self) -> Self {
        self.turn(3)
    }

    /// All six, starting with this one.
    pub fn around(self) -> [Self; 6] {
        std::array::from_fn(|i| self.turn(i as u32))
    }
}

impl Key for Dir {
    fn key(self) -> usize {
        self as usize
    }
}

/// Steps for so many half nodes to the side and so many rows.
fn steps(dx: i32, dy: i32) -> i32 {
    let (dx, dy) = (dx.abs(), dy.abs());
    dy + (dx - dy).max(0) / 2
}

/// Largest map side in nodes: as far as numbers for places go, with room for the sums of two.
pub const MAX_SIZE: u16 = i16::MAX as u16;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Size {
    pub w: u16,
    pub h: u16,
    /// Below the lowest row lies the uppermost one, this many nodes further to the left: node
    /// `(x, h)` is node `(x + shift, 0)`. 0 on the maps of Settlers II.
    pub shift: u16,
}

impl Size {
    pub const fn new(w: u16, h: u16) -> Self {
        Self { w, h, shift: 0 }
    }

    /// The same for a world that leans; `shift` is less than the width.
    pub const fn leaning(w: u16, h: u16, shift: u16) -> Self {
        Self { w, h, shift }
    }

    pub fn count(self) -> usize {
        usize::from(self.w) * usize::from(self.h)
    }

    pub fn index(self, p: Pt) -> usize {
        usize::from(p.y) * usize::from(self.w) + usize::from(p.x)
    }

    pub fn point(self, index: usize) -> Pt {
        let w = usize::from(self.w);
        Pt::new((index % w) as u16, (index / w) as u16)
    }

    pub fn contains(self, p: Pt) -> bool {
        p.x < self.w && p.y < self.h
    }

    /// Brings any coordinates into the map.
    pub fn wrap(self, x: i32, y: i32) -> Pt {
        let x = x + y.div_euclid(i32::from(self.h)) * i32::from(self.shift);
        Pt::new(x.rem_euclid(i32::from(self.w)) as u16, y.rem_euclid(i32::from(self.h)) as u16)
    }

    pub fn points(self) -> impl Iterator<Item = Pt> {
        (0..self.h).flat_map(move |y| (0..self.w).map(move |x| Pt::new(x, y)))
    }

    pub fn neighbour(self, p: Pt, dir: Dir) -> Pt {
        if self.shift != 0 && (p.y == 0 || p.y == self.h - 1) {
            return self.neighbour_across(p, dir);
        }
        let odd = p.y & 1 == 1;
        let left = if p.x == 0 { self.w - 1 } else { p.x - 1 };
        let right = if p.x == self.w - 1 { 0 } else { p.x + 1 };
        let up = if p.y == 0 { self.h - 1 } else { p.y - 1 };
        let down = if p.y == self.h - 1 { 0 } else { p.y + 1 };
        match dir {
            Dir::W => Pt::new(left, p.y),
            Dir::NW => Pt::new(if odd { p.x } else { left }, up),
            Dir::NE => Pt::new(if odd { right } else { p.x }, up),
            Dir::E => Pt::new(right, p.y),
            Dir::SE => Pt::new(if odd { right } else { p.x }, down),
            Dir::SW => Pt::new(if odd { p.x } else { left }, down),
        }
    }

    /// [`Size::neighbour`] from the first and last row of a leaning world.
    fn neighbour_across(self, p: Pt, dir: Dir) -> Pt {
        let (x, y, odd) = (i32::from(p.x), i32::from(p.y), i32::from(p.y & 1));
        let (x, y) = match dir {
            Dir::W => (x - 1, y),
            Dir::NW => (x - 1 + odd, y - 1),
            Dir::NE => (x + odd, y - 1),
            Dir::E => (x + 1, y),
            Dir::SE => (x + odd, y + 1),
            Dir::SW => (x - 1 + odd, y + 1),
        };
        self.wrap(x, y)
    }

    pub fn neighbours(self, p: Pt) -> [Pt; 6] {
        Dir::ALL.map(|d| self.neighbour(p, d))
    }

    /// The twelve nodes two steps away, clockwise from the west.
    pub fn neighbour2(self, p: Pt, dir: usize) -> Pt {
        const DY: [i32; 12] = [0, -1, -2, -2, -2, -1, 0, 1, 2, 2, 2, 1];
        let odd = i32::from(p.y & 1);
        let dx = match dir {
            0 => -2,
            1 | 11 => odd - 2,
            2 | 10 => -1,
            3 | 9 => 0,
            4 | 8 => 1,
            5 | 7 => 1 + odd,
            _ => 2,
        };
        self.wrap(i32::from(p.x) + dx, i32::from(p.y) + DY[dir.min(11)])
    }

    pub fn distance(self, a: Pt, b: Pt) -> u32 {
        if self.shift != 0 {
            return self.distance_leaning(a, b);
        }
        let (ax, ay, bx, by) = (i32::from(a.x), i32::from(a.y), i32::from(b.x), i32::from(b.y));
        let mut dx = (ax - bx) * 2 + (ay & 1) - (by & 1);
        let mut dy = (ay - by).abs() * 2;
        if dy > i32::from(self.h) {
            dy = i32::from(self.h) * 2 - dy;
        }
        dx = dx.abs();
        if dx > i32::from(self.w) {
            dx = i32::from(self.w) * 2 - dx;
        }
        dx -= dy / 2;
        ((dy + dx.max(0)) / 2) as u32
    }

    /// [`Size::distance`] in a leaning world: the shortest of the ways over its edges.
    fn distance_leaning(self, a: Pt, b: Pt) -> u32 {
        let (dx, dy) = self.way(a, b);
        steps(dx, dy) as u32
    }

    /// The short way from one node to another: half nodes to the side, and rows.
    fn way(self, a: Pt, b: Pt) -> (i32, i32) {
        let (w, h) = (2 * i32::from(self.w), i32::from(self.h));
        let side = |p: Pt| 2 * i32::from(p.x) + i32::from(p.y & 1);
        let short = |x: i32| (x + w / 2).rem_euclid(w) - w / 2;
        (-1..=1)
            .map(|round| {
                // (the node b as it is seen so many worlds further down)
                let dx = side(b) - 2 * round * i32::from(self.shift) - side(a);
                (short(dx), i32::from(b.y) + round * h - i32::from(a.y))
            })
            .min_by_key(|&(dx, dy)| steps(dx, dy))
            .unwrap_or_default()
    }

    /// The straight way, not the steps: nodes, rounded down.
    pub fn straight(self, a: Pt, b: Pt) -> u32 {
        let (half, rows) = self.way(a, b);
        ((half * half + 4 * rows * rows) as u32 / 4).isqrt()
    }

    /// Does the shortest way between two nodes stay on this side of the map's edges? `distance`
    /// is its length. (A leaning world has no edges.)
    pub fn on_one_sheet(self, a: Pt, b: Pt, distance: u32) -> bool {
        let side = |p: Pt| 2 * i32::from(p.x) + i32::from(p.y & 1);
        self.shift != 0 || steps(side(b) - side(a), i32::from(b.y) - i32::from(a.y)) as u32 == distance
    }

    /// The node half way between two others.
    pub fn middle(self, a: Pt, b: Pt) -> Pt {
        let (dx, dy) = self.way(a, b);
        let (y, side) = (i32::from(a.y) + dy / 2, 2 * i32::from(a.x) + i32::from(a.y & 1) + dx / 2);
        self.wrap((side - (y & 1)).div_euclid(2), y)
    }

    /// All nodes from 1 to `radius` steps away with their distance: ring by ring, each ring
    /// from its western corner clockwise. The order matters, many searches take the first hit.
    pub fn rings(self, center: Pt, radius: u32) -> impl Iterator<Item = (Pt, u32)> {
        let mut corner = center;
        (1..=radius).flat_map(move |r| {
            corner = self.neighbour(corner, Dir::W);
            let mut at = corner;
            Dir::NE.around().into_iter().flat_map(move |dir| (0..r).map(move |_| (dir, r))).map(move |(dir, r)| {
                let here = at;
                at = self.neighbour(at, dir);
                (here, r)
            })
        })
    }

    /// Like [`Self::rings`], without the distances.
    pub fn around(self, center: Pt, radius: u32) -> impl Iterator<Item = Pt> {
        self.rings(center, radius).map(|(p, _)| p)
    }

    /// The points and all their neighbours, each once, sorted by row and column.
    pub fn with_neighbours(self, points: &[Pt]) -> Vec<Pt> {
        let mut all = Vec::with_capacity(points.len() * 2);
        for &p in points {
            all.push(p);
            all.extend(self.neighbours(p));
        }
        all.sort_by_key(|p| (p.y, p.x));
        all.dedup();
        all
    }

    /// The point a route leads to.
    pub fn follow(self, start: Pt, route: &[Dir]) -> Pt {
        route.iter().fold(start, |p, &d| self.neighbour(p, d))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: Size = Size::new(20, 16);
    const LEANING: Size = Size::leaning(20, 16, 8);

    #[test]
    fn going_back_leads_home() {
        for size in [SIZE, LEANING] {
            for p in size.points() {
                for d in Dir::ALL {
                    let n = size.neighbour(p, d);
                    assert_eq!(size.neighbour(n, d.opposite()), p);
                    assert_eq!(size.distance(p, n), 1);
                }
            }
        }
    }

    #[test]
    fn middles() {
        for size in [SIZE, LEANING] {
            for a in size.points().step_by(7) {
                for b in size.points().step_by(5) {
                    let (whole, middle) = (size.distance(a, b), size.middle(a, b));
                    let parts = [size.distance(a, middle), size.distance(middle, b)];
                    assert!(parts.iter().all(|&p| p <= whole / 2 + 1), "{a:?} {b:?} {middle:?}: {parts:?} of {whole}");
                }
            }
        }
    }

    #[test]
    fn a_leaning_world_goes_on_below() {
        assert_eq!(LEANING.wrap(3, 16), Pt::new(11, 0));
        assert_eq!(LEANING.wrap(3, -1), Pt::new(15, 15));
        assert_eq!(LEANING.neighbour(Pt::new(3, 15), Dir::SW), Pt::new(11, 0));
        assert_eq!(LEANING.neighbour(Pt::new(11, 0), Dir::NE), Pt::new(3, 15));
    }

    #[test]
    fn rings_hold_every_node_once_at_its_distance() {
        for size in [SIZE, LEANING] {
            for start in [Pt::new(0, 0), Pt::new(5, 7), Pt::new(19, 15)] {
                let all: Vec<_> = size.rings(start, 4).collect();
                assert_eq!(all.len(), 6 * (1 + 2 + 3 + 4));
                for &(p, r) in &all {
                    assert_eq!(size.distance(start, p), r);
                    assert_eq!(all.iter().filter(|(q, _)| *q == p).count(), 1);
                }
                assert_eq!(all[0].0, size.neighbour(start, Dir::W));
                assert_eq!(all[1].0, size.neighbour(start, Dir::NW));
            }
        }
    }

    #[test]
    fn second_ring_matches() {
        for start in [Pt::new(3, 2), Pt::new(3, 3), Pt::new(0, 0), Pt::new(19, 15)] {
            let ring: Vec<_> = SIZE.rings(start, 2).skip(6).map(|(p, _)| p).collect();
            let direct: Vec<_> = (0..12).map(|i| SIZE.neighbour2(start, i)).collect();
            assert_eq!(ring, direct);
        }
    }
}
