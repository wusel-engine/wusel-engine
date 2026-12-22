// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! A helper who brings a ware from a warehouse to its flag, or fetches one from there.
//! Warehouses do not count him as one of their people.

use super::Role;
use crate::State;
use crate::arena::ObjId;
use crate::data::Job;
use crate::geometry::Dir;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct WarehouseWorker {
    pub ware: Option<ObjId>,
    /// He went out to fetch something.
    pub fetch: bool,
    /// Only for the looks.
    pub fat: bool,
}

impl State {
    pub(crate) fn new_warehouse_worker(&mut self, warehouse: ObjId, ware: Option<ObjId>, fetch: bool) -> ObjId {
        let (pos, player, flag) = (self.pos(warehouse), self.node(warehouse).player, self.flag_of(warehouse));
        let fat = self.rng.rand(2) != 0;
        let role = Role::WarehouseWorker(WarehouseWorker { ware, fetch, fat });
        let id = self.new_figure(Job::Helper, pos, player, Some(flag), role);
        self.player_mut(player).change_people(Job::Helper, 1);
        let road = self.node(flag).routes[Dir::NW as usize];
        let figure = self.fig_mut(id);
        figure.road = road;
        figure.road_back = true;
        id
    }

    fn warehouse_worker_mut(&mut self, id: ObjId) -> Option<&mut WarehouseWorker> {
        match &mut self.fig_mut(id).role {
            Role::WarehouseWorker(worker) => Some(worker),
            _ => None,
        }
    }

    pub(super) fn warehouse_worker_at_flag(&mut self, id: ObjId) {
        let Some(worker) = self.warehouse_worker_mut(id) else { return };
        let (ware, fetch) = (worker.ware, worker.fetch);
        let pos = self.pos(id);
        let warehouse = self.warehouse_at(self.world.next(pos, Dir::NW));
        let (Some(warehouse), Some(flag)) = (warehouse, self.flag_at(pos)) else {
            debug_assert!(false, "warehouse or flag is missing");
            self.start_wandering(id, None);
            return self.wander(id);
        };
        if fetch {
            let ware = self.take_ware_from_flag(flag, Dir::NW, false, Some(id));
            if let Some(ware) = ware {
                self.ware_carried_to(ware, warehouse);
            }
            if let Some(worker) = self.warehouse_worker_mut(id) {
                worker.ware = ware;
            }
        } else if let Some(ware) = ware {
            let goal = self.ware(ware).goal;
            if self.flag_has_space(flag) && goal.is_some_and(|g| g != warehouse) {
                if let Some(worker) = self.warehouse_worker_mut(id) {
                    worker.ware = None;
                }
                self.ware_waits_at_flag(ware, flag);
                self.recalc_ware_route(ware);
                self.add_ware_to_flag(flag, ware);
            } else {
                // Back again with it.
                self.ware_carried_to(ware, warehouse);
            }
        }
        self.start_walking(id, Dir::NW);
        let road = self.node(warehouse).routes[Dir::SE as usize];
        let figure = self.fig_mut(id);
        figure.road = road;
        figure.road_pos = 0;
        figure.road_back = false;
    }

    /// Inside again.
    pub(super) fn warehouse_worker_walked(&mut self, id: ObjId) {
        let Some(worker) = self.warehouse_worker_mut(id) else { return };
        let fetch = worker.fetch;
        if let Some(ware) = worker.ware {
            match self.warehouse_at(self.pos(id)) {
                Some(warehouse) => {
                    worker_drops(self.warehouse_worker_mut(id));
                    let goal = self.ware(ware).goal;
                    if fetch || goal.is_none() || goal == Some(warehouse) {
                        self.building_gets_ware(warehouse, ware);
                    } else {
                        self.add_waiting_ware(warehouse, ware);
                    }
                }
                None => self.warehouse_worker_loses_ware(id),
            }
        }
        self.remove_figure(id);
        let player = self.fig(id).player;
        self.player_mut(player).change_people(Job::Helper, -1);
    }

    pub(super) fn warehouse_worker_abrogate(&mut self, id: ObjId) {
        self.warehouse_worker_loses_ware(id);
        self.start_wandering(id, None);
    }

    pub(super) fn warehouse_worker_loses_ware(&mut self, id: ObjId) {
        let player = self.fig(id).player;
        if let Some(ware) = worker_drops(self.warehouse_worker_mut(id)) {
            self.lose_ware(ware, player);
            self.destroy(ware);
        }
    }
}

fn worker_drops(worker: Option<&mut WarehouseWorker>) -> Option<ObjId> {
    worker.and_then(|w| w.ware.take())
}
