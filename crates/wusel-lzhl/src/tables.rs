// SPDX-License-Identifier: GPL-3.0-or-later
//! The code tables that reader and writer keep in step.
//!
//! A symbol is written as a 4-bit group number and then as many bits as its group is wide.
//! Together they give a place in `order`, the list of symbols with the frequent ones first.
//! Both sides count every symbol; from time to time the writer asks for a rebuild, which
//! sorts the list again by these counts and brings new group widths.

/// Bytes, match lengths and two control symbols.
pub const SYMBOLS: usize = 274;
/// 256..=271 are match lengths.
pub const MATCH: usize = 256;
/// The tables are rebuilt after this symbol; the new group widths follow.
pub const REBUILD: usize = 272;
/// The block ends here; the rest of the byte is unused.
pub const END: usize = 273;

pub const GROUPS: usize = 16;
pub const MAX_WIDTH: usize = 8;

/// The shortest and the longest match.
pub const MIN_MATCH: usize = 4;
pub const MAX_MATCH: usize = 521;
/// The format has room for 65535, but the original writer never goes farther than this.
pub const MAX_DISTANCE: usize = 65534;

/// (extra bits, shortest length) of the symbols 256..=271.
pub const LENGTHS: [(u32, usize); 16] = [
    (0, 4),
    (0, 5),
    (0, 6),
    (0, 7),
    (0, 8),
    (0, 9),
    (0, 10),
    (0, 11),
    (1, 12),
    (2, 14),
    (3, 18),
    (4, 26),
    (5, 42),
    (6, 74),
    (7, 138),
    (8, 266),
];

/// (bits after the 3-bit range number, smallest distance) of the eight distance ranges.
pub const DISTANCES: [(u32, usize); 8] = [
    (9, 0),
    (9, 512),
    (10, 1024),
    (11, 2048),
    (12, 4096),
    (13, 8192),
    (14, 16384),
    (15, 32768),
];

#[derive(Clone, Copy)]
pub struct Group {
    pub width: u32,
    pub start: usize,
}

pub struct Tables {
    /// Place → symbol. The groups can reach farther, but only damaged data does.
    pub order: [u16; SYMBOLS],
    pub groups: [Group; GROUPS],
    /// How often each symbol was seen.
    pub count: [u32; SYMBOLS],
}

/// Match lengths first, then the bytes that are common in this kind of data, then the rest.
const FIRST_ORDER: [u16; SYMBOLS] = {
    let mut order = [0; SYMBOLS];
    let mut used = [false; SYMBOLS];
    let mut place = 0;
    while place < 20 {
        let symbol = if place < 16 { MATCH + place } else { [0, 32, 48, 255][place - 16] };
        order[place] = symbol as u16;
        used[symbol] = true;
        place += 1;
    }
    let mut symbol = 0;
    while symbol < SYMBOLS {
        if !used[symbol] {
            order[place] = symbol as u16;
            place += 1;
        }
        symbol += 1;
    }
    order
};

impl Tables {
    /// The state at the start of every chunk.
    pub fn new() -> Self {
        let mut tables = Tables {
            order: FIRST_ORDER,
            groups: [Group { width: 0, start: 0 }; GROUPS],
            count: [0; SYMBOLS],
        };
        tables.set_widths(&[2, 3, 3, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 5, 5, 5]);
        tables
    }

    pub fn set_widths(&mut self, widths: &[u8; GROUPS]) {
        let mut start = 0;
        for (group, &width) in self.groups.iter_mut().zip(widths) {
            *group = Group { width: width as u32, start };
            start += 1 << width;
        }
    }

    /// Sort the symbols by how often they were seen, the higher symbol first if equal, and
    /// let the old counts fade.
    pub fn sort(&mut self) {
        let mut keys = [0u32; SYMBOLS];
        for (symbol, (key, count)) in keys.iter_mut().zip(self.count).enumerate() {
            // Only millions of symbols without any rebuild could need more than 23 bits.
            *key = count.min((1 << 23) - 1) << 9 | symbol as u32;
        }
        keys.sort_unstable_by(|a, b| b.cmp(a));
        for (place, key) in self.order.iter_mut().zip(keys) {
            *place = (key & 511) as u16;
        }
        for count in &mut self.count {
            *count >>= 1;
        }
    }
}
