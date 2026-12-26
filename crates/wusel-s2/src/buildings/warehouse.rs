// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Headquarters, storehouse and what a harbour has in common with them.
//!
//! A warehouse knows two stocks. `real` is what can still be given away; what is ordered
//! leaves it at once. `visual` is what is still inside and is shown to the player.

use super::What;
use crate::State;
use crate::arena::ObjId;
use crate::data::{BuildingType, GOODS, Good, JOBS, Job, MILITARY_SCALE, RANKS, Recruit, SOLDIERS};
use crate::event::Timer;
use crate::figures::Role;
use crate::figures::carrier::CarrierKind;
use crate::first;
use crate::geometry::Pt;
use crate::notes::Note;
use crate::object::Kind;
use crate::player::Stock;
use crate::roads::RoadKind;
use crate::settings::{Pace, StartWares};
use crate::statistics::Stat;
use crate::table::Table;
use crate::territory::Reason;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

// Events; 0 is the queue at the door.
const HELPERS: u32 = 1;
const RECRUIT: u32 = 2;
const SEND_OUT: u32 = 3;
const COLLECT: u32 = 4;
const GOODS_LEAVE: u32 = 5;

const SEND_OUT_WAIT: u32 = 25;
const COLLECT_WAIT: u32 = 80;
/// What a private takes with him, in the order of the numbers.
const EQUIPMENT: [Good; 3] = [Good::Sword, Good::ShieldRomans, Good::Beer];

/// What a warehouse does with one kind of goods or people.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Orders {
    /// Takes no more of them.
    pub stop: bool,
    /// Sends them to other warehouses.
    pub send: bool,
    /// Asks for all there are in other warehouses. Excludes the other two.
    pub collect: bool,
}

impl Orders {
    fn checked(self) -> Self {
        if self.collect && (self.stop || self.send) { Self::default() } else { self }
    }
}

/// One line of a warehouse's list.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Item {
    Good(Good),
    Job(Job),
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Warehouse {
    pub visual: Stock,
    pub real: Stock,
    /// Ordered goods that wait to be carried out. They do not wait for the people at the door,
    /// nor the people for them.
    pub waiting: VecDeque<ObjId>,
    /// When the next of them goes; the flag calls when it was full.
    goods_leave: Option<Timer>,
    /// The next call to fetch something is void.
    dont_fetch: bool,
    /// People and goods on their way here.
    pub coming_people: Vec<ObjId>,
    pub coming_wares: Vec<ObjId>,
    helpers: Option<Timer>,
    recruiting: Option<Timer>,
    sending: Option<Timer>,
    collecting: Option<Timer>,
    good_orders: Table<Orders, GOODS>,
    job_orders: Table<Orders, JOBS>,
    /// Soldiers who stay to defend the warehouse, and how many are wanted, by rank.
    pub reserve: [u32; RANKS],
    pub reserve_armored: [u32; RANKS],
    pub reserve_wanted: [u32; RANKS],
    /// Its owner runs his town like in the first game.
    pub(crate) first: bool,
    /// Only used by harbours.
    pub harbor: super::harbor::Harbor,
}

impl Warehouse {
    pub(super) fn new(first: bool) -> Self {
        Self { first, ..Self::default() }
    }

    pub fn goods(&self, good: Good) -> u32 {
        self.real.goods[good.counted()]
    }

    pub fn people(&self, job: Job) -> u32 {
        self.real.people[job]
    }

    pub fn good_orders(&self, good: Good) -> Orders {
        self.good_orders[good.counted()]
    }

    pub fn job_orders(&self, job: Job) -> Orders {
        self.job_orders[if job == Job::BoatCarrier { Job::Helper } else { job }]
    }

    fn orders(&self, item: Item) -> Orders {
        match item {
            Item::Good(good) => self.good_orders(good),
            Item::Job(job) => self.job_orders(job),
        }
    }

    fn count(&self, item: Item) -> u32 {
        match item {
            Item::Good(good) => self.goods(good),
            Item::Job(job) => self.people(job),
        }
    }

    pub fn has_or_recruits(&self, job: Job) -> bool {
        self.people(job) > 0 || self.can_recruit(job)
    }

    /// How somebody learns this job here.
    fn recruit(&self, job: Job) -> Recruit {
        if self.first { first::recruit(job) } else { job.info().recruit }
    }

    fn can_recruit(&self, job: Job) -> bool {
        let recruit = self.recruit(job);
        self.people(Job::Helper) > 0 && recruit != Recruit::Never && recruit.tools().all(|tool| self.goods(tool) > 0)
    }

    pub(crate) fn change_goods(&mut self, good: Good, change: i32) {
        self.visual.change_goods(good, change);
        self.real.change_goods(good, change);
    }

    pub(crate) fn change_people(&mut self, job: Job, change: i32) {
        self.visual.change_people(job, change);
        self.real.change_people(job, change);
    }

    /// Takes a soldier's armour out of the real stock if there is any.
    pub(crate) fn take_armor(&mut self, job: Job) -> bool {
        match job.rank() {
            Some(rank) if self.real.armored[rank] > 0 => {
                self.real.armored[rank] -= 1;
                true
            }
            _ => false,
        }
    }

