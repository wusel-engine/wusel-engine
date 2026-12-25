// SPDX-License-Identifier: GPL-3.0-or-later

//! Ores, fish, trees and stones, and where everybody starts.

use super::dice::{Dice, Step};
use super::grid::{Grid, Growth};
use super::{Map, ground};

/// Kind of ore on the map and its share in percent: coal, iron, gold, gems,
/// sulfur.
const ORES: [(u8, usize); 5] = [(1, 49), (2, 20), (3, 17), (4, 5), (5, 9)];
/// So much of the mountains has ore, in percent.
const ORE: usize = 53;
/// Of 1,000 fields of water: how many have no fish, one, two …
const FISH: [usize; 16] = [239, 214, 147, 102, 73, 54, 40, 31, 24, 20, 16, 13, 10, 8, 6, 3];

pub fn ores(map: &mut Map) {
    let (grid, all) = (map.grid, map.grid.fields());
    let mut dice = map.dice(Step::Ores);
    let mut growth = Growth::new(grid);
    let holds = |g: u8| matches!(g, ground::ROCK | ground::NEAR_ROCK | ground::NEAR_SNOW | ground::SNOW | ground::EDGE_OF_SNOW);
    let is_rock: Vec<bool> = (0..all).map(|i| holds(map.ground[i]) && grid.owns(i)).collect();
    let rock: Vec<usize> = (0..all).filter(|i| is_rock[*i]).collect();
    let ore = &mut map.resource;
    let (mut have, mut full) = ([0; ORES.len()], 0);
    while full < rock.len() * ORE / 100 {
        let from = rock[dice.below(rock.len())];
        if ore[from] > 0 {
            continue;
        }
        let mut r = dice.below(100);
        let which = ORES.iter().position(|(_, share)| {
            let here = r < *share;
            r = r.saturating_sub(*share);
            here
        });
        let which = which.unwrap_or(0);
        if have[which] * 100 > ORES[which].1 * (full + 200) {
            continue;
        }
        let a = dice.below(100);
        let mut size = 4 + a * a / 110;
        if dice.below(20) == 0 {
            size *= 4;
        }
        for i in growth.grow(&mut dice, from, size, |i| is_rock[i] && ore[i] == 0) {
            ore[i] = ORES[which].0 << 4 | (1 + dice.below(15)) as u8;
            have[which] += 1;
            full += 1;
        }
    }
    let mut dice = map.dice(Step::Fish);
    for i in 0..all {
        let mut r = dice.below(1000);
        if map.ground[i] <= ground::SEA {
            let amount = FISH.iter().position(|n| {
                let here = r < *n;
                r = r.saturating_sub(*n);
                here
            });
            map.resource[i] = amount.unwrap_or(0) as u8;
        }
    }
    grid.copy(&mut map.resource);
}

/// Two kinds of trees each, and how often there is one of them.
const TREES: [(u8, usize); 6] = [(68, 559), (70, 468), (72, 441), (74, 409), (76, 516), (80, 813)];
const ALL_TREES: usize = 3206;
/// Stones to cut, from 12 pieces to one.
const STONES: (u8, usize) = (115, 12);
/// Plants, mushrooms, old stones: from … to.
const DECORATION: [(u8, u8); 3] = [(1, 28), (34, 42), (50, 61)];
const DESERT_DECORATION: [u8; 6] = [43, 45, 46, 47, 48, 49];
const DESERT_TREES: u8 = 78;

struct Things<'a> {
    grid: Grid,
    dice: Dice,
    ground: &'a [u8],
    grass: Vec<usize>,
    object: Vec<u8>,
    /// Too near to something for a stone, a tree, decoration.
    taken: [Vec<bool>; 3],
}

impl Things<'_> {
    /// Nothing else stands as near as `room` says, for each kind.
    fn put(&mut self, i: usize, object: u8, room: [i32; 3]) {
        let grid = self.grid;
        for a in grid.images(i) {
            self.object[a] = object;
            for (taken, r) in self.taken.iter_mut().zip(room) {
                grid.near(a, r).for_each(|j| taken[j] = true);
            }
        }
    }

    /// Many of a `kind`, some of them (`flock` in percent) near others.
    fn row(&mut self, count: usize, kind: usize, room: [i32; 3], flock: usize, object: impl Fn(&mut Dice) -> u8) {
        let grid = self.grid;
        let mut done = Vec::new();
        for _ in 0..count {
            let found = (0..20).find_map(|_| {
                let i = if !done.is_empty() && self.dice.below(100) < flock {
                    let near: usize = done[self.dice.below(done.len())];
                    let ((x, y), dx, dy) = (grid.place(near), self.dice.swing(6), self.dice.swing(6));
                    grid.at((x + dx, y + dy)).unwrap_or(near)
                } else {
                    self.grass[self.dice.below(self.grass.len())]
                };
                let alone = || grid.images(i).all(|a| a == i || grid.apart(a, i) > room[kind]);
                (self.ground[i] == ground::GRASS && grid.owns(i) && !self.taken[kind][i] && alone()).then_some(i)
            });
            if let Some(i) = found {
                done.push(i);
                let object = object(&mut self.dice);
                self.put(i, object, room);
            }
        }
    }
}

