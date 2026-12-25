// SPDX-License-Identifier: GPL-3.0-or-later

//! A match that is played at one machine alone, with all that was played of it: one can go back in
//! it and forth again, and play on from any moment. What came after that moment stays as another
//! line of the match and can be chosen until the match is closed.
//!
//! It is a replay that grows: the running match writes its own [`Film`] and puts a state on the
//! [`Shelf`] now and then, and whoever goes back watches that film ([`Screen`]). The computer
//! players' memory belongs to every state.

use super::film::{thinnest, write};
use super::reel::STRIDE;
use super::{Clock, Film, Screen, Shelf};
use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use wusel_match::ai::Crew;
use wusel_match::cheats::Trick;
use wusel_match::{Match, Order, Rulebook};

/// So many lines are kept; the oldest of the others goes for the next one.
const LINES: usize = 12;
/// Of the memory for the states: the part that all lines share which are not played, and what the
/// computer players remember.
const ASIDE: usize = 4;
const MINDS: usize = 8;
/// A copy of a very large match takes long enough to be seen as a jolt. Then there are fewer of
/// them: one part in so many of the time, but one after so many seconds at the latest.
const SHARE: u32 = 1000;
const RAREST: u32 = 180;

/// Orders of a tick, with the players who gave them.
type Orders = Vec<(u8, Order)>;

pub struct Past {
    book: Rulebook,
    /// Bytes for the states.
    room: usize,
    lines: Vec<Line>,
    /// The line that is played.
    now: usize,
    back: Option<Back>,
    /// Another line is played since this was asked last, from this tick on.
    turned: Option<u32>,
    /// What is shown was at another tick before.
    jumped: bool,
    /// Packs a state.
    packer: Option<JoinHandle<()>>,
    /// Ticks between two states, at least.
    stride: u32,
    /// A line that is not played goes on beside the match.
    growing: Option<Growing>,
    /// The next one not before this tick.
    next: u32,
}

/// One way the match went.
#[derive(Clone)]
struct Line {
    /// Never the same as that of another line, in the order in which they began.
    number: usize,
    film: Arc<Film>,
    shelf: Shelf,
    /// [`Crew::to_bytes`] after a tick.
    minds: BTreeMap<u32, Arc<Vec<u8>>>,
    /// Where it left the line before.
    parted: u32,
}

/// What a line has got since the end it had, calculated beside the match.
struct Grown {
    orders: BTreeMap<u32, Vec<u8>>,
    minds: BTreeMap<u32, Arc<Vec<u8>>>,
    /// (The line may be chosen and played on meanwhile, so nothing of this is on its own one.)
    shelf: Shelf,
    end: u32,
}

struct Growing {
    number: usize,
    from: u32,
    to: u32,
    /// The tick it has reached.
    at: Arc<AtomicU32>,
    stop: Arc<AtomicBool>,
    thread: JoinHandle<Option<Grown>>,
}

/// Somebody looks at what was.
struct Back {
    screen: Screen,
    clock: Clock,
    /// The orders for the next tick of the match as it is played.
    held: Orders,
}

/// The match as it is played.
pub struct Live<'a> {
    pub game: &'a mut Match,
    pub crew: &'a mut Crew,
    /// The orders for the next tick. While somebody looks back: what they want to be done there;
    /// then the match goes on from that moment.
    pub pending: &'a mut Vec<(u8, Order)>,
}

/// A line, for whoever chooses one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Way {
    pub number: usize,
    /// The tick at which it left another one, and its last one.
    pub parted: u32,
    pub end: u32,
    /// It is played now.
    pub now: bool,
}

/// Ticks until the next copy, after one that took `cost`; `stride` ticks are [`STRIDE`] seconds.
fn rest(cost: Duration, stride: u32) -> u32 {
    let seconds = (cost * SHARE).as_secs().clamp(STRIDE.into(), RAREST.into()) as u32;
    seconds * stride / STRIDE
}

impl Past {
    /// `game` begins now, or goes on with a savegame. `room`: bytes for states.
    pub fn new(game: &Match, crew: &Crew, room: usize) -> Past {
        let at = game.tick();
        let film = Film { start: at, end: at, first: write(game), ..Film::default() };
        let minds = BTreeMap::from([(at, Arc::new(crew.to_bytes()))]);
        let line = Line { number: 0, film: Arc::new(film), shelf: Shelf::sparse(room), minds, parted: at };
        let stride = (STRIDE * 1000 / game.tick_ms().max(1)).max(1);
        Past { book: game.book(), room, lines: vec![line], now: 0, back: None, turned: None, jumped: false, packer: None, stride, next: at, growing: None }
    }

