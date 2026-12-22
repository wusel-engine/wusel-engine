// SPDX-License-Identifier: GPL-3.0-or-later
//! Maps cut from paper: every map can be shown as sheets that lie on each
//! other, from the bottom of the sea to the snow on the mountains.
//!
//! ```
//! use wusel_skin_storybook::land::{Ground, Look, Soil, relief};
//! // a round island
//! let (w, h) = (64, 64);
//! let (mut height, mut soil) = (vec![0u8; w * h], vec![Soil::Sea as u8; w * h]);
//! for i in 0..w * h {
//!     let far = ((i % w) as f32 - 32.0).hypot((i / w) as f32 - 32.0);
//!     if far < 22.0 {
//!         height[i] = (200.0 - far * 8.0) as u8;
//!         soil[i] = if far < 6.0 { Soil::Rock } else { Soil::Grass } as u8;
//!     }
//! }
//! let ground = Ground::new(w, h, &height, &soil).unwrap();
//! let picture = relief(&ground, &Look::new(256, 192)).image;
//! assert_eq!((picture.w, picture.h), (256, 192));
//! ```

use crate::{
    color::*,
    cut::{Dice, blur},
};
use wusel_input::draw::Image;

/// What the ground is. Numbers that are not here count as grass.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Soil {
    /// Deep; without any other water the depth comes from the distance to
    /// the land.
    Sea = 0,
    Water = 1,
    Shallow = 2,
    Beach = 3,
    Grass = 4,
    Desert = 5,
    Rock = 6,
    Snow = 7,
    Swamp = 8,
    Lava = 9,
    /// The dark, poisoned land.
    Dark = 10,
    /// Not known yet: grey paper.
    Blank = 11,
    Jungle = 12,
    Forest = 13,
}

const fn c(v: u32) -> Rgb {
    [(v >> 16) as u8, (v >> 8) as u8, v as u8]
}

/// The sheets of each soil from low to high.
const SHEETS: [&[Rgb]; 14] = [
    &GRASS,
    &GRASS,
    &GRASS,
    &[SAND, c(0xf2dfae), SAND],
    &GRASS,
    &[DESERT[0], c(0xefc777), DESERT[1], c(0xc98336)],
    &[ROCK[0], ROCK[1], ROCK[0], ROCK[1]],
    &[SNOW[1], SNOW[0], SNOW[1], SNOW[0]],
    &[c(0x7b7a45), c(0x6a6a3e)],
    &[c(0x5c2a26), CORAL],
    &[c(0x4a3a55), PLUM[0], PLUM[1], PLUM[0]],
    &[c(0xb9b3a2), c(0xd2ccbb), c(0xdcd7c8), c(0xd2ccbb)],
    &[c(0x6f9a3c), c(0x4f8440), c(0x3a6f3c), c(0x2f5b3c)],
    &[c(0x7f9f4a), c(0x5c8440), c(0x446f38), c(0x335d35)],
];

fn sheets(soil: u8) -> &'static [Rgb] {
    SHEETS.get(soil as usize).copied().unwrap_or(&GRASS)
}

/// Has a beach where it meets the water.
fn beach(soil: u8) -> bool {
    soil == 4 || soil > 11
}

/// Heights where a new sheet begins: three of water, the beach, the land.
const LEVELS: [f32; 8] = [0.0, 0.75, 1.7, 2.8, 3.8, 5.1, 6.2, 7.3];

/// No map.
const NOTHING: f32 = -9.0;

/// Larger maps are taken in steps.
const MOST: usize = 512;

/// A small picture of a map.
#[derive(Clone, Copy)]
pub struct Ground<'a> {
    pub w: usize,
    pub h: usize,
    /// 0 to 255, only compared with each other.
    pub height: &'a [u8],
    /// [`Soil`] of each place.
    pub soil: &'a [u8],
    /// Every row lies this much of a cell further to the left than the one
    /// above it (maps made of triangles: 0.5).
    pub shear: f32,
    /// Height of a cell as a part of its width.
    pub squeeze: f32,
}

