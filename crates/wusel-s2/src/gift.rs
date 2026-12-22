// SPDX-License-Identifier: GPL-3.0-or-later

//! Goods and people for nothing: what a computer player may be allowed as a cheat
//! (`wusel_match::ai::Cheat`). The match gives them on every machine alike. They appear in the
//! headquarters, or in the player's first storehouse.

use crate::State;
use crate::arena::ObjId;
use crate::data::{Good, Job};

/// What comes in turn: mostly what buildings are made of.
const GOODS: [Good; 12] = [
    Good::Boards,
    Good::Stones,
    Good::Boards,
    Good::Fish,
    Good::Stones,
    Good::Boards,
    Good::Iron,
    Good::Coal,
    Good::Bread,
    Good::Stones,
    Good::Boards,
    Good::Coins,
];

impl State {
    fn gift_place(&self, player: u8) -> Option<ObjId> {
        self.players.get(usize::from(player)).filter(|p| !p.defeated)?.warehouses.first().copied()
    }

    /// `player` counts from 0, as everywhere in these rules.
    pub fn gift_goods(&mut self, player: u8, amount: u16) {
        let Some(place) = self.gift_place(player) else { return };
        // different ones at different times, the same on every machine
        let turn = (self.now() / 20) as usize;
        for (i, &good) in GOODS.iter().enumerate() {
            let count = (0..usize::from(amount)).filter(|n| (turn + n) % GOODS.len() == i).count();
            self.add_to_stock(place, &[(good, count as u32)], &[]);
        }
    }

    /// Privates.
    pub fn gift_soldiers(&mut self, player: u8, amount: u16) {
        if let Some(place) = self.gift_place(player) {
            self.add_to_stock(place, &[], &[(Job::Private, amount.into())]);
        }
    }

    pub fn gift_settlers(&mut self, player: u8, amount: u16) {
        if let Some(place) = self.gift_place(player) {
            self.add_to_stock(place, &[], &[(Job::Helper, amount.into())]);
        }
    }
}
