// SPDX-License-Identifier: GPL-3.0-or-later

//! A number for every node of the land, most of them zero: what one of many players knows of land
//! that is far away shall take no memory.

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::fmt::Debug;
use std::sync::Arc;
use wusel_threads::pieces::Pieces as Shared;

const PIECE: usize = 64;

/// Pieces of 64 nodes; one that never had anything else than zeros is not there. Of those with
/// zeros only none is stored, so that a loaded match has the same bytes as one that went on.
/// Copies share the pieces that are the same.
#[derive(Clone, Default)]
pub struct Pieces<T> {
    len: usize,
    all: Shared<Option<Arc<[T; PIECE]>>, 64>,
}

impl<T: Copy + Default + PartialEq> Pieces<T> {
    pub fn new(len: usize) -> Self {
        Self { len, all: Shared::of(None, len.div_ceil(PIECE)) }
    }

    /// What was a plain list.
    pub fn of(list: &[T]) -> Self {
        let mut out = Self::new(list.len());
        list.iter().enumerate().for_each(|(i, v)| out.set(i, *v));
        out
    }

    /// By their numbers.
    fn filled(&self) -> impl Iterator<Item = (usize, &[T; PIECE])> {
        let there = self.all.iter().enumerate().filter_map(|(n, piece)| Some((n, piece.as_deref()?)));
        there.filter(|(_, piece)| piece.iter().any(|v| *v != T::default()))
    }

    /// (nobody has an empty list)
    pub fn get(&self, i: usize) -> T {
        self.all.get(i / PIECE).and_then(Option::as_ref).map_or_else(T::default, |p| p[i % PIECE])
    }

    pub fn at(&mut self, i: usize) -> &mut T {
        assert!(i < self.len);
        &mut Arc::make_mut(self.all[i / PIECE].get_or_insert_with(|| Arc::new([T::default(); PIECE])))[i % PIECE]
    }

    /// Where something else than a zero can be, in order.
    pub fn places(&self) -> impl Iterator<Item = usize> + '_ {
        self.filled().flat_map(|(n, _)| n * PIECE..((n + 1) * PIECE).min(self.len))
    }

    /// (a piece is not made for a zero)
    pub fn set(&mut self, i: usize, value: T) {
        if self.get(i) != value {
            *self.at(i) = value;
        }
    }
}

impl<T: Copy + Default + PartialEq> Debug for Pieces<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} of {} pieces", self.all.iter().flatten().count(), self.all.len())
    }
}

/// How many nodes there are, the numbers of the pieces, and what is in them one after the other.
type Stored<T> = (u32, Vec<u32>, Vec<T>);

impl<T: Copy + Default + PartialEq + Serialize> Serialize for Pieces<T> {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let (numbers, pieces): (Vec<u32>, Vec<&[T; PIECE]>) = self.filled().map(|(n, piece)| (n as u32, piece)).unzip();
        let stored: Stored<T> = (self.len as u32, numbers, pieces.into_iter().flatten().copied().collect());
        stored.serialize(s)
    }
}

impl<'de, T: Copy + Default + PartialEq + Deserialize<'de>> Deserialize<'de> for Pieces<T> {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let (len, numbers, values) = <Stored<T>>::deserialize(d)?;
        let mut out = Self::new(len as usize);
        // (in a damaged file there can be anything)
        for (n, values) in numbers.into_iter().zip(values.chunks(PIECE)) {
            if let Some(piece) = out.all.get_mut(n as usize) {
                let piece = piece.get_or_insert_with(|| Arc::new([T::default(); PIECE]));
                Arc::make_mut(piece)[..values.len()].copy_from_slice(values);
            }
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn like_a_plain_list() {
        const LEN: usize = 5 * PIECE + 9;
        let mut list = vec![0u32; LEN];
        let mut pieces = Pieces::<u32>::new(LEN);
        for (i, v) in [(3, 7), (PIECE * 2, 1), (PIECE * 2 + 1, 9), (LEN - 1, 4), (3, 0)] {
            list[i] = v;
            pieces.set(i, v);
        }
        *pieces.at(70) += 2;
        list[70] += 2;
        assert!((0..LEN).all(|i| pieces.get(i) == list[i]));
        assert_eq!(pieces.all.iter().flatten().count(), 4);
        // the piece that has only zeros by now is not stored
        let bytes = bincode::serialize(&pieces).unwrap();
        assert_eq!(bytes.len(), 4 + (8 + 3 * 4) + (8 + 3 * PIECE * 4));
        let again: Pieces<u32> = bincode::deserialize(&bytes).unwrap();
        for again in [again, Pieces::of(&list)] {
            assert!(again.len == LEN && (0..LEN).all(|i| again.get(i) == list[i]));
            assert_eq!(bincode::serialize(&again).unwrap(), bytes);
            assert_eq!(again.places().collect::<Vec<_>>(), pieces.places().collect::<Vec<_>>());
        }
        assert_eq!(pieces.places().last(), Some(LEN - 1));
        assert!(bincode::deserialize::<Pieces<u32>>(&bytes[..bytes.len() - 1]).is_err());
        let strange: Pieces<u32> = bincode::deserialize(&bincode::serialize(&(70u32, vec![9u32, 1, 0], vec![5u32; 65])).unwrap()).unwrap();
        assert_eq!((strange.get(64), strange.get(65)), (5, 0));
    }
}