    fn something_to_send(&self) -> bool {
        Good::ALL.iter().any(|&g| self.good_orders(g).send && self.goods(g) > 0)
            || Job::ALL.iter().any(|&j| self.job_orders(j).send && self.people(j) > 0)
    }
}

/// Counts somebody who comes or goes.
pub(crate) fn count_figure(stock: &mut Stock, job: Job, armored: bool, change: i32) {
    if job == Job::BoatCarrier {
        stock.change_people(Job::Helper, change);
        stock.change_goods(Good::Boat, change);
        return;
    }
    stock.change_people(job, change);
    if let Some(rank) = job.rank().filter(|_| armored) {
        stock.armored[rank] = stock.armored[rank].saturating_add_signed(change);
    }
}

impl State {
    #[track_caller]
    pub fn warehouse(&self, id: ObjId) -> &Warehouse {
        match &self.building(id).what {
            What::Warehouse(warehouse) => warehouse,
            _ => panic!("{id:?} is not a warehouse"),
        }
    }

    #[track_caller]
    pub(crate) fn warehouse_mut(&mut self, id: ObjId) -> &mut Warehouse {
        match &mut self.building_mut(id).what {
            What::Warehouse(warehouse) => warehouse,
            _ => panic!("{id:?} is not a warehouse"),
        }
    }

    pub(super) fn warehouse_built(&mut self, id: ObjId) {
        self.next_helper(id);
        match self.building(id).typ {
            BuildingType::Headquarters => {
                for rank in 0..=usize::from(self.settings.options.max_rank) {
                    self.set_reserve(id, rank, 1);
                }
                self.try_recruiting(id);
                self.world.add_military(self.pos(id), id);
                self.recalc_territory(id, Reason::Built);
            }
            BuildingType::HarborBuilding => {
                self.world.add_military(self.pos(id), id);
                self.recalc_territory(id, Reason::Built);
                for rank in 0..=usize::from(self.settings.options.max_rank) {
                    self.set_reserve(id, rank, 1);
                }
            }
            _ => {}
        }
    }

    fn next_helper(&mut self, id: ObjId) {
        if self.warehouse(id).first {
            return; // See `State::new_settler`.
        }
        let least = self.numbers.helpers_pause;
        let wait = match self.world_pace() {
            Pace::Roots => least + self.rng.rand((least * 2).div_ceil(15)),
            Pace::Original => least,
        };
        self.warehouse_mut(id).helpers = Some(self.events.add(id, wait, HELPERS));
    }

    pub(super) fn end_warehouse(&mut self, id: ObjId) {
        let (p, player, typ) = (self.pos(id), self.node(id).player, self.building(id).typ);
        if typ == BuildingType::HarborBuilding {
            self.end_harbor(id);
        }
        for figure in std::mem::take(&mut self.warehouse_mut(id).coming_people) {
            if self.pos(figure) == p && !self.fig(figure).on_ship {
                // Just coming out of the door.
                let figure_data = self.fig_mut(figure);
                figure_data.goal = None;
                figure_data.road = None;
                self.start_wandering(figure, None);
            } else {
                self.go_home(figure, None);
            }
        }
        for ware in std::mem::take(&mut self.warehouse_mut(id).coming_wares) {
            self.ware_not_needed(ware);
        }
        let warehouse = self.warehouse_mut(id);
        let timers = [
            warehouse.recruiting.take(),
            warehouse.helpers.take(),
            warehouse.sending.take(),
            warehouse.collecting.take(),
            warehouse.goods_leave.take(),
        ];
        let waiting = std::mem::take(&mut warehouse.waiting);
        for mut timer in timers {
            self.events.remove(&mut timer);
        }
        for ware in waiting {
            self.lose_ware(ware, player);
            self.destroy(ware);
        }
        for good in Good::ALL {
            let count = self.warehouse(id).real.goods[good];
            self.player_mut(player).change_goods(good, -(count as i32));
        }
        let warehouse = self.warehouse_mut(id);
        for (rank, job) in SOLDIERS.into_iter().enumerate() {
            warehouse.real.people[job] += std::mem::take(&mut warehouse.reserve[rank]);
            warehouse.real.armored[rank] += std::mem::take(&mut warehouse.reserve_armored[rank]);
        }
        self.warehouse_burns(id);
        self.end_garrison(id);
        if matches!(typ, BuildingType::Headquarters | BuildingType::HarborBuilding) {
            self.world.remove_military(p, id);
            self.recalc_territory(id, Reason::Destroyed);
        }
    }

    // Sending people

    /// Somebody for a job at a place, the figure not yet counted anywhere.
    fn new_worker(&mut self, warehouse: ObjId, job: Job, place: ObjId) -> ObjId {
        let (pos, player) = (self.pos(warehouse), self.node(warehouse).player);
        if self.is_warehouse(place) {
            return self.new_figure(job, pos, player, Some(place), Role::Passive);
        }
        match &self.get(place).kind {
            Kind::Site(site) if site.planing => self.new_planner(pos, player, place),
            Kind::Site(_) => self.new_builder(pos, player, place),
            Kind::Flag(_) => self.new_flag_worker(job, pos, player, place),
            _ if job.is_soldier() => self.new_soldier(job, pos, player, place),
            _ => self.new_building_worker(job, pos, player, place),
        }
    }

