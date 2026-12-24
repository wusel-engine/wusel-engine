// Copyright (c) 2026 Marian (meue)
//
// Ported from monogameSettlers (https://github.com/meue/monogameSettlers), commit 95df2da3d0d2
//
// SPDX-License-Identifier: GPL-3.0-or-later AND MIT

//! What to build next, and what to tear down (`AiPlayer`, `AiPlayer.Smiths`).

use super::Mind;
use super::characters::houses;
use super::expand::{FEW_STONES, SOME_STONES};
use super::food::FIRST_FARMS;
use crate::jsettlers::explore::Explorers;
use crate::jsettlers::home::Census;
use crate::jsettlers::shortage::{fishes_in_vain, has_tool, is_hungry, order_tools, wants_stone_mine};
use crate::jsettlers::sites::Finder;
use crate::jsettlers::{Fixes, Scene, build};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, VecDeque};
use wusel_s3::arena::BuildingId;
use wusel_s3::building::status::Idle;
use wusel_s3::building::{Building, Part};
use wusel_s3::command::Command;
use wusel_s3::data;
use wusel_s3::geo::Pos;
use wusel_s3::ground::Crop;
use wusel_s3::kinds::BuildingKind::{self, *};
use wusel_s3::kinds::{Good, MovableKind, Priority, Resource};

/// What buildings are made of.
pub(super) const MATERIAL: [Good; 2] = [Good::Plank, Good::Stone];
/// Without these there will never be any more planks and stones.
pub(super) const BASIC: [BuildingKind; 4] = [Lumberjack, Sawmill, Stonecutter, Forester];

/// With fewer carriers without work a house is needed, or with fewer for each building
/// somebody works in.
const FREE_BEARERS: u32 = 6;
const BEARERS_PER_BUILDING: u32 = 4;
/// So many carriers without work are always enough.
const MANY_BEARERS: u32 = 25;
/// Trees that last a lumberjack some time, and lumberjacks for each forester when there are fewer.
/// With fewer than the second number for each there is no work for another one.
const TREES_EACH: usize = 20;
const FEWEST_TREES: usize = 8;
const LUMBERJACKS_EACH: u32 = 2;
/// Stones for each stonecutter; more of them would soon have nothing to do.
const STONES_EACH: usize = 6;
/// Beds that may be empty before a house is torn down.
const SPARE_BEDS: u32 = 15;
/// A site begins when so much is there, even if it needs more.
const TO_BEGIN: i64 = 8;
/// So many towers may be needed before there are stones in the land.
const TOWERS_TO_STONES: i64 = 3;
/// Each of those who make it may have so much of an order still to do.
const SOON: i64 = 6;
/// A forester stands by when there are so many trees, if they grow as fast as usual, and is needed
/// when a lumberjack has fewer than the second number.
const MANY_TREES: u32 = 30;
const FEW_TREES: usize = 15;
/// How far from its lumberjack a forester may be.
const NEXT_DOOR: i32 = 16;
/// With so many farms there is enough corn for beer.
const MANY_FARMS: u32 = 4;
/// Those who make building material: so many, and one more for so many buildings.
const PRODUCERS: u32 = 3;
const BUILDINGS_PER_PRODUCER: u32 = 8;
/// So many trunks wait for another sawmill.
const MANY_TRUNKS: u32 = 4;
/// With so much coal or iron ore there are enough mines.
const ENOUGH_ORE: u32 = 8;
/// What found no place is tried again after this time.
const NO_PLACE: u32 = 15_000;
/// Whoever finds nothing to do for so long is torn down.
const EXHAUSTED: u32 = 180_000;
/// So often it is sent somewhere else before. Lumberjacks go on, for trees grow again.
const MOVES: u32 = 3;
const NEXT_MOVE: u32 = 60_000;
/// Whoever was sent somewhere else and does nothing for so long finds nothing there either.
const IN_VAIN: u32 = 30_000;
/// With so much material to spare there may be one more site, and those who make it are enough.
const PLENTY: i64 = 8;
/// Goods that make a store worth its price, and what one can hold.
const WAITING_GOODS: u32 = 8;
const ROOM_OF_STOCK: u32 = 48;

