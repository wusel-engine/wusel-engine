// SPDX-License-Identifier: GPL-3.0-or-later

//! Land, mountains, deserts and what lies between two kinds of ground.

use super::blob::{Paint, Rect, Sheet};
use super::layout::{self, Cell, DESERT, LAND, Layout, MOUNTAIN, SEA, WOOD};
use super::{Map, WAYS, ground};
use crate::chance::Chance;
use crate::real::Real;

/// Land that rises toward the middle, or only another ground.
struct Ground<'a> {
    map: &'a mut Map,
    ground: u8,
    /// For every distance from the middle: how much higher it gets there,
    /// until it is only 1.
    rise: Vec<Real>,
    middle: Cell,
    rises: bool,
}

impl<'a> Ground<'a> {
    fn new(map: &'a mut Map, ground: u8, r: &Rect, rises: bool) -> Self {
        let half = ((r.x1 - r.x0) + (r.y1 - r.y0)) / 2;
        let c = Real::from(20) / half;
        let most = Real::from(20);
        let rise = (0..).map(|d| Real::from(d) * c).take_while(|v| rises && *v < most).map(|v| most - v).collect();
        Ground { map, ground, rise, middle: r.middle(), rises }
    }
}

impl Paint for Ground<'_> {
    fn outline(&mut self, i: usize) {
        self.map.ground[i] = self.ground;
        self.map.height[i] = self.map.height[i].wrapping_add(1);
    }

    fn fill(&mut self, i: usize, at: Cell, chance: &mut Chance) {
        self.map.ground[i] = self.ground;
        if !self.rises {
            return;
        }
        let h = &mut self.map.height[i];
        *h = match self.rise.get(layout::steps(at, self.middle) as usize) {
            Some(rise) => (*rise + chance.below(3) + i32::from(*h)).cut() as u8,
            None => h.wrapping_add(1),
        };
    }
}

fn blob(map: &mut Map, sheet: &mut Sheet, from: Cell, to: Cell, ground: u8, rises: bool) {
    if let Some(r) = sheet.rect(from, to) {
        let mut paint = Ground::new(map, ground, &r, rises);
        sheet.outline(&r, &mut paint);
        sheet.fill(&r, &mut paint);
    }
}

pub fn land(map: &mut Map, layout: &Layout, sheet: &mut Sheet) {
    let s = layout.scale;
    let h = (s / 2).cut();
    for ((cx, cy), v) in layout.all() {
        if v == SEA {
            continue;
        }
        let (x, y) = layout.corner((cx, cy));
        let mut grass = |sheet: &mut Sheet, from: Cell, to: Cell| blob(map, sheet, from, to, ground::GRASS, true);
        let end = |c: i32| (Real::from(c) + s).cut();
        // where four cells meet
        if [(1, 0), (0, 1), (1, 1)].iter().all(|d| layout.get((cx + d.0, cy + d.1)) != SEA) {
            let beyond = |c: i32| (Real::from(c) + s + h).cut();
            grass(sheet, (x + h, y + h), (beyond(x), beyond(y)));
        }
        // one at every corner of the cell, each somewhere along a diagonal
        let far = |c: i32, r: i32| (Real::from(c) + s * (Real::from(3) / 2) - r).cut();
        let r = sheet.chance.below(h);
        grass(sheet, (x + r - h, y + r - h), (x + r + h, y + r + h));
        let r = sheet.chance.below(h);
        grass(sheet, (x + r - h, y + h - r), (x + r + h, far(y, r)));
        let r = sheet.chance.below(h);
        grass(sheet, (x + h - r, y + r - h), (far(x, r), y + r + h));
        let r = sheet.chance.below(h);
        grass(sheet, (x + h - r, y + h - r), (far(x, r), far(y, r)));
        grass(sheet, (x, y), (end(x), end(y)));
    }
}

/// Mountains grow from the outline to the middle.
struct Slope<'a>(&'a mut Map);