    pub(crate) fn send_worker(&mut self, id: ObjId, job: Job, place: ObjId, recruit: bool) -> bool {
        if self.warehouse(id).people(job) == 0 && !(recruit && self.recruit_worker(id, job)) {
            return false;
        }
        let figure = self.new_worker(id, job, place);
        if self.warehouse_mut(id).take_armor(job) {
            self.fig_mut(figure).armored = true;
        }
        self.building_gets_worker(place, figure);
        if !self.harbor_uses_figure(id, figure, place) {
            self.leave_building(id, figure);
        }
        self.warehouse_mut(id).real.change_people(job, -1);
        self.stop_recruiting_if_needed(id);
        true
    }

    /// Makes a helper learn a job.
    pub(super) fn recruit_worker(&mut self, id: ObjId, job: Job) -> bool {
        if !self.warehouse(id).can_recruit(job) {
            return false;
        }
        let player = self.node(id).player;
        for tool in self.warehouse(id).recruit(job).tools() {
            self.warehouse_mut(id).change_goods(tool, -1);
            self.player_mut(player).change_goods(tool, -1);
        }
        for (job, change) in [(Job::Helper, -1), (job, 1)] {
            self.warehouse_mut(id).change_people(job, change);
            self.player_mut(player).change_people(job, change);
        }
        true
    }

    pub(crate) fn send_carrier(&mut self, id: ObjId, flag: ObjId, road: ObjId) {
        let boat = self.road(road).kind == RoadKind::Water;
        let kind = if boat { CarrierKind::Boat } else { CarrierKind::Normal };
        let (pos, player) = (self.pos(id), self.node(id).player);
        let figure = self.new_carrier(kind, pos, player, Some(road), flag);
        let road = self.road_mut(road);
        match &mut road.carriers[0] {
            Some(_) => road.extra.push(figure),
            none => *none = Some(figure),
        }
        if !self.harbor_uses_figure(id, figure, flag) {
            self.leave_building(id, figure);
        }
        let stock = &mut self.warehouse_mut(id).real;
        stock.change_people(Job::Helper, -1);
        if boat {
            stock.change_goods(Good::Boat, -1);
        }
        self.stop_recruiting_if_needed(id);
    }

    pub(crate) fn send_donkey(&mut self, id: ObjId, road: ObjId, flag: ObjId) -> Option<ObjId> {
        if self.warehouse(id).people(Job::PackDonkey) == 0 {
            return None;
        }
        let (pos, player) = (self.pos(id), self.node(id).player);
        let figure = self.new_carrier(CarrierKind::Donkey, pos, player, Some(road), flag);
        self.leave_building(id, figure);
        self.warehouse_mut(id).real.change_people(Job::PackDonkey, -1);
        Some(figure)
    }

    /// Soldiers for a military building; which ranks come first is a setting of the player.
    pub(crate) fn send_troops(&mut self, id: ObjId, building: ObjId, counts: &mut [u32; RANKS], max: &mut u32) {
        let player = self.node(id).player;
        let mut strong_first = self.player(player).military_settings[1] >= MILITARY_SCALE[1] / 2;
        if let Some(first) = self.player(player).first {
            // The houses get the best knights, but some stay in the castle.
            strong_first = true;
            if self.building(id).typ == BuildingType::Headquarters {
                let inside: u32 = SOLDIERS.iter().map(|&job| self.warehouse(id).people(job)).sum();
                *max = (*max).min(inside.saturating_sub(first.castle_knights.into()));
            }
        }
        for i in 0..RANKS {
            let rank = if strong_first { RANKS - 1 - i } else { i };
            let job = SOLDIERS[rank];
            while *max > 0 && counts[rank] > 0 && self.warehouse(id).people(job) > 0 {
                let soldier = self.new_soldier(job, self.pos(id), player, building);
                let warehouse = self.warehouse_mut(id);
                warehouse.real.change_people(job, -1);
                if warehouse.take_armor(job) {
                    self.fig_mut(soldier).armored = true;
                }
                self.building_gets_worker(building, soldier);
                self.leave_building(id, soldier);
                *max -= 1;
                counts[rank] -= 1;
            }
        }
    }

    // Sending goods

    pub(crate) fn send_ware(&mut self, id: ObjId, good: Good, goal: ObjId) -> Option<ObjId> {
        if self.warehouse(id).goods(good) == 0 {
            return None;
        }
        let ware = self.new_ware(good, Some(goal), id);
        self.warehouse_mut(id).change_goods(good, -1);
        if !self.harbor_uses_ware(id, ware, goal) {
            self.add_waiting_ware(id, ware);
        }
        self.stop_recruiting_if_needed(id);
        Some(ware)
    }

    /// A ware will be carried out when its turn comes.
    pub(crate) fn add_waiting_ware(&mut self, id: ObjId, ware: ObjId) {
        let good = self.ware(ware).good;
        self.warehouse_mut(id).visual.change_goods(good, 1);
        self.ware_waits_in_warehouse(ware, id);
        self.warehouse_mut(id).waiting.push_back(ware);
        self.schedule_goods(id);
    }

    /// The first of the waiting goods goes after a moment.
    pub(crate) fn schedule_goods(&mut self, id: ObjId) {
        let warehouse = self.warehouse(id);
        if warehouse.goods_leave.is_none() && !warehouse.waiting.is_empty() {
            let wait = self.leave_wait();
            self.warehouse_mut(id).goods_leave = Some(self.events.add(id, wait, GOODS_LEAVE));
        }
    }