/// What it remembers about buildings.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Books {
    /// What found no place, and until when it is not tried again.
    pub(super) no_place: BTreeMap<BuildingKind, u32>,
    /// Since when a building has nothing to do.
    idle: BTreeMap<BuildingId, u32>,
    /// Something could not be built because nobody has the tool for it.
    lacks_tool: bool,
    lacks_scythe: bool,
    /// Nobody cuts stones, and there is no place for anybody who could.
    pub(super) no_stones: bool,
    /// How often a building got another place to work at, and when the last time.
    moves: BTreeMap<BuildingId, (u32, u32)>,
    /// Where a hospital would help.
    pub(super) hospital: Option<Pos>,
    /// It saves for a house.
    pub(super) wants_house: Option<BuildingKind>,
}

/// Planks and stones that no site waits for.
pub(super) fn spare(s: &Scene) -> [i64; 2] {
    let requests = &s.v.state().economy.requests;
    let mut spare = MATERIAL.map(|good| i64::from(s.census.offered(good)));
    for b in s.census.buildings.iter().filter(|b| !b.is_finished()) {
        for request in b.requests().filter_map(|key| requests.get(key)) {
            if let Some(i) = MATERIAL.iter().position(|&good| good == request.good) {
                spare[i] -= i64::from(request.missing.unwrap_or(0));
            }
        }
    }
    spare
}

/// The same with what will soon be made. If nobody began before all of it is there, those who
/// make it would have no room for more most of the time.
pub(super) fn budget(s: &Scene) -> [i64; 2] {
    let c = s.census;
    let working = |kind| c.of(kind).filter(|b| b.is_occupied() && !b.cannot_work).count() as i64;
    let lasts = s.home.stones.len() >= SOME_STONES;
    let makers = [working(Sawmill), if lasts { working(Stonecutter) } else { 0 }];
    let spare = spare(s);
    [0, 1].map(|i| spare[i] + SOON * makers[i])
}

pub(super) fn cost(s: &Scene, kind: BuildingKind) -> [i64; 2] {
    MATERIAL.map(|good| i64::from(s.v.numbers().cost(s.v.people(), kind, good)))
}

/// Building sites without those of towers.
fn sites(c: &Census) -> u32 {
    c.buildings.iter().filter(|b| !b.is_finished() && !b.kind.is_military()).count() as u32
}

/// The trees there are will not last long.
fn is_bare(s: &Scene) -> bool {
    s.home.trees.len() < TREES_EACH * s.census.all[Lumberjack] as usize
}

/// How far from its place of work somebody goes.
fn radius(s: &Scene, kind: BuildingKind) -> i32 {
    s.v.numbers().house_of(s.v.people(), kind).radius
}

/// Settlers who come out of a house.
fn room(s: &Scene, b: &Building) -> u8 {
    s.v.numbers().house_of(b.people, b.kind).residents
}

fn waits_for_worker(b: &Building) -> bool {
    b.is_finished() && b.data().worker.is_some() && b.worker.is_none()
}

fn mines(c: &Census) -> u32 {
    [CoalMine, IronMine, GoldMine, GemsMine, StoneMine].iter().map(|&mine| c.all[mine]).sum()
}

/// A farm feeds more than one mine if its corn is not wasted, and each brewery needs one, too.
pub(super) fn most_farms(c: &Census) -> u32 {
    FIRST_FARMS.max(mines(c)) + c.all[Brewery]
}

/// What the first miners bring along lasts them some minutes, and nobody makes bread or meat sooner
/// than ten minutes after his farm was begun.
pub(super) fn needs_food(s: &Scene) -> bool {
    mines(s.census) > 0
}

/// Finished ones that nobody mans yet, or sites.
fn is_coming(c: &Census, kind: BuildingKind) -> bool {
    c.all[kind] > c.finished[kind] || c.of(kind).any(waits_for_worker)
}

/// Somebody who was sent to another place of work sits at home.
fn sits_around(s: &Scene, b: &Building) -> bool {
    matches!(s.v.reader().why_idle(b.id), Some(Idle::NothingFound))
}

