// SPDX-License-Identifier: GPL-3.0-or-later

//! A number for every node of the land, most of them zero: what one of many players knows of land
//! that is far away shall take no memory.

use serde::de::{Deserialize, Deserializer, SeqAccess, Visitor};
use serde::ser::{Serialize, SerializeSeq, Serializer};
use std::fmt::Debug;
use std::marker::PhantomData;

const PIECE: usize = 64;

/// Pieces of 64 nodes; one of zeros only is not there. It is stored as a plain list, so
/// savegames do not see it.
#[derive(Clone, Default)]
pub struct Pieces<T> {
    len: usize,
    all: Vec<Option<Box<[T; PIECE]>>>,
}

impl<T: Copy + Default + PartialEq> Pieces<T> {
    pub fn new(len: usize) -> Self {
        Self { len, all: vec![None; len.div_ceil(PIECE)] }
    }

    /// (nobody has an empty list)
    pub fn get(&self, i: usize) -> T {
        self.all.get(i / PIECE).and_then(Option::as_ref).map_or_else(T::default, |p| p[i % PIECE])
    }

    pub fn at(&mut self, i: usize) -> &mut T {
        assert!(i < self.len);
        &mut self.all[i / PIECE].get_or_insert_with(|| Box::new([T::default(); PIECE]))[i % PIECE]
    }

    /// Where something else than a zero can be, in order.
    pub fn places(&self) -> impl Iterator<Item = usize> + '_ {
        let there = self.all.iter().enumerate().filter(|(_, piece)| piece.is_some());
        there.flat_map(|(n, _)| n * PIECE..((n + 1) * PIECE).min(self.len))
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

impl<T: Copy + Default + PartialEq + Serialize> Serialize for Pieces<T> {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let mut seq = s.serialize_seq(Some(self.len))?;
        for i in 0..self.len {
            seq.serialize_element(&self.get(i))?;
        }
        seq.end()
    }
}

impl<'de, T: Copy + Default + PartialEq + Deserialize<'de>> Deserialize<'de> for Pieces<T> {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct List<T>(PhantomData<T>);
        impl<'de, T: Copy + Default + PartialEq + Deserialize<'de>> Visitor<'de> for List<T> {
            type Value = Pieces<T>;

            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("a list of numbers")
            }

            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Pieces<T>, A::Error> {
                let mut out = Pieces::default();
                while let Some(v) = seq.next_element::<T>()? {
                    if out.len % PIECE == 0 {
                        out.all.push(None);
                    }
                    out.len += 1;
                    out.set(out.len - 1, v);
                }
                Ok(out)
            }
        }
        d.deserialize_seq(List(PhantomData))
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
        // the bytes of a savegame are those of a list
        let bytes = bincode::serialize(&pieces).unwrap();
        assert_eq!(bytes, bincode::serialize(&list).unwrap());
        let again: Pieces<u32> = bincode::deserialize(&bytes).unwrap();
        assert!(again.len == LEN && (0..LEN).all(|i| again.get(i) == list[i]));
        assert_eq!(again.all.iter().flatten().count(), 3, "a piece of zeros is not there");
    }
}
