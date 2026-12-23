// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Harbours: a warehouse that holds land, and besides that
//!
//! * a waiting room for goods and people whose way goes on by ship,
//! * the place where expeditions and explorations are prepared.
//!
//! Whatever needs a ship calls one; when it lies at the harbour `State::ship_arrived`
//! decides what it does. Ships are in [`ships`](crate::ships), the seas and distances
//! between harbour places in [`seas`](crate::seas).
//!
//! Goods and people who wait are in the `visual` stock of the warehouse, and so are the
//! scouts of an exploration. Boards, stones and builder of an expedition are not.

use super::Site;
use super::warehouse::count_figure;
use crate::State;
use crate::arena::ObjId;
use crate::commands::{Command, Refused, ShipOrder};
use crate::data::{BuildingType, Good, Job, Quality};
use crate::event::Timer;
use crate::figures::Phase;
use crate::geometry::{Dir, Pt};
use crate::notes::Note;
use crate::numbers::Numbers;
use crate::object::Kind;
use crate::ships::ShipState;
use crate::territory::Reason;
use crate::wares::{Next, WareState};
use serde::{Deserialize, Serialize};

/// Event number: look again for boards and stones.
const ORDER: u32 = 10;
const ORDER_WAIT: u32 = 210;
/// Costs of a voyage for the path finder: steps count twice, because the ship has to come
/// first, and something for loading and unloading.
const PER_STEP: u32 = 2;
const PER_VOYAGE: u32 = 10;
/// An expedition keeps this far away from the land of others.
const STRANGERS_RADIUS: u32 = 4;

/// What has been collected for an expedition.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Expedition {
    pub boards: u32,
    pub stones: u32,
    pub builder: bool,
}

/// Boards and stones an expedition takes with it.
fn cost(numbers: &Numbers) -> (u32, u32) {
    let house = numbers.house(BuildingType::HarborBuilding);
    (house.boards.into(), house.stones.into())
}

impl Expedition {
    pub fn is_ready(&self, numbers: &Numbers) -> bool {
        self.builder && (self.boards, self.stones) == cost(numbers)
    }

    /// The pile a good belongs to, and how high it gets.
    fn pile(&mut self, good: Good, (boards, stones): (u32, u32)) -> Option<(&mut u32, u32)> {
        match good {
            Good::Boards => Some((&mut self.boards, boards)),
            Good::Stones => Some((&mut self.stones, stones)),
            _ => None,
        }
    }
}

/// What a harbour has besides a warehouse.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Harbor {
    /// The expedition that is being prepared.
    pub expedition: Option<Expedition>,
    /// The same for an exploration: how many scouts are ready.
    pub exploration: Option<u32>,
    order: Option<Timer>,
    /// Goods that wait for a ship; the harbour they go to is in the ware.
    pub wares: Vec<ObjId>,
    /// People who wait, with the harbour they go to.
    pub people: Vec<(ObjId, Pt)>,
    /// Soldiers for an attack, with the harbour place where they land.
    pub soldiers: Vec<(ObjId, Pt)>,
    /// Built on land of its player instead of from the sea: it holds none itself.
    pub(crate) landless: bool,
}

impl State {
    pub fn is_harbor(&self, id: ObjId) -> bool {
        self.is_warehouse(id) && self.building(id).typ == BuildingType::HarborBuilding
    }

    #[track_caller]
    pub fn harbor(&self, id: ObjId) -> &Harbor {
        &self.warehouse(id).harbor
    }

    #[track_caller]
    pub(crate) fn harbor_mut(&mut self, id: ObjId) -> &mut Harbor {
        &mut self.warehouse_mut(id).harbor
    }

    /// The harbour place it stands on.
    pub fn harbor_place(&self, harbor: ObjId) -> Option<usize> {
        self.world.seas.harbor_at(self.world.index(self.pos(harbor)))
    }

