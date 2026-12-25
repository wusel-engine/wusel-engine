// SPDX-License-Identifier: GPL-3.0-or-later

//! What the tests share: running a match with computer players, and counting what they have
//! and what the rules refuse.
#![allow(dead_code)]

use std::collections::BTreeMap;
use std::sync::{LazyLock, Once};
use std::time::{Duration, Instant};
use wusel_ai_s3::jsettlers::{Fixes, JSettlers};
use wusel_match::ai::{self, Cheat, Computer, Crew};
use wusel_match::{Match, Order};
use wusel_s3::command::Command;
use wusel_s3::kinds::{BuildingKind, Good};
use wusel_s3::player::Player;
use wusel_s3::state::State;

/// Built without optimization: it is slow then, and the tests make allowances for it.
const SLOW: bool = cfg!(debug_assertions) && option_env!("WUSEL_OPTIMISED").is_none();

/// The long matches that try the same with other maps and peoples: `WUSEL_DEEP=1`, at night and
/// before a large release.
pub fn deep() -> bool {
    let deep = std::env::var_os("WUSEL_DEEP").is_some();
    if !deep {
        eprintln!("only with WUSEL_DEEP=1");
    }
    deep
}

/// A minute has so many ticks.
pub const MINUTE: u32 = 1200;

/// `original` is the one without any of the repairs.
pub fn computer(id: &str, level: u8, sight: bool) -> Computer {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        wusel_ai_s3::register();
        ai::register(JSettlers::variant("original", Fixes::NONE));
    });
    let mut computer = Computer::new(id, level);
    computer.set_cheat(Cheat::Sight, sight);
    assert!(computer.is_possible());
    computer
}

/// Microseconds for all players in a tick, on average; more without optimization.
pub const THINKING: u128 = if SLOW { 50_000 } else { 3_000 };

/// The time this thread has had a processor, where the system tells: others may want it, too.
fn clock() -> Duration {
    static BEGIN: LazyLock<Instant> = LazyLock::new(Instant::now);
    let text = std::fs::read_to_string("/proc/thread-self/schedstat").ok();
    let own = text.and_then(|t| t.split_whitespace().next()?.parse().ok());
    own.map_or_else(|| BEGIN.elapsed(), Duration::from_nanos)
}

/// A match with everything around it.
pub struct Table {
    pub m: Match,
    pub crew: Crew,
    pub orders: Vec<(u8, Order)>,
    pub ordered: u32,
    /// Refused orders by their name and why.
    pub refused: BTreeMap<String, u32>,
    pub thinking: Duration,
}

impl Table {
    pub fn new(m: Match) -> Self {
        Self { m, crew: Crew::default(), orders: Vec::new(), ordered: 0, refused: BTreeMap::new(), thinking: Duration::ZERO }
    }

    pub fn play(&mut self, ticks: u32) {
        for _ in 0..ticks {
            self.ordered += self.orders.len() as u32;
            let tick = self.m.tick();
            self.m.step(&self.orders);
            for refusal in self.m.refused(tick) {
                let Order::S3(command) = &refusal.order else { panic!("not for Settlers III: {:?}", refusal.order) };
                *self.refused.entry(format!("{}: {:?}", name(command), refusal.why)).or_default() += 1;
            }
            let start = clock();
            self.orders = self.crew.think(&self.m);
            self.thinking += clock() - start;
        }
    }

    pub fn refusals(&self) -> u32 {
        self.refused.values().sum()
    }

    /// Microseconds of a tick, on average.
    pub fn thinks(&self) -> u128 {
        self.thinking.as_micros() / u128::from(self.m.tick().max(1))
    }

    pub fn state(&self) -> &State {
        self.m.s3().unwrap()
    }

    pub fn player(&self, player: u8) -> &Player {
        &self.state().players[usize::from(player) - 1]
    }

    /// Finished buildings and sites of a kind.
    pub fn count(&self, player: u8, kind: BuildingKind) -> (usize, usize) {
        let own = self.state().buildings.iter().filter(|b| b.player == player - 1 && b.kind == kind);
        let (done, sites): (Vec<_>, Vec<_>) = own.partition(|b| b.is_finished());
        (done.len(), sites.len())
    }

    /// Finished ones and sites of all kinds.
    pub fn buildings(&self, player: u8) -> usize {
        self.state().buildings.iter().filter(|b| b.player == player - 1).count()
    }

    /// How much of these goods was made.
    pub fn made(&self, player: u8, goods: &[Good]) -> u32 {
        goods.iter().map(|good| self.player(player).statistics.produced[good.index()]).sum()
    }
}

fn name(command: &Command) -> String {
    format!("{command:?}").split([' ', '{', '(']).next().unwrap_or_default().to_owned()
}
