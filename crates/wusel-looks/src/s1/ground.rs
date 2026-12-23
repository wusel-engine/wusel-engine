// SPDX-License-Identifier: GPL-3.0-or-later

//! The land of Settlers I as [`Masked`] ground.

use crate::look::*;
use wusel_formats_s1::content::{effect, palette};
use wusel_formats_s1::ground::{ROAD_TEXTURES, WATER_TEXTURE, WATER_WAY_TEXTURE, down_triangle, road_place, up_triangle};
use wusel_formats_s1::map::Direction;
use wusel_formats_s1::picture::{Kind, Picture};
use wusel_formats_s1::{Archive, Palette, Result};

/// Entries of the masks: upright, upside down, roads.
const MASKS: [(usize, usize); 3] = [(60, 81), (141, 81), (230, 27)];
/// Pictures of the ground: grass, mountain, snow, desert in eight shades each, water, roads.
const FIRST_GROUND: usize = 260;
const KINDS: u8 = 16;
const NONE: u8 = 255;

/// The three shades of a road (and of the posts at the border) by its climb: the steeper, the
/// darker.
pub fn shade(climb: i32) -> usize {
    match climb.abs() {
        0..=1 => 0,
        2 => 1,
        _ => 2,
    }
}

/// Roads and posts have pictures for grass, for desert and mountain, and for snow.
pub fn group(kind: u8) -> usize {
    match kind {
        0..=7 => 0,
        8..=13 => 1,
        _ => 2,
    }
}

fn mask(p: &Picture, bytes: impl Fn(Option<u8>) -> Vec<u8>) -> Mask {
    Mask {
        width: p.width as u32,
        height: p.height as u32,
        at: [p.x as i32, p.y as i32],
        pixels: p.pixels.iter().flat_map(|&p| bytes(p)).collect(),
    }
}

pub fn make(archive: &Archive) -> Result<Ground> {
    let colors = archive.palette(palette::GAME)?;
    let mut masks = Vec::new();
    for (first, count) in MASKS {
        for entry in first..first + count {
            // Slopes that cannot be have none.
            let empty = Picture { kind: Kind::Mask, ..Picture::empty(1, 1)? };
            let p = if archive.entry(entry).is_some() { archive.picture(entry)? } else { empty };
            masks.push(mask(&p, |p| vec![p.map_or(0, |_| 255)]));
        }
    }
    let roads = [Direction::Right, Direction::DownRight, Direction::DownLeft];
    for (i, mask) in masks[2 * 81..].iter_mut().enumerate() {
        let (x, y) = road_place(roads[i / 9], 4 - (i % 9) as i32);
        mask.at = [x, y];
    }
    let mut grounds = Vec::new();
    let mut layers = [None; 64];
    let mut size = [0; 2];
    for entry in (FIRST_GROUND..=WATER_TEXTURE).chain(ROAD_TEXTURES..=WATER_WAY_TEXTURE) {
        let p = archive.picture(entry)?;
        layers[entry - FIRST_GROUND] = Some(grounds.len() as u8);
        size = [p.width as u32, p.height as u32];
        grounds.push(p.pixels.iter().flat_map(|p| rgba(&colors, *p)).collect());
    }
    let layer = |entry: usize| layers[entry - FIRST_GROUND].unwrap_or(NONE);
    let mut choice = Vec::new();
    for kind in 0..KINDS {
        for number in 0..81u8 {
            // Heights around 10 with these slopes.
            let (left, right) = (14 - number % 9, 14 - number / 9);
            choice.push(up_triangle(kind, 10, left, right).map_or(NONE, |t| layer(t.texture)));
        }
        for number in 0..81u8 {
            let (left, right) = (6 + number % 9, 6 + number / 9);
            choice.push(down_triangle(kind, 10, left, right).map_or(NONE, |t| layer(t.texture)));
        }
        for number in 0..27 {
            choice.push(layer(match kind {
                0..=3 => WATER_WAY_TEXTURE,
                _ => ROAD_TEXTURES + group(kind) * 3 + shade(number % 9 - 4),
            }));
        }
    }
    let wave = |n| {
        let p = archive.picture(effect::WAVE + n)?;
        Ok(mask(&p, |p| rgba(&colors, p).to_vec()))
    };
    let waves = (0..16).map(wave).collect::<Result<Vec<_>>>()?;
    let small = (0..KINDS).map(|kind| ramp(&colors, kind)).collect();
    let nowhere = Area { x: 0.0, y: 0.0, width: 1.0, height: 1.0 };
    let terrains = (0..KINDS).map(|kind| GroundTexture {
        terrain: kind,
        mapping: Mapping::Repeat { area: nowhere, scale: 1.0 },
        edge: None,
        edge_priority: 0,
        even_light: false,
        minimap: ramp(&colors, kind)[8],
    });
    Ok(Ground {
        width: 1,
        height: 1,
        pixels: GroundPixels::Rgba(vec![vec![0; 4]]),
        length: 1,
        terrains: terrains.collect(),
        roads: [nowhere; 4],
        road_width: 6.0,
        shadow_on_water: None,
        masked: Some(Masked { masks, grounds, size, choice, waves, small }),
    })
}

fn rgba(colors: &Palette, p: Option<u8>) -> [u8; 4] {
    p.map_or([0; 4], |p| {
        let [r, g, b] = colors.colors[p as usize];
        [r, g, b, 255]
    })
}

/// The colours of a kind of ground on the small map, from falling to rising land.
fn ramp(colors: &Palette, kind: u8) -> [[u8; 3]; 17] {
    std::array::from_fn(|slope| colors.colors[wusel_formats_s1::ground::color(kind, slope) as usize])
}
