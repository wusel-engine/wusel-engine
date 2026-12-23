// SPDX-License-Identifier: GPL-3.0-or-later

//! The ground of Settlers IV. Its map has the same triangles as that of Settlers III and nearly
//! the same landscapes with the same borders between them, so its own rules choose the pictures.

use super::Source;
use wusel_formats::landtex::{self, LandTextures};
use wusel_formats_s3::contents::Landscape;
use wusel_view_s3::look::{Ground, GroundPart, GroundTexture, GroundTriangle};

/// Points across a page that shows one landscape only.
const REPEAT: i32 = 8;
/// Side of a page in pixels.
const PAGE: f32 = 256.0;
/// Side of the cells with borders: a hexagon of six triangles in each.
const CELL: f32 = 64.0;
/// The pages after these are the same in the colours of the Dark Tribe.
const PAGES: usize = landtex::PAGES / 2;
/// Grass, if nothing else fits.
const GRASS: u8 = 0;

/// The number that Settlers IV has for a landscape.
fn terrain(landscape: Landscape) -> u8 {
    use Landscape as L;
    match landscape {
        L::Water1 => 0,
        L::Water2 => 1,
        L::Water3 => 2,
        L::Water4 => 3,
        L::Water5 => 4,
        L::Water6 => 5,
        L::Water7 => 6,
        L::Water8 => 7,
        L::Grass | L::DryGrass => 16,
        L::Mountainborderouter => 17,
        L::Mountainborder => 33,
        L::Mountain => 32,
        L::Snowborderouter => 35,
        L::Snowborder => 129,
        L::Snow => 128,
        L::Desertborderouter => 20,
        L::Desertborder => 65,
        // (Settlers IV does not show where the desert has been levelled)
        L::Desert | L::FlattenedDesert | L::SharpFlattenedDesert => 64,
        L::Moorborderouter => 21,
        L::Moorborder => 81,
        L::Moor => 80,
        L::Mudborderouter => 23,
        L::Mudborder => 145,
        L::Mud => 144,
        L::Sand => 48,
        L::Earth | L::DryEarth | L::Flattened | L::Road => 28,
        L::Gravel => 29,
        L::River1 => 96,
        L::River2 => 97,
        L::River3 => 98,
        L::River4 => 99,
    }
}

pub fn make(source: &Source) -> Option<Ground> {
    let pages = LandTextures::open(source.files().gfx_folder(), 2, true).ok()?;
    let side = pages.size;
    let whole = |p: &Vec<u8>| p.len() == (side * side * 4) as usize;
    if side as f32 != PAGE || !pages.pages.iter().all(whole) {
        return None;
    }
    let texture = |mut rgba: Vec<u8>| {
        rgba.chunks_exact_mut(4).for_each(|p| p[3] = 255);
        GroundTexture { width: side, height: side, rgba }
    };
    Some(Ground { textures: pages.pages.into_iter().take(PAGES).map(texture).collect() })
}

/// The corners of one of the six triangles of a hexagon, in halves of a side of its cell.
/// `odd`: the corner in its middle. Turned as the triangle on the map.
fn wedge([x, y]: [f32; 2], up: bool, odd: usize) -> [[f32; 2]; 3] {
    let middle = [32.0, 32.0];
    let (top_left, top_right) = ([16.0, 0.0], [48.0, 0.0]);
    let (left, right) = ([0.0, 32.0], [CELL, 32.0]);
    let (low_left, low_right) = ([16.0, CELL], [48.0, CELL]);
    // up: tip, left, right; down: left, tip, right
    let corners = match (up, odd) {
        (true, 0) => [middle, low_left, low_right],
        (true, 1) => [top_right, middle, right],
        (true, _) => [top_left, left, middle],
        (false, 0) => [middle, low_right, right],
        (false, 1) => [top_left, middle, top_right],
        (false, _) => [left, low_left, middle],
    };
    corners.map(|[a, b]| [x + a, y + b])
}

