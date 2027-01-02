// SPDX-License-Identifier: GPL-3.0-or-later

//! What goes where: first a coarse grid with land and the starts, then one
//! with twice as many cells that also has mountains, woods, stones and
//! deserts.

use crate::chance::Chance;
use crate::key::{Key, Mirror};
use crate::real::Real;
use std::collections::BTreeSet;

pub const SEA: u8 = 0;
pub const LAND: u8 = 1;
pub const START: u8 = 101;
pub const MOUNTAIN: u8 = 102;
pub const RIVER: u8 = 103;
pub const WOOD: u8 = 104;
pub const STONES: u8 = 105;
pub const DESERT: u8 = 106;
/// Land that another part of the map has drawn already (only on maps of our own parts).
pub const EDGE: u8 = 107;

pub type Cell = (i32, i32);

/// Around a cell, clockwise from above and to the left.
const COMPASS: [Cell; 8] = [(-1, -1), (0, -1), (1, -1), (1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0)];
/// The order in which a search looks around a cell.
const SEARCH: [Cell; 8] = [(-1, -1), (0, -1), (1, -1), (-1, 0), (1, 0), (0, 1), (1, 1), (-1, 1)];
/// Draws after which something that cannot be found is given up. (The
/// original has no such limit; no key is known to need it.)
const PATIENCE: usize = 100_000;

pub struct Layout {
    /// Cells of the fine grid in a row.
    pub n: i32,
    pub cells: Vec<u8>,
    /// Points of the map in a cell of the fine grid.
    pub scale: Real,
    /// Points before the first cell.
    pub edge: i32,
    /// Cell of the coarse grid where each player begins (none on maps of our own parts).
    pub starts: Vec<Cell>,
    /// The mountain near each player, in the fine grid.
    pub mountains: Vec<Cell>,
    /// Land in percent as the original counts it.
    pub land: i32,
}

pub fn steps((ax, ay): Cell, (bx, by): Cell) -> i32 {
    (ax - bx).abs() + (ay - by).abs()
}

impl Layout {
    pub fn new(key: &Key) -> Layout {
        let mut chance = Chance::new(key.seed);
        let size = i32::from(key.size);
        let n = Self::row(size);
        let land = i32::from(key.land) + 9;
        let (coarse, starts) = coarse(n / 2, land, key, &mut chance);
        let scale = Real::from(size - 100) / n;
        let mut out = Layout { n, cells: vec![SEA; (n * n) as usize], scale, edge: 50, starts, mountains: Vec::new(), land };
        out.refine(&coarse, key, &mut chance);
        out
    }

    /// Cells of the fine grid in a row.
    pub fn row(size: i32) -> i32 {
        let half_root = size.isqrt() / 2;
        if size <= 512 { half_root / 4 * 4 } else { (half_root + 3) / 4 * 4 }
    }

    pub fn inside(&self, (x, y): Cell) -> bool {
        (0..self.n).contains(&x) && (0..self.n).contains(&y)
    }

    /// What is in a cell; nothing (sea) outside.
    pub fn get(&self, c: Cell) -> u8 {
        if self.inside(c) { self.cells[(c.1 * self.n + c.0) as usize] } else { SEA }
    }

    pub fn set(&mut self, c: Cell, v: u8) {
        if self.inside(c) {
            self.cells[(c.1 * self.n + c.0) as usize] = v;
        }
    }

    /// Row by row.
    pub fn all(&self) -> impl Iterator<Item = (Cell, u8)> + use<> {
        let n = self.n;
        let cells = self.cells.clone();
        cells.into_iter().enumerate().map(move |(i, v)| ((i as i32 % n, i as i32 / n), v))
    }

    /// The upper left corner of a cell on the map.
    pub fn corner(&self, (x, y): Cell) -> Cell {
        let at = |c: i32| (self.scale * c + self.edge).cut();
        (at(x), at(y))
    }

