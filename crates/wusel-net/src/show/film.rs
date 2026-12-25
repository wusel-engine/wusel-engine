// SPDX-License-Identifier: GPL-3.0-or-later

//! A whole replay in memory: the [`Film`] is what everybody needs of it, the [`Shelf`] has states
//! to begin from in between.

use super::checksum;
use crate::msg::{compress, decompress, tolerant};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex, MutexGuard};
use wusel_match::{Match, Order, Rulebook};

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
    /// The ticks of the states that the recording has in between. The host can send them.
    pub states: Vec<u32>,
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
        let Some(orders) = self.next_orders(game) else { return false };
        game.step(&orders);
        true
    }

    /// The orders of the tick after `game`; `None`: there is no such tick.
    pub fn next_orders(&self, game: &Match) -> Option<Vec<(u8, Order)>> {
        let next = game.tick() + 1;
        (next <= self.end).then(|| self.orders.get(&next).and_then(|o| bincode::deserialize(o).ok()).unwrap_or_default())
    }

    /// Whether it goes here as it went when it was recorded. (True, too, if nobody knows.)
    pub fn agrees(&self, game: &Match) -> bool {
        self.checksums.get(&game.tick()).is_none_or(|c| *c == game.quick_hash())
    }

    /// The last tick up to which both went the same way.
    pub fn common(&self, other: &Film) -> u32 {
        let end = self.end.min(other.end);
        let (a, b) = (self.orders.range(..=end), other.orders.range(..=end));
        let parts = a.zip(b).find(|(a, b)| a != b).map(|(a, b)| *a.0.min(b.0));
        // (one of them may only have fewer)
        let n = self.orders.range(..=end).count().min(other.orders.range(..=end).count());
        let more = [self, other].into_iter().filter_map(|f| f.orders.range(..=end).nth(n)).map(|(t, _)| *t).min();
        parts.or(more).map_or(end, |t| t.saturating_sub(1))
    }

    /// The last state of the recording that is not after `tick`.
    pub fn state_before(&self, tick: u32) -> Option<u32> {
        self.states.iter().copied().filter(|t| *t <= tick).max()
    }

    /// Some recordings count their ticks from another beginning than the match: from now on this
    /// one begins at `start`.
    pub fn begin_at(&mut self, start: u32) {
        let old = std::mem::replace(&mut self.start, start);
        let moved = |t: u32| (t + start).saturating_sub(old);
        self.end = moved(self.end);
        self.orders = std::mem::take(&mut self.orders).into_iter().map(|(t, o)| (moved(t), o)).collect();
        self.checksums = std::mem::take(&mut self.checksums).into_iter().map(|(t, c)| (moved(t), c)).collect();
        self.states.iter_mut().for_each(|t| *t = moved(*t));
    }
}

/// A state as it is sent: with its checksum before it.
pub(super) fn seal(packed: &[u8]) -> Vec<u8> {
    [&checksum(packed).to_le_bytes(), packed].concat()
}

/// `None`: damaged.
pub(super) fn unseal(data: &[u8]) -> Option<&[u8]> {
    let (sum, packed) = data.split_at_checked(8)?;
    (checksum(packed).to_le_bytes() == sum).then_some(packed)
}

/// A packed state.
pub(super) fn read(packed: &[u8], book: &Rulebook) -> Result<Match, String> {
    Match::from_bytes(&decompress(packed).ok_or("the replay is damaged")?, book)
}

/// The nearest match up to `tick`: `own`, one from the shelf, or the beginning.
pub(super) fn nearest(film: &Film, shelf: &Shelf, tick: u32, own: Option<Match>, book: &Rulebook) -> Result<Match, String> {
    let own = own.filter(|m| m.tick() <= tick);
    match shelf.before(tick).filter(|(t, _)| own.as_ref().is_none_or(|m| m.tick() < *t)) {
        Some((_, packed)) => read(&packed, book),
        None => own.map_or_else(|| film.begin(book), Ok),
    }
}

/// Packed quickly: these states are kept for a while, not sent.
pub(super) fn write(game: &Match) -> Vec<u8> {
    miniz_oxide::deflate::compress_to_vec(&game.to_bytes(), 1)
}

/// Reads a state of the recording, packed, by its tick.
type Read = Arc<dyn Fn(u32) -> Option<Vec<u8>> + Send + Sync>;

