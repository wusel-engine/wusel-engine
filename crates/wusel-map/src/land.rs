// SPDX-License-Identifier: GPL-3.0-or-later

//! Which land is connected, and how far it is on foot.

use crate::doc::{Document, Layer, blocked};
use crate::grid::{Grid, Rows, hex};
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

/// Whose start is the nearest to every point of a map.
#[derive(Default)]
pub struct Areas {
    /// By point: the player, from 1. Only a map without starts has a 0.
    pub nearest: Vec<u8>,
    /// They can go there. Water, lava and islands without a start belong to
    /// those whose shore is the nearest.
    pub on_foot: Vec<bool>,
}

impl Areas {
    /// `starts`: players, from 1, and their points.
    pub fn new(doc: &Document, starts: &[(u8, usize)], lands: &Lands) -> Areas {
        let grid = doc.grid();
        let mut nearest = vec![0u8; grid.len()];
        let mut from = vec![None; usize::from(u8::MAX) + 1];
        let mut first = Vec::new();
        for &(player, at) in starts.iter().filter(|s| s.0 > 0 && s.1 < grid.len()) {
            if nearest[at] == 0 {
                nearest[at] = player;
                from[usize::from(player)] = Some(at);
                first.push(at);
            }
        }
        let free = free(doc);
        spread(&grid, &mut nearest, &from, first, |i| free[i]);
        // a tree somebody walks around stands on their land
        let mut has_people = vec![false; lands.sizes.len() + 1];
        let reached: Vec<usize> = (0..grid.len()).filter(|i| nearest[*i] != 0).collect();
        reached.iter().for_each(|i| has_people[lands.number[*i] as usize] = true);
        has_people[0] = false;
        let on_foot = lands.number.iter().map(|n| has_people[*n as usize]).collect();
        spread(&grid, &mut nearest, &from, reached, |_| true);
        Areas { nearest, on_foot }
    }
}

/// Everybody goes on from the points they have, all equally fast, into those
/// that are nobody's and `open`. Where several arrive at the same time it goes
/// to who has the shortest way as the crow flies: on a map of equal parts the
/// areas are equal, too, except for the points in the very middle.
fn spread(grid: &Grid, nearest: &mut [u8], from: &[Option<usize>], mut now: Vec<usize>, open: impl Fn(usize) -> bool) {
    let far = |player: u8, i: usize| (from[usize::from(player)].map_or(i64::MAX, |s| straight(grid, s, i)), player);
    let mut when = vec![0u32; grid.len()];
    for step in 1.. {
        let mut next = Vec::new();
        for &i in &now {
            let me = nearest[i];
            for j in grid.neighbours(i) {
                let there = nearest[j];
                if there == 0 && open(j) {
                    (nearest[j], when[j]) = (me, step);
                    next.push(j);
                } else if when[j] == step && there != me && far(me, j) < far(there, j) {
                    nearest[j] = me;
                }
            }
        }
        if next.is_empty() {
            break;
        }
        now = next;
    }
}

/// The square of the distance as the crow flies, over the edge if the map has
/// none.
fn straight(grid: &Grid, i: usize, j: usize) -> i64 {
    let d = grid.hex(j) - grid.hex(i);
    let square = |a: i32, b: i32| {
        let (a, b) = (i64::from(a), i64::from(b));
        a * a + b * b - a * b
    };
    if !grid.wraps {
        return square(d.a, d.b);
    }
    let down = if grid.rows == Rows::Shifted { hex(grid.h / 2, grid.h) } else { hex(0, grid.h) };
    let rows = (-1..=1).map(|y| (d.a + y * down.a, d.b + y * down.b));
    // (rows of a slanted map lead far to one side)
    rows.flat_map(|(a, b)| {
        let a = (a - b.div_euclid(2)).rem_euclid(grid.w) + b.div_euclid(2);
        [square(a, b), square(a - grid.w, b)]
    })
    .min()
    .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::doc::Game;
    use crate::grid::Symmetry;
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

    #[test]
    fn areas_with_water_and_islands() {
        let mut d = Document::new(Game::S4, 0, 48, 48).unwrap();
        let grid = d.grid();
        let at = |x, y| grid.index(x, y).unwrap();
        for (x, y, r) in [(10, 10, 5), (36, 36, 5), (12, 30, 2)] {
            for i in grid.around(at(x, y), r) {
                d.put(Layer::Ground, i, GRASS);
            }
        }
        // a pond
        d.put(Layer::Ground, at(12, 12), 0);
        let lands = Lands::of(&d);
        let a = Areas::new(&d, &[(3, at(10, 10)), (7, at(36, 36))], &lands);
        assert!(a.nearest.iter().all(|n| [3, 7].contains(n)), "everything has somebody");
        assert_eq!((a.nearest[at(12, 12)], a.on_foot[at(12, 12)]), (3, false), "the pond");
        assert_eq!((a.nearest[at(14, 14)], a.on_foot[at(14, 14)]), (3, true));
        assert_eq!((a.nearest[at(37, 36)], a.on_foot[at(37, 36)]), (7, true));
        assert_eq!((a.nearest[at(0, 0)], a.nearest[at(47, 47)]), (3, 7), "the sea");
        assert!(!a.on_foot[at(12, 30)], "an island without a start");
        let none = Areas::new(&d, &[], &lands);
        assert!(none.nearest.iter().all(|n| *n == 0) && !none.on_foot.contains(&true));
    }

    /// Equal parts of a map are equal areas: only points as near to one start
    /// as to the other can go to the wrong one.
    #[test]
    fn areas_follow_the_symmetry() {
        for (game, side) in [(Game::S4, 97), (Game::S2, 96), (Game::Widelands, 96), (Game::S1, 64)] {
            let mut d = Document::new(game, 0, side, side).unwrap();
            let grid = d.grid();
            let all: Vec<usize> = (0..grid.len()).collect();
            let mut seen = 0;
            for (symmetry, images) in grid.symmetries() {
                let Ok(images) = images else { continue };
                if symmetry == Symmetry::None {
                    continue;
                }
                // somewhere beside the lines
                let one = grid.around(grid.at(grid.middle()).unwrap(), 21).into_iter().find(|i| {
                    let of = images.of(&grid, *i);
                    of.len() == images.parts() && of.iter().all(|a| of.iter().all(|b| a.0 == b.0 || grid.distance(a.0, b.0) > 7))
                });
                let Some(one) = one else { continue };
                let starts: Vec<(u8, usize)> = images.of(&grid, one).iter().enumerate().map(|(n, p)| (n as u8 + 1, p.0)).collect();
                for land in [true, false] {
                    let wanted = if land { Kind::Grass } else { Kind::Water };
                    let ground = (0..256).find(|t| d.terrain_kind(*t) == Some(wanted)).unwrap();
                    for &i in &all {
                        d.put(Layer::Ground, i, ground);
                        if game.has_triangles() {
                            d.put(Layer::Ground2, i, ground);
                        }
                    }
                    let a = Areas::new(&d, &starts, &Lands::of(&d));
                    let mut wrong = 0;
                    for &i in &all {
                        let of = images.of(&grid, i);
                        if of.len() < images.parts() {
                            continue;
                        }
                        seen += 1;
                        // everybody has one of the images
                        let mut who: Vec<u8> = of.iter().map(|p| a.nearest[p.0]).collect();
                        who.sort_unstable();
                        who.dedup();
                        wrong += usize::from(who.len() < of.len());
                    }
                    assert!(wrong * 12 < all.len(), "{game:?} {symmetry:?}: {wrong} of {}", all.len());
                }
            }
            assert!(seen > 0, "{game:?}");
        }
    }
}
