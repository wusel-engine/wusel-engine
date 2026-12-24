// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! People: how they get to work, go home, wander about and get in each other's way.
//!
//! What somebody does once he is where he belongs is his [`Role`]. The functions that ask
//! for the role are together at the end of this file; a new role needs a match arm in each
//! of them.
//!
//! | Role | File |
//! |---|---|
//! | [`Role::Passive`] | here: only walks to a warehouse |
//! | [`Role::Carrier`] | [`carrier`]: people, donkeys and boats on roads |
//! | [`Role::WarehouseWorker`] | [`warehouse_worker`]: between a warehouse and its flag |
//! | [`Role::Builder`], [`Role::Planner`] | [`builder`], [`planner`]: on building sites |
//! | [`Role::Worker`] | [`worker`] common part; [`work`] inside, [`outside`], [`hunter`] |
//! | [`Role::FlagWorker`] | [`flag_worker`]: geologist and scout |
//! | [`Role::Soldier`] | [`soldier`], [`attacker`], [`sea_attacker`], [`defender`] |
//! | [`Role::Trader`] | [`trade`](crate::trade): caravans to the warehouses of allies |
//!
//! Shipwrights who build ships are in [`shipwright`].

pub mod attacker;
pub mod builder;
pub mod carrier;
pub mod defender;
pub mod flag_worker;
pub mod hunter;
pub mod outside;
pub mod planner;
pub mod shipwright;
pub mod sea_attacker;
pub mod soldier;
pub mod warehouse_worker;
pub mod work;
pub mod worker;

use crate::State;
use crate::arena::ObjId;
use crate::data::{Good, Job};
use crate::geometry::{Dir, Pt};
use crate::numbers::Numbers;
use crate::object::{Kind, Walk};
use crate::settings::Pace;
use crate::walking::STEP;
use crate::wares::Next;
use serde::{Deserialize, Serialize};

/// Frames everybody usually needs for a step.
pub(crate) const STEP_FRAMES: u32 = 20;

