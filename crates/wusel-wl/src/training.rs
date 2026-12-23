// Copyright (C) 2002-2026 by the Widelands Development Team
//
// Ported from Widelands (https://github.com/widelands/widelands), commit 9746dcea8b5c
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Sites that train soldiers: whom, in what, and who has to leave.

use crate::arena::Id;
use crate::building::Use;
use crate::economy::Purpose;
use crate::immovable::NO_ANIMATION;
use crate::production::{Report, site_data};
use crate::soldier::{Preference, Wanted};
use crate::state::State;
use serde::{Deserialize, Serialize};
use wusel_formats_wl::model::{self, Item};
use wusel_formats_wl::program::{Group, SiteAction, Skill};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Status {
    /// The player does not want the wares for it.
    Off,
    /// Wares are missing, and none are on the way.
    Impossible,
    /// They come.
    Waits,
    Ready,
}

/// One level in one skill.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Upgrade {
    pub skill: Skill,
    pub level: u32,
    pub program: u16,
    pub status: Status,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Training {
    pub most: u32,
    pub capacity: u32,
    pub preference: Preference,
    pub(crate) request: Option<Id>,
    pub soldiers: Vec<Id>,
    /// By level, then by skill.
    pub upgrades: Vec<Upgrade>,
    current: Option<u16>,
    selected: Option<Id>,
    best: Status,
    /// The request does not say any more who is needed.
    outdated: bool,
    failures: u32,
}

/// Where the soldiers stand, by the best that can be done for them.
#[derive(Default)]
struct Sorted {
    off: Vec<Id>,
    impossible: Vec<Id>,
    waiting: Vec<Id>,
    /// Who could do which upgrade.
    fit: Vec<Vec<Id>>,
}

impl Training {
    pub(crate) fn new(p: &model::ProductionSite, t: &model::TrainingSite) -> Training {
        let mut upgrades = Vec::new();
        for (n, program) in p.programs.iter().enumerate() {
            let check = program.program.actions.iter().find_map(|a| if let SiteAction::CheckSoldier { skill, level } = a { Some((*skill, *level)) } else { None });
            if let Some((skill, level)) = check {
                upgrades.push(Upgrade { skill, level, program: n as u16, status: Status::Impossible });
            }
        }
        upgrades.sort_by_key(|u| (u.level, u.skill as u8));
        upgrades.dedup_by_key(|u| (u.level, u.skill as u8));
        Training {
            most: t.soldier_capacity,
            capacity: t.soldier_capacity,
            preference: Preference::Any,
            request: None,
            soldiers: Vec::new(),
            upgrades,
            current: None,
            selected: None,
            best: Status::Off,
            outdated: false,
            failures: 0,
        }
    }

    /// From which level the soldier is being trained now.
    pub fn level(&self) -> u32 {
        self.current.and_then(|c| self.upgrades.get(usize::from(c))).map_or(u32::MAX, |u| u.level)
    }
}

impl State {
    pub(crate) fn begin_training(&mut self, id: Id) {
        self.production_mut(id).rest = 6000;
        self.update_training_request(id, true);
    }

    pub(crate) fn clean_training(&mut self, id: Id) {
        if let Some(r) = self.training_mut(id).request.take() {
            self.drop_request(r);
        }
    }

    fn sort_soldiers_of(&mut self, id: Id, select: bool) -> Sorted {
        let data = self.data.clone();
        let programs = &site_data(&data, self.building(id).kind).programs;
        let b = self.building(id);
        let t = self.training(id);
        let status = |groups: &mut dyn Iterator<Item = &Group>| {
            let mut out = Status::Ready;
            for g in groups {
                let (mut most, mut here, mut soon) = (0, 0, 0);
                for q in b.queues.iter().filter(|q| g.items.contains(&q.item)) {
                    let coming = q.request.and_then(|r| self.request(r)).map_or(0, |r| r.transfers.len() as u32);
                    most += q.wanted;
                    here += q.filled();
                    soon += q.filled() + coming;
                }
                if most < g.amount {
                    return Status::Off;
                }
                if here < g.amount {
                    out = out.min(if soon < g.amount { Status::Impossible } else { Status::Waits });
                }
            }
            out
        };
        let mut upgrades = t.upgrades.clone();
        for u in &mut upgrades {
            let actions = programs[usize::from(u.program)].program.actions.iter();
            u.status = status(&mut actions.filter_map(|a| if let SiteAction::Consume(g) = a { Some(g) } else { None }).flatten());
        }
        let changed = upgrades.iter().zip(&t.upgrades).any(|(a, b)| (a.status == Status::Off) != (b.status == Status::Off));
        let best = upgrades.iter().map(|u| u.status).max().unwrap_or(Status::Off);

        let mut sorted = Sorted { fit: vec![Vec::new(); upgrades.len()], ..Default::default() };
        let mut pick: Option<(u32, Id, u16)> = None;
        for s in &t.soldiers {
            let soldier = self.soldier(*s);
            let mut can = Status::Off;
            let mut lowest: Option<(u32, u16)> = None;
            // (by skill, as the soldiers' own list has it)
            for skill in [Skill::Health, Skill::Attack, Skill::Defense, Skill::Evade] {
                let level = soldier.level(skill);
                let Some(n) = upgrades.iter().position(|u| u.skill == skill && u.level == level) else { continue };
                sorted.fit[n].push(*s);
                can = can.max(upgrades[n].status);
                if upgrades[n].status == Status::Ready && lowest.is_none_or(|l| l.0 > level) {
                    lowest = Some((level, n as u16));
                }
            }
            match can {
                Status::Off => sorted.off.push(*s),
                Status::Impossible => sorted.impossible.push(*s),
                Status::Waits => sorted.waiting.push(*s),
                Status::Ready => {
                    let total = soldier.total();
                    let better = match t.preference {
                        Preference::Any => false,
                        Preference::Heroes => pick.is_none_or(|p| total > p.0),
                        Preference::Rookies => pick.is_none_or(|p| total < p.0),
                    };
                    if better && let Some((_, n)) = lowest {
                        pick = Some((total, *s, n));
                    }
                }
            }
        }
        let t = self.training_mut(id);
        (t.upgrades, t.best) = (upgrades, best);
        t.outdated |= changed;
        if select || t.soldiers.is_empty() {
            t.selected = pick.map(|p| p.1);
            if let Some(p) = pick {
                t.current = Some(p.2);
            }
        }
        sorted
    }

