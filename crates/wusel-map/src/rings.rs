// Copyright (c) 2015 - 2018
// Ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
// The original is under the MIT License, see NOTICE.md.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Painting the ground of Settlers III and IV.
//!
//! Neighbours may only be one step apart in the tree of terrains
//! ([`crate::terrain::Table`]), so between grass and rock there has to be a
//! ring of the terrain in between. JSettlers fills the brush with the parent
//! terrains first and refuses points that do not fit. Here the same result is
//! worked out in one go: for every point the terrains that are possible in
//! view of the points that must stay, and of these the nearest to the wanted
//! one. In a tree this always fits together, whatever the order. Added are
//! rings that grow out of the brush, the edge of the map, rivers and repairs.

use crate::doc::Game;
use crate::grid::Grid;
use crate::sheet::Sheet;
use crate::terrain::{DEEP, GRASS, Kind, RIVER, Steps, Table};

/// Marks a set of terrains that something is known about.
const NARROWED: u64 = 1 << 63;

/// Where the rings go.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Grow {
    /// Into the brush if it is large enough for all rings, else out of it.
    #[default]
    Auto,
    /// Into the brush: nothing outside of it changes, small brushes may not
    /// reach the wanted terrain.
    Inside,
    /// Around the brush: all of it gets the wanted terrain.
    Outside,
}

/// The new terrain of every point that changes when `cells` are painted.
/// `ground` is the terrain layer.
pub fn paint(
    grid: &Grid,
    table: &Table,
    ground: &[u16],
    cells: &[usize],
    terrain: u16,
    grow: Grow,
) -> Vec<(usize, u16)> {
    let mut work = Work::new(grid, table, ground);
    if let Some(t) = table.place(terrain) {
        if table.terrains[t].kind == Kind::River {
            work.river(cells, terrain);
        } else {
            work.paint(cells, t, grow);
        }
    }
    work.changes()
}

/// Puts down terrains that belong together, such as a copied piece of a map,
/// and lets the surroundings follow.
pub fn place(grid: &Grid, table: &Table, ground: &[u16], pieces: &[(usize, u16)]) -> Vec<(usize, u16)> {
    let mut work = Work::new(grid, table, ground);
    let mut fixed = Vec::new();
    for &(i, terrain) in pieces.iter().filter(|p| !grid.on_border(p.0)) {
        work.set(i, terrain);
        let class = work.class(i);
        let fits = work.reachable(i, class, &table.tree);
        if fits != class {
            work.set(i, table.terrains[fits].id);
        }
        fixed.push((i, fits));
    }
    let rivers: Vec<(usize, u16)> = work.touched.iter().map(|&i| (i, work.ground[i])).collect();
    work.outside(&fixed, false);
    for (i, terrain) in rivers {
        if table.get(terrain).is_some_and(|t| t.kind == Kind::River) {
            work.set(i, terrain);
        }
    }
    work.dry_out();
    // a piece whose own points do not fit, or a map that did not before
    let mut near = vec![false; grid.len()];
    for &i in &work.touched {
        near[i] = true;
    }
    work.even_out(|i| near[i]);
    work.changes()
}

/// Makes all neighbours fit that do not, and the edge of the map deep water:
/// of each pair the one changes that has fewer points of its kind around it.
/// What cannot be put right this way becomes grass, as far around as needed.
/// Returns the new terrains.
pub fn repair(grid: &Grid, table: &Table, ground: &[u16]) -> Vec<(usize, u16)> {
    let mut work = Work::new(grid, table, ground);
    work.edge();
    // Each round puts right one side of every pair; new pairs next to it need
    // another round.
    let mut open = misfits(grid, table, &work.ground);
    for _ in 0..64 {
        let mut next = Vec::new();
        for &i in &open {
            for j in grid.neighbours(i) {
                let (a, b) = (work.ground[i], work.ground[j]);
                if table.allowed(a, b) || table.tolerated(a, b) {
                    continue;
                }
                let alike = |i: usize| {
                    let same = |&n: &usize| work.ground[n] == work.ground[i];
                    (grid.on_border(i), grid.neighbours(i).filter(same).count())
                };
                let keep = if (alike(j), i) > (alike(i), j) { j } else { i };
                let before = work.touched.len();
                let class = work.reachable(keep, work.class(keep), &table.tree);
                work.outside(&[(keep, class)], false);
                next.extend(work.touched[before..].iter().copied());
                next.extend([i, j]);
            }
        }
        if next.is_empty() {
            break;
        }
        next.sort_unstable();
        next.dedup();
        open = next;
    }
    work.even_out(|_| true);
    work.changes()
}

