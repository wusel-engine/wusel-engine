// SPDX-License-Identifier: GPL-3.0-or-later

//! The sea between the campaigns and the islands in it, painted by formulas
//! and a few brush strokes: nothing here comes from a game.
//!
//! An island is two pictures on top of each other: the land, a rectangle,
//! and the shore, which hides the corners of the rectangle under beach and
//! shallow water. So a picture of the application can be the land as well.

use crate::{
    figures::{CREAM, INK},
    pen::{Pen, Put, Rgb, hash, long, mix, noise, rough, smooth},
};

/// The size of an island in units, and of its land inside the shore.
pub const ISLE: (f32, f32) = (264.0, 176.0);
pub const LAND: (f32, f32) = (232.0, 146.0);
const FINE: f32 = 2.0;
const DEEP: [f32; 3] = [6.0, 78.0, 124.0];

/// Calm water that light text can be read on.
pub fn sea(w: usize, h: usize) -> Pen {
    let k = 1920.0 / w as f32;
    let rows = std::thread::available_parallelism().map_or(1, |n| n.get()).clamp(1, 8);
    let part = h.div_ceil(rows);
    let water = |x: f32, y: f32| {
        let (x, y) = (x * k, y * k);
        // long swell, and on it short crests that lie across the wind
        let swell = rough(x / 420.0, y / 260.0, 71, 3);
        let bend = rough(x / 90.0, y / 60.0, 72, 2) * 26.0;
        let crest = noise(x / 34.0 + bend * 0.05, (y + bend) / 7.5, 73) * 0.65 + noise(x / 15.0, (y + bend) / 3.6, 74) * 0.35;
        let light = smooth(0.60, 0.86, crest) * (0.35 + swell * 0.9);
        let c = mix([4.0, 66.0, 110.0], [10.0, 92.0, 138.0], swell * 1.5 - 0.25);
        let c = mix(c, [34.0, 124.0, 164.0], light * 0.62);
        let far = (long(x / 1920.0 - 0.5, y / 1080.0 - 0.5) * 1.5 - 0.45).clamp(0.0, 1.0);
        let c = mix(c, [2.0, 46.0, 84.0], far * 0.6);
        [c[0], c[1], c[2], 1.0]
    };
    let mut all = Pen::new(w, 0);
    std::thread::scope(|s| {
        let bands: Vec<_> = (0..rows)
            .map(|n| {
                let (from, to) = (n * part, ((n + 1) * part).min(h));
                s.spawn(move || Pen::made(w, to.saturating_sub(from), |x, y| water(x, y + from as f32)))
            })
            .collect();
        for b in bands.into_iter().filter_map(|b| b.join().ok()) {
            all.below(b);
        }
    });
    all
}

/// Where the land ends at an angle, as a part of the ellipse inscribed in
/// the picture.
fn coast(angle: f32, seed: u32) -> f32 {
    let (sin, cos) = angle.sin_cos();
    let bays = rough(cos * 1.7 + 9.0, sin * 1.7 + 4.0, seed, 2) - 0.5;
    let rocks = rough(cos * 7.0 + 3.0, sin * 7.0 + 8.0, seed + 5, 3) - 0.5;
    0.86 + bays * 0.24 + rocks * 0.13
}

