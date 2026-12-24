// Ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
// Copyright (c) 2015 - 2017
// The original is under the MIT License, see NOTICE.md.

//! The ground: which texture belongs where.
//!
//! The ground is a grid of points; each point `(x, y)` is the top of a
//! triangle pointing up and the left corner of one pointing down. Textures of
//! the ground types repeat over a larger area; where two types meet, a border
//! picture is used, whose two triangles are chosen by the orientation.
//! [`atlas`] puts all pictures into one texture, [`triangles`] says which part
//! of it a triangle shows.

use super::Landscape;
use crate::{Result, gfx::DatFile, picture::Picture};
use Landscape::*;

/// DAT file with the ground textures.
pub const FILE: u8 = 0;

/// Side of the texture made by [`atlas`].
pub const ATLAS_SIZE: u32 = 1024;
const GRID: u32 = 32;
/// Width and height of a triangle in texture pixels.
const UNIT: f32 = 16.0;

impl Landscape {
    /// Number of the texture (landscape picture in file 0).
    pub fn texture(self) -> u16 {
        match self {
            Grass => 0,
            DryGrass => 1,
            Desert => 18,
            Earth => 2,
            Mountain => 21,
            Snow => 24,
            Sand => 31,
            Flattened => 35,
            River1 => 17,
            River2 => 17,
            River3 => 17,
            River4 => 17,
            Mountainborder => 22,
            Mountainborderouter => 23,
            Water1 => 17,
            Water2 => 16,
            Water3 => 15,
            Water4 => 14,
            Water5 => 13,
            Water6 => 12,
            Water7 => 11,
            Water8 => 10,
            Moor => 7,
            Moorborder => 8,
            Moorborderouter => 9,
            FlattenedDesert => 217,
            SharpFlattenedDesert => 217,
            Gravel => 230,
            Desertborder => 19,
            Desertborderouter => 20,
            Snowborder => 25,
            Snowborderouter => 26,
            Mud => 4,
            Mudborder => 5,
            Mudborderouter => 6,
            Road => 34,
            DryEarth => 36,
        }
    }

    /// Ground type of a map file's number.
    pub fn from_map_id(id: u8) -> Option<Self> {
        Some(match id {
            0 => Water1,
            1 => Water2,
            2 => Water3,
            3 => Water4,
            4 => Water5,
            5 => Water6,
            6 => Water7,
            7 => Water8,
            16 => Grass,
            17 => Mountainborderouter,
            20 => Desertborderouter,
            21 => Moorborderouter,
            23 => Mudborderouter,
            // only in random maps
            24 => DryGrass,
            32 => Mountain,
            33 => Mountainborder,
            35 => Snowborderouter,
            48 => Sand,
            64 => Desert,
            65 => Desertborder,
            80 => Moor,
            81 => Moorborder,
            96 => River1,
            97 => River2,
            98 => River3,
            99 => River4,
            128 => Snow,
            129 => Snowborder,
            144 => Mud,
            145 => Mudborder,
            _ => return None,
        })
    }
}

