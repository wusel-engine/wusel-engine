// Copyright (C) 2002-2026 by the Widelands Development Team
//
// Ported from Widelands (https://github.com/widelands/widelands), commit 9746dcea8b5c
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! What all buildings have in common: their place, their flag, the queue at
//! the door, and the store of wares and workers that they wait for.

use crate::arena::Id;
use crate::economy::{Policy, Priority, Purpose, Supply};
use crate::ground::{Dir, Kind, Pt};
use crate::immovable::{NO_ANIMATION, animation};
use crate::market::Market;
use crate::military::Military;
use crate::player::News;
use crate::production::Production;
use crate::road::Base;
use crate::site::Site;
use crate::soldier::Preference;
use crate::state::{Class, State, What, class};
use crate::training::Training;
use crate::warehouse::Warehouse;
use serde::{Deserialize, Serialize};
use wusel_formats_wl::model::{BuildingId, BuildingKind, BuildingSize, ImmovableId, Item, WareId};
use wusel_formats_wl::program::AnimationId;

/// Milliseconds between two who leave a building.
const DOOR: u32 = 1000;

/// What was here before.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Former {
    Building(BuildingId),
    /// It was built over this.
    Nature(ImmovableId),
}

/// A store that is kept full.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Queue {
    pub item: Item,
    pub size: u32,
    /// The player may want less.
    pub wanted: u32,
    /// Wares. Workers are in the list.
    filled: u32,
    pub workers: Vec<Id>,
    pub request: Option<Id>,
    /// Milliseconds in which one is used up.
    interval: u32,
    /// In a market: what it is for.
    pub trade: Option<u32>,
}

impl Queue {
    pub(crate) fn new(item: Item, size: u32, filled: u32, interval: u32) -> Queue {
        Queue { item, size, wanted: size, filled, workers: Vec::new(), request: None, interval, trade: None }
    }

    pub fn filled(&self) -> u32 {
        match self.item {
            Item::Ware(_) => self.filled,
            Item::Worker(_) => self.workers.len() as u32,
        }
    }
}