/// Which picture lies on a triangle.
pub fn part(what: &GroundTriangle) -> GroundPart {
    let GroundTriangle { x, y, up, corners } = *what;
    let types = corners.map(terrain);
    let everywhere = |page: u8| {
        // Of the page that repeats: never below 0.
        let (left, top) = ((x * 2 - y).rem_euclid(REPEAT * 2), y.rem_euclid(REPEAT));
        let at = |dx: i32, dy: i32| {
            let step = PAGE / REPEAT as f32;
            let across = (left + dx * 2 - dy + 1) as f32 / 2.0;
            [across * step, (top + dy) as f32 * step]
        };
        let at = match up {
            true => [at(0, 0), at(0, 1), at(1, 1)],
            false => [at(0, 0), at(1, 1), at(1, 0)],
        };
        GroundPart { texture: page as u16, at }
    };
    let border = |pair: u8, single: u8, odd: usize| {
        let t = landtex::transition(pair, single)?;
        let row = t.cell_y + (t.alt_row && x.rem_euclid(2) == 1) as u8;
        let corner = [t.cell_x as f32 * CELL, row as f32 * CELL];
        Some(GroundPart { texture: t.page as u16, at: wedge(corner, up, odd) })
    };
    let [a, b, c] = types;
    let found = if a == b && b == c {
        landtex::big_tile_page(a).map(everywhere).or_else(|| border(a, a, 0))
    } else {
        let mixed = a != b && b != c && a != c;
        (0..3).rev().find_map(|odd| {
            let (one, two) = (types[(odd + 1) % 3], types[(odd + 2) % 3]);
            if one == two || mixed { border(one, types[odd], odd) } else { None }
        })
    };
    found.unwrap_or_else(|| {
        let page = types.iter().find_map(|&t| landtex::big_tile_page(t));
        everywhere(page.unwrap_or(GRASS))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn triangle(x: i32, y: i32, up: bool, corners: [Landscape; 3]) -> GroundTriangle {
        GroundTriangle { x, y, up, corners }
    }

    #[test]
    fn one_landscape_goes_on_from_triangle_to_triangle() {
        let same = |a: [f32; 2], b: [f32; 2]| {
            [0, 1].into_iter().all(|i| ((a[i] - b[i]) / PAGE).fract().abs() < 1e-4)
        };
        for (x, y) in [(3, 5), (7, 7), (15, 16), (0, 0)] {
            let part = |x, y, up| part(&triangle(x, y, up, [Landscape::Grass; 3])).at;
            let (up, down) = (part(x, y, true), part(x, y, false));
            assert!(up.iter().chain(&down).flatten().all(|v| (0.0..4096.0).contains(v)));
            assert!(same(up[0], down[0]) && same(up[2], down[1]));
            // the neighbour on the right begins where this one ends
            assert!(same(down[2], part(x + 1, y, true)[0]));
            assert!(same(up[1], part(x, y + 1, true)[0]));
        }
    }

    #[test]
    fn borders_have_their_odd_corner_in_the_middle() {
        use Landscape::{Grass, Mountainborderouter as Hill};
        for up in [true, false] {
            for odd in 0..3 {
                let corners = std::array::from_fn(|i| if i == odd { Hill } else { Grass });
                let part = part(&triangle(4, 4, up, corners));
                let t = landtex::transition(16, 17).unwrap();
                assert_eq!(part.texture, t.page as u16);
                let middle = [t.cell_x as f32 * CELL + 32.0, t.cell_y as f32 * CELL + 32.0];
                assert_eq!(part.at[odd], middle);
            }
        }
    }

    #[test]
    fn neighbours_in_the_original_have_a_border() {
        use Landscape::*;
        for pair in [
            [Grass, Sand],
            [Sand, Water1],
            [Grass, Mountainborderouter],
            [Mountainborderouter, Mountainborder],
            [Mountainborder, Mountain],
            [Mountain, Snowborderouter],
            [Snowborderouter, Snowborder],
            [Snowborder, Snow],
            [Grass, Moorborderouter],
            [Moorborderouter, Moorborder],
            [Moorborder, Moor],
            [Grass, Mudborderouter],
            [Mudborder, Mud],
            [Grass, Desertborderouter],
            [Desertborder, Desert],
            [Grass, River1],
            [Grass, Flattened],
            [Water7, Water8],
        ] {
            for [a, b] in [pair, [pair[1], pair[0]]] {
                assert!(landtex::transition(terrain(a), terrain(b)).is_some(), "{a:?} {b:?}");
            }
        }
    }
}
