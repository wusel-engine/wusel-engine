// SPDX-License-Identifier: GPL-3.0-or-later

//! The computer players that a machine runs, all thinking at the same time.
//!
//! No rule is in here: what they answer are orders, and those travel to every machine like the
//! orders of people.

use crate::ai::{Asleep, Brain, Computer, Lasting, Seat, Thought, find, get, issuer, stand_in};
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
    /// Of a savegame, until they sit down.
    lasting: BTreeMap<u8, Lasting>,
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

/// What every version finds in a savegame of any other ([`Brain::lasting`]): as JSON behind
/// everything else, then its length in four bytes, then [`SIGN`].
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Durable {
    version: u32,
    players: BTreeMap<u8, Lasting>,
}

const SIGN: &[u8] = b"wuselnotes";
/// A later one may only add to it, or it has to be read in both ways.
const DURABLE: u32 = 1;

/// Somebody who sits down now, with what a savegame has of them.
struct New {
    player: u8,
    computer: Computer,
    memory: Option<Vec<u8>>,
    lasting: Option<Lasting>,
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
                new.push(New { player, computer: computer.clone(), memory, lasting: self.lasting.remove(&player), brain: None });
            }
        }
        if new.is_empty() {
            return;
        }
        let of_match = *self.kept.seed.get_or_insert_with(|| m.state_hash());
        pool::each(&mut new, |_, n| {
            let mut brain = n.begin(of_match, m);
            n.lasting.iter().for_each(|l| brain.recall(l));
            n.brain = Some(brain);
        });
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
        let mut bytes = bincode::serialize(&(env!("CARGO_PKG_VERSION"), kept)).unwrap_or_default();
        let mut players = self.lasting.clone();
        players.extend(self.seats.iter().filter_map(|(&player, (_, brain))| Some((player, brain.lasting()?))));
        if !players.is_empty() {
            let notes = serde_json::to_vec(&Durable { version: DURABLE, players }).unwrap_or_default();
            let length = u32::try_from(notes.len()).unwrap_or(0).to_le_bytes();
            bytes.extend(notes.into_iter().chain(length).chain(SIGN.iter().copied()));
        }
        bytes
    }

    /// The crew of a savegame. A damaged one begins without memories, and so does that of another
    /// version: what a computer player notes down may have changed. It looks at the map and goes on.
    /// Only what is made to last ([`Brain::lasting`]) is there again.
    pub fn from_bytes(b: &[u8]) -> Crew {
        let lasting = durable(b).filter(|d| d.version == DURABLE).unwrap_or_default().players;
        // (from the slice at once: a damaged length is seen before there is room for it)
        let version = bincode::deserialize::<String>(b).unwrap_or_default();
        let rest = b.get(size_of::<u64>() + version.len()..).filter(|_| version == env!("CARGO_PKG_VERSION"));
        let kept = rest.and_then(|b| bincode::deserialize(b).ok()).unwrap_or_default();
        Crew { kept, lasting, ..Crew::default() }
    }
}

fn durable(b: &[u8]) -> Option<Durable> {
    let (b, length) = b.strip_suffix(SIGN)?.split_last_chunk()?;
    let notes = b.len().checked_sub(u32::from_le_bytes(*length) as usize)?;
    serde_json::from_slice(&b[notes..]).ok()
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
