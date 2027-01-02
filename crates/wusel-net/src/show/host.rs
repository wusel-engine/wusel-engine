// SPDX-License-Identifier: GPL-3.0-or-later

//! The side that gives everybody the replay and says where it is.

use wusel_game::beat::Beat;
use super::film::seal;
use super::{Ask, BEAT_MS, Clock, Did, Eye, FILM, Film, LOOK_MS, Now, Other, Point, REST_MS, Shelf, WAIT_MS, Who, Word, bound, checksum};
use crate::msg::PART;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// Nobody gets more parts at once.
const MOST_PARTS: u32 = 256;
/// The host's own machine.
const HERE: u32 = crate::lobby::HOST;

/// To whom a word goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum To {
    All,
    One(u32),
}

pub struct Host {
    film: Arc<Film>,
    packed: Arc<Vec<u8>>,
    checksum: u64,
    /// The state somebody asked for last, as it is sent.
    state: Option<(u32, Arc<Vec<u8>>)>,
    pub shelf: Shelf,
    pub clock: Clock,
    now: Now,
    /// Only this machine may steer.
    pub alone: bool,
    /// It stands still, because everybody chooses a settlement to play on with.
    held: bool,
    /// Somebody wants to do that from here ([`Ask::Take`]), or not any more.
    pub takes: Option<bool>,
    /// Milliseconds since it began, as [`Host::run`] is told.
    time: f64,
    /// When somebody jumped last, and how far it waits for the others.
    jumped: Option<f64>,
    waits_until: f64,
    told: Option<f64>,
    told_others: f64,
    /// How far every machine is; `None`: not ready.
    at: BTreeMap<u32, Option<u32>>,
    /// Those that were ready once: nobody waits for somebody who still gets the replay.
    seen: BTreeSet<u32>,
    eyes: BTreeMap<Who, Eye>,
    others: Vec<Other>,
    /// What people point at, for the screens here.
    pub points: Vec<Point>,
    out: Vec<(To, Word)>,
}

impl Host {
    /// `beat`: how long the ticks of the match are.
    pub fn new(film: Arc<Film>, shelf: Shelf, beat: Beat) -> Host {
        let packed = Arc::new(film.pack());
        let clock = Clock::new(film.start, film.end, beat);
        Host::with(film, packed, shelf, clock)
    }

    /// One of the guests goes on as the host.
    pub fn from_guest(g: super::Guest) -> Option<Host> {
        let (film, packed, clock) = (g.film?, g.packed?, g.clock?);
        let mut host = Host::with(film, packed, g.shelf, clock);
        host.now.serial = g.now.serial;
        Some(host)
    }

    fn with(film: Arc<Film>, packed: Arc<Vec<u8>>, shelf: Shelf, clock: Clock) -> Host {
        Host {
            checksum: checksum(&packed),
            film,
            packed,
            state: None,
            shelf,
            now: Now { speed: clock.speed, ..Now::default() },
            clock,
            alone: false,
            held: false,
            takes: None,
            time: 0.0,
            jumped: None,
            waits_until: 0.0,
            told: None,
            told_others: 0.0,
            at: BTreeMap::new(),
            seen: BTreeSet::new(),
            eyes: BTreeMap::new(),
            others: Vec::new(),
            points: Vec::new(),
            out: Vec::new(),
        }
    }

    pub fn film(&self) -> &Arc<Film> {
        &self.film
    }

    /// How many bytes everybody gets, and their checksum.
    pub fn file(&self) -> (u32, u64) {
        (self.packed.len() as u32, self.checksum)
    }

    pub fn now(&self) -> Now {
        Now { tick: self.clock.tick(), speed: self.clock.speed, paused: self.clock.paused, waits: self.clock.waits, ..self.now }
    }

    /// Whether somebody may do that now. (A window asks it to explain why nothing happens.)
    pub fn may(&self, who: Who, ask: Ask) -> bool {
        if self.alone && who.machine != HERE || self.held && !matches!(ask, Ask::Take(_)) {
            return false;
        }
        let rests = self.now.did == Did::Jump && self.now.by != who && self.jumped.is_some_and(|t| self.time - t < f64::from(REST_MS));
        !(rests && matches!(ask, Ask::Go(_)))
    }

    /// Somebody wants something. False if they may not.
    pub fn ask(&mut self, who: Who, ask: Ask) -> bool {
        if !self.may(who, ask) {
            return false;
        }
        let did = match ask {
            Ask::Pause(on) if on == self.clock.paused => return true,
            Ask::Pause(on) => {
                self.clock.paused = on;
                if on { Did::Pause } else { Did::Play }
            }
            Ask::Speed(speed) if speed == self.clock.speed => return true,
            Ask::Speed(speed) => {
                self.clock.set_speed(super::for_everybody(speed));
                Did::Speed
            }
            Ask::Go(tick) => {
                self.clock.go(tick);
                self.jumped = Some(self.time);
                self.wait();
                Did::Jump
            }
            Ask::Take(on) if on == self.held => return true,
            Ask::Take(on) => {
                (self.takes, self.clock.paused) = (Some(on), true);
                if on { Did::Take } else { Did::Nothing }
            }
        };
        self.now = Now { serial: self.now.serial.wrapping_add(1), by: who, did, ..self.now };
        self.tell();
        true
    }

    /// Until everybody is there, but not long.
    fn wait(&mut self) {
        self.clock.waits = true;
        self.waits_until = self.time + f64::from(WAIT_MS);
        // (what they said was about the time before)
        self.at.values_mut().for_each(|at| *at = None);
    }

    fn tell(&mut self) {
        self.told = Some(self.time);
        self.out.push((To::All, Word::Now(self.now())));
    }