impl Mind {
    /// It has nothing left to work on. The rules say so (`cannot_work`) once; when there is nothing
    /// at the next place of work either, they say no more, and only its worker shows it.
    fn finds_nothing(&self, s: &Scene, b: &Building) -> bool {
        let is_in_vain = |&since: &u32| s.v.now() >= since + IN_VAIN;
        b.cannot_work || (self.books.moves.contains_key(&b.id) && self.books.idle.get(&b.id).is_some_and(is_in_vain))
    }

    /// There are some, but none of them finds anything to work on.
    fn is_used_up(&self, s: &Scene, kind: BuildingKind) -> bool {
        s.census.all[kind] > 0 && s.census.of(kind).all(|b| b.is_finished() && self.finds_nothing(s, b))
    }

    /// Stonecutters who have work, and those who are to come.
    fn stonecutters(&self, s: &Scene) -> usize {
        s.census.of(Stonecutter).filter(|b| !b.is_finished() || !self.finds_nothing(s, b)).count()
    }

    /// There will be no more stones from the own land.
    pub(super) fn is_out_of_stones(&self, s: &Scene) -> bool {
        self.stonecutters(s) == 0 && (s.home.lacks_stones() || self.books.no_stones)
    }

    /// The next kinds of buildings, the most urgent first. The first one that finds a place is
    /// built.
    pub(super) fn wish(&mut self, s: &Scene) -> VecDeque<BuildingKind> {
        let c = s.census;
        let now = s.v.now();
        self.books.no_place.retain(|_, until| *until > now);
        self.books.lacks_tool = false;
        self.books.lacks_scythe = false;
        let houses = self.houses(s);
        self.books.wants_house = houses.first().copied();
        // without these the sites there are would wait for ever
        let mut wishes: Vec<BuildingKind> = BASIC[..3].iter().copied().filter(|&kind| self.is_used_up(s, kind)).collect();
        // (it waits for nothing it cannot pay: the stones it needs may be the last ones)
        if wants_stone_mine(s) && self.can_afford(s, StoneMine) {
            wishes.push(StoneMine);
        }
        let (fewest, most) = self.level().sites;
        let more = if self.level().window > 0 { budget(s).into_iter().min().unwrap_or(0).max(0) / PLENTY } else { 0 };
        if sites(c) >= self.character.sites.clamp(fewest, most) + more as u32 {
            wishes.retain(|&kind| self.is_possible(s, kind));
            return wishes.into();
        }
        // trees need the longest time of all
        let lumberjacks = c.all[Lumberjack];
        if is_bare(s) && c.all[Sawmill] > 0 && c.all[Forester] * LUMBERJACKS_EACH < lumberjacks {
            wishes.push(Forester);
        }
        wishes.extend(houses);
        if self.books.hospital.is_some() && c.all[Hospital] == c.finished[Hospital] {
            wishes.push(Hospital);
        }
        if self.wants_stock(s) {
            wishes.push(Stock);
        }
        wishes.extend(self.food(s));
        let list = self.character.build_order(s.v.people());
        let length = list.len() * self.level().list / 100;
        let (mut missing, busy) = self.growth.wishes(s, &list);
        missing.retain(|kind| match kind {
            Sawmill if c.all[Sawmill] > 0 && c.offered(Good::Trunk) < MANY_TRUNKS => false,
            Lumberjack | Sawmill | Forester => i64::from(c.offered(Good::Plank)) < PLENTY,
            Stonecutter => i64::from(c.offered(Good::Stone)) < PLENTY,
            Farm => c.all[Farm] < most_farms(c),
            _ => true,
        });
        wishes.extend(missing);
        let next = list.iter().take(length).filter(|(kind, count)| c.all[*kind] < *count).map(|o| o.0);
        wishes.extend(next.filter(|&kind| !self.is_too_early(s, kind)));
        wishes.extend(busy);
        let mut result: VecDeque<BuildingKind> = VecDeque::new();
        for kind in wishes {
            if !result.contains(&kind) && self.is_possible(s, kind) {
                result.push_back(kind);
            }
        }
        // whoever waits for a tool waits for ever without somebody who makes it
        let waits = |b: &Building| matches!(s.v.reader().why_idle(b.id), Some(Idle::NoWorker { tool: Some(_), .. }));
        let lacks_tool = self.books.lacks_tool || c.buildings.iter().any(|b| waits(b));
        let has_iron = c.all[IronMelt] > 0 || c.offered(Good::Iron) > 0;
        if lacks_tool && has_iron && c.all[Toolsmith] == 0 && self.is_possible(s, Toolsmith) {
            result.push_front(Toolsmith);
        }
        result
    }