/// Place of every landscape picture in the atlas: column, row and size in
/// cells of 32 pixels. Sizes above 1 are repeating textures; they are one cell
/// larger than their period, so that a triangle never crosses the edge.
/// (JSettlers has pictures 98 and 100 in cells used by others.)
#[rustfmt::skip]
pub static ATLAS_CELLS: [(u8, u8, u8); 235] = [
    (0, 0, 5), (5, 0, 5), (10, 0, 5), (15, 0, 5), (20, 0, 5), (30, 0, 1), (31, 0, 1), (25, 0, 5),
    (30, 1, 1), (31, 1, 1), (0, 5, 5), (0, 20, 2), (2, 20, 2), (4, 20, 2), (6, 20, 2), (8, 20, 2),
    (10, 20, 2), (12, 20, 2), (5, 5, 5), (31, 5, 1), (30, 6, 1), (10, 5, 5), (31, 6, 1), (30, 7, 1),
    (15, 5, 5), (31, 7, 1), (30, 8, 1), (31, 8, 1), (30, 9, 1), (31, 9, 1), (30, 10, 1), (20, 5, 5),
    (31, 10, 1), (30, 11, 1), (31, 11, 1), (25, 5, 5), (0, 10, 5), (30, 13, 1), (31, 13, 1), (30, 14, 1),
    (31, 14, 1), (0, 15, 1), (1, 15, 1), (2, 15, 1), (3, 15, 1), (4, 15, 1), (5, 15, 1), (6, 15, 1),
    (7, 15, 1), (8, 15, 1), (9, 15, 1), (10, 15, 1), (11, 15, 1), (12, 15, 1), (13, 15, 1), (14, 15, 1),
    (15, 15, 1), (16, 15, 1), (17, 15, 1), (18, 15, 1), (19, 15, 1), (20, 15, 1), (21, 15, 1), (22, 15, 1),
    (23, 15, 1), (24, 15, 1), (25, 15, 1), (26, 15, 1), (27, 15, 1), (28, 15, 1), (29, 15, 1), (30, 15, 1),
    (31, 15, 1), (0, 16, 1), (1, 16, 1), (2, 16, 1), (3, 16, 1), (4, 16, 1), (5, 16, 1), (6, 16, 1),
    (7, 16, 1), (8, 16, 1), (9, 16, 1), (10, 16, 1), (11, 16, 1), (12, 16, 1), (13, 16, 1), (14, 16, 1),
    (15, 16, 1), (16, 16, 1), (17, 16, 1), (18, 16, 1), (19, 16, 1), (20, 16, 1), (21, 16, 1), (22, 16, 1),
    (23, 16, 1), (24, 16, 1), (30, 12, 1), (31, 12, 1), (25, 16, 1), (26, 16, 1), (27, 16, 1), (28, 16, 1),
    (29, 16, 1), (30, 16, 1), (31, 16, 1), (0, 17, 1), (1, 17, 1), (2, 17, 1), (3, 17, 1), (4, 17, 1),
    (5, 17, 1), (6, 17, 1), (7, 17, 1), (8, 17, 1), (9, 17, 1), (10, 17, 1), (11, 17, 1), (12, 17, 1),
    (13, 17, 1), (14, 17, 1), (15, 17, 1), (16, 17, 1), (17, 17, 1), (18, 17, 1), (19, 17, 1), (20, 17, 1),
    (21, 17, 1), (22, 17, 1), (23, 17, 1), (24, 17, 1), (25, 17, 1), (26, 17, 1), (27, 17, 1), (28, 17, 1),
    (29, 17, 1), (30, 17, 1), (31, 17, 1), (0, 18, 1), (1, 18, 1), (2, 18, 1), (3, 18, 1), (4, 18, 1),
    (5, 18, 1), (6, 18, 1), (7, 18, 1), (8, 18, 1), (9, 18, 1), (10, 18, 1), (11, 18, 1), (12, 18, 1),
    (13, 18, 1), (14, 18, 1), (15, 18, 1), (16, 18, 1), (17, 18, 1), (18, 18, 1), (19, 18, 1), (20, 18, 1),
    (21, 18, 1), (22, 18, 1), (23, 18, 1), (24, 18, 1), (25, 18, 1), (26, 18, 1), (27, 18, 1), (28, 18, 1),
    (29, 18, 1), (30, 18, 1), (31, 18, 1), (0, 19, 1), (1, 19, 1), (2, 19, 1), (3, 19, 1), (4, 19, 1),
    (5, 10, 5), (6, 19, 1), (7, 19, 1), (8, 19, 1), (9, 19, 1), (10, 19, 1), (11, 19, 1), (12, 19, 1),
    (13, 19, 1), (14, 19, 1), (15, 19, 1), (16, 19, 1), (17, 19, 1), (18, 19, 1), (19, 19, 1), (20, 19, 1),
    (21, 19, 1), (22, 19, 1), (23, 19, 1), (24, 19, 1), (25, 19, 1), (26, 19, 1), (27, 19, 1), (28, 19, 1),
    (29, 19, 1), (30, 19, 1), (31, 19, 1), (0, 22, 1), (1, 22, 1), (2, 22, 1), (3, 22, 1), (4, 22, 1),
    (5, 22, 1), (6, 22, 1), (7, 22, 1), (8, 22, 1), (9, 22, 1), (10, 22, 1), (11, 22, 1), (12, 22, 1),
    (13, 22, 1), (14, 20, 5), (1, 23, 1), (2, 23, 1), (3, 23, 1), (4, 23, 1), (5, 23, 1), (6, 23, 1),
    (7, 23, 1), (8, 23, 1), (9, 23, 1), (10, 23, 1), (11, 23, 1), (12, 23, 1), (19, 20, 5), (13, 23, 1),
    (0, 24, 1), (1, 24, 1), (2, 24, 1),
];

/// Border between two ground types: four pictures from `base` on; two with
/// one corner of type `b`, two with two corners. One corner may be `a_alt`
/// instead of `a`.
struct Border {
    a: Landscape,
    a_alt: Landscape,
    b: Landscape,
    base: u16,
}

const fn border(a: Landscape, a_alt: Landscape, b: Landscape, base: u16) -> Border {
    Border { a, a_alt, b, base }
}

