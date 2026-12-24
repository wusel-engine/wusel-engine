// SPDX-License-Identifier: GPL-3.0-or-later

//! The ground of one game for the terrains of Settlers II: one picture with a tile for every soil
//! that repeats straight on, a fringed strip for the seams below each, and the roads.

use crate::equals::Soil;
use crate::look::{Area, Ground, GroundPixels, GroundTexture, Image, Mapping};
use wusel_formats_s2::terrain::Landscape;

/// Pixels per side of the pages that the soils' patches of snow repeat with.
pub const PAGE: usize = 256;
/// Tiles side by side in the picture.
const COLUMNS: usize = 5;
/// Steps and milliseconds of moving water and lava.
const STEPS: usize = 6;
const LENGTH: u32 = 2400;

/// The textures of a game.
pub trait Pages {
    /// The colour of one pixel of a soil's tile. `step`: 0-1 of the animation.
    fn color(&self, soil: &Soil, at: [f32; 2], step: f32) -> [f32; 3];
    /// Where the pixel of a tile lies on a page that repeats after [`PAGE`] pixels.
    fn on_page(&self, at: [f32; 2]) -> [f32; 2];
    /// Water and lava.
    fn moves(&self, soil: &Soil) -> bool;
}

/// Sizes in pixels.
pub struct Plan {
    pub tile: [usize; 2],
    /// Strips over seams between terrains; 56x14 land pixels.
    pub edge: [usize; 2],
    /// Strips of road from node to node.
    pub road: [usize; 2],
    /// Land pixels that a pixel of a tile covers.
    pub scale: f32,
    /// Fresh snow, also for the patches of [`Soil::snow`].
    pub snow: Soil,
    /// Trodden path, cobbles for donkeys, light water, stony path.
    pub roads: [Soil; 4],
}

/// Smooth waves that repeat with the page and with the animation.
pub fn wave([u, v]: [f32; 2], step: f32) -> f32 {
    use std::f32::consts::TAU;
    ((u * 2.0 + v) / PAGE as f32 * TAU + step * TAU).sin()
        + ((v * 3.0 - u) / PAGE as f32 * TAU - step * TAU).sin()
}

/// The glow of lava by its brightness.
pub fn glow(light: f32, wave: f32) -> [f32; 3] {
    let heat = ((light - 118.0) / 60.0 + wave * 0.12).clamp(0.0, 1.0);
    [70.0 + 185.0 * heat, 18.0 + 170.0 * heat * heat, 10.0 + 50.0 * heat.powi(4)]
}

