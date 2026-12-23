// SPDX-License-Identifier: GPL-3.0-or-later

//! The ground of Settlers IV for the terrains of Settlers II.
//!
//! Settlers IV lays a texture of 256x256 pixels over 8x8 cells of its slanting
//! grid. Seen on the screen it is 192 pixels wide, 96 high, and every
//! repetition below is half a width further left. [`tile`] makes a rectangle
//! of it that can be repeated straight on.

use super::files::{Files, set};
use super::pictures;
use super::place::SCALE;
use crate::equals::{SNOW_PAGE, Soil, terrain_s4};
use crate::look::{Area, Ground, GroundPixels, GroundTexture, Image, Mapping};
use crate::picture::brightness;
use wusel_formats::defines;
use wusel_formats::landtex::LandTextures;
use wusel_formats_s2::terrain::Landscape;

/// Side of a tile in pixels.
const TILE: usize = 192;
/// Pixels per side of a texture page.
const PAGE: usize = 256;
/// Strips over seams between terrains, in pixels: 56x14 land pixels.
const EDGE: [usize; 2] = [112, 28];
/// Strips of road from node to node.
const ROAD: [usize; 2] = [112, 24];
/// Tiles side by side in the picture.
const COLUMNS: usize = 5;
/// Steps and milliseconds of moving water and lava.
const STEPS: usize = 6;
const LENGTH: u32 = 2400;
const WATER_PAGE: u8 = 4;

/// Colour of a page at a point in pixels of the page.
fn sample(page: &[u8], u: f32, v: f32) -> [f32; 3] {
    let (x, y) = (u.floor() as i32 & 255, v.floor() as i32 & 255);
    let i = (y as usize * PAGE + x as usize) * 4;
    [page[i], page[i + 1], page[i + 2]].map(f32::from)
}

/// Where the pixel of a tile lies on its page.
fn on_page(x: f32, y: f32) -> [f32; 2] {
    let row = y / 12.0;
    [(x / 24.0 + row / 2.0) * 32.0, row * 32.0]
}

fn is_lava(soil: &Soil) -> bool {
    soil.name == "lava"
}

/// Smooth waves that repeat with the page and with the animation.
fn wave(u: f32, v: f32, step: f32) -> f32 {
    use std::f32::consts::TAU;
    ((u * 2.0 + v) / PAGE as f32 * TAU + step * TAU).sin()
        + ((v * 3.0 - u) / PAGE as f32 * TAU - step * TAU).sin()
}

/// Strews flowers over a tile, half as large as they stand alone. They also
/// cross its borders, so that nothing shows where it is repeated.
fn strew(out: &mut Picture, corner: (usize, usize), flowers: &[Image], seed: usize) {
    const CELL: usize = 32;
    let side = TILE / CELL;
    for n in 0..side * side {
        let luck = |k: usize| noise(n, seed * 10 + k);
        let which = (luck(0) * flowers.len() as f32 * 3.0) as usize;
        let Some(flower) = flowers.get(which) else { continue };
        let shift = |k| (luck(k) * CELL as f32) as usize;
        let (left, top) = (n % side * CELL + shift(1), n / side * CELL + shift(2));
        let (w, h) = (flower.width as usize, flower.height as usize);
        for y in 0..h / 2 {
            for x in 0..w / 2 {
                let (mut sum, mut alpha) = ([0.0; 3], 0.0);
                for i in [0, 1, w, w + 1] {
                    let p = &flower.rgba[(y * 2 * w + x * 2 + i) * 4..][..4];
                    let a = p[3] as f32 / 255.0;
                    alpha += a / 4.0;
                    for (s, c) in sum.iter_mut().zip(p) {
                        *s += *c as f32 * a / 4.0;
                    }
                }
                let at = (corner.0 + (left + x) % TILE, corner.1 + (top + y) % TILE);
                let i = (at.1 * out.width + at.0) * 4;
                for c in 0..3 {
                    let below = out.rgba[i + c] as f32;
                    out.rgba[i + c] = (below * (1.0 - alpha) + sum[c]) as u8;
                }
            }
        }
    }
}