static BORDERS: &[Border] = &[
    border(Sand, Sand, Water1, 37),
    border(Grass, Sand, River1, 52),
    border(Grass, Sand, River2, 56),
    border(Grass, Sand, River3, 60),
    border(Grass, Sand, River4, 64),
    border(Sand, Sand, River1, 68),
    border(Sand, Sand, River2, 72),
    border(Sand, Sand, River3, 76),
    border(Sand, Sand, River4, 80),
    border(Water1, Water1, Water2, 84),
    border(Water2, Water2, Water3, 88),
    border(Water3, Water3, Water4, 92),
    border(Water4, Water4, Water5, 96),
    border(Water5, Water5, Water6, 100),
    border(Water6, Water6, Water7, 104),
    border(Water7, Water7, Water8, 108),
    border(Sand, Sand, Grass, 112),
    border(Grass, Grass, Mountainborderouter, 116),
    border(
        Mountainborderouter,
        Mountainborderouter,
        Mountainborder,
        120,
    ),
    border(Mountain, Mountain, Mountainborder, 124),
    border(Grass, Grass, Desertborderouter, 128),
    border(Desertborderouter, Desertborderouter, Desertborder, 132),
    border(Desert, Desert, Desertborder, 136),
    border(Grass, Grass, Mudborderouter, 140),
    border(Mudborderouter, Mudborderouter, Mudborder, 144),
    border(Mud, Mud, Mudborder, 148),
    border(Mountain, Mountain, Snowborderouter, 156),
    border(Snowborderouter, Snowborderouter, Snowborder, 160),
    border(Snow, Snow, Snowborder, 164),
    border(Mountain, Mountain, Snow, 156),
    border(Grass, Grass, Earth, 168),
    border(Grass, Grass, Flattened, 172),
    border(Grass, Grass, Road, 185),
    border(Grass, Grass, DryGrass, 193),
    border(Grass, Grass, DryEarth, 197),
    border(Grass, Grass, Moorborderouter, 201),
    border(Moorborderouter, Moorborderouter, Moorborder, 205),
    border(Moor, Moor, Moorborder, 209),
    border(Desert, Desert, SharpFlattenedDesert, 218),
    border(Desert, Desert, FlattenedDesert, 222),
    border(Mountain, Mountain, Gravel, 231),
];

impl Border {
    /// Number of corners of type `b`, if the border fits the corners.
    fn matches(&self, corners: [Landscape; 3]) -> Option<usize> {
        let (mut a, mut alt, mut b) = (0, 0, 0);
        for c in corners {
            a += (c == self.a) as usize;
            alt += (c != self.a && c == self.a_alt) as usize;
            b += (c == self.b) as usize;
        }
        (a + alt + b == 3 && alt != 2 && b != 0).then_some(b)
    }
}

/// How to draw one triangle of the ground.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Triangle {
    /// Landscape picture in file 0.
    pub texture: u16,
    /// Corners as grid points: top, left, right for the triangle pointing up;
    /// left, bottom, right for the one pointing down.
    pub points: [(i32, i32); 3],
    /// Atlas coordinates (0–1) of the corners.
    pub uv: [(f32, f32); 3],
}

/// The two triangles of the point `(x, y)`: pointing up, pointing down.
/// `ground` tells the type of a point; it is asked for `x..=x + 1` and
/// `y..=y + 1`.
pub fn triangles(x: i32, y: i32, ground: impl Fn(i32, i32) -> Landscape) -> [Triangle; 2] {
    let up = [(x, y), (x, y + 1), (x + 1, y + 1)];
    let down = [(x, y), (x + 1, y + 1), (x + 1, y)];
    let of = |p: [(i32, i32); 3]| p.map(|(x, y)| ground(x, y));
    let [top, left, right] = of(up);
    let variant = x.wrapping_mul(37).wrapping_add(y.wrapping_mul(17));
    let up = triangle(x, y, up, [left, top, right], true, variant);
    let [left, bottom, right] = of(down);
    [up, triangle(x, y, down, [left, bottom, right], false, x)]
}

