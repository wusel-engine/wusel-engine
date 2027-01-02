// SPDX-License-Identifier: GPL-3.0-or-later

//! What our own menus for the games are made of: wood, stone, marble and paper, computed and not
//! taken from anywhere, and plates of it with a rim. Every piece goes on in itself, so nothing of it is
//! ever stretched.

use crate::calm::{self, Calm};
use wusel_input::draw::Image;

/// Red, green, blue, 0 to 255.
pub type Hue = [f32; 3];

/// How many pixels a piece goes on for until it begins again.
const N: usize = 256;
/// So much of a plate at each side is its rim, in pixels.
pub const EDGE: u32 = 26;
/// Units per pixel of a plate.
pub const SCALE: f32 = 2.0 / 3.0;

pub enum Made {
    /// In boards lying one above the other; 0: one piece.
    Wood(usize),
    /// How rough it is.
    Stone(f32),
    /// With veins of this colour.
    Marble(Hue),
}

/// A piece that goes on in itself in both directions.
pub struct Stuff {
    w: usize,
    h: usize,
    all: Vec<Hue>,
}

fn dice(x: usize, y: usize, seed: u32) -> f32 {
    let mut v = (x as u32).wrapping_mul(0x9e37_79b9) ^ (y as u32).wrapping_mul(0x85eb_ca6b) ^ seed.wrapping_mul(0xc2b2_ae35);
    for _ in 0..2 {
        v = (v ^ (v >> 15)).wrapping_mul(0x2c1b_3c6d);
        v = (v ^ (v >> 12)).wrapping_mul(0x297a_2d39);
    }
    ((v ^ (v >> 15)) >> 8) as f32 / 16_777_216.0
}

/// Clouds with so many of them across and down, each time half as large and half as strong.
fn clouds((across, down): (usize, usize), seed: u32, times: usize) -> Vec<f32> {
    let mut out = vec![0.0; N * N];
    let (mut strong, mut all) = (1.0, 0.0);
    for t in 0..times {
        let (w, h) = (across << t, down << t);
        let ease = |v: f32| v * v * (3.0 - 2.0 * v);
        for y in 0..N {
            let v = (y * h) as f32 / N as f32;
            let (j, v) = (v as usize, ease(v.fract()));
            for x in 0..N {
                let u = (x * w) as f32 / N as f32;
                let (i, u) = (u as usize, ease(u.fract()));
                let at = |i: usize, j: usize| dice(i % w, j % h, seed + t as u32);
                let above = at(i, j) * (1.0 - u) + at(i + 1, j) * u;
                let below = at(i, j + 1) * (1.0 - u) + at(i + 1, j + 1) * u;
                out[y * N + x] += strong * (above * (1.0 - v) + below * v);
            }
        }
        all += strong;
        strong *= 0.5;
    }
    out.iter_mut().for_each(|v| *v /= all);
    out
}

/// How much lighter it is where it faces the light, which comes from the upper left.
fn relief(high: &[f32], strong: f32) -> Vec<f32> {
    let at = |x: usize, y: usize| high[(y % N) * N + x % N];
    (0..N * N).map(|i| (at(i % N, i / N) - at(i % N + N - 2, i / N + N - 2)) * strong).collect()
}

pub fn mix(a: Hue, b: Hue, t: f32) -> Hue {
    let t = t.clamp(0.0, 1.0);
    [0, 1, 2].map(|c| a[c] + (b[c] - a[c]) * t)
}

fn times(a: Hue, by: f32) -> Hue {
    a.map(|v| v * by)
}

