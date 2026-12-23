// Copyright (c) 2026 Marian (meue)
//
// Ported from monogameSettlers (https://github.com/meue/monogameSettlers), commit 95df2da3d0d2
//
// SPDX-License-Identifier: GPL-3.0-or-later AND MIT

//! Towers towards what the own land lacks (`AiPlayer.Expand`, `MapSurvey`).

use super::Mind;
use super::economy::{BASIC, cost, finder, spare};
use crate::jsettlers::Scene;
use crate::jsettlers::world::Thing;
use wusel_ai::s3::MINUTE;
use wusel_s3::building::Building;
use wusel_s3::command::Command;
use wusel_s3::geo::{Dir, Pos};
use wusel_s3::ground::Ground;
use wusel_s3::kinds::BuildingKind::*;
use wusel_s3::kinds::{Good, People, Resource, SoldierClass};

/// Fewer stones or trees than this are soon used up, and fewer than the second number of stones
/// do not last.
const FEW_STONES: usize = 8;
const SOME_STONES: usize = 24;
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

/// What another tower is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Need {
    Thing(Thing),
    Grass,
    Moor,
}

impl Mind {
    pub(super) fn expand(&mut self, s: &Scene, commands: &mut Vec<Command>) {
        let c = s.census;
        let towers: Vec<&Building> = c.buildings.iter().copied().filter(|b| b.kind.is_military()).collect();
        let sites = towers.iter().filter(|b| !b.is_finished()).count() as i64;
        let empty = towers.iter().filter(|b| b.is_finished() && !b.is_occupied()).count() as i64;
        if sites >= i64::from(self.level().towers) || self.books.no_place.contains_key(&Tower) {
            return;
        }
        // somebody has to go in
        let is_free = |m: &wusel_s3::movable::Movable| m.kind.soldier_class() == Some(SoldierClass::Infantry);
        let soldiers = s.v.reader().idle_soldiers(s.v.me()).filter(|m| is_free(m)).count() as i64;
        let free = soldiers - empty - sites;
        if free <= 0 {
            return;
        }
        // first those who make the material
        let is_basic_missing = BASIC[..3].iter().any(|k| c.all[*k] == 0 && !self.books.no_place.contains_key(k));
        let mut spare = spare(s);
        if let Some(house) = self.books.wants_house {
            let cost = cost(s, house);
            spare = [spare[0] - cost[0], spare[1] - cost[1]];
        }
        let price = cost(s, Tower);
        if is_basic_missing || (0..2).any(|i| spare[i] < price[i]) {
            return;
        }
        let has_much = (0..2).all(|i| spare[i] >= price[i] + MUCH_SPARE);
        let needs = self.needs(s, free >= MANY_SPARE && has_much);
        for need in needs {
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
    fn needs(&self, s: &Scene, is_rich: bool) -> Vec<Need> {
        let (c, home, people) = (s.census, s.home, s.v.people());
        let has_no_place = |kind| self.books.no_place.contains_key(&kind);
        let ore = |resource: Resource| home.riches.ore[resource.index()];
        let mut needs = Vec::new();
        let mut add = |is_needed: bool, need: Need| {
            if is_needed && !needs.contains(&need) {
                needs.push(need);
            }
        };
        add(home.stones.len() < FEW_STONES, Need::Thing(Thing::Stone));
        let lacks_coal = ore(Resource::Coal) == 0 || (c.all[CoalMine] == 0 && has_no_place(CoalMine));
        let lacks_iron = ore(Resource::IronOre) == 0 || (c.all[IronMine] == 0 && has_no_place(IronMine));
        add(lacks_coal, Need::Thing(Thing::Coal));
        add(lacks_iron, Need::Thing(Thing::Iron));
        // where geologists may find some
        add(lacks_coal || lacks_iron, Need::Thing(Thing::Hope));
        let room = c.free_grass(home) - home.trees.len() as i64 - home.stones.len() as i64;
        add(room < ROOM, Need::Grass);
        add(home.stones.len() < SOME_STONES, Need::Thing(Thing::Stone));
        add(home.trees.len() < FEW_TREES, Need::Thing(Thing::Tree));
        add(home.rivers.is_empty() || has_no_place(Waterworks), Need::Thing(Thing::River));
        add(people == People::Asian && home.riches.moor < MOOR, Need::Moor);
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

    /// How many soldiers of each arm. Many bows are of use only to somebody who can protect them.
    fn shares(&mut self, s: &Scene) -> [u32; 3] {
        let outside = s.v.reader().idle_soldiers(s.v.me()).count();
        self.care.has_army = outside >= if self.care.has_army { 15 } else { 20 };
        if self.care.has_army { [150, 1000, 800] } else { [1000, 300, 700] }
    }

    pub(super) fn order_weapons(&mut self, s: &Scene, commands: &mut Vec<Command>) {
        let shares = self.shares(s);
        let Some(partition) = s.v.reader().partition(s.census.base) else { return };
        let now = &partition.settings.production;
        for (good, share) in [Good::Sword, Good::Spear, Good::Bow].into_iter().zip(shares) {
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

/// Of the land a tower here would hold.
fn is_mostly_water(s: &Scene, at: Pos) -> bool {
    let radius = s.v.numbers().house(Tower).territory;
    let places = Dir::ALL.iter().flat_map(|&d| (1..=4).map(move |n| at.steps(d, n * radius / 4)));
    let places: Vec<Pos> = places.collect();
    let land = s.v.land();
    let water = places.iter().filter(|&&p| !land.inside(p) || land.landscape(p).is_water()).count();
    water * 100 > places.len() * MOST_WATER
}
