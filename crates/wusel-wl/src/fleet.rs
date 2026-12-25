// Copyright (C) 2002-2026 by the Widelands Development Team
//
// Ported from Widelands (https://github.com/widelands/widelands), commit 9746dcea8b5c
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Docks, and the fleets that sail between them.
//!
//! All ships, ports and shipyards of a player at the same water are one
//! fleet. As soon as it has a ship and a port, its ports share their
//! economies. What has to go to another port waits at the dock; the fleet
//! plans which ship calls where and takes what.

use crate::arena::Id;
use crate::building::Use;
use crate::economy::NEVER_ENOUGH;
use crate::ground::{Dir, Ground, Kind, Pt, Steps, Wish, caps};
use crate::player::{News, Sea};
use crate::road::Base;
use crate::ship::{Goal, Phase};
use crate::state::{Class, Event, State, What};
use serde::{Deserialize, Serialize};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use wusel_formats_wl::model::{BuildingKind, Item, WorkerId};
use wusel_formats_wl::program::{Condition, SiteAction, When};

/// A ware or worker at a dock or on a ship.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Load {
    pub what: Id,
    /// The dock where it goes ashore.
    pub to: Option<Id>,
}

/// The place of a port at the water. Ships land here.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Dock {
    pub base: Base,
    pub port: Id,
    /// One or two nodes.
    pub points: Vec<Pt>,
    pub fleet: Option<Id>,
    pub waiting: Vec<Load>,
    /// The port collects for an expedition, in its queues: first what a port
    /// costs and a builder, then what the player adds.
    pub collecting: bool,
    /// Everything is there.
    pub ready: bool,
}

/// By sea from one dock to another one, the older one first.
#[derive(Clone, Debug, Serialize, Deserialize)]
struct SeaWay {
    docks: [Id; 2],
    from: Pt,
    dirs: Vec<Dir>,
    /// Milliseconds.
    cost: i32,
}

/// Where a ship calls, and what it takes there for which dock.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stop {
    pub dock: Id,
    pub expedition: bool,
    pub cargo: Vec<(Id, u32)>,
    /// Milliseconds from the stop before, or from where the ship is.
    pub time: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Timetable {
    pub ship: Id,
    pub stops: Vec<Stop>,
    /// When the way to the first stop was measured.
    measured: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Fleet {
    pub player: u8,
    pub ships: Vec<Id>,
    /// Docks.
    pub ports: Vec<Id>,
    /// Shipyards, and places at the shore where they can build.
    pub yards: Vec<(Id, Pt)>,
    /// So many ships shall it have, and when somebody said so.
    pub target: u32,
    changed: u32,
    due: bool,
    ways: Vec<SeaWay>,
    pub plans: Vec<Timetable>,
    planned: u32,
}

impl Fleet {
    pub fn active(&self) -> bool {
        !self.ships.is_empty() && !self.ports.is_empty()
    }

    fn empty(&self) -> bool {
        self.ships.is_empty() && self.ports.is_empty() && self.yards.is_empty()
    }

    fn way(&self, a: Id, b: Id) -> Option<&SeaWay> {
        let docks = [a.min(b), a.max(b)];
        self.ways.iter().find(|w| w.docks == docks)
    }
}

/// Who begins a fleet of its own, until it finds the others.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Member {
    Ship(Id),
    Dock(Id),
    Yard(Id, Pt),
}

/// Milliseconds between two looks at the plans.
const INTERVAL: u32 = 4000;
/// Milliseconds after which the way of a ship is measured again.
const MEASURE: u32 = 60_000;
const VERY_SHORT: u64 = 10_000;
const VERY_LONG: u64 = 600_000;
const ACCEPT_AT_ONCE: u64 = 14;
const SAME_AREA: i32 = 12 * 1800;
const NEAR: u32 = 8 * 1800;
/// A shore with less water than so many nodes is of no use to a shipyard.
const SMALLEST_SEA: usize = 10;

fn put(cargo: &mut Vec<(Id, u32)>, to: Id, n: u32) {
    match cargo.binary_search_by_key(&to, |c| c.0) {
        Ok(i) => cargo[i].1 += n,
        Err(i) => cargo.insert(i, (to, n)),
    }
}

/// How well a ship can do something.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Offer {
    ship: Id,
    score: u64,
    room: u32,
    arrives: u32,
    detour: u32,
}

impl Offer {
    fn new(ship: Id, room: u32, arrives: u32, detour: u32) -> Offer {
        let score = if u64::from(arrives) > VERY_LONG {
            0
        } else {
            u64::from(room) * ACCEPT_AT_ONCE * VERY_LONG * VERY_LONG / (u64::from(arrives).max(VERY_SHORT) * u64::from(detour).max(VERY_SHORT))
        };
        Offer { ship, score, room, arrives, detour }
    }

    fn rank(&self) -> (Reverse<u64>, u32, u32, Reverse<u32>, Id) {
        (Reverse(self.score), self.arrives, self.detour, Reverse(self.room), self.ship)
    }
}

/// So many things wait at one dock for a ship to another one.
struct Wanted {
    from: Id,
    to: Id,
    open: u32,
    urgency: u32,
    offers: Vec<Offer>,
}

/// What a plan has between two docks.
#[derive(Default)]
struct Between {
    from: bool,
    to: bool,
    expedition: bool,
    from_is_last: bool,
    arrives: u32,
    detour: u32,
    room: u32,
}

impl Between {
    fn fits(&self) -> bool {
        self.room > 0 && self.from && !self.expedition && (self.to || self.from_is_last)
    }
}

/// No house and no tree is in the way.
pub(crate) fn is_free(ground: &Ground, p: Pt) -> bool {
    ground[p].standing.is_none_or(|s| s.size == 0)
}

impl State {
    // ------------------------------------------------------------ docks

    pub fn as_dock(&self, id: Id) -> Option<&Dock> {
        match &self.things.get(id)?.what {
            What::Dock(d) => Some(d),
            _ => None,
        }
    }

    pub(crate) fn dock(&self, id: Id) -> &Dock {
        self.as_dock(id).expect("a dock")
    }

    pub(crate) fn dock_mut(&mut self, id: Id) -> &mut Dock {
        match self.things.get_mut(id).map(|t| &mut t.what) {
            Some(What::Dock(d)) => d,
            _ => panic!("no dock"),
        }
    }

    /// Of a port, if there is water near it.
    pub fn dock_of(&self, port: Id) -> Option<Id> {
        self.as_building(port)?.warehouse()?.dock
    }

    /// A port gets its place at the water.
    pub(crate) fn build_dock(&mut self, port: Id) {
        let (at, owner) = (self.building(port).at, self.owner(port));
        let mut points = self.ground.docks(at, false);
        if points.is_empty() {
            points = self.ground.docks(at, true);
            let Some(&p) = points.first() else { return };
            if self.ground[p].owner != owner {
                self.conquer(owner, p, 1);
            }
            if let Some((there, kind)) = self.standing(p) {
                if kind == Kind::Dock {
                    return;
                }
                self.tell(owner, News::Sea(Sea::WaterwayGone), Some(p));
                self.remove(there);
            }
        }
        let dock = Dock { base: Base::default(), port, points: points.clone(), fleet: None, waiting: Vec::new(), collecting: false, ready: false };
        let id = self.add(owner, What::Dock(dock));
        self.warehouse_mut(port).dock = Some(id);
        for class in Class::BOTH {
            self.set_economy(id, class, self.economy_of(port, class));
        }
        for p in points {
            self.place(id, p, Kind::Dock, 1, true);
        }
        self.forget_space(owner, at, id);
        self.found_fleet(owner, Member::Dock(id));
    }