/// Beach, surf and shallow water around the land; the middle is open.
pub fn shore(seed: u32) -> Pen {
    let (w, h) = (ISLE.0 * FINE, ISLE.1 * FINE);
    let (rx, ry) = (LAND.0 * FINE / 2.0, LAND.1 * FINE / 2.0);
    Pen::made(w as usize, h as usize, |x, y| {
        let (dx, dy) = ((x - w / 2.0) / rx, (y - h / 2.0) / ry);
        let r = long(dx, dy);
        let edge = coast(dy.atan2(dx), seed);
        // distance from the shore line in pixels, inside negative
        let d = (r - edge) * rx * 0.72 / (0.55 + 0.45 * (dx.abs() / r.max(0.01)));
        let grain = noise(x * 0.5, y * 0.5, 81) * 14.0 - 7.0;
        // the beach is wider where one looks at it from the front
        let front = smooth(-0.3, 0.9, dy / r.max(0.01));
        let beach = 15.0 + 6.0 * front + (noise(x / 13.0, y / 13.0, seed + 9) - 0.5) * 12.0;
        if d < -beach - 2.0 {
            // the land gets a little darker towards the beach
            return [60.0, 44.0, 14.0, smooth(-beach - 26.0, -beach, d) * 0.30];
        }
        let sand = mix([236.0, 200.0, 128.0], [206.0, 158.0, 88.0], smooth(-beach, 0.0, d) * 0.8);
        let sand = sand.map(|v| v + grain);
        let inner = smooth(-beach - 2.0, -beach + 2.0, d);
        // a cliff of a few steps on our side
        let cliff = 7.0 * front;
        if d < cliff {
            let c = if d < 0.0 { sand } else { mix([140.0, 96.0, 48.0], [104.0, 68.0, 34.0], d / cliff.max(0.1)) };
            return [c[0], c[1], c[2], inner];
        }
        let d = d - cliff;
        let surf = 4.5 + noise(x / 9.0, y / 9.0, seed + 11) * 5.0;
        let shallow = mix([112.0, 206.0, 218.0], [34.0, 132.0, 172.0], d / 34.0);
        let c = mix([238.0, 250.0, 248.0], shallow, smooth(surf - 3.0, surf + 2.0, d));
        // a picture of the application is a rectangle with round ends:
        // nothing of it may be seen through the water
        let (lx, ly) = ((x - w / 2.0).abs() - rx + ry, (y - h / 2.0).abs());
        let picture = long(lx.max(0.0), ly) - ry;
        let hides = 1.0 - smooth(1.0, 9.0, picture);
        let a = (1.0 - smooth(8.0, 44.0, d)).max(hides) * (1.0 - smooth(4.0, 26.0, picture.max(0.0)));
        // and the water goes over into the sea without an edge
        let c = mix(c, DEEP, smooth(2.0, 24.0, picture));
        [c[0], c[1], c[2], a]
    })
}

/// What grows and stands on an island.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Land {
    Meadow,
    Forest,
    Desert,
    Snow,
    Mountain,
    Jungle,
    Swamp,
    Fields,
}

pub const LANDS: [Land; 8] =
    [Land::Meadow, Land::Desert, Land::Forest, Land::Snow, Land::Fields, Land::Mountain, Land::Jungle, Land::Swamp];

