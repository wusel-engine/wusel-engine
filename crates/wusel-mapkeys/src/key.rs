// SPDX-License-Identifier: GPL-3.0-or-later

//! The key of a random map of Settlers IV: eight letters and digits that hold
//! all its settings.
//!
//! The same generator also makes larger maps than the original offers
//! ([`Key::LARGER`]). A key of the original has no room for their size, so
//! theirs has a ninth letter: 1 … 4 for the size, whose usual place is empty.
//! So have the maps of other equal parts than the original knows
//! ([`Mirror::EVERY`]): 8, 16 or 24 more, and the rest at the place of the
//! original's mirrors. The original takes no such key.

use std::fmt;
use std::str::FromStr;

/// Everything a random map of Settlers IV is made from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Key {
    /// 0 … 999 999
    pub seed: u32,
    /// 256 … 1024 in steps of 64, or one of [`Key::LARGER`]
    pub size: u16,
    /// Land in percent, 10 … 90 in steps of 10
    pub land: u8,
    /// 5 few, 10 usual, 15 many; 20 only in keys that somebody made up
    pub minerals: u8,
    pub mirror: Mirror,
    /// 1 … 8, see [`Key::seats`]
    pub players: u8,
}

/// The equal parts of a map. First the lines that the original mirrors at: the
/// picture of a map leans, so one is short and one is long.
///
/// Every point of this ground has six neighbours, so a map can be turned by a
/// sixth and not by a quarter. The parts that meet in the middle at other
/// angles than those of the leaning square lie in a hexagon, the two pointed
/// corners of the map are sea.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Mirror {
    #[default]
    None,
    Short,
    Long,
    Both,
    /// Two halves, each the other one turned by half.
    HalfTurn,
    /// Four, mirrored at an upright cross.
    Cross,
    /// Four, mirrored at a cross that leans the other way than the diagonals.
    Aslant,
    /// Three, each the one before turned by a third.
    ThirdTurns,
    /// Six, turned by a sixth.
    SixthTurns,
    /// Six, each the mirror image of its neighbours.
    SixthMirrors,
}

impl Mirror {
    /// Those of the original.
    pub const ALL: [Mirror; 4] = [Mirror::None, Mirror::Short, Mirror::Long, Mirror::Both];
    /// Ours, too. A key holds the place in this list: new ones only at the end.
    pub const EVERY: [Mirror; 10] = [
        Mirror::None,
        Mirror::Short,
        Mirror::Long,
        Mirror::Both,
        Mirror::HalfTurn,
        Mirror::Cross,
        Mirror::Aslant,
        Mirror::ThirdTurns,
        Mirror::SixthTurns,
        Mirror::SixthMirrors,
    ];

    /// The original has no such maps.
    pub fn only_ours(self) -> bool {
        self as usize >= Self::ALL.len()
    }

    /// The number of equal parts.
    pub fn parts(self) -> u8 {
        match self {
            Mirror::None => 1,
            Mirror::Short | Mirror::Long | Mirror::HalfTurn => 2,
            Mirror::ThirdTurns => 3,
            Mirror::Both | Mirror::Cross | Mirror::Aslant => 4,
            Mirror::SixthTurns | Mirror::SixthMirrors => 6,
        }
    }

    pub fn short(self) -> bool {
        matches!(self, Mirror::Short | Mirror::Both)
    }

    pub fn long(self) -> bool {
        matches!(self, Mirror::Long | Mirror::Both)
    }
}

impl Default for Key {
    /// What the original's page shows at first (with a random seed).
    fn default() -> Self {
        Key { seed: 0, size: 512, land: 70, minerals: 10, mirror: Mirror::None, players: 2 }
    }
}

pub(crate) const DIGITS: &[u8; 32] = b"0123456789ABCDEFGHIJKLMNOPQRSTUV";

impl Key {
    pub const LETTERS: usize = 8;
    pub const SEEDS: u32 = 1_000_000;
    /// Sizes the original does not offer, though its generator makes such maps, too.
    pub const LARGER: [u16; 4] = [1280, 1536, 1792, 2048];

    /// The map is larger than any the original offers, and it does not take the key.
    pub fn is_larger(&self) -> bool {
        self.size > 1024
    }

