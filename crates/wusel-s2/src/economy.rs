// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Who gets what: orders for goods and people, and where unwanted goods go.

use crate::State;
use crate::arena::ObjId;
use crate::data::{BuildingType, Good, Job, MILITARY_SCALE};
use crate::geometry::Dir;
use crate::notes::{Message, Note};
use crate::object::Kind;
use crate::path::road::RoadFinder;
use crate::path::{FAR, Traveller};
use crate::player::JobWanted;
use crate::roads::RoadKind;
use crate::settings::CatapultLimit;
use crate::wares::{Next, WareState};

/// Points per percent of the distribution (0 to 10), and the bonus of the kind of building
/// whose turn it is.
const POINTS_PER_PERCENT: u32 = 30;
const POINTS_FOR_TURN: u32 = 300;

/// What a player needs to get boards.
pub(crate) const MAKES_BOARDS: [BuildingType; 2] = [BuildingType::Woodcutter, BuildingType::Sawmill];
/// What buildings are made of.
pub(crate) const MATERIAL: [Good; 2] = [Good::Boards, Good::Stones];

impl State {
    /// The nearest warehouse that meets a condition, with the length of the way.
    /// `to_warehouse` is the direction of travel; goods (`goods`) may use boats and avoid
    /// busy roads.
    pub(crate) fn find_warehouse(
        &mut self,
        player: u8,
        place: ObjId,
        fits: impl Fn(&Self, ObjId) -> bool,
        to_warehouse: bool,
        goods: bool,
        without: Option<ObjId>,
    ) -> Option<(ObjId, u32)> {
        let mut finder = std::mem::take(&mut self.finder.road);
        let found = self.nearest_warehouse(&mut finder, player, place, fits, to_warehouse, goods, without);
        self.finder.road = finder;
        found
    }

    /// The same for somebody who only looks at the state. `place` is a flag or a building.
    #[allow(clippy::too_many_arguments)]
    pub fn nearest_warehouse(
        &self,
        finder: &mut RoadFinder,
        player: u8,
        place: ObjId,
        fits: impl Fn(&Self, ObjId) -> bool,
        to_warehouse: bool,
        goods: bool,
        without: Option<ObjId>,
    ) -> Option<(ObjId, u32)> {
        let who = if goods { Traveller::Ware } else { Traveller::Person };
        let from = self.pos(place);
        let mut best: Option<(ObjId, u32)> = None;
        for &warehouse in &self.player(player).warehouses {
            if !fits(self, warehouse) {
                continue;
            }
            let pos = self.pos(warehouse);
            if pos == from {
                return Some((warehouse, 0));
            }
            let limit = best.map_or(FAR, |(_, length)| length);
            if self.world.size().distance(from, pos) > limit {
                continue;
            }
            let (a, b) = if to_warehouse { (place, warehouse) } else { (warehouse, place) };
            if let Some(way) = finder.find(self, a, b, who, limit, without)
                && (way.length < limit || best.is_none())
            {
                best = Some((warehouse, way.length));
            }
        }
        best
    }

    // Carriers

    /// Asks the nearest warehouse for a carrier. Without one the road waits.
    pub(crate) fn find_carrier_for_road(&mut self, road: ObjId) {
        let ends = self.road(road).ends;
        let boat = self.road(road).kind == RoadKind::Water;
        let player = self.node(ends[0]).player;
        let fits = |s: &Self, w: ObjId| {
            s.warehouse(w).people(Job::Helper) > 0 && (!boat || s.warehouse(w).goods(Good::Boat) > 0)
        };
        if let Some((warehouse, end)) = self.nearer_warehouse(player, road, fits) {
            self.send_carrier(warehouse, ends[end], road);
        }
    }

    /// Which warehouse is nearer to one of the ends of a road (not using this road), and to
    /// which end?
    fn nearer_warehouse(
        &mut self,
        player: u8,
        road: ObjId,
        fits: impl Fn(&Self, ObjId) -> bool,
    ) -> Option<(ObjId, usize)> {
        let [a, b] = self.road(road).ends;
        let first = self.find_warehouse(player, a, &fits, false, false, Some(road));
        let second = self.find_warehouse(player, b, &fits, false, false, Some(road));
        match (first, second) {
            (Some((warehouse, near)), Some((_, far))) if near < far => Some((warehouse, 0)),
            (_, Some((warehouse, _))) => Some((warehouse, 1)),
            (Some((warehouse, _)), None) => Some((warehouse, 0)),
            (None, None) => None,
        }
    }