    /// The point where a player begins.
    pub fn start(&self, player: usize) -> Cell {
        let at = |c: i32| (self.scale * c * 2 + self.edge + self.scale).cut();
        let (x, y) = self.starts[player];
        (at(x), at(y))
    }

    /// The nearest cell with `value` other than `from`. The way there goes
    /// over everything, or not over the sea.
    pub fn nearest(&self, from: Cell, value: u8, by_land: bool) -> Option<Cell> {
        let mut seen = vec![false; self.cells.len()];
        seen[(from.1 * self.n + from.0) as usize] = true;
        let mut best: Option<Cell> = None;
        let mut line = vec![from];
        let mut next = 0;
        while let Some(&(x, y)) = line.get(next) {
            next += 1;
            for (dx, dy) in SEARCH {
                let c = (x + dx, y + dy);
                if !self.inside(c) || by_land && self.get(c) == SEA {
                    continue;
                }
                if std::mem::replace(&mut seen[(c.1 * self.n + c.0) as usize], true) {
                    continue;
                }
                line.push(c);
                if self.get(c) == value && best.is_none_or(|b| steps(from, c) < steps(from, b)) {
                    best = Some(c);
                }
            }
        }
        best
    }

    pub fn anywhere(&self, chance: &mut Chance) -> Cell {
        let x = chance.below(self.n);
        (x, chance.below(self.n))
    }

    fn refine(&mut self, coarse: &Coarse, key: &Key, chance: &mut Chance) {
        let players = i32::from(key.players);
        let mut count = 0;
        for y in 0..coarse.b {
            for x in 0..coarse.b {
                let four = [(2 * x, 2 * y), (2 * x + 1, 2 * y), (2 * x, 2 * y + 1), (2 * x + 1, 2 * y + 1)];
                match coarse.get((x, y)) {
                    LAND => {
                        let coast = [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|d| coarse.get((x + d.0, y + d.1)) == SEA);
                        // a corner of some cells is missing
                        let missing = if coast { chance.below(6) } else { 100 };
                        for (k, c) in four.into_iter().enumerate() {
                            if k as i32 != missing {
                                self.set(c, LAND);
                                count += 1;
                            }
                        }
                    }
                    START => four.into_iter().for_each(|c| self.set(c, START)),
                    _ => {}
                }
            }
        }
        count -= players;
        let mut more = 0;
        if key.mirror != Mirror::None {
            more += players / 2;
        }
        if key.mirror == Mirror::Both {
            more += players / 4;
        }
        let part = (Real::PART * count).cut();
        let (woods, stones) = ((Real::HALF * count).cut() + more, part + more);

        for _ in 0..part {
            self.mountain(chance);
        }
        for p in 0..self.starts.len() {
            let near = self.mountain_near(p, key.mirror, chance);
            self.mountains.push(near);
        }
        let mut made = [0; 2];
        for _ in 0..count {
            for (made, (most, what)) in made.iter_mut().zip([(woods, WOOD), (stones, STONES)]) {
                if *made <= most {
                    let c = self.anywhere(chance);
                    if let Some(c) = self.nearest(c, LAND, false) {
                        self.set(c, what);
                        *made += 1;
                    }
                }
            }
        }
        for p in 0..self.starts.len() {
            let r = 3 + chance.below(3);
            if let Some(c) = self.around(p, r, |v| v == START) {
                self.set(c, WOOD);
            }
        }
        for p in 0..self.starts.len() {
            let from = self.fine(p);
            let c = self.nearest(from, LAND, true).filter(|c| steps(from, *c) <= 3);
            let c = c.or_else(|| self.nearest(from, SEA, false)).unwrap_or(from);
            self.set(c, DESERT);
        }
        for p in 0..self.starts.len() {
            let r = chance.below(8);
            if let Some(c) = self.around(p, r, |v| v == LAND || v == START) {
                self.set(c, STONES);
            }
        }
    }

    /// The start of a player in the fine grid.
    pub fn fine(&self, player: usize) -> Cell {
        let (x, y) = self.starts[player];
        (2 * x, 2 * y)
    }

