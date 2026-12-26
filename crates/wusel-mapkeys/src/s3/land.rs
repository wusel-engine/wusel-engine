// SPDX-License-Identifier: GPL-3.0-or-later

//! Heights, and what the ground is by its height: sea, beach, mountains, snow.

use super::dice::{Dice, Step};
use super::{HIGHEST, Map, ground};

/// Fields between two points of the coarsest grid.
const COARSE: usize = 64;
/// Heights of the coarsest grid.
const LOW: i32 = -13;
const EDGE: i32 = -30;
/// How much a new point lies above or below the middle of its neighbours, at
/// most: from the coarsest grid to the finest.
const SWING: [i32; 6] = [54, 27, 13, 7, 3, 1];
/// Nothing but sea as near to the edge of the map as this; the land falls from
/// a little farther in.
const FRAME: i32 = 20;
const FALLS: i32 = 26;
const STEEP: i32 = 6;

const MOUNTAIN: u8 = 140;
const SNOW: u8 = 190;

pub fn heights(map: &mut Map, dice: &mut Dice) {
    let (n, k) = (map.grid.side, map.grid.side + 1);
    let mut h = vec![0i32; k * k];
    let cells = n / COARSE;
    let range = (i32::from(HIGHEST) - LOW + 1) as usize;
    for (gy, gx) in (0..=cells).flat_map(|y| (0..=cells).map(move |x| (y, x))) {
        let (first, second) = (dice.below(range) as i32 + LOW, dice.below(range) as i32 + LOW);
        // (a little more high land than low land)
        let high = if dice.below(4) == 0 && first < i32::from(MOUNTAIN) { second } else { first };
        h[(gy * k + gx) * COARSE] = match gx.min(gy).min(cells - gx).min(cells - gy) {
            0 => EDGE,
            1 => high + EDGE >> 1,
            _ => high,
        };
    }
    let mut side = COARSE;
    for swing in SWING {
        let half = side / 2;
        for (y, x) in (0..k).step_by(side).flat_map(|y| (0..k).step_by(side).map(move |x| (y, x))) {
            for (dx, dy) in [(1, 0), (0, 1), (1, 1)] {
                let (fx, fy) = (x + dx * side, y + dy * side);
                if fx < k && fy < k {
                    let middle = h[y * k + x] + h[fy * k + fx] >> 1;
                    h[(y + dy * half) * k + x + dx * half] = (middle + dice.swing(swing)).min(HIGHEST.into());
                }
            }
        }
        side = half;
    }
    let dry = |i: usize| {
        let edge = map.grid.edge(i);
        let v = h[i / n * k + i % n] - (FALLS - edge).max(0) * STEEP;
        if edge < FRAME { 0 } else { v.max(0) }
    };
    let all: Vec<i32> = (0..n * n).map(dry).collect();
    // the highest point of every map is the same
    let top = all.iter().copied().max().unwrap_or(1).max(1);
    map.height = all.iter().map(|v| (v * i32::from(HIGHEST) / top) as u8).collect();
    map.grid.copy(&mut map.height);
}

pub fn kinds(map: &mut Map, dice: &mut Dice) {
    let grid = map.grid;
    // no water of a single field
    for i in 0..grid.fields() {
        if map.height[i] == 0 && grid.around(i).filter(|j| map.height[*j] == 0).count() < 2 {
            map.height[i] = 1;
        }
    }
    grid.copy(&mut map.height);
    let h = &map.height;
    let deep = grid.rings(8, |i| h[i] > 0);
    let wet = grid.rings(4, |i| h[i] == 0);
    for i in 0..grid.fields() {
        let wide = dice.below(100) < 15;
        map.ground[i] = match wet[i] {
            0 => (deep[i] - 1).min(ground::SEA),
            1 | 2 => ground::BEACH,
            3 if wide => ground::BEACH,
            _ => ground::GRASS,
        };
    }
    let mut rings = |from: &dyn Fn(usize) -> bool, kinds: [u8; 3]| {
        let ring = grid.rings(4, |i| !from(i));
        for i in 0..grid.fields() {
            if ring[i] > 0 {
                map.ground[i] = kinds[usize::from(ring[i].min(3)) - 1];
            }
        }
        ring
    };
    let rock = rings(&|i| h[i] >= MOUNTAIN && wet[i] > 3, [ground::FOOT, ground::NEAR_ROCK, ground::ROCK]);
    rings(&|i| h[i] >= SNOW && rock[i] >= 4, [ground::NEAR_SNOW, ground::EDGE_OF_SNOW, ground::SNOW]);
    for (h, wet) in map.height.iter_mut().zip(wet) {
        match wet {
            1 => *h = 0,
            2 => *h = (u16::from(*h) * 2 / 3) as u8,
            _ => {}
        }
    }
    grid.copy(&mut map.ground);
    grid.copy(&mut map.height);
}

impl Map {
    pub(super) fn dice(&self, step: Step) -> Dice {
        Dice::new(self.key.seed, step, self.tries)
    }
}