    /// Without a dock a port is nothing.
    pub(crate) fn restore_dock(&mut self, port: Id, old: Id) {
        if self.dock_of(port) != Some(old) {
            return;
        }
        self.warehouse_mut(port).dock = None;
        self.build_dock(port);
        if self.dock_of(port).is_none() {
            self.destroy_soon(port);
        }
    }

    pub(crate) fn remove_dock(&mut self, port: Id) {
        if let Some(dock) = self.warehouse_mut(port).dock.take() {
            self.remove(dock);
        }
    }

    pub(crate) fn clean_dock(&mut self, id: Id) {
        let port = self.dock(id).port;
        for load in std::mem::take(&mut self.dock_mut(id).waiting) {
            if self.as_ware(load.what).is_some() {
                self.ware_stop(load.what);
                self.set_ware_location(load.what, None);
                let kind = self.ware(load.what).kind;
                self.receive_ware(port, kind);
                self.remove(load.what);
            } else {
                self.go_ashore(load, port);
            }
        }
        if let Some(f) = self.dock(id).fleet {
            self.fleet_loses_port(f, id);
        }
        if self.warehouse(port).dock == Some(id) && self.dock(id).collecting {
            self.cancel_expedition(port);
        }
        for p in self.dock(id).points.clone() {
            self.ground.take(p, id);
        }
        self.release_workers(id);
    }

    /// Something comes from the port and waits for a ship.
    pub(crate) fn dock_gets(&mut self, dock: Id, what: Id) {
        self.dock_mut(dock).waiting.push(Load { what, to: None });
        if self.as_ware(what).is_some() {
            self.set_ware_location(what, Some(dock));
            self.update_ware(what);
        } else {
            self.set_location(what, Some(dock));
            self.update_load(dock, what);
        }
        if let Some(f) = self.as_dock(dock).and_then(|d| d.fleet) {
            self.fleet_changed(f);
        }
    }

    /// Where does it go now? If not over the sea, back into the port.
    pub(crate) fn update_load(&mut self, dock: Id, what: Id) {
        let Some(i) = self.dock(dock).waiting.iter().position(|l| l.what == what) else { return };
        let next = match self.as_ware(what) {
            Some(w) => w.next,
            None => self.worker(what).transfer.and_then(|t| self.next_step(t, dock).ok().flatten()),
        };
        let to = next.filter(|n| self.as_dock(*n).is_some());
        let same = |c: Class| to.is_some_and(|t| self.economy_of(t, c) == self.economy_of(dock, c));
        let sails = same(Class::Wares) && same(Class::Workers);
        let d = self.dock_mut(dock);
        d.waiting[i].to = to;
        if !sails {
            let (load, port) = (d.waiting.remove(i), d.port);
            self.go_ashore(load, port);
        }
    }

    /// Into the port.
    pub(crate) fn go_ashore(&mut self, load: Load, port: Id) {
        if self.as_ware(load.what).is_some() {
            self.set_ware_location(load.what, None);
            self.ware_enters(load.what, port);
        } else if self.as_worker(load.what).is_some() {
            self.set_location(load.what, Some(port));
            let at = self.building(port).at;
            self.set_position(load.what, at);
            self.end_shipping(load.what);
        }
    }

    pub fn waiting_at(&self, dock: Id, to: Id) -> u32 {
        self.dock(dock).waiting.iter().filter(|l| l.to == Some(to)).count() as u32
    }

    /// The more waits, and the more it is needed, the bigger.
    fn urgency_at(&self, dock: Id, to: Id) -> u32 {
        let of = |l: &&Load| {
            let transfer = match self.as_ware(l.what) {
                Some(w) => w.transfer,
                None => self.as_worker(l.what).and_then(|w| w.transfer),
            };
            let request = transfer.and_then(|t| self.transfers.get(t)).and_then(|t| t.request);
            1 + request.map_or(0, |r| u32::from(self.request_priority(r).on_flags()))
        };
        self.dock(dock).waiting.iter().filter(|l| l.to == Some(to)).map(|l| of(&l)).sum()
    }

    // ------------------------------------------------------------ expeditions in a port

    /// Begins to collect, or gives everything back.
    pub(crate) fn toggle_expedition(&mut self, port: Id) -> bool {
        let Some(dock) = self.dock_of(port) else { return false };
        if self.dock(dock).collecting {
            self.cancel_expedition(port);
            return true;
        }
        let owner = self.owner(port);
        let tribe = self.tribe(owner);
        let (builder, kind) = (tribe.builder, tribe.port);
        let cost = self.data.buildings[kind.index()].buildcost.clone().unwrap_or_default();
        self.dock_mut(dock).collecting = true;
        for (w, n) in cost {
            self.add_queue(port, Item::Ware(w), n, 0, 0);
        }
        self.add_queue(port, Item::Worker(builder), 1, 0, 0);
        true
    }

    /// How many of its queues every expedition has.
    pub fn expedition_basics(&self, port: Id) -> usize {
        let kind = self.tribe(self.owner(port)).port;
        1 + self.data.buildings[kind.index()].buildcost.as_ref().map_or(0, |c| c.len())
    }

    pub(crate) fn cancel_expedition(&mut self, port: Id) {
        let Some(dock) = self.dock_of(port) else { return };
        let d = self.dock_mut(dock);
        (d.collecting, d.ready) = (false, false);
        while !self.building(port).queues.is_empty() {
            self.give_back_queue(port, 0);
        }
    }

    fn give_back_queue(&mut self, port: Id, n: usize) {
        let q = &self.building(port).queues[n];
        let (item, filled) = (q.item, q.filled());
        for w in self.building(port).queues[n].workers.clone() {
            self.warehouse_takes(port, w);
        }
        self.remove_queue(port, n);
        if let Item::Ware(_) = item {
            self.stock_add(port, item, filled);
        }
    }

    /// One more, or one of these less.
    pub(crate) fn expedition_item(&mut self, port: Id, item: Item, add: bool) -> bool {
        let Some(dock) = self.dock_of(port).filter(|d| self.dock(*d).collecting) else { return false };
        if add {
            if self.building(port).queues.len() >= 250 {
                return false;
            }
            self.add_queue(port, item, 1, 0, 0);
        } else {
            let basics = self.expedition_basics(port);
            let Some(n) = self.building(port).queues.iter().rposition(|q| q.item == item).filter(|n| *n >= basics) else { return false };
            self.give_back_queue(port, n);
        }
        self.check_expedition(dock);
        true
    }

    pub(crate) fn check_expedition(&mut self, dock: Id) {
        let d = self.dock(dock);
        let ready = d.collecting && self.building(d.port).queues.iter().all(|q| q.filled() == q.size && q.wanted == q.size);
        if self.dock(dock).ready != ready {
            self.dock_mut(dock).ready = ready;
            if let Some(f) = self.dock(dock).fleet {
                self.fleet_changed(f);
            }
        }
    }