    /// Nothing but its price and a place speaks against it.
    fn is_possible(&mut self, s: &Scene, kind: BuildingKind) -> bool {
        let c = s.census;
        let has_ore = |resource: Resource, good| {
            s.home.riches.ore[resource.index()] > 0 || c.offered(good) > 0
        };
        if data::building(s.v.people(), kind).is_none()
            || self.books.no_place.contains_key(&kind)
            || c.of(kind).any(waits_for_worker)
        {
            return false;
        }
        let is_useful = match kind {
            IronMelt => c.all[IronMine] > 0 || has_ore(Resource::IronOre, Good::IronOre),
            GoldMelt => c.all[GoldMine] > 0 || has_ore(Resource::GoldOre, Good::GoldOre),
            Forester => c.all[Forester] == c.finished[Forester] && self.forest(s).is_some(),
            Mill | PigFarm | Brewery => c.all[Farm] > 0,
            Baker => c.all[Mill] > 0,
            Slaughterhouse => c.all[PigFarm] > 0,
            Lumberjack => {
                let count = c.all[Lumberjack];
                let grows = c.all[Forester] * LUMBERJACKS_EACH >= count;
                count < 3 || grows || s.home.trees.len() >= FEWEST_TREES * count as usize
            }
            Stonecutter => self.stonecutters(s) * STONES_EACH < s.home.stones.len(),
            _ => true,
        };
        if is_useful && !has_tool(s, kind) {
            self.books.lacks_tool = true;
            self.books.lacks_scythe |= kind == Farm;
            return false;
        }
        is_useful
    }

    /// Where the next forester shall be: at the lumberjack with the fewest trees, or at home while
    /// there is none.
    fn forest(&self, s: &Scene) -> Option<Pos> {
        let c = s.census;
        if c.all[Lumberjack] == 0 {
            return Some(c.center);
        }
        let radius = radius(s, Lumberjack);
        let has_forester = |p: Pos| c.of(Forester).any(|f| f.work_center.distance(p) <= radius);
        let trees = |b: &Building| s.home.trees.iter().filter(|t| t.distance(b.work_center) <= radius).count();
        let lumberjacks = c.of(Lumberjack).filter(|b| !has_forester(b.work_center));
        let few = if is_bare(s) { usize::MAX } else { FEW_TREES };
        let poor = lumberjacks.map(|b| (trees(b), b.id, b.work_center)).filter(|b| b.0 < few);
        poor.min().map(|b| b.2)
    }

    /// The biggest house there is material for, and smaller ones in case it finds no place.
    /// Nothing if there are enough carriers.
    fn houses(&self, s: &Scene) -> Vec<BuildingKind> {
        let c = s.census;
        const ALL: [BuildingKind; 3] = [BigResidence, MediumResidence, SmallResidence];
        if ALL.iter().any(|&kind| c.all[kind] > c.finished[kind]) {
            return Vec::new();
        }
        // those who will still come out of the houses there are
        let inside = |b: &Building| match &b.part {
            Part::Residence(r) => u32::from(room(s, b).saturating_sub(r.settlers)),
            _ => 0,
        };
        let coming: u32 = c.buildings.iter().map(|b| inside(b)).sum();
        let workplaces = c.buildings.iter().filter(|b| b.data().worker.is_some()).count() as u32;
        let idle = c.idle_bearers() + coming;
        let is_short = idle < FREE_BEARERS
            || idle < MANY_BEARERS && c.movables(MovableKind::Bearer) + coming <= BEARERS_PER_BUILDING * workplaces;
        if !is_short {
            return Vec::new();
        }
        // the first big one would take the material of half a dozen others
        let spare = budget(s);
        let is_paid = |kind| kind != BigResidence || (0..2).all(|i| spare[i] >= cost(s, kind)[i]);
        let is_allowed = |&&(kind, sawmills, stonecutters): &&(BuildingKind, u32, u32)| {
            c.finished[Sawmill] >= sawmills && c.finished[Stonecutter] >= stonecutters && is_paid(kind)
        };
        let big = houses(s.v.people());
        let mut kinds: Vec<BuildingKind> = big.iter().filter(is_allowed).map(|h| h.0).collect();
        kinds.push(SmallResidence);
        kinds
    }