    pub(crate) fn order_donkey(&mut self, road: ObjId) -> Option<ObjId> {
        let ends = self.road(road).ends;
        let player = self.node(ends[0]).player;
        let fits = |s: &Self, w: ObjId| s.warehouse(w).people(Job::PackDonkey) > 0;
        let (warehouse, end) = self.nearer_warehouse(player, road, fits)?;
        self.send_donkey(warehouse, road, ends[end])
    }

    /// The busiest road that needs a donkey, and the end a donkey from here goes to.
    pub(crate) fn find_road_for_donkey(&mut self, start: ObjId) -> Option<(ObjId, ObjId)> {
        let player = self.node(start).player;
        let mut best = None;
        let mut best_points = 0;
        for road in self.player(player).roads.clone() {
            if !self.road_needs_donkey(road) {
                continue;
            }
            let ends = self.road(road).ends;
            let ways = ends.map(|e| self.path_for_person(start, e, Some(road)).map(|w| w.length));
            let (goal, length) = match ways {
                [Some(a), Some(b)] if a < b => (ends[0], a),
                [_, Some(b)] => (ends[1], b),
                [Some(a), None] => (ends[0], a),
                [None, None] => continue,
            };
            let busy = self.road(road).carriers[0].map_or(0, |c| self.carrier_productivity(c));
            // A longer way counts for the road here, as in Return to the Roots.
            let points = 10 * busy + length;
            if points > best_points {
                best_points = points;
                best = Some((road, goal));
            }
        }
        best
    }

    pub(crate) fn find_carrier_for_all_roads(&mut self, player: u8) {
        for road in self.player(player).roads.clone() {
            if self.road(road).carriers[0].is_none() {
                self.find_carrier_for_road(road);
            }
        }
    }

    // Roads come and go

    pub(crate) fn add_road(&mut self, player: u8, road: ObjId) {
        self.player_mut(player).roads.push(road);
    }

    pub(crate) fn delete_road(&mut self, player: u8, road: ObjId) {
        self.player_mut(player).roads.retain(|&r| r != road);
    }

    /// A new road may be what somebody was waiting for.
    pub(crate) fn new_road_connection(&mut self, player: u8, road: ObjId) {
        self.add_road(player, road);
        self.find_carrier_for_all_roads(player);
        for road in self.player(player).roads.clone() {
            self.try_get_donkey(road);
        }
        self.find_people_for_jobs(player, None);
        self.find_material_for_sites(player);
        self.find_goals_for_lost_wares(player);
        for building in self.player(player).military.clone() {
            self.regulate_troops(building);
            self.search_coins(building);
        }
    }

    /// Nobody waits for the ware.
    fn ware_is_lost(&self, id: ObjId) -> bool {
        let ware = self.ware(id);
        ware.goal.is_none() && ware.state != WareState::OnShip
    }

    pub(crate) fn find_goals_for_lost_wares(&mut self, player: u8) {
        for ware in self.player(player).wares.clone() {
            if self.exists(ware)
                && self.ware_is_lost(ware)
                && self.route_to_warehouse(ware)
                && self.ware(ware).state == WareState::AtFlag
            {
                self.call_carrier(ware);
            }
        }
    }

    /// Goods look for new ways after a road is gone.
    pub(crate) fn road_destroyed(&mut self, player: u8) {
        let mut i = 0;
        // Goods that are ordered anew meanwhile come to the end of the list and are looked
        // at as well.
        while let Some(&id) = self.player(player).wares.get(i) {
            match self.ware(id).state {
                WareState::AtFlag => self.reroute_at_flag(id),
                WareState::InWarehouse => {
                    if !self.has_route_to_goal(id) {
                        self.tell_goal_about_loss(id);
                        self.cancel_ware(id);
                    }
                }
                WareState::WaitingForShip => self.recalc_ware_route(id),
                WareState::Carried | WareState::OnShip => {}
            }
            if self.player(player).wares.get(i) == Some(&id) {
                i += 1;
            }
        }
        for harbor in self.player(player).harbors.clone() {
            self.check_ship_routes(harbor);
        }
    }

