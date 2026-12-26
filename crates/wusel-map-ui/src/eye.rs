// SPDX-License-Identifier: GPL-3.0-or-later

//! Where the points of a map lie on the screen. The grounds of all games are laid out in the
//! same way: rows of points, every row half a point beside the one above it, and high ground
//! moved up. Only the measures differ.

use wusel_map::doc::{Document, Layer};
use wusel_map::grid::{Grid, Hex, Rows, hex};

/// How far apart points are drawn, in pixels at zoom 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Measure {
    /// From a point to the next one in its row.
    pub across: f32,
    /// From a row to the next one.
    pub down: f32,
    /// How far one step of height moves a point up.
    pub lift: f32,
}

impl Measure {
    /// Where a place lies on flat ground of height 0, with (0, 0) at the first point of the map.
    pub fn flat(&self, p: Hex) -> (f32, f32) {
        ((p.a as f32 - p.b as f32 / 2.0) * self.across, p.b as f32 * self.down)
    }

    /// The same for a place between points.
    pub fn place(&self, a: f32, b: f32) -> (f32, f32) {
        ((a - b / 2.0) * self.across, b * self.down)
    }

    /// The nearest point on flat ground of height 0.
    pub fn hex(&self, at: (f32, f32)) -> Hex {
        let b = (at.1 / self.down).round();
        hex((at.0 / self.across + b / 2.0).round() as i32, b as i32)
    }
}

/// The part of the land that is seen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Eye {
    /// The place in the middle of the picture, in pixels at zoom 1 (see [`Measure::flat`]).
    pub middle: (f32, f32),
    /// Pixels of the screen for each pixel of the land.
    pub zoom: f32,
    /// Of the picture, in pixels.
    pub size: (u32, u32),
}

impl Eye {
    pub fn to_screen(&self, land: (f32, f32)) -> (f32, f32) {
        let (w, h) = (self.size.0 as f32, self.size.1 as f32);
        ((land.0 - self.middle.0) * self.zoom + w / 2.0, (land.1 - self.middle.1) * self.zoom + h / 2.0)
    }

    pub fn to_land(&self, screen: (f32, f32)) -> (f32, f32) {
        let (w, h) = (self.size.0 as f32, self.size.1 as f32);
        ((screen.0 - w / 2.0) / self.zoom + self.middle.0, (screen.1 - h / 2.0) / self.zoom + self.middle.1)
    }

    /// Rows that can be seen, and for each the places in it. `highest`: the greatest height on
    /// the map. They may lie outside of a map that has an edge, and come again and again on one
    /// that has none.
    pub fn rows(&self, m: &Measure, highest: u16) -> std::ops::RangeInclusive<i32> {
        let (_, top) = self.to_land((0.0, 0.0));
        let (_, low) = self.to_land((0.0, self.size.1 as f32));
        (top / m.down).floor() as i32 - 1..=((low + highest as f32 * m.lift) / m.down).ceil() as i32 + 1
    }

    pub fn columns(&self, m: &Measure, row: i32) -> std::ops::RangeInclusive<i32> {
        let (left, _) = self.to_land((0.0, 0.0));
        let (right, _) = self.to_land((self.size.0 as f32, 0.0));
        let half = row as f32 / 2.0;
        (left / m.across + half).floor() as i32 - 1..=(right / m.across + half).ceil() as i32 + 1
    }
}

/// The land as the eye sees it: what every question about places needs.
#[derive(Clone, Copy)]
pub struct Sight<'a> {
    pub doc: &'a Document,
    pub grid: Grid,
    pub measure: Measure,
    pub eye: Eye,
    /// The greatest height on the map.
    pub highest: u16,
}