    /// Harbours of the same player that ships sail to from here, with the length of the way
    /// for the path finder ([`RoadFinder`](crate::path::road::RoadFinder)).
    pub(crate) fn ship_connections(&self, harbor: ObjId) -> Vec<(ObjId, u32)> {
        let own = &self.player(self.node(harbor).player).harbors;
        // Not while it is being destroyed.
        if !own.contains(&harbor) {
            return Vec::new();
        }
        let Some(from) = self.harbor_place(harbor) else { return Vec::new() };
        let seas = self.world.size().neighbours(self.pos(harbor)).map(|n| self.world.sea_from_coast(n));
        let mut connections = Vec::new();
        for &other in own.iter().filter(|&&h| h != harbor) {
            let Some(to) = self.harbor_place(other) else { continue };
            let sea = seas.into_iter().find(|&sea| self.world.seas.lies_at(to, sea));
            if let Some(distance) = sea.and_then(|sea| self.world.seas.distance(from, to, sea)) {
                connections.push((other, PER_STEP * distance + PER_VOYAGE));
            }
        }
        connections
    }

    // Orders of the player

    /// Expeditions, ships and trade.
    pub(crate) fn sea_command(&mut self, player: u8, command: &Command) -> Result<(), Refused> {
        match *command {
            Command::Expedition { harbor, start } => {
                let harbor = self.own_harbor(player, harbor)?;
                match (start, self.harbor(harbor).expedition.is_some()) {
                    (true, true) => return Err(Refused::Exists),
                    (true, false) => self.start_expedition(harbor),
                    (false, true) => self.stop_expedition(harbor),
                    (false, false) => return Err(Refused::NothingThere),
                }
                Ok(())
            }
            Command::Exploration { harbor, start } => {
                let harbor = self.own_harbor(player, harbor)?;
                match (start, self.harbor(harbor).exploration.is_some()) {
                    (true, true) => return Err(Refused::Exists),
                    (true, false) => self.start_exploration(harbor),
                    (false, true) => self.stop_exploration(harbor),
                    (false, false) => return Err(Refused::NothingThere),
                }
                Ok(())
            }
            Command::Ship { ship, order } => {
                let ship = *self.player(player).ships.get(ship as usize).ok_or(Refused::NothingThere)?;
                if self.ship(ship).state != ShipState::ExpeditionWaiting {
                    return Err(Refused::NothingThere);
                }
                match order {
                    ShipOrder::Settle if self.expedition_settles(ship) => Ok(()),
                    ShipOrder::Settle => Err(Refused::Place),
                    ShipOrder::Cancel => {
                        self.cancel_expedition(ship);
                        Ok(())
                    }
                    ShipOrder::Sail(dir) if self.expedition_sails(ship, dir) => Ok(()),
                    ShipOrder::Sail(_) => Err(Refused::Route),
                }
            }
            Command::Trade { to, item, count } => self.trade(player, to, item, count),
            _ => Err(Refused::NothingThere),
        }
    }

    fn own_harbor(&self, player: u8, at: Pt) -> Result<ObjId, Refused> {
        let id = self.own_building(player, at)?;
        if self.is_harbor(id) { Ok(id) } else { Err(Refused::NothingThere) }
    }

    // It comes and goes

    /// A harbour has been finished or founded.
    pub(crate) fn harbor_built(&mut self, harbor: ObjId) {
        let Some(place) = self.harbor_place(harbor) else { return };
        for ship in self.player(self.node(harbor).player).ships.clone() {
            self.ship_sees_new_harbor(ship, place);
        }
    }

    /// It is off its player's lists: ships need another goal.
    pub(crate) fn harbor_gone(&mut self, harbor: ObjId) {
        let Some(place) = self.harbor_place(harbor) else { return };
        for ship in self.player(self.node(harbor).player).ships.clone() {
            self.ship_loses_harbor(ship, harbor, place);
        }
    }

