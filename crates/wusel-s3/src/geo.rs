// Copyright (c) 2015 - 2018
//
// Ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
//
// SPDX-License-Identifier: GPL-3.0-or-later AND MIT

//! Places on the hexagonal map. Rows are shifted by half a tile to the right
//! for every step up, so a place has six neighbours:
//!
//! ```text
//!    (x-1,y-1)  (x,y-1)          NW   NE
//!  (x-1,y)  (x,y)  (x+1,y)      W   .   E
//!       (x,y+1)  (x+1,y+1)        SW   SE
//! ```

use serde::{Deserialize, Serialize};

/// A place on the map. May lie outside of it: ask the ground.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Pos {
    pub x: i16,
    pub y: i16,
}

/// Shorthand for [`Pos::new`].
pub fn at(x: i32, y: i32) -> Pos {
    Pos::new(x, y)
}

impl Pos {
    pub fn new(x: i32, y: i32) -> Self {
        let clamp = |v: i32| v.clamp(i16::MIN as i32, i16::MAX as i32) as i16;
        Pos { x: clamp(x), y: clamp(y) }
    }

    pub fn xy(self) -> (i32, i32) {
        (self.x as i32, self.y as i32)
    }

    pub fn plus(self, (dx, dy): (i32, i32)) -> Self {
        Pos::new(self.x as i32 + dx, self.y as i32 + dy)
    }

    pub fn step(self, dir: Dir) -> Self {
        self.plus(dir.delta())
    }

    pub fn steps(self, dir: Dir, count: i32) -> Self {
        let (dx, dy) = dir.delta();
        self.plus((dx * count, dy * count))
    }

    /// Steps needed to walk to `other` over free ground.
    pub fn distance(self, other: Pos) -> i32 {
        grid_distance(other.x as i32 - self.x as i32, other.y as i32 - self.y as i32)
    }

    /// Square of the distance in map coordinates, used to compare what is nearer.
    pub fn square(self, other: Pos) -> i32 {
        let (dx, dy) = (other.x as i32 - self.x as i32, other.y as i32 - self.y as i32);
        dx * dx + dy * dy
    }

    /// The six neighbours, in the order of [`Dir::ALL`].
    pub fn neighbours(self) -> impl Iterator<Item = Pos> {
        Dir::ALL.into_iter().map(move |d| self.step(d))
    }
}

pub fn grid_distance(dx: i32, dy: i32) -> i32 {
    if dx * dy > 0 { dx.abs().max(dy.abs()) } else { dx.abs() + dy.abs() }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum Dir {
    #[default]
    NorthEast,
    East,
    SouthEast,
    SouthWest,
    West,
    NorthWest,
}

impl Dir {
    pub const ALL: [Dir; 6] =
        [Dir::NorthEast, Dir::East, Dir::SouthEast, Dir::SouthWest, Dir::West, Dir::NorthWest];

    pub fn delta(self) -> (i32, i32) {
        match self {
            Dir::NorthEast => (0, -1),
            Dir::East => (1, 0),
            Dir::SouthEast => (1, 1),
            Dir::SouthWest => (0, 1),
            Dir::West => (-1, 0),
            Dir::NorthWest => (-1, -1),
        }
    }

    /// Turns clockwise by `sixths` of a circle; negative turns the other way.
    pub fn turned(self, sixths: i32) -> Dir {
        Dir::ALL[(self as i32 + sixths).rem_euclid(6) as usize]
    }

    pub fn opposite(self) -> Dir {
        self.turned(3)
    }

    /// The direction of a neighbour.
    pub fn between(from: Pos, to: Pos) -> Option<Dir> {
        Dir::ALL.into_iter().find(|&d| from.step(d) == to)
    }

    /// The direction that leads best from `from` to `to`.
    pub fn towards(from: Pos, to: Pos) -> Dir {
        Dir::of(to.x as i32 - from.x as i32, to.y as i32 - from.y as i32)
    }

    /// The direction closest to (dx, dy).
    pub fn of(dx: i32, dy: i32) -> Dir {
        // the borders lie at slopes of -1, tan 22.5° and tan 67.5°
        const T: i64 = 100_000;
        const LOW: i64 = 41_421;
        const HIGH: i64 = 241_421;
        if dx == 0 {
            return if dy < 0 { Dir::NorthEast } else { Dir::SouthWest };
        }
        // slope = dy / dx, with the sign of dx taken out
        let (run, rise) = (dx.abs() as i64, dy as i64 * dx.signum() as i64);
        let sector = if rise < -run {
            0
        } else if rise * T < LOW * run {
            1
        } else if rise * T < HIGH * run {
            2
        } else {
            3
        };
        if dx > 0 { Dir::ALL[sector] } else { Dir::ALL[(sector + 3) % 6] }
    }

    pub fn from_name(name: &str) -> Option<Dir> {
        Some(match name {
            "NORTH_EAST" => Dir::NorthEast,
            "EAST" => Dir::East,
            "SOUTH_EAST" => Dir::SouthEast,
            "SOUTH_WEST" => Dir::SouthWest,
            "WEST" => Dir::West,
            "NORTH_WEST" => Dir::NorthWest,
            _ => return None,
        })
    }
}

/// Walks the hexagonal rings around `center` from radius `min` to `max`
/// (both included), nearest first. Places may lie outside the map.
pub fn rings(center: Pos, min: i32, max: i32) -> impl Iterator<Item = Pos> {
    const WALK: [Dir; 6] = [Dir::SouthEast, Dir::SouthWest, Dir::West, Dir::NorthWest, Dir::NorthEast, Dir::East];
    let centre = (min <= 0 && max >= 0).then_some(center);
    centre.into_iter().chain((min.max(1)..=max).flat_map(move |radius| {
        let mut p = center.plus((0, -radius));
        WALK.into_iter().flat_map(move |d| std::iter::repeat_n(d, radius as usize)).map(move |d| {
            p = p.step(d);
            p
        })
    }))
}

/// One ring the way path searches walk it: from the top, against the clock.
pub fn search_ring(center: Pos, radius: i32) -> impl Iterator<Item = Pos> {
    const WALK: [Dir; 6] = [Dir::West, Dir::SouthWest, Dir::SouthEast, Dir::East, Dir::NorthEast, Dir::NorthWest];
    let mut p = center.plus((0, -radius));
    WALK.into_iter().flat_map(move |d| std::iter::repeat_n(d, radius.max(0) as usize)).map(move |d| {
        p = p.step(d);
        p
    })
}

/// Integer square root, rounded down.
pub fn isqrt(n: i64) -> i64 {
    if n <= 0 { 0 } else { n.isqrt() }
}

/// A circle as it looks on the screen (rows are closer together than
/// columns, and shifted).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Circle {
    pub center: Pos,
    pub radius: i32,
    /// Added to the square of the radius.
    more: i32,
}

