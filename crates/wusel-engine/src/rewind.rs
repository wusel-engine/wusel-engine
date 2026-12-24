// SPDX-License-Identifier: GPL-3.0-or-later

//! Back and forth in time: a match that is played alone at this machine, and what was played of
//! it ([`wusel_net::show::Past`]). Here is what the bar at the upper edge
//! ([`crate::home::playback`]) says about it and does with it, in all games.

use crate::home::playback::Timeline;
use crate::replay::{Control, Step, clock};
use crate::session::Session;
use wusel_input::action::{Action, Context};
use wusel_match::Match;
use wusel_match::ai::Crew;
use wusel_net::show::{Live, Past, Way};

/// Megabytes for what was: of a machine that does not tell how many it has, and at most.
const LEAST: usize = 64;
const MOST: usize = 512;

/// A match that can be turned back.
pub struct Turn {
    pub past: Past,
    /// The bar is there.
    pub open: bool,
    /// And below it the list of the ways the match has gone.
    ways: bool,
    /// So many ticks that nobody has played yet are to pass at once.
    pub ahead: u32,
}

impl Turn {
    pub fn new(game: &Match, crew: &Crew) -> Turn {
        // (half of what the machine has is what a match may take)
        let room = (wusel_map::memory::here() as usize / 16).clamp(LEAST, MOST);
        Turn { past: Past::new(game, crew, room << 20), open: false, ways: false, ahead: 0 }
    }
}

/// The bar of such a match.
pub struct Hand<'a> {
    turn: &'a mut Turn,
    live: Live<'a>,
    paused: &'a mut bool,
}

impl Hand<'_> {
    fn both(&mut self) -> (&mut Past, Live<'_>) {
        (&mut self.turn.past, Live { game: self.live.game, crew: self.live.crew, pending: self.live.pending })
    }

    /// Milliseconds of a tick.
    fn tick_ms(&self) -> u32 {
        self.live.game.tick_ms().max(1)
    }

    fn seconds(&self, ticks: u32) -> u64 {
        u64::from(ticks) * u64::from(self.tick_ms()) / 1000
    }

    /// The tick somebody looks at, or that is played.
    fn at(&self) -> u32 {
        if self.turn.past.is_back() { self.turn.past.goal() } else { self.live.game.tick() }
    }

    /// The time of the match, exactly where it stands still.
    fn time_of(&self, tick: u32) -> String {
        let whole = clock(self.seconds(tick));
        if *self.paused { format!("{whole}.{}", u64::from(tick) * u64::from(self.tick_ms()) / 100 % 10) } else { whole }
    }

    fn by(&mut self, step: Step, forth: bool) {
        let ticks = i64::from(step.ticks(self.tick_ms()));
        self.turn.open = true;
        // (a single one would not be seen in a match that goes on)
        *self.paused |= step == Step::Tick;
        if !forth {
            self.turn.ahead = 0;
        }
        let (past, live) = self.both();
        let beyond = past.go_by(live, if forth { ticks } else { -ticks });
        self.turn.ahead += beyond;
    }

    fn way(&self, number: usize) -> Option<Way> {
        self.turn.past.lines().into_iter().find(|w| w.number == number)
    }
}

impl Session {
    /// Before every frame in a window: what is played is kept, so that somebody can go back in
    /// it, if the player wants it so.
    pub fn keep_past(&mut self) {
        let Session::Local { game, crew, past, .. } = self else { return };
        let taught = game.s4().is_some_and(|g| g.script.setup.tutorial);
        if crate::options::on("turn_back") && !taught {
            past.get_or_insert_with(|| Box::new(Turn::new(game, crew)));
        } else if past.as_ref().is_some_and(|t| !t.past.is_back()) {
            *past = None;
        }
    }

    /// The bar for what is on the screen: of a replay, or of a match that can be turned back.
    /// `paused`: whether that one stands still.
    pub fn timeline<'a>(&'a mut self, paused: &'a mut bool) -> Option<Box<dyn Timeline + 'a>> {
        match self {
            Session::Replay(v) => Some(Box::new(crate::home::playback::Watched(v))),
            Session::Local { game, crew, pending, past: Some(turn), .. } => {
                Some(Box::new(Hand { turn, live: Live { game, crew, pending }, paused }))
            }
            _ => None,
        }
    }

    fn turn(&self) -> Option<&Turn> {
        if let Session::Local { past, .. } = self { past.as_deref() } else { None }
    }

    /// Somebody looks at what is over already, in a match of their own.
    pub fn is_back(&self) -> bool {
        self.turn().is_some_and(|t| t.past.is_back())
    }

    /// The match is to go on by itself, even while it is paused: to get to another time.
    pub fn is_on_its_way(&self) -> bool {
        self.turn().is_some_and(|t| t.ahead > 0 || t.past.is_back())
    }

    /// The bar of the time is open.
    pub fn is_turning(&self) -> bool {
        self.turn().is_some_and(|t| t.open || t.past.is_back())
    }

    /// The match as it is played, whatever is on the screen.
    pub fn live(&self) -> &Match {
        if let Session::Local { game, .. } = self { game } else { self.running() }
    }

    /// What is on the screen was at another time before: what follows it tick by tick begins
    /// anew. Once.
    pub fn take_jumped(&mut self) -> bool {
        match self {
            Session::Replay(v) => v.take_jumped(),
            Session::Local { past: Some(turn), .. } => turn.past.take_jumped(),
            _ => false,
        }
    }

