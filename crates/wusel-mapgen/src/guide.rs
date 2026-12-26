// SPDX-License-Identifier: GPL-3.0-or-later

//! How the steps follow a [`Sketch`].
//!
//! The sheet is blurred a little and read between its cells, so its steps
//! vanish; then noise as large as a few cells and as small as a few points is
//! added before it is decided on which side of a border a point lies. So
//! coasts, feet of mountains and edges of woods run about where somebody drew
//! them, and never straight. Strips only a cell or two wide are blurred and
//! bent less: they would be torn apart.
//!
//! All steps ask the guide only if there is one. Without a sketch nothing of
//! this happens, and old recipes give the maps they always gave.

use crate::num::{cos, sin};
use crate::plan::{Class, Plan};
use crate::recipe::Values;
use crate::sketch::{Close, Paint, Sketch, Trouble, Wrong};
use crate::space::{STEP, Same, Space};
use crate::starts::Room;
use wusel_map::doc::Game;
use wusel_map::grid::{Grid, Rows};
use wusel_map::names::ObjectKind;

/// Cells around a shape on an otherwise empty sheet that belong to the other
/// side, so that the shape can be seen.
const MARGIN: usize = 3;
/// No place to begin.
const NEVER: i32 = 1 << 24;

pub struct Guide {
    pub close: Close,
    /// The sheet, equal on all images, and its cells as points.
    pub sheet: Sketch,
    grid: Grid,
    /// By point: the cell it lies in.
    cell: Vec<u16>,
    /// By point: from water (-256) to land (256).
    pub side: Vec<i16>,
    /// The same with coasts bent only a little: how far from the pen's line.
    deep: Vec<i16>,
    /// Nobody has drawn water, it only lies around the land.
    only_land: bool,
    /// By point: whether chance decides about land and water.
    pub free: Vec<bool>,
    /// By point: what is wanted on the land; `Chance` if nothing is.
    pub tag: Vec<Paint>,
    /// By point: rivers, 256 in the middle of the line.
    pub bed: Vec<u16>,
    /// By [`Paint`]: on the sheet at all.
    has: [bool; Paint::COUNT],
    /// Share of the open part of the sheet that is land, in percent, if the
    /// style has nothing to say about it.
    pub open_land: Option<i32>,
    /// By cell: how much of a home is lost there, in sixteenths of a step.
    bad: Vec<i32>,
    /// By cell: whether somebody can build there.
    open: Vec<bool>,
    /// By cell: the land it belongs to, 0 = none; and by land how many
    /// players may begin on it.
    part: Vec<u16>,
    pub quota: Vec<usize>,
    /// Places to begin, by player.
    pub starts: Vec<(usize, usize)>,
    /// By cell: so near the edge of the map that the sea there takes it.
    edge: Vec<bool>,
    /// Steps between two cells.
    pub step: i32,
    pub troubles: Vec<Trouble>,
}

/// The point in the middle of a cell.
fn point_of(space: &Space, grid: &Grid, c: usize) -> usize {
    let (w, h, cols, rows) = (space.grid.w, space.grid.h, grid.w, grid.h);
    let (x, y) = (c as i32 % cols, c as i32 / cols);
    if grid.rows == Rows::Shifted {
        let y0 = y * h / rows;
        let across = (2 * x + (y & 1)) * w / cols;
        let x0 = (across - (y0 & 1)).div_euclid(2).rem_euclid(w);
        (y0 * w + x0) as usize
    } else {
        let at = |n: i32, of: i32, whole: i32| ((2 * n + 1) * whole / (2 * of)).min(whole - 1);
        (at(y, rows, h) * w + at(x, cols, w)) as usize
    }
}

