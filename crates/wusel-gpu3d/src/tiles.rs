// SPDX-License-Identifier: GPL-3.0-or-later

//! Which parts of the land a view shows, and how fine: squares of fields that are cut into four
//! again and again, until a dot of their page is as small as a pixel.

use wusel_land::{Area, DEEP, Net, Shape};

use crate::math::{Matrix, Vec3, dot, sub};
use crate::{View, land::Round};

/// Cells of the net of a tile, each way (their number is 2 to the power of this).
pub const CELLS: i8 = 5;
/// Water is nowhere so clear that one sees a bed so far below.
const HIDDEN: f32 = 3.6;
/// As many times longer than wide a pixel on the ground may be and is still seen sharp.
const FLAT: f32 = 4.0;
/// So many pixels the ground may be higher or lower in the picture than it is, with a net that is coarser.
const ROUGH: f32 = 4.0;
/// So many pixels the shore may be elsewhere than it is, for the same reason.
const SHORE: f32 = 2.5;
/// Water is even if it is nowhere higher than elsewhere by more than this.
const EVEN: f32 = 0.02;
/// A net has at least 2 to the power of this cells each way, if there are so many: some of the light
/// is told only for its corners.
const FEW: i8 = 2;
/// Nets for which one knows that: with cells up to 2 to the power of one less wide.
const COARSE: usize = 6;
/// So little may ground and water miss each other's surface and still nobody sees it.
const LITTLE: f32 = 0.05;

/// A square of fields, on the map or on one of its repetitions.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Tile {
    /// It is 2 to the power of this wide, in fields: also less than one
    pub size: i8,
    /// How many of its size are left of it and above
    pub at: [i32; 2],
    /// Which repetition, to the right and down
    pub copy: [i32; 2],
}

impl Tile {
    pub fn wide(&self) -> f32 {
        f32::from(self.size).exp2()
    }

    /// Column and row where it begins.
    pub fn from(&self) -> [f32; 2] {
        self.at.map(|n| n as f32 * self.wide())
    }

    /// The one so many sizes larger that it is part of.
    pub fn above(&self, sizes: i8) -> Tile {
        Tile { size: self.size + sizes, at: self.at.map(|n| n >> sizes), copy: self.copy }
    }

    fn parts(&self) -> [Tile; 4] {
        let [x, y] = self.at.map(|n| n * 2);
        [[x, y], [x + 1, y], [x, y + 1], [x + 1, y + 1]].map(|at| Tile { size: self.size - 1, at, copy: self.copy })
    }
}

/// What one has to know about a tile to leave it out.
#[derive(Clone, Copy, Debug)]
struct Bounds {
    /// Of ground and water
    low: f32,
    high: f32,
    /// The middle of all directions the ground looks to: shorter the more they differ
    normal: Vec3,
    wet: bool,
    /// Is the ground anywhere to be seen through the water?
    dry: bool,
    /// How high the water is, at least and at most
    level: [f32; 2],
    /// How far off ground and water are with a net whose cells are 2 to the power of 0, 1, 2 … cells wide
    off: [[f32; COARSE]; 2],
    /// For the same nets: ground hides water with it, or water ground, that is to be seen, so many corners of
    /// the net away from the shore
    hides: [[u8; COARSE]; 2],
}

impl Bounds {
    const NONE: Bounds = Bounds {
        low: f32::MAX,
        high: f32::MIN,
        normal: [0.0, 1.0, 0.0],
        wet: false,
        dry: false,
        level: [f32::MAX, f32::MIN],
        off: [[0.0; COARSE]; 2],
        hides: [[0; COARSE]; 2],
    };

