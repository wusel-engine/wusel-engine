// Copyright (C) 2002-2026 by the Widelands Development Team
//
// Ported from Widelands (https://github.com/widelands/widelands), commit 9746dcea8b5c
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Houses with soldiers: who stays there, who defends them, and who takes
//! them. Warehouses with a garrison follow the same rules at their door.

use crate::arena::Id;
use crate::building::Use;
use crate::economy::Purpose;
use crate::ground::{Kind, Pt};
use crate::player::News;
use crate::scripted::Deed;
use crate::soldier::{Preference, SWAP, Wanted};
use crate::state::{Class, State};
use crate::warehouse::KEPT_INSIDE;
use serde::{Deserialize, Serialize};
use wusel_formats_wl::model::{self, BuildingKind, Item};

/// Something for one of the soldiers to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename = "SoldierOrder")]
struct Order {
    soldier: Id,
    /// A soldier outside, or a building to attack.
    enemy: Id,
    at_door: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Military {
    pub most: u32,
    pub capacity: u32,
    pub preference: Preference,
    pub(crate) request: Option<Id>,
    /// Somebody has been here: the land is taken.
    pub conquered: bool,
    orders: Vec<Order>,
    swap_at: u32,
    heal_at: u32,
}

impl Military {
    pub(crate) fn new(d: &model::MilitarySite) -> Military {
        Military {
            most: d.max_soldiers,
            capacity: d.max_soldiers,
            preference: if d.prefer_heroes { Preference::Heroes } else { Preference::Rookies },
            request: None,
            conquered: false,
            orders: Vec::new(),
            swap_at: 0,
            heal_at: 0,
        }
    }
}

impl State {
    fn military_data(&self, id: Id) -> &model::MilitarySite {
        match &self.data.buildings[self.building(id).kind.index()].kind {
            BuildingKind::MilitarySite(m) => m,
            _ => panic!("no soldiers there"),
        }
    }

    pub(crate) fn begin_military(&mut self, id: Id) {
        self.update_soldier_request(id);
        let due = self.act_in(id, 1000);
        self.military_mut(id).heal_at = due;
    }

    pub(crate) fn clean_military(&mut self, id: Id) {
        if let Some(r) = self.military_mut(id).request.take() {
            self.drop_request(r);
        }
        if std::mem::take(&mut self.military_mut(id).conquered) {
            let b = self.building(id);
            let (at, winner, radius) = (b.at, b.defeated_by, self.military_data(id).conquers);
            self.unconquer(self.owner(id), at, radius, winner);
        }
    }

    // ------------------------------------------------------------ who is there

    /// All that belong to the house.
    pub fn stationed_soldiers(&self, id: Id) -> Vec<Id> {
        self.building(id).base.workers.iter().copied().filter(|w| self.as_soldier(*w).is_some()).collect()
    }

    /// Those who are at home.
    pub fn present_soldiers(&self, id: Id) -> Vec<Id> {
        self.building(id).base.workers.iter().copied().filter(|w| self.as_soldier(*w).is_some() && self.present(id, *w)).collect()
    }

    /// The least and the most that a house may have.
    pub(crate) fn soldier_capacity(&self, id: Id) -> Option<(u32, u32)> {
        match &self.building(id).part {
            Use::Military(m) => Some((1, m.most)),
            Use::Training(_, t) => Some((0, t.most)),
            Use::Warehouse(w) => Some((0, w.most)),
            _ => None,
        }
    }

    pub(crate) fn set_soldier_capacity(&mut self, id: Id, wanted: u32) {
        let Some((least, most)) = self.soldier_capacity(id) else { return };
        let n = wanted.clamp(least, most);
        let here = match &mut self.building_mut(id).part {
            Use::Military(m) => &mut m.capacity,
            Use::Training(_, t) => &mut t.capacity,
            Use::Warehouse(w) => &mut w.garrison,
            _ => return,
        };
        if std::mem::replace(here, n) == n {
            return;
        }
        if self.building(id).training().is_some() {
            self.update_training_request(id, true);
        } else {
            self.update_soldier_request(id);
        }
    }

