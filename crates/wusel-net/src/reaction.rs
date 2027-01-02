// SPDX-License-Identifier: GPL-3.0-or-later

//! How soon an order counts in a match with others.
//!
//! Only the host says in which tick an order counts, and everybody runs every tick with exactly the
//! orders that the host has sent for it. So nothing in here can change what happens in a match, only
//! when a tick is sent ([`Wait`], at the host) and when it is run ([`Store`], at a guest).
//!
//! An order of a guest goes to the host, waits there for the next tick, comes back with it, and waits
//! in the guest's store until its tick is due: the way there and back, half a tick, and the store. An
//! order of the host waits for the next tick and then [`Wait`] long. That could be nothing at all, but
//! then the host would see everything sooner than the others: it waits until it has reached them.

use std::collections::{BTreeMap, VecDeque};

/// Ticks that an order waits at the host, at least and at most.
pub const MIN_DELAY: u32 = 1;
pub const MAX_DELAY: u32 = 28;

/// A tick is to be there so many milliseconds before it is due: about half a picture.
const SPARE: u32 = 10;
/// A shorter wait has to do for so long before it gets shorter, …
const CALM: u32 = 5_000;
/// … and for so long again before the next tick less.
const AGAIN: u32 = 1_000;

/// How long a tick takes to get from the host to a guest, in milliseconds, mostly: `round` is the way
/// there and back, `spread` how much that varies. (What takes longer now and then comes out of the
/// guest's [`Store`]. The host does not wait for that: it would be waiting all the time.)
pub(crate) fn way(round: u32, spread: Option<u32>) -> u32 {
    round / 2 + spread.unwrap_or(round / 8) + SPARE
}

/// How many ticks an order waits at the host: longer at once when the way to somebody gets longer, and
/// slowly shorter again. (When it gets shorter, one tick is sent a tick later than the one before it.
/// Whoever has none in store stands still for that long, so it must not happen often.)
#[derive(Debug, Default)]
pub(crate) struct Wait {
    /// For so many milliseconds of the match a shorter one would have done.
    calm: u32,
}

impl Wait {
    /// What comes after `now` ticks of `ms` milliseconds each, for a [`way`] and a player's wish for
    /// `least` milliseconds. To be asked once for every tick.
    pub(crate) fn next(&mut self, now: u32, way: u32, least: u32, ms: u32) -> u32 {
        let ticks = |way: u32| way.max(least).div_ceil(ms).clamp(MIN_DELAY, MAX_DELAY);
        // (shorter only if that does not turn back with the next small change)
        if ticks(way) >= now || ticks(way + ms / 4) >= now {
            self.calm = 0;
            return now.max(ticks(way));
        }
        self.calm += ms;
        if self.calm < CALM {
            return now;
        }
        self.calm = CALM - AGAIN;
        now - 1
    }
}

/// So long is one of the spans in which a guest remembers how much its store was needed, …
const SPAN: f32 = 5_000.0;
/// … and so many there are. Together they are longer than [`Wait`] takes to begin with getting
/// shorter: what the host sends later then comes out of the store.
const SPANS: usize = 6;
/// A store that is too large gets smaller by this part of the time: the match runs that much faster.
const HASTE: f32 = 0.08;

/// The ticks that have come to a guest and are not due yet. The fewer there are, the sooner its own
/// orders count, and the sooner it stands still when something comes late. The store grows by itself
/// when that happens, by as much as it was late. It gets smaller when not even the tick that came
/// latest of all in the last half minute has used it up.
///
/// The time in here is that of whoever plays, whatever the speed of the match, and stands still in a
/// pause.
#[derive(Debug, Default)]
pub struct Store {
    now: f64,
    /// When the ticks came that have not run yet.
    came: BTreeMap<u32, f64>,
    /// How long the tick that came latest had to wait in each span, the newest last. The first one of all
    /// does not count: there is more in store then than comes later.
    waited: VecDeque<f32>,
    /// When the newest span began.
    began: f64,
    /// A tick is due and not there.
    dry: bool,
}

impl Store {
    /// So many milliseconds have gone by.
    pub fn pass(&mut self, ms: f32) {
        self.now += f64::from(ms);
    }

    pub(crate) fn has_come(&mut self, tick: u32) {
        self.came.entry(tick).or_insert(self.now);
    }

    pub(crate) fn runs(&mut self, tick: u32) {
        self.dry = false;
        let came = self.came.remove(&tick).unwrap_or(self.now);
        self.came = self.came.split_off(&tick);
        if self.waited.is_empty() || self.now - self.began >= f64::from(SPAN) {
            self.began = self.now;
            self.waited.push_back(f32::INFINITY);
            if self.waited.len() > SPANS {
                self.waited.pop_front();
            }
        }
        let counts = self.waited.len() > 1;
        if let Some(least) = self.waited.back_mut().filter(|_| counts) {
            *least = least.min((self.now - came) as f32);
        }
    }

