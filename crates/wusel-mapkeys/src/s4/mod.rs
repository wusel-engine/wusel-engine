// SPDX-License-Identifier: GPL-3.0-or-later

//! The random maps of Settlers IV.
//!
//! [`layout`] decides on a coarse grid what goes where; [`land`] draws it on
//! the map, [`water`] adds rivers, [`finish`] ores, fish, mirrors, starts and
//! all objects. [`preview`] is the small picture the original shows before a
//! match. [`parts`] makes the maps of equal parts that the original does not
//! have, out of the same pieces.
//!
//! The order of everything matters, for every random number changes all that
//! come after it. Some steps look like mistakes, and they are; but without
//! them the maps would not be those of the original.

mod blob;
mod file;
mod finish;
mod land;
pub mod layout;
mod parts;
mod preview;
mod water;

use crate::chance::Chance;
use crate::key::Key;
use blob::Sheet;
use layout::{Cell, Layout};

pub use file::{ENDING, open};
pub use finish::Sizes;
pub use parts::Fields;
pub use preview::{Preview, preview};
pub use water::to_the_sea;

/// Kinds of ground.
pub(crate) mod ground {
    pub const SHORE: u8 = 0;
    pub const SEA: u8 = 7;
    pub const GRASS: u8 = 16;
    pub const FOOT: u8 = 17;
    pub const NEAR_DESERT: u8 = 20;
    pub const DRY: u8 = 24;
    pub const NEAR_DRY: u8 = 25;
    pub const ROCK: u8 = 32;
    pub const NEAR_ROCK: u8 = 33;
    pub const NEAR_SNOW: u8 = 35;
    pub const BEACH: u8 = 48;
    pub const DESERT: u8 = 64;
    pub const EDGE_OF_DESERT: u8 = 65;
    /// The first of four, each one wider than the one before.
    pub const RIVER: u8 = 96;
    pub const MOUTH: u8 = 99;
    pub const SNOW: u8 = 128;
    pub const EDGE_OF_SNOW: u8 = 129;
}

/// Points of the border that stay sea.
const MARGIN: i32 = 50;

/// Neighbours of a point, in the order of mountains and rivers.
pub(crate) const WAYS: [Cell; 6] = [(-1, 0), (0, 1), (1, 1), (1, 0), (0, -1), (-1, -1)];

/// A map, point by point, row by row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Map {
    pub key: Key,
    /// Points in a row, and rows.
    pub size: i32,
    pub height: Vec<u8>,
    pub ground: Vec<u8>,
    /// 0 … 15, 8 on flat land
    pub light: Vec<u8>,
    pub object: Vec<u8>,
    /// 1: nobody can walk here; 64: nobody can build here
    pub flags: Vec<u8>,
    /// Kind (16 coal, 32 iron, 48 gold, 64 sulphur, 80 stone, 0 fish) and
    /// amount (0 … 15)
    pub resource: Vec<u8>,
    pub starts: Vec<Cell>,
}

impl Map {
    /// Nothing but sea.
    fn empty(key: &Key) -> Map {
        let size = i32::from(key.size);
        let points = (size * size) as usize;
        Map {
            key: *key,
            size,
            height: vec![0; points],
            ground: vec![ground::SEA; points],
            light: vec![0; points],
            object: vec![0; points],
            flags: vec![0; points],
            resource: vec![0; points],
            starts: Vec::new(),
        }
    }

    fn index(&self, (x, y): Cell) -> Option<usize> {
        let all = 0..self.size;
        (all.contains(&x) && all.contains(&y)).then_some((y * self.size + x) as usize)
    }

    /// Ground of a point; none of all kinds outside of the map.
    pub fn ground_at(&self, c: Cell) -> u8 {
        self.index(c).map_or(255, |i| self.ground[i])
    }

    fn set_ground(&mut self, c: Cell, v: u8) {
        if let Some(i) = self.index(c) {
            self.ground[i] = v;
        }
    }
}

/// Makes the map of a key. `sizes`: how much room objects need, from the
/// player's own files.
pub fn generate(key: &Key, sizes: &Sizes) -> Map {
    if key.mirror.only_ours() {
        return parts::generate(key, sizes);
    }
    let mut layout = Layout::new(key);
    let mut map = Map { starts: (0..layout.starts.len()).map(|p| layout.start(p)).collect(), ..Map::empty(key) };
    // chance begins anew here
    let mut sheet = Sheet::new(map.size, MARGIN, Chance::new(key.seed));
    land::land(&mut map, &layout, &mut sheet);
    land::mountains(&mut map, &layout, &mut sheet);
    land::deserts(&mut map, &layout, &mut sheet);
    land::borders(&mut map, &mut |map, a, b, c| land::ragged(map, &mut sheet.chance, a, b, c));
    water::rivers(&mut map, &mut layout, &mut sheet.chance);
    finish::ores(&mut map, &layout, &mut sheet.chance);
    finish::mirror(&mut map);
    finish::heights(&mut map);
    land::late_borders(&mut map, &mut |map, a, b, c| land::ragged(map, &mut sheet.chance, a, b, c));
    finish::starts(&mut map);
    finish::light(&mut map);
    finish::objects(&mut map, &layout, &mut sheet, sizes, None);
    map
}
