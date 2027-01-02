// SPDX-License-Identifier: GPL-3.0-or-later

//! The side that gets the replay from the host and goes along.

use wusel_game::beat::Beat;
use super::film::unseal;
use super::{Ask, Clock, Eye, FILM, Film, LOOK_MS, Now, Other, Point, Shelf, Word, checksum};
use std::collections::BTreeMap;
use std::sync::Arc;
use wusel_match::setup::Show;

/// So many parts are on their way at once.
const FLOW: u32 = 192;
/// After so long without a part it asks again.
const PATIENCE_MS: f32 = 4000.0;
/// It says at least this often where it is.
const BEAT_MS: f32 = 500.0;
/// Bytes of the states it keeps, if nobody says it ([`Guest::shelf`]).
const ROOM: usize = 64 << 20;

/// A file that is being fetched, in the order of its parts.
struct Load {
    file: u32,
    data: Vec<u8>,
    /// The next part, how many there are (0: not known), and how many it has asked for.
    next: u32,
    parts: u32,
    asked: u32,
    waited: f32,
    /// [`Clock::jumps`] when somebody wanted it.
    jumps: u32,
}

pub struct Guest {
    /// What the film is to be: bytes and checksum.
    file: (u32, u64),
    load: Option<Load>,
    pub film: Option<Arc<Film>>,
    pub(super) packed: Option<Arc<Vec<u8>>>,
    /// It arrived damaged, again and again.
    pub broken: bool,
    tries: u8,
    pub shelf: Shelf,
    /// Runs as soon as somebody knows the length of a tick ([`Guest::set_beat`]).
    pub clock: Option<Clock>,
    pub now: Now,
    /// Everybody in the room, this machine included.
    pub others: Vec<Other>,
    pub points: Vec<Point>,
    at: Option<Option<u32>>,
    silent: f32,
    eyes: BTreeMap<u8, Eye>,
    told_eyes: BTreeMap<u8, Eye>,
    looked: f32,
    out: Vec<Word>,
}

impl Guest {
    pub fn new(show: &Show) -> Guest {
        let mut g = Guest {
            file: (show.size, show.checksum),
            load: None,
            film: None,
            packed: None,
            broken: false,
            tries: 0,
            shelf: Shelf::new(ROOM),
            clock: None,
            now: Now::default(),
            others: Vec::new(),
            points: Vec::new(),
            at: None,
            silent: 0.0,
            eyes: BTreeMap::new(),
            told_eyes: BTreeMap::new(),
            looked: 0.0,
            out: Vec::new(),
        };
        g.fetch(FILM);
        g
    }

    /// Whether it is about this replay.
    pub fn is_of(&self, show: &Show) -> bool {
        self.file == (show.size, show.checksum)
    }

    fn fetch(&mut self, file: u32) {
        self.load = Some(Load { file, data: Vec::new(), next: 0, parts: 0, asked: 0, waited: 0.0, jumps: self.jumps() });
        self.ask_on();
    }

    fn jumps(&self) -> u32 {
        self.clock.as_ref().map_or(0, Clock::jumps)
    }

    /// Ask for more parts when half of those on the way are here.
    fn ask_on(&mut self) {
        let Some(l) = &mut self.load else { return };
        let most = if l.parts == 0 { FLOW } else { l.parts };
        if l.asked < most && l.asked - l.next <= FLOW / 2 {
            let count = (l.next + FLOW).min(most) - l.asked;
            self.out.push(Word::Need { file: l.file, from: l.asked, count });
            l.asked += count;
        }
    }

    /// There is another host (or the same again): what was on its way is lost.
    pub fn reconnected(&mut self) {
        if let Some(l) = &mut self.load {
            (l.asked, l.waited) = (l.next, 0.0);
        }
        self.ask_on();
        self.at = None;
        self.told_eyes.clear();
    }

    /// How much of the film is here, in percent; `None`: all of it.
    pub fn loading(&self) -> Option<u8> {
        if self.film.is_some() {
            return None;
        }
        let have = self.load.as_ref().map_or(0, |l| l.data.len());
        Some((have as u64 * 100 / u64::from(self.file.0.max(1))).min(99) as u8)
    }

    /// The state of this tick would help; to be said as long as it is so. One at a time is fetched.
    pub fn want(&mut self, tick: u32) {
        let known = self.film.as_ref().is_some_and(|f| f.states.contains(&tick));
        // The one that is on its way helps, too, if only the clock has run on since: on a slow line
        // none would ever arrive otherwise. After a jump nobody waits for it.
        let on_its_way = self.load.as_ref().is_some_and(|l| l.file == tick || l.file < tick && l.jumps == self.jumps());
        if known && !self.shelf.has(tick) && !on_its_way {
            self.fetch(tick);
        }
    }

    pub fn set_beat(&mut self, beat: Beat) {
        if let (None, Some(film)) = (&self.clock, &self.film) {
            let mut clock = Clock::new(film.start, film.end, beat);
            clock.set(&self.now);
            clock.go(self.now.tick);
            self.clock = Some(clock);
        }
    }

    pub fn ask(&mut self, local: u8, ask: Ask) {
        self.out.push(Word::Ask { local, ask });
    }

