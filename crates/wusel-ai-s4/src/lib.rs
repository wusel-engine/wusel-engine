// SPDX-License-Identifier: GPL-3.0-or-later

//! A computer player for Settlers IV that works in departments, which talk to each other over a
//! [`board::Board`]. It sees to the town; the computer player of the rules leads the soldiers.
//!
//! | Module | |
//! |---|---|
//! | [`order`] | what a town consists of, stage by stage (for now a fixed building order) |
//! | [`architect`] | which building comes next, when and where |
//! | [`place`] | how good a place is for a building |
//! | [`plan`] | its own map: what each field is kept for |
//! | [`grove`] | the places of woodcutters and foresters |
//! | [`quarry`], [`rocks`] | how many stones there will be, and where the next stonecutter stands |
//! | [`ground`] | fields kept free, the stores for gold and below the barracks |
//! | [`fishing`] | what a fisher will bring |
//! | [`areas`] | the working areas of those who fetch something |
//! | [`watch`] | people, tools, food for the mines, the barracks |
//! | [`board`] | what they tell each other |
//! | [`view`] | what the player has, counted once for all of them |

pub mod architect;
pub mod areas;
pub mod board;
pub mod grove;
#[rustfmt::skip]
pub mod fishing;
pub mod ground;
pub mod groups;
pub mod order;
pub mod pioneers;
pub mod porters;
pub mod place;
pub mod plan;
pub mod quarry;
#[rustfmt::skip]
pub mod rocks;
pub mod view;
pub mod watch;

use serde::{Deserialize, Serialize};
use wusel_game::ai::steer::{Steer, dial};
use wusel_game::game::{Command, Game};
use wusel_match::ai::{self, About, Ai, Brain, S4_OWN, Seat};
use wusel_match::setup::Tribe;
use wusel_match::{GameId, Match, Order};

/// Ticks in a second of the match.
pub const SECOND: u32 = 14;

/// The level at which the usual computer player of Settlers IV leaves its town to this one.
const HARD: u8 = 3;
/// Until the computer player of the rules is asked again whether it leads the soldiers: over a network that takes a moment.
const ASKED: u32 = 5 * SECOND;

/// Call it once when the program starts.
pub fn register() {
    if let Some(layers) = Layers::new() {
        ai::register(layers);
    }
}

/// The usual computer player in everything but the town: `wusel_game::ai` leads the soldiers, but they get the weapons
/// and the training the town gives them.
pub struct Layers(About);

impl Layers {
    /// `None`: nobody knows the usual one of Settlers IV here.
    pub fn new() -> Option<Layers> {
        let usual = ai::get(S4_OWN)?.about().clone();
        Some(Layers(About {
            id: "layers".into(),
            name: "Layers".into(),
            author: "RobS4".into(),
            text: "Builds in the order of a good player and looks after its town in departments. It leads its soldiers like the usual one.".into(),
            // (the building order is one of the Romans)
            tribes: vec![Tribe { game: GameId::S4, number: 0 }],
            original: false,
            ..usual
        }))
    }
}

impl Ai for Layers {
    fn about(&self) -> &About {
        &self.0
    }

    fn has_tempers(&self) -> bool {
        false
    }

    fn is_like_the_usual(&self) -> bool {
        true
    }

    fn builds_for_the_usual(&self, tribe: Tribe, level: u8) -> bool {
        level == HARD && self.0.plays(tribe)
    }

    fn builds_only_on_random_maps(&self) -> bool {
        true
    }

    fn is_on_trial(&self) -> bool {
        true
    }

    fn begin(&self, seat: Seat, _: &Match, memory: Option<&[u8]>) -> Box<dyn Brain> {
        Box::new(Mind::new(seat.player, seat.level, memory))
    }
}

/// What the memory in a saved match begins with. Another number with every change to what it remembers: the memory of an
/// older version would be read as something else.
const MEMORY: u32 = 0x4c61_0002;

