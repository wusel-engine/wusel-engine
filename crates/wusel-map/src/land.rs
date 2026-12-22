// SPDX-License-Identifier: GPL-3.0-or-later

//! Which land is connected, and how far it is on foot.

use crate::doc::{Document, Layer, blocked};
use crate::grid::Grid;
use crate::terrain::{Kind, kinds, layer_of};

/// Where people can walk, going by the ground alone.
pub fn walkable(doc: &Document) -> Vec<bool> {
    if doc.ground().has_triangles() {
        let good = |k: Option<Kind>| k.is_some_and(|k| !k.is_blocked());
        let bad = |k: Option<Kind>| k.is_none_or(|k| k == Kind::Lava || k == Kind::Snow);
        let walk = |i: usize| doc.around_point(i).any(good) && !doc.around_point(i).any(bad);
        return (0..doc.cells()).map(walk).collect();
    }
    let ground = kinds(doc);
    let walk = |&t: &u16| ground.get(t as usize).copied().flatten().is_some_and(|k| !k.is_blocked());
    doc.full_layer(Layer::Ground).iter().map(walk).collect()
}

/// The same without the points under trees and stones.
pub fn free(doc: &Document) -> Vec<bool> {
    let mut out = walkable(doc);
    if doc.ground().has_rings() {
        for (o, b) in out.iter_mut().zip(doc.layer(Layer::Blocked)) {
            *o &= b & blocked::WALK == 0;
        }
    }
    out
}

/// Whether people can go from a point to the next. With triangles they need
/// good ground on one side of their way; two points can be good for other
/// reasons.
pub fn step_rule(doc: &Document) -> impl Fn(usize, usize) -> bool {
    let grid = doc.grid();
    let triangles = doc.ground().has_triangles();
    let ground = kinds(doc);
    move |i, j| {
        if !triangles {
            return true;
        }
        let beside = grid.triangles_around(j);
        grid.triangles_around(i).into_iter().filter(|t| t.is_some() && beside.contains(t)).flatten().any(|(c, second)| {
            let terrain = doc.get(layer_of(second), c) as usize;
            ground.get(terrain).copied().flatten().is_some_and(|k| !k.is_blocked())
        })
    }
}

/// Connected parts of a map.
pub struct Lands {
    /// By point: 0 = nobody can walk there, 1 = the largest land, 2 = the
    /// next and so on.
    pub number: Vec<u32>,
    /// Points of land 1, 2 and so on.
    pub sizes: Vec<usize>,
}

impl Lands {
    /// `step` can forbid single steps between two points.
    pub fn new(grid: &Grid, walkable: &[bool], step: impl Fn(usize, usize) -> bool) -> Lands {
        let mut number = vec![0u32; grid.len()];
        let mut found: Vec<(usize, u32)> = Vec::new();
        let mut open = Vec::new();
        for i in 0..grid.len() {
            if !walkable[i] || number[i] != 0 {
                continue;
            }
            let n = found.len() as u32 + 1;
            number[i] = n;
            open.push(i);
            let mut size = 0;
            while let Some(p) = open.pop() {
                size += 1;
                for j in grid.neighbours(p) {
                    if walkable[j] && number[j] == 0 && step(p, j) {
                        number[j] = n;
                        open.push(j);
                    }
                }
            }
            found.push((size, n));
        }
        found.sort_by_key(|&(size, n)| (std::cmp::Reverse(size), n));
        let mut rank = vec![0; found.len() + 1];
        for (r, f) in found.iter().enumerate() {
            rank[f.1 as usize] = r as u32 + 1;
        }
        number.iter_mut().for_each(|n| *n = rank[*n as usize]);
        Lands { number, sizes: found.into_iter().map(|f| f.0).collect() }
    }

    pub fn of(doc: &Document) -> Lands {
        Lands::new(&doc.grid(), &walkable(doc), step_rule(doc))
    }
}

/// Not reached.
pub const FAR: u16 = u16::MAX;

/// Steps on foot from a point to all others, up to `reach`.
pub fn steps(grid: &Grid, walkable: &[bool], from: usize, reach: u16) -> Vec<u16> {
    let mut out = vec![FAR; grid.len()];
    if from >= grid.len() {
        return out;
    }
    // the start itself may lie under a building
    out[from] = 0;
    let mut now = vec![from];
    for n in 1..=reach.min(FAR - 1) {
        let mut next = Vec::new();
        for &i in &now {
            for j in grid.neighbours(i) {
                if walkable[j] && out[j] == FAR {
                    out[j] = n;
                    next.push(j);
                }
            }
        }
        if next.is_empty() {
            break;
        }
        now = next;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::doc::Game;
    use crate::terrain::{BEACH, GRASS};

    #[test]
    fn islands() {
        let mut d = Document::new(Game::S4, 0, 32, 32).unwrap();
        let grid = d.grid();
        let at = |x, y| grid.index(x, y).unwrap();
        for i in grid.around(at(8, 8), 2) {
            d.put(Layer::Ground, i, BEACH);
        }
        for i in grid.around(at(20, 20), 4) {
            d.put(Layer::Ground, i, GRASS);
        }
        let l = Lands::of(&d);
        assert_eq!(l.sizes, [61, 19]);
        assert_eq!((l.number[at(20, 20)], l.number[at(8, 8)], l.number[0]), (1, 2, 0));
        let way = steps(&grid, &walkable(&d), at(20, 20), 100);
        assert_eq!((way[at(20, 20)], way[at(24, 20)], way[at(8, 8)]), (0, 4, FAR));
        assert_eq!(way.iter().filter(|&&s| s != FAR).count(), 61);
    }
}
