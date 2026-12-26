// Copyright (C) 2002-2026 by the Widelands Development Team
//
// Ported from Widelands (https://github.com/widelands/widelands), commit 9746dcea8b5c
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! What players can ask for. Nothing here is trusted: an order that makes no
//! sense (any more) does nothing.

use crate::arena::Id;
use crate::building::{Former, Use};
use crate::economy::{Policy, Priority};
use crate::ground::{Dir, Kind, Pt, caps};
use crate::market::Deal;
use crate::script::screen::Screen;
use crate::scripted::Deed;
use crate::ship::Goal;
use crate::soldier::Preference;
use crate::state::{Class, State, What, class, number};
use serde::{Deserialize, Serialize};
use wusel_formats_wl::model::{BuildingId, Item, WareId, WorkerId};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Order {
    Flag(Pt),
    /// From a flag. At its end one is put up if there is room.
    Road { from: Pt, dirs: Vec<Dir>, waterway: bool },
    Build { at: Pt, kind: BuildingId },
    /// Burns it. `all`: also what leads nowhere then.
    Remove { id: Id, all: bool },
    /// `keep`: the wares inside.
    Enhance { building: Id, into: BuildingId, keep: bool },
    Dismantle { building: Id, keep: bool },
    Stop { building: Id, on: bool },
    /// Works on although nobody needs it.
    Endless { building: Id, on: bool },
    /// Sends one to the flag.
    Geologist(Id),
    Scout(Id),
    /// Sends the worker away from its place.
    Evict(Id),
    /// How much of it the economy should have.
    Target { economy: Id, item: Item, amount: u32 },
    Policy { house: Id, item: Item, policy: Policy },
    /// How much of its store is wanted.
    Queue { building: Id, item: Item, wanted: u32 },
    Priority { building: Id, ware: WareId, priority: Priority },
    Soldiers { building: Id, wanted: u32 },
    Prefer { building: Id, preference: Preference },
    DropSoldier { building: Id, soldier: Id },
    /// Workers that a warehouse shall make.
    Plan { house: Id, kind: WorkerId, amount: u32 },
    /// `take`: rather than burn it.
    Attack { target: Id, soldiers: Vec<Id>, take: bool },
    /// Will (not) attack this one.
    Peace { player: u8, on: bool },
    /// Everything burns.
    GiveUp,
    /// A port begins to collect for an expedition, or stops it.
    Expedition(Id),
    /// Something more for it, or not after all.
    Luggage { port: Id, item: Item, add: bool },
    /// Ships on an expedition: straight on, or stop.
    Course { ship: Id, dir: Option<Dir> },
    Around { ship: Id, clockwise: bool },
    Sail { ship: Id, goal: Option<Goal> },
    /// Builds a port where it is.
    Land(Id),
    /// Back home.
    Return(Id),
    Sink(Id),
    /// A ship or a warehouse.
    Rename { id: Id, name: String },
    /// How many ships the shipyards build for a fleet.
    Fleet { fleet: Id, ships: u32 },
    /// How many ferries shall wait for work.
    Ferries { boats: Id, ferries: u32 },
    /// What the player of a campaign sees, for its script.
    Screen(Box<Screen>),
    /// They have read this part of the story.
    Read(u32),
    /// A trade. `gives`, `wants`: in each batch. `batches`: `None`: for ever.
    Offer { market: Id, to: u8, gives: Vec<(WareId, u32)>, wants: Vec<(WareId, u32)>, batches: Option<u32> },
    Deal { trade: u32, deal: Deal },
    /// How much a market collects for a trade that rests.
    Share { market: Id, trade: u32, item: Item, wanted: u32 },
}

impl State {
    fn mine(&self, player: u8, id: Id) -> bool {
        player > 0 && self.owner(id) == player
    }

    fn my_ship(&self, player: u8, id: Id) -> bool {
        self.mine(player, id) && self.as_ship(id).is_some()
    }

    fn my_building(&self, player: u8, id: Id) -> bool {
        self.mine(player, id) && self.as_building(id).is_some()
    }

