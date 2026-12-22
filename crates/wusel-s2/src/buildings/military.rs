// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Military buildings. **Part 2b fills this in.**
//!
//! They can be built, but nobody orders soldiers yet, so they stay empty and hold no land.
//! Where the rest comes in:
//!
//! * [`State::regulate_troops`] orders soldiers with [`State::order_troops`] and sends
//!   surplus ones home; it is called whenever roads, soldiers or settings change.
//! * [`State::soldier_moves_in`]: the first one ends `never_occupied`, then
//!   `world.add_military` and `recalc_territory(id, Reason::Built)` give the building its
//!   land.
//! * Attackers, defenders and fights get their own files next to
//!   [`figures::soldier`](crate::figures::soldier); [`Garrison`](super::Garrison) has the
//!   lists they need, `fight_blocks` stops people on roads.

use super::What;
use crate::State;
use crate::arena::ObjId;
use crate::commands::{Command, Refused};
use serde::{Deserialize, Serialize};

/// How near the enemy is. The nearer, the more soldiers move in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Default, Serialize, Deserialize)]
pub enum Border {
    #[default]
    Far,
    Mid,
    /// Not near an enemy, but at a sea with harbours of others.
    Harbor,
    Near,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Military {
    pub never_occupied: bool,
    pub border: Border,
    /// Soldiers inside, the weakest first.
    pub troops: Vec<ObjId>,
    /// Soldiers on their way.
    pub ordered: Vec<ObjId>,
}

impl Default for Military {
    fn default() -> Self {
        Self { never_occupied: true, border: Border::Far, troops: Vec::new(), ordered: Vec::new() }
    }
}

impl Military {
    pub fn is_near_border(&self) -> bool {
        self.border == Border::Near
    }
}

impl State {
    #[track_caller]
    pub fn military(&self, id: ObjId) -> &Military {
        match &self.building(id).what {
            What::Military(military) => military,
            _ => panic!("{id:?} is not a military building"),
        }
    }

    #[track_caller]
    pub(crate) fn military_mut(&mut self, id: ObjId) -> &mut Military {
        match &mut self.building_mut(id).what {
            What::Military(military) => military,
            _ => panic!("{id:?} is not a military building"),
        }
    }

    pub(super) fn military_built(&mut self, id: ObjId) {
        // Open until somebody comes.
        self.open_door(id);
    }

    pub(super) fn end_military(&mut self, id: ObjId) {
        self.end_garrison(id);
    }

    pub(super) fn military_event(&mut self, _id: ObjId, _event: u32) {}

    /// Orders soldiers or sends some home, so that the number is right.
    pub(crate) fn regulate_troops(&mut self, _id: ObjId) {}

    /// Orders coins (and armour) if there is somebody to promote.
    pub(crate) fn search_coins(&mut self, _id: ObjId) {}

    /// Works out `border` anew after enemy buildings nearby have come or gone.
    pub(crate) fn look_for_enemies(&mut self, _id: ObjId) {}

    /// How much the building wants a coin, 0 for not at all; the length of the way is
    /// subtracted.
    pub(crate) fn coin_points(&self, _id: ObjId) -> u32 {
        0
    }

    pub(crate) fn armor_points(&self, _id: ObjId) -> u32 {
        0
    }

    pub(super) fn military_takes_ware(&mut self, _id: ObjId, _ware: ObjId) {}

    pub(super) fn military_lost_ware(&mut self, _id: ObjId, _ware: ObjId) {}

    pub(super) fn military_gets_ware(&mut self, id: ObjId, ware: ObjId) {
        let (player, good) = (self.node(id).player, self.ware(ware).good);
        self.player_mut(player).change_goods(good, -1);
        self.remove_ware_of(player, ware);
    }

    /// An ordered soldier has arrived.
    pub(crate) fn soldier_moves_in(&mut self, id: ObjId, soldier: ObjId) {
        let military = self.military_mut(id);
        military.ordered.retain(|&s| s != soldier);
        military.troops.push(soldier);
        self.world.remove_figure(self.pos(soldier), soldier);
    }

    /// An ordered soldier turns back.
    pub(crate) fn soldier_does_not_come(&mut self, id: ObjId, soldier: ObjId) {
        self.military_mut(id).ordered.retain(|&s| s != soldier);
    }

    /// Somebody inside can fight although the way to the flag is blocked; he gets out first.
    pub(super) fn defender_goes_first(&mut self, _id: ObjId) -> bool {
        false
    }

    /// Attacks, coins, armour and troop limits. The place lies on the map, nothing else is
    /// checked yet.
    pub(crate) fn military_command(&mut self, _player: u8, _command: &Command) -> Result<(), Refused> {
        Err(Refused::NotYet)
    }

    /// The options `demolition_ban` can forbid to pull down a military building.
    pub fn may_be_demolished(&self, _id: ObjId) -> bool {
        true
    }
}
