// SPDX-License-Identifier: GPL-3.0-or-later

//! Tells a view what is new, so that it need not compare the whole map.
//!
//! The land ([`S3Ground::changed`](crate::land::S3Ground::changed)) and what a
//! player sees ([`Reader::view_changed`](crate::read::Reader::view_changed))
//! have a counter that rises with every change, and remember for each row of
//! the map what it was at the last change there. A view keeps the number it
//! has seen and looks only at rows with a larger one:
//!
//! ```
//! use wusel_s3::{geo::at, ground::Ground, kinds::Landscape, land::{S3Ground, Tile}};
//!
//! let mut land = S3Ground::new(64, 64, 1, |_| Tile::default());
//! let seen = land.changed().last();
//! land.set_landscape(at(10, 20), Landscape::Earth);
//! assert_eq!(land.changed().since(seen).collect::<Vec<_>>(), [20]);
//! assert_eq!(land.changed().since(land.changed().last()).count(), 0);
//! ```
//!
//! The counters are of no importance for the game and are not saved. Another
//! state, a loaded one for example, counts from the beginning: look at
//! everything then.

use std::ops::RangeInclusive;

#[derive(Clone, Debug, Default)]
pub struct Rows {
    last: u64,
    /// By row; none as long as nothing has changed there or behind.
    rows: Vec<u64>,
}

impl Rows {
    pub(crate) const NONE: Rows = Rows { last: 0, rows: Vec::new() };

    /// The number of the last change; 0: nothing has changed yet.
    pub fn last(&self) -> u64 {
        self.last
    }

    /// The number of the last change in a row.
    pub fn row(&self, y: usize) -> u64 {
        self.rows.get(y).copied().unwrap_or(0)
    }

    /// Rows that have changed after the change with the number `seen`.
    pub fn since(&self, seen: u64) -> impl Iterator<Item = usize> + '_ {
        let rows = if self.last > seen { &self.rows[..] } else { &[] };
        rows.iter().enumerate().filter(move |r| *r.1 > seen).map(|r| r.0)
    }

    pub(crate) fn add(&mut self, rows: RangeInclusive<usize>) {
        self.last += 1;
        if self.rows.len() <= *rows.end() {
            self.rows.resize(rows.end() + 1, 0);
        }
        self.rows[rows].fill(self.last);
    }
}
