// Copyright (c) 2016 - 2017
//
// Ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
//
// SPDX-License-Identifier: GPL-3.0-or-later AND MIT

//! Pioneers (`PioneerAi`, `PioneerGroup` and the `…TargetFinder`s).
//!
//! There are two groups. One goes where something is that is missing at home: trees, stones,
//! ore, a river. The other one makes the land rounder.

use super::iron::FISH;
use super::plan::PerKind;
use super::world::Thing;
use super::{Mind, Scene};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use wusel_ai::chance::Chance;
use wusel_s3::arena::MovableId;
use wusel_s3::building::status::Idle;
use wusel_s3::building::Building;
use wusel_s3::command::Command;
use wusel_s3::data;
use wusel_s3::geo::Pos;
use wusel_s3::ground::Ground;
use wusel_s3::kinds::BuildingKind::{self, *};
use wusel_s3::kinds::{MovableKind, Resource};
use wusel_s3::movable::{Job, Movable};

/// How big the two groups get.
const FOR_RESOURCES: usize = 20;
const TO_BROADEN: usize = 40;
/// So many carriers stay without work, and ten times as many tenths for each building.
const IDLE_BEARERS: u32 = 10;
/// So few are left when there is nothing to build with.
const FEWEST: u32 = 3;
/// Whoever has as many should have had a coal mine long ago.
const MANY_BUILDINGS: u32 = 25;
/// A place this close to the last one is no new one.
const SAME_PLACE: i32 = 6;
/// Trees and stones this far from the border are close by.
const NEAR: i32 = 40;
/// They look for free land this far away by themselves.
const LOOK: i32 = 20;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Pioneers {
    resources: BTreeSet<MovableId>,
    broaden: BTreeSet<MovableId>,
    /// Where the first group was sent the last time.
    target: Option<Pos>,
}

/// Where a specialist was sent to work, as long as it does.
pub fn works_at(m: &Movable) -> Option<Pos> {
    match &m.job {
        Job::Unit(unit) => unit.work.now.map(|task| task.around),
        _ => None,
    }
}

/// It has nothing to do and goes nowhere.
pub fn is_idle(m: &Movable) -> bool {
    matches!(&m.job, Job::Unit(u) if u.order.is_none() && u.goes_to.is_none() && u.work.now.is_none())
}

