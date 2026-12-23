// Copyright (C) 2002-2026 by the Widelands Development Team
//
// Ported from Widelands (https://github.com/widelands/widelands), commit 9746dcea8b5c
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Sites that make something: their people, and the programs they work by.

use crate::arena::Id;
use crate::bob::Task;
use crate::building::Use;
use crate::economy::Purpose;
use crate::ground::{Kind, Steps, caps};
use crate::immovable::NO_ANIMATION;
use crate::player::News;
use crate::state::{Class, State, class};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use wusel_formats_wl::model::{self, BuildingId, BuildingKind, Data, ImmovableId, Item, ResourceId, WareId, WorkerId};
use wusel_formats_wl::program::{After, Condition, FULL, Group, Outcome, SiteAction, When};

const NEXT: u32 = 10;
/// A program that failed is not tried again for so long.
const AGAIN: u32 = 10_000;
/// The time that the productivity looks back.
const LOOK_BACK: u32 = 300_000;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Position {
    pub kind: WorkerId,
    pub worker: Option<Id>,
    pub request: Option<Id>,
}

/// A program that runs, or waits for the one it called.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Run {
    pub program: u16,
    pub line: u16,
    /// How the called program ended. Of a worker: failed until it returns.
    ended: Option<Outcome>,
    /// Also if the site is stopped.
    forced: bool,
    object: Option<Id>,
    place: Option<crate::ground::Pt>,
}

/// What the site last had to say.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Report {
    #[default]
    Nothing,
    /// By this `return`: program and line.
    Ended(u16, u16),
    Missing {
        program: u16,
        groups: Vec<(Vec<Item>, u32)>,
    },
    /// By this `produce`.
    Made(u16, u16),
    Recruited(u16, u16),
    /// Nothing to dig out or to find.
    OutOfResource,
    /// No room for more.
    NothingToDo,
    NoSoldier,
    NoSoldierForLevel,
    /// No training is possible.
    TrainingLacksWares,
    Trained(u16),
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Production {
    pub positions: Vec<Position>,
    main: Option<u8>,
    pub stack: Vec<Run>,
    due: Option<u32>,
    /// Milliseconds after a program.
    pub(crate) rest: u32,
    pub(crate) fetch: u32,
    made: Vec<(WareId, u32)>,
    recruited: Vec<(WorkerId, u32)>,
    pub stopped: bool,
    /// Works on although nobody needs it: a wish of the player.
    pub endless: bool,
    /// When a program failed or was skipped.
    failed: BTreeMap<u16, u32>,
    /// In thousandths.
    success: u32,
    shown: u32,
    falling: bool,
    last_end: u32,
    pub report: Report,
    /// A mine that has nothing left looks like it.
    empty: bool,
}

impl Production {
    pub(crate) fn new(d: &model::ProductionSite) -> Production {
        let positions = d.working_positions.iter().flat_map(|(kind, n)| (0..*n).map(|_| Position { kind: *kind, worker: None, request: None })).collect();
        Production {
            positions,
            main: None,
            stack: Vec::new(),
            due: None,
            rest: 50,
            fetch: 0,
            made: Vec::new(),
            recruited: Vec::new(),
            stopped: false,
            endless: false,
            failed: BTreeMap::new(),
            success: 0,
            shown: 0,
            falling: false,
            last_end: 0,
            report: Report::Nothing,
            empty: false,
        }
    }

    /// Whose work it is.
    pub fn main_worker(&self) -> Option<Id> {
        self.positions.get(usize::from(self.main?))?.worker
    }

    /// Everybody is there.
    pub fn complete(&self) -> bool {
        self.positions.iter().all(|p| p.request.is_none())
    }

    /// In percent, as shown: it never quite gets to 100, so 98 counts as that.
    pub fn productivity(&self) -> u32 {
        (self.percent() * 100 / 98).min(100)
    }

    /// The same for the rules.
    pub fn percent(&self) -> u32 {
        self.success / 10
    }

    /// It does something that the player asked for.
    pub(crate) fn ordered(&self) -> bool {
        self.stack.iter().any(|r| r.forced)
    }