pub fn things(map: &mut Map) {
    let (grid, all) = (map.grid, map.grid.fields());
    let mut clear = vec![false; all];
    for i in map.starts.iter().flat_map(|s| grid.near(*s, 7)) {
        clear[i] = true;
    }
    let on = |g: u8| (0..all).filter(|i| map.ground[*i] == g && grid.owns(*i)).collect::<Vec<_>>();
    let (grass, desert) = (on(ground::GRASS), on(ground::DESERT));
    let mut t = Things {
        grid,
        dice: map.dice(Step::Things),
        ground: &map.ground,
        object: vec![0; all],
        taken: [clear.clone(), clear.clone(), clear.clone()],
        grass,
    };
    let n = t.grass.len();
    if n > 0 {
        t.row(n * 54 / 10_000, 0, [3, 1, 1], 45, |d| STONES.0 + d.below(STONES.1) as u8);
        t.row(n * 84 / 10_000, 1, [1, 2, 0], 45, |d| {
            let mut r = d.below(ALL_TREES);
            let pair = TREES.iter().find(|(_, often)| {
                let here = r < *often;
                r = r.saturating_sub(*often);
                here
            });
            pair.map_or(TREES[0].0, |p| p.0) + d.below(2) as u8
        });
        let kinds: Vec<u8> = DECORATION.iter().flat_map(|(from, to)| *from..=*to).collect();
        t.row(n * 48 / 10_000, 2, [0, 0, 1], 0, |d| kinds[d.below(kinds.len())]);
    }
    for _ in 0..desert.len() * 4 / 1000 {
        let i = desert[t.dice.below(desert.len())];
        if t.object[i] == 0 && !clear[i] {
            let object = match t.dice.below(3) {
                0 => DESERT_TREES + t.dice.below(2) as u8,
                _ => DESERT_DECORATION[t.dice.below(DESERT_DECORATION.len())],
            };
            t.put(i, object, [1, 2, 0]);
        }
    }
    map.object = t.object;
}

/// The largest land that one can walk all over.
fn mainland(map: &Map) -> Vec<bool> {
    let land = |i: usize| map.ground[i] > ground::SEA && map.ground[i] < ground::SNOW;
    let mut of = vec![0u32; map.grid.fields()];
    let (mut best, mut most, mut number) = (0, 0, 0);
    for from in 0..of.len() {
        if of[from] > 0 || !land(from) {
            continue;
        }
        number += 1;
        of[from] = number;
        let mut all = vec![from];
        let mut k = 0;
        while let Some(&i) = all.get(k) {
            for j in map.grid.around(i).filter(|j| land(*j)) {
                if of[j] == 0 {
                    of[j] = number;
                    all.push(j);
                }
            }
            k += 1;
        }
        if all.len() > most {
            (best, most) = (number, all.len());
        }
    }
    of.into_iter().map(|n| n > 0 && n == best).collect()
}

/// Nobody starts nearer than this to the edge of the map, or to the next one.
const FROM_THE_EDGE: usize = 60;
const FROM_THE_NEXT: usize = 48;
/// Maps that nobody will miss: from here on less is good enough.
const PATIENCE: u8 = 24;

/// Places on even grass, with a mountain not far away, all on the same land
/// and as far from each other as it goes. False if there are not enough.
pub fn starts(map: &mut Map) -> bool {
    let (grid, n, players) = (map.grid, map.grid.side, usize::from(map.key.players));
    let mut dice = map.dice(Step::Starts);
    let grass = grid.rings(5, |i| map.ground[i] != ground::GRASS);
    let rock = grid.rings(31, |i| map.ground[i] == ground::ROCK);
    let water = grid.rings(10, |i| map.ground[i] <= ground::SEA);
    let main = mainland(map);
    let patient = map.tries < PATIENCE;
    let mut good = Vec::new();
    for (y, x) in (FROM_THE_EDGE..n - FROM_THE_EDGE).step_by(3).flat_map(|y| (FROM_THE_EDGE..n - FROM_THE_EDGE).step_by(3).map(move |x| (y, x))) {
        let i = y * n + x;
        if !(grid.owns(i) && grass[i] >= 4 && grid.images(i).all(|j| main[j])) || patient && (water[i] < 10 || rock[i] > 30) {
            continue;
        }
        let (low, high) = grid.near(i, 4).map(|j| map.height[j]).fold((255, 0), |(l, h), v| (v.min(l), v.max(h)));
        let around = |is: fn(u8) -> bool| grid.near(i, 24).filter(|j| is(map.ground[*j])).count();
        if patient && (high - low > 24 || around(|g| matches!(g, ground::GRASS | ground::FOOT)) < 1000 || around(|g| matches!(g, ground::ROCK | ground::NEAR_ROCK)) < 100) {
            continue;
        }
        // (near mountains first)
        good.push((rock[i] / 5, dice.draw(), i));
    }
    good.sort_unstable();
    let least = if patient { FROM_THE_NEXT } else { 12 };
    let mut gap = (n * n / players).isqrt() * 2 / 3;
    while gap >= least {
        let mut found: Vec<usize> = Vec::new();
        for (.., i) in &good {
            let far = |j: usize| grid.apart(*i, j) >= gap as i32;
            if grid.images(*i).skip(1).all(far) && found.iter().all(|j| far(*j)) {
                found.extend(grid.images(*i));
                if found.len() >= players {
                    // (those who start in the same part follow each other)
                    let times = grid.times();
                    map.starts = (0..times).flat_map(|t| found.iter().skip(t).step_by(times).copied()).collect();
                    return true;
                }
            }
        }
        gap -= 4;
    }
    false
}