    /// Gold and gems lie around, and the smiths would stop when there is no room for more.
    fn wants_stock(&self, s: &Scene) -> bool {
        let c = s.census;
        let riches: u32 = [Good::Gold, Good::Gems].map(|good| s.v.reader().goods_stored(s.v.me(), good)).iter().sum();
        c.all[Stock] == c.finished[Stock] && riches >= WAITING_GOODS + c.all[Stock] * ROOM_OF_STOCK
    }

    /// The list wants it, but it would only take from others what they need more, or stand still
    /// like those there are.
    fn is_too_early(&self, s: &Scene, kind: BuildingKind) -> bool {
        let c = s.census;
        let lacks_corn = || self.growth.is_short(s, Good::Crop);
        match kind {
            Brewery => c.all[Farm] < MANY_FARMS && (lacks_corn() || is_hungry(s)),
            // gold makes nobody stronger who has no soldiers
            GoldMine | GemsMine | GoldMelt if c.finished[CoalMine] == 0 || c.finished[IronMine] == 0 => true,
            GoldMine | GemsMine => is_hungry(s),
            // new miners bring a meal along, so one more helps even where others are hungry
            CoalMine => c.all[kind] > 0 && c.offered(Good::Coal) >= ENOUGH_ORE,
            IronMine => c.all[kind] > 0 && c.offered(Good::IronOre) >= ENOUGH_ORE,
            Sawmill => c.all[kind] > 0 && c.offered(Good::Trunk) < MANY_TRUNKS,
            Farm | Waterworks | Mill | Baker | PigFarm | Slaughterhouse if !needs_food(s) => true,
            _ => self.growth.is_idle(kind),
        }
    }

    /// Who makes more of the planks or stones that the next building waits for, unless somebody
    /// is about to.
    fn more_material(&mut self, s: &Scene, next: BuildingKind) -> Option<BuildingKind> {
        let (c, r) = (s.census, s.v.reader());
        let [lacks_planks, lacks_stones] = self.lacks(s, next);
        let without_trees = c.of(Lumberjack).filter(|b| matches!(r.why_idle(b.id), Some(Idle::NothingFound)));
        let has_trees = 3 * without_trees.count() as u32 <= c.finished[Lumberjack];
        let wood = match () {
            _ if c.offered(Good::Trunk) >= MANY_TRUNKS && (c.all[Sawmill] == 0 || self.growth.is_busy(Sawmill)) => Sawmill,
            _ if has_trees => Lumberjack,
            _ => Forester,
        };
        let has_stones = s.home.stones.len() >= FEW_STONES;
        let kinds = [(lacks_stones && has_stones).then_some(Stonecutter), lacks_planks.then_some(wood)];
        let most = PRODUCERS + c.all.sum() / BUILDINGS_PER_PRODUCER;
        kinds.into_iter().flatten().find(|&kind| {
            let is_new = !is_coming(c, kind) && c.all[kind] < most;
            is_new && self.is_possible(s, kind) && self.can_afford(s, kind)
        })
    }

