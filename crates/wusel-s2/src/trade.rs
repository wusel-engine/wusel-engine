// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Trade between allies (option `trade`): caravans that walk across open land from one
//! warehouse to another.
//!
//! A leader finds the way. Behind him walks one donkey for each ware, or the people who are
//! sent; everybody hands the direction he takes on to the one after him. Goods and people of
//! a caravan belong to nobody until they arrive.
//!
//! When the goal is gone or the way is blocked the caravan goes home. When it cannot do
//! that either, everybody in it dies.

use crate::State;
use crate::arena::ObjId;
use crate::buildings::warehouse::Item;
use crate::commands::Refused;
use crate::data::{Good, Job};
use crate::figures::{Phase, Role};
use crate::geometry::{Dir, Pt};
use crate::notes::Message;
use crate::object::Kind;
use crate::path::FAR;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

/// Somebody in a caravan.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Trader {
    /// The one who walks behind him.
    pub next: Option<ObjId>,
    pub part: Part,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Part {
    Leader(Lead),
    Follower {
        /// What a donkey carries.
        good: Option<Good>,
        /// Where the one before him went; `None` says that this is the goal.
        steps: VecDeque<Option<Dir>>,
    },
}

/// The way of a caravan, from flag to flag.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Lead {
    home: Pt,
    /// The warehouse it is going to.
    pub goal: Pt,
    route: Vec<Dir>,
    done: usize,
}

impl State {
    /// The command: sends as much as there is, from the nearest warehouses first.
    pub(crate) fn trade(&mut self, player: u8, to: Pt, item: Item, count: u32) -> Result<(), Refused> {
        if !self.settings.options.trade {
            return Err(Refused::Forbidden);
        }
        if count == 0 {
            return Err(Refused::Value);
        }
        let goal = self.warehouse_at(to).ok_or(Refused::NothingThere)?;
        let other = self.node(goal).player;
        if other == player || !self.is_ally(player, other) {
            return Err(Refused::Player);
        }
        let item = match item {
            Item::Good(good) => Item::Good(good.counted()),
            job => job,
        };
        let size = self.world.size();
        let mut warehouses = self.player(player).warehouses.clone();
        warehouses.sort_by_key(|&w| (size.distance(self.pos(w), to), w));
        let goal_flag = self.flag_place(goal);
        let mut left = count;
        let mut refused = Refused::NobodyFree;
        for warehouse in warehouses {
            let sent = self.for_trade(warehouse, item).min(left);
            if sent == 0 {
                continue;
            }
            let Some(route) = self.trade_route(player, self.flag_place(warehouse), goal_flag) else {
                refused = Refused::Route;
                continue;
            };
            self.start_caravan(warehouse, to, route, item, sent);
            left -= sent;
            if left == 0 {
                break;
            }
        }
        if left < count { Ok(()) } else { Err(refused) }
    }

    /// How much of something a warehouse could send away with a caravan. One helper leads it,
    /// and every ware needs a donkey.
    pub fn for_trade(&self, warehouse: ObjId, item: Item) -> u32 {
        let stock = self.warehouse(warehouse);
        let helpers = stock.people(Job::Helper);
        match item {
            _ if helpers == 0 => 0,
            Item::Good(good) => stock.goods(good).min(stock.people(Job::PackDonkey)),
            Item::Job(Job::Helper) => (helpers - 1) / 2,
            Item::Job(job) => stock.people(job),
        }
    }

    fn start_caravan(&mut self, warehouse: ObjId, goal: Pt, route: Vec<Dir>, item: Item, count: u32) {
        let (home, player) = (self.pos(warehouse), self.node(warehouse).player);
        let lead = Lead { home, goal, route, done: 0 };
        let leader = self.new_trader(Job::Helper, home, player, Part::Leader(lead));
        self.leave_building(warehouse, leader);
        let (job, good) = match item {
            Item::Good(good) => (Job::PackDonkey, Some(good)),
            Item::Job(job) => (job, None),
        };
        let mut last = leader;
        for _ in 0..count {
            let next = self.new_trader(job, home, player, Part::Follower { good, steps: VecDeque::new() });
            if self.warehouse_mut(warehouse).take_armor(job) {
                self.fig_mut(next).armored = true;
                if let Some(rank) = job.rank() {
                    self.player_mut(player).stock.armored[rank] -= 1;
                }
            }
            if let Some(trader) = self.trader_mut(last) {
                trader.next = Some(next);
            }
            self.leave_building(warehouse, next);
            last = next;
        }
        let count = count as i32;
        for (job, change) in [(Job::Helper, -1), (job, -count)] {
            self.warehouse_mut(warehouse).real.change_people(job, change);
            self.player_mut(player).change_people(job, change);
        }
        if let Some(good) = good {
            self.warehouse_mut(warehouse).real.change_goods(good, -count);
            self.player_mut(player).change_goods(good, -count);
        }
        self.stop_recruiting_if_needed(warehouse);
    }