/// 0-1: soft spots of the size of bushes that repeat with the page.
fn spots(u: f32, v: f32) -> f32 {
    let mut sum = 0.0;
    for (cells, weight) in [(16usize, 0.45), (32, 0.35), (128, 0.2)] {
        // Twice as many downwards: the page is squeezed on the screen.
        let at = |t: f32| (t / PAGE as f32).rem_euclid(1.0) * cells as f32;
        let ((x, dx), (y, dy)) = [at(u), at(v)].map(|t| (t as usize, t.fract())).into();
        let dot = |x: usize, y: usize| noise((x % cells) + (y % cells) * cells, 70 + cells);
        let row = |y: usize| dot(x, y) + (dot(x + 1, y) - dot(x, y)) * dx;
        sum += (row(y) + (row(y + 1) - row(y)) * dy) * weight;
    }
    sum
}

/// Snow lies in patches: how white the ground is, 0-1.
fn snow_cover(soil: &Soil, x: f32, y: f32) -> f32 {
    let [u, v] = on_page(x, y);
    // Most spots are of middle height: a little more contrast.
    let spot = (spots(u, v) - 0.5) * 1.7 + 0.5;
    ((soil.snow as f32 / 100.0 - spot) * 5.0 + 0.5).clamp(0.0, 1.0)
}

/// The colour of one pixel of a soil. `step`: 0-1 of the animation.
fn color(page: &[u8], soil: &Soil, x: f32, y: f32, step: f32) -> [f32; 3] {
    // The page is squeezed to a third of its height: take the average.
    const FINE: usize = 3;
    let mut sum = [0.0; 3];
    for n in 0..FINE {
        let [mut u, mut v] = on_page(x + 0.5, y + (n as f32 + 0.5) / FINE as f32);
        let wave = wave(u, v, step);
        if soil.page == WATER_PAGE {
            (u, v) = (u + wave * 3.0, v + wave * 5.0);
        }
        let mut c = sample(page, u, v);
        if soil.page == WATER_PAGE {
            c = c.map(|c| c * (1.0 + wave * 0.035));
        }
        for i in 0..3 {
            sum[i] += c[i] / FINE as f32;
        }
    }
    if is_lava(soil) {
        let [u, v] = on_page(x, y);
        let light = brightness(&sum.map(|c| c as u8)) as f32;
        let heat = ((light - 118.0) / 60.0 + wave(u, v, step) * 0.12).clamp(0.0, 1.0);
        return [70.0 + 185.0 * heat, 18.0 + 170.0 * heat * heat, 10.0 + 50.0 * heat.powi(4)];
    }
    [0, 1, 2].map(|i| (sum[i] * soil.tint[i] as f32 / 255.0).min(255.0))
}

/// 0-1, the same for the same place.
fn noise(x: usize, seed: usize) -> f32 {
    let n = (x as u32 ^ (seed as u32) << 8).wrapping_mul(0x9E37_79B1);
    ((n ^ n >> 15).wrapping_mul(0x85EB_CA6B) >> 16) as f32 / 65535.0
}

/// A wavy line along a strip that ends as it began.
fn fringe(x: usize, length: usize, seed: usize) -> f32 {
    let mut sum = 0.0;
    for (bumps, weight) in [(4, 0.5), (11, 0.3), (28, 0.2)] {
        let at = x as f32 / length as f32 * bumps as f32;
        let (n, part) = (at as usize, at.fract());
        let part = part * part * (3.0 - 2.0 * part);
        let (a, b) = (noise(n % bumps, seed + bumps), noise((n + 1) % bumps, seed + bumps));
        sum += (a + (b - a) * part) * weight;
    }
    sum
}

struct Picture {
    width: usize,
    rgba: Vec<u8>,
}