    // ------------------------------------------------------------ who comes and goes

    pub(crate) fn update_training_request(&mut self, id: Id, look: bool) {
        let t = self.training(id);
        let capacity = t.capacity as usize;
        if t.soldiers.len() >= capacity {
            if let Some(r) = self.training_mut(id).request.take() {
                self.drop_request(r);
                self.training_mut(id).outdated = true;
            }
            if look {
                let sorted = self.sort_soldiers_of(id, false);
                self.drop_all(id, sorted.off);
            }
            let mut all = self.training(id).soldiers.clone();
            if all.len() <= capacity {
                return;
            }
            let level = |s: &Id| self.soldier(*s).total();
            match self.training(id).preference {
                Preference::Any => {}
                Preference::Heroes => all.sort_by_key(|s| (std::cmp::Reverse(level(s)), *s)),
                Preference::Rookies => all.sort_by_key(|s| (level(s), *s)),
            }
            return self.drop_all(id, all.split_off(capacity));
        }
        // (when nobody came for the old one, ask for more kinds)
        let mut nobody = false;
        if t.outdated
            && let Some(r) = t.request
        {
            nobody = self.request(r).is_some_and(|r| r.transfers.is_empty());
            self.training_mut(id).request = None;
            self.drop_request(r);
        }
        let r = match self.training(id).request {
            Some(r) => r,
            None => {
                if look {
                    self.sort_soldiers_of(id, false);
                }
                let kind = self.tribe(self.owner(id)).soldier;
                let r = self.create_request(id, Item::Worker(kind), Purpose::Soldier);
                let t = self.training_mut(id);
                let least = if !nobody && t.best >= Status::Waits { Status::Waits } else { Status::Impossible };
                let levels = t.upgrades.iter().filter(|u| u.status >= least).map(|u| (u.skill, u.level)).collect();
                (t.request, t.outdated) = (Some(r), false);
                self.request_mut(r).wanted = Wanted::Levels(levels);
                r
            }
        };
        let t = self.training(id);
        let (preference, missing) = (t.preference, (capacity - t.soldiers.len()) as u32);
        self.request_mut(r).preference = preference;
        self.set_request_count(r, missing);
    }

    fn drop_all(&mut self, id: Id, soldiers: Vec<Id>) {
        for s in soldiers.into_iter().rev() {
            self.training_drops(id, s);
        }
    }

    pub(crate) fn training_drops(&mut self, id: Id, soldier: Id) {
        let all = &mut self.training_mut(id).soldiers;
        let Some(i) = all.iter().position(|s| *s == soldier) else { return };
        all.remove(i);
        self.reset_tasks(soldier);
        self.start_leave(soldier, true);
        self.act_in(id, 100);
    }

    pub(crate) fn training_gets(&mut self, id: Id, soldier: Id) {
        let t = self.training_mut(id);
        if !t.soldiers.contains(&soldier) {
            t.soldiers.push(soldier);
        }
        self.act_in(id, 100);
    }

    pub(crate) fn training_loses(&mut self, id: Id, soldier: Id) {
        self.training_mut(id).soldiers.retain(|s| *s != soldier);
        self.act_in(id, 100);
    }