impl<'a> Ground<'a> {
    /// `None`: the sizes do not fit together, or there is nothing.
    pub fn new(w: usize, h: usize, height: &'a [u8], soil: &'a [u8]) -> Option<Ground<'a>> {
        let n = w.checked_mul(h)?;
        (w > 1 && h > 1 && height.len() == n && soil.len() == n).then_some(Ground { w, h, height, soil, shear: 0.0, squeeze: 1.0 })
    }

    /// Of a map made of triangles, whose rows are shifted by half a cell.
    pub fn sheared(self) -> Ground<'a> {
        Ground { shear: 0.5, squeeze: 0.88, ..self }
    }
}

/// What the picture shall be like.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub w: usize,
    pub h: usize,
    /// Size of shadows and edges: 1 for a large map, 0.6 for a small one.
    pub depth: f32,
    /// Show all of the map, else what is not sea.
    pub all: bool,
    /// Fill the picture, else show everything.
    pub cover: bool,
    /// The sea goes on where the map ends, else there is nothing.
    pub sea: bool,
}

impl Look {
    /// The land in the middle of the sea.
    pub fn new(w: usize, h: usize) -> Look {
        Look { w, h, depth: (w.max(h) as f32 / 500.0).clamp(0.6, 2.0), all: false, cover: false, sea: true }
    }
}

pub struct Relief {
    pub image: Image,
    /// From a place on the map (0 to 1) to one on the picture (0 to 1).
    at: [f32; 6],
}

impl Relief {
    /// Where a place of the map is on the picture, both 0 to 1: for start
    /// places and marks.
    pub fn place(&self, x: f32, y: f32) -> (f32, f32) {
        let a = &self.at;
        (a[0] + a[1] * x + a[2] * y, a[3] + a[4] * x + a[5] * y)
    }
}

fn soften(a: &mut [f32], w: usize, h: usize, r: usize) {
    if r == 0 {
        return;
    }
    let r = r.min(w - 1).min(h - 1);
    // sums of what is around: the same time for every radius
    let mut b = vec![0.0; a.len()];
    for (from, to) in a.chunks_exact(w).zip(b.chunks_exact_mut(w)) {
        let mut s: f32 = from[..r].iter().sum();
        for x in 0..w {
            s += if x + r < w { from[x + r] } else { 0.0 };
            to[x] = s / ((x + r).min(w - 1) + 1 - x.saturating_sub(r)) as f32;
            s -= if x >= r { from[x - r] } else { 0.0 };
        }
    }
    let mut s = vec![0.0f32; w];
    for y in 0..r {
        s.iter_mut().zip(&b[y * w..]).for_each(|(s, v)| *s += v);
    }
    for y in 0..h {
        if y + r < h {
            s.iter_mut().zip(&b[(y + r) * w..]).for_each(|(s, v)| *s += v);
        }
        let n = 1.0 / ((y + r).min(h - 1) + 1 - y.saturating_sub(r)) as f32;
        a[y * w..(y + 1) * w].iter_mut().zip(&s).for_each(|(a, s)| *a = s * n);
        if y >= r {
            s.iter_mut().zip(&b[(y - r) * w..]).for_each(|(s, v)| *s -= v);
        }
    }
}

