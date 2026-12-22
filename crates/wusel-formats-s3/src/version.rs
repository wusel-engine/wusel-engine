// Ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
// Copyright (c) 2015 - 2018
// The original is under the MIT License, see LICENSE-JSETTLERS.

//! Recognising editions of the game. The demos number their sequences
//! differently; all numbers in this crate are those of the Gold Edition (the
//! History Edition has the same). JSettlers identifies an edition by a hash
//! over the first picture of every sequence and all interface pictures.

mod tables;

/// Polynomial hash with JSettlers' constants (wrapping 64-bit arithmetic).
pub(crate) fn hash_values(values: impl Iterator<Item = i64>) -> i64 {
    let (mut hash, mut factor) = (1i64, 1i64);
    for v in values {
        factor = factor.wrapping_mul(31);
        hash = hash.wrapping_add(v.wrapping_add(27).wrapping_mul(factor));
    }
    hash
}

/// Hashes of a list of pictures.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Hashes(pub Vec<i64>);

impl Hashes {
    pub fn hash(&self) -> i64 {
        hash_values(self.0.iter().copied())
    }

    /// For each picture its place in `other`, the same place if possible.
    pub fn mapping_to(&self, other: &Hashes) -> Vec<Option<usize>> {
        self.0
            .iter()
            .enumerate()
            .map(|(i, h)| {
                if other.0.get(i) == Some(h) {
                    Some(i)
                } else {
                    other.0.iter().position(|o| o == h)
                }
            })
            .collect()
    }
}

/// Numbers of one DAT file in an edition that differs from the Gold Edition.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FileMapping {
    settler_count: u16,
    settlers: &'static [(u16, u16, u16)],
    gui_count: u16,
    gui: &'static [(u16, u16, u16)],
}

fn find(runs: &[(u16, u16, u16)], index: usize) -> Option<usize> {
    runs.iter().find_map(|&(gold, here, len)| {
        let i = index.checked_sub(gold as usize)?;
        (i < len as usize).then_some(here as usize + i)
    })
}

impl FileMapping {
    /// Number of settler sequences the Gold Edition has in this file.
    pub fn settler_count(&self) -> usize {
        self.settler_count as usize
    }

    /// Number of interface pictures the Gold Edition has in this file.
    pub fn gui_count(&self) -> usize {
        self.gui_count as usize
    }

    /// Where the Gold Edition's sequence `index` is here; `None` = missing.
    pub fn settler(&self, index: usize) -> Option<usize> {
        find(self.settlers, index)
    }

    pub fn gui(&self, index: usize) -> Option<usize> {
        find(self.gui, index)
    }
}

/// An edition with its own numbering.
#[derive(Debug, Clone, Copy)]
pub struct Edition(&'static tables::Edition);

impl Edition {
    /// `None` for all editions numbered like the Gold Edition (and unknown ones).
    pub fn from_id(id: i64) -> Option<Self> {
        tables::EDITIONS.iter().find(|e| e.0 == id).map(Self)
    }

    pub fn all() -> impl Iterator<Item = Self> {
        tables::EDITIONS.iter().map(Self)
    }

    pub fn id(self) -> i64 {
        self.0.0
    }

    pub fn name(self) -> &'static str {
        self.0.1
    }

    /// `None` if the file's numbers are the usual ones.
    pub fn file(self, file: u8) -> Option<&'static FileMapping> {
        self.0.2.iter().find(|f| f.0 == file).map(|f| &f.1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hashing() {
        assert_eq!(hash_values([].into_iter()), 1);
        assert_eq!(hash_values([0].into_iter()), 1 + 27 * 31);
        assert_eq!(hash_values([-1, 5].into_iter()), 1 + 26 * 31 + 32 * 961);
        // wraps instead of overflowing
        hash_values(std::iter::repeat_n(i64::MAX, 100));
    }

    #[test]
    fn mapping() {
        let a = Hashes(vec![1, 2, 3, 4]);
        let b = Hashes(vec![1, 3, 2]);
        assert_eq!(a.mapping_to(&b), [Some(0), Some(2), Some(1), None]);
    }

    #[test]
    fn editions() {
        assert_eq!(Edition::all().count(), 2);
        assert!(Edition::from_id(0).is_none());
        for e in Edition::all() {
            assert_eq!(Edition::from_id(e.id()).unwrap().name(), e.name());
            for (_, f) in e.0.2 {
                for (runs, count) in [(f.settlers, f.settler_count), (f.gui, f.gui_count)] {
                    for w in runs.windows(2) {
                        assert!(w[0].0 + w[0].2 <= w[1].0);
                    }
                    assert!(runs.iter().all(|r| r.0 + r.2 <= count));
                }
            }
        }
    }
}