    pub(crate) fn prefer_soldiers(&mut self, id: Id, preference: Preference) {
        match &mut self.building_mut(id).part {
            Use::Military(m) => (m.preference, m.swap_at) = (preference, 0),
            Use::Warehouse(w) => (w.preference, w.swap_at) = (preference, 0),
            Use::Training(_, t) => t.preference = preference,
            _ => return,
        }
        if self.building(id).training().is_some() {
            self.update_training_request(id, true);
        }
    }

    // ------------------------------------------------------------ new ones

    fn soldier_request(&mut self, id: Id) -> Option<&mut Option<Id>> {
        match &mut self.building_mut(id).part {
            Use::Military(m) => Some(&mut m.request),
            Use::Warehouse(w) => Some(&mut w.request),
            _ => None,
        }
    }

    pub(crate) fn update_soldier_request(&mut self, id: Id) {
        let (target, stationed, preference) = match &self.building(id).part {
            Use::Military(m) => (m.capacity, self.stationed_soldiers(id), m.preference),
            Use::Warehouse(w) if w.most == 0 && w.request.is_none() => return,
            Use::Warehouse(w) => (w.garrison, w.soldiers.clone(), w.preference),
            _ => return,
        };
        let current = stationed.len() as u32;
        let wanted = if current < target {
            Some(Wanted::Anybody)
        } else if current > target || current == 0 {
            None
        } else {
            let levels = || stationed.iter().map(|s| self.soldier(*s).total());
            match preference {
                Preference::Any => None,
                Preference::Heroes => {
                    let most = self.max_total_level(self.worker(stationed[0]).kind);
                    levels().min().map(|l| l + 1).filter(|l| *l <= most).map(|l| Wanted::Total(l, most))
                }
                Preference::Rookies => levels().max().and_then(|l| l.checked_sub(1)).map(|l| Wanted::Total(0, l)),
            }
        };
        let old = self.soldier_request(id).and_then(|r| r.take());
        match wanted {
            None => {
                if let Some(r) = old {
                    self.drop_request(r);
                }
            }
            Some(wanted) => {
                let kind = self.tribe(self.owner(id)).soldier;
                let r = match old {
                    Some(r) => r,
                    None => self.create_request(id, Item::Worker(kind), Purpose::Soldier),
                };
                let q = self.request_mut(r);
                (q.exact, q.wanted, q.preference) = (true, wanted, preference);
                let economy = q.economy;
                self.set_request_count(r, target.saturating_sub(current).max(1));
                if let Some(place) = self.soldier_request(id) {
                    *place = Some(r);
                }
                if let Some(e) = economy {
                    self.rebalance(e);
                }
            }
        }
        if self.building(id).military().is_some_and(|m| (self.present_soldiers(id).len() as u32) > m.capacity) {
            self.drop_worst_soldier(id, None);
        }
    }

    /// `new`: only if that one is better. `true`: somebody went.
    fn drop_worst_soldier(&mut self, id: Id, new: Option<Id>) -> bool {
        let present = self.present_soldiers(id);
        if new.is_none() && present.len() <= 1 {
            return false;
        }
        let rookies = self.military(id).preference == Preference::Rookies;
        let bad = |s: Id| {
            let l = self.soldier(s).total() as i32;
            if rookies { l } else { -l }
        };
        let mut worst: Option<Id> = None;
        for s in present {
            if worst.is_none_or(|w| bad(s) > bad(w)) {
                worst = Some(s);
            }
        }
        let Some(worst) = worst else { return false };
        if new.is_some_and(|n| bad(worst) <= bad(n)) {
            return false;
        }
        self.reset_tasks(worst);
        self.start_leave(worst, true);
        true
    }