impl Stuff {
    /// Between these two colours.
    pub fn new(kind: &Made, dark: Hue, light: Hue, seed: u32) -> Stuff {
        let (mut high, mut lit) = match kind {
            Made::Wood(_) => {
                let (warp, grain) = (clouds((3, 6), seed, 3), clouds((3, 40), seed + 9, 3));
                let ring = |i: usize| 0.5 + 0.5 * (((i / N) as f32 / N as f32 * 11.0 + warp[i] * 2.2) * std::f32::consts::TAU).sin();
                let high = (0..N * N).map(|i| 0.5 * grain[i] + 0.2 * ring(i) + 0.3 * warp[i]).collect();
                (high, relief(&grain, 0.9))
            }
            Made::Stone(rough) => {
                let (large, fine) = (clouds((4, 4), seed, 5), clouds((16, 16), seed + 9, 4));
                let high: Vec<f32> = large.iter().zip(&fine).map(|(a, b)| 0.6 * a + 0.4 * b).collect();
                let lit = relief(&high, *rough);
                (high, lit)
            }
            Made::Marble(_) => {
                let high = clouds((3, 3), seed, 5);
                let lit = relief(&high, 1.2);
                (high, lit)
            }
        };
        let (least, most) = high.iter().fold((f32::MAX, f32::MIN), |(a, b), v| (a.min(*v), b.max(*v)));
        high.iter_mut().for_each(|v| *v = (*v - least) / (most - least).max(1e-6));
        if let Made::Wood(boards @ 1..) = kind {
            let each = N as f32 / *boards as f32;
            for (i, l) in lit.iter_mut().enumerate() {
                let y = (i / N) as f32;
                let n = (y / each) as usize;
                let (above, below) = (y - n as f32 * each, (n + 1) as f32 * each - y);
                *l += (dice(n, 3, seed) - 0.5) * 0.2;
                *l += if above < 1.5 || below <= 1.5 { -0.5 } else if above < 3.5 { 0.14 } else { 0.0 };
            }
        }
        let mut out: Vec<Hue> = high.iter().zip(&lit).enumerate().map(|(i, (h, l))| times(mix(dark, light, *h), 1.0 + l + (dice(i % N, i / N, seed + 77) - 0.5) * 0.05)).collect();
        if let Made::Marble(vein) = kind {
            let (way, thick) = (clouds((2, 2), seed + 20, 5), clouds((5, 5), seed + 30, 3));
            for (i, c) in out.iter_mut().enumerate() {
                let near = 1.0 - (way[i] * 6.0 * std::f32::consts::PI).sin().abs() * 10.0;
                *c = mix(*c, *vein, near.max(0.0) * thick[i] * 0.6);
            }
        }
        Stuff { w: N, h: N, all: out }
    }

    /// The same as a ground for large pages: see [`calm`]. So wide and high.
    pub fn calm(&self, size: (u32, u32), how: Calm, seed: u32) -> Stuff {
        let rgba = self.all.iter().flat_map(|c| [c[0] as u8, c[1] as u8, c[2] as u8, 255]).collect();
        let i = calm::ground(&Image { w: self.w as u32, h: self.h as u32, rgba }, size, Calm { endless: true, ..how }, seed);
        let all = i.rgba.chunks_exact(4).map(|p| [f32::from(p[0]), f32::from(p[1]), f32::from(p[2])]).collect();
        Stuff { w: i.w as usize, h: i.h as usize, all }
    }
}

/// What goes around a plate.
#[derive(Clone, Copy)]
pub struct Rim {
    pub light: Hue,
    pub middle: Hue,
    pub dark: Hue,
    /// In pixels.
    pub wide: f32,
    pub round: f32,
    /// A nail in every corner.
    pub nails: bool,
}

/// How a plate is at the moment.
#[derive(Clone, Copy)]
pub struct Mood {
    pub bright: f32,
    /// Pressed, or cut in.
    pub sunk: bool,
}

pub const CALM: Mood = Mood { bright: 1.0, sunk: false };
pub const LIT: Mood = Mood { bright: 1.24, sunk: false };
pub const DOWN: Mood = Mood { bright: 0.82, sunk: true };

/// A plate whose inside goes on in itself: [`EDGE`] pixels around it are its rim.
pub fn plate(of: &Stuff, rim: &Rim, mood: Mood) -> Image {
    page(of, rim, mood, 0.0)
}