    /// An ordered ware that still waits inside stays after all.
    pub(crate) fn cancel_ware(&mut self, ware: ObjId) {
        let Some(id) = self.ware(ware).location.filter(|&w| self.is_warehouse(w)) else { return };
        let (good, player) = (self.ware(ware).good, self.node(id).player);
        self.remove_ware_of(player, ware);
        let warehouse = self.warehouse_mut(id);
        warehouse.real.change_goods(good, 1);
        warehouse.waiting.retain(|&w| w != ware);
        self.destroy(ware);
    }

    /// Something at the flag wants in: sends somebody out for it.
    pub(crate) fn fetch_ware(&mut self, id: ObjId) {
        if !std::mem::take(&mut self.warehouse_mut(id).dont_fetch) {
            let helper = self.new_warehouse_worker(id, None, true);
            self.leave_building(id, helper);
        }
    }

    pub(crate) fn dont_fetch_ware(&mut self, id: ObjId) {
        self.warehouse_mut(id).dont_fetch = true;
    }

    pub(super) fn warehouse_free_place_at_flag(&mut self, id: ObjId) -> bool {
        if !self.warehouse(id).waiting.is_empty() {
            self.schedule_goods(id);
            return true;
        }
        let warehouse = self.warehouse(id);
        if warehouse.sending.is_none() && warehouse.something_to_send() {
            self.start_sending(id);
        }
        false
    }

    // What comes in

    pub(super) fn warehouse_gets_ware(&mut self, id: ObjId, ware: ObjId) {
        let good = self.ware(ware).good.counted();
        let player = self.node(id).player;
        self.remove_ware_of(player, ware);
        let warehouse = self.warehouse_mut(id);
        warehouse.coming_wares.retain(|&w| w != ware);
        warehouse.change_goods(good, 1);
        self.good_arrived(id, good);
    }

    fn good_arrived(&mut self, id: ObjId, good: Good) {
        let player = self.node(id).player;
        if good.is_tool() {
            for job in Job::ALL {
                if self.warehouse(id).recruit(job).tools().any(|tool| tool == good) {
                    self.find_people_for_jobs(player, Some(job));
                }
            }
        }
        if matches!(good, Good::Boards | Good::Stones) {
            self.find_material_for_sites(player);
        }
        self.try_recruiting(id);
        self.send_if_ordered(id, Item::Good(good));
    }

    /// Somebody comes in and is only a number from now on. `visual` is off for people who
    /// never left.
    pub(crate) fn warehouse_takes_figure(&mut self, id: ObjId, figure: ObjId, visual: bool) {
        if self.is_harbor(id) && self.harbor_takes_figure(id, figure, visual) {
            return;
        }
        let data = self.fig(figure);
        let (job, armored) = (data.job, data.armored);
        if !data.belongs_to_warehouse() {
            let warehouse = self.warehouse_mut(id);
            count_figure(&mut warehouse.real, job, armored, 1);
            if visual {
                count_figure(&mut warehouse.visual, job, armored, 1);
            }
        } else {
            // His own warehouse is gone, and he was made up only to carry a ware there.
            let player = self.fig(figure).player;
            self.player_mut(player).change_people(job, -1);
        }
        self.warehouse_mut(id).coming_people.retain(|&f| f != figure);
        self.people_arrived(id, job);
        self.events.kill.push_back(figure);
    }

    /// Somebody in the queue at the door does not go after all.
    pub(crate) fn warehouse_keeps_figure(&mut self, id: ObjId, figure: ObjId) {
        if !self.figure_leaves_ship_queue(id, figure) {
            self.building_mut(id).garrison.leaving.retain(|&f| f != figure);
        }
        self.warehouse_takes_figure(id, figure, false);
    }

    /// New people may be what somebody waits for.
    fn people_arrived(&mut self, id: ObjId, job: Job) {
        let player = self.node(id).player;
        if job == Job::Helper {
            self.try_recruiting(id);
        }
        if let Some(rank) = job.rank() {
            self.refresh_reserve(id, rank);
            if self.warehouse(id).people(job) > 0 {
                self.new_soldiers(player, id, job);
            }
        } else if job == Job::PackDonkey {
            if let Some((road, flag)) = self.find_road_for_donkey(id) {
                let donkey = self.send_donkey(id, road, flag);
                self.road_mut(road).carriers[1] = donkey;
            }
        } else {
            self.find_people_for_jobs(player, Some(job));
            if job == Job::Helper && self.warehouse(id).people(Job::Helper) == 1 {
                self.find_carrier_for_all_roads(player);
                self.find_people_for_jobs(player, None);
            }
        }
        self.send_if_ordered(id, Item::Job(job));
    }

    /// Puts goods and people into a warehouse from nowhere, as at the start.
    pub fn add_to_stock(&mut self, id: ObjId, goods: &[(Good, u32)], people: &[(Job, u32)]) {
        self.fill_stock(id, goods, people, true);
    }

    /// The same for what is the player's already, but was no object.
    pub(crate) fn unload_into_stock(&mut self, id: ObjId, goods: &[(Good, u32)], people: &[(Job, u32)]) {
        self.fill_stock(id, goods, people, false);
    }