    /// The player sends one away.
    pub(crate) fn drop_soldier(&mut self, id: Id, soldier: Id) {
        match self.building(id).part {
            Use::Military(_) => {
                if !self.present(id, soldier) || self.present_soldiers(id).len() <= 1 {
                    return;
                }
                self.reset_tasks(soldier);
                self.start_leave(soldier, true);
                self.update_soldier_request(id);
            }
            Use::Training(..) => self.training_drops(id, soldier),
            Use::Warehouse(_) => {
                if self.warehouse(id).soldiers.contains(&soldier) {
                    self.warehouse_mut(id).soldiers.retain(|s| *s != soldier);
                    let kind = self.worker(soldier).kind;
                    self.reset_tasks(soldier);
                    self.set_location(soldier, Some(id));
                    self.stock_take(id, Item::Worker(kind), 1);
                    self.start_leave(soldier, true);
                }
            }
            _ => {}
        }
    }

    /// A soldier came to stay.
    pub(crate) fn soldier_came(&mut self, id: Id, soldier: Id) {
        match self.building(id).part {
            Use::Training(..) => return self.training_soldier_came(id, soldier),
            Use::Warehouse(_) => {
                self.incorporate_soon(soldier);
                return self.update_soldier_request(id);
            }
            Use::Military(_) => {}
            _ => return,
        }
        if self.worker(soldier).location != Some(id) {
            self.set_location(soldier, Some(id));
        }
        let m = self.military(id);
        if self.stationed_soldiers(id).len() as u32 > m.most {
            // instead of somebody else
            if (self.stationed_soldiers(id).len() as u32) < m.capacity || self.drop_worst_soldier(id, Some(soldier)) {
                self.reset_tasks(soldier);
                self.start_work(soldier);
            }
            return;
        }
        if !m.conquered {
            self.take_land(id);
            let a = self.building_animation(id, "idle");
            self.show_building(id, a);
            self.message_from(id, News::Occupied(self.building(id).kind));
        }
        self.reset_tasks(soldier);
        self.start_work(soldier);
        self.update_soldier_request(id);
    }

    fn take_land(&mut self, id: Id) {
        let radius = self.military_data(id).conquers;
        self.military_mut(id).conquered = true;
        self.conquer(self.owner(id), self.building(id).at, radius);
    }

    pub(crate) fn military_loses(&mut self, id: Id, soldier: Id) {
        self.military_mut(id).orders.retain(|o| o.soldier != soldier);
        self.update_soldier_request(id);
    }

    // ------------------------------------------------------------ every day

    pub(crate) fn act_military(&mut self, id: Id) {
        let time = self.time;
        if time > self.military(id).swap_at {
            self.military_mut(id).swap_at = time + SWAP;
            self.update_soldier_request(id);
        }
        if self.military(id).heal_at > time {
            return;
        }
        let d = self.military_data(id);
        let (heal, conquers) = (d.heal_per_second, d.conquers);
        let (owner, here) = (self.owner(id), self.building(id).at);
        let houses = self.economy_of(id, Class::Workers).and_then(|e| self.economy(e)).is_some_and(|e| !e.warehouses.is_empty());
        let mut best: Option<((u32, u64), Id)> = None;
        for s in self.stationed_soldiers(id) {
            let (health, full, total) = (self.soldier(s).health, self.max_health(s), self.soldier(s).total());
            if health >= full {
                continue;
            }
            if self.present(id, s) {
                let rank = (total, (u64::from(health) << 32) / u64::from(full.max(1)));
                if best.is_none_or(|b| rank > b.0) {
                    best = Some((rank, s));
                }
                continue;
            }
            let fights = self.soldier(s).battle.and_then(|b| self.as_battle(b)).is_some_and(|b| b.opponent(s).is_some());
            let at = self.bob(s).at;
            if !fights && houses && self.ground[at].owner == owner {
                let far = self.ground.distance(here, at);
                self.heal(s, heal.min(heal * conquers / (far * 4).max(1)));
            }
        }
        if let Some((_, s)) = best {
            self.heal(s, heal);
        }
        let due = self.act_in(id, 1000);
        self.military_mut(id).heal_at = due;
    }