impl Circle {
    pub fn new(center: Pos, radius: i32) -> Self {
        Circle { center, radius, more: 0 }
    }

    /// The land of a tower. The original counts it: the 3500 places nearest to
    /// a small tower, 4000 for a big one, 5000 for a castle. With the radii 31,
    /// 33 and 37 this is the same but for less than ten places on the edge.
    pub fn land(center: Pos, radius: i32) -> Self {
        Circle { center, radius, more: radius / 3 }
    }

    fn limit(&self) -> i32 {
        self.radius * self.radius + self.more
    }

    /// Square of the distance as seen on the screen, in tiles.
    pub fn square(a: Pos, b: Pos) -> i32 {
        let (dx, dy) = (b.x as i32 - a.x as i32, b.y as i32 - a.y as i32);
        dx * dx - dx * dy + dy * dy
    }

    pub fn contains(&self, p: Pos) -> bool {
        Self::square(self.center, p) <= self.limit()
    }

    /// All places in the circle, row by row. They may lie outside the map.
    pub fn places(self) -> impl Iterator<Item = Pos> {
        self.rows().flat_map(|(y, from, to)| (from..=to).map(move |x| at(x, y)))
    }

    /// (y, first x, last x) of every row.
    pub fn rows(self) -> impl Iterator<Item = (i32, i32, i32)> {
        let (cx, cy) = self.center.xy();
        let limit = self.limit() as i64;
        // |y| * 0.866 <= r
        let half = isqrt(4 * limit / 3);
        (-half..=half).map(move |dy| {
            // |2 dx - dy| <= sqrt(4 r² - 3 dy²)
            let w = isqrt(4 * limit - 3 * dy * dy);
            let from = (dy - w).div_euclid(2) + i64::from((dy - w).rem_euclid(2) != 0);
            let to = (dy + w).div_euclid(2);
            ((cy as i64 + dy) as i32, (cx as i64 + from) as i32, (cx as i64 + to) as i32)
        })
    }

    /// The outermost places, for drawing the circle.
    pub fn border(self) -> impl Iterator<Item = Pos> {
        self.places().filter(move |p| p.neighbours().any(|n| !self.contains(n)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn directions() {
        for d in Dir::ALL {
            let (dx, dy) = d.delta();
            assert_eq!(Dir::of(dx, dy), d);
            assert_eq!(Dir::of(dx * 9, dy * 9), d);
            assert_eq!(d.opposite().delta(), (-dx, -dy));
        }
        // JSettlers' borders: just below and above a slope of 0.41421
        assert_eq!(Dir::of(100, 41), Dir::East);
        assert_eq!(Dir::of(100, 42), Dir::SouthEast);
        assert_eq!(Dir::of(-100, -42), Dir::NorthWest);
        assert_eq!(Dir::of(100, -101), Dir::NorthEast);
        assert_eq!(Dir::of(100, -100), Dir::East);
    }

    #[test]
    fn distances() {
        assert_eq!(at(0, 0).distance(at(3, 3)), 3);
        assert_eq!(at(0, 0).distance(at(3, -3)), 6);
        assert_eq!(at(2, 5).distance(at(2, 5)), 0);
    }

    #[test]
    fn rings_are_complete() {
        let c = at(20, 20);
        let all: Vec<_> = rings(c, 0, 4).collect();
        assert_eq!(all.len(), 1 + 6 * (1 + 2 + 3 + 4));
        assert_eq!(all[0], c);
        for r in 1..5 {
            let mut ring: Vec<_> = rings(c, r, r).collect();
            assert!(ring.iter().all(|p| p.distance(c) == r));
            let mut other: Vec<_> = search_ring(c, r).collect();
            ring.sort();
            other.sort();
            ring.dedup();
            assert_eq!(ring.len(), 6 * r as usize);
            assert_eq!(ring, other);
        }
        assert_eq!(rings(c, 1, 1).next(), Some(at(21, 20)));
        assert_eq!(search_ring(c, 1).next(), Some(at(19, 19)));
    }

    #[test]
    fn circles() {
        let c = Circle::new(at(50, 50), 7);
        let places: Vec<_> = c.places().collect();
        let mut expected = Vec::new();
        for y in 30..70 {
            for x in 30..70 {
                if c.contains(at(x, y)) {
                    expected.push(at(x, y));
                }
            }
        }
        assert_eq!(places, expected);
        assert!(c.border().count() > 20);
        let fields = |radius| Circle::land(at(100, 100), radius).places().count();
        assert_eq!([31, 33, 37].map(fields), [3505, 4009, 5005]);
    }
}
