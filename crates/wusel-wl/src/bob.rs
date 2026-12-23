// Copyright (C) 2002-2026 by the Widelands Development Team
//
// Ported from Widelands (https://github.com/widelands/widelands), commit 9746dcea8b5c
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Who walks about: workers, soldiers, animals. Each has a stack of tasks;
//! the topmost one is worked on, and when it is done the one below goes on.
//! Signals interrupt them.

use crate::arena::Id;
use crate::economy::Supply;
use crate::ferry::Ferry;
use crate::ground::{Dir, Kind, Pt, STEP, Steps, Wish, caps};
use crate::immovable::{NO_ANIMATION, animation};
use crate::player::News;
use crate::road::Base;
use crate::ship::Ship;
use crate::soldier::Soldier;
use crate::state::{Class, State, What};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use wusel_formats_wl::model::{BuildingKind, CritterId, WorkerId, WorkerKind};
use wusel_formats_wl::program::AnimationId;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Signal {
    #[default]
    None,
    /// The place it belonged to is gone.
    Location,
    Fail,
    Cancel,
    Transfer,
    Road,
    Wakeup,
    Blocked,
    /// A ware waits for the carrier.
    Ware,
    Update,
    /// The ferry shall go to another waterway.
    Row,
    /// The trade is over.
    Trade,
    // soldiers
    Sleep,
    Battle,
    Die,
    Retreat,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Force {
    No,
    /// The last step goes onto something.
    Last,
    /// Nothing stops it.
    All,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Progress {
    New,
    Runs,
    Failed,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Task {
    /// Milliseconds; negative: until a signal comes.
    Idle(i32),
    Path {
        dirs: Vec<Dir>,
        at: u16,
        force: Force,
        /// Then have another look.
        most: Option<u16>,
    },
    Move,
    /// Does what its building wants.
    Work(Progress),
    Return {
        drop: bool,
    },
    Program {
        program: u16,
        line: u16,
        object: Option<Id>,
        place: Option<Pt>,
    },
    /// To any warehouse.
    GoHome,
    Transfer,
    /// Brings a ware to the flag of the building.
    Dropoff,
    Fetch {
        been: bool,
    },
    /// For room on the flag.
    Wait {
        flag: Id,
    },
    Leave {
        building: Id,
        /// From now on it belongs to the flag.
        change: bool,
    },
    /// Homeless until it finds a flag, or dies.
    Fugitive {
        until: u32,
    },
    Geologist {
        attempts: u32,
        radius: u32,
        program: u16,
    },
    Scout {
        radius: u32,
        until: u32,
    },
    /// Carriers stand in the middle of their road.
    Road {
        ready: bool,
    },
    /// From this end of the road; `None`: from the building at the other end.
    Transport {
        from: Option<u8>,
    },
    /// A recruit goes first.
    Release,
    Roam {
        rested: bool,
    },
    Attack(crate::soldier::Attack),
    Defense(crate::soldier::Defense),
    Fight,
    BattleMove,
    Dying,
    /// A ferry without work.
    Adrift,
    /// To its waterway.
    Row,
    /// Whatever a ship does. `stepped`: it has just come to a new node.
    Ship {
        stepped: bool,
    },
    /// At a dock and on a ship. `ended`: it is ashore.
    Shipping {
        ended: bool,
    },
    /// With a ware to somebody else's market.
    Errand(crate::market::Errand),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ScoutGoal {
    Anywhere,
    There(Pt),
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Worker {
    pub kind: WorkerId,
    /// A flag, a road, a building or a dock.
    pub location: Option<Id>,
    pub economies: [Option<Id>; 2],
    pub ware: Option<Id>,
    pub transfer: Option<Id>,
    /// On offer for whoever needs it.
    supply: bool,
    pub experience: u32,
    /// The end of the road where a carrier will fetch the next ware.
    pub(crate) promised: Option<u8>,
    /// The first one is the scout's own house.
    pub(crate) goals: Vec<ScoutGoal>,
    pub soldier: Option<Box<Soldier>>,
    pub ferry: Option<Ferry>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Critter {
    pub kind: CritterId,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Job {
    Worker(Worker),
    Critter(Critter),
    Ship(Box<Ship>),
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Bob {
    pub job: Job,
    pub at: Pt,
    /// On the way here, in this direction.
    pub walking: Option<Dir>,
    /// From when to when.
    pub walk: (u32, u32),
    pub animation: AnimationId,
    pub since: u32,
    pub born: u32,
    pub tasks: Vec<Task>,
    pub(crate) signal: Signal,
    pub(crate) act: u32,
    pub(crate) scheduled: bool,
}

/// Milliseconds until a new task begins, or the old one goes on.
const NEXT: u32 = 10;

impl State {
    pub(crate) fn new_bob(&mut self, owner: u8, job: Job, at: Pt) -> Id {
        let bob = Bob {
            job,
            at,
            walking: None,
            walk: (0, 0),
            animation: NO_ANIMATION,
            since: self.time,
            born: self.time,
            tasks: Vec::new(),
            signal: Signal::None,
            act: 0,
            scheduled: false,
        };
        let id = self.add(owner, What::Bob(Box::new(bob)));
        self.ground[at].bobs.insert(0, id);
        if owner > 0 {
            self.see(owner, at, self.vision(id));
        }
        self.bob_acts(id, 1);
        id
    }

    pub(crate) fn create_worker(&mut self, owner: u8, kind: WorkerId, at: Pt, location: Option<Id>) -> Id {
        let what = self.data.workers[kind.index()].kind;
        let soldier = (what == WorkerKind::Soldier).then(|| Box::new(self.new_soldier(kind)));
        let ferry = (what == WorkerKind::Ferry).then(Ferry::default);
        let worker = Worker {
            kind,
            location: None,
            economies: [None; 2],
            ware: None,
            transfer: None,
            supply: false,
            experience: 0,
            promised: None,
            goals: Vec::new(),
            soldier,
            ferry,
        };
        let id = self.new_bob(owner, Job::Worker(worker), at);
        self.set_location(id, location);
        if ferry.is_some() {
            self.ferry_begins(id);
        }
        id
    }

    pub(crate) fn create_critter(&mut self, at: Pt, kind: CritterId) -> Id {
        self.new_bob(0, Job::Critter(Critter { kind }), at)
    }

    pub fn vision(&self, id: Id) -> u32 {
        match &self.bob(id).job {
            Job::Worker(w) => self.data.workers[w.kind.index()].vision_range,
            Job::Ship(s) => self.data.ships[s.kind.index()].vision_range,
            Job::Critter(_) => 0,
        }
    }

    pub(crate) fn clean_bob(&mut self, id: Id) {
        if self.as_worker(id).is_some() {
            self.ferry_ends(id);
            self.offer_worker(id, false);
            if let Some(ware) = self.worker_mut(id).ware.take() {
                self.remove(ware);
            }
            self.reset_tasks(id);
            self.set_location(id, None);
        } else if self.as_ship(id).is_some() {
            self.clean_ship(id);
        }
        while self.pop(id) {}
        let (at, owner) = (self.bob(id).at, self.owner(id));
        if owner > 0 {
            self.unsee(owner, at, self.vision(id));
        }
        self.ground[at].bobs.retain(|b| *b != id);
    }

    // ------------------------------------------------------------ tasks

    pub(crate) fn act_bob(&mut self, id: Id, data: u32) {
        let b = self.bob_mut(id);
        if b.act != data {
            return;
        }
        b.act = b.act.wrapping_add(1);
        b.scheduled = false;
        if b.tasks.is_empty() {
            b.signal = Signal::None;
            return match b.job {
                Job::Worker(_) => self.find_task(id),
                Job::Critter(_) => self.push(id, Task::Roam { rested: false }),
                Job::Ship(_) => self.push(id, Task::Ship { stepped: false }),
            };
        }
        match self.bob(id).tasks[self.bob(id).tasks.len() - 1] {
            Task::Idle(_) => self.do_idle(id),
            Task::Path { .. } => self.do_path(id),
            Task::Move => self.do_move(id),
            Task::Work(_) => self.do_work(id),
            Task::Return { drop } => self.do_return(id, drop),
            Task::Program { .. } => self.do_program(id),
            Task::GoHome => self.do_go_home(id),
            Task::Transfer => self.do_transfer(id),
            Task::Dropoff => self.do_dropoff(id),
            Task::Fetch { been } => self.do_fetch(id, been),
            Task::Wait { .. } => self.do_wait(id),
            Task::Leave { building, change } => self.do_leave(id, building, change),
            Task::Fugitive { until } => self.do_fugitive(id, until),
            Task::Geologist { attempts, radius, program } => self.do_geologist(id, attempts, radius, program),
            Task::Scout { radius, until } => self.do_scout(id, radius, until),
            Task::Road { ready } => self.do_road(id, ready),
            Task::Transport { from } => self.do_transport(id, from),
            Task::Release => self.done(id),
            Task::Roam { rested } => self.do_roam(id, rested),
            Task::Attack(a) => self.do_attack(id, a),
            Task::Defense(d) => self.do_defense(id, d),
            Task::Fight => self.do_fight(id),
            Task::BattleMove => self.do_battle_move(id),
            Task::Dying => self.do_dying(id),
            Task::Adrift => self.do_adrift(id),
            Task::Row => self.do_row(id),
            Task::Ship { stepped } => self.do_ship(id, stepped),
            Task::Shipping { ended } => self.do_shipping(id, ended),
            Task::Errand(e) => self.do_errand(id, e),
        }
        if self.as_bob(id).is_some_and(|b| !b.scheduled) {
            // (nobody should come here, but nobody shall stand still for ever)
            debug_assert!(false, "{} forgot to go on", self.name_of(id));
            self.bob_acts(id, 1000);
        }
    }

    pub(crate) fn bob_acts(&mut self, id: Id, delay: u32) {
        let b = self.bob_mut(id);
        b.scheduled = true;
        let act = b.act;
        self.schedule(delay, crate::state::Event::Act(id, act));
    }

    /// Only a signal goes on with it.
    pub(crate) fn sleep(&mut self, id: Id) {
        self.bob_mut(id).scheduled = true;
    }

    pub(crate) fn push(&mut self, id: Id, task: Task) {
        self.push_in(id, task, NEXT);
    }

    fn push_in(&mut self, id: Id, task: Task, delay: u32) {
        self.bob_mut(id).tasks.push(task);
        self.bob_acts(id, delay);
    }

    /// The topmost task ends. `false`: there was none.
    fn pop(&mut self, id: Id) -> bool {
        let Some(task) = self.bob_mut(id).tasks.pop() else { return false };
        match task {
            Task::Program { object: Some(o), .. } => {
                if let Some(t) = self.things.get_mut(o) {
                    t.reserved = false;
                }
            }
            Task::GoHome => {
                self.offer_worker(id, false);
                self.drop_transfer(id);
            }
            Task::Transfer => self.drop_transfer(id),
            Task::Wait { flag } => {
                if let Some(What::Flag(f)) = self.things.get_mut(flag).map(|t| &mut t.what) {
                    f.queue.retain(|w| *w != id);
                }
            }
            Task::Leave { building, .. } => {
                if let Some(What::Building(b)) = self.things.get_mut(building).map(|t| &mut t.what) {
                    b.leaving.retain(|w| *w != id);
                }
            }
            Task::Road { .. } => {
                let w = self.worker(id);
                if let (Some(end), Some(road)) = (w.promised, w.location)
                    && let Some(r) = self.as_road(road)
                {
                    let (from, to) = (r.flags[usize::from(end)], r.flags[usize::from(end ^ 1)]);
                    self.cancel_pickup(from, to);
                }
            }
            Task::Attack(_) | Task::Defense(_) | Task::Fight | Task::BattleMove => self.fight_ends(id, &task),
            Task::Shipping { .. } if self.worker(id).location.is_none() => {
                for class in Class::BOTH {
                    self.set_worker_economy(id, class, None);
                }
            }
            _ => {}
        }
        true
    }

    pub(crate) fn done(&mut self, id: Id) {
        self.pop(id);
        self.bob_acts(id, NEXT);
    }

    fn drop_transfer(&mut self, id: Id) {
        if let Some(t) = self.worker_mut(id).transfer.take() {
            self.transfer_failed(t);
        }
    }

    pub(crate) fn signal(&mut self, id: Id, signal: Signal) {
        if self.as_bob(id).is_none() {
            return;
        }
        if signal == Signal::Transfer && self.bob(id).tasks.contains(&Task::GoHome) {
            self.offer_worker(id, false);
        }
        self.bob_mut(id).signal = signal;
        self.bob_acts(id, NEXT);
    }

    pub(crate) fn heard(&mut self, id: Id) -> Signal {
        std::mem::take(&mut self.bob_mut(id).signal)
    }

    fn quiet(&self, id: Id) -> bool {
        self.bob(id).signal == Signal::None
    }

    pub(crate) fn reset_tasks(&mut self, id: Id) {
        while self.pop(id) {}
        let b = self.bob_mut(id);
        b.signal = Signal::None;
        b.act = b.act.wrapping_add(1);
        self.bob_acts(id, NEXT);
    }

    pub(crate) fn has_task(&self, id: Id, fits: impl Fn(&Task) -> bool) -> bool {
        self.bob(id).tasks.iter().any(fits)
    }

    pub(crate) fn top(&mut self, id: Id) -> &mut Task {
        self.bob_mut(id).tasks.last_mut().expect("a task")
    }

    /// Something went wrong; the task below shall know.
    pub(crate) fn fail(&mut self, id: Id) {
        self.signal(id, Signal::Fail);
        self.done(id);
    }

    // ------------------------------------------------------------ standing and walking

    pub(crate) fn show(&mut self, id: Id, animation: AnimationId) {
        let time = self.time;
        let b = self.bob_mut(id);
        if b.animation != animation {
            (b.animation, b.since) = (animation, time);
        }
    }

    pub(crate) fn worker_animation(&self, id: Id, name: &str) -> AnimationId {
        animation(&self.data.workers[self.worker(id).kind.index()].object, name)
    }

    pub(crate) fn stand(&mut self, id: Id) {
        let a = match &self.bob(id).job {
            Job::Worker(w) => match &w.soldier {
                Some(s) => self.soldier_stands(w.kind, s),
                None => self.worker_animation(id, "idle"),
            },
            Job::Critter(c) => animation(&self.data.critters[c.kind.index()].object, "idle"),
            Job::Ship(s) => animation(&self.data.ships[s.kind.index()].object, "idle"),
        };
        self.show(id, a);
    }

    fn walk_animation(&self, id: Id, dir: Dir) -> AnimationId {
        // (from north-east on there, from west on here)
        let d = (dir as usize + 4) % 6;
        match &self.bob(id).job {
            Job::Critter(c) => self.data.critters[c.kind.index()].walk[d],
            Job::Ship(s) => self.data.ships[s.kind.index()].sail[d],
            Job::Worker(w) => match &w.soldier {
                Some(s) => self.soldier_walks(w.kind, s, d),
                None if w.ware.is_some() => self.data.workers[w.kind.index()].walk_loaded[d],
                None => self.data.workers[w.kind.index()].walk[d],
            },
        }
    }

    /// Where it can go: bits of [`caps`].
    pub(crate) fn moves_on(&self, id: Id) -> u8 {
        match &self.bob(id).job {
            Job::Worker(w) if w.ferry.is_some() => caps::SWIM | caps::WALK,
            Job::Worker(_) => caps::WALK,
            Job::Ship(_) => caps::SWIM,
            Job::Critter(c) => {
                let object = &self.data.critters[c.kind.index()].object;
                let swims = self.data.attribute("swimming").is_some_and(|a| object.attributes.binary_search(&a).is_ok());
                if swims { caps::SWIM } else { caps::WALK }
            }
        }
    }

    /// Not to be seen: it is in a building.
    pub(crate) fn hide(&mut self, id: Id) {
        self.show(id, NO_ANIMATION);
    }

    pub(crate) fn wait_there(&mut self, id: Id, animation: AnimationId, time: i32) {
        self.show(id, animation);
        self.push(id, Task::Idle(time));
    }

    pub(crate) fn wait_idle(&mut self, id: Id, time: i32) {
        self.stand(id);
        self.push(id, Task::Idle(time));
    }

    fn do_idle(&mut self, id: Id) {
        let quiet = self.quiet(id);
        let Task::Idle(left) = self.top(id) else { return };
        let left = std::mem::take(left);
        if left == 0 || !quiet {
            self.done(id);
        } else if left > 0 {
            self.bob_acts(id, left as u32);
        } else {
            self.sleep(id);
        }
    }

    pub(crate) fn set_position(&mut self, id: Id, p: Pt) {
        let old = self.bob(id).at;
        let owner = self.owner(id);
        self.ground[old].bobs.retain(|b| *b != id);
        self.ground[p].bobs.insert(0, id);
        self.bob_mut(id).at = p;
        if owner > 0 {
            let vision = self.vision(id);
            self.see(owner, p, vision);
            self.unsee(owner, old, vision);
        }
    }

    pub(crate) fn start_move(&mut self, id: Id, dir: Dir, force: bool) {
        let from = self.bob(id).at;
        let to = self.ground.next(from, dir);
        if !force {
            let c = self.moves_on(id);
            let fine = self.ground[to].caps & c != 0 || (self.ground.walkable(to) && self.ground[from].caps & c & caps::SWIM != 0);
            if !fine {
                return self.signal(id, Signal::Fail);
            }
        }
        if self.blocked(id, to, true) && !force {
            return self.signal(id, Signal::Blocked);
        }
        let time = self.ground.cost(from, dir) as u32;
        let (now, walk) = (self.time, self.walk_animation(id, dir));
        let b = self.bob_mut(id);
        (b.walking, b.walk) = (Some(dir), (now, now + time));
        self.set_position(id, to);
        self.show(id, walk);
        self.push_in(id, Task::Move, time);
    }

    fn do_move(&mut self, id: Id) {
        let time = self.time;
        let b = self.bob_mut(id);
        if b.walk.1 <= time {
            b.walking = None;
            self.done(id);
        } else {
            let left = b.walk.1 - time;
            self.bob_acts(id, left);
        }
    }

    fn do_path(&mut self, id: Id) {
        let quiet = self.quiet(id);
        let Task::Path { dirs, at, force, most } = self.top(id) else { return };
        if !quiet || usize::from(*at) >= dirs.len() || Some(*at) == *most {
            return self.done(id);
        }
        let dir = dirs[usize::from(*at)];
        let last = usize::from(*at) + 1 == dirs.len();
        let force = *force == Force::All || (*force == Force::Last && last);
        if self.ship_held_up(id, dir) {
            return;
        }
        if let Task::Path { at, .. } = self.top(id) {
            *at += 1;
        }
        self.start_move(id, dir, force);
    }

    /// `persist`: give up if it takes longer than so many times the straight
    /// way.
    pub(crate) fn walk_to(&mut self, id: Id, to: Pt, persist: i32, force: Force, most: Option<u16>) -> bool {
        /// Nodes that others block, before it goes through them after all.
        const DETOURS: usize = 12;
        let from = self.bob(id).at;
        let c = self.moves_on(id);
        let wish = Wish { persist, ..Default::default() };
        let steps = if force == Force::Last { Steps::Onto { caps: c, last: true } } else { Steps::Usual(c) };
        let Some(mut path) = self.ground.path(from, to, steps, wish) else { return false };
        if force == Force::No {
            let direct = path.clone();
            let mut not = HashSet::new();
            for i in 0..=DETOURS {
                let mut p = from;
                let before = not.len();
                for d in &path.dirs {
                    p = self.ground.next(p, *d);
                    if p != to && self.blocked(id, p, false) {
                        not.insert(p);
                    }
                }
                if not.len() == before {
                    break;
                }
                match self.ground.path(from, to, Steps::Except(c, &not), wish) {
                    Some(other) if i < DETOURS => path = other,
                    _ => {
                        path = direct;
                        break;
                    }
                }
            }
        }
        self.push(id, Task::Path { dirs: path.dirs, at: 0, force, most });
        true
    }

    pub(crate) fn walk_dirs(&mut self, id: Id, dirs: Vec<Dir>) {
        self.push(id, Task::Path { dirs, at: 0, force: Force::No, most: None });
    }

    /// Along the road to one of its points. `false`: it is there.
    pub(crate) fn walk_road(&mut self, id: Id, road: Id, to: usize) -> bool {
        let r = self.road(road);
        let at = self.bob(id).at;
        let Some(here) = r.index(at) else { return false };
        if here == to {
            return false;
        }
        let dirs = if here < to { r.dirs[here..to].to_vec() } else { r.dirs[to..here].iter().rev().map(|d| d.opposite()).collect() };
        self.walk_dirs(id, dirs);
        true
    }

    // ------------------------------------------------------------ belonging somewhere

    pub(crate) fn set_location(&mut self, id: Id, location: Option<Id>) {
        let old = self.worker(id).location;
        if old == location {
            return;
        }
        if let Some(o) = old {
            self.place_loses(o, id);
        }
        self.worker_mut(id).location = location;
        match location.and_then(|l| self.base(l)).map(|b| b.economies) {
            Some(economies) => {
                for class in Class::BOTH {
                    self.set_worker_economy(id, class, economies[class as usize]);
                }
                self.place_gets(location.expect("a place"), id);
            }
            // (those on a ship belong to it)
            None if self.has_task(id, |t| matches!(t, Task::Shipping { .. })) => {}
            None => {
                for class in Class::BOTH {
                    self.set_worker_economy(id, class, None);
                }
                self.signal(id, Signal::Location);
            }
        }
    }

    fn place_gets(&mut self, place: Id, worker: Id) {
        if let Some(b) = self.base_mut(place) {
            b.workers.push(worker);
        }
        if self.as_building(place).is_some() {
            self.building_gets(place, worker);
        }
    }

    fn place_loses(&mut self, place: Id, worker: Id) {
        let take = |b: &mut Base| {
            if let Some(i) = b.workers.iter().position(|w| *w == worker) {
                b.workers.swap_remove(i);
            }
        };
        match self.things.get(place).map(|t| &t.what) {
            Some(What::Road(_)) => self.road_loses(place, worker),
            Some(What::Building(_)) => return self.building_loses(place, worker),
            _ => {}
        }
        if let Some(b) = self.base_mut(place) {
            take(b);
        }
    }

    pub(crate) fn set_worker_economy(&mut self, id: Id, class: Class, economy: Option<Id>) {
        let w = self.worker(id);
        let (old, ware, supply, n) = (w.economies[class as usize], w.ware, w.supply, w.kind.index());
        // (no economy hands out ferries)
        if old == economy || (class == Class::Workers && w.ferry.is_some()) {
            return;
        }
        self.worker_mut(id).economies[class as usize] = economy;
        if class == Class::Wares {
            if let Some(ware) = ware {
                self.set_ware_economy(ware, economy);
            }
            return;
        }
        if let Some(e) = old {
            self.economy_remove(e, n, 1);
            if supply {
                self.remove_supply(e, Supply::Worker(id));
            }
        }
        if let Some(e) = economy {
            if supply {
                self.add_supply(e, Supply::Worker(id));
            }
            let other = self.worker(id).economies[Class::Wares as usize];
            self.economy_add(e, n, 1, other);
        }
    }

    fn offer_worker(&mut self, id: Id, on: bool) {
        let w = self.worker_mut(id);
        if std::mem::replace(&mut w.supply, on) == on {
            return;
        }
        if let Some(e) = w.economies[Class::Workers as usize] {
            if on { self.add_supply(e, Supply::Worker(id)) } else { self.remove_supply(e, Supply::Worker(id)) }
        }
    }

    pub(crate) fn carry(&mut self, id: Id, ware: Id) {
        if let Some(old) = self.worker_mut(id).ware.replace(ware) {
            self.remove(old);
        }
        self.set_ware_location(ware, Some(id));
        self.update_ware(ware);
    }

    /// Takes the ware out of its hands.
    pub(crate) fn unload(&mut self, id: Id) -> Option<Id> {
        let ware = self.worker_mut(id).ware.take()?;
        self.set_ware_location(ware, None);
        Some(ware)
    }

    pub(crate) fn incorporate(&mut self, id: Id) {
        match self.worker(id).location {
            Some(l) if self.as_building(l).is_some_and(|b| b.warehouse().is_some()) => self.warehouse_takes(l, id),
            _ => self.signal(id, Signal::Fail),
        }
    }

    /// What a building or flag is there, big ones only at their corner.
    pub(crate) fn standing(&self, p: Pt) -> Option<(Id, Kind)> {
        self.ground[p].standing.map(|s| (s.id, s.kind))
    }

    pub(crate) fn is_warehouse(&self, id: Id) -> bool {
        self.as_building(id).is_some_and(|b| b.warehouse().is_some())
    }

    /// It learns from its work.
    pub(crate) fn gain_experience(&mut self, id: Id) {
        let kind = self.worker(id).kind;
        let Some((next, needed)) = self.data.workers[kind.index()].becomes else { return };
        let w = self.worker_mut(id);
        w.experience += 1;
        if w.experience < needed {
            return;
        }
        (w.kind, w.experience) = (next, 0);
        let economies = w.economies;
        if let Some(e) = economies[Class::Workers as usize] {
            self.economy_remove(e, kind.index(), 1);
            self.economy_add(e, next.index(), 1, economies[Class::Wares as usize]);
        }
    }

    // ------------------------------------------------------------ usual tasks of workers

    fn find_task(&mut self, id: Id) {
        if self.as_ferry(id).is_some() {
            return self.start_adrift(id);
        }
        if self.as_soldier(id).is_some_and(|s| s.health == 0) {
            return self.start_dying(id);
        }
        if let Some(l) = self.worker(id).location {
            let houses = self.worker(id).economies[1].and_then(|e| self.economy(e)).is_some_and(|e| !e.warehouses.is_empty());
            if houses || self.as_building(l).is_some() {
                return self.push(id, Task::GoHome);
            }
            self.set_location(id, None);
        }
        self.start_fugitive(id);
    }

    fn start_fugitive(&mut self, id: Id) {
        let until = self.time + 120_000 + 200 * self.rand(600);
        self.push(id, Task::Fugitive { until });
    }

    pub(crate) fn start_work(&mut self, id: Id) {
        self.push(id, Task::Work(Progress::New));
    }

    fn do_work(&mut self, id: Id) {
        let heard = self.heard(id);
        let Task::Work(p) = self.top(id) else { return };
        if *p == Progress::Runs {
            *p = if heard == Signal::Fail { Progress::Failed } else { Progress::New };
        }
        let failed = *p == Progress::Failed;
        let Some(building) = self.worker(id).location.filter(|l| self.as_building(*l).is_some()) else { return self.done(id) };
        if self.standing(self.bob(id).at).map(|s| s.0) != Some(building) {
            return self.push(id, Task::Return { drop: false });
        }
        *self.top(id) = Task::Work(Progress::Runs);
        if !self.building_work(building, id, !failed) {
            self.hide(id);
            self.sleep(id);
        }
    }

    /// The building has something new to do.
    pub(crate) fn update_work(&mut self, id: Id) {
        if matches!(self.as_bob(id).and_then(|b| b.tasks.last()), Some(Task::Work(_))) {
            self.signal(id, Signal::Update);
        }
    }

    fn do_return(&mut self, id: Id, drop: bool) {
        if self.bob(id).signal == Signal::Location {
            return self.done(id);
        }
        self.heard(id);
        let Some(location) = self.worker(id).location else { return self.done(id) };
        let at = self.bob(id).at;
        if let Some((there, kind)) = self.standing(at) {
            if there == location {
                if kind == Kind::Building {
                    self.hide(id);
                }
                return self.done(id);
            }
            if kind == Kind::Flag && self.flag(there).building == Some(location) {
                if drop && self.flag(there).free()
                    && let Some(ware) = self.unload(id)
                {
                    self.flag_add_ware(there, ware);
                    self.stand(id);
                    return self.bob_acts(id, 20);
                }
                if matches!(self.data.buildings[self.building(location).kind.index()].kind, BuildingKind::DismantleSite) {
                    self.set_location(id, None);
                    return self.done(id);
                }
                return self.start_move(id, Dir::NW, true);
            }
        }
        let flag = self.base_flag(location).expect("every place has a flag");
        let to = self.flag(flag).at;
        if !self.walk_to(id, to, 15, Force::No, None) {
            let kind = self.worker(id).kind;
            self.tell(self.owner(id), News::WorkerLost(kind), Some(at));
            self.set_location(id, None);
            self.done(id);
        }
    }

    fn do_go_home(&mut self, id: Id) {
        let Some(location) = self.worker(id).location else {
            self.signal(id, Signal::Location);
            return self.done(id);
        };
        match self.bob(id).signal {
            Signal::None => {}
            Signal::Fail | Signal::Cancel | Signal::Transfer => {
                self.heard(id);
            }
            _ => return self.done(id),
        }
        if self.is_warehouse(location) {
            self.offer_worker(id, false);
            return self.incorporate_soon(id);
        }
        if let Some(t) = self.worker_mut(id).transfer.take() {
            self.done(id);
            return self.start_transfer_task(id, t);
        }
        if self.as_building(location).is_some() {
            return self.push(id, Task::Leave { building: location, change: true });
        }
        if self.worker(id).economies[1].and_then(|e| self.economy(e)).is_none_or(|e| e.warehouses.is_empty()) {
            return self.done(id);
        }
        self.offer_worker(id, true);
        self.wait_idle(id, 1000);
    }

    pub(crate) fn start_transfer_task(&mut self, id: Id, transfer: Id) {
        let busy = self.has_task(id, |t| matches!(t, Task::GoHome | Task::Transfer));
        self.drop_transfer(id);
        self.worker_mut(id).transfer = Some(transfer);
        if busy {
            self.signal(id, Signal::Transfer);
        } else {
            self.push(id, Task::Transfer);
        }
    }

    fn do_transfer(&mut self, id: Id) {
        let Some(mut location) = self.worker(id).location else {
            self.signal(id, Signal::Location);
            return self.done(id);
        };
        let Some(transfer) = self.worker(id).transfer else { return self.fail(id) };
        match self.bob(id).signal {
            Signal::None => {}
            Signal::Road | Signal::Fail | Signal::Transfer | Signal::Wakeup => {
                self.heard(id);
            }
            Signal::Blocked => {
                self.heard(id);
                return self.wait_idle(id, 500);
            }
            _ => return self.done(id),
        }
        let at = self.bob(id).at;
        if let Some(b) = self.as_building(location) {
            if b.at != at {
                return self.push(id, Task::Leave { building: location, change: true });
            }
        } else if let Some(f) = self.as_flag(location) {
            let there = self.standing(at).map(|s| s.0);
            if there != Some(location) {
                if there.is_some() && there == f.building {
                    location = there.expect("a building");
                    self.set_location(id, Some(location));
                } else {
                    return self.set_location(id, None);
                }
            }
        }
        let next = match self.next_step(transfer, location) {
            Ok(Some(next)) => next,
            Ok(None) => {
                self.worker_mut(id).transfer = None;
                self.done(id);
                return self.transfer_finished(transfer);
            }
            Err(()) => {
                self.worker_mut(id).transfer = None;
                self.fail(id);
                return self.transfer_failed(transfer);
            }
        };
        if self.as_building(location).is_some() {
            if self.as_dock(next).is_some() {
                return self.start_shipping(id, next);
            }
            return self.push(id, Task::Leave { building: location, change: true });
        }
        if self.as_flag(location).is_some() {
            if self.as_building(next).is_some() {
                self.start_move(id, Dir::NW, true);
            } else if self.as_flag(next).is_some() {
                let Some(road) = self.land_road(location, next) else { return self.set_location(id, None) };
                let r = self.road(road);
                let to = if r.flags[1] == next { r.dirs.len() } else { 0 };
                self.set_location(id, Some(road));
                self.walk_road(id, road, to);
            } else {
                self.set_location(id, Some(next));
                self.stand(id);
                self.bob_acts(id, NEXT);
            }
            return;
        }
        // on a road
        let r = self.road(location);
        let to = if next == r.flags[0] { 0 } else { r.dirs.len() };
        if r.flags.contains(&next) && self.walk_road(id, location, to) {
            return;
        }
        self.set_location(id, Some(next));
        self.stand(id);
        self.bob_acts(id, NEXT);
    }

    pub(crate) fn start_dropoff(&mut self, id: Id, ware: Id) {
        self.carry(id, ware);
        self.push(id, Task::Dropoff);
    }

    fn do_dropoff(&mut self, id: Id) {
        if !self.quiet(id) || self.worker(id).location.is_none() {
            return self.done(id);
        }
        let Some((there, kind)) = self.standing(self.bob(id).at) else { return self.done(id) };
        if self.worker(id).ware.is_some() {
            if kind == Kind::Building {
                let flag = self.building(there).flag;
                if !self.wait_for_room(id, flag) {
                    // (it still belongs to the building)
                    self.push(id, Task::Leave { building: there, change: false });
                }
                return;
            }
            if kind != Kind::Flag {
                return self.done(id);
            }
            if self.flag(there).free() {
                if let Some(ware) = self.unload(id) {
                    self.flag_add_ware(there, ware);
                }
                self.stand(id);
                return self.bob_acts(id, 50);
            }
            return self.start_move(id, Dir::NW, true);
        }
        if kind == Kind::Flag {
            return self.start_move(id, Dir::NW, true);
        }
        if self.is_warehouse(there) {
            return self.incorporate_soon(id);
        }
        self.done(id);
    }

    fn do_fetch(&mut self, id: Id, been: bool) {
        let Some(employer) = self.worker(id).location else { return self.done(id) };
        if self.bob(id).signal == Signal::Location {
            return self.done(id);
        }
        let there = self.standing(self.bob(id).at);
        if self.worker(id).ware.is_none() && !been {
            if let Some((building, Kind::Building)) = there {
                return self.push(id, Task::Leave { building, change: false });
            }
            *self.top(id) = Task::Fetch { been: true };
            let Some((flag, Kind::Flag)) = there else { return self.done(id) };
            if let Some(ware) = self.fetch_from(flag, employer) {
                self.carry(id, ware);
            }
            self.stand(id);
            return self.bob_acts(id, 20);
        }
        let building = match there {
            Some((_, Kind::Flag)) => return self.start_move(id, Dir::NW, true),
            Some((b, Kind::Building)) => b,
            _ => return self.done(id),
        };
        if let Some(ware) = self.unload(id) {
            if self.ware_next(ware) == Some(building) {
                self.ware_enters(ware, building);
            } else {
                self.done(id);
                return self.start_dropoff(id, ware);
            }
        }
        if self.is_warehouse(building) {
            return self.incorporate_soon(id);
        }
        self.done(id);
    }

    /// `false`: there is room.
    pub(crate) fn wait_for_room(&mut self, id: Id, flag: Id) -> bool {
        if self.flag(flag).free() {
            return false;
        }
        self.push(id, Task::Wait { flag });
        self.flag_mut(flag).queue.push(id);
        true
    }

    fn do_wait(&mut self, id: Id) {
        match self.bob(id).signal {
            Signal::None => self.sleep(id),
            Signal::Wakeup => {
                self.heard(id);
                self.done(id);
            }
            _ => self.done(id),
        }
    }

    pub(crate) fn start_leave(&mut self, id: Id, change: bool) {
        if let Some(building) = self.worker(id).location {
            self.push(id, Task::Leave { building, change });
        }
    }

    fn do_leave(&mut self, id: Id, _: Id, change: bool) {
        match self.bob(id).signal {
            Signal::None => {}
            Signal::Wakeup => {
                self.heard(id);
            }
            _ => return self.done(id),
        }
        let Some(b) = self.worker(id).location.filter(|l| self.as_building(*l).is_some()) else { return self.done(id) };
        let (flag, at) = (self.building(b).flag, self.building(b).at);
        if self.bob(id).at == at {
            if !self.may_leave(b, id) {
                return self.sleep(id);
            }
            if change {
                self.set_location(id, Some(flag));
            }
            return self.start_move(id, Dir::SE, true);
        }
        if change {
            self.set_location(id, Some(flag));
        }
        let to = self.flag(flag).at;
        if self.bob(id).at == to {
            return self.done(id);
        }
        if !self.walk_to(id, to, 0, Force::No, None) {
            self.set_location(id, None);
            self.done(id);
        }
    }

    fn do_fugitive(&mut self, id: Id, until: u32) {
        if !self.quiet(id) {
            return self.done(id);
        }
        let owner = self.owner(id);
        if let Some(l) = self.worker(id).location {
            if self.owner(l) == owner && self.is_warehouse(l) {
                return self.incorporate_soon(id);
            }
            self.set_location(id, None);
            self.heard(id);
        }
        let at = self.bob(id).at;
        let home = |s: &State, f: Id| {
            s.owner(f) == owner && s.economy_of(f, Class::Workers).and_then(|e| s.economy(e)).is_some_and(|e| !e.warehouses.is_empty())
        };
        if let Some((flag, Kind::Flag)) = self.standing(at)
            && home(self, flag)
        {
            self.set_location(id, Some(flag));
            if self.flag(flag).free()
                && let Some(ware) = self.unload(id)
            {
                self.flag_add_ware(flag, ware);
            }
            return self.done(id);
        }
        let vision = self.vision(id).max(1);
        let far = 4 * vision;
        let mut best: Option<(u32, Pt)> = None;
        for (p, r) in std::iter::once((at, 0)).chain(self.ground.size.rings(at, far)) {
            if self.ground.flag(p).is_some_and(|f| home(self, f)) {
                best = Some((r, p));
                break;
            }
        }
        if let Some((d, _)) = best
            && d > vision
            && self.rand(far) >= far - (d - vision)
        {
            best = None;
        }
        if let Some((_, p)) = best
            && self.walk_to(id, p, 0, Force::No, Some(4))
        {
            return;
        }
        if until < self.time {
            return self.destroy_soon(id);
        }
        let p = self.random_place(at, vision);
        if !self.walk_to(id, p, 4, Force::No, None) {
            self.wait_idle(id, 50);
        }
    }

    pub(crate) fn random_place(&mut self, center: Pt, radius: u32) -> Pt {
        let r = radius as i32;
        let (x, y) = (self.rand(2 * radius + 1) as i32 - r, self.rand(2 * radius + 1) as i32 - r);
        self.ground.size.wrap(i32::from(center.x) + x, i32::from(center.y) + y)
    }

    pub(crate) fn start_release(&mut self, id: Id) {
        self.push(id, Task::Release);
    }

    /// Away from its place of work, by order.
    pub(crate) fn evict(&mut self, id: Id) {
        let Some(building) = self.worker(id).location.filter(|l| self.as_building(*l).is_some()) else { return };
        let b = self.bob(id);
        let works = b.tasks.iter().any(|t| matches!(t, Task::Work(_))) || matches!(b.tasks[..], [Task::Idle(_)]);
        if !works || self.worker(id).soldier.is_some() {
            return;
        }
        self.worker_evicted(building);
        self.reset_tasks(id);
        let flag = self.building(building).flag;
        self.set_location(id, Some(flag));
        self.push(id, Task::Return { drop: true });
    }

    // ------------------------------------------------------------ carriers

    pub(crate) fn start_road_work(&mut self, id: Id) {
        self.worker_mut(id).promised = None;
        self.push(id, Task::Road { ready: false });
    }

    /// A ware waits at this end. `false`: somebody else has to fetch it.
    pub(crate) fn offer_ware(&mut self, id: Id, end: u8) -> bool {
        if self.worker(id).promised.is_some() {
            return false;
        }
        if let Some(Task::Transport { from }) = self.bob(id).tasks.iter().find(|t| matches!(t, Task::Transport { .. })) {
            let from = *from;
            if from == Some(end) || (from.is_none() && self.nearest_end(id) != end) {
                return false;
            }
        }
        self.worker_mut(id).promised = Some(end);
        match self.bob(id).tasks.last() {
            Some(Task::Road { .. }) => self.signal(id, Signal::Ware),
            Some(Task::Wait { .. }) => self.signal(id, Signal::Wakeup),
            _ => {}
        }
        true
    }

    fn nearest_end(&self, id: Id) -> u8 {
        let Some(r) = self.worker(id).location.and_then(|l| self.as_road(l)) else { return 0 };
        let at = self.bob(id).at;
        let i = r.index(at).or_else(|| r.index(self.ground.next(at, Dir::SE))).unwrap_or(0);
        let time = |from: usize, to: usize| -> i32 {
            let step = |i: usize, back: bool| {
                if back { self.ground.cost(r.points[i + 1], r.dirs[i].opposite()) } else { self.ground.cost(r.points[i], r.dirs[i]) }
            };
            if from < to { (from..to).map(|i| step(i, false)).sum() } else { (to..from).map(|i| step(i, true)).sum() }
        };
        (time(i, r.dirs.len()) < time(i, 0)).into()
    }

    fn do_road(&mut self, id: Id, ready: bool) {
        match self.bob(id).signal {
            Signal::None => {}
            Signal::Road | Signal::Ware => {
                self.heard(id);
            }
            Signal::Blocked => {
                self.heard(id);
                self.stand(id);
                return self.bob_acts(id, 250);
            }
            _ => return self.done(id),
        }
        let Some(road) = self.worker(id).location.filter(|l| self.as_road(*l).is_some()) else { return self.done(id) };
        let flags = self.road(road).flags;
        if self.worker(id).promised.is_none() {
            let waits = [self.has_pending(flags[0], flags[1]), self.has_pending(flags[1], flags[0])];
            let end = match waits {
                [true, true] => Some(self.nearest_end(id)),
                [true, false] => Some(0),
                [false, true] => Some(1),
                [false, false] => None,
            };
            if let Some(e) = end {
                self.worker_mut(id).promised = end;
                self.promise_pickup(flags[usize::from(e)], flags[usize::from(e ^ 1)]);
            }
        }
        if let Some(end) = self.worker(id).promised {
            *self.top(id) = Task::Road { ready: !ready };
            if ready {
                return self.push(id, Task::Transport { from: Some(end) });
            }
            self.stand(id);
            return self.bob_acts(id, 50);
        }
        let idle = self.road(road).idle;
        if self.walk_road(id, road, idle) {
            return;
        }
        self.stand(id);
        *self.top(id) = Task::Road { ready: true };
        self.charge_road(road);
        // (that may have been the end of the animal's work)
        let r = self.road(road);
        if r.busy {
            let wait = (r.wallet.max(0) as u32 + 2) * 500;
            self.bob_acts(id, wait);
        } else if self.bob(id).signal == Signal::None {
            self.sleep(id);
        }
    }

    fn do_transport(&mut self, id: Id, from: Option<u8>) {
        match self.bob(id).signal {
            Signal::None => {}
            Signal::Road => {
                self.heard(id);
            }
            Signal::Blocked => {
                self.heard(id);
                self.stand(id);
                return self.bob_acts(id, 250);
            }
            _ => return self.done(id),
        }
        let Some(road) = self.worker(id).location.filter(|l| self.as_road(*l).is_some()) else {
            self.signal(id, Signal::Cancel);
            return self.done(id);
        };
        let flags = self.road(road).flags;
        let Some(from) = from else { return self.deliver(id, flags) };
        let (here, there) = (flags[usize::from(from)], flags[usize::from(from ^ 1)]);
        let ends = [0, self.road(road).dirs.len()];
        let Some(ware) = self.worker(id).ware else {
            // fetch it
            if self.walk_road(id, road, ends[usize::from(from)]) {
                return;
            }
            self.worker_mut(id).promised = None;
            if !self.pick_up(id, road, here, there) {
                self.done(id);
            }
            return;
        };
        let into = self.ware_next(ware).filter(|n| *n != there && self.base_flag(*n) == Some(there));
        if into.is_some() && !self.road(road).waterway {
            self.pay_road_for_building(road);
            if !self.walk_road(id, road, ends[usize::from(from ^ 1)]) {
                *self.top(id) = Task::Transport { from: None };
                self.start_move(id, Dir::NW, true);
            }
            return;
        }
        if !self.flag(there).free() && self.swap_or_wait(id, road, from) {
            return;
        }
        if self.walk_road(id, road, ends[usize::from(from ^ 1)]) {
            return;
        }
        // put it down, and take another one along
        let mut other = None;
        if self.worker(id).promised == Some(from ^ 1) {
            other = self.fetch_from(there, here);
            if other.is_none() && !self.flag(there).free() {
                self.worker_mut(id).promised = None;
                self.stand(id);
                return self.bob_acts(id, 20);
            }
            self.worker_mut(id).promised = None;
            *self.top(id) = Task::Transport { from: Some(from ^ 1) };
        }
        if let Some(ware) = self.unload(id) {
            self.flag_add_ware(there, ware);
        }
        match other {
            Some(ware) => {
                self.pay_road(road, self.waiting_for(there, here));
                self.carry(id, ware);
                self.stand(id);
                self.bob_acts(id, 20);
            }
            None => self.done(id),
        }
    }

    fn pick_up(&mut self, id: Id, road: Id, here: Id, there: Id) -> bool {
        let Some(ware) = self.fetch_from(here, there) else { return false };
        self.pay_road(road, self.waiting_for(here, there));
        self.carry(id, ware);
        self.stand(id);
        self.bob_acts(id, 20);
        true
    }

    /// In the building, or on the way back to the road.
    fn deliver(&mut self, id: Id, flags: [Id; 2]) {
        match self.standing(self.bob(id).at) {
            Some((_, Kind::Flag)) => self.done(id),
            Some((building, Kind::Building)) => {
                let flag = self.building(building).flag;
                while let Some(ware) = self.worker(id).ware {
                    if self.ware_next(ware) == Some(building) {
                        self.unload(id);
                        self.ware_enters(ware, building);
                    } else {
                        // it has changed its mind
                        *self.top(id) = Task::Transport { from: Some((flag == flags[0]).into()) };
                        break;
                    }
                }
                self.start_move(id, Dir::SE, true);
            }
            _ => self.set_location(id, None),
        }
    }

    /// The flag is full: put the ware down when another one is taken from
    /// there. `true`: waits.
    fn swap_or_wait(&mut self, id: Id, road: Id, from: u8) -> bool {
        if self.worker(id).promised == Some(from ^ 1) {
            return false;
        }
        let flags = self.road(road).flags;
        let (here, there) = (flags[usize::from(from)], flags[usize::from(from ^ 1)]);
        if self.has_pending(there, here) {
            self.promise_pickup(there, here);
            self.worker_mut(id).promised = Some(from ^ 1);
            return false;
        }
        // one step before the flag
        let steps = self.road(road).dirs.len();
        let place = if from == 0 { steps - 1 } else { 1 };
        if !self.walk_road(id, road, place) {
            return self.wait_for_room(id, there);
        }
        true
    }
}

/// How long a way takes on flat land, as a measure.
pub const STEP_MS: i32 = STEP;
