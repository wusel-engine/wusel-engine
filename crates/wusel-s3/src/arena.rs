// SPDX-License-Identifier: GPL-3.0-or-later

//! Stores for the things of the game. Everything is named by a number, never
//! by a reference; looking up something that is gone gives `None`.

use serde::{Deserialize, Serialize};
use std::ops::{Index, IndexMut};
use std::sync::Arc;
use wusel_threads::pieces::Pieces;

/// A number that names a thing in an [`Arena`].
pub trait Id: Copy {
    fn from_number(number: u32) -> Self;
    fn number(self) -> u32;
}

/// A movable. Later ones have higher numbers; a movable that changes its
/// profession keeps its number.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct MovableId(pub u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct BuildingId(pub u32);

/// A connected piece of a player's land. 0 is the land of nobody.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct PartitionId(pub u32);

impl Id for MovableId {
    fn from_number(number: u32) -> Self {
        MovableId(number)
    }
    fn number(self) -> u32 {
        self.0
    }
}

impl Id for BuildingId {
    fn from_number(number: u32) -> Self {
        BuildingId(number)
    }
    fn number(self) -> u32 {
        self.0
    }
}

/// Things in the order they were made. Numbers are never used twice. Copies share the things
/// until one of them changes there.
#[derive(Clone, Debug)]
pub struct Arena<T> {
    items: Pieces<Option<Arc<T>>, 64>,
    count: u32,
}
wusel_layout::nameless!(Arena: Clone { items, count });

impl<T> Default for Arena<T> {
    fn default() -> Self {
        Arena { items: Pieces::default(), count: 0 }
    }
}

impl<T: Clone> Arena<T> {
    /// The number the next thing will get.
    pub fn next(&self) -> u32 {
        self.items.len() as u32
    }

    pub fn add(&mut self, item: T) -> u32 {
        self.items.push(Some(Arc::new(item)));
        self.count += 1;
        self.next() - 1
    }

    pub fn get<I: Id>(&self, id: I) -> Option<&T> {
        self.items.get(id.number() as usize)?.as_deref()
    }

    pub fn get_mut<I: Id>(&mut self, id: I) -> Option<&mut T> {
        self.items.get_mut(id.number() as usize)?.as_mut().map(Arc::make_mut)
    }

    pub fn remove<I: Id>(&mut self, id: I) -> Option<T> {
        let item = self.items.get_mut(id.number() as usize)?.take()?;
        self.count -= 1;
        Some(Arc::unwrap_or_clone(item))
    }

    /// Undoes [`Arena::remove`].
    pub fn put_back<I: Id>(&mut self, id: I, item: T) {
        if let Some(place @ None) = self.items.get_mut(id.number() as usize) {
            *place = Some(Arc::new(item));
            self.count += 1;
        }
    }

    pub fn len(&self) -> usize {
        self.count as usize
    }

    pub fn is_empty(&self) -> bool {
        self.count == 0
    }

    pub fn iter(&self) -> impl Iterator<Item = &T> {
        self.items.iter().filter_map(|i| i.as_deref())
    }

    /// The numbers of everything that is there now, oldest first.
    pub fn ids<I: Id>(&self) -> Vec<I> {
        let there = self.items.iter().enumerate().filter(|(_, i)| i.is_some());
        there.map(|(n, _)| I::from_number(n as u32)).collect()
    }
}

/// Names a thing in a [`Slots`]. Places are used again, the turn tells old
/// names from new ones.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Key {
    slot: u32,
    turn: u32,
}

/// Things that come and go often.
#[derive(Clone, Debug)]
pub struct Slots<T> {
    items: Pieces<(u32, Option<T>), 32>,
    free: Vec<u32>,
}
wusel_layout::nameless!(Slots: Clone { items, free });

impl<T> Default for Slots<T> {
    fn default() -> Self {
        Slots { items: Pieces::default(), free: Vec::new() }
    }
}

impl<T: Clone> Slots<T> {
    pub fn add(&mut self, item: T) -> Key {
        match self.free.pop() {
            Some(slot) => {
                let place = &mut self.items[slot as usize];
                place.0 = place.0.wrapping_add(1);
                place.1 = Some(item);
                Key { slot, turn: place.0 }
            }
            None => {
                self.items.push((0, Some(item)));
                Key { slot: self.items.len() as u32 - 1, turn: 0 }
            }
        }
    }

    pub fn get(&self, key: Key) -> Option<&T> {
        let (turn, item) = self.items.get(key.slot as usize)?;
        if *turn == key.turn { item.as_ref() } else { None }
    }

    pub fn get_mut(&mut self, key: Key) -> Option<&mut T> {
        let (turn, item) = self.items.get_mut(key.slot as usize)?;
        if *turn == key.turn { item.as_mut() } else { None }
    }