    /// The building is destroyed. Comes before the rest of the warehouse, so that builder and
    /// scouts get out with the other people.
    pub(super) fn end_harbor(&mut self, harbor: ObjId) {
        let player = self.node(harbor).player;
        let data = self.harbor_mut(harbor);
        let mut timer = data.order.take();
        // From now on nothing is ordered for them any more.
        let (expedition, exploration) = (data.expedition.take(), data.exploration.take());
        self.events.remove(&mut timer);
        if let Some(expedition) = expedition {
            self.player_mut(player).change_goods(Good::Boards, -(expedition.boards as i32));
            self.player_mut(player).change_goods(Good::Stones, -(expedition.stones as i32));
            if expedition.builder {
                self.warehouse_mut(harbor).change_people(Job::Builder, 1);
            }
        }
        if let Some(scouts) = exploration {
            self.warehouse_mut(harbor).real.change_people(Job::Scout, scouts as i32);
        }
        self.job_not_wanted(player, harbor, true);
        for ware in std::mem::take(&mut self.harbor_mut(harbor).wares) {
            self.lose_ware(ware, player);
            self.destroy(ware);
        }
        let pos = self.pos(harbor);
        let people = std::mem::take(&mut self.harbor_mut(harbor).people);
        let soldiers = std::mem::take(&mut self.harbor_mut(harbor).soldiers);
        for (figure, _) in people {
            self.world.add_figure(pos, figure);
            self.abrogate(figure);
            self.leaves_burning_harbor(figure);
        }
        for (soldier, _) in soldiers {
            self.world.add_figure(pos, soldier);
            self.soldier_gives_up(soldier);
            self.leaves_burning_harbor(soldier);
        }
    }

    fn leaves_burning_harbor(&mut self, figure: ObjId) {
        self.start_wandering(figure, None);
        let dir = Dir::from_index(self.rng.rand(6));
        self.start_walking(figure, dir);
    }

    /// Events of a harbour with other numbers than those of a warehouse.
    pub(super) fn harbor_event(&mut self, harbor: ObjId, event: u32) {
        debug_assert_eq!(event, ORDER);
        self.harbor_mut(harbor).order = None;
        self.order_for_expedition(harbor);
    }

    // Expeditions

    pub(crate) fn start_expedition(&mut self, harbor: ObjId) {
        let player = self.node(harbor).player;
        let (boards, stones) = cost(&self.numbers);
        let warehouse = self.warehouse(harbor);
        let mut expedition = Expedition {
            boards: boards.min(warehouse.goods(Good::Boards)),
            stones: stones.min(warehouse.goods(Good::Stones)),
            builder: true,
        };
        if warehouse.people(Job::Builder) > 0 {
            self.warehouse_mut(harbor).change_people(Job::Builder, -1);
        } else {
            let elsewhere = self.player(player).warehouses.iter().any(|&w| self.warehouse(w).people(Job::Builder) > 0);
            if !elsewhere && warehouse.goods(Good::Hammer) > 0 && warehouse.people(Job::Helper) > 1 {
                // A helper learns the job.
                self.warehouse_mut(harbor).change_goods(Good::Hammer, -1);
                self.warehouse_mut(harbor).change_people(Job::Helper, -1);
                let own = self.player_mut(player);
                own.change_goods(Good::Hammer, -1);
                own.change_people(Job::Helper, -1);
                own.change_people(Job::Builder, 1);
            } else {
                expedition.builder = false;
            }
        }
        let warehouse = self.warehouse_mut(harbor);
        warehouse.change_goods(Good::Boards, -(expedition.boards as i32));
        warehouse.change_goods(Good::Stones, -(expedition.stones as i32));
        warehouse.harbor.expedition = Some(expedition);
        if !expedition.builder {
            self.want_worker(player, Job::Builder, harbor);
        }
        self.order_for_expedition(harbor);
        self.call_ship_for_expedition(harbor);
    }

    pub(crate) fn stop_expedition(&mut self, harbor: ObjId) {
        let player = self.node(harbor).player;
        let Some(expedition) = self.harbor_mut(harbor).expedition.take() else { return };
        let warehouse = self.warehouse_mut(harbor);
        warehouse.change_goods(Good::Boards, expedition.boards as i32);
        warehouse.change_goods(Good::Stones, expedition.stones as i32);
        if expedition.builder {
            warehouse.change_people(Job::Builder, 1);
            self.find_people_for_jobs(player, Some(Job::Builder));
        } else {
            self.one_job_not_wanted(player, Job::Builder, harbor);
        }
    }

