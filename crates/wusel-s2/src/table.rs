// SPDX-License-Identifier: GPL-3.0-or-later

//! A fixed array with one entry per value of an enum (`table[Good::Boards]`).
//! serde knows arrays only up to 32 entries, hence the small wrapper.

use serde::de::Error;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::ops::{Index, IndexMut};

/// Something that counts from zero and can pick an entry of a [`Table`].
pub trait Key: Copy {
    fn key(self) -> usize;
}

impl Key for usize {
    fn key(self) -> usize {
        self
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Table<T, const N: usize>(pub [T; N]);

impl<T: Default, const N: usize> Default for Table<T, N> {
    fn default() -> Self {
        Self(std::array::from_fn(|_| T::default()))
    }
}

impl<T, K: Key, const N: usize> Index<K> for Table<T, N> {
    type Output = T;
    fn index(&self, key: K) -> &T {
        &self.0[key.key()]
    }
}

impl<T, K: Key, const N: usize> IndexMut<K> for Table<T, N> {
    fn index_mut(&mut self, key: K) -> &mut T {
        &mut self.0[key.key()]
    }
}

impl<T, const N: usize> Table<T, N> {
    pub fn iter(&self) -> std::slice::Iter<'_, T> {
        self.0.iter()
    }
}

impl<T: Serialize, const N: usize> Serialize for Table<T, N> {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        self.0.as_slice().serialize(s)
    }
}

/// A savegame of an older version has a shorter table: what is new comes last and gets nothing.
impl<'de, T: Deserialize<'de> + Default, const N: usize> Deserialize<'de> for Table<T, N> {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let mut items = Vec::<T>::deserialize(d)?;
        if items.len() < N {
            items.resize_with(N, T::default);
        }
        items.try_into().map(Self).map_err(|_| D::Error::custom("wrong table size"))
    }
}