    /// Nothing that came so far counts any more.
    pub(crate) fn clear(&mut self) {
        *self = Store { now: self.now, ..Store::default() };
    }

    /// The next tick is due, but not there.
    pub(crate) fn runs_dry(&mut self) {
        self.dry = true;
    }

    /// [`Store::runs_dry`], and nothing has run since.
    pub fn is_dry(&self) -> bool {
        self.dry
    }

    /// So many milliseconds more than the `ms` that have gone by the match is to go on now, because
    /// every tick of the last time has waited for longer than `keep`.
    pub(crate) fn haste(&mut self, ms: f32, keep: f32) -> f32 {
        // (one whole span that counts has to be over)
        if self.waited.len() < 3 {
            return 0.0;
        }
        let least = self.waited.iter().copied().fold(f32::INFINITY, f32::min);
        if !least.is_finite() || least <= keep {
            return 0.0;
        }
        let more = (least - keep).min(ms * HASTE);
        // (so much shorter they would have been)
        self.waited.iter_mut().for_each(|w| *w -= more);
        more
    }
}

/// How long ticks are to lie in a guest's store: what the line's `spread` and the `work` at a tick ask
/// for, or as long as the host lets orders wait at `least`, of which the way (half of `round`) is over
/// when they come. Never more than [`MAX_DELAY`] ticks, which take `tick` milliseconds each: orders
/// do not wait longer at the host either, and a guest must not stay so far behind that it has to stop.
pub(crate) fn keep(round: u32, spread: Option<u32>, work: u32, least: u32, tick: f32) -> f32 {
    let most = MAX_DELAY as f32 * tick;
    let needs = (SPARE + spread.unwrap_or(round / 8) + work) as f32;
    needs.max(most.min(least as f32) - (round / 2) as f32).min(most)
}

/// A guest with so many more ticks than it wants to keep catches up, several at once.
const FAR: u32 = 8;

/// Whether `ready` ticks are so many more than the `stay` that are kept on purpose.
pub(crate) fn is_far(ready: u32, stay: u32) -> bool {
    ready > stay + FAR
}