    fn fill_stock(&mut self, id: ObjId, goods: &[(Good, u32)], people: &[(Job, u32)], new: bool) {
        let player = self.node(id).player;
        for &(good, count) in goods.iter().filter(|&&(_, count)| count > 0) {
            self.warehouse_mut(id).change_goods(good, count as i32);
            if new {
                self.player_mut(player).change_goods(good, count as i32);
            }
            self.good_arrived(id, good.counted());
        }
        for &(job, count) in people.iter().filter(|&&(_, count)| count > 0) {
            self.warehouse_mut(id).change_people(job, count as i32);
            if new {
                self.player_mut(player).change_people(job, count as i32);
            }
            self.people_arrived(id, job);
        }
    }

    // Events

    pub(super) fn warehouse_event(&mut self, id: ObjId, event: u32) {
        match event {
            super::garrison::LEAVE => {
                self.building_mut(id).garrison.timer = None;
                self.leave_event(id);
            }
            HELPERS => self.helper_event(id),
            RECRUIT => {
                self.warehouse_mut(id).recruiting = None;
                self.recruit_event(id);
            }
            SEND_OUT => {
                self.warehouse_mut(id).sending = None;
                self.send_out_event(id);
            }
            COLLECT => {
                self.warehouse_mut(id).collecting = None;
                self.collect_event(id);
            }
            GOODS_LEAVE => {
                self.warehouse_mut(id).goods_leave = None;
                self.goods_leave_event(id);
            }
            _ => self.harbor_event(id, event),
        }
    }

    fn leave_event(&mut self, id: ObjId) {
        self.building_mut(id).garrison.going_out = false;
        if self.building(id).garrison.leaving.is_empty() {
            return;
        }
        if self.fight_blocks(self.flag_place(id)) && !self.defender_goes_first(id) {
            self.schedule_leaving(id);
            return;
        }
        if let Some(figure) = self.first_leaves(id) {
            let data = self.fig(figure);
            let (job, armored) = (data.job, data.armored);
            if !data.belongs_to_warehouse() {
                count_figure(&mut self.warehouse_mut(id).visual, job, armored, -1);
            }
            if let Some(good) = self.trader_load(figure) {
                self.warehouse_mut(id).visual.change_goods(good, -1);
            }
        }
        if !self.building(id).garrison.leaving.is_empty() {
            self.schedule_leaving(id);
        }
    }

    fn goods_leave_event(&mut self, id: ObjId) {
        let flag = self.flag_of(id);
        if !self.flag_has_space(flag) {
            // The flag says when there is room again.
            return;
        }
        if !self.fight_blocks(self.flag_place(id))
            && let Some(ware) = self.warehouse_mut(id).waiting.pop_front()
        {
            let good = self.ware(ware).good;
            self.warehouse_mut(id).visual.change_goods(good, -1);
            self.ware_carried_to(ware, flag);
            let helper = self.new_warehouse_worker(id, Some(ware), false);
            self.world.add_figure(self.pos(id), helper);
            self.walk_to_goal(helper);
        }
        self.schedule_goods(id);
    }

    fn helper_event(&mut self, id: ObjId) {
        let player = self.node(id).player;
        let helpers = self.warehouse(id).people(Job::Helper);
        // It fills up with helpers to this number.
        let full = self.numbers.helpers_limit;
        let change = match self.pace(player) {
            // It sends more away.
            Pace::Roots => (full as i32 - helpers as i32).signum(),
            Pace::Original => full.saturating_sub(helpers).min(self.helpers_born(player)) as i32,
        };
        if change != 0 {
            self.warehouse_mut(id).change_people(Job::Helper, change);
            self.player_mut(player).change_people(Job::Helper, change);
            if helpers == 0 {
                self.find_carrier_for_all_roads(player);
                self.find_people_for_jobs(player, None);
            }
        }
        self.next_helper(id);
        self.try_recruiting(id);
        self.send_if_ordered(id, Item::Job(Job::Helper));
    }

    /// How many helpers come to a warehouse at once: the more land, the more, and all
    /// warehouses share them.
    fn helpers_born(&self, player: u8) -> u32 {
        /// Nodes of land for one of them.
        const LAND: u32 = 200;
        let own = self.player(player);
        let land = own.statistics.current[Stat::Country].max(0) as u32;
        (land / LAND / (own.warehouses.len() as u32).max(1)).max(1)
    }

    /// Asks other warehouses for one of the things this one collects.
    fn collect_event(&mut self, id: ObjId) {
        let player = self.node(id).player;
        let mut wanted = false;
        let mut done = false;
        for good in Good::ALL {
            if !self.warehouse(id).good_orders(good).collect {
                continue;
            }
            wanted = true;
            let fits = |s: &Self, w: ObjId| s.warehouse(w).goods(good) > s.put_aside(w, good) && !s.warehouse(w).good_orders(good).collect;
            if let Some((other, _)) = self.find_warehouse(player, id, fits, false, false, None)
                && self.send_ware(other, good, id).is_some()
            {
                done = true;
                break;
            }
        }
        for job in Job::ALL {
            if done || !self.warehouse(id).job_orders(job).collect {
                continue;
            }
            wanted = true;
            let fits = |s: &Self, w: ObjId| s.warehouse(w).people(job) > 0 && !s.warehouse(w).job_orders(job).collect;
            if let Some((other, _)) = self.find_warehouse(player, id, fits, false, false, None) {
                done = self.send_worker(other, job, id, false);
            }
        }
        if wanted {
            self.warehouse_mut(id).collecting = Some(self.events.add(id, COLLECT_WAIT, COLLECT));
        }
    }