    /// The ship takes everything on board.
    fn expedition_sails(&mut self, ship: Id, dock: Id) {
        let port = self.dock(dock).port;
        let queues: Vec<(Item, u32, Vec<Id>)> = self.building(port).queues.iter().map(|q| (q.item, q.filled(), q.workers.clone())).collect();
        while !self.building(port).queues.is_empty() {
            self.remove_queue(port, 0);
        }
        for w in queues.iter().flat_map(|q| &q.2) {
            self.ship_gets(ship, Load { what: *w, to: None });
        }
        for (item, n, _) in queues {
            let Item::Ware(kind) = item else { continue };
            for _ in 0..n {
                let what = self.create_ware(kind);
                self.ship_gets(ship, Load { what, to: None });
            }
        }
        self.set_goal(ship, None);
        self.start_voyage(ship);
        self.cancel_expedition(port);
    }

    // ------------------------------------------------------------ fleets

    pub fn fleet(&self, id: Id) -> Option<&Fleet> {
        self.fleets.get(id)
    }

    pub fn fleets(&self) -> impl Iterator<Item = (Id, &Fleet)> {
        self.fleets.iter()
    }

    #[track_caller]
    fn flt(&self, id: Id) -> &Fleet {
        self.fleets.get(id).expect("a fleet")
    }

    #[track_caller]
    fn flt_mut(&mut self, id: Id) -> &mut Fleet {
        self.fleets.get_mut(id).expect("a fleet")
    }

    pub(crate) fn found_fleet(&mut self, player: u8, member: Member) {
        let f = self.fleets.add(Fleet {
            player,
            ships: Vec::new(),
            ports: Vec::new(),
            yards: Vec::new(),
            target: NEVER_ENOUGH,
            changed: 0,
            due: false,
            ways: Vec::new(),
            plans: Vec::new(),
            planned: 0,
        });
        match member {
            Member::Ship(ship) => self.fleet_gets_ship(f, ship),
            Member::Dock(dock) => self.fleet_gets_port(f, dock),
            Member::Yard(yard, p) => self.flt_mut(f).yards.push((yard, p)),
        }
        match self.other_fleet(f) {
            Some(other) => self.merge_fleets(other, f),
            None => self.fleet_changed(f),
        }
    }

    /// The nearest one of the same player at the same water.
    fn other_fleet(&self, f: Id) -> Option<Id> {
        let fleet = self.flt(f);
        let mut yards: HashMap<Pt, Id> = HashMap::new();
        for (id, other) in self.fleets.iter().filter(|(id, o)| *id != f && o.player == fleet.player) {
            for y in &other.yards {
                yards.entry(y.1).or_insert(id);
            }
        }
        let ships = fleet.ships.iter().map(|s| self.bob(*s).at);
        let docks = fleet.ports.iter().flat_map(|d| self.dock(*d).points.iter().copied());
        let mut open: VecDeque<(Pt, bool)> = ships.chain(fleet.yards.iter().map(|y| y.1)).chain(docks).map(|p| (p, true)).collect();
        let mut seen: HashSet<Pt> = open.iter().map(|o| o.0).collect();
        while let Some((p, first)) = open.pop_front() {
            if let Some((d, Kind::Dock)) = self.standing(p)
                && self.owner(d) == fleet.player
                && let Some(other) = self.dock(d).fleet.filter(|o| *o != f)
            {
                return Some(other);
            }
            for b in &self.ground[p].bobs {
                if let Some(s) = self.as_ship(*b)
                    && self.owner(*b) == fleet.player
                    && let Some(other) = s.fleet.filter(|o| *o != f)
                {
                    return Some(other);
                }
            }
            if let Some(other) = yards.get(&p) {
                return Some(*other);
            }
            let swims = self.ground.swimmable(p);
            for d in Dir::ALL {
                let q = self.ground.next(p, d);
                let c = self.ground[q].caps;
                let fits = if swims { c & (caps::SWIM | caps::WALK) != 0 } else { first && c & caps::SWIM != 0 };
                if fits && seen.insert(q) {
                    open.push_back((q, false));
                }
            }
        }
        None
    }

    /// The second one becomes a part of the first one.
    fn merge_fleets(&mut self, a: Id, b: Id) {
        if self.flt(a).ports.is_empty() && !self.flt(b).ports.is_empty() {
            return self.merge_fleets(b, a);
        }
        let (target, changed) = (self.flt(b).target, self.flt(b).changed);
        if self.flt(a).changed < changed {
            let f = self.flt_mut(a);
            (f.target, f.changed) = (target, changed);
        }
        while let Some(ship) = self.flt_mut(b).ships.pop() {
            self.fleet_gets_ship(a, ship);
        }
        let old = self.fleets.remove(b).expect("a fleet");
        let f = self.flt_mut(a);
        f.yards.extend(old.yards.into_iter().rev());
        f.ports.extend(&old.ports);
        f.ways.extend(old.ways);
        for d in &old.ports {
            self.dock_mut(*d).fleet = Some(a);
        }
        for d in &old.ports {
            self.connect(a, *d);
        }
        self.join_ports(a);
        self.fleet_changed(a);
    }

    /// Everybody looks for a fleet again: something is in the way.
    pub(crate) fn split_fleet(&mut self, f: Id) {
        let (player, ships, ports) = (self.flt(f).player, self.flt(f).ships.clone(), self.flt(f).ports.clone());
        let yards: BTreeSet<Id> = std::mem::take(&mut self.flt_mut(f).yards).into_iter().map(|y| y.0).collect();
        for s in &ships {
            self.set_goal(*s, None);
            self.ship_mut(*s).loads.iter_mut().for_each(|l| l.to = None);
            self.fleet_loses_ship(f, *s);
        }
        for d in &ports {
            self.fleet_loses_port(f, *d);
        }
        self.fleets.remove(f);
        for d in ports {
            self.found_fleet(player, Member::Dock(d));
        }
        for s in ships {
            self.found_fleet(player, Member::Ship(s));
        }
        for y in yards {
            self.open_yard(y);
        }
    }

    /// Ports of an active fleet have the same economies.
    fn join_ports(&mut self, f: Id) {
        if !self.flt(f).active() {
            return;
        }
        let flags: Vec<Id> = self.flt(f).ports.iter().filter_map(|d| self.base_flag(*d)).collect();
        for other in &flags[1..] {
            for class in Class::BOTH {
                self.check_merge([flags[0], *other], class);
            }
        }
    }

    fn part_ports(&mut self, a: Id, b: Id) {
        let (Some(a), Some(b)) = (self.base_flag(a), self.base_flag(b)) else { return };
        for class in Class::BOTH {
            if self.economy_of(a, class) == self.economy_of(b, class) {
                self.check_split([a, b], class);
            }
        }
    }

    /// Ships belong to the economies of the ports.
    pub(crate) fn fleet_economy(&mut self, f: Id, class: Class) {
        let e = self.flt(f).ports.first().and_then(|d| self.economy_of(*d, class));
        for s in self.flt(f).ships.clone() {
            self.set_ship_economy(s, class, e);
        }
    }

