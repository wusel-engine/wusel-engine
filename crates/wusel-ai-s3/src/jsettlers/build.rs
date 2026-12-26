// Copyright (c) 2015 - 2018
//
// Ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
//
// SPDX-License-Identifier: GPL-3.0-or-later AND MIT

//! Building and tearing down (`WhatToDoAi`).

use super::home::Census;
use super::minister::{self, Goods, Situation};
use super::plan::{PerKind, building_counts};
use super::shortage::{fishes_in_vain, has_tool, is_hungry, wants_stone_mine};
use super::sites::Finder;
use super::world::Thing;
use super::{Mind, Scene};
use serde::{Deserialize, Serialize};
use wusel_ai::s3::MINUTE;
use wusel_s3::building::status::Idle;
use wusel_s3::building::{Building, Part};
use wusel_s3::command::Command;
use wusel_s3::data;
use wusel_s3::geo::Pos;
use wusel_s3::kinds::BuildingKind::{self, *};
use wusel_s3::kinds::{Arm, Good, MovableKind, People, Priority};

/// With fewer carriers a house is urgent.
const FEWEST_BEARERS: u32 = 10;
/// With fewer of them without work goods lie around.
const FEW_IDLE: u32 = 5;
/// Goods of all kinds that fit into a store.
const ROOM_OF_STOCK: u32 = 48;
/// How long nobody looks again for a place that was not there.
const PAUSE: u32 = 30_000;

/// What buildings are made of.
const MATERIAL: [Good; 2] = [Good::Plank, Good::Stone];

/// Something to build in this round.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Wish {
    Build(BuildingKind),
    /// A tower where an enemy is close.
    Guard,
}

/// Without these there will never be any more planks and stones.
const FOR_MATERIAL: [BuildingKind; 4] = [Stonecutter, Lumberjack, Sawmill, Forester];

impl Mind {
    /// Works out what the map has room for.
    pub(super) fn plan(&mut self, s: &Scene) {
        let players = s.v.state().players.iter().filter(|p| p.takes_part()).count() as u32;
        let riches = s.world.riches().shared_by(players) + s.home.riches;
        self.counts = building_counts(&riches, s.v.people(), self.fixes.right_counts);
        if self.goods.is_none() {
            let r = s.v.reader();
            let count = |good| r.goods_stored(s.v.me(), good);
            self.goods = Some(Goods::of(count(Good::Axe), count(Good::Saw), count(Good::Pick)));
        }
    }

    /// The list of buildings to have, and how many stonecutters stay in the end.
    fn list(&self, s: &Scene) -> (Vec<BuildingKind>, u32) {
        let c = s.census;
        let enemies: Vec<u8> = s.v.enemies().collect();
        let mut of_enemies = PerKind::default();
        let level = self.level();
        if level.like_enemies {
            // This only makes the weakest player weaker, so it may know the real numbers.
            let buildings = s.v.state().buildings.iter();
            buildings.filter(|b| enemies.contains(&b.player)).for_each(|b| of_enemies[b.kind] += 1);
        }
        let situation = Situation {
            people: s.v.people(),
            level,
            counts: &self.counts,
            goods: self.goods.unwrap_or(Goods::Low),
            all: &c.all,
            finished: &c.finished,
            soldiers: c.soldiers(),
            quick_start: self.fixes.quick_start,
            right_food: self.fixes.right_food,
            enemies: (!enemies.is_empty()).then_some((&of_enemies, enemies.len() as u32)),
        };
        minister::buildings(&situation)
    }

    /// Houses are built when they are needed, not by the list.
    fn builds_houses(&self, c: &Census) -> bool {
        let lumberjacks = c.finished[Lumberjack];
        (self.fixes.measured_building && c.movables(MovableKind::Bearer) < FEWEST_BEARERS)
            || lumberjacks >= 8
            || lumberjacks >= self.level().industry.of(self.counts[Lumberjack])
            || c.finished[Weaponsmith] >= 1
            || (self.fixes.gets_carriers && c.idle_bearers() < FEW_IDLE && c.finished[Sawmill] > 0)
    }