    pub(crate) fn start_exploration(&mut self, harbor: ObjId) {
        let player = self.node(harbor).player;
        let wanted = self.exploration_scouts();
        self.harbor_mut(harbor).exploration = Some(0);
        let stock = self.warehouse(harbor).people(Job::Scout);
        if stock < wanted {
            let mut missing = wanted - stock;
            // The harbour counts itself once more, as in Return to the Roots.
            for &warehouse in &self.player(player).warehouses {
                missing = missing.saturating_sub(self.warehouse(warehouse).people(Job::Scout));
            }
            while missing > 0 && self.recruit_worker(harbor, Job::Scout) {
                missing -= 1;
            }
            for _ in self.warehouse(harbor).people(Job::Scout)..wanted {
                self.want_worker(player, Job::Scout, harbor);
            }
        }
        let scouts = self.warehouse(harbor).people(Job::Scout).min(wanted);
        self.warehouse_mut(harbor).real.change_people(Job::Scout, -(scouts as i32));
        self.harbor_mut(harbor).exploration = Some(scouts);
        self.call_ship_for_exploration(harbor);
    }

    pub(crate) fn stop_exploration(&mut self, harbor: ObjId) {
        let player = self.node(harbor).player;
        let Some(scouts) = self.harbor_mut(harbor).exploration.take() else { return };
        for _ in scouts..self.exploration_scouts() {
            self.one_job_not_wanted(player, Job::Scout, harbor);
        }
        if scouts > 0 {
            self.warehouse_mut(harbor).real.change_people(Job::Scout, scouts as i32);
            self.find_people_for_jobs(player, Some(Job::Scout));
        }
    }

    /// How many of a good are on their way to the harbour.
    fn coming(&self, harbor: ObjId, good: Good) -> u32 {
        self.warehouse(harbor).coming_wares.iter().filter(|&&w| self.ware(w).good == good).count() as u32
    }

    /// Orders what the expedition still needs, and looks again later.
    fn order_for_expedition(&mut self, harbor: ObjId) {
        if self.harbor(harbor).expedition.is_none() {
            return;
        }
        let player = self.node(harbor).player;
        let coming = [Good::Boards, Good::Stones].map(|good| (good, self.coming(harbor, good)));
        let cost = cost(&self.numbers);
        for (good, coming) in coming {
            let Some(expedition) = &mut self.harbor_mut(harbor).expedition else { return };
            let Some((there, needed)) = expedition.pile(good, cost) else { continue };
            for _ in *there + coming..needed {
                if self.order_ware(player, good, harbor).is_none() {
                    break;
                }
            }
        }
        if self.harbor(harbor).order.is_none() {
            self.harbor_mut(harbor).order = Some(self.events.add(harbor, ORDER_WAIT, ORDER));
        }
    }

    fn expedition_ready(&self, harbor: ObjId) -> bool {
        self.harbor(harbor).expedition.is_some_and(|e| e.is_ready(&self.numbers))
    }

    fn exploration_ready(&self, harbor: ObjId) -> bool {
        self.harbor(harbor).exploration.is_some_and(|scouts| scouts >= self.exploration_scouts())
    }

    fn call_ship_for_expedition(&mut self, harbor: ObjId) {
        if self.expedition_ready(harbor) {
            self.order_ships(harbor);
        }
    }

    fn call_ship_for_exploration(&mut self, harbor: ObjId) {
        if self.exploration_ready(harbor) {
            self.order_ships(harbor);
        }
    }

    /// Goods an expedition still needs, see [`State::distribution_points`].
    pub(super) fn harbor_distribution_points(&self, harbor: ObjId, good: Good) -> u32 {
        const BASE: u32 = 10_000;
        const PER_WARE: u32 = 30;
        let Some(mut expedition) = self.harbor(harbor).expedition else { return 0 };
        let Some((there, needed)) = expedition.pile(good, cost(&self.numbers)) else { return 0 };
        let known = *there + self.coming(harbor, good);
        // The more is there, the sooner the expedition can start.
        if known >= needed { 0 } else { BASE + known * PER_WARE }
    }

    /// A ware for the harbour is lost. It is still on the list of coming goods, so what
    /// replaces it is ordered with the next [`ORDER`] event.
    pub(super) fn harbor_loses_ware(&mut self, harbor: ObjId, ware: ObjId) {
        if matches!(self.ware(ware).good, Good::Boards | Good::Stones) {
            self.order_for_expedition(harbor);
        }
    }