    fn new_trader(&mut self, job: Job, pos: Pt, player: u8, part: Part) -> ObjId {
        let role = Role::Trader(Box::new(Trader { next: None, part }));
        let id = self.new_figure(job, pos, player, None, role);
        self.fig_mut(id).phase = Phase::Job;
        id
    }

    /// Somebody who is (still) part of a caravan.
    pub fn trader(&self, id: ObjId) -> Option<&Trader> {
        match self.obj(id).map(|o| &o.kind) {
            Some(Kind::Figure(figure)) => match &figure.role {
                Role::Trader(trader) => Some(trader),
                _ => None,
            },
            _ => None,
        }
    }

    fn trader_mut(&mut self, id: ObjId) -> Option<&mut Trader> {
        match self.objects.get_mut(id).map(|o| &mut o.kind) {
            Some(Kind::Figure(figure)) => match &mut figure.role {
                Role::Trader(trader) => Some(trader),
                _ => None,
            },
            _ => None,
        }
    }

    /// What a donkey of a caravan carries.
    pub fn trader_load(&self, id: ObjId) -> Option<Good> {
        match self.trader(id)?.part {
            Part::Follower { good, .. } => good,
            Part::Leader(_) => None,
        }
    }

    // The way

    fn trade_node(&self, p: Pt, player: u8) -> bool {
        let owner = self.world.owner(p);
        self.person_node(p) && (owner == 0 || self.is_ally(player, owner - 1))
    }

    /// From flag to flag, across the land of allies and of nobody.
    fn trade_route(&mut self, player: u8, from: Pt, to: Pt) -> Option<Vec<Dir>> {
        if !self.trade_node(to, player) {
            return None;
        }
        let mut finder = std::mem::take(&mut self.finder.free);
        let node_ok = |p| self.trade_node(p, player);
        let step_ok = |p, dir| self.person_step(p, dir);
        let way = finder.find(self, from, to, FAR, Dir::W, node_ok, step_ok);
        self.finder.free = finder;
        way
    }

    /// Can the rest of the way still be walked?
    fn trade_route_ok(&self, player: u8, mut p: Pt, rest: &[Dir]) -> bool {
        for (i, &dir) in rest.iter().enumerate() {
            if !self.person_step(p, dir) {
                return false;
            }
            p = self.world.next(p, dir);
            if i + 1 < rest.len() && !self.trade_node(p, player) {
                return false;
            }
        }
        true
    }

    /// The leader's next step. From the flag at the goal it goes into the house.
    fn next_trade_step(&mut self, id: ObjId, mut lead: Lead) -> Option<Dir> {
        let (pos, player) = (self.pos(id), self.fig(id).player);
        let flag = self.world.next(lead.goal, Dir::SE);
        if pos == flag {
            return Some(Dir::NW);
        }
        let rest = &lead.route[lead.done.min(lead.route.len())..];
        if rest.is_empty() {
            return None;
        }
        if !self.trade_route_ok(player, pos, rest) {
            lead.route = self.trade_route(player, pos, flag)?;
            lead.done = 0;
        }
        let dir = *lead.route.get(lead.done)?;
        lead.done += 1;
        if let Some(Trader { part: Part::Leader(old), .. }) = self.trader_mut(id) {
            *old = lead;
        }
        Some(dir)
    }

    // Walking

    pub(crate) fn trader_walked(&mut self, id: ObjId) {
        match self.trader(id).map(|t| t.part.clone()) {
            Some(Part::Leader(lead)) => self.leader_walked(id, lead),
            Some(Part::Follower { .. }) => self.follower_walked(id),
            None => {}
        }
    }

    fn leader_walked(&mut self, id: ObjId, mut lead: Lead) {
        loop {
            match self.warehouse_at(lead.goal) {
                Some(warehouse) if self.pos(id) == lead.goal => {
                    self.caravan_arrives(id, warehouse);
                    return;
                }
                Some(_) => {
                    if let Some(dir) = self.next_trade_step(id, lead.clone()) {
                        self.start_walking(id, dir);
                        self.tell_follower(id, Some(dir));
                        return;
                    }
                }
                None => {}
            }
            match self.way_home(id, &lead) {
                Some(home) => lead = home,
                None => {
                    self.end_caravan(id);
                    return;
                }
            }
        }
    }

