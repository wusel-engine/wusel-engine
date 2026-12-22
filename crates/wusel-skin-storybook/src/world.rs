// SPDX-License-Identifier: GPL-3.0-or-later
//! The painted map of the campaigns: land that can be repeated downwards
//! without a seam, and landmarks, each on its own kind of ground.

use crate::{
    color::*,
    cut::{Dice, Path, Point, Sheet},
    drawings::Drawings,
    land::{Noise, layers},
};
use wusel_input::draw::Image;

/// One page of the map in units: three places across and three down.
pub const PAGE: (f32, f32) = (810.0, 666.0);
/// Of a landmark's picture; its foot is in the middle, 40 above the lower
/// edge.
pub const MARK: (f32, f32) = (250.0, 190.0);
const FOOT: f32 = 40.0;

/// Where the landmarks of a page stand (their foot), in units.
pub fn place(right: bool, n: usize) -> Point {
    let x = if right { [146.0, 408.0, 668.0] } else { [140.0, 404.0, 662.0] };
    let y = if right { [[164.0, 182.0, 160.0], [166.0, 180.0, 164.0], [166.0, 176.0, 160.0]] } else { [[182.0, 164.0, 184.0], [178.0, 166.0, 186.0], [172.0, 164.0, 180.0]] };
    let (row, col) = (n / 3, n % 3);
    (x[col], row as f32 * PAGE.1 / 3.0 + y[row % 3][col])
}

/// One page of land.
pub fn page(d: &Drawings, right: bool, k: f32) -> Image {
    let noise = Noise::new(12);
    // the land is smooth: a coarse field is enough, the rest lies between
    let step = 3.0;
    let (w, h) = ((PAGE.0 * k) as usize, (PAGE.1 * k) as usize);
    let (cw, ch) = ((PAGE.0 / step) as usize + 2, (PAGE.1 / step) as usize);
    let side = if right { 53.0 } else { 0.0 };
    // land around every place, and bridges between some
    let mut blobs: Vec<(f32, f32, f32, f32)> = Vec::new();
    for n in 0..9 {
        let (x, y) = place(right, n);
        blobs.push((x, y - 18.0, 138.0, 84.0));
    }
    let links: &[(usize, usize)] = if right { &[(0, 1), (1, 2), (0, 3), (3, 4), (5, 2), (4, 5), (6, 7), (7, 8), (3, 6)] } else { &[(0, 1), (1, 2), (1, 4), (4, 5), (2, 5), (6, 7), (0, 3), (4, 7)] };
    for (a, b) in links {
        let (a, b) = (blobs[*a], blobs[*b]);
        for t in [0.3, 0.55, 0.8] {
            blobs.push((a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t, 84.0, 52.0));
        }
    }
    // the same once more above and below: the map goes on there
    let again: Vec<_> = blobs.iter().flat_map(|b| [(b.0, b.1 - PAGE.1, b.2, b.3), (b.0, b.1 + PAGE.1, b.2, b.3)]).filter(|b| b.1 > -200.0 && b.1 < PAGE.1 + 200.0).collect();
    blobs.extend(again);
    let mut land = vec![0f32; cw * ch];
    let mut wild = vec![0f32; cw * ch];
    for cy in 0..ch {
        for cx in 0..cw {
            let (x, y) = (cx as f32 * step, cy as f32 * PAGE.1 / ch as f32);
            let nx = noise.round(x / 133.0 + side, y * 5.0 / PAGE.1, 5, 4);
            let ny = noise.round(x / 133.0 + 40.0 + side, y * 5.0 / PAGE.1 + 9.0, 5, 4);
            let mut v = 0.0;
            for b in &blobs {
                let (dx, dy) = ((x - b.0 + nx * 46.0) / b.2, (y - b.1 + ny * 38.0) / b.3);
                let d = dx * dx + dy * dy;
                if d < 4.0 {
                    v += (-d * 1.5).exp();
                }
            }
            let v = v.min(1.25);
            let m = noise.round(x / 95.0 + 80.0 + side, y * 7.0 / PAGE.1 + 3.0, 7, 3);
            land[cy * cw + cx] = (1.15 + v * 3.0 + nx * 1.5 + ((v - 0.6) / 0.3).clamp(0.0, 1.0) * m.max(0.0) * 3.4).max(0.1);
            wild[cy * cw + cx] = noise.round(x / 190.0 + 20.0 + side, y * 3.0 / PAGE.1 + 7.0, 3, 3) - 0.13;
        }
    }
    // with a rim above and below, so that shadows and edges go on as well
    let rim = (24.0 * k) as usize;
    let all = h + 2 * rim;
    let (mut field, mut kind) = (vec![0f32; w * all], vec![[0u8; 3]; w * all]);
    for y in 0..all {
        let v = ((y + h - rim) % h) as f32 / h as f32 * ch as f32;
        let (yi, fy) = (v as usize % ch, v.fract());
        let two = |of: &'_ [f32], x: usize, fx: f32| {
            let (a, b) = (yi * cw + x, (yi + 1) % ch * cw + x);
            let (t, l) = (of[a] + (of[a + 1] - of[a]) * fx, of[b] + (of[b + 1] - of[b]) * fx);
            t + (l - t) * fy
        };
        for x in 0..w {
            let u = x as f32 / k / step;
            let (xi, fx) = (u as usize, u.fract());
            field[y * w + x] = two(&land, xi, fx);
            // dark woods and meadows, with a soft edge between them
            let wild = two(&wild, xi, fx);
            let part = ((0.5 - wild.abs() * 60.0 / k).max(0.0) * 255.0) as u8;
            kind[y * w + x] = if wild > 0.0 { [13, 4, part] } else { [4, 13, part] };
        }
    }
    let px = layers(&field, &kind, w, all, k);
    let mut s = Sheet::new(w as f32 / k, h as f32 / k, k);
    s.pixels_mut().copy_from_slice(&px[rim * w..(rim + h) * w]);
    drop(px);
    // trees where nobody stands
    let mut dice = Dice::new(77 + right as u32);
    let mut trees: Vec<(Point, u32, f32)> = Vec::new();
    for _ in 0..500 {
        let (x, y) = (dice.between(20.0, PAGE.0 - 20.0), dice.between(46.0, PAGE.1 - 8.0));
        let i = (y / PAGE.1 * ch as f32) as usize * cw + (x / step) as usize;
        let taken = (0..9).map(|n| place(right, n)).any(|p| (p.0 - x).abs() < 104.0 && y > p.1 - 40.0 && y < p.1 + 84.0 || (p.0 - x).abs() < 80.0 && y > p.1 - 130.0 && y < p.1 + 84.0);
        if !(4.0..6.4).contains(&land[i]) || taken || trees.iter().any(|t| (t.0.0 - x).hypot((t.0.1 - y) * 1.6) < 27.0) {
            continue;
        }
        let kind = if wild[i] > 0.0 { 0 } else { 1 + (dice.roll() * 2.99) as u32 };
        trees.push(((x, y), kind, dice.between(0.58, 0.78)));
        if trees.len() > 46 {
            break;
        }
    }
    trees.sort_by(|a, b| a.0.1.total_cmp(&b.0.1));
    for ((x, y), kind, size) in trees {
        d.draw(&mut s, ["fir", "oak", "oak.dark", "cypress"][kind as usize], x, y, size);
    }
    let mut waves = 0;
    while waves < 7 {
        let (x, y) = (dice.between(40.0, PAGE.0 - 80.0), dice.between(20.0, PAGE.1 - 20.0));
        let i = (y / PAGE.1 * ch as f32) as usize * cw + ((x + 20.0) / step) as usize;
        if land[i] < 1.5 {
            d.draw(&mut s, "wave", x, y, 0.9);
        }
        waves += 1;
    }
    s.grain(0.035);
    s.image()
}