    pub(crate) fn fleet_gets_ship(&mut self, f: Id, ship: Id) {
        self.flt_mut(f).ships.push(ship);
        self.ship_mut(ship).fleet = Some(f);
        for class in Class::BOTH {
            let e = self.flt(f).ports.first().and_then(|d| self.economy_of(*d, class));
            self.set_ship_economy(ship, class, e);
        }
        let time = self.time;
        let mut stops = Vec::new();
        if let Some((dock, way)) = self.nearest_dock(ship, &self.flt(f).ports) {
            self.ship_mut(ship).loads.iter_mut().for_each(|l| l.to = Some(dock));
            stops.push(Stop { dock, expedition: false, cargo: Vec::new(), time: way });
            self.set_goal(ship, Some(Goal::Dock(dock)));
        }
        let plans = &mut self.flt_mut(f).plans;
        let i = plans.partition_point(|p| p.ship < ship);
        plans.insert(i, Timetable { ship, stops, measured: time });
        if self.flt(f).ships.len() == 1 {
            self.join_ports(f);
        }
        self.fleet_changed(f);
    }

    pub(crate) fn fleet_loses_ship(&mut self, f: Id, ship: Id) {
        let fleet = self.flt_mut(f);
        if let Some(i) = fleet.ships.iter().position(|s| *s == ship) {
            fleet.ships.swap_remove(i);
        }
        fleet.plans.retain(|p| p.ship != ship);
        self.ship_mut(ship).fleet = None;
        for class in Class::BOTH {
            self.set_ship_economy(ship, class, None);
        }
        if self.flt(f).ships.is_empty() {
            let ports = self.flt(f).ports.clone();
            for d in ports.iter().skip(1) {
                self.part_ports(ports[0], *d);
            }
            self.drop_empty_fleet(f);
        }
    }

    fn drop_empty_fleet(&mut self, f: Id) -> bool {
        let empty = self.flt(f).empty();
        if empty {
            self.fleets.remove(f);
        }
        empty
    }

    fn fleet_gets_port(&mut self, f: Id, dock: Id) {
        self.flt_mut(f).ports.push(dock);
        self.dock_mut(dock).fleet = Some(f);
        self.connect(f, dock);
        if self.flt(f).ports.len() > 1 {
            self.join_ports(f);
        } else {
            for class in Class::BOTH {
                self.fleet_economy(f, class);
            }
            for i in 0..self.flt(f).plans.len() {
                let ship = self.flt(f).plans[i].ship;
                self.ship_mut(ship).loads.iter_mut().for_each(|l| l.to = Some(dock));
                let time = self.time_to(ship, dock);
                self.flt_mut(f).plans[i].stops = vec![Stop { dock, expedition: false, cargo: Vec::new(), time }];
                self.set_goal(ship, Some(Goal::Dock(dock)));
            }
        }
        self.fleet_changed(f);
    }

    fn fleet_loses_port(&mut self, f: Id, dock: Id) {
        let fleet = self.flt_mut(f);
        fleet.ways.retain(|w| !w.docks.contains(&dock));
        fleet.ports.retain(|p| *p != dock);
        self.dock_mut(dock).fleet = None;
        for class in Class::BOTH {
            self.fleet_economy(f, class);
        }
        if self.flt(f).active() {
            self.part_ports(self.flt(f).ports[0], dock);
        }
        if !self.drop_empty_fleet(f) {
            self.forget_port(f, dock);
            self.fleet_changed(f);
        }
    }

    /// Something has to be planned.
    pub(crate) fn fleet_changed(&mut self, f: Id) {
        let Some(fleet) = self.fleets.get_mut(f) else { return };
        if !std::mem::replace(&mut fleet.due, true) {
            self.schedule(100, Event::Fleet(f));
        }
    }

    pub(crate) fn act_fleet(&mut self, f: Id) {
        let Some(fleet) = self.fleets.get_mut(f) else { return };
        fleet.due = false;
        if self.drop_empty_fleet(f) || !self.flt(f).active() {
            return;
        }
        self.plan_fleet(f);
        if let Some(fleet) = self.fleets.get_mut(f)
            && !fleet.due
        {
            fleet.due = true;
            self.schedule(INTERVAL, Event::Fleet(f));
        }
    }

    pub(crate) fn set_fleet_target(&mut self, f: Id, ships: u32) {
        let time = self.time;
        let f = self.flt_mut(f);
        (f.target, f.changed) = (ships, time);
    }

    // ------------------------------------------------------------ ways

    /// The best way between any of these places over water.
    fn over_water(&self, from: &[Pt], to: &[Pt]) -> Option<(Pt, Vec<Dir>, i32)> {
        let wish = Wish { both_ways: true, ..Default::default() };
        let all = from.iter().flat_map(|a| to.iter().map(move |b| (*a, *b)));
        let ways = all.filter_map(|(a, b)| self.ground.path(a, b, Steps::Usual(caps::SWIM), wish).map(|p| (a, p.dirs, p.cost)));
        ways.min_by_key(|w| w.2)
    }

    /// Looks for the ways from this dock to the others.
    fn connect(&mut self, f: Id, dock: Id) {
        for other in self.flt(f).ports.clone() {
            if other == dock || self.flt(f).way(dock, other).is_some() {
                continue;
            }
            let docks = [dock.min(other), dock.max(other)];
            if let Some((from, dirs, cost)) = self.over_water(&self.dock(docks[0]).points, &self.dock(docks[1]).points) {
                self.flt_mut(f).ways.push(SeaWay { docks, from, dirs, cost });
            }
        }
    }

    /// Where it begins, and the steps.
    pub(crate) fn sea_way(&self, f: Id, from: Id, to: Id) -> Option<(Pt, Vec<Dir>)> {
        let w = self.flt(f).way(from, to)?;
        if w.docks[0] == from {
            return Some((w.from, w.dirs.clone()));
        }
        let end = w.dirs.iter().fold(w.from, |p, d| self.ground.next(p, *d));
        Some((end, w.dirs.iter().rev().map(|d| d.opposite()).collect()))
    }

    /// After the bottom of the sea has changed.
    pub(crate) fn sail_anew(&mut self, f: Id, dock: Id) {
        self.flt_mut(f).ways.retain(|w| !w.docks.contains(&dock));
        self.connect(f, dock);
    }

    fn time_of(&self, from: Pt, dirs: &[Dir]) -> u32 {
        let mut p = from;
        let mut sum = 0;
        for d in dirs {
            sum += self.ground.cost(p, *d) as u32;
            p = self.ground.next(p, *d);
        }
        sum
    }

    fn time_between(&self, f: Id, from: Id, to: Id) -> u32 {
        self.sea_way(f, from, to).map_or(0, |(p, dirs)| self.time_of(p, &dirs))
    }

    pub(crate) fn way_to_dock(&self, ship: Id, dock: Id) -> Option<Vec<Dir>> {
        let at = self.bob(ship).at;
        let points = &self.as_dock(dock)?.points;
        if points.contains(&at) {
            return Some(Vec::new());
        }
        let wish = Wish::default();
        points.iter().filter_map(|p| self.ground.path(at, *p, Steps::Usual(caps::SWIM), wish)).min_by_key(|p| p.cost).map(|p| p.dirs)
    }