    fn reroute_at_flag(&mut self, id: ObjId) {
        let before = self.ware(id).next;
        self.recalc_ware_route(id);
        let ware = self.ware(id);
        if let (Some(goal), Some(flag)) = (ware.goal, ware.location)
            && ware.next == Next::Road(Dir::NW)
            && self.flag_of(goal) == flag
            && !self.is_warehouse(goal)
        {
            // Right in front of its goal, but nobody carries it in from here: it has to
            // take a turn over another road first.
            let turns = [Dir::NE, Dir::E, Dir::SE, Dir::SW, Dir::W];
            match turns.into_iter().find(|&d| self.node(flag).routes[d as usize].is_some()) {
                Some(dir) => self.ware_mut(id).next = Next::Road(dir),
                None => {
                    self.tell_goal_about_loss(id);
                    self.route_to_warehouse(id);
                }
            }
        }
        let after = self.ware(id).next;
        if after != before {
            self.remove_job_in_direction(id, before);
            if after != Next::None {
                self.call_carrier(id);
            }
        }
    }

    // People

    /// Asks for somebody to work at a place; if there is nobody, the place goes on the list.
    pub(crate) fn want_worker(&mut self, player: u8, job: Job, place: ObjId) {
        if !self.find_person_for_job(player, job, place) {
            self.player_mut(player).jobs_wanted.push(JobWanted { job, place });
        }
    }

    pub(crate) fn job_not_wanted(&mut self, player: u8, place: ObjId, all: bool) {
        let list = &mut self.player_mut(player).jobs_wanted;
        if all {
            list.retain(|j| j.place != place);
        } else if let Some(i) = list.iter().position(|j| j.place == place) {
            list.remove(i);
        }
    }

    /// One order for exactly this job at this place less.
    pub(crate) fn one_job_not_wanted(&mut self, player: u8, job: Job, place: ObjId) {
        let list = &mut self.player_mut(player).jobs_wanted;
        if let Some(i) = list.iter().position(|j| j.place == place && j.job == job) {
            list.remove(i);
        }
    }

    fn find_person_for_job(&mut self, player: u8, job: Job, place: ObjId) -> bool {
        if matches!(self.get(place).kind, Kind::Building(_) | Kind::Site(_)) && !self.is_connected(place) {
            return false;
        }
        if !self.builds_now(player, job, place) {
            return false;
        }
        let fits = |s: &Self, w: ObjId| s.warehouse(w).has_or_recruits(job);
        match self.find_warehouse(player, place, fits, false, false, None) {
            Some((warehouse, _)) => {
                self.send_worker(warehouse, job, place, true);
                true
            }
            None => false,
        }
    }

    /// Tries to fill the open jobs, of one kind or all.
    pub(crate) fn find_people_for_jobs(&mut self, player: u8, only: Option<Job>) {
        let mut i = 0;
        while let Some(&JobWanted { job, place }) = self.player(player).jobs_wanted.get(i) {
            if only.is_none_or(|j| j == job) && self.find_person_for_job(player, job, place) {
                self.player_mut(player).jobs_wanted.remove(i);
            } else {
                i += 1;
            }
        }
    }

    // Goods for buildings

    pub(crate) fn find_material_for_sites(&mut self, player: u8) {
        for site in self.player(player).sites.clone() {
            self.order_material(site);
        }
    }

    /// In an emergency boards and stones only go where they help.
    fn allowed_in_emergency(&self, good: Good, goal: ObjId) -> bool {
        let player = self.node(goal).player;
        if self.as_first_original(player) {
            return self.helps_out(player, good, goal);
        }
        !MATERIAL.contains(&good) || MAKES_BOARDS.contains(&self.building_type(goal))
    }

    /// Orders a good from the nearest warehouse, or redirects one that lies about without a
    /// goal.
    pub(crate) fn order_ware(&mut self, player: u8, good: Good, goal: ObjId) -> Option<ObjId> {
        let fits = |s: &Self, w: ObjId| s.warehouse(w).goods(good) > s.put_aside(w, good);
        if let Some((warehouse, _)) = self.find_warehouse(player, goal, fits, false, true, None) {
            if self.saves_material(player) && !self.allowed_in_emergency(good, goal) {
                return None;
            }
            return self.send_ware(warehouse, good, goal);
        }
        let mut best = None;
        let mut best_length = FAR;
        for ware in self.player(player).wares.clone() {
            if !self.ware_is_lost(ware) || self.ware(ware).good != good {
                continue;
            }
            if let Some(length) = self.distance_for_lost_ware(ware, goal)
                && length < best_length
            {
                best_length = length;
                best = Some(ware);
            }
        }
        if let Some(ware) = best {
            self.redirect_lost_ware(ware, goal);
        }
        best
    }