    pub(crate) fn training_soldier_came(&mut self, id: Id, soldier: Id) {
        if self.worker(soldier).location != Some(id) {
            if self.training(id).soldiers.len() as u32 >= self.training(id).most {
                return;
            }
            self.set_location(soldier, Some(id));
        }
        self.wait_there(soldier, NO_ANIMATION, -1);
        self.update_training_request(id, true);
        self.training_mut(id).failures = 0;
    }

    /// The player wants more or less of a ware.
    pub(crate) fn training_changed(&mut self, id: Id) {
        if let Use::Training(..) = self.building(id).part {
            self.act_in(id, 100);
        }
    }

    // ------------------------------------------------------------ programs

    pub(crate) fn training_ends(&mut self, id: Id, completed: bool) {
        let data = self.data.clone();
        let programs = &site_data(&data, self.building(id).kind).programs;
        let slept = self.production(id).stack.last().is_some_and(|r| programs[usize::from(r.program)].program.name == "sleep");
        let t = self.training_mut(id);
        if !completed {
            t.failures += 1;
        } else if !slept {
            t.failures = 0;
        }
        let sorted = self.sort_soldiers_of(id, false);
        self.drop_all(id, sorted.off);
        self.drop_stalled(id, sorted.impossible, sorted.waiting);
        self.update_training_request(id, false);
    }

    /// Those who only take the place of others.
    fn drop_stalled(&mut self, id: Id, impossible: Vec<Id>, waiting: Vec<Id>) {
        let patience = match &self.data.buildings[self.building(id).kind.index()].kind {
            model::BuildingKind::TrainingSite(_, t) => t.trainer_patience,
            _ => 0,
        };
        let nobody = self.nobody_comes(id);
        let t = self.training_mut(id);
        if t.failures <= patience {
            return;
        }
        t.failures = 0;
        t.outdated |= nobody;
        if t.best <= Status::Impossible {
            return;
        }
        if !impossible.is_empty() {
            return self.drop_all(id, impossible);
        }
        if t.best < Status::Ready || waiting.is_empty() {
            return;
        }
        t.outdated = true;
        self.drop_all(id, waiting);
    }

    fn nobody_comes(&self, id: Id) -> bool {
        self.training(id).request.and_then(|r| self.request(r)).is_some_and(|r| r.count > 0 && r.transfers.is_empty())
    }

    pub(crate) fn next_training(&mut self, id: Id) {
        if self.production(id).stopped || self.training(id).capacity == 0 {
            return self.start_site_program(id, "sleep");
        }
        if self.training(id).soldiers.is_empty() {
            let nobody = self.nobody_comes(id);
            self.training_mut(id).failures += u32::from(nobody);
            return self.no_training(id, Report::NoSoldier);
        }
        let sorted = self.sort_soldiers_of(id, true);
        let t = self.training_mut(id);
        if t.best < Status::Ready {
            t.failures += 1;
            return self.no_training(id, Report::TrainingLacksWares);
        }
        if t.preference == Preference::Any {
            // every upgrade has its turn
            let n = t.upgrades.len();
            let first = t.current.map_or(0, |c| usize::from(c) + 1);
            let next = (0..n).map(|i| (first + i) % n).find(|i| t.upgrades[*i].status == Status::Ready && !sorted.fit[*i].is_empty());
            t.current = next.map(|i| i as u16).or(t.current);
            t.selected = next.map(|i| sorted.fit[i][0]);
        }
        let (Some(current), Some(_)) = (t.current, t.selected) else {
            t.failures += 1;
            return self.no_training(id, Report::NoSoldierForLevel);
        };
        let program = t.upgrades[usize::from(current)].program;
        let data = self.data.clone();
        let name = &site_data(&data, self.building(id).kind).programs[usize::from(program)].program.name;
        self.start_site_program(id, name);
    }

    fn no_training(&mut self, id: Id, report: Report) {
        self.production_mut(id).report = report;
        self.start_site_program(id, "sleep");
    }

    pub(crate) fn selected_soldier(&mut self, id: Id, skill: Skill, level: u32) -> Option<Id> {
        self.building(id).training()?;
        let at = self.building(id).at;
        let old = self.training(id).selected.filter(|s| {
            self.as_worker(*s).is_some_and(|w| w.location == Some(id)) && self.bob(*s).at == at && self.soldier(*s).level(skill) == level
        });
        if old.is_some() {
            return old;
        }
        let t = self.training(id);
        if !t.upgrades.iter().any(|u| u.skill == skill && u.level == level) {
            return None;
        }
        let mut fit: Vec<Id> = t.soldiers.iter().copied().filter(|s| self.soldier(*s).level(skill) == level).collect();
        match t.preference {
            Preference::Any => {}
            Preference::Heroes => fit.sort_by_key(|s| std::cmp::Reverse(self.soldier(*s).total())),
            Preference::Rookies => fit.sort_by_key(|s| self.soldier(*s).total()),
        }
        let new = fit.first().copied();
        self.training_mut(id).selected = new;
        new
    }
}