/// Strews flowers over a tile, half as large as they stand alone. They also
/// cross its borders, so that nothing shows where it is repeated.
fn strew(
    out: &mut Picture,
    corner: (usize, usize),
    tile: [usize; 2],
    flowers: &[Image],
    seed: usize,
) {
    const CELL: usize = 32;
    let side = tile.map(|t| t.div_ceil(CELL));
    for n in 0..side[0] * side[1] {
        let luck = |k: usize| noise(n, seed * 10 + k);
        let which = (luck(0) * flowers.len() as f32 * 3.0) as usize;
        let Some(flower) = flowers.get(which) else { continue };
        let shift = |k| (luck(k) * CELL as f32) as usize;
        let (left, top) = (n % side[0] * CELL + shift(1), n / side[0] * CELL + shift(2));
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
                let at = (corner.0 + (left + x) % tile[0], corner.1 + (top + y) % tile[1]);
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
fn spots([u, v]: [f32; 2]) -> f32 {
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
fn snow_cover(soil: &Soil, on_page: [f32; 2]) -> f32 {
    // Most spots are of middle height: a little more contrast.
    let spot = (spots(on_page) - 0.5) * 1.7 + 0.5;
    ((soil.snow as f32 / 100.0 - spot) * 5.0 + 0.5).clamp(0.0, 1.0)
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

/// `soil`: that of a terrain by its number in map files.
pub fn make(
    landscape: Landscape,
    plan: &Plan,
    pages: &dyn Pages,
    soil: impl Fn(u8) -> Option<Soil>,
    flowers: &[Image],
) -> Option<Ground> {
    let Plan { tile, edge, road, .. } = *plan;
    // A soil with the snow on it.
    let color = |soil: &Soil, at: [f32; 2], step: f32| {
        let ground = pages.color(soil, at, step);
        if soil.snow == 0 {
            return ground;
        }
        let (snow, cover) = (pages.color(&plan.snow, at, step), snow_cover(soil, pages.on_page(at)));
        [0, 1, 2].map(|i| ground[i] + (snow[i] - ground[i]) * cover)
    };
    // Terrains that share a soil share its tile.
    let mut soils: Vec<Soil> = Vec::new();
    let mut uses = Vec::new();
    for t in landscape.terrains() {
        let soil = soil(t.id)?;
        let n = soils.iter().position(|s| *s == soil).unwrap_or(soils.len());
        if n == soils.len() {
            soils.push(soil);
        }
        uses.push((t, n));
    }
    let row = tile[1] + edge[1];
    let rows = soils.len().div_ceil(COLUMNS);
    let (width, height) = (COLUMNS * tile[0], rows * row + road[1]);
    let corner = |n: usize| (n % COLUMNS * tile[0], n / COLUMNS * row);
    let mut still = Picture { width, rgba: vec![0; width * height * 4] };
    let paint = |out: &mut Picture, n: usize, step: f32| {
        let (soil, (left, top)) = (&soils[n], corner(n));
        for y in 0..tile[1] {
            for x in 0..tile[0] {
                out.set(left + x, top + y, color(soil, [x as f32, y as f32], step), 1.0);
            }
        }
        for x in 0..edge[0] {
            let reach = 0.25 + 0.75 * fringe(x, edge[0], n);
            for y in 0..edge[1] {
                let deep = y as f32 / edge[1] as f32;
                let c = color(soil, [x as f32, y as f32], step);
                out.set(left + x, top + tile[1] + y, c, (reach - deep) * 4.0);
            }
        }
    };
    for n in 0..soils.len() {
        paint(&mut still, n, 0.0);
        if soils[n].flowers {
            strew(&mut still, corner(n), tile, flowers, n);
        }
    }
    let bottom = rows * row;
    for (n, soil) in plan.roads.iter().enumerate() {
        for x in 0..road[0] {
            let (above, below) = (fringe(x, road[0], 40 + n), fringe(x, road[0], 50 + n));
            for y in 0..road[1] {
                let (deep, half) = (y as f32, road[1] as f32);
                let inside = (deep - above * 7.0).min(half - deep - below * 7.0);
                let c = color(soil, [x as f32, y as f32], 0.0);
                still.set(n * road[0] + x, bottom + y, c, inside / 3.0);
            }
        }
    }
    let moves: Vec<usize> = (0..soils.len()).filter(|&n| pages.moves(&soils[n])).collect();
    let mut steps = vec![still.rgba.clone()];
    for step in 1..STEPS {
        for &n in &moves {
            paint(&mut still, n, step as f32 / STEPS as f32);
        }
        steps.push(still.rgba.clone());
    }
    let terrains = uses
        .into_iter()
        .map(|(t, n)| {
            let (left, top) = corner(n);
            let all = (top..top + tile[1]).flat_map(|y| {
                let start = (y * width + left) * 4;
                steps[0][start..start + tile[0] * 4].chunks_exact(4)
            });
            let mut sum = [0u32; 3];
            for p in all {
                for i in 0..3 {
                    sum[i] += p[i] as u32;
                }
            }
            GroundTexture {
                terrain: t.id,
                mapping: Mapping::Repeat { area: area(left, top, tile), scale: plan.scale },
                edge: Some(area(left, top + tile[1], edge)),
                edge_over: landscape.all_under(t),
                shadow: None,
                even_light: false,
                minimap: sum.map(|s| (s / (tile[0] * tile[1]) as u32) as u8),
            }
        })
        .collect();
    Some(Ground {
        width: width as u32,
        height: height as u32,
        pixels: GroundPixels::Rgba(steps),
        length: LENGTH,
        terrains,
        roads: std::array::from_fn(|n| area(n * road[0], bottom, road)),
        road_width: 11.0,
        masked: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spots_repeat() {
        for at in [[0.0, 0.0], [17.0, 100.0], [190.0, 3.0]] {
            let [a, b] = [at, [at[0] + PAGE as f32, at[1] - PAGE as f32]].map(spots);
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
}