/// How high every place lies in sheets.
fn elevation(soil: &[u8], height: &[u8], w: usize, h: usize, fine: usize) -> Vec<f32> {
    let mut many = [0u32; 256];
    let mut land = 0;
    for (s, h) in soil.iter().zip(height) {
        if *s > 2 {
            many[*h as usize] += 1;
            land += 1;
        }
    }
    // a few very high or low places must not flatten all others
    let at = |part: f32| {
        let mut n = (land as f32 * part) as i64;
        for (h, m) in many.iter().enumerate() {
            n -= *m as i64;
            if n < 0 {
                return h as f32;
            }
        }
        0.0
    };
    let (lo, hi) = (at(0.25), at(0.985));
    let depths = soil.iter().any(|s| *s == 1 || *s == 2);
    let mut e: Vec<f32> = soil
        .iter()
        .zip(height)
        .map(|(s, h)| match s {
            0 => 0.3,
            1 => 1.2,
            2 => 2.2,
            3 => 3.4,
            _ => 4.2 + ((*h as f32 - lo) / (hi - lo).max(8.0)).clamp(0.0, 1.1) * 4.2,
        })
        .collect();
    if !depths {
        // water without depths: shallow near the land
        let mut near = vec![9u8; soil.len()];
        let mut edge: Vec<usize> = (0..soil.len()).filter(|i| soil[*i] > 2).collect();
        edge.iter().for_each(|i| near[*i] = 0);
        for step in 1..=5u8 {
            let mut next = Vec::new();
            for i in edge {
                let (x, y) = (i % w, i / w);
                let around = [(x > 0, i.wrapping_sub(1)), (x + 1 < w, i + 1), (y > 0, i.wrapping_sub(w)), (y + 1 < h, i + w)];
                for (_, n) in around.into_iter().filter(|a| a.0) {
                    if near[n] > step {
                        near[n] = step;
                        next.push(n);
                    }
                }
            }
            edge = next;
        }
        for (e, n) in e.iter_mut().zip(near) {
            *e = [*e, 2.3, 2.0, 1.4, 1.1, 0.9, 0.3, 0.3, 0.3, 0.3][n as usize];
        }
    }
    let mut hills: Vec<f32> = e.iter().map(|e| (e - 4.2).max(0.0)).collect();
    (0..2).for_each(|_| soften(&mut hills, w, h, fine + 1));
    for (e, hill) in e.iter_mut().zip(hills) {
        if *e >= 4.2 {
            *e = 4.2 + hill;
        }
    }
    (0..2).for_each(|_| soften(&mut e, w, h, fine));
    e
}

/// The ground at a place: the solid one with the largest part of what is
/// around, the one next to it, and how much of that is in a pixel (255: all).
/// Round weights, so that the squares of the map cannot be seen. `z`: pixels
/// per square.
fn around(soil: &[u8], w: usize, h: usize, (x, y): (f32, f32), z: f32) -> [u8; 3] {
    let (xi, yi) = (((x + 0.5) as usize).min(w - 1), ((y + 0.5) as usize).min(h - 1));
    let xs = [xi.saturating_sub(1), xi, (xi + 1).min(w - 1)];
    let ys = [yi.saturating_sub(1) * w, yi * w, (yi + 1).min(h - 1) * w];
    let here = soil[yi * w + xi];
    if ys.iter().all(|y| xs.iter().all(|x| soil[y + x] == here)) {
        return [here, here, 0];
    }
    let weights = |t: f32| [0.5 * (0.5 - t) * (0.5 - t), 0.75 - t * t, 0.5 * (0.5 + t) * (0.5 + t)];
    let (wx, wy) = (weights(x - xi as f32), weights(y - yi as f32));
    // at most nine kinds, most often two
    let mut parts = [(0u8, 0f32); 9];
    let mut n = 0;
    for (y, wy) in ys.iter().zip(wy) {
        for (x, wx) in xs.iter().zip(wx) {
            let s = soil[y + x];
            // the shore is where the land ends, not where the ground changes
            if s < 3 {
                continue;
            }
            let i = parts[..n].iter().position(|p| p.0 == s).unwrap_or_else(|| {
                parts[n].0 = s;
                n += 1;
                n - 1
            });
            parts[i].1 += wx * wy;
        }
    }
    let Some(first) = (0..n).max_by(|a, b| parts[*a].1.total_cmp(&parts[*b].1)) else { return [here, here, 0] };
    let second = (0..n).filter(|i| *i != first).max_by(|a, b| parts[*a].1.total_cmp(&parts[*b].1));
    let Some(second) = second else { return [parts[first].0, parts[first].0, 0] };
    let mix = (0.5 - (parts[first].1 - parts[second].1) * z * 0.6).max(0.0);
    [parts[first].0, parts[second].0, (mix * 255.0) as u8]
}