    /// What a soldier in the house does next. `false`: it waits.
    pub(crate) fn guard(&mut self, id: Id, soldier: Id) -> bool {
        if self.as_soldier(soldier).is_none() {
            return false;
        }
        if self.military(id).capacity < self.present_soldiers(id).len() as u32 {
            self.reset_tasks(soldier);
            self.start_leave(soldier, true);
            return true;
        }
        let Some(order) = self.pop_order(id, soldier) else { return false };
        if self.as_building(order.enemy).is_some() {
            self.start_attack(soldier, order.enemy);
            return true;
        }
        if self.as_soldier(order.enemy).is_some_and(|s| s.battle.is_none()) {
            self.start_defense(soldier, order.at_door);
            if order.at_door {
                self.signal(order.enemy, crate::bob::Signal::Sleep);
            }
            return true;
        }
        false
    }

    fn pop_order(&mut self, id: Id, soldier: Id) -> Option<Order> {
        let orders = &mut self.military_mut(id).orders;
        let i = orders.iter().position(|o| o.soldier == soldier)?;
        Some(orders.remove(i))
    }

    fn give_order(&mut self, id: Id, soldier: Id, enemy: Id, at_door: bool) {
        self.military_mut(id).orders.push(Order { soldier, enemy, at_door });
        self.update_work(soldier);
    }

    // ------------------------------------------------------------ attack

    /// Whether soldiers can go against it.
    pub fn attackable(&self, id: Id) -> bool {
        self.as_building(id).is_some_and(|b| match &b.part {
            Use::Military(m) => m.conquered,
            Use::Warehouse(_) => self.data.buildings[b.kind.index()].conquers() > 0,
            _ => false,
        })
    }

    pub(crate) fn send_attacker(&mut self, soldier: Id, target: Id) {
        let Some(home) = self.worker(soldier).location.filter(|l| self.as_building(*l).is_some_and(|b| b.military().is_some())) else { return };
        if self.present(home, soldier) && !self.military(home).orders.iter().any(|o| o.soldier == soldier) {
            self.give_order(home, soldier, target, false);
        }
    }

    /// An enemy is on the way through the land.
    pub(crate) fn enemy_approaches(&mut self, id: Id, enemy: Id) {
        let b = self.building(id);
        let (at, flag) = (b.at, self.flag(b.flag).at);
        let owner = self.owner(id);
        let radius = self.data.buildings[b.kind.index()].conquers();
        if self.owner(enemy) == owner || self.soldier(enemy).battle.is_some() || radius <= self.ground.distance(self.bob(enemy).at, at) {
            return;
        }
        if !self.enemies(owner, flag, 2).is_empty() {
            return;
        }
        match &self.building(id).part {
            Use::Military(m) => {
                let present = self.present_soldiers(id);
                if present.len() > 1 {
                    if let Some(s) = present.iter().find(|s| !m.orders.iter().any(|o| o.soldier == **s)) {
                        return self.give_order(id, *s, enemy, false);
                    }
                }
                self.warn_of_attack(id, true);
            }
            Use::Warehouse(w) if w.soldiers.len() > KEPT_INSIDE => {
                let s = self.launch_soldier(id, &Wanted::Anybody, true, Preference::Any);
                self.start_defense(s, false);
            }
            _ => {}
        }
    }

    fn warn_of_attack(&mut self, id: Id, seen: bool) {
        let (owner, at, kind) = (self.owner(id), self.building(id).at, self.building(id).kind);
        let news = if seen { News::EnemySeen(kind) } else { News::Attacked(kind) };
        self.tell_once(owner, news, at, 60_000, 5);
    }