    /// `false`: that was not possible.
    pub fn obey(&mut self, player: u8, order: &Order) -> bool {
        if !self.players.get(usize::from(player)).is_some_and(|p| p.plays) {
            return false;
        }
        let inside = |s: &State, p: &Pt| s.ground.size.contains(*p);
        match order {
            Order::Flag(p) => {
                let fits = inside(self, p) && self.ground.caps_for(player, *p) & caps::FLAG != 0;
                if fits {
                    self.create_flag(player, *p);
                }
                fits
            }
            Order::Road { from, dirs, waterway } => inside(self, from) && self.build_road(player, *from, dirs, *waterway),
            Order::Build { at, kind } => {
                let fits = kind.index() < self.data.buildings.len() && inside(self, at) && self.can_build(player, *kind, *at);
                if fits {
                    self.create_building(player, *at, *kind, true, Vec::new());
                    self.note_deed(Deed::Placed { player, at: *at, kind: *kind });
                }
                fits
            }
            Order::Remove { id, all } => self.mine(player, *id) && self.bulldoze(*id, *all),
            Order::Enhance { building, into, keep } => {
                self.my_building(player, *building) && into.index() < self.data.buildings.len() && self.enhance(player, *building, *into, *keep)
            }
            Order::Dismantle { building, keep } => {
                if !self.my_building(player, *building) || !self.may_dismantle(*building) {
                    return false;
                }
                self.replace(player, *building, None, *keep);
                true
            }
            Order::Stop { building, on } => {
                if !self.my_building(player, *building) {
                    return false;
                }
                if let Use::Construction(s) = &mut self.building_mut(*building).part {
                    s.settings.stopped = *on;
                    return true;
                }
                let works = self.building(*building).production().is_some();
                if works {
                    self.stop_site(*building, *on);
                }
                works
            }
            Order::Endless { building, on } => {
                let fits = self.my_building(player, *building) && self.building(*building).production().is_some();
                if fits {
                    self.production_mut(*building).endless = *on;
                }
                fits
            }
            Order::Geologist(flag) | Order::Scout(flag) => {
                if !self.mine(player, *flag) || self.as_flag(*flag).is_none() {
                    return false;
                }
                if matches!(order, Order::Scout(_)) { self.call_scout(*flag) } else { self.call_geologist(*flag) }
                true
            }
            Order::Evict(worker) => {
                let fits = self.mine(player, *worker) && self.as_worker(*worker).is_some();
                if fits {
                    self.evict(*worker);
                }
                fits
            }
            Order::Target { economy, item, amount } => {
                let c = class(*item);
                let fits = self.economy(*economy).is_some_and(|e| e.player == player && e.class == c && number(*item) < e.targets.len());
                if fits {
                    self.set_target(*economy, number(*item), *amount);
                }
                fits
            }
            Order::Policy { house, item, policy } => {
                let fits = self.my_building(player, *house) && self.is_warehouse(*house) && self.known_item(*item);
                if fits {
                    self.set_policy(*house, *item, *policy);
                }
                fits
            }
            Order::Queue { building, item, wanted } => {
                if !self.my_building(player, *building) {
                    return false;
                }
                if let Use::Construction(s) = &mut self.building_mut(*building).part
                    && let Some(q) = s.settings.queues.iter_mut().find(|q| q.0 == *item)
                {
                    q.2 = (*wanted).min(q.1);
                    return true;
                }
                let b = self.building(*building);
                let collects = b.production().is_some() || self.dock_of(*building).is_some();
                let (Some(n), true) = (b.queue(*item), collects) else { return false };
                self.want_in_queue(*building, n, *wanted);
                if let Some(d) = self.dock_of(*building) {
                    self.check_expedition(d);
                }
                true
            }
            Order::Priority { building, ware, priority } => {
                if !self.my_building(player, *building) {
                    return false;
                }
                let item = Item::Ware(*ware);
                if self.building(*building).queue(item).is_some() {
                    self.set_priority(*building, *ware, *priority);
                    return true;
                }
                if let Use::Construction(s) = &mut self.building_mut(*building).part
                    && let Some(q) = s.settings.queues.iter_mut().find(|q| q.0 == item)
                {
                    q.3 = *priority;
                    return true;
                }
                false
            }
            Order::Soldiers { building, wanted } => {
                if !self.my_building(player, *building) {
                    return false;
                }
                if let Use::Construction(s) = &mut self.building_mut(*building).part {
                    if let Some(s) = &mut s.settings.soldiers {
                        s.1 = (*wanted).min(s.0);
                    }
                    return true;
                }
                self.set_soldier_capacity(*building, *wanted);
                true
            }
            Order::Prefer { building, preference } => {
                if !self.my_building(player, *building) {
                    return false;
                }
                if let Use::Construction(s) = &mut self.building_mut(*building).part {
                    s.settings.preference = Some(*preference);
                    return true;
                }
                self.prefer_soldiers(*building, *preference);
                true
            }
            Order::DropSoldier { building, soldier } => {
                let fits = self.my_building(player, *building) && self.mine(player, *soldier) && self.as_soldier(*soldier).is_some();
                if fits {
                    self.drop_soldier(*building, *soldier);
                }
                fits
            }
            Order::Plan { house, kind, amount } => {
                let fits = self.my_building(player, *house) && self.is_warehouse(*house) && kind.index() < self.data.workers.len();
                if fits {
                    self.plan_workers(*house, *kind, *amount);
                }
                fits
            }
            Order::Attack { target, soldiers, take } => {
                let fits = self.as_building(*target).is_some();
                if fits {
                    self.attack(player, *target, soldiers, *take);
                }
                fits
            }
            Order::Peace { player: other, on } => {
                let peace = &mut self.players[usize::from(player)].peace;
                peace.retain(|p| p != other);
                if *on {
                    peace.push(*other);
                }
                true
            }
            Order::GiveUp => {
                if std::mem::replace(&mut self.players[usize::from(player)].gave_up, true) {
                    return false;
                }
                let time = self.time;
                if let Some(s) = self.script.as_mut().filter(|s| s.ending(player).is_none()) {
                    s.endings.push(crate::script::Ending { player, won: false, time, about: String::new() });
                }
                let all: Vec<Id> = self.things.iter().filter(|(_, t)| t.owner == player && matches!(t.what, What::Building(_) | What::Flag(_))).map(|t| t.0).collect();
                all.into_iter().for_each(|id| self.destroy_soon(id));
                true
            }
            Order::Expedition(building) => {
                if !self.my_building(player, *building) {
                    return false;
                }
                if let Use::Construction(s) = &mut self.building_mut(*building).part {
                    s.settings.expedition ^= true;
                    return true;
                }
                self.toggle_expedition(*building)
            }
            Order::Luggage { port, item, add } => self.my_building(player, *port) && self.known_item(*item) && self.expedition_item(*port, *item, *add),
            Order::Course { ship, dir } => {
                let fits = self.my_ship(player, *ship) && self.may_command(*ship) && dir.is_none_or(|d| self.open_water(*ship)[d as usize]);
                if fits {
                    self.set_course(*ship, *dir);
                }
                fits
            }
            Order::Around { ship, clockwise } => {
                let fits = self.my_ship(player, *ship) && self.may_command(*ship);
                if fits {
                    self.sail_around(*ship, *clockwise);
                }
                fits
            }
            Order::Sail { ship, goal } => self.my_ship(player, *ship) && self.may_command(*ship) && self.send_ship(*ship, *goal),
            Order::Land(ship) => self.my_ship(player, *ship) && self.land_here(*ship),
            Order::Return(ship) => self.my_ship(player, *ship) && self.cancel_voyage(*ship),
            Order::Sink(ship) => self.my_ship(player, *ship) && self.sink_ship(*ship),
            Order::Rename { id, name } => {
                const MOST: usize = 40;
                let name: String = name.trim().chars().filter(|c| !c.is_control()).take(MOST).collect();
                if name.is_empty() || !self.mine(player, *id) {
                    return false;
                }
                if self.as_ship(*id).is_some() {
                    self.ship_mut(*id).name = name;
                    return true;
                }
                let house = self.is_warehouse(*id) || self.as_market(*id).is_some();
                if house {
                    self.name_warehouse(*id, name);
                }
                house
            }
            Order::Fleet { fleet, ships } => {
                let fits = self.fleet(*fleet).is_some_and(|f| f.player == player);
                if fits {
                    self.set_fleet_target(*fleet, *ships);
                }
                fits
            }
            Order::Ferries { boats, ferries } => {
                let fits = self.boats.get(*boats).is_some_and(|b| b.player == player);
                if fits {
                    self.set_boats_target(*boats, *ferries);
                }
                fits
            }
            Order::Screen(screen) => self.see_screen(player, screen),
            Order::Read(tale) => self.tale_read(player, *tale),
            Order::Offer { market, to, gives, wants, batches } => {
                self.my_building(player, *market) && self.offer_trade(*market, *to, gives, wants, *batches).is_some()
            }
            Order::Deal { trade, deal } => self.deal(player, *trade, *deal),
            Order::Share { market, trade, item, wanted } => self.my_building(player, *market) && self.want_for_trade(player, *market, *trade, *item, *wanted),
        }
    }

