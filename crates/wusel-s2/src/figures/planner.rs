// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! The planner: levels the ground around a building site before the builder comes.

use super::Role;
use crate::State;
use crate::arena::ObjId;
use crate::data::Job;
use crate::geometry::{Dir, Pt};
use crate::notes::{Note, Sound};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlannerState {
    /// Has not come to the site yet, or has left it.
    OnTheWay,
    Walking,
    /// The time is in the figure's `walk.timer`.
    Digging,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Planner {
    pub state: PlannerState,
    pub site: Option<ObjId>,
    clockwise: bool,
}

impl Planner {
    pub(super) fn stops(&mut self) -> Option<ObjId> {
        self.state = PlannerState::OnTheWay;
        self.site.take()
    }
}

impl State {
    pub(crate) fn new_planner(&mut self, pos: Pt, player: u8, site: ObjId) -> ObjId {
        let role = Role::Planner(Planner { state: PlannerState::OnTheWay, site: Some(site), clockwise: false });
        self.new_figure(Job::Planner, pos, player, Some(site), role)
    }

    #[track_caller]
    fn planner_mut(&mut self, id: ObjId) -> &mut Planner {
        match &mut self.fig_mut(id).role {
            Role::Planner(planner) => planner,
            _ => panic!("{id:?} is not a planner"),
        }
    }

    pub(super) fn planner_goal_reached(&mut self, id: ObjId) {
        if let Some(site) = self.planner_mut(id).site {
            let at = self.pos(site);
            let height = self.levelled_height(at);
            if height != self.world.height(at) {
                self.change_height(at, height);
            }
        }
        let clockwise = self.rng.rand(2) == 0;
        let planner = self.planner_mut(id);
        planner.state = PlannerState::Walking;
        planner.clockwise = clockwise;
        self.start_walking(id, if clockwise { Dir::SW } else { Dir::E });
    }

    pub(super) fn planner_walked(&mut self, id: ObjId) {
        let Some(site) = self.planner_mut(id).site else { return };
        if self.pos(id) == self.pos(site) {
            // Once around.
            self.site_levelled(site);
            self.planner_mut(id).stops();
            self.leaves_site(id, site);
        } else {
            let timer = self.events.add(id, self.book(self.fig(id).player).planner_time, 1);
            self.walk_mut(id).timer = Some(timer);
            self.planner_mut(id).state = PlannerState::Digging;
            self.note(Note::Sound { at: self.pos(id), sound: Sound::Shovel });
        }
    }

    pub(super) fn planner_event(&mut self, id: ObjId) {
        let planner = self.planner_mut(id);
        planner.state = PlannerState::Walking;
        let clockwise = planner.clockwise;
        if let Some(site) = planner.site {
            let height = self.world.height(self.pos(site));
            self.change_height(self.pos(id), height);
        }
        // Around the site, but not over the flag.
        let dir = match (self.walk(id).dir, clockwise) {
            (Dir::SW, true) | (Dir::E, false) => Dir::NW,
            (Dir::SE, true) => Dir::W,
            (Dir::SE, false) => Dir::NE,
            (dir, true) => dir.turn(1),
            (dir, false) => dir.turn(5),
        };
        self.start_walking(id, dir);
    }

    /// The site is gone.
    pub(super) fn planner_lost_work(&mut self, id: ObjId) {
        let planner = self.planner_mut(id);
        let state = planner.state;
        planner.stops();
        match state {
            PlannerState::OnTheWay => self.go_home(id, None),
            PlannerState::Walking => self.start_wandering(id, None),
            PlannerState::Digging => {
                self.stop_walk_timer(id);
                self.start_wandering(id, None);
                self.wander(id);
            }
        }
    }
}
