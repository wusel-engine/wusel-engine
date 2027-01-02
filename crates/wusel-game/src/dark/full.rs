//! The Dark Tribe as a tribe of its own, as people and computer players have
//! it now (`Tweaks::dark_full`; [`super::play`] has the rules with towers and
//! a slave camp from before, which old matches keep).
//!
//! It knows one currency, mana. Everybody begins with one temple, and whoever
//! loses it has lost. Temple and fortress train all five of its units, each of
//! them at the same time as the others; slaves carry the mana there from the
//! mushroom farms. Only its gardeners win land: free land they turn dark is the
//! tribe's own. Its fighters pull down the towers of others and take nothing.
//! It falls to gardeners: a house stands as long as there is dark land at its
//! walls, and without a farm temple and fortress have no fire to defend
//! themselves with.
//!
//! What it costs and what it begins with is in [`crate::numbers::DarkNumbers`].

use super::{BOWMAN, DARK_GARDENER, ORDER_SLOTS, SHAMAN, SLAVE, SWORDSMAN, bt, play, set};
use crate::entity::Kind;
use crate::game::Game;

/// What temple and fortress train, by order slot.
pub const UNITS: [u16; 5] = [SWORDSMAN, BOWMAN, SHAMAN, DARK_GARDENER, SLAVE];

fn mana(n: i32) -> u32 {
    n.max(0) as u32
}

impl Game {
    /// Somebody plays the Dark Tribe here with the rules of this file.
    pub fn dark_full(&self, player: u8) -> bool {
        self.dark_player_ref(player).is_some_and(|p| p.full)
    }

    /// What the order slots of a player of the tribe stand for.
    pub fn dark_slots(&self, player: u8) -> [u16; 6] {
        if self.dark_full(player) { [UNITS[0], UNITS[1], UNITS[2], UNITS[3], UNITS[4], 0] } else { ORDER_SLOTS }
    }

    /// Mana, and the ticks until a building that makes `stype` is done with it.
    pub fn dark_unit_price(&self, player: u8, stype: u16) -> Option<(u32, u32)> {
        if !self.dark_full(player) {
            return play::unit_price(stype);
        }
        let k = UNITS.iter().position(|&u| u == stype)?;
        let n = &self.numbers().dark;
        Some((mana(n.mana[k]), mana(n.time[k]).max(1)))
    }

    /// The tribe's building `btype` makes `stype`.
    pub fn dark_makes(&self, player: u8, stype: u16, btype: u16) -> bool {
        if !self.dark_full(player) {
            return play::made_in(stype, btype);
        }
        UNITS.contains(&stype) && matches!(btype, bt::DARK_TEMPLE | bt::FORTRESS)
    }

    /// Mana a player of the tribe pays for a building.
    pub fn dark_price(&self, player: u8, btype: u16) -> u32 {
        let n = &self.numbers().dark;
        match btype {
            _ if !self.dark_full(player) => set::house(btype).map_or(0, |h| h.mana),
            bt::MUSHROOM_FARM => mana(n.farm),
            bt::KOPTER_HALL => mana(n.hall),
            bt::FORTRESS => mana(n.fortress),
            _ => 0,
        }
    }

    /// What a player of the tribe can build, in the order of the menu.
    pub fn dark_menu(&self, player: u8) -> Vec<u16> {
        if self.dark_full(player) { set::FULL_MENU.to_vec() } else { set::HOUSES.iter().map(|h| h.id).collect() }
    }

    /// He can build one of these at all: a second fortress only once the first has fallen, never a
    /// second temple.
    pub fn dark_may_build(&self, player: u8, btype: u16) -> bool {
        if !self.dark_full(player) {
            return set::HOUSES.iter().any(|h| h.id == btype);
        }
        set::FULL_MENU.contains(&btype) && (btype != bt::FORTRESS || !self.dark_has(player, bt::FORTRESS))
    }

    /// He has such a building, finished or not.
    pub fn dark_has(&self, player: u8, btype: u16) -> bool {
        self.entities.of(player).any(|e| e.alive && e.owner == player && matches!(&e.kind, Kind::Building(b) if b.btype == btype))
    }
}
