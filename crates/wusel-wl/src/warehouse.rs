// Copyright (C) 2002-2026 by the Widelands Development Team
//
// Ported from Widelands (https://github.com/widelands/widelands), commit 9746dcea8b5c
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Warehouses, headquarters and ports: the stock, who lives there, new
//! workers and the soldiers who keep watch.

use crate::arena::Id;
use crate::bob::Task;
use crate::building::Use;
use crate::economy::{Policy, Purpose};
use crate::immovable::NO_ANIMATION;
use crate::player::News;
use crate::road::CAPACITY;
use crate::scripted::Deed;
use crate::soldier::{Preference, SWAP, Wanted};
use crate::state::{Class, State, class, number};
use serde::{Deserialize, Serialize};
use wusel_formats_wl::model::{BuildingId, BuildingKind, Item, WareId, WorkerId};

/// Milliseconds after which a worker who costs nothing appears.
const FREE_WORKER: u32 = 2500;
/// So many of each kind get out when the house is destroyed.
const FLEE: u32 = 500;
/// Milliseconds between two that are thrown out.
const REMOVAL: u32 = 4000;
/// They do not go out to fight.
pub(crate) const KEPT_INSIDE: usize = 2;

/// Workers to be made here as soon as everything for them is there.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Plan {
    pub kind: WorkerId,
    pub amount: u32,
    /// One for each part of the cost.
    pub(crate) requests: Vec<Id>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Warehouse {
    /// A number of the tribe's list, and which round through it.
    pub name: (u16, u16),
    /// The player's own name for it, if there is one.
    pub own_name: String,
    stock: [Vec<u32>; 2],
    policy: [Vec<Policy>; 2],
    /// Those who are somebody: they learned something.
    pub inside: Vec<Id>,
    /// The best ones first.
    pub soldiers: Vec<Id>,
    /// Who costs nothing, and when the next one comes.
    free: Vec<(WorkerId, u32)>,
    heal_at: u32,
    remove_at: u32,
    pub(crate) swap_at: u32,
    pub(crate) plans: Vec<Plan>,
    /// Soldiers who shall always be here, and how many that may be.
    pub garrison: u32,
    pub most: u32,
    pub preference: Preference,
    pub(crate) request: Option<Id>,
    /// Of a port.
    pub dock: Option<Id>,
}

impl Warehouse {
    pub fn stock(&self, item: Item) -> u32 {
        self.stock[class(item) as usize].get(number(item)).copied().unwrap_or(0)
    }

    pub fn policy(&self, item: Item) -> Policy {
        self.policy[class(item) as usize].get(number(item)).copied().unwrap_or_default()
    }

    /// Everything that is there: its number and how many.
    pub(crate) fn stocks(&self, c: Class) -> Vec<(usize, u32)> {
        self.stock[c as usize].iter().copied().enumerate().filter(|s| s.1 > 0).collect()
    }

    pub(crate) fn policies(&self) -> Vec<(Item, Policy)> {
        let set = |c: Class| self.policy[c as usize].iter().enumerate().filter(|p| *p.1 != Policy::Normal);
        let wares = set(Class::Wares).map(|(i, p)| (Item::Ware(WareId(i as u16)), *p));
        wares.chain(set(Class::Workers).map(|(i, p)| (Item::Worker(WorkerId(i as u16)), *p))).collect()
    }
}

impl State {
    /// What a warehouse or market is called: by its player, or from the tribe's list.
    pub fn warehouse_name(&self, id: Id) -> &str {
        let (own, name) = match self.as_building(id).map(|b| &b.part) {
            Some(Use::Warehouse(w)) => (&w.own_name, w.name),
            Some(Use::Market(m)) => (&m.own_name, m.name),
            _ => return "",
        };
        if !own.is_empty() {
            return own;
        }
        self.tribe(self.owner(id)).warehouse_names.get(usize::from(name.0)).map_or("", |n| n.as_str())
    }

    pub(crate) fn name_warehouse(&mut self, id: Id, name: String) {
        match &mut self.building_mut(id).part {
            Use::Warehouse(w) => w.own_name = name,
            Use::Market(m) => m.own_name = name,
            _ => {}
        }
    }

