// SPDX-License-Identifier: GPL-3.0-or-later

//! Drawing the ground: a mask for the slope of each triangle, filled with a
//! texture for its type and light.

use crate::map::{Direction, LAST_WATER, Map};
use crate::{Archive, Picture, Result, content};
use std::collections::HashMap;

/// Pixels between two points, and per step of height.
pub const COLUMN_WIDTH: i32 = 32;
pub const ROW_SHIFT: i32 = 16;
pub const ROW_HEIGHT: i32 = 20;
pub const HEIGHT: i32 = 4;

/// The largest difference in height between neighbours.
pub const MAX_SLOPE: i32 = 4;

pub const WATER_TEXTURE: usize = 292;
/// Three slopes on grass, three on desert and mountain, three on snow.
pub const ROAD_TEXTURES: usize = 300;
pub const WATER_WAY_TEXTURE: usize = 309;

const UP_MASKS: usize = 60;
const DOWN_MASKS: usize = 141;
const ROAD_MASKS: usize = 230;

/// Slopes that cannot be.
const NO: u8 = 0xFF;
/// Brightness from 0 to 7 by the triangle's slope to the right (row) and to
/// the left (column), which are 0 to 8 with 4 for level ground.
const UP_LIGHT: [[u8; 9]; 9] = [
    [0, 1, 3, 6, 7, NO, NO, NO, NO],
    [0, 1, 2, 5, 6, 7, NO, NO, NO],
    [0, 1, 2, 3, 5, 6, 7, NO, NO],
    [0, 1, 2, 3, 4, 5, 6, 7, NO],
    [0, 1, 2, 3, 4, 4, 5, 6, 7],
    [NO, 0, 1, 2, 3, 4, 5, 6, 7],
    [NO, NO, 0, 1, 2, 4, 5, 6, 7],
    [NO, NO, NO, 0, 1, 2, 5, 6, 7],
    [NO, NO, NO, NO, 0, 1, 4, 6, 7],
];
const DOWN_LIGHT: [[u8; 9]; 9] = [
    [0, 0, 0, 0, 0, NO, NO, NO, NO],
    [1, 1, 1, 1, 1, 0, NO, NO, NO],
    [3, 2, 2, 2, 2, 1, 0, NO, NO],
    [6, 5, 3, 3, 3, 2, 1, 0, NO],
    [7, 6, 5, 4, 4, 3, 2, 1, 0],
    [NO, 7, 6, 5, 4, 4, 4, 2, 1],
    [NO, NO, 7, 6, 5, 5, 5, 5, 4],
    [NO, NO, NO, 7, 6, 6, 6, 6, 6],
    [NO, NO, NO, NO, 7, 7, 7, 7, 7],
];

/// Entries of the mask and the texture of a triangle. Draw the masked
/// texture at the triangle's tip.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Triangle {
    pub mask: usize,
    pub texture: usize,
}

/// `tip`, `left` and `right` are the heights of the corners, the last two
/// those below the tip. `None` if neighbours differ by more than 4.
pub fn up_triangle(kind: u8, tip: u8, left: u8, right: u8) -> Option<Triangle> {
    let (tip, left, right) = (tip as i32, left as i32, right as i32);
    triangle(kind, UP_MASKS, &UP_LIGHT, tip - left, tip - right)
}

/// `left` and `right` are the heights of the two corners above the tip.
pub fn down_triangle(kind: u8, tip: u8, left: u8, right: u8) -> Option<Triangle> {
    let (tip, left, right) = (tip as i32, left as i32, right as i32);
    triangle(kind, DOWN_MASKS, &DOWN_LIGHT, left - tip, right - tip)
}

fn triangle(
    kind: u8,
    masks: usize,
    light: &[[u8; 9]; 9],
    left: i32,
    right: i32,
) -> Option<Triangle> {
    let a = usize::try_from(left + MAX_SLOPE).ok()?;
    let b = usize::try_from(right + MAX_SLOPE).ok()?;
    let light = *light.get(b)?.get(a)?;
    if light == NO {
        return None;
    }
    let first = match kind {
        0..=LAST_WATER => WATER_TEXTURE,
        4..=7 => 260,
        8..=10 => 284,
        11..=13 => 268,
        _ => 276,
    };
    let texture = if first == WATER_TEXTURE { first } else { first + light as usize };
    Some(Triangle { mask: masks + a + 9 * b, texture })
}

