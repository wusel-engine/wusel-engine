// SPDX-License-Identifier: GPL-3.0-or-later

//! How everybody was doing in the course of the match, for the curves at its
//! end: once a minute the numbers of every player are written down. The rules
//! do not ask them.

use crate::kinds::Good;
use crate::read::Reader;
use crate::state::{State, World};
use serde::{Deserialize, Serialize};

/// Milliseconds between two samples.
pub const PERIOD: u32 = 60_000;

/// The numbers of a player at one time.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sample {
    /// Everybody except soldiers, donkeys and ships.
    pub settlers: u32,
    pub soldiers: u32,
    /// Finished ones.
    pub buildings: u32,
    /// Tiles.
    pub land: u32,
    /// Bread, meat and fish made since the start.
    pub food: u32,
    /// What the mines have dug since the start.
    pub mined: u32,
    /// Gold made since the start.
    pub gold: u32,
    /// Mana the player has.
    pub mana: u32,
    /// Soldiers who left the barracks since the start.
    pub recruits: u32,
    /// Enemies killed since the start.
    pub kills: u32,
}

/// By player; empty for those who do not play.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct History(Vec<Vec<Sample>>);

impl State {
    /// The samples of a player: number `i` is from [`PERIOD`]` * i`
    /// milliseconds after the start. The present is [`Reader::sample`].
    pub fn history(&self, player: u8) -> &[Sample] {
        self.history.0.get(player as usize).map_or(&[], Vec::as_slice)
    }
}

impl Reader<'_> {
    /// How a player is doing now.
    pub fn sample(self, player: u8) -> Sample {
        let mut all = self.samples();
        if (player as usize) < all.len() { all.swap_remove(player as usize) } else { Sample::default() }
    }

    /// Everybody at once: this looks at all movables, buildings and partitions.
    pub fn samples(self) -> Vec<Sample> {
        const FOOD: [Good; 3] = [Good::Bread, Good::Meat, Good::Fish];
        const MINED: [Good; 5] = [Good::Coal, Good::IronOre, Good::GoldOre, Good::Gems, Good::Sulfur];
        let player = |p: &crate::player::Player| {
            let made = |goods: &[Good]| goods.iter().map(|g| p.statistics.produced.get(g.index()).copied().unwrap_or(0)).sum();
            Sample {
                food: made(&FOOD),
                mined: made(&MINED),
                gold: made(&[Good::Gold]),
                mana: p.mana.amount,
                recruits: p.statistics.soldiers,
                kills: p.statistics.kills,
                ..Sample::default()
            }
        };
        let mut all: Vec<Sample> = self.s.players.iter().map(player).collect();
        for m in self.s.movables.iter() {
            let Some(s) = all.get_mut(m.player as usize) else { continue };
            if m.kind.is_soldier() {
                s.soldiers += 1;
            } else if !m.kind.is_ship() && !m.kind.is_trader() && !m.kind.is_machine() {
                s.settlers += 1;
            }
        }
        for b in self.s.buildings.iter().filter(|b| b.is_finished()) {
            if let Some(s) = all.get_mut(b.player as usize) {
                s.buildings += 1;
            }
        }
        for p in self.s.economy.partitions.iter() {
            if let Some(s) = p.player.and_then(|p| all.get_mut(p as usize)) {
                s.land += p.tiles;
            }
        }
        all
    }
}

impl World<'_> {
    /// At the beginning of every step.
    pub(crate) fn write_history(&mut self) {
        if !self.s.now.is_multiple_of(PERIOD) {
            return;
        }
        let samples = self.read().samples();
        self.s.history.0.resize(samples.len(), Vec::new());
        for ((history, sample), player) in self.s.history.0.iter_mut().zip(samples).zip(&self.s.players) {
            if player.playing {
                history.push(sample);
            }
        }
    }
}