    /// What is of no use any more is torn down: one building at a time.
    pub(super) fn clear(&mut self, s: &Scene) -> Option<Command> {
        let c = s.census;
        let destroy = |b: &Building| Some(Command::DestroyBuilding { building: b.id });
        if let Some(b) = self.gives_stones(s) {
            return destroy(b);
        }
        // empty stone pits
        let idle = |kind| c.of(kind).find(|b| b.is_finished() && b.cannot_work);
        if let Some(b) = idle(Stonecutter) {
            let radius = s.v.numbers().house_of(b.people, b.kind).radius;
            // stones around it that nobody can reach
            let is_cut_off = s.home.stones.nearest(b.work_center, radius, |_| true).is_some();
            if c.finished[Stonecutter] < self.list(s).1 && !(is_cut_off && self.fixes.clear_used_up) {
                let reach = 2 * radius;
                if let Some(center) = s.home.stones.nearest(b.pos, reach, |p| p.distance(b.work_center) > 2) {
                    return Some(Command::SetWorkCenter { building: b.id, center });
                }
            }
            return destroy(b);
        }
        if let Some(command) = self.move_lumberjack(s) {
            return Some(command);
        }
        if let Some(b) = self.spare_stonecutter(s) {
            return destroy(b);
        }
        if self.fixes.clear_used_up {
            let empty = [CoalMine, IronMine, GoldMine, GemsMine, StoneMine, Fisher].into_iter().find_map(idle);
            let empty = empty.or_else(|| c.of(Fisher).find(|b| fishes_in_vain(&self.catches, b, s.v.now())));
            if let Some(b) = empty {
                return destroy(b);
            }
        }
        // houses everybody has moved out of
        let room = |kind| s.v.numbers().house_of(s.v.people(), kind).residents;
        let is_empty = |b: &&Building| matches!(&b.part, Part::Residence(r) if r.settlers >= room(b.kind));
        if self.builds_houses(c) {
            for kind in [SmallResidence, MediumResidence, BigResidence] {
                if c.free_beds() > u32::from(room(kind))
                    && let Some(b) = c.of(kind).find(is_empty)
                {
                    return destroy(b);
                }
            }
        }
        if !c.is_endgame(s.home) || c.offered(Good::Trunk) <= 2 * c.finished[Lumberjack] {
            return None;
        }
        // more wood than anybody needs
        let forester = c.of(Forester).nth(1);
        let sawmill = c.of(Sawmill).next().filter(|_| c.finished[Sawmill] * 3 > c.finished[Lumberjack] + 2);
        let useless = forester.or_else(|| idle(Lumberjack)).or(sawmill).or_else(|| c.of(BigTemple).next());
        useless.and_then(destroy)
    }