/// The mask of a piece of road to a neighbour that is `climb` higher. Only
/// the first three directions have one; the others belong to the neighbour. Where to draw it:
/// [`road_place`].
pub fn road_mask(direction: Direction, climb: i32) -> Option<usize> {
    let climb = usize::try_from(MAX_SLOPE - climb).ok().filter(|&c| c < 9)?;
    let direction = direction as usize;
    (direction < 3).then_some(ROAD_MASKS + 9 * direction + climb)
}

/// Where the top left corner of a piece of road is, from the point it starts at.
pub fn road_place(direction: Direction, climb: i32) -> (i32, i32) {
    match direction {
        // The higher end counts.
        Direction::Right => (0, -HEIGHT * climb.max(0) - 2),
        Direction::DownLeft => (-ROW_SHIFT, -2),
        _ => (0, -2),
    }
}

/// Where a point is in the picture of the world, before wrapping around.
pub fn pixel(column: i32, row: i32, height: u8) -> (i32, i32) {
    (
        column * COLUMN_WIDTH - row * ROW_SHIFT,
        row * ROW_HEIGHT - height as i32 * HEIGHT,
    )
}

/// Palette index of a kind of ground on the small map, by the slope to the right from 0 (falling
/// by 8) to 16 (rising by 8).
pub fn color(kind: u8, slope: usize) -> u8 {
    const GRASS: [u8; 17] = [31, 31, 30, 29, 28, 27, 26, 25, 24, 23, 22, 21, 20, 19, 18, 17, 16];
    const DESERT: [u8; 17] = [63, 63, 62, 61, 61, 60, 59, 59, 58, 57, 57, 56, 55, 55, 54, 53, 53];
    const MOUNTAIN: [u8; 17] = [61, 61, 60, 60, 59, 59, 58, 57, 56, 55, 54, 53, 52, 51, 50, 49, 48];
    const SNOW: [u8; 17] = [47, 47, 46, 46, 45, 44, 43, 42, 41, 40, 39, 38, 37, 36, 35, 34, 33];
    let slope = slope.min(16);
    match kind {
        water @ 0..=LAST_WATER => 8 + water,
        4..=7 => GRASS[slope],
        8..=10 => DESERT[slope],
        11..=13 => MOUNTAIN[slope],
        _ => SNOW[slope],
    }
}

/// Palette index of a cell on the small map: the triangle's type and the
/// slope to the right.
pub fn map_color(map: &Map, cell: usize) -> u8 {
    let height = |d| map.cells[map.size.neighbor(cell, d)].height as i32;
    let slope = height(Direction::DownLeft) - height(Direction::Right);
    color(map.cells[cell].up, (slope + 8).clamp(0, 16) as usize)
}

/// The whole world as a small map, one pixel per cell.
pub fn small_map(map: &Map) -> Result<Picture> {
    let mut out = Picture::empty(map.size.columns() as u16, map.size.rows() as u16)?;
    for (cell, pixel) in out.pixels.iter_mut().enumerate() {
        *pixel = Some(map_color(map, cell));
    }
    Ok(out)
}