    /// The first cell around a start that fits, clockwise from the one after
    /// `r`; `r` itself is not looked at.
    fn around(&self, player: usize, r: i32, fits: impl Fn(u8) -> bool) -> Option<Cell> {
        let (x, y) = self.fine(player);
        (1..8).map(|k| COMPASS[((r + k) % 8) as usize]).map(|(dx, dy)| (x + dx, y + dy)).find(|c| self.inside(*c) && fits(self.get(*c)))
    }

    fn mountain(&mut self, chance: &mut Chance) {
        let mut from = self.anywhere(chance);
        for _ in 0..5 {
            if let Some(c) = self.nearest(from, LAND, true) {
                self.set(c, MOUNTAIN);
                let (x, y) = c;
                let next = [(x + 1, y), (x, y + 1), (x - 1, y), (x, y - 1)];
                let fits = |(k, c): &(usize, Cell)| self.get(*c) == LAND && (*k < 2 || if *k == 2 { c.0 > 0 } else { c.1 > 0 });
                if let Some((_, c)) = next.into_iter().enumerate().find(fits) {
                    self.set(c, MOUNTAIN);
                }
                return;
            }
            from = self.anywhere(chance);
        }
    }

    fn mountain_near(&mut self, player: usize, mirror: Mirror, chance: &mut Chance) -> Cell {
        let from = self.fine(player);
        if let Some(c) = self.nearest(from, MOUNTAIN, true).filter(|c| steps(from, *c) <= 2) {
            return c;
        }
        let r = chance.below(8);
        // away from the border
        let inner = |v: i32| if v == 0 { 1 } else if v == self.n - 1 { self.n - 2 } else { v };
        let (x, y) = (inner(from.0), inner(from.1));
        let mut i = (r + 1) % 8;
        while i != r {
            if mirror == Mirror::Both && i == 4 && r != 5 {
                i = 5;
            }
            let c = (x + COMPASS[i as usize].0, y + COMPASS[i as usize].1);
            if self.inside(c) && self.get(c) != START {
                self.set(c, MOUNTAIN);
                return c;
            }
            i = (i + 1) % 8;
        }
        (0, 0)
    }
}

struct Coarse {
    b: i32,
    cells: Vec<u8>,
}

impl Coarse {
    /// Sea outside.
    fn get(&self, (x, y): Cell) -> u8 {
        if (0..self.b).contains(&x) && (0..self.b).contains(&y) { self.cells[(y * self.b + x) as usize] } else { SEA }
    }

    fn set(&mut self, (x, y): Cell, v: u8) {
        self.cells[(y * self.b + x) as usize] = v;
    }
}

fn coarse(b: i32, land: i32, key: &Key, chance: &mut Chance) -> (Coarse, Vec<Cell>) {
    let mut grid = Coarse { b, cells: vec![SEA; (b * b) as usize] };
    let players = i32::from(key.players);
    let land = Real::from(b * b) * (Real::from(land) / 100) - players;
    let starts = if key.mirror == Mirror::None {
        let starts = spread(&mut grid, players, chance);
        for _ in 0..land.cut() {
            let from = chance.below(b * b) as usize;
            let all = grid.cells.len();
            if let Some(i) = (from..all).chain(0..from).find(|i| grid.cells[*i] == SEA) {
                grid.cells[i] = LAND;
            }
        }
        starts
    } else {
        let parts = if key.mirror == Mirror::Both { 4 } else { 2 };
        for _ in 0..(land / parts).cut() {
            let free = (0..PATIENCE).map(|_| part(b, key.mirror, chance)).find(|c| grid.get(*c) == SEA);
            if let Some(c) = free {
                grid.set(c, LAND);
            }
        }
        mirrored(&mut grid, key, chance)
    };
    (grid, starts)
}