    /// Where a new ware goes: the building that needs it most, or a warehouse.
    pub(crate) fn find_client_for_ware(&mut self, ware: ObjId) -> Option<ObjId> {
        let (good, location) = (self.ware(ware).good, self.ware(ware).location?);
        let player = self.node(location).player;
        if matches!(good, Good::Coins | Good::Armor) {
            return self.find_military_client(player, ware, location, good == Good::Coins);
        }
        // Food is shared out by one setting.
        let kind = if matches!(good, Good::Bread | Good::Meat) { Good::Fish } else { good };
        let from = self.pos(location);
        let own = self.player(player);
        let distribution = &own.distribution[kind];
        let turn = distribution.goals.get(distribution.turn as usize).copied();
        let goals = distribution.goals.len() as u32;

        // (points less half the straight distance, points, building)
        let mut clients: Vec<(u32, u32, ObjId)> = Vec::new();
        let mut add = |id: ObjId, points: u32| {
            let distance = self.world.size().distance(from, self.pos(id)) / 2;
            clients.push((points.saturating_sub(distance), points, id));
        };
        if matches!(good, Good::Stones | Good::Boards) {
            for &harbor in &own.harbors {
                // Expeditions.
                let points = self.distribution_points(harbor, good);
                if points > 0 {
                    add(harbor, points + 10 * POINTS_PER_PERCENT);
                }
            }
        }
        let first_saves = own.emergency && self.as_first_original(player);
        for &typ in &distribution.clients {
            let sites = typ == BuildingType::Headquarters;
            for &id in if sites { &own.sites } else { &own.usual[typ] } {
                if !self.is_connected(id) || (first_saves && !self.helps_out(player, good, id)) {
                    continue;
                }
                let mut points = self.distribution_points(id, good);
                if points == 0 {
                    continue;
                }
                if sites {
                    points += u32::from(distribution.percent[typ]) * POINTS_PER_PERCENT;
                } else if turn == Some(typ) {
                    points += POINTS_FOR_TURN;
                } else if turn.is_some() {
                    points = points.saturating_sub(POINTS_FOR_TURN);
                }
                add(id, points);
            }
        }
        clients.sort_unstable_by(|a, b| b.cmp(a));

        let mut best = None;
        let mut best_points = 0;
        let mut last = None;
        for (estimate, points, id) in clients {
            if estimate <= best_points {
                break;
            }
            if last.replace(id) == Some(id) || points <= best_points {
                continue;
            }
            let limit = (points - best_points) * 2 - 1;
            if let Some(way) = self.path_for_ware(location, id, Some(limit)) {
                best_points = points - way.length / 2;
                best = Some(id);
            }
        }
        if best.is_some() && goals > 0 {
            let turn = &mut self.player_mut(player).distribution[kind].turn;
            // A step that shares no divisor with the usual numbers of goals mixes them well.
            *turn = (*turn + 907) % goals;
        }
        best.or_else(|| self.find_warehouse_for_ware(ware))
    }

    pub(crate) fn find_warehouse_for_ware(&mut self, ware: ObjId) -> Option<ObjId> {
        let (good, location) = (self.ware(ware).good, self.ware(ware).location?);
        let player = self.node(location).player;
        let conditions: [fn(&Self, ObjId, Good) -> bool; 3] = [
            |s, w, g| s.warehouse(w).good_orders(g).collect,
            |s, w, g| !s.warehouse(w).good_orders(g).stop && !s.warehouse(w).good_orders(g).send,
            |s, w, g| !s.warehouse(w).good_orders(g).stop,
        ];
        conditions.into_iter().find_map(|fits| {
            self.find_warehouse(player, location, |s, w| fits(s, w, good), true, true, None).map(|(w, _)| w)
        })
    }