/// The four cells around a point, with weights that add up to 256.
fn corners(space: &Space, grid: &Grid, i: usize) -> [(usize, i32); 4] {
    let (w, h, cols, rows) = (space.grid.w, space.grid.h, grid.w, grid.h);
    let (x, y) = (i as i32 % w, i as i32 / w);
    let shifted = grid.rows == Rows::Shifted;
    let (u, v) = if shifted {
        ((2 * x + (y & 1)) * 128 * cols / w, y * 256 * rows / h)
    } else {
        ((2 * x + 1) * 128 * cols / w - 128, (2 * y + 1) * 128 * rows / h - 128)
    };
    let fit = |n: i32, of: i32| if grid.wraps { n.rem_euclid(of) } else { n.clamp(0, of - 1) };
    let mut out = [(0, 0); 4];
    let (row, down) = (v.div_euclid(256), v.rem_euclid(256));
    for (k, (r, part)) in [(row, 256 - down), (row + 1, down)].into_iter().enumerate() {
        let u = if shifted { u - 128 * r.rem_euclid(2) } else { u };
        let (column, across) = (u.div_euclid(256), u.rem_euclid(256));
        let at = |c: i32| (fit(r, rows) * cols + fit(c, cols)) as usize;
        out[2 * k] = (at(column), (256 - across) * part / 256);
        out[2 * k + 1] = (at(column + 1), across * part / 256);
    }
    out
}

/// Mixes every cell with its neighbours, `times` times; `own`: of ten parts
/// what a cell keeps. Those that are `thin` stay as they are.
fn blur(grid: &Grid, cells: &mut [i32], thin: &[bool], own: i32, times: usize) {
    for _ in 0..times {
        let old = cells.to_vec();
        for i in (0..cells.len()).filter(|i| !thin[*i]) {
            let (mut sum, mut n) = (0, 0);
            for j in grid.neighbours(i) {
                sum += old[j];
                n += 1;
            }
            cells[i] = (old[i] * own + sum * (10 - own) / n.max(1)) / 10;
        }
    }
}

/// Cells of a strip so narrow that no cell of it has only its like around it,
/// `deep` cells far.
fn thin<T: PartialEq + Copy>(grid: &Grid, kind: &[T], deep: usize) -> Vec<bool> {
    let mut solid = vec![true; kind.len()];
    for _ in 0..deep {
        let old = solid.clone();
        (0..kind.len()).for_each(|i| solid[i] = grid.neighbours(i).all(|j| old[j] && kind[j] == kind[i]));
    }
    for _ in 0..deep {
        let old = solid.clone();
        (0..kind.len()).for_each(|i| solid[i] |= grid.neighbours(i).any(|j| old[j] && kind[j] == kind[i]));
    }
    solid.into_iter().map(|s| !s).collect()
}

/// Keeps a value below `most`, small ones nearly as they are. A hard limit would give straight
/// borders wherever chance goes beyond it.
fn below(n: i32, most: i32, soft: i32) -> i32 {
    n * most / (n.abs() + soft)
}

/// How far chance may move the border between land and water at a point. `here`: from water
/// (-256) to land (256); `wet`: how much of it is water. Land next to what is left to chance has no
/// coast there: holes along that line would be long inlets behind a strip of land.
fn bend_coast(here: i32, wet: i32, bent: i32) -> i32 {
    let other = if here > 0 { wet } else { here + wet };
    let most = here.abs() - 1 + other.max(0) * 4;
    match here.signum() {
        1 => bent.max(-most),
        -1 => bent.min(most),
        _ => bent,
    }
}

/// How good a cell is for a home, in percent.
fn worth(game: Game, p: Paint) -> i32 {
    match p {
        Paint::Land => 100,
        Paint::Stones => 90,
        Paint::Forest => 80,
        Paint::Chance => 70,
        Paint::River => 60,
        Paint::Desert if game.has_triangles() => 15,
        Paint::Desert => 60,
        Paint::Mountain => 25,
        Paint::Ore => 15,
        Paint::Water | Paint::Swamp | Paint::Snow => 0,
    }
}