    /// What must be left when a building is begun: enough for a stonecutter, for without any stones
    /// there is no end to waiting, and for a tower to where there are more when hardly any are left
    /// at home.
    pub(super) fn put_aside(&self, s: &Scene, kind: BuildingKind) -> [i64; 2] {
        let c = s.census;
        let is_first = c.all[kind] == 0 && matches!(kind, Lumberjack | Sawmill);
        if matches!(kind, Stonecutter | StoneMine) || is_first || self.is_used_up(s, kind) {
            return [0; 2];
        }
        let is_basic = matches!(kind, Lumberjack | Sawmill | Toolsmith);
        let has_stones = s.home.stones.len() >= FEW_STONES && c.of(Stonecutter).any(|b| b.is_occupied() && !self.finds_nothing(s, b));
        let keeps_one = if is_basic { c.all[Stonecutter] == 0 } else { !has_stones };
        let towers = match s.home.stones.len() {
            _ if kind == Tower => 0,
            _ if self.is_out_of_stones(s) => TOWERS_TO_STONES,
            0..FEW_STONES => 1,
            _ if !BASIC.contains(&kind) && self.needs_ore(s) => 1,
            _ => 0,
        };
        let (cutter, tower) = (cost(s, Stonecutter), cost(s, Tower));
        [0, 1].map(|i| if keeps_one { cutter[i] } else { 0 } + towers * tower[i])
    }

    /// A tower to where coal or iron is comes before everything but wood and stones, for nothing
    /// takes as long as the way from there to the first sword.
    pub(super) fn needs_ore(&self, s: &Scene) -> bool {
        let has = |resource: Resource| s.home.riches.ore[resource.index()] > 0;
        let is_coming = s.census.buildings.iter().any(|b| b.kind.is_military() && !b.is_finished());
        let can_go = !self.needs_soldiers && !is_coming && !self.books.no_place.contains_key(&Tower);
        can_go && !(has(Resource::Coal) && has(Resource::IronOre))
    }

    /// There is enough to begin with, and for what may be needed more.
    pub(super) fn can_afford(&self, s: &Scene, kind: BuildingKind) -> bool {
        self.lacks(s, kind) == [false; 2]
    }

    /// The material there is too little of for a building.
    fn lacks(&self, s: &Scene, kind: BuildingKind) -> [bool; 2] {
        let (cost, keep) = (cost(s, kind), self.put_aside(s, kind));
        let is_first = matches!(kind, Lumberjack | Sawmill | Stonecutter) && self.is_used_up(s, kind);
        // nobody else gets any before
        let spare = if is_first { MATERIAL.map(|good| i64::from(s.census.offered(good))) } else { budget(s) };
        // when there is no room for more, waiting does not help
        let is_full = |b: &Building| matches!(s.v.reader().why_idle(b.id), Some(Idle::NoRoom(_)));
        [(0, Sawmill), (1, Stonecutter)].map(|(i, maker)| {
            let needed = cost[i].min(TO_BEGIN);
            let is_enough = spare[i] >= needed + keep[i] || (spare[i] >= needed && s.census.of(maker).any(is_full));
            cost[i] > 0 && !is_enough
        })
    }

    /// Looks for a place for the next wish, and builds it. It saves for what it cannot pay yet;
    /// only those who make the material may come before.
    pub(super) fn build(&mut self, s: &Scene, commands: &mut Vec<Command>) {
        let Some(mut kind) = self.wishes.pop_front() else { return };
        if !self.can_afford(s, kind) {
            self.wishes.clear();
            let is_missing = |k: &BuildingKind| *k != kind && s.census.all[*k] == 0;
            let missing: Vec<BuildingKind> = BASIC.into_iter().filter(is_missing).collect();
            let first = missing.into_iter().find(|&k| self.is_possible(s, k) && self.can_afford(s, k));
            let Some(first) = first.or_else(|| self.more_material(s, kind)) else { return };
            kind = first;
        }
        match self.place(s, kind) {
            Some(at) => {
                self.wishes.clear();
                if kind == Hospital {
                    self.books.hospital = None;
                }
                commands.push(Command::Build { kind, at });
            }
            None => {
                self.books.no_place.insert(kind, s.v.now() + NO_PLACE);
            }
        }
    }

    fn place(&self, s: &Scene, kind: BuildingKind) -> Option<Pos> {
        let finder = finder(s);
        match kind {
            Forester => {
                let forest = self.forest(s)?;
                finder.find_towards(kind, forest, NEXT_DOOR)
            }
            Hospital => finder.find_towards(kind, self.books.hospital?, s.v.numbers().house(Tower).territory),
            _ => finder.find(kind),
        }
    }