/// The ground a landmark stands on.
#[derive(Clone, Copy, PartialEq)]
enum Under {
    Meadow,
    Woods,
    Snow,
    Desert,
    Jungle,
    Dark,
    Lake,
    Beach,
}

/// All landmarks there are, with their ground.
const MARKS: [(&str, Under); 22] = [
    ("castle", Under::Meadow),
    ("gate", Under::Meadow),
    ("longship", Under::Snow),
    ("dragon", Under::Snow),
    ("temple", Under::Meadow),
    ("aqueduct", Under::Meadow),
    ("colosseum", Under::Beach),
    ("hall", Under::Woods),
    ("thatch", Under::Meadow),
    ("pagoda", Under::Woods),
    ("torii", Under::Beach),
    ("hut", Under::Beach),
    ("pyramid", Under::Desert),
    ("stilt", Under::Jungle),
    ("steps", Under::Jungle),
    ("horse", Under::Desert),
    ("trident", Under::Lake),
    ("treehouse", Under::Jungle),
    ("mushroom", Under::Dark),
    ("ship", Under::Lake),
    ("lighthouse", Under::Beach),
    ("chest", Under::Beach),
];

pub fn marks() -> impl Iterator<Item = &'static str> {
    MARKS.iter().map(|m| m.0)
}

