// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Geologist and scout, who work around a flag.
//!
//! The geologist digs at fifteen places and puts up signs, then he goes back to the flag and
//! home. The scout walks to places nobody of his side sees at the moment, about ninety steps
//! in all.

use super::{Phase, Role};
use crate::State;
use crate::arena::ObjId;
use crate::data::Job;
use crate::geometry::Pt;
use crate::ground::{Ground, Resource, ResourceKind};
use crate::notes::{Message, Note, Sound};
use crate::numbers::Numbers;
use crate::object::Kind;
use crate::settings::Water;
use crate::visibility::Fog;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FlagTask {
    /// Not at the flag yet, or done with it.
    OnTheWay,
    /// Geologist: to the next place.
    ToPlace,
    Dig,
    Cheer,
    Scouting,
    /// Has finished and goes back to the flag.
    ToFlag,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FlagWorker {
    /// Where he was sent. `None` on the way home.
    pub flag: Option<ObjId>,
    pub task: FlagTask,
    /// Where the geologist digs or is going to (reserved), or where the scout wants to go.
    pub(crate) place: Option<Pt>,
    /// Geologist: places he may still go to.
    places: Vec<Pt>,
    /// Geologist: signs left. Scout: steps left.
    left: u32,
    /// Geologist: what he has found already on this trip, a bit per [`ResourceKind`].
    found: u8,
}

const CHEERING: u32 = 15;
/// Geologist: longest way to the next place, and how far from the flag they are.
const FAR: u32 = 20;
/// So much farther than usual he looks when there is nothing nearer.
const SEARCH_MORE: u32 = 5;
/// No news when there is a sign for the same this near.
const SAME_FIND: u32 = 7;
const FAR_TO_FLAG: u32 = 40;

const SCOUT_FAR: u32 = 30;

impl FlagWorker {
    /// Scouts see something from the moment they leave the warehouse.
    pub fn sight(&self, job: Job, numbers: &Numbers) -> u32 {
        if job == Job::Scout { numbers.scout_sight } else { 0 }
    }

    /// The node a geologist has reserved.
    pub(crate) fn reserves(&self) -> Option<Pt> {
        self.place.filter(|_| matches!(self.task, FlagTask::ToPlace | FlagTask::Dig | FlagTask::Cheer))
    }
}

impl State {
    pub(crate) fn new_flag_worker(&mut self, job: Job, pos: Pt, player: u8, flag: ObjId) -> ObjId {
        let role = Role::FlagWorker(FlagWorker {
            flag: Some(flag),
            task: FlagTask::OnTheWay,
            place: None,
            places: Vec::new(),
            left: 0,
            found: 0,
        });
        let id = self.new_figure(job, pos, player, Some(flag), role);
        self.player_mut(player).flag_workers.push(id);
        id
    }

    #[track_caller]
    fn flag_worker(&self, id: ObjId) -> &FlagWorker {
        match &self.fig(id).role {
            Role::FlagWorker(worker) => worker,
            _ => panic!("{id:?} does not work at a flag"),
        }
    }

    #[track_caller]
    fn flag_worker_mut(&mut self, id: ObjId) -> &mut FlagWorker {
        match &mut self.fig_mut(id).role {
            Role::FlagWorker(worker) => worker,
            _ => panic!("{id:?} does not work at a flag"),
        }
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
        if self.fig(id).job == Job::Scout {
            let least = self.numbers.scout_way;
            let way = least + self.rng.rand(least / 4);
            let scout = self.flag_worker_mut(id);
            scout.left = way;
            scout.task = FlagTask::Scouting;
            self.scout_seeks_place(id);
        } else {
            let probes = self.book(self.fig(id).player).geologist_probes;
            let geologist = self.flag_worker_mut(id);
            geologist.left = probes;
            geologist.found = 0;
            self.seek_places(id);
            self.next_place(id);
        }
    }

    pub(super) fn flag_worker_walked(&mut self, id: ObjId) {
        match self.flag_worker(id).task {
            FlagTask::ToPlace => self.walk_to_place(id),
            FlagTask::Scouting => self.scout(id),
            FlagTask::ToFlag => self.walk_to_flag(id),
            FlagTask::OnTheWay | FlagTask::Dig | FlagTask::Cheer => {}
        }
    }

    pub(super) fn flag_worker_event(&mut self, id: ObjId, _event: u32) {
        self.walk_mut(id).timer = None;
        let pos = self.pos(id);
        let mut found = self.world.land.resource(pos);
        if found.kind == ResourceKind::Fish {
            found = Resource::NOTHING;
        }
        if self.flag_worker(id).task == FlagTask::Dig && found.amount > 0 {
            self.flag_worker_mut(id).task = FlagTask::Cheer;
            let timer = self.events.add(id, CHEERING, 1);
            self.walk_mut(id).timer = Some(timer);
            return;
        }
        self.puts_up_sign(id, found);
        self.world.set_reserved(pos, false);
        self.next_place(id);
    }

    pub(super) fn flag_worker_abrogate(&mut self, id: ObjId) {
        self.flag_worker_leaves(id);
    }

    /// Takes him off the player's list of people working at flags.
    fn flag_worker_leaves(&mut self, id: ObjId) -> Option<ObjId> {
        let player = self.fig(id).player;
        let worker = self.flag_worker_mut(id);
        let flag = worker.flag.take();
        worker.done();
        self.player_mut(player).flag_workers.retain(|&w| w != id);
        flag
    }

    /// His flag was torn down. The caller takes him off the list.
    pub(crate) fn flag_worker_lost_flag(&mut self, id: ObjId) {
        let coming = self.fig(id).phase == Phase::ToGoal;
        let worker = self.flag_worker_mut(id);
        worker.flag = None;
        match worker.task {
            FlagTask::OnTheWay if coming => self.go_home(id, None),
            // He finishes the sign, or the step, and notices it then.
            FlagTask::ToPlace | FlagTask::Dig | FlagTask::Cheer => {}
            FlagTask::OnTheWay | FlagTask::Scouting | FlagTask::ToFlag => {
                worker.done();
                self.start_wandering(id, None);
            }
        }
    }

    /// Back to the flag, and home from there.
    fn walk_to_flag(&mut self, id: ObjId) {
        let Some(flag) = self.flag_worker(id).flag else { return };
        let (pos, at) = (self.pos(id), self.pos(flag));
        if pos == at {
            self.go_home_from_flag(id, flag);
            self.flag_worker_leaves(id);
        } else if let Some(way) = self.way_on_foot(pos, at, FAR_TO_FLAG, false) {
            self.start_walking(id, way[0]);
        } else {
            self.flag_worker_leaves(id);
            self.start_wandering(id, None);
            self.wander(id);
        }
    }

    // The geologist

    fn may_dig(&self, p: Pt) -> bool {
        let free = !matches!(
            self.object_at(p).map(|id| &self.get(id).kind),
            Some(Kind::Sign(..) | Kind::Flag(_) | Kind::Tree(_))
        );
        free && self.person_node(p)
    }

    fn seek_places(&mut self, id: ObjId) {
        let Some(flag) = self.flag_worker(id).flag else { return };
        let (pos, center) = (self.pos(id), self.pos(flag));
        let mut places = Vec::new();
        let radius = self.book(self.fig(id).player).geologist_radius;
        let mut most = radius + SEARCH_MORE;
        for (p, ring) in self.world.size().rings(center, most) {
            if ring > most {
                break;
            }
            let good = self.may_dig(p) && !self.world.reserved(p);
            if good && (p == pos || self.way_on_foot(pos, p, FAR, false).is_some()) {
                if places.is_empty() {
                    // Only two more rings from here on.
                    most = radius.min(ring + 2);
                }
                places.push(p);
            }
        }
        self.flag_worker_mut(id).places.append(&mut places);
    }

    /// Draws the next place and reserves it.
    fn draw_place(&mut self, id: ObjId) -> Option<Pt> {
        if self.flag_worker(id).left == 0 {
            return None;
        }
        let pos = self.pos(id);
        loop {
            while !self.flag_worker(id).places.is_empty() {
                let i = self.rng.rand(self.flag_worker(id).places.len() as u32) as usize;
                let p = self.flag_worker_mut(id).places.remove(i);
                let good = self.may_dig(p) && !self.world.reserved(p);
                if good && (p == pos || self.way_on_foot(pos, p, FAR, false).is_some()) {
                    self.world.set_reserved(p, true);
                    return Some(p);
                }
            }
            self.seek_places(id);
            if self.flag_worker(id).places.is_empty() {
                return None;
            }
        }
    }

    fn next_place(&mut self, id: ObjId) {
        if self.flag_worker(id).flag.is_none() {
            self.flag_worker_mut(id).done();
            self.start_wandering(id, None);
            self.wander(id);
            return;
        }
        let place = self.draw_place(id);
        let geologist = self.flag_worker_mut(id);
        geologist.place = place;
        if place.is_some() {
            geologist.task = FlagTask::ToPlace;
            geologist.left -= 1;
            self.walk_to_place(id);
        } else {
            geologist.task = FlagTask::ToFlag;
            self.walk_to_flag(id);
        }
    }

    fn walk_to_place(&mut self, id: ObjId) {
        let Some(place) = self.flag_worker(id).place else { return };
        let pos = self.pos(id);
        let good = self.flag_worker(id).flag.is_some() && self.may_dig(place);
        if good && pos == place {
            self.flag_worker_mut(id).task = FlagTask::Dig;
            let timer = self.events.add(id, self.book(self.fig(id).player).geologist_time, 1);
            self.walk_mut(id).timer = Some(timer);
            self.note(Note::Sound { at: pos, sound: Sound::Work(Job::Geologist) });
            return;
        }
        let way = if good { self.way_on_foot(pos, place, FAR, false) } else { None };
        match way {
            Some(way) => self.start_walking(id, way[0]),
            None => {
                self.world.set_reserved(place, false);
                self.next_place(id);
            }
        }
    }

    fn puts_up_sign(&mut self, id: ObjId, found: Resource) {
        let (pos, player) = (self.pos(id), self.fig(id).player);
        if !self.clear_ground(pos) {
            return;
        }
        self.destroy_at(pos);
        self.put_sign(pos, found);
        if found.amount == 0 {
            return;
        }
        self.mission_found(player, found.kind, pos);
        let bit = 1 << found.kind as u8;
        let known = |p: Pt| {
            let there = self.object_at(p).map(|id| &self.get(id).kind);
            matches!(there, Some(Kind::Sign(_, resource)) if resource.kind == found.kind)
        };
        let news = self.flag_worker(id).found & bit == 0 && !self.world.size().around(pos, SAME_FIND).any(known);
        // Water that is everywhere is no news.
        if news && !(found.kind == ResourceKind::Water && self.settings.options.water == Water::Everywhere) {
            self.message(player, Message::Found(found.kind), Some(pos));
        }
        self.flag_worker_mut(id).found |= bit;
    }

    // The scout

    fn scout(&mut self, id: ObjId) {
        let pos = self.pos(id);
        let scout = self.flag_worker_mut(id);
        scout.left -= 1;
        if scout.left == 0 {
            self.scout_turns_back(id);
            return;
        }
        match scout.place {
            Some(place) if place != pos => match self.way_on_foot(pos, place, SCOUT_FAR, false) {
                Some(way) => self.start_walking(id, way[0]),
                None => self.scout_seeks_place(id),
            },
            _ => self.scout_seeks_place(id),
        }
    }

    fn scout_turns_back(&mut self, id: ObjId) {
        let scout = self.flag_worker_mut(id);
        scout.task = FlagTask::ToFlag;
        scout.place = None;
        self.walk_to_flag(id);
    }

    fn scout_seeks_place(&mut self, id: ObjId) {
        let Some(flag) = self.flag_worker(id).flag else { return };
        let (pos, center, player) = (self.pos(id), self.pos(flag), self.fig(id).player);
        let unseen = |&p: &Pt| *self.fog_with_allies(p, player) != Fog::Visible && self.person_node(p);
        let radius = self.numbers.scout_radius;
        let mut places: Vec<Pt> = self.world.size().around(center, radius).filter(unseen).collect();
        self.rng.shuffle(&mut places);
        for p in places {
            // Not behind a mountain, from where it is a long way back.
            if self.way_on_foot(pos, p, radius * 2, false).is_some()
                && self.way_on_foot(center, p, radius + radius / 4, false).is_some()
            {
                self.flag_worker_mut(id).place = Some(p);
                self.scout(id);
                return;
            }
        }
        self.scout_turns_back(id);
    }
}

impl FlagWorker {
    fn done(&mut self) {
        self.task = FlagTask::OnTheWay;
        self.place = None;
        self.places = Vec::new();
    }
}