    /// What needs no more than a look every ten seconds.
    pub(super) fn tidy(&mut self, s: &Scene, commands: &mut Vec<Command>) {
        self.stop_foresters(s, commands);
        self.books.no_stones = self.stonecutters(s) == 0 && finder(s).find(Stonecutter).is_none();
        let command = self.give_back(s).or_else(|| self.tear_down(s));
        commands.extend(command);
        // (sparing iron here was tried: no more soldiers in ten matches)
        build::limit_builders(s, false, commands);
        build::hurry(s, commands);
        let mut tools = Vec::new();
        order_tools(s, 0, most_farms(s.census), &mut tools);
        // a rod nobody waits for would be a sword less
        let fisher_waits = s.census.of(Fisher).any(waits_for_worker);
        let is_for_nobody = |c: &Command| matches!(c, Command::OrderGoods { good: Good::FishingRod, .. }) && !fisher_waits;
        commands.extend(tools.into_iter().filter(|c| !is_for_nobody(c)));
        self.order_scythe(s, commands);
        self.share_goods(s, commands);
        self.order_weapons(s, commands);
        let busy = self.thieves.busy();
        let explorers: &mut Explorers = &mut self.explorers;
        explorers.explore(s, &busy, commands);
        self.send_pioneers(s, commands);
    }

    /// For the first farms, before anybody is hungry.
    fn order_scythe(&self, s: &Scene, commands: &mut Vec<Command>) {
        let Some(partition) = s.v.reader().partition(s.census.base) else { return };
        let is_ordered = partition.settings.production.ordered(Good::Scythe) > 0;
        if self.books.lacks_scythe && !is_ordered && s.census.offered(Good::Scythe) == 0 {
            commands.push(Command::OrderGoods { at: s.census.center, good: Good::Scythe, amount: 1 });
        }
    }

    /// Foresters who have planted enough leave the land to others.
    fn stop_foresters(&self, s: &Scene, commands: &mut Vec<Command>) {
        let many = (MANY_TREES * s.v.numbers().growth(Crop::Tree) / 100).max(10) as usize;
        for b in s.census.of(Forester).filter(|b| b.is_finished()) {
            let radius = radius(s, Forester);
            let trees = s.home.trees.iter().filter(|t| t.distance(b.work_center) <= radius).count();
            let enough = if b.priority == Priority::Stopped { many * 2 / 3 } else { many };
            let priority = if trees >= enough { Priority::Stopped } else { Priority::Low };
            if b.priority != priority && b.priorities().contains(&priority) {
                commands.push(Command::SetPriority { building: b.id, priority });
            }
        }
    }

    /// What to take down when all stones are gone and nobody cuts any more: half of what is in it
    /// comes back, for the next stonecutter, who may be waiting for the last ones at his site. An
    /// empty stone pit first, then a site, then a house, for its people stay.
    fn give_back(&self, s: &Scene) -> Option<Command> {
        let c = s.census;
        let is_stuck = c.finished[Sawmill] > 0 && !self.books.no_stones && !s.home.lacks_stones();
        let works = c.of(Stonecutter).any(|b| b.is_finished() && !self.finds_nothing(s, b));
        let needs = match c.of(Stonecutter).find(|b| !b.is_finished()) {
            Some(site) => i64::from(build::missing(s, site)[1]),
            None => cost(s, Stonecutter)[1],
        };
        if !is_stuck || works || i64::from(c.offered(Good::Stone)) >= needs {
            return None;
        }
        let there = |b: &Building| cost(s, b.kind)[1] - i64::from(build::missing(s, b)[1]);
        let is_house = |b: &Building| matches!(b.part, Part::Residence(_));
        let rank = |b: &Building| match b.kind {
            Stonecutter if b.is_finished() => 4,
            Stonecutter => 0,
            _ if !b.is_finished() => 3,
            _ if is_house(b) => 2,
            Lumberjack if c.finished[Lumberjack] > 1 => 1,
            _ => 0,
        };
        let useful = c.buildings.iter().filter(|b| there(b) >= 2 && rank(b) > 0);
        let best = useful.max_by_key(|b| (rank(b), there(b), std::cmp::Reverse(b.id)));
        best.map(|b| Command::DestroyBuilding { building: b.id })
    }

