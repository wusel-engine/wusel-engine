// Copyright (C) 2002-2026 by the Widelands Development Team
//
// Ported from Widelands (https://github.com/widelands/widelands), commit 9746dcea8b5c
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Buildings that are put up, enhanced or taken apart by a builder.

use crate::arena::Id;
use crate::bob::Task;
use crate::building::{Former, Settings, Use};
use crate::economy::Purpose;
use crate::ground::{Dir, Pt};
use crate::scripted::Deed;
use crate::state::{Class, Note, State};
use serde::{Deserialize, Serialize};
use wusel_formats_wl::model::{BuildingId, BuildingKind, Item, Sound, WareId, Wares};
use wusel_formats_wl::program::FULL;

/// Milliseconds for each ware.
pub const BUILD: u32 = 30_000;
pub const TAKE_APART: u32 = 45_000;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Site {
    /// Or what it was.
    pub becomes: BuildingId,
    pub builder: Option<Id>,
    pub(crate) request: Option<Id>,
    pub steps: u32,
    pub done: u32,
    pub working: bool,
    pub ready_at: u32,
    left: u32,
    /// Wares of the old building that nobody needs here.
    pub(crate) spare: Vec<(WareId, u32)>,
    pub(crate) fetch: u32,
    /// Enhanced so many times while it was being built.
    pub stages: u32,
    /// For the stock when it is finished.
    pub(crate) wares: Vec<(WareId, u32)>,
    pub(crate) workers: Vec<Id>,
    pub settings: Settings,
}

impl Site {
    /// Of 65,536.
    pub fn progress(&self, time: u32, step: u32) -> u32 {
        let this = match (self.working, self.builder) {
            (true, Some(_)) => step - self.ready_at.saturating_sub(time).min(step),
            (true, None) => step - self.left.min(step),
            _ => 0,
        };
        let total = (u64::from(this) << 16) / u64::from(step) + (u64::from(self.done) << 16);
        (total / u64::from(self.steps.max(1))).min(1 << 16) as u32
    }
}

/// Adds up two lists of wares.
fn add_wares(all: &mut Wares, more: &Wares) {
    for (w, n) in more {
        match all.iter_mut().find(|a| a.0 == *w) {
            Some(a) => a.1 += n,
            None => all.push((*w, *n)),
        }
    }
}

impl State {
    pub(crate) fn new_site(&mut self, _owner: u8, becomes: BuildingId, _former: &[Former]) -> Site {
        Site { becomes, settings: self.first_settings(becomes), ..Default::default() }
    }

    fn first_settings(&self, kind: BuildingId) -> Settings {
        let mut s = Settings::default();
        let queues = |inputs: &[(Item, u32)]| inputs.iter().map(|(i, n)| (*i, *n, *n, crate::economy::Priority::Normal)).collect();
        match &self.data.buildings[kind.index()].kind {
            BuildingKind::ProductionSite(p) => s.queues = queues(&p.inputs),
            BuildingKind::TrainingSite(p, t) => {
                s.queues = queues(&p.inputs);
                s.soldiers = Some((t.soldier_capacity, t.soldier_capacity));
            }
            BuildingKind::MilitarySite(m) => s.soldiers = Some((m.max_soldiers, m.max_soldiers)),
            _ => {}
        }
        s
    }

    /// What it costs from the last of the former buildings on.
    fn cost_after(&self, becomes: BuildingId, former: &[Former]) -> Wares {
        let d = &self.data.buildings[becomes.index()];
        if former.iter().any(|f| matches!(f, Former::Building(_))) { self.enhancement_of(becomes).map(|e| e.0).unwrap_or_default() } else { d.buildcost.clone().unwrap_or_default() }
    }

    /// The price of making it out of the building before, and what comes
    /// back of that.
    pub(crate) fn enhancement_of(&self, kind: BuildingId) -> Option<(Wares, Wares)> {
        let from = self.data.buildings[kind.index()].enhanced_from?;
        let e = self.data.buildings[from.index()].enhancement.as_ref()?;
        Some((e.cost.clone(), e.return_on_dismantle.clone()))
    }

    /// What taking a building apart brings.
    pub(crate) fn returned_wares(&self, former: &[Former]) -> Wares {
        let mut all = Wares::new();
        let buildings = former.iter().filter_map(|f| if let Former::Building(b) = f { Some(*b) } else { None });
        for (i, b) in buildings.enumerate() {
            let back = if i == 0 { self.data.buildings[b.index()].return_on_dismantle.clone() } else { self.enhancement_of(b).map(|e| e.1) };
            add_wares(&mut all, &back.unwrap_or_default());
        }
        all
    }

