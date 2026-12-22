// SPDX-License-Identifier: GPL-3.0-or-later

//! The brightness of the ground as the games' map files store it. Both rules
//! were found by comparing with the shipped maps, which they match.

use crate::doc::{Document, Game, Layer};
use crate::grid::{Grid, Hex, hex};

const S4_FROM: [Hex; 2] = [hex(0, -1), hex(0, 1)];
/// The point, upper right, two to the left, left, and left of the lower left.
const S2_FROM: [Hex; 5] = [hex(0, 0), hex(0, -1), hex(-2, 0), hex(-1, 0), hex(-1, 1)];

/// The points whose height decides about the light of a point.
pub fn depends_on(ground: Game) -> &'static [Hex] {
    match ground {
        Game::S4 => &S4_FROM,
        Game::S2 => &S2_FROM,
        _ => &[],
    }
}

/// The brightness a point should have; `None` for games that store none.
pub fn value(doc: &Document, grid: &Grid, i: usize) -> Option<u16> {
    let p = grid.hex(i);
    let h = |d: Hex| grid.at(p + d).map(|j| doc.get(Layer::Height, j) as i32);
    let here = h(hex(0, 0)).unwrap_or(0);
    match doc.ground() {
        Game::S4 => {
            let up = h(hex(0, -1)).unwrap_or(here);
            let down = h(hex(0, 1)).unwrap_or(here);
            Some((8 + (up - down).div_euclid(2)).clamp(0, 15) as u16)
        }
        Game::S2 => {
            let to = |d: Hex| h(d).unwrap_or(here) - here;
            let light = 64 + 9 * to(hex(0, -1)) - 3 * to(hex(-2, 0)) - 6 * to(hex(-1, 0)) - 9 * to(hex(-1, 1));
            Some(light.clamp(0, 128) as u16)
        }
        _ => None,
    }
}

/// How much brighter than flat land a point is, in 256ths.
pub fn relative(doc: &Document, i: usize) -> i32 {
    match doc.ground() {
        Game::S4 => (doc.get(Layer::Light, i) as i32 - 8) * 16,
        Game::S2 => (doc.get(Layer::Light, i) as i32 - 64) * 2,
        // these store no light, so it follows from the slope
        _ => {
            let w = doc.size().0 as usize;
            let h = |j: usize| doc.get(Layer::Height, j) as i32;
            let below = if i + w < doc.cells() { i + w } else { i };
            ((h(i) - h(below)) * 12).clamp(-96, 96)
        }
    }
}