    fn count(&mut self, time: u32, success: bool) {
        let d = (time - std::mem::replace(&mut self.last_end, time)).min(180_000);
        self.success = (self.success * (LOOK_BACK - d) + if success { d * 1000 } else { 0 }) / LOOK_BACK;
        if (1..100).contains(&self.productivity()) {
            self.falling = self.shown > self.success;
        }
        self.shown = self.success;
    }

    fn say(&mut self, report: Report) {
        if self.report != Report::OutOfResource {
            self.report = report;
        }
    }
}

/// The part of the data that production and training sites share.
pub fn site_data(data: &Data, kind: BuildingId) -> &model::ProductionSite {
    match &data.buildings[kind.index()].kind {
        BuildingKind::ProductionSite(p) | BuildingKind::TrainingSite(p, _) => p,
        _ => panic!("no production in {}", data.buildings[kind.index()].object.name),
    }
}

fn program(data: &Data, kind: BuildingId, name: &str) -> Option<u16> {
    site_data(data, kind).programs.iter().position(|p| p.program.name == name).map(|p| p as u16)
}

impl State {
    pub(crate) fn begin_production(&mut self, id: Id) {
        let data = self.data.clone();
        for (item, n) in &site_data(&data, self.building(id).kind).inputs {
            self.add_queue(id, *item, *n, 0, 0);
        }
        for n in 0..self.production(id).positions.len() {
            self.request_position(id, n);
        }
        let time = self.time;
        self.production_mut(id).last_end = time;
        self.open_yard(id);
    }

    pub(crate) fn clean_production(&mut self, id: Id) {
        self.close_yard(id);
        for n in 0..self.production(id).positions.len() {
            let p = &mut self.production_mut(id).positions[n];
            let (worker, request) = (p.worker.take(), p.request.take());
            if let Some(r) = request {
                self.drop_request(r);
            }
            if let Some(w) = worker {
                self.set_location(w, None);
            }
        }
    }

    // ------------------------------------------------------------ people

    fn request_position(&mut self, id: Id, n: usize) {
        let kind = self.production(id).positions[n].kind;
        let r = self.create_request(id, Item::Worker(kind), Purpose::Position(n as u8));
        self.production_mut(id).positions[n].request = Some(r);
    }

    fn close_request(&mut self, id: Id, n: usize) {
        if let Some(r) = self.production_mut(id).positions[n].request.take() {
            self.drop_request(r);
        }
    }

    pub(crate) fn position_filled(&mut self, id: Id, n: usize, worker: Id) {
        let mut kind = self.worker(worker).kind;
        let wanted = self.production(id).positions[n].kind;
        self.close_request(id, n);
        if wanted == kind {
            self.production_mut(id).positions[n].worker = Some(worker);
        } else {
            // it knows more than it has to: maybe another place fits better
            self.request_position(id, n);
            let place = loop {
                let free = self.production(id).positions.iter().position(|p| p.worker.is_none() && p.kind == kind);
                if free.is_some() {
                    break free;
                }
                let below = self.data.workers.iter().position(|w| w.becomes.is_some_and(|b| b.0 == kind));
                match below {
                    Some(b) => kind = WorkerId(b as u16),
                    None => break None,
                }
            };
            let place = place.unwrap_or(n);
            self.close_request(id, place);
            self.production_mut(id).positions[place].worker = Some(worker);
        }
        self.wait_there(worker, NO_ANIMATION, -1);
        self.try_start_working(id);
    }

    /// Its place, if it worked here.
    pub(crate) fn free_position(&mut self, id: Id, worker: Id) -> Option<usize> {
        self.building(id).production()?;
        let p = self.production_mut(id);
        let n = p.positions.iter().position(|p| p.worker == Some(worker))?;
        p.positions[n].worker = None;
        if p.main == Some(n as u8) {
            p.main = None;
        }
        Some(n)
    }

    pub(crate) fn refill_position(&mut self, id: Id, n: usize) {
        self.request_position(id, n);
        self.try_replace(id, n);
        self.try_start_working(id);
    }

