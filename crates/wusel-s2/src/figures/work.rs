// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! What people do in their buildings. **Part 2a fills this in.**
//!
//! [`worker`](super::worker) does everything around it and calls the functions here. The
//! course of the work by [`WorkState`]:
//!
//! * Craftsmen: `Pause` (event) → `Working` ([`State::consume_goods`], `usual_mut(b).working
//!   = true`, event after `job.info().work`) → `Rest` (`wait2`) → set `worker.ware`, then
//!   `start_walking(SE)` and `CarryOut`; without a product `try_to_work`.
//! * Those who go out: `Pause` → `ToWorkplace` (`way_on_foot`, one step per
//!   [`State::work_walked`]) → `Working` → `Return` → at the flag
//!   [`State::worker_puts_ware_down`].
//!
//! Until then everybody comes to his building and waits there.

use super::worker::WorkState;
use crate::State;
use crate::arena::ObjId;
use crate::commands::{Command, Refused};

impl State {
    /// He has just come to the building for the first time (lookout tower: now it sees).
    pub(super) fn work_begins(&mut self, _id: ObjId) {}

    /// Are the goods there? The catapult, the hunter and the like have their own conditions.
    pub(super) fn work_goods_available(&self, _id: ObjId, building: ObjId) -> bool {
        self.goods_available(building)
    }

    /// The time he was waiting for is up; by `worker(id).state` and `fig(id).job`.
    pub(super) fn work_event(&mut self, id: ObjId, _event: u32) {
        self.walk_mut(id).timer = None;
        self.worker_mut(id).state = WorkState::WaitForGoods;
        if let Some(building) = self.worker(id).building {
            self.usual_starts_idling(building);
        }
    }

    /// He has made a step outside, in a state only the work knows.
    pub(super) fn work_walked(&mut self, _id: ObjId) {}

    /// The building is destroyed while he works: gives back reserved nodes, trees, fields.
    pub(super) fn work_aborted(&mut self, _id: ObjId) {}

    /// The commands for shipyards and temples; the building is the player's own.
    pub(crate) fn production_command(&mut self, _player: u8, _command: &Command) -> Result<(), Refused> {
        Err(Refused::NotYet)
    }

    /// The priorities or orders for tools are new: metalworks that rest look again.
    pub(crate) fn tools_changed(&mut self, _player: u8) {}

    /// The animal a hunter or skinner was after is gone (called for its `hunter`).
    pub(crate) fn animal_lost(&mut self, _id: ObjId) {}
}