    /// Somebody who was coming goes elsewhere: the preparations may need another one.
    pub(crate) fn harbor_loses_figure(&mut self, harbor: ObjId, job: Job) {
        let player = self.node(harbor).player;
        let list = &self.warehouse(harbor).coming_people;
        let coming = list.iter().filter(|&&f| self.fig(f).job == job).count() as u32;
        let data = self.harbor(harbor);
        let wanted = match job {
            Job::Builder => data.expedition.is_some_and(|e| !e.builder) && coming == 0,
            Job::Scout => data.exploration.is_some_and(|scouts| scouts + coming < self.exploration_scouts()),
            _ => false,
        };
        if wanted {
            self.want_worker(player, job, harbor);
        }
    }

    /// Somebody comes in who is needed for an expedition or exploration. Returns whether he
    /// joins it instead of the stock.
    pub(super) fn harbor_takes_figure(&mut self, harbor: ObjId, figure: ObjId, visual: bool) -> bool {
        let job = self.fig(figure).job;
        let ready = self.exploration_ready(harbor);
        let data = self.harbor_mut(harbor);
        match (job, &mut data.expedition, &mut data.exploration) {
            (Job::Builder, Some(expedition), _) if !expedition.builder => {
                expedition.builder = true;
                if !visual {
                    // He has been waiting inside and was counted.
                    self.warehouse_mut(harbor).visual.change_people(job, -1);
                }
            }
            (Job::Scout, _, Some(scouts)) if !ready => {
                *scouts += 1;
                if visual {
                    self.warehouse_mut(harbor).visual.change_people(job, 1);
                }
            }
            _ => return false,
        }
        self.warehouse_mut(harbor).coming_people.retain(|&f| f != figure);
        self.events.kill.push_back(figure);
        if job == Job::Builder {
            self.call_ship_for_expedition(harbor);
        } else {
            self.call_ship_for_exploration(harbor);
        }
        true
    }

    /// A ware has been carried or shipped in. Goes on with it if it has another goal or the
    /// expedition needs it. Returns whether it is taken care of.
    pub(super) fn harbor_gets_ware(&mut self, harbor: ObjId, ware: ObjId) -> bool {
        let elsewhere = |s: &Self| s.ware(ware).goal.is_some_and(|goal| goal != harbor);
        // A ware that is still being carried may get a new goal in the first round, but its
        // way only in the second.
        for _ in 0..2 {
            if !elsewhere(self) {
                break;
            }
            self.recalc_ware_route(ware);
            match self.ware(ware).next {
                Next::Ship => {
                    self.ware_waits_for_ship(harbor, ware);
                    return true;
                }
                Next::Road(_) if elsewhere(self) => {
                    self.add_waiting_ware(harbor, ware);
                    return true;
                }
                _ => {}
            }
        }
        if elsewhere(self) {
            self.tell_goal_about_loss(ware);
        }
        let good = self.ware(ware).good;
        let cost = cost(&self.numbers);
        let Some(expedition) = &mut self.harbor_mut(harbor).expedition else { return false };
        match expedition.pile(good, cost) {
            Some((there, needed)) if *there < needed => *there += 1,
            _ => return false,
        }
        self.warehouse_mut(harbor).coming_wares.retain(|&w| w != ware);
        let player = self.node(harbor).player;
        self.remove_ware_of(player, ware);
        self.destroy(ware);
        self.call_ship_for_expedition(harbor);
        true
    }

    // Waiting for ships

    /// Ships needed for everything that is ready.
    pub(crate) fn ships_needed(&self, harbor: ObjId) -> usize {
        let data = self.harbor(harbor);
        let mut goals: Vec<Pt> = data.people.iter().map(|&(_, goal)| goal).collect();
        goals.extend(data.wares.iter().filter_map(|&w| self.ware(w).next_harbor));
        let mut landings: Vec<Pt> = data.soldiers.iter().map(|&(_, goal)| goal).collect();
        let mut count = usize::from(self.expedition_ready(harbor)) + usize::from(self.exploration_ready(harbor));
        for list in [&mut goals, &mut landings] {
            list.sort_by_key(|p| (p.y, p.x));
            list.dedup();
            count += list.len();
        }
        count
    }

