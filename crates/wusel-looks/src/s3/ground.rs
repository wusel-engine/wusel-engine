// SPDX-License-Identifier: GPL-3.0-or-later

//! The ground of Settlers III for the terrains of Settlers II.
//!
//! Settlers III lays its textures straight on the screen: they are squeezed from 16 to 9 pixels
//! downwards, as a row of its points is 9 high, and repeat after 128 pixels (water after 32). So a
//! tile of 128x72 of its land pixels repeats, here with two pixels for each.

use super::{Original, image};
use crate::atlas::{self, PAGE, Pages, Plan, glow, wave};
use crate::equals::{Soil, soil_of_three, terrain_s3};
use crate::look::{Ground, Image};
use crate::picture::{self, brightness};
use wusel_formats_s2::terrain::Landscape;
use wusel_formats_s3::contents::Landscape as Three;
use wusel_view_s3::look::{self as three, GroundTexture, Look as _};

const TILE: [usize; 2] = [256, 144];
/// Land pixels of Settlers III that a pixel of a tile covers.
const FINE: f32 = 0.5;
/// How large they are here: more than [`super::SCALE`], so that one sees less that they repeat.
const SCALE: f32 = 0.9;
/// Pixels after which every texture repeats.
const PERIOD: f32 = 128.0;

struct Textures {
    all: Vec<GroundTexture>,
}

fn is_water(soil: &Soil) -> bool {
    soil.name == "murky water" || (Three::Water8.texture()..=Three::Water1.texture()).contains(&(soil.page as u16))
}

fn is_lava(soil: &Soil) -> bool {
    soil.name == "lava"
}

/// Takes the large light and dark areas out of a texture, which show as stripes over the whole land
/// where it repeats; what is smaller than a bush stays.
fn level(texture: &mut GroundTexture) {
    const REACH: usize = 14;
    let width = texture.width as usize;
    let (w, h) = (width.min(PERIOD as usize), (texture.height as usize).min(PERIOD as usize));
    let mut light = vec![0.0; w * h];
    for (i, light) in light.iter_mut().enumerate() {
        let p = &texture.rgba[(i / w * width + i % w) * 4..][..3];
        *light = p.iter().map(|c| f32::from(*c)).sum::<f32>() / 3.0;
    }
    let mean = light.iter().sum::<f32>() / light.len() as f32;
    // Three means over a neighbourhood, one after the other, are nearly a soft blur.
    for _ in 0..3 {
        for across in [true, false] {
            let near = |i: usize, by: usize| match across {
                true => i / w * w + (i % w + w + by - REACH) % w,
                false => (i / w + h + by - REACH) % h * w + i % w,
            };
            let mean = |i: usize| (0..=2 * REACH).map(|by| light[near(i, by)]).sum::<f32>() / (2 * REACH + 1) as f32;
            light = (0..w * h).map(mean).collect();
        }
    }
    let height = texture.height as usize;
    for (i, p) in texture.rgba.chunks_exact_mut(4).enumerate().take(width * height) {
        let around = light[i / width % h * w + i % width % w];
        let factor = mean / around.max(1.0);
        p[..3].iter_mut().for_each(|c| *c = (f32::from(*c) * factor).min(255.0) as u8);
    }
}

/// Where the pixel of a tile lies on its texture.
fn on_texture([x, y]: [f32; 2]) -> [f32; 2] {
    [x * FINE, y * FINE * 16.0 / 9.0]
}

/// Between the four nearest pixels; the texture repeats.
fn sample(texture: &GroundTexture, u: f32, v: f32) -> [f32; 3] {
    let (w, h) = (texture.width as usize, texture.height as usize);
    // Larger textures have one cell more than their period.
    let size = |n: usize| if n > 128 { 128 } else { n };
    let (w_, h_) = (size(w) as i32, size(h) as i32);
    let (u, v) = (u - 0.5, v - 0.5);
    let (x, y) = (u.floor(), v.floor());
    let (dx, dy) = (u - x, v - y);
    let at = |x: i32, y: i32| {
        let i = (y.rem_euclid(h_) as usize * w + x.rem_euclid(w_) as usize) * 4;
        [0, 1, 2].map(|c| texture.rgba[i + c] as f32)
    };
    let (x, y) = (x as i32, y as i32);
    let (a, b, c, d) = (at(x, y), at(x + 1, y), at(x, y + 1), at(x + 1, y + 1));
    [0, 1, 2].map(|i| {
        let above = a[i] + (b[i] - a[i]) * dx;
        let below = c[i] + (d[i] - c[i]) * dx;
        above + (below - above) * dy
    })
}