impl Paint for Slope<'_> {
    fn outline(&mut self, i: usize) {
        let g = &mut self.0.ground[i];
        if matches!(*g, ground::GRASS | ground::SEA) {
            *g = ground::GRASS;
            self.0.height[i] = self.0.height[i].wrapping_add(5);
        }
    }
}

/// Mountains higher than this have snow.
pub fn snow_line(map: &Map) -> i32 {
    map.size / 15 + 80
}

pub fn mountains(map: &mut Map, layout: &Layout, sheet: &mut Sheet) {
    let s = layout.scale;
    let h = (s / 2).cut();
    let n = layout.n;
    // (the original takes the last cell of the row above for a neighbour)
    let cell = |i: i32| layout.cells.get(i as usize).copied().unwrap_or(SEA);
    for ((cx, cy), v) in layout.all() {
        if v != MOUNTAIN {
            continue;
        }
        let i = cy * n + cx;
        let wide = |yes: bool| if yes { h } else { 1 };
        let left = wide(i - 1 > 0 && matches!(cell(i - 1), LAND | MOUNTAIN));
        let upper = wide(i - n > 0 && matches!(cell(i - n), LAND | MOUNTAIN));
        let right = wide(i + 1 < n * n && cell(i + 1) == MOUNTAIN);
        let lower = wide(i + n < n * n && cell(i + n) == MOUNTAIN);
        let (x, y) = layout.corner((cx, cy));
        let up = sheet.chance.below(upper);
        let aside = sheet.chance.below(left);
        let end = |c: i32, more: i32| (Real::from(c) + s + more).cut();
        if let Some(r) = sheet.rect((x - aside, y - up), (end(x, right), end(y, lower))) {
            sheet.outline(&r, &mut Slope(map));
            climb(map, sheet, r.middle());
        }
    }
}

/// Fills a mountain in a spiral, from the outline to the top.
fn climb(map: &mut Map, sheet: &mut Sheet, middle: Cell) {
    let to = |(x, y): Cell, k: usize| (x + WAYS[k].0, y + WAYS[k].1);
    let around = |c: Cell| (0..6).map(move |k| to(c, k));
    let mut at = middle;
    while at.1 > 0 && around(at).all(|c| sheet.mark(c) == 0) {
        at.1 -= 1;
    }
    let mut number = 1u16;
    let mut way = 0;
    // has the outline, or what is filled already, been seen from here?
    let mut seen = false;
    let mut before = (0, 0);
    let limit = 4 * map.ground.len();
    let mut looks = 0;
    for _ in 0..limit {
        if seen && sheet.mark(to(at, way)) == 0 {
            rise(map, sheet, at, &mut number);
            at = to(at, way);
            (way, seen, looks) = (0, false, 0);
            continue;
        }
        if looks < 7 {
            looks += 1;
            seen |= sheet.mark(to(at, way)) != 0;
            way = (way + 1) % 6;
            continue;
        }
        // nothing is left here: back to where something is
        rise(map, sheet, at, &mut number);
        while around(at).all(|c| sheet.mark(c) != 0) {
            let last = sheet.mark(at).wrapping_sub(1);
            if let Some(c) = around(at).filter(|c| sheet.mark(*c) == last).last() {
                before = c;
            }
            at = before;
            number = sheet.mark(at);
            if number == 1 {
                if seen && sheet.mark(to(at, way)) == 0 {
                    rise(map, sheet, at, &mut number);
                }
                return;
            }
            if number == 0 {
                return;
            }
        }
        looks = 0;
    }
}

/// A point of a mountain: a little higher than the lowest one beside it.
fn rise(map: &mut Map, sheet: &mut Sheet, at: Cell, number: &mut u16) {
    if let Some(i) = map.index(at) {
        let there = WAYS.iter().map(|d| (at.0 + d.0, at.1 + d.1)).filter(|c| sheet.mark(*c) != 0);
        let least = there.filter_map(|c| map.index(c)).map(|n| map.height[n]).min().unwrap_or(255);
        map.height[i] = if least >= 250 { least } else { least + 3 + sheet.chance.below(2) as u8 };
        map.ground[i] = if i32::from(map.height[i]) >= snow_line(map) { ground::SNOW } else { ground::ROCK };
    }
    sheet.set_mark(at, *number);
    *number = number.wrapping_add(1);
}

