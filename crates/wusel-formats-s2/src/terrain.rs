// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! The terrains of the three landscapes: where their textures are and what
//! can be done on them. From s25client's `data/RTTR/gamedata/world/*.lua` and
//! `TerrainDesc.cpp`.

use crate::{Palette, Picture, Result, lbm::Lbm};
use Kind::*;
use Property::*;
use Shape::*;
use std::{
    path::{Path, PathBuf},
    sync::{Mutex, PoisonError},
};

/// Size of a map triangle on the screen, and the pixels per height step.
/// Node `x`, `y` lies at `x * 56 + (y % 2) * 28`, `y * 28 - height * 5`.
pub const TRIANGLE_WIDTH: i32 = 56;
pub const TRIANGLE_HEIGHT: i32 = 28;
pub const HEIGHT_STEP: i32 = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Landscape {
    Greenland,
    Wasteland,
    Winterworld,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Land,
    Water,
    Lava,
    Snow,
    Mountain,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Property {
    Buildable,
    Mineable,
    /// Only flags, roads, people and animals.
    Walkable,
    Shippable,
    /// Nobody can walk on it, but next to it.
    Unwalkable,
    /// Nobody can walk next to it either.
    Unreachable,
}

/// How the two triangles lie in the texture rectangle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shape {
    /// Both use the whole rectangle.
    Overlapped,
    /// One above the other.
    Stacked,
    /// Left and right part of a diamond.
    Rotated,
}

/// A rectangle in the texture picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub x: u16,
    pub y: u16,
    pub width: u16,
    pub height: u16,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Terrain {
    /// Number in the map file.
    pub id: u8,
    pub name: &'static str,
    pub kind: Kind,
    pub property: Property,
    /// Percent, for wells.
    pub humidity: u8,
    pub texture: Rect,
    pub shape: Shape,
    /// Palette animation of the texture file, for [`Lbm::animation`].
    pub animation: Option<u8>,
    /// Red, green, blue.
    pub minimap: [u8; 3],
    /// Transition drawn over neighbours of a lower priority; see [`Landscape::lies_over`].
    pub edge: Option<Rect>,
    pub edge_priority: i8,
}

/// Points of a triangle in pixels of the texture picture.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Triangle {
    pub tip: (f32, f32),
    pub left: (f32, f32),
    pub right: (f32, f32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Road {
    Normal,
    /// With a second carrier.
    Upgraded,
    Boat,
    /// Normal road on a mountain.
    Mountain,
}

impl Landscape {
    pub const ALL: [Self; 3] = [Self::Greenland, Self::Wasteland, Self::Winterworld];

    /// From the number in the map header.
    pub fn from_map(id: u8) -> Option<Self> {
        Self::ALL.get(id as usize).copied()
    }

    /// Picture with the terrain, road and transition textures.
    pub fn texture_file(self) -> &'static str {
        [
            "GFX/TEXTURES/TEX5.LBM",
            "GFX/TEXTURES/TEX6.LBM",
            "GFX/TEXTURES/TEX7.LBM",
        ][self as usize]
    }

    /// Archive with trees, goods, animals and so on.
    pub fn map_file(self) -> &'static str {
        [
            "DATA/MAP_0_Z.LST",
            "DATA/MAP_1_Z.LST",
            "DATA/MAP_2_Z.LST",
        ][self as usize]
    }

    /// Buildings have snow on them.
    pub fn is_winter(self) -> bool {
        self == Self::Winterworld
    }

    /// "lava 2" to "lava 4" have a texture only in the wasteland.
    pub fn terrains(self) -> &'static [Terrain] {
        match self {
            Self::Greenland => GREENLAND,
            Self::Wasteland => WASTELAND,
            Self::Winterworld => WINTERWORLD,
        }
    }

    /// A terrain by its number in the map file.
    pub fn terrain(self, id: u8) -> Option<&'static Terrain> {
        self.terrains().iter().find(|t| t.id == id)
    }
}

impl Terrain {
    fn corners(&self) -> [f32; 6] {
        let Rect { x, y, width, height } = self.texture;
        let (left, top) = (x as f32 + 0.5, y as f32 + 0.5);
        let (w, h) = (width as f32 - 1.0, height as f32 - 1.0);
        [left, top, left + w, top + h, left + w / 2.0, top + h / 2.0]
    }

    /// Texture of the triangle standing on its base (first terrain layer).
    pub fn upright(&self) -> Triangle {
        let [left, top, right, bottom, x, y] = self.corners();
        let (tip, l, r) = match self.shape {
            Overlapped => ((x, top), (left, bottom), (right, bottom)),
            Stacked => ((x, top), (left, y), (right, y)),
            Rotated => ((left, y), (right, y), (x, top)),
        };
        Triangle { tip, left: l, right: r }
    }

