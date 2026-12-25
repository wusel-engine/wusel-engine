// SPDX-License-Identifier: GPL-3.0-or-later

//! Rivers, and patches of another ground on the grass.

use super::dice::Step;
use super::grid::Growth;
use super::{Map, ground};
use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// Fields of grass for one river.
const GRASS_FOR_A_RIVER: usize = 1500;
/// Steps from the spring to the water.
const LENGTHS: std::ops::RangeInclusive<u16> = 12..=60;

/// Rivers take the cheapest way down to the water; where two meet they go on
/// as one that is wider.
pub fn rivers(map: &mut Map) {
    let (grid, all) = (map.grid, map.grid.fields());
    let mut dice = map.dice(Step::Rivers);
    let rock = grid.rings(2, |i| matches!(map.ground[i], ground::FOOT..=ground::NEAR_SNOW) || map.ground[i] >= ground::SNOW);
    let mut free: Vec<bool> = (0..all).map(|i| matches!(map.ground[i], ground::GRASS | ground::BEACH) && rock[i] >= 2 && grid.owns(i)).collect();
    for i in map.starts.iter().flat_map(|s| grid.near(*s, 8)) {
        free[i] = false;
    }
    // they wind around what is dear
    let wide = grid.side / 4 + 1;
    let coarse: Vec<usize> = (0..wide * wide).map(|_| dice.below(28)).collect();
    let cost: Vec<u32> = (0..all)
        .map(|i| (2 + dice.below(8) + coarse[i / grid.side / 4 * wide + i % grid.side / 4] + usize::from(map.height[i]) / 8) as u32)
        .collect();
    let mut best = vec![u32::MAX; all];
    let mut down = vec![0usize; all];
    let mut steps = vec![0u16; all];
    let mut next = BinaryHeap::new();
    for i in (0..all).filter(|i| map.ground[*i] <= ground::SEA) {
        best[i] = 0;
        next.push(Reverse((0, i)));
    }
    while let Some(Reverse((c, i))) = next.pop() {
        if c > best[i] {
            continue;
        }
        for j in grid.around(i).filter(|j| free[*j]) {
            let c = c + cost[j];
            if c < best[j] {
                (best[j], down[j], steps[j]) = (c, i, steps[i] + 1);
                next.push(Reverse((c, j)));
            }
        }
    }
    let grass: Vec<usize> = (0..all).filter(|i| map.ground[*i] == ground::GRASS && grid.owns(*i)).collect();
    let mut flow = vec![0u8; all];
    let mut missing = grass.len() / GRASS_FOR_A_RIVER;
    for _ in 0..missing * 12 {
        if missing == 0 {
            break;
        }
        let mut i = grass[dice.below(grass.len())];
        let long = steps[i];
        // (short ones are more frequent)
        if !LENGTHS.contains(&long) || (dice.below(60) as i32) < i32::from(long) - 20 || grid.near(i, 5).any(|j| flow[j] > 0) {
            continue;
        }
        missing -= 1;
        while map.ground[i] > ground::SEA {
            flow[i] = flow[i].saturating_add(1);
            i = down[i];
        }
    }
    for (g, flow) in map.ground.iter_mut().zip(flow).filter(|f| f.1 > 0) {
        *g = ground::RIVER - 1 + flow.min(4);
    }
    grid.copy(&mut map.ground);
}

struct Patches {
    /// Outermost ring, the next one, and everything inside.
    kinds: [u8; 3],
    /// On 100,000 fields of grass.
    often: usize,
    smallest: usize,
    largest: usize,
}

const fn patches(kinds: [u8; 3], often: usize, smallest: usize, largest: usize) -> Patches {
    Patches { kinds, often, smallest, largest }
}

const DESERT: [u8; 3] = [20, 65, ground::DESERT];
const PATCHES: [Patches; 6] = [
    patches(DESERT, 4, 500, 1800),
    patches(DESERT, 6, 90, 260),
    // swamp
    patches([21, 81, 80], 18, 8, 60),
    // mud
    patches([23, 145, 144], 11, 20, 170),
    patches([ground::DRY; 3], 9, 120, 600),
    patches([ground::DRY; 3], 14, 10, 110),
];

pub fn cover(map: &mut Map) {
    let (grid, all) = (map.grid, map.grid.fields());
    let mut dice = map.dice(Step::Patches);
    let mut growth = Growth::new(grid);
    let grass = (0..all).filter(|i| map.ground[*i] == ground::GRASS && grid.owns(*i)).count();
    let mut clear = vec![false; all];
    for i in map.starts.iter().flat_map(|s| grid.near(*s, 12)) {
        clear[i] = true;
    }
    for p in &PATCHES {
        // (there is always grass between two of them)
        let inner = grid.rings(2, |i| map.ground[i] != ground::GRASS || clear[i]);
        let free = |i: usize| inner[i] >= 2 && grid.owns(i);
        let mut taken = vec![false; all];
        for _ in 0..(grass * p.often + dice.below(100_000)) / 100_000 {
            let Some(from) = (0..20).map(|_| dice.below(all)).find(|i| free(*i)) else { continue };
            let size = p.smallest + dice.below(p.largest - p.smallest + 1);
            growth.grow(&mut dice, from, size, free).into_iter().for_each(|i| taken[i] = true);
        }
        // no holes of a single field
        for i in 0..all {
            if !taken[i] && free(i) && grid.around(i).filter(|j| taken[*j]).count() >= 5 {
                taken[i] = true;
            }
        }
        let ring = grid.rings(3, |i| !taken[i]);
        for i in (0..all).filter(|i| taken[*i]) {
            map.ground[i] = p.kinds[usize::from(ring[i].min(3)) - 1];
        }
        grid.copy(&mut map.ground);
    }
}
