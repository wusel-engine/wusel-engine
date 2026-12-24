// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Catapults and the stones they throw at military buildings.
//!
//! The man at the catapult is a usual worker as far as coming, waiting for stones and
//! leaving go. When his pause is over, `State::catapult_event` does the rest: look for a
//! target, turn, shoot, turn back.

use crate::State;
use crate::arena::ObjId;
use crate::data::BuildingType;
use crate::event::Timer;
use crate::figures::worker::{WORK, WorkState};
use crate::geometry::{Dir, Pt};
use crate::nature::{Decoration, Picture};
use crate::object::Kind;
use crate::pace::clock;
use crate::settings::Pace;
use serde::{Deserialize, Serialize};

/// Frames to turn by a sixth of a circle.
const TURN: u32 = 15;
const HIT_RADIUS: u32 = 15;
const FLIGHT: u32 = 80;
const QUICK_FLIGHT: u32 = clock(48);
const BURST: u32 = 10;
/// Pictures of the rubble a stone leaves on open land.
const RUBBLE: u16 = 502;

/// Size of a node on the original's screen, for the course of a stone.
const NODE: [i32; 2] = [56, 28];
const HEIGHT: i32 = 5;
/// Where the stone starts, by the direction of the shot.
const STARTS: [[i32; 2]; 6] = [[-4, -48], [-3, -47], [-13, -47], [-11, -48], [-13, -47], [-2, -47]];

/// What a catapult is doing, for its drawing. Without it the catapult rests.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Shooting {
    pub target: Pt,
    /// Sixths of a circle to turn, negative to the left.
    pub steps: i8,
    /// The stone is in the air (or has landed) and the catapult turns back.
    pub done: bool,
}

/// A stone in the air. Its course is a straight line on the ground, from `start` to `end`
/// in pixels of the original (56 by 28 for a node, 5 for a step of height), with an arc of
/// 50 pixels above it.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Stone {
    /// The building he aimed at, and the node that is hit.
    pub target: Pt,
    pub node: Pt,
    pub start: [i32; 2],
    pub end: [i32; 2],
    /// It has hit the ground.
    pub bursting: bool,
    pub timer: Option<Timer>,
}

impl State {
    /// Where a catapult can shoot at the moment.
    fn catapult_targets(&self, catapult: ObjId) -> Vec<Pt> {
        let (pos, player) = (self.pos(catapult), self.node(catapult).player);
        let allies = self.settings.options.catapults_hit_allies;
        let fits = |&b: &ObjId| {
            let (p, owner) = (self.pos(b), self.node(b).player);
            self.is_military(b)
                && (self.can_attack(player, owner) || allies && player != owner)
                && self.sees(p, player)
                && !self.building(b).never_occupied()
                && self.world.size().distance(pos, p) <= self.numbers.catapult_range
        };
        self.world.military_near(pos, 3).into_iter().filter(fits).map(|b| self.pos(b)).collect()
    }

    /// The rule of the original game: he draws one of the nearest houses, whoever owns them;
    /// with one of his own he does not shoot this time.
    fn catapult_draws(&mut self, catapult: ObjId) -> Vec<Pt> {
        const CHOICE: usize = 5;
        let (pos, player) = (self.pos(catapult), self.node(catapult).player);
        let house = |p: Pt| self.building_at(p).filter(|&b| self.is_military(b) && !self.building(b).never_occupied());
        let near: Vec<ObjId> =
            self.world.size().around(pos, self.numbers.catapult_range).filter_map(house).take(CHOICE).collect();
        if near.is_empty() {
            return Vec::new();
        }
        let drawn = near[self.rng.rand(near.len() as u32) as usize];
        let owner = self.node(drawn).player;
        let allies = self.settings.options.catapults_hit_allies;
        let shoots = self.can_attack(player, owner) || allies && player != owner;
        if shoots { vec![self.pos(drawn)] } else { Vec::new() }
    }

    /// The man at the catapult has done what he was doing.
    pub(crate) fn catapult_event(&mut self, id: ObjId, catapult: ObjId) {
        match (self.worker(id).state, self.usual(catapult).shooting) {
            (WorkState::Pause, _) => self.catapult_aims(id, catapult),
            (WorkState::Working, Some(shooting)) if !shooting.done => self.catapult_shoots(id, catapult, shooting),
            _ => {
                let usual = self.usual_mut(catapult);
                usual.shooting = None;
                usual.working = false;
                self.try_to_work(id);
            }
        }
    }

    fn catapult_wait(&mut self, id: ObjId, frames: u32) {
        let timer = self.events.add(id, frames, WORK);
        self.walk_mut(id).timer = Some(timer);
    }