    pub(crate) fn new_warehouse(&mut self, owner: u8, kind: BuildingId) -> Warehouse {
        let name = self.pick_house_name(owner);
        let BuildingKind::Warehouse(d) = &self.data.buildings[kind.index()].kind else { return Warehouse::default() };
        let sizes = [self.data.wares.len(), self.data.workers.len()];
        Warehouse {
            name,
            stock: sizes.map(|n| vec![0; n]),
            policy: sizes.map(|n| vec![Policy::Normal; n]),
            most: if d.conquers > 0 { d.max_garrison } else { 0 },
            ..Default::default()
        }
    }

    /// Whether workers of this kind just appear.
    pub(crate) fn costs_nothing(&self, kind: WorkerId) -> bool {
        self.data.workers[kind.index()].buildcost.as_ref().is_some_and(|c| c.is_empty())
    }

    pub(crate) fn begin_warehouse(&mut self, id: Id) {
        self.see_around(id, true);
        let owner = self.owner(id);
        let first = self.time + FREE_WORKER;
        let kinds: Vec<WorkerId> = self.tribe(owner).workers.iter().flatten().map(|w| w.worker).collect();
        let free = kinds.into_iter().filter(|k| self.costs_nothing(*k)).map(|k| (k, first)).collect();
        let time = self.time;
        let w = self.warehouse_mut(id);
        (w.free, w.heal_at, w.remove_at) = (free, time + 1000, time + REMOVAL);
        for delay in [FREE_WORKER, 1000, REMOVAL] {
            self.act_in(id, delay);
        }
        self.message_from(id, News::NewWarehouse(self.building(id).kind));
        let (at, kind) = (self.building(id).at, self.building(id).kind);
        let radius = self.data.buildings[kind.index()].conquers();
        if radius > 0 {
            self.conquer(owner, at, radius);
        }
        if self.port(kind) {
            self.build_dock(id);
        }
    }

    pub(crate) fn clean_warehouse(&mut self, id: Id) {
        self.remove_dock(id);
        self.set_soldier_capacity(id, 0);
        if let Some(r) = self.warehouse_mut(id).request.take() {
            self.drop_request(r);
        }
        for (n, count) in self.warehouse(id).stocks(Class::Workers) {
            let kind = WorkerId(n as u16);
            for _ in 0..count.min(FLEE) {
                if self.warehouse(id).stock(Item::Worker(kind)) == 0 {
                    break;
                }
                let w = self.launch_worker(id, kind);
                self.start_leave(w, true);
            }
            let left = self.warehouse(id).stock(Item::Worker(kind));
            self.stock_take(id, Item::Worker(kind), left);
        }
        for w in std::mem::take(&mut self.warehouse_mut(id).inside) {
            self.remove(w);
        }
        for w in std::mem::take(&mut self.warehouse_mut(id).soldiers) {
            self.remove(w);
        }
        for p in std::mem::take(&mut self.warehouse_mut(id).plans) {
            p.requests.into_iter().for_each(|r| self.drop_request(r));
        }
        let b = self.building(id);
        let (at, winner) = (b.at, b.defeated_by);
        let radius = self.data.buildings[b.kind.index()].conquers();
        if radius > 0 {
            self.unconquer(self.owner(id), at, radius, winner);
        }
    }

    pub(crate) fn act_warehouse(&mut self, id: Id) {
        let time = self.time;
        let owner = usize::from(self.owner(id));
        for i in 0..self.warehouse(id).free.len() {
            let (kind, due) = self.warehouse(id).free[i];
            if due > time || !self.players[owner].workers[kind.index()] {
                continue;
            }
            let item = Item::Worker(kind);
            let stock = self.warehouse(id).stock(item);
            let mut wait = FREE_WORKER;
            if stock < 100 {
                wait -= 4 * (100 - stock);
                self.stock_add(id, item, 1);
            } else if stock > 100 {
                wait = wait.saturating_sub(4 * (stock - 100)).max(10);
                self.stock_take(id, item, 1);
            }
            self.warehouse_mut(id).free[i].1 = time + wait;
            self.act_in(id, wait);
        }
        if self.warehouse(id).heal_at <= time {
            let heal = match &self.data.buildings[self.building(id).kind.index()].kind {
                BuildingKind::Warehouse(w) => w.heal_per_second,
                _ => 0,
            };
            for s in self.warehouse(id).soldiers.clone() {
                self.heal(s, heal);
            }
            self.warehouse_mut(id).heal_at = time + 1000;
            self.act_in(id, 1000);
        }
        if time > self.warehouse(id).swap_at {
            self.warehouse_mut(id).swap_at = time + SWAP;
            self.update_soldier_request(id);
        }
        if self.warehouse(id).remove_at <= time {
            self.remove_stock(id);
            self.warehouse_mut(id).remove_at = time + REMOVAL;
            self.act_in(id, REMOVAL);
        }
        self.update_plans(id);
    }