    fn time_to(&self, ship: Id, dock: Id) -> u32 {
        self.way_to_dock(ship, dock).map_or(0, |dirs| self.time_of(self.bob(ship).at, &dirs))
    }

    /// And how long it takes.
    pub(crate) fn nearest_dock(&self, ship: Id, docks: &[Id]) -> Option<(Id, u32)> {
        let time = |d: &Id| self.way_to_dock(ship, *d).map(|dirs| (*d, self.time_of(self.bob(ship).at, &dirs)));
        docks.iter().filter_map(time).min_by_key(|d| d.1)
    }

    /// The flags of the other ports, and how far that is for the economy.
    pub(crate) fn over_the_sea(&self, dock: Id) -> Vec<(Id, i32)> {
        let Some(fleet) = self.dock(dock).fleet.and_then(|f| self.fleets.get(f)).filter(|f| f.active()) else { return Vec::new() };
        let others = fleet.ports.iter().filter(|p| **p != dock);
        others.filter_map(|p| Some((self.base_flag(*p)?, 2 * fleet.way(dock, *p)?.cost))).collect()
    }

    // ------------------------------------------------------------ shipyards

    /// How far from it the yard builds ships; `None`: it is no shipyard.
    fn yard_radius(&self, yard: Id) -> Option<u32> {
        let BuildingKind::ProductionSite(d) = &self.data.buildings[self.building(yard).kind.index()].kind else { return None };
        let actions = || d.programs.iter().flat_map(|p| &p.program.actions);
        actions().filter_map(|a| if let SiteAction::Construct { radius, .. } = a { Some(*radius) } else { None }).max()
    }

    fn at_the_sea(&self, p: Pt) -> bool {
        if !self.ground.walkable(p) {
            return false;
        }
        let mut open = vec![p];
        let mut seen = HashSet::from([p]);
        let mut water = 0;
        while let Some(p) = open.pop() {
            for q in self.ground.size.neighbours(p) {
                if seen.insert(q) && self.ground.swimmable(q) {
                    water += 1;
                    open.push(q);
                }
            }
            if water >= SMALLEST_SEA {
                return true;
            }
        }
        false
    }

    /// Looks for places at the shore.
    pub(crate) fn open_yard(&mut self, yard: Id) {
        self.close_yard(yard);
        if self.checks_ferries(yard) {
            let radius = self.data.reach(self.building(yard).kind).last().copied().unwrap_or(0);
            let mut places = self.ground.reachable(self.building(yard).at, radius, Steps::Usual(caps::WALK));
            places.retain(|p| self.ground.reach_by_ferry(*p));
            if places.is_empty() {
                let kind = self.building(yard).kind;
                self.message_from(yard, News::NoShore(kind));
            }
            self.open_ferry_yard(yard, places);
        }
        let Some(radius) = self.yard_radius(yard) else { return };
        let (at, owner) = (self.building(yard).at, self.owner(yard));
        let mut places = self.ground.reachable(at, radius, Steps::Usual(caps::WALK));
        places.retain(|p| self.at_the_sea(*p));
        if places.is_empty() {
            let kind = self.building(yard).kind;
            return self.message_from(yard, News::NoShore(kind));
        }
        for p in places {
            self.found_fleet(owner, Member::Yard(yard, p));
        }
    }

    pub(crate) fn close_yard(&mut self, yard: Id) {
        self.close_ferry_yard(yard);
        let all: Vec<Id> = self.fleets.iter().filter(|(_, f)| f.yards.iter().any(|y| y.0 == yard)).map(|f| f.0).collect();
        for f in all {
            self.flt_mut(f).yards.retain(|y| y.0 != yard);
            self.drop_empty_fleet(f);
        }
    }

    /// The land has changed.
    pub(crate) fn update_yards(&mut self, p: Pt) {
        let near = |id: Id, at: Pt| {
            let ferries = self.checks_ferries(id).then(|| self.data.reach(self.building(id).kind).last().copied().unwrap_or(0));
            self.yard_radius(id).or(ferries).is_some_and(|r| self.ground.distance(p, at) <= r + 1)
        };
        let yards: Vec<Id> = self
            .things
            .iter()
            .filter(|(id, t)| matches!(&t.what, What::Building(b) if matches!(b.part, Use::Production(_)) && near(*id, b.at)))
            .map(|t| t.0)
            .collect();
        for y in yards {
            self.open_yard(y);
        }
    }

    fn yard_fleets(&self, yard: Id) -> impl Iterator<Item = (&Fleet, Pt)> {
        self.fleets.iter().flat_map(move |(_, f)| f.yards.iter().filter(move |y| y.0 == yard).map(move |y| (f, y.1)))
    }

    pub fn has_shore(&self, yard: Id) -> bool {
        self.yard_fleets(yard).next().is_some()
    }

    /// Another ship would be of use to this yard's fleet.
    pub(crate) fn ship_wanted(&self, yard: Id) -> bool {
        let endless = self.production(yard).endless;
        self.yard_fleets(yard).any(|(f, p)| (endless || (f.ships.len() as u32) < f.target) && is_free(&self.ground, p))
    }

    /// Free places at the shore where the yard can build one; `None`: the
    /// fleet has all it wants.
    pub(crate) fn ship_places(&self, yard: Id) -> Option<Vec<Pt>> {
        if !self.has_shore(yard) {
            return Some(Vec::new());
        }
        let mut wanted = self.yard_fleets(yard).filter(|(f, _)| (f.ships.len() as u32) < f.target).peekable();
        wanted.peek()?;
        Some(wanted.map(|y| y.1).filter(|p| is_free(&self.ground, *p)).collect())
    }

    /// A program of it asks whether there are enough ferries.
    fn checks_ferries(&self, yard: Id) -> bool {
        fn asks(c: &Condition) -> bool {
            match c {
                Condition::Not(c) => asks(c),
                c => matches!(c, Condition::FleetNeedsFerry),
            }
        }
        let BuildingKind::ProductionSite(d) = &self.data.buildings[self.building(yard).kind.index()].kind else { return false };
        let mut actions = d.programs.iter().flat_map(|p| &p.program.actions);
        actions.any(|a| matches!(a, SiteAction::Return { when: When::When(all) | When::Unless(all), .. } if all.iter().any(asks)))
    }

    // ------------------------------------------------------------ plans

    /// Whether the ship has something to do.
    pub fn ship_busy(&self, ship: Id) -> bool {
        let Some(s) = self.as_ship(ship) else { return false };
        let plan = s.fleet.and_then(|f| self.fleets.get(f)).and_then(|f| f.plans.iter().find(|p| p.ship == ship));
        !s.loads.is_empty() || plan.is_some_and(|p| p.stops.iter().any(|s| s.expedition || !s.cargo.is_empty()))
    }

