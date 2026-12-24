// SPDX-License-Identifier: GPL-3.0-or-later

//! What the player is told about a workshop: why does it stand still, and how
//! did the last pieces of work go? Only for the window of the building; the
//! same reasons as in The Settlers III (`wusel_s3::building::status`).

use crate::entity::{Building, Id, Pile, PileRole, RoleState};
use crate::game::Game;
use crate::grid::{Pos, Spiral};
use crate::ids::{building, good, house, plant, settler};
use crate::nature::Search;
use crate::production::{has_worker_role, mine_kind};
use wusel_formats::gamedata::BuildingInfo;

/// Why nobody works in a finished building.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Idle {
    /// The player stopped it.
    Stopped,
    /// Nobody works here yet, but somebody will come.
    NoWorker,
    /// No carrier is free to learn the work.
    NoCarrier,
    /// This tool is missing for it.
    NoTool(u8),
    /// None of these goods is there; all of them are needed.
    NoGoods(Vec<u8>),
    /// The miner needs something to eat.
    Hungry,
    /// The pile of the product is full.
    NoRoom,
    /// There is as much in stock as the player wants, see `targets.rs`.
    Enough,
    /// Nothing to cut, to catch or to plant in the work area.
    NothingFound,
    /// Nothing is left in the ground around a mine.
    Empty,
    /// A smith or a workshop for vehicles without orders.
    NoOrders,
    /// A healer without patients.
    NoPatients,
}

/// So many of the last pieces of work are remembered.
pub const RUNS: usize = 15;

impl Game {
    /// Why a finished workshop stands still; `None` while it works, and for
    /// buildings nobody works in.
    pub fn why_idle(&self, id: Id) -> Option<Idle> {
        let e = self.entities.get(id).filter(|e| e.alive)?;
        let b = self.entities.building(id).filter(|b| b.site.is_none())?;
        let info = self.building_info(e.tribe, b.btype)?;
        if info.inhabitant <= 0 || !has_worker_role(info.house_kind) {
            return None;
        }
        if !b.working {
            return Some(Idle::Stopped);
        }
        match b.role {
            RoleState::NeedWorker => Some(self.why_nobody(id, e.owner, e.pos, info.inhabitant as u16)),
            RoleState::WorkerComing => Some(Idle::NoWorker),
            RoleState::WorkCheck => self.what_is_missing(id, b, &info),
            RoleState::Working | RoleState::Rest { .. } => None,
        }
    }

    /// Whether the last pieces of work brought something, the last one first.
    /// Only for those who need some luck: miners and fishermen.
    pub fn last_runs(&self, id: Id) -> Vec<bool> {
        let Some(b) = self.entities.building(id) else { return Vec::new() };
        match mine_kind(b.btype) {
            Some(_) => (0..b.history_len.min(RUNS as u8)).map(|i| b.history >> i & 1 != 0).collect(),
            None => b.catches.clone(),
        }
    }

    /// (see `order_worker`)
    fn why_nobody(&self, id: Id, owner: u8, at: Pos, profession: u16) -> Idle {
        let eco = self.entity_eco(id);
        if self.nearest_free(owner, eco, profession, at).is_some() {
            return Idle::NoWorker;
        }
        let keep = self.players.get(owner as usize - 1).map_or(5, |p| p.min_carriers as usize);
        if self.free_carriers(owner).len() <= keep {
            return Idle::NoCarrier;
        }
        let tool = self.tool_of(self.tribe_of(owner), profession);
        if tool > 0 && self.nearest_offered_pile(owner, eco, tool, at, 0).is_none() {
            return Idle::NoTool(tool);
        }
        match self.nearest_free(owner, eco, settler::CARRIER, at) {
            Some(_) => Idle::NoWorker,
            None => Idle::NoCarrier,
        }
    }