    fn catapult_aims(&mut self, id: ObjId, catapult: ObjId) {
        let targets = match self.pace(self.node(catapult).player) {
            _ if self.is_peace() => Vec::new(),
            Pace::Roots => self.catapult_targets(catapult),
            Pace::Original => self.catapult_draws(catapult),
        };
        if targets.is_empty() {
            self.catapult_wait(id, self.numbers.house(BuildingType::Catapult).pause);
            self.usual_starts_idling(catapult);
            return;
        }
        self.consume_goods(catapult);
        self.pause_begins(id, catapult);
        let target = targets[self.rng.rand(targets.len() as u32) as usize];
        let dir = shooting_dir(self.pos(catapult), target, self.world.size().w, self.world.size().h);
        let steps = match dir as i8 - 4 {
            -4 => 2,
            steps => steps,
        };
        self.catapult_wait(id, TURN * (u32::from(steps.unsigned_abs()) + 1));
        self.worker_mut(id).state = WorkState::Working;
        let usual = self.usual_mut(catapult);
        usual.working = true;
        usual.shooting = Some(Shooting { target, steps, done: false });
    }

    fn catapult_shoots(&mut self, id: ObjId, catapult: ObjId, shooting: Shooting) {
        let Shooting { target, steps, .. } = shooting;
        let hit = self.rng.rand(99) < self.numbers.catapult_chance;
        let node = if hit { target } else { self.world.next(target, Dir::from_index(self.rng.rand(6))) };
        let from = self.pos(catapult);
        let mut start = self.pixels(from);
        let offset = STARTS[((7 + i32::from(steps)) % 6) as usize];
        let mut end = self.pixels(node);
        let size = self.world.size();
        for (i, nodes) in [size.w, size.h].into_iter().enumerate() {
            start[i] += offset[i];
            // The shorter way, perhaps across the edge of the map.
            let whole = i32::from(nodes) * NODE[i];
            if (start[i] + whole - end[i]).abs() < (start[i] - end[i]).abs() {
                start[i] += whole;
            } else if (start[i] - whole - end[i]).abs() < (start[i] - end[i]).abs() {
                start[i] -= whole;
            }
        }
        if hit {
            end[0] += self.rng.rand(2 * HIT_RADIUS) as i32 - HIT_RADIUS as i32;
            end[1] -= self.rng.rand(HIT_RADIUS) as i32;
        }
        let stone = self.add(from, Kind::Stone(Box::new(Stone { target, node, start, end, bursting: false, timer: None })));
        let flight = match self.world_pace() {
            Pace::Roots => FLIGHT,
            Pace::Original => QUICK_FLIGHT,
        };
        self.stone_waits(stone, flight, false);
        self.catapult_wait(id, TURN * (u32::from(steps.unsigned_abs()) + 3));
        self.usual_mut(catapult).shooting = Some(Shooting { done: true, ..shooting });
    }

    fn pixels(&self, p: Pt) -> [i32; 2] {
        let x = i32::from(p.x) * NODE[0] + i32::from(p.y & 1) * NODE[0] / 2;
        [x, i32::from(p.y) * NODE[1] - i32::from(self.world.height(p)) * HEIGHT]
    }

    fn stone_waits(&mut self, id: ObjId, frames: u32, bursting: bool) {
        let timer = Some(self.events.add(id, frames, 0));
        if let Kind::Stone(stone) = &mut self.get_mut(id).kind {
            stone.timer = timer;
            stone.bursting = bursting;
        }
    }

    pub(crate) fn stone_event(&mut self, id: ObjId) {
        let Kind::Stone(stone) = &self.get(id).kind else { return };
        if stone.bursting {
            self.events.kill.push_back(id);
            return;
        }
        let (target, node) = (stone.target, stone.node);
        self.stone_waits(id, BURST, true);
        if target == node {
            // It may be gone by now.
            if let Some(building) = self.building_at(target).filter(|&b| self.is_military(b)) {
                self.hit_by_stone(building);
                if self.military(building).troops.is_empty() {
                    self.destroy_at(target);
                }
            }
        } else if self.object_at(node).is_none() {
            let index = RUBBLE + self.rng.rand(2) as u16;
            self.place(node, Kind::Decoration(Decoration { picture: Picture { archive: 0, index }, size: 0 }));
        }
    }

    /// The stones in the air, for drawing.
    pub fn stones(&self) -> impl Iterator<Item = &Stone> {
        self.objects.iter().filter_map(|(_, object)| match &object.kind {
            Kind::Stone(stone) => Some(&**stone),
            _ => None,
        })
    }
}

/// Roughly where the target lies. (The way across the edge of the map is not quite right,
/// as in Return to the Roots; it only changes how long the catapult turns.)
fn shooting_dir(from: Pt, to: Pt, w: u16, h: u16) -> Dir {
    let side = |from: u16, to: u16, whole: u16| {
        let (distance, more) = (from.abs_diff(to), to > from);
        if distance > whole / 2 { (distance - whole / 2, !more) } else { (distance, more) }
    };
    let (x, right) = side(from.x, to.x, w);
    let (y, down) = side(from.y, to.y, h);
    match (y <= x / 5, down, right) {
        (true, _, true) => Dir::E,
        (true, _, false) => Dir::W,
        (false, true, true) => Dir::SE,
        (false, true, false) => Dir::SW,
        (false, false, true) => Dir::NE,
        (false, false, false) => Dir::NW,
    }
}