impl Mind {
    pub(super) fn command_pioneers(&mut self, s: &Scene, commands: &mut Vec<Command>) {
        let c = s.census;
        let pioneers: Vec<&Movable> = {
            let all = s.v.state().movables.iter();
            all.filter(|m| m.player == s.v.me() && m.kind == MovableKind::Pioneer && m.visible).collect()
        };
        let release = |count: usize| Command::Convert {
            from: MovableKind::Pioneer,
            to: MovableKind::Bearer,
            count: count as u16,
            at: c.center,
        };
        // some carriers always stay carriers, whoever waits for a worker
        let is_short = |b: &Building| matches!(s.v.reader().why_idle(b.id), Some(Idle::NoWorker { tool: None, .. }));
        let lacks_workers = || c.idle_bearers() < 5 && c.buildings.iter().any(|b| is_short(b));
        if c.idle_bearers() == 0 || self.fixes.measured_building && lacks_workers() {
            // only who is at home can become a carrier again
            let is_home = |m: &&&Movable| s.v.reader().partition_at(m.pos) == c.base;
            let count = pioneers.iter().filter(is_home).count().min(10);
            commands.extend((count > 0).then(|| release(count)));
            return;
        }
        if s.home.border.is_empty() || s.v.reader().invaders(s.v.me()).any(|m| s.v.sees(m.pos)) {
            if !pioneers.is_empty() {
                // whoever is abroad comes home first
                let is_abroad = |m: &&&Movable| s.v.land().owner(m.pos) != Some(s.v.me());
                let abroad: Vec<_> = pioneers.iter().filter(is_abroad).map(|m| m.id).collect();
                if abroad.len() < pioneers.len() {
                    commands.push(release(pioneers.len()));
                }
                if !abroad.is_empty() {
                    commands.push(Command::Move { movables: abroad, to: c.center });
                }
            }
            return;
        }
        if c.all.sum() < 4 {
            return;
        }
        let alive: BTreeSet<MovableId> = pioneers.iter().map(|m| m.id).collect();
        let groups = &mut self.pioneers;
        groups.resources.retain(|id| alive.contains(id));
        groups.broaden.retain(|id| alive.contains(id));
        // those converted in the last round
        for id in alive {
            if !groups.resources.contains(&id) && !groups.broaden.contains(&id) {
                let is_full = groups.resources.len() >= FOR_RESOURCES;
                if is_full { groups.broaden.insert(id) } else { groups.resources.insert(id) };
            }
        }
        let is_stuck = self.is_without_stones(s);
        let least = if is_stuck { FEWEST } else { IDLE_BEARERS };
        let bearers = c.movables(MovableKind::Bearer).saturating_sub(least);
        let mut keep = if is_stuck { 1 } else { IDLE_BEARERS.max(c.all.sum() * 6 / 5) };
        // Without coal there are never any weapons, and without weapons there are no more houses
        // while so many have nothing to do: then these go and look for some.
        if self.fixes.measured_building && c.all[CoalMine] == 0 && c.all.sum() >= MANY_BUILDINGS {
            keep = keep.min(2 * IDLE_BEARERS);
        }
        let mut most = FOR_RESOURCES + TO_BROADEN;
        if self.fixes.measured_building {
            most = most.min(4 + (c.movables(MovableKind::Bearer) as usize + pioneers.len()) / 4);
        }
        let missing = most.saturating_sub(pioneers.len());
        let count = bearers.min(c.idle_bearers().saturating_sub(keep)).min(missing as u32);
        if count > 0 {
            let at = c.center;
            let (from, to) = (MovableKind::Bearer, MovableKind::Pioneer);
            commands.push(Command::Convert { from, to, count: count as u16, at });
        }

        let target = self.resource_target(s);
        let of = |group: &BTreeSet<MovableId>, fits: &dyn Fn(&Movable) -> bool| -> Vec<MovableId> {
            pioneers.iter().filter(|m| group.contains(&m.id) && fits(m)).map(|m| m.id).collect()
        };
        let has_land = |p: Pos| s.home.border.nearest(p, LOOK, |_| true).is_some();
        if let Some(target) = target {
            let is_elsewhere = |m: &Movable| works_at(m).is_none_or(|p| p.distance(target) > SAME_PLACE);
            work(commands, of(&self.pioneers.resources, &is_elsewhere), target);
        }
        let middle = s.home.middle();
        let border = s.home.border.nearest(middle, s.v.size().0 / 2, |p| is_reachable(s, p));
        if let Some(border) = border {
            let is_done = |m: &Movable| works_at(m).is_none_or(|p| !has_land(p));
            let mut idle = of(&self.pioneers.broaden, &is_done);
            if target.is_none() {
                idle.extend(of(&self.pioneers.resources, &is_done));
            }
            work(commands, idle, border);
        }
    }

    /// The place at the own border from where the nearest of what is missing can be reached.
    fn resource_target(&mut self, s: &Scene) -> Option<Pos> {
        let last = self.pioneers.target.unwrap_or(s.census.center);
        let cut_off = self.fixes.holds_mines && !s.home.cut_off.is_empty() && has_cut_off(s);
        let ore = if self.fixes.ore_first { missing_ore(s) } else { Vec::new() };
        // the first mine is there, now its miners need bread, or at least fish
        let needs_water = self.fixes.right_food && s.census.all[CoalMine] > 0 && !self.finder(s).has_water();
        let needs_fish = needs_water && self.fixes.finds_water && s.home.fish.len() < FISH;
        let food = [(needs_water, Thing::River), (needs_fish, Thing::Fish)].into_iter().filter(|f| f.0);
        let food = food.map(|(_, thing)| Need::Things { thing, least: 1, reach: s.v.size().0 });
        let first = cut_off.then_some(Need::CutOff).into_iter().chain(ore).chain(food);
        let found = first.chain(missing_things(s)).find_map(|need| need.find(s, last));
        let mut chance = Chance(self.chance);
        // from somewhere else there may be something close by
        self.pioneers.target = found.or_else(|| s.home.border.get(chance.below(s.home.border.len())));
        self.chance = chance.0;
        found
    }
}

fn work(commands: &mut Vec<Command>, movables: Vec<MovableId>, at: Pos) {
    if !movables.is_empty() {
        commands.push(Command::Work { movables, at: Some(at) });
    }
}

/// On foot, from home.
fn is_reachable(s: &Scene, p: Pos) -> bool {
    s.v.land().connected(s.census.center, p, false)
}

/// Something that is missing at home.
enum Need {
    /// At least so many tiles close together, and at most so far from the border.
    Things { thing: Thing, least: u8, reach: i32 },
    /// Own land that is cut off.
    CutOff,
}

