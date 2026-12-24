// SPDX-License-Identifier: GPL-3.0-or-later

//! Which land is connected, and how far it is on foot.

use crate::doc::{Document, Layer, blocked};
use crate::grid::Grid;
use crate::terrain::{Kind, kinds};

/// Ground of triangles, as far as people on foot care.
pub struct Floor<'a> {
    pub grid: Grid,
    /// The first and the second triangle of every point.
    terrain: [&'a [u16]; 2],
    /// By number of the terrain.
    kinds: &'a [Option<Kind>],
}

impl<'a> Floor<'a> {
    pub fn new(grid: Grid, terrain: [&'a [u16]; 2], kinds: &'a [Option<Kind>]) -> Self {
        Floor { grid, terrain, kinds }
    }

    fn kind(&self, (i, second): (usize, bool)) -> Option<Kind> {
        let terrain = self.terrain[usize::from(second)].get(i).copied().unwrap_or(0);
        self.kinds.get(usize::from(terrain)).copied().flatten()
    }

    /// Good ground on one side is enough, unless there is lava or snow on
    /// another.
    pub fn is_walkable(&self, i: usize) -> bool {
        let around = self.grid.triangles_around(i).map(|t| t.and_then(|t| self.kind(t)));
        let bad = |k: &Option<Kind>| k.is_none_or(|k| k == Kind::Lava || k == Kind::Snow);
        around.iter().any(|k| k.is_some_and(|k| !k.is_blocked())) && !around.iter().any(bad)
    }

    pub fn walkable(&self) -> Vec<bool> {
        (0..self.grid.len()).map(|i| self.is_walkable(i)).collect()
    }

    /// Whether people can go from a point to the next: they need good ground
    /// on one side of their way. (Two points can be good for other reasons.)
    pub fn step(&self, i: usize, j: usize) -> bool {
        let beside = self.grid.triangles_around(j);
        let both = self.grid.triangles_around(i).into_iter().filter(|t| t.is_some() && beside.contains(t)).flatten();
        both.into_iter().any(|t| self.kind(t).is_some_and(|k| !k.is_blocked()))
    }

    /// How hard it is to make a way over a point: easier through water than
    /// through mountains.
    pub fn toil(&self, i: usize) -> u32 {
        let around = self.grid.triangles_around(i).map(|t| t.and_then(|t| self.kind(t)));
        if around.iter().any(|k| matches!(k, None | Some(Kind::Lava | Kind::Snow))) { 6 } else { 4 }
    }
}

/// Where people can walk, going by the ground alone.
pub fn walkable(doc: &Document) -> Vec<bool> {
    let ground = kinds(doc);
    if doc.ground().has_triangles() {
        let (first, second) = (doc.full_layer(Layer::Ground), doc.full_layer(Layer::Ground2));
        return Floor::new(doc.grid(), [&first, &second], &ground).walkable();
    }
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

/// Whether people can go from a point to the next (see [`Floor::step`]).
pub fn step_rule(doc: &Document) -> impl Fn(usize, usize) -> bool {
    let grid = doc.grid();
    let triangles = doc.ground().has_triangles();
    let ground = kinds(doc);
    let terrain = triangles.then(|| (doc.full_layer(Layer::Ground), doc.full_layer(Layer::Ground2)));
    move |i, j| match &terrain {
        None => true,
        Some((first, second)) => Floor::new(grid, [first, second], &ground).step(i, j),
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