    pub fn look(&mut self, local: u8, eye: Eye) {
        self.eyes.insert(local, eye);
    }

    pub fn point(&mut self, point: Point) {
        self.out.push(Word::Point(point.plain()));
    }

    pub fn hear(&mut self, word: Word) {
        match word {
            Word::Part { file, parts, index, data } => self.part(file, parts, index, &data),
            Word::Now(now) => {
                let jumped = now.serial != self.now.serial && now.did == super::Did::Jump;
                self.now = now;
                if let Some(c) = &mut self.clock {
                    c.set(&now);
                    if jumped {
                        c.go(now.tick);
                    }
                }
            }
            Word::Others(others) => self.others = others,
            Word::Point(p) => self.points.push(p),
            Word::Need { .. } | Word::Ask { .. } | Word::At(_) | Word::Eye { .. } => {}
        }
    }

    fn part(&mut self, file: u32, parts: u32, index: u32, data: &[u8]) {
        let Some(l) = self.load.as_mut().filter(|l| l.file == file) else { return };
        if parts == 0 {
            // the host does not have it (any more): it has to go without
            log::debug!("the host has no state of tick {file}");
            self.load = None;
            return;
        }
        if index != l.next {
            return;
        }
        l.data.extend_from_slice(data);
        (l.next, l.parts, l.waited) = (index + 1, parts, 0.0);
        if l.next < parts {
            self.ask_on();
            return;
        }
        let Some(Load { data, .. }) = self.load.take() else { return };
        if file == FILM {
            self.film_is_here(data);
        } else if let Some(packed) = unseal(&data) {
            self.shelf.put(file, packed.to_vec(), file);
        } else {
            log::warn!("the state of tick {file} arrived damaged");
        }
    }

    fn film_is_here(&mut self, data: Vec<u8>) {
        let whole = (data.len() as u32, checksum(&data)) == self.file;
        match whole.then(|| Film::unpack(&data)).flatten() {
            Some(film) => (self.film, self.packed) = (Some(Arc::new(film)), Some(Arc::new(data))),
            None if self.tries < 2 => {
                log::warn!("the replay arrived damaged: once more");
                self.tries += 1;
                self.fetch(FILM);
            }
            None => self.broken = true,
        }
    }

    /// So many milliseconds later, and this machine shows tick `mine` (`None`: it is not ready).
    pub fn run(&mut self, ms: f32, mine: Option<u32>) {
        if let Some(c) = &mut self.clock {
            c.run(ms, u32::MAX);
        }
        if let Some(l) = &mut self.load {
            l.waited += ms.min(1000.0);
            if l.waited >= PATIENCE_MS {
                (l.asked, l.waited) = (l.next, 0.0);
                self.ask_on();
            }
        }
        self.silent += ms;
        let news = self.at.is_none_or(|at| at.is_some() != mine.is_some());
        if news || self.silent >= BEAT_MS {
            (self.at, self.silent) = (Some(mine), 0.0);
            self.out.push(Word::At(mine));
        }
        self.looked += ms;
        if self.looked >= LOOK_MS && self.eyes != self.told_eyes {
            self.looked = 0.0;
            let new = self.eyes.iter().filter(|(local, eye)| self.told_eyes.get(local) != Some(eye));
            self.out.extend(new.map(|(local, eye)| Word::Eye { local: *local, eye: *eye }));
            self.told_eyes = self.eyes.clone();
        }
    }

    pub fn take(&mut self) -> Vec<Word> {
        std::mem::take(&mut self.out)
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Did, film::seal};
    use super::*;

    /// A slow line needs longer for a state than a fast clock from one to the next.
    #[test]
    fn a_state_on_its_way_arrives_although_the_clock_runs_on() {
        let film = Film { end: 9000, first: vec![1], states: vec![2000, 4000, 6000, 8000], ..Film::default() }.pack();
        let mut g = Guest::new(&Show { size: film.len() as u32, checksum: checksum(&film), ..Show::default() });
        g.hear(Word::Part { file: FILM, parts: 1, index: 0, data: film });
        g.set_beat(Beat::new(20));
        let state = seal(&[7; 9]);
        let part = |file, index: u32| Word::Part { file, parts: 2, index, data: state.chunks(9).nth(index as usize).unwrap().to_vec() };
        let asks = |g: &mut Guest| g.take().iter().filter_map(|w| if let Word::Need { file, .. } = w { Some(*file) } else { None }).collect::<Vec<_>>();
        asks(&mut g);
        g.want(2000);
        g.hear(part(2000, 0));
        g.want(4000);
        g.want(6000);
        g.hear(part(2000, 1));
        assert!(g.shelf.has(2000), "it was half here");
        // then the one that is wanted now
        g.want(6000);
        assert_eq!(asks(&mut g), [2000, 6000]);
        // nobody waits for one that a jump has made useless, there or back
        for (serial, tick, state) in [(1, 8100, 8000), (2, 4100, 4000)] {
            g.hear(Word::Now(Now { serial, tick, did: Did::Jump, ..Now::default() }));
            g.want(state);
            assert_eq!(asks(&mut g), [state]);
        }
    }
}