    /// Texture of the triangle standing on its tip (second terrain layer).
    pub fn upside_down(&self) -> Triangle {
        let [left, top, right, bottom, x, y] = self.corners();
        let (tip, l, r) = match self.shape {
            Overlapped => ((x, bottom), (left, top), (right, top)),
            Stacked => ((x, bottom), (left, y), (right, y)),
            Rotated => ((right, y), (x, bottom), (left, y)),
        };
        Triangle { tip, left: l, right: r }
    }
}

impl Landscape {
    /// Whether the strip at the edge of `terrain` is drawn over a neighbour of
    /// the other kind; else the neighbour's may be drawn over `terrain`.
    ///
    /// Mostly this is an order, but not everywhere: pasture lies over the
    /// mountains of the wasteland, these over the moor, and the moor over
    /// pasture.
    pub fn lies_over(self, terrain: &Terrain, neighbour: &Terrain) -> bool {
        let exception = |a: &Terrain, b: &Terrain| {
            (a.kind == Mountain && b.kind == Water)
                || match self {
                    Self::Greenland => (a.id, b.id) == (13, 11),
                    Self::Wasteland => a.kind == Mountain && b.id == 14,
                    Self::Winterworld => matches!(a.id, 4 | 7) && b.id == 18,
                }
        };
        exception(terrain, neighbour)
            || (terrain.edge_priority > neighbour.edge_priority && !exception(neighbour, terrain))
    }

    /// The numbers of all terrains that `terrain` [lies over](Self::lies_over),
    /// one bit each.
    pub fn all_under(self, terrain: &Terrain) -> u64 {
        self.terrains().iter().filter(|t| self.lies_over(terrain, t)).map(|t| 1 << t.id).sum()
    }
}

impl Road {
    pub fn texture(self) -> Rect {
        let y = match self {
            Self::Normal => 0,
            Self::Upgraded => 16,
            Self::Boat => 32,
            Self::Mountain => 160,
        };
        Rect { x: 192, y, width: 64, height: 16 }
    }
}

/// The texture file of a landscape.
#[derive(Debug, Clone)]
pub struct Textures {
    pub landscape: Landscape,
    pub file: Lbm,
}

/// Where another ground was handed over, see [`use_pack`].
static PACK: Mutex<Option<PathBuf>> = Mutex::new(None);

/// From now on [`Textures::open`] takes the ground from the `TEX5.LBM` to
/// `TEX7.LBM` in this folder, as far as they are there and fit. The game's own
/// files stay as they are, and nothing but the picture changes.
pub fn use_pack(folder: Option<PathBuf>) {
    *PACK.lock().unwrap_or_else(PoisonError::into_inner) = folder;
}

impl Textures {
    /// `root` is the folder with `DATA` and `GFX`.
    pub fn open(root: &Path, landscape: Landscape) -> Result<Self> {
        let own = Lbm::open(&crate::resolve(root, landscape.texture_file()))?;
        let pack = PACK.lock().unwrap_or_else(PoisonError::into_inner).clone();
        let other = pack.and_then(|folder| Self::of_pack(&folder, landscape, &own));
        Ok(Self { landscape, file: other.unwrap_or(own) })
    }

    /// One that is drawn as the game's own: the same size, 256 colours.
    fn of_pack(folder: &Path, landscape: Landscape, own: &Lbm) -> Option<Lbm> {
        let name = landscape.texture_file().rsplit('/').next()?;
        let mut file = Lbm::open(&crate::resolve(folder, name)).ok()?;
        let size = |l: &Lbm| (l.picture.width, l.picture.height);
        if size(&file) != size(own) {
            return None;
        }
        // (programs that draw pictures often drop the colours' moving)
        if file.animations.is_empty() {
            file.animations = own.animations.clone();
        }
        Some(file)
    }

    /// Part of the picture; colour 0 is transparent (transitions, roads).
    pub fn part(&self, r: Rect) -> Picture {
        self.file.picture.crop(r.x, r.y, r.width, r.height)
    }

    /// The palettes of all steps of a terrain's animation (one if it has none).
    pub fn palettes(&self, terrain: &Terrain) -> Vec<Palette> {
        let base = &self.file.palette;
        match terrain
            .animation
            .and_then(|n| self.file.animation(n as usize))
        {
            Some(a) => (0..a.steps()).map(|s| a.apply(base, s)).collect(),
            None => vec![base.clone()],
        }
    }
}

