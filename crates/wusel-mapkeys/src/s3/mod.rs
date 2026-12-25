// SPDX-License-Identifier: GPL-3.0-or-later

//! Random maps in the manner of Settlers III.
//!
//! The original has a page for them with two settings, the size and the lines
//! the map is mirrored at. How it makes them is not known to us, so these are
//! maps *like* its own, never the same ones: heights, shares of land, sea and
//! mountains, patches, rivers, ores, fish, trees and stones are what was
//! measured on maps the original had made. Its page shows no seed; our
//! [`Key`] has one, and the number of players.
//!
//! [`land`] makes the heights and what follows from them, `finish::starts`
//! finds a place for everybody (if there is none, the next map of the same
//! seed is taken), [`cover`] adds rivers, deserts, swamps and mud, and
//! [`finish`] all the rest. Everything is made for one part of a mirrored map
//! and copied to the others at the end of each step.

mod cover;
mod dice;
mod file;
mod finish;
mod grid;
mod key;
mod land;

use dice::Step;
use grid::Grid;

pub use file::{ENDING, open};
pub use key::Key;

const HIGHEST: u8 = 224;

/// Kinds of ground, as in the map files.
mod ground {
    pub const SEA: u8 = 7;
    pub const GRASS: u8 = 16;
    pub const FOOT: u8 = 17;
    pub const DRY: u8 = 24;
    pub const ROCK: u8 = 32;
    pub const NEAR_ROCK: u8 = 33;
    pub const NEAR_SNOW: u8 = 35;
    pub const BEACH: u8 = 48;
    pub const DESERT: u8 = 64;
    /// The first of four, each one wider than the one before.
    pub const RIVER: u8 = 96;
    pub const SNOW: u8 = 128;
    pub const EDGE_OF_SNOW: u8 = 129;
}

/// A map, field by field, row by row.
#[derive(Debug, Clone)]
pub struct Map {
    pub key: Key,
    pub height: Vec<u8>,
    pub ground: Vec<u8>,
    pub object: Vec<u8>,
    /// Kind (16 coal, 32 iron, 48 gold, 64 gems, 80 sulfur, 0 fish) and
    /// amount (0 … 15)
    pub resource: Vec<u8>,
    /// Where the players start, by the number of the field.
    starts: Vec<usize>,
    grid: Grid,
    /// So many maps before this one had no place for everybody.
    pub tries: u8,
}

impl Map {
    pub fn starts(&self) -> impl Iterator<Item = (i32, i32)> {
        self.starts.iter().map(|i| self.grid.place(*i))
    }
}

/// Makes the map of a key.
pub fn generate(key: &Key) -> Map {
    let grid = Grid { side: key.size.into(), mirror: key.mirror };
    let layer = || vec![0; grid.fields()];
    let mut map = Map {
        key: *key,
        height: layer(),
        ground: layer(),
        object: layer(),
        resource: layer(),
        starts: Vec::new(),
        grid,
        tries: 0,
    };
    loop {
        let mut dice = map.dice(Step::Heights);
        land::heights(&mut map, &mut dice);
        let mut dice = map.dice(Step::Shores);
        land::kinds(&mut map, &mut dice);
        if finish::starts(&mut map) || map.tries == u8::MAX {
            break;
        }
        map.tries += 1;
    }
    cover::rivers(&mut map);
    cover::cover(&mut map);
    finish::ores(&mut map);
    finish::things(&mut map);
    map
}
