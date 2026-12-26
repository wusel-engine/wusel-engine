// SPDX-License-Identifier: GPL-3.0-or-later

//! Where a replay is, and how a machine keeps up with it. Nothing here asks what time it is, so
//! that it can be tried without waiting.

use super::Now;

/// The speeds there are to choose from. The last one is as fast as the machine can.
pub const SPEEDS: [f32; 10] = [0.5, 1.0, 2.0, 4.0, 8.0, 16.0, 32.0, 50.0, 100.0, 1000.0];
/// So many of them are for everybody; the others for somebody who watches alone and looks for a fault.
pub const USUAL: usize = 7;

#[derive(Clone, Debug, PartialEq)]
pub struct Clock {
    at: f64,
    start: u32,
    end: u32,
    tick_ms: f32,
    /// A number of [`SPEEDS`].
    pub speed: u8,
    pub paused: bool,
    /// It stands still for a moment although nobody paused it.
    pub waits: bool,
    jumps: u32,
}

impl Clock {
    /// From the beginning at normal speed. A tick takes `tick_ms`.
    pub fn new(start: u32, end: u32, tick_ms: u32) -> Clock {
        Clock { at: f64::from(start), start, end: end.max(start), tick_ms: tick_ms.max(1) as f32, speed: 1, paused: false, waits: false, jumps: 0 }
    }

    pub fn tick(&self) -> u32 {
        self.at as u32
    }

    /// How much of the next tick has passed, 0 to 1.
    pub fn part(&self) -> f32 {
        self.at.fract() as f32
    }

    pub fn start(&self) -> u32 {
        self.start
    }

    pub fn end(&self) -> u32 {
        self.end
    }

    /// The last tick has been played.
    pub fn is_over(&self) -> bool {
        self.tick() >= self.end
    }

    /// Somebody wants to see that tick.
    pub fn go(&mut self, tick: u32) {
        self.put(tick);
        self.jumps = self.jumps.wrapping_add(1);
    }

    fn put(&mut self, tick: u32) {
        self.at = f64::from(tick.clamp(self.start, self.end));
    }

    /// How often it was sent somewhere else.
    pub fn jumps(&self) -> u32 {
        self.jumps
    }

    pub fn set_speed(&mut self, speed: u8) {
        self.speed = speed.min(SPEEDS.len() as u8 - 1);
    }

    /// Ticks in so many milliseconds of the people who watch.
    pub fn ticks_in(&self, ms: f32) -> f32 {
        ms / self.tick_ms * SPEEDS[usize::from(self.speed).min(SPEEDS.len() - 1)]
    }

    /// So many ticks behind it a picture may be that still goes on tick by tick.
    pub fn close(&self) -> u32 {
        self.ticks_in(1000.0) as u32 + 4
    }

    pub fn runs(&self) -> bool {
        !(self.paused || self.waits || self.is_over())
    }

    /// Time goes by. It does not get beyond `most` by that.
    pub fn run(&mut self, ms: f32, most: u32) {
        if self.runs() {
            let to = self.at + f64::from(self.ticks_in(ms));
            self.at = to.min(f64::from(most.min(self.end))).max(self.at);
        }
    }

    /// What the host told.
    pub fn set(&mut self, now: &Now) {
        self.set_speed(now.speed);
        (self.paused, self.waits) = (now.paused, now.waits);
        // (a word takes its time: small differences are only that)
        let far = (f64::from(now.tick) - self.at).abs() > f64::from(self.ticks_in(400.0).max(2.0));
        if far || !self.runs() {
            self.put(now.tick);
        }
    }
}

/// How far the clock may go: as far as the faster half of the machines is, and `lead` more. Those
/// that are not ready do not count; if nobody is, it is `else_at` that counts.
pub fn bound(progress: &[Option<u32>], lead: u32, else_at: u32) -> u32 {
    let mut ready: Vec<u32> = progress.iter().flatten().copied().collect();
    ready.sort_unstable_by(|a, b| b.cmp(a));
    ready.get(ready.len().saturating_sub(1) / 2).copied().unwrap_or(else_at).saturating_add(lead)
}

