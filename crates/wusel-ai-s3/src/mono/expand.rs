// Copyright (c) 2026 Marian (meue)
//
// Ported from monogameSettlers (https://github.com/meue/monogameSettlers), commit 95df2da3d0d2
//
// SPDX-License-Identifier: GPL-3.0-or-later AND MIT

//! Towers towards what the own land lacks (`AiPlayer.Expand`, `MapSurvey`).

use super::Mind;
use super::economy::{BASIC, budget, cost, finder};
use super::field::worth;
use crate::jsettlers::Scene;
use crate::jsettlers::pioneers::works_at;
use crate::jsettlers::world::Thing;
use wusel_ai::s3::MINUTE;
use wusel_s3::arena::MovableId;
use wusel_s3::building::Building;
use wusel_s3::building::status::Idle;
use wusel_s3::command::Command;
use wusel_s3::geo::{Dir, Pos};
use wusel_s3::ground::Ground;
use wusel_s3::kinds::BuildingKind::*;
use wusel_s3::kinds::{Arm, Good, MovableKind, Resource, SoldierClass};
use wusel_s3::movable::Movable;

/// Fewer stones or trees than this are soon used up, and fewer than the second number of stones
/// do not last.
pub(super) const FEW_STONES: usize = 8;
pub(super) const SOME_STONES: usize = 24;
const FEW_TREES: usize = 20;
/// Tiles of grass to build on.
const ROOM: i64 = 3_000;
/// Tiles of moor for rice.
const MOOR: u32 = 20;
/// Soldiers to spare, and material beyond the price, for land that is nothing special.
const MANY_SPARE: i64 = 4;
const MUCH_SPARE: i64 = 10;
/// A tower must be so much closer to where it shall go than those there are.
const CLOSER: i32 = 6;
/// Not where more of the land would be water, in percent.
const MOST_WATER: usize = 40;
/// Tiles of a square of the map (of 64) that make it a meadow, or a moor.
const MEADOW: u8 = 43;
const BOG: u8 = 20;

/// Pioneers there are at least when land is needed that no soldier can take, and at most; the
/// first ones fetch what is missing.
const PIONEERS: usize = 10;
const MOST_PIONEERS: usize = 60;
const FETCHERS: usize = 20;
const BEARERS_PER_PIONEER: usize = 4;
/// Carriers who must be left without work, when land is needed and when not.
const FREE_BEARERS: u32 = 4;
const IDLE_BEARERS: u32 = 10;
/// Places so close to each other are the same for them, and so far away they look for land.
const SAME_PLACE: i32 = 6;
const LOOK: i32 = 20;

/// What another tower is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Need {
    Thing(Thing),
    Grass,
    Moor,
}

/// The mines for weapons that stand on land no tower holds.
fn open_mines(s: &Scene) -> Vec<Pos> {
    let is_open = |p: &Pos| s.v.reader().tile(*p).is_some_and(|t| !s.v.state().economy.is_guarded(t));
    [CoalMine, IronMine].into_iter().flat_map(|mine| s.census.of(mine)).map(|b| b.pos).filter(is_open).collect()
}

