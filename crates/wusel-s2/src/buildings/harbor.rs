// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Harbours. **Part 2c fills this in**: ships in ships.rs next to it, expeditions,
//! exploration, attacks over sea. What attackers who came by ship do differently has its places
//! in [`attacker`](crate::figures::attacker) and [`siege`](crate::buildings::siege).
//!
//! A harbour is a warehouse that holds land. The rest of the game asks the questions below;
//! until part 2c the answer is always that there are no ships. The seas and the distances
//! between harbour places are known already ([`seas`](crate::seas)).

use crate::State;
use crate::arena::ObjId;
use crate::commands::{Command, Refused};
use crate::data::{BuildingType, Good};
use crate::geometry::Pt;
use serde::{Deserialize, Serialize};

/// What a harbour has besides a warehouse: goods and people waiting for a ship, by goal,
/// and the preparations for expeditions.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Harbor {}

impl State {
    pub fn is_harbor(&self, id: ObjId) -> bool {
        self.is_warehouse(id) && self.building(id).typ == BuildingType::HarborBuilding
    }

    /// Harbours of the same player that ships sail to from here, with the length of the way
    /// for the path finder ([`RoadFinder`](crate::path::road::RoadFinder)).
    pub(crate) fn ship_connections(&self, _harbor: ObjId) -> Vec<(ObjId, u32)> {
        Vec::new()
    }

    /// Expeditions, ships, attacks over sea and trade.
    pub(crate) fn sea_command(&mut self, _player: u8, _command: &Command) -> Result<(), Refused> {
        Err(Refused::NotYet)
    }

    /// A harbour has been finished or founded.
    pub(crate) fn harbor_built(&mut self, _harbor: ObjId) {}

    /// It is off its player's lists: ships need another goal.
    pub(crate) fn harbor_gone(&mut self, _harbor: ObjId) {}

    /// Roads have changed: is the way over the sea still the right one for those who wait
    /// for a ship?
    pub(crate) fn check_ship_routes(&mut self, _harbor: ObjId) {}

    /// Events of a harbour with other numbers than those of a warehouse.
    pub(super) fn harbor_event(&mut self, _harbor: ObjId, _event: u32) {}

    /// Goods an expedition still needs, see [`State::distribution_points`].
    pub(super) fn harbor_distribution_points(&self, _harbor: ObjId, _good: Good) -> u32 {
        0
    }

    /// An ordered ware whose way begins with a ship does not go out of the door. Returns
    /// whether it was taken over.
    pub(super) fn harbor_uses_ware(&mut self, _harbor: ObjId, _ware: ObjId, _goal: ObjId) -> bool {
        false
    }

    /// The same for people.
    pub(super) fn harbor_uses_figure(&mut self, _harbor: ObjId, _figure: ObjId, _goal: ObjId) -> bool {
        false
    }

    /// Somebody has come by road and goes on by ship. He is off the map already.
    pub(crate) fn figure_waits_for_ship(&mut self, harbor: ObjId, figure: ObjId, _next: Option<Pt>) {
        // No path leads over the sea yet. Take him in, so that nobody gets lost.
        debug_assert!(false, "ships are not there yet");
        self.fig_mut(figure).goal = None;
        self.warehouse_takes_figure(harbor, figure, true);
    }

    /// A ware does not wait for a ship any more, it stays in the harbour or goes by road.
    pub(crate) fn ware_leaves_ship_queue(&mut self, _harbor: ObjId, _ware: ObjId) {}

    /// The goal of a waiting ware is gone: back into the stock with it.
    pub(crate) fn cancel_ware_for_ship(&mut self, _harbor: ObjId, _ware: ObjId) {}
}