#[derive(Default)]
struct States {
    by_tick: BTreeMap<u32, Arc<Vec<u8>>>,
    /// Those that `read` can bring.
    recorded: BTreeSet<u32>,
    read: Option<Read>,
    /// Bytes in memory, and how many they may be.
    used: usize,
    room: usize,
    /// If there is no more room: the farther away, the fewer there are. (Else those that are
    /// farthest away go.)
    sparse: bool,
}

impl States {
    /// Until they have room, seen from tick `near`.
    fn make_room(&mut self, near: u32) {
        while self.used > self.room && self.by_tick.len() > 1 {
            let far = match self.sparse {
                true => thinnest(self.by_tick.keys().copied(), near),
                false => self.by_tick.keys().copied().max_by_key(|t| t.abs_diff(near)),
            };
            let Some(far) = far else { break };
            self.used -= self.by_tick.remove(&far).map_or(0, |p| p.len());
        }
    }
}

/// Which of these ticks is missed least by somebody at `near`, if the gaps may be the wider the
/// farther away they are. Never the first or the last.
pub(super) fn thinnest(ticks: impl Iterator<Item = u32>, near: u32) -> Option<u32> {
    let ticks: Vec<u32> = ticks.collect();
    let miss = |w: &&[u32]| (u64::from(w[2] - w[0]) << 20) / (u64::from(w[1].abs_diff(near)) + 1);
    ticks.windows(3).min_by_key(miss).map(|w| w[1])
}

/// States by their tick, for everybody who needs some.
#[derive(Clone, Default)]
pub struct Shelf(Arc<Mutex<States>>);

impl Shelf {
    /// With `room` bytes for states that are calculated here or fetched.
    pub fn new(room: usize) -> Shelf {
        Shelf(Arc::new(Mutex::new(States { room, ..States::default() })))
    }

    /// The same for a match that goes on: whatever is long ago has fewer states.
    pub fn sparse(room: usize) -> Shelf {
        Shelf(Arc::new(Mutex::new(States { room, sparse: true, ..States::default() })))
    }

    /// Another one with what is here up to `tick`. (The states themselves are there once.)
    pub fn fork(&self, tick: u32, room: usize) -> Shelf {
        let s = self.lock();
        let by_tick: BTreeMap<_, _> = s.by_tick.range(..=tick).map(|(t, p)| (*t, p.clone())).collect();
        let used = by_tick.values().map(|p| p.len()).sum();
        let recorded = s.recorded.range(..=tick).copied().collect();
        Shelf(Arc::new(Mutex::new(States { by_tick, recorded, read: s.read.clone(), used, room, sparse: s.sparse })))
    }

    /// From now on it has so many bytes. The last state is the most important one.
    pub fn set_room(&self, room: usize) {
        let mut s = self.lock();
        s.room = room;
        let last = s.by_tick.keys().next_back().copied().unwrap_or(0);
        s.make_room(last);
    }

    /// Of all states in memory.
    pub fn ticks(&self) -> Vec<u32> {
        self.lock().by_tick.keys().copied().collect()
    }

    /// Bytes in memory.
    pub fn size(&self) -> usize {
        self.lock().used
    }

    /// The same, and `read` brings the states of these ticks from the recording when somebody
    /// needs one.
    pub fn of(room: usize, ticks: &[u32], read: impl Fn(u32) -> Option<Vec<u8>> + Send + Sync + 'static) -> Shelf {
        let recorded = ticks.iter().copied().collect();
        Shelf(Arc::new(Mutex::new(States { room, recorded, read: Some(Arc::new(read)), ..States::default() })))
    }

    fn lock(&self) -> MutexGuard<'_, States> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// One more. If there is no more room, one goes that is far from tick `near`.
    pub fn put(&self, tick: u32, packed: Vec<u8>, near: u32) {
        let mut s = self.lock();
        if s.by_tick.contains_key(&tick) {
            return;
        }
        s.used += packed.len();
        s.by_tick.insert(tick, Arc::new(packed));
        s.make_room(near);
    }

    pub fn get(&self, tick: u32) -> Option<Arc<Vec<u8>>> {
        let read = {
            let s = self.lock();
            if let Some(there) = s.by_tick.get(&tick) {
                return Some(there.clone());
            }
            s.read.clone().filter(|_| s.recorded.contains(&tick))?
        };
        let Some(packed) = read(tick) else {
            log::warn!("the state of tick {tick} cannot be read");
            self.lock().recorded.remove(&tick);
            return None;
        };
        self.put(tick, packed.clone(), tick);
        Some(Arc::new(packed))
    }