    fn line(&self) -> &Line {
        &self.lines[self.now]
    }

    /// After every tick that was played, with the orders it ran; the crew has thought about it.
    pub fn played(&mut self, game: &Match, orders: &[(u8, Order)], crew: &Crew) {
        let (tick, room) = (game.tick(), self.room);
        let line = &mut self.lines[self.now];
        let film = Arc::make_mut(&mut line.film);
        if !orders.is_empty() {
            film.orders.insert(tick, bincode::serialize(orders).expect("serialize orders"));
        }
        film.end = tick;
        if tick % self.stride != 0 {
            return;
        }
        line.remember(tick, crew, room);
        // (one that is still being packed is as good; `next` may belong to a line that went further)
        let due = tick >= self.next || self.next - tick > RAREST * self.stride / STRIDE;
        if due && self.packer.as_ref().is_none_or(JoinHandle::is_finished) {
            let shelf = line.shelf.clone();
            let begun = Instant::now();
            let copy = game.clone();
            self.next = tick + rest(begun.elapsed(), self.stride);
            self.pack(copy, shelf);
        }
    }

    /// Beside the match: that takes a while on large maps.
    fn pack(&mut self, game: Match, shelf: Shelf) {
        let work = move || shelf.put(game.tick(), write(&game), game.tick());
        match std::thread::Builder::new().name("past".into()).spawn(work) {
            Ok(thread) => self.packer = Some(thread),
            Err(e) => log::warn!("no thread for the past of the match: {e}"),
        }
    }

    /// Whether what is shown is over already.
    pub fn is_back(&self) -> bool {
        self.back.is_some()
    }

    /// The match as it was then; `None`: nobody looks back.
    pub fn shown(&self) -> Option<&Match> {
        self.back.as_ref().map(|b| &b.screen.game)
    }

    pub fn shown_mut(&mut self) -> Option<&mut Match> {
        self.back.as_mut().map(|b| &mut b.screen.game)
    }

    /// The first and the last tick of what was played.
    pub fn span(&self) -> (u32, u32) {
        (self.line().film.start, self.line().film.end)
    }

    /// The tick somebody wants to see; the picture may still be on its way there.
    pub fn goal(&self) -> u32 {
        self.back.as_ref().map_or(self.span().1, |b| b.clock.tick())
    }

    /// Whether the picture is there.
    pub fn is_there(&self) -> bool {
        self.back.as_ref().is_none_or(|b| b.screen.at() == Some(b.clock.tick()))
    }

    /// How far a jump is that takes a while, in percent.
    pub fn progress(&self) -> Option<u8> {
        self.back.as_ref()?.screen.progress()
    }

    /// Look at `tick`, or at the nearest one there is.
    pub fn go(&mut self, live: Live, tick: u32) {
        let (start, end) = self.span();
        let tick = tick.clamp(start, end);
        if self.back.is_none() {
            if tick == end {
                return;
            }
            let line = self.line();
            let ahead = std::thread::available_parallelism().is_ok_and(|n| n.get() > 2);
            let screen = Screen::at_match(live.game.clone(), line.film.clone(), line.shelf.clone(), self.book.clone(), ahead);
            let clock = Clock::new(start, end, live.game.tick_ms());
            self.back = Some(Back { screen, clock, held: std::mem::take(live.pending) });
        }
        if let Some(back) = &mut self.back {
            back.clock.go(tick);
        }
    }

    /// So many ticks further back or forth. The answer: so many of them lie beyond the end.
    pub fn go_by(&mut self, live: Live, ticks: i64) -> u32 {
        let (start, end) = self.span();
        let to = (i64::from(self.goal()) + ticks).max(start.into());
        self.go(live, u32::try_from(to).unwrap_or(u32::MAX).min(end));
        u32::try_from(to - i64::from(end)).unwrap_or(0)
    }

    /// Back to the match as it is played, at once.
    pub fn leave(&mut self, live: Live) {
        if let Some(back) = self.back.take() {
            self.jumped |= back.screen.game.tick() != live.game.tick();
            *live.pending = back.held;
        }
    }

    /// Something the match is to know that has nothing to do with what somebody looks at.
    pub fn hold(&mut self, player: u8, order: Order) -> bool {
        self.back.iter_mut().for_each(|b| b.held.push((player, order.clone())));
        self.is_back()
    }