    fn known_item(&self, item: Item) -> bool {
        match item {
            Item::Ware(w) => w.index() < self.data.wares.len(),
            Item::Worker(w) => w.index() < self.data.workers.len(),
        }
    }

    fn build_road(&mut self, player: u8, from: Pt, dirs: &[Dir], waterway: bool) -> bool {
        let mine = |s: &State, p: Pt| s.ground.flag(p).filter(|f| s.owner(*f) == player);
        let Some(start) = mine(self, from) else { return false };
        if dirs.is_empty() || dirs.len() > usize::from(u16::MAX) || (waterway && dirs.len() as u32 > self.longest_waterway) || !self.road_fits(player, from, dirs, waterway) {
            return false;
        }
        let to = dirs.iter().fold(from, |p, d| self.ground.next(p, *d));
        if to == from {
            return false;
        }
        let end = match mine(self, to) {
            Some(f) => f,
            None if self.ground.caps_for(player, to) & caps::FLAG != 0 => self.create_flag(player, to),
            None => return false,
        };
        self.create_road(start, end, dirs.to_vec(), waterway);
        true
    }

    /// What may be burnt.
    fn removable(&self, building: Id) -> bool {
        let b = self.building(building);
        !b.blocked && (b.site().is_some() || self.data.buildings[b.kind.index()].destructible)
    }