impl Pages for Textures {
    fn color(&self, soil: &Soil, at: [f32; 2], step: f32) -> [f32; 3] {
        let [mut u, mut v] = on_texture([at[0] + 0.5, at[1] + 0.5]);
        let wave = wave(self.on_page(at), step);
        if is_water(soil) {
            (u, v) = (u + wave * 1.5, v + wave * 2.5);
        }
        let c = sample(&self.all[soil.page as usize], u, v);
        if is_lava(soil) {
            return glow(brightness(&c.map(|c| c as u8)) as f32, wave);
        }
        let light = if is_water(soil) { 1.0 + wave * 0.04 } else { 1.0 };
        [0, 1, 2].map(|i| (c[i] * light * soil.tint[i] as f32 / 255.0).min(255.0))
    }

    fn on_page(&self, at: [f32; 2]) -> [f32; 2] {
        on_texture(at).map(|v| v / PERIOD * PAGE as f32)
    }

    fn moves(&self, soil: &Soil) -> bool {
        is_water(soil) || is_lava(soil)
    }
}

pub fn make(original: &Original, landscape: Landscape) -> Option<Ground> {
    let mut textures = Textures { all: original.ground()?.textures };
    let whole = |soil: &Soil| {
        textures.all.get(soil.page as usize).is_some_and(|t| {
            t.width >= 32 && t.height >= 32 && t.rgba.len() as u32 == t.width * t.height * 4
        })
    };
    // Single flowers and larger beds.
    let flowers: Vec<Image> = [50, 51, 50, 52]
        .into_iter()
        .filter_map(|number| {
            let mut parts = three::Parts::default();
            let flower = three::NatureInfo::Decoration(number);
            original.nature(&flower, three::Moment::default(), &mut parts).then_some(())?;
            let part = parts.list.iter().find(|p| !p.shadow)?;
            picture::crop(&image(original.image(part.picture)?))
        })
        .collect();
    let plan = Plan {
        tile: TILE,
        edge: [112, 28],
        road: [112, 24],
        scale: FINE * SCALE,
        snow: soil_of_three("snow", Three::Snow, [250, 252, 255]),
        roads: [
            soil_of_three("road", Three::Flattened, [255; 3]),
            soil_of_three("road", Three::Gravel, [255; 3]),
            soil_of_three("road", Three::Water1, [215, 240, 255]),
            soil_of_three("road", Three::Flattened, [205, 205, 215]),
        ],
    };
    let usable: Vec<usize> = landscape
        .terrains()
        .iter()
        .filter_map(|t| terrain_s3(landscape, t.id).thing().filter(whole))
        .map(|soil| soil.page as usize)
        .collect();
    if !whole(&plan.snow) || !plan.roads.iter().all(whole) {
        return None;
    }
    let solid = |soil: &Soil| !is_water(soil) && !is_lava(soil);
    let mut uneven: Vec<usize> = landscape
        .terrains()
        .iter()
        .filter_map(|t| terrain_s3(landscape, t.id).thing().filter(solid))
        .map(|soil| soil.page as usize)
        .filter(|n| usable.contains(n))
        .collect();
    uneven.sort_unstable();
    uneven.dedup();
    uneven.into_iter().for_each(|n| level(&mut textures.all[n]));
    let soil = |t| terrain_s3(landscape, t).thing().filter(|soil: &Soil| usable.contains(&(soil.page as usize)));
    atlas::make(landscape, &plan, &textures, soil, &flowers)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stripes_go_and_grass_stays() {
        let light = |x: usize, y: usize| if x < 64 { 80 } else { 120 } + if (x + y) % 2 == 0 { 20 } else { 0 };
        let rgba = (0..128 * 128).flat_map(|i| [light(i % 128, i / 128) as u8; 4]).collect();
        let mut texture = GroundTexture { width: 128, height: 128, rgba };
        level(&mut texture);
        let mean = |x: usize| (0..32).map(|i| u32::from(texture.rgba[(i / 8 * 128 + x + i % 8) * 4])).sum::<u32>() / 32;
        assert!(mean(28).abs_diff(mean(92)) < 6, "{} {}", mean(28), mean(92));
        let grass = |x: usize| texture.rgba[x * 4].abs_diff(texture.rgba[x * 4 + 4]);
        assert!(grass(28) > 12 && grass(92) > 12);
    }

    #[test]
    fn tiles_repeat() {
        let [u, v] = on_texture(TILE.map(|t| t as f32));
        assert!((u - PERIOD).abs() < 1e-3 && (v - PERIOD).abs() < 1e-3, "{u} {v}");
    }

    #[test]
    fn every_terrain_has_a_soil() {
        for landscape in Landscape::ALL {
            for t in landscape.terrains() {
                assert!(terrain_s3(landscape, t.id).thing().is_some(), "{landscape:?} {}", t.id);
            }
        }
    }
}