    // ------------------------------------------------------------ stock

    pub(crate) fn stock_add(&mut self, id: Id, item: Item, count: u32) {
        if count == 0 {
            return;
        }
        let c = class(item);
        let other = if c == Class::Wares { Class::Workers } else { Class::Wares };
        if let Some(e) = self.economy_of(id, c) {
            self.economy_add(e, number(item), count, self.economy_of(id, other));
        }
        self.warehouse_mut(id).stock[c as usize][number(item)] += count;
    }

    pub(crate) fn stock_take(&mut self, id: Id, item: Item, count: u32) {
        let s = &mut self.warehouse_mut(id).stock[class(item) as usize][number(item)];
        let count = count.min(*s);
        *s -= count;
        if count > 0
            && let Some(e) = self.economy_of(id, class(item))
        {
            self.economy_remove(e, number(item), count);
        }
    }

    pub(crate) fn set_policy(&mut self, id: Id, item: Item, policy: Policy) {
        if self.building(id).warehouse().is_none() {
            return;
        }
        self.warehouse_mut(id).policy[class(item) as usize][number(item)] = policy;
        if let Some(e) = self.economy_of(id, class(item)) {
            self.rebalance(e);
        }
    }

    /// What the player does not want here goes away.
    fn remove_stock(&mut self, id: Id) {
        let flag = self.building(id).flag;
        let w = self.warehouse(id);
        let find = |c: Class, fits: &dyn Fn(usize) -> bool| (0..w.stock[c as usize].len()).find(|i| w.policy[c as usize][*i] == Policy::Remove && w.stock[c as usize][*i] > 0 && fits(*i));
        let soldier = self.tribe(self.owner(id)).soldier.index();
        let ware = find(Class::Wares, &|_| true).filter(|_| self.flag(flag).wares.len() < CAPACITY / 2);
        let worker = find(Class::Workers, &|i| i != soldier || w.stock[1][i] > w.garrison);
        if let Some(i) = ware {
            self.launch_ware(id, WareId(i as u16));
        }
        if let Some(i) = worker {
            let w = self.launch_worker(id, WorkerId(i as u16));
            self.start_leave(w, true);
        }
    }

    /// How many it can give away.
    pub(crate) fn stock_for(&self, id: Id, item: Item, wanted: &Wanted, exact: bool) -> u32 {
        let house = self.warehouse(id);
        let Item::Worker(mut kind) = item else { return house.stock(item) };
        if kind == self.tribe(self.owner(id)).soldier {
            let fit = house.soldiers.iter().filter(|s| self.fits(**s, wanted)).count() as u32;
            return fit.saturating_sub(house.garrison);
        }
        let mut sum = 0;
        // (a circle of ranks would end here, too)
        for _ in 0..self.data.workers.len() {
            sum += house.stock(Item::Worker(kind));
            match self.data.workers[kind.index()].becomes {
                Some((next, _)) if !exact => kind = next,
                _ => break,
            }
        }
        sum
    }

    // ------------------------------------------------------------ out of the door

    /// A carrier brings it out. `false`: there is none.
    pub(crate) fn launch(&mut self, id: Id, ware: Id) -> bool {
        match self.spare_carrier(id) {
            Some(w) => {
                self.start_dropoff(w, ware);
                true
            }
            None => false,
        }
    }

    fn spare_carrier(&mut self, id: Id) -> Option<Id> {
        let carrier = self.tribe(self.owner(id)).carriers[0];
        let there = |s: &State| s.warehouse(id).stock(Item::Worker(carrier)) > 0;
        if !there(self) && self.can_create_worker(id, carrier) {
            self.make_worker(id, carrier);
        }
        there(self).then(|| self.launch_worker(id, carrier))
    }