impl Guide {
    pub fn new(space: &Space, sketch: &Sketch, set: &Values, seed: u64) -> Guide {
        let coarse = sketch.grid(space.game);
        let images = crate::space::symmetry(&coarse, set.word("symmetry")).unwrap_or_else(wusel_map::grid::Images::none);
        let sheet = if space.parts() > 1 { sketch.evened(&coarse, &images) } else { sketch.clone() };
        let has = Paint::ALL.map(|p| sheet.has(p));
        let step = (space.grid.w / coarse.w).max(1);

        // 1. what an empty cell means next to a shape that stands alone
        let count = |p: fn(Paint) -> bool| sheet.cells().iter().filter(|c| p(**c)).count();
        let (land, water) = (count(Paint::is_land), count(|p| p == Paint::Water));
        let plain = count(|p| p == Paint::Land);
        let only_land = water == 0 && plain * 4 >= land && plain > 0;
        let only_water = land == 0 && water > 0;
        let mut cells = sheet.cells().to_vec();
        let mut open_land = None;
        if only_land || only_water {
            let mut near: Vec<bool> = cells.iter().map(|c| *c != Paint::Chance).collect();
            for _ in 0..MARGIN {
                let old = near.clone();
                (0..near.len()).for_each(|i| near[i] |= coarse.neighbours(i).any(|j| old[j]));
            }
            for (c, _) in cells.iter_mut().zip(&near).filter(|(c, n)| **n && **c == Paint::Chance) {
                *c = if only_land { Paint::Water } else { Paint::Land };
            }
            if only_land {
                let wet = set.n("water");
                open_land = Some((100 - wet) * (100 - wet) / 400);
            }
        }

        // 2. between the cells, bent by chance
        let sides: Vec<i32> = cells.iter().map(|c| if c.is_land() { 256 } else if *c == Paint::Water { -256 } else { 0 }).collect();
        // a coast on a large sheet has more cells, but the same hand has drawn it
        let more = (coarse.w.max(coarse.h) as usize).saturating_sub(32);
        let (own, times, bend) = match sheet.close {
            Close::Loose => (3, 3 + more / 8, 620),
            Close::Roughly => (4, 1 + more / 16, 420),
            Close::Closely => (7, 1, 170),
        };
        let deep = if times > 3 { 2 } else { 1 };
        let wide = |cells: i32| cells * (32 + more as i32) / 32;
        let bend = bend * (50 + set.n("coast")) / 100;
        let narrow = thin(&coarse, &sides, deep);
        let mut land_at = sides.clone();
        blur(&coarse, &mut land_at, &narrow, own, times);
        let mut wet_at: Vec<i32> = cells.iter().map(|c| if *c == Paint::Water { 256 } else { 0 }).collect();
        blur(&coarse, &mut wet_at, &narrow, own, times);
        let mut free_at: Vec<i32> = cells.iter().map(|c| if *c == Paint::Chance { 256 } else { 0 }).collect();
        blur(&coarse, &mut free_at, &narrow, own, times);
        // rivers are lines on the land, they have no area of their own
        let mut tags = cells.clone();
        for i in 0..tags.len() {
            if tags[i] == Paint::River {
                let near: Vec<Paint> = coarse.neighbours(i).map(|j| cells[j]).filter(|p| p.is_land() && *p != Paint::River).collect();
                tags[i] = Paint::ALL.into_iter().max_by_key(|p| near.iter().filter(|n| *n == p).count()).filter(|_| !near.is_empty()).unwrap_or(Paint::Land);
            }
        }
        let slim = thin(&coarse, &tags, deep);
        let mut layers: Vec<(Paint, Vec<i32>, Vec<i32>)> = Vec::new();
        let same = Same::default();
        let grain = if space.game.has_rings() { 3 } else { 2 };
        let noise = |name: &str, cells: i32| space.noise(crate::num::hash(seed, name), (step * wide(cells) / 2).max(6), grain, &same, |_| true);
        let coast = noise("sketch coasts", if sheet.close == Close::Loose { 12 } else { 7 });
        // on a large sheet coasts need small bays as well
        let teeth = if more > 0 { space.noise(crate::num::hash(seed, "sketch teeth"), (step * 3 / 2).max(6), grain, &same, |_| true) } else { Vec::new() };
        let (a, b) = (noise("sketch borders", 6), noise("sketch edges", 6));
        for (n, p) in Paint::ALL.into_iter().enumerate().filter(|(_, p)| tags.contains(p) && *p != Paint::Water) {
            let mut at: Vec<i32> = tags.iter().map(|t| if *t == p { 256 } else { 0 }).collect();
            blur(&coarse, &mut at, &slim, own, times);
            // each its own mix of the two noises
            let turn = n as i32 * 1024 / Paint::COUNT as i32;
            let (x, y) = (cos(turn), sin(turn));
            layers.push((p, at, if p == Paint::Chance { Vec::new() } else { (0..space.len()).map(|i| (a[i] * x + b[i] * y) / 1024).collect() }));
        }
        let beds: Vec<i32> = cells.iter().map(|c| if *c == Paint::River { 256 } else { 0 }).collect();
        // a strip keeps together
        let still: Vec<i32> = narrow.iter().map(|n| if *n { 60 } else { 256 }).collect();
        let still_tag: Vec<i32> = slim.iter().map(|n| if *n { 60 } else { 256 }).collect();

        let n = space.len();
        let mut out = Guide {
            close: sheet.close,
            cell: vec![0; n],
            side: vec![0; n],
            deep: vec![0; n],
            only_land,
            free: vec![false; n],
            tag: vec![Paint::Chance; n],
            bed: vec![0; n],
            has,
            open_land,
            bad: Vec::new(),
            open: Vec::new(),
            part: Vec::new(),
            quota: Vec::new(),
            starts: Vec::new(),
            edge: Vec::new(),
            step,
            troubles: Vec::new(),
            grid: coarse,
            sheet,
        };
        for i in 0..n {
            let near = corners(space, &coarse, i);
            let at = |list: &[i32]| near.iter().map(|(c, w)| list[*c] * w).sum::<i32>() / 256;
            out.cell[i] = near.iter().max_by_key(|c| c.1).map_or(0, |c| c.0) as u16;
            let calm = at(&still);
            // never so much that a hole could open far inside
            let bays = teeth.get(i).map_or(0, |t| t * bend / 1000 * (more as i32).min(48) / 128);
            let bent = below((coast[i] * bend / 1000 + bays) * calm / 256, 250, 150);
            let here = at(&land_at);
            let bent = bend_coast(here, at(&wet_at), bent);
            out.deep[i] = (here + bent / 3).clamp(-256, 256) as i16;
            out.side[i] = (here + bent).clamp(-256, 256) as i16;
            out.free[i] = at(&free_at) + coast[i] / 12 >= 128;
            out.bed[i] = at(&beds) as u16;
            let calm = at(&still_tag);
            let mut best = (i32::MIN, Paint::Chance);
            for (p, list, noise) in &layers {
                let here = at(list);
                let bent = noise.get(i).map_or(0, |n| below(n * bend * 3 / 5 / 1000 * calm / 256, 128, 80));
                if here > 0 && here + bent > best.0 {
                    best = (here + bent, *p);
                }
            }
            out.tag[i] = best.1;
        }
        space.even(&mut out.side);
        space.even(&mut out.deep);
        space.even(&mut out.free);
        space.even(&mut out.tag);
        space.even(&mut out.bed);
        out.rooms(space, set, &cells);
        out
    }