/// The land of an island. Whatever stands on it keeps away from the edge.
pub fn land(kind: Land, seed: u32) -> Pen {
    use Land::*;
    let (w, h) = (LAND.0 * FINE, LAND.1 * FINE);
    let (low, high, spot): ([f32; 3], [f32; 3], [f32; 3]) = match kind {
        Meadow => ([84.0, 142.0, 44.0], [156.0, 190.0, 74.0], [196.0, 190.0, 96.0]),
        Forest => ([50.0, 104.0, 42.0], [104.0, 148.0, 58.0], [86.0, 112.0, 50.0]),
        Desert => ([204.0, 160.0, 92.0], [238.0, 206.0, 140.0], [190.0, 134.0, 72.0]),
        Snow => ([222.0, 232.0, 240.0], [246.0, 250.0, 252.0], [198.0, 214.0, 228.0]),
        Mountain => ([104.0, 128.0, 58.0], [150.0, 162.0, 88.0], [150.0, 132.0, 96.0]),
        Jungle => ([36.0, 116.0, 50.0], [92.0, 170.0, 60.0], [58.0, 134.0, 40.0]),
        Swamp => ([54.0, 60.0, 42.0], [92.0, 92.0, 56.0], [44.0, 44.0, 40.0]),
        Fields => ([110.0, 158.0, 58.0], [172.0, 196.0, 84.0], [214.0, 184.0, 80.0]),
    };
    let hill = |x: f32, y: f32| rough(x / 120.0, y / 76.0, seed, 4);
    let mut p = Pen::made(w as usize, h as usize, |x, y| {
        let up = hill(x, y);
        // light from the upper left
        let light = (up - hill(x + 5.0, y + 7.0)) * 9.0;
        let c = mix(low, high, up * 1.6 - 0.3);
        let c = mix(c, spot, smooth(0.56, 0.68, rough(x / 70.0, y / 44.0, seed + 30, 3)) * 0.6);
        let grain = (noise(x / 1.7, y / 1.4, seed + 31) - 0.5) * 16.0;
        let c = c.map(|v| (v + grain) * (1.0 + light.clamp(-0.32, 0.26)));
        [c[0], c[1], c[2], 1.0]
    });
    p.put = Put::at(w / 2.0, h / 2.0, FINE);
    if kind != Snow && kind != Desert {
        let (x, y) = pond_at(seed);
        pond(&mut p, x, y, 17.0, kind == Swamp);
    }
    path_dots(&mut p, seed, kind);
    // from the back to the front
    let mut all = things(kind, seed);
    all.sort_by(|a, b| a.1.1.total_cmp(&b.1.1));
    for (t, (x, y), k) in all {
        p.at(Put::at(x, y, k), |p| thing(p, t));
    }
    // the corners would look out of the water
    p.change(|x, y, c| {
        let lx = ((x - w / 2.0).abs() - w / 2.0 + h / 2.0).max(0.0);
        [c[0], c[1], c[2], c[3] * (1.0 - smooth(-6.0, 0.0, long(lx, y - h / 2.0) - h / 2.0))]
    });
    p
}

/// The pond, and nothing may stand in it.
fn pond_at(seed: u32) -> (f32, f32) {
    (58.0 - 116.0 * hash(1, 1, seed).round(), 30.0)
}

fn pond(p: &mut Pen, x: f32, y: f32, r: f32, dark: bool) {
    let (rim, water): (Rgb, Rgb) = if dark { ([40, 38, 26], [66, 74, 48]) } else { ([176, 142, 78], [58, 156, 186]) };
    p.oval(x, y, r + 2.4, r * 0.5 + 2.0, rim, 0.9);
    p.oval(x, y, r, r * 0.5, water, 1.0);
    p.line(&format!("M{} {}h{} m3 3h{}", x - r * 0.5, y - 2.0, r * 0.5, r * 0.4), 1.2, [255; 3], 0.5);
}

