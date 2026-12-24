// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Buildings with one worker: goods in store, orders for more, productivity.

use super::What;
use crate::State;
use crate::arena::ObjId;
use crate::commands::TempleMode;
use crate::data::{BuildingType, Good};
use crate::event::Timer;
use crate::notes::Message;
use crate::pace::beats;
use crate::queries::Wanted;
use crate::settings::Pace;
use serde::{Deserialize, Serialize};

const ORDER: u32 = 0;
const PRODUCTIVITY: u32 = 1;
const DEMOLISH: u32 = 2;
const ORDER_WAIT: u32 = 210;
/// Length of a period for the productivity; the average goes over this one and those before.
const PERIOD: u32 = 400;
const PERIODS: usize = 6;
/// The original looks after this time.
const LONG_PERIOD: u32 = beats(20);

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Usual {
    /// Also while he is on his way, see [`Building::has_worker`](super::Building::has_worker).
    pub worker: Option<ObjId>,
    /// The worker has arrived.
    pub(crate) occupied: bool,
    /// Production is switched off.
    pub stopped: bool,
    /// Somebody is at work inside: smoke, noise, turning wheels.
    pub working: bool,
    /// Goods in store, in the order of `info().goods`.
    pub goods: [u8; 3],
    ordered: [Vec<ObjId>; 3],
    /// The good that is looked for next.
    next_order: usize,
    /// Percent.
    pub productivity: u16,
    last: [u16; PERIODS],
    /// Frames without work in this period, and since when there is none.
    idle: u32,
    idle_since: Option<u32>,
    order_timer: Option<Timer>,
    productivity_timer: Option<Timer>,
    /// Nothing left to dig, fish or hew here.
    pub exhausted: bool,
    /// With the option `demolish_exhausted`: it comes down on the next frame.
    demolition: Option<Timer>,
    /// Shipyards: ships instead of boats.
    pub ships: bool,
    /// Temples: what they give.
    pub temple: TempleMode,
    /// Catapults only.
    pub shooting: Option<crate::catapults::Shooting>,
}

/// The productivity in the original game follows slowly: two thirds of what it was, and a
/// little more than a third of what the house did last.
pub(crate) fn approaches(before: u16, last: u16) -> u16 {
    // What a house that never rests adds.
    const FULL: u16 = 35;
    let now = (2 * before + 3 * (FULL * last / 100)) / 3;
    if now >= 97 { 100 } else { now }
}

impl State {
    #[track_caller]
    pub fn usual(&self, id: ObjId) -> &Usual {
        match &self.building(id).what {
            What::Usual(usual) => usual,
            _ => panic!("{id:?} is a warehouse or a military building"),
        }
    }

    #[track_caller]
    pub(crate) fn usual_mut(&mut self, id: ObjId) -> &mut Usual {
        match &mut self.building_mut(id).what {
            What::Usual(usual) => usual,
            _ => panic!("{id:?} is a warehouse or a military building"),
        }
    }

