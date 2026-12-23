// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! The queue at the door, and the soldiers of warehouses and military buildings.
//!
//! People who leave a building do so one after the other. Until his turn comes a figure in
//! the queue exists, but is not on the map.

use crate::State;
use crate::arena::ObjId;
use crate::event::Timer;
use crate::figures::Phase;
use crate::geometry::Dir;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

/// Event number of the queue, the same in all buildings that have one.
pub const LEAVE: u32 = 0;
const LEAVE_WAIT: u32 = 20;
const LEAVE_WAIT_MORE: u32 = 10;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Garrison {
    pub leaving: VecDeque<ObjId>,
    pub(crate) timer: Option<Timer>,
    /// The queue is moving.
    pub(crate) going_out: bool,
    /// Own soldiers outside.
    pub on_mission: Vec<ObjId>,
    /// Attackers who have this building as their goal.
    pub attackers: Vec<ObjId>,
    /// Defenders from other buildings who fight them.
    pub helpers: Vec<ObjId>,
    /// The one who fights at the flag.
    pub defender: Option<ObjId>,
}

impl State {
    pub(crate) fn schedule_leaving(&mut self, building: ObjId) {
        if !self.building(building).garrison.going_out {
            self.next_leaving(building);
            self.building_mut(building).garrison.going_out = true;
        }
    }

    /// The next one after a moment.
    pub(crate) fn next_leaving(&mut self, building: ObjId) {
        let wait = self.leave_wait();
        let timer = self.events.add(building, wait, LEAVE);
        self.building_mut(building).garrison.timer = Some(timer);
    }

    /// Frames until the next one of a queue at a door.
    pub(crate) fn leave_wait(&mut self) -> u32 {
        LEAVE_WAIT + self.rng.rand(LEAVE_WAIT_MORE)
    }

    /// Puts somebody at the end of the queue.
    pub(crate) fn leave_building(&mut self, building: ObjId, figure: ObjId) {
        self.schedule_leaving(building);
        self.building_mut(building).garrison.leaving.push_back(figure);
    }

    /// Lets the first of the queue out.
    pub(crate) fn first_leaves(&mut self, building: ObjId) -> Option<ObjId> {
        let id = self.building_mut(building).garrison.leaving.pop_front()?;
        let pos = self.pos(building);
        self.world.add_figure(pos, id);
        if self.fig(id).walks_on_road() {
            let road = self.node(building).routes[Dir::SE as usize];
            let figure = self.fig_mut(id);
            figure.road = road;
            figure.road_pos = 0;
            figure.road_back = true;
        }
        self.act_at_first(id);
        Some(id)
    }

    /// The building is gone: all soldiers who have to do with it are told, everybody inside
    /// stands in the open, and neighbours of other players look again for enemies near them.
    pub(crate) fn end_garrison(&mut self, building: ObjId) {
        for soldier in std::mem::take(&mut self.building_mut(building).garrison.on_mission) {
            self.soldier_lost_home(soldier);
        }
        for attacker in std::mem::take(&mut self.building_mut(building).garrison.attackers) {
            self.attacker_lost_goal(attacker);
        }
        for helper in std::mem::take(&mut self.building_mut(building).garrison.helpers) {
            self.helper_lost_goal(helper);
        }
        if let Some(defender) = self.building_mut(building).garrison.defender.take() {
            self.soldier_lost_home(defender);
        }
        let garrison = &mut self.building_mut(building).garrison;
        let mut timer = garrison.timer.take();
        garrison.going_out = false;
        let leaving = std::mem::take(&mut garrison.leaving);
        self.events.remove(&mut timer);
        let pos = self.pos(building);
        for figure in leaving {
            self.world.add_figure(pos, figure);
            if self.fig(figure).phase == Phase::Job && self.mission(figure).is_some() {
                self.soldier_lost_home_at_door(figure);
                continue;
            }
            self.abrogate(figure);
            self.start_wandering(figure, None);
            let dir = Dir::from_index(self.rng.rand(6));
            self.start_walking(figure, dir);
        }
        let player = self.node(building).player;
        for other in self.world.military_near(pos, 3) {
            if self.node(other).player != player && self.building(other).typ.is_military() {
                self.look_for_enemies_except(other, Some(building));
            }
        }
    }
}
