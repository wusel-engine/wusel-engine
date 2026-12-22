// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Goods outside of stores: on the way, at a flag, or picked out for someone in a
//! warehouse.

use crate::State;
use crate::arena::ObjId;
use crate::data::Good;
use crate::geometry::{Dir, Pt};
use crate::object::Kind;
use serde::{Deserialize, Serialize};

/// Where a ware goes from the node it is at.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Next {
    /// Nowhere: no goal, no way, or already there.
    None,
    Road(Dir),
    /// Aboard, from a harbour (part 2c).
    Ship,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum WareState {
    InWarehouse,
    AtFlag,
    Carried,
    WaitingForShip,
    OnShip,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Ware {
    pub good: Good,
    pub next: Next,
    pub state: WareState,
    /// The flag or building it is at, or is being carried to.
    pub location: Option<ObjId>,
    /// The building that waits for it.
    pub goal: Option<ObjId>,
    /// Harbour the next voyage leads to.
    pub next_harbor: Option<Pt>,
}

impl State {
    /// A ware leaves a store or is produced. The goal is told about it.
    pub(crate) fn new_ware(&mut self, good: Good, goal: Option<ObjId>, location: ObjId) -> ObjId {
        let player = self.node(location).player;
        let good = good.for_nation(self.players[usize::from(player)].nation);
        let pos = self.pos(location);
        let id = self.add(pos, Kind::Ware(Box::new(Ware {
            good,
            next: Next::None,
            state: WareState::InWarehouse,
            location: Some(location),
            goal,
            next_harbor: None,
        })));
        self.players[usize::from(player)].wares.push(id);
        if let Some(goal) = goal {
            self.building_takes_ware(goal, id);
        }
        id
    }

    pub(crate) fn set_ware_goal(&mut self, id: ObjId, goal: Option<ObjId>) {
        self.ware_mut(id).goal = goal;
        if let Some(goal) = goal {
            self.building_takes_ware(goal, id);
        }
    }

    /// Looks for the way again, for example at every flag and after changes of the roads.
    pub(crate) fn recalc_ware_route(&mut self, id: ObjId) {
        let ware = self.ware(id);
        let (location, goal, state) = (ware.location, ware.goal, ware.state);
        let next = match (location, goal) {
            (Some(from), Some(to)) => self.route_ware(id, from, to),
            _ => Next::None,
        };
        self.ware_mut(id).next = next;
        if next == Next::None && goal.is_some() {
            self.tell_goal_about_loss(id);
            if state == WareState::WaitingForShip {
                self.ware_mut(id).state = WareState::InWarehouse;
                self.set_ware_goal(id, location);
                if let Some(harbor) = location {
                    self.ware_leaves_ship_queue(harbor, id);
                }
            } else {
                self.route_to_warehouse(id);
            }
        } else if state == WareState::WaitingForShip && next != Next::Ship {
            self.ware_mut(id).state = WareState::InWarehouse;
            if let Some(harbor) = location {
                self.ware_leaves_ship_queue(harbor, id);
            }
        }
    }

    /// First step on the way to a goal; keeps the next harbour in the ware.
    fn route_ware(&mut self, id: ObjId, from: ObjId, to: ObjId) -> Next {
        match self.path_for_ware(from, to, None) {
            Some(path) => {
                if path.harbor.is_some() {
                    self.ware_mut(id).next_harbor = path.harbor;
                }
                path.first
            }
            None => Next::None,
        }
    }

    /// The building this ware was meant for does not exist any more.
    pub(crate) fn ware_goal_destroyed(&mut self, id: ObjId) {
        let ware = self.ware(id);
        let (state, location, goal) = (ware.state, ware.location, ware.goal);
        match (state, location) {
            // In a warehouse: whoever holds it notices that there is no goal. On a ship the
            // harbour takes care of it.
            (WareState::InWarehouse | WareState::OnShip, _) | (_, None) => self.ware_mut(id).goal = None,
            (WareState::WaitingForShip, Some(harbor)) => {
                self.cancel_ware_for_ship(harbor, id);
                let player = self.node(harbor).player;
                self.remove_ware_of(player, id);
                let ware = self.ware_mut(id);
                ware.goal = None;
                ware.location = None;
                self.events.kill.push_back(id);
            }
            (WareState::AtFlag | WareState::Carried, Some(location)) if self.is_warehouse(location) => {
                if Some(location) != goal {
                    // On the way into or out of a warehouse: it stays there.
                    self.set_ware_goal(id, Some(location));
                } else {
                    let ware = self.ware_mut(id);
                    ware.goal = None;
                    ware.next = Next::None;
                }
            }
            (WareState::AtFlag, Some(_)) => {
                let ware = self.ware_mut(id);
                ware.goal = None;
                let old = ware.next;
                self.route_to_warehouse(id);
                let new = self.ware(id).next;
                if new != old {
                    self.remove_job_in_direction(id, old);
                    if new != Next::None {
                        self.call_carrier(id);
                    }
                }
            }
            (WareState::Carried, Some(location)) => {
                self.ware_mut(id).goal = None;
                if goal != Some(location) {
                    self.route_to_warehouse(id);
                }
                // Otherwise it is being carried into the building that is gone; the carrier
                // notices it.
            }
        }
    }

    pub(crate) fn ware_waits_at_flag(&mut self, id: ObjId, flag: ObjId) {
        let ware = self.ware_mut(id);
        ware.state = WareState::AtFlag;
        ware.location = Some(flag);
    }

    pub(crate) fn ware_waits_in_warehouse(&mut self, id: ObjId, warehouse: ObjId) {
        let ware = self.ware_mut(id);
        ware.state = WareState::InWarehouse;
        ware.location = Some(warehouse);
    }

    pub(crate) fn ware_carried_to(&mut self, id: ObjId, next: ObjId) {
        let ware = self.ware_mut(id);
        ware.state = WareState::Carried;
        ware.location = Some(next);
    }

    pub(crate) fn tell_goal_about_loss(&mut self, id: ObjId) {
        if let Some(goal) = self.ware(id).goal {
            self.building_lost_ware(goal, id);
            let ware = self.ware_mut(id);
            ware.goal = None;
            ware.next = Next::None;
        }
    }

    /// The ware is gone for good. The caller destroys the object.
    pub(crate) fn lose_ware(&mut self, id: ObjId, player: u8) {
        let good = self.ware(id).good;
        self.ware_mut(id).location = None;
        self.players[usize::from(player)].change_goods(good, -1);
        self.tell_goal_about_loss(id);
        self.remove_ware_of(player, id);
    }

    /// Nobody needs to fetch the ware in this direction any more.
    pub(crate) fn remove_job_in_direction(&mut self, id: ObjId, next: Next) {
        let (Next::Road(dir), Some(location)) = (next, self.ware(id).location) else { return };
        let Some(road) = self.node(location).routes[dir as usize] else { return };
        self.ware_job_removed(road, None);
        // Do not let a warehouse send somebody out for nothing.
        let end = self.road(road).ends[1];
        if self.is_warehouse(end) {
            self.dont_fetch_ware(end);
        }
    }

    pub(crate) fn call_carrier(&mut self, id: ObjId) {
        let ware = self.ware(id);
        if let (Next::Road(dir), Some(location)) = (ware.next, ware.location)
            && let Some(road) = self.node(location).routes[dir as usize]
        {
            self.add_ware_job(road, location);
        }
    }

    /// Looks for a warehouse that takes the ware. Without one it lies where it is.
    pub(crate) fn route_to_warehouse(&mut self, id: ObjId) -> bool {
        let Some(location) = self.ware(id).location else {
            self.ware_mut(id).goal = None;
            return false;
        };
        let goal = self.find_warehouse_for_ware(id);
        self.set_ware_goal(id, goal);
        let Some(goal) = goal else {
            self.ware_mut(id).next = Next::None;
            return false;
        };
        if self.ware(id).state != WareState::Carried {
            let next = if location == goal { Next::None } else { self.route_ware(id, location, goal) };
            self.ware_mut(id).next = next;
        }
        true
    }

    /// Length of the way for a ware lying at a flag, `None` if it is somewhere else or
    /// cannot get there.
    pub(crate) fn distance_for_lost_ware(&mut self, id: ObjId, goal: ObjId) -> Option<u32> {
        if self.ware(id).state != WareState::AtFlag {
            return None;
        }
        self.way_for_lost_ware(id, goal).map(|(length, _)| length)
    }

    fn way_for_lost_ware(&mut self, id: ObjId, goal: ObjId) -> Option<(u32, Next)> {
        let location = self.ware(id).location?;
        let path = self.path_for_ware(location, goal, None)?;
        // A ware in front of its goal cannot go straight in, nobody would carry it; it
        // makes a detour to the next flag and back.
        if path.first == Next::Road(Dir::NW) && self.flag_of(goal) == location {
            let mut others = Dir::ALL.into_iter().filter(|&d| d != Dir::NW);
            return others
                .find(|&d| self.node(location).routes[d as usize].is_some())
                .map(|d| (1, Next::Road(d)));
        }
        Some((path.length, path.first))
    }

    /// Sends a ware without goal to a building.
    pub(crate) fn redirect_lost_ware(&mut self, id: ObjId, goal: ObjId) {
        if let Some((_, next)) = self.way_for_lost_ware(id, goal) {
            self.ware_mut(id).next = next;
            self.set_ware_goal(id, Some(goal));
            self.call_carrier(id);
        }
    }

    /// Can the ware still reach its goal?
    pub(crate) fn has_route_to_goal(&mut self, id: ObjId) -> bool {
        let ware = self.ware(id);
        let (Some(location), Some(goal)) = (ware.location, ware.goal) else { return false };
        location == goal || self.path_for_ware(location, goal, None).is_some()
    }

    pub(crate) fn remove_ware_of(&mut self, player: u8, id: ObjId) {
        self.players[usize::from(player)].wares.retain(|&w| w != id);
    }
}