    pub fn may_dismantle(&self, building: Id) -> bool {
        let b = self.building(building);
        let d = &self.data.buildings[b.kind.index()];
        let enhanced = self.enhancement_of(b.kind).is_some_and(|e| !e.1.is_empty());
        !b.blocked && b.site().is_none() && d.destructible && (d.return_on_dismantle.is_some() || enhanced)
    }

    fn bulldoze(&mut self, id: Id, all: bool) -> bool {
        let mut todo = vec![id];
        let mut done = false;
        while let Some(id) = todo.pop() {
            let ends = |s: &State, f: Id| s.as_flag(f).is_some() && s.dead_end(f);
            match self.thing(id).map(|t| &t.what) {
                Some(What::Building(b)) => {
                    let flag = b.flag;
                    if !self.removable(id) {
                        return done;
                    }
                    self.destroy(id);
                    if all && ends(self, flag) {
                        todo.push(flag);
                    }
                }
                Some(What::Flag(f)) => {
                    if f.building.is_some_and(|b| !self.removable(b)) {
                        return done;
                    }
                    if all {
                        for r in f.roads.into_iter().flatten().rev() {
                            let Some(road) = self.as_road(r) else { continue };
                            let other = road.other(id);
                            self.destroy(r);
                            if ends(self, other) {
                                todo.push(other);
                            }
                        }
                    }
                    self.destroy(id);
                }
                Some(What::Road(r)) => {
                    let [a, b] = r.flags;
                    self.destroy(id);
                    if all {
                        while let Some(r) = self.road_between(a, b) {
                            self.destroy(r);
                        }
                        todo.extend([a, b].into_iter().filter(|f| ends(self, *f)));
                    }
                }
                _ => continue,
            }
            done = true;
        }
        done
    }

