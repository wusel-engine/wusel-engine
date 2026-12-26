// SPDX-License-Identifier: GPL-3.0-or-later

//! What one machine shows of a replay: the match at some tick, brought to where the clock is.

use super::{Clock, Film, Reel, Shelf, Step, follow};
use std::sync::Arc;
use std::time::{Duration, Instant};
use wusel_match::live::Live;
use wusel_match::{Match, Rulebook};

/// Nobody sees whether a picture is so much ahead or behind while it moves.
const SLACK_MS: f32 = 700.0;
/// If less than a tick goes by in so many milliseconds, there is a picture for every tick.
const PICTURE_MS: f32 = 16.0;

pub struct Screen {
    /// (Long ticks are calculated on another thread before their time.)
    pub game: Live,
    film: Arc<Film>,
    shelf: Shelf,
    reel: Reel,
    /// How long a tick takes to calculate here, on average.
    ms_per_tick: f32,
    /// The number of the jump the reel is on its way for.
    jump: u32,
    /// It went another way here than when it was recorded, so many times.
    pub differs: usize,
    /// Somebody looks at it in a window: a tick that is not ready yet comes with a later picture.
    /// Otherwise every tick comes when it is due, however long that takes.
    pub is_watched: bool,
}

/// What has changed on the screen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Moved {
    /// Ticks that were played one after the other.
    pub ticks: u32,
    /// It is another match object now: nothing that was remembered of the old one counts.
    pub jumped: bool,
}

impl Screen {
    /// The beginning of the replay. `ahead`: see [`Reel::new`].
    pub fn new(film: Arc<Film>, shelf: Shelf, book: Rulebook, ahead: bool) -> Result<Screen, String> {
        let game = film.begin(&book)?.into();
        Ok(Self::at_match(game, film, shelf, book, ahead))
    }

    /// `game` is at some tick of the replay.
    pub fn at_match(game: Live, film: Arc<Film>, shelf: Shelf, book: Rulebook, ahead: bool) -> Screen {
        let reel = Reel::new(film.clone(), shelf.clone(), book, game.tick_ms(), ahead);
        Screen { game, film, shelf, reel, ms_per_tick: 1.0, jump: 0, differs: 0, is_watched: false }
    }

    pub fn film(&self) -> &Arc<Film> {
        &self.film
    }

    pub fn shelf(&self) -> &Shelf {
        &self.shelf
    }

    /// The tick to be seen; `None` while a jump is on its way.
    pub fn at(&self) -> Option<u32> {
        self.reel.going().is_none().then(|| self.game.tick())
    }

    /// How far a jump is, in percent.
    pub fn progress(&self) -> Option<u8> {
        self.reel.progress()
    }

    /// A state of the recording that would help and that somebody else may have.
    pub fn lacks(&self, clock: &Clock) -> Option<u32> {
        self.reel.lacks(clock.tick()).filter(|t| *t > self.game.tick() || self.game.tick() > clock.tick())
    }

    /// Go to `tick` and do not come back before.
    pub fn set(&mut self, tick: u32) -> Result<(), String> {
        self.reel.stay();
        if self.game.tick() > tick || self.shelf.tick_before(tick).is_some_and(|t| t > self.game.tick()) {
            self.game = self.reel.state(tick)?.into();
        }
        while self.game.tick() < tick && self.play() {}
        Ok(())
    }

    /// The next tick. False if there is none.
    fn play(&mut self) -> bool {
        let Some(orders) = self.film.next_orders(&self.game) else { return false };
        self.game.step(&orders);
        true
    }

    fn step(&mut self) -> bool {
        let before = self.game.worked();
        if !self.play() {
            return false;
        }
        let ms = (self.game.worked() - before).as_secs_f32() * 1000.0;
        self.ms_per_tick += (ms - self.ms_per_tick) * 0.05;
        if !self.film.agrees(&self.game) {
            if self.differs == 0 {
                log::debug!("the replay differs from the recording at tick {}", self.game.tick());
            }
            self.differs += 1;
        }
        true
    }

    /// So many ticks this machine calculates in half a second.
    pub fn half_a_second(&self) -> u32 {
        (500.0 / self.ms_per_tick.max(0.005)) as u32
    }

    /// Every frame: go where the clock is, for at most so long. `on_tick` after every tick.
    pub fn keep_up(&mut self, clock: &Clock, most: Duration, mut on_tick: impl FnMut(&Match)) -> Moved {
        let mut moved = Moved::default();
        if self.reel.going().is_some() && self.jump != clock.jumps() {
            // (meanwhile somebody wants to be elsewhere)
            self.jump = clock.jumps();
            self.reel.go(clock.tick());
        }
        match self.reel.arrived() {
            Some(Ok(game)) => (self.game, moved.jumped) = (game.into(), true),
            Some(Err(e)) => log::warn!("replay: {e}"),
            None if self.reel.going().is_some() => return moved,
            None => {}
        }
        let goal = clock.tick();
        // (standing still, everybody sees the same tick)
        let slack = if clock.runs() { (clock.ticks_in(SLACK_MS) as u32).max(8) } else { 0 };
        match follow(self.game.tick(), goal, self.shelf.tick_before(goal), slack, self.ms_per_tick) {
            Step::Wait => {}
            Step::Go => {
                self.jump = clock.jumps();
                self.reel.go(goal);
            }
            // (the picture does not wait for another thread, it stands for a moment longer)
            Step::Run(ticks)
                if self.is_watched && self.game.is_slow() && ticks <= clock.close() && clock.ticks_in(PICTURE_MS) < 1.0 =>
            {
                if !self.game.is_busy() && self.step() {
                    moved.ticks = 1;
                    on_tick(&self.game);
                }
            }
            Step::Run(ticks) => {
                let begin = Instant::now();
                while moved.ticks < ticks && self.step() {
                    moved.ticks += 1;
                    on_tick(&self.game);
                    if begin.elapsed() >= most {
                        break;
                    }
                }
            }
        }
        if self.game.is_slow() && clock.runs() && let Some(orders) = self.film.next_orders(&self.game) {
            self.game.begin(&orders);
        }
        // the fast speeds need the whole machine
        let calm = clock.ticks_in(1000.0) * self.ms_per_tick < 250.0;
        self.reel.near(calm.then(|| clock.tick()));
        moved
    }
}