    fn start_sending(&mut self, id: ObjId) {
        self.warehouse_mut(id).sending = Some(self.events.add(id, SEND_OUT_WAIT, SEND_OUT));
    }

    /// Sends one of the things away that this warehouse does not want.
    fn send_out_event(&mut self, id: ObjId) {
        if self.fight_blocks(self.flag_place(id)) {
            self.start_sending(id);
            return;
        }
        let warehouse = self.warehouse(id);
        let mut choice = Vec::new();
        if self.flag_has_space(self.flag_of(id)) {
            choice.extend(Good::ALL.into_iter().map(Item::Good));
        }
        choice.extend(Job::ALL.into_iter().map(Item::Job));
        choice.retain(|&item| warehouse.orders(item).send && warehouse.count(item) > 0);
        if let Some(first) = self.player(self.node(id).player).first {
            // Goods in the player's order, and people beside them.
            let next = first.evacuation.into_iter().map(Item::Good).find(|i| choice.contains(i));
            choice.retain(|&i| matches!(i, Item::Job(_)) || Some(i) == next);
        }
        if choice.is_empty() {
            // The flag calls when there is room again.
            return;
        }
        let player = self.node(id).player;
        match choice[self.rng.rand(choice.len() as u32) as usize] {
            Item::Good(good) => {
                let ware = self.new_ware(good, None, id);
                let goal = self.find_client_for_ware(ware);
                if goal == Some(id) {
                    self.remove_ware_of(player, ware);
                    self.destroy(ware);
                } else {
                    self.set_ware_goal(ware, goal);
                    let warehouse = self.warehouse_mut(id);
                    warehouse.waiting.push_back(ware);
                    warehouse.real.change_goods(good, -1);
                    self.schedule_goods(id);
                    self.stop_recruiting_if_needed(id);
                }
            }
            Item::Job(job) => {
                let fits = |s: &Self, w: ObjId| {
                    let orders = s.warehouse(w).job_orders(job);
                    !orders.stop && !orders.send
                };
                let other = self.find_warehouse(player, id, fits, true, false, None).map(|(w, _)| w);
                let figure = self.new_figure(job, self.pos(id), player, None, Role::Passive);
                if self.warehouse_mut(id).take_armor(job) {
                    self.fig_mut(figure).armored = true;
                }
                match other {
                    Some(other) => self.go_home(figure, Some(other)),
                    None => self.start_wandering(figure, None),
                }
                self.leave_building(id, figure);
                self.warehouse_mut(id).real.change_people(job, -1);
                self.stop_recruiting_if_needed(id);
            }
        }
        if self.warehouse(id).something_to_send() {
            self.start_sending(id);
        }
    }

    pub(crate) fn send_if_ordered(&mut self, id: ObjId, item: Item) {
        let warehouse = self.warehouse(id);
        if warehouse.sending.is_none() && warehouse.orders(item).send {
            self.start_sending(id);
        }
    }

    // Soldiers

    fn can_recruit_soldiers(&self, id: ObjId) -> bool {
        let own = self.player(self.node(id).player);
        if self.warehouse(id).first || own.no_recruits {
            return false;
        }
        let setting = i32::from(own.military_settings[0]);
        let helpers = match self.world_pace() {
            Pace::Roots => (100 - 10 * setting).max(1) as u32,
            Pace::Original => 1,
        };
        let warehouse = self.warehouse(id);
        warehouse.people(Job::Helper) >= helpers
            && EQUIPMENT.into_iter().zip(self.numbers.recruit).all(|(g, needed)| warehouse.goods(g) >= needed)
    }

    pub(crate) fn try_recruiting(&mut self, id: ObjId) {
        if self.warehouse(id).recruiting.is_none() && self.can_recruit_soldiers(id) {
            let least = self.numbers.recruit_pause;
            let wait = match self.world_pace() {
                Pace::Roots => least + self.rng.rand(least),
                // Warehouses look at regular times, each at its own.
                Pace::Original => 1 + self.rng.rand(least),
            };
            self.warehouse_mut(id).recruiting = Some(self.events.add(id, wait, RECRUIT));
        }
    }

    pub(crate) fn stop_recruiting_if_needed(&mut self, id: ObjId) {
        if self.warehouse(id).recruiting.is_some() && !self.can_recruit_soldiers(id) {
            let mut timer = self.warehouse_mut(id).recruiting.take();
            self.events.remove(&mut timer);
        }
    }

    fn recruit_event(&mut self, id: ObjId) {
        let possible = self.armed_helpers(id);
        let player = self.node(id).player;
        let (setting, scale) = (u32::from(self.player(player).military_settings[0]), u32::from(MILITARY_SCALE[0]));
        let mut recruits = possible * setting / scale;
        // The remainder decides about one more. (As in Return to the Roots; it means the
        // remainder of the line above.)
        let rest = match self.pace(player) {
            Pace::Roots => recruits * setting % scale,
            Pace::Original => 0,
        };
        if rest != 0 && self.rng.rand(scale - 1) < rest {
            recruits += 1;
        } else if recruits == 0 {
            return;
        }
        self.recruits_join(id, recruits);
    }

