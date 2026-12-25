// Copyright (C) 2002-2026 by the Widelands Development Team
//
// Ported from Widelands (https://github.com/widelands/widelands), commit 9746dcea8b5c
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! The beginning of a match: from a map file and the seats to a state, and
//! what each player starts with.

use crate::arena::{Arena, Id};
use crate::building::Use;
use crate::ground::{Ground, Kind, Node, Pt, caps};
use crate::player::{News, Player};
use crate::state::{Event, Known, State};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::Arc;
use wusel_formats_wl::map::Map;
use wusel_formats_wl::model::{Data, Item, ResourceId};
use wusel_formats_wl::start::{Place, PoorPlace, Refill, Step, Stock};
use wusel_s2::geometry::{Dir, Size};
use wusel_s2::rng::Rng;

/// Who sits at one of the map's places.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Seat {
    /// Positions in the data: the tribe, and one of its starting conditions.
    pub tribe: u16,
    pub start: u16,
    /// 0: alone.
    pub team: u8,
}

/// Nothing at all is there: the map's script does the rest.
pub const NO_START: u16 = u16::MAX;

impl State {
    /// `seats`: one for each place of the map, `None` stays free.
    pub fn new(data: Arc<Data>, map: &Map, seats: &[Option<Seat>], seed: u64) -> Result<State, String> {
        State::new_at(data, map, &map.starting_positions, seats, seed)
    }

    /// The same with places of their own for the players, best where [`State::may_begin`]. There
    /// can be more players than the map has places.
    pub fn new_at(data: Arc<Data>, map: &Map, starts: &[Option<(u16, u16)>], seats: &[Option<Seat>], seed: u64) -> Result<State, String> {
        let ids = map.ids(&data).map_err(|e| e.to_string())?;
        let size = Size::new(map.info.width, map.info.height);
        let point = |(x, y): (u16, u16)| Pt::new(x, y);
        let mut nodes = Vec::with_capacity(size.count());
        for i in 0..size.count() {
            let deposit = map.resources.get(i).copied().flatten();
            nodes.push(Node {
                height: map.heights[i],
                terrains: map.terrains[i].map(|t| ids.terrains[usize::from(t)].0),
                resource: deposit.map(|d| ids.resources[usize::from(d.resource)]),
                amount: deposit.map_or(0, |d| d.amount.min(255) as u8),
                at_first: deposit.map_or(0, |d| d.at_first.min(255) as u8),
                owner: map.owners.get(i).copied().unwrap_or(0),
                ..Default::default()
            });
        }
        let mut ground = Ground::new(size, nodes, &data, map.max_height_difference);
        ground.port_spaces = map.port_spaces.iter().map(|p| point(*p)).collect();
        let mut state = State {
            data: data.clone(),
            known: Known::default(),
            time: 0,
            rng: Rng::new(seed),
            ground,
            longest_waterway: map.waterway_max_length,
            seafaring: false,
            players: vec![Player::default()],
            things: Arena::default(),
            economies: Arena::default(),
            requests: Arena::default(),
            transfers: Arena::default(),
            fleets: Arena::default(),
            boats: Arena::default(),
            events: BTreeMap::new(),
            serial: 0,
            starts: starts.iter().flatten().map(|p| point(*p)).collect(),
            script: None,
            peaceful: false,
            truce: false,
            script_decides: false,
            now: BTreeMap::new(),
            parts: Default::default(),
            trades: Vec::new(),
            last_trade: 0,
            extensions: Vec::new(),
            notes: Vec::new(),
        };
        state.know(data.clone());
        state.default_resources();
        for (n, seat) in seats.iter().enumerate() {
            let mut player = match seat {
                None => Player::default(),
                Some(s) => {
                    let tribe = data.tribes.get(usize::from(s.tribe)).ok_or("no such tribe")?;
                    if s.start != NO_START && usize::from(s.start) >= tribe.starting_conditions.len() {
                        return Err(format!("{} cannot start like that", tribe.descname));
                    }
                    let mut p = state.new_player(s.tribe, s.start, s.team);
                    for (name, on) in map.allowed_workers.get(n).into_iter().flatten() {
                        if let Some(w) = data.worker(name) {
                            p.workers[w.index()] = *on;
                        }
                    }
                    for (name, on) in map.allowed_buildings.get(n).into_iter().flatten() {
                        if let Some(b) = data.building(name) {
                            p.buildings[b.index()] = *on;
                        }
                    }
                    p
                }
            };
            player.home = starts.get(n).copied().flatten().map(point);
            if seats.get(n).and_then(Option::as_ref).is_some_and(|s| s.start == NO_START) {
                player.name = map.info.players.get(n).map(|p| p.name.clone()).unwrap_or_default();
            }
            state.players.push(player);
        }
        let players = state.players.len();
        for i in 0..size.count() {
            let n = &mut state.ground[size.point(i)];
            let owner = usize::from(n.owner);
            // (land goes with the place that the map has for him)
            let stays = owner > 0 && starts.get(owner - 1) == map.starting_positions.get(owner - 1);
            if owner >= players || !state.players[owner].plays || !stays {
                n.owner = 0;
            }
        }
        state.ground.recalc_all();
        state.recalc_seafaring();
        for i in &map.immovables {
            let owner = if usize::from(i.owner) < players { i.owner } else { 0 };
            state.create_immovable(point(i.place), ids.immovables[usize::from(i.kind)], owner);
        }
        for (kind, place) in &map.critters {
            state.create_critter(point(*place), ids.critters[usize::from(*kind)]);
        }
        for (n, seat) in seats.iter().enumerate() {
            let Some(seat) = seat else { continue };
            let Some(at) = starts.get(n).copied().flatten() else {
                return Err(format!("the map has no place for player {}", n + 1));
            };
            state.begin_player(n as u8 + 1, seat, point(at));
        }
        Ok(state)
    }

