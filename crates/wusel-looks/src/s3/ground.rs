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
    (Three::Water8.texture()..=Three::Water1.texture()).contains(&(soil.page as u16))
}

fn is_lava(soil: &Soil) -> bool {
    soil.name == "lava"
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
    let textures = Textures { all: original.ground()?.textures };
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
    if !whole(&plan.snow) || !plan.roads.iter().all(whole) {
        return None;
    }
    let soil = |t| terrain_s3(landscape, t).thing().filter(whole);
    atlas::make(landscape, &plan, &textures, soil, &flowers)
}

#[cfg(test)]
mod tests {
    use super::*;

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