    /// Somebody else here may be able to do it, and have a place that is
    /// easier to fill.
    fn try_replace(&mut self, id: Id, n: usize) {
        let positions = &self.production(id).positions;
        let kind = positions[n].kind;
        let found = positions.iter().position(|p| {
            let Some(w) = p.worker else { return false };
            let has = self.worker(w).kind;
            has != p.kind && p.kind != kind && self.data.can_act_as(kind, p.kind) && self.data.can_act_as(has, kind)
        });
        let Some(other) = found else { return };
        self.close_request(id, n);
        let p = self.production_mut(id);
        p.positions[n].worker = p.positions[other].worker.take();
        self.request_position(id, other);
        self.try_replace(id, other);
    }

    fn try_start_working(&mut self, id: Id) {
        let p = self.production_mut(id);
        let main = p.main.or_else(|| p.positions.iter().position(|p| p.worker.is_some()).map(|n| n as u8));
        let Some(w) = main.and_then(|n| p.positions[usize::from(n)].worker) else { return };
        p.main = main;
        self.reset_tasks(w);
        self.start_work(w);
    }

    fn call_main_worker(&mut self, id: Id) {
        if let Some(w) = self.production(id).main_worker() {
            self.update_work(w);
        }
    }

    // ------------------------------------------------------------ programs

    fn site_waits(&mut self, id: Id, delay: u32) {
        let due = self.act_in(id, delay);
        self.production_mut(id).due = Some(due);
    }

    pub(crate) fn start_site_program(&mut self, id: Id, name: &str) {
        let Some(program) = program(&self.data, self.building(id).kind, name) else { return };
        self.run_site_program(id, program, false, None);
    }

    /// At once, whatever else it does. `false`: it cannot.
    pub(crate) fn order_program(&mut self, id: Id, name: &str, object: Id) -> bool {
        let Some(program) = program(&self.data, self.building(id).kind, name) else { return false };
        self.run_site_program(id, program, true, Some(object));
        true
    }

    fn run_site_program(&mut self, id: Id, program: u16, forced: bool, object: Option<Id>) {
        let time = self.time;
        let p = self.production_mut(id);
        p.stack.push(Run { program, line: 0, ended: None, forced, object, place: None });
        let wait = p.failed.get(&program).map_or(0, |t| (t + AGAIN).saturating_sub(time));
        self.site_waits(id, wait.max(NEXT));
    }

    fn step_site_program(&mut self, id: Id, delay: u32) {
        if let Some(run) = self.production_mut(id).stack.last_mut() {
            run.line += 1;
            run.ended = None;
        }
        self.site_waits(id, delay);
    }

    /// `None`: the one that called it shall forget about it.
    fn end_site_program(&mut self, id: Id, outcome: Option<Outcome>) {
        if self.building(id).training().is_some() {
            self.training_ends(id, outcome == Some(Outcome::Completed));
        }
        let time = self.time;
        let p = self.production_mut(id);
        let Some(run) = p.stack.pop() else { return };
        if let Some(below) = p.stack.last_mut() {
            below.ended = outcome;
        }
        match outcome {
            Some(Outcome::Completed) => {
                p.failed.remove(&run.program);
                self.train_workers(id);
                self.production_mut(id).count(time, true);
            }
            Some(_) => {
                p.failed.insert(run.program, time);
                p.count(time, false);
            }
            None => {
                p.failed.remove(&run.program);
                p.last_end = time;
            }
        }
        let rest = self.production(id).rest;
        self.site_waits(id, rest);
    }

    fn train_workers(&mut self, id: Id) {
        let all: Vec<Id> = self.production(id).positions.iter().rev().filter_map(|p| p.worker).collect();
        for w in all {
            self.gain_experience(w);
        }
    }

    pub(crate) fn act_production(&mut self, id: Id) {
        let time = self.time;
        let p = self.production_mut(id);
        if p.due.is_none_or(|d| time < d) {
            return;
        }
        p.due = None;
        if !p.complete() {
            self.show_empty(id);
            while !self.production(id).stack.is_empty() {
                self.end_site_program(id, Some(Outcome::Failed));
            }
            return;
        }
        let Some(run) = p.stack.last() else { return self.call_main_worker(id) };
        let (program, line, forced) = (run.program, run.line, run.forced);
        let data = self.data.clone();
        let kind = self.building(id).kind;
        let actions = &site_data(&data, kind).programs[usize::from(program)].program.actions;
        let Some(action) = actions.get(usize::from(line)) else { return self.end_site_program(id, Some(Outcome::Completed)) };
        let mut usual = self.building_animation(id, if self.production(id).empty { "empty" } else { "idle" });
        if usual == NO_ANIMATION {
            usual = self.building_animation(id, "idle");
        }
        if self.building(id).animation != usual {
            self.show_building(id, usual);
        }
        if self.production(id).stopped && line == 0 && !forced {
            self.end_site_program(id, Some(Outcome::Failed));
            return self.site_waits(id, 20_000);
        }
        self.site_does(id, action, program, line);
    }