    /// Where homes have room, and how many go on each land.
    fn rooms(&mut self, space: &Space, set: &Values, cells: &[Paint]) {
        let grid = self.grid;
        let room = Room::new(space, set);
        self.edge = (0..cells.len()).map(|c| room.at(space, point_of(space, &grid, c)) <= if space.game.has_rings() { self.step * 3 / 2 } else { 0 }).collect();
        let good: Vec<i32> = (0..cells.len())
            .map(|c| if room.at(space, point_of(space, &grid, c)) > 0 { worth(space.game, cells[c]) } else { 0 })
            .collect();
        let r = ((set.n("start_area") + self.step / 2) / self.step).max(1);
        let whole = 1 + 3 * r * (r + 1);
        let shares: Vec<i32> = (0..cells.len()).map(|c| grid.around(c, r).iter().map(|j| good[*j]).sum::<i32>() / whole).collect();
        self.bad = (0..cells.len())
            .map(|c| {
                let share = shares[c];
                // on ground nobody can build on
                let here = if good[c] == 0 { NEVER } else { (50 - good[c]).max(0) * 24 * STEP };
                here + (78 - share).max(0) * 2 * STEP
            })
            .collect();
        let rules = crate::game::rules(space.game);
        let one = i64::from(self.step * self.step);
        let least = i64::from(rules.clear + 2) * i64::from(rules.clear + 2) * 3 * 70;
        let each = i64::from(rules.starts) * i64::from(rules.starts) * 45;
        let players = set.n("players").max(1) as usize;
        let room_of = |areas: &[i64]| areas.iter().map(|a| if a * one < least { 0 } else { (a * one / each).max(1) }).sum::<i64>();
        // everything that is not painted as water, high or low
        let dry = |c: usize| cells[c] != Paint::Water && room.at(space, point_of(space, &grid, c)) > 0;
        // around land alone on the sheet is sea: nobody begins there without need
        let painted = |c: usize| dry(c) && cells[c] != Paint::Chance;
        let mut lands = self.open_land.map(|_| self.lands(&good, painted)).filter(|a| room_of(a) >= players as i64);
        if lands.is_some() {
            (0..cells.len()).filter(|c| !painted(*c)).for_each(|c| self.bad[c] = NEVER);
        }
        let areas = lands.take().unwrap_or_else(|| self.lands(&good, dry));
        // on a strip there is less to build on than it seems from the number of its cells
        let mut broad = vec![0i64; areas.len()];
        for c in (0..cells.len()).filter(|c| self.part[*c] != 0) {
            broad[usize::from(self.part[c]) - 1] += i64::from(good[c]) * i64::from((shares[c] - 25).max(0)) / 75;
        }
        // the largest share for the next one, again and again, as long as there is room
        self.quota = vec![0; areas.len()];
        for _ in 0..players.div_ceil(space.parts()) * space.parts() {
            let best = (0..areas.len()).max_by_key(|&k| {
                let next = self.quota[k] as i64 + 1;
                (next == 1 && broad[k] > 0 || broad[k] * one >= next * each, broad[k] * 1000 / next, areas[k], std::cmp::Reverse(k))
            });
            if let Some(k) = best {
                self.quota[k] += 1;
            }
        }
        let fit = room_of(&areas);
        if fit == 0 {
            self.troubles.push(Trouble { what: Wrong::NoLand, cells: Vec::new() });
        } else if fit < players as i64 {
            let cells = (0..cells.len()).filter(|c| dry(*c) && cells[*c].is_land()).collect();
            self.troubles.push(Trouble { what: Wrong::TooFew { players, room: fit as usize }, cells });
        }
        // rock counts for nothing when homes are compared
        let is_open = |c: usize| match cells[c] {
            p if p.is_high() => false,
            Paint::Desert => !space.game.has_triangles(),
            _ => good[c] > 0,
        };
        self.open = (0..cells.len()).map(is_open).collect();
        self.pin(space, set);
    }