    pub(crate) fn enhance(&mut self, player: u8, building: Id, into: BuildingId, keep: bool) -> bool {
        if !self.players[usize::from(player)].buildings[into.index()] {
            return false;
        }
        let b = self.building(building);
        let next = |kind: BuildingId| self.data.buildings[kind.index()].enhancement.as_ref().map(|e| e.building);
        match &b.part {
            Use::Construction(s) => {
                let fits = next(s.becomes) == Some(into);
                if fits {
                    self.enhance_site(building);
                }
                fits
            }
            Use::Dismantling(_) => false,
            _ => {
                let fits = next(b.kind) == Some(into);
                if fits {
                    self.replace(player, building, Some(into), keep);
                }
                fits
            }
        }
    }

    /// The building becomes a site, for a better one or for none.
    pub(crate) fn replace(&mut self, player: u8, building: Id, into: Option<BuildingId>, keep: bool) {
        let b = self.building(building);
        let (at, was, former) = (b.at, b.meant(), b.former.clone());
        let mut workers = b.base.workers.clone();
        let mut wares: Vec<(WareId, u32)> = Vec::new();
        if let Some(w) = b.warehouse() {
            workers.extend(w.inside.iter().chain(&w.soldiers));
            if keep {
                wares = w.stocks(Class::Wares).into_iter().map(|(i, n)| (WareId(i as u16), n)).collect();
            }
        } else if keep {
            for q in &b.queues {
                if let (Item::Ware(w), true) = (q.item, q.filled() > 0) {
                    wares.push((w, q.filled()));
                }
            }
        }
        let settings = self.settings_of(building);
        // (nobody fetches from a house that is gone)
        let kept = workers.clone();
        if self.is_warehouse(building) {
            for w in &kept {
                self.warehouse_forgets(building, *w);
            }
        }
        let name = self.first_name(building);
        self.remove(building);
        let new = match into {
            Some(kind) => {
                let id = self.create_building(player, at, kind, true, former);
                self.goes_on_as(name, id);
                self.adopt_settings(id, &settings);
                self.add_spare(id, wares);
                self.note_deed(Deed::Placed { player, at, kind });
                Some(id)
            }
            None => {
                self.note_deed(Deed::Gone { player, at, kind: was, by: 0 });
                self.create_dismantling(player, at, former, wares)
            }
        };
        let Some(new) = new else { return };
        for w in kept {
            if self.as_worker(w).is_some() {
                self.set_location(w, Some(new));
            }
        }
    }

    /// What was set in the old building counts for the new one, as far as it
    /// has the same.
    fn adopt_settings(&mut self, site: Id, old: &crate::building::Settings) {
        let new = &mut self.site_mut(site).settings;
        new.stopped = old.stopped;
        new.preference = old.preference;
        new.policies = old.policies.clone();
        for q in &mut new.queues {
            if let Some(o) = old.queues.iter().find(|o| o.0 == q.0) {
                (q.2, q.3) = (o.2 * q.1 / o.1.max(1), o.3);
            }
        }
        if let (Some(n), Some(o)) = (&mut new.soldiers, old.soldiers) {
            n.1 = o.1 * n.0 / o.0.max(1);
        }
    }

    /// Which standing thing a click means: the flag, the building …
    pub fn thing_at(&self, p: Pt) -> Option<(Id, Kind)> {
        self.standing(p)
    }

    /// Names of the buildings it was before, the oldest first.
    pub fn history(&self, building: Id) -> Vec<BuildingId> {
        self.building(building).former.iter().filter_map(|f| if let Former::Building(b) = f { Some(*b) } else { None }).collect()
    }
}