pub fn deserts(map: &mut Map, layout: &Layout, sheet: &mut Sheet) {
    let s = layout.scale;
    for (c, v) in layout.all() {
        let (x, y) = layout.corner(c);
        let from = |part: i32| ((Real::from(x) + s / part).cut(), (Real::from(y) + s / part).cut());
        let to = ((Real::from(x) + s).cut(), (Real::from(y) + s).cut());
        match v {
            DESERT => blob(map, sheet, from(4), to, ground::DESERT, false),
            LAND | WOOD if sheet.chance.below(6) == 5 => blob(map, sheet, from(2), to, ground::DRY, false),
            _ => {}
        }
    }
}

/// Points of the kind `a` beside one of the kind `b` become `c`. What has
/// changed counts at once.
pub fn border(map: &mut Map, a: u8, b: u8, c: u8) {
    let w = map.size as usize;
    for x in 1..w - 1 {
        for y in 1..w - 1 {
            let i = y * w + x;
            if map.ground[i] == a && [i + 1, i - 1, i - w, i + w, i + w + 1, i - w - 1].iter().any(|n| map.ground[*n] == b) {
                map.ground[i] = c;
            }
        }
    }
}

fn replace(map: &mut Map, a: u8, c: u8) {
    let w = map.size as usize;
    for y in 1..w - 1 {
        map.ground[y * w + 1..(y + 1) * w - 1].iter_mut().filter(|g| **g == a).for_each(|g| *g = c);
    }
}

/// The same as [`border`], but one to four points wide.
pub fn ragged(map: &mut Map, chance: &mut Chance, a: u8, b: u8, c: u8) {
    let w = map.size as isize;
    for x in 4..w - 4 {
        for y in 4..w - 4 {
            let i = y * w + x;
            if map.ground[i as usize] != a {
                continue;
            }
            let wide = 1 + chance.below(4) as isize;
            for n in [1, -1, -w, w, w + 1, -w - 1] {
                if map.ground[(i + n) as usize] == b {
                    for k in 0..wide {
                        let g = &mut map.ground[(i - k * n) as usize];
                        if *g == a {
                            *g = c;
                        }
                    }
                }
            }
        }
    }
}

/// How a border that is not a line is drawn: [`ragged`], or the same in all parts.
pub type Ragged<'a> = &'a mut dyn FnMut(&mut Map, u8, u8, u8);

pub fn borders(map: &mut Map, ragged: Ragged) {
    use ground::*;
    const FIRST: u8 = 255;
    const SECOND: u8 = 254;
    border(map, DESERT, SEA, GRASS);
    border(map, DESERT, ROCK, GRASS);
    border(map, DRY, SEA, GRASS);
    border(map, DRY, ROCK, GRASS);
    border(map, SEA, GRASS, FIRST);
    border(map, SEA, FIRST, SECOND);
    replace(map, FIRST, BEACH);
    replace(map, SECOND, BEACH);
    border(map, ROCK, GRASS, FOOT);
    border(map, ROCK, FOOT, NEAR_ROCK);
    border(map, SEA, BEACH, FIRST);
    ragged(map, SEA, FIRST, 1);
    for depth in 1..6 {
        ragged(map, SEA, depth, depth + 1);
    }
    replace(map, FIRST, SHORE);
}

/// Those that come after heights and mirrors.
pub fn late_borders(map: &mut Map, ragged: Ragged) {
    use ground::*;
    border(map, SNOW, ROCK, NEAR_SNOW);
    border(map, SNOW, NEAR_SNOW, EDGE_OF_SNOW);
    ragged(map, DRY, GRASS, NEAR_DRY);
    border(map, DESERT, GRASS, NEAR_DESERT);
    ragged(map, DESERT, NEAR_DESERT, EDGE_OF_DESERT);
}