    /// The last one that is not after `tick`.
    pub fn before(&self, tick: u32) -> Option<(u32, Arc<Vec<u8>>)> {
        loop {
            let at = self.tick_before(tick)?;
            // (one that cannot be read is not there the next time)
            if let Some(packed) = self.get(at) {
                return Some((at, packed));
            }
        }
    }

    /// The match at the last state that is not after `tick`.
    pub fn match_before(&self, tick: u32, book: &Rulebook) -> Option<Match> {
        self.before(tick).and_then(|(_, packed)| read(&packed, book).ok())
    }

    pub fn tick_before(&self, tick: u32) -> Option<u32> {
        let s = self.lock();
        let here = s.by_tick.range(..=tick).next_back().map(|(t, _)| *t);
        here.max(s.recorded.range(..=tick).next_back().copied())
    }

    pub fn has(&self, tick: u32) -> bool {
        let s = self.lock();
        s.by_tick.contains_key(&tick) || s.recorded.contains(&tick)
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
            states: vec![60],
        };
        let packed = film.pack();
        assert_eq!(Film::unpack(&packed).as_ref(), Some(&film));
        assert_eq!((film.state_before(59), film.state_before(60), film.state_before(80)), (None, Some(60), Some(60)));
        let mut later = film.clone();
        later.begin_at(105);
        assert_eq!((later.start, later.end, later.states[0]), (105, 190, 160));
        assert_eq!((later.orders.keys().next(), later.checksums.keys().next()), (Some(&107), Some(&114)));
        later.begin_at(5);
        assert_eq!(later, film);
        let sealed = seal(&[4, 5, 6]);
        assert_eq!(unseal(&sealed), Some(&[4, 5, 6][..]));
        assert_eq!((unseal(&sealed[..10]), unseal(&sealed[..5])), (None, None));
        for n in 0..packed.len() {
            assert_eq!(Film::unpack(&packed[..n]), None);
        }
    }

    #[test]
    fn a_long_match_has_fewer_states_of_long_ago() {
        let shelf = Shelf::sparse(1000);
        for tick in (0..=6000).step_by(10) {
            shelf.put(tick, vec![0; 20], tick);
        }
        let all: Vec<u32> = (0..=6000).filter(|t| shelf.has(*t)).collect();
        assert_eq!((all.len(), all[0], all[49]), (50, 0, 6000));
        // near the end all of them, and nowhere a gap that is longer than the time since then
        assert!((5950..=6000).step_by(10).all(|t| shelf.has(t)), "{all:?}");
        assert!(all.windows(2).all(|w| w[1] - w[0] <= (6000 - w[0]) / 4 + 20), "{all:?}");
        // another one has what was there then
        let other = shelf.fork(all[20], 400);
        other.put(all[20] + 1, vec![0; 20], all[20] + 1);
        assert_eq!((other.size(), other.tick_before(9999)), (400, Some(all[20] + 1)));
        assert!(other.has(0) && !shelf.has(all[20] + 1));
        shelf.set_room(100);
        assert_eq!((shelf.size(), shelf.has(0), shelf.has(6000)), (100, true, true));
    }

    #[test]
    fn a_full_shelf_forgets_what_is_far_away() {
        let shelf = Shelf::of(100, &[0, 250, 260], |t| (t != 260).then(|| vec![1; 50]));
        for tick in [100, 200, 300, 400] {
            shelf.put(tick, vec![0; 30], 390);
        }
        assert_eq!([0, 100, 200, 250, 300, 400].map(|t| shelf.has(t)), [true, false, true, true, true, true]);
        assert_eq!((shelf.tick_before(150), shelf.tick_before(299)), (Some(0), Some(260)));
        // the recording is read when it is needed; what cannot be read is not there
        assert_eq!(shelf.before(299).map(|(t, p)| (t, p.len())), Some((250, 50)));
        assert_eq!(shelf.tick_before(299), Some(250));
        assert!(shelf.has(250) && !shelf.has(400), "it needs its room, too");
        assert_eq!(shelf.get(250).unwrap().len(), 50);
        // what is there stays as it is
        shelf.put(200, vec![1; 90], 0);
        assert_eq!(shelf.get(200).unwrap().len(), 30);
        // and one of them is always kept
        shelf.put(500, vec![0; 400], 500);
        assert!(shelf.has(500));
    }
}