    fn uses(&self, id: ObjId) -> &'static [Good] {
        self.building(id).typ.info().goods
    }

    /// Which of the goods the building uses is this?
    fn good_index(&self, id: ObjId, good: Good) -> Option<usize> {
        self.uses(id).iter().position(|&g| g == good)
    }

    /// Room for a good; none for what the work does not need.
    fn room(&self, id: ObjId, i: usize) -> u32 {
        let house = self.house(id);
        if house.input[i] == 0 { 0 } else { house.space.into() }
    }

    /// Goods in store and on the way.
    fn known_goods(&self, id: ObjId, i: usize) -> u32 {
        let usual = self.usual(id);
        u32::from(usual.goods[i]) + usual.ordered[i].len() as u32
    }

    /// For [`State::goods_wanted_by`](crate::State::goods_wanted_by).
    pub(crate) fn usual_wants(&self, id: ObjId, good: Good) -> Wanted {
        let Some(i) = self.good_index(id, good) else { return Wanted::default() };
        let coming = self.usual(id).ordered[i].len() as u32;
        let space = if self.usual(id).stopped { 0 } else { self.room(id, i) };
        Wanted { missing: space.saturating_sub(self.known_goods(id, i)), coming }
    }

    pub(super) fn usual_built(&mut self, id: ObjId) {
        // It stays open until somebody comes.
        self.open_door(id);
        let (typ, player) = (self.building(id).typ, self.node(id).player);
        let others = &self.player(player).usual[typ];
        let sum: u32 = others.iter().map(|&b| u32::from(self.productivity(b))).sum();
        let average = sum.checked_div(others.len() as u32).unwrap_or(0) as u16;
        let start = match self.pace(player) {
            Pace::Roots => average / 2,
            Pace::Original => average,
        };
        let usual = self.usual_mut(id);
        usual.productivity = start;
        usual.last = [start; PERIODS];
    }

    pub(super) fn end_usual(&mut self, id: ObjId) {
        let player = self.node(id).player;
        match self.usual_mut(id).worker.take() {
            Some(worker) => self.worker_lost_work(worker),
            None => self.job_not_wanted(player, id, false),
        }
        for ware in std::mem::take(&mut self.usual_mut(id).ordered).into_iter().flatten() {
            self.ware_not_needed(ware);
        }
        let usual = self.usual_mut(id);
        let goods = usual.goods;
        let timers = [usual.order_timer.take(), usual.productivity_timer.take(), usual.demolition.take()];
        for mut timer in timers {
            self.events.remove(&mut timer);
        }
        for (&good, count) in self.uses(id).iter().zip(goods) {
            self.player_mut(player).change_goods(good, -i32::from(count));
        }
    }

    pub(super) fn usual_event(&mut self, id: ObjId, event: u32) {
        match event {
            ORDER => self.usual_orders(id),
            PRODUCTIVITY => {
                let now = self.idle_percent(id);
                let timer = self.events.add(id, self.productivity_period(id), PRODUCTIVITY);
                let average = self.pace(self.node(id).player) == Pace::Roots;
                let usual = self.usual_mut(id);
                usual.productivity_timer = Some(timer);
                usual.productivity = if average {
                    (usual.last.iter().sum::<u16>() + now) / (PERIODS as u16 + 1)
                } else if usual.exhausted {
                    0
                } else {
                    approaches(usual.productivity, now)
                };
                usual.last.rotate_right(1);
                usual.last[0] = now;
            }
            DEMOLISH => {
                self.usual_mut(id).demolition = None;
                let (player, p) = (self.node(id).player, self.pos(id));
                // It is his own, so this cannot be refused.
                let _ = self.destroy_building(player, p);
            }
            _ => {}
        }
    }

    /// Orders one of the goods, another one each time.
    fn usual_orders(&mut self, id: ObjId) {
        if !self.usual(id).stopped {
            let (uses, player) = (self.uses(id), self.node(id).player);
            let i = self.usual(id).next_order;
            if self.known_goods(id, i) < self.room(id, i) {
                self.order_ware(player, uses[i], id);
            }
            self.usual_mut(id).next_order = (i + 1) % uses.len();
        }
        self.usual_mut(id).order_timer = Some(self.events.add(id, ORDER_WAIT, ORDER));
    }

    pub(super) fn usual_takes_ware(&mut self, id: ObjId, ware: ObjId) {
        if let Some(i) = self.good_index(id, self.ware(ware).good) {
            self.usual_mut(id).ordered[i].push(ware);
        }
    }

    pub(super) fn usual_lost_ware(&mut self, id: ObjId, ware: ObjId) {
        for list in &mut self.usual_mut(id).ordered {
            list.retain(|&w| w != ware);
        }
    }

    pub(super) fn usual_gets_ware(&mut self, id: ObjId, ware: ObjId) {
        if let Some(i) = self.good_index(id, self.ware(ware).good) {
            let usual = self.usual_mut(id);
            usual.goods[i] += 1;
            usual.ordered[i].retain(|&w| w != ware);
        }
        let player = self.node(id).player;
        self.remove_ware_of(player, ware);
        if let Some(worker) = self.usual(id).worker {
            self.worker_got_goods(worker);
        }
    }

    pub(super) fn usual_distribution_points(&self, id: ObjId, good: Good) -> u32 {
        const BASE: u32 = 10_000;
        const PER_WARE: u32 = 30;
        let Some(i) = self.good_index(id, good).filter(|_| !self.usual(id).stopped) else { return 0 };
        let known = self.known_goods(id, i);
        if known >= self.room(id, i) { 0 } else { BASE - known * PER_WARE }
    }

    // The worker

    pub(crate) fn usual_gets_worker(&mut self, id: ObjId, worker: ObjId) {
        self.usual_mut(id).worker = Some(worker);
        if !self.uses(id).is_empty() {
            self.usual_orders(id);
        }
    }

    pub(crate) fn usual_worker_arrived(&mut self, id: ObjId) {
        let timer = self.events.add(id, self.productivity_period(id), PRODUCTIVITY);
        let usual = self.usual_mut(id);
        usual.occupied = true;
        usual.productivity_timer = Some(timer);
    }

    /// He does not come, or leaves: the building needs somebody else.
    pub(crate) fn usual_worker_lost(&mut self, id: ObjId) {
        if std::mem::take(&mut self.usual_mut(id).occupied) {
            self.open_door(id);
        }
        let usual = self.usual_mut(id);
        usual.worker = None;
        let timers = [usual.productivity_timer.take(), usual.order_timer.take()];
        for mut timer in timers {
            self.events.remove(&mut timer);
        }
        let player = self.node(id).player;
        if let Some(job) = self.building(id).typ.info().job {
            self.want_worker(player, job, id);
        }
    }

    // For the work

    /// Are there goods for one step of work?
    pub fn goods_available(&self, id: ObjId) -> bool {
        let typ = self.building(id).typ;
        let info = typ.info();
        let mut enough = self.usual(id).goods.iter().zip(self.house(id).input).take(info.goods.len());
        if info.one_of_each {
            enough.all(|(&n, needed)| n >= needed)
        } else {
            enough.any(|(&n, needed)| n >= needed)
        }
    }

    /// Uses up what one step of work needs of each good, or of what there is most of (in the
    /// original game: of the first there is), and orders more.
    pub fn consume_goods(&mut self, id: ObjId) {
        let typ = self.building(id).typ;
        let (info, input) = (typ.info(), self.house(id).input);
        let player = self.node(id).player;
        let goods = self.usual(id).goods;
        let used = if info.one_of_each {
            0..info.goods.len()
        } else if self.pace(player) == Pace::Original {
            // Fish before bread before meat.
            let order = [Good::Fish, Good::Bread, Good::Meat];
            let mut kinds: Vec<usize> = (0..info.goods.len()).collect();
            kinds.sort_by_key(|&i| order.iter().position(|&g| g == info.goods[i]));
            let next = kinds.into_iter().find(|&i| goods[i] >= input[i]).unwrap_or(0);
            next..next + 1
        } else {
            // The first of the largest.
            let mut best = 0;
            for i in 1..info.goods.len() {
                if goods[i] > goods[best] {
                    best = i;
                }
            }
            best..best + 1
        };
        for i in used {
            let needed = input[i];
            if needed == 0 {
                continue;
            }
            let Some(left) = goods[i].checked_sub(needed) else {
                debug_assert!(false, "work without goods");
                continue;
            };
            self.usual_mut(id).goods[i] = left;
            self.player_mut(player).change_goods(info.goods[i], -i32::from(needed));
            if left < 2 {
                self.order_ware(player, info.goods[i], id);
            }
        }
    }

    pub(crate) fn set_production(&mut self, id: ObjId, on: bool) {
        if self.usual(id).stopped == !on {
            return;
        }
        self.usual_mut(id).stopped = !on;
        if let Some(worker) = self.usual(id).worker {
            if on {
                self.worker_got_goods(worker);
            } else {
                self.worker_stops(worker);
            }
        }
    }

    /// Nothing is left around the building. Tells the player once; with the option
    /// `demolish_exhausted` it comes down as soon as everybody has made his move.
    pub(crate) fn building_exhausted(&mut self, id: ObjId) {
        let (typ, player, p) = (self.building(id).typ, self.node(id).player, self.pos(id));
        let usual = self.usual_mut(id);
        if std::mem::replace(&mut usual.exhausted, true) {
            return;
        }
        usual.productivity = 0;
        usual.last = [0; PERIODS];
        let known = matches!(typ, BuildingType::Well | BuildingType::Quarry | BuildingType::Fishery) || typ.is_mine();
        if known {
            self.message(player, Message::Exhausted(typ), Some(p));
            if self.settings.options.demolish_exhausted {
                self.usual_mut(id).demolition = Some(self.events.add(id, 1, DEMOLISH));
            }
        }
    }

    // Productivity

    /// Percent of the last periods. A mine that often finds nothing
    /// ([`MineBehavior::SlowExhaustion`](crate::settings::MineBehavior)) shows less.
    pub fn productivity(&self, id: ObjId) -> u16 {
        let productivity = self.usual(id).productivity;
        match self.mine_chance(id) {
            Some(chance) => (u32::from(productivity) * chance / 100) as u16,
            None => productivity,
        }
    }

    /// The worker has nothing to do from now on.
    pub(crate) fn usual_starts_idling(&mut self, id: ObjId) {
        let now = self.events.now();
        self.usual_mut(id).idle_since.get_or_insert(now);
    }

    pub(crate) fn usual_stops_idling(&mut self, id: ObjId) {
        let now = self.events.now();
        let usual = self.usual_mut(id);
        if let Some(since) = usual.idle_since.take() {
            usual.idle += now - since;
        }
    }

    fn productivity_period(&self, id: ObjId) -> u32 {
        match self.pace(self.node(id).player) {
            Pace::Roots => PERIOD,
            Pace::Original => LONG_PERIOD,
        }
    }

    /// Productivity of the period that ends now.
    fn idle_percent(&mut self, id: ObjId) -> u16 {
        let now = self.events.now();
        let period = self.productivity_period(id);
        let usual = self.usual_mut(id);
        if usual.exhausted {
            return 0;
        }
        if let Some(since) = &mut usual.idle_since {
            usual.idle += now - *since;
            *since = now;
        }
        let idle = std::mem::take(&mut usual.idle).min(period);
        ((period - idle) * 100 / period) as u16
    }
}
