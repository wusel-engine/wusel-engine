// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Geologist and scout, who work around a flag. **Part 2a fills this in**; until then they
//! come to the flag and go home again.

use super::{Phase, Role};
use crate::State;
use crate::arena::ObjId;
use crate::data::{Job, SIGHT_SCOUT};
use crate::geometry::Pt;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FlagWorker {
    /// Where he was sent. `None` on the way home.
    pub flag: Option<ObjId>,
}

impl FlagWorker {
    /// Scouts see something from the moment they leave the warehouse.
    pub fn sight(&self, job: Job) -> u32 {
        if job == Job::Scout { SIGHT_SCOUT } else { 0 }
    }
}

impl State {
    pub(crate) fn new_flag_worker(&mut self, job: Job, pos: Pt, player: u8, flag: ObjId) -> ObjId {
        let id = self.new_figure(job, pos, player, Some(flag), Role::FlagWorker(FlagWorker { flag: Some(flag) }));
        self.player_mut(player).flag_workers.push(id);
        id
    }

    /// Goes home from a flag without having come by road.
    pub(crate) fn go_home_from_flag(&mut self, id: ObjId, flag: ObjId) {
        let figure = self.fig(id);
        let (player, job) = (figure.player, figure.job);
        self.fig_mut(id).road = None;
        self.fig_mut(id).road_pos = 0;
        match self.find_home(player, flag, job) {
            Some(home) => {
                self.go_home(id, Some(home));
                self.walk_to_goal(id);
            }
            None => {
                self.start_wandering(id, None);
                self.wander(id);
            }
        }
    }

    /// The flag he works at.
    pub fn flag_of_worker(&self, id: ObjId) -> Option<ObjId> {
        match &self.fig(id).role {
            Role::FlagWorker(worker) => worker.flag,
            _ => None,
        }
    }

    pub(super) fn flag_worker_goal_reached(&mut self, id: ObjId) {
        let Some(flag) = self.flag_worker_leaves(id) else { return };
        self.go_home_from_flag(id, flag);
    }

    pub(super) fn flag_worker_walked(&mut self, _id: ObjId) {}

    pub(super) fn flag_worker_event(&mut self, _id: ObjId, _event: u32) {}

    pub(super) fn flag_worker_abrogate(&mut self, id: ObjId) {
        self.flag_worker_leaves(id);
    }

    /// Takes him off the player's list of people working at flags.
    fn flag_worker_leaves(&mut self, id: ObjId) -> Option<ObjId> {
        let figure = self.fig_mut(id);
        let player = figure.player;
        let Role::FlagWorker(worker) = &mut figure.role else { return None };
        let flag = worker.flag.take();
        self.player_mut(player).flag_workers.retain(|&w| w != id);
        flag
    }

    /// His flag was torn down. The caller takes him off the list.
    pub(crate) fn flag_worker_lost_flag(&mut self, id: ObjId) {
        let figure = self.fig_mut(id);
        if let Role::FlagWorker(worker) = &mut figure.role {
            worker.flag = None;
        }
        if figure.phase == Phase::ToGoal {
            self.go_home(id, None);
        } else {
            self.start_wandering(id, None);
        }
    }
}