    /// How many helpers could become soldiers with what lies here.
    pub(crate) fn armed_helpers(&self, id: ObjId) -> u32 {
        let warehouse = self.warehouse(id);
        if self.player(self.node(id).player).no_recruits {
            return 0;
        }
        EQUIPMENT
            .into_iter()
            .zip(self.book(self.node(id).player).recruit)
            .filter_map(|(g, needed)| warehouse.goods(g).checked_div(needed))
            .fold(warehouse.people(Job::Helper), u32::min)
    }

    /// Helpers become soldiers; there have to be enough of everything.
    pub(crate) fn recruits_join(&mut self, id: ObjId, recruits: u32) {
        let player = self.node(id).player;
        let recruit = self.book(player).recruit;
        let count = recruits as i32;
        for (job, change) in [(Job::Private, count), (Job::Helper, -count)] {
            self.warehouse_mut(id).change_people(job, change);
            self.player_mut(player).change_people(job, change);
        }
        for (good, needed) in EQUIPMENT.into_iter().zip(recruit) {
            let change = -(needed as i32) * count;
            self.warehouse_mut(id).change_goods(good, change);
            self.player_mut(player).change_goods(good, change);
        }
        self.note(Note::Recruited { player, at: self.pos(id), count: recruits });
        self.try_recruiting(id);
        if self.warehouse(id).people(Job::Private) == recruits {
            self.refresh_reserve(id, 0);
            if self.warehouse(id).people(Job::Private) > 0 {
                self.new_soldiers(player, id, Job::Private);
            }
        }
    }

    pub(crate) fn set_reserve(&mut self, id: ObjId, rank: usize, count: u32) {
        self.warehouse_mut(id).reserve_wanted[rank] = count;
        self.refresh_reserve(id, rank);
    }

    /// Moves soldiers between the stock and the reserve until the number is right.
    pub(crate) fn refresh_reserve(&mut self, id: ObjId, rank: usize) {
        let job = SOLDIERS[rank];
        let warehouse = self.warehouse_mut(id);
        let (has, wanted) = (warehouse.reserve[rank], warehouse.reserve_wanted[rank]);
        if has < wanted {
            let add = warehouse.people(job).min(wanted - has);
            let armored = add.min(warehouse.real.armored[rank]);
            warehouse.reserve[rank] += add;
            warehouse.reserve_armored[rank] += armored;
            warehouse.change_people(job, -(add as i32));
            warehouse.real.armored[rank] -= armored;
            warehouse.visual.armored[rank] -= armored;
        } else if has > wanted {
            let armored = warehouse.reserve_armored[rank].saturating_sub(wanted);
            warehouse.reserve[rank] = wanted;
            warehouse.reserve_armored[rank] -= armored;
            warehouse.change_people(job, (has - wanted) as i32);
            warehouse.real.armored[rank] += armored;
            warehouse.visual.armored[rank] += armored;
            self.send_if_ordered(id, Item::Job(job));
            let player = self.node(id).player;
            self.regulate_all_troops(player);
        }
    }

    // Settings

    pub(crate) fn set_orders(&mut self, id: ObjId, item: Item, orders: Orders) {
        let orders = orders.checked();
        let warehouse = self.warehouse_mut(id);
        let entry = match item {
            Item::Good(good) => &mut warehouse.good_orders[good.counted()],
            Item::Job(job) => &mut warehouse.job_orders[job],
        };
        let old = std::mem::replace(entry, orders);
        if matches!(item, Item::Good(_)) && old.stop && !orders.stop {
            let player = self.node(id).player;
            self.find_goals_for_lost_wares(player);
        }
        let warehouse = self.warehouse(id);
        if orders.send && !old.send {
            if warehouse.sending.is_none() && warehouse.count(item) > 0 {
                self.start_sending(id);
            }
        } else if orders.collect && !old.collect && warehouse.collecting.is_none() {
            self.warehouse_mut(id).collecting = Some(self.events.add(id, COLLECT_WAIT, COLLECT));
        }
    }

    /// Sets all goods or all people at once; `all` is in the order of the enum.
    pub(crate) fn set_all_orders(&mut self, id: ObjId, people: bool, all: &[Orders]) {
        let warehouse = self.warehouse_mut(id);
        let list = if people { &mut warehouse.job_orders.0[..] } else { &mut warehouse.good_orders.0[..] };
        for (entry, orders) in list.iter_mut().zip(all) {
            *entry = orders.checked();
        }
        let (open, collect) = (list.iter().any(|o| !o.stop), list.iter().any(|o| o.collect));
        if open {
            let player = self.node(id).player;
            self.find_goals_for_lost_wares(player);
        }
        if self.warehouse(id).sending.is_none() && self.warehouse(id).something_to_send() {
            self.start_sending(id);
        }
        if collect && self.warehouse(id).collecting.is_none() {
            self.warehouse_mut(id).collecting = Some(self.events.add(id, COLLECT_WAIT, COLLECT));
        }
    }

    // The headquarters

