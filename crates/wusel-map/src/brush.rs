// SPDX-License-Identifier: GPL-3.0-or-later

//! Which points a stroke covers and how strongly.

use crate::grid::{Grid, Hex, Images, hex};

/// A small random generator; the same seed gives the same map on every
/// machine.
#[derive(Debug, Clone)]
pub struct Random(u64);

impl Random {
    pub fn new(seed: u64) -> Self {
        Random(seed)
    }

    pub fn next(&mut self) -> u32 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        (z ^ (z >> 31)) as u32
    }

    /// A number below `n` (0 if there is none).
    pub fn below(&mut self, n: u32) -> u32 {
        ((self.next() as u64 * n as u64) >> 32) as u32
    }
}

/// A random number that belongs to a place.
pub fn noise(seed: u64, place: usize) -> u32 {
    Random::new(seed ^ (place as u64).wrapping_mul(0xD6E8_FEB8_6659_FD93)).next()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Shape {
    #[default]
    Circle,
    Hexagon,
    /// Upright on the screen.
    Square,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Edge {
    #[default]
    Sharp,
    /// Points towards the rim are left out at random.
    Ragged,
    /// Weaker towards the rim: heights change less, terrain and objects get
    /// rarer.
    Fuzzy,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Brush {
    pub shape: Shape,
    /// Steps from the middle to the rim; 0 = one point (or one triangle).
    pub radius: u16,
    pub edge: Edge,
    /// How many of the points are hit, in percent; below 100 it sprays.
    pub density: u8,
}

impl Default for Brush {
    fn default() -> Self {
        Brush { shape: Shape::Circle, radius: 0, edge: Edge::Sharp, density: 100 }
    }
}

/// Largest radius of a brush.
pub const MAX_RADIUS: u16 = 128;

impl Brush {
    pub fn round(radius: u16) -> Self {
        Brush { radius, ..Brush::default() }
    }

    /// Whether a place belongs to a dab around (0, 0).
    pub fn covers(&self, p: Hex) -> bool {
        self.measure(p).is_some()
    }

    /// Steps from the middle in sixteenths, for a point of the shape.
    fn measure(&self, p: Hex) -> Option<i32> {
        let r = self.radius.min(MAX_RADIUS) as i32;
        let (m, inside) = match self.shape {
            Shape::Circle => {
                let d = p.straight2();
                ((d as u32 * 256).isqrt() as i32, d <= r * r + r / 2)
            }
            Shape::Hexagon => (p.steps() * 16, p.steps() <= r),
            Shape::Square => {
                let across = (2 * p.a - p.b).abs();
                (8 * across.max(2 * p.b.abs()), across <= 2 * r && p.b.abs() <= r)
            }
        };
        inside.then_some(m)
    }

    /// The points of one dab around (0, 0) with a weight from 1 to 255.
    fn dab(&self) -> Vec<(Hex, u8)> {
        let r = self.radius.min(MAX_RADIUS) as i32;
        // a square reaches beyond the hexagon of the same radius
        let reach = if self.shape == Shape::Square { 2 * r } else { r + 1 };
        let (rim, inner) = (r * 16, r * 8);
        let weight = |m: i32| {
            if m <= inner { 255 } else { (255 - (m - inner) * 215 / (rim - inner).max(1)).clamp(20, 255) }
        };
        Hex::within(reach).filter_map(|p| Some((p, weight(self.measure(p)?) as u8))).collect()
    }

    /// The points a move of the brush covers, sorted, with their mirror
    /// images. `seed` stays the same for the whole stroke, so passing twice
    /// over a point does not hit it twice as often.
    pub fn spots(&self, grid: &Grid, images: &Images, from: usize, to: usize, seed: u64) -> Vec<Spot> {
        let dab = self.dab();
        let path = line(grid, from, to);
        // large brushes need not be put down on every point of the way
        let every = (self.radius as usize / 4).max(1);
        let last = path.len() - 1;
        let mut raw: Vec<(usize, u8)> = Vec::new();
        for (n, &p) in path.iter().enumerate() {
            if n % every == 0 || n == last {
                raw.extend(dab.iter().filter_map(|&(d, w)| Some((grid.at(p + d)?, w))));
                if raw.len() > 1 << 20 {
                    strongest(&mut raw);
                }
            }
        }
        strongest(&mut raw);
        if images.parts() > 1 {
            let all = |&(i, w): &(usize, u8)| images.of(grid, i).into_iter().map(move |(j, _)| (j, w));
            raw = raw.iter().flat_map(all).collect();
            strongest(&mut raw);
        }
        let spot = |(at, weight): (usize, u8)| {
            let first = if images.parts() > 1 { images.of(grid, at).into_iter().map(|p| p.0).min().unwrap_or(at) } else { at };
            let noise = noise(seed, first);
            if (noise >> 16) % 100 >= self.density as u32 {
                return None;
            }
            let hit = (noise & 0xFF) as u8 <= weight;
            match self.edge {
                Edge::Sharp => Some(Spot { at, first, weight: 255, hit: true, noise }),
                Edge::Ragged => hit.then_some(Spot { at, first, weight: 255, hit, noise }),
                Edge::Fuzzy => Some(Spot { at, first, weight, hit, noise }),
            }
        };
        raw.into_iter().filter_map(spot).collect()
    }
}

/// Each point once, with the largest weight.
fn strongest(list: &mut Vec<(usize, u8)>) {
    list.sort_unstable_by_key(|&(i, w)| (i, 255 - w));
    list.dedup_by_key(|p| p.0);
}

/// A point under the brush.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Spot {
    pub at: usize,
    /// The first of the point's mirror images (often itself). They all have
    /// the same `weight`, `hit` and `noise`, so what is chosen by these is
    /// mirrored exactly.
    pub first: usize,
    pub weight: u8,
    /// For tools that do or do not: whether to do it here.
    pub hit: bool,
    /// Random, and the same during the whole stroke.
    pub noise: u32,
}

/// Spots of full weight for points chosen otherwise (a flood fill or a
/// selection), with their mirror images.
pub fn spots_of(grid: &Grid, images: &Images, cells: &[usize], seed: u64) -> Vec<Spot> {
    let mut all: Vec<usize> = cells.iter().flat_map(|&i| images.of(grid, i)).map(|p| p.0).collect();
    all.sort_unstable();
    all.dedup();
    let spot = |at| {
        let first = images.of(grid, at).into_iter().map(|p| p.0).min().unwrap_or(at);
        Spot { at, first, weight: 255, hit: true, noise: noise(seed, first) }
    };
    all.into_iter().map(spot).collect()
}

/// The points on the straight way from one to the other, both included; over
/// the edge if that is shorter on a map without one.
pub fn line(grid: &Grid, from: usize, to: usize) -> Vec<Hex> {
    let start = grid.hex(from);
    let d = grid.way(from, to);
    let n = d.steps();
    let round = |v: i32| (2 * v + n).div_euclid(2 * n);
    let at = |k: i32| {
        if n == 0 {
            return start;
        }
        // the three axes add up, so the one rounded worst follows from the
        // others
        let (a, b, c) = (d.a * k, d.b * k, (d.a - d.b) * k);
        let (ra, rb, rc) = (round(a), round(b), round(c));
        let off = |r: i32, v: i32| (r * n - v).abs();
        let (oa, ob, oc) = (off(ra, a), off(rb, b), off(rc, c));
        if oa > ob && oa > oc {
            start + hex(rb + rc, rb)
        } else if ob > oc {
            start + hex(ra, ra - rc)
        } else {
            start + hex(ra, rb)
        }
    };
    (0..=n).map(at).collect()
}

/// The points connected to `start` for which `same` is true, sorted.
pub fn flood(grid: &Grid, start: usize, same: impl Fn(usize) -> bool) -> Vec<usize> {
    let mut seen = vec![false; grid.len()];
    if start >= grid.len() || !same(start) {
        return Vec::new();
    }
    seen[start] = true;
    let mut out = vec![start];
    let mut n = 0;
    while n < out.len() {
        for j in grid.neighbours(out[n]) {
            if !seen[j] && same(j) {
                seen[j] = true;
                out.push(j);
            }
        }
        n += 1;
    }
    out.sort_unstable();
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::doc::Game;
    use crate::grid::Symmetry;

    #[test]
    fn lines_are_connected() {
        let mut random = Random::new(1);
        for g in [Game::S2, Game::S4] {
            let grid = Grid::new(g, 40, 30);
            for _ in 0..2000 {
                let a = random.below(1200) as usize;
                let b = random.below(1200) as usize;
                let l = line(&grid, a, b);
                assert_eq!(l.len() as i32, grid.distance(a, b) + 1);
                assert_eq!((grid.at(l[0]), grid.at(*l.last().unwrap())), (Some(a), Some(b)));
                assert!(l.windows(2).all(|w| (w[1] - w[0]).steps() == 1));
            }
        }
    }

    #[test]
    fn shapes() {
        let grid = Grid::new(Game::S4, 64, 64);
        let middle = 32 * 64 + 32;
        let count = |shape, radius| {
            let b = Brush { shape, radius, ..Brush::default() };
            b.spots(&grid, &Images::none(), middle, middle, 1).len()
        };
        assert_eq!([count(Shape::Circle, 0), count(Shape::Hexagon, 0), count(Shape::Square, 0)], [1; 3]);
        assert_eq!(count(Shape::Circle, 1), 7);
        assert_eq!(count(Shape::Hexagon, 3), 37);
        // rows of 7 and 6 points in turn
        assert_eq!(count(Shape::Square, 3), 3 * 7 + 4 * 6);
        let round = count(Shape::Circle, 10);
        assert!((331..400).contains(&round), "{round}");
        let spray = Brush { radius: 10, density: 25, ..Brush::default() };
        let hit = spray.spots(&grid, &Images::none(), middle, middle, 1).len();
        assert!((round / 6..round / 3).contains(&hit), "{hit} of {round}");
        let ragged = Brush { radius: 10, edge: Edge::Ragged, ..Brush::default() };
        let hit = ragged.spots(&grid, &Images::none(), middle, middle, 1).len();
        assert!((round / 2..round).contains(&hit), "{hit} of {round}");
    }

    #[test]
    fn mirrored_spots_are_equal() {
        for (g, s) in [(Game::S4, Symmetry::BothDiagonals), (Game::S2, Symmetry::Eight), (Game::S4, Symmetry::HalfTurn)] {
            let grid = Grid::new(g, 64, 64);
            let images = grid.symmetry(s).unwrap();
            for edge in [Edge::Sharp, Edge::Ragged, Edge::Fuzzy] {
                let brush = Brush { shape: Shape::Square, radius: 7, edge, density: 60 };
                let spots = brush.spots(&grid, &images, 500, 1300, 9);
                assert!(!spots.is_empty());
                for s in &spots {
                    for (j, _) in images.of(&grid, s.at) {
                        let other = spots.iter().find(|o| o.at == j).unwrap();
                        assert_eq!(Spot { at: j, ..*s }, *other);
                    }
                }
            }
        }
    }

    #[test]
    fn fills() {
        let grid = Grid::new(Game::S2, 16, 16);
        assert_eq!(flood(&grid, 5, |_| true).len(), 256);
        assert_eq!(flood(&grid, 5, |i| i / 16 == 0).len(), 16);
        assert!(flood(&grid, 5, |_| false).is_empty());
    }
}