/// `animation` and `edge` (y in the picture) 0: none.
#[allow(clippy::too_many_arguments)]
const fn t(
    id: u8,
    name: &'static str,
    kind: Kind,
    property: Property,
    humidity: u8,
    texture: [u16; 4],
    shape: Shape,
    animation: u8,
    minimap: u32,
    edge: u16,
    edge_priority: i8,
) -> Terrain {
    let [x, y, width, height] = texture;
    let [_, r, g, b] = minimap.to_be_bytes();
    Terrain {
        id,
        name,
        kind,
        property,
        humidity,
        texture: Rect { x, y, width, height },
        shape,
        animation: if animation == 0 { None } else { Some(animation) },
        minimap: [r, g, b],
        edge: if edge == 0 {
            None
        } else {
            Some(Rect { x: 192, y: edge, width: 64, height: 16 })
        },
        edge_priority,
    }
}

#[rustfmt::skip]
const GREENLAND: &[Terrain] = &[
    t(0, "savannah", Land, Buildable, 60, [0, 96, 32, 31], Overlapped, 0, 0x649014, 224, 15),
    t(1, "mountain 1", Mountain, Mineable, 0, [0, 48, 32, 31], Overlapped, 0, 0x9C8058, 192, 55),
    t(2, "snow", Snow, Unreachable, 0, [0, 0, 32, 31], Overlapped, 0, 0xFFFFFF, 176, 75),
    t(3, "swamp", Land, Unwalkable, 100, [96, 0, 32, 31], Overlapped, 0, 0x649014, 224, 10),
    t(4, "desert 1", Land, Walkable, 0, [48, 0, 32, 31], Overlapped, 0, 0xC09C7C, 208, 65),
    t(5, "water", Water, Shippable, 100, [193, 49, 53, 54], Rotated, 10, 0x1038A4, 240, 5),
    t(6, "shallow water", Water, Buildable, 100, [193, 49, 53, 54], Rotated, 10, 0x1038A4, 240, 5),
    t(7, "desert 2", Land, Walkable, 0, [48, 0, 32, 31], Overlapped, 0, 0xC09C7C, 208, 65),
    t(8, "meadow 1", Land, Buildable, 95, [48, 96, 32, 31], Overlapped, 0, 0x48780C, 224, 35),
    t(9, "meadow 2", Land, Buildable, 100, [96, 96, 32, 31], Overlapped, 0, 0x649014, 224, 20),
    t(10, "meadow 3", Land, Buildable, 100, [144, 96, 32, 31], Overlapped, 0, 0x407008, 224, 30),
    t(11, "mountain 2", Mountain, Mineable, 0, [48, 48, 32, 31], Overlapped, 0, 0x9C8058, 192, 50),
    t(12, "mountain 3", Mountain, Mineable, 0, [96, 48, 32, 31], Overlapped, 0, 0x9C8058, 192, 45),
    t(13, "mountain 4", Mountain, Mineable, 0, [144, 48, 32, 31], Overlapped, 0, 0x8C7048, 192, 40),
    t(14, "steppe", Land, Buildable, 30, [0, 144, 32, 31], Overlapped, 0, 0x88B028, 208, 60),
    t(15, "meadow flowers", Land, Buildable, 100, [144, 0, 32, 31], Overlapped, 0, 0x48780C, 224, 25),
    t(16, "lava", Lava, Unreachable, 0, [193, 105, 53, 54], Rotated, 11, 0xC02020, 0, 0),
    t(18, "mountain meadow", Mountain, Buildable, 100, [48, 144, 32, 31], Overlapped, 0, 0x9C8058, 192, 70),
    t(19, "reef water", Water, Unwalkable, 100, [193, 49, 53, 54], Rotated, 10, 0x1038A4, 240, 5),
    t(20, "lava 2", Lava, Unreachable, 0, [66, 222, 31, 33], Stacked, 11, 0xC02020, 0, 0),
    t(21, "lava 3", Lava, Unreachable, 0, [99, 222, 31, 33], Stacked, 11, 0xC02020, 0, 0),
    t(22, "lava 4", Lava, Unreachable, 0, [132, 222, 31, 33], Stacked, 11, 0xC02020, 0, 0),
    t(34, "flat mountain", Mountain, Buildable, 0, [48, 48, 32, 31], Overlapped, 0, 0x9C8058, 192, 50),
];