/// Draws a part of the world as the game shows it, without movement: ground,
/// then trees, stones and other objects with their shadows. `left` and `top`
/// are pixels as in [`pixel`]. Flags and buildings are not part of a [`Map`].
pub fn draw(
    archive: &Archive,
    map: &Map,
    (left, top): (i32, i32),
    (width, height): (u16, u16),
) -> Result<Picture> {
    let mut out = Picture::empty(width, height)?;
    // rows below the picture reach into it when they are high
    let margin = 31 * HEIGHT / ROW_HEIGHT + 2;
    let first_row = top.div_euclid(ROW_HEIGHT) - 1;
    let last_row = (top + height as i32).div_euclid(ROW_HEIGHT) + margin;
    let places: Vec<(i32, i32)> = (first_row..=last_row)
        .flat_map(|row| {
            let first = (left + row * ROW_SHIFT).div_euclid(COLUMN_WIDTH) - 2;
            let last = first + width as i32 / COLUMN_WIDTH + 5;
            (first..=last).map(move |column| (column, row))
        })
        .collect();

    let mut tiles: HashMap<(usize, usize), Picture> = HashMap::new();
    for &(column, row) in &places {
        let cell = map.cell(column, row);
        let right = map.cell(column + 1, row).height;
        let below = map.cell(column, row + 1).height;
        let below_right = map.cell(column + 1, row + 1).height;
        let up = up_triangle(cell.up, cell.height, below, below_right);
        let down = down_triangle(cell.down, below_right, cell.height, right);
        let up_tip = pixel(column, row, cell.height);
        let down_tip = pixel(column + 1, row + 1, below_right);
        for (triangle, (x, y)) in [(up, up_tip), (down, down_tip)] {
            let Some(Triangle { mask, texture }) = triangle else { continue };
            if !tiles.contains_key(&(mask, texture)) {
                let tile = archive.picture(mask)?.cut_out(&archive.picture(texture)?)?;
                tiles.insert((mask, texture), tile);
            }
            out.draw(&tiles[&(mask, texture)], x - left, y - top);
        }
    }

    let mut objects: HashMap<usize, Picture> = HashMap::new();
    for &(column, row) in &places {
        let cell = map.cell(column, row);
        let Some(entry) = content::object::picture(cell.object) else { continue };
        let (x, y) = pixel(column, row, cell.height);
        for entry in [content::shadow(entry), entry] {
            if archive.entry(entry).is_none() {
                continue;
            }
            if !objects.contains_key(&entry) {
                objects.insert(entry, archive.picture(entry)?);
            }
            out.draw(&objects[&entry], x - left, y - top);
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::archive::tests::build;
    use crate::map::{Cell, Size};

    #[test]
    fn triangles() {
        let flat = up_triangle(5, 7, 7, 7).unwrap();
        assert_eq!(flat, Triangle { mask: 100, texture: 264 });
        assert_eq!(down_triangle(12, 7, 7, 7).unwrap(), Triangle { mask: 181, texture: 272 });
        assert_eq!(up_triangle(0, 0, 0, 0).unwrap().texture, WATER_TEXTURE);
        assert_eq!(up_triangle(15, 9, 5, 5).unwrap(), Triangle { mask: 140, texture: 283 });
        // left and right corner differ by more than 4, or one from the tip
        assert_eq!(up_triangle(5, 4, 0, 7), None);
        assert_eq!(down_triangle(5, 0, 5, 1), None);
        assert_eq!(up_triangle(5, 0, 255, 0), None);
        // every possible slope has a light, every other one has none
        for (left, right) in (-4i32..=4).flat_map(|l| (-4..=4).map(move |r| (l, r))) {
            let (l, r) = ((10 + left) as u8, (10 + right) as u8);
            let possible = (left - right).abs() <= 4;
            assert_eq!(up_triangle(5, 10, l, r).is_some(), possible);
            assert_eq!(down_triangle(5, 10, l, r).is_some(), possible);
        }
    }

    #[test]
    fn roads() {
        assert_eq!(road_mask(Direction::Right, -4), Some(238));
        assert_eq!(road_mask(Direction::DownLeft, 4), Some(248));
        assert_eq!((road_mask(Direction::Left, 0), road_mask(Direction::Right, 5)), (None, None));
    }

    #[test]
    fn drawing_wraps_around() {
        // level grass, drawn with 32 x 21 masks that are filled completely
        let picture = |x: i16, y: i16, data: &[u8]| {
            let mut v = vec![2, 0, 32, 0, 21, 0];
            v.extend(x.to_le_bytes());
            v.extend(y.to_le_bytes());
            v.extend(data);
            v
        };
        let full = [0, 255, 0, 255, 0, 162];
        let archive = Archive::parse(build(&[
            (100, picture(-16, 0, &full)),
            (181, picture(-16, -20, &full)),
            (264, picture(0, 0, &[33; 32 * 21])),
        ]))
        .unwrap();
        let size = Size::new(1).unwrap();
        let cell = Cell { height: 3, up: 5, down: 5, ..Cell::default() };
        let mut map = Map { size, cells: vec![cell; size.cells()] };
        for corner in [(0, 0), (-333, -777), (5000, 5000)] {
            let p = draw(&archive, &map, corner, (100, 70)).unwrap();
            assert!(p.pixels.iter().all(|&p| p == Some(33)), "{corner:?}");
        }
        assert_eq!(small_map(&map).unwrap().pixels[0], Some(24));
        map.cells[0].up = 12; // no such texture in this archive
        assert!(draw(&archive, &map, (0, 0), (100, 70)).is_err());
    }
}
