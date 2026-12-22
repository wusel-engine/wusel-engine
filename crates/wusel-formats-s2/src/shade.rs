// SPDX-License-Identifier: GPL-3.0-or-later

//! Light tables of the original renderer (`DATA/TEXTURES/GOU*.DAT`): for each
//! brightness and palette colour the palette colour to draw. Found by looking
//! at the files; neither libsiedler2 nor s25client reads them.

use crate::{Error, Result};
use std::path::Path;

/// The brightness that leaves all colours unchanged.
pub const NEUTRAL: u8 = 64;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShadeTable {
    data: Box<[u8; 0x10000]>,
}

impl ShadeTable {
    pub fn open(path: &Path) -> Result<Self> {
        Self::parse(&crate::read_file(path)?)
    }

    /// Accepts only tables whose neutral row changes nothing.
    pub fn parse(data: &[u8]) -> Result<Self> {
        let data: Box<[u8; 0x10000]> = data
            .to_vec()
            .into_boxed_slice()
            .try_into()
            .map_err(|_| Error::Invalid("light table of wrong size".into()))?;
        let table = Self { data };
        if (0..=255).any(|c| table.shade(NEUTRAL, c) != c) {
            return Err(Error::Invalid("not a light table".into()));
        }
        Ok(table)
    }

    pub fn shade(&self, brightness: u8, color: u8) -> u8 {
        self.data[(brightness as usize) << 8 | color as usize]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table() {
        let mut d: Vec<u8> = (0..0x10000).map(|i| i as u8).collect();
        d[(10 << 8) + 7] = 99;
        let t = ShadeTable::parse(&d).unwrap();
        assert_eq!((t.shade(10, 7), t.shade(NEUTRAL, 7)), (99, 7));
        assert!(ShadeTable::parse(&d[1..]).is_err());
        assert!(ShadeTable::parse(&[0; 0x10000]).is_err());
    }
}
