// SPDX-License-Identifier: GPL-3.0-or-later

//! Palettes, player colours and the darkening of shadows.

use crate::{Result, invalid, reader::Reader};

/// First palette index of each player's four shades: blue, red, violet,
/// yellow. Settlers' bodies hold numbers that are added to it.
pub const PLAYER_BASES: [u8; 4] = [64, 72, 68, 76];
/// The upper half of the palette holds the lower half darkened: a shadow sets
/// this bit in the pixels it falls on.
pub const DARK: u8 = 0x80;
/// Opacity of a black shadow that darkens true colours as much as [`DARK`]
/// does on average with the game's palette.
pub const SHADOW_ALPHA: u8 = 130;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Palette {
    pub colors: [[u8; 3]; 256],
}

impl Palette {
    /// 256 times red, green, blue.
    pub fn parse(data: &[u8]) -> Result<Self> {
        if data.len() != 256 * 3 {
            return invalid(format!("palette of {} bytes", data.len()));
        }
        let mut r = Reader::new(data);
        let mut colors = [[0; 3]; 256];
        for c in &mut colors {
            *c = r.array()?;
        }
        Ok(Self { colors })
    }

    /// The four shades of a player's colour. Players are 0 to 3.
    pub fn player_shades(&self, player: usize) -> [[u8; 3]; 4] {
        let base = PLAYER_BASES[player % PLAYER_BASES.len()] as usize;
        std::array::from_fn(|i| self.colors[base + i])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors() {
        let data: Vec<u8> = (0..768).map(|i| (i / 3) as u8).collect();
        let p = Palette::parse(&data).unwrap();
        assert_eq!(p.colors[200], [200; 3]);
        assert_eq!(p.player_shades(1), [[72; 3], [73; 3], [74; 3], [75; 3]]);
        assert!(Palette::parse(&data[1..]).is_err());
        assert!(Palette::parse(&[]).is_err());
    }
}