#[rustfmt::skip]
const WASTELAND: &[Terrain] = &[
    t(0, "d steppe", Land, Buildable, 60, [0, 96, 32, 31], Overlapped, 0, 0x444850, 224, 40),
    t(1, "mountain 1", Mountain, Mineable, 0, [0, 48, 32, 31], Overlapped, 0, 0x706C54, 224, 30),
    t(2, "lava few stone", Lava, Unreachable, 0, [0, 0, 32, 31], Overlapped, 7, 0x860000, 0, 20),
    t(3, "lava many stone", Lava, Unwalkable, 0, [96, 0, 32, 31], Overlapped, 0, 0x001820, 176, 80),
    t(4, "wasteland 1", Land, Walkable, 0, [48, 0, 32, 31], Overlapped, 0, 0x9C7C64, 208, 50),
    t(5, "moor", Water, Shippable, 100, [193, 49, 53, 54], Rotated, 10, 0x454520, 192, 70),
    t(6, "shallow moor", Water, Buildable, 100, [193, 49, 53, 54], Rotated, 10, 0x454520, 192, 70),
    t(7, "wasteland 2", Land, Walkable, 0, [48, 0, 32, 31], Overlapped, 0, 0x9C7C64, 208, 50),
    t(8, "pasture 1", Land, Buildable, 95, [48, 96, 32, 31], Overlapped, 0, 0x5C5840, 224, 40),
    t(9, "pasture 2", Land, Buildable, 100, [96, 96, 32, 31], Overlapped, 0, 0x646048, 224, 40),
    t(10, "pasture 3", Land, Buildable, 100, [144, 96, 32, 31], Overlapped, 0, 0x646048, 224, 40),
    t(11, "mountain 2", Mountain, Mineable, 0, [48, 48, 32, 31], Overlapped, 0, 0x706454, 224, 30),
    t(12, "mountain 3", Mountain, Mineable, 0, [96, 48, 32, 31], Overlapped, 0, 0x684C24, 224, 30),
    t(13, "mountain 4", Mountain, Mineable, 0, [144, 48, 32, 31], Overlapped, 0, 0x684C24, 224, 30),
    t(14, "l steppe", Land, Buildable, 30, [0, 144, 32, 31], Overlapped, 0, 0x88B028, 208, 60),
    t(15, "flower pasture", Land, Buildable, 100, [144, 0, 32, 31], Overlapped, 0, 0x444850, 224, 40),
    t(16, "lava", Lava, Unreachable, 0, [193, 105, 53, 54], Rotated, 7, 0xC32020, 0, 10),
    t(17, "lava 1", Lava, Unreachable, 0, [193, 105, 53, 54], Rotated, 7, 0xC32020, 0, 10),
    t(18, "alp pasture", Mountain, Buildable, 0, [48, 144, 32, 31], Overlapped, 0, 0x001820, 176, 90),
    t(19, "reef moor", Water, Unwalkable, 100, [193, 49, 53, 54], Rotated, 10, 0x454520, 192, 70),
    t(20, "lava 2", Lava, Unreachable, 0, [66, 222, 31, 33], Stacked, 7, 0xC32020, 0, 10),
    t(21, "lava 3", Lava, Unreachable, 0, [99, 222, 31, 33], Stacked, 7, 0xC32020, 0, 10),
    t(22, "lava 4", Lava, Unreachable, 0, [132, 222, 31, 33], Stacked, 7, 0xC32020, 0, 10),
    t(34, "flat mountain", Mountain, Buildable, 0, [48, 48, 32, 31], Overlapped, 0, 0x706454, 224, 30),
];