    /// What to take down when nobody cuts stones any more and other sites have got the last ones,
    /// which the next stonecutter waits for: half of what is in a building comes back.
    fn gives_stones<'a>(&self, s: &Scene<'a>) -> Option<&'a Building> {
        let c = s.census;
        if !self.fixes.quick_start || c.finished[Sawmill] == 0 || working(c, Stonecutter) > 0 {
            return None;
        }
        let cost = s.v.numbers().cost(s.v.people(), Stonecutter, Good::Stone);
        let needs = match c.of(Stonecutter).find(|b| !b.is_finished()) {
            Some(site) => missing(s, site)[1],
            None if s.home.lacks_stones() => 0,
            None => cost,
        };
        if c.offered(Good::Stone) >= needs {
            return None;
        }
        let stones = |b: &Building| s.v.numbers().cost(b.people, b.kind, Good::Stone).saturating_sub(missing(s, b)[1]);
        let others = || c.buildings.iter().copied().filter(|b| b.kind != Stonecutter && stones(b) >= 2);
        // of what is finished a house can be done without first, for its people stay
        let site = others().filter(|b| !b.is_finished()).max_by_key(|b| stones(b));
        let house = || others().filter(|b| matches!(b.part, Part::Residence(_))).max_by_key(|b| stones(b));
        site.or_else(house).or_else(|| others().find(|b| b.kind == Lumberjack && c.finished[Lumberjack] > 2))
    }

    /// To the next trees when there are none left around it.
    fn move_lumberjack(&self, s: &Scene) -> Option<Command> {
        let is_idle = |b: &&Building| b.is_finished() && b.cannot_work;
        s.census.of(Lumberjack).filter(is_idle).filter(|_| self.fixes.quick_start).find_map(|b| {
            let radius = s.v.numbers().house_of(b.people, b.kind).radius;
            let is_other = |p: Pos| p.distance(b.work_center) > radius;
            let center = s.home.trees.nearest(b.pos, 3 * radius, is_other)?;
            Some(Command::SetWorkCenter { building: b.id, center })
        })
    }

    /// What there is to build in this round, the most urgent first. The first one that finds a
    /// place is built.
    pub(super) fn wish(&mut self, s: &Scene) {
        self.wishes.clear();
        let c = s.census;
        if !self.can_begin(c) {
            return;
        }
        // houses would wait for ever for the material that is kept for the first stonecutter
        if self.fixes.quick_start && c.all[Stonecutter] == 0 && c.all[Sawmill] > 0 && !s.home.lacks_stones() {
            self.wishes.push_back(Wish::Build(Stonecutter));
        }
        // every weapon needs somebody to carry it
        let is_crowded = c.idle_bearers() > 25 + 8 * c.finished[Weaponsmith];
        if self.builds_houses(c) && !(self.fixes.measured_building && is_crowded) {
            self.wishes.extend(house(c).map(Wish::Build));
        }
        if c.is_endgame(s.home) || c.idle_bearers() == 0 {
            return;
        }
        if self.needs_guard(s) {
            self.wishes.push_back(Wish::Guard);
        }
        if self.fixes.early_towers && s.home.lacks_stones() && self.wants_land(s) {
            self.wishes.push_back(Wish::Build(Tower));
        }
        if self.fixes.quick_start && wants_stone_mine(s) {
            self.wishes.push_back(Wish::Build(StoneMine));
        }
        if self.fixes.quick_start {
            self.wishes.extend(self.producer(s).map(Wish::Build));
        }
        self.wishes.extend(self.first_needs(s).into_iter().map(Wish::Build));
        let shortage = if self.fixes.quick_start { self.shortage(s) } else { Vec::new() };
        self.wishes.extend(shortage.iter().copied().map(Wish::Build));
        if self.fixes.early_towers && self.wants_land(s) {
            self.wishes.push_back(Wish::Build(Tower));
        }
        let riches = c.all[GoldMelt] + c.all[GemsMine];
        let has = |good| s.v.reader().goods_stored(s.v.me(), good);
        let gems = if s.v.people() == People::Egyptian { has(Good::Gems) } else { 0 };
        if riches > 0 && c.all[Stock] * ROOM_OF_STOCK < has(Good::Gold) + gems + 32 {
            self.wishes.push_back(Wish::Build(Stock));
        }
        self.wish_for_economy(s, &shortage);
    }

    /// No more sites than there is something to build with.
    fn can_begin(&self, c: &Census) -> bool {
        let sites = c.all.sum() - c.finished.sum();
        if self.fixes.measured_building || (c.offered(Good::Plank) > 1 && c.offered(Good::Stone) > 1) {
            return sites < 100;
        }
        sites < c.finished[Lumberjack].div_ceil(2).max(2)
    }

    /// Whether the material is there, after all sites have got theirs. Another stonecutter,
    /// lumberjack, sawmill and forester must always be possible, for without them there will
    /// never be any more. When all of them work, a few sites may wait for it.
    fn can_afford(&self, s: &Scene, kind: BuildingKind) -> bool {
        let c = s.census;
        let missing = c.buildings.iter().filter(|b| !b.is_finished()).map(|b| missing(s, b));
        let missing = missing.fold([0, 0], |a, b| [a[0] + b[0], a[1] + b[1]]);
        let cost = |kind| MATERIAL.map(|good| s.v.numbers().cost(s.v.people(), kind, good));
        let first = FOR_MATERIAL;
        let is_missing = |k: &BuildingKind| c.all[*k] == c.finished[*k] && working(c, *k) == 0;
        let is_first = first.contains(&kind) && is_missing(&kind);
        // nothing is kept for a forester or lumberjack there is no place for
        let has_no_place = |k: &BuildingKind| matches!(k, Forester | Lumberjack) && self.has_no_place(*k);
        let is_kept = |k: &BuildingKind| !is_first && is_missing(k) && !has_no_place(k);
        let reserve = first.into_iter().filter(is_kept).map(cost);
        let reserve = reserve.fold([0, 0], |a, b| [a[0] + b[0], a[1] + b[1]]);
        let is_supplied = [Stonecutter, Sawmill].iter().all(|&k| working(c, k) > 0);
        if reserve == [0, 0] && is_supplied && missing[0] + missing[1] <= 8 + 4 * c.finished[Sawmill] {
            return true;
        }
        let is_enough = |i: usize| {
            let cost = cost(kind)[i];
            // when there is no room for more, waiting does not help
            let is_full = |b: &Building| matches!(s.v.reader().why_idle(b.id), Some(Idle::NoRoom(_)));
            let is_most = || self.fixes.quick_start && missing[i] == 0 && c.of([Sawmill, Stonecutter][i]).any(is_full);
            cost == 0 || cost + reserve[i] + missing[i] <= c.offered(MATERIAL[i]) || is_most()
        };
        is_enough(0) && is_enough(1)
    }

    /// An enemy is close to a border that no tower holds, and all towers so far are manned.
    fn needs_guard(&self, s: &Scene) -> bool {
        s.census.of(Tower).all(|b| b.is_occupied()) && !self.unguarded(s).is_empty()
    }

    /// Towers for more land: not too many at once, and only when somebody can go in.
    fn wants_land(&self, s: &Scene) -> bool {
        let c = s.census;
        let (manned, open): (Vec<&Building>, Vec<&Building>) =
            c.buildings.iter().copied().filter(|b| b.kind.is_military()).partition(|b| b.is_occupied());
        let free = c.infantry().saturating_sub(manned.len() as u32);
        let most = 3 + s.v.now() / (4 * MINUTE);
        // without stones in the land nobody can cut any: those in store must do for a tower
        let has_stones = c.all[Stonecutter] >= 1 || s.home.lacks_stones();
        let has_material = c.all[Lumberjack] >= 2 && c.all[Sawmill] >= 1 && has_stones;
        has_material && open.is_empty() && free > 1 && c.all[Tower] < most
    }

    /// Who makes the material that has run out, as long as not one of them is under construction
    /// and the others have enough to do.
    fn producer(&self, s: &Scene) -> Option<BuildingKind> {
        let c = s.census;
        let [planks, stones] = MATERIAL.map(|good| c.offered(good));
        // before the last stones are cut
        let is_last = c.finished[Sawmill] > 0 && working(c, Stonecutter) < 2 && s.home.stones.len() >= 10;
        if is_last && c.all[Stonecutter] == c.finished[Stonecutter] && has_tool(s, Stonecutter) {
            return Some(Stonecutter);
        }
        // more lumberjacks do not help when those there are find no trees
        let r = s.v.reader();
        let without_trees = c.of(Lumberjack).filter(|b| matches!(r.why_idle(b.id), Some(Idle::NothingFound))).count();
        let needs_trees = 3 * without_trees as u32 > c.finished[Lumberjack] || !has_tool(s, Lumberjack);
        let kind = match (planks, stones) {
            (2.., 2..) => return None,
            (_, 0..2) if stones <= planks => Stonecutter,
            _ if c.offered(Good::Trunk) > 3 => Sawmill,
            _ if needs_trees => Forester,
            _ => Lumberjack,
        };
        let is_first = [Stonecutter, Lumberjack, Sawmill].iter().any(|&k| c.all[k] == 0);
        let is_enough = c.all[kind] >= (2 * self.counts[kind]).min(4 + c.all.sum() / 5);
        (!is_first && !is_enough && c.all[kind] == c.finished[kind] && has_tool(s, kind)).then_some(kind)
    }

    fn wish_for_economy(&mut self, s: &Scene, shortage: &[BuildingKind]) {
        let c = s.census;
        let mut list = self.list(s).0;
        if self.is_in_danger(s) {
            list.splice(0..0, minister::AGAINST_A_RUSH);
        }
        let mut planned = PerKind::default();
        for kind in list {
            planned[kind] += 1;
            // see `wants_land`; some maps begin with a castle only
            if kind == Tower && self.fixes.early_towers && c.all[Sawmill] == 0 {
                continue;
            }
            if c.all[kind] < planned[kind]
                && !self.wishes.contains(&Wish::Build(kind))
                && data::building(s.v.people(), kind).is_some()
                && minister::is_supplied(s.v.people(), kind, &c.all, &c.finished)
                && (!self.fixes.measured_building || is_useful(s, kind))
                && !self.puts_off(s, kind, shortage)
            {
                self.wishes.push_back(Wish::Build(kind));
            }
        }
    }

    /// Others may come before there are weapons.
    fn is_in_danger(&self, s: &Scene) -> bool {
        let c = s.census;
        let swordsmen = (0..3).map(|level| MovableKind::soldier(Arm::Swordsman, level));
        c.all[Barrack] == 0
            && (c.all[Tower] >= swordsmen.map(|k| c.movables(k)).sum()
                || s.v.enemy_buildings().any(|b| b.kind == Weaponsmith && b.is_finished()))
    }

    /// Looks for places on the own land.
    pub(super) fn finder<'a>(&'a self, s: &'a Scene) -> Finder<'a> {
        Finder { v: s.v, home: s.home, census: s.census, world: s.world, fixes: &self.fixes }
    }

    /// Nobody could build one a moment ago.
    pub(super) fn has_no_place(&self, kind: BuildingKind) -> bool {
        self.pauses.iter().any(|p| p.0 == Wish::Build(kind))
    }

    /// Looks for a place for the next wish.
    pub(super) fn build(&mut self, s: &Scene) -> Option<Command> {
        let mut wish = self.wishes.pop_front()?;
        let now = s.v.now();
        self.pauses.retain(|p| p.1 > now);
        if self.pauses.iter().any(|p| p.0 == wish) {
            return None;
        }
        let kind = if let Wish::Build(kind) = wish { kind } else { Tower };
        if self.fixes.measured_building && !self.can_afford(s, kind) {
            // the next ones are less urgent, so it saves for this one; what material is kept
            // for comes now, or this one would wait for ever
            self.wishes.clear();
            let is_kept_for = |k: &BuildingKind| {
                let has_place = *k != Stonecutter || !s.home.lacks_stones();
                s.census.all[*k] == 0 && has_place && !self.has_no_place(*k)
            };
            // at the beginning the plan knows better what comes first
            let is_stuck = s.census.finished[Sawmill] > 0;
            let mut kept = FOR_MATERIAL.into_iter().filter(|_| is_stuck).filter(is_kept_for);
            wish = Wish::Build(kept.find(|&k| k != kind && self.can_afford(s, k))?);
        }
        let finder = self.finder(s);
        let place = match wish {
            Wish::Build(kind) => finder.find(kind),
            Wish::Guard => finder.find_guard(&self.unguarded(s)),
        };
        let Some(at) = place else {
            self.pauses.push((wish, now + PAUSE));
            return None;
        };
        self.wishes.clear();
        Some(Command::Build { kind, at })
    }
}

