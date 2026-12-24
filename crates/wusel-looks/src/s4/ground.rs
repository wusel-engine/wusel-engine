// SPDX-License-Identifier: GPL-3.0-or-later

//! The ground of Settlers IV for the terrains of Settlers II.
//!
//! Settlers IV lays a texture of 256x256 pixels over 8x8 cells of its slanting
//! grid. Seen on the screen it is 192 pixels wide, 96 high, and every
//! repetition below is half a width further left. A tile of 192x192 pixels is
//! a rectangle of it that can be repeated straight on.

use super::files::{Files, set};
use super::pictures;
use super::place::SCALE;
use crate::atlas::{self, PAGE, Pages, Plan, glow, wave};
use crate::equals::{SNOW_PAGE, Soil, terrain_s4};
use crate::look::{Ground, Image};
use crate::picture::brightness;
use wusel_formats::defines;
use wusel_formats::landtex::LandTextures;
use wusel_formats_s2::terrain::Landscape;

/// Side of a tile in pixels.
const TILE: usize = 192;
const WATER_PAGE: u8 = 4;

/// Colour of a page at a point in pixels of the page.
fn sample(page: &[u8], u: f32, v: f32) -> [f32; 3] {
    let (x, y) = (u.floor() as i32 & 255, v.floor() as i32 & 255);
    let i = (y as usize * PAGE + x as usize) * 4;
    [page[i], page[i + 1], page[i + 2]].map(f32::from)
}

/// Where the pixel of a tile lies on its page.
fn on_page([x, y]: [f32; 2]) -> [f32; 2] {
    let row = y / 12.0;
    [(x / 24.0 + row / 2.0) * 32.0, row * 32.0]
}

fn is_lava(soil: &Soil) -> bool {
    soil.name == "lava"
}

impl Pages for LandTextures {
    fn color(&self, soil: &Soil, [x, y]: [f32; 2], step: f32) -> [f32; 3] {
        let page = &self.pages[soil.page as usize];
        // The page is squeezed to a third of its height: take the average.
        const FINE: usize = 3;
        let mut sum = [0.0; 3];
        for n in 0..FINE {
            let [mut u, mut v] = on_page([x + 0.5, y + (n as f32 + 0.5) / FINE as f32]);
            let wave = wave([u, v], step);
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
            return glow(brightness(&sum.map(|c| c as u8)) as f32, wave(on_page([x, y]), step));
        }
        [0, 1, 2].map(|i| (sum[i] * soil.tint[i] as f32 / 255.0).min(255.0))
    }

    fn on_page(&self, at: [f32; 2]) -> [f32; 2] {
        on_page(at)
    }

    fn moves(&self, soil: &Soil) -> bool {
        soil.page == WATER_PAGE || is_lava(soil)
    }
}

pub fn make(files: &Files, landscape: Landscape) -> Option<Ground> {
    let pages = LandTextures::open(files.gfx_folder(), 2, true).ok()?;
    if pages.size as usize != PAGE {
        return None;
    }
    let whole = |soil: &Soil| {
        pages.pages.get(soil.page as usize).is_some_and(|p| p.len() == PAGE * PAGE * 4)
    };
    let flowers: Vec<Image> = ["FLOWER1", "FLOWER2", "FLOWER3", "FLOWER4"]
        .iter()
        .filter_map(|name| {
            let name = format!("OBJECT_{name}_OBJECT");
            let job = super::number(defines::MAP_OBJECT_ANIMATION_JOBS, &name)?;
            let first = files.set(set::OBJECTS)?.frames(job, 0)?.first;
            pictures::load(files, pictures::Picture::new(set::OBJECTS, first).id())
        })
        .collect();
    let plain = |name, page, tint| Soil { name, page, tint, snow: 0, flowers: false };
    let plan = Plan {
        tile: [TILE; 2],
        edge: [112, 28],
        road: [112, 24],
        scale: SCALE,
        snow: plain("snow", SNOW_PAGE, [232, 236, 242]),
        roads: [
            plain("road", 20, [250, 235, 210]),
            plain("road", 21, [255, 250, 240]),
            plain("road", WATER_PAGE, [190, 225, 255]),
            plain("road", 20, [205, 205, 215]),
        ],
    };
    if !whole(&plan.snow) || !plan.roads.iter().all(whole) {
        return None;
    }
    let soil = |t| terrain_s4(landscape, t).thing().filter(whole);
    atlas::make(landscape, &plan, &pages, soil, &flowers)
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
        for [x, y] in [[0.0, 0.0], [17.0, 100.0], [190.0, 3.0]] {
            assert!(same(on_page([x, y]), on_page([x + side, y])));
            assert!(same(on_page([x, y]), on_page([x, y + side])));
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
