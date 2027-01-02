// SPDX-License-Identifier: GPL-3.0-or-later

//! A match that people look at while it goes on: a long tick does not hold up the picture.
//!
//! Whoever drives a match ([`Live::step`], [`Live::orders`]) gets the same as from
//! [`Match::step`] and [`Crew::think`], to the last bit. What is worked out in the background
//! ([`Live::begin`], [`Live::think`]) is only begun earlier:
//!
//! - The computer players think about the state that is shown. They only read it, as the picture
//!   does.
//! - The next tick changes the match, so it runs on a copy, which is shown when its time has
//!   come. The copy costs time too: [`Live::is_slow`] says whether it is worth it.
//!
//! No rule is in here.

use crate::ai::{Crew, Thought};
use crate::{Match, Order};
use std::ops::Deref;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};
use wusel_game::script::ScriptOutput;
use wusel_threads::pool::{self, Later};

/// A tick that takes longer is better done in the background (a quarter of a picture at 60 in a second).
const LONG: Duration = Duration::from_millis(4);

pub struct Live {
    shown: Arc<Match>,
    /// See [`Live::moment`].
    moment: u64,
    /// The tick after it, in the making.
    next: Option<Next>,
    /// The computer players that this machine runs. (Whoever wants to read their thoughts may have
    /// to wait for them, also with a shared reference.)
    crew: Mutex<Thinkers>,
    /// How long the longest of the last ticks took, without the copy.
    longest: Duration,
    /// How long the longest of the last copies took.
    copy: Duration,
    /// See [`Live::worked`].
    worked: Duration,
    /// What the map's script has said and nobody has asked for yet.
    script_output: Vec<ScriptOutput>,
}

/// Another number for every state that is shown, whatever match it is of. Never 0.
fn moment() -> u64 {
    static LAST: AtomicU64 = AtomicU64::new(0);
    LAST.fetch_add(1, Ordering::Relaxed) + 1
}

struct Next {
    orders: Vec<(u8, Order)>,
    /// With the time of the copy and that of the tick.
    made: Later<(Arc<Match>, Duration, Duration)>,
}

/// What computer players order, with the player who does.
type Orders = Vec<(u8, Order)>;

#[derive(Default)]
struct Thinkers {
    /// Not there while they think.
    here: Crew,
    away: Option<Later<(Crew, Orders)>>,
    /// Their orders that nobody has asked for yet.
    orders: Orders,
    /// The same of [`Crew::take_faults`].
    faults: Vec<(u8, String)>,
}

impl Thinkers {
    /// Waits until they are back.
    fn back(&mut self) -> &mut Thinkers {
        if let Some(away) = self.away.take() {
            let (crew, orders) = away.get();
            self.here = crew;
            self.orders.extend(orders);
        }
        self.faults.append(&mut self.here.take_faults());
        self
    }
}

impl From<Match> for Live {
    fn from(m: Match) -> Live {
        Live::new(m, Crew::default())
    }
}

impl Deref for Live {
    type Target = Match;

    fn deref(&self) -> &Match {
        &self.shown
    }
}

impl Live {
    pub fn new(m: Match, crew: Crew) -> Live {
        let crew = Mutex::new(Thinkers { here: crew, ..Thinkers::default() });
        Live { shown: Arc::new(m), moment: moment(), next: None, crew, longest: Duration::ZERO, copy: Duration::ZERO, worked: Duration::ZERO, script_output: Vec::new() }
    }

    /// The state that is shown, for somebody who wants to keep it while the match goes on.
    pub fn shared(&self) -> Arc<Match> {
        self.shown.clone()
    }

    /// The number of the state that is shown. While it stays, what somebody has worked out from the state still holds:
    /// there are several pictures for every tick.
    pub fn moment(&self) -> u64 {
        self.moment
    }

    /// To change the match from outside of its rules (tests, things that this machine alone
    /// knows). What was begun of the next tick is thrown away.
    pub fn get_mut(&mut self) -> &mut Match {
        self.next = None;
        self.moment = moment();
        Arc::make_mut(&mut self.shown)
    }

    /// The match alone.
    pub fn into_match(mut self) -> Match {
        self.next = None;
        self.crew.get_mut().unwrap_or_else(PoisonError::into_inner).back();
        Arc::try_unwrap(self.shown).unwrap_or_else(|shared| Match::clone(&shared))
    }

    /// See [`Match::set_local_player`]; costs nothing if it is known already.
    pub fn set_local_player(&mut self, player: u8) {
        if self.local_player().is_some_and(|p| p != player) {
            self.get_mut().set_local_player(player);
        }
    }

    /// What the map's script has said since the last call.
    pub fn take_script_output(&mut self) -> Vec<ScriptOutput> {
        std::mem::take(&mut self.script_output)
    }

    /// Ticks take so long that they should be begun early ([`Live::begin`]), and there is another
    /// core for it. If the copy is what makes the match fall behind, there is none for a while.
    pub fn is_slow(&self) -> bool {
        let too_dear = self.copy > self.longest && self.copy + self.longest > Duration::from_secs(1) / self.beat().per_second();
        self.longest > LONG && pool::count() > 1 && !too_dear
    }

    /// As if a tick had just taken so long, for tests of what follows from that.
    pub fn suppose_long(&mut self, took: Duration) {
        self.longest = self.longest.max(took);
    }

    /// How long before its time a tick should be begun to be ready then.
    pub fn lead(&self) -> Duration {
        (self.longest + self.copy) * 3 / 2
    }

    /// What all ticks so far have taken, on whatever thread they ran.
    pub fn worked(&self) -> Duration {
        self.worked
    }

    /// Whether the next tick is in the making.
    pub fn has_begun(&self) -> bool {
        self.next.is_some()
    }