/// The paper picture of a map. Takes some 10 to 40 ms for 512 x 400 pixels;
/// meant for a thread of its own.
pub fn relief(g: &Ground, look: &Look) -> Relief {
    let (pw, ph) = (look.w.clamp(1, 4096), look.h.clamp(1, 4096));
    // every n-th place is enough for a picture
    let step = (g.w.max(g.h)).div_ceil(MOST);
    let (w, h) = ((g.w / step).max(2), (g.h / step).max(2));
    let pick = |from: &[u8]| -> Vec<u8> { (0..w * h).map(|i| from[(i / w * step).min(g.h - 1) * g.w + (i % w * step).min(g.w - 1)]).collect() };
    let (soil, height) = (pick(g.soil), pick(g.height));
    let (shear, squeeze) = (g.shear.clamp(0.0, 1.0), g.squeeze.clamp(0.2, 2.0));
    let (all_w, all_h) = (w as f32 + h as f32 * shear, h as f32 * squeeze);
    let mut part = (0.0, all_w, 0.0, all_h);
    if !look.all {
        let mut b = (f32::MAX, f32::MIN, f32::MAX, f32::MIN);
        for (i, _) in soil.iter().enumerate().filter(|s| *s.1 > 2) {
            let (x, y) = ((i % w) as f32 + (h - i / w) as f32 * shear, (i / w) as f32 * squeeze);
            b = (b.0.min(x), b.1.max(x), b.2.min(y), b.3.max(y));
        }
        if b.0 < b.1 && b.2 < b.3 {
            let (mx, my) = ((b.1 - b.0) * 0.05 + 1.0, (b.3 - b.2) * 0.05 + 1.0);
            part = (b.0 - mx, b.1 + mx, b.2 - my, b.3 + my);
        }
    }
    let (kx, ky) = (pw as f32 / (part.1 - part.0), ph as f32 / (part.3 - part.2));
    let z = if look.cover { kx.max(ky) } else { kx.min(ky) };
    let (ox, oy) = (pw as f32 / 2.0 - (part.0 + part.1) / 2.0 * z, ph as f32 / 2.0 - (part.2 + part.3) / 2.0 * z);

    let fine = (2.2 / z).round().clamp(1.0, 6.0) as usize;
    let e = elevation(&soil, &height, w, h, fine);
    let mut land = vec![if look.sea { 0.3 } else { NOTHING }; pw * ph];
    let mut kind = vec![[0u8; 3]; pw * ph];
    for y in 0..ph {
        let my = (y as f32 + 0.5 - oy) / z / squeeze;
        if my < 0.0 || my >= (h - 1) as f32 {
            continue;
        }
        let (yi, fy) = (my as usize, my.fract());
        let shift = (h as f32 - my) * shear;
        for x in 0..pw {
            let mx = (x as f32 + 0.5 - ox) / z - shift;
            if mx < 0.0 || mx >= (w - 1) as f32 {
                continue;
            }
            let (xi, fx) = (mx as usize, mx.fract());
            let i = yi * w + xi;
            let (a, b) = (e[i] + (e[i + 1] - e[i]) * fx, e[i + w] + (e[i + w + 1] - e[i + w]) * fx);
            land[y * pw + x] = a + (b - a) * fy;
            kind[y * pw + x] = around(&soil, w, h, (mx, my), z);
        }
    }
    let px = layers(&land, &kind, pw, ph, look.depth);
    let mut rgba = Vec::with_capacity(px.len() * 4);
    px.iter().for_each(|p| rgba.extend_from_slice(p));
    let (sx, sy) = (g.w as f32 / step as f32, g.h as f32 / step as f32);
    let (pw_, ph_) = (pw as f32, ph as f32);
    let at = [(ox + h as f32 * shear * z) / pw_, sx * z / pw_, -sy * shear * z / pw_, oy / ph_, 0.0, sy * squeeze * z / ph_];
    Relief { image: Image { w: pw as u32, h: ph as u32, rgba }, at }
}

/// The colour of the n-th sheet from below.
fn sheet(n: usize, soil: u8) -> Rgb {
    let sand = beach(soil);
    match n {
        0 => SEA[0],
        1 => SEA[1],
        2 => SEA[3],
        3 if sand => SAND,
        _ => {
            let s = sheets(soil);
            s[(n - 3 - sand as usize).min(s.len() - 1)]
        }
    }
}