#[rustfmt::skip]
const WINTERWORLD: &[Terrain] = &[
    t(0, "taiga", Land, Buildable, 60, [0, 96, 32, 31], Overlapped, 0, 0xA0ACCC, 224, 28),
    t(1, "mountain 1", Mountain, Mineable, 0, [0, 48, 32, 31], Overlapped, 0, 0x54586C, 192, 63),
    t(2, "ice floe", Land, Unreachable, 0, [0, 0, 32, 31], Overlapped, 0, 0x00286C, 240, 45),
    t(3, "ice floes", Water, Unwalkable, 100, [96, 0, 32, 31], Overlapped, 0, 0x00286C, 240, 45),
    t(4, "ice 1", Land, Walkable, 0, [48, 0, 32, 31], Overlapped, 0, 0x0070B0, 208, 43),
    t(5, "water", Water, Shippable, 100, [193, 49, 53, 54], Rotated, 10, 0x1038A4, 240, 45),
    t(6, "shallow water", Water, Buildable, 100, [193, 49, 53, 54], Rotated, 10, 0x1038A4, 240, 45),
    t(7, "ice 2", Land, Walkable, 0, [48, 0, 32, 31], Overlapped, 0, 0x0070B0, 208, 43),
    t(8, "tundra 1", Land, Buildable, 95, [48, 96, 32, 31], Overlapped, 0, 0xB0A494, 224, 33),
    t(9, "tundra 2", Land, Buildable, 100, [96, 96, 32, 31], Overlapped, 0, 0x88A874, 224, 13),
    t(10, "tundra 3", Land, Buildable, 100, [144, 96, 32, 31], Overlapped, 0, 0xA0ACCC, 224, 18),
    t(11, "mountain 2", Mountain, Mineable, 0, [48, 48, 32, 31], Overlapped, 0, 0x60607C, 192, 48),
    t(12, "mountain 3", Mountain, Mineable, 0, [96, 48, 32, 31], Overlapped, 0, 0x686C8C, 192, 53),
    t(13, "mountain 4", Mountain, Mineable, 0, [144, 48, 32, 31], Overlapped, 0, 0x686C8C, 192, 58),
    t(14, "tundra 4", Land, Buildable, 30, [0, 144, 32, 31], Overlapped, 0, 0x88B15E, 224, 8),
    t(15, "tundra flower", Land, Buildable, 100, [144, 0, 32, 31], Overlapped, 0, 0x7C84AC, 224, 23),
    t(16, "lava", Lava, Unreachable, 0, [193, 105, 53, 54], Rotated, 11, 0xC02020, 0, 0),
    t(18, "snow", Snow, Buildable, 0, [48, 144, 32, 31], Overlapped, 0, 0x94A0C0, 176, 68),
    t(19, "reef water", Water, Unwalkable, 100, [193, 49, 53, 54], Rotated, 10, 0x1038A4, 240, 45),
    t(20, "lava 2", Lava, Unreachable, 0, [66, 222, 31, 33], Stacked, 11, 0xC02020, 0, 0),
    t(21, "lava 3", Lava, Unreachable, 0, [99, 222, 31, 33], Stacked, 11, 0xC02020, 0, 0),
    t(22, "lava 4", Lava, Unreachable, 0, [132, 222, 31, 33], Stacked, 11, 0xC02020, 0, 0),
    t(34, "flat mountain", Mountain, Buildable, 0, [48, 48, 32, 31], Overlapped, 0, 0x60607C, 192, 38),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tables() {
        for l in Landscape::ALL {
            for t in l.terrains() {
                assert_eq!(l.terrain(t.id), Some(t));
                let r = t.texture;
                assert!(r.x + r.width <= 256 && r.y + r.height <= 256, "{t:?}");
            }
        }
        let water = Landscape::Greenland.terrain(5).unwrap();
        assert_eq!((water.kind, water.property), (Water, Shippable));
        assert_eq!(water.animation, Some(10));
        assert!(Landscape::from_map(3).is_none());
    }

    #[test]
    fn triangles_and_edges() {
        let l = Landscape::Greenland;
        let (snow, meadow) = (l.terrain(2).unwrap(), l.terrain(8).unwrap());
        let up = snow.upright();
        assert_eq!((up.tip, up.left, up.right), ((16.0, 0.5), (0.5, 30.5), (31.5, 30.5)));
        assert_eq!(snow.upside_down().tip, (16.0, 30.5));
        assert_eq!(snow.edge.unwrap().y, 176);
        assert!(l.lies_over(snow, meadow) && !l.lies_over(meadow, snow));
    }

    /// Compared with the running game.
    #[test]
    fn who_lies_over_whom() {
        for l in Landscape::ALL {
            let over = |a: u8, b: u8| {
                let (a, b) = (l.terrain(a).unwrap(), l.terrain(b).unwrap());
                assert!(!(l.lies_over(a, b) && l.lies_over(b, a)));
                assert_eq!(l.all_under(a) >> b.id & 1 == 1, l.lies_over(a, b));
                l.lies_over(a, b)
            };
            for water in [5, 6, 19] {
                assert!(over(1, water) && !over(5, water), "no strip in the sea");
            }
            let pairs: &[(u8, u8)] = match l {
                Landscape::Greenland => {
                    &[(8, 10), (8, 9), (8, 15), (10, 15), (15, 0), (0, 5), (11, 12), (12, 13), (13, 11), (18, 1)]
                }
                Landscape::Wasteland => &[(8, 1), (1, 5), (5, 8), (14, 8), (13, 14), (18, 14), (3, 5)],
                Landscape::Winterworld => {
                    &[(0, 10), (0, 9), (0, 15), (8, 10), (15, 10), (9, 14), (1, 12), (13, 12), (11, 4), (18, 11), (4, 18)]
                }
            };
            for &(a, b) in pairs {
                assert!(over(a, b), "{l:?} {a} {b}");
            }
        }
    }
}