    /// Coins and armour go to military buildings (which rate themselves, see
    /// [`buildings::military`](crate::buildings::military)).
    fn find_military_client(&mut self, player: u8, ware: ObjId, location: ObjId, coins: bool) -> Option<ObjId> {
        let mut best = None;
        let mut best_points = 0;
        let from = self.pos(location);
        for building in self.player(player).military.clone() {
            if !self.is_connected(building) {
                continue;
            }
            let points = if coins { self.coin_points(building) } else { self.armor_points(building) };
            if points <= best_points {
                continue;
            }
            let limit = points - best_points - 1;
            if self.world.size().distance(from, self.pos(building)) > limit {
                continue;
            }
            if let Some(way) = self.path_for_ware(location, building, Some(limit)) {
                best_points = points - way.length;
                best = Some(building);
            }
        }
        best.or_else(|| self.find_warehouse_for_ware(ware))
    }

    /// Place of a site in the order of construction, 0 comes first.
    pub(crate) fn site_priority(&self, player: u8, site: ObjId) -> u32 {
        let own = self.player(player);
        let place = if own.custom_build_order {
            own.build_order.iter().position(|&b| b == self.site(site).typ)
        } else {
            own.sites.iter().position(|&s| s == site)
        };
        place.map_or(u32::MAX / 1000, |p| p as u32)
    }

    // Soldiers

    /// Sends soldiers of the wanted ranks to a building, at most `max`.
    pub(crate) fn order_troops(&mut self, building: ObjId, mut counts: [u32; 5], mut max: u32) {
        let player = self.node(building).player;
        while max > 0 && counts.iter().sum::<u32>() > 0 {
            let wanted = counts;
            let fits = |s: &Self, w: ObjId| {
                crate::data::SOLDIERS.iter().zip(wanted).any(|(&job, n)| n > 0 && s.warehouse(w).people(job) > 0)
            };
            let Some((warehouse, _)) = self.find_warehouse(player, building, fits, false, false, None) else {
                return;
            };
            self.send_troops(warehouse, building, &mut counts, &mut max);
        }
    }

    pub(crate) fn regulate_all_troops(&mut self, player: u8) {
        for building in self.player(player).military.clone() {
            self.regulate_troops(building);
        }
    }

    /// Soldiers have come to a warehouse. New buildings get them first, then those near the
    /// border.
    pub(crate) fn new_soldiers(&mut self, player: u8, warehouse: ObjId, job: Job) {
        let military = self.player(player).military.clone();
        for round in 0..3 {
            for &id in &military {
                let building = self.building(id);
                let turn = match (building.never_occupied(), building.near_border()) {
                    (true, _) => 0,
                    (false, true) => 1,
                    (false, false) => 2,
                };
                // Occupied buildings at the border are asked in the second round, new ones
                // there again.
                if turn == round || (round == 1 && building.near_border()) {
                    self.regulate_troops(id);
                    if self.warehouse(warehouse).people(job) == 0 {
                        return;
                    }
                }
            }
        }
    }

    /// Sends a worker (geologist, scout) to a flag.
    pub(crate) fn call_flag_worker(&mut self, player: u8, flag: ObjId, job: Job) -> bool {
        let fits = |s: &Self, w: ObjId| s.warehouse(w).has_or_recruits(job);
        match self.find_warehouse(player, flag, fits, false, false, None) {
            Some((warehouse, _)) => self.send_worker(warehouse, job, flag, true),
            None => false,
        }
    }

    pub(crate) fn flag_destroyed(&mut self, player: u8, flag: ObjId) {
        for worker in self.player(player).flag_workers.clone() {
            if self.flag_of_worker(worker) == Some(flag) {
                self.flag_worker_lost_flag(worker);
                self.player_mut(player).flag_workers.retain(|&w| w != worker);
            }
        }
    }

    /// Draws whether the next attack is met by soldiers from other buildings.
    pub fn sends_defender(&mut self, player: u8) -> bool {
        if self.player(player).defenders.is_empty() {
            self.refresh_defenders(player);
        }
        self.player_mut(player).defenders.pop().unwrap_or(false)
    }

    pub(crate) fn refresh_defenders(&mut self, player: u8) {
        let yes = self.player(player).military_settings[2];
        let mut list: Vec<bool> = (0..MILITARY_SCALE[2]).map(|i| i < yes).collect();
        self.rng.shuffle(&mut list);
        self.player_mut(player).defenders = list;
    }

    // Emergency