    fn site_does(&mut self, id: Id, action: &SiteAction, program: u16, line: u16) {
        match action {
            SiteAction::Return { outcome, when } => {
                let go = match when {
                    When::Always => true,
                    When::When(all) => all.iter().all(|c| self.holds(id, c)),
                    When::Unless(all) => !all.iter().any(|c| self.holds(id, c)),
                };
                if !go {
                    return self.step_site_program(id, NEXT);
                }
                if *when != When::Always {
                    self.production_mut(id).say(Report::Ended(program, line));
                }
                self.end_site_program(id, Some(*outcome));
            }
            SiteAction::Call { program, on_failure, on_completion, on_skip } => {
                let after = match self.production(id).stack.last().and_then(|r| r.ended) {
                    None => return self.start_site_program(id, program),
                    Some(Outcome::Failed) => on_failure,
                    Some(Outcome::Completed) => on_completion,
                    Some(Outcome::Skipped) => on_skip,
                };
                match after {
                    After::Continue => self.step_site_program(id, NEXT),
                    After::Fail | After::Complete | After::Skip => self.end_site_program(id, None),
                    After::Repeat => {
                        if let Some(run) = self.production_mut(id).stack.last_mut() {
                            run.ended = None;
                        }
                        self.site_waits(id, NEXT);
                    }
                }
            }
            SiteAction::CallWorker { .. } => self.call_main_worker(id),
            SiteAction::Sleep(time) => self.step_site_program(id, *time),
            SiteAction::Animate { animation, duration } => {
                self.show_building(id, *animation);
                self.step_site_program(id, *duration);
            }
            SiteAction::Consume(groups) => self.consume(id, groups, program),
            SiteAction::Produce(wares) => {
                let p = self.production_mut(id);
                p.made = wares.clone();
                p.say(Report::Made(program, line));
                self.call_main_worker(id);
            }
            SiteAction::Recruit(workers) => {
                let p = self.production_mut(id);
                p.recruited = workers.clone();
                p.report = Report::Recruited(program, line);
                self.call_main_worker(id);
            }
            SiteAction::Mine { resource, radius, yields, when_empty, experience_on_fail, notify } => {
                if self.site_mines(id, *resource, *radius, [*yields, *when_empty, *experience_on_fail], *notify) {
                    self.step_site_program(id, NEXT);
                } else {
                    self.end_site_program(id, Some(Outcome::Failed));
                }
            }
            SiteAction::CheckSoldier { skill, level } => {
                if self.selected_soldier(id, *skill, *level).is_none() {
                    self.production_mut(id).report = Report::NoSoldierForLevel;
                    return self.end_site_program(id, Some(Outcome::Skipped));
                }
                self.step_site_program(id, NEXT);
            }
            SiteAction::Train { skill, level } => {
                let from = self.training(id).level();
                let Some(soldier) = self.selected_soldier(id, *skill, from) else {
                    self.production_mut(id).report = Report::NoSoldierForLevel;
                    return self.end_site_program(id, Some(Outcome::Skipped));
                };
                self.set_level(soldier, *skill, *level);
                self.production_mut(id).report = Report::Trained(program);
                self.step_site_program(id, NEXT);
            }
            SiteAction::PlaySound(sound) => {
                let at = self.building(id).at;
                self.note(crate::state::Note::Sound { at, sound: sound.clone() });
                self.step_site_program(id, NEXT);
            }
            SiteAction::Construct { object, radius, .. } => self.site_constructs(id, *object, *radius),
            SiteAction::Script(_) => self.step_site_program(id, NEXT),
        }
    }