/// Bricklayers take all hammers there are. Without one there is no toolsmith, and without that
/// no hammer. So there are fewer of them until the first smiths work, and never so many that
/// all iron becomes hammers and blades. `spares_iron`: there is little of it, so whoever has nothing
/// to build is a carrier again. Without a house, or with a finished building nobody is left to work
/// in, there are few of either: a player whose people all build stands still for ever, because
/// nobody brings the planks for the first house.
pub fn limit_builders(s: &Scene, spares_iron: bool, commands: &mut Vec<Command>) {
    /// Too many of them, and nobody carries anything.
    const MOST: u32 = 14;
    const FEW: u32 = 3;
    let c = s.census;
    let Some(partition) = s.v.reader().partition(c.base) else { return };
    let has_smiths = [Toolsmith, Weaponsmith].iter().all(|&kind| c.of(kind).any(Building::is_occupied));
    let hammers = c.offered(Good::Hammer) + c.movables(MovableKind::Bricklayer);
    let now = &partition.settings.professions;
    let most = (now.workers.max(0) as u32 / 4).clamp(3, MOST);
    let bricklayers = if has_smiths { most } else { hammers.saturating_sub(4).clamp(3, most) };
    let [bricklayers, diggers] = if spares_iron {
        let blades = c.offered(Good::Blade) + c.movables(MovableKind::Digger);
        let busy = 3 + 3 * (c.all.sum() - c.finished.sum());
        [(bricklayers, hammers), (most, blades)].map(|(most, tools)| most.min(tools).min(busy).max(3))
    } else {
        [bricklayers, most]
    };
    // (some distance between the two numbers of carriers, or the limits would change to and fro)
    let is_limited = !now.diggers.relative && now.diggers.target <= FEW as i32;
    let lacks_carriers = c.idle_bearers() < if is_limited { 10 } else { 5 };
    let r = s.v.reader();
    let waits = |b: &&Building| matches!(r.why_idle(b.id), Some(Idle::NoWorker { tool: None, .. }));
    let houses = c.finished[SmallResidence] + c.finished[MediumResidence] + c.finished[BigResidence];
    let lacks_hands = lacks_carriers && (houses == 0 || c.buildings.iter().any(waits));
    let [bricklayers, diggers] = if lacks_hands { [FEW, FEW] } else { [bricklayers, diggers] };
    for (kind, limit, target) in
        [(MovableKind::Bricklayer, now.bricklayers, bricklayers), (MovableKind::Digger, now.diggers, diggers)]
    {
        let target = target as i32;
        if limit.relative || limit.target != target {
            commands.push(Command::SetProfessionLimit { at: c.center, kind, relative: false, target });
        }
    }
}