    /// Numbers the lands of cells that are `dry`, and says how much each is worth.
    fn lands(&mut self, good: &[i32], dry: impl Fn(usize) -> bool) -> Vec<i64> {
        let grid = self.grid;
        self.part = vec![0; good.len()];
        let mut areas: Vec<i64> = Vec::new();
        for from in 0..good.len() {
            if self.part[from] != 0 || !dry(from) {
                continue;
            }
            areas.push(0);
            let number = areas.len() as u16;
            self.part[from] = number;
            let mut list = vec![from];
            while let Some(c) = list.pop() {
                areas[number as usize - 1] += i64::from(good[c]);
                for j in grid.neighbours(c).filter(|j| dry(*j)) {
                    if self.part[j] == 0 {
                        self.part[j] = number;
                        list.push(j);
                    }
                }
            }
        }
        areas
    }

    /// The painted starts, moved a little to where they have more room.
    fn pin(&mut self, space: &Space, set: &Values) {
        let players = set.n("players").max(1) as usize;
        let reach = self.step * match self.close { Close::Loose => 3, Close::Roughly => 2, Close::Closely => 1 };
        let mut taken: Vec<(usize, usize)> = Vec::new();
        for (player, cell) in self.sheet.starts().filter(|s| s.0 < players).collect::<Vec<_>>() {
            let here = point_of(space, &self.grid, cell);
            let best = |reach: i32| {
                let near = space.around(here, reach).into_iter();
                near.min_by_key(|&i| (self.bad(i).saturating_add(space.distance(here, i) * 3), i)).unwrap_or(here)
            };
            let mut at = best(reach);
            if self.bad(at) >= NEVER {
                // just beside the land: nobody means the water
                at = best(self.step * 4);
            }
            if self.bad(at) >= NEVER {
                self.troubles.push(Trouble { what: Wrong::InWater(player), cells: vec![cell] });
            }
            let least = crate::game::rules(space.game).starts * STEP * 3 / 4;
            if let Some(&(other, _)) = taken.iter().find(|(_, o)| space.distance(*o, at) < least) {
                let cells = vec![cell, self.sheet.start(other).unwrap_or(cell)];
                self.troubles.push(Trouble { what: Wrong::TooClose(other, player), cells });
            }
            taken.push((player, at));
        }
        self.starts = taken;
    }

