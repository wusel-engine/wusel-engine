// SPDX-License-Identifier: GPL-3.0-or-later

//! What the editor draws over the land: the edge of the brush, layers as tints, starts, what is
//! selected, places with a problem.

use crate::{
    canvas::{
        cloth::{self, Patch, Tint, Weave},
        dots::{Dot, Form},
    },
    eye::Sight,
    hand::Hand,
    keep::Study,
    look::{is_light, owner_color, resource_color},
    picked::Site,
};
use std::collections::HashSet;
use wusel_map::{
    brush::Brush,
    doc::{Document, Game, Layer, Resource, blocked},
    grid::{DIRS, Grid, Hex, Images, Rows, hex},
    sites::{Rules, site},
};

/// The squares digits are made of, by column and row: every digit is three wide and five high, with
/// one free between them.
pub fn squares(text: &str) -> Vec<(f32, f32)> {
    const DIGITS: [[u8; 5]; 10] = [
        [7, 5, 5, 5, 7],
        [2, 6, 2, 2, 7],
        [7, 1, 7, 4, 7],
        [7, 1, 3, 1, 7],
        [5, 5, 7, 1, 1],
        [7, 4, 7, 1, 7],
        [7, 4, 7, 5, 7],
        [7, 1, 2, 2, 2],
        [7, 5, 7, 5, 7],
        [7, 5, 7, 1, 7],
    ];
    let mut out = Vec::new();
    for (n, d) in text.chars().filter_map(|c| c.to_digit(10)).enumerate() {
        for (y, line) in DIGITS[d as usize].iter().enumerate() {
            out.extend((0..3).filter(|x| line >> (2 - x) & 1 != 0).map(|x| ((n * 4 + x) as f32, y as f32)));
        }
    }
    out
}

/// What can be shown over the ground.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Show {
    Resources,
    Blocked,
    Sites,
    Slopes,
    Lands,
    Reach,
    Owners,
}

impl Show {
    pub const ALL: [Show; 7] = [Show::Resources, Show::Blocked, Show::Sites, Show::Slopes, Show::Lands, Show::Reach, Show::Owners];

    /// For texts: `map-show-<key>`.
    pub fn key(self) -> &'static str {
        ["resources", "blocked", "sites", "slopes", "lands", "reach", "owners"][self as usize]
    }

    /// It needs a look at the whole map first.
    pub fn is_studied(self) -> bool {
        matches!(self, Show::Lands | Show::Reach)
    }
}

/// Colours for lands next to each other.
const LANDS: [[u8; 3]; 8] =
    [[90, 200, 110], [240, 170, 50], [90, 150, 250], [230, 90, 160], [160, 230, 60], [170, 110, 240], [60, 220, 220], [240, 110, 70]];

/// The points at the edge of some land around a point, in order around it.
pub fn outline(grid: &Grid, land: &[Hex], at: usize) -> Vec<usize> {
    let inside: HashSet<Hex> = land.iter().copied().collect();
    let edge = land.iter().filter(|h| DIRS.iter().any(|d| !inside.contains(&(**h + *d))));
    let mut out: Vec<(usize, f32)> =
        edge.filter_map(|h| Some((grid.at(grid.hex(at) + *h)?, (h.b as f32).atan2(h.a as f32 - h.b as f32 / 2.0)))).collect();
    out.sort_by(|a, b| a.1.total_cmp(&b.1));
    out.into_iter().map(|p| p.0).collect()
}

/// The points at the edge of what a brush covers around a point.
pub fn rim(grid: &Grid, brush: &Brush, radius: u16, at: usize) -> Vec<usize> {
    let r = i32::from(radius);
    let brush = Brush { radius, ..*brush };
    let covers = |a: i32, b: i32| brush.covers(hex(a, b));
    let p = grid.hex(at);
    let mut out = Vec::new();
    for b in -r..=r {
        let mut row = (-2 * r..=2 * r).filter(|a| covers(*a, b)).peekable();
        let Some(&first) = row.peek() else { continue };
        let last = row.last().unwrap_or(first);
        for a in first..=last {
            let inner = [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (-1, -1)].iter().all(|d| covers(a + d.0, b + d.1));
            if !inner {
                out.extend(grid.at(p + hex(a, b)).map(|i| (i, (b as f32).atan2(a as f32 - b as f32 / 2.0))));
            }
        }
    }
    // around it: whoever leaves some of them out leaves them out everywhere
    out.sort_by(|a, b| a.1.total_cmp(&b.1));
    out.into_iter().map(|p| p.0).collect()
}

pub struct Pencil<'a> {
    pub sight: Sight<'a>,
    /// Pixels of the screen for a thin line.
    pub thin: f32,
    /// Below `out`.
    pub cloth: Vec<Patch>,
    pub out: Vec<Dot>,
}

