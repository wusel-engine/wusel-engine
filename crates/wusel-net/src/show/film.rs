// SPDX-License-Identifier: GPL-3.0-or-later

//! A whole replay in memory: the [`Film`] is what everybody needs of it, the [`Shelf`] has states
//! to begin from in between.

use super::checksum;
use crate::msg::{compress, decompress, tolerant};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex, MutexGuard};
use wusel_match::{Match, Order, Rulebook};

/// A state that the recording has.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct State {
    pub tick: u32,
    /// Of the packed state.
    pub size: u32,
    pub checksum: u64,
}

impl State {
    pub fn of(tick: u32, packed: &[u8]) -> State {
        State { tick, size: packed.len() as u32, checksum: checksum(packed) }
    }

    pub fn fits(&self, packed: &[u8]) -> bool {
        State::of(self.tick, packed) == *self
    }
}

/// It travels from the host to everybody, so new fields go to the end.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Film {
    /// What the recording says about itself. Only the client reads it.
    pub head: Vec<u8>,
    pub end: u32,
    /// The state it begins with, packed ([`compress`] of `Match::to_bytes`).
    pub first: Vec<u8>,
    pub start: u32,
    /// The orders of a tick, those of no tick left out: `bincode` of `Vec<(u8, Order)>`.
    pub orders: BTreeMap<u32, Vec<u8>>,
    /// `Match::quick_hash` after a tick.
    pub checksums: BTreeMap<u32, u64>,
    /// The states in between that the host can send.
    pub states: Vec<State>,
}

impl Film {
    pub fn pack(&self) -> Vec<u8> {
        compress(&bincode::serialize(self).expect("encode film"))
    }

    /// `None`: damaged.
    pub fn unpack(data: &[u8]) -> Option<Film> {
        let film: Film = tolerant(&decompress(data)?)?;
        (film.start <= film.end && !film.first.is_empty()).then_some(film)
    }

    /// The match at its beginning.
    pub fn begin(&self, book: &Rulebook) -> Result<Match, String> {
        read(&self.first, book)
    }

    /// The next tick of `game`, which is at any tick of this replay. False if there is none.
    pub fn step(&self, game: &mut Match) -> bool {
        let next = game.tick() + 1;
        if next > self.end {
            return false;
        }
        let orders: Vec<(u8, Order)> = self.orders.get(&next).and_then(|o| bincode::deserialize(o).ok()).unwrap_or_default();
        game.step(&orders);
        true
    }

    /// Whether it goes here as it went when it was recorded. (True, too, if nobody knows.)
    pub fn agrees(&self, game: &Match) -> bool {
        self.checksums.get(&game.tick()).is_none_or(|c| *c == game.quick_hash())
    }

    pub fn state(&self, tick: u32) -> Option<&State> {
        self.states.iter().find(|s| s.tick == tick)
    }

    /// The last state of the recording that is not after `tick`.
    pub fn state_before(&self, tick: u32) -> Option<u32> {
        self.states.iter().map(|s| s.tick).filter(|t| *t <= tick).max()
    }
}

/// A packed state.
pub(super) fn read(packed: &[u8], book: &Rulebook) -> Result<Match, String> {
    Match::from_bytes(&decompress(packed).ok_or("the replay is damaged")?, book)
}

/// Packed quickly: these states are kept for a while, not sent.
pub(super) fn write(game: &Match) -> Vec<u8> {
    miniz_oxide::deflate::compress_to_vec(&game.to_bytes(), 1)
}

#[derive(Default)]
struct States {
    by_tick: BTreeMap<u32, Arc<Vec<u8>>>,
    /// Those of the recording: they stay.
    recorded: BTreeSet<u32>,
    /// Bytes of those that can go, and how many they may be.
    used: usize,
    room: usize,
}

/// States by their tick, for everybody who needs some.
#[derive(Clone, Default)]
pub struct Shelf(Arc<Mutex<States>>);

impl Shelf {
    /// With `room` bytes for states that are calculated here or fetched.
    pub fn new(room: usize) -> Shelf {
        Shelf(Arc::new(Mutex::new(States { room, ..States::default() })))
    }

    fn lock(&self) -> MutexGuard<'_, States> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// One that the recording has. It is never thrown away.
    pub fn keep(&self, tick: u32, packed: Vec<u8>) {
        let mut s = self.lock();
        if s.recorded.insert(tick) && let Some(old) = s.by_tick.insert(tick, Arc::new(packed)) {
            s.used -= old.len();
        }
    }

    /// Another one. If there is no more room, the one goes that is farthest from tick `near`.
    pub fn put(&self, tick: u32, packed: Vec<u8>, near: u32) {
        let mut s = self.lock();
        if s.by_tick.contains_key(&tick) {
            return;
        }
        s.used += packed.len();
        s.by_tick.insert(tick, Arc::new(packed));
        while s.used > s.room {
            let States { by_tick, recorded, .. } = &*s;
            let Some(far) = by_tick.keys().copied().filter(|t| !recorded.contains(t)).max_by_key(|t| t.abs_diff(near)) else { break };
            s.used -= s.by_tick.remove(&far).map_or(0, |p| p.len());
        }
    }

    pub fn get(&self, tick: u32) -> Option<Arc<Vec<u8>>> {
        self.lock().by_tick.get(&tick).cloned()
    }

    /// The last one that is not after `tick`.
    pub fn before(&self, tick: u32) -> Option<(u32, Arc<Vec<u8>>)> {
        self.lock().by_tick.range(..=tick).next_back().map(|(t, p)| (*t, p.clone()))
    }

    pub fn tick_before(&self, tick: u32) -> Option<u32> {
        self.lock().by_tick.range(..=tick).next_back().map(|(t, _)| *t)
    }

    pub fn has(&self, tick: u32) -> bool {
        self.lock().by_tick.contains_key(&tick)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_film_travels_whole() {
        let film = Film {
            head: b"{}".to_vec(),
            start: 5,
            end: 90,
            first: vec![1, 2, 3],
            orders: [(7, vec![9; 40])].into(),
            checksums: [(14, 99)].into(),
            states: vec![State::of(60, &[4, 5, 6])],
        };
        let packed = film.pack();
        assert_eq!(Film::unpack(&packed).as_ref(), Some(&film));
        assert_eq!((film.state_before(59), film.state_before(60), film.state_before(80)), (None, Some(60), Some(60)));
        assert!(film.states[0].fits(&[4, 5, 6]) && !film.states[0].fits(&[4, 5, 7]));
        for n in 0..packed.len() {
            assert_eq!(Film::unpack(&packed[..n]), None);
        }
    }

    #[test]
    fn a_full_shelf_forgets_what_is_far_away() {
        let shelf = Shelf::new(100);
        shelf.keep(0, vec![0; 500]);
        for tick in [100, 200, 300, 400] {
            shelf.put(tick, vec![0; 30], 390);
        }
        assert_eq!([0, 100, 200, 300, 400].map(|t| shelf.has(t)), [true, false, true, true, true]);
        assert_eq!((shelf.tick_before(150), shelf.tick_before(299), shelf.before(1000).map(|b| b.0)), (Some(0), Some(200), Some(400)));
        // what is there stays as it is; a recorded one is not counted any more
        shelf.put(200, vec![1; 90], 0);
        assert_eq!(shelf.get(200).unwrap().len(), 30);
        shelf.keep(200, vec![2; 80]);
        shelf.put(500, vec![0; 40], 500);
        assert_eq!([200, 300, 400, 500].map(|t| shelf.has(t)), [true; 4]);
    }
}