/// What the player set, kept while a building is changed into another one.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settings {
    /// Size of the queue, how much is wanted, and how urgently.
    pub queues: Vec<(Item, u32, u32, Priority)>,
    pub stopped: bool,
    /// Soldiers: how many can be there, and how many shall.
    pub soldiers: Option<(u32, u32)>,
    pub preference: Option<Preference>,
    pub policies: Vec<(Item, Policy)>,
    /// Of a port: begin with an expedition as soon as it stands.
    pub expedition: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Use {
    Construction(Site),
    Dismantling(Site),
    Production(Production),
    Training(Production, Training),
    Military(Military),
    Warehouse(Warehouse),
    Market(Market),
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Building {
    pub base: Base,
    pub at: Pt,
    /// Building sites have kinds of their own.
    pub kind: BuildingId,
    pub flag: Id,
    pub former: Vec<Former>,
    pub animation: AnimationId,
    pub since: u32,
    /// Who waits at the door.
    pub leaving: Vec<Id>,
    door_free: u32,
    may_leave: Option<Id>,
    seeing: bool,
    /// When a worker was sent away.
    pub evicted: Option<u32>,
    pub(crate) defeated_by: Option<u8>,
    /// These players would rather burn it than take it.
    pub(crate) spare_by: Vec<u8>,
    pub queues: Vec<Queue>,
    priorities: Vec<(WareId, Priority)>,
    pub part: Use,
    /// A script does not want it to be taken down.
    pub blocked: bool,
    /// What it was at first ([`State::first_name`]).
    pub(crate) first: Option<Id>,
}

impl Building {
    pub fn warehouse(&self) -> Option<&Warehouse> {
        if let Use::Warehouse(w) = &self.part { Some(w) } else { None }
    }

    pub fn market(&self) -> Option<&Market> {
        if let Use::Market(m) = &self.part { Some(m) } else { None }
    }

    pub fn construction(&self) -> Option<&Site> {
        if let Use::Construction(s) = &self.part { Some(s) } else { None }
    }

    pub fn site(&self) -> Option<&Site> {
        if let Use::Construction(s) | Use::Dismantling(s) = &self.part { Some(s) } else { None }
    }

    pub fn production(&self) -> Option<&Production> {
        if let Use::Production(p) | Use::Training(p, _) = &self.part { Some(p) } else { None }
    }

    pub fn training(&self) -> Option<&Training> {
        if let Use::Training(_, t) = &self.part { Some(t) } else { None }
    }

    pub fn military(&self) -> Option<&Military> {
        if let Use::Military(m) = &self.part { Some(m) } else { None }
    }

    pub fn priority(&self, item: Item) -> Priority {
        let set = |w| self.priorities.iter().find(|p| p.0 == w).map(|p| p.1);
        if let Item::Ware(w) = item { set(w).unwrap_or(Priority::Normal) } else { Priority::Normal }
    }

    pub fn queue(&self, item: Item) -> Option<usize> {
        self.queues.iter().position(|q| q.item == item)
    }

    /// What it is, will be or was.
    pub fn meant(&self) -> BuildingId {
        self.site().map_or(self.kind, |s| s.becomes)
    }

    pub fn built_over(&self) -> Option<ImmovableId> {
        self.former.iter().find_map(|f| if let Former::Nature(i) = f { Some(*i) } else { None })
    }
}

macro_rules! part {
    ($($get:ident $change:ident $type:ident $($pattern:pat_param)|+ => $x:ident;)*) => {$(
        #[track_caller]
        pub(crate) fn $get(&self, id: Id) -> &$type {
            match &self.building(id).part {
                $($pattern)|+ => $x,
                _ => panic!(concat!("not in ", stringify!($get))),
            }
        }

        #[track_caller]
        pub(crate) fn $change(&mut self, id: Id) -> &mut $type {
            match &mut self.building_mut(id).part {
                $($pattern)|+ => $x,
                _ => panic!(concat!("not in ", stringify!($get))),
            }
        }
    )*};
}

impl State {
    part! {
        warehouse warehouse_mut Warehouse Use::Warehouse(x) => x;
        site site_mut Site Use::Construction(x) | Use::Dismantling(x) => x;
        production production_mut Production Use::Production(x) | Use::Training(x, _) => x;
        training training_mut Training Use::Training(_, x) => x;
        military military_mut Military Use::Military(x) => x;
    }

    pub fn port(&self, kind: BuildingId) -> bool {
        self.data.buildings[kind.index()].size == Some(BuildingSize::Port)
    }

    /// As [`crate::ground::caps`] has it.
    pub fn building_size(&self, kind: BuildingId) -> u8 {
        match self.data.buildings[kind.index()].size {
            None => 0,
            Some(BuildingSize::Small | BuildingSize::Mine) => 1,
            Some(BuildingSize::Medium) => 2,
            Some(BuildingSize::Big | BuildingSize::Port) => 3,
        }
    }

    /// The nodes under it, its door first.
    pub fn nodes_of(&self, at: Pt, kind: BuildingId) -> Vec<Pt> {
        let mut out = vec![at];
        if self.building_size(kind) == 3 {
            out.extend([Dir::W, Dir::NW, Dir::NE].map(|d| self.ground.next(at, d)));
        }
        out
    }

    /// Puts it up at once; what is in the way goes.
    pub(crate) fn create_building(&mut self, owner: u8, at: Pt, kind: BuildingId, construct: bool, former: Vec<Former>) -> Id {
        let data = self.data.clone();
        let d = &data.buildings[kind.index()];
        let mut all = Vec::new();
        let known = |f: &Former, a| matches!(f, Former::Nature(i) if data.immovables[i.index()].object.attributes.binary_search(&a).is_ok());
        if let Some(a) = d.built_over
            && !former.iter().any(|f| known(f, a))
            && let Some(i) = self.ground[at].standing.and_then(|s| self.as_immovable(s.id))
        {
            all.push(Former::Nature(i.kind));
        }
        all.extend(former);
        let shown = if construct { data.building("constructionsite").expect("building sites") } else { kind };
        let part = if construct {
            Use::Construction(self.new_site(owner, kind, &all))
        } else {
            match &d.kind {
                BuildingKind::ProductionSite(p) => Use::Production(Production::new(p)),
                BuildingKind::TrainingSite(p, t) => Use::Training(Production::new(p), Training::new(p, t)),
                BuildingKind::MilitarySite(m) => Use::Military(Military::new(m)),
                BuildingKind::Warehouse(_) => Use::Warehouse(self.new_warehouse(owner, kind)),
                _ => Use::Market(self.new_market(owner)),
            }
        };
        self.put_up(owner, at, shown, kind, part, all)
    }

    /// `kind` is what it looks like, `meant` how big it is.
    pub(crate) fn put_up(&mut self, owner: u8, at: Pt, kind: BuildingId, meant: BuildingId, part: Use, former: Vec<Former>) -> Id {
        let door = self.ground.next(at, Dir::SE);
        let nodes = self.nodes_of(at, meant);
        for p in &nodes {
            if let Some(old) = self.ground[*p].standing {
                self.remove(old.id);
            }
        }
        let flag = match self.ground.flag(door) {
            Some(f) => f,
            None => self.create_flag(owner, door),
        };
        let time = self.time;
        let building = Building {
            base: Base::default(),
            at,
            kind,
            flag,
            former,
            animation: NO_ANIMATION,
            since: time,
            leaving: Vec::new(),
            door_free: time,
            may_leave: None,
            seeing: false,
            evicted: None,
            defeated_by: None,
            spare_by: Vec::new(),
            blocked: false,
            first: None,
            queues: Vec::new(),
            priorities: Vec::new(),
            part,
        };
        let id = self.add(owner, What::Building(Box::new(building)));
        let size = self.building_size(meant).max(1);
        for p in nodes {
            self.place(id, p, Kind::Building, size, false);
        }
        self.attach_building(flag, id);
        self.show_empty(id);
        match self.building(id).part {
            Use::Construction(_) | Use::Dismantling(_) => self.begin_site(id),
            Use::Production(_) => self.begin_production(id),
            Use::Training(..) => {
                self.begin_production(id);
                self.begin_training(id);
            }
            Use::Military(_) => self.begin_military(id),
            Use::Warehouse(_) => self.begin_warehouse(id),
            Use::Market(_) => self.begin_market(id),
        }
        id
    }

    pub(crate) fn burns(&self, id: Id) -> bool {
        let b = self.building(id);
        match &b.part {
            Use::Construction(s) => s.done < s.steps && (s.done > 0 || (b.built_over().is_none() && s.stages < b.former.len() as u32)),
            Use::Dismantling(s) => s.done < s.steps,
            _ => true,
        }
    }

    pub(crate) fn clean_building(&mut self, id: Id) {
        match &self.building(id).part {
            Use::Construction(_) | Use::Dismantling(_) => self.clean_site(id),
            Use::Production(_) => self.clean_production(id),
            Use::Training(..) => {
                self.clean_training(id);
                self.clean_production(id);
            }
            Use::Military(_) => self.clean_military(id),
            Use::Warehouse(_) => self.clean_warehouse(id),
            Use::Market(_) => self.clean_market(id),
        }
        for n in 0..self.building(id).queues.len() {
            self.close_queue(id, n);
        }
        self.see_around(id, false);
        if let Some(winner) = self.building(id).defeated_by {
            self.count_defeat(id, winner);
        }
        let (flag, at, meant) = (self.building(id).flag, self.building(id).at, self.building(id).meant());
        self.detach_building(flag);
        for p in self.nodes_of(at, meant) {
            self.ground.take(p, id);
        }
        self.release_workers(id);
        self.after_site(id);
    }

    // ------------------------------------------------------------ economies

    pub(crate) fn building_leaves_economy(&mut self, id: Id, c: Class) {
        let Some(e) = self.economy_of(id, c) else { return };
        for n in 0..self.building(id).queues.len() {
            let q = &self.building(id).queues[n];
            if class(q.item) != c {
                continue;
            }
            let (item, filled, request) = (q.item, q.filled, q.request);
            if let Item::Ware(w) = item {
                self.economy_remove(e, w.index(), filled);
            }
            if let Some(r) = request {
                self.set_request_economy(r, None);
            }
        }
        for r in self.requests_of(id, c) {
            self.set_request_economy(r, None);
        }
        for (w, n) in self.spare_wares(id, c) {
            self.economy_remove(e, w.index(), n);
        }
        if self.building(id).warehouse().is_some() {
            self.economy_remove_warehouse(e, id);
            self.remove_supply(e, Supply::Stock(id));
            for (n, count) in self.warehouse(id).stocks(c) {
                self.economy_remove(e, n, count);
            }
        }
    }

    pub(crate) fn building_joins_economy(&mut self, id: Id, c: Class) {
        let Some(e) = self.economy_of(id, c) else { return };
        for n in 0..self.building(id).queues.len() {
            let q = &self.building(id).queues[n];
            if class(q.item) != c {
                continue;
            }
            let (item, filled, request) = (q.item, q.filled, q.request);
            if let Item::Ware(w) = item {
                self.economy_add(e, w.index(), filled, None);
            }
            if let Some(r) = request {
                self.set_request_economy(r, Some(e));
            }
        }
        for r in self.requests_of(id, c) {
            self.set_request_economy(r, Some(e));
        }
        for (w, n) in self.spare_wares(id, c) {
            self.economy_add(e, w.index(), n, None);
        }
        if self.building(id).warehouse().is_some() {
            let other = self.economy_of(id, if c == Class::Wares { Class::Workers } else { Class::Wares });
            for (n, count) in self.warehouse(id).stocks(c) {
                self.economy_add(e, n, count, other);
            }
            self.add_supply(e, Supply::Stock(id));
            self.economy_add_warehouse(e, id);
        }
    }

    /// Everything it asks for besides its queues.
    fn requests_of(&self, id: Id, c: Class) -> Vec<Id> {
        let mut out = Vec::new();
        match &self.building(id).part {
            Use::Construction(s) | Use::Dismantling(s) => out.extend(s.request),
            Use::Production(p) => out.extend(p.positions.iter().filter_map(|p| p.request)),
            Use::Training(p, t) => {
                out.extend(p.positions.iter().filter_map(|p| p.request));
                out.extend(t.request);
            }
            Use::Military(m) => out.extend(m.request),
            Use::Warehouse(w) => {
                out.extend(w.request);
                out.extend(w.plans.iter().flat_map(|p| p.requests.iter().copied()));
            }
            Use::Market(m) => out.extend(m.request()),
        }
        out.retain(|r| self.request(*r).is_some_and(|r| class(r.item) == c));
        out
    }

    fn spare_wares(&self, id: Id, c: Class) -> Vec<(WareId, u32)> {
        match &self.building(id).part {
            Use::Construction(s) | Use::Dismantling(s) if c == Class::Wares => s.spare.clone(),
            Use::Market(m) if c == Class::Wares => m.out().iter().map(|w| (*w, 1)).collect(),
            _ => Vec::new(),
        }
    }

    // ------------------------------------------------------------ queues

    pub(crate) fn add_queue(&mut self, id: Id, item: Item, size: u32, filled: u32, interval: u32) {
        let b = self.building_mut(id);
        b.queues.push(Queue::new(item, size, filled, interval));
        let n = b.queues.len() - 1;
        if let (Item::Ware(w), Some(e)) = (item, self.economy_of(id, Class::Wares)) {
            self.economy_add(e, w.index(), filled, None);
        }
        self.update_queue(id, n);
    }

    pub(crate) fn add_trade_queue(&mut self, id: Id, item: Item, size: u32, trade: u32) {
        self.building_mut(id).queues.push(Queue { trade: Some(trade), ..Queue::new(item, size, 0, 0) });
        let n = self.building(id).queues.len() - 1;
        self.update_queue(id, n);
    }

    pub(crate) fn update_queue(&mut self, id: Id, n: usize) {
        let q = &self.building(id).queues[n];
        let (item, missing, request, interval) = (q.item, q.wanted.saturating_sub(q.filled()), q.request, q.interval);
        if missing == 0 {
            if let Some(r) = request {
                self.building_mut(id).queues[n].request = None;
                self.drop_request(r);
            }
            return;
        }
        let r = match request {
            Some(r) => r,
            None => {
                let r = self.create_request(id, item, Purpose::Queue(n as u8));
                self.request_mut(r).exact = true;
                self.building_mut(id).queues[n].request = Some(r);
                r
            }
        };
        self.set_request_count(r, missing);
        self.set_request_interval(r, interval);
    }

    fn close_queue(&mut self, id: Id, n: usize) {
        if let Some(r) = self.building_mut(id).queues[n].request.take() {
            self.drop_request(r);
        }
        let q = &mut self.building_mut(id).queues[n];
        let (item, filled) = (q.item, std::mem::take(&mut q.filled));
        (q.size, q.wanted) = (0, 0);
        q.workers.clear();
        if let (Item::Ware(w), Some(e)) = (item, self.economy_of(id, Class::Wares)) {
            self.economy_remove(e, w.index(), filled);
        }
    }

    pub(crate) fn remove_queue(&mut self, id: Id, n: usize) {
        self.close_queue(id, n);
        self.building_mut(id).queues.remove(n);
        for i in n..self.building(id).queues.len() {
            if let Some(r) = self.building(id).queues[i].request {
                self.request_mut(r).purpose = Purpose::Queue(i as u8);
            }
        }
    }

    pub(crate) fn fill_queue(&mut self, id: Id, n: usize, filled: u32) {
        let q = &self.building(id).queues[n];
        let filled = filled.min(q.size);
        let old = q.filled();
        match q.item {
            Item::Ware(w) => {
                self.building_mut(id).queues[n].filled = filled;
                if let Some(e) = self.economy_of(id, Class::Wares) {
                    if filled > old {
                        self.economy_add(e, w.index(), filled - old, None);
                    } else {
                        self.economy_remove(e, w.index(), old - filled);
                    }
                }
            }
            Item::Worker(kind) => {
                let (at, owner) = (self.building(id).at, self.owner(id));
                for _ in old..filled {
                    let w = self.create_worker(owner, kind, at, Some(id));
                    self.wait_there(w, NO_ANIMATION, -1);
                    self.building_mut(id).queues[n].workers.push(w);
                }
                for _ in filled..old {
                    let w = self.building_mut(id).queues[n].workers.remove(0);
                    self.destroy_soon(w);
                }
            }
        }
        self.update_queue(id, n);
    }

    /// One is used up and will not be needed again.
    pub(crate) fn shrink_queue(&mut self, id: Id, n: usize) {
        let q = &mut self.building_mut(id).queues[n];
        q.size -= 1;
        q.wanted = q.wanted.saturating_sub(1);
        q.filled -= 1;
        if let (Item::Ware(w), Some(e)) = (q.item, self.economy_of(id, Class::Wares)) {
            self.economy_remove(e, w.index(), 1);
        }
        self.update_queue(id, n);
    }

    pub(crate) fn grow_queue(&mut self, id: Id, n: usize, by: u32) {
        let q = &mut self.building_mut(id).queues[n];
        q.size += by;
        q.wanted += by;
        self.update_queue(id, n);
    }

    pub(crate) fn want_in_queue(&mut self, id: Id, n: usize, wanted: u32) {
        let q = &mut self.building_mut(id).queues[n];
        q.wanted = wanted.min(q.size);
        let too_many = q.workers.split_off(q.workers.len().min(q.wanted as usize));
        self.update_queue(id, n);
        for w in too_many.into_iter().rev() {
            if self.has_task(w, |t| matches!(t, crate::bob::Task::Errand(_))) {
                self.signal(w, crate::bob::Signal::Trade);
                continue;
            }
            self.reset_tasks(w);
            self.start_leave(w, true);
        }
        self.training_changed(id);
    }

    pub(crate) fn queue_gets(&mut self, id: Id, n: usize, worker: Option<Id>) {
        match worker {
            None => {
                let filled = self.building(id).queues[n].filled;
                self.fill_queue(id, n, filled + 1);
            }
            Some(w) => {
                if self.worker(w).location != Some(id) {
                    self.set_location(w, Some(id));
                }
                self.wait_there(w, NO_ANIMATION, -1);
                self.building_mut(id).queues[n].workers.push(w);
                self.update_queue(id, n);
            }
        }
        if self.building(id).site().is_some() {
            self.site_gets_ware(id);
        } else if let Some(d) = self.dock_of(id) {
            self.check_expedition(d);
        } else if self.as_market(id).is_some() {
            self.try_batch(id);
        }
    }

    pub(crate) fn set_priority(&mut self, id: Id, ware: WareId, priority: Priority) {
        let all = &mut self.building_mut(id).priorities;
        match all.iter_mut().find(|p| p.0 == ware) {
            Some(p) => p.1 = priority,
            None => all.push((ware, priority)),
        }
    }

    // ------------------------------------------------------------ what the player set

    pub(crate) fn settings_of(&self, id: Id) -> Settings {
        let b = self.building(id);
        let mut s = Settings::default();
        let queues = |s: &mut Settings| {
            s.queues = b.queues.iter().map(|q| (q.item, q.size, if q.wanted == 0 { q.size } else { q.wanted }, b.priority(q.item))).collect();
        };
        match &b.part {
            Use::Construction(site) => s = site.settings.clone(),
            Use::Production(p) => {
                queues(&mut s);
                s.stopped = p.stopped;
            }
            Use::Training(p, t) => {
                queues(&mut s);
                (s.stopped, s.soldiers, s.preference) = (p.stopped, Some((t.most, t.capacity)), Some(t.preference));
            }
            Use::Military(m) => (s.soldiers, s.preference) = (Some((m.most, m.capacity)), Some(m.preference)),
            Use::Warehouse(w) => {
                (s.soldiers, s.preference) = (Some((w.most, w.garrison)), Some(w.preference));
                s.policies = w.policies();
            }
            _ => {}
        }
        s
    }

    pub(crate) fn apply_settings(&mut self, id: Id, s: &Settings) {
        for (item, size, wanted, priority) in &s.queues {
            let Some(n) = self.building(id).queue(*item) else { continue };
            let most = self.building(id).queues[n].size;
            if wanted != size {
                self.want_in_queue(id, n, wanted * most / size.max(&1));
            }
            if let (Item::Ware(w), true) = (item, *priority != Priority::Normal) {
                self.set_priority(id, *w, *priority);
            }
        }
        match &mut self.building_mut(id).part {
            Use::Construction(site) => site.settings = s.clone(),
            Use::Production(p) | Use::Training(p, _) => p.stopped = s.stopped,
            _ => {}
        }
        if let Some(p) = s.preference {
            self.prefer_soldiers(id, p);
        }
        if let Some((most, wanted)) = s.soldiers
            && let Some((_, new)) = self.soldier_capacity(id)
        {
            let wanted = if self.building(id).warehouse().is_some() { wanted } else { (wanted * new).checked_div(most).unwrap_or(new) };
            self.set_soldier_capacity(id, wanted);
        }
        for (item, policy) in &s.policies {
            self.set_policy(id, *item, *policy);
        }
        if s.expedition && self.dock_of(id).is_some_and(|d| !self.dock(d).collecting) {
            self.toggle_expedition(id);
        }
    }

    // ------------------------------------------------------------ looks

    pub(crate) fn show_building(&mut self, id: Id, animation: AnimationId) {
        let time = self.time;
        let b = self.building_mut(id);
        (b.animation, b.since) = (animation, time);
    }

    pub(crate) fn building_animation(&self, id: Id, name: &str) -> AnimationId {
        animation(&self.data.buildings[self.building(id).kind.index()].object, name)
    }

    pub(crate) fn show_empty(&mut self, id: Id) {
        let mut a = self.building_animation(id, "unoccupied");
        if a == NO_ANIMATION {
            a = self.building_animation(id, "idle");
        }
        self.show_building(id, a);
    }

    pub(crate) fn see_around(&mut self, id: Id, on: bool) {
        let b = self.building_mut(id);
        if std::mem::replace(&mut b.seeing, on) == on {
            return;
        }
        let (at, kind, owner) = (b.at, b.kind, self.owner(id));
        let radius = self.data.buildings[kind.index()].vision();
        if on {
            self.see(owner, at, radius);
        } else {
            self.unsee(owner, at, radius);
        }
    }

    // ------------------------------------------------------------ people

    /// `false`: it has to wait for the door.
    pub(crate) fn may_leave(&mut self, id: Id, worker: Id) -> bool {
        let time = self.time;
        let b = self.building_mut(id);
        if b.may_leave == Some(worker) {
            b.may_leave = None;
            return true;
        }
        if b.leaving.is_empty() {
            if b.door_free <= time {
                b.door_free = time + DOOR;
                return true;
            }
            let wait = b.door_free - time;
            self.act_in(id, wait);
        }
        self.building_mut(id).leaving.push(worker);
        false
    }

    fn open_door(&mut self, id: Id) {
        let time = self.time;
        if self.building(id).door_free > time {
            return;
        }
        while !self.building(id).leaving.is_empty() {
            let worker = self.building_mut(id).leaving.remove(0);
            let waits = |t: &crate::bob::Task| matches!(t, crate::bob::Task::Leave { building, .. } if *building == id);
            if self.as_bob(worker).is_some_and(|b| b.tasks.iter().any(waits)) {
                let b = self.building_mut(id);
                (b.may_leave, b.door_free) = (Some(worker), time + DOOR);
                self.signal(worker, crate::bob::Signal::Wakeup);
                if !self.building(id).leaving.is_empty() {
                    self.act_in(id, DOOR);
                }
                return;
            }
        }
        self.building_mut(id).door_free = time;
    }

    pub(crate) fn act_building(&mut self, id: Id) {
        self.open_door(id);
        match self.building(id).part {
            Use::Production(_) => self.act_production(id),
            Use::Training(..) => {
                self.act_production(id);
                self.update_training_request(id, true);
            }
            Use::Military(_) => self.act_military(id),
            Use::Warehouse(_) => self.act_warehouse(id),
            _ => {}
        }
    }

    pub(crate) fn building_gets(&mut self, id: Id, worker: Id) {
        let builder = self.tribe(self.owner(id)).builder;
        let site = self.building(id).site().is_some();
        if site || self.worker(worker).kind != builder {
            self.see_around(id, true);
        }
        if site {
            self.site_gets_worker(id, worker);
        } else if self.building(id).training().is_some() && self.worker(worker).soldier.is_some() {
            self.training_gets(id, worker);
        }
    }

    pub(crate) fn building_loses(&mut self, id: Id, worker: Id) {
        let place = self.free_position(id, worker);
        let b = self.building_mut(id);
        if let Some(i) = b.base.workers.iter().position(|w| *w == worker) {
            b.base.workers.swap_remove(i);
        }
        if b.base.workers.is_empty() && b.warehouse().is_none() {
            self.see_around(id, false);
        }
        for q in &mut self.building_mut(id).queues {
            q.workers.retain(|w| *w != worker);
        }
        if let Some(n) = place {
            self.refill_position(id, n);
        }
        let soldier = self.worker(worker).soldier.is_some();
        match self.building(id).part {
            Use::Military(_) if soldier => self.military_loses(id, worker),
            Use::Training(..) if soldier => self.training_loses(id, worker),
            Use::Market(_) => self.market_loses(id, worker),
            _ => {}
        }
    }

    pub(crate) fn worker_evicted(&mut self, id: Id) {
        self.show_empty(id);
        let time = self.time;
        self.building_mut(id).evicted = Some(time);
        if self.building(id).site().is_some() {
            self.builder_evicted(id);
        }
    }

    /// What this worker does next. `false`: it just waits inside.
    pub(crate) fn building_work(&mut self, id: Id, worker: Id, success: bool) -> bool {
        match self.building(id).part {
            Use::Construction(_) => self.construct(id, worker),
            Use::Dismantling(_) => self.dismantle(id, worker),
            Use::Production(_) | Use::Training(..) => self.produce(id, worker, success),
            Use::Military(_) => self.guard(id, worker),
            Use::Market(_) => self.market_work(id, worker),
            _ => {
                self.done(worker);
                true
            }
        }
    }

    /// Something for it lies at the flag. `true`: somebody will come.
    pub(crate) fn fetch_for_building(&mut self, id: Id) -> bool {
        match self.building(id).part {
            Use::Construction(_) => self.site_mut(id).fetch += 1,
            Use::Production(_) | Use::Training(..) => self.production_mut(id).fetch += 1,
            Use::Warehouse(_) => return self.warehouse_fetches(id),
            Use::Market(_) => {
                self.market_fetches(id);
                return true;
            }
            _ => return false,
        }
        let worker = match &self.building(id).part {
            Use::Construction(s) => s.builder,
            _ => self.production(id).main_worker(),
        };
        if let Some(w) = worker {
            self.update_work(w);
        }
        true
    }

    /// Is at work inside.
    pub(crate) fn present(&self, id: Id, worker: Id) -> bool {
        let (Some(b), Some(w)) = (self.as_bob(worker), self.as_worker(worker)) else { return false };
        w.location == Some(id) && b.at == self.building(id).at && matches!(b.tasks.last(), Some(crate::bob::Task::Work(_)))
    }

    pub(crate) fn message_from(&mut self, id: Id, news: News) {
        let at = self.building(id).at;
        self.tell(self.owner(id), news, Some(at));
    }
}