    /// One building that is of no use any more.
    fn tear_down(&mut self, s: &Scene) -> Option<Command> {
        let (c, now) = (s.census, s.v.now());
        let is_digger = |b: &Building| matches!(b.kind, Stonecutter | Fisher | Lumberjack) || b.kind.is_mine();
        let mut idle = BTreeMap::new();
        for b in c.buildings.iter().filter(|b| b.is_finished() && is_digger(b)) {
            let is_idle = b.cannot_work || (self.books.moves.contains_key(&b.id) && sits_around(s, b));
            if is_idle || (b.kind == Fisher && fishes_in_vain(&self.catches, b, now)) {
                idle.insert(b.id, self.books.idle.get(&b.id).copied().unwrap_or(now));
            }
        }
        self.books.idle = idle;
        self.books.moves.retain(|id, _| c.buildings.iter().any(|b| b.id == *id));
        for b in c.buildings.iter().filter(|b| self.books.idle.contains_key(&b.id)) {
            // first to where there is more
            let (times, last) = self.books.moves.get(&b.id).copied().unwrap_or_default();
            let is_sure = self.finds_nothing(s, b) || (b.kind == Fisher && fishes_in_vain(&self.catches, b, now));
            if !is_sure || (times >= MOVES && b.kind != Lumberjack) || (times > 0 && now < last + NEXT_MOVE) {
                continue;
            }
            let radius = radius(s, b.kind);
            let is_other = |p: Pos| p.distance(b.work_center) > radius;
            let center = match b.kind {
                Stonecutter => s.home.stones.nearest(b.pos, 2 * radius, is_other),
                Fisher => s.home.fish.nearest(b.pos, 2 * radius, is_other),
                Lumberjack => s.home.trees.nearest(b.pos, 3 * radius, is_other),
                _ => None,
            };
            if let Some(center) = center {
                self.books.moves.insert(b.id, (times + 1, now));
                self.books.idle.remove(&b.id);
                return Some(Command::SetWorkCenter { building: b.id, center });
            }
        }
        // the forest of a lumberjack grows again
        let is_exhausted = |b: &&&Building| {
            b.kind != Lumberjack && self.books.idle.get(&b.id).is_some_and(|&since| now >= since + EXHAUSTED)
        };
        if let Some(b) = c.buildings.iter().find(is_exhausted) {
            return Some(Command::DestroyBuilding { building: b.id });
        }
        // houses everybody has moved out of
        let is_empty = |b: &&Building| {
            let is_left = matches!(&b.part, Part::Residence(r) if r.settlers >= room(s, b));
            is_left && c.free_beds() >= u32::from(room(s, b)) + SPARE_BEDS
        };
        let empty = c.buildings.iter().copied().find(|b| is_empty(&b));
        empty.or_else(|| self.in_the_way(s)).map(|b| Command::DestroyBuilding { building: b.id })
    }

    /// Somebody who makes material nobody needs, while others find no place.
    fn in_the_way<'a>(&self, s: &Scene<'a>) -> Option<&'a Building> {
        let c = s.census;
        let is_full = self.books.no_place.keys().any(|&k| !k.is_mine() && !matches!(k, Tower | Hospital | Forester));
        if !is_full || spare(s).into_iter().any(|n| n < 2 * PLENTY) {
            return None;
        }
        let has_no_room = |b: &&Building| matches!(s.v.reader().why_idle(b.id), Some(Idle::NoRoom(_)));
        let is_useless = |kind: &BuildingKind| c.finished[*kind] > PRODUCERS && self.growth.is_idle(*kind);
        [Lumberjack, Sawmill, Stonecutter].into_iter().filter(is_useless).find_map(|kind| c.of(kind).find(has_no_room))
    }
}

pub(super) fn finder<'a>(s: &Scene<'a>) -> Finder<'a> {
    Finder { v: s.v, home: s.home, census: s.census, world: s.world, fixes: &Fixes::ALL }
}