    /// On a mirrored sheet the flags of one group become exact images of each
    /// other: each has looked for better ground by itself, and with a step
    /// between them they would be two groups, with homes one in the other.
    pub fn join_images(&mut self, space: &Space) {
        let least = crate::game::rules(space.game).starts * STEP * 3 / 4;
        let mut done: Vec<usize> = Vec::new();
        for (_, at) in &mut self.starts {
            let images = done.iter().flat_map(|&o| space.orbit(o)).filter(|i| !done.contains(i));
            if let Some((_, image)) = images.map(|i| (space.distance(i, *at), i)).min().filter(|d| d.0 < least) {
                *at = image;
            }
            done.push(*at);
        }
    }

    pub fn has(&self, p: Paint) -> bool {
        self.has[p as usize]
    }

    pub fn has_high(&self) -> bool {
        self.has(Paint::Mountain) || self.has(Paint::Snow) || self.has(Paint::Ore)
    }

    /// What is wrong with beginning at a point, in sixteenths of a step.
    pub fn bad(&self, i: usize) -> i32 {
        self.bad[self.cell[i] as usize]
    }

    /// Where a place to begin can be looked for.
    pub fn is_possible(&self, i: usize) -> bool {
        self.bad(i) < NEVER
    }

    /// How much more land the largest home has than the smallest, in percent.
    /// `reach`: steps from a start that count.
    pub fn uneven(&self, starts: &[usize], reach: i32) -> i32 {
        let homes: Vec<usize> = starts.iter().map(|&i| self.cell[i].into()).collect();
        let reach = (reach / self.step).max(1);
        let mut have = vec![0i64; homes.len()];
        // on a large sheet a part of the cells tells enough
        let by = if self.open.len() > 3000 { 5 } else { 1 };
        for c in (0..self.open.len()).step_by(by).filter(|c| self.open[*c]) {
            let near = homes.iter().enumerate().map(|(n, &h)| (self.grid.distance(h, c), n)).min();
            if let Some((_, n)) = near.filter(|n| n.0 <= reach) {
                have[n] += 1;
            }
        }
        let (low, high) = (have.iter().min().copied().unwrap_or(0), have.iter().max().copied().unwrap_or(0));
        ((high - low) * 100 / high.max(1)) as i32
    }

    /// The land a point belongs to on the sheet, 0 = none.
    pub fn part(&self, i: usize) -> usize {
        self.part[self.cell[i] as usize].into()
    }

    /// Painted as water, not only near it.
    pub fn is_sea(&self, i: usize) -> bool {
        !self.free[i] && self.side[i] < -40
    }

