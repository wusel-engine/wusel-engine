// SPDX-License-Identifier: GPL-3.0-or-later

//! The computer players that a machine runs, all thinking at the same time.
//!
//! No rule is in here: what they answer are orders, and those travel to every machine like the
//! orders of people.

use crate::ai::{Asleep, Brain, Computer, Seat, Thought, find, get, issuer, stand_in};
use crate::{Match, Order};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use wusel_threads::pool;

/// The computer players that this machine runs: all of a match if it is the
/// host's or the only one, else none.
#[derive(Default)]
pub struct Crew {
    seats: BTreeMap<u8, (Computer, Box<dyn Brain>)>,
    kept: Kept,
    /// By player, until somebody asks.
    faults: Vec<(u8, String)>,
}

/// What a savegame has of a crew.
#[derive(Default, Clone, Serialize, Deserialize)]
struct Kept {
    /// By player, until they sit down.
    memories: BTreeMap<u8, (Computer, Vec<u8>)>,
    /// The orders of the last tick, which have not run yet.
    orders: Vec<(u8, Order)>,
    /// Of the match, from its state when the first of them sat down.
    seed: Option<u64>,
}

/// Somebody who sits down now, with what a savegame has of them.
struct New {
    player: u8,
    computer: Computer,
    memory: Option<Vec<u8>>,
    brain: Option<Box<dyn Brain>>,
}

impl Crew {
    /// After every tick: what all of them order, with the player who does. The orders are in the
    /// order of the players, whoever was ready first.
    pub fn think(&mut self, m: &Match) -> Vec<(u8, Order)> {
        let mut orders = Vec::new();
        if self.seats.is_empty() {
            // just loaded: they wait since the game was saved
            orders.append(&mut self.kept.orders);
        }
        self.sit_down(m);
        let mut all: Vec<_> = self.seats.iter_mut().map(|(&player, (_, brain))| (player, brain, Vec::new())).collect();
        pool::each(&mut all, |_, (_, brain, orders)| *orders = brain.think(m));
        for (player, brain, own) in all {
            self.faults.extend(brain.faults().into_iter().map(|text| (player, text)));
            orders.extend(own.into_iter().map(|o| (issuer(player, &o), o)));
        }
        self.kept.orders.clone_from(&orders);
        orders
    }

    /// Just loaded: what they wanted of the next tick, for whoever gives these orders at once.
    /// (Else they come a tick later, with the next ones.)
    pub fn take_orders(&mut self) -> Vec<(u8, Order)> {
        std::mem::take(&mut self.kept.orders)
    }

    /// There is nobody to think, and nothing left to say.
    pub fn is_idle(&self, m: &Match) -> bool {
        self.seats.is_empty() && self.kept.orders.is_empty() && (1..=m.players()).all(|p| m.guest_computer(p).is_none())
    }

    /// Everybody who should be here is, and nobody else. (To be called only if they are to look at
    /// the match before they think for the first time.)
    pub fn sit_down(&mut self, m: &Match) {
        let mut new = Vec::new();
        for player in 1..=m.players() {
            let Some(computer) = m.guest_computer(player).filter(|_| !m.defeated(player)) else {
                self.seats.remove(&player);
                continue;
            };
            if self.seats.get(&player).is_none_or(|(sits, _)| sits != computer) {
                let memory = self.kept.memories.remove(&player).filter(|(of, _)| of == computer).map(|(_, bytes)| bytes);
                new.push(New { player, computer: computer.clone(), memory, brain: None });
            }
        }
        if new.is_empty() {
            return;
        }
        let of_match = *self.kept.seed.get_or_insert_with(|| m.state_hash());
        pool::each(&mut new, |_, n| n.brain = Some(n.begin(of_match, m)));
        self.seats.extend(new.into_iter().filter_map(|n| Some((n.player, (n.computer, n.brain?)))));
    }

    /// What the brains have on their minds, by player.
    pub fn thoughts(&self) -> Vec<(u8, Vec<Thought>)> {
        self.seats.iter().map(|(&player, (_, brain))| (player, brain.thoughts())).collect()
    }

    /// What the brain of one player tells about its plans ([`Brain::plans`]); `None`: it does not
    /// think here.
    pub fn plans(&self, player: u8, m: &Match) -> Option<Vec<String>> {
        self.seats.get(&player).map(|(_, brain)| brain.plans(m))
    }

    /// What was wrong with some of them since the last call ([`Brain::faults`]), with the player.
    pub fn take_faults(&mut self) -> Vec<(u8, String)> {
        std::mem::take(&mut self.faults)
    }

    /// What the brains want to keep, for a savegame.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut kept = self.kept.clone();
        kept.memories.extend(self.seats.iter().map(|(&player, (computer, brain))| (player, (computer.clone(), brain.memory()))));
        bincode::serialize(&(env!("CARGO_PKG_VERSION"), kept)).unwrap_or_default()
    }

    /// The crew of a savegame. A damaged one begins without memories, and so does that of another
    /// version: what a computer player notes down may have changed. It looks at the map and goes on.
    pub fn from_bytes(mut b: &[u8]) -> Crew {
        let version = bincode::deserialize_from::<_, String>(&mut b).unwrap_or_default();
        let kept = if version == env!("CARGO_PKG_VERSION") { bincode::deserialize(b).unwrap_or_default() } else { Kept::default() };
        Crew { kept, ..Crew::default() }
    }
}

impl New {
    fn begin(&self, of_match: u64, m: &Match) -> Box<dyn Brain> {
        let (player, computer) = (self.player, &self.computer);
        let seat = Seat { temper: m.temper(player), ..Seat::of(player, computer, of_match) };
        if let Some(ai) = find(computer) {
            return ai.begin(seat, m, self.memory.as_deref());
        }
        // The new host after a change may lack the old one's.
        let other = stand_in(m.tribe(player)).filter(|c| c.level_by_rules().is_none());
        log::warn!("player {player}: no computer player \"{}\" here, {other:?} plays instead", computer.ai);
        match other.and_then(|c| Some((get(&c.ai)?, c.level))) {
            Some((ai, level)) => ai.begin(Seat { level, ..seat }, m, None),
            None => Box::new(Asleep),
        }
    }
}