    /// It has reached the dock where it was sent.
    pub(crate) fn ship_arrives(&mut self, ship: Id, dock: Id) {
        let Some(f) = self.ship(ship).fleet else { return };
        let Some(n) = self.flt(f).plans.iter().position(|p| p.ship == ship) else { return };
        let Some(stop) = self.flt(f).plans[n].stops.first().filter(|s| s.dock == dock).cloned() else {
            // (the plan has changed in the meantime)
            let next = self.flt(f).plans[n].stops.first().map(|s| Goal::Dock(s.dock));
            return self.set_goal(ship, next);
        };
        if stop.expedition {
            return if self.dock(dock).ready && self.ship(ship).loads.is_empty() {
                self.expedition_sails(ship, dock);
            } else {
                self.flt_mut(f).plans[n].stops.remove(0);
                self.set_goal(ship, None);
            };
        }
        for (to, count) in stop.cargo {
            for _ in 0..count {
                let waiting = &mut self.dock_mut(dock).waiting;
                let Some(i) = waiting.iter().position(|l| l.to == Some(to)) else { break };
                let load = waiting.remove(i);
                self.ship_gets(ship, load);
            }
        }
        let stops = &mut self.flt_mut(f).plans[n].stops;
        stops.remove(0);
        let next = stops.first().map(|s| Goal::Dock(s.dock));
        self.set_goal(ship, next);
    }

    /// The dock is gone; nobody goes there any more.
    fn forget_port(&mut self, f: Id, dock: Id) {
        let ports = self.flt(f).ports.clone();
        for n in 0..self.flt(f).plans.len() {
            let (ship, mut stops) = (self.flt(f).plans[n].ship, self.flt(f).plans[n].stops.clone());
            stops.iter_mut().for_each(|s| s.cargo.retain(|c| c.0 != dock));
            let Some(i) = stops.iter().position(|s| s.dock == dock) else {
                self.flt_mut(f).plans[n].stops = stops;
                continue;
            };
            stops.remove(i);
            if i == 0 {
                match stops.first_mut() {
                    Some(first) => first.time = self.time_to(ship, first.dock),
                    None => stops.extend(self.nearest_dock(ship, &ports).map(|(dock, time)| Stop { dock, expedition: false, cargo: Vec::new(), time })),
                }
                self.set_goal(ship, stops.first().map(|s| Goal::Dock(s.dock)));
            } else if i < stops.len() {
                stops[i].time = self.time_between(f, stops[i - 1].dock, stops[i].dock);
            }
            self.flt_mut(f).plans[n].stops = stops;
            // what was meant for it goes ashore at the next one
            let next = self.goal_dock(ship);
            self.ship_mut(ship).loads.iter_mut().filter(|l| l.to == Some(dock)).for_each(|l| l.to = next);
        }
        for d in ports {
            let waiting = &mut self.dock_mut(d).waiting;
            let (back, stay): (Vec<Load>, Vec<Load>) = waiting.iter().partition(|l| l.to == Some(dock));
            *waiting = stay;
            let port = self.dock(d).port;
            for load in back {
                self.go_ashore(load, port);
            }
        }
    }

    /// What the ship has on board, by dock.
    fn on_board(&self, ship: Id) -> Vec<(Id, u32)> {
        let mut out = Vec::new();
        for l in &self.ship(ship).loads {
            if let Some(to) = l.to {
                put(&mut out, to, 1);
            }
        }
        out
    }

    /// Room on the ship when it leaves this dock.
    fn room_at(&self, plan: &Timetable, dock: Id) -> u32 {
        let mut cargo = self.on_board(plan.ship);
        for s in &plan.stops {
            if s.expedition {
                return 0;
            }
            cargo.retain(|c| c.0 != s.dock);
            s.cargo.iter().for_each(|c| put(&mut cargo, c.0, c.1));
            if s.dock == dock {
                return self.ship(plan.ship).capacity.saturating_sub(cargo.iter().map(|c| c.1).sum());
            }
        }
        0
    }

    fn between(&self, plan: &Timetable, from: Id, to: Id) -> Between {
        let mut out = Between::default();
        let mut most = 0;
        let mut cargo = self.on_board(plan.ship);
        for s in &plan.stops {
            out.from_is_last = s.dock == from;
            if s.expedition {
                out.expedition = true;
                break;
            }
            cargo.retain(|c| c.0 != s.dock);
            s.cargo.iter().for_each(|c| put(&mut cargo, c.0, c.1));
            most = most.max(cargo.iter().map(|c| c.1).sum());
            if out.from {
                if s.dock == to {
                    out.to = true;
                    break;
                }
                out.detour += s.time;
            } else if s.dock == to {
                break;
            } else {
                out.arrives += s.time;
                out.from = s.dock == from;
            }
        }
        if out.from && !out.expedition {
            out.room = self.ship(plan.ship).capacity.saturating_sub(most);
        }
        out
    }

    /// The best ship for `all[n]` takes as much as it can.
    fn assign(&self, f: Id, plans: &mut [Timetable], all: &mut [Wanted], n: usize) {
        let w = &mut all[n];
        let best = &mut w.offers[0];
        let (ship, take) = (best.ship, w.open.min(best.room));
        let plan = plans.iter_mut().find(|p| p.ship == ship).expect("every ship has a plan");
        let last = plan.stops.last().is_some_and(|s| s.dock == w.from);
        if let Some(s) = plan.stops.iter_mut().find(|s| s.dock == w.from) {
            put(&mut s.cargo, w.to, take);
        }
        if last {
            plan.stops.push(Stop { dock: w.to, expedition: false, cargo: Vec::new(), time: self.time_between(f, w.from, w.to) });
        }
        best.room -= take;
        w.open -= take;
        if best.room == 0 {
            w.offers.remove(0);
        }
        let plan = &*plan;
        for w in all {
            let Some(i) = w.offers.iter().position(|o| o.ship == ship) else { continue };
            w.offers.remove(i);
            let b = self.between(plan, w.from, w.to);
            if b.fits() {
                w.offers.push(Offer::new(ship, b.room, b.arrives, b.detour));
                w.offers.sort_by_key(Offer::rank);
            }
        }
    }

    fn plan_fleet(&mut self, f: Id) {
        let ports = self.flt(f).ports.clone();
        let mut plans = std::mem::take(&mut self.flt_mut(f).plans);
        self.measure_ways(f, &mut plans);
        let (mut wanted, expeditions) = self.compare_plans(f, &ports, &mut plans);
        self.plan_expeditions(&mut plans, expeditions);
        // the ones on their way take more
        for n in 0..wanted.len() {
            let (from, to) = (wanted[n].from, wanted[n].to);
            let offers = plans.iter().filter_map(|p| {
                let b = self.between(p, from, to);
                b.fits().then(|| Offer::new(p.ship, b.room, b.arrives, b.detour))
            });
            wanted[n].offers = offers.collect();
            wanted[n].offers.sort_by_key(Offer::rank);
            let enough = u64::from(self.time_between(f, from, to));
            while wanted[n].open > 0 && wanted[n].offers.first().is_some_and(|o| o.score >= enough) {
                self.assign(f, &mut plans, &mut wanted, n);
            }
        }
        self.send_idle(f, &mut plans, &mut wanted);
        for n in 0..wanted.len() {
            while wanted[n].open > 0 && !wanted[n].offers.is_empty() {
                self.assign(f, &mut plans, &mut wanted, n);
            }
        }
        self.plan_detours(f, &ports, &mut plans, &mut wanted);
        self.spread_ships(&ports, &mut plans);
        self.flt_mut(f).plans = plans;
    }