    /// How urgently a harbour needs one more ship when `coming` are on their way.
    pub(crate) fn need_for_ship(&self, harbor: ObjId, mut coming: usize) -> i32 {
        const EXPEDITION: i32 = 100;
        const PER_PIECE: i32 = 5;
        const PER_SOLDIER: i32 = 10;
        let data = self.harbor(harbor);
        let mut points = 0;
        for ready in [self.expedition_ready(harbor), self.exploration_ready(harbor)] {
            if ready && coming == 0 {
                points += EXPEDITION;
            } else if ready {
                coming -= 1;
            }
        }
        let cargo = data.people.len() + data.wares.len();
        if cargo > 0 {
            if coming > 0 {
                coming -= 1;
            } else {
                points += cargo as i32 * PER_PIECE;
            }
        }
        if coming == 0 {
            points += data.soldiers.len() as i32 * PER_SOLDIER;
        }
        points
    }

    /// Calls as many ships as are still missing.
    fn order_ships(&mut self, harbor: ObjId) {
        let needed = self.ships_needed(harbor);
        for _ in self.ships_to(harbor)..needed {
            self.order_ship(harbor);
        }
    }

    /// Counts somebody who comes in or goes out in the `visual` stock.
    fn count_inside(&mut self, harbor: ObjId, figure: ObjId, change: i32) {
        let (job, armored) = (self.fig(figure).job, self.fig(figure).armored);
        count_figure(&mut self.warehouse_mut(harbor).visual, job, armored, change);
    }

    /// Somebody has come by road and goes on by ship. He is off the map already.
    pub(crate) fn figure_waits_for_ship(&mut self, harbor: ObjId, figure: ObjId, next: Option<Pt>) {
        let Some(next) = next else {
            debug_assert!(false, "a voyage without a goal");
            self.abrogate(figure);
            self.fig_mut(figure).goal = None;
            self.warehouse_takes_figure(harbor, figure, true);
            return;
        };
        self.count_inside(harbor, figure, 1);
        self.harbor_mut(harbor).people.push((figure, next));
        self.order_ships(harbor);
    }

    pub(crate) fn soldier_joins_ship_queue(&mut self, harbor: ObjId, soldier: ObjId, goal: Pt) {
        self.count_inside(harbor, soldier, 1);
        self.harbor_mut(harbor).soldiers.push((soldier, goal));
        self.order_ships(harbor);
    }

    fn ware_waits_for_ship(&mut self, harbor: ObjId, ware: ObjId) {
        let data = self.ware_mut(ware);
        data.state = WareState::WaitingForShip;
        data.location = Some(harbor);
        let good = data.good;
        self.warehouse_mut(harbor).visual.change_goods(good, 1);
        self.harbor_mut(harbor).wares.push(ware);
        self.order_ships(harbor);
    }

    /// An ordered ware whose way begins with a ship does not go out of the door. Returns
    /// whether it was taken over.
    pub(super) fn harbor_uses_ware(&mut self, harbor: ObjId, ware: ObjId, goal: ObjId) -> bool {
        if goal == harbor || !self.is_harbor(harbor) {
            return false;
        }
        self.recalc_ware_route(ware);
        let by_ship = self.ware(ware).next == Next::Ship;
        if by_ship {
            self.ware_waits_for_ship(harbor, ware);
        }
        by_ship
    }

    /// The same for people. They do not go through the door, where they would be taken off
    /// the `visual` stock.
    pub(super) fn harbor_uses_figure(&mut self, harbor: ObjId, figure: ObjId, goal: ObjId) -> bool {
        if goal == harbor || !self.is_harbor(harbor) {
            return false;
        }
        let Some(way) = self.path_for_person(harbor, goal, None) else { return false };
        if way.first != Next::Ship {
            return false;
        }
        self.count_inside(harbor, figure, -1);
        self.figure_waits_for_ship(harbor, figure, way.harbor);
        true
    }

    /// Somebody who waits for a ship does not go after all. Returns whether he was there.
    pub(super) fn figure_leaves_ship_queue(&mut self, harbor: ObjId, figure: ObjId) -> bool {
        let queue = &mut self.harbor_mut(harbor).people;
        let before = queue.len();
        queue.retain(|&(f, _)| f != figure);
        queue.len() < before
    }

