// Copyright (C) 2002-2026 by the Widelands Development Team
//
// Ported from Widelands (https://github.com/widelands/widelands), commit 9746dcea8b5c
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Flags and the roads between them.

use crate::arena::Id;
use crate::bob::{Signal, Task};
use crate::economy::{Priority, Purpose};
use crate::ground::{Dir, Kind, Pt, caps};
use crate::state::{Class, State, What};
use serde::{Deserialize, Serialize};
use wusel_formats_wl::model::{Item};

/// What flags, roads and buildings have in common: who belongs to them, and
/// their two economies.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Base {
    pub workers: Vec<Id>,
    pub economies: [Option<Id>; 2],
}

/// Wares that fit on a flag.
pub const CAPACITY: usize = 8;
pub const MAX_PRIORITY: u8 = 16;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Waiting {
    pub ware: Id,
    /// Nobody has promised yet to fetch it.
    pub pending: bool,
    pub priority: u8,
    /// Where it goes from here: a flag or the building.
    pub next: Option<Id>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum FlagJob {
    Geologist(Id),
    Scout,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Flag {
    pub base: Base,
    pub at: Pt,
    pub building: Option<Id>,
    /// By direction.
    pub roads: [Option<Id>; 6],
    pub wares: Vec<Waiting>,
    /// Workers who want to put something down.
    pub queue: Vec<Id>,
    pub jobs: Vec<FlagJob>,
    /// The nearest warehouse, by class.
    pub centers: [Option<Id>; 2],
    recall: Option<Id>,
    act_pending: bool,
}

pub const ANIMAL_PRICE: i32 = 600;
pub const MAX_WALLET: i32 = ANIMAL_PRICE * 5 / 2;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Carriers {
    pub request: Option<Id>,
    pub carrier: Option<Id>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Road {
    pub base: Base,
    /// Start and end.
    pub flags: [Id; 2],
    /// In which direction it leaves them.
    pub leaves: [Dir; 2],
    pub dirs: Vec<Dir>,
    /// One more than steps.
    pub points: Vec<Pt>,
    /// Milliseconds from the start, and from the end.
    pub cost: [i32; 2],
    pub idle: usize,
    pub waterway: bool,
    /// The ferries for a waterway.
    pub(crate) boats: Option<Id>,
    pub busy: bool,
    /// Much traffic fills it, time empties it. It pays for the second carrier.
    pub wallet: i32,
    charged: u32,
    /// The usual carrier, and an animal for busy roads.
    pub carriers: Vec<Carriers>,
}

impl Flag {
    pub fn free(&self) -> bool {
        self.wares.len() < CAPACITY
    }
}

impl Road {
    pub fn index(&self, p: Pt) -> Option<usize> {
        self.points.iter().position(|q| *q == p)
    }

    pub fn other(&self, flag: Id) -> Id {
        if self.flags[0] == flag { self.flags[1] } else { self.flags[0] }
    }
}

impl State {
    pub(crate) fn base(&self, id: Id) -> Option<&Base> {
        match &self.things.get(id)?.what {
            What::Flag(f) => Some(&f.base),
            What::Road(r) => Some(&r.base),
            What::Building(b) => Some(&b.base),
            What::Dock(d) => Some(&d.base),
            _ => None,
        }
    }

    pub(crate) fn base_mut(&mut self, id: Id) -> Option<&mut Base> {
        match &mut self.things.get_mut(id)?.what {
            What::Flag(f) => Some(&mut f.base),
            What::Road(r) => Some(&mut r.base),
            What::Building(b) => Some(&mut b.base),
            What::Dock(d) => Some(&mut d.base),
            _ => None,
        }
    }

    pub fn economy_of(&self, id: Id, class: Class) -> Option<Id> {
        match self.as_ship(id) {
            Some(s) => s.economies[class as usize],
            None => self.base(id)?.economies[class as usize],
        }
    }

    /// The flag by which it takes part in the economy.
    pub fn base_flag(&self, id: Id) -> Option<Id> {
        match &self.things.get(id)?.what {
            What::Flag(_) => Some(id),
            What::Road(r) => Some(r.flags[0]),
            What::Building(b) => Some(b.flag),
            What::Dock(d) => self.as_building(d.port).map(|b| b.flag),
            _ => None,
        }
    }

    /// Changes the economy of a flag, road or building and of all that hangs
    /// on it.
    pub(crate) fn set_economy(&mut self, id: Id, class: Class, economy: Option<Id>) {
        if self.economy_of(id, class) == economy {
            return;
        }
        let c = class as usize;
        if matches!(self.thing(id).map(|t| &t.what), Some(What::Building(_))) {
            self.building_leaves_economy(id, class);
        }
        let base = self.base_mut(id).expect("something with an economy");
        base.economies[c] = economy;
        for w in base.workers.clone() {
            self.set_worker_economy(w, class, economy);
        }
        match &self.things.get(id).expect("it is there").what {
            What::Flag(f) => {
                let (wares, building, roads) = (f.wares.clone(), f.building, f.roads);
                let jobs: Vec<Id> = f.jobs.iter().filter_map(|j| if let FlagJob::Geologist(r) = j { Some(*r) } else { None }).collect();
                if class == Class::Wares {
                    for w in wares {
                        self.set_ware_economy(w.ware, economy);
                    }
                } else {
                    for r in jobs {
                        self.set_request_economy(r, economy);
                    }
                }
                if let Some(b) = building {
                    self.set_economy(b, class, economy);
                }
                for r in roads.into_iter().flatten() {
                    self.set_economy(r, class, economy);
                }
            }
            What::Road(r) => {
                if class == Class::Workers {
                    let requests: Vec<Id> = r.carriers.iter().filter_map(|c| c.request).collect();
                    for r in requests {
                        self.set_request_economy(r, economy);
                    }
                }
            }
            What::Building(_) => {
                self.building_joins_economy(id, class);
                if let Some(d) = self.dock_of(id) {
                    self.set_economy(d, class, economy);
                }
            }
            What::Dock(d) => {
                let (waiting, fleet) = (d.waiting.clone(), d.fleet);
                if class == Class::Wares {
                    for l in waiting {
                        if self.as_ware(l.what).is_some() {
                            self.set_ware_economy(l.what, economy);
                        }
                    }
                }
                if let Some(f) = fleet {
                    self.fleet_economy(f, class);
                }
            }
            _ => {}
        }
    }

    // ------------------------------------------------------------ flags

    /// Where a road runs, it is cut in two.
    pub(crate) fn create_flag(&mut self, owner: u8, at: Pt) -> Id {
        let road = self.ground[at].standing.filter(|s| matches!(s.kind, Kind::Road | Kind::Waterway)).map(|s| s.id);
        let flag = Flag {
            base: Base::default(),
            at,
            building: None,
            roads: [None; 6],
            wares: Vec::new(),
            queue: Vec::new(),
            jobs: Vec::new(),
            centers: [None; 2],
            recall: None,
            act_pending: false,
        };
        let id = self.add(owner, What::Flag(flag));
        for class in Class::BOTH {
            let known = road.and_then(|r| self.economy_of(r, class));
            let economy = known.unwrap_or_else(|| self.create_economy(owner, class));
            self.economy_add_flag(economy, id);
        }
        if let Some(r) = road {
            self.unmark_road(r);
        }
        self.place(id, at, Kind::Flag, 1, true);
        if let Some(r) = road {
            self.split_road(r, id);
        }
        id
    }

    pub(crate) fn attach_building(&mut self, flag: Id, building: Id) {
        self.flag_mut(flag).building = Some(building);
        for class in Class::BOTH {
            self.set_economy(building, class, self.economy_of(flag, class));
        }
    }

    pub(crate) fn detach_building(&mut self, flag: Id) {
        if let Some(building) = self.flag(flag).building {
            for class in Class::BOTH {
                self.set_economy(building, class, None);
            }
            self.flag_mut(flag).building = None;
        }
    }

    fn attach_road(&mut self, flag: Id, dir: Dir, road: Id) {
        self.flag_mut(flag).roads[dir as usize] = Some(road);
        for class in Class::BOTH {
            self.set_economy(road, class, self.economy_of(flag, class));
        }
    }

    fn detach_road(&mut self, flag: Id, dir: Dir) {
        if let Some(road) = self.flag(flag).roads[dir as usize] {
            for class in Class::BOTH {
                self.set_economy(road, class, None);
            }
            self.flag_mut(flag).roads[dir as usize] = None;
        }
    }

    pub fn road_between(&self, a: Id, b: Id) -> Option<Id> {
        self.flag(a).roads.into_iter().flatten().find(|r| self.road(*r).flags.contains(&b))
    }

    /// Only where one can walk.
    pub(crate) fn land_road(&self, a: Id, b: Id) -> Option<Id> {
        self.flag(a).roads.into_iter().flatten().find(|r| !self.road(*r).waterway && self.road(*r).flags.contains(&b))
    }

    /// Nobody needs it: no building, and all roads lead to the same place.
    pub(crate) fn dead_end(&self, flag: Id) -> bool {
        let f = self.flag(flag);
        let mut others = f.roads.iter().flatten().map(|r| self.road(*r).other(flag));
        let first = others.next();
        f.building.is_none() && others.all(|o| Some(o) == first)
    }

    /// For tests: a new ware lies there.
    pub fn lay_ware(&mut self, flag: Id, kind: wusel_formats_wl::model::WareId) {
        let ware = self.create_ware(kind);
        self.flag_add_ware(flag, ware);
    }

    pub(crate) fn flag_add_ware(&mut self, flag: Id, ware: Id) {
        let mut priority = 0;
        if let Some(t) = self.ware(ware).transfer {
            let t = &self.transfers.get(t).expect("the ware's transfer");
            priority = match t.steps_left() {
                0..=2 => 2,
                3 => 1,
                _ => 0,
            };
            if let Some(r) = t.request {
                priority += self.request_priority(r).on_flags();
            }
        }
        self.flag_mut(flag).wares.push(Waiting { ware, pending: false, priority, next: None });
        self.set_ware_location(ware, Some(flag));
        self.update_ware(ware);
    }

    pub(crate) fn has_pending(&self, flag: Id, to: Id) -> bool {
        self.flag(flag).wares.iter().any(|w| w.pending && w.next == Some(to))
    }

    /// A carrier promises to fetch the most important one.
    pub(crate) fn promise_pickup(&mut self, flag: Id, to: Id) -> bool {
        let mut best: Option<(u8, usize)> = None;
        for (i, w) in self.flag_mut(flag).wares.iter_mut().enumerate() {
            if w.pending && w.next == Some(to) && best.is_none_or(|b| w.priority > b.0) {
                best = Some((w.priority, i));
                // who waits becomes more important
                w.priority = (w.priority + 1).min(MAX_PRIORITY.max(w.priority));
            }
        }
        if let Some((_, i)) = best {
            self.flag_mut(flag).wares[i].pending = false;
        }
        best.is_some()
    }

    pub(crate) fn cancel_pickup(&mut self, flag: Id, to: Id) {
        let wares = &self.flag(flag).wares;
        let promised = wares.iter().enumerate().filter(|(_, w)| !w.pending && w.next == Some(to));
        if let Some((i, _)) = promised.min_by_key(|(_, w)| w.priority) {
            let w = &mut self.flag_mut(flag).wares[i];
            w.pending = true;
            let ware = w.ware;
            self.update_ware(ware);
        }
    }

    pub(crate) fn wake_waiting(&mut self, flag: Id) {
        while !self.flag(flag).queue.is_empty() {
            let worker = self.flag_mut(flag).queue.remove(0);
            let waits = |b: &crate::bob::Bob| matches!(b.tasks.last(), Some(Task::Wait { .. }));
            if self.as_bob(worker).is_some_and(waits) {
                self.signal(worker, Signal::Wakeup);
                break;
            }
        }
    }

    pub(crate) fn fetch_from(&mut self, flag: Id, to: Id) -> Option<Id> {
        let wares = &self.flag(flag).wares;
        let fits = |w: &&Waiting| w.next == Some(to);
        let best = wares.iter().rposition(|w| fits(&w) && !w.pending).or_else(|| wares.iter().position(|w| fits(&w)))?;
        let ware = self.flag_mut(flag).wares.remove(best).ware;
        self.set_ware_location(ware, None);
        self.wake_waiting(flag);
        Some(ware)
    }

    pub(crate) fn waiting_for(&self, flag: Id, to: Id) -> i32 {
        self.flag(flag).wares.iter().filter(|w| w.next == Some(to)).count() as i32
    }

    pub(crate) fn flag_remove_ware(&mut self, flag: Id, ware: Id) {
        self.flag_mut(flag).wares.retain(|w| w.ware != ware);
        self.wake_waiting(flag);
    }

    /// Somebody shall take the ware to `next`; `None`: it stays.
    pub(crate) fn call_carrier(&mut self, flag: Id, ware: Id, next: Option<Id>) {
        let recall = self.flag(flag).recall;
        let Some(i) = self.flag(flag).wares.iter().position(|w| w.ware == ware) else { return };
        let w = &mut self.flag_mut(flag).wares[i];
        let Some(to) = next else {
            (w.next, w.pending) = (None, true);
            return;
        };
        if w.next == next && next != recall {
            return;
        }
        (w.next, w.pending) = (next, false);
        if self.flag(flag).building == next {
            if !self.fetch_for_building(to) {
                self.ware_stop(ware);
                self.update_ware(ware);
            }
            return;
        }
        for road in self.flag(flag).roads.into_iter().flatten() {
            let r = self.road(road);
            let end = usize::from(r.flags[0] != flag);
            if r.flags[1 - end] == to && self.tell_carriers(road, end as u8) {
                return;
            }
        }
        if let Some(w) = self.flag_mut(flag).wares.iter_mut().find(|w| w.ware == ware) {
            w.pending = true;
        }
    }

    /// After a road changed.
    pub(crate) fn update_wares(&mut self, flag: Id, other: Option<Id>) {
        self.flag_mut(flag).recall = other;
        let mut i = 0;
        while let Some(w) = self.as_flag(flag).and_then(|f| f.wares.get(i)) {
            let ware = w.ware;
            self.update_ware(ware);
            i += 1;
        }
        self.flag_mut(flag).recall = None;
    }

    pub(crate) fn clean_flag(&mut self, id: Id) {
        while let Some(job) = self.flag_mut(id).jobs.pop() {
            if let FlagJob::Geologist(r) = job {
                self.drop_request(r);
            }
        }
        while let Some(w) = self.flag_mut(id).wares.pop() {
            self.set_ware_location(w.ware, None);
            self.remove(w.ware);
        }
        if let Some(b) = self.flag(id).building {
            self.remove(b);
        }
        for i in 0..6 {
            if let Some(r) = self.flag(id).roads[i] {
                self.remove(r);
            }
        }
        for class in Class::BOTH {
            if let Some(e) = self.economy_of(id, class) {
                self.economy_remove_flag(e, id);
            }
        }
        let at = self.flag(id).at;
        self.ground.take(at, id);
        self.release_workers(id);
    }

    /// Everybody who belongs to it is on their own.
    pub(crate) fn release_workers(&mut self, id: Id) {
        while let Some(w) = self.base(id).and_then(|b| b.workers.first().copied()) {
            self.set_location(w, None);
        }
    }

    pub(crate) fn act_flag(&mut self, id: Id) {
        self.flag_mut(id).act_pending = false;
        let (at, player) = (self.flag(id).at, self.owner(id));
        let mut i = 0;
        while i < self.flag(id).jobs.len() {
            if matches!(self.flag(id).jobs[i], FlagJob::Scout) && self.send_scout(player, at, id) {
                self.flag_mut(id).jobs.remove(i);
            } else {
                i += 1;
            }
        }
        if self.flag(id).jobs.iter().any(|j| matches!(j, FlagJob::Scout)) {
            self.flag_acts(id, 1000);
        }
    }

    fn flag_acts(&mut self, id: Id, delay: u32) {
        if !std::mem::replace(&mut self.flag_mut(id).act_pending, true) {
            self.act_in(id, delay);
        }
    }

    pub(crate) fn call_geologist(&mut self, flag: Id) {
        let geologist = self.tribe(self.owner(flag)).geologist;
        let r = self.create_request(flag, Item::Worker(geologist), Purpose::FlagJob);
        self.flag_mut(flag).jobs.push(FlagJob::Geologist(r));
    }

    pub(crate) fn call_scout(&mut self, flag: Id) {
        self.flag_mut(flag).jobs.push(FlagJob::Scout);
        self.flag_acts(flag, 10);
    }

    // ------------------------------------------------------------ roads

    pub(crate) fn create_road(&mut self, start: Id, end: Id, dirs: Vec<Dir>, waterway: bool) -> Id {
        let owner = self.owner(start);
        // (a waterway has its ferry)
        let carriers = if waterway { 1 } else { self.tribe(owner).carriers.len() };
        let mut road = Road {
            base: Base::default(),
            flags: [start, end],
            leaves: [dirs[0], dirs[dirs.len() - 1].opposite()],
            dirs: Vec::new(),
            points: Vec::new(),
            cost: [0; 2],
            idle: 0,
            waterway,
            boats: None,
            busy: false,
            wallet: 0,
            charged: self.time,
            carriers: vec![Carriers::default(); carriers],
        };
        self.give_path(&mut road, dirs);
        let id = self.add(owner, What::Road(road));
        self.link_road(id);
        if waterway {
            self.call_ferry(id);
        }
        id
    }

    fn give_path(&self, road: &mut Road, dirs: Vec<Dir>) {
        let mut p = self.flag(road.flags[0]).at;
        road.points = vec![p];
        road.cost = [0; 2];
        for d in &dirs {
            let q = self.ground.next(p, *d);
            road.cost[0] += self.ground.cost(p, *d);
            road.cost[1] += self.ground.cost(q, d.opposite());
            p = q;
            road.points.push(p);
        }
        road.leaves = [dirs[0], dirs[dirs.len() - 1].opposite()];
        road.idle = dirs.len() / 2;
        road.dirs = dirs;
    }

    fn mark_road(&mut self, id: Id) {
        let r = self.road(id);
        let kind = if r.waterway { Kind::Waterway } else { Kind::Road };
        for p in r.points[1..r.points.len() - 1].to_vec() {
            self.place(id, p, kind, 1, true);
        }
    }

    fn unmark_road(&mut self, id: Id) {
        let r = self.road(id);
        for p in r.points[1..r.points.len() - 1].to_vec() {
            self.ground.take(p, id);
        }
    }

    /// Connects it with its flags and calls for carriers.
    fn link_road(&mut self, id: Id) {
        let (flags, leaves) = (self.road(id).flags, self.road(id).leaves);
        self.attach_road(flags[0], leaves[0], id);
        self.attach_road(flags[1], leaves[1], id);
        self.mark_road(id);
        self.check_merge(flags, Class::Wares);
        if self.road(id).waterway {
            return;
        }
        self.check_merge(flags, Class::Workers);
        for slot in 0..self.road(id).carriers.len() {
            let c = &self.road(id).carriers[slot];
            if let Some(carrier) = c.carrier.filter(|c| self.things.get(*c).is_some()) {
                self.set_location(carrier, Some(id));
                self.signal(carrier, Signal::Road);
            } else if c.request.is_none() && (slot == 0 || self.road(id).busy) {
                self.request_carrier(id, slot);
            }
        }
    }

    fn request_carrier(&mut self, road: Id, slot: usize) {
        let kind = self.tribe(self.owner(road)).carriers[slot];
        let r = self.create_request(road, Item::Worker(kind), Purpose::Carrier(slot as u8));
        self.road_mut(road).carriers[slot].request = Some(r);
    }

    pub(crate) fn carrier_came(&mut self, road: Id, slot: usize, worker: Id) {
        let s = &mut self.road_mut(road).carriers[slot];
        (s.request, s.carrier) = (None, Some(worker));
        self.start_road_work(worker);
    }

    pub(crate) fn road_loses(&mut self, road: Id, worker: Id) {
        for slot in 0..self.road(road).carriers.len() {
            if self.road(road).carriers[slot].carrier == Some(worker) {
                self.road_mut(road).carriers[slot].carrier = None;
                if self.road(road).waterway {
                    return;
                }
                self.request_carrier(road, slot);
            }
        }
    }

    fn tell_carriers(&mut self, road: Id, end: u8) -> bool {
        let carriers: Vec<Id> = self.road(road).carriers.iter().filter_map(|c| c.carrier).collect();
        carriers.into_iter().any(|c| self.things.get(c).is_some() && self.offer_ware(c, end))
    }

    /// A new flag stands on it: the rest becomes another road.
    fn split_road(&mut self, id: Id, flag: Id) {
        let old_end = self.road(id).flags[1];
        self.detach_road(old_end, self.road(id).leaves[1]);
        let at = self.flag(flag).at;
        let index = self.road(id).index(at).expect("the flag is on the road");
        let dirs = self.road(id).dirs.clone();
        let (first, second) = dirs.split_at(index);
        let mut r = self.road(id).clone();
        r.flags[1] = flag;
        self.give_path(&mut r, first.to_vec());
        *self.road_mut(id) = r;
        self.attach_road(flag, self.road(id).leaves[1], id);
        self.mark_road(id);

        let owner = self.owner(id);
        let (busy, wallet, waterway) = (self.road(id).busy, self.road(id).wallet, self.road(id).waterway);
        let slots = self.road(id).carriers.len();
        let mut new = Road {
            base: Base::default(),
            flags: [flag, old_end],
            leaves: [second[0]; 2],
            dirs: Vec::new(),
            points: Vec::new(),
            cost: [0; 2],
            idle: 0,
            waterway,
            boats: None,
            busy,
            wallet: 0,
            charged: self.time,
            carriers: vec![Carriers::default(); slots],
        };
        self.give_path(&mut new, second.to_vec());

        if waterway {
            let new = self.add(owner, What::Road(new));
            self.link_road(new);
            self.waterway_split(id, new);
            let start = self.road(id).flags[0];
            self.update_wares(start, Some(old_end));
            self.update_wares(old_end, Some(start));
            return;
        }

        // who walks on the other half goes with it
        let mut moved = Vec::new();
        for w in self.road(id).base.workers.clone() {
            let p = self.bob(w).at;
            let mut here = self.road(id).index(p).is_some();
            if !here && self.ground[p].standing.is_some_and(|s| s.kind == Kind::Building) {
                here = self.ground.next(p, Dir::SE) == self.road(id).points[0];
            }
            if !here {
                moved.push(w);
                for slot in 0..slots {
                    if self.road(id).carriers[slot].carrier == Some(w) {
                        self.road_mut(id).carriers[slot].carrier = None;
                        new.carriers[slot].carrier = Some(w);
                    }
                }
            }
            // whatever they do, the way is another one now
            self.signal(w, Signal::Road);
        }
        let new = self.add(owner, What::Road(new));
        self.link_road(new);
        self.road_mut(new).wallet = wallet;
        for w in moved {
            self.set_location(w, Some(new));
        }
        for slot in 0..slots {
            let c = &self.road(id).carriers[slot];
            if c.carrier.is_none() && c.request.is_none() && (slot == 0 || busy) {
                self.request_carrier(id, slot);
            }
        }
        let start = self.road(id).flags[0];
        self.update_wares(start, Some(old_end));
        self.update_wares(old_end, Some(start));
    }

    pub(crate) fn clean_road(&mut self, id: Id) {
        let (flags, leaves) = (self.road(id).flags, self.road(id).leaves);
        self.check_split(flags, Class::Wares);
        if self.road(id).waterway {
            self.waterway_ends(id);
        } else {
            self.check_split(flags, Class::Workers);
        }
        for slot in 0..self.road(id).carriers.len() {
            let c = std::mem::take(&mut self.road_mut(id).carriers[slot]);
            if let Some(r) = c.request {
                self.drop_request(r);
            }
        }
        self.unmark_road(id);
        self.detach_road(flags[0], leaves[0]);
        self.detach_road(flags[1], leaves[1]);
        self.update_wares(flags[0], Some(flags[1]));
        self.update_wares(flags[1], Some(flags[0]));
        self.release_workers(id);
    }

    // ------------------------------------------------------------ busy roads

    fn carriers_count(&self, road: Id) -> i32 {
        1 + i32::from(self.road(road).carriers.get(1).is_some_and(|c| c.carrier.is_some()))
    }

    pub(crate) fn charge_road(&mut self, id: Id) {
        let time = self.time;
        let count = self.carriers_count(id);
        let r = self.road_mut(id);
        r.wallet -= ((time - r.charged) / 1000) as i32 * count;
        r.charged = time;
        if r.wallet >= 0 {
            return;
        }
        r.wallet = 0;
        if !r.busy {
            return;
        }
        // the animals may go home
        let mut all = true;
        for slot in 1..self.road(id).carriers.len() {
            let Some(c) = self.road(id).carriers[slot].carrier else { continue };
            if matches!(self.bob(c).tasks.last(), Some(Task::Road { .. })) {
                self.signal(c, Signal::Cancel);
                self.road_mut(id).carriers[slot].carrier = None;
            } else {
                all = false;
            }
        }
        if all {
            self.road_mut(id).busy = false;
        }
    }

    pub(crate) fn pay_road(&mut self, id: Id, queue: i32) {
        if self.road(id).waterway {
            return;
        }
        let count = self.carriers_count(id);
        let r = self.road_mut(id);
        r.wallet += 2 * (count + 1) * (4 * queue + r.dirs.len() as i32);
        self.charge_road(id);
        let r = self.road_mut(id);
        if !r.busy && r.wallet > ANIMAL_PRICE * 3 / 2 {
            r.wallet -= ANIMAL_PRICE;
            r.busy = true;
            for f in r.flags {
                self.spread_traffic(f, id);
            }
            self.busy_road_wants(id);
        }
        let r = self.road_mut(id);
        r.wallet = r.wallet.min(MAX_WALLET);
    }

    /// Calls for its animal.
    pub(crate) fn busy_road_wants(&mut self, id: Id) {
        for slot in 1..self.road(id).carriers.len() {
            let c = &self.road(id).carriers[slot];
            if c.carrier.is_none() && c.request.is_none() {
                self.request_carrier(id, slot);
            }
        }
    }

    pub(crate) fn pay_road_for_building(&mut self, id: Id) {
        let count = self.carriers_count(id);
        self.road_mut(id).wallet += 2 * (count + 1);
    }

    /// Next to a road that became busy others probably will, too.
    fn spread_traffic(&mut self, flag: Id, promoted: Id) {
        if self.flag(flag).building.is_some() {
            return;
        }
        let roads: Vec<Id> = self.flag(flag).roads.into_iter().flatten().filter(|r| !self.road(*r).waterway).collect();
        let square = |r: &Id| i64::from(self.road(*r).wallet).pow(2);
        let sum: i64 = roads.iter().filter(|r| **r != promoted).map(|r| i64::from(MAX_WALLET) + square(r)).sum();
        for r in roads {
            let r = self.road_mut(r);
            if !r.busy && sum > 0 {
                let (most, w) = (i64::from(MAX_WALLET), i64::from(r.wallet));
                r.wallet += ((most - w) * (most + w * w) / (2 * sum)) as i32;
            }
        }
    }

    // ------------------------------------------------------------ for commands

    /// What stands in the way of a road, node by node.
    pub(crate) fn road_fits(&self, player: u8, from: Pt, dirs: &[Dir], waterway: bool) -> bool {
        let mut p = from;
        let Some((_, middle)) = dirs.split_last() else { return false };
        let mut seen = vec![from];
        for d in middle {
            p = self.ground.next(p, *d);
            let free = self.ground[p].standing.is_none_or(|s| s.size == 0);
            let fine = if waterway { self.ground.reach_by_water(p) } else { self.ground.caps_for(player, p) & caps::WALK != 0 };
            if !free || !fine || seen.contains(&p) {
                return false;
            }
            seen.push(p);
        }
        true
    }

    pub(crate) fn request_priority(&self, request: Id) -> Priority {
        let r = self.requests.get(request).expect("a request");
        match self.as_building(r.target) {
            Some(b) => b.priority(r.item),
            None => Priority::VeryLow,
        }
    }
}