    /// Puts up a headquarters with the goods a player starts with.
    pub(crate) fn new_headquarters(&mut self, p: Pt, player: u8, wares: StartWares) -> ObjId {
        let nation = self.player(player).nation;
        let id = self.new_building(BuildingType::Headquarters, p, player, nation);
        let start = match self.player(player).first {
            Some(first) => first::start(first.level.supplies),
            None => self.numbers.start(wares).clone(),
        };
        let goods = Good::ALL.map(|good| (good, start.goods[good]));
        let people = Job::ALL.map(|job| (job, start.people[job]));
        self.add_to_stock(id, &goods, &people);
        self.castle_keeps_some(id);
        id
    }
}

/// What a headquarters usually begins with, see [`numbers`](crate::numbers).
#[rustfmt::skip]
pub(crate) fn start_stock(wares: StartWares) -> (&'static [(Good, u32)], &'static [(Job, u32)]) {
    use Good as G;
    use Job as J;
    match wares {
        StartWares::VeryLow => (
            &[
                (G::Tongs, 1), (G::Hammer, 4), (G::Axe, 1), (G::Shovel, 1), (G::Crucible, 1),
                (G::RodAndLine, 1), (G::Scythe, 2), (G::RollingPin, 1), (G::Fish, 1),
                (G::Bread, 2), (G::Wood, 6), (G::Boards, 11), (G::Stones, 17), (G::IronOre, 4),
                (G::Coal, 4),
            ],
            &[
                (J::Helper, 13), (J::Woodcutter, 2), (J::Forester, 1), (J::Carpenter, 1),
                (J::Stonemason, 1), (J::Hunter, 1), (J::Miner, 2), (J::Armorer, 1),
                (J::Builder, 2), (J::Planner, 1), (J::Private, 13), (J::Geologist, 2),
                (J::Scout, 1), (J::PackDonkey, 2),
            ],
        ),
        StartWares::Low => (
            &[
                (G::Hammer, 8), (G::Axe, 3), (G::Saw, 1), (G::PickAxe, 1), (G::Shovel, 2),
                (G::Crucible, 2), (G::RodAndLine, 3), (G::Scythe, 4), (G::Cleaver, 1),
                (G::RollingPin, 1), (G::Bow, 1), (G::Boat, 6), (G::Fish, 2), (G::Bread, 4),
                (G::Wood, 12), (G::Boards, 22), (G::Stones, 34), (G::IronOre, 8), (G::Coal, 8),
                (G::Meat, 3),
            ],
            &[
                (J::Helper, 26), (J::Woodcutter, 4), (J::Forester, 2), (J::Carpenter, 2),
                (J::Stonemason, 2), (J::Hunter, 1), (J::Miner, 5), (J::Metalworker, 1),
                (J::Armorer, 2), (J::Builder, 5), (J::Planner, 3), (J::Private, 26),
                (J::Geologist, 3), (J::Scout, 1), (J::PackDonkey, 4),
            ],
        ),
        StartWares::Normal => (
            &[
                (G::Beer, 6), (G::Hammer, 16), (G::Axe, 6), (G::Saw, 2), (G::PickAxe, 2),
                (G::Shovel, 4), (G::Crucible, 4), (G::RodAndLine, 6), (G::Scythe, 8),
                (G::Cleaver, 2), (G::RollingPin, 2), (G::Bow, 2), (G::Boat, 12), (G::Sword, 6),
                (G::Fish, 4), (G::Bread, 8), (G::ShieldRomans, 6), (G::Wood, 24),
                (G::Boards, 44), (G::Stones, 68), (G::IronOre, 16), (G::Coal, 16),
                (G::Meat, 6),
            ],
            &[
                (J::Helper, 52), (J::Woodcutter, 8), (J::Forester, 4), (J::Carpenter, 4),
                (J::Stonemason, 4), (J::Hunter, 2), (J::Miner, 10), (J::Metalworker, 2),
                (J::Armorer, 4), (J::Builder, 10), (J::Planner, 6), (J::Private, 46),
                (J::Geologist, 6), (J::Scout, 2), (J::PackDonkey, 8),
            ],
        ),
        StartWares::Alot => (
            &[
                (G::Beer, 12), (G::Hammer, 32), (G::Axe, 12), (G::Saw, 4), (G::PickAxe, 4),
                (G::Shovel, 8), (G::Crucible, 8), (G::RodAndLine, 12), (G::Scythe, 16),
                (G::Cleaver, 4), (G::RollingPin, 4), (G::Bow, 4), (G::Boat, 24),
                (G::Sword, 12), (G::Fish, 8), (G::Bread, 16), (G::ShieldRomans, 12),
                (G::Wood, 48), (G::Boards, 88), (G::Stones, 136), (G::IronOre, 32),
                (G::Coal, 32), (G::Meat, 12),
            ],
            &[
                (J::Helper, 104), (J::Woodcutter, 16), (J::Forester, 8), (J::Carpenter, 8),
                (J::Stonemason, 8), (J::Hunter, 4), (J::Miner, 20), (J::Metalworker, 4),
                (J::Armorer, 8), (J::Builder, 20), (J::Planner, 12), (J::Private, 92),
                (J::Geologist, 12), (J::Scout, 4), (J::PackDonkey, 16),
            ],
        ),
    }
}
