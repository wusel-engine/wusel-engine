// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Wild animals. They walk about until they get stuck, then they die.

use crate::State;
use crate::arena::ObjId;
use crate::geometry::{Dir, Pt};
use crate::ground::SurfaceKind;
use crate::object::{Kind, Walk};
use crate::walking::STEP;
use crate::world::RoadLook;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Species {
    PolarBear,
    WhiteRabbit,
    GreyRabbit,
    Fox,
    Stag,
    Deer,
    Duck,
    Sheep,
}

impl Species {
    /// Frames for a step on level ground.
    fn speed(self) -> u32 {
        match self {
            Self::Duck => 50,
            Self::Sheep => 40,
            _ => 20,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum AnimalState {
    Walking,
    Resting,
    /// A hunter is near: goes to the end of the step, then waits to be shot.
    LastSteps,
    WaitingForHunter,
    Dead,
    Fading,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Animal {
    pub walk: Walk,
    pub species: Species,
    pub state: AnimalState,
    /// Steps until the next rest.
    steps: u32,
    /// The hunter and the skinner who are after it.
    pub(crate) hunter: Option<ObjId>,
    pub(crate) skinner: Option<ObjId>,
}

const RESTED: u32 = 1;
const DECAYED: u32 = 2;
const GONE: u32 = 3;

impl State {
    pub(crate) fn spawn_wild_animal(&mut self, p: Pt) {
        const WILD: [Species; 6] = [
            Species::WhiteRabbit,
            Species::GreyRabbit,
            Species::Fox,
            Species::Stag,
            Species::Deer,
            Species::Sheep,
        ];
        let species = WILD[self.rng.rand(6) as usize];
        self.spawn_animal(p, species);
    }

    pub fn spawn_animal(&mut self, p: Pt, species: Species) -> ObjId {
        let steps = 5 + self.rng.rand(15);
        let id = self.add(p, Kind::Animal(Box::new(Animal {
            walk: Walk::default(),
            species,
            state: AnimalState::Walking,
            steps,
            hunter: None,
            skinner: None,
        })));
        self.world.add_figure(p, id);
        self.animal_walk(id);
        id
    }

    #[track_caller]
    pub(crate) fn animal(&self, id: ObjId) -> &Animal {
        match &self.get(id).kind {
            Kind::Animal(animal) => animal,
            _ => panic!("{id:?} is not an animal"),
        }
    }

    pub(crate) fn animal_event(&mut self, id: ObjId, event: u32) {
        self.animal_mut(id).walk.timer = None;
        match event {
            STEP => {
                self.finish_step(id);
                self.animal_stepped(id);
            }
            RESTED => {
                self.animal_walk(id);
                let animal = self.animal_mut(id);
                if animal.state != AnimalState::Dead {
                    animal.state = AnimalState::Walking;
                }
            }
            DECAYED => {
                let timer = self.events.add(id, 30, GONE);
                let animal = self.animal_mut(id);
                animal.walk.timer = Some(timer);
                animal.state = AnimalState::Fading;
                let (hunter, skinner) = (animal.hunter.take(), animal.skinner.take());
                for worker in [hunter, skinner].into_iter().flatten() {
                    self.animal_lost(worker);
                }
            }
            _ => {
                let pos = self.pos(id);
                self.world.remove_figure(pos, id);
                self.events.kill.push_back(id);
            }
        }
    }

    fn animal_walk(&mut self, id: ObjId) {
        match self.animal_direction(id) {
            Some(dir) => {
                let speed = self.animal(id).species.speed();
                self.start_step(id, dir, speed);
            }
            None => {
                self.animal_dies(id);
                if let Some(hunter) = self.animal_mut(id).hunter.take() {
                    self.animal_lost(hunter);
                }
            }
        }
    }

    fn animal_stepped(&mut self, id: ObjId) {
        let animal = self.animal_mut(id);
        match animal.state {
            AnimalState::LastSteps => animal.state = AnimalState::WaitingForHunter,
            AnimalState::Walking => {
                animal.steps -= 1;
                if animal.steps > 0 {
                    self.animal_walk(id);
                    return;
                }
                animal.state = AnimalState::Resting;
                let steps = 5 + self.rng.rand(15);
                let rest = 50 + self.rng.rand(50);
                let timer = self.events.add(id, rest, RESTED);
                let animal = self.animal_mut(id);
                animal.steps = steps;
                animal.walk.timer = Some(timer);
            }
            _ => {}
        }
    }

    fn animal_direction(&mut self, id: ObjId) -> Option<Dir> {
        let first = Dir::from_index(self.rng.rand(6));
        let (pos, species) = (self.pos(id), self.animal(id).species);
        for dir in first.around() {
            let sides = self.world.beside(pos, dir);
            match species {
                Species::Duck => {
                    if sides.iter().all(|s| s.kind == SurfaceKind::Water) {
                        return Some(dir);
                    }
                }
                Species::PolarBear => {
                    if sides.iter().all(|s| s.kind == SurfaceKind::Snow) {
                        return Some(dir);
                    }
                }
                _ => {
                    if !sides.iter().all(|s| s.for_animals()) {
                        continue;
                    }
                    let to = self.world.next(pos, dir);
                    let free = match self.object_at(to).map(|o| &self.get(o).kind) {
                        None | Some(Kind::Tree(_) | Kind::Fading(_) | Kind::Sign(..) | Kind::Skeleton(_)) => true,
                        Some(Kind::Decoration(d)) => d.size == 0,
                        _ => false,
                    };
                    if !free || !self.world.figures(to).is_empty() {
                        continue;
                    }
                    // A road next to it makes the animal give up altogether.
                    if Dir::ALL.iter().any(|&d| self.world.road(to, d) != RoadLook::None) {
                        return None;
                    }
                    return Some(dir);
                }
            }
        }
        None
    }

    fn animal_dies(&mut self, id: ObjId) {
        // Ducks sink at once.
        let (state, wait, event) = if self.animal(id).species == Species::Duck {
            (AnimalState::Fading, 30, GONE)
        } else {
            (AnimalState::Dead, if self.settings.options.leather { 600 } else { 300 }, DECAYED)
        };
        let timer = self.events.add(id, wait, event);
        let animal = self.animal_mut(id);
        animal.state = state;
        animal.walk.timer = Some(timer);
    }

    // For the hunter and the skinner

    pub fn can_be_hunted(&self, id: ObjId) -> bool {
        let animal = self.animal(id);
        animal.species != Species::Duck
            && !matches!(animal.state, AnimalState::Dead | AnimalState::Fading)
            && animal.hunter.is_none()
    }

    pub fn can_be_skinned(&self, id: ObjId) -> bool {
        let animal = self.animal(id);
        animal.species != Species::Duck && animal.state == AnimalState::Dead && animal.skinner.is_none()
    }

    pub fn begin_hunt(&mut self, id: ObjId, hunter: ObjId) {
        self.animal_mut(id).hunter = Some(hunter);
    }

    /// The hunter is close; the animal stops at the node returned.
    pub fn hunter_is_near(&mut self, id: ObjId) -> Pt {
        let pos = self.pos(id);
        let animal = self.animal_mut(id);
        if animal.state == AnimalState::Resting {
            animal.state = AnimalState::WaitingForHunter;
            self.stop_walk_timer(id);
            pos
        } else {
            animal.state = AnimalState::LastSteps;
            let dir = animal.walk.dir;
            self.world.next(pos, dir)
        }
    }

    pub fn stop_hunt(&mut self, id: ObjId) {
        let animal = self.animal_mut(id);
        animal.hunter = None;
        match animal.state {
            AnimalState::WaitingForHunter => {
                animal.state = AnimalState::Walking;
                self.animal_walk(id);
            }
            AnimalState::LastSteps => animal.state = AnimalState::Walking,
            _ => {}
        }
    }

    /// Shot. It lies there until it decays.
    pub fn shoot_animal(&mut self, id: ObjId) {
        self.animal_dies(id);
    }

    /// The hunter has taken the meat. The caller removes the animal when nobody else needs it.
    pub fn eviscerated(&mut self, id: ObjId) {
        if self.animal(id).skinner.is_none() {
            self.stop_walk_timer(id);
        }
        self.animal_mut(id).hunter = None;
    }

    pub fn set_skinner(&mut self, id: ObjId, skinner: Option<ObjId>) {
        self.animal_mut(id).skinner = skinner;
    }

    /// Nobody needs the dead animal any more: takes it off the map.
    pub(crate) fn remove_carcass(&mut self, id: ObjId) {
        let animal = self.animal(id);
        if animal.hunter.is_none() && animal.skinner.is_none() {
            self.world.remove_figure(self.pos(id), id);
            self.destroy(id);
        }
    }

    pub fn skinned(&mut self, id: ObjId) {
        if self.animal(id).hunter.is_none() {
            self.stop_walk_timer(id);
        }
        self.animal_mut(id).skinner = None;
    }
}