    /// What is shown was somewhere else before: what follows the match tick by tick begins anew.
    /// Once.
    pub fn take_jumped(&mut self) -> bool {
        self.is_there() && std::mem::take(&mut self.jumped)
    }

    /// What the computer players remembered at the moment that is shown, for a savegame of it.
    pub fn memory(&self) -> Option<Vec<u8>> {
        let game = &self.back.as_ref()?.screen.game;
        if let Some(mind) = self.line().minds.get(&game.tick()) {
            return Some(mind.to_vec());
        }
        let mut crew = Crew::default();
        self.wake(&mut crew, game);
        Some(crew.to_bytes())
    }

    /// So many milliseconds later (0: it stands still), as long as somebody looks back. At the end
    /// of the film the match itself is shown again; if there are orders, it goes on from where they
    /// were given. `on_tick` after every tick, for `most` at longest. The answer: so many
    /// milliseconds of the next tick have passed.
    pub fn advance(&mut self, live: Live, ms: f32, most: Duration, on_tick: impl FnMut(&Match)) -> f32 {
        let Some(Back { screen, clock, .. }) = &mut self.back else { return 0.0 };
        let orders = !live.pending.is_empty();
        clock.paused = ms <= 0.0 || orders;
        let mine = screen.at();
        clock.waits = mine.is_none();
        let lead = clock.ticks_in(1000.0) as u32 + 4;
        if clock.runs() {
            clock.run(ms, mine.unwrap_or(clock.tick()).saturating_add(lead));
        }
        self.jumped |= screen.keep_up(clock, most, on_tick).jumped;
        let there = screen.at() == Some(clock.tick());
        let part = if there { clock.part() * screen.game.tick_ms() as f32 } else { 0.0 };
        match there {
            // (somebody who does something at the very end does it in the match itself)
            true if clock.is_over() => {
                let wanted = std::mem::take(live.pending);
                live.pending.extend(self.back.take().map(|b| b.held).into_iter().flatten().chain(wanted));
            }
            true if orders => _ = self.resume(live),
            _ => {}
        }
        part
    }

    /// The match goes on from the moment that is shown. False if that is the end, or if the picture
    /// is still on its way. What came after it stays as a line of its own.
    pub fn resume(&mut self, live: Live) -> bool {
        if !self.is_there() {
            return false;
        }
        let Some(Back { screen, .. }) = self.back.take() else { return false };
        let tick = screen.game.tick();
        self.put_away(live.game, live.crew);
        let line = self.line().fork(tick, self.new_number(), self.room);
        self.lines.push(line);
        self.turn(self.lines.len() - 1, tick, screen.game, live);
        true
    }

    fn new_number(&self) -> usize {
        self.lines.iter().map(|l| l.number).max().unwrap_or(0) + 1
    }

    /// Another line begins at the moment that is shown, though nothing is different yet: whatever
    /// is done from now on belongs to it, and what there was stays as it is. False: the picture is
    /// still on its way.
    pub fn part(&mut self, live: Live) -> bool {
        if self.is_back() {
            return self.resume(live);
        }
        self.put_away(live.game, live.crew);
        let line = self.line().fork(live.game.tick(), self.new_number(), self.room);
        self.lines.push(line);
        self.now = self.lines.len() - 1;
        self.tidy();
        true
    }

    /// A line that is not played goes on beside the match, with its computer players, up to `to`.
    /// Only one does at a time. False: there is no such line, or it is as far already.
    pub fn grow(&mut self, number: usize, to: u32) -> bool {
        let Some(line) = self.lines.iter().enumerate().find(|(i, l)| *i != self.now && l.number == number).map(|l| l.1) else { return false };
        let from = line.film.end;
        if from >= to || self.growing.is_some() {
            return false;
        }
        let (at, stop) = (Arc::new(AtomicU32::new(from)), Arc::new(AtomicBool::new(false)));
        let (line, book, stride, room) = (line.clone(), self.book.clone(), self.stride, self.room / ASIDE);
        let (told, halt) = (at.clone(), stop.clone());
        let work = move || line.further(to, &book, (stride, room), &told, &halt).inspect_err(|e| log::warn!("another line of the match: {e}")).ok();
        match std::thread::Builder::new().name("other line".into()).spawn(work) {
            Ok(thread) => self.growing = Some(Growing { number, from, to, at, stop, thread }),
            Err(e) => log::warn!("no thread for another line of the match: {e}"),
        }
        self.growing.is_some()
    }