    /// Roads have changed: is the way over the sea still the right one for those who wait
    /// for a ship?
    pub(crate) fn check_ship_routes(&mut self, harbor: ObjId) {
        for (figure, _) in self.harbor(harbor).people.clone() {
            // What one of them does may have consequences for the others.
            if !self.harbor(harbor).people.iter().any(|&(f, _)| f == figure) {
                continue;
            }
            let goal = self.fig(figure).goal;
            match goal.and_then(|goal| self.path_for_person(harbor, goal, None)) {
                Some(way) if way.first == Next::Ship => {
                    let mut queue = self.harbor_mut(harbor).people.iter_mut();
                    if let (Some(entry), Some(next)) = (queue.find(|(f, _)| *f == figure), way.harbor) {
                        entry.1 = next;
                    }
                }
                Some(_) => {
                    self.figure_leaves_ship_queue(harbor, figure);
                    self.leave_building(harbor, figure);
                }
                None => {
                    self.figure_leaves_ship_queue(harbor, figure);
                    self.abrogate(figure);
                    self.fig_mut(figure).goal = None;
                    self.warehouse_takes_figure(harbor, figure, false);
                }
            }
        }
    }

    /// A ware does not wait for a ship any more, it stays in the harbour or goes by road.
    pub(crate) fn ware_leaves_ship_queue(&mut self, harbor: ObjId, ware: ObjId) {
        if self.object_at(self.pos(harbor)) != Some(harbor) {
            // The harbour is being destroyed, and its goods with it.
            return;
        }
        self.harbor_mut(harbor).wares.retain(|&w| w != ware);
        self.warehouse_mut(harbor).waiting.push_back(ware);
        self.ware_waits_in_warehouse(ware, harbor);
        self.schedule_leaving(harbor);
    }

    /// The goal of a waiting ware is gone: back into the stock with it.
    pub(crate) fn cancel_ware_for_ship(&mut self, harbor: ObjId, ware: ObjId) {
        let good = self.ware(ware).good;
        let warehouse = self.warehouse_mut(harbor);
        warehouse.real.change_goods(good, 1);
        warehouse.harbor.wares.retain(|&w| w != ware);
    }

    // Ships at the harbour

    /// A ship without cargo lies at the harbour and gets the most important job there is. It
    /// may get none.
    pub(crate) fn ship_arrived(&mut self, harbor: ObjId, ship: ObjId) {
        if let Some(&(_, goal)) = self.harbor(harbor).soldiers.first() {
            let mut soldiers = Vec::new();
            for (soldier, to) in std::mem::take(&mut self.harbor_mut(harbor).soldiers) {
                if to == goal {
                    self.count_inside(harbor, soldier, -1);
                    soldiers.push(soldier);
                } else {
                    self.harbor_mut(harbor).soldiers.push((soldier, to));
                }
            }
            self.begin_sea_attack(ship, harbor, goal, soldiers);
            return;
        }
        if self.expedition_ready(harbor) {
            self.harbor_mut(harbor).expedition = None;
            self.begin_expedition(ship, harbor);
            return;
        }
        if self.exploration_ready(harbor) {
            let scouts = self.harbor_mut(harbor).exploration.take().unwrap_or(0);
            self.begin_exploration(ship, harbor);
            self.warehouse_mut(harbor).visual.change_people(Job::Scout, -(scouts as i32));
            return;
        }
        let Some(goal) = self.next_cargo_goal(harbor) else { return };
        let load = self.numbers.ship_load as usize;
        let mut figures = Vec::new();
        for (figure, to) in std::mem::take(&mut self.harbor_mut(harbor).people) {
            if to == goal && figures.len() < load {
                self.fig_mut(figure).on_ship = true;
                self.count_inside(harbor, figure, -1);
                figures.push(figure);
            } else {
                self.harbor_mut(harbor).people.push((figure, to));
            }
        }
        let mut wares = Vec::new();
        for ware in std::mem::take(&mut self.harbor_mut(harbor).wares) {
            if self.ware(ware).next_harbor == Some(goal) && figures.len() + wares.len() < load {
                let data = self.ware_mut(ware);
                data.state = WareState::OnShip;
                data.location = None;
                let good = data.good;
                self.warehouse_mut(harbor).visual.change_goods(good, -1);
                wares.push(ware);
            } else {
                self.harbor_mut(harbor).wares.push(ware);
            }
        }
        self.begin_transport(ship, harbor, goal, figures, wares);
    }

