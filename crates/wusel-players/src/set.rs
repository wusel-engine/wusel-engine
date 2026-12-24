// SPDX-License-Identifier: GPL-3.0-or-later

use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// A set of players of any size: a bit for each, in as many words as it needs.
///
/// It is stored as a list of words without zeros at the end, so equal sets have equal bytes. (Old
/// states had a number of 32 bits in its place, which is the first word.)
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Players(Vec<u64>);

const BITS: usize = u64::BITS as usize;

impl Players {
    pub const fn new() -> Self {
        Self(Vec::new())
    }

    pub fn one(player: impl Into<usize>) -> Self {
        let mut set = Self::new();
        set.insert(player);
        set
    }

    pub fn contains(&self, player: impl Into<usize>) -> bool {
        let player = player.into();
        self.0.get(player / BITS).is_some_and(|word| word & (1 << (player % BITS)) != 0)
    }

    /// Whether it was not there before.
    pub fn insert(&mut self, player: impl Into<usize>) -> bool {
        let player = player.into();
        if self.contains(player) {
            return false;
        }
        if self.0.len() <= player / BITS {
            self.0.resize(player / BITS + 1, 0);
        }
        self.0[player / BITS] |= 1 << (player % BITS);
        true
    }

    /// Whether it was there.
    pub fn remove(&mut self, player: impl Into<usize>) -> bool {
        let player = player.into();
        let was = self.contains(player);
        if was {
            self.0[player / BITS] &= !(1 << (player % BITS));
            self.trim();
        }
        was
    }

    /// In if it was out, and the other way round.
    pub fn toggle(&mut self, player: impl Into<usize>) {
        let player = player.into();
        if !self.remove(player) {
            self.insert(player);
        }
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn len(&self) -> usize {
        self.0.iter().map(|word| word.count_ones() as usize).sum()
    }

    /// In the order of their numbers.
    pub fn iter(&self) -> impl Iterator<Item = usize> + '_ {
        let bits = |(i, &word): (usize, &u64)| (0..BITS).filter(move |bit| word & (1 << bit) != 0).map(move |bit| i * BITS + bit);
        self.0.iter().enumerate().flat_map(bits)
    }

    /// Everybody of the other set, too.
    pub fn add(&mut self, other: &Self) {
        if self.0.len() < other.0.len() {
            self.0.resize(other.0.len(), 0);
        }
        for (word, more) in self.0.iter_mut().zip(&other.0) {
            *word |= more;
        }
    }

    fn trim(&mut self) {
        while self.0.last() == Some(&0) {
            self.0.pop();
        }
    }
}

impl<P: Into<usize>> FromIterator<P> for Players {
    fn from_iter<I: IntoIterator<Item = P>>(all: I) -> Self {
        let mut set = Self::new();
        for player in all {
            set.insert(player);
        }
        set
    }
}

impl Serialize for Players {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        self.0.serialize(s)
    }
}

impl<'de> Deserialize<'de> for Players {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let mut set = Self(Vec::deserialize(d)?);
        set.trim();
        Ok(set)
    }
}

#[cfg(test)]
mod tests {
    use super::Players;

    #[test]
    fn grows_and_shrinks() {
        let mut set: Players = [3u8, 64, 249].into_iter().collect();
        assert_eq!(set.iter().collect::<Vec<_>>(), [3, 64, 249]);
        assert_eq!((set.len(), set.contains(64u8), set.contains(65u8), set.contains(9000usize)), (3, true, false, false));
        assert!(!set.insert(64u8) && set.remove(249u8) && !set.remove(249u8));
        // the words that are no longer needed are gone: equal sets are equal
        assert_eq!(set, [64u8, 3].into_iter().collect());
        set.toggle(3u8);
        set.toggle(64u8);
        assert_eq!(set, Players::new());
        assert!(set.is_empty());
        set.add(&Players::one(130u8));
        assert_eq!(set.iter().collect::<Vec<_>>(), [130]);
    }
}
