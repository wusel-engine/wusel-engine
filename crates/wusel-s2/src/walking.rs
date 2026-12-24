// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! One step of whatever moves: figures, animals and ships.

use crate::State;
use crate::arena::ObjId;
use crate::geometry::{Dir, Pt};
use crate::first::STEEP_STEPS;
use crate::ground::Ground;
use crate::object::{Kind, Object, Walk};
use crate::settings::Pace;

/// Event number of a step; every moving thing uses 0 for it.
pub const STEP: u32 = 0;

impl Object {
    pub fn walk(&self) -> Option<&Walk> {
        match &self.kind {
            Kind::Figure(f) => Some(&f.walk),
            Kind::Animal(a) => Some(&a.walk),
            Kind::Ship(s) => Some(&s.walk),
            _ => None,
        }
    }
}

/// Frames for a step in the original game: a height of one makes no difference, whatever is
/// steeper takes longer upwards and is quicker downwards.
pub(crate) fn on_a_hill(flat: u32, climb: i32) -> u32 {
    match climb {
        2.. => flat * 135 / 73,
        -1..=1 => flat,
        _ => (flat * 48 / 73).max(1),
    }
}

impl State {
    #[track_caller]
    pub fn walk(&self, id: ObjId) -> &Walk {
        match self.get(id).walk() {
            Some(walk) => walk,
            None => panic!("{id:?} cannot walk"),
        }
    }

    /// Starts a step that takes `length` frames on level ground, or goes on with the one
    /// that was interrupted.
    pub(crate) fn start_step(&mut self, id: ObjId, dir: Dir, length: u32) {
        if let Some((elapsed, length)) = self.walk_mut(id).paused.take() {
            let length = length.max(elapsed + 1);
            let timer = self.events.add_running(id, length, STEP, elapsed);
            let walk = self.walk_mut(id);
            walk.timer = Some(timer);
            walk.moving = true;
            return;
        }
        let pos = self.pos(id);
        let climb = i32::from(self.world.height(self.world.next(pos, dir))) - i32::from(self.world.height(pos));
        if self.world.land.steep() {
            let length = length * STEEP_STEPS[(climb.clamp(-4, 4) + 4) as usize] / STEEP_STEPS[4];
            let timer = self.events.add(id, length.max(1), STEP);
            let ascent = (climb.clamp(-3, 3) + 3) as u8;
            *self.walk_mut(id) = Walk { dir, ascent, paused: None, moving: true, timer: Some(timer) };
            return;
        }
        let flat = length;
        // Uphill takes longer, downhill only looks different.
        let (ascent, length) = match climb {
            1 => (4, length + length / 2),
            2 | 3 => (5, length * 2),
            4 | 5 => (6, length * 3),
            -1 => (2, length),
            -2 | -3 => (1, length),
            -4 | -5 => (0, length),
            _ => (3, length),
        };
        let length = match self.world_pace() {
            Pace::Roots => length,
            Pace::Original if self.through_a_door(pos, dir) => flat,
            Pace::Original => on_a_hill(flat, climb),
        };
        let timer = self.events.add(id, length, STEP);
        *self.walk_mut(id) = Walk { dir, ascent, paused: None, moving: true, timer: Some(timer) };
    }

    /// From a house to its flag or the other way.
    fn through_a_door(&self, pos: Pt, dir: Dir) -> bool {
        match dir {
            Dir::SE => self.building_at(pos).is_some(),
            Dir::NW => self.building_at(self.world.next(pos, dir)).is_some(),
            _ => false,
        }
    }

    /// The step is done: moves over to the next node.
    pub(crate) fn finish_step(&mut self, id: ObjId) {
        let from = self.pos(id);
        let walk = self.walk_mut(id);
        walk.moving = false;
        let dir = walk.dir;
        let to = self.world.next(from, dir);
        self.get_mut(id).pos = to;
        self.world.remove_figure(from, id);
        self.world.add_figure(to, id);
    }

    /// Stops in the middle of a step.
    pub(crate) fn pause_step(&mut self, id: ObjId) {
        let now = self.events.now();
        let walk = self.walk_mut(id);
        let mut timer = walk.timer.take();
        walk.paused = timer.map(|t| (t.elapsed(now), t.length));
        walk.moving = false;
        self.events.remove(&mut timer);
    }

    pub(crate) fn stop_walk_timer(&mut self, id: ObjId) {
        let mut timer = self.walk_mut(id).timer.take();
        self.events.remove(&mut timer);
    }

    /// Where the current step leads, or the position when standing.
    pub fn step_target(&self, id: ObjId) -> Pt {
        let (pos, walk) = (self.pos(id), self.walk(id));
        if walk.moving { self.world.next(pos, walk.dir) } else { pos }
    }
}