/// The same, and what lies between the rim and the inside is darker by `dusk` (0 to 1): there the
/// inside of a page is at its darkest.
pub fn page(of: &Stuff, rim: &Rim, mood: Mood, dusk: f32) -> Image {
    let side = EDGE as usize;
    let (w, h) = (of.w + 2 * side, of.h + 2 * side);
    let (all_w, all_h) = (w as f32, h as f32);
    let mut rgba = Vec::with_capacity(w * h * 4);
    let at = rim.wide + 9.0;
    for y in 0..h {
        for x in 0..w {
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            // how far inside it is, and which way out
            let (cx, cy) = ((rim.round - px).max(px - (all_w - rim.round)), (rim.round - py).max(py - (all_h - rim.round)));
            let (inside, out) = if cx > 0.0 && cy > 0.0 {
                let far = cx.hypot(cy);
                (rim.round - far, (cx / far * (px - all_w / 2.0).signum(), cy / far * (py - all_h / 2.0).signum()))
            } else {
                let (h, v) = (px.min(all_w - px), py.min(all_h - py));
                (h.min(v), if h < v { ((px - all_w / 2.0).signum(), 0.0) } else { (0.0, (py - all_h / 2.0).signum()) })
            };
            let faces = -(out.0 + out.1 * 1.3) / 1.64 * if mood.sunk { -1.0 } else { 1.0 };
            let metal = |s: f32| if s > 0.0 { mix(rim.middle, rim.light, s) } else { mix(rim.middle, rim.dark, -s * 0.8) };
            let deep = inside - 1.5;
            let mut c = match () {
                _ if deep < 0.0 => times(rim.dark, 0.6),
                _ if deep < rim.wide => times(metal(if deep < rim.wide * 0.55 { faces } else { -faces * 0.7 }), mood.bright.min(1.12)),
                _ if deep < rim.wide + 1.4 => times(rim.dark, 0.8),
                _ => {
                    let c = of.all[(y + of.h - side % of.h) % of.h * of.w + (x + of.w - side % of.w) % of.w];
                    let between = x < side || y < side || x >= w - side || y >= h - side;
                    let c = if between { times(c, 1.0 - dusk) } else { c };
                    let (above, below) = (py - rim.wide - 3.0, all_h - py - rim.wide - 3.0);
                    let edge = 0.26 * (-above / 4.5).exp() - 0.34 * (-below / 5.5).exp();
                    times(c, mood.bright * (1.0 + if mood.sunk { -1.6 * (edge.max(0.0)) } else { edge }))
                }
            };
            if rim.nails {
                let (h, v) = (px.min(all_w - px) - at, py.min(all_h - py) - at);
                let far = h.hypot(v);
                if far < 4.6 {
                    let (x, y) = (if px < all_w / 2.0 { h } else { -h }, if py < all_h / 2.0 { v } else { -v });
                    let nail = metal((-(x + y) / 4.6).clamp(-1.0, 1.0));
                    c = mix(nail, times(rim.dark, 0.7), far - 3.6);
                }
            }
            rgba.extend(c.map(|v| v.clamp(0.0, 255.0) as u8));
            rgba.push((inside.clamp(0.0, 1.0) * 255.0) as u8);
        }
    }
    Image { w: w as u32, h: h as u32, rgba }
}

/// A colour and how much of what lies below it is covered, 0 to 1.
pub type Glass = (Hue, f32);

/// A button that is easy to read: from one colour at its top to another at its bottom, a thin line of metal around it and
/// a nail in every corner (`nails`). It has the size of a small plate, and what is between its edges may be stretched.
pub fn button((top, bottom): (Glass, Glass), line: Glass, nails: bool) -> Image {
    const SIZE: usize = 96;
    /// The dark around it, and the metal.
    const DARK: f32 = 1.5;
    const METAL: f32 = DARK + 2.7;
    const ROUND: f32 = 6.0;
    let all = SIZE as f32;
    let mut rgba = Vec::with_capacity(SIZE * SIZE * 4);
    for i in 0..SIZE * SIZE {
        let (x, y) = ((i % SIZE) as f32 + 0.5, (i / SIZE) as f32 + 0.5);
        let (h, v) = (x.min(all - x), y.min(all - y));
        let inside = if h < ROUND && v < ROUND { ROUND - (ROUND - h).hypot(ROUND - v) } else { h.min(v) };
        let part = y / all;
        let ground = (mix(top.0, bottom.0, part), top.1 + (bottom.1 - top.1) * part);
        // (the light comes from above)
        let ground = if y > METAL && y < METAL + 1.6 && nails { (mix(ground.0, [255.0; 3], 0.22), ground.1) } else { ground };
        let over = |(a, af): Glass, (b, bf): Glass, t: f32| (mix(a, b, t), af + (bf - af) * t.clamp(0.0, 1.0));
        let mut c = over(([12.0, 7.0, 4.0], line.1), line, inside - DARK + 0.5);
        c = over(c, ground, inside - METAL + 0.5);
        if nails {
            let far = (h - 12.5).hypot(v - 12.5);
            let nail = (mix(line.0, [255.0; 3], if y < all / 2.0 && v < 12.0 || y > all / 2.0 && v > 13.0 { 0.25 } else { 0.0 }), 1.0);
            c = over(c, ([12.0, 7.0, 4.0], 1.0), (4.6 - far) * 0.6);
            c = over(c, nail, 3.8 - far);
        }
        rgba.extend(c.0.map(|v| v.clamp(0.0, 255.0) as u8));
        rgba.push((c.1 * inside.clamp(0.0, 1.0) * 255.0) as u8);
    }
    Image { w: SIZE as u32, h: SIZE as u32, rgba }
}