#[derive(Default, Serialize, Deserialize)]
struct Memory {
    board: board::Board,
    architect: architect::Architect,
    areas: areas::Areas,
    watch: watch::Watch,
    pioneers: pioneers::Pioneers,
    porters: porters::Porters,
}

impl Memory {
    /// `None`: it is none of this version.
    fn read(bytes: &[u8]) -> Option<Memory> {
        let (of, memory) = bytes.split_first_chunk()?;
        (u32::from_le_bytes(*of) == MEMORY).then(|| bincode::deserialize(memory).ok()).flatten()
    }

    fn write(&self) -> Vec<u8> {
        let mut bytes = MEMORY.to_le_bytes().to_vec();
        // (nothing at all rather than half of it)
        if bincode::serialize_into(&mut bytes, self).is_err() {
            bytes.clear();
        }
        bytes
    }
}

pub struct Mind {
    player: u8,
    level: u8,
    asked: Option<u32>,
    memory: Memory,
}

impl Mind {
    pub fn new(player: u8, level: u8, memory: Option<&[u8]>) -> Mind {
        // (without any it goes on with what can be seen in the match)
        let memory = memory.and_then(Memory::read).unwrap_or_default();
        Mind { player, level, asked: None, memory }
    }

    /// Whether the computer player of the rules leads the soldiers, and only them.
    fn is_led(&self, g: &Game) -> bool {
        g.ai_level(self.player) > 0 && g.ai.players.get(usize::from(self.player) - 1).is_some_and(|p| p.only_fights())
    }
}

impl Brain for Mind {
    fn think(&mut self, m: &Match) -> Vec<Order> {
        let Some(g) = m.s4() else { return Vec::new() };
        // (one second for each player in turn, so that not all of them think in the same tick)
        if (g.tick + u32::from(self.player)) % SECOND != 0 {
            return Vec::new();
        }
        if !self.is_led(g) {
            if self.asked.is_some_and(|t| t + ASKED > g.tick) {
                return Vec::new();
            }
            self.asked = Some(g.tick);
            let steer = Steer { dials: vec![(dial::PLAN, dial::ONLY_WAR)], ..Steer::default() };
            return vec![Command::SteerAi { player: self.player, level: self.level, steer }.into()];
        }
        let second = g.tick / SECOND;
        let v = view::View::of(g, self.player);
        let mut orders: Vec<Command> = Vec::new();
        let Memory { board, architect, areas, watch, pioneers, porters } = &mut self.memory;
        board.forget(g.tick);
        if second % 3 != 0 && !architect.opened() {
            porters.first(g, &v, &mut orders);
        }
        if second % 3 == 0 {
            watch.pioneers = architect.dig.is_some();
            watch.look(g, &v, board, &mut orders);
            pioneers.look(g, &v, architect.dig, &mut orders);
            porters.look(g, &v, &mut orders);
        } else if second % 3 == 1 || !architect.opened() && second % 6 != 2 {
            architect.next(g, &v, board, &mut orders);
        } else {
            areas.look(g, &v, architect.land(), architect.shore(), &architect.groups, board, &mut orders);
        }
        orders.into_iter().map(Order::S4).collect()
    }

    fn memory(&self) -> Vec<u8> {
        self.memory.write()
    }

    fn plans(&self, _: &Match) -> Vec<String> {
        let mut lines = vec![self.memory.architect.says()];
        lines.extend(self.memory.board.notes().map(|n| format!("{n:?}")));
        lines.extend(self.memory.architect.groups.says());
        lines
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A match saved with an older version goes on with what can be seen in it, and not with a memory read wrongly.
    #[test]
    fn only_its_own_memory_is_read() {
        let mut memory = Memory::default();
        memory.watch.pioneers = true;
        assert!(Memory::read(&memory.write()).is_some_and(|m| m.watch.pioneers));
        let older = bincode::serialize(&memory).unwrap();
        assert!(Memory::read(&older).is_none() && Memory::read(&[]).is_none());
    }
}