    /// The ways of the ships get shorter.
    fn measure_ways(&mut self, f: Id, plans: &mut [Timetable]) {
        let time = self.time;
        let passed = time - self.flt(f).planned;
        let mut oldest = time - time.min(MEASURE);
        let mut which = None;
        for (i, p) in plans.iter().enumerate() {
            if p.measured < oldest {
                (oldest, which) = (p.measured, Some(i));
            }
        }
        if let Some(i) = which {
            plans[i].measured = time;
        }
        for (i, p) in plans.iter_mut().enumerate() {
            let ship = p.ship;
            let Some(first) = p.stops.first_mut() else { continue };
            first.time = match which == Some(i) {
                true => self.time_to(ship, first.dock),
                false if first.time > passed => first.time - passed,
                false => first.time / 2,
            };
        }
        self.flt_mut(f).planned = time;
    }

    /// What waits at the docks, and what the ships expect there. Back come
    /// things without a ship, the most urgent ones first, and docks with
    /// expeditions.
    fn compare_plans(&mut self, f: Id, ports: &[Id], plans: &mut [Timetable]) -> (Vec<Wanted>, Vec<Id>) {
        let mut wanted = Vec::new();
        let mut expeditions = Vec::new();
        let mut eased: Vec<usize> = Vec::new();
        let ease = |all: &mut Vec<usize>, i: usize| {
            if !all.contains(&i) {
                all.push(i);
            }
        };
        for &dock in ports {
            // by where it goes: plan, arrival, number
            let mut coming: BTreeMap<Id, Vec<(usize, u32, u32)>> = BTreeMap::new();
            let mut fetches = None;
            for (i, p) in plans.iter().enumerate() {
                let mut arrives = 0;
                for s in &p.stops {
                    arrives += s.time;
                    if s.dock == dock {
                        if s.expedition {
                            fetches = Some(i);
                        }
                        for (to, n) in &s.cargo {
                            coming.entry(*to).or_default().push((i, arrives, *n));
                        }
                        break;
                    }
                }
            }
            match (self.dock(dock).ready, fetches) {
                (true, None) => expeditions.push(dock),
                (false, Some(i)) => {
                    plans[i].stops.retain(|s| s.dock != dock);
                    ease(&mut eased, i);
                }
                _ => {}
            }
            for &to in ports {
                let waiting = self.waiting_at(dock, to);
                let mut there = coming.remove(&to).unwrap_or_default();
                let planned: u32 = there.iter().map(|c| c.2).sum();
                let mut too_much = planned.saturating_sub(waiting);
                while too_much > 0 {
                    // the last ones to come need not
                    let last = there.iter().map(|c| c.1).max().expect("some are planned");
                    let k = there.iter().position(|c| c.1 == last).expect("it was there");
                    let (i, _, n) = there[k];
                    let less = n.min(too_much);
                    too_much -= less;
                    if less == n {
                        there.remove(k);
                    } else {
                        there[k].2 -= less;
                    }
                    if let Some(s) = plans[i].stops.iter_mut().find(|s| s.dock == dock) {
                        s.cargo.iter_mut().filter(|c| c.0 == to).for_each(|c| c.1 -= less);
                        s.cargo.retain(|c| c.1 > 0);
                    }
                    ease(&mut eased, i);
                }
                if waiting > planned {
                    let open = waiting - planned;
                    let urgency = self.urgency_at(dock, to) * open / waiting;
                    wanted.push(Wanted { from: dock, to, open, urgency, offers: Vec::new() });
                }
            }
        }
        for i in eased {
            self.shorten(f, &mut plans[i]);
        }
        wanted.sort_by_key(|w| (Reverse(w.urgency), Reverse(w.open), w.from, w.to));
        (wanted, expeditions)
    }

    /// Without stops where there is nothing to do.
    fn shorten(&mut self, f: Id, plan: &mut Timetable) {
        let mut cargo: BTreeSet<Id> = self.ship(plan.ship).loads.iter().filter_map(|l| l.to).collect();
        let mut before: Option<Id> = None;
        let mut i = 0;
        while i < plan.stops.len() {
            let s = &plan.stops[i];
            if s.cargo.is_empty() && !s.expedition && !cargo.contains(&s.dock) {
                plan.stops.remove(i);
                if let Some(next) = plan.stops.get(i).map(|s| s.dock) {
                    plan.stops[i].time = match before {
                        Some(b) => self.time_between(f, b, next),
                        None => self.time_to(plan.ship, next),
                    };
                }
            } else {
                cargo.extend(s.cargo.iter().map(|c| c.0));
                before = Some(s.dock);
                i += 1;
            }
        }
        let first = plan.stops.first().map(|s| s.dock);
        if first.is_none() || first != self.goal_dock(plan.ship) {
            self.set_goal(plan.ship, first.map(Goal::Dock));
        }
    }

    fn plan_expeditions(&mut self, plans: &mut [Timetable], mut docks: Vec<Id>) {
        // somebody who goes there anyway
        docks.retain(|dock| {
            for p in plans.iter_mut() {
                let n = p.stops.len();
                if let Some(s) = p.stops.last_mut().filter(|s| s.dock == *dock && !s.expedition && s.cargo.is_empty()) {
                    // (somebody who carries nothing else away)
                    if n == 1 && self.ship(p.ship).loads.iter().any(|l| l.to != Some(*dock)) {
                        continue;
                    }
                    s.expedition = true;
                    return false;
                }
            }
            true
        });
        for p in plans.iter_mut() {
            if docks.is_empty() {
                break;
            }
            let idle = self.ship(p.ship).loads.is_empty() && p.stops.iter().all(|s| !s.expedition && s.cargo.is_empty());
            if !idle {
                continue;
            }
            let Some((dock, time)) = self.nearest_dock(p.ship, &docks) else { continue };
            docks.retain(|d| *d != dock);
            p.stops = vec![Stop { dock, expedition: true, cargo: Vec::new(), time }];
            self.set_goal(p.ship, Some(Goal::Dock(dock)));
        }
    }

    /// Ships without anything to do fetch what is left.
    fn send_idle(&mut self, f: Id, plans: &mut [Timetable], wanted: &mut [Wanted]) {
        let idle = |s: &State, p: &Timetable| match &p.stops[..] {
            [] => true,
            [one] => !one.expedition && one.cargo.is_empty() && s.ship(p.ship).loads.is_empty(),
            _ => false,
        };
        let mut ships: Vec<usize> = (0..plans.len()).filter(|i| idle(self, &plans[*i])).collect();
        for n in 0..wanted.len() {
            while wanted[n].open > 0 && !ships.is_empty() {
                let (from, to) = (wanted[n].from, wanted[n].to);
                let far = |i: &usize| (self.time_to(plans[*i].ship, from), *i);
                let (time, i) = ships.iter().map(far).min().expect("there is one");
                let ship = plans[i].ship;
                let take = wanted[n].open.min(self.ship(ship).capacity);
                if take == 0 {
                    ships.retain(|s| *s != i);
                    continue;
                }
                plans[i].stops = vec![
                    Stop { dock: from, expedition: false, cargo: vec![(to, take)], time },
                    Stop { dock: to, expedition: false, cargo: Vec::new(), time: self.time_between(f, from, to) },
                ];
                self.set_goal(ship, Some(Goal::Dock(from)));
                wanted[n].open -= take;
                ships.retain(|s| *s != i);
                wanted.iter_mut().for_each(|w| w.offers.retain(|o| o.ship != ship));
            }
        }
    }