/// Round, but not quite.
fn blob(x: f32, y: f32, rx: f32, ry: f32, dice: &mut Dice) -> Path {
    let turn = dice.between(0.0, 6.28);
    let p: Vec<Point> = (0..13)
        .map(|i| {
            let (s, c) = (turn + i as f32 / 13.0 * std::f32::consts::TAU).sin_cos();
            let r = 1.0 + dice.between(-0.13, 0.13);
            (x + c * rx * r, y + s * ry * r)
        })
        .collect();
    // through the middle of every side, bent at the corners
    let mid = |i: usize| ((p[i % 13].0 + p[(i + 1) % 13].0) / 2.0, (p[i % 13].1 + p[(i + 1) % 13].1) / 2.0);
    let mut out = Vec::new();
    for i in 0..13 {
        let (a, c, b) = (mid(i), p[(i + 1) % 13], mid(i + 1));
        for j in 0..6 {
            let t = j as f32 / 6.0;
            let u = 1.0 - t;
            out.push((u * u * a.0 + 2.0 * u * t * c.0 + t * t * b.0, u * u * a.1 + 2.0 * u * t * c.1 + t * t * b.1));
        }
    }
    Path(vec![out])
}

/// A landmark with its ground, and the same without colour: not there yet.
pub fn mark(d: &Drawings, name: &str, k: f32) -> [Image; 2] {
    let n = MARKS.iter().position(|m| m.0 == name).unwrap_or(0);
    let mut dice = Dice::new(40 + n as u32);
    let mut s = Sheet::new(MARK.0, MARK.1, k).with_origin(MARK.0 / 2.0, MARK.1 - FOOT);
    let (sheets, tree): (&[Rgb], &str) = match MARKS[n].1 {
        Under::Meadow => (&[GRASS[1], GRASS[2]], "cypress"),
        Under::Woods => (&[GRASS[2], GRASS[3]], "fir"),
        Under::Snow => (&[SNOW[1], SNOW[0]], "fir.snow"),
        Under::Desert => (&[DESERT[0], [0xef, 0xc7, 0x77]], "palm"),
        Under::Jungle => (&[GRASS[3], [0x3a, 0x6f, 0x3c]], "palm"),
        Under::Dark => (&[PLUM[0], PLUM[1]], "tree.dead"),
        Under::Lake => (&[SEA[4], SEA[3]], ""),
        Under::Beach => (&[SAND, [0xf2, 0xdf, 0xae]], ""),
    };
    for (i, c) in sheets.iter().enumerate() {
        let t = i as f32 * 0.24;
        s.cut(&blob(0.0, -8.0, 110.0 * (1.0 - t), 38.0 * (1.0 - t), &mut dice), *c, 1);
    }
    if !tree.is_empty() {
        for (x, y, z) in [(-88.0, -14.0, 0.72), (86.0, -20.0, 0.66), (99.0, -4.0, 0.56)] {
            d.draw(&mut s, tree, x, y, z * dice.between(0.9, 1.1));
        }
    }
    let size = 1.16;
    d.draw(&mut s, name, 0.0, 0.0, size);
    s.grain(0.035);
    let bright = s.image();
    s.pale();
    [bright, s.image()]
}

/// Hills or waves on the pages, in greys to be coloured.
pub fn ground(k: f32) -> Image {
    const W: f32 = 860.0;
    let grey = |v: u8| [v, v, v];
    let mut s = Sheet::new(W, W, k);
    s.cut(&Path::rect(-9.0, -9.0, W + 18.0, W + 18.0), grey(255), 0);
    let mut dice = Dice::new(5);
    for (i, c) in [226, 250, 212, 240, 196, 220, 184].into_iter().enumerate() {
        let y = 60.0 + i as f32 * 124.0;
        let p: Vec<Point> = (-1..9).map(|j| (j as f32 * 122.0, y + dice.between(-34.0, 34.0))).collect();
        s.cut(&Path::ridge(&p, W + 40.0), grey(c), 1);
    }
    s.grain(0.05);
    s.image()
}

/// The deep sea, behind maps and pictures that are not there yet, and blank
/// paper.
pub fn plain(k: f32, color: Rgb) -> Image {
    let mut s = Sheet::new(300.0, 220.0, k);
    s.cut(&Path::rect(-9.0, -9.0, 320.0, 240.0), color, 0);
    s.grain(0.05);
    s.image()
}

/// The sheet of water in front of the lower end of the map.
pub fn shore(k: f32) -> Image {
    let mut s = Sheet::new(860.0, 220.0, k);
    let mut dice = Dice::new(63);
    for (y, c) in [(20.0, SEA[2]), (42.0, SEA[1])] {
        let p: Vec<Point> = (-1..9).map(|j| (j as f32 * 122.0, y + dice.between(-9.0, 9.0))).collect();
        s.cut(&Path::ridge(&p, 260.0), c, 2);
    }
    s.grain(0.04);
    s.image()
}

/// Plain paper with its fibres.
pub fn paper(k: f32) -> Image {
    let mut s = Sheet::new(860.0, 860.0, k);
    s.cut(&Path::rect(-9.0, -9.0, 900.0, 900.0), PAPER, 0);
    s.grain(0.05);
    s.image()
}