/// Who has no home walks this far before he looks for a flag, and tries it so often.
const WANDER_WAY: u32 = 20;
const WANDER_WAY_MORE: u32 = 20;
const WANDER_TRIES: u16 = 3;
const WANDER_RADIUS: u32 = 10;
const SOLDIER_TRIES: u16 = 6;
/// Steps after which somebody lost looks for a home again.
const LOOKS: u32 = 8;
const SOLDIER_RADIUS: u32 = 15;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Phase {
    /// On the way to work.
    ToGoal,
    /// On the way to a warehouse.
    GoHome,
    Wander,
    /// At work, see the role.
    Job,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Wander {
    /// Steps before the next look around; `None` on the way to `flag`.
    way: Option<u16>,
    tries: u16,
    flag: Option<ObjId>,
    /// Number of the burned warehouse he comes from. All its people look for the same flags,
    /// so what one cannot reach the others do not try.
    warehouse: Option<u32>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Role {
    Passive,
    Carrier(carrier::Carrier),
    WarehouseWorker(warehouse_worker::WarehouseWorker),
    Builder(builder::Builder),
    Planner(planner::Planner),
    Worker(worker::Worker),
    FlagWorker(flag_worker::FlagWorker),
    Soldier(soldier::Soldier),
    Trader(Box<crate::trade::Trader>),
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Figure {
    pub walk: Walk,
    pub player: u8,
    pub job: Job,
    pub phase: Phase,
    /// The road he is on, how many steps of it he has made, and whether he came from its
    /// second end.
    pub road: Option<ObjId>,
    pub road_pos: usize,
    pub road_back: bool,
    pub goal: Option<ObjId>,
    /// Stands because the next node is blocked by a fight.
    pub waiting: bool,
    pub wander: Wander,
    /// Soldiers only (add-on leather).
    pub armored: bool,
    /// Aboard a ship and not on the map.
    pub on_ship: bool,
    pub role: Role,
}

impl Figure {
    /// How far he sees; only soldiers and scouts do.
    pub fn sight(&self, numbers: &Numbers) -> u32 {
        match &self.role {
            Role::FlagWorker(worker) => worker.sight(self.job, numbers),
            Role::Soldier(soldier) => soldier.sight(numbers),
            _ => 0,
        }
    }

    /// Does he count when it is worked out what his player sees?
    pub(crate) fn scouts(&self) -> bool {
        match &self.role {
            Role::Soldier(soldier) => soldier.scouts(),
            Role::FlagWorker(_) => self.job == Job::Scout,
            _ => false,
        }
    }

    /// People a warehouse only makes up for a moment. They are not part of its stock.
    pub fn belongs_to_warehouse(&self) -> bool {
        matches!(self.role, Role::WarehouseWorker(_))
    }

    pub(crate) fn walks_on_road(&self) -> bool {
        match self.phase {
            Phase::Job => matches!(self.role, Role::Carrier(_)),
            Phase::GoHome | Phase::ToGoal => true,
            Phase::Wander => false,
        }
    }
}

impl State {
    /// Creates somebody at `pos`. He is not on the map yet: a building lets him out
    /// ([`State::leave_building`]) or the caller calls `world.add_figure`.
    pub(crate) fn new_figure(&mut self, job: Job, pos: Pt, player: u8, goal: Option<ObjId>, role: Role) -> ObjId {
        let home = goal.is_some_and(|g| self.is_warehouse(g));
        self.add(pos, Kind::Figure(Box::new(Figure {
            walk: Walk::default(),
            player,
            job,
            phase: if home { Phase::GoHome } else { Phase::ToGoal },
            road: None,
            road_pos: 0,
            road_back: false,
            goal,
            waiting: false,
            wander: Wander::default(),
            armored: false,
            on_ship: false,
            role,
        })))
    }

    pub(crate) fn figure_event(&mut self, id: ObjId, event: u32) {
        if event != STEP {
            self.role_event(id, event);
            return;
        }
        self.walk_mut(id).timer = None;
        self.finish_figure_step(id);
        let (pos, dir) = (self.pos(id), self.walk(id).dir);
        match self.fig(id).phase {
            Phase::GoHome | Phase::ToGoal => self.walk_to_goal(id),
            Phase::Job => self.role_walked(id),
            Phase::Wander => self.wander(id),
        }
        let Some(Kind::Figure(figure)) = self.obj(id).map(|o| &o.kind) else { return };
        let (sight, player) = (figure.sight(&self.numbers), figure.player);
        if sight > 0 {
            self.move_sight(pos, player, sight, dir);
            if !self.world.figures(pos).contains(&id) {
                self.recalc_visibility_around(pos, sight, player, None);
            }
        }
    }

    /// What he does when he steps out of a building.
    pub(crate) fn act_at_first(&mut self, id: ObjId) {
        match self.fig(id).phase {
            Phase::ToGoal => self.walk_to_goal(id),
            Phase::Job | Phase::Wander => self.start_walking(id, Dir::SE),
            Phase::GoHome => match self.fig(id).goal {
                Some(goal) if self.pos(goal) == self.pos(id) => {
                    let figure = self.fig_mut(id);
                    figure.goal = None;
                    figure.road = None;
                    self.enter_warehouse(goal, id);
                }
                _ => self.walk_to_goal(id),
            },
        }
    }

    /// Takes the figure off the map and into a warehouse.
    fn enter_warehouse(&mut self, warehouse: ObjId, id: ObjId) {
        self.world.remove_figure(self.pos(id), id);
        self.warehouse_takes_figure(warehouse, id, true);
    }

    /// Off the map and out of the game at the end of the frame.
    pub(crate) fn remove_figure(&mut self, id: ObjId) {
        self.world.remove_figure(self.pos(id), id);
        self.events.kill.push_back(id);
    }

    // Steps

    /// The door somebody at `p` who walks in a direction goes through.
    fn door_on_step(&self, p: Pt, dir: Dir) -> Option<ObjId> {
        match dir {
            Dir::NW => self.building_at(self.world.next(p, dir)),
            Dir::SE => self.building_at(p),
            _ => None,
        }
    }

    pub(crate) fn open_door(&mut self, building: ObjId) {
        self.building_mut(building).door += 1;
    }

    pub(crate) fn close_door(&mut self, building: ObjId) {
        self.building_mut(building).door -= 1;
    }

    pub(crate) fn start_walking(&mut self, id: ObjId, dir: Dir) {
        let pos = self.pos(id);
        if let Some(building) = self.door_on_step(pos, dir) {
            self.open_door(building);
        }
        if self.fig(id).road.is_some() && !self.node_is_free(self.world.next(pos, dir)) {
            self.walk_mut(id).dir = dir;
            self.fig_mut(id).waiting = true;
            self.stop_on_roads(pos, Some(dir));
        } else {
            let frames = self.book(self.fig(id).player).step(self.fig(id).job);
            self.start_step(id, dir, frames);
        }
    }

    fn finish_figure_step(&mut self, id: ObjId) {
        let dir = self.walk(id).dir;
        if dir == Dir::SE
            && let Some(building) = self.building_at(self.pos(id))
        {
            self.close_door(building);
        }
        self.finish_step(id);
        let figure = self.fig_mut(id);
        if figure.road.is_some() {
            figure.road_pos += 1;
        }
        if dir == Dir::NW
            && let Some(building) = self.building_at(self.pos(id))
        {
            self.close_door(building);
        }
    }

    pub(crate) fn walk_to_goal(&mut self, id: ObjId) {
        let figure = self.fig(id);
        let Some(goal) = figure.goal else {
            self.start_wandering(id, None);
            self.wander(id);
            return;
        };
        if let Some(road) = figure.road {
            let road = self.road(road);
            if figure.road_pos != road.len() {
                let dir = road.step(figure.road_back, figure.road_pos);
                self.start_walking(id, dir);
                return;
            }
        }
        let pos = self.pos(id);
        let reached = match &figure.role {
            // A carrier may start at either end of his road.
            Role::Carrier(carrier) if figure.phase == Phase::ToGoal => {
                carrier.road.is_some_and(|road| self.road(road).ends.iter().any(|&e| self.pos(e) == pos))
            }
            _ => self.pos(goal) == pos,
        };
        if reached {
            let figure = self.fig_mut(id);
            figure.goal = None;
            figure.road = None;
            figure.road_back = false;
            figure.road_pos = 0;
            if figure.phase == Phase::GoHome {
                self.enter_warehouse(goal, id);
            } else {
                figure.phase = Phase::Job;
                self.role_goal_reached(id);
            }
            return;
        }
        let node = self.node_at(pos);
        let way = node.and_then(|node| self.path_for_person(node, goal, None));
        match (node, way.map(|w| (w.first, w.harbor))) {
            (Some(node), Some((Next::Road(dir), _))) => {
                let road = self.node(node).routes[dir as usize];
                self.fig_mut(id).road = road;
                self.start_walking(id, dir);
                let back = road.is_some_and(|r| self.road(r).ends[0] != node);
                let figure = self.fig_mut(id);
                figure.road_pos = 0;
                figure.road_back = back;
                if let Some(road) = road {
                    self.road_is_used(road);
                }
            }
            (Some(node), Some((Next::Ship, harbor))) if self.is_harbor(node) => {
                self.fig_mut(id).road = None;
                self.world.remove_figure(pos, id);
                self.figure_waits_for_ship(node, id, harbor);
            }
            _ => {
                self.abrogate(id);
                self.go_home(id, None);
                if self.fig(id).phase == Phase::Wander {
                    self.wander(id);
                } else {
                    self.walk_to_goal(id);
                }
            }
        }
    }

    /// Sends somebody to a warehouse, the given one or the nearest that takes him.
    pub(crate) fn go_home(&mut self, id: ObjId, goal: Option<ObjId>) {
        let figure = self.fig(id);
        if figure.on_ship {
            // The ship brings him to a harbour, he goes on from there.
            self.fig_mut(id).goal = None;
            return;
        }
        let (player, job) = (figure.player, figure.job);
        let goal = match (goal, figure.road) {
            (Some(goal), _) => Some(goal),
            (None, None) => {
                self.fig_mut(id).goal = None;
                match self.warehouse_at(self.pos(id)) {
                    // Still inside.
                    Some(warehouse) => self.warehouse_keeps_figure(warehouse, id),
                    None => self.start_wandering(id, None),
                }
                return;
            }
            (None, Some(road)) => {
                let next = self.road(road).ends[usize::from(!figure.road_back)];
                self.find_home(player, next, job)
            }
        };
        self.fig_mut(id).goal = goal;
        if let Some(warehouse) = goal {
            self.fig_mut(id).phase = Phase::GoHome;
            self.warehouse_mut(warehouse).coming_people.push(id);
            if std::mem::take(&mut self.fig_mut(id).waiting) {
                self.walk_to_goal(id);
                self.node_available(self.pos(id));
            }
        } else {
            self.start_wandering(id, None);
        }
    }

    /// The nearest warehouse that takes somebody.
    fn find_home(&mut self, player: u8, from: ObjId, job: Job) -> Option<ObjId> {
        let fits = |s: &Self, w: ObjId| !s.warehouse(w).job_orders(job).stop;
        self.find_warehouse(player, from, fits, true, false, None).map(|(w, _)| w)
    }

    // Without a home

    pub(crate) fn start_wandering(&mut self, id: ObjId, warehouse: Option<u32>) {
        let soldier = self.fig(id).job.is_soldier();
        let (way, tries) = match self.pace(self.fig(id).player) {
            Pace::Roots => {
                let way = WANDER_WAY + self.rng.rand(WANDER_WAY_MORE);
                (way, if soldier { self.soldier_tries() } else { WANDER_TRIES })
            }
            // So many steps until he dies; now and then he looks for a home.
            Pace::Original if soldier => (32 * LOOKS * u32::from(self.soldier_tries()) / u32::from(SOLDIER_TRIES), 1),
            Pace::Original => ((4 + self.rng.rand(13)) * LOOKS, 1),
        };
        let figure = self.fig_mut(id);
        figure.phase = Phase::Wander;
        figure.road = None;
        figure.road_pos = 0;
        figure.wander = Wander { way: Some(way as u16), tries, flag: None, warehouse };
        if std::mem::take(&mut figure.waiting) {
            let pos = self.pos(id);
            match self.walk(id).paused {
                Some((_, length)) => {
                    let dir = self.walk(id).dir;
                    self.start_step(id, dir, length);
                }
                None => self.wander(id),
            }
            // Those behind him would stand there for ever.
            self.node_available(pos);
        }
    }

    fn soldier_tries(&self) -> u16 {
        match self.settings.options.stranded_search_halves {
            4 => 2 * SOLDIER_TRIES,
            8 => 3 * SOLDIER_TRIES,
            _ => SOLDIER_TRIES,
        }
    }

    /// The option makes stranded soldiers look farther and farther.
    fn soldier_radius(&self, tries_left: u16) -> u32 {
        match self.settings.options.stranded_search_halves {
            1 => SOLDIER_RADIUS / 2,
            4 if tries_left <= SOLDIER_TRIES => 2 * SOLDIER_RADIUS,
            8 if tries_left <= SOLDIER_TRIES => 4 * SOLDIER_RADIUS,
            8 if tries_left <= 2 * SOLDIER_TRIES => 2 * SOLDIER_RADIUS,
            _ => SOLDIER_RADIUS,
        }
    }

    pub(crate) fn wander(&mut self, id: ObjId) {
        let Some(way) = self.fig(id).wander.way else {
            self.wander_to_flag(id);
            return;
        };
        let original = self.pace(self.fig(id).player) == Pace::Original;
        if way == 0 || original && u32::from(way) % LOOKS == 0 {
            let flag = if original { self.home_on_foot(id) } else { self.find_flag_for_wanderer(id) };
            if let Some(flag) = flag {
                let wander = &mut self.fig_mut(id).wander;
                wander.way = None;
                wander.flag = Some(flag);
                self.wander_to_flag(id);
                return;
            }
        }
        if way == 0 {
            let wander = &mut self.fig_mut(id).wander;
            wander.tries -= 1;
            if wander.tries == 0 {
                self.die(id);
                return;
            }
            let way = WANDER_WAY + self.rng.rand(WANDER_WAY_MORE);
            self.fig_mut(id).wander.way = Some(way as u16);
        }
        if self.walk_in_random_dir(id) {
            if let Some(way) = &mut self.fig_mut(id).wander.way {
                *way -= 1;
            }
        } else {
            self.die(id);
        }
    }

    /// The rule of the original game: the flag of the nearest warehouse that takes him in, if
    /// he can walk there.
    fn home_on_foot(&mut self, id: ObjId) -> Option<ObjId> {
        const FAR: u32 = 60;
        let (pos, player, job) = (self.pos(id), self.fig(id).player, self.fig(id).job);
        let size = self.world.size();
        let homes = self.player(player).warehouses.iter().copied();
        let home = homes
            .filter(|&w| !self.warehouse(w).job_orders(job).stop)
            .min_by_key(|&w| (size.straight(pos, self.pos(w)), w))?;
        let flag = self.flag_of(home);
        self.way_on_foot(pos, self.pos(flag), FAR, false).map(|_| flag)
    }

    /// The nearest own flag from where a warehouse can be reached.
    fn find_flag_for_wanderer(&mut self, id: ObjId) -> Option<ObjId> {
        let figure = self.fig(id);
        let (player, job, warehouse) = (figure.player, figure.job, figure.wander.warehouse);
        let radius = if job.is_soldier() { self.soldier_radius(figure.wander.tries) } else { WANDER_RADIUS };
        let pos = self.pos(id);
        let flags: Vec<ObjId> = self
            .world
            .size()
            .around(pos, radius)
            .filter_map(|p| self.flag_at(p))
            .filter(|&f| self.node(f).player == player)
            .collect();
        let mut best = None;
        let mut best_length = u32::MAX;
        for flag in flags {
            if warehouse.is_some_and(|w| self.flag_unreachable(flag, w)) {
                continue;
            }
            let at = self.pos(flag);
            if self.world.size().distance(pos, at) >= best_length {
                continue;
            }
            match self.way_on_foot(pos, at, radius, false) {
                Some(way) => {
                    if self.find_home(player, flag, job).is_some() {
                        best_length = way.len() as u32;
                        best = Some(flag);
                    }
                }
                None => {
                    if let Some(warehouse) = warehouse {
                        self.set_flag_unreachable(flag, warehouse);
                    }
                }
            }
        }
        best
    }

    pub(crate) fn walk_in_random_dir(&mut self, id: ObjId) -> bool {
        let pos = self.pos(id);
        let first = Dir::from_index(self.rng.rand(6));
        let free = |&dir: &Dir| self.person_node(self.world.next(pos, dir)) && self.person_step(pos, dir);
        match first.around().into_iter().find(free) {
            Some(dir) => {
                self.start_walking(id, dir);
                true
            }
            None => false,
        }
    }

    fn wander_to_flag(&mut self, id: ObjId) {
        const FAR: u32 = 60;
        let figure = self.fig(id);
        let (player, job) = (figure.player, figure.job);
        let pos = self.pos(id);
        if let Some(flag) = figure.wander.flag.filter(|&f| self.exists(f)) {
            let at = self.pos(flag);
            if at == pos {
                if let Some(home) = self.find_home(player, flag, job) {
                    let figure = self.fig_mut(id);
                    figure.goal = Some(home);
                    figure.road = None;
                    figure.road_pos = 0;
                    figure.phase = Phase::GoHome;
                    self.warehouse_mut(home).coming_people.push(id);
                    self.walk_to_goal(id);
                    return;
                }
            } else if let Some(way) = self.way_on_foot(pos, at, FAR, false) {
                self.start_walking(id, way[0]);
                return;
            }
        }
        self.start_wandering(id, None);
        self.wander(id);
    }

    /// Nobody took him in.
    pub(crate) fn die(&mut self, id: ObjId) {
        let pos = self.pos(id);
        self.remove_figure(id);
        if self.object_at(pos).is_none() {
            self.leave_skeleton(pos);
        }
        self.figure_leaves_stock(id);
        let (sight, player) = (self.fig(id).sight(&self.numbers), self.fig(id).player);
        if sight > 0 {
            self.recalc_visibility_around(pos, sight, player, None);
        }
    }

    /// He does not count as his player's any more.
    pub(crate) fn figure_leaves_stock(&mut self, id: ObjId) {
        let figure = self.fig(id);
        let (job, armored) = (figure.job, figure.armored);
        let own = self.player_mut(figure.player);
        if job == Job::BoatCarrier {
            own.change_people(Job::Helper, -1);
            own.change_goods(Good::Boat, -1);
        } else {
            own.change_people(job, -1);
            if let Some(rank) = job.rank().filter(|_| armored) {
                own.stock.armored[rank] -= 1;
            }
        }
    }

    // In each other's way

    /// Can people on roads enter this node? Not while there is a fight on it or an attacker
    /// waits there; afterwards call [`State::node_available`].
    fn node_is_free(&self, p: Pt) -> bool {
        !self.fight_blocks(p)
    }

    /// A node is free again: those waiting next to it go on.
    pub(crate) fn node_available(&mut self, p: Pt) {
        for near in self.world.size().neighbours(p) {
            if !self.node_is_free(p) {
                continue;
            }
            for id in self.world.figures(near).to_vec() {
                if matches!(self.obj(id).map(|o| &o.kind), Some(Kind::Figure(_))) {
                    self.node_freed(id, p);
                }
            }
        }
    }

    fn node_freed(&mut self, id: ObjId, p: Pt) {
        let (pos, dir) = (self.pos(id), self.walk(id).dir);
        if !self.fig(id).waiting || p != self.world.next(pos, dir) {
            return;
        }
        // It is opened once more.
        if let Some(building) = self.door_on_step(pos, dir) {
            self.close_door(building);
        }
        self.fig_mut(id).waiting = false;
        self.start_walking(id, dir);
        self.node_available(pos);
    }

    /// Everybody on a road who is about to step on this node stops. `dir` is the direction
    /// in which the one who blocks it wants to go himself: who comes from there passes.
    pub(crate) fn stop_on_roads(&mut self, p: Pt, dir: Option<Dir>) {
        let mut near = self.world.figures(p).to_vec();
        for n in self.world.size().neighbours(p) {
            near.extend_from_slice(self.world.figures(n));
        }
        for id in near {
            let Some(Kind::Figure(figure)) = self.obj(id).map(|o| &o.kind) else { continue };
            if let Some(dir) = dir
                && figure.walk.dir == dir.opposite()
                && self.world.next(p, dir) == self.pos(id)
            {
                continue;
            }
            self.stop_if_necessary(id, p);
        }
    }

    fn stop_if_necessary(&mut self, id: ObjId, p: Pt) {
        let figure = self.fig(id);
        let dir = figure.walk.dir;
        if figure.walks_on_road()
            && figure.walk.timer.is_some()
            && !figure.waiting
            && self.world.next(self.pos(id), dir) == p
        {
            self.pause_step(id);
            self.fig_mut(id).waiting = true;
            self.stop_on_roads(self.pos(id), Some(dir));
        }
    }

    // Changes

    /// Gives up whatever he was going to do. The caller says what comes next.
    pub(crate) fn abrogate(&mut self, id: ObjId) {
        let figure = self.fig_mut(id);
        let goal = figure.goal.take();
        if figure.phase == Phase::GoHome {
            if let Some(goal) = goal {
                self.warehouse_mut(goal).coming_people.retain(|&f| f != id);
                if self.is_harbor(goal) {
                    self.harbor_loses_figure(goal, self.fig(id).job);
                }
            }
        } else {
            self.role_abrogate(id);
        }
    }

    /// The road he is on got a flag; `second` is the new road behind it.
    pub(crate) fn correct_split(&mut self, id: ObjId, second: ObjId) {
        let figure = self.fig(id);
        let Some(first) = figure.road else { return };
        let (pos, back, dir) = (figure.road_pos, figure.road_back, figure.walk.dir);
        let (one, two) = (self.road(first), self.road(second));
        let (length, rest) = (one.len(), two.len());
        let (road, pos, back) = if (!back && pos < length) || (back && pos > rest) {
            (first, if back { pos - rest } else { pos }, back)
        } else if (!back && pos > length) || (back && pos < rest) {
            (second, if back { pos } else { pos - length }, back)
        } else if dir == two.dir_at(false) {
            // At the new flag; the step he has begun tells where he goes.
            (second, 0, back)
        } else if dir == one.dir_at(true) {
            (first, 0, back)
        } else {
            (second, 0, false)
        };
        let figure = self.fig_mut(id);
        figure.road = Some(road);
        figure.road_pos = pos;
        figure.road_back = back;
        self.role_road_split(id);
    }

    // The roles

    /// He is where he has to work.
    fn role_goal_reached(&mut self, id: ObjId) {
        match self.fig(id).role {
            // Passive people only go to warehouses, which take them in.
            Role::Passive => self.start_wandering(id, None),
            Role::Carrier(_) => self.carrier_goal_reached(id),
            Role::WarehouseWorker(_) => self.warehouse_worker_at_flag(id),
            Role::Builder(_) => self.builder_goal_reached(id),
            Role::Planner(_) => self.planner_goal_reached(id),
            Role::Worker(_) => self.worker_goal_reached(id),
            Role::FlagWorker(_) => self.flag_worker_goal_reached(id),
            Role::Soldier(_) => self.soldier_goal_reached(id),
            // His goal is not in `goal`.
            Role::Trader(_) => self.trader_walked(id),
        }
    }

    /// He has made a step at work.
    fn role_walked(&mut self, id: ObjId) {
        match self.fig(id).role {
            Role::Passive | Role::Builder(_) => {}
            Role::Carrier(_) => self.carrier_walked(id),
            Role::WarehouseWorker(_) => self.warehouse_worker_walked(id),
            Role::Planner(_) => self.planner_walked(id),
            Role::Worker(_) => self.worker_walked(id),
            Role::FlagWorker(_) => self.flag_worker_walked(id),
            Role::Soldier(_) => self.soldier_walked(id),
            Role::Trader(_) => self.trader_walked(id),
        }
    }

    /// Any event other than a step.
    fn role_event(&mut self, id: ObjId, event: u32) {
        match self.fig(id).role {
            Role::Passive | Role::WarehouseWorker(_) | Role::Trader(_) => {}
            Role::Carrier(_) => self.carrier_event(id),
            Role::Builder(_) => self.builder_event(id),
            Role::Planner(_) => self.planner_event(id),
            Role::Worker(_) => self.work_event(id, event),
            Role::FlagWorker(_) => self.flag_worker_event(id, event),
            Role::Soldier(_) => self.soldier_event(id, event),
        }
    }

    /// He cannot get to work or is sent away: tells the place that it needs somebody else.
    fn role_abrogate(&mut self, id: ObjId) {
        match self.fig(id).role {
            Role::Passive => {}
            Role::Carrier(_) => self.carrier_abrogate(id),
            Role::WarehouseWorker(_) => self.warehouse_worker_abrogate(id),
            Role::Builder(_) | Role::Planner(_) => self.site_worker_abrogate(id),
            Role::Worker(_) => self.worker_abrogate(id),
            Role::FlagWorker(_) => self.flag_worker_abrogate(id),
            Role::Soldier(_) => self.soldier_abrogate(id),
            Role::Trader(_) => self.trader_abrogate(id),
        }
    }

    fn role_road_split(&mut self, id: ObjId) {
        if let Role::Carrier(_) = self.fig(id).role {
            self.carrier_ware_follows_road(id);
        }
    }

    /// Called by [`State::destroy`].
    pub(crate) fn end_figure(&mut self, id: ObjId) {
        match self.fig(id).role {
            Role::Carrier(_) => self.end_carrier(id),
            Role::WarehouseWorker(_) => self.warehouse_worker_loses_ware(id),
            Role::Soldier(_) => self.end_soldier(id),
            _ => {}
        }
        self.stop_walk_timer(id);
    }
}
