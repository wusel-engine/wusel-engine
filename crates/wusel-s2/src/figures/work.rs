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

use super::worker::{WORK, WorkState};
use crate::State;
use crate::arena::ObjId;
use crate::commands::{Command, Refused};
use crate::data::BuildingType;
use crate::notes::{Note, Sound};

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
        if let Some(building) = self.builds_ships(id) {
            self.shipwright_event(id, building);
            return;
        }
        self.worker_mut(id).state = WorkState::WaitForGoods;
        if let Some(building) = self.worker(id).building {
            self.usual_starts_idling(building);
        }
    }

    /// He has made a step outside, in a state only the work knows.
    pub(super) fn work_walked(&mut self, id: ObjId) {
        if let Some(building) = self.worker(id).building
            && self.building(building).typ == BuildingType::Shipyard
        {
            self.shipwright_walked(id, building);
        }
    }

    /// The building is destroyed while he works: gives back reserved nodes, trees, fields.
    pub(super) fn work_aborted(&mut self, id: ObjId) {
        if let Some(place) = self.worker_mut(id).task.place.take() {
            self.world.set_reserved(place, false);
        }
    }

    /// The shipyard of a shipwright who is outside, or in the mode for ships.
    fn builds_ships(&self, id: ObjId) -> Option<ObjId> {
        let building = self.worker(id).building.filter(|&b| self.building(b).typ == BuildingType::Shipyard)?;
        let outside = self.pos(id) != self.pos(building);
        let begins = self.worker(id).state == WorkState::Pause && self.usual(building).ships;
        (outside || begins).then_some(building)
    }

    /// The commands for shipyards and temples; the building is the player's own.
    pub(crate) fn production_command(&mut self, player: u8, command: &Command) -> Result<(), Refused> {
        let Command::ShipyardMode { at, ships } = command else { return Err(Refused::NotYet) };
        let id = self.own_building(player, *at)?;
        if self.building(id).typ != BuildingType::Shipyard {
            return Err(Refused::NothingThere);
        }
        self.usual_mut(id).ships = *ships;
        Ok(())
    }

    pub(super) fn set_work_timer(&mut self, id: ObjId, wait: u32) {
        let timer = self.events.add(id, wait, WORK);
        self.walk_mut(id).timer = Some(timer);
    }

    /// Nothing to do at the moment: the same pause once more.
    pub(super) fn pause_again(&mut self, id: ObjId, building: ObjId) {
        self.worker_mut(id).state = WorkState::Pause;
        self.set_work_timer(id, self.fig(id).job.info().wait1.max(1));
        self.usual_starts_idling(building);
    }

    /// One can see or hear him work from now on.
    pub(super) fn note_work(&mut self, id: ObjId) {
        self.note(Note::Sound { at: self.pos(id), sound: Sound::Work(self.fig(id).job) });
    }

    /// The next step home. At the flag he goes in, or gives up when there is no way of at most
    /// `far` steps.
    pub(super) fn walk_back(&mut self, id: ObjId, building: ObjId, far: u32) {
        let (pos, flag) = (self.pos(id), self.flag_place(building));
        if pos == flag {
            self.worker_puts_ware_down(id, building);
        } else if let Some(way) = self.way_on_foot(pos, flag, far, false) {
            self.start_walking(id, way[0]);
        } else {
            self.worker_abrogate(id);
            self.start_wandering(id, None);
            self.wander(id);
        }
    }

    /// The priorities or orders for tools are new: metalworks that rest look again.
    pub(crate) fn tools_changed(&mut self, _player: u8) {}

    /// The animal a hunter or skinner was after is gone (called for its `hunter`).
    pub(crate) fn animal_lost(&mut self, _id: ObjId) {}
}