    fn holds(&self, id: Id, condition: &Condition) -> bool {
        match condition {
            Condition::Not(c) => !self.holds(id, c),
            Condition::EconomyNeeds(item) => {
                self.production(id).endless || self.economy_of(id, class(*item)).is_some_and(|e| self.needs(e, *item, Some(self.building(id).flag)))
            }
            Condition::SiteHas(group) => {
                let here: u32 = self.building(id).queues.iter().filter(|q| group.items.contains(&q.item)).map(|q| q.filled()).sum();
                here >= group.amount
            }
            Condition::WorkersNeedExperience => {
                let learns = |w: Id| self.data.workers[self.worker(w).kind.index()].becomes.is_some();
                self.production(id).positions.iter().filter_map(|p| p.worker).any(learns)
            }
            Condition::FleetNeedsShip => self.ship_wanted(id),
            Condition::FleetNeedsFerry => self.ferry_wanted_by(id),
        }
    }

    fn consume(&mut self, id: Id, groups: &[Group], program: u16) {
        let mut left: Vec<Group> = groups.to_vec();
        let queues = &self.building(id).queues;
        let mut taken = vec![0; queues.len()];
        for (q, taken) in queues.iter().zip(&mut taken) {
            let mut there = q.filled();
            left.retain_mut(|g| {
                if !g.items.contains(&q.item) {
                    return true;
                }
                let n = g.amount.min(there);
                *taken += n;
                there -= n;
                g.amount -= n;
                g.amount > 0
            });
        }
        if !left.is_empty() {
            let groups = left.into_iter().map(|g| (g.items, g.amount)).collect();
            self.production_mut(id).say(Report::Missing { program, groups });
            return self.end_site_program(id, Some(Outcome::Failed));
        }
        let owner = self.owner(id);
        for (n, count) in taken.into_iter().enumerate().filter(|t| t.1 > 0) {
            let q = &self.building(id).queues[n];
            let (item, filled) = (q.item, q.filled());
            self.fill_queue(id, n, filled - count);
            if let Item::Ware(w) = item {
                (0..count).for_each(|_| self.consumed(owner, w));
            }
        }
        self.step_site_program(id, NEXT);
    }

    fn site_mines(&mut self, id: Id, resource: ResourceId, radius: u32, [yields, when_empty, experience]: [u16; 3], notify: bool) -> bool {
        let at = self.building(id).at;
        let nodes: Vec<_> = self.ground.region(at, radius).filter(|p| self.ground[*p].resource == Some(resource)).collect();
        let (mut all, mut first, mut chances) = (0, 0, 0);
        for p in &nodes {
            let n = &self.ground[*p];
            all += u32::from(n.amount);
            first += u32::from(n.at_first);
            // (rich places are found more easily than they should be)
            chances += 8 * u32::from(n.amount)
                + match n.amount {
                    1..=2 => 6,
                    3..=4 => 4,
                    5..=6 => 2,
                    _ => 0,
                };
        }
        let full = u32::from(FULL);
        // (more than there was at first counts as nothing, as in the original)
        let dug = if all == 0 || all > first { full } else { (first - all) * full / first };
        if dug < u32::from(yields) {
            let mut pick = self.rand(chances);
            for p in nodes {
                let n = &mut self.ground[p];
                let here = 8 * u32::from(n.amount);
                if pick < here {
                    n.amount -= 1;
                    return true;
                }
                pick -= here;
            }
            return false;
        }
        if notify && when_empty <= FULL / 5 {
            self.site_complains(id, 60, false);
            let looks = self.building_animation(id, "empty") != NO_ANIMATION;
            self.production_mut(id).empty |= looks;
        }
        if u32::from(when_empty) > self.rand(full) {
            return true;
        }
        if experience > 0 && u32::from(experience) >= self.rand(full) {
            self.train_workers(id);
        }
        false
    }

    // ------------------------------------------------------------ news

    /// Tells the player that nothing is left, or that there is no room for
    /// more.
    fn site_complains(&mut self, id: Id, minutes: u32, full: bool) {
        let data = self.data.clone();
        let kind = self.building(id).kind;
        let d = site_data(&data, kind);
        let threshold = d.out_of_resource.as_ref().map_or(0, |o| o.productivity_threshold);
        let p = self.production_mut(id);
        let good = p.percent();
        if good > 0 && (good > threshold || !p.falling) {
            return;
        }
        if full {
            p.report = Report::NothingToDo;
            return;
        }
        p.report = Report::OutOfResource;
        if d.out_of_resource.is_some() {
            let (owner, at) = (self.owner(id), self.building(id).at);
            self.tell_once(owner, News::OutOfResource(kind), at, minutes * 60_000, 0);
        }
    }