    /// The rest goes with ships that pass near by.
    fn plan_detours(&self, f: Id, ports: &[Id], plans: &mut [Timetable], wanted: &mut [Wanted]) {
        let mut near: BTreeMap<Id, Vec<Id>> = BTreeMap::new();
        for dock in wanted.iter().filter(|w| w.open > 0).flat_map(|w| [w.from, w.to]) {
            near.entry(dock).or_insert_with(|| {
                let close = |o: &Id| *o == dock || self.flt(f).way(dock, *o).is_some_and(|w| w.cost < SAME_AREA);
                ports.iter().copied().filter(close).collect()
            });
        }
        let stop = |before: Id, dock: Id, cargo: Vec<(Id, u32)>| Stop { dock, expedition: false, cargo, time: self.time_between(f, before, dock) };
        for w in wanted {
            for p in plans.iter_mut() {
                if w.open == 0 {
                    break;
                }
                if p.stops.is_empty() {
                    continue;
                }
                let capacity = self.ship(p.ship).capacity;
                let place = |d: Id| p.stops.iter().position(|s| s.dock == d);
                let close = |d: Id, i: usize| p.stops.get(i).is_some_and(|s| s.dock != d && near[&d].contains(&s.dock));
                let expedition = p.stops.iter().position(|s| s.expedition);
                let last = p.stops.len() - 1;
                match (place(w.from), place(w.to)) {
                    (Some(_), Some(_)) => {}
                    (Some(i), None) => {
                        if expedition.is_some_and(|e| e <= i) {
                            continue;
                        }
                        let ends = i == last;
                        if !ends && !close(w.to, i + 1) {
                            continue;
                        }
                        let take = w.open.min(if ends { capacity } else { self.room_at(p, w.from) });
                        if take == 0 {
                            continue;
                        }
                        w.open -= take;
                        put(&mut p.stops[i].cargo, w.to, take);
                        p.stops.insert(i + 1, stop(w.from, w.to, Vec::new()));
                        if !ends {
                            p.stops[i + 2].time = self.time_between(f, w.to, p.stops[i + 2].dock);
                        }
                    }
                    (None, None) if close(w.from, last) => {
                        if expedition.is_some() {
                            continue;
                        }
                        let take = w.open.min(capacity);
                        if take == 0 {
                            continue;
                        }
                        w.open -= take;
                        let before = p.stops[last].dock;
                        p.stops.push(stop(before, w.from, vec![(w.to, take)]));
                        p.stops.push(stop(w.from, w.to, Vec::new()));
                    }
                    (None, Some(i)) => {
                        if i == 0 || !close(w.from, i - 1) || expedition.is_some_and(|e| e < i) {
                            continue;
                        }
                        let before = p.stops[i - 1].dock;
                        let take = w.open.min(self.room_at(p, before));
                        if take == 0 {
                            continue;
                        }
                        w.open -= take;
                        p.stops[i].time = self.time_between(f, w.from, w.to);
                        p.stops.insert(i, stop(before, w.from, vec![(w.to, take)]));
                    }
                    (None, None) => {
                        let Some(i) = (0..last).find(|i| close(w.from, *i) && close(w.to, i + 1)) else { continue };
                        if expedition.is_some_and(|e| e <= i) {
                            continue;
                        }
                        let before = p.stops[i].dock;
                        let take = w.open.min(self.room_at(p, before));
                        if take == 0 {
                            continue;
                        }
                        w.open -= take;
                        p.stops[i + 1].time = self.time_between(f, w.to, p.stops[i + 1].dock);
                        p.stops.insert(i + 1, stop(w.from, w.to, Vec::new()));
                        p.stops.insert(i + 1, stop(before, w.from, vec![(w.to, take)]));
                    }
                }
            }
        }
    }

    /// Ships without any plan wait where few others are.
    fn spread_ships(&mut self, ports: &[Id], plans: &mut [Timetable]) {
        let mut ships: BTreeMap<Id, u32> = BTreeMap::new();
        let mut idle = Vec::new();
        for (i, p) in plans.iter().enumerate() {
            if p.stops.is_empty() {
                idle.push(i);
                for d in ports {
                    if self.way_to_dock(p.ship, *d).is_some() {
                        *ships.entry(*d).or_default() += 1;
                    }
                }
            } else {
                p.stops.iter().for_each(|s| *ships.entry(s.dock).or_default() += 1);
            }
        }
        for i in idle {
            let ship = plans[i].ship;
            let fewest = ships.values().min().copied().unwrap_or(0);
            let all: Vec<Id> = ports.iter().copied().filter(|d| ships.get(d).is_none_or(|n| *n == fewest)).collect();
            let Some((dock, time)) = self.nearest_dock(ship, &all) else { continue };
            if time >= NEAR {
                plans[i].stops.push(Stop { dock, expedition: false, cargo: Vec::new(), time });
                self.set_goal(ship, Some(Goal::Dock(dock)));
            }
            if let Some(n) = ships.get_mut(&dock) {
                *n -= 1;
                if *n == 0 {
                    ships.remove(&dock);
                }
            }
        }
    }

    // ------------------------------------------------------------ the map

    /// Two places for ports at the same water make ships useful.
    pub(crate) fn recalc_seafaring(&mut self) {
        self.seafaring = false;
        let mut known: HashSet<Pt> = HashSet::new();
        for p in self.ground.port_spaces.iter() {
            let mut open = self.ground.docks(*p, true);
            let mut seen: HashSet<Pt> = open.iter().copied().collect();
            while let Some(q) = open.pop() {
                if known.contains(&q) {
                    self.seafaring = true;
                    return;
                }
                for n in self.ground.size.neighbours(q) {
                    if self.ground[n].caps & (caps::SWIM | caps::WALK) == caps::SWIM && seen.insert(n) {
                        open.push(n);
                    }
                }
            }
            known.extend(seen);
        }
    }

    /// The first one of the docks that a ship on its way will reach.
    pub(crate) fn goal_dock(&self, ship: Id) -> Option<Id> {
        match self.as_ship(ship)?.goal {
            Some(Goal::Dock(d)) => Some(d).filter(|d| self.as_dock(*d).is_some()),
            _ => None,
        }
    }

    /// By number: wares or workers of that kind that wait at a dock.
    pub fn waiting_kinds(&self, dock: Id) -> Vec<(Item, u32)> {
        self.count_loads(&self.dock(dock).waiting)
    }

    pub fn count_loads(&self, loads: &[Load]) -> Vec<(Item, u32)> {
        let mut out: Vec<(Item, u32)> = Vec::new();
        for l in loads {
            let item = match (self.as_ware(l.what), self.as_worker(l.what)) {
                (Some(w), _) => Item::Ware(w.kind),
                (_, Some(w)) => Item::Worker(WorkerId(w.kind.0)),
                _ => continue,
            };
            match out.iter_mut().find(|o| o.0 == item) {
                Some(o) => o.1 += 1,
                None => out.push((item, 1)),
            }
        }
        out
    }

    /// Ships on expeditions belong to no fleet.
    pub fn on_voyage(&self, ship: Id) -> bool {
        self.as_ship(ship).is_some_and(|s| !matches!(s.phase, Phase::Transport))
    }
}