    /// Somebody new, who has to know where it is.
    pub fn came(&mut self, machine: u32) {
        self.at.insert(machine, None);
        self.out.push((To::One(machine), Word::Now(self.now())));
        self.told_others = f64::MIN;
        self.others.clear();
    }

    pub fn left(&mut self, machine: u32) {
        self.at.remove(&machine);
        self.seen.remove(&machine);
        self.eyes.retain(|who, _| who.machine != machine);
    }

    pub(crate) fn hold(&mut self, on: bool) {
        (self.held, self.clock.paused) = (on, true);
        self.tell();
    }

    /// Everybody begins anew, as after a match played on from here. It stands still.
    pub fn back_to(&mut self, tick: u32, machines: &BTreeSet<u32>) {
        self.at = machines.iter().map(|m| (*m, None)).collect();
        self.clock.go(tick);
        (self.clock.paused, self.held, self.takes) = (true, false, None);
        // (it counts as a jump: everybody was somewhere else)
        self.now = Now { serial: self.now.serial.wrapping_add(1), did: Did::Jump, by: Who::default(), ..self.now };
        self.tell();
    }

    /// Where somebody at this machine looks.
    pub fn look(&mut self, local: u8, eye: Eye) {
        self.eyes.insert(Who { machine: HERE, local }, eye);
    }

    pub fn point(&mut self, point: Point) {
        let point = point.plain();
        self.points.push(point);
        self.out.push((To::All, Word::Point(point)));
    }

    pub fn hear(&mut self, machine: u32, word: Word) {
        match word {
            Word::Need { file, from, count } => self.send(machine, file, from, count.min(MOST_PARTS)),
            Word::Ask { local, ask } => {
                self.ask(Who { machine, local }, ask);
            }
            Word::At(at) => self.is_at(machine, at),
            Word::Eye { local, eye } => {
                self.eyes.insert(Who { machine, local }, eye);
            }
            // (everybody speaks for their own people)
            Word::Point(p) => self.point(Point { who: Who { machine, ..p.who }, ..p }),
            Word::Part { .. } | Word::Now(_) | Word::Others(_) => {}
        }
    }

    fn is_at(&mut self, machine: u32, at: Option<u32>) {
        self.at.insert(machine, at);
        if at.is_some() {
            self.seen.insert(machine);
        }
    }

    fn send(&mut self, machine: u32, file: u32, from: u32, count: u32) {
        let data = if file == FILM { Some(self.packed.clone()) } else { self.sealed(file) };
        let parts = data.as_ref().map_or(0, |d| d.len().div_ceil(PART) as u32);
        let to = To::One(machine);
        let Some(data) = data else {
            self.out.push((to, Word::Part { file, parts, index: from, data: Vec::new() }));
            return;
        };
        for index in from..parts.min(from.saturating_add(count)) {
            let begin = index as usize * PART;
            let data = data[begin..data.len().min(begin + PART)].to_vec();
            self.out.push((to, Word::Part { file, parts, index, data }));
        }
    }

    fn sealed(&mut self, tick: u32) -> Option<Arc<Vec<u8>>> {
        if self.state.as_ref().is_none_or(|s| s.0 != tick) {
            self.state = Some((tick, Arc::new(seal(&self.shelf.get(tick)?))));
        }
        self.state.as_ref().map(|s| s.1.clone())
    }

    /// So many milliseconds later, and this machine shows tick `mine` (`None`: it is not ready).
    pub fn run(&mut self, ms: f32, mine: Option<u32>) {
        self.time += f64::from(ms);
        self.is_at(HERE, mine);
        if self.clock.waits {
            let goal = self.clock.tick();
            let near = |m: &u32| self.at.get(m).copied().flatten().is_some_and(|t| t.abs_diff(goal) <= self.lead());
            let there = self.seen.iter().all(near);
            if there || self.time >= self.waits_until {
                self.clock.waits = false;
                self.tell();
            }
        }
        let progress: Vec<Option<u32>> = self.at.values().copied().collect();
        self.clock.run(ms, bound(&progress, self.lead(), self.clock.tick()));
        if self.told.is_none_or(|t| self.time - t >= f64::from(BEAT_MS)) {
            self.tell();
        }
        if self.time - self.told_others >= f64::from(LOOK_MS) {
            self.told_others = self.time;
            let others = self.see_others();
            if others != self.others {
                self.others = others;
                self.out.push((To::All, Word::Others(self.others.clone())));
            }
        }
    }

    /// So far ahead of the machines the clock may be.
    fn lead(&self) -> u32 {
        self.clock.ticks_in(1000.0) as u32 + 4
    }

    fn see_others(&self) -> Vec<Other> {
        let behind = |machine: &u32| {
            // (nobody has to know about a tick or two)
            let ticks = self.at.get(machine).copied().flatten().map(|t| self.clock.tick().saturating_sub(t))?;
            Some(if ticks <= self.lead() { 0 } else { ticks })
        };
        let looks = self.eyes.iter().map(|(who, eye)| Other { who: *who, eye: Some(*eye), behind: behind(&who.machine) });
        let blind = self.at.keys().filter(|m| !self.eyes.keys().any(|who| who.machine == **m));
        looks.chain(blind.map(|m| Other { who: Who { machine: *m, local: 0 }, eye: None, behind: behind(m) })).collect()
    }

    /// How everybody is doing, this machine included.
    pub fn others(&self) -> &[Other] {
        &self.others
    }

    /// What has to go out.
    pub fn take(&mut self) -> Vec<(To, Word)> {
        std::mem::take(&mut self.out)
    }
}
