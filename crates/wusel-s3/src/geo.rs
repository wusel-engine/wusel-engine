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
#[inline]
pub fn at(x: i32, y: i32) -> Pos {
    Pos::new(x, y)
}

impl Pos {
    #[inline]
    pub fn new(x: i32, y: i32) -> Self {
        let clamp = |v: i32| v.clamp(i16::MIN as i32, i16::MAX as i32) as i16;
        Pos { x: clamp(x), y: clamp(y) }
    }

    #[inline]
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

/// The places around `center` up to `max` steps away, the nearest first as the eye sees the ground: a row
/// lies closer to the next than its places to each other. Equally near ones follow in groups of six, a sixth
/// of a circle from one to the next: clockwise from the east, and the group that begins closest to it first.
pub fn nearest_first(center: Pos, max: i32) -> Vec<Pos> {
    let ring = |radius: i32| {
        rings(center, radius, radius).zip(1..).map(move |(p, step)| {
            let (dx, dy) = (p.x as i32 - center.x as i32, p.y as i32 - center.y as i32);
            // a ring begins beside its upper right corner, a side before the one in the east
            let turn = (step + 5 * radius) % (6 * radius);
            (dx * dx - dx * dy + dy * dy, turn % radius, turn / radius, p)
        })
    };
    let mut all: Vec<_> = (1..=max).flat_map(ring).collect();
    all.sort_unstable();
    all.into_iter().map(|(.., p)| p).collect()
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

/// The land of a tower. The original counts it: the 3500 places nearest to a
/// small tower, 4000 for a big one, 5000 for a castle, which have the radii 31,
/// 33 and 37 here. The owners in all of its maps with towers show in which
/// order it takes them: six at a time, a sixth of a turn apart, by a distance
/// for which a row is 0.87 tiles high, a little more than it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Land {
    pub center: Pos,
    radius: i32,
    /// The last place that belongs to it: its distance and its turn.
    last: (i64, u8),
}

impl Land {
    pub fn new(center: Pos, radius: i32) -> Self {
        let last = match radius {
            31 => Self::rank(34, 27),
            33 => Self::rank(-4, 31),
            37 => Self::rank(42, 13),
            _ => (10_000 * (radius as i64 * radius as i64 + radius as i64 / 3), 5),
        };
        Land { center, radius, last }
    }

    /// The square of the distance in 1/10000 and the number of the turn.
    fn rank(mut dx: i32, mut dy: i32) -> (i64, u8) {
        let mut turn = 0;
        while (dx, dy) != (0, 0) && !(0..dx).contains(&dy) {
            (dx, dy) = (dy, dy - dx);
            turn += 1;
        }
        let (twice, dy) = ((2 * dx - dy) as i64, dy as i64);
        (2500 * twice * twice + 7569 * dy * dy, turn)
    }

    pub fn contains(&self, p: Pos) -> bool {
        let square = 10_000 * Circle::square(self.center, p) as i64;
        if square > self.last.0 {
            return false;
        }
        // the height of the rows adds less than one percent
        if square + square / 100 < self.last.0 {
            return true;
        }
        Self::rank(p.x as i32 - self.center.x as i32, p.y as i32 - self.center.y as i32) <= self.last
    }

    /// All its places, row by row. They may lie outside the map.
    pub fn places(self) -> impl Iterator<Item = Pos> {
        self.around().filter(move |&p| self.contains(p))
    }

    /// The same and some more at the edge, for land that games of older
    /// versions gave to the tower.
    pub fn around(self) -> impl Iterator<Item = Pos> {
        let (center, radius) = (self.center, self.radius);
        let more = (self.last.0 / 10_000) as i32 - radius * radius;
        Circle { center, radius, more: more.max(radius / 3) }.places()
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
    fn the_nearest_come_first() {
        let c = at(20, 20);
        let all = nearest_first(c, 4);
        assert_eq!(all.len(), 6 * (1 + 2 + 3 + 4));
        let first = [(1, 0), (1, 1), (0, 1), (-1, 0), (-1, -1), (0, -1), (2, 1), (1, 2), (-1, 1), (-2, -1), (-1, -2), (1, -1)];
        assert_eq!(all[..12], first.map(|d| c.plus(d)));
        // two groups that are equally far
        let seven = [(3, 1), (2, 3), (-1, 2), (-3, -1), (-2, -3), (1, -2), (3, 2), (1, 3), (-2, 1), (-3, -2), (-1, -3), (2, -1)];
        assert_eq!(all[18..30], seven.map(|d| c.plus(d)));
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
    }

    #[test]
    fn land_of_towers() {
        let c = at(100, 100);
        let fields = |radius| Land::new(c, radius).places().count();
        assert_eq!([31, 33, 37].map(fields), [3500, 4000, 5000]);
        assert!((3200..3500).contains(&fields(30)) && (3500..4000).contains(&fields(32)));
        // the outermost places in the original's maps: one and a half shells of a castle, and of a big tower
        let there = |radius: i32, places: &[(i32, i32)]| -> Vec<bool> {
            places.iter().map(|&p| Land::new(c, radius).contains(c.plus(p))).collect()
        };
        assert_eq!(there(37, &[(39, 4), (35, 39), (-39, -4), (42, 13), (29, 42), (39, 35), (4, 39)]), {
            [true, true, true, true, false, false, false]
        });
        assert_eq!(there(33, &[(38, 15), (27, 37), (35, 4), (31, 35), (-4, 31), (-35, -4), (38, 23), (37, 27)]), {
            [true, true, true, true, true, false, false, false]
        });
        assert_eq!(there(31, &[(34, 7), (7, -27), (34, 27), (7, 34), (27, -7)]), [true, true, true, false, false]);
        // the short cut in `contains` changes nothing
        for radius in [5, 31, 33, 37, 80] {
            let land = Land::new(c, radius);
            for (x, y) in (-20..220).flat_map(|x| (-20..220).map(move |y| (x, y))) {
                assert_eq!(land.contains(at(x, y)), Land::rank(x - 100, y - 100) <= land.last, "{radius} {x} {y}");
            }
        }
    }
}
