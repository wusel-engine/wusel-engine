// SPDX-License-Identifier: GPL-3.0-or-later

//! Calculates a replay in the background: jumps, so that the window goes on meanwhile, and what
//! people will probably want to see next, so that the next jump is short.

use super::film::{read, write};
use super::{Film, Shelf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::Duration;
use wusel_match::{Match, Rulebook};

/// Seconds between the states it keeps, and how far it calculates before and behind the place that
/// is being watched.
const STRIDE: u32 = 10;
const AHEAD: u32 = 90;
const BEHIND: u32 = 60;
/// A state of the recording is worth fetching if it saves so many seconds.
const WORTH: u32 = 45;
/// It looks up from its work after so many ticks.
const GLANCE: u32 = 8;

#[derive(Default)]
struct Desk {
    /// Go there, …
    wish: Option<u32>,
    /// … and this came of it.
    done: Option<Result<Match, String>>,
    /// Where the picture is; `None`: nothing is to be calculated ahead.
    near: Option<u32>,
    /// Where it began and where it is on the way to the wish.
    way: Option<(u32, u32)>,
    stop: bool,
}

struct Shared {
    film: Arc<Film>,
    shelf: Shelf,
    book: Rulebook,
    desk: Mutex<Desk>,
    bell: Condvar,
}

impl Shared {
    fn desk(&self) -> MutexGuard<'_, Desk> {
        self.desk.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The nearest match up to `tick`: `own`, one from the shelf, or the beginning.
    fn nearest(&self, tick: u32, own: Option<Match>) -> Result<Match, String> {
        let own = own.filter(|m| m.tick() <= tick);
        match self.shelf.before(tick).filter(|(t, _)| own.as_ref().is_none_or(|m| m.tick() < *t)) {
            Some((_, packed)) => read(&packed, &self.book),
            None => own.map_or_else(|| self.film.begin(&self.book), Ok),
        }
    }
}

pub struct Reel {
    shared: Arc<Shared>,
    thread: Option<std::thread::JoinHandle<()>>,
    going: Option<u32>,
    tick_ms: u32,
}

impl Reel {
    /// `ahead`: also calculate what comes next (a second processor core has to be free for it).
    pub fn new(film: Arc<Film>, shelf: Shelf, book: Rulebook, tick_ms: u32, ahead: bool) -> Reel {
        let shared = Arc::new(Shared { film, shelf, book, desk: Mutex::default(), bell: Condvar::new() });
        let own = shared.clone();
        let work = move || work(&own, tick_ms.max(1), ahead);
        let thread = std::thread::Builder::new().name("replay".into()).spawn(work);
        if let Err(e) = &thread {
            log::warn!("no thread for the replay: {e}");
        }
        Reel { shared, thread: thread.ok(), going: None, tick_ms: tick_ms.max(1) }
    }

    /// The match at `tick`, calculated here and now.
    pub fn state(&self, tick: u32) -> Result<Match, String> {
        let s = &self.shared;
        let mut game = s.nearest(tick, None)?;
        while game.tick() < tick && s.film.step(&mut game) {}
        Ok(game)
    }

    /// Bring the match to `tick`. Another wish takes the place of this one.
    pub fn go(&mut self, tick: u32) {
        let tick = tick.clamp(self.shared.film.start, self.shared.film.end);
        if self.going == Some(tick) {
            return;
        }
        self.going = Some(tick);
        let mut desk = self.shared.desk();
        (desk.wish, desk.done, desk.way) = (Some(tick), None, None);
        if self.thread.is_none() {
            drop(desk);
            let done = self.state(tick);
            self.shared.desk().done = Some(done);
            return;
        }
        self.shared.bell.notify_one();
    }

    pub fn going(&self) -> Option<u32> {
        self.going
    }

    /// The wish is not there any more.
    pub fn stay(&mut self) {
        self.going = None;
        let mut desk = self.shared.desk();
        (desk.wish, desk.done, desk.way) = (None, None, None);
    }

    /// The match that [`Reel::go`] was for, once.
    pub fn arrived(&mut self) -> Option<Result<Match, String>> {
        self.going?;
        let done = self.shared.desk().done.take()?;
        self.going = None;
        Some(done)
    }

    /// How far it is on the way, in percent.
    pub fn progress(&self) -> Option<u8> {
        let goal = self.going?;
        let (from, at) = self.shared.desk().way.unwrap_or((0, 0));
        let whole = goal.saturating_sub(from).max(1);
        Some((at.saturating_sub(from) * 100 / whole).min(100) as u8)
    }

    /// The picture is there: calculate what is around it. `None`: nothing (it goes too fast for
    /// that).
    pub fn near(&self, tick: Option<u32>) {
        let mut desk = self.shared.desk();
        if desk.near != tick {
            desk.near = tick;
            self.shared.bell.notify_one();
        }
    }

    /// A state of the recording that would shorten the way to `tick` a lot, but is not here.
    pub fn lacks(&self, tick: u32) -> Option<u32> {
        let s = &self.shared;
        let there = s.film.state_before(tick).filter(|t| !s.shelf.has(*t))?;
        let here = s.shelf.tick_before(tick).unwrap_or(s.film.start);
        (there >= here + WORTH * 1000 / self.tick_ms).then_some(there)
    }
}

impl Drop for Reel {
    fn drop(&mut self) {
        self.shared.desk().stop = true;
        self.shared.bell.notify_one();
        // (it looks up after a few ticks, nobody has to wait for that)
    }
}

/// The tick of the next state that is missing around `near`, the most useful first.
fn next_missing(shared: &Shared, near: u32, tick_ms: u32) -> Option<u32> {
    let seconds = |s: u32| s * 1000 / tick_ms;
    let stride = seconds(STRIDE).max(1);
    let (start, end) = (shared.film.start, shared.film.end);
    let marks = |from: u32, to: u32| (from.max(start).div_ceil(stride)..=to.min(end) / stride).map(move |n| n * stride);
    let soon = marks(near, near.saturating_add(seconds(AHEAD / 2)));
    let before = marks(near.saturating_sub(seconds(BEHIND)), near);
    let later = marks(near.saturating_add(seconds(AHEAD / 2)), near.saturating_add(seconds(AHEAD)));
    soon.chain(before).chain(later).find(|t| *t > start && !shared.shelf.has(*t))
}

fn work(shared: &Shared, tick_ms: u32, ahead: bool) {
    let stride = (STRIDE * 1000 / tick_ms).max(1);
    let mut own: Option<Match> = None;
    loop {
        // what is there to do?
        let (goal, wished) = {
            let mut desk = shared.desk();
            loop {
                if desk.stop {
                    return;
                }
                if let Some(wish) = desk.wish {
                    break (wish, true);
                }
                let near = desk.near.filter(|_| ahead);
                drop(desk);
                if let Some(tick) = near.and_then(|n| next_missing(shared, n, tick_ms)) {
                    break (tick, false);
                }
                desk = shared.desk();
                if !desk.stop && desk.wish.is_none() && desk.near.filter(|_| ahead) == near {
                    desk = shared.bell.wait_timeout(desk, Duration::from_secs(5)).unwrap_or_else(|e| e.into_inner()).0;
                }
            }
        };
        let mut game = match shared.nearest(goal, own.take()) {
            Ok(game) => game,
            Err(e) => {
                let mut desk = shared.desk();
                if wished && desk.wish == Some(goal) {
                    (desk.wish, desk.done) = (None, Some(Err(e)));
                } else {
                    // (nothing more ahead, or it would try for ever)
                    log::warn!("replay: {e}");
                    desk.near = None;
                }
                continue;
            }
        };
        let from = game.tick();
        loop {
            let at = game.tick();
            let over = at >= goal;
            if at % stride == 0 && at > shared.film.start && !shared.shelf.has(at) {
                shared.shelf.put(at, write(&game), goal);
            }
            if over || at % GLANCE == 0 {
                let mut desk = shared.desk();
                if desk.stop {
                    return;
                }
                if wished && desk.wish == Some(goal) {
                    desk.way = Some((from, at));
                    if over {
                        (desk.wish, desk.done) = (None, Some(Ok(game.clone())));
                    }
                } else if desk.wish.is_some() || wished {
                    break;
                }
                drop(desk);
                // (somebody has brought one that is much farther)
                if !over && shared.shelf.tick_before(goal).is_some_and(|t| t > at + stride) {
                    break;
                }
            }
            if over || !shared.film.step(&mut game) {
                break;
            }
            if !wished {
                // the picture comes first, also on a machine with few cores
                std::thread::yield_now();
            }
        }
        own = Some(game);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wusel_s2::{State as S2, data::Nation, geometry::Size, ground::{Land, S2Ground, Surface}, settings::{PlayerSetup, Settings}};

    /// It has set out on the whole way when a state arrives that is much farther.
    #[test]
    fn a_state_that_arrives_on_the_way_is_taken() {
        let land = Land::S2(S2Ground::flat(Size::new(32, 32), Surface::MEADOW));
        let mut game: Match = S2::new(land, &[PlayerSetup::human(Nation::Romans)], Settings::default()).unwrap().into();
        let film = Arc::new(Film { first: write(&game), start: game.tick(), end: 9000, ..Film::default() });
        while game.tick() < 8000 && film.step(&mut game) {}
        let state = write(&game);
        for _ in 0..50 {
            let shelf = Shelf::new(8 << 20);
            let mut reel = Reel::new(film.clone(), shelf.clone(), Rulebook::default(), game.tick_ms(), false);
            reel.go(8500);
            // (as long as the desk is taken it gets no farther than to its next glance)
            let at = loop {
                let desk = reel.shared.desk();
                if let Some((_, at)) = desk.way {
                    shelf.put(8000, state.clone(), 8000);
                    break at;
                }
                drop(desk);
                std::thread::yield_now();
            };
            if at > 6000 {
                // (this thread has slept until the other was nearly there)
                continue;
            }
            let there = loop {
                match reel.arrived() {
                    Some(there) => break there.unwrap(),
                    None => std::thread::sleep(Duration::from_millis(1)),
                }
            };
            assert_eq!(there.tick(), 8500);
            let own = shelf.tick_before(7999);
            assert!(own.is_none_or(|t| t <= at + GLANCE), "it went on to {own:?} from {at}");
            return;
        }
        panic!("the state never came in time");
    }
}
