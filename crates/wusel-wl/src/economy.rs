// Copyright (C) 2002-2026 by the Widelands Development Team
//
// Ported from Widelands (https://github.com/widelands/widelands), commit 9746dcea8b5c
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! The economy: who needs what, who has it, and how it gets there.
//!
//! All flags that are connected by roads share two economies, one for wares
//! and one for workers.

use crate::arena::Id;
use crate::bob::Signal;
use crate::ground::{Pt, step_time};
use crate::road::MAX_PRIORITY;
use crate::soldier::{Preference, Wanted};
use crate::state::{Class, Event, State, What, class, number};
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashSet};
use wusel_formats_wl::model::{Item, WareId, WorkerId};

/// So many are never there: always needed.
pub const NEVER_ENOUGH: u32 = 65_534;
/// Milliseconds between a change and the next look at everything.
const SOON: u32 = 200;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Supply {
    /// Everything in a warehouse.
    Stock(Id),
    Ware(Id),
    Worker(Id),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Target {
    pub amount: u32,
    changed: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Economy {
    pub player: u8,
    pub class: Class,
    pub flags: Vec<Id>,
    pub warehouses: Vec<Id>,
    pub(crate) requests: Vec<Id>,
    supplies: Vec<Supply>,
    /// By number of ware or worker.
    pub stock: Vec<u32>,
    pub targets: Vec<Target>,
    splits: Vec<[Id; 2]>,
    timer: u32,
    due: Option<u32>,
    /// The flag the coming balance is tied to: whichever economy it is in by
    /// then gets it.
    due_at: Option<Id>,
    districts: u32,
}

/// How urgent a building's wish is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Priority {
    VeryLow,
    Low,
    #[default]
    Normal,
    High,
    VeryHigh,
}

impl Priority {
    fn weight(self) -> u64 {
        match self {
            Priority::VeryLow => 0,
            Priority::Low => 1,
            Priority::Normal => 64,
            Priority::High => 4096,
            Priority::VeryHigh => u32::MAX.into(),
        }
    }

    pub(crate) fn on_flags(self) -> u8 {
        match self {
            Priority::VeryLow => 0,
            Priority::Low => 2,
            Priority::Normal => 7,
            Priority::High => 12,
            Priority::VeryHigh => MAX_PRIORITY,
        }
    }
}

/// What happens when the thing arrives.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Purpose {
    /// The first or second one of a road.
    Carrier(u8),
    /// Into the building's store of that number.
    Queue(u8),
    /// The place in a production site.
    Position(u8),
    Builder,
    Soldier,
    /// To make a new worker in a warehouse.
    Plan,
    FlagJob,
    /// Who works in a market.
    MarketCarrier,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Request {
    pub item: Item,
    pub target: Id,
    pub economy: Option<Id>,
    pub count: u32,
    pub transfers: Vec<Id>,
    pub purpose: Purpose,
    /// No higher rank instead.
    pub exact: bool,
    pub wanted: Wanted,
    pub preference: Preference,
    required: u32,
    interval: u32,
    last: u32,
}

impl Request {
    pub fn open(&self) -> bool {
        (self.transfers.len() as u32) < self.count
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Transfer {
    pub request: Option<Id>,
    pub destination: Id,
    /// A ware or a worker.
    pub load: Id,
    pub route: Route,
}

impl Transfer {
    pub fn steps_left(&self) -> u32 {
        (self.route.flags.len() as u32).wrapping_sub(1)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Route {
    pub flags: Vec<Id>,
    /// Milliseconds, a bit more where many wares wait.
    pub cost: i32,
}

#[derive(Clone, Copy)]
struct Cell {
    round: u32,
    cost: i32,
    from: Option<Id>,
    closed: bool,
}

thread_local! {
    static SPARE: RefCell<(u32, Vec<Cell>)> = const { RefCell::new((0, Vec::new())) };
}

/// Goes along roads from flag to flag, the nearest one first.
struct Search<'a> {
    state: &'a State,
    class: Class,
    goal: Option<Pt>,
    round: u32,
    cells: Vec<Cell>,
    open: BinaryHeap<Reverse<(i32, u32, Id)>>,
    n: u32,
}

impl Drop for Search<'_> {
    fn drop(&mut self) {
        SPARE.with_borrow_mut(|spare| spare.1 = std::mem::take(&mut self.cells));
    }
}

impl<'a> Search<'a> {
    fn new(state: &'a State, class: Class, goal: Option<Pt>) -> Self {
        let (round, cells) = SPARE.with_borrow_mut(|spare| {
            if spare.0 == u32::MAX {
                *spare = (0, Vec::new());
            }
            spare.0 += 1;
            (spare.0, std::mem::take(&mut spare.1))
        });
        Self { state, class, goal, round, cells, open: BinaryHeap::new(), n: 0 }
    }

    fn cell(&mut self, id: Id) -> &mut Cell {
        const NEW: Cell = Cell { round: 0, cost: 0, from: None, closed: false };
        let i = id.slot();
        if i >= self.cells.len() {
            self.cells.resize(i + 1, NEW);
        }
        if self.cells[i].round != self.round {
            self.cells[i] = Cell { cost: i32::MAX, ..NEW };
        }
        &mut self.cells[i]
    }

    fn push(&mut self, id: Id, cost: i32, from: Option<Id>) {
        let round = self.round;
        let c = self.cell(id);
        if c.closed || cost > c.cost || (c.round == round && from.is_none()) {
            return;
        }
        *c = Cell { round, cost, from, closed: false };
        let left = self.goal.map_or(0, |g| self.state.ground.distance(self.state.flag(id).at, g) as i32 * step_time(-8));
        self.n += 1;
        self.open.push(Reverse((cost.saturating_add(left), self.n, id)));
    }

    /// The next flag and what it costs to get there.
    fn step(&mut self) -> Option<(Id, i32)> {
        loop {
            let Reverse((_, _, id)) = self.open.pop()?;
            let c = self.cell(id);
            if std::mem::replace(&mut c.closed, true) {
                continue;
            }
            let cost = c.cost;
            let flag = self.state.flag(id);
            for r in flag.roads.into_iter().flatten() {
                let road = self.state.road(r);
                if road.waterway && self.class == Class::Workers {
                    continue;
                }
                let end = usize::from(road.flags[0] != id);
                let (other, mut c) = (road.flags[1 - end], road.cost[end]);
                if self.class == Class::Wares {
                    c += c * (flag.wares.len() + self.state.flag(other).wares.len()) as i32 / 2;
                }
                self.push(other, cost.saturating_add(c), Some(id));
            }
            if let Some(dock) = flag.building.and_then(|b| self.state.dock_of(b)) {
                for (other, c) in self.state.over_the_sea(dock) {
                    self.push(other, cost.saturating_add(c), Some(id));
                }
            }
            return Some((id, cost));
        }
    }

    fn route(&mut self, to: Id) -> Route {
        let cost = self.cell(to).cost;
        let mut flags = vec![to];
        while let Some(f) = self.cell(flags[flags.len() - 1]).from {
            flags.push(f);
        }
        flags.reverse();
        Route { flags, cost }
    }
}

impl State {
    pub(crate) fn find_route(&self, from: Id, to: Id, class: Class) -> Option<Route> {
        self.find_nearest(&[from], to, class)
    }

    /// From one of these flags.
    fn find_nearest(&self, from: &[Id], to: Id, class: Class) -> Option<Route> {
        let mut search = Search::new(self, class, Some(self.flag(to).at));
        for f in from {
            search.push(*f, 0, None);
        }
        while let Some((flag, _)) = search.step() {
            if flag == to {
                return Some(search.route(to));
            }
        }
        None
    }

    pub(crate) fn closest_warehouse(&self, from: Id, class: Class, fits: impl Fn(&State, Id) -> bool) -> Option<Id> {
        let economy = self.economies.get(self.economy_of(from, class)?)?;
        if economy.warehouses.is_empty() {
            return None;
        }
        let mut search = Search::new(self, class, None);
        search.push(from, 0, None);
        while let Some((flag, _)) = search.step() {
            if let Some(b) = self.flag(flag).building
                && self.building(b).warehouse().is_some()
                && fits(self, b)
            {
                return Some(b);
            }
        }
        None
    }

    // ------------------------------------------------------------ flags of an economy

    pub fn economy(&self, id: Id) -> Option<&Economy> {
        self.economies.get(id)
    }

    /// All of a player: number, and what is in it.
    pub fn economies(&self, player: u8) -> impl Iterator<Item = (Id, &Economy)> {
        self.economies.iter().filter(move |(_, e)| e.player == player)
    }

    pub(crate) fn create_economy(&mut self, player: u8, class: Class) -> Id {
        let tribe = self.tribe(player);
        let mut targets = vec![Target { amount: NEVER_ENOUGH, changed: 0 }; if class == Class::Wares { self.data.wares.len() } else { self.data.workers.len() }];
        if class == Class::Wares {
            targets.fill(Target::default());
            for w in tribe.wares.iter().flatten() {
                targets[w.ware.index()].amount = w.target_quantity.unwrap_or(NEVER_ENOUGH);
            }
        } else {
            for w in tribe.workers.iter().flatten() {
                targets[w.worker.index()].amount = w.target_quantity.unwrap_or(NEVER_ENOUGH);
            }
        }
        self.economies.add(Economy {
            player,
            class,
            flags: Vec::new(),
            warehouses: Vec::new(),
            requests: Vec::new(),
            supplies: Vec::new(),
            stock: vec![0; targets.len()],
            targets,
            splits: Vec::new(),
            timer: 0,
            due: None,
            due_at: None,
            districts: 0,
        })
    }

    fn eco(&mut self, id: Id) -> &mut Economy {
        self.economies.get_mut(id).expect("an economy")
    }

    pub(crate) fn economy_add_flag(&mut self, economy: Id, flag: Id) {
        self.eco(economy).flags.push(flag);
        let class = self.eco(economy).class;
        self.set_economy(flag, class, Some(economy));
    }

    /// The last one takes the economy with it.
    pub(crate) fn economy_remove_flag(&mut self, economy: Id, flag: Id) {
        self.take_flag(economy, flag);
        if self.eco(economy).flags.is_empty() {
            self.economies.remove(economy);
        }
    }

    fn take_flag(&mut self, economy: Id, flag: Id) {
        let class = self.eco(economy).class;
        self.set_economy(flag, class, None);
        let flags = &mut self.eco(economy).flags;
        if let Some(i) = flags.iter().position(|f| *f == flag) {
            flags.swap_remove(i);
        }
    }

    pub(crate) fn check_merge(&mut self, flags: [Id; 2], class: Class) {
        let [Some(mut a), Some(mut b)] = flags.map(|f| self.economy_of(f, class)) else { return };
        if a == b {
            return;
        }
        if self.eco(a).flags.len() < self.eco(b).flags.len() {
            std::mem::swap(&mut a, &mut b);
        }
        let targets = self.eco(b).targets.clone();
        for (t, other) in self.eco(a).targets.iter_mut().zip(targets) {
            if t.changed < other.changed {
                *t = other;
            }
        }
        while let Some(f) = self.eco(b).flags.first().copied() {
            self.take_flag(b, f);
            self.economy_add_flag(a, f);
        }
        let splits = std::mem::take(&mut self.eco(b).splits);
        self.eco(a).splits.extend(splits);
        self.economies.remove(b);
    }

    /// A road between them is gone; whether they are still connected is
    /// found out later.
    pub(crate) fn check_split(&mut self, flags: [Id; 2], class: Class) {
        if let Some(e) = self.economy_of(flags[0], class) {
            self.eco(e).splits.push(flags);
            self.rebalance(e);
        }
    }

    fn check_splits(&mut self, id: Id) {
        let class = self.eco(id).class;
        while let Some(pair) = self.eco(id).splits.pop() {
            let mut there = pair.into_iter().filter(|f| self.as_flag(*f).is_some());
            let (Some(a), b) = (there.next(), there.next()) else { continue };
            let ours = |s: &State, f: Id| s.economy_of(f, class) == Some(id);
            if !ours(self, a) || b.is_some_and(|b| !ours(self, b)) {
                continue;
            }
            let mut search = Search::new(self, class, b.map(|b| self.flag(b).at));
            search.push(a, 0, None);
            let mut reached = Vec::new();
            let mut connected = false;
            while let Some((f, _)) = search.step() {
                if Some(f) == b {
                    connected = true;
                    break;
                }
                reached.push(f);
            }
            drop(search);
            if !connected && reached.len() < self.eco(id).flags.len() {
                reached.sort();
                self.split(id, reached);
            }
        }
    }

    fn split(&mut self, id: Id, flags: Vec<Id>) {
        let (player, class) = (self.eco(id).player, self.eco(id).class);
        let new = self.create_economy(player, class);
        self.eco(new).targets = self.eco(id).targets.clone();
        for f in flags {
            self.take_flag(id, f);
            self.economy_add_flag(new, f);
        }
        self.recalc_districts(new);
        self.rebalance(id);
        self.rebalance(new);
    }

    // ------------------------------------------------------------ what is in it

    /// `other`: the economy of the other class, which could make something
    /// of it.
    pub(crate) fn economy_add(&mut self, id: Id, number: usize, count: u32, other: Option<Id>) {
        self.eco(id).stock[number] += count;
        self.rebalance(id);
        if let Some(o) = other {
            self.rebalance(o);
        }
    }

    pub(crate) fn economy_remove(&mut self, id: Id, number: usize, count: u32) {
        let n = &mut self.eco(id).stock[number];
        debug_assert!(*n >= count);
        *n = n.saturating_sub(count);
    }

    pub(crate) fn economy_add_warehouse(&mut self, id: Id, warehouse: Id) {
        self.eco(id).warehouses.push(warehouse);
    }

    pub(crate) fn economy_remove_warehouse(&mut self, id: Id, warehouse: Id) {
        let e = self.eco(id);
        let class = e.class as usize;
        let Some(i) = e.warehouses.iter().position(|w| *w == warehouse) else { return };
        e.warehouses.swap_remove(i);
        for f in e.flags.clone() {
            let center = &mut self.flag_mut(f).centers[class];
            if *center == Some(warehouse) {
                *center = None;
            }
        }
        self.rebalance(id);
    }

    pub(crate) fn add_supply(&mut self, id: Id, supply: Supply) {
        self.eco(id).supplies.push(supply);
        self.rebalance(id);
    }

    pub(crate) fn remove_supply(&mut self, id: Id, supply: Supply) {
        let supplies = &mut self.eco(id).supplies;
        if let Some(i) = supplies.iter().position(|s| *s == supply) {
            supplies.swap_remove(i);
        }
    }

    pub(crate) fn set_target(&mut self, id: Id, number: usize, amount: u32) {
        let changed = self.time;
        if let Some(t) = self.economies.get_mut(id).and_then(|e| e.targets.get_mut(number)) {
            *t = Target { amount, changed };
        }
    }

    pub(crate) fn rebalance(&mut self, id: Id) {
        self.rebalance_in(id, SOON);
    }

    fn rebalance_in(&mut self, id: Id, delay: u32) {
        let time = self.time;
        let Some(e) = self.economies.get_mut(id) else { return };
        let due = time + delay;
        let Some(&flag) = e.flags.first() else { return };
        if e.due_at == Some(flag) && e.due.is_some_and(|d| d <= due) {
            return;
        }
        (e.due, e.due_at) = (Some(due), Some(flag));
        let (class, timer) = (e.class, e.timer);
        self.schedule(delay, Event::Settle(flag, class, timer));
    }

    /// Whether more should be made. `flag`: of the site that asks.
    pub fn needs(&self, id: Id, item: Item, flag: Option<Id>) -> bool {
        let e = self.economies.get(id).expect("an economy");
        let n = number(item);
        let target = e.targets[n].amount;
        let soldier = item == Item::Worker(self.tribe(e.player).soldier);
        if target > 0 && !e.warehouses.is_empty() {
            let here = flag.map(|f| self.flag(f).centers[e.class as usize]);
            let share = if here.is_some() && e.districts > 0 { target.div_ceil(e.districts) } else { 0 };
            let (mut all, mut near) = (0, 0);
            let (mut normal, mut prefer, mut prefer_far) = (false, false, false);
            for w in &e.warehouses {
                let b = self.building(*w);
                let house = b.warehouse().expect("a warehouse");
                let mut stock = house.stock(item);
                if soldier {
                    if house.garrison >= stock {
                        continue;
                    }
                    stock -= house.garrison;
                }
                all += stock;
                if let Some(center) = here {
                    let policy = house.policy(item);
                    if center == self.flag(b.flag).centers[e.class as usize] {
                        near += stock;
                        normal |= policy == Policy::Normal;
                        prefer |= policy == Policy::Prefer;
                    } else {
                        prefer_far |= policy == Policy::Prefer;
                    }
                    if near >= share && all >= target {
                        return false;
                    }
                } else if all >= target {
                    return false;
                }
            }
            if here.is_some() && all >= target && ((!normal && !prefer) || (prefer_far && !prefer)) {
                return false;
            }
            return true;
        }
        e.requests.iter().filter_map(|r| self.requests.get(*r)).any(|r| r.item == item && r.open() && (!soldier || r.wanted.recruit()))
    }

    // ------------------------------------------------------------ requests

    pub(crate) fn create_request(&mut self, target: Id, item: Item, purpose: Purpose) -> Id {
        let time = self.time;
        let r = self.requests.add(Request {
            item,
            target,
            economy: None,
            count: 1,
            transfers: Vec::new(),
            purpose,
            exact: false,
            wanted: Wanted::default(),
            preference: Preference::Any,
            required: time,
            interval: 0,
            last: time,
        });
        self.set_request_economy(r, self.economy_of(target, class(item)));
        r
    }

    fn req(&mut self, id: Id) -> &mut Request {
        self.requests.get_mut(id).expect("a request")
    }

    pub(crate) fn request_mut(&mut self, id: Id) -> &mut Request {
        self.req(id)
    }

    pub fn request(&self, id: Id) -> Option<&Request> {
        self.requests.get(id)
    }

    pub(crate) fn set_request_economy(&mut self, id: Id, economy: Option<Id>) {
        let old = self.req(id).economy;
        if old == economy {
            return;
        }
        if let Some(e) = old {
            let requests = &mut self.eco(e).requests;
            if let Some(i) = requests.iter().position(|r| *r == id) {
                requests.swap_remove(i);
            }
        }
        self.req(id).economy = economy;
        if let Some(e) = economy {
            self.eco(e).requests.push(id);
            self.rebalance(e);
        }
    }

    pub(crate) fn drop_request(&mut self, id: Id) {
        if self.requests.get(id).is_none() {
            return;
        }
        self.set_request_economy(id, None);
        while !self.req(id).transfers.is_empty() {
            self.cancel_transfer(id, 0);
        }
        self.requests.remove(id);
    }

    pub(crate) fn set_request_count(&mut self, id: Id, count: u32) {
        self.req(id).count = count;
        while let Some(last) = self.requests.get(id).and_then(|r| (r.transfers.len() as u32 > count).then(|| r.transfers.len() - 1)) {
            self.cancel_transfer(id, last);
        }
    }

    pub(crate) fn set_request_interval(&mut self, id: Id, interval: u32) {
        self.req(id).interval = interval;
    }

    fn required_time(&self, r: &Request, nr: u32) -> u32 {
        if nr == 0 || r.interval == 0 {
            return r.required;
        }
        if self.time >= r.required && self.time - r.required > 2 * r.interval {
            if nr == 1 {
                return r.required + (self.time - r.required) / 2;
            }
            return self.time + r.interval * (nr - 2);
        }
        r.required + r.interval * nr
    }

    /// Bigger is more urgent.
    fn urgency(&self, id: Id, cost: i32) -> u64 {
        /// Milliseconds that nobody new comes after one was sent away.
        const LEFT_ALONE: u32 = 18_000;
        let r = self.requests.get(id).expect("a request");
        let building = self.as_building(r.target);
        let priority = building.map_or(Priority::Normal, |b| b.priority(r.item));
        if let (Some(b), Item::Worker(_)) = (building, r.item)
            && b.evicted.is_some_and(|t| self.time - t < LEFT_ALONE)
        {
            return 0;
        }
        match priority {
            Priority::VeryHigh => return u64::MAX,
            Priority::VeryLow => return 0,
            _ => {}
        }
        let since = if building.is_some_and(|b| b.construction().is_some()) { self.required_time(r, r.transfers.len() as u32) } else { r.last };
        let waited = if self.time > since { self.time - since } else { 1 };
        priority.weight() * u64::from(waited) * (30_000 - cost).max(1) as u64
    }

    fn start_transfer(&mut self, id: Id, supply: Supply) {
        let r = self.requests.get(id).expect("a request").clone();
        let load = match (supply, r.item) {
            (Supply::Stock(house), Item::Ware(w)) => self.launch_ware(house, w),
            (Supply::Stock(house), Item::Worker(w)) if w == self.tribe(self.owner(house)).soldier => self.launch_soldier(house, &r.wanted, false, r.preference),
            (Supply::Stock(house), Item::Worker(w)) => self.launch_worker(house, w),
            (Supply::Ware(x) | Supply::Worker(x), _) => x,
        };
        let transfer = self.transfers.add(Transfer { request: Some(id), destination: r.target, load, route: Route::default() });
        match r.item {
            Item::Ware(_) => self.ware_transfer(load, transfer),
            Item::Worker(_) => self.start_transfer_task(load, transfer),
        }
        self.req(id).transfers.push(transfer);
    }

    fn cancel_transfer(&mut self, request: Id, index: usize) {
        let t = self.req(request).transfers.remove(index);
        self.end_transfer(t);
    }

    /// Tells the ware or worker that nobody waits for it any more.
    fn end_transfer(&mut self, id: Id) {
        let Some(t) = self.transfers.remove(id) else { return };
        match self.things.get(t.load).map(|t| &t.what) {
            Some(What::Ware(_)) => self.ware_transfer_cancelled(t.load),
            Some(What::Bob(_)) => {
                self.worker_mut(t.load).transfer = None;
                self.signal(t.load, Signal::Cancel);
            }
            _ => {}
        }
    }

    pub(crate) fn transfer_failed(&mut self, id: Id) {
        let Some(t) = self.transfers.get(id) else { return };
        match t.request {
            Some(r) => {
                self.transfers.remove(id);
                if let Some(r) = self.requests.get_mut(r) {
                    r.transfers.retain(|x| *x != id);
                }
            }
            None => self.end_transfer(id),
        }
    }

    pub(crate) fn transfer_finished(&mut self, id: Id) {
        let Some(t) = self.transfers.remove(id) else { return };
        let ware = self.as_ware(t.load).map(|w| w.kind);
        if ware.is_some() {
            self.remove(t.load);
        }
        let Some(request) = t.request else {
            match ware {
                Some(kind) => self.receive_ware(t.destination, kind),
                None => self.incorporate_soon(t.load),
            }
            return;
        };
        let r = self.req(request);
        r.transfers.retain(|x| *x != id);
        let r = r.clone();
        let required = self.required_time(&r, 1);
        let q = self.req(request);
        q.required = required;
        q.count -= 1;
        let worker = ware.is_none().then_some(t.load);
        self.arrived(request, &r, worker);
    }

    fn arrived(&mut self, id: Id, r: &Request, worker: Option<Id>) {
        match (r.purpose, worker) {
            (Purpose::Carrier(slot), Some(w)) => {
                self.drop_request(id);
                self.carrier_came(r.target, slot.into(), w);
            }
            (Purpose::FlagJob, Some(w)) => {
                self.drop_request(id);
                self.flag_mut(r.target).jobs.retain(|j| !matches!(j, crate::road::FlagJob::Geologist(q) if *q == id));
                self.start_program(w, "expedition");
            }
            (Purpose::Queue(n), _) => self.queue_gets(r.target, n.into(), worker),
            (Purpose::Position(n), Some(w)) => self.position_filled(r.target, n.into(), w),
            (Purpose::Builder, Some(w)) => {
                self.drop_request(id);
                self.builder_came(r.target, w);
            }
            (Purpose::MarketCarrier, Some(w)) => {
                self.drop_request(id);
                self.market_carrier_came(r.target, w);
            }
            (Purpose::Soldier, Some(w)) => self.soldier_came(r.target, w),
            (Purpose::Plan, Some(w)) => self.incorporate_soon(w),
            (Purpose::Plan, None) => {
                if let Item::Ware(w) = r.item {
                    self.stock_add(r.target, Item::Ware(w), 1);
                    self.update_plans(r.target);
                }
            }
            _ => {}
        }
    }

    /// Where something goes next that is at `location`. `None`: it is there.
    pub(crate) fn next_step(&mut self, transfer: Id, location: Id) -> Result<Option<Id>, ()> {
        let t = self.transfers.get(transfer).ok_or(())?;
        let class = if self.as_ware(t.load).is_some() { Class::Wares } else { Class::Workers };
        let to = t.destination;
        let economy = self.economy_of(location, class).ok_or(())?;
        if self.economy_of(to, class) != Some(economy) {
            return Err(());
        }
        if location == to {
            return Ok(None);
        }
        let (here, there) = (self.base_flag(location).ok_or(())?, self.base_flag(to).ok_or(())?);
        if here == there {
            return Ok(Some(if here == location { to } else { here }));
        }
        let Some(mut route) = self.find_route(here, there, class) else {
            self.check_split([here, there], class);
            return Err(());
        };
        // (a road counts as its first flag)
        if route.flags.len() > 1 && self.as_road(location).is_some_and(|r| r.flags[1] == route.flags[1]) {
            route.flags.remove(0);
        }
        if route.flags.len() > 1 && self.as_road(to).is_some_and(|r| r.flags[1] == route.flags[route.flags.len() - 2]) {
            route.flags.pop();
        }
        let joined = |a: Id, b: Id| match class {
            Class::Wares => self.road_between(a, b),
            Class::Workers => self.land_road(a, b),
        };
        let port = |s: &State, f: Id| s.flag(f).building.and_then(|b| Some((b, s.dock_of(b)?)));
        let mut sea = None;
        if let [first, second, ..] = route.flags[..]
            && joined(first, second).is_none()
        {
            // over the sea from here
            let (house, dock) = port(self, first).ok_or(())?;
            sea = Some(if location == dock {
                port(self, second).ok_or(())?.1
            } else if location == house {
                dock
            } else if location == first || class == Class::Wares {
                house
            } else {
                first
            });
        } else if let [first, second, third, ..] = route.flags[..]
            && class == Class::Wares
            && location == first
            && joined(second, third).is_none()
        {
            sea = Some(port(self, second).ok_or(())?.0);
        }
        let next = if let Some(next) = sea {
            next
        } else if self.as_flag(location).is_some() {
            match route.flags.get(1) {
                Some(_) if class == Class::Wares && route.flags.len() == 2 && self.as_building(to).is_some() => to,
                Some(f) => *f,
                None => to,
            }
        } else {
            route.flags[0]
        };
        self.transfers.get_mut(transfer).expect("it was there").route = route;
        Ok(Some(next))
    }

    // ------------------------------------------------------------ balance

    fn supply_count(&self, supply: Supply, r: &Request) -> u32 {
        match (supply, r.item) {
            (Supply::Ware(w), item) => u32::from(item == Item::Ware(self.ware(w).kind)),
            (Supply::Worker(w), Item::Worker(kind)) => {
                let worker = self.worker(w);
                let fits = worker.kind == kind || (!r.exact && self.data.can_act_as(worker.kind, kind));
                (fits && worker.ware.is_none() && self.fits(w, &r.wanted)).into()
            }
            (Supply::Worker(_), Item::Ware(_)) => 0,
            (Supply::Stock(house), item) => self.stock_for(house, item, &r.wanted, r.exact),
        }
    }

    /// Where it is: a flag, a road or a building.
    fn supply_place(&self, supply: Supply) -> Option<Id> {
        match supply {
            Supply::Stock(b) => Some(b),
            Supply::Worker(w) => self.worker(w).location,
            Supply::Ware(w) => {
                let l = self.ware(w).location?;
                if let Some(s) = self.as_ship(l) {
                    return self.goal_dock(l).or_else(|| self.fleet(s.fleet?)?.ports.first().copied());
                }
                self.as_worker(l).map_or(Some(l), |w| w.location)
            }
        }
    }

    fn supply_flag(&self, supply: Supply) -> Option<Id> {
        self.base_flag(self.supply_place(supply)?)
    }

    fn best_supply(&self, id: Id, r: &Request, radius: u32) -> Option<(Supply, i32)> {
        /// If nothing is nearer than this, other districts are asked, too.
        const FAR: u32 = 8;
        let e = self.economies.get(id).expect("an economy");
        let target = self.base_flag(r.target)?;
        let at = self.flag(target).at;
        let center = |f: Id| self.flag(f).centers[e.class as usize];
        let all_second = radius < u32::MAX;
        let mut nearest = radius;
        let mut seen = HashSet::new();
        let (mut found, mut others) = (Vec::new(), Vec::new());
        for s in &e.supplies {
            if self.supply_count(*s, r) == 0 {
                continue;
            }
            let Some(flag) = self.supply_flag(*s) else { continue };
            if !seen.insert(flag) {
                continue;
            }
            if all_second || center(target).is_none() || center(target) != center(flag) {
                others.push((*s, flag));
                continue;
            }
            nearest = nearest.min(self.ground.distance(at, self.flag(flag).at));
            found.push((*s, flag));
        }
        if all_second || nearest >= FAR {
            for (s, flag) in others {
                let d = self.ground.distance(at, self.flag(flag).at);
                if d / 2 < nearest {
                    found.push((s, flag));
                    nearest = nearest.min(d);
                }
            }
        }
        let flags: Vec<Id> = found.iter().map(|f| f.1).collect();
        if flags.is_empty() {
            return None;
        }
        let route = self.find_nearest(&flags, target, e.class)?;
        let (supply, _) = found.into_iter().find(|f| f.1 == route.flags[0])?;
        Some((supply, route.cost))
    }

    pub(crate) fn balance(&mut self, id: Id, timer: u32) {
        let Some(e) = self.economies.get_mut(id) else { return };
        if e.timer != timer {
            return;
        }
        e.timer = e.timer.wrapping_add(1);
        (e.due, e.due_at) = (None, None);
        self.check_splits(id);
        self.recalc_districts(id);
        self.create_requested_workers(id);
        self.balance_requests(id);
        self.store_idle(id);
        self.check_imports(id);
    }

    fn balance_requests(&mut self, id: Id) {
        let mut queue = BinaryHeap::new();
        let mut again: Option<u32> = None;
        let mut n = 0u32;
        for r in &self.economies.get(id).expect("an economy").requests {
            let request = self.requests.get(*r).expect("a request");
            if !request.open() {
                continue;
            }
            let Some((supply, cost)) = self.best_supply(id, request, u32::MAX) else { continue };
            if matches!(supply, Supply::Stock(_)) {
                // it need not be on its way yet
                let required = self.required_time(request, request.transfers.len() as u32);
                let late = i64::from(self.time) + 15_000 + 2 * i64::from(cost) - i64::from(required);
                if late < -200 {
                    let wait = -late as u32;
                    again = Some(again.map_or(wait, |a| a.min(wait)));
                    continue;
                }
            }
            n += 1;
            queue.push((self.urgency(*r, cost), n, *r, supply));
        }
        let nothing_urgent = queue.peek().is_some_and(|q| q.0 == 0);
        while let Some((urgency, _, r, supply)) = queue.pop() {
            let e = self.economies.get(id).expect("an economy");
            let there = e.supplies.contains(&supply);
            let fits = self.requests.get(r).is_some_and(|q| q.economy == Some(id) && q.open() && there && self.supply_count(supply, q) > 0);
            if !fits || (urgency == 0 && !nothing_urgent) {
                again = Some(SOON);
                continue;
            }
            self.start_transfer(r, supply);
            let time = self.time;
            if let Some(q) = self.requests.get_mut(r) {
                q.last = time;
                if q.economy == Some(id) && q.open() {
                    again = Some(SOON);
                }
            }
        }
        if let Some(delay) = again.filter(|d| *d > 0) {
            self.rebalance_in(id, delay);
        }
    }

    fn create_requested_workers(&mut self, id: Id) {
        let e = self.economies.get(id).expect("an economy");
        if e.class != Class::Workers || e.warehouses.is_empty() {
            return;
        }
        let player = e.player;
        let kinds: Vec<WorkerId> = self.tribe(player).workers.iter().flatten().map(|w| w.worker).collect();
        for kind in kinds {
            if self.data.workers[kind.index()].buildcost.is_some() && self.players[usize::from(player)].workers[kind.index()] {
                self.create_requested_worker(id, kind);
            }
        }
    }

    fn create_requested_worker(&mut self, id: Id, kind: WorkerId) {
        let soldier = kind == self.tribe(self.economies.get(id).expect("an economy").player).soldier;
        let e = self.economies.get(id).expect("an economy");
        let mut demand = 0;
        for r in e.requests.iter().filter_map(|r| self.requests.get(*r)) {
            if r.item != Item::Worker(kind) || !r.open() || (soldier && !r.wanted.recruit()) {
                continue;
            }
            if e.supplies.iter().all(|s| self.supply_count(*s, r) == 0) {
                demand += r.count - r.transfers.len() as u32;
            }
        }
        if demand == 0 {
            return;
        }
        let cost = self.data.workers[kind.index()].buildcost.clone().unwrap_or_default();
        let houses = e.warehouses.clone();
        let mut planned_all = 0;
        // by economy of wares
        let mut nets: Vec<Id> = Vec::new();
        for h in &houses {
            planned_all += self.planned(*h, kind);
            while self.can_create_worker(*h, kind) {
                self.make_worker(*h, kind);
                demand -= 1;
                if demand == 0 {
                    return;
                }
            }
            if let Some(net) = self.economy_of(*h, Class::Wares)
                && !nets.contains(&net)
            {
                nets.push(net);
            }
        }
        for net in nets {
            let mut possible = u32::MAX;
            let mut one_anyway = false;
            for (item, count) in &cost {
                match item {
                    Item::Ware(w) => {
                        let n = self.economies.get(net).expect("an economy");
                        possible = possible.min(n.stock[w.index()] / count.max(&1));
                        one_anyway |= n.targets[w.index()].amount == 0;
                    }
                    Item::Worker(w) => possible = possible.max(self.economies.get(id).expect("an economy").stock[w.index()]),
                }
            }
            for h in &houses {
                if self.economy_of(*h, Class::Wares) != Some(net) {
                    continue;
                }
                let planned = self.planned(*h, kind);
                let mut plan = planned;
                if planned_all > demand {
                    plan -= plan.min(planned_all - demand);
                } else if planned_all < demand {
                    if possible > 0 {
                        let more = possible.min(demand - planned_all);
                        possible -= more;
                        plan += more;
                    } else if one_anyway {
                        plan = plan.max(1);
                        one_anyway = false;
                    }
                }
                self.plan_workers(*h, kind, plan);
                planned_all = planned_all + plan - planned;
                if planned_all == demand {
                    return;
                }
            }
        }
    }

    /// What nobody needs goes into a warehouse.
    fn store_idle(&mut self, id: Id) {
        let e = self.economies.get(id).expect("an economy");
        if e.warehouses.is_empty() {
            return;
        }
        let class = e.class;
        let mut assigned = Vec::new();
        for s in &e.supplies {
            let (load, item, moves) = match *s {
                Supply::Stock(_) => continue,
                Supply::Ware(w) => (w, Item::Ware(self.ware(w).kind), self.ware(w).transfer.is_some()),
                Supply::Worker(w) => (w, Item::Worker(self.worker(w).kind), self.worker(w).transfer.is_some()),
            };
            if moves {
                continue;
            }
            let policy = |h: Id| self.building(h).warehouse().expect("a warehouse").policy(item);
            let stock = |h: &Id| self.building(*h).warehouse().expect("a warehouse").stock(item);
            let preferred = e.warehouses.iter().filter(|h| policy(**h) == Policy::Prefer).min_by_key(|h| stock(h)).copied();
            let normal = e.warehouses.iter().any(|h| policy(*h) == Policy::Normal);
            if !normal && preferred.is_none() && class == Class::Wares {
                continue;
            }
            let house = preferred.or_else(|| {
                let from = self.supply_flag(*s)?;
                self.closest_warehouse(from, class, |_, h| !normal || policy(h) == Policy::Normal)
            });
            match house {
                Some(h) => assigned.push((load, h)),
                None => break,
            }
        }
        for (load, house) in assigned {
            self.send_to(load, house);
        }
    }

    /// Without anybody having asked for it.
    pub(crate) fn send_to(&mut self, load: Id, destination: Id) {
        let transfer = self.transfers.add(Transfer { request: None, destination, load, route: Route::default() });
        if self.as_ware(load).is_some() {
            self.ware_transfer(load, transfer);
        } else {
            self.start_transfer_task(load, transfer);
        }
    }

    fn recalc_districts(&mut self, id: Id) {
        let e = self.economies.get(id).expect("an economy");
        let class = e.class;
        let mut centers: Vec<(Id, Option<Id>)> = Vec::new();
        if e.warehouses.is_empty() {
            centers.extend(e.flags.iter().map(|f| (*f, None)));
        } else {
            let mut search = Search::new(self, class, None);
            for w in &e.warehouses {
                search.push(self.building(*w).flag, 0, None);
            }
            while let Some((flag, _)) = search.step() {
                let mut first = flag;
                while let Some(f) = search.cell(first).from {
                    first = f;
                }
                centers.push((flag, self.flag(first).building));
            }
        }
        let districts = e.warehouses.len() as u32;
        for (f, center) in centers {
            self.flag_mut(f).centers[class as usize] = center;
        }
        self.eco(id).districts = districts;
    }

    /// Something from far away may meanwhile be had from nearby.
    fn check_imports(&mut self, id: Id) {
        const FAR: u32 = 12;
        const MIN_SAVING: i32 = FAR as i32 * 1800 / 2;
        let class = self.eco(id).class;
        for r in self.eco(id).requests.clone() {
            let Some(request) = self.requests.get(r).cloned() else { continue };
            let Some(target) = self.base_flag(request.target) else { continue };
            if self.flag(target).centers[class as usize].is_none() {
                continue;
            }
            for (i, t) in request.transfers.iter().enumerate() {
                let t = self.transfers.get(*t).expect("a transfer");
                let place = match self.as_ware(t.load) {
                    Some(w) => w.location,
                    None => self.worker(t.load).location,
                };
                let Some(flag) = place.and_then(|p| self.base_flag(p)) else { continue };
                let steps = t.steps_left();
                if self.flag(flag).centers[class as usize].is_none() || steps <= FAR || steps == u32::MAX {
                    continue;
                }
                let Some((supply, cost)) = self.best_supply(id, &request, steps / 2) else { continue };
                let saving = t.route.cost - cost;
                if saving < MIN_SAVING || saving < t.route.cost / 4 {
                    continue;
                }
                self.cancel_transfer(r, i);
                self.start_transfer(r, supply);
                break;
            }
        }
    }

    pub(crate) fn incorporate_soon(&mut self, worker: Id) {
        if self.as_worker(worker).is_some() {
            self.schedule(0, Event::Incorporate(worker));
            self.bob_mut(worker).scheduled = true;
        }
    }

    pub(crate) fn receive_ware(&mut self, building: Id, ware: WareId) {
        if self.building(building).warehouse().is_some() {
            self.stock_add(building, Item::Ware(ware), 1);
        }
    }
}

/// What a warehouse does with a ware or worker.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Policy {
    #[default]
    Normal,
    Prefer,
    DontStock,
    Remove,
}