/// Sites of those who make what has run out get their material first, and the mill its corn
/// when miners are hungry.
pub fn hurry(s: &Scene, commands: &mut Vec<Command>) {
    let c = s.census;
    let [no_planks, no_stones] = MATERIAL.map(|good| c.offered(good) < 2);
    let is_hungry = is_hungry(s);
    for b in c.buildings.iter().filter(|b| !b.is_finished() || matches!(b.kind, Mill | Baker)) {
        let is_urgent = match b.kind {
            Fisher | Farm | Mill | Baker | Waterworks => is_hungry,
            Stonecutter => no_stones,
            Lumberjack | Sawmill | Forester => no_planks,
            MediumResidence | SmallResidence => c.idle_bearers() < 5,
            _ => false,
        };
        if is_urgent && b.priority == Priority::Low {
            commands.push(Command::SetPriority { building: b.id, priority: Priority::High });
        }
    }
}

/// Places at the own border with an enemy close by that no tower holds. Every tenth is looked at.
pub(super) fn threatened(s: &Scene) -> Vec<Pos> {
    let is_open = |p: &Pos| s.v.reader().tile(*p).is_some_and(|t| !s.v.state().economy.is_guarded(t));
    let radius = s.v.numbers().house(Tower).territory;
    let border = s.home.border.iter().step_by(10).filter(is_open);
    border.filter(|&p| s.world.nearest(Thing::Enemy, 1, p, radius, |_| true).is_some()).take(8).collect()
}