    /// Something else than a mountain is wanted.
    pub fn is_low(&self, i: usize) -> bool {
        matches!(self.tag[i], Paint::Forest | Paint::Desert | Paint::Swamp | Paint::Stones) || self.bed[i] > 90
    }

    /// Only land and nothing more is wanted, or nothing at all.
    pub fn is_plain(&self, i: usize) -> bool {
        matches!(self.tag[i], Paint::Chance | Paint::Land) && self.bed[i] <= 90
    }

    /// Whether land may become water to make homes equal: not far behind the
    /// coast that was drawn. `eager`: nothing else has helped.
    pub fn may_sink(&self, i: usize, eager: bool) -> bool {
        self.free[i] || i32::from(self.deep[i]) < self.play(eager)
    }

    /// The same for water that may become land.
    pub fn may_rise(&self, i: usize, eager: bool) -> bool {
        let is_drawn = !self.only_land || self.close == Close::Closely;
        self.free[i] || i32::from(self.deep[i]) > -self.play(eager) || eager && !is_drawn
    }

    /// How far a coast may go from where it was drawn.
    fn play(&self, eager: bool) -> i32 {
        let near = match self.close { Close::Loose => 256, Close::Roughly => 150, Close::Closely => 70 };
        if eager { near * 5 / 4 } else { near }
    }

    /// Points in the middle of what is painted, at least `gap` cells apart,
    /// for things that lie at single places.
    pub fn places(&self, space: &Space, p: Paint, gap: i32) -> Vec<usize> {
        let mut out: Vec<usize> = Vec::new();
        let cells: Vec<usize> = (0..self.sheet.cells().len()).filter(|c| self.sheet.get(*c) == p).collect();
        let depth = |c: usize| self.grid.neighbours(c).filter(|j| self.sheet.get(*j) == p).count();
        for wanted in (0..=6).rev() {
            for &c in cells.iter().filter(|c| depth(**c) == wanted) {
                if out.iter().all(|&o| self.grid.distance(o, c) >= gap) {
                    out.push(c);
                }
            }
        }
        out.into_iter().map(|c| point_of(space, &self.grid, c)).filter(|&i| space.is_first(i)).collect()
    }
}

/// After the starts are known: how much open land every home can have. Small
/// islands get small homes. And what will not work.
pub fn fit_homes(plan: &mut Plan, set: &mut Values) {
    let Some(g) = &plan.guide else { return };
    let least = plan.rules.clear + 2;
    let mut area = set.n("start_area");
    let mut narrow = Vec::new();
    for &s in &plan.sites {
        let mut rings = vec![(0, 0); area.max(least) as usize + 1];
        for j in plan.space.around(s, area.max(least)) {
            let ring = &mut rings[plan.space.grid.distance(s, j) as usize];
            ring.0 += i32::from(g.side[j] > 0 || g.free[j]);
            ring.1 += 1;
        }
        let (mut dry, mut all, mut fit) = (0, 0, 0);
        for (r, ring) in rings.iter().enumerate() {
            (dry, all) = (dry + ring.0, all + ring.1);
            if dry * 100 >= all * 88 {
                fit = r as i32;
            }
        }
        if fit < least {
            if let Some(p) = plan.starts.iter().position(|&i| i == s) {
                narrow.push((p, g.cell[s] as usize));
            }
        }
        area = area.min(fit.max(least));
    }
    set.put("start_area", area);
    let Some(g) = &mut plan.guide else { return };
    if g.troubles.iter().any(|t| t.what.is_fatal()) {
        return;
    }
    let least = plan.rules.starts * STEP * 3 / 4;
    for (a, &i) in plan.starts.iter().enumerate() {
        for (b, &j) in plan.starts.iter().enumerate().skip(a + 1) {
            let is_said = |t: &Trouble| t.what == Wrong::TooClose(a, b) || t.what == Wrong::TooClose(b, a);
            if plan.space.distance(i, j) < least && !g.troubles.iter().any(is_said) {
                g.troubles.push(Trouble { what: Wrong::TooClose(a, b), cells: vec![g.cell[i].into(), g.cell[j].into()] });
            }
        }
    }
    for (p, cell) in narrow {
        if !g.troubles.iter().any(|t| t.what == Wrong::InWater(p)) {
            g.troubles.push(Trouble { what: Wrong::Narrow(p), cells: vec![cell] });
        }
    }
}