/// Like [`repair`], but a symmetric map stays symmetric; it puts more grass
/// where things do not fit.
pub fn repair_evenly(grid: &Grid, table: &Table, ground: &[u16]) -> Vec<(usize, u16)> {
    let mut work = Work::new(grid, table, ground);
    work.edge();
    work.even_out(|_| true);
    work.changes()
}

struct Work<'a> {
    grid: &'a Grid,
    table: &'a Table,
    old: &'a [u16],
    ground: Vec<u16>,
    /// Points written to, some more than once.
    touched: Vec<usize>,
}

impl<'a> Work<'a> {
    fn new(grid: &'a Grid, table: &'a Table, old: &'a [u16]) -> Self {
        Work { grid, table, old, ground: old.to_vec(), touched: Vec::new() }
    }

    /// Deep water at the edge, and nothing unknown.
    fn edge(&mut self) {
        let deep = self.table.place(DEEP).unwrap_or(0);
        for i in 0..self.grid.len() {
            if self.table.place(self.ground[i]).is_none() {
                self.set(i, GRASS);
            }
        }
        let wrong = |&i: &usize| self.grid.on_border(i) && self.ground[i] != DEEP;
        let edge: Vec<(usize, usize)> = (0..self.grid.len()).filter(wrong).map(|i| (i, deep)).collect();
        if !edge.is_empty() {
            self.outside(&edge, false);
        }
    }

    /// Fills the surroundings of points that do not fit with grass and rings,
    /// each time a little wider until everything fits.
    fn even_out(&mut self, near: impl Fn(usize) -> bool) {
        let grass = self.table.place(GRASS).unwrap_or(0);
        for wide in 1..self.grid.w.max(self.grid.h) {
            let mut bad = misfits(self.grid, self.table, &self.ground);
            bad.retain(|&i| near(i) || self.grid.neighbours(i).any(&near));
            if bad.is_empty() {
                break;
            }
            let cells: Vec<usize> = bad.iter().flat_map(|&i| self.grid.around(i, wide)).collect();
            self.paint(&cells, grass, Grow::Inside);
        }
    }

    fn changes(mut self) -> Vec<(usize, u16)> {
        self.touched.sort_unstable();
        self.touched.dedup();
        let new = |&i: &usize| (i, self.ground[i]);
        self.touched.iter().map(new).filter(|&(i, t)| self.old[i] != t).collect()
    }

    fn set(&mut self, i: usize, terrain: u16) {
        if self.ground[i] != terrain {
            self.ground[i] = terrain;
            self.touched.push(i);
        }
    }

    /// Place of a point's terrain in the table; a river counts as the ground
    /// it runs through, something unknown as grass.
    fn class(&self, i: usize) -> usize {
        let table = self.table;
        let of = |id| table.place(id).unwrap_or(0);
        match table.get(self.ground[i]) {
            Some(t) if t.kind == Kind::River => of(t.parent),
            Some(t) => of(t.id),
            None => of(GRASS),
        }
    }

    /// Writes a class unless the point (a river, say) already is one.
    fn set_class(&mut self, i: usize, class: usize) {
        if self.class(i) != class {
            self.set(i, self.table.terrains[class].id);
        }
    }

