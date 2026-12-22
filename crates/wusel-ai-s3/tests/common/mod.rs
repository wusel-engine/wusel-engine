// SPDX-License-Identifier: GPL-3.0-or-later

//! What the tests share: running a match with computer players, and counting what they have
//! and what the rules refuse.
#![allow(dead_code)]

use std::collections::BTreeMap;
use std::sync::Once;
use wusel_ai_s3::jsettlers::{Fixes, JSettlers};
use wusel_match::ai::{self, Cheat, Computer, Crew};
use wusel_match::{Match, Order};
use wusel_s3::command::Command;
use wusel_s3::kinds::{BuildingKind, Good};
use wusel_s3::player::Player;
use wusel_s3::state::State;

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

/// A match with everything around it.
pub struct Table {
    pub m: Match,
    pub crew: Crew,
    pub orders: Vec<(u8, Order)>,
    pub ordered: u32,
    /// Refused orders by their name and why.
    pub refused: BTreeMap<String, u32>,
}

impl Table {
    pub fn new(m: Match) -> Self {
        Self { m, crew: Crew::default(), orders: Vec::new(), ordered: 0, refused: BTreeMap::new() }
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
            self.orders = self.crew.think(&self.m);
        }
    }

    pub fn refusals(&self) -> u32 {
        self.refused.values().sum()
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