impl Need {
    fn find(self, s: &Scene, last: Pos) -> Option<Pos> {
        let far = s.v.size().0 / 2;
        let border = |p: Pos, reach: i32| s.home.border.nearest(p, reach, |b| is_reachable(s, b));
        match self {
            Need::CutOff => {
                let other = s.home.cut_off.nearest(last, far, |p| is_reachable(s, p))?;
                border(other, last.distance(other) + 10)
            }
            Need::Things { thing, least, reach } => {
                // land of an enemy cannot be had
                let is_free = |p: Pos| s.v.land().owner(p).is_none();
                let fits = |p: Pos| is_free(p) && border(p, reach.min(p.distance(last) + 10)).is_some();
                let there = s.world.nearest(thing, least, last, far, fits)?;
                border(there, reach)
            }
        }
    }
}

/// There are finished buildings nothing can be carried to or from.
fn has_cut_off(s: &Scene) -> bool {
    let is_away = |b: &&Building| b.is_finished() && s.v.reader().partition_at(b.door()) != s.census.base;
    s.census.buildings.iter().any(is_away)
}

/// The ore of which there is not enough for a single mine in the own land. Without stones and
/// trees there are no mines either.
fn missing_ore(s: &Scene) -> Vec<Need> {
    let (c, home) = (s.census, s.home);
    if c.finished[Stonecutter] == 0 || c.finished[Lumberjack] == 0 || c.finished[Sawmill] == 0 {
        return Vec::new();
    }
    let mines = [(Resource::Coal, Thing::Coal, CoalMine), (Resource::IronOre, Thing::Iron, IronMine)];
    let is_missing = |&(resource, _, mine): &(Resource, Thing, BuildingKind)| {
        let area = data::building(s.v.people(), mine).map_or(0, |d| d.area.len() as u32);
        c.all[mine] == 0 && home.riches.ore[resource.index()] < area
    };
    let missing: Vec<_> = mines.into_iter().filter(is_missing).collect();
    let far = s.v.size().0;
    let need = |thing, least| Need::Things { thing, least, reach: far };
    let hope = (!missing.is_empty()).then(|| need(Thing::Hope, 4));
    missing.iter().map(|&(_, thing, _)| need(thing, 8)).chain(hope).collect()
}

/// What the buildings will need soon, the most important first.
fn missing_things(s: &Scene) -> impl Iterator<Item = Need> {
    let (c, home) = (s.census, s.home);
    let buildings: &PerKind = &c.all;
    let area = |kind: BuildingKind| data::building(s.v.people(), kind).map_or(0, |d| d.area.len() as u32);
    let ore = |resource: Resource| home.riches.ore[resource.index()];
    let far = s.v.size().0;
    // without a stonecutter nothing can be built, however far the next stones are
    let to_stones = if buildings[Stonecutter] == 0 { far } else { NEAR };
    let things = |is_missing: bool, thing: Thing, least: u8, reach: i32| {
        is_missing.then_some(Need::Things { thing, least, reach })
    };
    let needs_ore = |resource: Resource, mine: BuildingKind| ore(resource) <= 2 * area(mine) * (buildings[mine] + 1);
    let mine = |resource: Resource, thing: Thing, mine: BuildingKind| things(needs_ore(resource, mine), thing, 8, far);
    let has_trees = home.trees.len() as u32 > 10 * (buildings[Lumberjack] + 1) || c.finished[Forester] >= 2;
    let stones = home.stones.len() as u32;
    // on bare rock there may be stones, but no room for a stonecutter
    let needs_stones = stones <= 6 * (buildings[Stonecutter] + 1) || buildings[Stonecutter] == 0;
    // without the cheat: mountains that may have some
    let hope = needs_ore(Resource::Coal, CoalMine) || needs_ore(Resource::IronOre, IronMine);
    [
        things(!has_trees, Thing::Tree, 1, NEAR),
        things(true, Thing::Stone, 1, 6),
        things(needs_stones, Thing::Stone, 1, to_stones),
        (!home.cut_off.is_empty()).then_some(Need::CutOff),
        mine(Resource::Coal, Thing::Coal, CoalMine),
        mine(Resource::IronOre, Thing::Iron, IronMine),
        things(hope, Thing::Hope, 4, far),
        things(home.rivers.len() as u32 <= 5 * (buildings[Waterworks] + 1), Thing::River, 1, far),
        mine(Resource::GoldOre, Thing::Gold, GoldMine),
        mine(Resource::Gemstone, Thing::Gems, GemsMine),
        things(ore(Resource::Fish) <= 10 * (buildings[Fisher] + 1), Thing::Fish, 1, far),
    ]
    .into_iter()
    .flatten()
}