impl Picture {
    fn set(&mut self, x: usize, y: usize, color: [f32; 3], alpha: f32) {
        let i = (y * self.width + x) * 4;
        let [r, g, b] = color.map(|c| c as u8);
        let alpha = (alpha.clamp(0.0, 1.0) * 255.0) as u8;
        self.rgba[i..i + 4].copy_from_slice(&[r, g, b, alpha]);
    }
}

fn area(x: usize, y: usize, size: [usize; 2]) -> Area {
    Area { x: x as f32, y: y as f32, width: size[0] as f32, height: size[1] as f32 }
}

/// Everything in one picture: below each tile lies its strip for the seams, at
/// the bottom are the roads.
pub fn make(files: &Files, landscape: Landscape) -> Option<Ground> {
    let pages = LandTextures::open(files.gfx_folder(), 2, true).ok()?;
    if pages.size as usize != PAGE {
        return None;
    }
    let page = |n: u8| pages.pages.get(n as usize).filter(|p| p.len() == PAGE * PAGE * 4);
    let white = page(SNOW_PAGE)?;
    let flowers: Vec<Image> = ["FLOWER1", "FLOWER2", "FLOWER3", "FLOWER4"]
        .iter()
        .filter_map(|name| {
            let name = format!("OBJECT_{name}_OBJECT");
            let job = super::number(defines::MAP_OBJECT_ANIMATION_JOBS, &name)?;
            let first = files.set(set::OBJECTS)?.frames(job, 0)?.first;
            pictures::load(files, pictures::Picture::new(set::OBJECTS, first).id())
        })
        .collect();
    // A soil with the snow on it.
    let color = |page: &[u8], soil: &Soil, x: f32, y: f32, step: f32| {
        let ground = color(page, soil, x, y, step);
        if soil.snow == 0 {
            return ground;
        }
        let tint = [232, 236, 242];
        let snow = Soil { name: "snow", page: SNOW_PAGE, tint, snow: 0, flowers: false };
        let (snow, cover) = (color(white, &snow, x, y, step), snow_cover(soil, x, y));
        [0, 1, 2].map(|i| ground[i] + (snow[i] - ground[i]) * cover)
    };
    // Terrains that share a soil share its tile.
    let mut soils: Vec<Soil> = Vec::new();
    let mut uses = Vec::new();
    for t in landscape.terrains() {
        let soil = terrain_s4(landscape, t.id).thing()?;
        page(soil.page)?;
        let n = soils.iter().position(|s| *s == soil).unwrap_or(soils.len());
        if n == soils.len() {
            soils.push(soil);
        }
        uses.push((t, n));
    }
    let row = TILE + EDGE[1];
    let rows = soils.len().div_ceil(COLUMNS);
    let (width, height) = (COLUMNS * TILE, rows * row + ROAD[1]);
    let corner = |n: usize| (n % COLUMNS * TILE, n / COLUMNS * row);
    let mut still = Picture { width, rgba: vec![0; width * height * 4] };
    let paint = |out: &mut Picture, n: usize, step: f32| -> Option<()> {
        let (soil, (left, top)) = (&soils[n], corner(n));
        let page = page(soil.page)?;
        for y in 0..TILE {
            for x in 0..TILE {
                out.set(left + x, top + y, color(page, soil, x as f32, y as f32, step), 1.0);
            }
        }
        for x in 0..EDGE[0] {
            let reach = 0.25 + 0.75 * fringe(x, EDGE[0], n);
            for y in 0..EDGE[1] {
                let deep = y as f32 / EDGE[1] as f32;
                let c = color(page, soil, x as f32, y as f32, step);
                out.set(left + x, top + TILE + y, c, (reach - deep) * 4.0);
            }
        }
        Some(())
    };
    for n in 0..soils.len() {
        paint(&mut still, n, 0.0)?;
        if soils[n].flowers {
            strew(&mut still, corner(n), &flowers, n);
        }
    }
    // Trodden path, cobbles for donkeys, light water, stony path.
    let roads: [(u8, [u8; 3]); 4] = [
        (20, [250, 235, 210]),
        (21, [255, 250, 240]),
        (WATER_PAGE, [190, 225, 255]),
        (20, [205, 205, 215]),
    ];
    let bottom = rows * row;
    for (n, (number, tint)) in roads.into_iter().enumerate() {
        let soil = Soil { name: "road", page: number, tint, snow: 0, flowers: false };
        let page = page(number)?;
        for x in 0..ROAD[0] {
            let (above, below) = (fringe(x, ROAD[0], 40 + n), fringe(x, ROAD[0], 50 + n));
            for y in 0..ROAD[1] {
                let (deep, half) = (y as f32, ROAD[1] as f32);
                let inside = (deep - above * 7.0).min(half - deep - below * 7.0);
                let c = color(page, &soil, x as f32, y as f32, 0.0);
                still.set(n * ROAD[0] + x, bottom + y, c, inside / 3.0);
            }
        }
    }
    let moves: Vec<usize> =
        (0..soils.len()).filter(|&n| soils[n].page == WATER_PAGE || is_lava(&soils[n])).collect();
    let mut steps = vec![still.rgba.clone()];
    for step in 1..STEPS {
        for &n in &moves {
            paint(&mut still, n, step as f32 / STEPS as f32)?;
        }
        steps.push(still.rgba.clone());
    }
    let terrains = uses
        .into_iter()
        .map(|(t, n)| {
            let (left, top) = corner(n);
            let all = (top..top + TILE).flat_map(|y| {
                let start = (y * width + left) * 4;
                steps[0][start..start + TILE * 4].chunks_exact(4)
            });
            let mut sum = [0u32; 3];
            for p in all {
                for i in 0..3 {
                    sum[i] += p[i] as u32;
                }
            }
            GroundTexture {
                terrain: t.id,
                mapping: Mapping::Repeat { area: area(left, top, [TILE, TILE]), scale: SCALE },
                edge: Some(area(left, top + TILE, EDGE)),
                edge_over: landscape.all_under(t),
                shadow: None,
                even_light: false,
                minimap: sum.map(|s| (s / (TILE * TILE) as u32) as u8),
            }
        })
        .collect();
    Some(Ground {
        width: width as u32,
        height: height as u32,
        pixels: GroundPixels::Rgba(steps),
        length: LENGTH,
        terrains,
        roads: std::array::from_fn(|n| area(n * ROAD[0], bottom, ROAD)),
        road_width: 11.0,
        masked: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tiles_repeat() {
        // A tile further right, below or both is the same place of the page.
        let same = |a: [f32; 2], b: [f32; 2]| {
            (0..2).all(|i| ((a[i] - b[i]) / PAGE as f32).fract().abs() < 1e-4)
        };
        let side = TILE as f32;
        for (x, y) in [(0.0, 0.0), (17.0, 100.0), (190.0, 3.0)] {
            assert!(same(on_page(x, y), on_page(x + side, y)));
            assert!(same(on_page(x, y), on_page(x, y + side)));
            let [a, b] = [on_page(x, y), on_page(x, y + side)].map(|[u, v]| spots(u, v));
            assert!((a - b).abs() < 1e-3 && (0.0..=1.0).contains(&a));
        }
    }

    #[test]
    fn strips_meet_their_beginning() {
        for seed in 0..20 {
            let (first, last) = (fringe(0, 112, seed), fringe(112, 112, seed));
            assert!((first - last).abs() < 1e-4);
            assert!((0..112).all(|x| (0.0..=1.0).contains(&fringe(x, 112, seed))));
        }
    }

    #[test]
    fn every_terrain_has_a_soil() {
        for landscape in Landscape::ALL {
            for t in landscape.terrains() {
                assert!(terrain_s4(landscape, t.id).thing().is_some(), "{landscape:?} {}", t.id);
            }
        }
    }
}