    /// Which line goes on beside the match, and how much of its way it has behind it, in percent.
    pub fn growing(&self) -> Option<(usize, u8)> {
        let g = self.growing.as_ref()?;
        let done = u64::from(g.at.load(Relaxed) - g.from) * 100 / u64::from(g.to - g.from).max(1);
        Some((g.number, done.min(100) as u8))
    }

    /// It may stop where it is.
    pub fn stop_growing(&self) {
        self.growing.iter().for_each(|g| g.stop.store(true, Relaxed));
    }

    /// Now and then: takes in what has been calculated beside the match.
    pub fn tend(&mut self) {
        let Some(g) = self.growing.take_if(|g| g.thread.is_finished()) else { return };
        let Ok(Some(new)) = g.thread.join() else { return };
        // (somebody may play that line by now)
        let line = self.lines.iter_mut().enumerate().find(|(i, l)| *i != self.now && l.number == g.number && l.film.end == g.from);
        if let Some((_, line)) = line {
            let film = Arc::make_mut(&mut line.film);
            film.orders.extend(new.orders);
            film.end = new.end;
            line.minds.extend(new.minds);
            line.shelf = new.shelf;
            self.tidy();
        }
    }

    /// Calculates the match at the end of a line, on whatever thread it is called.
    pub fn ending(&self, number: usize) -> Option<impl FnOnce() -> Result<Match, String> + Send + 'static + use<>> {
        let (line, book) = (self.lines.iter().find(|l| l.number == number)?.clone(), self.book.clone());
        Some(move || line.at(line.film.end, &book))
    }

    /// The ticks of which a line has a state, and what reads one of them on whatever thread it is
    /// called.
    pub fn states(&self, number: usize) -> Option<(Vec<u32>, impl Fn(u32) -> Option<Match> + Send + 'static + use<>)> {
        let (shelf, book) = (self.lines.iter().find(|l| l.number == number)?.shelf.clone(), self.book.clone());
        Some((shelf.ticks(), move |tick| shelf.match_before(tick, &book).filter(|m| m.tick() == tick)))
    }

    /// The line `number` is played on, from its end. False: there is no such line, or it is played
    /// already.
    pub fn choose(&mut self, live: Live, number: usize) -> bool {
        let Some(to) = self.lines.iter().position(|l| l.number == number).filter(|to| *to != self.now) else { return false };
        let line = &self.lines[to];
        let game = match line.at(line.film.end, &self.book) {
            Ok(game) => game,
            Err(e) => {
                log::warn!("another line of the match: {e}");
                return false;
            }
        };
        let common = line.film.common(&self.line().film);
        if self.growing.as_ref().is_some_and(|g| g.number == number) {
            self.stop_growing();
        }
        (self.back, self.jumped) = (None, true);
        live.pending.clear();
        self.put_away(live.game, live.crew);
        self.turn(to, common, game, live);
        true
    }

    /// The line `to` is played now, with `game`. It is the same as the one before up to `common`.
    fn turn(&mut self, to: usize, common: u32, game: Match, live: Live) {
        self.now = to;
        self.turned = Some(self.turned.map_or(common, |t| t.min(common)));
        self.lines[to].shelf.set_room(self.room);
        self.tidy();
        let mut orders = self.wake(live.crew, &game);
        *live.game = game;
        // (such a match counts for nothing outside itself)
        orders.push((0, Order::Cheat(Trick::Turned)));
        orders.append(live.pending);
        *live.pending = orders;
    }

    /// Since the last time this was asked the match took another way: up to which tick it is still
    /// what it was. [`Past::film`] has what came then.
    pub fn take_turned(&mut self) -> Option<u32> {
        self.turned.take()
    }

    /// All lines there are, the oldest first.
    pub fn lines(&self) -> Vec<Way> {
        let way = |(i, l): (usize, &Line)| Way { number: l.number, parted: l.parted, end: l.film.end, now: i == self.now };
        self.lines.iter().enumerate().map(way).collect()
    }

    /// The film of the line that is played, up to where one is.
    pub fn film(&self) -> &Arc<Film> {
        &self.line().film
    }

    /// The line that was played is left at its end.
    fn put_away(&mut self, live: &Match, crew: &Crew) {
        let room = self.room;
        let line = &mut self.lines[self.now];
        line.remember(live.tick(), crew, room);
        line.shelf.put(live.tick(), write(live), live.tick());
    }

    /// The lines that are not played share a small part of the memory.
    fn tidy(&mut self) {
        while self.lines.len() > LINES {
            let oldest = (0..self.lines.len()).find(|i| *i != self.now).expect("more than one line");
            self.lines.remove(oldest);
            self.now -= usize::from(oldest < self.now);
        }
        let aside = self.room / ASIDE / (self.lines.len() - 1).max(1);
        for (_, line) in self.lines.iter().enumerate().filter(|(i, _)| *i != self.now) {
            line.shelf.set_room(aside);
        }
    }

    /// The computer players as they were when the line that is played was at `game`, and what they
    /// want of the next tick.
    fn wake(&self, crew: &mut Crew, game: &Match) -> Orders {
        self.line().wake(crew, game, &self.book)
    }
}