    /// An enemy stands at the flag. `true`: somebody comes out.
    pub(crate) fn attack_building(&mut self, id: Id, enemy: Id) -> bool {
        let winner = self.owner(enemy);
        let (loser, at) = (self.owner(id), self.building(id).at);
        self.note_deed(Deed::Attacked { player: loser, at, by: winner });
        match &self.building(id).part {
            Use::Warehouse(w) => {
                if !w.soldiers.is_empty() {
                    let s = self.launch_soldier(id, &Wanted::Anybody, true, Preference::Any);
                    self.start_defense(s, true);
                    self.signal(enemy, crate::bob::Signal::Sleep);
                    return true;
                }
                self.building_mut(id).defeated_by = Some(winner);
                self.destroy_soon(id);
                return false;
            }
            Use::Military(_) => {}
            _ => return false,
        }
        let mut defender: Option<Id> = None;
        for s in self.present_soldiers(id) {
            if self.soldier(s).health > defender.map_or(0, |d| self.soldier(d).health) {
                defender = Some(s);
            }
        }
        if defender.is_none() {
            let at = self.building(id).at;
            defender = self.stationed_soldiers(id).into_iter().find(|s| self.bob(*s).at == at);
        }
        if let Some(d) = defender {
            self.pop_order(id, d);
            self.give_order(id, d, enemy, true);
            self.warn_of_attack(id, false);
            return true;
        }
        let kind = self.building(id).kind;
        self.message_from(id, News::SiteLost(kind));
        self.building_mut(id).defeated_by = Some(winner);
        if self.building(id).spare_by.contains(&winner) || self.presence_kept(id) {
            self.destroy_soon(id);
            return false;
        }
        // the enemy gets it as it is
        let (at, former, name) = (self.building(id).at, self.building(id).former.clone(), self.first_name(id));
        self.remove(id);
        let new = self.force_building(winner, at, former);
        self.goes_on_as(name, new);
        self.note_deed(Deed::Taken { player: winner, from: loser, at, kind });
        if self.building(new).military().is_some() {
            self.take_land(new);
            let a = self.building_animation(new, "idle");
            self.show_building(new, a);
            self.prefer_soldiers(new, Preference::Heroes);
            self.update_soldier_request(new);
            self.message_from(new, News::SiteTaken(kind));
        }
        false
    }

    /// Another house of the player still holds this place.
    fn presence_kept(&self, id: Id) -> bool {
        let (owner, at, size) = (self.owner(id), self.building(id).at, self.building_size(self.building(id).kind));
        self.ground.region(at, 3).filter_map(|p| self.standing(p)).any(|(o, kind)| {
            kind == Kind::Building
                && o != id
                && self.owner(o) == owner
                && self.building(o).military().is_some_and(|m| m.conquered)
                && self.building_size(self.building(o).kind) >= size
        })
    }

    /// Soldiers that could go there now: all but one of every house near.
    pub fn attackers(&self, player: u8, flag: Pt) -> Vec<Id> {
        const NEAR: u32 = 25;
        let mut out = Vec::new();
        let steps = crate::ground::Steps::Usual(crate::ground::caps::WALK);
        for f in self.ground.reachable(flag, NEAR, steps).into_iter().filter_map(|p| self.ground.flag(p)) {
            let house = self.flag(f).building.filter(|b| self.owner(*b) == player && self.building(*b).military().is_some());
            if let Some(h) = house {
                let mut all = self.present_soldiers(h);
                all.truncate(all.len().saturating_sub(1));
                out.append(&mut all);
            }
        }
        out
    }

    /// `take`: rather than burn it.
    pub(crate) fn attack(&mut self, player: u8, target: Id, soldiers: &[Id], take: bool) {
        if !self.attackable(target) || !self.hostile(player, self.owner(target)) {
            return;
        }
        let spare = &mut self.building_mut(target).spare_by;
        spare.retain(|p| *p != player);
        if !take {
            spare.push(player);
        }
        for s in soldiers {
            if self.owner(*s) == player && self.as_soldier(*s).is_some() {
                self.send_attacker(*s, target);
            }
        }
    }

    /// Of a burnt house: who lost, who won.
    pub(crate) fn count_defeat(&mut self, id: Id, winner: u8) {
        let loser = usize::from(self.owner(id));
        if loser == usize::from(winner) {
            return;
        }
        let soldiers = self.data.buildings[self.building(id).kind.index()].conquers() > 0;
        let (l, w) = if soldiers { (0, 1) } else { (2, 3) };
        self.players[loser].counts.houses[l] += 1;
        self.players[usize::from(winner)].counts.houses[w] += 1;
    }
}