    /// Can somebody begin on this node, if he may choose? Free ground for a big house with its
    /// flag, and hardly any bad ground around it. (Trees at the very place are cut.)
    pub fn may_begin(&self, p: Pt) -> bool {
        const AROUND: u32 = 4;
        const OBSTACLES: usize = 3;
        let free = |p: Pt| self.ground[p].owner == 0;
        let flag = |p: Pt| self.ground[p].max_caps & caps::FLAG != 0;
        let door = self.ground.next(p, Dir::SE);
        self.ground[p].max_caps & caps::SIZE == caps::BIG
            && flag(door)
            && self.ground.region(p, AROUND).all(free)
            && self.ground.region(p, AROUND).filter(|q| !flag(*q)).nth(OBSTACLES).is_none()
    }

    /// Whether a tree and whether rocks stand on a node.
    pub fn wood_and_rocks(&self, p: Pt) -> (bool, bool) {
        let stands = self.ground[p].standing.filter(|s| s.kind == Kind::Nature);
        let is = |attribute| stands.zip(attribute).is_some_and(|(s, a)| self.has_attribute(s.id, a));
        (is(self.known.tree), is(self.known.rocks))
    }

    /// What lies in the ground where the map does not say anything.
    fn default_resources(&mut self) {
        let data = self.data.clone();
        for p in self.ground.size.points() {
            if self.ground[p].resource.is_some() || self.ground[p].amount > 0 {
                continue;
            }
            let mut votes: BTreeMap<Option<ResourceId>, u32> = BTreeMap::new();
            let mut amount = 0;
            for (i, t) in self.ground.triangles(p).into_iter().enumerate() {
                let d = &data.terrains[usize::from(self.ground[t.0].terrains[t.1])];
                let (resource, n) = d.default_resource.map_or((None, 0), |r| (Some(r.0), r.1));
                // dead land around counts for more, but not its own (the last two)
                let dead = i < 4 && n > 0 && self.ground.unwalkable(t.0, t.1);
                *votes.entry(resource).or_default() += if dead { 3 } else { 1 };
                amount += n;
            }
            let none = votes.remove(&None).unwrap_or(0);
            let mut best = (None, 0);
            for (r, n) in votes {
                if n > best.1 {
                    best = (r, n);
                }
            }
            if none > best.1 {
                best.0 = None;
            }
            let amount = (amount / 6).min(255) as u8;
            if let (Some(r), true) = (best.0, amount > 0) {
                let n = &mut self.ground[p];
                (n.resource, n.amount, n.at_first) = (Some(r), amount, amount);
            }
        }
    }

    // ------------------------------------------------------------ what a player starts with

    fn begin_player(&mut self, player: u8, seat: &Seat, at: Pt) {
        if seat.start == NO_START {
            return;
        }
        let data = self.data.clone();
        let steps = &data.tribes[usize::from(seat.tribe)].starting_conditions[usize::from(seat.start)].steps;
        for (n, step) in steps.iter().enumerate() {
            match step {
                Step::AllowAllWorkers => {}
                Step::Building { building, place, stock } => {
                    let place = match place {
                        Place::Start => Some(at),
                        Place::Near(radius) => {
                            let mut all: Vec<Pt> = self.ground.region(at, *radius).collect();
                            loop {
                                if all.is_empty() {
                                    break None;
                                }
                                let i = self.rand(all.len() as u32) as usize;
                                let p = all.swap_remove(i);
                                if self.can_build(player, *building, p) {
                                    break Some(p);
                                }
                            }
                        }
                    };
                    match place {
                        Some(p) => {
                            let former = self.chain_of(*building);
                            let id = self.force_building(player, p, former);
                            self.fill_building(id, stock);
                        }
                        None => self.tell(player, News::NoRoom, Some(at)),
                    }
                }
                Step::Expeditions(ships) => self.launch_expeditions(player, ships),
                Step::Reveal { radius } => self.see(player, at, *radius),
                Step::Conquer { radius } => self.conquer_alone(player, at, *radius),
                Step::Message { title, text } => self.tell(player, News::Text { title: title.clone(), text: text.clone(), popup: false }, Some(at)),
                Step::PoorPlace(p) => self.help_poor_place(player, at, p),
                Step::Refill { interval, .. } => {
                    self.schedule(*interval, Event::Refill(player, n as u16));
                }
            }
        }
    }