/// Sheets on each other from a field of heights: each has a shadow on those
/// below it and a lit edge. `kind`: the ground, a second one and its part.
/// `k`: size of shadows and edges.
pub(crate) fn layers(land: &[f32], kind: &[[u8; 3]], w: usize, h: usize, k: f32) -> Vec<[u8; 4]> {
    let mut out = vec![[0u8; 4]; w * h];
    let top = land.iter().fold(NOTHING, |a, b| a.max(*b));
    let count = LEVELS.iter().take_while(|l| top >= **l - 0.5).count();
    if count == 0 {
        return out;
    }
    // how steep it is where a sheet ends decides how sharp its edge is
    let mut sharp = vec![0f32; w * h];
    for y in 0..h {
        let row = &land[y * w..(y + 1) * w];
        let below = if y + 1 < h { &land[(y + 1) * w..(y + 2) * w] } else { row };
        for x in 0..w {
            let v = row[x];
            let d = |o: f32| if o < -5.0 { 0.0 } else { o - v };
            let (r, b) = (d(row[(x + 1).min(w - 1)]), d(below[x]));
            sharp[y * w + x] = 1.0 / (r * r + b * b).sqrt().max(0.012);
        }
    }
    // what each sheet covers, and its soft shadow, made at half size
    let (sw, sh) = (w / 2 + 1, h / 2 + 1);
    let mut masks = vec![0u8; w * h * count];
    let mut softs = vec![0u8; sw * sh * count];
    for (n, (mask, soft)) in masks.chunks_exact_mut(w * h).zip(softs.chunks_exact_mut(sw * sh)).enumerate() {
        if n == 0 {
            mask.iter_mut().zip(land).for_each(|(m, v)| *m = if *v < -5.0 { 0 } else { 255 });
            continue;
        }
        let level = LEVELS[n];
        for ((m, v), s) in mask.iter_mut().zip(land).zip(&sharp) {
            *m = (((v - level) * s + 0.5).clamp(0.0, 1.0) * 255.0) as u8;
        }
        for y in 0..sh {
            let (a, b) = ((2 * y).min(h - 1) * w, (2 * y + 1).min(h - 1) * w);
            for (x, s) in soft[y * sw..(y + 1) * sw].iter_mut().enumerate() {
                let (c, d) = ((2 * x).min(w - 1), (2 * x + 1).min(w - 1));
                *s = ((mask[a + c] as u32 + mask[a + d] as u32 + mask[b + c] as u32 + mask[b + d] as u32) / 4) as u8;
            }
        }
        blur(soft, sw, sh, 2.25 * k);
    }
    // paper is not even
    let mut dice = Dice::new(9);
    let grain: Vec<i32> = (0..64 * 64).map(|_| ((dice.roll() - 0.5) * 13.0) as i32).collect();
    let far = |by: f32| (by * k).round() as usize;
    let (dx, dy) = (far(3.4) / 2, far(5.0) / 2);
    let (cx, cy) = (far(1.0).max(1), far(1.4).max(1));
    let (ex, ey) = (far(1.1).max(1), far(1.3).max(1));
    for y in 0..h {
        let soft_row = (y / 2).saturating_sub(dy) * sw;
        let (near_row, lit_row) = (y.saturating_sub(cy) * w, y.saturating_sub(ey) * w);
        for x in 0..w {
            let i = y * w + x;
            // a sheet covers no more than the one below it: begin with the
            // highest that hides all others
            let Some(first) = (0..count).rev().find(|n| masks[n * w * h + i] == 255) else { continue };
            let [soil, other, part] = kind[i];
            let mut px = [0u32; 3];
            for n in first..count {
                let mask = &masks[n * w * h..(n + 1) * w * h];
                let a = mask[i] as u32;
                if n > first {
                    // its shadow falls on what is there already
                    let s = softs[n * sw * sh + soft_row + (x / 2).saturating_sub(dx)] as u32;
                    let t = mask[near_row + x.saturating_sub(cx)] as u32;
                    if a + s + t == 0 {
                        break;
                    }
                    let dark = (255 - s * 87 / 256) * (255 - t * 90 / 256) / 255;
                    for (c, shade) in px.iter_mut().zip([6u32, 14, 20]) {
                        *c = (*c * dark + shade * (255 - dark)) / 255;
                    }
                }
                if a == 0 {
                    continue;
                }
                let mut color = sheet(n, soil);
                if part > 0 && n > 2 {
                    for (c, o) in color.iter_mut().zip(sheet(n, other)) {
                        *c = ((*c as u32 * (255 - part as u32) + o as u32 * part as u32) / 255) as u8;
                    }
                }
                let grit = grain[(y & 63) * 64 + (x & 63)] + n as i32 % 3 - 1;
                let lit = if n == 0 { 0 } else { a * (255 - mask[lit_row + x.saturating_sub(ex)] as u32) / 255 * 102 / 255 };
                for (p, c) in px.iter_mut().zip(color) {
                    let c = (c as i32 + c as i32 * grit / 256).clamp(0, 255) as u32;
                    let c = c + (255 - c) * lit / 255;
                    *p = (c * a + *p * (255 - a)) / 255;
                }
            }
            out[i] = [px[0] as u8, px[1] as u8, px[2] as u8, 255];
        }
    }
    out
}