impl Line {
    /// Another one that is the same up to `tick`.
    fn fork(&self, tick: u32, number: usize, room: usize) -> Line {
        let old = &self.film;
        let film = Film {
            head: Vec::new(),
            start: old.start,
            end: tick,
            first: old.first.clone(),
            orders: old.orders.range(..=tick).map(|(t, o)| (*t, o.clone())).collect(),
            checksums: BTreeMap::new(),
            states: Vec::new(),
        };
        let minds = self.minds.range(..=tick).map(|(t, m)| (*t, m.clone())).collect();
        Line { number, film: Arc::new(film), shelf: self.shelf.fork(tick, room), minds, parted: tick }
    }

    fn wake(&self, crew: &mut Crew, game: &Match, book: &Rulebook) -> Orders {
        *crew = Crew::default();
        if (1..=game.players()).all(|p| game.guest_computer(p).is_none()) {
            return Vec::new();
        }
        let tick = game.tick();
        let Some((&at, mind)) = self.minds.range(..=tick).next_back() else { return Vec::new() };
        *crew = Crew::from_bytes(mind);
        // (what they wanted then has happened, unless it is that very tick)
        let mut orders = crew.take_orders();
        if at == tick {
            return orders;
        }
        match self.at(at, book) {
            Ok(mut before) => {
                crew.wake(&before);
                while before.tick() < tick && self.film.step(&mut before) {
                    orders = crew.think(&before);
                }
            }
            Err(e) => {
                log::warn!("the computer players begin anew: {e}");
                (*crew, orders) = (Crew::default(), Vec::new());
            }
        }
        orders
    }

    /// Goes on from the end to `to`: nobody but the computer players does anything. `at` tells how
    /// far it is, `stop` ends it before.
    fn further(&self, to: u32, book: &Rulebook, (stride, room): (u32, usize), at: &AtomicU32, stop: &AtomicBool) -> Result<Grown, String> {
        let mut game = self.at(self.film.end, book)?;
        let mut crew = Crew::default();
        let mut orders = self.wake(&mut crew, &game, book);
        let end = self.film.end;
        let mut new = Grown { orders: BTreeMap::new(), minds: BTreeMap::new(), shelf: self.shelf.fork(end, room), end };
        while game.tick() < to && !stop.load(Relaxed) {
            game.step(&orders);
            if !orders.is_empty() {
                new.orders.insert(game.tick(), bincode::serialize(&orders).expect("serialize orders"));
            }
            orders = crew.think(&game);
            if game.tick() % stride == 0 {
                new.shelf.put(game.tick(), write(&game), to);
            }
            at.store(game.tick(), Relaxed);
        }
        new.end = game.tick();
        new.minds.insert(new.end, Arc::new(crew.to_bytes()));
        new.shelf.put(new.end, write(&game), new.end);
        Ok(new)
    }

    fn remember(&mut self, tick: u32, crew: &Crew, room: usize) {
        self.minds.insert(tick, Arc::new(crew.to_bytes()));
        while self.minds.values().map(|m| m.len()).sum::<usize>() > room / MINDS {
            let Some(least) = thinnest(self.minds.keys().copied(), tick) else { break };
            self.minds.remove(&least);
        }
    }

    /// The match at `tick`, calculated here and now.
    fn at(&self, tick: u32, book: &Rulebook) -> Result<Match, String> {
        let mut game = super::film::nearest(&self.film, &self.shelf, tick, None, book)?;
        while game.tick() < tick && self.film.step(&mut game) {}
        Ok(game)
    }
}

impl Drop for Past {
    fn drop(&mut self) {
        self.stop_growing();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slow_copies_are_rare() {
        let after = |ms| rest(Duration::from_millis(ms), 140) / 14;
        assert_eq!([0, 9, 45, 343].map(after), [10, 10, 45, 180]);
    }
}
