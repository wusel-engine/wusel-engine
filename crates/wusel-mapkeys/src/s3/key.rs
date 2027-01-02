// SPDX-License-Identifier: GPL-3.0-or-later

//! The key of a random map in the manner of Settlers III. The original's page
//! has two settings, size and mirror, and neither shows nor takes a key; this
//! key is ours, and shorter than those of Settlers IV.

use crate::key::{DIGITS, Mirror, NoKey};
use std::fmt;
use std::str::FromStr;

/// Everything a random map of this kind is made from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Key {
    /// 0 … 999 999
    pub seed: u32,
    /// 384 … 768 in steps of 64
    pub size: u16,
    pub mirror: Mirror,
    /// See [`Key::seats`].
    pub players: u8,
}

impl Default for Key {
    /// Size and mirror as the original's page shows them at first.
    fn default() -> Self {
        Key { seed: 0, size: 384, mirror: Mirror::None, players: 4 }
    }
}

impl Key {
    pub const LETTERS: usize = 6;
    pub const SEEDS: u32 = 1_000_000;
    pub const SIZES: [u16; 7] = [384, 448, 512, 576, 640, 704, 768];

    /// For how many players there can be a map of this size and mirror.
    pub fn seats(size: u16, mirror: Mirror) -> impl Iterator<Item = u8> {
        let most = match size {
            ..448 => 8,
            448 => 10,
            512 => 14,
            576 => 18,
            _ => 20,
        };
        // (everybody has an opposite)
        let step = if mirror == Mirror::Both { 4 } else { 2 };
        (2..=most).filter(move |p| mirror == Mirror::None || p % step == 0)
    }

    pub fn valid(&self) -> bool {
        self.seed < Self::SEEDS && !self.mirror.only_ours() && Self::SIZES.contains(&self.size) && Self::seats(self.size, self.mirror).any(|p| p == self.players)
    }

    /// The same with the nearest number of players that is possible.
    pub fn seated(self) -> Key {
        let near = Self::seats(self.size, self.mirror).min_by_key(|p| p.abs_diff(self.players));
        Key { players: near.unwrap_or(4), ..self }
    }

    fn number(&self) -> u32 {
        u32::from(self.players - 1) | u32::from(self.size / 64 - 6) << 5 | (self.mirror as u32) << 8 | self.seed << 10
    }
}

/// `7001AB`
impl fmt::Display for Key {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let n = self.number();
        (0..Self::LETTERS).try_for_each(|i| write!(f, "{}", DIGITS[(n >> (5 * i) & 31) as usize] as char))
    }
}

impl FromStr for Key {
    type Err = NoKey;

    fn from_str(s: &str) -> Result<Key, NoKey> {
        let n = crate::key::digits(s, Self::LETTERS)? as u32;
        let key = Key {
            players: (n & 31) as u8 + 1,
            size: ((n >> 5 & 7) as u16 + 6) * 64,
            mirror: Mirror::ALL[(n >> 8 & 3) as usize],
            seed: n >> 10,
        };
        if key.valid() { Ok(key) } else { Err(NoKey) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn there_and_back() {
        let mut n = 0;
        for size in Key::SIZES {
            for mirror in Mirror::ALL {
                for players in Key::seats(size, mirror) {
                    n += 1;
                    let key = Key { seed: n * 104_729 % Key::SEEDS, size, mirror, players };
                    assert!(key.valid() && key.seated() == key);
                    assert_eq!(key.to_string().len(), Key::LETTERS);
                    assert_eq!(key.to_string().parse(), Ok(key));
                    assert_eq!(format!(" rd_{}\n", key.to_string().to_lowercase()).parse(), Ok(key));
                }
            }
        }
        // (one player, 32 of them, six in four equal parts, a size there is not)
        for s in ["", "RD_", "LSGN5SF0", "00000", "000000", "V00000", "5O0000", "770000"] {
            assert_eq!(s.parse::<Key>(), Err(NoKey), "{s}");
        }
    }

    #[test]
    fn seats() {
        let of = |size, mirror| Key::seats(size, mirror).collect::<Vec<_>>();
        assert_eq!(of(384, Mirror::None), [2, 3, 4, 5, 6, 7, 8]);
        assert_eq!(of(448, Mirror::Long), [2, 4, 6, 8, 10]);
        assert_eq!(of(768, Mirror::Both), [4, 8, 12, 16, 20]);
        let key = Key { players: 7, ..Key::default() };
        assert_eq!(Key { mirror: Mirror::Both, ..key }.seated().players, 8);
    }
}
