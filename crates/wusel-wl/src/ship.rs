// Copyright (C) 2002-2026 by the Widelands Development Team
//
// Ported from Widelands (https://github.com/widelands/widelands), commit 9746dcea8b5c
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Ships: they carry wares and workers between ports, and on an expedition
//! they look for places where a new port can stand.

use crate::arena::Id;
use crate::bob::{Job, Signal, Task};
use crate::building::Former;
use crate::fleet::{Load, Member};
use crate::ground::{Dir, Kind, Pt, Steps, Wish, caps};
use crate::immovable::{NO_ANIMATION, animation};
use crate::player::{News, Sea};
use crate::state::{Class, State};
use serde::{Deserialize, Serialize};
use wusel_formats_wl::model::{Item, ShipId};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Goal {
    Dock(Id),
    /// Follows it.
    Ship(Id),
    /// The water beside a port space.
    Space(Pt),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Phase {
    /// Works for its fleet.
    #[default]
    Transport,
    // on an expedition
    Waiting,
    Scouting,
    SpaceFound,
    /// Unloads for the new port.
    Landing,
    // and nobody can help it any more
    Doomed,
    Sinking,
}

/// An expedition.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Voyage {
    /// Places in sight where a port can stand, the last one found last.
    pub spaces: Vec<Pt>,
    pub course: Option<Dir>,
    /// Around an island: clockwise or not.
    pub around: Option<bool>,
    /// Where it began to sail around.
    begin: Option<Pt>,
    /// For everything on board.
    economies: [Id; 2],
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Ship {
    pub kind: ShipId,
    pub name: String,
    pub economies: [Option<Id>; 2],
    pub fleet: Option<Id>,
    /// The dock it comes from.
    pub(crate) last: Option<Id>,
    pub goal: Option<Goal>,
    /// The player wants to know when it is there.
    tell: bool,
    pub loads: Vec<Load>,
    pub capacity: u32,
    pub phase: Phase,
    pub voyage: Option<Box<Voyage>>,
}

const IDLE: i32 = 1500;
const SINKS: i32 = 3000;
/// So near is near enough to another ship.
const BESIDE: u32 = 4;
/// Steps after which it looks again where the other one is.
const FOLLOW: usize = 4;

impl State {
    pub fn as_ship(&self, id: Id) -> Option<&Ship> {
        match &self.as_bob(id)?.job {
            Job::Ship(s) => Some(s),
            _ => None,
        }
    }

    /// The oldest one first.
    pub fn ships(&self, player: u8) -> impl Iterator<Item = Id> + '_ {
        self.things().filter(move |(id, t)| t.owner == player && self.as_ship(*id).is_some()).map(|t| t.0)
    }

    #[track_caller]
    pub(crate) fn ship(&self, id: Id) -> &Ship {
        self.as_ship(id).expect("a ship")
    }

    #[track_caller]
    pub(crate) fn ship_mut(&mut self, id: Id) -> &mut Ship {
        match &mut self.bob_mut(id).job {
            Job::Ship(s) => s,
            _ => panic!("no ship"),
        }
    }

    pub(crate) fn create_ship(&mut self, owner: u8, kind: ShipId, at: Pt) -> Id {
        let name = self.pick_ship_name(owner);
        let capacity = self.data.ships[kind.index()].capacity;
        let ship = Ship {
            kind,
            name,
            economies: [None; 2],
            fleet: None,
            last: None,
            goal: None,
            tell: false,
            loads: Vec::new(),
            capacity,
            phase: Phase::Transport,
            voyage: None,
        };
        let id = self.new_bob(owner, Job::Ship(Box::new(ship)), at);
        self.found_fleet(owner, Member::Ship(id));
        self.ship_tells(id, Sea::NewShip);
        self.note_deed(crate::scripted::Deed::ShipBuilt { player: owner, ship: id });
        id
    }

    pub(crate) fn clean_ship(&mut self, id: Id) {
        if let Some(f) = self.ship(id).fleet {
            self.fleet_loses_ship(f, id);
        }
        for l in std::mem::take(&mut self.ship_mut(id).loads) {
            self.remove(l.what);
        }
        self.end_voyage(id);
    }

    fn ship_tells(&mut self, id: Id, what: Sea) {
        let (owner, at) = (self.owner(id), self.bob(id).at);
        self.tell(owner, News::Sea(what), Some(at));
    }

    // ------------------------------------------------------------ what is on board

    pub(crate) fn set_ship_economy(&mut self, id: Id, class: Class, economy: Option<Id>) {
        self.ship_mut(id).economies[class as usize] = economy;
        for l in self.ship(id).loads.clone() {
            if self.as_worker(l.what).is_some() {
                self.set_worker_economy(l.what, class, economy);
            } else if class == Class::Wares && self.as_ware(l.what).is_some() {
                self.set_ware_economy(l.what, economy);
            }
        }
    }

    pub(crate) fn ship_gets(&mut self, id: Id, load: Load) {
        self.ship_mut(id).loads.push(load);
        if self.as_ware(load.what).is_some() {
            self.set_ware_location(load.what, Some(id));
            return;
        }
        self.set_location(load.what, None);
        for class in Class::BOTH {
            let e = self.ship(id).economies[class as usize];
            self.set_worker_economy(load.what, class, e);
        }
    }

    /// Everything for this dock, and what does not know where to go.
    fn unload_ship(&mut self, id: Id, dock: Id) {
        let port = self.dock(dock).port;
        let loads = &mut self.ship_mut(id).loads;
        let (off, stay): (Vec<Load>, Vec<Load>) = loads.iter().partition(|l| l.to.is_none_or(|to| to == dock));
        *loads = stay;
        for l in off {
            self.go_ashore(l, port);
        }
    }

    /// Workers on board just sit there.
    fn passengers(&mut self, id: Id, task: Task) {
        for l in self.ship(id).loads.clone() {
            if self.as_worker(l.what).is_some() {
                self.reset_tasks(l.what);
                self.hide(l.what);
                self.push(l.what, task.clone());
            }
        }
    }

    // ------------------------------------------------------------ workers at sea

    /// Waits for a ship, and on it until it is there.
    pub(crate) fn start_shipping(&mut self, worker: Id, dock: Id) {
        self.push(worker, Task::Shipping { ended: false });
        self.dock_gets(dock, worker);
    }

    pub(crate) fn end_shipping(&mut self, worker: Id) {
        for t in &mut self.bob_mut(worker).tasks {
            if let Task::Shipping { ended } = t {
                *ended = true;
            }
        }
        self.signal(worker, Signal::Wakeup);
    }

    pub(crate) fn do_shipping(&mut self, worker: Id, ended: bool) {
        self.heard(worker);
        match self.worker(worker).location {
            None if !ended => {}
            Some(dock) if !ended && self.as_dock(dock).is_some() => self.update_load(dock, worker),
            _ => return self.done(worker),
        }
        self.hide(worker);
        self.push(worker, Task::Idle(-1));
    }

    // ------------------------------------------------------------ where it goes

    pub(crate) fn set_goal(&mut self, id: Id, goal: Option<Goal>) {
        let s = self.ship_mut(id);
        (s.goal, s.tell) = (goal, false);
        self.wake_ship(id);
    }

    fn wake_ship(&mut self, id: Id) {
        if self.has_task(id, |t| matches!(t, Task::Ship { .. })) {
            self.signal(id, Signal::Wakeup);
        }
    }

    fn sail(&mut self, id: Id, dirs: Vec<Dir>) {
        self.push(id, Task::Path { dirs, at: 0, force: crate::bob::Force::No, most: None });
    }

    /// `false`: something is in the way now.
    fn sail_to_dock(&mut self, id: Id, dock: Id) -> bool {
        if let Some(dirs) = self.way_to_dock(id, dock) {
            self.sail(id, dirs);
            return true;
        }
        if let Some(f) = self.ship(id).fleet.or_else(|| self.dock(dock).fleet) {
            self.split_fleet(f);
            self.ship_tells(id, Sea::FleetSplit);
        }
        false
    }

    /// Two ships that meet on a node get out of each other's way.
    pub(crate) fn ship_held_up(&mut self, id: Id, dir: Dir) -> bool {
        if self.as_ship(id).is_none() || self.rand(8) != 0 {
            return false;
        }
        let at = self.bob(id).at;
        if !self.ground[at].bobs.iter().any(|b| *b != id && self.as_ship(*b).is_some()) {
            return false;
        }
        let wait = (self.rand(3) as i32 + 1) * 5000;
        let sails = self.ship_sails(id, dir);
        self.wait_there(id, sails, wait);
        true
    }

    pub(crate) fn ship_sails(&self, id: Id, dir: Dir) -> u16 {
        // (from north-east on there, from west on here)
        self.data.ships[self.ship(id).kind.index()].sail[(dir as usize + 4) % 6]
    }

    // ------------------------------------------------------------ its task

    pub(crate) fn do_ship(&mut self, id: Id, stepped: bool) {
        match self.heard(id) {
            Signal::None | Signal::Wakeup => {}
            Signal::Cancel => {
                // the expedition is over
                self.done(id);
                let dock = self.ship(id).fleet.and_then(|f| self.fleet(f)?.ports.first().copied());
                if let Some(d) = dock {
                    self.sail_to_dock(id, d);
                }
                return;
            }
            _ => return self.fail(id),
        }
        if self.ship(id).tell {
            self.look_for_goal(id);
        }
        match self.ship(id).phase {
            Phase::Transport => {
                if self.goal_dock(id).is_some() {
                    return self.transport(id);
                }
            }
            Phase::Waiting | Phase::Scouting | Phase::SpaceFound => {
                if self.explore_sea(id) {
                    return;
                }
            }
            Phase::Landing => {}
            Phase::Doomed => {
                let sinks = animation(&self.data.ships[self.ship(id).kind.index()].object, "sinking");
                if sinks != NO_ANIMATION {
                    self.ship_mut(id).phase = Phase::Sinking;
                    return self.wait_there(id, sinks, SINKS);
                }
                return self.destroy_soon(id);
            }
            Phase::Sinking => return self.destroy_soon(id),
        }
        if stepped {
            self.wake_ships_near(id);
            *self.top(id) = Task::Ship { stepped: false };
            return self.bob_acts(id, 25);
        }
        match self.ship(id).phase {
            Phase::Transport => self.keep_clear(id),
            Phase::Scouting => self.scout_on(id),
            Phase::Landing => self.land(id),
            _ => self.wait_idle(id, IDLE),
        }
    }

    fn wake_ships_near(&mut self, id: Id) {
        let at = self.bob(id).at;
        let near: Vec<Id> = self.bobs(at, 1).filter(|b| *b != id && self.as_ship(*b).is_some()).collect();
        for s in near {
            self.wake_ship(s);
        }
    }

    fn step_ship(&mut self, id: Id, dir: Dir) {
        *self.top(id) = Task::Ship { stepped: true };
        self.start_move(id, dir, false);
    }

    fn look_for_goal(&mut self, id: Id) {
        let at = self.bob(id).at;
        let there = match self.ship(id).goal {
            Some(Goal::Dock(d)) => self.as_dock(d).map(|d| d.points.contains(&at)),
            Some(Goal::Ship(s)) => self.as_ship(s).map(|_| self.ground.distance(at, self.bob(s).at) <= BESIDE),
            Some(Goal::Space(p)) => Some(self.ground.docks(p, true).contains(&at)),
            None => None,
        };
        let news = match there {
            None => Sea::GoalGone,
            Some(true) => Sea::Arrived,
            Some(false) => return,
        };
        let s = self.ship_mut(id);
        s.tell = false;
        if news == Sea::GoalGone {
            s.goal = None;
        }
        self.ship_tells(id, news);
    }

    /// For the fleet, to the dock where it is sent.
    fn transport(&mut self, id: Id) {
        let goal = self.goal_dock(id).expect("a goal");
        let at = self.bob(id).at;
        if self.dock(goal).points.contains(&at) {
            self.ship_mut(id).last = Some(goal);
            self.unload_ship(id, goal);
            self.ship_arrives(id, goal);
            self.stand(id);
            return self.bob_acts(id, 20);
        }
        let last = self.ship(id).last.filter(|l| *l != goal && self.as_dock(*l).is_some());
        let way = last.zip(self.ship(id).fleet).and_then(|(l, f)| Some((f, self.sea_way(f, l, goal)?)));
        if let Some((f, (from, dirs))) = way {
            // the usual way between them
            let mut points = vec![from];
            for d in &dirs {
                points.push(self.ground.next(points[points.len() - 1], *d));
            }
            if let Some(i) = points.iter().position(|p| *p == at) {
                if points[i + 1..].iter().any(|p| !self.ground.swimmable(*p)) {
                    self.sail_anew(f, goal);
                    if last.is_some_and(|l| self.sea_way(f, l, goal).is_none()) {
                        self.split_fleet(f);
                        self.ship_tells(id, Sea::FleetSplit);
                    }
                    self.stand(id);
                    return self.bob_acts(id, 100);
                }
                return self.sail(id, dirs[i..].to_vec());
            }
            let far = |i: usize| self.ground.distance(at, points[i]) as usize;
            let mut nearest = 0;
            let mut meet = None;
            for i in 0..points.len() {
                if far(i) < far(nearest) {
                    nearest = i;
                }
                if i == nearest + far(nearest) {
                    meet = Some(points[i]);
                }
            }
            let meet = meet.and_then(|p| self.ground.path(at, p, Steps::Usual(caps::SWIM), Wish::default()));
            if let Some(p) = meet {
                return self.sail(id, p.dirs);
            }
            self.ship_mut(id).last = None;
        }
        if !self.sail_to_dock(id, goal) {
            self.stand(id);
            self.bob_acts(id, 250);
        }
    }

    /// Off the shore and away from others while there is nothing to do.
    fn keep_clear(&mut self, id: Id) {
        let at = self.bob(id).at;
        let crowd = |s: &State, p: Pt| {
            let ships = s.ground[p].bobs.iter().filter(|b| **b != id && s.as_ship(**b).is_some()).count() as u32;
            3 * ships + if s.ground.walkable(p) { 10 } else { 0 }
        };
        let here = crowd(self, at);
        let around = Dir::ALL.map(|d| crowd(self, self.ground.next(at, d)));
        let most = around.iter().copied().max().unwrap_or(0).max(here);
        if most == 0 {
            return self.wait_idle(id, -1);
        }
        let stay = 10 * (most - here);
        let chances: Vec<u32> = (0..6).map(|i| (10 * (most - around[i])).saturating_sub(around[(i + 1) % 6] + around[i])).collect();
        let all = stay + chances.iter().sum::<u32>();
        if all > 0 {
            let mut choice = self.rand(all);
            if choice >= stay {
                choice -= stay;
                for (i, c) in chances.iter().enumerate() {
                    if choice < *c {
                        if self.ground.swimmable(self.ground.next(at, Dir::ALL[i])) {
                            return self.step_ship(id, Dir::ALL[i]);
                        }
                        break;
                    }
                    choice -= c;
                }
            }
        }
        self.wait_idle(id, IDLE);
    }

    // ------------------------------------------------------------ expeditions

    pub(crate) fn start_voyage(&mut self, id: Id) {
        let owner = self.owner(id);
        let economies = Class::BOTH.map(|c| self.create_economy(owner, c));
        self.ship_mut(id).voyage = Some(Box::new(Voyage { spaces: Vec::new(), course: None, around: None, begin: None, economies }));
        self.ship_mut(id).phase = Phase::Waiting;
        self.leave_fleet(id);
        self.passengers(id, Task::Idle(-1));
        self.ship_tells(id, Sea::Expedition);
    }

    /// Its own economies count now.
    fn leave_fleet(&mut self, id: Id) {
        if let Some(f) = self.ship(id).fleet {
            self.fleet_loses_ship(f, id);
        }
        if let Some(own) = self.ship(id).voyage.as_ref().map(|v| v.economies) {
            for class in Class::BOTH {
                self.set_ship_economy(id, class, Some(own[class as usize]));
            }
        }
    }

    fn end_voyage(&mut self, id: Id) {
        if let Some(v) = self.ship_mut(id).voyage.take() {
            for e in v.economies {
                self.economies.remove(e);
            }
        }
    }

    fn may_swim(&self, id: Id, dir: Dir) -> bool {
        self.ground.swimmable(self.ground.next(self.bob(id).at, dir))
    }

    /// Where it could go now.
    pub fn open_water(&self, id: Id) -> [bool; 6] {
        Dir::ALL.map(|d| self.may_swim(id, d))
    }

    /// `true`: it is on its way to a goal of the player.
    fn explore_sea(&mut self, id: Id) -> bool {
        let at = self.bob(id).at;
        match self.ship(id).goal {
            Some(Goal::Space(p)) => {
                let docks = self.ground.docks(p, true);
                if docks.contains(&at) {
                    self.ship_mut(id).goal = None;
                    self.wait_idle(id, 250);
                    return true;
                }
                if let Some(p) = docks.first().and_then(|d| self.ground.path(at, *d, Steps::Usual(caps::SWIM), Wish::default())) {
                    self.sail(id, p.dirs);
                    return true;
                }
                self.no_way(id);
            }
            Some(Goal::Dock(d)) if self.as_dock(d).is_some() => {
                if self.dock(d).points.contains(&at) {
                    let s = self.ship_mut(id);
                    (s.last, s.phase) = (Some(d), Phase::Waiting);
                    self.wait_idle(id, 250);
                } else if !self.sail_to_dock(id, d) {
                    self.no_way(id);
                    self.wait_idle(id, 250);
                }
                return true;
            }
            Some(Goal::Ship(s)) if self.as_ship(s).is_some() => {
                let to = self.bob(s).at;
                if self.ground.distance(at, to) <= BESIDE {
                    self.wait_idle(id, 250);
                    return true;
                }
                if let Some(mut p) = self.ground.path(at, to, Steps::Usual(caps::SWIM), Wish::default()) {
                    p.dirs.truncate(FOLLOW);
                    self.sail(id, p.dirs);
                    return true;
                }
                self.ship_mut(id).goal = None;
            }
            Some(_) => self.ship_mut(id).goal = None,
            None => {}
        }
        match self.ship(id).phase {
            Phase::Scouting => self.look_for_spaces(id),
            Phase::SpaceFound => {
                self.space_still_free(id);
            }
            _ => {}
        }
        false
    }

    fn no_way(&mut self, id: Id) {
        let s = self.ship_mut(id);
        s.goal = None;
        if std::mem::take(&mut s.tell) {
            self.ship_tells(id, Sea::NoWay);
        }
    }

    /// Goes on along the coast, or straight ahead.
    fn scout_on(&mut self, id: Id) {
        let at = self.bob(id).at;
        let v = self.ship(id).voyage.as_deref().expect("an expedition").clone();
        let open = self.open_water(id);
        let swims = |d: Dir| open[d as usize];
        let Some(clockwise) = v.around else {
            if let Some(d) = v.course.filter(|d| swims(*d)) {
                return self.step_ship(id, d);
            }
            self.ship_mut(id).phase = Phase::Waiting;
            self.ship_tells(id, Sea::Coast);
            return self.wait_idle(id, IDLE);
        };
        if open == [true; 6] {
            // to the coast first
            let near = |d: &Dir| self.ground.size.neighbours(self.ground.next(at, *d)).iter().any(|p| !self.ground.swimmable(*p));
            // (from north-east on)
            return match Dir::NE.around().into_iter().find(near) {
                Some(d) => self.step_ship(id, d),
                None => {
                    self.ship_mut(id).phase = Phase::Waiting;
                    self.wait_idle(id, IDLE);
                }
            };
        }
        if open == [false; 6] {
            self.ship_mut(id).phase = Phase::Waiting;
            return self.wait_idle(id, IDLE);
        }
        let mut back = match v.course {
            // with the land beside it
            None => {
                self.voyage_mut(id).begin = Some(at);
                Dir::SE.around().into_iter().find(|d| !swims(*d)).expect("there is a coast")
            }
            Some(_) if v.begin == Some(at) => {
                self.ship_mut(id).phase = Phase::Waiting;
                self.ship_tells(id, Sea::Around);
                return self.wait_idle(id, IDLE);
            }
            Some(d) => d.opposite(),
        };
        loop {
            back = back.turn(if clockwise { 5 } else { 1 });
            if swims(back) {
                break;
            }
        }
        self.voyage_mut(id).course = Some(back);
        self.step_ship(id, back);
    }

    fn voyage_mut(&mut self, id: Id) -> &mut Voyage {
        self.ship_mut(id).voyage.as_mut().expect("an expedition")
    }

    /// Whether a port can be put up there, also when trees are in the way.
    pub fn port_fits(&self, player: u8, p: Pt) -> bool {
        use Dir::*;
        if !self.ground.port_spaces.contains(&p) || self.ground.region(p, 2).any(|q| ![0, player].contains(&self.ground[q].owner)) {
            return false;
        }
        if self.ground[p].caps & caps::SIZE == caps::BIG && !self.ground.docks(p, false).is_empty() {
            return true;
        }
        let free = |q: Pt, size: u8| match self.ground[q].standing {
            None => true,
            Some(s) => self.as_immovable(s.id).is_some_and(|i| s.size <= size || self.data.immovables[i.kind.index()].terrain_affinity.is_some()),
        };
        let go = |dirs: &[Dir]| dirs.iter().fold(p, |q, d| self.ground.next(q, *d));
        self.ground.region(p, 1).all(|q| free(q, 0))
            && [&[W, SW][..], &[W, W], &[W, NW], &[NW, NW], &[NW, NE], &[NE, NE], &[NE, E]].iter().all(|dirs| free(go(dirs), 1))
    }

    fn look_for_spaces(&mut self, id: Id) {
        let (at, owner, range) = (self.bob(id).at, self.owner(id), self.vision(id));
        let sent = self.ship(id).goal.is_some();
        let mut known = std::mem::take(&mut self.voyage_mut(id).spaces);
        known.retain(|p| self.ground.distance(at, *p) <= range && self.port_fits(owner, *p));
        let mut stops = false;
        let mut near: Vec<Pt> = self.ground.port_spaces.iter().copied().filter(|p| self.ground.distance(at, *p) <= range).collect();
        near.sort_by_key(|p| (self.ground.distance(at, *p), p.y, p.x));
        for p in near {
            if !self.port_fits(owner, p) || known.contains(&p) {
                continue;
            }
            known.push(p);
            let spaces = &mut self.players[usize::from(owner)].spaces;
            if !spaces.contains(&p) {
                spaces.push(p);
                self.ship_tells(id, Sea::SpaceFound);
                stops = !sent;
            } else if !sent {
                self.ship_tells(id, Sea::SpaceSeen);
                stops = true;
            }
        }
        self.voyage_mut(id).spaces = known;
        if stops {
            self.ship_mut(id).phase = Phase::SpaceFound;
        }
    }

    fn space_still_free(&mut self, id: Id) -> bool {
        let owner = self.owner(id);
        let Some(p) = self.ship(id).voyage.as_ref().and_then(|v| v.spaces.last().copied()) else { return false };
        if self.port_fits(owner, p) {
            return true;
        }
        self.ship_mut(id).phase = Phase::Waiting;
        self.voyage_mut(id).spaces.clear();
        self.ship_tells(id, Sea::SpaceLost);
        false
    }

    /// Everything goes to the new port's building site.
    fn land(&mut self, id: Id) {
        let owner = self.owner(id);
        let (port, builder) = (self.tribe(owner).port, self.tribe(owner).builder);
        let place = self.ship(id).voyage.as_ref().and_then(|v| v.spaces.last().copied());
        let site = place.and_then(|p| self.standing(p)).map(|s| s.0).filter(|s| {
            let fits = |b: &crate::building::Building| b.construction().is_some_and(|c| c.done == 0 && c.becomes == port);
            self.owner(*s) == owner && self.as_building(*s).is_some_and(fits)
        });
        if let Some(site) = site {
            for l in std::mem::take(&mut self.ship_mut(id).loads) {
                if let Some(kind) = self.as_ware(l.what).map(|w| w.kind) {
                    self.remove(l.what);
                    let b = self.building(site);
                    match b.queue(Item::Ware(kind)).filter(|n| b.queues[*n].filled() < b.queues[*n].wanted) {
                        Some(n) => self.fill_queue(site, n, self.building(site).queues[n].filled() + 1),
                        None => self.add_spare(site, vec![(kind, 1)]),
                    }
                } else if self.as_worker(l.what).is_some() {
                    self.set_location(l.what, Some(site));
                    let at = self.building(site).at;
                    self.set_position(l.what, at);
                    self.reset_tasks(l.what);
                    self.hide(l.what);
                    match self.site(site).request.filter(|_| self.worker(l.what).kind == builder) {
                        Some(r) => {
                            self.drop_request(r);
                            self.builder_came(site, l.what);
                        }
                        None => self.push(l.what, Task::Idle(-1)),
                    }
                }
            }
        } else {
            self.ship_tells(id, Sea::SiteLost);
        }
        self.ship_mut(id).phase = Phase::Transport;
        self.back_to_fleet(id);
        self.passengers(id, Task::Shipping { ended: false });
        self.wait_idle(id, IDLE);
        if site.is_none() {
            self.signal(id, Signal::Cancel);
        }
    }

    fn back_to_fleet(&mut self, id: Id) {
        for class in Class::BOTH {
            self.set_ship_economy(id, class, None);
        }
        self.end_voyage(id);
        self.ship_mut(id).goal = None;
        self.found_fleet(self.owner(id), Member::Ship(id));
    }

    // ------------------------------------------------------------ orders

    pub(crate) fn may_command(&self, id: Id) -> bool {
        self.as_ship(id).is_some_and(|s| matches!(s.phase, Phase::Waiting | Phase::Scouting | Phase::SpaceFound))
    }

    /// Straight ahead, or it waits.
    pub(crate) fn set_course(&mut self, id: Id, course: Option<Dir>) {
        let v = self.voyage_mut(id);
        (v.course, v.around, v.begin) = (course, None, None);
        let found = !v.spaces.is_empty();
        self.ship_mut(id).phase = match course {
            Some(_) => Phase::Scouting,
            None if found => Phase::SpaceFound,
            None => Phase::Waiting,
        };
        self.set_goal(id, None);
    }

    pub(crate) fn sail_around(&mut self, id: Id, clockwise: bool) {
        let v = self.voyage_mut(id);
        (v.course, v.around, v.begin) = (None, Some(clockwise), None);
        self.ship_mut(id).phase = Phase::Scouting;
        self.set_goal(id, None);
    }

    pub(crate) fn send_ship(&mut self, id: Id, goal: Option<Goal>) -> bool {
        let (owner, at) = (self.owner(id), self.bob(id).at);
        let fits = match goal {
            None => true,
            Some(Goal::Dock(d)) => self.as_dock(d).is_some() && self.owner(d) == owner,
            Some(Goal::Ship(s)) => s != id && self.as_ship(s).is_some() && (self.owner(s) == owner || self.sees(owner, self.bob(s).at)),
            Some(Goal::Space(p)) => self.players[usize::from(owner)].spaces.contains(&p) && self.ground.size.contains(at),
        };
        if fits {
            let v = self.voyage_mut(id);
            (v.course, v.around, v.begin) = (None, None, None);
            self.ship_mut(id).phase = if goal.is_some() { Phase::Scouting } else { Phase::Waiting };
            self.set_goal(id, goal);
            self.ship_mut(id).tell = goal.is_some();
        }
        fits
    }

    pub(crate) fn land_here(&mut self, id: Id) -> bool {
        const AROUND: u32 = 3;
        if self.ship(id).phase != Phase::SpaceFound || !self.space_still_free(id) {
            return false;
        }
        let Some(p) = self.voyage_mut(id).spaces.last().copied() else { return false };
        let owner = self.owner(id);
        let port = self.tribe(owner).port;
        let site = self.force_site(owner, p, vec![Former::Building(port)]);
        self.building_mut(site).blocked = true;
        let all: Vec<Id> = self.ground.region(p, AROUND).filter_map(|q| self.ground[q].standing).filter(|s| s.kind == Kind::Nature).map(|s| s.id).collect();
        for i in all {
            let rock = self.known.rocks.is_some_and(|a| self.has_attribute(i, a));
            let tree = self.as_immovable(i).is_some_and(|i| self.data.immovables[i.kind.index()].terrain_affinity.is_some());
            if rock || tree {
                self.remove(i);
            }
        }
        self.ship_mut(id).phase = Phase::Landing;
        self.wake_ship(id);
        true
    }

    /// With everything on board to the nearest port of its own.
    pub(crate) fn cancel_voyage(&mut self, id: Id) -> bool {
        if !self.may_command(id) {
            return false;
        }
        let voyage = self.ship_mut(id).voyage.take();
        let old = self.ship(id).phase;
        self.ship_mut(id).phase = Phase::Transport;
        self.ship_mut(id).goal = None;
        self.passengers(id, Task::Shipping { ended: false });
        for class in Class::BOTH {
            self.set_ship_economy(id, class, None);
        }
        self.found_fleet(self.owner(id), Member::Ship(id));
        self.ship_mut(id).voyage = voyage;
        let home = self.ship(id).fleet.and_then(|f| self.fleet(f)).is_some_and(|f| !f.ports.is_empty());
        if !home {
            // there is no port left
            self.ship_mut(id).phase = if old == Phase::Scouting { Phase::Waiting } else { old };
            self.leave_fleet(id);
            self.passengers(id, Task::Idle(-1));
            return false;
        }
        self.end_voyage(id);
        self.signal(id, Signal::Cancel);
        true
    }

    pub(crate) fn sink_ship(&mut self, id: Id) -> bool {
        if matches!(self.ship(id).phase, Phase::Landing | Phase::Doomed | Phase::Sinking) {
            return false;
        }
        self.ship_mut(id).phase = Phase::Doomed;
        self.wake_ship(id);
        true
    }

    // ------------------------------------------------------------ for start conditions and scripts

    /// On random water near which a port can stand.
    pub(crate) fn random_sea(&mut self) -> Option<Pt> {
        const TRIES: u32 = 20_000;
        let docks: Vec<Pt> = self.ground.port_spaces.iter().flat_map(|p| self.ground.docks(*p, false)).collect();
        for _ in 0..TRIES {
            let (x, y) = (self.rand(self.ground.size.w.into()), self.rand(self.ground.size.h.into()));
            let p = Pt::new(x as u16, y as u16);
            let reaches = |d: &Pt| self.ground.path(p, *d, Steps::Usual(caps::SWIM), Wish::default()).is_some();
            if self.ground[p].max_caps & caps::SWIM != 0 && docks.iter().any(reaches) {
                return Some(p);
            }
        }
        None
    }

    /// What a port costs and a builder, and more on top of it.
    pub(crate) fn make_expedition(&mut self, id: Id, more: &[(Item, u32)]) {
        let (owner, at) = (self.owner(id), self.bob(id).at);
        let tribe = self.tribe(owner);
        let (builder, port) = (tribe.builder, tribe.port);
        let cost = self.data.buildings[port.index()].buildcost.clone().unwrap_or_default();
        let wares = cost.into_iter().map(|(w, n)| (Item::Ware(w), n));
        let all: Vec<(Item, u32)> = wares.chain([(Item::Worker(builder), 1)]).chain(more.iter().copied()).collect();
        for (item, n) in all {
            for _ in 0..n {
                let what = match item {
                    Item::Ware(w) => self.create_ware(w),
                    Item::Worker(w) => self.create_worker(owner, w, at, None),
                };
                self.ship_gets(id, Load { what, to: None });
            }
        }
        self.set_goal(id, None);
        self.start_voyage(id);
    }

    pub(crate) fn launch_expeditions(&mut self, owner: u8, ships: &[Vec<(Item, u32)>]) {
        let kind = self.tribe(owner).ship;
        let port = self.tribe(owner).port;
        let cost: u32 = self.data.buildings[port.index()].buildcost.iter().flatten().map(|c| c.1).sum();
        for more in ships {
            let Some(at) = self.random_sea() else {
                self.tell(owner, News::NoRoom, None);
                return;
            };
            let ship = self.create_ship(owner, kind, at);
            self.ship_mut(ship).capacity = 1 + cost + more.iter().map(|m| m.1).sum::<u32>();
            self.make_expedition(ship, more);
        }
    }
}