/// Whether the host may soon have to wait for a guest that has `ready` ticks left after it has run all that it
/// could. (Many ticks alone do not say so: in a fast match, or if orders are to wait long, as many are kept on purpose.)
pub(crate) fn is_behind(ready: u32, stay: u32) -> bool {
    ready >= MAX_DELAY && is_far(ready, stay)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whoever keeps what it is asked to keep would be named as the one that slows the match down.
    #[test]
    fn a_large_store_is_no_lag() {
        // eight times as fast, and orders wait for a second: all that is possible is kept
        let tick = 50.0 / 8.0;
        let stay = (keep(40, Some(3), 0, 1000, tick) / tick).ceil() as u32;
        assert!(!is_behind(stay, stay) && !is_behind(MAX_DELAY + 4, stay), "{stay}");
        assert!(is_behind(crate::lockstep::MAX_LEAD, stay), "the host stops before it is known");
        // a usual match: nobody keeps that many
        assert!(!is_behind(MAX_DELAY - 1, 1) && is_behind(MAX_DELAY, 1));
    }

    /// What is waited after `seconds` with the same way.
    fn after(wait: &mut Wait, mut now: u32, seconds: u32, way: u32, least: u32, ms: u32) -> u32 {
        for _ in 0..seconds * 1000 / ms {
            now = wait.next(now, way, least, ms);
        }
        now
    }

    #[test]
    fn orders_wait_as_long_as_the_way_takes_or_longer() {
        let once = |round, spread, least, ms| Wait::default().next(0, way(round, spread), least, ms);
        assert_eq!(once(2, Some(1), 0, 71), 1, "in one house");
        assert_eq!(once(30, Some(5), 0, 50), 1, "pictures in between are in the measured time");
        assert_eq!((once(100, Some(8), 0, 71), once(100, Some(8), 0, 50)), (1, 2));
        assert_eq!((once(200, Some(10), 0, 50), once(200, Some(50), 0, 50)), (3, 4), "a way that varies");
        assert_eq!(once(200, Some(10), 300, 71), 5, "the player wants more");
        assert_eq!(once(900, Some(30), 300, 71), 7, "the way takes longer than that");
        assert_eq!((once(0, None, 1000, 35), once(5000, None, 0, 71)), (MAX_DELAY, MAX_DELAY));
    }

    #[test]
    fn the_wait_gets_longer_at_once_and_slowly_shorter() {
        let (near, far) = (way(40, Some(4)), way(400, Some(40)));
        let mut w = Wait::default();
        assert_eq!(after(&mut w, 1, 60, near, 0, 50), 1);
        assert_eq!(w.next(1, far, 0, 50), 5);
        assert_eq!(after(&mut w, 5, 4, near, 0, 50), 5, "nobody knows yet whether it comes again");
        assert_eq!(after(&mut w, 5, 1, near, 0, 50), 4);
        assert_eq!(after(&mut w, 4, 3, near, 0, 50), 1);
        // a line that gets worse again and again keeps it up
        let mut now = 5;
        for _ in 0..20 {
            now = w.next(now, far, 0, 50);
            now = after(&mut w, now, 4, near, 0, 50);
            assert_eq!(now, 5);
        }
        // one between two ticks does not make it swing
        now = 2;
        for i in 0..2000 {
            now = w.next(now, if i % 2 == 0 { 49 } else { 52 }, 0, 50);
            assert_eq!(now, 2);
        }
    }

    /// A guest that plays by its own clock with a picture every 16 ms and ticks of 50, each of which
    /// comes `late` milliseconds after the host's time for it. How long every tick lay in store, and
    /// for how long it stood still, second by second.
    fn plays(seconds: u32, keep: f32, late: impl Fn(u32) -> u32) -> Vec<(f32, u32)> {
        const TICK: f32 = 50.0;
        let (mut store, mut acc, mut ran, mut here) = (Store::default(), TICK, 0, 0);
        let mut all = vec![(f32::INFINITY, 0); seconds as usize];
        for now in (0..seconds * 1000).step_by(16) {
            let second = &mut all[now as usize / 1000];
            store.pass(16.0);
            acc += 16.0;
            while (here + 1) * 50 + late(here + 1) <= now {
                here += 1;
                store.has_come(here);
            }
            acc += store.haste(16.0, keep);
            if store.is_dry() && here > ran {
                acc = TICK;
            }
            while acc >= TICK && here > ran {
                ran += 1;
                acc -= TICK;
                second.0 = second.0.min((store.now - store.came[&ran]) as f32);
                store.runs(ran);
            }
            if acc >= TICK {
                second.1 += u32::from(ran > 0) * 16;
                store.runs_dry();
                acc = TICK - 1.0;
            }
        }
        all
    }

    fn least(of: &[(f32, u32)]) -> f32 {
        of.iter().map(|s| s.0).fold(f32::INFINITY, f32::min)
    }

    fn stood(of: &[(f32, u32)]) -> u32 {
        of.iter().map(|s| s.1).sum()
    }

    #[test]
    fn a_store_that_nobody_needs_gets_smaller_without_a_halt() {
        // the way is 300 ms shorter than it was in the beginning
        let all = plays(60, 14.0, |t| if t < 8 { 300 } else { 0 });
        assert_eq!(stood(&all[1..]), 0, "{all:?}");
        assert!(least(&all[2..9]) >= 200.0, "nobody knows yet whether it is needed: {all:?}");
        assert!(all[50..].iter().all(|s| s.0 <= 32.0), "{all:?}");
    }

    #[test]
    fn a_line_that_falters_gets_the_store_it_needs() {
        // every eighth second something takes 180 ms longer, and what comes after it waits for it
        let late = |t: u32| 40 + (180u32).saturating_sub((t % 160) * 50);
        let all = plays(120, 14.0, late);
        assert!(stood(&all[..10]) > 0, "{all:?}");
        assert_eq!(stood(&all[10..]), 0, "{all:?}");
        // small differences all the time
        let all = plays(60, 20.0, |t| 40 + t * 7919 % 23);
        assert_eq!(stood(&all[20..]), 0, "{all:?}");
        assert!(all[20..].iter().all(|s| s.0 <= 32.0), "{all:?}");
    }

    #[test]
    fn a_store_is_as_large_as_the_host_lets_orders_wait() {
        assert_eq!((keep(40, Some(3), 0, 0, 50.0), keep(40, None, 30, 0, 50.0)), (13.0, 45.0));
        assert_eq!(keep(40, Some(3), 30, 600, 50.0), 580.0);
        assert_eq!(keep(40, Some(3), 30, 1000, 12.5), 330.0, "a fast match");
        assert_eq!(keep(4000, None, 30, 0, 12.5), 350.0, "a bad line, too");
        let all = plays(60, 300.0, |t| if t < 20 { 600 } else { 0 });
        assert_eq!(stood(&all[3..]), 0);
        assert!(least(&all[50..]) >= 300.0 - 16.0, "{all:?}");
    }

    #[test]
    fn a_pause_and_a_new_state_are_no_wait() {
        let mut s = Store::default();
        for t in 1..400 {
            s.pass(50.0);
            s.has_come(t);
            // (the same again, from a host that begins anew)
            s.has_come(t);
            s.pass(5.0);
            s.runs(t);
        }
        assert_eq!(s.haste(1000.0, 14.0), 0.0);
        assert!((s.haste(1000.0, 3.0) - 2.0).abs() < 0.01);
        assert_eq!(s.haste(1000.0, 3.0), 0.0, "only once");
        s.clear();
        assert_eq!(s.haste(1000.0, 0.0), 0.0);
        s.runs_dry();
        assert!(s.is_dry());
        s.runs(900);
        assert!(!s.is_dry());
    }
}
