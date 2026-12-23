// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Questions of a computer player that the rules themselves do not ask. All of them only
//! look at the state; who searches for ways brings a [`Finder`] of his own.
//!
//! Others are where they belong:
//!
//! | Question | Answer |
//! |---|---|
//! | What can be built here? | [`State::quality`], [`State::may_build`] |
//! | Nearest warehouse by road | [`State::nearest_warehouse`] |
//! | What is there to do around a place? | [`State::work_near`], [`State::mine_yield`] |
//! | How well does a building work? | [`State::productivity`] |
//! | Buildings, sites, roads, ships, people wanted | the lists of [`Player`](crate::player::Player) |
//! | Who can attack whom, with how many? | [`State::is_attackable`], [`State::attackers_for`], [`State::sea_attackers_for`], [`State::soldiers_for_attack`] |
//! | Where can soldiers land? | [`State::landing_places`], [`State::sea_attack_sources`] |
//! | Can it come down? | [`State::may_be_demolished`], [`State::is_useless`], [`State::destruction_changes_land`] |
//! | Where can the expedition go? | [`State::next_harbor_place`], [`State::can_settle`], [`State::harbor_place_is_free`] |
//!
//! A person sees less than some of these tell: how strong an enemy is inside his buildings,
//! or what lies in the ground.

use crate::State;
use crate::arena::ObjId;
use crate::buildings::What;
use crate::data::{BuildingType, Good, Job, Quality, RANKS, SOLDIERS};
use crate::geometry::{Dir, Pt};
use crate::numbers::Numbers;
use crate::object::Kind;
use crate::path::{FAR, Finder, Traveller};
use crate::settings::SeaAttack;
use crate::ships::sea_attack::Landing;

/// Work for one building at a place.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WorkNear {
    /// Trees to fell, granite, places to fish from, ripe fields, animals. Mines and wells:
    /// what is in the ground.
    pub ready: u32,
    /// Free nodes to plant or pile something up.
    pub room: u32,
}

/// Goods for a building or site.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Wanted {
    /// Not even ordered yet.
    pub missing: u32,
    pub coming: u32,
}

/// Soldiers and the hit points they have together.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Force {
    pub soldiers: u32,
    pub strength: u32,
}

impl Force {
    fn add(&mut self, numbers: &Numbers, rank: usize, soldiers: u32) {
        self.soldiers += soldiers;
        self.strength += soldiers * u32::from(numbers.rank(rank).health);
    }
}

impl std::iter::Sum for Force {
    fn sum<I: Iterator<Item = Self>>(forces: I) -> Self {
        forces.fold(Self::default(), |a, b| Self {
            soldiers: a.soldiers + b.soldiers,
            strength: a.strength + b.strength,
        })
    }
}

/// An enemy building within reach.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Target {
    pub building: ObjId,
    pub at: Pt,
    pub typ: BuildingType,
    pub owner: u8,
    /// Who could be sent there on foot and by ship.
    pub by_land: Force,
    pub by_sea: Force,
    /// Who is inside.
    pub inside: Force,
}

/// A flag to which a new road could lead.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Junction {
    pub flag: ObjId,
    /// The new road.
    pub route: Vec<Dir>,
    /// The longest piece of the new road where no flag fits, in nodes.
    pub gap: u32,
    /// From the flag along the roads to the warehouse that is nearest for people on foot.
    pub to_warehouse: Option<(ObjId, u32)>,
}

impl State {
    // Roads

    /// Length of the way along roads. For goods crowded roads count as longer.
    pub fn way_length(&self, finder: &mut Finder, from: ObjId, to: ObjId, who: Traveller) -> Option<u32> {
        finder.road.find(self, from, to, who, FAR, None).map(|way| way.length)
    }

    /// Where a new road of at most `max` steps could lead along. The ends are not checked.
    pub fn route_for_road(&self, finder: &mut Finder, from: Pt, to: Pt, boats: bool, max: u32) -> Option<Vec<Dir>> {
        finder.free.for_road(self, from, to, boats, max)
    }

    /// The same, but with room for a flag at every other node.
    pub fn route_with_flags(&self, finder: &mut Finder, from: Pt, to: Pt, max: u32) -> Option<Vec<Dir>> {
        finder.flagged.find(self, from, to, false, max)
    }

    /// The longest piece of a new road where the player cannot put up a flag, in nodes. Next
    /// to the flags at its ends there is never room, so 1 is the least for a real road.
    pub fn longest_gap(&self, player: u8, from: Pt, route: &[Dir]) -> u32 {
        let (mut p, mut gap, mut longest) = (from, 0, 0);
        for &dir in &route[..route.len().saturating_sub(1)] {
            p = self.world.next(p, dir);
            gap = if self.flag_fits(player, p) { 0 } else { gap + 1 };
            longest = longest.max(gap);
        }
        longest
    }

    /// Could the player put up a flag here?
    pub fn flag_fits(&self, player: u8, p: Pt) -> bool {
        self.quality(p, player) != Quality::Nothing && !self.flag_next_to(p)
    }