/// Starts far from each other: a new one stands in the row and the column
/// with the least of the others near them.
fn spread(grid: &mut Coarse, players: i32, chance: &mut Chance) -> Vec<Cell> {
    let b = grid.b;
    let x = chance.below(b);
    let mut starts = vec![(x, chance.below(b))];
    grid.set(starts[0], START);
    let (mut columns, mut rows) = (vec![0i32; b as usize], vec![0i32; b as usize]);
    let near = |list: &mut [i32], at: i32| {
        for (i, v) in list.iter_mut().enumerate() {
            *v += (b - (at - i as i32).abs()).pow(3);
        }
    };
    let least = |list: &[i32]| (0..list.len()).min_by_key(|i| list[*i]).unwrap_or(0);
    for _ in 1..players {
        let last = starts[starts.len() - 1];
        near(&mut columns, last.0);
        near(&mut rows, last.1);
        let (x, y) = (least(&columns), least(&rows));
        let free = |c: Cell| starts.iter().map(|s| steps(*s, c)).min().unwrap_or(0).min(2 * b);
        let mut best = 0;
        // others that are nearly as empty, but farther from everybody
        let mut better = |list: &[i32], at: usize, cell: &dyn Fn(i32) -> Cell| {
            let most = 2 * list[at] / 5 + list[at];
            let here = free(cell(at as i32));
            let mut found = at;
            for j in (0..list.len()).filter(|j| *j != at && most > list[*j]) {
                let there = free(cell(j as i32));
                if there > here && there > best {
                    (found, best) = (j, there);
                }
            }
            found as i32
        };
        let x = better(&columns, x, &|j| (j, y as i32));
        let y = better(&rows, y, &|j| (x, j));
        grid.set((x, y), START);
        starts.push((x, y));
    }
    starts
}

/// A cell of the part that the others are copied from.
fn part(b: i32, mirror: Mirror, chance: &mut Chance) -> Cell {
    match mirror {
        Mirror::Short => {
            let x = chance.below(b);
            (x, x + chance.below(b - x))
        }
        Mirror::Long => {
            let x = chance.below(b);
            (x, chance.below(b - x))
        }
        _ => {
            let x = chance.below(b / 2);
            (x, x + chance.below(b - 2 * x))
        }
    }
}

/// The same, but not on the mirrors.
fn part_for_start(b: i32, mirror: Mirror, chance: &mut Chance) -> Cell {
    match mirror {
        Mirror::Short => {
            let x = chance.below(b - 1);
            (x, x + 1 + chance.below(b - x - 1))
        }
        Mirror::Long => {
            let x = chance.below(b - 1);
            (x, chance.below(b - x - 1))
        }
        _ => {
            let x = chance.below((b - 1) / 2);
            (x, x + 1 + chance.below(b - 2 * x - 2))
        }
    }
}

fn mirrored(grid: &mut Coarse, key: &Key, chance: &mut Chance) -> Vec<Cell> {
    let b = grid.b;
    let players = usize::from(key.players);
    let mut lists: [Vec<Cell>; 4] = Default::default();
    let mut made = 0;
    while made < players {
        let mut c = (0, 0);
        for _ in 0..40 {
            c = part_for_start(b, key.mirror, chance);
            if !matches!(grid.get(c), START | LAND) {
                break;
            }
        }
        grid.set(c, START);
        lists[0].push(c);
        made += 1;
        let (x, y) = c;
        let (long, short) = ((b - 1 - y, b - 1 - x), (y, x));
        let images = [(key.mirror.long(), 2, long), (key.mirror.short(), 1, short), (key.mirror == Mirror::Both, 3, (b - 1 - x, b - 1 - y))];
        for (_, list, c) in images.into_iter().filter(|i| i.0) {
            if made < players {
                lists[list].push(c);
                made += 1;
            }
        }
    }
    lists.concat()
}

impl Layout {
    /// Different cells where players begin; fewer than players if chance put
    /// two at the same place.
    pub fn places(&self) -> usize {
        self.starts.iter().collect::<BTreeSet<_>>().len()
    }
}