fn path_dots(p: &mut Pen, seed: u32, kind: Land) {
    let c: Rgb = if kind == Land::Snow { [120, 134, 150] } else { [120, 84, 42] };
    let y = 14.0 + hash(3, 3, seed) * 12.0;
    let d = format!("M-84 {}C-50 {} -40 {} -8 {y}S50 {} 82 {}", y - 10.0, y - 16.0, y + 14.0, y - 6.0, y - 14.0);
    p.dashes(&d, 2.6, (2.6, 5.4), c, 0.55);
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Thing {
    Tree,
    Pine,
    /// With snow on it.
    White,
    Palm,
    Dead,
    House(Rgb),
    Keep(Rgb),
    Hall(Rgb),
    Pyramid,
    Tent,
    Mill,
    Peak(bool),
    Rock,
    Cactus,
    Wheat,
    Mushroom,
}

type Set = Vec<(Thing, (f32, f32), f32)>;

/// What stands where: the large building first, then what goes around it.
fn things(kind: Land, seed: u32) -> Set {
    use Thing::*;
    let (red, blue, straw, grey): (Rgb, Rgb, Rgb, Rgb) = ([190, 74, 44], [70, 104, 148], [214, 170, 78], [112, 112, 122]);
    let (large, small, grows): (&[Thing], &[Thing], &[Thing]) = match kind {
        Land::Meadow => (&[Hall(red), Keep(red)], &[House(red), House(straw), House(red)], &[Tree, Tree, Rock]),
        Land::Forest => (&[Keep(grey), Hall(straw)], &[House(straw), Tent], &[Pine, Pine, Tree, Pine]),
        Land::Desert => (&[Pyramid, Pyramid], &[House(straw), Tent, House(straw)], &[Palm, Cactus, Rock, Palm]),
        Land::Snow => (&[Keep(blue), Hall(blue)], &[House(blue), House(grey)], &[White, White, Rock, White]),
        Land::Mountain => (&[Peak(true), Peak(true)], &[House(red), Keep(grey), House(grey)], &[Pine, Rock, Peak(false)]),
        Land::Jungle => (&[Pyramid, Keep(straw)], &[House(straw), House(straw), Tent], &[Palm, Tree, Palm, Tree]),
        Land::Swamp => (&[Keep([74, 58, 88]), Hall([74, 58, 88])], &[Tent, House(grey)], &[Dead, Mushroom, Dead, Rock]),
        Land::Fields => (&[Mill, Hall(blue)], &[House(blue), House(straw), Wheat], &[Wheat, Tree, Wheat]),
    };
    let roll = |a: i32, b: i32| hash(a, b, seed + 77);
    let one = |of: &[Thing], n: i32| of[(roll(n, 1) * of.len() as f32) as usize % of.len()];
    let mut out: Set = vec![(one(large, 0), (roll(0, 2) * 26.0 - 13.0, 2.0), 1.0)];
    let water = pond_at(seed);
    let free = |out: &Set, x: f32, y: f32, d: f32| {
        // what stands in front of the pond would cover it
        let dry = (x - water.0).abs() > 24.0 || y < water.1 - 9.0 || y > water.1 + 30.0;
        dry && out.iter().all(|t| ((t.1.0 - x) / 1.5).hypot(t.1.1 - y) > d)
    };
    let place = |out: &mut Set, n: i32, thing: Thing, d: f32, k: f32| {
        for i in 0..14 {
            let (a, r) = (roll(n, 10 + i) * std::f32::consts::TAU, 0.35 + 0.38 * roll(n, 40 + i));
            let (x, y) = (a.cos() * r * LAND.0 / 2.0, a.sin() * r * LAND.1 / 2.0 + 7.0);
            if free(out, x, y, d) {
                out.push((thing, (x, y), k * (0.9 + 0.2 * roll(n, 60))));
                return;
            }
        }
    };
    for n in 0..4 {
        place(&mut out, 100 + n, one(small, 100 + n), 21.0, 0.86);
    }
    for n in 0..16 {
        place(&mut out, 200 + n, one(grows, 200 + n), 11.0, 0.8);
    }
    out
}

fn shadow(p: &mut Pen, rx: f32) {
    p.oval(rx * 0.3, 0.5, rx, rx * 0.3, [28, 20, 8], 0.32);
}

fn dark(c: Rgb, k: f32) -> Rgb {
    c.map(|v| (v as f32 * k).min(255.0) as u8)
}

/// Its foot is at 0, 0; a house is about 26 units wide.
fn thing(p: &mut Pen, t: Thing) {
    const L: f32 = 1.7;
    const WALL: Rgb = [236, 216, 176];
    match t {
        Thing::Tree => {
            shadow(p, 9.0);
            p.line("M0 0V-9", 4.6, INK, 1.0);
            p.line("M0 0V-9", 2.0, [122, 80, 40], 1.0);
            let crown = "M-10 -13C-12 -20 -6 -26 -1 -25C5 -28 12 -22 10 -15C11 -8 4 -6 0 -8C-5 -5 -11 -8 -10 -13Z";
            p.inked(crown, [74, 140, 48], L, INK);
            p.oval(-3.0, -19.0, 3.6, 3.0, [142, 190, 78], 0.85);
        }
        Thing::Pine | Thing::White => {
            shadow(p, 8.0);
            p.line("M0 0V-6", 3.6, INK, 1.0);
            let c: Rgb = if t == Thing::White { [88, 132, 128] } else { [40, 104, 62] };
            p.inked("M0 -30L-9 -4Q0 -1 9 -4Z", c, L, INK);
            if t == Thing::White {
                p.fill("M0 -29L-5.500 -15L-1 -17L2 -13L5.500 -15Z", [246, 250, 252], 1.0);
            } else {
                p.line("M-1 -24L-5 -9", 2.0, [110, 168, 96], 0.8);
            }
        }
        Thing::Palm => {
            shadow(p, 8.0);
            p.line("M0 0Q-1 -10 3 -19", 4.4, INK, 1.0);
            p.line("M0 0Q-1 -10 3 -19", 2.0, [160, 114, 60], 1.0);
            for d in ["M3 -20Q-6 -27 -11 -17", "M3 -20Q12 -28 16 -18", "M3 -20Q-2 -31 -8 -27", "M3 -20Q9 -32 14 -27"] {
                p.line(d, 5.0, INK, 1.0);
            }
            for d in ["M3 -20Q-6 -27 -11 -17", "M3 -20Q12 -28 16 -18", "M3 -20Q-2 -31 -8 -27", "M3 -20Q9 -32 14 -27"] {
                p.line(d, 2.5, [84, 158, 54], 1.0);
            }
        }
        Thing::Dead => {
            shadow(p, 7.0);
            for (wide, c) in [(4.0, INK), (1.6, [112, 98, 84])] {
                p.line("M0 0V-22M0 -9L-7 -17M0 -13L7 -21M-4 -13.500V-21", wide, c, 1.0);
            }
        }
        Thing::House(roof) => {
            shadow(p, 15.0);
            p.inked("M-11 0V-10H11V0Z", WALL, L, INK);
            p.fill("M4 0V-10H11V0Z", [0; 3], 0.13);
            p.inked("M-3 0V-6.500H2V0Z", [110, 70, 36], 1.2, INK);
            p.inked("M-14 -9L-8 -20H8L14 -9Z", roof, L, INK);
            p.line("M-9 -12.500H9", 1.0, dark(roof, 0.6), 0.8);
            p.fill("M-8 -20H-2L-6 -9H-14Z", [255; 3], 0.16);
        }
        Thing::Keep(roof) => {
            shadow(p, 17.0);
            p.inked("M-10 0V-30H10V0Z", [202, 194, 180], L, INK);
            p.fill("M3 0V-30H10V0Z", [0; 3], 0.16);
            p.line("M-6 -9h4M-2 -17h5M-7 -23h3M2 -7h4", 1.3, [120, 110, 100], 0.9);
            p.inked("M-3 0V-7Q0 -10 3 -7V0Z", [96, 60, 32], 1.2, INK);
            p.inked("M-13 -29L0 -46L13 -29Z", roof, L, INK);
            p.fill("M-13 -29L0 -46L-3 -29Z", [255; 3], 0.16);
            p.line("M0 -46V-55", 1.8, INK, 1.0);
            p.inked("M0 -55L10 -52L0 -48.500Z", crate::figures::RED, 1.2, INK);
        }
        Thing::Hall(roof) => {
            shadow(p, 26.0);
            p.inked("M-22 0V-13H22V0Z", WALL, L, INK);
            p.fill("M10 0V-13H22V0Z", [0; 3], 0.13);
            for x in [-17.0, -9.0, 7.0, 15.0] {
                p.inked(&format!("M{x} -3v-6h3.500v6z"), [92, 72, 60], 1.0, INK);
            }
            p.inked("M-4 0V-8Q0 -12 4 -8V0Z", [110, 70, 36], 1.2, INK);
            p.inked("M-25 -12L-17 -26H17L25 -12Z", roof, L, INK);
            p.fill("M-17 -26H-6L-11 -12H-25Z", [255; 3], 0.16);
            p.line("M-20 -17H20M-18 -21.500H18", 1.0, dark(roof, 0.6), 0.7);
            p.inked("M-7 -24V-34H7V-24Z", WALL, L, INK);
            p.inked("M-9 -33L0 -44L9 -33Z", roof, L, INK);
        }
        Thing::Pyramid => {
            shadow(p, 30.0);
            p.inked("M-28 0L0 -40L28 0Z", [226, 186, 110], L, INK);
            p.fill("M6 0L0 -40L28 0Z", [90, 50, 10], 0.28);
            p.line("M-19 -11.500H20M-12 -21.500H13M-6 -31H6", 1.1, [140, 100, 50], 0.8);
            p.inked("M-5 0V-8L-2 -11L1 -8V0Z", [70, 44, 24], 1.2, INK);
        }
        Thing::Tent => {
            shadow(p, 12.0);
            p.inked("M-12 0L0 -17L12 0Z", CREAM, L, INK);
            p.fill("M-4 0L0 -17L4 0Z", crate::figures::RED, 0.9);
            p.line("M0 -17V-21", 1.6, INK, 1.0);
        }
        Thing::Mill => {
            shadow(p, 16.0);
            p.inked("M-10 0L-7 -26H7L10 0Z", WALL, L, INK);
            p.inked("M-9 -25Q0 -38 9 -25Z", [150, 96, 50], L, INK);
            for (wide, c) in [(4.6, INK), (2.4, CREAM)] {
                p.line("M0 -27L-15 -38M0 -27L11 -42M0 -27L15 -16M0 -27L-11 -12", wide, c, 1.0);
            }
            p.oval(0.0, -27.0, 2.4, 2.4, INK, 1.0);
        }
        Thing::Peak(high) => {
            let k = if high { 1.0 } else { 0.42 };
            shadow(p, 40.0 * k);
            p.at(Put::at(0.0, 0.0, k), |p| {
                let d = "M-42 0L-24 -28L-16 -24L0 -58L12 -38L20 -42L42 0Q0 6 -42 0Z";
                p.fill(d, [150, 136, 122], 1.0);
                p.inside(d, |p| {
                    p.fill("M0 -58L6 -30L0 -14L10 4H50V-60Z", [40, 26, 20], 0.3);
                    p.fill("M0 -60L-10 -36L-4 -40L1 -33L6 -39L13 -34L16 -40Z", [250, 252, 254], 1.0);
                    p.fill("M-24 -30L-30 -18L-24 -21L-18 -17L-14 -26Z", [250, 252, 254], 0.9);
                });
                p.line(d, L / k, INK, 1.0);
            });
        }
        Thing::Rock => {
            shadow(p, 7.0);
            p.inked("M-7 0L-6 -6L-1 -10L5 -8L8 0Z", [162, 156, 148], L, INK);
            p.fill("M1 0L0 -9L5 -8L8 0Z", [0; 3], 0.2);
        }
        Thing::Cactus => {
            shadow(p, 6.0);
            for (wide, c) in [(6.4, INK), (3.4, [92, 150, 72])] {
                p.line("M0 0V-17M0 -6H-6V-11M0 -8H6V-14", wide, c, 1.0);
            }
        }
        Thing::Wheat => {
            p.inked("M-13 0L-9 -9H12L10 0Z", [226, 184, 78], L, INK);
            p.line("M-9 -2.500H9M-8 -5.500H10", 1.2, [166, 118, 40], 0.9);
        }
        Thing::Mushroom => {
            shadow(p, 6.0);
            p.inked("M-2.500 0V-8H2.500V0Z", CREAM, 1.3, INK);
            p.inked("M-9 -7C-8 -20 8 -20 9 -7Z", [150, 60, 110], L, INK);
            p.oval(-3.0, -12.0, 1.7, 1.4, CREAM, 1.0);
            p.oval(3.0, -11.0, 1.5, 1.2, CREAM, 1.0);
        }
    }
}

/// Which land and shore something gets: always the same for the same name.
pub fn which(id: u64) -> (usize, usize) {
    let h = (id ^ (id >> 29)).wrapping_mul(0xbf58_476d_1ce4_e5b9) >> 33;
    ((h % LANDS.len() as u64) as usize, (h / 64 % SHORES as u64) as usize)
}

pub const SHORES: usize = 5;