    fn both(self, other: Bounds) -> Bounds {
        let ([low, high], [other_low, other_high]) = (self.level, other.level);
        Bounds {
            low: self.low.min(other.low),
            high: self.high.max(other.high),
            normal: std::array::from_fn(|i| (self.normal[i] + other.normal[i]) / 2.0),
            wet: self.wet || other.wet,
            dry: self.dry || other.dry,
            level: [low.min(other_low), high.max(other_high)],
            off: std::array::from_fn(|of| std::array::from_fn(|i| self.off[of][i].max(other.off[of][i]))),
            hides: std::array::from_fn(|of| std::array::from_fn(|i| self.hides[of][i].max(other.hides[of][i]))),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Seen {
    pub tile: Tile,
    /// How far from the eye, or 0
    pub away: f32,
    pub wet: bool,
    pub dry: bool,
    /// The net of its ground needs 2 to the power of this cells each way
    pub cells: i8,
    /// So much higher or lower than the ground that net may be
    pub off: f32,
    /// How high its water is, if it is even
    pub level: Option<f32>,
    /// The same as `cells` for the net of its water
    pub waves: i8,
}

/// The corners next to one: to the left, to the right, above and below.
fn around(i: usize, columns: usize, rows: usize) -> impl Iterator<Item = usize> {
    let (c, r) = (i % columns, i / columns);
    let all = [(c > 0).then(|| i - 1), (c + 1 < columns).then(|| i + 1), (r > 0).then(|| i - columns), (r + 1 < rows).then(|| i + columns)];
    all.into_iter().flatten()
}

/// So far a corner is at most said to be away from the shore: what is further is far enough.
const FAR: u8 = 31;

/// How many corners each one is away from the shore: 1 is next to it.
fn shores(wet: &[bool], columns: usize) -> Vec<u8> {
    let rows = wet.len() / columns;
    let mut away = vec![u8::MAX; wet.len()];
    let mut edge: Vec<usize> = (0..away.len()).filter(|i| around(*i, columns, rows).any(|n| wet[n] != wet[*i])).collect();
    edge.iter().for_each(|i| away[*i] = 1);
    for steps in 2..=FAR {
        let mut next = Vec::new();
        for n in edge.iter().flat_map(|i| around(*i, columns, rows)) {
            if away[n] == u8::MAX {
                away[n] = steps;
                next.push(n);
            }
        }
        edge = next;
    }
    away
}

/// How high the water of a net is at each corner, and around it how high it is where it ends: far from
/// any it is [`DRY`].
fn spread(net: &Net) -> Vec<f32> {
    let mut levels: Vec<f32> = net.heights.iter().map(|h| level(*h).unwrap_or(DRY)).collect();
    let [columns, rows] = [net.columns, net.rows].map(|n| n as usize);
    let around = |i: usize| around(i, columns, rows);
    let mut edge: Vec<usize> = (0..levels.len()).filter(|i| levels[*i] != DRY && around(*i).any(|n| levels[n] == DRY)).collect();
    // (no cell of a net is wider)
    for _ in 0..1 << COARSE {
        let mut next = Vec::new();
        for i in edge {
            for n in around(i) {
                if levels[n] == DRY {
                    levels[n] = levels[i];
                    next.push(n);
                }
            }
        }
        edge = next;
    }
    levels
}

const DRY: f32 = f32::MIN;

/// How high the water is at a corner of a net, if any is near: otherwise it says so.
fn level([ground, water]: [f32; 2]) -> Option<f32> {
    (water != ground - 1.0).then_some(water)
}

/// The water goes on below the ground around it as high as it is there: so also a coarse net has it at
/// the right height at the shore.
fn hidden([ground, water]: [f32; 2], known: f32) -> [f32; 2] {
    let water = level([ground, water]).unwrap_or(if known == DRY { water } else { known.min(ground - LITTLE) });
    [ground, water]
}

pub struct Tiles {
    shape: Shape,
    fields: [i32; 2],
    /// 2 to the power of this are the net's cells for a field
    fine: i8,
    net: [i32; 2],
    heights: Vec<[f32; 2]>,
    /// How high the water is or would be ([`spread`]), and how far away the shore is
    waters: Vec<f32>,
    shores: Vec<u8>,
    /// Bounds of all tiles of a size, and how many of them are in a row: first those of four cells,
    /// last the one of the whole map
    levels: Vec<(i32, Vec<Bounds>)>,
    /// No tile is smaller
    least: i8,
    /// How much further than usual the ground may be off, for a card that is slow with corners
    pub rough: f32,
}

impl Tiles {
    /// `fields` of the map as [`wusel_land::Land::fields`] tells them. No tile is to be less than `least`
    /// units wide.
    pub fn new(shape: Shape, fields: (i32, i32), net: &Net, least: f32) -> Tiles {
        Tiles::with(shape, fields, net, spread(net), least)
    }

    fn with(shape: Shape, fields: (i32, i32), net: &Net, waters: Vec<f32>, least: f32) -> Tiles {
        let fields = [fields.0, fields.1];
        let four = |n: i32| (n * net.parts + 3) / 4;
        let mut sizes = vec![[four(fields[0]), four(fields[1])]];
        while let Some([columns, rows]) = sizes.last().filter(|s| **s != [1, 1]) {
            sizes.push([(columns + 1) / 2, (rows + 1) / 2]);
        }
        let heights: Vec<_> = net.heights.iter().zip(&waters).map(|(h, known)| hidden(*h, *known)).collect();
        let wet: Vec<bool> = heights.iter().map(|[ground, water]| water > ground).collect();
        let mut new = Tiles {
            shape,
            fields,
            fine: net.parts.ilog2() as i8,
            net: [net.columns, net.rows],
            shores: shores(&wet, net.columns as usize),
            heights,
            waters,
            levels: sizes.iter().map(|[columns, rows]| (*columns, vec![Bounds::NONE; (columns * rows) as usize])).collect(),
            least: (least / shape.field).log2().ceil() as i8,
            rough: 1.0,
        };
        let all = Area { from: [0; 2], to: new.net.map(|n| n - 1) };
        new.bound(all, net, all);
        new
    }

    /// Corners of the net that have to be told together with these when the land there changes.
    pub fn whole_tiles(&self, area: Area) -> Area {
        Area { from: area.from.map(|n| n / 4 * 4), to: std::array::from_fn(|i| (area.to[i] / 4 * 4 + 3).min(self.net[i] - 1)) }
    }

    /// The land is another one at these corners, as [`Tiles::whole_tiles`] tells them.
    pub fn renew(&mut self, area: Area, net: &Net) {
        let mut shore = false;
        for (at, new) in area.all().zip(&net.heights) {
            let i = self.corner(at.0, at.1);
            if let Some(level) = level(*new) {
                self.waters[i] = level;
            }
            let new = hidden(*new, self.waters[i]);
            let old = std::mem::replace(&mut self.heights[i], new);
            shore |= (old[1] > old[0]) != (new[1] > new[0]);
        }
        let mut others = area;
        if shore {
            // The shore is elsewhere, and everything up to there is as far away as it may be
            let on = |area: Area| Area { from: area.from.map(|n| n.max(0)), to: [0, 1].map(|i| area.to[i].min(self.net[i] - 1)) };
            let (seen, known) = (on(area.further(2 * i32::from(FAR))), on(area.further(i32::from(FAR))));
            let wet: Vec<bool> = seen.all().map(|(c, r)| self.heights[self.corner(c, r)]).map(|[ground, water]| water > ground).collect();
            let columns = seen.size()[0];
            let away = shores(&wet, columns as usize);
            for (c, r) in known.all() {
                let i = self.corner(c, r);
                self.shores[i] = away[((r - seen.from[1]) * columns + c - seen.from[0]) as usize];
            }
            others = known;
        }
        self.bound(area, net, others);
    }

    /// Works out the bounds again after the land has changed at these corners, which `net` tells, and how
    /// far away the shore is at those `others`.
    fn bound(&mut self, area: Area, net: &Net, others: Area) {
        let columns = area.size()[0];
        for at in self.tiles(area, 0).all() {
            // (each corner counts for one tile, not for all it is part of)
            let own = Area { from: [at.0 * 4, at.1 * 4], to: [at.0 * 4 + 3, at.1 * 4 + 3] };
            let own = own.all().filter(|(c, r)| *c <= area.to[0] && *r <= area.to[1]);
            let (mut sum, mut count) = ([0.0; 3], 0.0);
            for (c, r) in own {
                let [x, z, ..] = net.faces[((r - area.from[1]) * columns + c - area.from[0]) as usize];
                sum = [sum[0] + x, sum[1] + (1.0 - x * x - z * z).max(0.0).sqrt(), sum[2] + z];
                count += 1.0;
            }
            self.first_of(at).normal = sum.map(|n| n / f32::max(count, 1.0));
        }
        let last = self.fields.map(|n| n << self.fine);
        // What goes round has its first corners also behind its last ones
        let round = (self.shape.round.is_some() && area.from[0] == 0).then(|| {
            let behind = |area: Area| Area { from: [last[0], area.from[1]], to: [last[0], area.to[1]] };
            (behind(area), behind(others))
        });
        for (area, others) in std::iter::once((area, others)).chain(round) {
            for (c, r) in self.tiles(area, 1).all() {
                let old = *self.first_of((c, r));
                *self.first_of((c, r)) = Bounds { normal: old.normal, off: old.off, hides: old.hides, ..self.bounds_of([c * 4, r * 4], 4) };
            }
            let mut stirred = self.tiles(area, 1);
            for k in 1..COARSE {
                // A cell is another one if one of its corners is; for many cells those are not among these
                let wide = 1 << k;
                // (the last cells end with the map, wherever that is)
                let from = std::array::from_fn(|i| {
                    let next = (area.from[i] + wide - 1) / wide * wide;
                    if area.to[i] >= last[i] { next.min(last[i]) } else { next }
                });
                let to: [i32; 2] = std::array::from_fn(|i| if area.to[i] >= last[i] { last[i] } else { area.to[i] / wide * wide });
                let cells = Area { from, to };
                let near = if cells.size().contains(&0) { area } else { area.with(cells.further(wide)) };
                let near = self.tiles(near, 1);
                let all = near.with(self.tiles(others, 1));
                stirred = stirred.with(all);
                for (c, r) in all.all() {
                    // (elsewhere only the shore may be nearer or further than before)
                    let near = near.has((c, r));
                    if near || self.first_of((c, r)).hides.iter().any(|h| h[k] > 0) {
                        let found = self.off((c, r), wide);
                        let bounds = self.first_of((c, r));
                        for (of, (off, hides)) in found.into_iter().enumerate() {
                            bounds.off[of][k] = off;
                            bounds.hides[of][k] = if bounds.wet { hides } else { 0 };
                        }
                    }
                }
            }
            for size in 1..self.levels.len() {
                stirred = Area { from: stirred.from.map(|n| n / 2), to: stirred.to.map(|n| n / 2) };
                let (smaller, this) = self.levels.split_at_mut(size);
                let ((columns, parts), (wide, this)) = (&smaller[size - 1], &mut this[0]);
                let part = |c: i32, r: i32| if c < *columns { parts.get((r * columns + c) as usize).copied() } else { None };
                for (c, r) in stirred.all() {
                    let row = |r| [part(c * 2, r), part(c * 2 + 1, r)].into_iter().flatten().reduce(Bounds::both);
                    let all = [row(r * 2), row(r * 2 + 1)].into_iter().flatten().reduce(Bounds::both);
                    this[(r * *wide + c) as usize] = all.expect("a tile without parts");
                }
            }
        }
    }

    /// The smallest tiles these corners are on; `edge`: 1 also for those that end with them, 0 only for those
    /// that begin there.
    fn tiles(&self, area: Area, edge: i32) -> Area {
        let (columns, all) = &self.levels[0];
        let most = [columns - 1, all.len() as i32 / columns - 1];
        Area { from: area.from.map(|n| (n - edge).max(0) / 4), to: std::array::from_fn(|i| (area.to[i] / 4).min(most[i])) }
    }

    fn first_of(&mut self, (column, row): (i32, i32)) -> &mut Bounds {
        let (columns, all) = &mut self.levels[0];
        &mut all[(row * *columns + column) as usize]
    }

    /// Heights of ground and water at these corners, as a card has to know them.
    pub fn heights(&self, area: Area) -> Vec<[f32; 2]> {
        area.all().map(|(c, r)| self.heights[self.corner(c, r)]).collect()
    }

    /// Size of the smallest tiles whose bounds are known.
    fn first(&self) -> i8 {
        2 - self.fine
    }

    /// Size of one with the whole map on it.
    pub fn whole(&self) -> i8 {
        self.first() + self.levels.len() as i8 - 1
    }

    /// Where a corner of the net is in its lists.
    fn corner(&self, column: i32, row: i32) -> usize {
        let [columns, rows] = self.net;
        let column = if self.shape.round.is_some() { if column < columns { column } else { column - columns } } else { column.min(columns - 1) };
        (row.min(rows - 1) * columns + column) as usize
    }

    /// How high the ground is about there, for somebody who asks often.
    pub fn height(&self, [x, z]: [f32; 2]) -> f32 {
        let (columns, rows) = (self.fields[0] as f32, self.fields[1] as f32);
        let [mut column, mut row] = self.shape.grid(x, z);
        if let Some(further) = self.shape.round {
            let rounds = (row / rows).floor();
            (column, row) = ((column - rounds * further as f32).rem_euclid(columns), row - rounds * rows);
        }
        let on = |at: f32, most: f32| (at.clamp(0.0, most) * f32::from(self.fine).exp2()) as i32;
        self.heights[self.corner(on(column, columns), on(row, rows))][0]
    }

    /// How far off the net is on one of the smallest tiles where cells are so many times as wide: for the ground
    /// and for the water. And where one of them hides the other there though it should not, how many
    /// corners the shore is away at most.
    fn off(&self, (column, row): (i32, i32), wide: i32) -> [(f32, u8); 2] {
        let last = self.fields.map(|n| n << self.fine);
        let height = |c: i32, r: i32| self.heights[self.corner(c, r)];
        let mut found = [(0.0f32, 0u8); 2];
        // Cell by cell, or what of one is on the tile
        let step = wide.min(4);
        let cells = (0..4).step_by(step as usize).flat_map(|r| (0..4).step_by(step as usize).map(move |c| [column * 4 + c, row * 4 + r]));
        for at in cells.filter(|at| at[0] < last[0] && at[1] < last[1]) {
            let from = at.map(|n| n / wide * wide);
            // (the last ones end with the map)
            let to: [i32; 2] = std::array::from_fn(|i| (from[i] + wide).min(last[i]));
            let part = [0, 1].map(|i| 1.0 / (to[i] - from[i]) as f32);
            let (first, right) = (height(from[0], from[1]), height(to[0], from[1]));
            let (below, across) = (height(from[0], to[1]), height(to[0], to[1]));
            for r in at[1]..=(at[1] + step).min(last[1]) {
                let v = (r - from[1]) as f32 * part[1];
                for c in at[0]..=(at[0] + step).min(last[0]) {
                    let u = (c - from[0]) as f32 * part[0];
                    let third = if v > u { below } else { right };
                    let (most, least) = (u.max(v), u.min(v));
                    let i = self.corner(c, r);
                    let own = self.heights[i];
                    let wet = own[1] > own[0];
                    // (both may come half the way, so that they never meet)
                    let room = (own[1] - own[0]).abs() / 2.0 + LITTLE;
                    for (of, (off, hides)) in found.iter_mut().enumerate() {
                        let flat = first[of] * (1.0 - most) + third[of] * (most - least) + across[of] * least;
                        let higher = flat - own[of];
                        // (nobody sees how high water is below the ground)
                        if of == 0 || wet {
                            *off = off.max(higher.abs());
                        }
                        if (if wet == (of == 0) { higher } else { -higher }) > room {
                            *hides = (*hides).max(self.shores[i]);
                        }
                    }
                }
            }
        }
        found
    }

    /// Of so many cells of the net from there on, without their normal and how far off they are.
    fn bounds_of(&self, [column, row]: [i32; 2], cells: i32) -> Bounds {
        let mut bounds = Bounds::NONE;
        for r in row..=row + cells {
            for c in column..=column + cells {
                let [ground, water] = self.heights[self.corner(c, r)];
                let wet = water > ground;
                bounds.low = bounds.low.min(ground);
                bounds.high = bounds.high.max(ground.max(water));
                bounds.wet |= wet;
                if wet {
                    bounds.level = [bounds.level[0].min(water), bounds.level[1].max(water)];
                }
                bounds.dry |= water - ground < HIDDEN;
            }
        }
        bounds
    }

    fn bounds(&self, tile: &Tile) -> Bounds {
        let up = (self.first() - tile.size).max(0);
        let known = tile.above(up);
        let (columns, level) = &self.levels[(known.size - self.first()) as usize];
        let known = level[(known.at[1] * columns + known.at[0]) as usize];
        if up == 0 {
            return known;
        }
        // Which cells of the net it is on
        let cells = tile.size + self.fine;
        let from = tile.at.map(|n| if cells < 0 { n >> -cells } else { n << cells });
        Bounds { normal: known.normal, off: known.off, hides: known.hides, ..self.bounds_of(from, 1 << cells.max(0)) }
    }

    /// Its parts that are on the map.
    fn cut(&self, tile: &Tile) -> impl Iterator<Item = Tile> {
        let fields = self.fields.map(|n| n as f32);
        tile.parts().into_iter().filter(move |t| (0..2).all(|i| t.from()[i] < fields[i]))
    }

    /// The tile, or if it is larger than `size` all its parts of that size that are on the map.
    pub fn divided(&self, tile: &Tile, size: i8) -> Vec<Tile> {
        let mut parts = vec![*tile];
        for _ in size..tile.size {
            parts = parts.iter().flat_map(|t| self.cut(t)).collect();
        }
        parts
    }

    /// Its four corners on the map: the last tiles in a row end with it.
    fn corners(&self, tile: &Tile, [x, z]: [f32; 2]) -> [[f32; 2]; 4] {
        let (from, wide) = (tile.from(), tile.wide());
        let to: [f32; 2] = std::array::from_fn(|i| (from[i] + wide).min(self.fields[i] as f32));
        [from, [to[0], from[1]], to, [from[0], to[1]]].map(|[u, v]| {
            let at = self.shape.at(u, v);
            [at[0] + x, at[1] + z]
        })
    }

    /// Everything a view shows of these repetitions within `far`; the pages for them have `dots`
    /// for a tile each way, none more than `sharp` times as large as a pixel, which depends on how far away
    /// it is. `pixel`: see [`View::pixel`].
    pub fn seen(&self, view: &View, rounds: &[Round], pixel: f32, far: f32, dots: f32, sharp: impl Fn(f32) -> f32) -> Vec<Seen> {
        let [x, y, z, near] = view.eye;
        let mut seen = Vec::new();
        for round in rounds {
            let [right, down] = round.moved;
            let eye = self.shape.grid(x - right, z - down);
            let mut open = vec![Tile { size: self.whole(), at: [0; 2], copy: round.copy }];
            while let Some(tile) = open.pop() {
                let bounds = self.bounds(&tile);
                if !bounds.wet && !bounds.dry || outside(&view.matrix, &self.corners(&tile, round.moved), &bounds, true) {
                    continue;
                }
                let (from, wide) = (tile.from(), tile.wide());
                let (mut away, mut size) = (0.0, pixel);
                let mut to_eye = [x, y, z];
                // Seen from the side ground is pressed together: less is seen of it
                let mut unsure = 0.0;
                if near > 0.0 {
                    let place = |[u, v]: [f32; 2], y: f32| {
                        let [x, z] = self.shape.at(u, v);
                        [x + right, y, z + down]
                    };
                    let next = std::array::from_fn(|i| eye[i].clamp(from[i], from[i] + wide));
                    let apart = sub([x, y, z], place(next, y.clamp(bounds.low, bounds.high)));
                    away = dot(apart, apart).sqrt();
                    if away > far {
                        continue;
                    }
                    size = pixel * away;
                    to_eye = sub([x, y, z], place(from.map(|n| n + wide / 2.0), (bounds.low + bounds.high) / 2.0));
                    let long = dot(to_eye, to_eye).sqrt().max(1e-3);
                    to_eye = to_eye.map(|n| n / long);
                    unsure = (wide * self.shape.field / long).min(1.0);
                }
                let n = bounds.normal;
                let facing = dot(to_eye, n).abs() + (1.0 - dot(n, n)).max(0.0).sqrt() * 0.7 + unsure;
                let wanted = sharp(away) * size * (1.0 / (facing * FLAT)).max(1.0);
                if wide * self.shape.field / dots > wanted && tile.size > self.least {
                    open.extend(self.cut(&tile));
                } else {
                    let [low, high] = bounds.level;
                    let level = (bounds.wet && high - low < EVEN).then_some(high);
                    // (seen from above it is no use to know how high it is)
                    let aside = (1.0 - to_eye[1] * to_eye[1]).max(0.0).sqrt() + unsure;
                    let size = size * self.rough;
                    let most = ROUGH * size / aside.clamp(0.4, 1.0);
                    let (cells, off) = self.needed(&tile, &bounds, 0, most, SHORE * size);
                    let [most, size] = if level.is_some() { [f32::MAX; 2] } else { [most, SHORE * size] };
                    let waves = self.needed(&tile, &bounds, 1, most, size).0;
                    seen.push(Seen { tile, away, wet: bounds.wet, dry: bounds.dry, cells, off, level, waves });
                }
            }
        }
        seen.sort_by(|a, b| a.away.total_cmp(&b.away));
        seen
    }

    /// The ground that throws shadows into a picture of the sun, with nets as fine as they get, or
    /// cells `least` units wide. With each tile: its cells and how far they are off, as in [`Seen`].
    pub fn shading(&self, matrix: &Matrix, rounds: &[Round], least: f32) -> Vec<(Tile, i8, f32)> {
        let coarser = (least / self.shape.field).log2().ceil() as i8;
        let size = (CELLS + coarser.max(-self.fine)).min(self.whole());
        let mut all = Vec::new();
        for round in rounds {
            let mut open = vec![Tile { size: self.whole(), at: [0; 2], copy: round.copy }];
            while let Some(tile) = open.pop() {
                let bounds = self.bounds(&tile);
                if !bounds.dry || outside(matrix, &self.corners(&tile, round.moved), &bounds, false) {
                    continue;
                }
                if tile.size > size {
                    open.extend(self.cut(&tile));
                } else {
                    let (cells, off) = self.needed(&tile, &bounds, 0, ROUGH * least, f32::MAX);
                    all.push((tile, cells, off));
                }
            }
        }
        all
    }

    /// The same as [`Tiles::cells`], but no more than it takes for its ground (0) or water (1) to be nowhere
    /// further off than `most`, and to hide nothing further than `dot` from the shore; and how far off it is then.
    fn needed(&self, tile: &Tile, known: &Bounds, of: usize, most: f32, dot: f32) -> (i8, f32) {
        let finest = tile.size + self.fine;
        let corner = f32::from(-self.fine).exp2() * self.shape.field;
        let off = |cells: i8| {
            let k = (finest - cells) as usize;
            (f32::from(*known.hides[of].get(k)?) * corner <= dot).then(|| known.off[of][k])
        };
        let cells = self.cells(tile);
        let good = (FEW..cells).find_map(|cells| off(cells).filter(|off| *off <= most).map(|off| (cells, off)));
        good.unwrap_or((cells, if finest < 0 { 0.0 } else { known.off[of].get((finest - cells) as usize).copied().unwrap_or(0.0) }))
    }

    /// Its net has at most 2 to the power of this cells each way.
    pub fn cells(&self, tile: &Tile) -> i8 {
        (tile.size + self.fine).clamp(0, CELLS)
    }

    /// Size of a tile's dot in the world.
    pub fn dot(&self, tile: &Tile, dots: f32) -> f32 {
        tile.wide() * self.shape.field * DEEP.sqrt() / dots
    }
}

/// Is all of it on the wrong side of an edge of the picture? `behind`: or behind the eye.
fn outside(matrix: &Matrix, corners: &[[f32; 2]; 4], bounds: &Bounds, behind: bool) -> bool {
    // (what does not lie on the ground, but hangs down from its edge, is not missed)
    let points: [[f32; 4]; 8] = std::array::from_fn(|i| {
        let [x, z] = corners[i % 4];
        matrix.point([x, if i < 4 { bounds.low } else { bounds.high }, z])
    });
    let all = |beyond: &dyn Fn(&[f32; 4]) -> bool| points.iter().all(beyond);
    (0..2).any(|i| all(&|p| p[i] > p[3]) || all(&|p| p[i] < -p[3])) || behind && all(&|p| p[3] <= 0.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::land::rounds;
    use crate::{Eye, Slant};
    use wusel_land::{Cover, Ground, Land};

    fn land(round: Option<i32>) -> Land {
        let shape = Shape { columns: 44, rows: 36, field: 2.0, round };
        let nodes = || (0..44 * 36).map(|i| (i % 44, i / 44));
        let heights = nodes().map(|(c, r)| ((c * 7 + r * 5) % 11) as f32 * 0.4).collect();
        let ground = nodes().map(|(c, _)| if c < 30 { Ground::Meadow } else { Ground::Water }).collect();
        Land::new(shape, heights, Cover::Nodes(ground), &[])
    }

    #[test]
    fn everything_seen_is_on_one_tile() {
        for (round, slant) in [(None, false), (Some(6), false), (None, true), (Some(6), true)] {
            let land = land(round);
            let tiles = Tiles::new(land.shape, land.fields(), &land.net(2), 0.9);
            let view = if slant {
                Slant { middle: [30.0, 0.0, 30.0], turn: 0.4, tilt: -0.7, zoom: 20.0 }.view([800.0, 500.0])
            } else {
                Eye { place: [31.0, 9.0, 40.0], turn: 0.7, tilt: -0.3, angle: 1.0 }.view(1.6)
            };
            let (at, far) = view.reach(200.0);
            let rounds = rounds(&land.shape, [at[0], at[2]], far);
            let seen = tiles.seen(&view, &rounds, view.pixel(500.0), far, 240.0, |_| 1.25);
            assert!(seen.len() > 10, "{}", seen.len());
            let mut inside = 0;
            for i in 0..4000 {
                let [u, v] = [(i * 37 % 1000) as f32 * 0.044, (i * 91 % 997) as f32 * 0.0361];
                let round = &rounds[i % rounds.len()];
                let [u, v] = if land.shape.round.is_some() { [u, v] } else { [u.min(42.9), v.min(34.9)] };
                let on = seen.iter().filter(|s| {
                    let (from, wide) = (s.tile.from(), s.tile.wide());
                    s.tile.copy == round.copy && u >= from[0] && u < from[0] + wide && v >= from[1] && v < from[1] + wide
                });
                let count = on.count();
                assert!(count < 2);
                let [x, z] = land.shape.at(u, v);
                let height = land.height(x, z);
                let [px, py, _, w] = view.matrix.point([x + round.moved[0], height, z + round.moved[1]]);
                let near = view.eye[3] == 0.0 || w > 0.0 && w < 150.0;
                let deep = land.water(x, z).is_some_and(|l| l - height > 3.0);
                if near && !deep && px.abs() < w && py.abs() < w {
                    assert_eq!(count, 1, "{u} {v} {round:?}, slant: {slant}");
                    inside += 1;
                }
            }
            assert!(inside > 50, "{inside}");
        }
    }

    /// Bounds after a change are those of a land that was so from the beginning. (Only below the ground
    /// water stays as high as it was before: nobody sees that.)
    #[test]
    fn changed_tiles_are_as_new_ones() {
        for round in [None, Some(6)] {
            let mut land = land(round);
            let mut tiles = Tiles::new(land.shape, land.fields(), &land.net(2), 0.9);
            land.touched();
            for (i, node) in [(0, 0), (20, 15), (43, 35), (29, 20), (28, 7), (0, 35), (10, 32)].into_iter().enumerate() {
                land.raise(&[(node, 2.5 + i as f32 * 0.3)]);
                for touched in land.touched() {
                    let wusel_land::Touched::Nodes(area) = touched else { continue };
                    for piece in land.stirred(2, area) {
                        let piece = tiles.whole_tiles(piece);
                        tiles.renew(piece, &land.part(2, piece));
                    }
                }
                let new = Tiles::with(land.shape, land.fields(), &land.net(2), tiles.waters.clone(), 0.9);
                assert!(tiles.shores == new.shores, "{round:?} {node:?}");
                for (size, ((columns, a), (_, b))) in tiles.levels.iter().zip(&new.levels).enumerate() {
                    for (i, (a, b)) in a.iter().zip(b).enumerate() {
                        let at = (size, i as i32 % columns, i as i32 / columns);
                        let close = |what: &str, a: f32, b: f32| {
                            assert!((a - b).abs() < 2e-3, "{round:?} {node:?} {at:?}, {what}: {a} {b}");
                        };
                        close("low", a.low, b.low);
                        close("high", a.high, b.high);
                        (0..3).for_each(|i| close("normal", a.normal[i], b.normal[i]));
                        assert_eq!((a.wet, a.dry, a.hides), (b.wet, b.dry, b.hides), "{round:?} {node:?} {at:?}");
                        (0..2 * COARSE).for_each(|k| close("off", a.off.as_flattened()[k], b.off.as_flattened()[k]));
                    }
                }
            }
        }
    }

    #[test]
    fn near_tiles_are_finer() {
        let land = land(None);
        let tiles = Tiles::new(land.shape, land.fields(), &land.net(2), 0.9);
        let view = Eye { place: [2.0, 6.0, 30.0], turn: 1.2, tilt: -0.1, angle: 1.0 }.view(1.6);
        let seen = tiles.seen(&view, &rounds(&land.shape, [2.0, 30.0], 500.0), view.pixel(1000.0), 500.0, 240.0, |_| 1.25);
        let sizes: Vec<i8> = seen.iter().map(|s| s.tile.size).collect();
        assert!(sizes[0] <= -1 && *sizes.last().unwrap() >= 1, "{sizes:?}");
        assert!(sizes.iter().all(|s| *s >= -1));
        let tile = Tile { size: -1, at: [7, 4], copy: [0; 2] };
        assert_eq!(tile.above(2), Tile { size: 1, at: [1, 1], copy: [0; 2] });
        assert_eq!(tiles.cells(&tile), 0);
    }

    #[test]
    fn parts_of_a_tile_are_all_of_it() {
        let land = land(None);
        let tiles = Tiles::new(land.shape, land.fields(), &land.net(2), 0.9);
        let tile = Tile { size: 4, at: [2, 1], copy: [0; 2] };
        assert_eq!((tiles.divided(&tile, 4), tiles.divided(&tile, 5)), (vec![tile], vec![tile]));
        // (the map ends within it)
        let (columns, rows) = land.fields();
        let mut parts = tiles.divided(&tile, 2);
        parts.sort_by_key(|t| (t.at[1], t.at[0]));
        let on = |from: i32, end: i32| (from..from + 4).filter(move |n| n * 4 < end);
        let all: Vec<Tile> = on(4, rows).flat_map(|r| on(8, columns).map(move |c| Tile { size: 2, at: [c, r], copy: [0; 2] })).collect();
        assert!(all.len() < 16);
        assert_eq!(parts, all);
    }
}