    /// The player's flags within a radius, the nearest first, without one at the place
    /// itself.
    pub fn flags_near(&self, player: u8, at: Pt, radius: u32) -> Vec<ObjId> {
        let near = self.world.size().around(at, radius).filter(|&p| p != at);
        let mut flags = Vec::new();
        for flag in near.filter_map(|p| self.flag_at(p)) {
            // Around small maps the same node may come twice.
            if self.node(flag).player == player && !flags.contains(&flag) {
                flags.push(flag);
            }
        }
        flags
    }

    /// The flags to which a road can be built from a flag, the nearest first. Those that are
    /// connected with it already are left out.
    pub fn junctions(&self, finder: &mut Finder, from: ObjId, radius: u32, max: u32) -> Vec<Junction> {
        let (at, player) = (self.pos(from), self.node(from).player);
        let mut junctions = Vec::new();
        for flag in self.flags_near(player, at, radius) {
            if self.way_length(finder, flag, from, Traveller::Person).is_some() {
                continue;
            }
            let Some(route) = self.route_with_flags(finder, at, self.pos(flag), max) else { continue };
            let gap = self.longest_gap(player, at, &route);
            let any = |_: &Self, _| true;
            let to_warehouse = self.nearest_warehouse(&mut finder.road, player, flag, any, true, false, None);
            junctions.push(Junction { flag, route, gap, to_warehouse });
        }
        junctions
    }

    /// The nodes to which new roads could lead from the player's flags, by index of the
    /// node. The flags are among them.
    pub fn nodes_for_roads(&self, player: u8) -> Vec<bool> {
        let size = self.world.size();
        let mut reached = vec![false; size.count()];
        let own_flag = |&p: &Pt| self.flag_at(p).is_some_and(|flag| self.node(flag).player == player);
        let mut todo: Vec<Pt> = size.points().filter(own_flag).collect();
        for &p in &todo {
            reached[size.index(p)] = true;
        }
        while let Some(p) = todo.pop() {
            for next in size.neighbours(p) {
                let i = size.index(next);
                if !reached[i] && self.road_node(next, false) {
                    reached[i] = true;
                    todo.push(next);
                }
            }
        }
        reached
    }

    // Places for buildings

    /// Where the player could order a building, the nearest first, `at` included.
    pub fn places_for(&self, player: u8, typ: BuildingType, at: Pt, radius: u32) -> Vec<Pt> {
        let mut places: Vec<Pt> = std::iter::once(at).chain(self.world.size().around(at, radius)).collect();
        places.retain(|&p| self.may_build(player, typ, p).is_ok());
        places
    }

    /// Has the player a building or site of this type at most so far away?
    pub fn has_near(&self, player: u8, typ: BuildingType, at: Pt, radius: u32) -> bool {
        let near = |id: ObjId| self.world.size().distance(at, self.pos(id)) <= radius;
        let own = self.player(player);
        let buildings = own.usual[typ].iter().chain(&own.military).chain(&own.warehouses);
        buildings.filter(|&&b| self.building(b).typ == typ).any(|&b| near(b))
            || own.sites.iter().any(|&s| self.site(s).typ == typ && near(s))
    }

    /// How many nodes nobody owns yet are in the reach of a building that holds land. Enemy
    /// buildings may keep some of them.
    pub fn free_land_near(&self, typ: BuildingType, at: Pt) -> u32 {
        let radius = self.numbers.house(typ).territory;
        self.world.size().around(at, radius).filter(|&p| self.world.owner(p) == 0).count() as u32
    }

    // Goods and people

    /// What lies in all warehouses of the player.
    pub fn goods_in_warehouses(&self, player: u8, good: Good) -> u32 {
        self.player(player).warehouses.iter().map(|&w| self.warehouse(w).goods(good)).sum()
    }

    pub fn people_in_warehouses(&self, player: u8, job: Job) -> u32 {
        self.player(player).warehouses.iter().map(|&w| self.warehouse(w).people(job)).sum()
    }

    /// What a building or site still needs of a good. Sites count everything up to the end,
    /// workshops what fits in, and nothing while they are stopped.
    pub fn goods_wanted_by(&self, id: ObjId, good: Good) -> Wanted {
        match &self.get(id).kind {
            Kind::Site(site) => {
                let house = self.book(self.node(id).player).house(site.typ);
                let (needed, known, coming) = match good {
                    Good::Boards => (house.boards, site.known_boards(), site.ordered_boards.len()),
                    Good::Stones => (house.stones, site.known_stones(), site.ordered_stones.len()),
                    _ => return Wanted::default(),
                };
                Wanted { missing: usize::from(needed).saturating_sub(known) as u32, coming: coming as u32 }
            }
            Kind::Building(building) => match building.what {
                What::Usual(_) => self.usual_wants(id, good),
                What::Military(_) => self.military_wants(id, good),
                What::Warehouse(_) => Wanted::default(),
            },
            _ => Wanted::default(),
        }
    }