impl Mind {
    pub(super) fn expand(&mut self, s: &Scene, commands: &mut Vec<Command>) {
        let c = s.census;
        let towers: Vec<&Building> = c.buildings.iter().copied().filter(|b| b.kind.is_military()).collect();
        let sites = towers.iter().filter(|b| !b.is_finished()).count() as i64;
        let empty = towers.iter().filter(|b| b.is_finished() && !b.is_occupied()).count() as i64;
        // somebody has to go in
        let is_free = |m: &Movable| m.kind.soldier_class() == Some(SoldierClass::Infantry);
        let soldiers = s.v.reader().idle_soldiers(s.v.me()).filter(|m| is_free(m)).count() as i64;
        let free = soldiers - empty - sites;
        self.needs_soldiers = free <= 0;
        if free <= 0 || sites >= i64::from(self.level().towers) || self.books.no_place.contains_key(&Tower) {
            return;
        }
        // first those who make the material
        let is_basic_missing = BASIC[..3].iter().any(|k| c.all[*k] == 0 && !self.books.no_place.contains_key(k));
        let mut spare = budget(s);
        if let Some(house) = self.books.wants_house.filter(|_| !self.needs_ore(s)) {
            let cost = cost(s, house);
            spare = [spare[0] - cost[0], spare[1] - cost[1]];
        }
        let price = cost(s, Tower);
        if is_basic_missing || (0..2).any(|i| spare[i] < price[i]) {
            return;
        }
        let has_much = (0..2).all(|i| spare[i] >= price[i] + MUCH_SPARE);
        let keep = self.put_aside(s, Tower);
        let keeps = (0..2).all(|i| spare[i] >= price[i] + keep[i]);
        // pioneers of an enemy could take the way to a mine that no tower holds
        if super::tried(4)
            && keeps
            && let Some(at) = finder(s).find_guard(&open_mines(s))
        {
            commands.push(Command::Build { kind: Tower, at });
            return;
        }
        let needs = self.needs(s, free >= MANY_SPARE && has_much);
        for need in needs {
            // what is left for a stonecutter is not touched, unless there would be nothing for one to cut
            if !keeps && need != Need::Thing(Thing::Stone) {
                break;
            }
            let Some(target) = self.target(s, need, &towers) else { continue };
            let reach = towers.iter().map(|b| b.pos.distance(target)).min().unwrap_or(i32::MAX);
            let place = finder(s).find_towards(Tower, target, reach.saturating_sub(CLOSER));
            if let Some(at) = place.filter(|&at| need != Need::Grass || !is_mostly_water(s, at)) {
                commands.push(Command::Build { kind: Tower, at });
                return;
            }
        }
        self.books.no_place.insert(Tower, s.v.now() + 15_000);
    }

    /// What the land lacks, the worst first. `is_rich`: there is enough to take any land.
    pub(super) fn needs(&self, s: &Scene, is_rich: bool) -> Vec<Need> {
        let (c, home, people) = (s.census, s.home, s.v.people());
        let has_no_place = |kind| self.books.no_place.contains_key(&kind);
        let ore = |resource: Resource| home.riches.ore[resource.index()];
        let mut needs = Vec::new();
        let mut add = |is_needed: bool, need: Need| {
            if is_needed && !needs.contains(&need) {
                needs.push(need);
            }
        };
        add(home.stones.len() < FEW_STONES || self.books.no_stones, Need::Thing(Thing::Stone));
        let lacks_coal = ore(Resource::Coal) == 0 || (c.all[CoalMine] == 0 && has_no_place(CoalMine));
        let lacks_iron = ore(Resource::IronOre) == 0 || (c.all[IronMine] == 0 && has_no_place(IronMine));
        add(lacks_coal, Need::Thing(Thing::Coal));
        add(lacks_iron, Need::Thing(Thing::Iron));
        // where geologists may find some
        add(lacks_coal || lacks_iron, Need::Thing(Thing::Hope));
        // nothing miners like is made without water
        let has_mine = c.all[CoalMine] + c.all[IronMine] > 0;
        let lacks_water = home.rivers.is_empty() || has_no_place(Waterworks);
        add(has_mine && lacks_water && c.all[Waterworks] == 0, Need::Thing(Thing::River));
        let room = c.free_grass(home) - home.trees.len() as i64 - home.stones.len() as i64;
        add(room < ROOM, Need::Grass);
        add(home.stones.len() < SOME_STONES, Need::Thing(Thing::Stone));
        add(home.trees.len() < FEW_TREES, Need::Thing(Thing::Tree));
        add(home.rivers.is_empty() || has_no_place(Waterworks), Need::Thing(Thing::River));
        add(people.drink_farm() == Some(RiceFarm) && home.riches.moor < MOOR, Need::Moor);
        let has_other = self.books.no_place.keys().any(|&k| !k.is_mine() && k != Tower && k != Hospital);
        add(has_other, Need::Grass);
        // gold when the list has come that far
        let list = self.character.build_order(people);
        for (mine, resource, thing) in
            [(GoldMine, Resource::GoldOre, Thing::Gold), (GemsMine, Resource::Gemstone, Thing::Gems)]
        {
            let before = list.iter().position(|o| o.0 == mine).unwrap_or(list.len());
            let is_next = before < list.len() && list[..before].iter().all(|&(kind, count)| c.all[kind] >= count);
            add(is_next && ore(resource) == 0, Need::Thing(thing));
            add(is_next && ore(resource) == 0, Need::Thing(Thing::Hope));
        }
        // more coal and iron before the mines there are run dry
        let mines = |kind| c.of(kind).filter(|b| b.is_finished() && b.cannot_work).count() > 0;
        add(mines(CoalMine) || has_no_place(CoalMine), Need::Thing(Thing::Coal));
        add(mines(IronMine) || has_no_place(IronMine), Need::Thing(Thing::Iron));
        add(is_rich, Need::Grass);
        needs
    }