    fn work_place(&self, worker: Id) -> Option<Id> {
        self.worker(worker).location.filter(|l| self.as_building(*l).is_some_and(|b| b.production().is_some()))
    }

    pub(crate) fn site_found(&mut self, worker: Id) {
        if let Some(site) = self.work_place(worker) {
            self.production_mut(site).report = Report::Nothing;
        }
    }

    pub(crate) fn site_misses(&mut self, worker: Id, full: bool) {
        if let Some(site) = self.work_place(worker) {
            self.site_complains(site, 30, full);
        }
    }

    // ------------------------------------------------------------ the main worker

    pub(crate) fn produce(&mut self, id: Id, worker: Id, success: bool) -> bool {
        let data = self.data.clone();
        let kind = self.building(id).kind;
        let action = |s: &State| {
            let run = s.production(id).stack.last()?;
            site_data(&data, kind).programs[usize::from(run.program)].program.actions.get(usize::from(run.line))
        };
        if !success {
            match action(self) {
                Some(SiteAction::CallWorker { on_failure, .. }) => self.end_site_program(id, Some(*on_failure)),
                Some(SiteAction::Construct { .. }) => self.end_site_program(id, Some(Outcome::Failed)),
                _ => {}
            }
        }
        if let Some(ware) = self.unload(worker) {
            self.start_dropoff(worker, ware);
            return true;
        }
        let owner = self.owner(id);
        let p = self.production_mut(id);
        if p.fetch > 0 {
            p.fetch -= 1;
            self.push(worker, Task::Fetch { been: false });
            return true;
        }
        if let Some(last) = p.made.last_mut() {
            let ware = last.0;
            last.1 = last.1.saturating_sub(1);
            if last.1 == 0 {
                p.made.pop();
            }
            self.bring_out(worker, ware);
            self.produced(owner, ware);
            return true;
        }
        if let Some(last) = p.recruited.last_mut() {
            let kind = last.0;
            last.1 = last.1.saturating_sub(1);
            if last.1 == 0 {
                p.recruited.pop();
            }
            let at = self.bob(worker).at;
            let recruit = self.create_worker(owner, kind, at, Some(id));
            self.start_leave(recruit, true);
            self.start_release(worker);
            return true;
        }
        let queues = &self.building(id).queues;
        if let Some(n) = queues.iter().position(|q| matches!(q.item, Item::Ware(_)) && q.filled() > q.wanted) {
            self.take_from_queue(id, n, worker);
            return true;
        }
        if !self.production(id).complete() {
            self.wait_there(worker, NO_ANIMATION, 3000);
            return true;
        }
        if self.production(id).stack.is_empty() {
            if self.building(id).training().is_some() {
                self.next_training(id);
            } else {
                self.start_site_program(id, "main");
            }
            return false;
        }
        match action(self) {
            Some(SiteAction::CallWorker { program, .. }) => {
                let run = self.production_mut(id).stack.last_mut().expect("a program");
                if run.ended.is_some() {
                    self.step_site_program(id, NEXT);
                    return false;
                }
                run.ended = Some(Outcome::Failed);
                let object = run.object;
                if !self.start_program(worker, program) {
                    self.end_site_program(id, Some(Outcome::Failed));
                    return false;
                }
                if let Task::Program { object: o, .. } = self.top(worker) {
                    *o = object;
                }
                true
            }
            Some(SiteAction::Produce(_) | SiteAction::Recruit(_)) => {
                self.step_site_program(id, NEXT);
                false
            }
            Some(SiteAction::Construct { object, program, .. }) => self.construct_object(id, worker, *object, program),
            _ => false,
        }
    }

    fn bring_out(&mut self, worker: Id, kind: WareId) {
        let ware = self.create_ware(kind);
        self.start_dropoff(worker, ware);
    }

    fn take_from_queue(&mut self, id: Id, n: usize, worker: Id) {
        let q = &self.building(id).queues[n];
        let (item, filled) = (q.item, q.filled());
        self.fill_queue(id, n, filled - 1);
        if let Item::Ware(w) = item {
            self.bring_out(worker, w);
        }
    }

