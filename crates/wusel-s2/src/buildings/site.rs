// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Building sites.

use crate::State;
use crate::arena::ObjId;
use crate::data::{BuildingType, Good, Job, Nation, Quality};
use crate::figures::builder::STEPS_PER_WARE;
use crate::geometry::{Dir, Pt};
use crate::numbers::Numbers;
use crate::object::{Kind, RoadNode};
use crate::path::free::FreeFinder;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Site {
    pub node: RoadNode,
    pub typ: BuildingType,
    pub nation: Nation,
    /// The ground has to be levelled first.
    pub planing: bool,
    /// Planner or builder, also while he is on his way.
    pub worker: Option<ObjId>,
    pub boards: u8,
    pub stones: u8,
    pub used_boards: u8,
    pub used_stones: u8,
    /// Hammer strokes, [`STEPS_PER_WARE`] per board and stone. The boards make the
    /// scaffolding, the stones the rest; a building without stones is half and half.
    pub progress: u8,
    pub ordered_boards: Vec<ObjId>,
    pub ordered_stones: Vec<ObjId>,
}

impl Site {
    pub(crate) fn new(typ: BuildingType, player: u8, nation: Nation) -> Self {
        Self {
            node: RoadNode::new(player),
            typ,
            nation,
            planing: false,
            worker: None,
            boards: 0,
            stones: 0,
            used_boards: 0,
            used_stones: 0,
            progress: 0,
            ordered_boards: Vec::new(),
            ordered_stones: Vec::new(),
        }
    }

    /// Strokes needed altogether.
    pub fn effort(&self, numbers: &Numbers) -> u8 {
        let house = numbers.house(self.typ);
        (house.boards + house.stones) * STEPS_PER_WARE
    }

    pub fn is_complete(&self, numbers: &Numbers) -> bool {
        self.progress == self.effort(numbers)
    }

    /// Boards that are here, used up or on the way.
    pub(crate) fn known_boards(&self) -> usize {
        usize::from(self.boards + self.used_boards) + self.ordered_boards.len()
    }

    pub(crate) fn known_stones(&self) -> usize {
        usize::from(self.stones + self.used_stones) + self.ordered_stones.len()
    }

    /// The builder takes the next piece: boards first, then stones.
    pub(crate) fn use_ware(&mut self, numbers: &Numbers) -> bool {
        let house = numbers.house(self.typ);
        let (stock, used) = if self.progress < house.boards * STEPS_PER_WARE || house.stones == 0 {
            (&mut self.boards, &mut self.used_boards)
        } else {
            (&mut self.stones, &mut self.used_stones)
        };
        if *stock == 0 {
            return false;
        }
        *stock -= 1;
        *used += 1;
        true
    }

    fn ordered(&mut self, good: Good) -> &mut Vec<ObjId> {
        if good == Good::Boards { &mut self.ordered_boards } else { &mut self.ordered_stones }
    }
}

impl State {
    /// Starts a site on an empty node. The checks are up to the caller.
    pub(crate) fn new_site(&mut self, typ: BuildingType, p: Pt, player: u8) -> ObjId {
        let nation = self.player(player).nation;
        let id = self.place(p, Kind::Site(Box::new(Site::new(typ, player, nation))));
        self.connect_building(id, typ);
        self.deposit_moves(p);
        if matches!(self.needs(player, typ), Quality::House | Quality::Castle | Quality::Harbor) {
            let height = self.levelled_height(p);
            let uneven = |&d: &Dir| d != Dir::SE && self.world.height(self.world.next(p, d)) != height;
            self.site_mut(id).planing = self.world.height(p) != height || Dir::ALL.iter().any(uneven);
        }
        self.site_wants_worker(id);
        self.order_material(id);
        self.register_site(id);
        if self.as_first_original(player) && self.player(player).emergency {
            // (whether it is one that helps shows only now)
            self.find_people_for_jobs(player, None);
            self.order_material(id);
        }
        id
    }

    fn site_wants_worker(&mut self, id: ObjId) {
        let job = if self.site(id).planing { Job::Planner } else { Job::Builder };
        let player = self.node(id).player;
        self.want_worker(player, job, id);
    }

