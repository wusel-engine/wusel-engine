// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! The builder: walks to and fro in front of the building site and hammers.

use super::Role;
use crate::State;
use crate::arena::ObjId;
use crate::data::Job;
use crate::geometry::Dir;
use crate::notes::{Note, Sound};
use crate::object::Kind;
use serde::{Deserialize, Serialize};

/// Steps of work one board or stone is good for.
pub const STEPS_PER_WARE: u8 = 8;

const WALK_WAITING: u32 = 24;
const WALK_BUILDING: u32 = 17;
const EVENT: u32 = 1;

// Where he walks, in pixels relative to the site.
const LEFT: i16 = -28;
const RIGHT: i16 = 28;
const UP: i16 = 0;
const DOWN: i16 = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BuilderState {
    /// Has not come to the site yet, or has left it.
    OnTheWay,
    /// Walks about because there is no material.
    Waiting,
    /// Walks to the next place to hammer.
    Walking,
    Hammering,
}

/// While he walks at the site he goes from `offset` to `next_offset` (pixels); the time is
/// in the figure's `walk.timer`.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Builder {
    pub state: BuilderState,
    pub site: Option<ObjId>,
    pub offset: (i16, i16),
    pub next_offset: (i16, i16),
    steps: u8,
}

impl State {
    pub(crate) fn new_builder(&mut self, pos: crate::geometry::Pt, player: u8, site: ObjId) -> ObjId {
        let role = Role::Builder(Builder {
            state: BuilderState::OnTheWay,
            site: Some(site),
            offset: (0, 0),
            next_offset: (0, 0),
            steps: 0,
        });
        self.new_figure(Job::Builder, pos, player, Some(site), role)
    }

    #[track_caller]
    fn builder(&self, id: ObjId) -> &Builder {
        match &self.fig(id).role {
            Role::Builder(builder) => builder,
            _ => panic!("{id:?} is not a builder"),
        }
    }

    #[track_caller]
    fn builder_mut(&mut self, id: ObjId) -> &mut Builder {
        match &mut self.fig_mut(id).role {
            Role::Builder(builder) => builder,
            _ => panic!("{id:?} is not a builder"),
        }
    }

    pub(crate) fn builder_goal_reached(&mut self, id: ObjId) {
        let builder = self.builder_mut(id);
        builder.state = BuilderState::Waiting;
        builder.offset = (0, 0);
        self.builder_walks(id);
    }

    /// Chooses a direction in which there is room.
    fn builder_walks(&mut self, id: ObjId) {
        let builder = self.builder(id);
        let (x, y) = builder.offset;
        let waiting = builder.state == BuilderState::Waiting;
        let (level, slant) = if waiting { (22, 14) } else { (11, 7) };
        let moves = [
            (Dir::W, -level, 0),
            (Dir::E, level, 0),
            (Dir::NW, -slant, -slant),
            (Dir::SW, -slant, slant),
            (Dir::NE, slant, -slant),
            (Dir::SE, slant, slant),
        ];
        let possible: Vec<_> = moves
            .into_iter()
            .map(|(dir, dx, dy)| (dir, x + dx, y + dy))
            .filter(|(_, x, y)| (LEFT..=RIGHT).contains(x) && (UP..=DOWN).contains(y))
            .collect();
        let (dir, x, y) = possible[self.rng.rand(possible.len() as u32) as usize];
        self.builder_mut(id).next_offset = (x, y);
        let timer = self.events.add(id, if waiting { WALK_WAITING } else { WALK_BUILDING }, EVENT);
        let walk = self.walk_mut(id);
        walk.dir = dir;
        walk.timer = Some(timer);
    }

    pub(super) fn builder_event(&mut self, id: ObjId) {
        let builder = self.builder_mut(id);
        let Some(site) = builder.site else { return };
        match builder.state {
            BuilderState::OnTheWay => {}
            BuilderState::Waiting => {
                builder.offset = builder.next_offset;
                if self.builder_takes_ware(id, site) {
                    self.builder_mut(id).state = BuilderState::Walking;
                }
                self.builder_walks(id);
            }
            BuilderState::Walking => {
                builder.offset = builder.next_offset;
                let steps = builder.steps;
                if steps > 0 {
                    builder.state = BuilderState::Hammering;
                    let timer = self.events.add(id, self.book(self.fig(id).player).builder_time, EVENT);
                    self.walk_mut(id).timer = Some(timer);
                    self.note(Note::Sound { at: self.pos(id), sound: Sound::Hammer });
                } else if self.site(site).is_complete(self.book(self.node(site).player)) {
                    let builder = self.builder_mut(id);
                    builder.state = BuilderState::OnTheWay;
                    builder.site = None;
                    self.walk_mut(id).timer = None;
                    self.site_finished(site, id);
                } else {
                    if !self.builder_takes_ware(id, site) {
                        self.builder_mut(id).state = BuilderState::Waiting;
                    }
                    self.builder_walks(id);
                }
            }
            BuilderState::Hammering => {
                builder.steps -= 1;
                builder.state = BuilderState::Walking;
                self.site_mut(site).progress += 1;
                self.builder_walks(id);
            }
        }
    }

    fn builder_takes_ware(&mut self, id: ObjId, site: ObjId) -> bool {
        let first = self.is_first(self.node(site).player);
        let numbers = if first { &self.first_numbers } else { &self.numbers };
        let taken = match self.objects.get_mut(site).map(|o| &mut o.kind) {
            Some(Kind::Site(site)) => site.use_ware(numbers),
            _ => false,
        };
        if taken {
            self.builder_mut(id).steps = STEPS_PER_WARE;
        }
        taken
    }

    /// Goes home from a site through the door.
    pub(crate) fn leaves_site(&mut self, id: ObjId, place: ObjId) {
        let road = self.node(place).routes[Dir::SE as usize];
        let figure = self.fig_mut(id);
        figure.road = road;
        figure.road_pos = 0;
        figure.road_back = true;
        self.go_home(id, None);
        self.start_walking(id, Dir::SE);
    }

    /// Builder or planner: cannot come after all.
    pub(super) fn site_worker_abrogate(&mut self, id: ObjId) {
        let site = match &mut self.fig_mut(id).role {
            Role::Builder(builder) => {
                builder.state = BuilderState::OnTheWay;
                builder.site.take()
            }
            Role::Planner(planner) => planner.stops(),
            _ => None,
        };
        if let Some(site) = site {
            self.site_lost_worker(site);
        }
    }

    /// The site is gone.
    pub(crate) fn site_worker_lost_work(&mut self, id: ObjId) {
        if let Role::Planner(_) = self.fig(id).role {
            return self.planner_lost_work(id);
        }
        let builder = self.builder_mut(id);
        builder.site = None;
        if std::mem::replace(&mut builder.state, BuilderState::OnTheWay) == BuilderState::OnTheWay {
            self.go_home(id, None);
        } else {
            self.stop_walk_timer(id);
            self.start_wandering(id, None);
            self.wander(id);
        }
    }
}