    pub(crate) fn launch_ware(&mut self, id: Id, kind: WareId) -> Id {
        let ware = self.create_ware(kind);
        if self.launch(id, ware) {
            self.stock_take(id, Item::Ware(kind), 1);
        }
        ware
    }

    pub(crate) fn warehouse_fetches(&mut self, id: Id) -> bool {
        if let Some(w) = self.spare_carrier(id) {
            self.push(w, Task::Fetch { been: false });
        }
        true
    }

    /// Of this kind or a higher rank; there has to be one.
    pub(crate) fn launch_worker(&mut self, id: Id, kind: WorkerId) -> Id {
        let owner = self.owner(id);
        if kind == self.tribe(owner).soldier {
            return self.launch_soldier(id, &Wanted::default(), false, Preference::Any);
        }
        let mut rank = kind;
        for _ in 0..=self.data.workers.len() {
            let stock = self.warehouse(id).stock(Item::Worker(rank));
            if stock == 0 && self.can_create_worker(id, rank) {
                self.make_worker(id, rank);
            } else if stock == 0 {
                match self.data.workers[rank.index()].becomes {
                    Some((next, _)) => rank = next,
                    None => break,
                }
                continue;
            }
            self.stock_take(id, Item::Worker(rank), 1);
            let known = self.warehouse(id).inside.iter().position(|w| self.as_worker(*w).is_some_and(|w| w.kind == rank));
            return match known {
                Some(i) => {
                    let w = self.warehouse_mut(id).inside.remove(i);
                    self.reset_tasks(w);
                    self.set_location(w, Some(id));
                    w
                }
                None => {
                    let at = self.building(id).at;
                    self.create_worker(owner, rank, at, Some(id))
                }
            };
        }
        // (nobody asks for more than there are)
        let at = self.building(id).at;
        self.create_worker(owner, kind, at, Some(id))
    }

    fn sort_soldiers(&mut self, id: Id) {
        let mut all = std::mem::take(&mut self.warehouse_mut(id).soldiers);
        all.retain(|s| self.things.get(*s).is_some());
        all.sort_by_key(|s| (std::cmp::Reverse(self.soldier(*s).total()), std::cmp::Reverse(*s)));
        self.warehouse_mut(id).soldiers = all;
    }

    pub(crate) fn launch_soldier(&mut self, id: Id, wanted: &Wanted, defender: bool, preference: Preference) -> Id {
        self.sort_soldiers(id);
        let house = self.warehouse(id);
        let all = &house.soldiers;
        let pick = if defender {
            if all.len() > KEPT_INSIDE {
                let healthy = |i: &usize| self.soldier(all[*i]).health >= self.max_health(all[*i]);
                let can = KEPT_INSIDE..all.len();
                can.clone().find(healthy).or_else(|| can.rev().max_by_key(|i| self.soldier(all[*i]).health))
            } else {
                all.len().checked_sub(1)
            }
        } else {
            // the garrison keeps those it likes best
            let mut order: Vec<usize> = (0..all.len()).collect();
            if preference != Preference::Heroes {
                order.reverse();
            }
            let keep = house.garrison as usize;
            if house.preference != Preference::Any {
                if house.preference == preference {
                    order.drain(..keep.min(all.len()));
                } else {
                    order.truncate(all.len() - keep.min(all.len()));
                }
            }
            order.into_iter().find(|i| self.fits(all[*i], wanted))
        };
        let pick = pick.or_else(|| all.iter().position(|s| self.fits(*s, wanted))).unwrap_or(0);
        let soldier = self.warehouse_mut(id).soldiers.remove(pick);
        self.reset_tasks(soldier);
        self.set_location(soldier, Some(id));
        let kind = self.worker(soldier).kind;
        self.stock_take(id, Item::Worker(kind), 1);
        soldier
    }

    /// Somebody from inside goes on in another building.
    pub(crate) fn warehouse_forgets(&mut self, id: Id, worker: Id) {
        let w = self.warehouse_mut(id);
        let all = w.inside.len() + w.soldiers.len();
        w.inside.retain(|i| *i != worker);
        w.soldiers.retain(|i| *i != worker);
        if w.inside.len() + w.soldiers.len() < all {
            let kind = self.worker(worker).kind;
            self.stock_take(id, Item::Worker(kind), 1);
        }
    }

