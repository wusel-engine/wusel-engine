// SPDX-License-Identifier: GPL-3.0-or-later

//! What the tests share: running a match with computer players and counting what the rules
//! refuse.
#![allow(dead_code)]

use std::collections::BTreeMap;
use wusel_match::ai::Crew;
use wusel_match::{Match, Order};
use wusel_s2::commands::Command;
use wusel_s2::data::BuildingType;

/// A minute has so many frames.
pub const MINUTE: u32 = 1200;

/// A match with everything around it.
pub struct Table {
    pub m: Match,
    pub crew: Crew,
    pub orders: Vec<(u8, Order)>,
    pub ordered: u32,
    /// Refused orders by their text.
    pub refused: BTreeMap<String, u32>,
    pub thinking: std::time::Duration,
}

impl Table {
    pub fn new(m: Match) -> Self {
        Self {
            m,
            crew: Crew::default(),
            orders: Vec::new(),
            ordered: 0,
            refused: BTreeMap::new(),
            thinking: std::time::Duration::ZERO,
        }
    }

    /// Plays on. The orders are tried on a copy first, for a match does not say what it has
    /// refused.
    pub fn play(&mut self, frames: u32) {
        for _ in 0..frames {
            if !self.orders.is_empty() {
                let mut copy = self.m.s2().unwrap().clone();
                for (player, order) in &self.orders {
                    let Order::S2(command) = order else { panic!("{order:?} in a match of Settlers II") };
                    self.ordered += 1;
                    if let Err(why) = copy.command(player - 1, command) {
                        *self.refused.entry(format!("{}: {why}", name(command))).or_default() += 1;
                    }
                }
            }
            self.m.step(&self.orders);
            let start = std::time::Instant::now();
            self.orders = self.crew.think(&self.m);
            self.thinking += start.elapsed();
        }
    }

    pub fn refusals(&self) -> u32 {
        self.refused.values().sum()
    }

    /// Finished buildings and sites of a kind.
    pub fn count(&self, player: u8, typ: BuildingType) -> (usize, usize) {
        self.m.s2().unwrap().count_buildings(player - 1, typ)
    }

    pub fn buildings(&self, player: u8) -> usize {
        BuildingType::ALL.into_iter().map(|b| self.count(player, b).0).sum()
    }
}

fn name(command: &Command) -> String {
    format!("{command:?}").split([' ', '{', '(']).next().unwrap_or_default().to_owned()
}
