// SPDX-License-Identifier: GPL-3.0-or-later

//! The small picture the original shows of a key: a sketch, not the map.

use super::blob::{Paint, Sheet};
use super::ground;
use super::layout::{Cell, DESERT, Layout, MOUNTAIN, SEA};
use super::parts::Plan;
use crate::chance::Chance;
use crate::key::Key;
use crate::real::Real;

const SIDE: i32 = 160;
const LARGE: i32 = 2 * SIDE;
const MARGIN: i32 = 20;

/// Red, green and blue, 0 … 31.
type Color = [u8; 3];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Preview {
    /// Pixels in a row, and rows. The picture is a square; the original
    /// leans it as the map.
    pub side: usize,
    pub rgb: Vec<u8>,
    /// Pixel where each player begins.
    pub starts: Vec<(usize, usize)>,
}

struct Pixels<'a> {
    all: &'a mut Vec<Color>,
    color: Color,
}

impl Paint for Pixels<'_> {
    fn fill(&mut self, i: usize, _: Cell, _: &mut Chance) {
        self.all[i] = self.color;
    }
}

fn color(kind: u8) -> Color {
    match kind {
        ground::SEA => [0, 2, 5],
        ground::ROCK => [4, 4, 3],
        ground::DESERT => [12, 8, 0],
        _ => [0, 12, 0],
    }
}

/// The same for the maps of our own parts.
fn sketch(key: &Key, plan: &Plan) -> Preview {
    let size = i32::from(key.size);
    let on_map = |c: i32| (2 * c + 1) * size / (2 * SIDE);
    let pixels = (0..SIDE * SIDE).map(|i| match plan.kind_at((on_map(i % SIDE), on_map(i / SIDE))) {
        SEA => ground::SEA,
        MOUNTAIN => ground::ROCK,
        DESERT => ground::DESERT,
        _ => ground::GRASS,
    });
    let place = |c: i32| (c * SIDE / size) as usize;
    Preview {
        side: SIDE as usize,
        rgb: pixels.flat_map(color).map(|c| c << 3 | c >> 2).collect(),
        starts: plan.players(key.players).into_iter().map(|(x, y)| (place(x), place(y))).collect(),
    }
}

pub fn preview(key: &Key) -> Preview {
    if let Some(plan) = Plan::of(key) {
        return sketch(key, &plan);
    }
    let layout = Layout::new(key);
    let mut sheet = Sheet::new(LARGE, MARGIN, Chance::new(key.seed));
    let mut all = vec![color(ground::SEA); (LARGE * LARGE) as usize];
    let mut blob = |sheet: &mut Sheet, from: Cell, to: Cell, kind: u8| {
        sheet.blob(from, to, &mut Pixels { all: &mut all, color: color(kind) });
    };
    let f = Real::from(LARGE - 2 * MARGIN) / layout.n;
    let e = (f / 8).cut();
    let corner = |(x, y): Cell| ((f * x + MARGIN).cut(), (f * y + MARGIN).cut());
    let end = |c: i32, more: i32| (Real::from(c) + f + more).cut();
    for (c, _) in layout.all().filter(|c| c.1 != SEA) {
        let (x, y) = corner(c);
        for (dx, dy, down) in [(-1, -1, 1), (-1, 1, 1), (1, -1, -1), (1, 1, 1)] {
            let r = e + sheet.chance.below(e);
            blob(&mut sheet, (x + dx * r, y + dy * r), (end(x, r), end(y, down * r)), ground::GRASS);
        }
        blob(&mut sheet, (x, y), (end(x, 0), end(y, 0)), ground::GRASS);
    }
    for (c, v) in layout.all().filter(|c| c.1 != SEA) {
        let (x, y) = corner(c);
        let kind = match v {
            MOUNTAIN => ground::ROCK,
            DESERT => ground::DESERT,
            _ => ground::GRASS,
        };
        blob(&mut sheet, (x, y), (end(x, 0), end(y, 0)), kind);
        if v == MOUNTAIN {
            // no gap between two of them
            let half = |c: i32| (Real::from(c) + f / 2).cut();
            let more = |c: i32| (Real::from(c) + f * (Real::from(3) / 2)).cut();
            if layout.get((c.0 + 1, c.1)) == MOUNTAIN {
                blob(&mut sheet, (half(x), y), (more(x), end(y, 0)), kind);
            }
            if layout.get((c.0, c.1 + 1)) == MOUNTAIN {
                blob(&mut sheet, (x, half(y)), (end(x, 0), more(y)), kind);
            }
        }
    }
    let side = SIDE as usize;
    let mut small: Vec<Color> = Vec::with_capacity(side * side);
    for y in 0..side {
        for x in 0..side {
            let i = 2 * y * 2 * side + 2 * x;
            let four = [i, i + 1, i + 2 * side, i + 2 * side + 1];
            small.push([0, 1, 2].map(|c| (four.iter().map(|i| u32::from(all[*i][c])).sum::<u32>() / 4) as u8));
        }
    }
    if key.mirror.short() {
        for y in 0..side {
            (0..y).for_each(|x| small[x * side + y] = small[y * side + x]);
        }
    }
    if key.mirror.long() {
        for y in 0..side {
            (0..side - 1 - y).for_each(|x| small[(side - 1 - x) * side + side - 1 - y] = small[y * side + x]);
        }
    }
    let place = |c: i32| (c * SIDE / i32::from(key.size)) as usize;
    Preview {
        side,
        rgb: small.into_iter().flatten().map(|c| c << 3 | c >> 2).collect(),
        starts: (0..layout.starts.len()).map(|p| layout.start(p)).map(|(x, y)| (place(x), place(y))).collect(),
    }
}
