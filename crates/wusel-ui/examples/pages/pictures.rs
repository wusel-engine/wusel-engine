//! Pictures made by a few formulas, so that the example needs no files:
//! landscapes, wood, paper and frames.

use wusel_input::draw::Image;

type Rgb = [f32; 3];

fn hash(x: i32, y: i32, seed: u32) -> f32 {
    let mut h = seed ^ (x as u32).wrapping_mul(0x9e37_79b1) ^ (y as u32).wrapping_mul(0x85eb_ca77);
    h = (h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d);
    h = (h ^ (h >> 12)).wrapping_mul(0x297a_2d39);
    ((h ^ (h >> 15)) & 0xffff) as f32 / 65535.0
}

/// Soft hills between 0 and 1.
fn noise(x: f32, y: f32, seed: u32) -> f32 {
    let (ix, iy) = (x.floor(), y.floor());
    let s = |t: f32| t * t * (3.0 - 2.0 * t);
    let (fx, fy) = (s(x - ix), s(y - iy));
    let c = |a, b| hash(ix as i32 + a, iy as i32 + b, seed);
    let (top, low) = (c(0, 0) + (c(1, 0) - c(0, 0)) * fx, c(0, 1) + (c(1, 1) - c(0, 1)) * fx);
    top + (low - top) * fy
}

fn rough(x: f32, y: f32, seed: u32) -> f32 {
    noise(x, y, seed) * 0.55 + noise(x * 2.1, y * 2.1, seed + 1) * 0.3 + noise(x * 4.3, y * 4.3, seed + 2) * 0.15
}

fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let t = t.clamp(0.0, 1.0);
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

fn make(w: u32, h: u32, f: impl Fn(f32, f32) -> [f32; 4]) -> Image {
    let mut rgba = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            rgba.extend(f(x as f32 + 0.5, y as f32 + 0.5).map(|c| c.clamp(0.0, 255.0) as u8));
        }
    }
    Image { w, h, rgba }
}

fn solid(c: Rgb) -> [f32; 4] {
    [c[0], c[1], c[2], 255.0]
}

/// Hills in front of each other under an evening or morning sky.
pub fn land(w: u32, h: u32, seed: u32) -> Image {
    let sets: [[Rgb; 4]; 4] = [
        [[106.0, 160.0, 206.0], [246.0, 226.0, 186.0], [120.0, 156.0, 120.0], [38.0, 74.0, 40.0]],
        [[60.0, 72.0, 122.0], [240.0, 158.0, 110.0], [110.0, 92.0, 120.0], [36.0, 34.0, 54.0]],
        [[150.0, 186.0, 206.0], [240.0, 244.0, 246.0], [170.0, 192.0, 206.0], [70.0, 100.0, 124.0]],
        [[196.0, 160.0, 110.0], [250.0, 228.0, 170.0], [206.0, 156.0, 90.0], [120.0, 70.0, 34.0]],
    ];
    let c = sets[(seed % 4) as usize];
    let k = h as f32;
    make(w, h, |x, y| {
        let (u, v) = (x / k, y / k);
        let mut p = mix(c[0], c[1], v * 1.7);
        let sun = ((u - 1.1).hypot(v - 0.32) - 0.07) * k;
        p = mix([255.0, 246.0, 214.0], p, sun);
        for i in 0..5 {
            let d = i as f32 / 4.0;
            let top = 0.42 + d * 0.42 - rough(u * (1.4 + d * 1.2), i as f32 * 7.0, seed + 10 * i) * (0.34 - d * 0.16);
            let grain = noise(x * 0.35, y * 0.35, seed + 99) * 12.0 * d;
            let mut ground = mix(c[2], c[3], d + (v - top) * 0.5);
            ground = ground.map(|g| g - grain);
            p = mix(p, ground, (v - top) * k + 0.5);
        }
        solid(p)
    })
}

/// A table of planks.
pub fn wood(w: u32, h: u32) -> Image {
    make(w, h, |x, y| {
        let plank = (y / 90.0).floor();
        let inside = y - plank * 90.0;
        let grain = rough(x * 0.004 + plank * 13.0, y * 0.11, 5) * 0.8 + noise(x * 0.02, y * 0.6, 9) * 0.2;
        let mut c = mix([70.0, 42.0, 22.0], [122.0, 80.0, 44.0], grain + hash(0, plank as i32, 3) * 0.25);
        if inside < 3.0 {
            c = mix([24.0, 14.0, 8.0], c, inside / 3.0);
        }
        let far = ((x / w as f32 - 0.5).hypot(y / h as f32 - 0.5) * 1.5 - 0.25).clamp(0.0, 1.0);
        solid(mix(c, [18.0, 10.0, 6.0], far * 0.75))
    })
}

/// How far a point is inside a box with round corners.
fn inside(x: f32, y: f32, w: f32, h: f32, r: f32) -> f32 {
    let dx = (x - w / 2.0).abs() - w / 2.0 + r;
    let dy = (y - h / 2.0).abs() - h / 2.0 + r;
    r - dx.max(0.0).hypot(dy.max(0.0)) - dx.max(dy).min(0.0)
}

/// The pages of an open book, dark towards the fold and at the edges.
pub fn paper(w: u32, h: u32) -> Image {
    let (fw, fh) = (w as f32, h as f32);
    make(w, h, |x, y| {
        let ragged = rough(x * 0.05, y * 0.05, 21) * 6.0;
        let d = inside(x, y, fw, fh, 18.0) - ragged;
        let stain = rough(x * 0.006, y * 0.006, 31);
        let c = mix([244.0, 232.0, 204.0], [226.0, 206.0, 166.0], stain * 0.9);
        let c = mix([176.0, 142.0, 96.0], c, (d / 26.0).sqrt().min(1.0));
        let c = c.map(|v| v - noise(x * 0.7, y * 0.7, 41) * 5.0);
        [c[0], c[1], c[2], (d * 255.0).clamp(0.0, 255.0)]
    })
}

/// A piece of parchment with an inked line around it, 64 by 64.
pub fn slip(paper: Rgb, line: Rgb, thick: f32) -> Image {
    make(64, 64, |x, y| {
        let d = inside(x, y, 64.0, 64.0, 9.0) - 0.5;
        let grain = noise(x * 0.4, y * 0.4, 51) * 7.0;
        let light = (32.0 - y) * 0.16;
        let mut c = paper.map(|v| v - grain + light);
        // the ink does not run quite straight
        let at = 5.5 + noise(x * 0.13, y * 0.13, 61) * 1.2;
        let on = 1.0 - ((d - at).abs() - thick / 2.0).clamp(0.0, 1.0);
        c = mix(c, line, on * 0.85);
        c = mix(line.map(|v| v * 0.7), c, d / 2.0);
        [c[0], c[1], c[2], ((d + 0.5) * 255.0).clamp(0.0, 255.0)]
    })
}

/// A wax seal, for what moves in sliders and switches.
pub fn seal() -> Image {
    make(64, 64, |x, y| {
        let (dx, dy) = (x - 32.0, y - 32.0);
        let edge = 29.0 + (noise(dy.atan2(dx) * 3.0 + 9.0, 1.0, 71) - 0.5) * 4.0;
        let r = dx.hypot(dy);
        let bump = ((r - 20.0).abs() < 2.0) as i32 as f32 * 22.0;
        let light = (-dx - dy) * 0.9;
        let c = [176.0 + light - bump, 34.0 + light * 0.4 - bump, 26.0 + light * 0.4 - bump];
        [c[0], c[1], c[2], ((edge - r) * 255.0).clamp(0.0, 255.0)]
    })
}