    /// The caravan turns back, if it has not done that already.
    fn way_home(&mut self, id: ObjId, lead: &Lead) -> Option<Lead> {
        if lead.goal == lead.home {
            return None;
        }
        self.warehouse_at(lead.home)?;
        let flag = self.world.next(lead.home, Dir::SE);
        let route = self.trade_route(self.fig(id).player, self.pos(id), flag)?;
        let new = Lead { goal: lead.home, home: lead.home, route, done: 0 };
        if let Some(trader) = self.trader_mut(id) {
            trader.part = Part::Leader(new.clone());
        }
        Some(new)
    }

    fn tell_follower(&mut self, id: ObjId, step: Option<Dir>) {
        let Some(next) = self.trader(id).and_then(|t| t.next) else { return };
        // He may have left the caravan.
        if let Some(Trader { part: Part::Follower { steps, .. }, .. }) = self.trader_mut(next) {
            steps.push_back(step);
        }
    }

    fn follower_walked(&mut self, id: ObjId) {
        let Some(Trader { part: Part::Follower { good, steps }, .. }) = self.trader_mut(id) else { return };
        let (good, step) = (*good, steps.pop_front());
        let Some(step) = step else {
            self.end_caravan(id);
            return;
        };
        self.tell_follower(id, step);
        if let Some(dir) = step {
            self.start_walking(id, dir);
            return;
        }
        let Some(warehouse) = self.warehouse_at(self.pos(id)) else {
            self.end_caravan(id);
            return;
        };
        if let Some(good) = good {
            self.add_to_stock(warehouse, &[(good, 1)], &[]);
        }
        self.trader_taken_in(id, warehouse);
    }

    /// The leader is in the warehouse, the others follow.
    fn caravan_arrives(&mut self, id: ObjId, warehouse: ObjId) {
        let mut count = 0;
        let mut item = None;
        let mut next = self.trader(id).and_then(|t| t.next);
        while let Some(trader) = next.and_then(|n| self.trader(n)) {
            count += 1;
            let first = next.map(|n| self.trader_load(n).map_or(Item::Job(self.fig(n).job), Item::Good));
            item = item.or(first);
            next = trader.next;
        }
        if let Some(item) = item {
            let message = Message::Caravan { from: self.fig(id).player, item, count };
            self.message(self.node(warehouse).player, message, Some(self.pos(warehouse)));
        }
        self.tell_follower(id, None);
        self.trader_taken_in(id, warehouse);
    }

    /// He belongs to the owner of the warehouse from now on.
    fn trader_taken_in(&mut self, id: ObjId, warehouse: ObjId) {
        let (job, armored) = (self.fig(id).job, self.fig(id).armored);
        let owner = self.node(warehouse).player;
        self.counts_again(owner, job, armored);
        self.fig_mut(id).role = Role::Passive;
        self.world.remove_figure(self.pos(id), id);
        self.warehouse_takes_figure(warehouse, id, true);
    }

    fn counts_again(&mut self, player: u8, job: Job, armored: bool) {
        let own = self.player_mut(player);
        own.change_people(job, 1);
        if let Some(rank) = job.rank().filter(|_| armored) {
            own.stock.armored[rank] += 1;
        }
    }

    /// He and everybody behind him has lost the way. Nobody counted them any more.
    fn end_caravan(&mut self, id: ObjId) {
        let mut next = self.trader_mut(id).and_then(|t| t.next.take());
        while let Some(trader) = next.and_then(|n| self.trader_mut(n)) {
            if let Part::Follower { steps, .. } = &mut trader.part {
                // He notices it after the step he is making.
                steps.clear();
            }
            next = trader.next.take();
        }
        let pos = self.pos(id);
        self.remove_figure(id);
        if self.object_at(pos).is_none() {
            self.leave_skeleton(pos);
        }
    }

    /// His warehouse burns down before he is out of the door. He is one of his player's
    /// people again; a ware is lost.
    pub(crate) fn trader_abrogate(&mut self, id: ObjId) {
        let figure = self.fig(id);
        let (player, job, armored) = (figure.player, figure.job, figure.armored);
        self.counts_again(player, job, armored);
        self.fig_mut(id).role = Role::Passive;
    }
}
