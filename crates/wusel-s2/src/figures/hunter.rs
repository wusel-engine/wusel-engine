// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Hunters, and the skinners of the leather add-on: both go after an animal that moves.

use super::worker::WorkState;
use crate::State;
use crate::animals::AnimalState;
use crate::arena::ObjId;
use crate::data::{BuildingType, Good};
use crate::geometry::{Dir, Pt};
use crate::object::Kind;

/// How long the way to an animal may be.
const FAR: u32 = 50;
/// A little more, the animal may have led them on.
const FAR_HOME: u32 = FAR + FAR / 4;
/// From here on the animal notices the hunter.
const NEAR: u32 = 7;
const SHOT_WAY: u32 = 6;

const SHOOTING: u32 = 16;
/// How long the hunter waits for the animal to stand still before he looks again.
const WAITING: u32 = 15;
/// Skinning what lies outside.
const CUTTING: u32 = 80;

/// Where the hunter stands to shoot, from the animal: columns and rows by [`Dir`].
const STANDS: [(i32, i32); 6] = [(-4, 0), (-2, -4), (2, -4), (4, 0), (2, 4), (-2, 4)];

impl State {
    // The hunter

    pub(super) fn hunter_event(&mut self, id: ObjId, building: ObjId) {
        match self.worker(id).state {
            WorkState::Pause => match self.choose_animal(id, Self::can_be_hunted) {
                Some(animal) => {
                    self.begin_hunt(animal, id);
                    self.follow_animal(id, building, animal, WorkState::Chasing);
                }
                None => {
                    self.nothing_to_do(building);
                    self.pause_again(id, building);
                }
            },
            WorkState::WaitingForAnimal => self.wait_for_animal(id, building),
            WorkState::Shooting => {
                if let Some(animal) = self.worker(id).task.animal {
                    self.shoot_animal(animal);
                }
                self.worker_mut(id).state = WorkState::ToCadaver;
                self.walk_to_cadaver(id, building);
            }
            WorkState::Eviscerating => {
                if let Some(animal) = self.worker_mut(id).task.animal.take() {
                    self.eviscerated(animal);
                    self.remove_carcass(animal);
                }
                self.worker_mut(id).ware = Some(Good::Meat);
                self.leaves_animal(id, building);
            }
            _ => {}
        }
    }

    pub(super) fn hunter_walked(&mut self, id: ObjId, building: ObjId) {
        match self.worker(id).state {
            WorkState::Chasing => self.chase(id, building),
            WorkState::ToShootingPlace => self.walk_to_shooting_place(id, building),
            WorkState::ToCadaver => self.walk_to_cadaver(id, building),
            WorkState::Return => self.walk_back(id, building, FAR_HOME),
            _ => {}
        }
    }

    fn chase(&mut self, id: ObjId, building: ObjId) {
        let Some(animal) = self.worker(id).task.animal else { return };
        let (pos, at) = (self.pos(id), self.pos(animal));
        let size = self.world.size();
        if size.distance(pos, at) >= NEAR {
            self.step_or_home(id, building, at, FAR);
            return;
        }
        let at = self.hunter_is_near(animal);
        let first = Dir::from_index(self.rng.rand(6));
        for dir in first.around() {
            let (dx, dy) = STANDS[dir as usize];
            let stand = size.wrap(i32::from(at.x) + dx, i32::from(at.y) + dy);
            if stand == pos || self.way_on_foot(pos, stand, SHOT_WAY, false).is_some() {
                let worker = self.worker_mut(id);
                worker.state = WorkState::ToShootingPlace;
                worker.task.place = Some(stand);
                worker.task.look = Some(dir.opposite());
                self.walk_to_shooting_place(id, building);
                return;
            }
        }
        self.leaves_animal(id, building);
    }

    fn walk_to_shooting_place(&mut self, id: ObjId, building: ObjId) {
        match self.worker(id).task.place {
            Some(place) if place == self.pos(id) => {
                self.worker_mut(id).state = WorkState::WaitingForAnimal;
                self.wait_for_animal(id, building);
            }
            Some(place) => self.step_or_home(id, building, place, SHOT_WAY),
            None => self.leaves_animal(id, building),
        }
    }

    fn wait_for_animal(&mut self, id: ObjId, building: ObjId) {
        let animal = self.worker(id).task.animal;
        match animal.map(|animal| self.animal(animal).state) {
            Some(AnimalState::WaitingForHunter) => {
                self.worker_mut(id).state = WorkState::Shooting;
                self.set_work_timer(id, SHOOTING);
                self.note_work(id);
            }
            Some(AnimalState::LastSteps) => self.set_work_timer(id, WAITING),
            // It has other plans.
            _ => self.leaves_animal(id, building),
        }
    }

