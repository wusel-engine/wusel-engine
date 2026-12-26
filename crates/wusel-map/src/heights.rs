// SPDX-License-Identifier: GPL-3.0-or-later

//! Changing heights so that no slope gets too steep.
//!
//! The rule: what the stroke set stays where that is possible, everything
//! around follows as little as needed. Water of Settlers I, III and IV lies at
//! height 0 and never moves. The result does not depend on any order, so
//! mirrored strokes stay mirrored.

use crate::doc::{Document, Game, Layer};
use crate::grid::Grid;
use crate::sheet::Sheet;
use std::collections::VecDeque;

/// Largest difference between neighbours and largest height.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    pub slope: i32,
    pub top: i32,
}

/// What the shipped maps keep to (Widelands: what its editor allows).
pub fn limits(ground: Game) -> Limits {
    let (slope, top) = match ground {
        Game::S1 => (4, 31),
        Game::S2 | Game::Widelands => (5, 60),
        Game::S3 => (12, 255),
        Game::S4 => (12, 225),
    };
    Limits { slope, top }
}

/// Whether a point always has height 0.
pub fn is_pinned(doc: &Document, i: usize) -> bool {
    if doc.ground() == Game::S1 {
        return crate::s1::is_shore(doc, &doc.grid(), i);
    }
    doc.ground().has_rings() && (doc.get(Layer::Ground, i) <= crate::terrain::DEEP || doc.grid().on_border(i))
}

/// Gives the points the wanted heights and lets their surroundings follow.
/// Returns the new heights of all points that change.
pub fn settle(doc: &Document, grid: &Grid, wanted: &[(usize, i32)]) -> Vec<(usize, u16)> {
    let Limits { slope, top } = limits(doc.ground());
    let old = doc.full_layer(Layer::Height);
    let pinned = |i: usize| is_pinned(doc, i);
    let mut heights: Vec<u16> = if old.is_empty() { vec![0; grid.len()] } else { old.to_vec() };
    let mut wanted: Vec<(usize, i32)> =
        wanted.iter().filter(|w| !pinned(w.0)).map(|&(i, h)| (i, h.clamp(0, top))).collect();
    wanted.sort_unstable();
    wanted.dedup_by_key(|w| w.0);

    // 1. Make the wanted heights fit each other and the water near them: the
    // lower one wins. `most` is the largest height a point can have plus 1,
    // 0 = not known yet.
    let highest = wanted.iter().map(|w| w.1).max().unwrap_or(0);
    let mut most = Sheet::new(0u16, grid.len());
    let mut queue: VecDeque<usize> = VecDeque::new();
    let reach = highest / slope + 1;
    for i in water_near(grid, &wanted, reach, pinned) {
        most[i] = 1;
        queue.push_back(i);
    }
    for &(i, h) in &wanted {
        most[i] = h as u16 + 1;
        queue.push_back(i);
    }
    while let Some(i) = queue.pop_front() {
        let next = most[i] as i32 + slope;
        if next > highest {
            continue;
        }
        for j in grid.neighbours(i) {
            if most[j] == 0 || most[j] as i32 > next {
                most[j] = next as u16;
                queue.push_back(j);
            }
        }
    }
    let mut touched: Vec<usize> = Vec::new();
    for &(i, _) in &wanted {
        heights[i] = most[i] - 1;
        touched.push(i);
    }

    // 2. Lower, then raise what is around.
    for raise in [false, true] {
        let mut queue: VecDeque<usize> = wanted.iter().map(|w| w.0).collect();
        while let Some(i) = queue.pop_front() {
            let h = heights[i] as i32;
            for j in grid.neighbours(i) {
                let there = heights[j] as i32;
                let new = if raise { there.max(h - slope) } else { there.min(h + slope) };
                if new != there && !pinned(j) {
                    heights[j] = new as u16;
                    touched.push(j);
                    queue.push_back(j);
                }
            }
        }
    }
    touched.sort_unstable();
    touched.dedup();
    let before = |i: usize| old.get(i).copied().unwrap_or(0);
    touched.into_iter().map(|i| (i, heights[i])).filter(|&(i, h)| h != before(i)).collect()
}

/// Pinned points at most `reach` steps from the wanted ones.
fn water_near(
    grid: &Grid,
    wanted: &[(usize, i32)],
    reach: i32,
    pinned: impl Fn(usize) -> bool,
) -> Vec<usize> {
    let mut seen = Sheet::new(false, grid.len());
    let mut front: Vec<usize> = wanted.iter().map(|w| w.0).collect();
    for &i in &front {
        seen[i] = true;
    }
    let mut out = Vec::new();
    for _ in 0..reach {
        let mut next = Vec::new();
        for &i in &front {
            for j in grid.neighbours(i) {
                if !std::mem::replace(&mut seen[j], true) {
                    if pinned(j) {
                        out.push(j);
                    } else {
                        next.push(j);
                    }
                }
            }
        }
        front = next;
    }
    out
}

/// Points with a neighbour that is too much higher or lower.
pub fn too_steep(doc: &Document) -> Vec<usize> {
    let grid = doc.grid();
    let slope = limits(doc.ground()).slope;
    let h = |i: usize| doc.get(Layer::Height, i) as i32;
    (0..grid.len()).filter(|&i| grid.neighbours(i).any(|j| (h(i) - h(j)).abs() > slope)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::brush::Random;

    fn apply(d: &mut Document, changes: Vec<(usize, u16)>) {
        for (i, h) in changes {
            d.put(Layer::Height, i, h);
        }
    }

    #[test]
    fn slopes_stay_within_limits() {
        for ground in Game::ALL {
            let mut d = Document::new(ground, 0, 40, 40).unwrap();
            let grid = d.grid();
            if ground.has_rings() {
                // land in the middle
                for i in 0..grid.len() {
                    let (x, y) = grid.xy(i);
                    let land = (10..30).contains(&x) && (10..30).contains(&y);
                    d.put(Layer::Ground, i, if land { 16 } else { 7 });
                }
            }
            let mut random = Random::new(ground as u64);
            for _ in 0..800 {
                let at = random.below(grid.len() as u32) as usize;
                let h = random.below(300) as i32 - 20;
                let cells = grid.around(at, random.below(5) as i32);
                let wanted: Vec<(usize, i32)> =
                    cells.iter().map(|&i| (i, h + random.below(9) as i32)).collect();
                let c = settle(&d, &grid, &wanted);
                apply(&mut d, c);
                assert!(too_steep(&d).is_empty());
                assert!((0..grid.len()).all(|i| !is_pinned(&d, i) || d.get(Layer::Height, i) == 0));
            }
            let top = limits(ground).top as u16;
            assert!(d.layer(Layer::Height).iter().all(|&h| h <= top));
        }
    }

    #[test]
    fn a_hill() {
        let d = Document::new(Game::S2, 0, 32, 32).unwrap();
        let grid = d.grid();
        let at = 16 * 32 + 16;
        let changes = settle(&d, &grid, &[(at, 23)]);
        let h = |i: usize| changes.iter().find(|c| c.0 == i).map_or(10, |c| c.1);
        // meadow lies at 10, so three steps of at most 5 lead up
        assert_eq!(h(at), 23);
        assert!(grid.neighbours(at).all(|j| h(j) == 18));
        assert_eq!(changes.len(), 1 + 6 + 12);
    }
}