    /// The match has taken another way since this was asked last: up to which tick it is what it
    /// was, and what it is now.
    pub fn take_turned(&mut self) -> Option<(u32, std::sync::Arc<wusel_net::show::Film>)> {
        let Session::Local { past: Some(turn), .. } = self else { return None };
        turn.past.take_turned().map(|tick| (tick, turn.past.film().clone()))
    }
}

impl Timeline for Hand<'_> {
    fn contexts(&self) -> &'static [Context] {
        &[Context::Past]
    }

    /// While the match stands still there is a button for it.
    fn is_shown(&self) -> bool {
        self.turn.open || *self.paused
    }

    fn rests(&self) -> bool {
        *self.paused
    }

    fn time(&self) -> (u64, u64) {
        let (start, end) = self.turn.past.span();
        (self.seconds(self.at().saturating_sub(start)), self.seconds(end.max(self.at()) - start))
    }

    fn status(&self) -> String {
        if !self.turn.open {
            return String::new();
        }
        let (_, end) = self.turn.past.span();
        let now = self.time_of(self.at());
        if !self.turn.past.is_back() {
            return tr!("past-now", time = now.as_str());
        }
        let length = clock(self.seconds(end));
        match self.turn.past.progress().filter(|p| *p < 100) {
            Some(percent) => tr!("past-jumps", time = now.as_str(), length = length.as_str(), percent = u32::from(percent)),
            None => tr!("past-back", time = now.as_str(), length = length.as_str()),
        }
    }

    fn buttons(&self) -> Vec<Control> {
        use Control::*;
        use Step::*;
        if !self.turn.open {
            return vec![Open];
        }
        [(Minute, false), (Ten, false), (Second, false), (Tick, false)]
            .map(|(s, forth)| By(s, forth))
            .into_iter()
            .chain([Pause])
            .chain([(Tick, true), (Second, true), (Ten, true), (Minute, true)].map(|(s, forth)| By(s, forth)))
            .collect()
    }

    fn more(&self) -> Vec<Control> {
        if !self.turn.open {
            return Vec::new();
        }
        let ways = (self.turn.past.lines().len() > 1).then_some(Control::Ways);
        let last = if self.turn.past.is_back() { Control::Present } else { Control::Close };
        ways.into_iter().chain([last]).collect()
    }

    fn list(&self) -> Vec<Control> {
        if !self.turn.ways {
            return Vec::new();
        }
        self.turn.past.lines().into_iter().map(|w| Control::Way(w.number)).collect()
    }

    fn title(&self) -> String {
        tr!("past-ways-title")
    }

    fn is_chosen(&self, control: Control) -> bool {
        matches!(control, Control::Way(n) if self.way(n).is_some_and(|w| w.now))
    }

    fn label(&self, control: Control) -> String {
        match control {
            Control::Open => tr!("opt-turn-back"),
            Control::Pause if *self.paused => tr!("replay-play"),
            Control::Pause => tr!("replay-pause"),
            Control::Present => tr!("past-present"),
            Control::Ways if self.turn.ways => tr!("show-people-done"),
            Control::Ways => tr!("past-ways", n = self.turn.past.lines().len() as u32),
            Control::Close => tr!("past-close"),
            Control::Way(n) => {
                let Some(way) = self.way(n) else { return String::new() };
                let (parted, end) = (clock(self.seconds(way.parted)), clock(self.seconds(way.end)));
                if n == 0 { tr!("past-way-first", end = end.as_str()) } else { tr!("past-way", from = parted.as_str(), end = end.as_str()) }
            }
            other => other.step_name(),
        }
    }

    fn note(&self, control: Control) -> String {
        if self.is_chosen(control) { tr!("past-way-now") } else { String::new() }
    }

    fn news(&self) -> String {
        if self.turn.past.is_back() && self.turn.open { tr!("past-from-here") } else { String::new() }
    }

    fn press(&mut self, control: Control) -> bool {
        match control {
            Control::Open => self.turn.open = true,
            Control::Pause => {
                *self.paused ^= true;
                self.turn.ahead = 0;
            }
            Control::By(step, forth) => self.by(step, forth),
            Control::Present => {
                let (past, live) = self.both();
                past.leave(live);
            }
            Control::Ways => self.turn.ways ^= true,
            Control::Way(n) => {
                let (past, live) = self.both();
                if past.choose(live, n) {
                    // (somebody may want to look around first)
                    (*self.paused, self.turn.ahead) = (true, 0);
                }
            }
            Control::Close => (self.turn.open, self.turn.ways) = (false, false),
            _ => {}
        }
        false
    }

    fn of_action(&self, _seat: usize, action: Action) -> Option<Control> {
        Control::of_step(action)
    }

    fn go_to(&mut self, second: u64) {
        let (start, _) = self.turn.past.span();
        let ticks = (second * 1000).div_ceil(self.tick_ms().into());
        self.turn.ahead = 0;
        let (past, live) = self.both();
        past.go(live, start.saturating_add(u32::try_from(ticks).unwrap_or(u32::MAX)));
    }

    fn enter(&mut self, _seat: usize) {
        self.turn.open = true;
    }

    /// (Whoever looks back still has to see that they do.)
    fn leave(&mut self) {
        self.turn.ways = false;
        self.turn.open = self.turn.past.is_back();
    }

    fn is_open(&self) -> bool {
        self.turn.ways
    }
}