    fn paint(&mut self, cells: &[usize], t: usize, grow: Grow) {
        let mut inside = Sheet::new(false, self.ground.len());
        let mut cells: Vec<usize> = cells.to_vec();
        cells.sort_unstable();
        cells.dedup();
        cells.retain(|&i| !self.grid.on_border(i));
        for &i in &cells {
            inside[i] = true;
        }
        if grow != Grow::Outside {
            self.inside(&cells, &inside, t);
        }
        let tree = &self.table.tree;
        let wanted: Vec<(usize, usize)> = match grow {
            Grow::Inside => Vec::new(),
            Grow::Outside => cells.iter().map(|&i| (i, self.reachable(i, t, tree))).collect(),
            Grow::Auto => {
                let deepest = self.deepest(&cells, &inside);
                deepest.into_iter().map(|i| (i, self.reachable(i, t, tree))).collect()
            }
        };
        let missing: Vec<(usize, usize)> =
            wanted.into_iter().filter(|&(i, t)| self.ground[i] != self.table.terrains[t].id).collect();
        if !missing.is_empty() {
            self.outside(&missing, false);
            if grow == Grow::Auto {
                self.inside(&cells, &inside, t);
            }
        }
        self.dry_out();
    }

    /// The terrain nearest to `t` a point can have so far from the edge of
    /// the map, which is always deep water.
    fn reachable(&self, i: usize, t: usize, steps: &Steps) -> usize {
        if self.grid.wraps {
            return t;
        }
        let (x, y) = self.grid.xy(i);
        let (x, y) = (x as i32, y as i32);
        let away = x.min(y).min(self.grid.w - 1 - x).min(self.grid.h - 1 - y);
        let deep = self.table.place(DEEP).unwrap_or(0);
        steps.nearest(steps.within(deep, away as usize), t)
    }

    /// Sets the points to what is nearest to `t` without changing any other.
    fn inside(&mut self, cells: &[usize], inside: &Sheet<bool>, t: usize) {
        let mut start = Vec::new();
        let mut seen = Sheet::new(false, self.ground.len());
        for &i in cells {
            for j in self.grid.neighbours(i).filter(|&j| !inside[j]) {
                if !std::mem::replace(&mut seen[j], true) {
                    start.push((j, self.class(j)));
                }
            }
        }
        // Where the map has grass right at the water the points around are
        // closer to each other than the tree says. There, and only there,
        // the same is allowed for the new ones.
        let mut loose = Sheet::new(false, self.ground.len());
        let mut possible = Sheet::new(0, 0);
        for wide in 1..=self.table.terrains.len() as i32 {
            let clash;
            (possible, _, clash) = self.spread(&start, |i| loose[i], |i| !inside[i], |_, _| false);
            for &i in &clash {
                for j in self.grid.around(i, wide) {
                    loose[j] = true;
                }
            }
            if clash.is_empty() {
                break;
            }
        }
        for &i in cells {
            let new = match possible[i] {
                0 => t,
                set => self.table.tree.nearest(set, t),
            };
            // whatever was here before, a river too, is painted over
            self.set(i, self.table.terrains[new].id);
        }
    }

    /// Sets the points to the given classes and changes the others as little
    /// as possible. `banks`: grass may lie right at the water.
    fn outside(&mut self, fixed: &[(usize, usize)], banks: bool) {
        let done = |i: usize, set: u64| set & 1 << self.class(i) != 0;
        let (possible, seen, _) = self.spread(fixed, |_| banks, |_| false, done);
        let steps = if banks { &self.table.banks } else { &self.table.tree };
        for i in seen {
            self.set_class(i, steps.nearest(possible[i], self.class(i)));
        }
        for &(i, t) in fixed {
            self.set(i, self.table.terrains[t].id);
        }
    }

