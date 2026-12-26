// SPDX-License-Identifier: GPL-3.0-or-later

//! Ids instead of pointers. An id is a running number, handed out in the order in which
//! things are created, plus the slot the thing sits in. The number is never used again,
//! so an old id simply finds nothing. Ids sort by age.

use crate::object::Object;
use serde::{Deserialize, Serialize};
use wusel_threads::pieces::Pieces;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct ObjId {
    pub number: u32,
    slot: u32,
}

impl std::fmt::Debug for ObjId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "#{}", self.number)
    }
}

impl ObjId {
    /// As one number, for whoever keeps ids of several games. It never changes.
    pub fn to_bits(self) -> u64 {
        u64::from(self.number) << 32 | u64::from(self.slot)
    }

    pub fn from_bits(bits: u64) -> Self {
        Self { number: (bits >> 32) as u32, slot: bits as u32 }
    }

    /// Index for scratch tables with one entry per object.
    pub fn slot(self) -> usize {
        self.slot as usize
    }
}

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Arena {
    slots: Pieces<Option<(u32, Object)>, 16>,
    free: Vec<u32>,
    last: u32,
}

impl Arena {
    /// The id the next object gets.
    pub fn add(&mut self, object: Object) -> ObjId {
        self.last += 1;
        let slot = match self.free.pop() {
            Some(slot) => slot,
            None => {
                self.slots.push(None);
                self.slots.len() as u32 - 1
            }
        };
        self.slots[slot as usize] = Some((self.last, object));
        ObjId { number: self.last, slot }
    }

    pub fn remove(&mut self, id: ObjId) -> Option<Object> {
        self.get(id)?;
        self.free.push(id.slot);
        self.slots.get_mut(id.slot())?.take().map(|(_, object)| object)
    }

    pub fn get(&self, id: ObjId) -> Option<&Object> {
        match self.slots.get(id.slot()) {
            Some(Some((number, object))) if *number == id.number => Some(object),
            _ => None,
        }
    }

    pub fn get_mut(&mut self, id: ObjId) -> Option<&mut Object> {
        match self.slots.get_mut(id.slot()) {
            Some(Some((number, object))) if *number == id.number => Some(object),
            _ => None,
        }
    }

    /// Slots in use or free, the size a scratch table needs.
    pub fn slots(&self) -> usize {
        self.slots.len()
    }

    pub fn len(&self) -> usize {
        self.slots.len() - self.free.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// All objects by slot (not by age).
    pub fn iter(&self) -> impl Iterator<Item = (ObjId, &Object)> {
        self.slots.iter().enumerate().filter_map(|(slot, entry)| {
            entry.as_ref().map(|(number, object)| (ObjId { number: *number, slot: slot as u32 }, object))
        })
    }
}