impl Pencil<'_> {
    fn cell(&self) -> (f32, f32) {
        let (m, z) = (self.sight.measure, self.sight.eye.zoom);
        (m.across * z, m.down * z)
    }

    /// Tints the ground: a colour with its strength for every point that has one.
    pub fn tint(&mut self, tint: impl Fn(usize) -> Option<Tint>) {
        let Sight { doc, grid, measure, eye, highest } = self.sight;
        let heights = doc.layer(Layer::Height);
        self.cloth.append(&mut cloth::lay(&eye, &measure, highest, self.thin * 1.6, |p| {
            let i = grid.at(p)?;
            Some((f32::from(heights.get(i).copied().unwrap_or(0)), tint(i)))
        }));
    }

    pub fn layer(&mut self, show: Show, study: &Study) {
        let (doc, grid) = (self.sight.doc, self.sight.grid);
        match show {
            Show::Resources => {
                let (w, h) = self.cell();
                let step = (6.0 / w).ceil().max(1.0) as i32;
                let k = step as f32;
                let layer = doc.layer(Layer::Resource);
                let water = matches!(doc.ground(), Game::S2 | Game::Widelands);
                let sight = self.sight;
                sight.each(step, |_, i, at| {
                    let Some((r, amount)) = layer.get(i).and_then(|v| Resource::read(*v)) else { return };
                    if amount == 0 || (water && r == Resource::Water) {
                        return;
                    }
                    let [x, y, z] = resource_color(r);
                    let size = 0.2 + 0.25 * (amount as f32 / 15.0).min(1.0);
                    self.out.push(Dot::new(Form::Disc, at, (w * k * size + 1.0, h * k * size + 1.0), [16, 16, 16, 200]));
                    self.out.push(Dot::new(Form::Disc, at, (w * k * size, h * k * size), [x, y, z, 240]));
                });
            }
            Show::Blocked => {
                let layer = doc.layer(Layer::Blocked);
                let rules = Rules::of(doc, &grid);
                // lines: a red sheet over blue water would look like somebody's land
                let lines = |color| Some(Tint { color, weave: Weave::Falling, of: 0 });
                self.tint(|i| {
                    if let Some(r) = &rules {
                        return lines([220, 40, 40, 150]).filter(|_| r.site(i) == site::NOTHING);
                    }
                    match layer.get(i).copied().unwrap_or(0) {
                        v if v & blocked::WALK != 0 => lines([220, 40, 40, 150]),
                        v if v & (blocked::BUILDING | blocked::NEAR_OBJECT) != 0 => lines([240, 160, 40, 150]),
                        v if v & blocked::SLOW != 0 => lines([240, 230, 90, 130]),
                        _ => None,
                    }
                });
            }
            Show::Sites if doc.ground().has_triangles() => {
                let Some(rules) = Rules::of(doc, &grid) else { return };
                let (w, h) = self.cell();
                if w < 6.0 {
                    return;
                }
                let sight = self.sight;
                sight.each(1, |_, i, at| {
                    let (form, size, c) = match rules.site(i) {
                        site::FLAG => (Form::Tip, 0.1, [250, 240, 200, 230]),
                        site::HUT => (Form::Square, 0.1, [250, 220, 60, 230]),
                        site::HOUSE => (Form::Square, 0.15, [250, 160, 40, 230]),
                        site::CASTLE => (Form::Square, 0.2, [70, 220, 80, 230]),
                        site::MINE => (Form::Diamond, 0.16, [190, 150, 255, 230]),
                        _ => return,
                    };
                    self.out.push(Dot::new(form, at, (w * size, h * size * 1.6), c));
                });
            }
            Show::Sites => {
                let ground = wusel_map::terrain::kinds(doc);
                let (terrain, layer) = (doc.layer(Layer::Ground), doc.layer(Layer::Blocked));
                self.tint(|i| {
                    let land = terrain.get(i).and_then(|t| ground.get(*t as usize).copied().flatten()).is_some_and(|k| k.is_building_land());
                    let free = layer.get(i).copied().unwrap_or(0) & (blocked::WALK | blocked::BUILDING | blocked::NEAR_OBJECT) == 0;
                    (land && free).then(|| {
                        Tint::plain(match slope(doc, &grid, i) {
                            0..=2 => [70, 220, 80, 80],
                            3..=6 => [240, 220, 60, 80],
                            _ => [240, 120, 40, 80],
                        })
                    })
                });
            }
            Show::Slopes => {
                let most = wusel_map::heights::limits(doc.ground()).slope.max(1);
                self.tint(|i| {
                    let s = slope(doc, &grid, i);
                    let part = (s as f32 / most as f32).min(1.0);
                    let color = [(80.0 + 175.0 * part) as u8, (200.0 * (1.0 - part)) as u8, 60, (30.0 + 140.0 * part) as u8];
                    (s > 0).then_some(Tint::plain(color))
                });
            }
            Show::Lands => self.tint(|i| {
                let n = *study.lands.get(i)? as usize;
                let [r, g, b] = LANDS[n.checked_sub(1)? % LANDS.len()];
                Some(Tint::plain([r, g, b, 80]))
            }),
            Show::Reach => self.tint(|i| {
                let of = *study.areas.nearest.get(i).filter(|n| **n > 0)?;
                // lines where nobody can walk to: water, and islands without a start
                let on_foot = study.areas.on_foot.get(i).is_some_and(|w| *w);
                let ([r, g, b], (strong, weave)) = (owner_color(of), if on_foot { (36, Weave::Full) } else { (90, Weave::Rising) });
                Some(Tint { color: [r, g, b, strong], weave, of })
            }),
            Show::Owners => {
                let (layer, dark) = (doc.layer(Layer::Owner), doc.layer(Layer::Dark));
                self.tint(|i| match (dark.get(i), layer.get(i)) {
                    (Some(d), _) if *d != 0 => Some(Tint { color: [90, 20, 110, 110], weave: Weave::Full, of: u8::MAX }),
                    (_, Some(o)) if *o != 0 => {
                        let [r, g, b] = owner_color(*o as u8);
                        Some(Tint { color: [r, g, b, 36], weave: Weave::Full, of: *o as u8 })
                    }
                    _ => None,
                });
            }
        }
    }

    /// Where the parts of a symmetry meet, and what it turns around.
    pub fn lines(&mut self, images: &Images) {
        let grid = self.sight.grid;
        let (lines, centres) = images.lines(&grid);
        if lines.is_empty() && centres.is_empty() {
            return;
        }
        // a map without an edge comes again and again
        let (right, down) = (hex(grid.w, 0), if grid.rows == Rows::Shifted { hex(grid.h / 2, grid.h) } else { hex(0, grid.h) });
        let here = grid.hex(0) - self.sight.copy(0);
        let around = if grid.wraps { -2..=2 } else { 0..=0 };
        let every = self.thin * 10.0;
        let view = (self.sight.eye.size.0 as f32, self.sight.eye.size.1 as f32);
        let seen = |p: (f32, f32), by: f32| p.0 > -by && p.1 > -by && p.0 < view.0 + by && p.1 < view.1 + by;
        for (x, y) in around.clone().flat_map(|y| around.clone().map(move |x| (x, y))) {
            let by = hex(right.a * x + down.a * y, down.b * y) - here;
            for (from, to) in &lines {
                let (from, to) = (*from + by, *to + by);
                let (a, b) = (self.sight.screen(from), self.sight.screen(to));
                let steps = ((b.0 - a.0).hypot(b.1 - a.1) / every).clamp(1.0, 4000.0) as i32;
                for n in 0..steps {
                    let part = |a: i32, b: i32| (f64::from(a) + f64::from(b - a) * f64::from(n) / f64::from(steps)) as f32;
                    let p = self.sight.between((part(from.a, to.a), part(from.b, to.b)));
                    if seen(p, 4.0) {
                        self.dot(p, self.thin * 2.2, [255, 228, 110, 245]);
                    }
                }
            }
            for c in &centres {
                let p = self.sight.screen(*c + by);
                if seen(p, 40.0) {
                    let r = self.thin * 9.0;
                    self.out.push(Dot::new(Form::Ring, p, (r + self.thin * 1.5, r + self.thin * 1.5), [10, 10, 10, 210]));
                    self.out.push(Dot::new(Form::Ring, p, (r, r), [255, 228, 110, 255]));
                    self.dot(p, self.thin * 2.6, [255, 228, 110, 255]);
                }
            }
        }
    }

    /// A light ring with a dark one around it, `r` wide.
    pub fn ring(&mut self, at: (f32, f32), r: f32) {
        let t = self.thin * 1.5;
        self.out.push(Dot::new(Form::Ring, at, (r + t, r * 0.7 + t), [10, 10, 10, 210]));
        self.out.push(Dot::new(Form::Ring, at, (r, r * 0.7), [255, 255, 255, 255]));
    }

    /// A light dot with a dark rim: seen on every ground.
    pub fn dot(&mut self, at: (f32, f32), r: f32, color: [u8; 4]) {
        self.out.push(Dot::new(Form::Disc, at, (r + self.thin, r + self.thin), [10, 10, 10, color[3]]));
        self.out.push(Dot::new(Form::Disc, at, (r, r), color));
    }

    /// The edge of the brush around a point, and paler that of its mirror images.
    pub fn brush(&mut self, hand: &Hand, images: &Images, at: usize, color: [u8; 4]) {
        let grid = self.sight.grid;
        let rim = rim(&grid, hand.brush(), hand.radius(), at);
        let r = self.thin * 1.6;
        // dots closer together than this would be a line that hides the ground
        let every = (self.thin * 7.0 / self.cell().0).ceil().max(1.0) as usize;
        for i in rim.iter().step_by(every) {
            for (n, (j, _)) in images.of(&grid, *i).into_iter().enumerate() {
                let p = self.sight.screen(self.sight.copy(j));
                let pale = if n == 0 { color } else { [color[0], color[1], color[2], color[3] / 2] };
                self.dot(p, if n == 0 { r } else { r * 0.8 }, pale);
            }
        }
    }

    /// Where a building would stand: green if it can, its door, and the edge of the land it brings.
    pub(crate) fn site(&mut self, s: &Site) {
        let color = if s.done.is_ok() { [80, 230, 100, 130] } else { [240, 60, 40, 130] };
        self.cells(&s.floor, color);
        if !s.others.is_empty() {
            self.cells(&s.others, [color[0], color[1], color[2], 60]);
        }
        let [r, g, b] = owner_color(s.owner);
        let every = (self.thin * 6.0 / self.cell().0).ceil().max(1.0) as usize;
        for i in s.land.iter().step_by(every) {
            self.dot(self.sight.screen(self.sight.copy(*i)), self.thin * 1.6, [r, g, b, 230]);
        }
        if let Some(i) = s.door {
            self.dot(self.sight.screen(self.sight.copy(i)), self.thin * 3.0, [255, 228, 110, 255]);
        }
    }

    pub fn cells(&mut self, cells: &[usize], color: [u8; 4]) {
        let mut inside = vec![false; self.sight.grid.len()];
        cells.iter().for_each(|i| inside[*i] = true);
        self.tint(|i| inside[i].then_some(Tint::plain(color)));
    }

    /// The start of a player: a flag with their number.
    pub fn start(&mut self, at: (f32, f32), player: usize, faded: bool) {
        let k = self.thin * 2.0;
        let alpha = if faded { 150 } else { 255 };
        let [r, g, b] = owner_color(player as u8 + 1);
        let color = [r, g, b, alpha];
        let dark = [24, 20, 16, alpha];
        self.out.push(Dot::new(Form::Ring, at, (k * 7.0, k * 4.0), dark));
        self.out.push(Dot::new(Form::Ring, at, (k * 6.0, k * 3.4), color));
        self.out.push(Dot::new(Form::Square, (at.0, at.1 - k * 9.0), (k * 0.8, k * 9.0), dark));
        let text = (player + 1).to_string();
        let wide = k * (3.0 + 2.6 * text.len() as f32);
        let flag = (at.0 + wide, at.1 - k * 14.0);
        self.out.push(Dot::new(Form::Square, flag, (wide + k * 0.6, k * 5.6), dark));
        self.out.push(Dot::new(Form::Square, flag, (wide, k * 5.0), color));
        // light numbers on dark flags
        let ink = if is_light([r, g, b]) { [20, 16, 12, alpha] } else { [255, 255, 255, alpha] };
        self.digits(&text, flag, k * 1.3, ink);
    }

    /// Numbers of small squares, `side` large, around a middle.
    pub fn digits(&mut self, text: &str, middle: (f32, f32), side: f32, color: [u8; 4]) {
        let all = squares(text);
        let left = middle.0 - all.iter().map(|d| d.0 + 1.0).fold(0.0, f32::max) * side / 2.0;
        for (x, y) in all {
            let at = (left + (x + 0.5) * side, middle.1 + (y - 2.0) * side);
            self.out.push(Dot::new(Form::Square, at, (side / 2.0 + 0.2, side / 2.0 + 0.2), color));
        }
    }

    /// A ring that beats, around places somebody should look at.
    pub fn alarm(&mut self, at: (f32, f32), time: f64) {
        let beat = 1.0 + 0.25 * (time * 5.0).sin() as f32;
        let r = self.thin * 14.0 * beat;
        self.out.push(Dot::new(Form::Ring, at, (r + self.thin * 1.5, r * 0.7 + self.thin * 1.5), [20, 0, 0, 220]));
        self.out.push(Dot::new(Form::Ring, at, (r, r * 0.7), [255, 70, 50, 255]));
    }
}

/// The greatest difference in height to a neighbour.
pub fn slope(doc: &Document, grid: &Grid, i: usize) -> i32 {
    let h = i32::from(doc.get(Layer::Height, i));
    grid.neighbours(i).map(|n| (i32::from(doc.get(Layer::Height, n)) - h).abs()).max().unwrap_or(0)
}