    /// Is there no woodcutter or no sawmill?
    fn makes_no_boards(&self, player: u8) -> bool {
        let own = &self.player(player).usual;
        MAKES_BOARDS.iter().any(|&typ| own[typ].is_empty())
    }

    /// Are boards and stones kept for a woodcutter and a sawmill?
    pub(crate) fn saves_material(&self, player: u8) -> bool {
        self.player(player).emergency && (self.as_first_original(player) || self.makes_no_boards(player))
    }

    /// What the player still has to spend on a woodcutter and a sawmill: boards and stones for
    /// those that are neither there nor under way.
    fn reserve(&self, player: u8) -> [u32; 2] {
        let own = self.player(player);
        let mut sum = [0; 2];
        for typ in MAKES_BOARDS {
            if own.usual[typ].is_empty() && !own.sites.iter().any(|&site| self.site(site).typ == typ) {
                let house = self.book(player).house(typ);
                sum[0] += u32::from(house.boards);
                sum[1] += u32::from(house.stones);
            }
        }
        sum
    }

    /// Boards and stones in the warehouses that nobody has ordered.
    fn free_material(&self, player: u8) -> [u32; 2] {
        MATERIAL.map(|good| self.player(player).warehouses.iter().map(|&w| self.warehouse(w).goods(good)).sum())
    }

    /// Without a way to make boards, the last boards and stones are kept for the buildings that
    /// help: as much as a woodcutter and a sawmill cost. Once both stand everybody gets material
    /// again; the programme is over when there is plenty.
    pub(crate) fn test_emergency(&mut self, player: u8) {
        const PLENTY: u32 = 10;
        let own = self.player(player);
        if own.defeated {
            return;
        }
        if self.as_first_original(player) {
            self.test_help(player);
            return;
        }
        let emergency = if self.is_first(player) {
            let stock = |good| own.warehouses.iter().map(|&w| self.warehouse(w).visual.goods[good]).sum::<u32>();
            self.makes_no_boards(player) && MATERIAL.into_iter().any(|good| stock(good) <= PLENTY)
        } else if own.emergency {
            self.free_material(player).into_iter().any(|count| count <= PLENTY)
        } else {
            self.makes_no_boards(player)
                && self.free_material(player).into_iter().zip(self.reserve(player)).any(|(free, need)| free < need)
        };
        if emergency == own.emergency {
            return;
        }
        self.player_mut(player).emergency = emergency;
        if emergency {
            self.message(player, Message::EmergencyStarted, None);
            self.cancel_wares_in_emergency(player);
        } else {
            self.message(player, Message::EmergencyOver, None);
            self.find_material_for_sites(player);
        }
    }

    /// Takes orders back, the last ones first, until there is enough for the buildings that help.
    fn cancel_wares_in_emergency(&mut self, player: u8) {
        let first = self.is_first(player);
        let reserve = self.reserve(player);
        for id in self.player(player).wares.clone().into_iter().rev() {
            let ware = self.ware(id);
            if ware.state == WareState::InWarehouse
                && let Some(goal) = ware.goal
                && let Some(i) = MATERIAL.iter().position(|&good| good == ware.good)
                && !self.allowed_in_emergency(ware.good, goal)
                && (first || self.free_material(player)[i] < reserve[i])
            {
                self.tell_goal_about_loss(id);
                self.cancel_ware(id);
            }
        }
    }

    pub fn may_build_catapult(&self, player: u8) -> bool {
        let count = |typ| self.count_buildings(player, typ).0;
        let max = match self.settings.options.catapults {
            CatapultLimit::None => return true,
            CatapultLimit::AtMost(max) => usize::from(max),
            // One per fortress, half a one per watchtower, a quarter and an eighth.
            CatapultLimit::Proportional => {
                (count(BuildingType::Barracks)
                    + 2 * count(BuildingType::Guardhouse)
                    + 4 * count(BuildingType::Watchtower)
                    + 8 * count(BuildingType::Fortress))
                    / 8
            }
        };
        let (done, sites) = self.count_buildings(player, BuildingType::Catapult);
        done + sites < max
    }

    pub(crate) fn note(&mut self, note: Note) {
        // Nobody listens in tests and tools; the list must not grow for ever.
        const LIMIT: usize = 20_000;
        if self.notes.len() < LIMIT {
            self.notes.push(note);
        }
    }
}