/// What a machine does next to be where the clock is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// It is there (or a little ahead).
    Wait,
    /// Play so many ticks.
    Run(u32),
    /// That would take too long, or it is in the past: take a state near that tick.
    Go,
}

/// This machine shows tick `mine`, the clock is at `goal`. `key`: the last tick up to `goal` of
/// which there is a state. `slack`: so many ticks more or less nobody sees. `ms_per_tick`: how long
/// this machine calculates one.
pub fn follow(mine: u32, goal: u32, key: Option<u32>, slack: u32, ms_per_tick: f32) -> Step {
    /// So long nobody minds waiting.
    const SOON_MS: f32 = 800.0;
    if goal < mine {
        return if mine - goal <= slack { Step::Wait } else { Step::Go };
    }
    let ticks = goal - mine;
    if ticks == 0 {
        return Step::Wait;
    }
    let cost = |ticks: u32| ticks as f32 * ms_per_tick;
    // reading a state takes a while itself
    let gains = key.is_some_and(|k| k > mine && cost(k - mine) > SOON_MS);
    if ticks > slack && cost(ticks) > SOON_MS && gains { Step::Go } else { Step::Run(ticks) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_clock_runs_waits_and_ends() {
        let mut c = Clock::new(100, 1000, 70);
        c.run(700.0, 5000);
        assert_eq!(c.tick(), 110);
        c.set_speed(3);
        c.run(700.0, 5000);
        assert_eq!(c.tick(), 150);
        c.run(700.0, 160);
        assert_eq!(c.tick(), 160, "not beyond the bound");
        c.run(700.0, 90);
        assert_eq!(c.tick(), 160, "and never back");
        c.paused = true;
        c.run(7000.0, 5000);
        assert_eq!(c.tick(), 160);
        c.paused = false;
        c.go(5);
        assert_eq!(c.tick(), 100);
        c.go(990);
        c.run(7000.0, 5000);
        assert!(c.is_over() && c.tick() == 1000 && !c.runs());
        c.set_speed(200);
        assert_eq!(usize::from(c.speed), SPEEDS.len() - 1);
    }

    #[test]
    fn what_the_host_says_counts_but_does_not_jolt() {
        let mut c = Clock::new(0, 10_000, 70);
        c.go(500);
        let now = |tick, paused| Now { tick, speed: 1, paused, ..Now::default() };
        c.set(&now(503, false));
        assert_eq!(c.tick(), 500);
        c.set(&now(520, false));
        assert_eq!(c.tick(), 520);
        // standing still, everybody is at the same tick
        c.set(&now(518, true));
        assert_eq!((c.tick(), c.paused), (518, true));
    }

    #[test]
    fn the_faster_half_sets_the_pace() {
        assert_eq!(bound(&[Some(100)], 10, 0), 110);
        assert_eq!(bound(&[Some(100), Some(40)], 10, 0), 110);
        assert_eq!(bound(&[Some(100), Some(40), Some(70)], 10, 0), 80);
        assert_eq!(bound(&[Some(100), None, Some(40), Some(70), None], 0, 0), 70);
        assert_eq!(bound(&[None, None], 5, 300), 305);
        assert_eq!(bound(&[], 5, 300), 305);
    }

    #[test]
    fn whoever_is_behind_runs_or_jumps() {
        // there, a little ahead, far ahead
        assert_eq!(follow(100, 100, None, 14, 1.0), Step::Wait);
        assert_eq!(follow(105, 100, None, 14, 1.0), Step::Wait);
        assert_eq!(follow(200, 100, None, 14, 1.0), Step::Go);
        // a little behind; far, but quick enough
        assert_eq!(follow(100, 103, Some(0), 14, 50.0), Step::Run(3));
        assert_eq!(follow(100, 600, Some(500), 14, 1.0), Step::Run(500));
        // far and slow: only with a state on the way that saves something
        assert_eq!(follow(100, 1600, Some(1500), 14, 5.0), Step::Go);
        assert_eq!(follow(100, 1600, Some(90), 14, 5.0), Step::Run(1500));
        assert_eq!(follow(100, 1600, Some(120), 14, 5.0), Step::Run(1500));
    }
}