    /// [`Live::step`] would not have to wait for what was begun.
    pub fn is_ready(&self) -> bool {
        self.next.as_ref().is_some_and(|next| next.made.is_ready())
    }

    /// Another thread is still at something that whoever goes on now ([`Live::orders`] and
    /// [`Live::step`]) has to wait for.
    pub fn is_busy(&self) -> bool {
        self.next.as_ref().is_some_and(|next| next.made.is_running()) || self.thinkers().away.as_ref().is_some_and(Later::is_running)
    }

    /// The next tick with these orders, on a copy in the background. It counts only if
    /// [`Live::step`] is asked for the same orders.
    pub fn begin(&mut self, orders: &[(u8, Order)]) {
        if self.next.is_some() {
            return;
        }
        let (shown, own) = (self.shown.clone(), orders.to_vec());
        let made = pool::later(move || {
            let begun = Instant::now();
            let mut next = Match::clone(&shown);
            drop(shown);
            let copied = begun.elapsed();
            next.step(&own);
            (Arc::new(next), copied, begun.elapsed() - copied)
        });
        self.next = Some(Next { orders: orders.to_vec(), made });
    }

    /// The same for a tick that was begun without some of these orders.
    pub fn begin_again(&mut self, orders: &[(u8, Order)]) {
        if let Some(old) = self.next.take() {
            // (if no thread has come to it yet, none is to: it would be work for nothing, before the new one)
            drop(old.made.if_begun());
        }
        self.begin(orders);
    }

    /// The next tick is shown: [`Match::step`].
    pub fn step(&mut self, orders: &[(u8, Order)]) {
        // (what no thread has come to is done faster here, without the copy)
        let made = self.next.take().filter(|next| next.orders == orders).and_then(|next| next.made.if_begun());
        let (copy, took) = match made {
            Some(made) => {
                let (made, copy, took) = made.get();
                let old = std::mem::replace(&mut self.shown, made);
                // (to throw a big match away takes time too)
                drop(pool::later(move || drop(old)));
                (copy, took)
            }
            None => {
                let begun = Instant::now();
                Arc::make_mut(&mut self.shown).step(orders);
                (Duration::ZERO, begun.elapsed())
            }
        };
        self.moment = moment();
        // Taken out at once: a copy would say it all again.
        if let Some(g) = Arc::get_mut(&mut self.shown).and_then(Match::s4_mut) {
            self.script_output.append(&mut g.script.outbox);
        }
        self.worked += copy + took;
        self.longest = took.max(self.longest * 31 / 32);
        self.copy = copy.max(self.copy * 127 / 128);
    }

    /// The computer players of this machine begin to think about the state that is shown.
    /// To be called once after every tick.
    pub fn think(&mut self) {
        let shown = self.shown.clone();
        let thinkers = self.crew.get_mut().unwrap_or_else(PoisonError::into_inner).back();
        let mut crew = std::mem::take(&mut thinkers.here);
        if crew.is_idle(&shown) {
            thinkers.orders.extend(crew.think(&shown));
            thinkers.here = crew;
            return;
        }
        thinkers.away = Some(pool::later(move || {
            let orders = crew.think(&shown);
            drop(shown);
            (crew, orders)
        }));
    }

    /// Nobody would have to wait for [`Live::orders`].
    pub fn has_thought(&self) -> bool {
        self.thinkers().away.as_ref().is_none_or(Later::is_ready)
    }

    /// What the computer players of this machine have ordered since the last call.
    pub fn orders(&mut self) -> Vec<(u8, Order)> {
        std::mem::take(&mut self.crew.get_mut().unwrap_or_else(PoisonError::into_inner).back().orders)
    }

    /// Other computer players sit down, usually those of a savegame.
    pub fn set_crew(&mut self, crew: Crew) {
        *self.crew.get_mut().unwrap_or_else(PoisonError::into_inner) = Thinkers { here: crew, ..Thinkers::default() };
    }

    /// See [`Crew::thoughts`].
    pub fn thoughts(&self) -> Vec<(u8, Vec<Thought>)> {
        self.thinkers().back().here.thoughts()
    }

    /// See [`Crew::plans`].
    pub fn plans(&self, player: u8) -> Option<Vec<String>> {
        self.thinkers().back().here.plans(player, &self.shown)
    }

    /// See [`Crew::take_faults`]; waits for nobody, so the newest may come a tick later.
    pub fn take_faults(&mut self) -> Vec<(u8, String)> {
        std::mem::take(&mut self.crew.get_mut().unwrap_or_else(PoisonError::into_inner).faults)
    }

    /// See [`Crew::to_bytes`].
    pub fn crew_memory(&self) -> Vec<u8> {
        self.thinkers().back().here.to_bytes()
    }

    /// [`Live::crew_memory`] of now for another thread, which gets it when it is written down: with
    /// many computer players that takes longer than a picture. They do not think meanwhile.
    pub fn crew_memory_later(&self) -> Receiver<Vec<u8>> {
        let (to, memory) = channel();
        let mut thinkers = self.thinkers();
        let (here, away) = (std::mem::take(&mut thinkers.here), thinkers.away.take());
        // (they may still think about the state that is shown)
        let write = move || {
            let (crew, orders) = away.map_or_else(|| (here, Orders::new()), Later::get);
            // (whoever has asked may have gone)
            let _ = to.send(crew.to_bytes());
            (crew, orders)
        };
        thinkers.away = Some(pool::later(write));
        if pool::count() == 1 {
            // (nobody else does it, and whoever waits would wait for the next tick)
            thinkers.back();
        }
        memory
    }

    fn thinkers(&self) -> MutexGuard<'_, Thinkers> {
        self.crew.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
