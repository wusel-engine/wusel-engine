// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Soldiers outside a warehouse. **Part 2b fills this in**, with attackers, defenders and
//! fights next to this file. Until then no building orders any.

use super::Role;
use crate::State;
use crate::arena::ObjId;
use crate::data::Job;
use crate::geometry::Pt;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Soldier {
    /// The military building he belongs to.
    pub home: Option<ObjId>,
}

impl Soldier {
    /// Those on a mission see [`SIGHT_SOLDIER`](crate::data::SIGHT_SOLDIER) far.
    pub fn sight(&self) -> u32 {
        0
    }
}

impl State {
    /// A soldier on the way to a military building, who will stay there.
    pub(crate) fn new_soldier(&mut self, job: Job, pos: Pt, player: u8, building: ObjId) -> ObjId {
        self.new_figure(job, pos, player, Some(building), Role::Soldier(Soldier { home: Some(building) }))
    }

    /// Moves in.
    pub(super) fn soldier_goal_reached(&mut self, id: ObjId) {
        if let Some(building) = self.building_at(self.pos(id)) {
            self.soldier_moves_in(building, id);
        }
    }

    pub(super) fn soldier_walked(&mut self, _id: ObjId) {}

    pub(super) fn soldier_event(&mut self, _id: ObjId, _event: u32) {}

    /// He does not get to his building: it has to order another one.
    pub(super) fn soldier_abrogate(&mut self, id: ObjId) {
        if let Role::Soldier(soldier) = &mut self.fig_mut(id).role
            && let Some(building) = soldier.home.take()
        {
            self.soldier_does_not_come(building, id);
        }
    }

    /// Is there a fight on the node, or does an attacker wait there, so that people on
    /// roads have to stop? See [`State::node_available`].
    pub(crate) fn fight_blocks(&self, _p: Pt) -> bool {
        false
    }
}