    /// Where the next ship with goods and people goes. Some may not know yet that the
    /// harbour they want to go to is gone.
    fn next_cargo_goal(&self, harbor: ObjId) -> Option<Pt> {
        let player = self.node(harbor).player;
        let stands = |&p: &Pt| {
            self.warehouse_at(p).is_some_and(|h| self.is_harbor(h)) && self.world.owner(p) == player + 1
        };
        let data = self.harbor(harbor);
        let of_wares = data.wares.iter().filter_map(|&w| self.ware(w).next_harbor).find(stands);
        of_wares.or_else(|| data.people.iter().map(|&(_, goal)| goal).find(stands))
    }

    /// A ship has brought goods and people. Those who want to go farther do so.
    pub(crate) fn harbor_takes_cargo(&mut self, harbor: ObjId, figures: Vec<ObjId>, wares: Vec<ObjId>) {
        for figure in figures {
            self.leaves_ship(figure, self.pos(harbor));
            let Some(goal) = self.fig(figure).goal.filter(|&goal| goal != harbor) else {
                self.fig_mut(figure).goal = None;
                self.warehouse_takes_figure(harbor, figure, true);
                continue;
            };
            match self.path_for_person(harbor, goal, None) {
                Some(way) if way.first == Next::Ship => self.figure_waits_for_ship(harbor, figure, way.harbor),
                Some(_) => {
                    self.count_inside(harbor, figure, 1);
                    self.leave_building(harbor, figure);
                }
                None => {
                    self.abrogate(figure);
                    self.fig_mut(figure).goal = None;
                    self.warehouse_takes_figure(harbor, figure, true);
                }
            }
        }
        for ware in wares {
            self.ware_waits_in_warehouse(ware, harbor);
            self.building_gets_ware(harbor, ware);
        }
    }

    /// Somebody is not aboard any more but at `p`; not on the map yet.
    pub(crate) fn leaves_ship(&mut self, figure: ObjId, p: Pt) {
        self.fig_mut(figure).on_ship = false;
        self.get_mut(figure).pos = p;
    }

    // New harbours

    /// Could an expedition of the player found a harbour here?
    pub fn harbor_place_is_free(&self, place: usize, player: u8) -> bool {
        let pos = self.world.seas.harbors[place].pos;
        let flag = self.world.next(pos, Dir::SE);
        let own = |p| self.world.owner(p) == player + 1;
        if !(own(pos) && own(flag)) {
            let mut near = self.world.size().around(pos, STRANGERS_RADIUS);
            if near.any(|p| self.world.owner(p) != 0 && !own(p)) {
                return false;
            }
        }
        self.world.quality[self.world.index(pos)] == Quality::Harbor
    }

    /// An expedition goes ashore: a building site that has everything it needs. Returns
    /// whether the place is free.
    pub(crate) fn found_colony(&mut self, place: usize, player: u8, sea: u16) -> bool {
        if !self.world.seas.lies_at(place, sea) || !self.harbor_place_is_free(place, player) {
            return false;
        }
        let pos = self.world.seas.harbors[place].pos;
        self.destroy_at(pos);
        let house = *self.numbers.house(BuildingType::HarborBuilding);
        let mut site = Site::new(BuildingType::HarborBuilding, player, self.player(player).nation);
        site.boards = house.boards;
        site.stones = house.stones;
        let site = self.place(pos, Kind::Site(Box::new(site)));
        self.connect_building(site, BuildingType::HarborBuilding);
        self.register_site(site);
        let builder = self.new_builder(pos, player, site);
        self.site_mut(site).worker = Some(builder);
        self.world.add_figure(pos, builder);
        let figure = self.fig_mut(builder);
        figure.phase = Phase::Job;
        figure.goal = None;
        self.builder_goal_reached(builder);
        let own = self.player_mut(player);
        own.change_goods(Good::Boards, -i32::from(house.boards));
        own.change_goods(Good::Stones, -i32::from(house.stones));
        self.harbor_sites_from_sea.push(site);
        self.recalc_territory(site, Reason::Built);
        self.update_quality_around(pos);
        self.note(Note::NodeChanged { at: pos });
        self.note(Note::ColonyFounded { player, at: pos });
        true
    }
}