    /// Works out which terrains are possible around the given points, step by
    /// step until nothing changes any more. Points that are `fixed` stay,
    /// those that are `done` pass nothing on. Around `loose` points grass may
    /// lie at the water. Returns the possible terrains (0 = all of them), the
    /// points reached, and those where nothing would be possible.
    fn spread(
        &self,
        start: &[(usize, usize)],
        loose: impl Fn(usize) -> bool,
        fixed: impl Fn(usize) -> bool,
        done: impl Fn(usize, u64) -> bool,
    ) -> (Sheet<u64>, Vec<usize>, Vec<usize>) {
        let everything = u64::MAX >> (64 - self.table.terrains.len());
        // 0 stands for "everything"
        let mut possible = Sheet::new(0u64, self.ground.len());
        let mut incoming = Sheet::new(0u64, self.ground.len());
        let (mut seen, mut clash) = (Vec::new(), Vec::new());
        let mut front: Vec<usize> = Vec::new();
        for &(i, t) in start {
            possible[i] = 1 << t;
            front.push(i);
        }
        // All points of a round are worked out from the round before, so the
        // order of the points makes no difference and mirrored strokes stay
        // mirrored.
        let mut reached: Vec<usize> = Vec::new();
        while !front.is_empty() {
            for &i in &front {
                let tree = self.table.tree.widen(possible[i]);
                // hardly ever needed
                let banks = std::cell::LazyCell::new(|| self.table.banks.widen(possible[i]));
                for j in self.grid.neighbours(i).filter(|&j| !fixed(j)) {
                    let near = if loose(i) || loose(j) { *banks } else { tree };
                    if near == everything {
                        continue;
                    }
                    if incoming[j] == 0 {
                        incoming[j] = everything | NARROWED;
                        reached.push(j);
                    }
                    incoming[j] &= near | NARROWED;
                }
            }
            front.clear();
            for j in reached.drain(..) {
                let near = std::mem::take(&mut incoming[j]) & !NARROWED;
                let before = if possible[j] == 0 { everything } else { possible[j] };
                let now = before & near;
                if now == 0 {
                    clash.push(j);
                    continue;
                }
                if now == before {
                    continue;
                }
                if possible[j] == 0 {
                    seen.push(j);
                }
                possible[j] = now;
                if !done(j, now) {
                    front.push(j);
                }
            }
        }
        (possible, seen, clash)
    }

    /// The points of each connected part of the brush that are farthest from
    /// its rim.
    fn deepest(&self, cells: &[usize], inside: &Sheet<bool>) -> Vec<usize> {
        let mut depth = Sheet::new(0u32, self.ground.len());
        let mut queue: Vec<usize> = Vec::new();
        for &i in cells {
            let rim = self.grid.neighbours(i).any(|j| !inside[j]) || self.grid.on_border(i);
            if rim {
                depth[i] = 1;
                queue.push(i);
            }
        }
        if queue.is_empty() {
            // the brush covers the whole map
            return cells.to_vec();
        }
        let mut n = 0;
        while n < queue.len() {
            let i = queue[n];
            n += 1;
            for j in self.grid.neighbours(i) {
                if inside[j] && depth[j] == 0 {
                    depth[j] = depth[i] + 1;
                    queue.push(j);
                }
            }
        }
        let mut out = Vec::new();
        let mut seen = Sheet::new(false, self.ground.len());
        for &start in cells {
            if seen[start] {
                continue;
            }
            seen[start] = true;
            let mut part = vec![start];
            let mut n = 0;
            while n < part.len() {
                for j in self.grid.neighbours(part[n]) {
                    if inside[j] && !seen[j] {
                        seen[j] = true;
                        part.push(j);
                    }
                }
                n += 1;
            }
            let most = part.iter().map(|&i| depth[i]).max().unwrap_or(0);
            out.extend(part.into_iter().filter(|&i| depth[i] == most));
        }
        out
    }

    /// Runs a river over the given points of the land; water stays.
    fn river(&mut self, cells: &[usize], terrain: u16) {
        let table = self.table;
        let is = |id: u16, kind| table.get(id).is_some_and(|t| t.kind == kind);
        let ground = self.ground.clone();
        let mut bed: Vec<usize> = cells.to_vec();
        bed.sort_unstable();
        bed.dedup();
        bed.retain(|&i| !is(ground[i], Kind::Water) && !self.grid.on_border(i));
        let parent = table.get(terrain).map_or(GRASS, |t| t.parent);
        let class = table.place(parent).unwrap_or(0);
        // In Settlers IV a river needs grass on both sides, also where it
        // crosses a beach.
        let mut banks = bed.clone();
        if table.game == Game::S4 {
            for &i in &bed {
                let sides = self.grid.neighbours(i);
                banks.extend(sides.filter(|&j| !is(ground[j], Kind::Water) && !self.grid.on_border(j)));
            }
            banks.sort_unstable();
            banks.dedup();
        }
        let fixed: Vec<(usize, usize)> = banks
            .iter()
            .filter(|&&i| !is(ground[i], Kind::River))
            .map(|&i| (i, self.reachable(i, class, &table.banks)))
            .collect();
        self.outside(&fixed, true);
        for i in bed {
            if self.class(i) == class {
                self.set(i, terrain);
            }
        }
        self.dry_out();
    }