fn triangle(
    x: i32,
    y: i32,
    points: [(i32, i32); 3],
    corners: [Landscape; 3],
    up: bool,
    variant: i32,
) -> Triangle {
    let [left, tip, right] = corners;
    let texture;
    // where the triangle starts in the picture, in triangle units
    let (shift_x, shift_y);
    if tip == left && tip == right {
        texture = tip.texture();
        (shift_x, shift_y) = (0.0, 0.0);
    } else {
        let found = BORDERS
            .iter()
            .find_map(|b| Some(b.base + if b.matches(corners)? == 2 { 2 } else { 0 }));
        texture = found.map_or(left.texture(), |t| t + (variant & 1) as u16);
        // half a pixel away from the neighbouring picture in the atlas
        const EDGE: f32 = 0.5 / UNIT;
        (shift_x, shift_y) = match (up, left == right, left == tip) {
            (true, true, _) => (0.5, 1.0),
            (false, true, _) => (0.0, 0.0),
            (true, _, true) => (EDGE, 0.0),
            (false, _, true) => (EDGE - 0.5, 1.0),
            (true, _, _) => (1.0 - EDGE, 0.0),
            (false, _, _) => (0.5 - EDGE, 1.0),
        };
    }
    let shape = if up {
        [(0.5, 0.0), (0.0, 1.0), (1.0, 1.0)]
    } else {
        [(0.5, 0.0), (1.0, 1.0), (1.5, 0.0)]
    };
    let (column, row, size) = ATLAS_CELLS[texture as usize];
    let grid = GRID as f32;
    let (mut u0, mut v0) = (column as f32 * grid, row as f32 * grid);
    if size >= 2 {
        let period = (size as i64 - 1) * GRID as i64;
        let (x, y) = (x as i64, y as i64);
        u0 += (x * 16 - y * 8).rem_euclid(period) as f32;
        v0 += (y * 16).rem_euclid(period) as f32;
    }
    let uv = shape.map(|(u, v)| {
        (
            (u0 + (u + shift_x) * UNIT) / ATLAS_SIZE as f32,
            (v0 + (v + shift_y) * UNIT) / ATLAS_SIZE as f32,
        )
    });
    Triangle {
        texture,
        points,
        uv,
    }
}

/// Puts all landscape pictures of file 0 into one texture. Pictures smaller
/// than their place are repeated.
pub fn atlas(land: &DatFile) -> Result<Picture> {
    let mut rgba = vec![0; (ATLAS_SIZE * ATLAS_SIZE * 4) as usize];
    for (index, &(column, row, size)) in ATLAS_CELLS.iter().enumerate() {
        let picture = land.landscape(index)?;
        if picture.is_empty() {
            continue;
        }
        let line = picture.width as usize * 4;
        let side = (size as u32 * GRID) as usize;
        for (y, source) in picture
            .rgba
            .chunks_exact(line)
            .cycle()
            .take(side)
            .enumerate()
        {
            let y = (row as u32 * GRID) as usize + y;
            let start = (y * ATLAS_SIZE as usize + (column as u32 * GRID) as usize) * 4;
            for (to, from) in rgba[start..start + side * 4]
                .iter_mut()
                .zip(source.iter().cycle())
            {
                *to = *from;
            }
        }
    }
    Ok(Picture {
        width: ATLAS_SIZE,
        height: ATLAS_SIZE,
        offset_x: 0,
        offset_y: 0,
        rgba,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atlas_cells_do_not_overlap() {
        let mut used = [[false; 32]; 32];
        for (i, &(x, y, size)) in ATLAS_CELLS.iter().enumerate() {
            for y in y..y + size {
                for x in x..x + size {
                    let cell = &mut used[y as usize][x as usize];
                    assert!(!*cell, "picture {i} at {x},{y}");
                    *cell = true;
                }
            }
        }
        for l in Landscape::ALL {
            assert!((l.texture() as usize) < ATLAS_CELLS.len());
        }
    }

    #[test]
    fn plain_ground_repeats() {
        let [up, down] = triangles(0, 0, |_, _| Grass);
        assert_eq!((up.texture, down.texture), (0, 0));
        let px = |t: Triangle| t.uv.map(|(u, v)| (u * 1024.0, v * 1024.0));
        assert_eq!(px(up), [(8.0, 0.0), (0.0, 16.0), (16.0, 16.0)]);
        assert_eq!(px(down), [(8.0, 0.0), (16.0, 16.0), (24.0, 0.0)]);
        // same place after one period (4 cells = 8 points)
        assert_eq!(triangles(8, 0, |_, _| Grass)[0].uv, up.uv);
        // neighbours share their corners in the texture
        let [_, above] = triangles(3, 2, |_, _| Grass);
        let [below, _] = triangles(3, 3, |_, _| Grass);
        assert_eq!(above.points[1], (4, 3));
        assert_eq!(below.points[0], (3, 3));
    }

    #[test]
    fn borders() {
        // left column sand, right column water
        let shore = |x: i32, _: i32| if x <= 0 { Sand } else { Water1 };
        let [up, down] = triangles(0, 0, shore);
        assert_eq!((up.texture, down.texture), (37, 39)); // one, two water corners
        // the grass-river border accepts one corner of sand
        let mixed = |x: i32, y: i32| match (x, y) {
            (0, 0) => Grass,
            (0, 1) => Sand,
            _ => River1,
        };
        assert_eq!(triangles(0, 0, mixed)[0].texture, 52);
        // no border known: the left corner's type
        let odd = |x: i32, _: i32| if x <= 0 { Snow } else { Desert };
        assert_eq!(triangles(0, 0, odd)[0].texture, Snow.texture());
        for x in -3..3 {
            for (u, v) in triangles(x, 0, shore).into_iter().flat_map(|t| t.uv) {
                assert!((0.0..=1.0).contains(&u) && (0.0..=1.0).contains(&v));
            }
        }
    }
}