    /// The nearest place with what is needed that no own tower reaches.
    fn target(&self, s: &Scene, need: Need, towers: &[&Building]) -> Option<Pos> {
        let territory = s.v.numbers().house(Tower).territory;
        let land = s.v.land();
        let away = |p: Pos| towers.iter().map(|b| b.pos.distance(p)).min().unwrap_or(0);
        let places: Vec<Pos> = match need {
            Need::Thing(thing) => s.world.all(thing, 4).collect(),
            Need::Grass => s.world.meadows(MEADOW).collect(),
            Need::Moor => s.world.moors(BOG).collect(),
        };
        let mut places: Vec<(i32, i32, Pos)> = places
            .into_iter()
            .map(|p| (away(p), p.distance(s.census.center), p))
            .filter(|p| p.0 * 10 > territory * 7)
            .collect();
        places.sort_unstable();
        // somebody can stand beside a stone or on a shore, but not on it
        let is_reachable = |p: Pos| {
            let mut around = [p].into_iter().chain(Dir::ALL.into_iter().map(|d| p.steps(d, 2)));
            around.any(|p| land.connected(s.census.center, p, false))
        };
        places.into_iter().take(40).find(|p| is_reachable(p.2)).map(|p| p.2)
    }

    /// Carriers without work take land. The original has no pioneers, but there no tower needs more
    /// than one soldier.
    pub(super) fn send_pioneers(&mut self, s: &Scene, commands: &mut Vec<Command>) {
        let (c, r) = (s.census, s.v.reader());
        if s.home.border.is_empty() || c.all.sum() < 4 {
            return;
        }
        let is_pioneer = |m: &&Movable| m.player == s.v.me() && m.kind == MovableKind::Pioneer && m.visible;
        let pioneers: Vec<&Movable> = s.v.state().movables.iter().filter(is_pioneer).collect();
        let (bearer, pioneer) = (MovableKind::Bearer, MovableKind::Pioneer);
        // some carriers always stay carriers, and whoever waits for a worker gets one back
        let is_short = |b: &Building| matches!(r.why_idle(b.id), Some(Idle::NoWorker { tool: None, .. }));
        if c.idle_bearers() < FREE_BEARERS && c.buildings.iter().any(|b| is_short(b)) {
            let at_home = pioneers.iter().filter(|m| r.partition_at(m.pos) == c.base).count().min(PIONEERS);
            if at_home > 0 {
                commands.push(Command::Convert { from: pioneer, to: bearer, count: at_home as u16, at: c.center });
            }
        }
        // nothing goes on without stones, whatever else the carriers have to do
        let is_urgent = self.is_out_of_stones(s) || self.needs_soldiers;
        let all = c.movables(bearer) as usize + pioneers.len();
        let most = (if is_urgent { PIONEERS } else { 0 }).max(all / BEARERS_PER_PIONEER).min(MOST_PIONEERS);
        let keep = if is_urgent { FREE_BEARERS } else { IDLE_BEARERS.max(c.all.sum() * 6 / 5) };
        let missing = most.saturating_sub(pioneers.len()).min(c.idle_bearers().saturating_sub(keep) as usize);
        if missing > 0 {
            commands.push(Command::Convert { from: bearer, to: pioneer, count: missing as u16, at: c.center });
        }
        // the first ones fetch what is missing, and the others make the land rounder
        let mut others = &pioneers[..];
        if let Some(target) = self.border_to_go_on(s) {
            let (group, rest) = pioneers.split_at(pioneers.len().min(FETCHERS));
            others = rest;
            let is_elsewhere = |m: &&&Movable| works_at(m).is_none_or(|p| p.distance(target) > SAME_PLACE);
            work(group.iter().filter(is_elsewhere).map(|m| m.id).collect(), target, commands);
        }
        let has_land = |p: Pos| s.home.border.nearest(p, LOOK, |_| true).is_some();
        let is_done = |m: &&&Movable| works_at(m).is_none_or(|p| !has_land(p));
        let land = s.v.land();
        let is_reachable = |b: Pos| land.connected(c.center, b, false);
        if let Some(border) = s.home.border.nearest(s.home.middle(), s.v.size().0, is_reachable) {
            work(others.iter().filter(is_done).map(|m| m.id).collect(), border, commands);
        }
    }

