// SPDX-License-Identifier: GPL-3.0-or-later

//! Stone in the mountains of maps that have too little of it, for the option
//! `stone_mine`. One rule for the whole map and nothing drawn by lot, so that it is
//! the same for all players and on every machine.

use crate::game::Game;
use crate::nature::RES_STONE;

/// So many stones a map shall have for every player, in heaps and below the rock.
pub const STONES: u32 = 500;
/// The kind of stone below rock, which a stone mine digs for.
const GRANITE: u8 = 5;
/// Terrain that is rock through and through.
const ROCK: u8 = 0x20;
/// What a cell gets at least, so that a miner who digs there finds something, and at most.
const AMOUNT: (u32, u32) = (4, 12);

impl Game {
    /// The stones of the map: heaps, and what is below the rock.
    pub fn stones(&self) -> u32 {
        let of = |r: u8| if r >> 4 == RES_STONE >> 4 || r >> 4 == GRANITE { u32::from(r & 15) } else { 0 };
        self.world.resource.iter().map(|r| of(*r)).sum()
    }

    /// When the map has no stone in its rock at all, or fewer than [`STONES`] for every player, all
    /// rock with nothing in it gets the same amount, as much as is missing. Before the match
    /// begins; answers how much every cell got.
    pub fn enrich_rock(&mut self, players: u32) -> u8 {
        let missing = (players * STONES).saturating_sub(self.stones());
        let w = &mut self.world;
        let has_granite = w.resource.iter().any(|r| r >> 4 == GRANITE && r & 15 > 0);
        let is_bare = |i: &usize| w.ground[*i] == ROCK && w.resource[*i] & 15 == 0;
        let bare: Vec<usize> = (0..w.cells()).filter(is_bare).collect();
        if missing == 0 && has_granite || bare.is_empty() {
            return 0;
        }
        let amount = missing.div_ceil(bare.len() as u32).clamp(AMOUNT.0, AMOUNT.1) as u8;
        for i in bare {
            w.resource[i] = GRANITE << 4 | amount;
        }
        amount
    }
}