    /// (see `choose_job`)
    fn what_is_missing(&self, id: Id, b: &Building, info: &BuildingInfo) -> Option<Idle> {
        let piles = |role: PileRole| b.piles.iter().filter_map(|&p| self.entities.pile(p)).filter(move |p| p.role == role);
        let limit = self.numbers().pile;
        let full = piles(PileRole::Production).any(|p| !p.has_space(limit as u8));
        let missing: Vec<u8> = piles(PileRole::Deliver).filter(|p| p.available() == 0).map(|p| p.good).collect();
        let no_room = || full.then_some(Idle::NoRoom);
        let no_goods = || (!missing.is_empty()).then(|| Idle::NoGoods(missing.clone()));
        let kind = info.house_kind;
        if !b.enough.is_empty() && kind != house::PRODUCTION && !full {
            // (farmers go on planting, but harvest nothing)
            return Some(Idle::Enough);
        }
        match kind {
            house::WORKUP | house::SMALLTEMPLE => no_room().or_else(no_goods),
            house::ANIMALRANCH => no_room().filter(|_| b.btype == building::ANIMALRANCH).or_else(no_goods),
            house::PRODUCTION => {
                let all: u32 = piles(PileRole::Production).map(|p: &Pile| u32::from(p.amount + p.coming)).sum();
                if all >= limit as u32 {
                    return Some(Idle::NoRoom);
                }
                let choice = if b.enough.is_empty() { Idle::NoOrders } else { Idle::Enough };
                no_goods().or(Some(choice))
            }
            house::GATHER => no_room().or_else(|| (!self.finds_work(id, b, info)).then_some(Idle::NothingFound)),
            house::FARM => {
                if self.can_plant(id, b, info) {
                    return None;
                }
                no_room().or_else(|| (!self.finds_work(id, b, info)).then_some(Idle::NothingFound))
            }
            house::SIMPLE => {
                let tribe = self.entities.get(id)?.tribe;
                let plants = self.rules().data.settlers[tribe as usize].get(&info.inhabitant).map_or(-1, |s| s.plant);
                if plants != plant::TREE {
                    return Some(Idle::NoPatients);
                }
                (!self.can_plant(id, b, info)).then_some(Idle::NothingFound)
            }
            house::MINE => {
                let hungry = b.credits == 0 && piles(PileRole::Deliver).all(|p| p.available() == 0);
                let empty = || self.is_mined_out(id, b).then_some(Idle::Empty);
                empty().or_else(no_room).or_else(|| hungry.then_some(Idle::Hungry))
            }
            house::WORKSHOP => {
                let shop = self.workshop(id);
                let vehicle = shop.and_then(|w| self.entities.vehicle(w.current)).filter(|v| !v.ready());
                let Some(vehicle) = vehicle else {
                    let ordered = shop.is_some_and(|w| w.orders.iter().any(|&n| n > 0));
                    return (!ordered).then_some(Idle::NoOrders);
                };
                let needs = [(vehicle.need[0], good::BOARD), (vehicle.need[1], good::IRONBAR)];
                // (one of them is enough to go on)
                let wanted: Vec<u8> = needs.into_iter().filter(|n| n.0 > 0).map(|n| n.1).collect();
                (!wanted.is_empty() && wanted.iter().all(|g| missing.contains(g))).then_some(Idle::NoGoods(wanted))
            }
            _ => None,
        }
    }

    /// Whether nothing of what a mine digs for is left where it digs.
    fn is_mined_out(&self, id: Id, b: &Building) -> bool {
        let (Some((kind, _)), Some(e)) = (mine_kind(b.btype), self.entities.get(id)) else { return false };
        !Spiral::get().entries[..64].iter().any(|s| {
            let cell = e.pos.offset(s.dx as i32, s.dy as i32);
            let there = self.world.inside(cell).then(|| self.world.resource[self.world.idx(cell)]);
            there.is_some_and(|r| r >> 4 == kind && r & 15 > 0)
        })
    }

    /// Whether a gatherer or farmer has something to fetch in his work area.
    fn finds_work(&self, id: Id, b: &Building, info: &BuildingInfo) -> bool {
        let first = self.searches(id, info).into_iter().find(|&x| x > 0).unwrap_or(info.search_type);
        if first == crate::animals::SEARCH_VENISON {
            return self.sees_game(id, b, info);
        }
        self.area_has(id, b, info, Search::from_id(first))
    }

    /// Whether a farmer or forester finds a place for a new plant.
    fn can_plant(&self, id: Id, b: &Building, info: &BuildingInfo) -> bool {
        let second = self.searches(id, info).get(1).copied().unwrap_or(6);
        self.area_has(id, b, info, Search::from_id(second))
    }

    fn searches(&self, id: Id, info: &BuildingInfo) -> Vec<i32> {
        let tribe = self.entities.get(id).map_or(0, |e| e.tribe);
        let rules = self.rules();
        let who = rules.data.settlers.get(tribe as usize).and_then(|t| t.get(&info.inhabitant));
        who.map(|s| s.searches.clone()).unwrap_or_default()
    }

    /// (the whole area at once, unlike `search_area`)
    fn area_has(&self, id: Id, b: &Building, info: &BuildingInfo, what: Search) -> bool {
        let Some(e) = self.entities.get(id) else { return false };
        let center = e.pos.offset(b.work_center.0, b.work_center.1);
        let radius = info.working_area_radius.clamp(1, 60).min(crate::grid::SPIRAL_MAX_RING as i32) as usize;
        let eco = self.entity_eco(id);
        let mut cells = Spiral::get().up_to(radius).iter().map(|s| center.offset(s.dx as i32, s.dy as i32));
        cells.any(|p| self.search_target_ok(what, p, eco))
    }
}