    /// The original does not take the key: the map is larger than any there, or has other parts.
    pub fn only_ours(&self) -> bool {
        self.is_larger() || self.mirror.only_ours()
    }

    /// For how many players there can be a map of these parts. The original has its maps for any
    /// number; on ours everybody has the same place as the others.
    pub fn seats(mirror: Mirror) -> &'static [u8] {
        match mirror {
            Mirror::None | Mirror::Short | Mirror::Long | Mirror::Both => &[1, 2, 3, 4, 5, 6, 7, 8],
            Mirror::HalfTurn => &[2, 4, 6, 8],
            Mirror::Cross | Mirror::Aslant => &[2, 4, 8],
            Mirror::ThirdTurns => &[3, 6],
            Mirror::SixthTurns | Mirror::SixthMirrors => &[2, 3, 6],
        }
    }

    /// The same with the nearest number of players that is possible.
    pub fn seated(self) -> Key {
        let near = Self::seats(self.mirror).iter().min_by_key(|p| p.abs_diff(self.players));
        Key { players: near.copied().unwrap_or(self.players), ..self }
    }

    /// Would the original take these settings, but for a size of [`Self::LARGER`] and parts of ours?
    pub fn valid(&self) -> bool {
        self.seed < Self::SEEDS
            && ((256..=1024).contains(&self.size) && self.size % 64 == 0 || Self::LARGER.contains(&self.size))
            && (10..=90).contains(&self.land)
            && self.land % 10 == 0
            && matches!(self.minerals, 5 | 10 | 15 | 20)
            && Self::seats(self.mirror).contains(&self.players)
    }

    fn number(&self) -> u64 {
        u64::from(self.players - 1)
            | u64::from(self.minerals / 5 - 1) << 3
            | u64::from(if self.is_larger() { 0 } else { self.size / 64 - 4 }) << 5
            | (self.mirror as u64 & 3) << 9
            | u64::from(self.land / 10 - 1) << 11
            | u64::from(self.seed) << 15
            | Self::LARGER.iter().position(|s| *s == self.size).map_or(0, |n| n as u64 + 1) << 40
            | (self.mirror as u64 >> 2) << 43
    }
}

/// `LSGN5SF0`
impl fmt::Display for Key {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let n = self.number();
        // the smallest digit comes first
        (0..Self::LETTERS + usize::from(self.only_ours())).try_for_each(|i| write!(f, "{}", DIGITS[(n >> (5 * i) & 31) as usize] as char))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("this is no key of a map")]
pub struct NoKey;

/// The number in a key of so many letters. Also takes small letters, and what
/// the original writes before a key (`RD_`) or around it (`[…]`, `<…>`).
pub(crate) fn digits(s: &str, letters: usize) -> Result<u64, NoKey> {
    let s = s.trim();
    let s = s.get(..3).filter(|p| p.eq_ignore_ascii_case("RD_")).map_or(s, |_| &s[3..]);
    let s = s.trim_start_matches(['[', '<']).trim_end_matches([']', '>']);
    if s.len() != letters {
        return Err(NoKey);
    }
    let digit = |c: u8| DIGITS.iter().position(|d| *d == c.to_ascii_uppercase()).ok_or(NoKey);
    s.bytes().rev().try_fold(0u64, |n, c| Ok(n << 5 | digit(c)? as u64))
}

impl FromStr for Key {
    type Err = NoKey;