/// How many cells were painted with something, and how many of them became
/// it, by [`Paint`]. Not counted is what lies in the sea at the edge of the map.
pub fn kept(plan: &Plan) -> Option<Vec<(Paint, u32, u32)>> {
    let g = plan.guide.as_ref()?;
    let cells = g.sheet.cells();
    #[derive(Clone, Default)]
    struct Found {
        all: u32,
        water: u32,
        high: u32,
        desert: u32,
        swamp: u32,
        trees: u32,
        river: bool,
        stones: bool,
        ore: bool,
    }
    let mut found = vec![Found::default(); cells.len()];
    for i in 0..plan.len() {
        let f = &mut found[g.cell[i] as usize];
        let c = plan.class[i];
        f.all += 1;
        f.water += u32::from(c == Class::Sea);
        f.high += u32::from(c.is_high());
        f.desert += u32::from(c == Class::Desert);
        f.swamp += u32::from(c == Class::Swamp);
        f.trees += u32::from(plan.kind(i) == Some(ObjectKind::Tree));
        f.river |= c == Class::River;
        f.stones |= plan.kind(i) == Some(ObjectKind::Stone);
        f.ore |= plan.ore(i).is_some_and(|(r, _)| r.is_ore());
    }
    // about a third of what stands in a dense wood
    let wood = if plan.has_triangles() { 9 } else { 60 };
    let near = |c: usize, is: &dyn Fn(&Found) -> bool| is(&found[c]) || g.grid.neighbours(c).any(|j| is(&found[j]));
    let mut out = Vec::new();
    for p in Paint::ALL.into_iter().filter(|p| *p != Paint::Chance && g.has(*p)) {
        let list: Vec<usize> = (0..cells.len()).filter(|c| cells[*c] == p && found[*c].all > 0 && (p == Paint::Water || !g.edge[*c])).collect();
        let good = |c: &&usize| {
            let f = &found[**c];
            let most = |n: u32| n * 2 >= f.all;
            match p {
                Paint::Water => most(f.water),
                Paint::Mountain | Paint::Snow => most(f.high),
                Paint::Desert => most(f.desert),
                Paint::Swamp => most(f.swamp),
                Paint::Forest => f.trees * wood >= f.all,
                Paint::River => near(**c, &|f| f.river),
                Paint::Stones => near(**c, &|f| f.stones),
                Paint::Ore => near(**c, &|f| f.ore),
                _ => !most(f.water),
            }
        };
        out.push((p, list.len() as u32, list.iter().filter(good).count() as u32));
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coasts_are_where_land_meets_water() {
        for bent in [-215, -90, 90, 215] {
            // half land, half chance: still land; half water, half chance: still water
            assert!(128 + bend_coast(128, 0, bent) > 0);
            assert!(-128 + bend_coast(-128, 128, bent) < 0);
            // half land, half water: whatever chance says
            assert_eq!(bend_coast(0, 128, bent), bent);
            assert_eq!(bend_coast(40, 108, bent), bent);
            assert_eq!(bend_coast(-40, 148, bent), bent);
        }
    }

    #[test]
    fn cells_and_points_fit_together() {
        for (game, size) in [(Game::S2, 128), (Game::S4, 256), (Game::S4, 208)] {
            let grid = Grid::new(game, size, size);
            let space = Space::new(game, grid, wusel_map::grid::Images::none());
            let coarse = Grid::new(game, 32, 32);
            for c in 0..coarse.len() {
                let near = corners(&space, &coarse, point_of(&space, &coarse, c));
                assert_eq!(near.iter().max_by_key(|n| n.1).map(|n| n.0), Some(c), "{game:?} {size}");
                assert!((250..=256).contains(&near.iter().map(|n| n.1).sum::<i32>()));
            }
        }
    }
}