    /// Rivers cannot run past everything: next to a changed point they turn
    /// into the ground around them if they no longer fit.
    fn dry_out(&mut self) {
        let mut near: Vec<usize> = self.touched.clone();
        near.sort_unstable();
        near.dedup();
        let around: Vec<usize> = near.iter().flat_map(|&i| self.grid.neighbours(i)).collect();
        near.extend(around);
        near.sort_unstable();
        near.dedup();
        for i in near {
            let river = self.ground[i];
            let Some(t) = self.table.get(river).filter(|t| t.kind == Kind::River) else { continue };
            let fits = |id: u16| self.grid.neighbours(i).all(|j| self.table.allowed(id, self.ground[j]));
            if fits(river) {
                continue;
            }
            // only the widest river has a mouth
            let new = if fits(RIVER) { RIVER } else { t.parent };
            self.set(i, new);
        }
    }
}

/// Points with a neighbour that does not fit.
pub fn misfits(grid: &Grid, table: &Table, ground: &[u16]) -> Vec<usize> {
    let bad = |i: &usize| {
        let a = ground[*i];
        grid.neighbours(*i).any(|j| !table.allowed(a, ground[j]) && !table.tolerated(a, ground[j]))
    };
    (0..grid.len()).filter(bad).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::brush::Random;
    use crate::grid::Symmetry;
    use crate::terrain::SHORE;

    fn apply(ground: &mut [u16], changes: Vec<(usize, u16)>) {
        for (i, t) in changes {
            ground[i] = t;
        }
    }

    fn valid(grid: &Grid, table: &Table, ground: &[u16]) {
        for i in 0..grid.len() {
            assert!(!grid.on_border(i) || ground[i] == DEEP);
            for j in grid.neighbours(i) {
                assert!(table.allowed(ground[i], ground[j]), "{} next to {}", ground[i], ground[j]);
            }
        }
    }

    /// A map of one terrain in the middle, sea around it.
    fn island(grid: &Grid, table: &Table, terrain: u16) -> Vec<u16> {
        let mut ground = vec![DEEP; grid.len()];
        let all: Vec<usize> = (0..grid.len()).collect();
        let c = paint(grid, table, &ground, &all, terrain, Grow::Auto);
        apply(&mut ground, c);
        valid(grid, table, &ground);
        ground
    }

    /// Every terrain on every other with every size and way to grow.
    #[test]
    fn all_pairs_s3() {
        all_pairs(Game::S3);
    }

    #[test]
    fn all_pairs_s4() {
        all_pairs(Game::S4);
    }

    fn all_pairs(game: Game) {
        let table = Table::of(game).unwrap();
        let grid = Grid::new(game, 56, 56);
        let middle = 28 * 56 + 28;
        for below in &table.terrains {
            if below.kind == Kind::River {
                continue;
            }
            let start = island(&grid, table, below.id);
            assert_eq!(start[middle], below.id, "{below:?}");
            for t in &table.terrains {
                for r in [0, 1, 7] {
                    let cells = grid.around(middle, r);
                    for grow in [Grow::Auto, Grow::Inside, Grow::Outside] {
                        let changes = paint(&grid, table, &start, &cells, t.id, grow);
                        if grow == Grow::Inside && t.kind != Kind::River {
                            assert!(changes.iter().all(|c| cells.contains(&c.0)));
                        }
                        let mut ground = start.clone();
                        apply(&mut ground, changes);
                        valid(&grid, table, &ground);
                        let river = t.kind == Kind::River;
                        if grow != Grow::Inside && !(river && below.kind == Kind::Water) {
                            assert_eq!(ground[middle], t.id, "{} on {} {r}", t.key, below.key);
                        }
                        if grow == Grow::Outside && !river {
                            assert!(cells.iter().all(|&i| ground[i] == t.id));
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn thousands_of_strokes_s3() {
        thousands_of_strokes(Game::S3);
    }

    #[test]
    fn thousands_of_strokes_s4() {
        thousands_of_strokes(Game::S4);
    }

    fn thousands_of_strokes(game: Game) {
        let table = Table::of(game).unwrap();
        let grid = Grid::new(game, 40, 40);
        let images = grid.symmetry(Symmetry::BothDiagonals).unwrap();
        let mut random = Random::new(7);
        let mut ground = vec![DEEP; grid.len()];
        for n in 0..3000 {
            let at = random.below(grid.len() as u32) as usize;
            let terrain = table.terrains[random.below(table.terrains.len() as u32) as usize].id;
            let grow = [Grow::Auto, Grow::Inside, Grow::Outside][random.below(3) as usize];
            let mut cells = grid.around(at, random.below(6) as i32);
            if n % 3 == 0 {
                cells.retain(|_| random.below(3) != 0);
            }
            let all: Vec<usize> =
                cells.iter().flat_map(|&i| images.of(&grid, i)).map(|c| c.0).collect();
            let c = paint(&grid, table, &ground, &all, terrain, grow);
            apply(&mut ground, c);
            for i in 0..grid.len() {
                for (j, _) in images.of(&grid, i) {
                    assert_eq!(ground[i], ground[j], "stroke {n}");
                }
            }
            valid(&grid, table, &ground);
        }
    }

    #[test]
    fn a_river_to_the_sea() {
        for game in [Game::S3, Game::S4] {
            let table = Table::of(game).unwrap();
            let grid = Grid::new(game, 64, 64);
            let mut ground = island(&grid, table, GRASS);
            let line: Vec<usize> = (0..64).map(|x| 32 * 64 + x).collect();
            let c = paint(&grid, table, &ground, &line, 97, Grow::Auto);
            apply(&mut ground, c);
            valid(&grid, table, &ground);
            // it reaches the shore on both sides
            let first = line.iter().position(|&i| table.get(ground[i]).unwrap().kind == Kind::River).unwrap();
            assert_eq!(ground[line[first - 1]], SHORE);
            assert_eq!(ground[line[32]], 97);
        }
    }

    #[test]
    fn repairs() {
        let table = Table::of(Game::S4).unwrap();
        let grid = Grid::new(Game::S4, 48, 48);
        let mut random = Random::new(3);
        for _ in 0..50 {
            let mut ground = island(&grid, table, GRASS);
            for _ in 0..random.below(30) {
                let i = random.below(grid.len() as u32) as usize;
                ground[i] = table.terrains[random.below(table.terrains.len() as u32) as usize].id;
            }
            let c = repair(&grid, table, &ground);
            apply(&mut ground, c);
            assert!(misfits(&grid, table, &ground).is_empty());
            assert!((0..grid.len()).all(|i| !grid.on_border(i) || ground[i] == DEEP));
        }
    }

    #[test]
    fn pieces() {
        let table = Table::of(Game::S4).unwrap();
        let grid = Grid::new(Game::S4, 56, 56);
        let hill = {
            let ground = island(&grid, table, GRASS);
            let c = paint(&grid, table, &ground, &grid.around(28 * 56 + 28, 1), 128, Grow::Outside);
            let mut g = ground;
            apply(&mut g, c);
            g
        };
        let cells = grid.around(28 * 56 + 28, 6);
        for (dx, dy) in [(0, 0), (5, 3), (-20, 4), (17, -20), (-24, -24)] {
            let mut ground = island(&grid, table, 5);
            let at = |i: usize| {
                let (x, y) = grid.xy(i);
                grid.index((x as i32 + dx) as u16, (y as i32 + dy) as u16)
            };
            let pieces: Vec<(usize, u16)> =
                cells.iter().filter_map(|&i| Some((at(i)?, hill[i]))).collect();
            let c = place(&grid, table, &ground, &pieces);
            apply(&mut ground, c);
            valid(&grid, table, &ground);
        }
    }
}