/// Smooth hills without any order, about -1 to 1.
pub(crate) struct Noise(Vec<f32>);

impl Noise {
    pub fn new(seed: u32) -> Noise {
        let mut d = Dice::new(seed);
        Noise((0..256 * 256).map(|_| d.roll()).collect())
    }

    /// `round`: it begins again after so many steps down; 0: never.
    fn one(&self, x: f32, y: f32, round: i32) -> f32 {
        let (xf, yf) = (x.floor(), y.floor());
        let (a, b) = (x - xf, y - yf);
        let (u, v) = (a * a * (3.0 - 2.0 * a), b * b * (3.0 - 2.0 * b));
        let (xi, yi) = (xf as i32, yf as i32);
        let row = |j: i32| if round > 0 { j.rem_euclid(round) } else { j };
        let g = |i: i32, j: i32| self.0[((row(j) & 255) * 256 + (i & 255)) as usize];
        let (t, l) = (g(xi, yi) + (g(xi + 1, yi) - g(xi, yi)) * u, g(xi, yi + 1) + (g(xi + 1, yi + 1) - g(xi, yi + 1)) * u);
        t + (l - t) * v
    }

    /// Finer and finer, `parts` times; the same again after `round` down.
    pub fn round(&self, mut x: f32, mut y: f32, mut round: i32, parts: u32) -> f32 {
        let (mut s, mut a) = (0.0, 0.5);
        for _ in 0..parts {
            s += a * (self.one(x, y, round) - 0.5);
            (x, y, a, round) = (x * 2.0 + 17.0, y * 2.0, a * 0.5, round * 2);
        }
        s * 2.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn island(w: usize, h: usize) -> (Vec<u8>, Vec<u8>) {
        let mut height = vec![0; w * h];
        let mut soil = vec![0; w * h];
        for i in 0..w * h {
            let far = ((i % w) as f32 / w as f32 - 0.5).hypot((i / w) as f32 / h as f32 - 0.5);
            if far < 0.3 {
                height[i] = (240.0 - far * 700.0) as u8;
                soil[i] = 4;
            }
        }
        (height, soil)
    }

    #[test]
    fn places_stay_where_they_are() {
        let (height, soil) = island(80, 60);
        let g = Ground::new(80, 60, &height, &soil).unwrap();
        for (g, all) in [(g, true), (g, false), (g.sheared(), true), (g.sheared(), false)] {
            let r = relief(&g, &Look { all, ..Look::new(300, 200) });
            let (x, y) = r.place(0.5, 0.5);
            let i = ((y * 200.0) as usize * 300 + (x * 300.0) as usize) * 4;
            let c = &r.image.rgba[i..i + 4];
            // the middle of the island is its highest part
            assert!(c[1] > c[2] && c[3] == 255, "{c:?} at {x} {y}");
        }
    }

    #[test]
    fn odd_sizes_are_refused_or_drawn() {
        assert!(Ground::new(4, 4, &[0; 15], &[0; 16]).is_none());
        assert!(Ground::new(1, 4, &[0; 4], &[0; 4]).is_none());
        assert!(Ground::new(usize::MAX, 2, &[], &[]).is_none());
        for (w, h) in [(2, 2), (3, 200), (900, 5)] {
            for soil in [0u8, 1, 4, 11, 255] {
                let g = Ground::new(w, h, &vec![9; w * h], &vec![soil; w * h]).map(|g| relief(&g, &Look::new(60, 50)).image.rgba.len());
                assert_eq!(g, Some(60 * 50 * 4));
            }
        }
    }
}