    // ------------------------------------------------------------ things built outside

    /// Of the wares that are still needed, the first one that is here.
    fn building_material(&self, id: Id, needs: &[(WareId, u32)]) -> Option<usize> {
        let b = self.building(id);
        needs.iter().filter_map(|n| b.queue(Item::Ware(n.0))).find(|q| b.queues[*q].filled() > 0)
    }

    fn site_constructs(&mut self, id: Id, object: ImmovableId, radius: u32) {
        let data = self.data.clone();
        let costs = data.immovables[object.index()].buildcost.clone().unwrap_or_default();
        if self.building_material(id, &costs).is_none() {
            return self.end_site_program(id, Some(Outcome::Failed));
        }
        let at = self.building(id).at;
        let steps = Steps::Onto { caps: caps::WALK, last: true };
        let begun: Vec<Id> = self
            .ground
            .reachable(at, radius, steps)
            .into_iter()
            .filter_map(|p| self.ground[p].standing.filter(|s| s.kind == Kind::Nature))
            .map(|s| s.id)
            .filter(|i| self.as_immovable(*i).is_some_and(|i| i.kind == object) && !self.thing(*i).is_some_and(|t| t.reserved))
            .collect();
        if !begun.is_empty() {
            let one = begun[self.rand(begun.len() as u32) as usize];
            self.production_mut(id).stack.last_mut().expect("a program").object = Some(one);
            return self.call_main_worker(id);
        }
        let Some(places) = self.ship_places(id) else { return self.end_site_program(id, Some(Outcome::Skipped)) };
        if places.is_empty() {
            return self.end_site_program(id, Some(Outcome::Failed));
        }
        let place = places[self.rand(places.len() as u32) as usize];
        self.production_mut(id).stack.last_mut().expect("a program").place = Some(place);
        self.call_main_worker(id);
    }

    fn construct_object(&mut self, id: Id, worker: Id, kind: ImmovableId, name: &str) -> bool {
        let run = self.production(id).stack.last().expect("a program");
        if run.ended.is_some() {
            self.step_site_program(id, NEXT);
            return false;
        }
        let (object, place) = (run.object.filter(|o| self.as_immovable(*o).is_some()), run.place);
        let needs = match object {
            Some(o) => self.construction_needs(o),
            None => self.data.immovables[kind.index()].buildcost.clone().unwrap_or_default(),
        };
        let Some(n) = self.building_material(id, &needs) else {
            self.end_site_program(id, Some(Outcome::Failed));
            return false;
        };
        let q = &self.building(id).queues[n];
        let (item, filled) = (q.item, q.filled());
        self.fill_queue(id, n, filled - 1);
        if let Item::Ware(w) = item {
            let ware = self.create_ware(w);
            self.carry(worker, ware);
        }
        self.start_program(worker, name);
        if let Task::Program { object: o, place: p, .. } = self.top(worker) {
            (*o, *p) = (object, place);
        }
        if let Some(t) = object.and_then(|o| self.things.get_mut(o)) {
            t.reserved = true;
        }
        self.production_mut(id).stack.last_mut().expect("a program").ended = Some(Outcome::Failed);
        true
    }

    // ------------------------------------------------------------ orders

    pub(crate) fn stop_site(&mut self, id: Id, stopped: bool) {
        self.production_mut(id).stopped = stopped;
        for c in Class::BOTH {
            if let Some(e) = self.economy_of(id, c) {
                self.rebalance(e);
            }
        }
    }

    /// Whether it does something at all.
    pub fn works(&self, id: Id) -> bool {
        matches!(&self.building(id).part, Use::Production(p) | Use::Training(p, _) if p.complete() && !p.stopped)
    }

    /// For tests and conquerors: everybody is there at once.
    pub(crate) fn staff(&mut self, id: Id) {
        for n in 0..self.production(id).positions.len() {
            if self.production(id).positions[n].worker.is_none() {
                let (owner, at, kind) = (self.owner(id), self.building(id).at, self.production(id).positions[n].kind);
                let w = self.create_worker(owner, kind, at, Some(id));
                self.heard(w);
                self.position_filled(id, n, w);
            }
        }
    }
}