    // ------------------------------------------------------------ into the house

    pub(crate) fn warehouse_takes(&mut self, id: Id, worker: Id) {
        if let Some(ware) = self.unload(worker) {
            let kind = self.ware(ware).kind;
            self.stock_add(id, Item::Ware(kind), 1);
            self.remove(ware);
        }
        let kind = self.worker(worker).kind;
        self.stock_add(id, Item::Worker(kind), 1);
        if self.costs_nothing(kind) {
            return self.remove(worker);
        }
        if self.worker(worker).soldier.is_some() {
            self.warehouse_mut(id).soldiers.push(worker);
            self.sort_soldiers(id);
        } else {
            self.warehouse_mut(id).inside.push(worker);
        }
        self.set_location(worker, None);
        self.reset_tasks(worker);
        self.wait_there(worker, NO_ANIMATION, -1);
    }

    // ------------------------------------------------------------ new workers

    pub(crate) fn can_create_worker(&self, id: Id, kind: WorkerId) -> bool {
        let house = self.warehouse(id);
        match &self.data.workers[kind.index()].buildcost {
            Some(cost) => cost.iter().all(|(item, n)| house.stock(*item) >= *n),
            None => false,
        }
    }

    pub(crate) fn make_worker(&mut self, id: Id, kind: WorkerId) {
        let owner = self.owner(id);
        let cost = self.data.workers[kind.index()].buildcost.clone().unwrap_or_default();
        for (item, n) in &cost {
            self.stock_take(id, *item, *n);
            if let Item::Ware(w) = item {
                (0..*n).for_each(|_| self.consumed(owner, *w));
            }
        }
        if cost.is_empty() {
            self.stock_add(id, Item::Worker(kind), 1);
        } else {
            let at = self.building(id).at;
            let w = self.create_worker(owner, kind, at, Some(id));
            self.warehouse_takes(id, w);
            self.note_deed(Deed::Made { player: owner, at, kind });
        }
        if let Some(p) = self.warehouse_mut(id).plans.iter_mut().find(|p| p.kind == kind) {
            p.amount = p.amount.saturating_sub(1);
        }
    }

    pub(crate) fn planned(&self, id: Id, kind: WorkerId) -> u32 {
        self.warehouse(id).plans.iter().find(|p| p.kind == kind).map_or(0, |p| p.amount)
    }

    pub(crate) fn plan_workers(&mut self, id: Id, kind: WorkerId, amount: u32) {
        let n = match self.warehouse(id).plans.iter().position(|p| p.kind == kind) {
            Some(n) => n,
            None if amount == 0 => return,
            None => {
                let cost = self.data.workers[kind.index()].buildcost.clone().unwrap_or_default();
                let requests = cost.iter().map(|(item, _)| self.create_request(id, *item, Purpose::Plan)).collect();
                self.warehouse_mut(id).plans.push(Plan { kind, amount: 0, requests });
                self.warehouse(id).plans.len() - 1
            }
        };
        self.warehouse_mut(id).plans[n].amount = amount;
        self.update_plan(id, n);
    }

    fn update_plan(&mut self, id: Id, n: usize) {
        let kind = self.warehouse(id).plans[n].kind;
        while self.warehouse(id).plans[n].amount > 0 && self.can_create_worker(id, kind) {
            self.make_worker(id, kind);
        }
        let cost = self.data.workers[kind.index()].buildcost.clone().unwrap_or_default();
        let plan = self.warehouse(id).plans[n].clone();
        for ((item, count), r) in cost.into_iter().zip(plan.requests) {
            let missing = (plan.amount * count).saturating_sub(self.warehouse(id).stock(item));
            self.set_request_count(r, missing);
        }
    }

    pub(crate) fn update_plans(&mut self, id: Id) {
        let mut n = 0;
        while n < self.warehouse(id).plans.len() {
            self.update_plan(id, n);
            if self.warehouse(id).plans[n].amount == 0 {
                let plan = self.warehouse_mut(id).plans.remove(n);
                plan.requests.into_iter().for_each(|r| self.drop_request(r));
            } else {
                n += 1;
            }
        }
    }
}