    pub(crate) fn begin_site(&mut self, id: Id) {
        let at = self.building(id).at;
        let path = "sound/create_construction_site".into();
        self.note(Note::Sound { at, sound: Sound { path, priority: FULL, allow_multiple: true } });
        self.request_builder(id);
        let former = self.building(id).former.clone();
        let becomes = self.site(id).becomes;
        if let Use::Construction(_) = self.building(id).part {
            for (w, n) in self.cost_after(becomes, &former) {
                self.add_queue(id, Item::Ware(w), n, 0, BUILD);
                self.site_mut(id).steps += n;
            }
        } else {
            for (w, n) in self.returned_wares(&former) {
                self.add_queue(id, Item::Ware(w), n, n, 0);
                self.site_mut(id).steps += n;
            }
        }
    }

    pub(crate) fn create_dismantling(&mut self, owner: u8, at: Pt, former: Vec<Former>, spare: Vec<(WareId, u32)>) -> Option<Id> {
        let was = former.iter().rev().find_map(|f| if let Former::Building(b) = f { Some(*b) } else { None })?;
        let kind = self.data.building("dismantlesite")?;
        let site = Site { becomes: was, ..Default::default() };
        let id = self.put_up(owner, at, kind, was, Use::Dismantling(site), former);
        self.add_spare(id, spare);
        Some(id)
    }

    /// Wares that the builder brings out first.
    pub(crate) fn add_spare(&mut self, id: Id, wares: Vec<(WareId, u32)>) {
        for (w, n) in wares {
            if let Some(e) = self.economy_of(id, Class::Wares) {
                self.economy_add(e, w.index(), n, None);
            }
            self.site_mut(id).spare.push((w, n));
        }
    }

    fn request_builder(&mut self, id: Id) {
        let builder = self.tribe(self.owner(id)).builder;
        let r = self.create_request(id, Item::Worker(builder), Purpose::Builder);
        self.site_mut(id).request = Some(r);
    }

    pub(crate) fn builder_came(&mut self, id: Id, worker: Id) {
        let s = self.site_mut(id);
        (s.builder, s.request) = (Some(worker), None);
        self.start_work(worker);
    }

    pub(crate) fn builder_evicted(&mut self, id: Id) {
        let time = self.time;
        let s = self.site_mut(id);
        s.builder = None;
        s.left = s.ready_at.saturating_sub(time);
        self.request_builder(id);
    }

    pub(crate) fn site_gets_worker(&mut self, id: Id, worker: Id) {
        let time = self.time;
        let s = self.site_mut(id);
        if s.working {
            s.ready_at = time + s.left;
        } else {
            self.stand(worker);
        }
    }

    pub(crate) fn site_gets_ware(&mut self, id: Id) {
        if let Use::Construction(s) = &self.building(id).part
            && !s.working
            && let Some(b) = s.builder
        {
            self.update_work(b);
        }
    }

    /// Already while it is being built it shall become the next better one.
    pub(crate) fn enhance_site(&mut self, id: Id) {
        let old = self.site(id).becomes;
        let Some(e) = self.data.buildings[old.index()].enhancement.clone() else { return };
        let settings = self.site(id).settings.clone();
        self.building_mut(id).former.push(Former::Building(old));
        let s = self.site_mut(id);
        (s.becomes, s.stages) = (e.building, s.stages + 1);
        for (w, n) in e.cost {
            match self.building(id).queue(Item::Ware(w)) {
                Some(q) => self.grow_queue(id, q, n),
                None => self.add_queue(id, Item::Ware(w), n, 0, BUILD),
            }
            self.site_mut(id).steps += n;
        }
        // what was set stays, as far as it fits
        let mut new = self.first_settings(e.building);
        new.stopped = settings.stopped;
        new.preference = settings.preference;
        for q in &mut new.queues {
            if let Some(o) = settings.queues.iter().find(|o| o.0 == q.0) {
                (q.2, q.3) = (o.2 * q.1 / o.1.max(1), o.3);
            }
        }
        if let (Some(n), Some(o)) = (&mut new.soldiers, settings.soldiers) {
            n.1 = o.1 * n.0 / o.0.max(1);
        }
        self.site_mut(id).settings = new;
    }

    fn take_out(&mut self, id: Id, worker: Id, kind: WareId, spare: usize) {
        let s = &mut self.site_mut(id).spare;
        s[spare].1 -= 1;
        s.retain(|s| s.1 > 0);
        if let Some(e) = self.economy_of(id, Class::Wares) {
            self.economy_remove(e, kind.index(), 1);
        }
        let ware = self.create_ware(kind);
        self.start_dropoff(worker, ware);
    }

    fn not_the_builder(&mut self, id: Id, worker: Id) -> bool {
        if self.site(id).builder == Some(worker) {
            return false;
        }
        self.done(worker);
        self.start_leave(worker, true);
        true
    }

