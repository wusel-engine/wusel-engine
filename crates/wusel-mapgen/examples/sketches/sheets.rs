// SPDX-License-Identifier: GPL-3.0-or-later

//! Sketches as people would draw them, for the pictures and for the tests.

use wusel_map::{doc::Game, grid::Images};
use wusel_mapgen::sketch::{CELL, Paint, Sketch};

/// A pen that knows the sheet as a square from 0 to 100.
pub struct Pen<'a> {
    pub sketch: &'a mut Sketch,
    pub game: Game,
}

impl Pen<'_> {
    fn place(&self, x: i32, y: i32) -> (i32, i32) {
        let (w, h) = self.sketch.size();
        let (x, y) = (x * i32::from(w) * CELL / 100, y * i32::from(h) * CELL / 100);
        // the sheets of Settlers III and IV lean to the left
        let lean = if self.game.has_rings() { y / 2 } else { 0 };
        (x - lean, y * 222 / 256)
    }

    /// `wide`: of 100 as well.
    pub fn line(&mut self, paint: Paint, wide: i32, points: &[(i32, i32)]) {
        let grid = self.sketch.grid(self.game);
        let radius = wide * i32::from(self.sketch.size().0) * CELL / 200;
        for n in 0..points.len().max(2) - 1 {
            let (a, b) = (points[n], points[(n + 1).min(points.len() - 1)]);
            let (a, b) = (self.place(a.0, a.1), self.place(b.0, b.1));
            self.sketch.stroke(&grid, &Images::none(), a, b, radius, paint);
        }
    }

    pub fn start(&mut self, player: usize, x: i32, y: i32) {
        let grid = self.sketch.grid(self.game);
        let cell = self.sketch.cell(&grid, self.place(x, y));
        self.sketch.set_start(player, cell);
    }

    pub fn all(&mut self, paint: Paint) {
        (0..self.sketch.cells().len()).for_each(|i| self.sketch.set(i, paint));
    }
}

pub type Draw = fn(&mut Pen);

use Paint::*;

/// Name, players, and how it is drawn.
pub const SHEETS: [(&str, i32, Draw); 11] = [
    ("islands", 4, |p| {
        // one island for each player
        p.all(Water);
        for (x, y) in [(27, 27), (73, 27), (27, 73), (73, 73)] {
            p.line(Land, 24, &[(x - 3, y), (x + 4, y + 3)]);
            p.line(Forest, 7, &[(x - 8, y + 4), (x - 5, y + 7)]);
            p.line(Mountain, 9, &[(x + 6, y - 5), (x + 9, y - 1)]);
        }
    }),
    ("ring", 4, |p| {
        p.all(Water);
        p.line(Land, 20, &[(50, 22), (70, 30), (78, 50), (70, 70), (50, 78), (30, 70), (22, 50), (30, 30), (50, 22)]);
    }),
    ("bay", 3, |p| {
        // a continent with a deep bay
        p.line(Land, 40, &[(35, 35), (65, 32), (68, 65), (34, 66)]);
        p.line(Water, 14, &[(4, 52), (30, 50), (50, 54)]);
        p.line(Mountain, 9, &[(45, 22), (60, 24), (74, 34)]);
        p.line(Forest, 10, &[(66, 60), (72, 72)]);
    }),
    ("valley", 2, |p| {
        // a river between two chains
        p.all(Land);
        p.line(Mountain, 13, &[(20, 30), (45, 34), (80, 26)]);
        p.line(Mountain, 13, &[(20, 72), (50, 68), (80, 76)]);
        p.line(River, 1, &[(14, 50), (30, 46), (48, 53), (66, 48), (88, 54)]);
        p.line(Water, 12, &[(92, 40), (93, 70)]);
        p.start(0, 30, 52);
        p.start(1, 68, 55);
    }),
    ("archipelago", 4, |p| {
        p.all(Water);
        for (x, y, r) in [(24, 24, 20), (55, 20, 13), (80, 30, 18), (48, 47, 20), (20, 60, 13), (76, 60, 17), (30, 80, 18), (60, 80, 15)] {
            p.line(Land, r, &[(x, y)]);
        }
    }),
    ("wall", 2, |p| {
        // two lands with mountains between them
        p.line(Land, 60, &[(35, 50), (65, 50)]);
        p.line(Mountain, 10, &[(48, 14), (52, 36), (49, 60), (52, 88)]);
        p.line(Snow, 5, &[(50, 30), (50, 70)]);
        p.line(Desert, 12, &[(24, 66), (32, 70)]);
        p.line(Swamp, 9, &[(74, 34), (78, 30)]);
        p.line(Forest, 12, &[(26, 34), (34, 30)]);
        p.line(Forest, 12, &[(68, 68), (76, 64)]);
    }),
    ("letter", 2, |p| {
        // an S
        p.all(Water);
        p.line(Land, 17, &[(72, 24), (55, 17), (36, 20), (28, 34), (38, 45), (60, 53), (71, 66), (63, 80), (44, 83), (27, 76)]);
    }),
    ("scribble", 3, |p| {
        // a child's: only land, nothing else
        p.line(Land, 9, &[(20, 60), (26, 30), (34, 62), (42, 28), (50, 64), (58, 26), (66, 62), (74, 30), (80, 58)]);
        p.line(Land, 9, &[(18, 74), (50, 80), (82, 72)]);
    }),
    ("lakes", 4, |p| {
        // only water: two lakes, and a quarry and ore somewhere
        p.line(Water, 16, &[(34, 40), (40, 46)]);
        p.line(Water, 12, &[(66, 60), (62, 70)]);
        p.line(Stones, 3, &[(55, 30)]);
        p.line(Ore, 9, &[(24, 74), (30, 78)]);
    }),
    ("crossing", 4, |p| {
        // rivers that meet, from a range to the sea
        p.all(Land);
        p.line(Water, 26, &[(0, 98), (100, 98)]);
        p.line(Mountain, 18, &[(12, 14), (50, 10), (88, 14)]);
        p.line(River, 1, &[(26, 24), (38, 44), (50, 60), (51, 84)]);
        p.line(River, 1, &[(74, 24), (64, 42), (50, 60)]);
        p.line(Forest, 14, &[(20, 58), (24, 66)]);
        p.line(Forest, 14, &[(78, 58), (74, 68)]);
    }),
    ("flags", 5, |p| {
        // nearly nothing but where everybody begins, not evenly at all
        p.line(Water, 12, &[(4, 96), (30, 90), (60, 94)]);
        p.line(Mountain, 11, &[(44, 46), (58, 40)]);
        for (n, (x, y)) in FLAGS.into_iter().enumerate() {
            p.start(n, x, y);
        }
    }),
];

pub const FLAGS: [(i32, i32); 5] = [(24, 24), (74, 22), (80, 60), (52, 72), (22, 62)];