/// A page in a frame of dark wood with steel at its corners. What it stands on goes on in itself; between the frame and the
/// inside it is darker by `dusk` (0 to 1).
pub fn framed(of: &Stuff, dusk: f32) -> Image {
    /// How wide the wood is, and how far the steel goes along it.
    const WOOD: f32 = 11.0;
    const STEEL: f32 = 24.0;
    let side = EDGE as usize;
    let (w, h) = (of.w + 2 * side, of.h + 2 * side);
    let (all_w, all_h) = (w as f32, h as f32);
    let mut rgba = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        for x in 0..w {
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            let (h_in, v_in) = (px.min(all_w - px), py.min(all_h - py));
            let inside = h_in.min(v_in);
            let upper = if v_in <= h_in { py < all_h / 2.0 } else { px < all_w / 2.0 };
            // (the outer edge of the upper boards is in the light, and the inner one of the lower ones)
            let light = |at: f32, wide: f32| {
                let t = if upper { at / wide } else { 1.0 - at / wide };
                1.32 - 0.62 * t
            };
            let steel = h_in < STEEL && v_in < STEEL && inside < WOOD + 2.0;
            let c = match () {
                _ if inside < 1.2 => [10.0, 6.0, 4.0],
                _ if steel => {
                    let end = STEEL - h_in.max(v_in);
                    let c = times([116.0, 128.0, 140.0], light(inside, WOOD + 2.0) * (0.92 + 0.16 * dice(x, y, 5)));
                    let nail = (h_in - 6.8).hypot(v_in - 6.8);
                    match () {
                        _ if end < 1.4 || inside > WOOD + 0.8 => [22.0, 24.0, 28.0],
                        _ if nail < 2.6 => [186.0, 196.0, 204.0],
                        _ if nail < 3.8 => [40.0, 44.0, 50.0],
                        _ => c,
                    }
                }
                _ if inside < WOOD => {
                    // the grain goes along the board
                    let (along, across) = if v_in <= h_in { (x, y) } else { (y, x) };
                    let grain = 0.6 * dice(along / 23, across, 11) + 0.4 * dice(along / 7, across, 12);
                    times(mix([62.0, 36.0, 20.0], [112.0, 70.0, 40.0], grain), light(inside, WOOD))
                }
                _ if inside < WOOD + 1.6 => [10.0, 6.0, 4.0],
                _ => {
                    let c = of.all[(y + of.h - side % of.h) % of.h * of.w + (x + of.w - side % of.w) % of.w];
                    let between = x < side || y < side || x >= w - side || y >= h - side;
                    let near = ((inside - WOOD - 1.6) / 9.0).clamp(0.0, 1.0);
                    times(c, (if between { 1.0 - dusk } else { 1.0 }) * (0.62 + 0.38 * near))
                }
            };
            rgba.extend(c.map(|v| v.clamp(0.0, 255.0) as u8));
            rgba.push(255);
        }
    }
    Image { w: w as u32, h: h as u32, rgba }
}