    pub(crate) fn construct(&mut self, id: Id, worker: Id) -> bool {
        if self.not_the_builder(id, worker) {
            return true;
        }
        let time = self.time;
        let work = self.worker_animation(worker, "work");
        if self.site(id).steps == 0 {
            self.destroy_soon(id);
        }
        if self.site(id).working {
            if time < self.site(id).ready_at {
                self.wait_there(worker, work, (self.site(id).ready_at - time) as i32);
                return true;
            }
            let s = self.site_mut(id);
            (s.done, s.working) = (s.done + 1, false);
            if s.done >= s.steps {
                self.destroy_soon(id);
            }
        }
        if self.site(id).fetch > 0 {
            self.site_mut(id).fetch -= 1;
            self.push(worker, Task::Fetch { been: false });
            return true;
        }
        if let Some((kind, _)) = self.site(id).spare.first().copied() {
            self.take_out(id, worker, kind, 0);
            return true;
        }
        let queues = &self.building(id).queues;
        if let Some(n) = queues.iter().position(|q| q.filled() > q.wanted) {
            let (item, filled) = (queues[n].item, queues[n].filled());
            self.fill_queue(id, n, filled - 1);
            if let Item::Ware(kind) = item {
                let ware = self.create_ware(kind);
                self.start_dropoff(worker, ware);
            }
            return true;
        }
        if self.site(id).done < self.site(id).steps
            && let Some(n) = queues.iter().position(|q| q.filled() > 0)
        {
            if let Item::Ware(kind) = queues[n].item {
                self.consumed(self.owner(id), kind);
            }
            self.shrink_queue(id, n);
            let s = self.site_mut(id);
            (s.working, s.ready_at) = (true, time + BUILD);
            self.wait_there(worker, work, BUILD as i32);
            return true;
        }
        self.stand(worker);
        self.bob_acts(worker, 2000);
        true
    }

    pub(crate) fn dismantle(&mut self, id: Id, worker: Id) -> bool {
        if self.not_the_builder(id, worker) {
            return true;
        }
        let time = self.time;
        let work = self.worker_animation(worker, "work");
        // one of each kind in turn
        if !self.site(id).spare.is_empty() {
            let (kind, _) = self.site(id).spare[0];
            self.site_mut(id).spare.rotate_left(1);
            let last = self.site(id).spare.len() - 1;
            self.take_out(id, worker, kind, last);
            return true;
        }
        if self.site(id).steps == 0 {
            self.destroy_soon(id);
        }
        if self.site(id).working {
            if time < self.site(id).ready_at {
                self.wait_there(worker, work, (self.site(id).ready_at - time) as i32);
                return true;
            }
            self.site_mut(id).done += 1;
            if let Some(n) = self.building(id).queues.iter().position(|q| q.filled() > 0)
                && let Item::Ware(kind) = self.building(id).queues[n].item
            {
                self.shrink_queue(id, n);
                self.produced(self.owner(id), kind);
                self.site_mut(id).working = false;
                let ware = self.create_ware(kind);
                self.start_dropoff(worker, ware);
                return true;
            }
        }
        if self.site(id).done >= self.site(id).steps {
            self.destroy_soon(id);
            self.done(worker);
            self.start_move(worker, Dir::SE, true);
            self.set_location(worker, None);
        } else if !self.site(id).working {
            let s = self.site_mut(id);
            (s.working, s.ready_at) = (true, time + TAKE_APART);
            self.wait_there(worker, work, TAKE_APART as i32);
        }
        true
    }

    pub(crate) fn clean_site(&mut self, id: Id) {
        if let Some(r) = self.site_mut(id).request.take() {
            self.drop_request(r);
        }
        let spare = std::mem::take(&mut self.site_mut(id).spare);
        if let Some(e) = self.economy_of(id, Class::Wares) {
            for (w, n) in spare {
                self.economy_remove(e, w.index(), n);
            }
        }
    }

    /// The site is gone: what stands there now?
    pub(crate) fn after_site(&mut self, id: Id) {
        let owner = self.owner(id);
        let b = self.building(id);
        let (at, former, over) = (b.at, b.former.clone(), b.built_over());
        match &b.part {
            Use::Construction(s) if s.done >= s.steps => {
                let s = s.clone();
                let mut former = former;
                former.push(Former::Building(s.becomes));
                let name = self.first_name(id);
                let new = self.create_building(owner, at, s.becomes, false, former);
                self.goes_on_as(name, new);
                if let Some(b) = s.builder.filter(|b| self.as_worker(*b).is_some()) {
                    self.reset_tasks(b);
                    self.set_location(b, Some(new));
                }
                if self.is_warehouse(new) {
                    for (w, n) in s.wares {
                        self.stock_add(new, Item::Ware(w), n);
                    }
                    for w in s.workers {
                        if self.as_worker(w).is_some() {
                            self.warehouse_takes(new, w);
                        }
                    }
                }
                self.apply_settings(new, &s.settings);
                self.note_deed(Deed::Finished { player: owner, at, kind: s.becomes });
            }
            Use::Construction(s) if s.done > 0 => {}
            Use::Dismantling(s) if s.done < s.steps => {}
            Use::Construction(_) | Use::Dismantling(_) => {
                if let Some(kind) = over {
                    self.create_immovable(at, kind, owner);
                }
            }
            _ => {}
        }
    }
}