/// How many of a kind still find something to do.
fn working(c: &Census, kind: BuildingKind) -> usize {
    c.of(kind).filter(|b| b.is_finished() && !b.cannot_work).count()
}

/// What nobody has brought to a site yet, by [`MATERIAL`].
pub fn missing(s: &Scene, site: &Building) -> [u32; 2] {
    let r = s.v.reader();
    let numbers = s.v.numbers();
    let left = 1000 - site.progress(numbers);
    MATERIAL.map(|good| {
        let stacks = site.data().build.iter().filter(|stack| stack.good == good);
        let there: u32 = stacks.map(|stack| u32::from(r.stack_size(site.pos.plus(stack.at), good))).sum();
        (numbers.cost(site.people, site.kind, good) * left).div_ceil(1000).saturating_sub(there)
    })
}

/// Three carriers for every building, more for smiths.
fn house(c: &Census) -> Option<BuildingKind> {
    let room = |kind| u32::from(c.v.numbers().house_of(c.v.people(), kind).residents);
    let open = |kind: BuildingKind| (c.all[kind] - c.finished[kind]) * room(kind);
    let bearers = c.movables(MovableKind::Bearer)
        + [SmallResidence, MediumResidence, BigResidence].map(open).into_iter().sum::<u32>();
    if bearers >= FEWEST_BEARERS && (c.all.sum() + c.finished[Weaponsmith] * 7) * 3 <= bearers {
        return None;
    }
    Some(match (c.all[Stonecutter].min(c.all[Lumberjack]), c.all[Weaponsmith]) {
        (0, _) => SmallResidence,
        (_, ..2) => MediumResidence,
        _ => BigResidence,
    })
}

/// Not when those there are stand still, nor without anything to work with, nor when there is
/// no tool for the worker.
fn is_useful(s: &Scene, kind: BuildingKind) -> bool {
    let (c, r) = (s.census, s.v.reader());
    let Some(data) = data::building(s.v.people(), kind) else { return false };
    let is_made = |good: Good| {
        let gives = |b: &&Building| b.data().gives.iter().any(|stack| stack.good == Some(good));
        c.buildings.iter().any(gives) || r.goods_stored(s.v.me(), good) > 0
    };
    let mut wants = data.wants.iter().filter_map(|stack| stack.good).peekable();
    let is_fed = match kind {
        // there will be room enough without it, see the gold in `wish`
        Stock => false,
        // miners eat anything, but the first mines are dug before there is food
        _ if kind.is_mine() => c.all[kind] < 2 || wants.any(is_made),
        Barrack => c.all[Weaponsmith] > 0,
        _ => wants.peek().is_none() || wants.all(is_made),
    };
    if !is_fed {
        return false;
    }
    let idle = c.of(kind).filter(|b| {
        matches!(r.why_idle(b.id), Some(Idle::NoGoods(_) | Idle::NoRoom(_) | Idle::Hungry(_) | Idle::NoWorker { .. }))
    });
    if 2 * idle.count() as u32 > c.finished[kind] {
        return false;
    }
    has_tool(s, kind)
}