    /// What all buildings and sites of the player need of a good.
    pub fn goods_wanted(&self, player: u8, good: Good) -> Wanted {
        let own = self.player(player);
        let all = own.sites.iter().chain(own.usual.iter().flatten()).chain(&own.military);
        all.map(|&id| self.goods_wanted_by(id, good)).fold(Wanted::default(), |a, b| Wanted {
            missing: a.missing + b.missing,
            coming: a.coming + b.coming,
        })
    }

    // War

    /// Those of a military building who could attack a place; the best go first.
    pub fn attack_force(&self, finder: &mut Finder, building: ObjId, at: Pt) -> Force {
        let count = self.soldiers_for_attack(finder, building, at) as usize;
        let mut force = Force::default();
        for &soldier in self.military(building).troops.iter().rev().take(count) {
            force.add(&self.numbers, self.soldier_rank(soldier), 1);
        }
        force
    }

    /// The soldiers inside a building: the troops, or everybody in a warehouse.
    pub fn soldiers_in(&self, building: ObjId) -> Force {
        let mut force = Force::default();
        match &self.building(building).what {
            What::Military(military) => {
                for &soldier in &military.troops {
                    force.add(&self.numbers, self.soldier_rank(soldier), 1);
                }
            }
            What::Warehouse(warehouse) => {
                for rank in 0..RANKS {
                    force.add(&self.numbers, rank, warehouse.reserve[rank] + warehouse.people(SOLDIERS[rank]));
                }
            }
            What::Usual(_) => {}
        }
        force
    }

    /// Everybody the player could send across a sea, as far as it depends on him: from the
    /// buildings around his harbours there.
    pub fn sea_force(&self, finder: &mut Finder, player: u8, sea: u16) -> Force {
        self.landing_force(finder, player, &Landing { places: Vec::new(), seas: vec![sea] })
    }

    fn landing_force(&self, finder: &mut Finder, player: u8, landing: &Landing) -> Force {
        if self.settings.options.sea_attack == SeaAttack::Off || landing.seas.is_empty() {
            return Force::default();
        }
        let sources = self.sea_attack_sources(finder, player, landing);
        sources.into_iter().map(|s| self.attack_force(finder, s.building, self.pos(s.harbor))).sum()
    }

    /// Every building the player could attack now, by land or by sea.
    pub fn attack_targets(&self, finder: &mut Finder, player: u8) -> Vec<Target> {
        let mut targets = Vec::new();
        for owner in 0..self.players.len() as u8 {
            if !self.can_attack(owner, player) {
                continue;
            }
            let theirs = self.player(owner);
            for &building in theirs.military.iter().chain(&theirs.warehouses) {
                if !self.is_attackable(building, player) {
                    continue;
                }
                let at = self.pos(building);
                let own = self.attacking_buildings(player, building);
                let by_land = own.into_iter().map(|b| self.attack_force(finder, b, at)).sum();
                let mut by_sea = Force::default();
                if !self.player(player).harbors.is_empty() {
                    let landing = self.landing_places(finder, player, at);
                    by_sea = self.landing_force(finder, player, &landing);
                }
                if by_land == Force::default() && by_sea == Force::default() {
                    continue;
                }
                let (typ, inside) = (self.building(building).typ, self.soldiers_in(building));
                targets.push(Target { building, at, typ, owner, by_land, by_sea, inside });
            }
        }
        targets
    }

    // Harbours

    /// The places where the player could build a harbour or send an expedition.
    pub fn free_harbor_places(&self, player: u8) -> Vec<usize> {
        (0..self.world.seas.harbors.len()).filter(|&place| self.harbor_place_is_free(place, player)).collect()
    }

    /// Free places that an expedition from an own harbour could reach, the nearest first.
    pub fn colonies_from(&self, harbor: ObjId) -> Vec<usize> {
        let Some(from) = self.harbor_place(harbor) else { return Vec::new() };
        let player = self.node(harbor).player;
        let mut places: Vec<(u32, usize)> = Vec::new();
        for place in self.free_harbor_places(player) {
            if place != from
                && let Some(distance) = self.shortest_voyage(from, place)
            {
                places.push((distance, place));
            }
        }
        places.sort_unstable();
        places.into_iter().map(|(_, place)| place).collect()
    }

    /// Do ships from this harbour place reach any other one?
    pub fn has_sea_routes(&self, place: usize) -> bool {
        self.world.seas.harbors.get(place).is_some_and(|h| h.routes.iter().any(|routes| !routes.is_empty()))
    }

    /// The harbour places around a node, the nearest first.
    pub fn harbor_places_near(&self, at: Pt, radius: u32) -> Vec<usize> {
        let distance = |place: usize| self.world.size().distance(at, self.world.seas.harbors[place].pos);
        let all = (0..self.world.seas.harbors.len()).map(|place| (distance(place), place));
        let mut near: Vec<(u32, usize)> = all.filter(|&(distance, _)| distance <= radius).collect();
        near.sort_unstable();
        near.into_iter().map(|(_, place)| place).collect()
    }
}