    /// Everybody who works there, and the given wares and soldiers.
    fn fill_building(&mut self, id: Id, stock: &Stock) {
        for (item, n) in &stock.items {
            if self.is_warehouse(id) {
                self.stock_add(id, *item, *n);
            }
        }
        if self.building(id).production().is_some() {
            self.staff(id);
            for (item, n) in &stock.inputs {
                if let Some(q) = self.building(id).queue(*item) {
                    self.fill_queue(id, q, *n);
                }
            }
        }
        let recruits;
        let soldiers = match self.building(id).part {
            Use::Military(_) | Use::Training(..) if stock.soldiers.is_empty() => {
                recruits = vec![([0; 4], self.soldier_capacity(id).map_or(0, |c| c.1))];
                &recruits
            }
            _ => &stock.soldiers,
        };
        let (owner, at) = (self.owner(id), self.building(id).at);
        let kind = self.tribe(owner).soldier;
        for (levels, n) in soldiers {
            for _ in 0..*n {
                let s = self.create_worker(owner, kind, at, Some(id));
                self.train_to(s, *levels);
                if self.is_warehouse(id) {
                    self.warehouse_takes(id, s);
                } else {
                    self.soldier_came(id, s);
                }
            }
        }
    }

    /// Of rocks and trees near the start.
    fn help_poor_place(&mut self, player: u8, at: Pt, help: &PoorPlace) {
        const NEAR: u32 = 10;
        let count = |attribute: Option<_>| {
            let Some(a) = attribute else { return 0 };
            let all = self.ground.region(at, NEAR).filter_map(|p| self.ground[p].standing);
            all.filter(|s| s.kind == Kind::Nature && self.has_attribute(s.id, a)).count() as u32
        };
        let (rocks, trees) = (count(self.known.rocks), count(self.known.tree));
        let house = self.things.iter().find(|(_, t)| t.owner == player && matches!(&t.what, crate::state::What::Building(b) if b.kind == help.warehouse));
        let Some(house) = house.map(|h| h.0).filter(|h| self.is_warehouse(*h)) else { return };
        let mut change = Vec::new();
        if rocks == 0 {
            change.extend(help.no_rocks.iter().copied());
        }
        if trees < help.min_trees {
            change.extend(help.few_trees.iter().copied());
            if let Some(log) = self.data.ware("log") {
                // (every tree is as good as a trunk)
                if let Some(c) = change.iter_mut().rev().find(|c| c.0 == log) {
                    c.1 -= trees as i32;
                }
            }
        }
        for (ware, n) in change {
            if n >= 0 {
                self.stock_add(house, Item::Ware(ware), n as u32);
            } else {
                self.stock_take(house, Item::Ware(ware), n.unsigned_abs());
            }
        }
    }

    /// The next warehouse in turn gets what is scarce.
    pub(crate) fn refill(&mut self, player: u8, step: u16) {
        let data = self.data.clone();
        let p = &self.players[usize::from(player)];
        let steps = &data.tribes[usize::from(p.tribe)].starting_conditions[usize::from(p.start)].steps;
        let Some(Step::Refill { interval, rules }) = steps.get(usize::from(step)) else { return };
        let houses: Vec<Id> = self.things.iter().filter(|(id, t)| t.owner == player && self.is_warehouse(*id)).map(|h| h.0).collect();
        if !houses.is_empty() {
            let turn = (self.time / (*interval).max(1)) as usize;
            let house = houses[turn % houses.len()];
            let count = houses.len() as u32;
            for Refill { ware, everywhere, limit, add } in rules {
                let item = Item::Ware(*ware);
                let there: u32 = if *everywhere { houses.iter().map(|h| self.warehouse(*h).stock(item)).sum() } else { self.warehouse(house).stock(item) };
                if i64::from(there) < limit.value(count) {
                    self.stock_add(house, item, add.value(count).clamp(0, 100_000) as u32);
                }
            }
        }
        self.schedule(*interval, Event::Refill(player, step));
    }
}