/// What lies over the match behind a first page: dark below the entries at the left, and nothing of it at the right. As wide
/// as 16:9.
pub fn shade() -> Image {
    const W: usize = 960;
    const H: usize = 8;
    /// How dark it is where: parts of the width, and how much of the match is covered there.
    const AT: [(f32, f32); 5] = [(0.0, 0.88), (0.37, 0.83), (0.47, 0.5), (0.54, 0.24), (0.63, 0.0)];
    let line = (0..W).flat_map(|x| {
        let x = x as f32 / W as f32;
        let n = AT.iter().rposition(|a| a.0 <= x).unwrap_or(0);
        let covered = match AT.get(n + 1) {
            Some(b) => AT[n].1 + (b.1 - AT[n].1) * (x - AT[n].0) / (b.0 - AT[n].0),
            None => AT[n].1,
        };
        // (the card mixes light, not what the eye sees of it: a tenth of the light still looks like a third)
        let covered = 1.0 - (1.0 - covered).powf(2.2);
        [10, 12, 15, (covered * 255.0) as u8]
    });
    let line: Vec<u8> = line.collect();
    Image { w: W as u32, h: H as u32, rgba: line.repeat(H) }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How different two rows of colours are.
    fn step(a: impl Iterator<Item = Hue>, b: impl Iterator<Item = Hue>) -> f32 {
        let all: Vec<f32> = a.zip(b).map(|(a, b)| (0..3).map(|c| (a[c] - b[c]).abs()).sum()).collect();
        all.iter().sum::<f32>() / all.len() as f32
    }

    #[test]
    fn it_goes_on_in_itself() {
        for kind in [Made::Wood(0), Made::Stone(2.0), Made::Marble([200.0; 3])] {
            let s = Stuff::new(&kind, [40.0; 3], [160.0; 3], 5).all;
            let line = |x: usize| s.iter().skip(x).step_by(N).copied();
            let inside = (1..N).map(|x| step(line(x - 1), line(x))).fold(0.0, f32::max);
            assert!(step(line(N - 1), line(0)) <= inside * 1.3, "from right to left");
            let row = |y: usize| s[y * N..][..N].iter().copied();
            let inside = (1..N).map(|y| step(row(y - 1), row(y))).fold(0.0, f32::max);
            assert!(step(row(N - 1), row(0)) <= inside * 1.3, "from below to above");
        }
    }

    #[test]
    fn a_plate_has_a_rim_and_round_corners() {
        let of = Stuff::new(&Made::Stone(2.0), [40.0; 3], [60.0; 3], 5);
        let rim = Rim { light: [250.0; 3], middle: [150.0; 3], dark: [20.0; 3], wide: 5.0, round: 12.0, nails: false };
        let p = plate(&of, &rim, CALM);
        let at = |x: u32, y: u32| p.rgba[((y * p.w + x) * 4) as usize..][..4].to_vec();
        assert_eq!(at(0, 0)[3], 0);
        assert_eq!(at(p.w / 2, 0)[3], 127);
        // the light comes from above
        assert!(at(p.w / 2, 3)[0] > 200 && at(p.w / 2, p.h - 4)[0] < 100);
        assert!((30..80).contains(&at(p.w / 2, p.h / 2)[0]));
    }

    #[test]
    fn a_page_is_darkest_at_its_rim() {
        let of = Stuff::new(&Made::Stone(2.0), [90.0; 3], [110.0; 3], 5).calm((300, 200), Calm { endless: true, seen: 0.5, bright: 1.0 }, 1);
        let rim = Rim { light: [250.0; 3], middle: [150.0; 3], dark: [20.0; 3], wide: 3.0, round: 6.0, nails: false };
        let (a, b) = (plate(&of, &rim, CALM), page(&of, &rim, CALM, 0.5));
        assert_eq!((b.w, b.h), (300 + 2 * EDGE, 200 + 2 * EDGE));
        let light = |i: &Image, x: u32, y: u32| f32::from(i.rgba[((y * i.w + x) * 4) as usize]);
        assert!((light(&b, EDGE - 3, 100) - light(&a, EDGE - 3, 100) / 2.0).abs() <= 1.0);
        assert_eq!(light(&b, EDGE, 100), light(&a, EDGE, 100));
        assert_eq!(light(&b, 1, 100), light(&a, 1, 100));
    }
}