impl Sight<'_> {
    fn height(&self, p: Hex) -> f32 {
        self.grid.at(p).map_or(0.0, |i| self.doc.get(Layer::Height, i) as f32)
    }

    /// Where a place is on the screen, on the ground as high as it is there.
    pub fn screen(&self, p: Hex) -> (f32, f32) {
        let (x, y) = self.measure.flat(p);
        self.eye.to_screen((x, y - self.height(p) * self.measure.lift))
    }

    /// The same for a place between the points, on the ground next to it.
    pub fn between(&self, (a, b): (f32, f32)) -> (f32, f32) {
        let m = self.measure;
        let ((x, y), h) = (m.place(a, b), self.height(hex(a.round() as i32, b.round() as i32)));
        self.eye.to_screen((x, y - h * m.lift))
    }

    /// The place under a pixel, also beyond the edge of the map. Of two that are equally near
    /// the one in front.
    pub fn under(&self, at: (f32, f32)) -> Hex {
        let m = self.measure;
        let land = self.eye.to_land(at);
        let from = (land.1 / m.down).floor() as i32 - 1;
        let to = ((land.1 + self.highest as f32 * m.lift) / m.down).ceil() as i32 + 1;
        let mut best = (f32::INFINITY, m.hex(land));
        for b in from..=to {
            let a = (land.0 / m.across + b as f32 / 2.0).round() as i32;
            for a in a - 1..=a + 1 {
                let p = hex(a, b);
                let (x, y) = m.flat(p);
                let (dx, dy) = (x - land.0, (y - self.height(p) * m.lift - land.1) * m.across / m.down * 0.9);
                let d = dx * dx + dy * dy;
                if d <= best.0 {
                    best = (d, p);
                }
            }
        }
        best.1
    }

    /// The point of the map under a pixel; `None` beside a map that ends.
    pub fn point(&self, at: (f32, f32)) -> Option<usize> {
        self.grid.at(self.under(at))
    }

    /// The point of the map nearest to a pixel.
    pub fn nearest(&self, at: (f32, f32)) -> usize {
        let p = self.under(at);
        self.grid.at(p).unwrap_or_else(|| {
            let b = p.b.clamp(0, self.grid.h - 1);
            // the same distance from the left on the screen
            let a = p.a + (b - p.b).div_euclid(2);
            let (low, high) = match self.grid.rows {
                Rows::Slanted => (0, self.grid.w - 1),
                Rows::Shifted => ((b + 1) >> 1, self.grid.w - 1 + ((b + 1) >> 1)),
            };
            self.grid.at(hex(a.clamp(low, high), b)).unwrap_or(0)
        })
    }

    /// Everything that can be seen, back to front: the place, its point and where it is on the
    /// screen. With `step` 2 only every second one of every second row, and so on.
    pub fn each(&self, step: i32, mut f: impl FnMut(Hex, usize, (f32, f32))) {
        let step = step.max(1);
        let (m, e) = (self.measure, self.eye);
        let rows = e.rows(&m, self.highest);
        let first = rows.start().div_euclid(step) * step;
        let heights = self.doc.layer(Layer::Height);
        for b in (first..=*rows.end()).step_by(step as usize) {
            if !self.grid.wraps && !(0..self.grid.h).contains(&b) {
                continue;
            }
            let columns = e.columns(&m, b);
            // the same points whatever is seen, or the picture would flicker while it moves
            let shift = b.div_euclid(2);
            let first = (columns.start() - shift).div_euclid(step) * step + shift;
            for a in (first..=*columns.end()).step_by(step as usize) {
                let p = hex(a, b);
                let Some(i) = self.grid.at(p) else { continue };
                let (x, y) = m.flat(p);
                let h = heights.get(i).copied().unwrap_or(0) as f32;
                let at = e.to_screen((x, y - h * m.lift));
                if at.1 > -m.down * 2.0 * e.zoom {
                    f(p, i, at);
                }
            }
        }
    }

    /// The copy of a point that is nearest to the middle of the picture: a map without an edge
    /// comes again and again.
    pub fn copy(&self, i: usize) -> Hex {
        let p = self.grid.hex(i);
        if !self.grid.wraps {
            return p;
        }
        let here = self.measure.hex(self.eye.middle);
        let Some(middle) = self.grid.at(here) else { return p };
        here + self.grid.way(middle, i)
    }
}

/// The land as a whole at zoom 1: left, top, right, bottom.
pub fn bounds(grid: &Grid, m: &Measure) -> [f32; 4] {
    let (w, h) = (grid.w as f32, grid.h as f32);
    match grid.rows {
        // a map with slanted rows is a leaning field, unless it goes on at its sides
        Rows::Slanted if !grid.wraps => [-h / 2.0 * m.across, 0.0, w * m.across, h * m.down],
        _ => [0.0, 0.0, w * m.across, h * m.down],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wusel_map::doc::Game;

    fn look(doc: &Document, zoom: f32, middle: (f32, f32)) -> Sight<'_> {
        let measure = Measure { across: 16.0, down: 9.0, lift: 2.0 };
        let eye = Eye { middle, zoom, size: (800, 600) };
        Sight { doc, grid: doc.grid(), measure, eye, highest: 60 }
    }

    #[test]
    fn a_pixel_finds_its_point() {
        for game in [Game::S2, Game::S4] {
            let doc = Document::new(game, 0, 64, 64).unwrap();
            for zoom in [0.5, 1.0, 2.7] {
                let s = look(&doc, zoom, (300.0, 280.0));
                let mut seen = 0;
                s.each(1, |p, i, at| {
                    seen += 1;
                    assert_eq!(s.point(at), Some(i), "{p:?}");
                    assert_eq!(s.under((at.0 + 3.0 * zoom, at.1 - 2.0 * zoom)), p);
                });
                assert!(seen > 500, "{game:?} {zoom}: {seen}");
            }
        }
    }

    #[test]
    fn beside_the_map_is_nothing_but_the_nearest_point() {
        let doc = Document::new(Game::S4, 0, 64, 64).unwrap();
        let s = look(&doc, 1.0, (0.0, 0.0));
        assert_eq!(s.point((10.0, 10.0)), None);
        assert_eq!(s.nearest((390.0, 10.0)), 0);
        assert_eq!(doc.grid().xy(s.nearest((799.0, 0.0))).1, 0);
    }

    #[test]
    fn a_map_without_edge_goes_on() {
        let doc = Document::new(Game::S2, 0, 32, 32).unwrap();
        let s = look(&doc, 1.0, (0.0, 0.0));
        assert!(s.point((3.0, 3.0)).is_some());
        // the last point is just left of and above the first
        let p = s.copy(31 + 31 * 32);
        assert!(p.steps() <= 2, "{p:?}");
    }
}