    pub fn remove(&mut self, key: Key) -> Option<T> {
        self.get(key)?;
        self.free.push(key.slot);
        self.items[key.slot as usize].1.take()
    }

    pub fn len(&self) -> usize {
        self.items.len() - self.free.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn iter(&self) -> impl Iterator<Item = (Key, &T)> {
        self.items.iter().enumerate().filter_map(|(slot, (turn, item))| {
            item.as_ref().map(|item| (Key { slot: slot as u32, turn: *turn }, item))
        })
    }
}

impl<T: Clone> Index<Key> for Slots<T> {
    type Output = T;
    fn index(&self, key: Key) -> &T {
        self.get(key).expect("the thing is gone")
    }
}

impl<T: Clone> IndexMut<Key> for Slots<T> {
    fn index_mut(&mut self, key: Key) -> &mut T {
        self.get_mut(key).expect("the thing is gone")
    }
}

/// Things lying on the tiles of a map, several on one tile in the order they
/// were put there.
#[derive(Clone, Debug)]
pub struct Things<T> {
    /// First thing of every tile.
    first: Pieces<Option<Key>, 256>,
    things: Slots<Thing<T>>,
}
wusel_layout::nameless!(Things: Clone { first, things });

#[derive(Clone, Debug)]
struct Thing<T> {
    tile: u32,
    next: Option<Key>,
    item: T,
}
wusel_layout::nameless!(Thing { tile, next, item });

impl<T: Clone> Things<T> {
    pub fn new(tiles: usize) -> Self {
        Things { first: Pieces::of(None, tiles), things: Slots::default() }
    }

    pub fn tiles(&self) -> usize {
        self.first.len()
    }

    pub fn add(&mut self, tile: usize, item: T) -> Key {
        let key = self.things.add(Thing { tile: tile as u32, next: None, item });
        match self.keys(tile).filter(|&k| k != key).last() {
            Some(last) => self.things[last].next = Some(key),
            None => self.first[tile] = Some(key),
        }
        key
    }

    pub fn remove(&mut self, key: Key) -> Option<(usize, T)> {
        let gone = self.things.remove(key)?;
        let tile = gone.tile as usize;
        if self.first[tile] == Some(key) {
            self.first[tile] = gone.next;
        } else {
            let mut at = self.first[tile];
            while let Some(k) = at {
                let thing = &mut self.things[k];
                if thing.next == Some(key) {
                    thing.next = gone.next;
                    break;
                }
                at = thing.next;
            }
        }
        Some((tile, gone.item))
    }

    pub fn get(&self, key: Key) -> Option<&T> {
        self.things.get(key).map(|t| &t.item)
    }

    pub fn get_mut(&mut self, key: Key) -> Option<&mut T> {
        self.things.get_mut(key).map(|t| &mut t.item)
    }

    pub fn tile_of(&self, key: Key) -> Option<usize> {
        self.things.get(key).map(|t| t.tile as usize)
    }

    /// The things on a tile, first come first.
    pub fn at(&self, tile: usize) -> impl Iterator<Item = &T> {
        self.keys(tile).map(|k| &self.things[k].item)
    }

    pub fn keys(&self, tile: usize) -> impl Iterator<Item = Key> {
        std::iter::successors(self.first[tile], |&k| self.things[k].next)
    }

    /// The first thing on a tile that fits.
    pub fn find(&self, tile: usize, fits: impl Fn(&T) -> bool) -> Option<Key> {
        self.keys(tile).find(|&k| fits(&self.things[k].item))
    }

    pub fn iter(&self) -> impl Iterator<Item = (usize, &T)> {
        self.things.iter().map(|(_, t)| (t.tile as usize, &t.item))
    }

    pub fn len(&self) -> usize {
        self.things.len()
    }

    pub fn is_empty(&self) -> bool {
        self.things.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_keys_find_nothing() {
        let mut s = Slots::default();
        let a = s.add('a');
        s.remove(a);
        let b = s.add('b');
        assert_eq!((s.get(a), s.get(b)), (None, Some(&'b')));
        assert_eq!(s.remove(a), None);
        assert_eq!(s.len(), 1);
    }

    #[test]
    fn things_keep_their_order() {
        let mut t = Things::new(4);
        let keys: Vec<_> = (0..4).map(|n| t.add(2, n)).collect();
        t.add(1, 9);
        assert_eq!(t.remove(keys[1]), Some((2, 1)));
        assert_eq!(t.at(2).copied().collect::<Vec<_>>(), [0, 2, 3]);
        t.remove(keys[0]);
        t.remove(keys[3]);
        assert_eq!(t.at(2).copied().collect::<Vec<_>>(), [2]);
        t.add(2, 5);
        assert_eq!(t.at(2).copied().collect::<Vec<_>>(), [2, 5]);
        assert_eq!(t.at(0).count(), 0);
    }
}