    fn walk_to_cadaver(&mut self, id: ObjId, building: ObjId) {
        let Some(animal) = self.worker(id).task.animal else { return };
        let at = self.pos(animal);
        if at == self.pos(id) {
            self.worker_mut(id).state = WorkState::Eviscerating;
            self.set_work_timer(id, self.numbers.house(BuildingType::Hunter).time);
        } else {
            self.step_or_home(id, building, at, SHOT_WAY);
        }
    }

    // The skinner

    /// He works like a craftsman while there are pigs in the house. Without them he looks for
    /// what hunters have left.
    pub(super) fn skinner_event(&mut self, id: ObjId, building: ObjId) {
        match self.worker(id).state {
            WorkState::Pause if self.usual(building).stopped => self.pause_again(id, building),
            WorkState::Pause if !self.goods_available(building) => {
                match self.choose_animal(id, Self::can_be_skinned) {
                    Some(animal) => {
                        self.set_skinner(animal, Some(id));
                        self.follow_animal(id, building, animal, WorkState::ToCarcass);
                    }
                    None => self.pause_again(id, building),
                }
            }
            WorkState::Skinning => {
                if let Some(animal) = self.worker_mut(id).task.animal.take() {
                    self.skinned(animal);
                    self.remove_carcass(animal);
                }
                self.worker_mut(id).ware = Some(Good::Skins);
                self.leaves_animal(id, building);
            }
            _ => self.craft_event(id, building),
        }
    }

    pub(super) fn skinner_walked(&mut self, id: ObjId, building: ObjId) {
        match self.worker(id).state {
            WorkState::ToCarcass => {
                let Some(animal) = self.worker(id).task.animal else { return };
                let at = self.pos(animal);
                if at == self.pos(id) {
                    self.worker_mut(id).state = WorkState::Skinning;
                    self.set_work_timer(id, CUTTING);
                    self.note_work(id);
                } else {
                    self.step_or_home(id, building, at, FAR);
                }
            }
            WorkState::Return => self.walk_back(id, building, FAR_HOME),
            _ => {}
        }
    }

    // Both

    /// One of the animals around that will do and can be reached.
    fn choose_animal(&mut self, id: ObjId, will_do: fn(&Self, ObjId) -> bool) -> Option<ObjId> {
        let pos = self.pos(id);
        let radius = self.worker(id).building.map_or(0, |b| self.numbers.house(self.building(b).typ).radius);
        let mut found: Vec<ObjId> = self.animals_near(pos, radius, will_do).collect();
        found.retain(|&animal| {
            let p = self.pos(animal);
            p == pos || self.way_on_foot(pos, p, FAR, false).is_some()
        });
        if found.is_empty() { None } else { Some(found[self.rng.rand(found.len() as u32) as usize]) }
    }

    pub(super) fn animals_near(
        &self,
        at: Pt,
        radius: u32,
        will_do: fn(&Self, ObjId) -> bool,
    ) -> impl Iterator<Item = ObjId> + '_ {
        let nodes = std::iter::once(at).chain(self.world.size().around(at, radius));
        // Only the first on each node is looked at.
        let first = |p| self.world.figures(p).iter().find(|&&f| matches!(self.get(f).kind, Kind::Animal(_)));
        nodes.filter_map(first).copied().filter(move |&animal| will_do(self, animal))
    }

    fn follow_animal(&mut self, id: ObjId, building: ObjId, animal: ObjId, state: WorkState) {
        let worker = self.worker_mut(id);
        worker.state = state;
        worker.task.animal = Some(animal);
        self.usual_mut(building).working = true;
        self.pause_begins(id, building);
        self.start_walking(id, Dir::SE);
        self.usual_stops_idling(building);
    }

    fn step_or_home(&mut self, id: ObjId, building: ObjId, to: Pt, far: u32) {
        match self.way_on_foot(self.pos(id), to, far, false) {
            Some(way) => self.start_walking(id, way[0]),
            None => self.leaves_animal(id, building),
        }
    }

    /// Goes home, with or without something.
    fn leaves_animal(&mut self, id: ObjId, building: ObjId) {
        self.leave_animal(id);
        self.worker_mut(id).state = WorkState::Return;
        // In the middle of a step he goes on to the next node first.
        if !self.walk(id).moving {
            self.walk_back(id, building, FAR_HOME);
        }
    }

    /// The animal is free again.
    pub(super) fn leave_animal(&mut self, id: ObjId) {
        let task = &mut self.worker_mut(id).task;
        task.place = None;
        if let Some(animal) = task.animal.take() {
            if self.animal(animal).hunter == Some(id) {
                self.stop_hunt(animal);
            } else {
                self.set_skinner(animal, None);
            }
        }
    }

    /// The animal a hunter or skinner was after is gone.
    pub(crate) fn animal_lost(&mut self, id: ObjId) {
        let worker = self.worker_mut(id);
        worker.task.animal = None;
        let Some(building) = worker.building else { return };
        if !self.walk(id).moving {
            self.stop_walk_timer(id);
        }
        self.leaves_animal(id, building);
    }
}