    /// The place at the own border that is nearest to what is missing.
    fn border_to_go_on(&self, s: &Scene) -> Option<Pos> {
        let land = s.v.land();
        let far = s.v.size().0;
        self.needs(s, false).into_iter().filter(|&need| need != Need::Moor).take(3).find_map(|need| {
            let border = |p: Pos| s.home.border.nearest(p, far, |b| land.connected(s.census.center, b, false));
            let from = s.census.center;
            let there = match need {
                Need::Thing(thing) => s.world.nearest(thing, 4, from, far, |p| land.owner(p).is_none())?,
                Need::Grass => s.world.meadows(MEADOW).filter(|&p| land.owner(p).is_none()).min_by_key(|p| (p.distance(from), *p))?,
                Need::Moor => return None,
            };
            border(there)
        })
    }

    /// Shares of swords, spears and bows. Many bows are of use only to somebody who can protect
    /// them, and that do mostly those who are better by the numbers of this match. In the original
    /// these are always the pikemen, for they have twice as much armour there.
    fn shares(&mut self, s: &Scene) -> [u32; 3] {
        let outside = s.v.reader().idle_soldiers(s.v.me()).count();
        self.care.has_army = outside >= if self.care.has_army { 15 } else { 20 };
        let people = s.v.people();
        let [sword, special, bow] = [Arm::Swordsman, Arm::Pikeman, Arm::Bowman].map(|arm| {
            let kind = people.soldier(arm, s.v.own().mana.level(arm));
            worth(s.v.numbers(), kind, s.v.numbers().health(people, kind))
        });
        // some peoples have one who shoots in the place of the pikemen
        let shoots = people.soldier(Arm::Pikeman, 0).shoots();
        match self.care.has_army {
            _ if shoots && special > bow => [1000, 700, 150],
            _ if shoots => [1000, 150, 700],
            true if special > sword => [150, 1000, 800],
            true => [1000, 150, 800],
            false => [1000, 300, 700],
        }
    }

    pub(super) fn order_weapons(&mut self, s: &Scene, commands: &mut Vec<Command>) {
        let shares = self.shares(s);
        let Some(partition) = s.v.reader().partition(s.census.base) else { return };
        let now = &partition.settings.production;
        for (good, share) in s.v.people().weapons().into_iter().zip(shares) {
            if now.weapon_shares.get(good) != share {
                commands.push(Command::SetProductionShare { at: s.census.center, good, share });
            }
        }
        // two swordsmen first: only they and pikemen can hold towers
        let is_first = s.v.now() < 60 * MINUTE && s.census.infantry() < 2;
        let amount = if is_first { 2 } else { 0 };
        if now.ordered(Good::Sword) != amount && (is_first || now.ordered(Good::Sword) > 0) {
            commands.push(Command::OrderGoods { at: s.census.center, good: Good::Sword, amount });
        }
    }
}

fn work(movables: Vec<MovableId>, at: Pos, commands: &mut Vec<Command>) {
    if !movables.is_empty() {
        commands.push(Command::Work { movables, at: Some(at) });
    }
}

/// Of the land a tower here would hold.
fn is_mostly_water(s: &Scene, at: Pos) -> bool {
    let radius = s.v.numbers().house(Tower).territory;
    let places = Dir::ALL.iter().flat_map(|&d| (1..=4).map(move |n| at.steps(d, n * radius / 4)));
    let places: Vec<Pos> = places.collect();
    let land = s.v.land();
    let water = places.iter().filter(|&&p| !land.inside(p) || land.landscape(p).is_water()).count();
    water * 100 > places.len() * MOST_WATER
}