    /// Called by [`State::destroy`].
    pub(crate) fn end_site(&mut self, id: ObjId) {
        let (p, player, typ) = (self.pos(id), self.node(id).player, self.site(id).typ);
        match self.site_mut(id).worker.take() {
            Some(worker) => self.site_worker_lost_work(worker),
            None => self.job_not_wanted(player, id, false),
        }
        for good in [Good::Boards, Good::Stones] {
            for ware in std::mem::take(self.site_mut(id).ordered(good)) {
                self.ware_not_needed(ware);
            }
        }
        self.unplace(id);
        self.unregister_site(id);
        self.disconnect_building(id, typ);
        if self.harbor_sites_from_sea.contains(&id) {
            self.harbor_sites_from_sea.retain(|&s| s != id);
            self.recalc_territory(id, crate::territory::Reason::Destroyed);
        }
        self.update_quality_around(p);
    }

    /// Orders everything that is missing and can be had.
    pub(crate) fn order_material(&mut self, id: ObjId) {
        if self.site(id).planing || !self.is_connected(id) {
            return;
        }
        let player = self.node(id).player;
        let house = self.book(self.node(id).player).house(self.site(id).typ);
        let (boards, stones) = (usize::from(house.boards), usize::from(house.stones));
        for _ in self.site(id).known_boards()..boards {
            if self.order_ware(player, Good::Boards, id).is_none() {
                break;
            }
        }
        for _ in self.site(id).known_stones()..stones {
            if self.order_ware(player, Good::Stones, id).is_none() {
                break;
            }
        }
    }

    /// The planner is done.
    pub(crate) fn site_levelled(&mut self, id: ObjId) {
        let site = self.site_mut(id);
        site.planing = false;
        site.worker = None;
        self.site_wants_worker(id);
        self.order_material(id);
    }

    /// Whoever was on his way does not come.
    pub(crate) fn site_lost_worker(&mut self, id: ObjId) {
        self.site_mut(id).worker = None;
        self.site_wants_worker(id);
    }

    pub(super) fn site_takes_ware(&mut self, id: ObjId, ware: ObjId) {
        let good = self.ware(ware).good;
        debug_assert!(matches!(good, Good::Boards | Good::Stones));
        self.site_mut(id).ordered(good).push(ware);
    }

    pub(super) fn site_gets_ware(&mut self, id: ObjId, ware: ObjId) {
        let good = self.ware(ware).good;
        let player = self.node(id).player;
        let site = self.site_mut(id);
        site.ordered(good).retain(|&w| w != ware);
        if good == Good::Boards {
            site.boards += 1;
        } else {
            site.stones += 1;
        }
        self.player_mut(player).change_goods(good, -1);
        self.remove_ware_of(player, ware);
    }

    pub(super) fn site_lost_ware(&mut self, id: ObjId, ware: ObjId) {
        let good = self.ware(ware).good;
        self.site_mut(id).ordered(good).retain(|&w| w != ware);
        self.order_material(id);
    }

    pub(super) fn site_distribution_points(&self, id: ObjId, good: Good) -> u32 {
        const BASE: u32 = 10_000;
        const PER_MISSING_WARE: u32 = 20;
        const PER_PLACE: u32 = 30;
        let site = self.site(id);
        let house = self.book(self.node(id).player).house(site.typ);
        let missing_boards = u32::from(house.boards) - site.known_boards() as u32;
        let missing_stones = u32::from(house.stones) - site.known_stones() as u32;
        let missing = match good {
            Good::Boards => missing_boards,
            Good::Stones => missing_stones,
            _ => 0,
        };
        if site.planing || missing == 0 {
            return 0;
        }
        let points = BASE - PER_MISSING_WARE * (missing_boards + missing_stones);
        points.saturating_sub(self.site_priority(site.node.player, id) * PER_PLACE)
    }

    /// The planner changes the ground.
    pub(crate) fn change_height(&mut self, p: Pt, height: u8) {
        use crate::ground::Ground;
        self.world.land.set_height(p, height);
        self.update_quality_around(p);
    }

    /// Could people walk from one node to another if only rocks stood in the way?
    pub fn land_connects(&mut self, from: Pt, to: Pt, max: u32) -> bool {
        let mut finder: FreeFinder = std::mem::take(&mut self.finder.free);
        let found = finder.land_connects(self, from, to, max);
        self.finder.free = finder;
        found
    }
}
