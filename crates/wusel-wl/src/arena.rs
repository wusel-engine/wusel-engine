// SPDX-License-Identifier: GPL-3.0-or-later

//! Ids instead of pointers. The number of an id is never used again, so an
//! old one simply finds nothing. Ids sort by age.

use serde::{Deserialize, Serialize};
use wusel_threads::pieces::Pieces;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Id {
    pub number: u32,
    slot: u32,
}

impl Id {
    /// For tables beside the arena.
    pub(crate) fn slot(self) -> usize {
        self.slot as usize
    }

    /// As one number, for scripts.
    pub(crate) fn packed(self) -> u64 {
        u64::from(self.slot) << 32 | u64::from(self.number)
    }

    pub(crate) fn unpacked(n: u64) -> Id {
        Id { number: n as u32, slot: (n >> 32) as u32 }
    }
}

impl std::fmt::Debug for Id {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "#{}", self.number)
    }
}

#[derive(Clone)]
pub struct Arena<T> {
    slots: Pieces<Option<(u32, T)>, 32>,
    free: Vec<u32>,
    last: u32,
}
wusel_layout::nameless!(Arena: Clone { slots, free, last });

impl<T> Default for Arena<T> {
    fn default() -> Self {
        Self { slots: Pieces::default(), free: Vec::new(), last: 0 }
    }
}

impl<T: Clone> Arena<T> {
    pub fn add(&mut self, thing: T) -> Id {
        self.last += 1;
        let slot = self.free.pop().unwrap_or_else(|| {
            self.slots.push(None);
            self.slots.len() as u32 - 1
        });
        self.slots[slot as usize] = Some((self.last, thing));
        Id { number: self.last, slot }
    }

    pub fn remove(&mut self, id: Id) -> Option<T> {
        self.get(id)?;
        self.free.push(id.slot);
        self.slots.get_mut(id.slot as usize)?.take().map(|(_, thing)| thing)
    }

    pub fn get(&self, id: Id) -> Option<&T> {
        self.slots.get(id.slot as usize)?.as_ref().filter(|s| s.0 == id.number).map(|s| &s.1)
    }

    pub fn get_mut(&mut self, id: Id) -> Option<&mut T> {
        self.slots.get_mut(id.slot as usize)?.as_mut().filter(|s| s.0 == id.number).map(|s| &mut s.1)
    }

    pub fn len(&self) -> usize {
        self.slots.len() - self.free.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// All of them by slot, not by age.
    pub fn iter(&self) -> impl Iterator<Item = (Id, &T)> {
        let id = |slot: usize, number: u32| Id { number, slot: slot as u32 };
        self.slots.iter().enumerate().filter_map(move |(slot, s)| s.as_ref().map(|(n, thing)| (id(slot, *n), thing)))
    }
}