    fn from_str(s: &str) -> Result<Key, NoKey> {
        let (n, longer) = match digits(s, Self::LETTERS) {
            Ok(n) => (n, false),
            // (never a letter more than needed)
            Err(_) => (digits(s, Self::LETTERS + 1)?, true),
        };
        let part = |from: u32, digits: u32| (n >> from & ((1 << digits) - 1)) as u32;
        let usual = part(5, 4) as u16;
        let size = match (part(40, 3) as usize).checked_sub(1) {
            None => (usual + 4) * 64,
            Some(at) => *Self::LARGER.get(at).filter(|_| usual == 0).ok_or(NoKey)?,
        };
        let key = Key {
            players: part(0, 3) as u8 + 1,
            minerals: (part(3, 2) as u8 + 1) * 5,
            size,
            mirror: *Mirror::EVERY.get((part(43, 2) << 2 | part(9, 2)) as usize).ok_or(NoKey)?,
            land: (part(11, 4) as u8 + 1) * 10,
            seed: part(15, 20),
        };
        if part(35, 5) == 0 && key.valid() && key.only_ours() == longer { Ok(key) } else { Err(NoKey) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_as_the_original_writes_them() {
        let key: Key = "LSGN5SF0".parse().unwrap();
        assert_eq!(key, Key { seed: 520_375, size: 1024, land: 90, minerals: 15, mirror: Mirror::Short, players: 6 });
        let other: Key = "LSG0U650".parse().unwrap();
        assert_eq!(other, Key { seed: 170_944, ..key });
        for s in ["RD_LSGN5SF0", "rd_lsgn5sf0", " [LSGN5SF0]", "<LSGN5SF0>", "lsgn5sf0\n"] {
            assert_eq!(s.parse(), Ok(key), "{s}");
        }
        for s in ["", "RD_", "LSGN5SF", "LSGN5SF00", "LSGN5SF1", "LSGN5SW0", "VVVVVVV0", "LSGN5Sß0", "ß", "RDß"] {
            assert_eq!(s.parse::<Key>(), Err(NoKey), "{s}");
        }
    }

    #[test]
    fn larger_ones_have_a_letter_more() {
        let key: Key = "LSGN5SF0".parse().unwrap();
        let all = Key::LARGER.map(|size| Key { size, ..key }.to_string());
        assert_eq!(all, ["LGGN5SF01", "LGGN5SF02", "LGGN5SF03", "LGGN5SF04"]);
        assert_eq!("rd_lggn5sf04".parse(), Ok(Key { size: 2048, ..key }));
        // no letter more than needed, and only one text for one map
        for s in ["LGGN5SF00", "LGGN5SF05", "LSGN5SF01", "LGGN5SF14", "LGGN5SF004"] {
            assert_eq!(s.parse::<Key>(), Err(NoKey), "{s}");
        }
    }

    /// The numbers of our parts: a key that somebody has must give its map for ever.
    #[test]
    fn other_parts_have_a_letter_more() {
        let key = Key { players: 6, ..Key::default() };
        let of = |mirror, size| Key { mirror, size, ..key }.seated().to_string();
        let all = Mirror::EVERY.map(|mirror| of(mirror, 512));
        assert_eq!(all, ["D4C00000", "DKC00000", "D4D00000", "DKD00000", "D4C000008", "BKC000008", "B4D000008", "DKD000008", "D4C00000G", "DKC00000G"]);
        assert_eq!(of(Mirror::ThirdTurns, 2048), "DGD00000C");
        for (n, mirror) in Mirror::EVERY.into_iter().enumerate() {
            assert_eq!((mirror as usize, mirror.only_ours()), (n, n > 3));
            for size in [256, 1024, 1280, 2048] {
                for players in Key::seats(mirror) {
                    let key = Key { mirror, size, players: *players, seed: 999_999, ..key };
                    assert!(key.valid() && key.seated() == key);
                    assert_eq!(key.to_string().parse(), Ok(key));
                    assert_eq!(key.to_string().len(), if key.only_ours() { 9 } else { 8 });
                }
            }
        }
        // five players in three parts, parts and sizes there are not, a letter for nothing
        for s in ["CKD000008", "D4D00000G", "DKD00000G", "D4C00000O", "D4C000000", "D4C00000V", "D4C000005", "D4C00000D", "D4C000009"] {
            assert_eq!(s.parse::<Key>(), Err(NoKey), "{s}");
        }
    }

    #[test]
    fn there_and_back() {
        let mut n = 0;
        for size in (256..=1024).step_by(64).chain(Key::LARGER) {
            for land in (10..=90).step_by(10) {
                for (minerals, mirror) in [5, 10, 15, 20].into_iter().flat_map(|m| Mirror::ALL.map(|a| (m, a))) {
                    for players in 1..=8 {
                        n += 1;
                        let key = Key { seed: n * 7919 % Key::SEEDS, size, land, minerals, mirror, players };
                        assert!(key.valid());
                        assert_eq!(key.to_string().parse(), Ok(key));
                    }
                }
            }
        }
        assert_eq!(Key { seed: 999_999, ..Key::default() }.to_string().len(), 8);
    }
}
