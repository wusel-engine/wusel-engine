// SPDX-License-Identifier: GPL-3.0-or-later

//! Puts up buildings with roads, for tests and tools. This is no computer player: it takes
//! the first place near the headquarters that works, and goes through a fixed list
//! ([`Economy`]) or towards one enemy ([`Invasion`]).

use crate::State;
use crate::arena::ObjId;
use crate::commands::Command;
use crate::data::{BuildingType, Quality};
use crate::geometry::{Dir, Pt};
use crate::object::Kind;
use crate::path::Finder;

/// Longest road to the next flag.
const ROAD: u32 = 30;
/// How far from the headquarters.
const FAR: u32 = 24;

/// Orders a building at the nearest place (mines: where there is most to dig), with a road that has as many flags as possible.
/// Answers with the place.
pub fn build_near_headquarters(state: &mut State, player: u8, typ: BuildingType) -> Option<Pt> {
    let hq = state.players[usize::from(player)].hq?;
    let mut places: Vec<Pt> = state.world.size().around(hq, FAR).collect();
    if typ.is_mine() {
        // The rich ones first.
        places.retain(|&at| state.mine_yield(typ, at) > 0);
        places.sort_by_key(|&at| std::cmp::Reverse(state.mine_yield(typ, at)));
    }
    for at in places {
        // (where a house stands already, the first game would put this one in its place)
        if state.may_build(player, typ, at).is_err()
            || state.command(player, &Command::Build { building: typ, at }).is_err()
        {
            continue;
        }
        if connect(state, player, state.world.next(at, Dir::SE)) {
            return Some(at);
        }
        // Not to be reached. The flag goes, and the site with it.
        let _ = state.command(player, &Command::DestroyFlag { at: state.world.next(at, Dir::SE) });
    }
    None
}

/// Everything it takes to make boards, food, beer, coins, tools and weapons.
pub const ECONOMY: [BuildingType; 24] = {
    use BuildingType as B;
    [
        B::Woodcutter, B::Sawmill, B::Quarry, B::Forester, B::Woodcutter, B::GoldMine, B::Farm, B::IronMine,
        B::CoalMine, B::IronSmelter, B::Armory, B::Metalworks, B::Mint, B::Well, B::Brewery, B::Farm, B::Mill,
        B::Bakery, B::Fishery, B::Hunter, B::CoalMine, B::PigFarm, B::Slaughterhouse, B::Forester,
    ]
};

fn sites(state: &State, player: u8, military: bool) -> usize {
    let sites = &state.players[usize::from(player)].sites;
    sites.iter().filter(|&&site| state.site(site).typ.is_military() == military).count()
}

/// Orders the buildings of a list one after the other.
#[derive(Clone, Debug)]
pub struct Economy {
    pub player: u8,
    pub list: Vec<BuildingType>,
    /// Sites at the same time, military ones not counted.
    pub sites: usize,
    next: usize,
    /// Those there was no place for.
    pub left_out: Vec<BuildingType>,
}

impl Economy {
    pub fn new(player: u8) -> Self {
        Self { player, list: ECONOMY.to_vec(), sites: 3, next: 0, left_out: Vec::new() }
    }

    /// Call it now and then: orders something as long as there are not many sites.
    pub fn go_on(&mut self, state: &mut State) {
        while self.next < self.list.len() && sites(state, self.player, false) < self.sites {
            let typ = self.list[self.next];
            self.next += 1;
            if build_near_headquarters(state, self.player, typ).is_none() {
                self.left_out.push(typ);
            }
        }
    }
}

/// Puts up military buildings towards another player and attacks him with everybody there is.
#[derive(Clone, Copy, Debug)]
pub struct Invasion {
    pub player: u8,
    pub enemy: u8,
}

impl Invasion {
    /// Military sites at the same time.
    const SITES: usize = 2;
    /// Places looked at in one go.
    const PLACES: usize = 40;
    /// It takes a few soldiers to get past a defender.
    const TROOP: u32 = 3;

    /// Call it now and then.
    pub fn go_on(self, state: &mut State) {
        self.connect_captured(state);
        // More buildings only where the enemy is still out of reach: they all take soldiers.
        if !self.attack(state) && sites(state, self.player, true) < Self::SITES {
            self.advance(state);
        }
    }

    /// Buildings taken from the enemy have no road to the own ones.
    fn connect_captured(self, state: &mut State) {
        let Some(hq) = state.players[usize::from(self.player)].hq else { return };
        let Some(home) = state.flag_at(state.world.next(hq, Dir::SE)) else { return };
        let own = state.objects().filter_map(|(_, object)| match &object.kind {
            Kind::Building(b) if b.node.player == self.player && b.typ.is_military() => Some(object.pos),
            _ => None,
        });
        let flags: Vec<Pt> = own.map(|at| state.world.next(at, Dir::SE)).collect();
        for flag in flags {
            if state.flag_at(flag).is_some_and(|f| !connected(state, f, home)) {
                connect(state, self.player, flag);
            }
        }
    }

    fn targets(self, state: &State) -> Vec<Pt> {
        let strongholds = state.objects().filter_map(|(_, object)| match &object.kind {
            Kind::Building(b) if b.node.player == self.enemy && (b.typ.is_military() || b.typ.is_warehouse()) => {
                Some(object.pos)
            }
            _ => None,
        });
        strongholds.collect()
    }

    /// Sends as many as can go to the building the most of them reach.
    fn attack(self, state: &mut State) -> bool {
        let mut finder = Finder::default();
        let best = self.targets(state).into_iter().map(|at| (state.attackers_for(&mut finder, self.player, at), at));
        let best = best.max_by_key(|&(soldiers, at)| (soldiers, at.y, at.x));
        let Some((soldiers, at)) = best.filter(|&(soldiers, _)| soldiers >= Self::TROOP) else { return false };
        state.command(self.player, &Command::Attack { at, soldiers, strong: true }).is_ok()
    }

    /// A building on the own land as close to the enemy as possible.
    fn advance(self, state: &mut State) {
        let world = &state.world;
        let targets = self.targets(state);
        let own = world.size().points().filter(|&p| world.owner(p) == self.player + 1);
        let mut places: Vec<Pt> = own.filter(|&p| state.quality(p, self.player) >= Quality::Hut).collect();
        let size = world.size();
        places.sort_by_key(|&p| (targets.iter().map(|&at| size.distance(p, at)).min(), p.y, p.x));
        for at in places.into_iter().take(Self::PLACES) {
            let types = [BuildingType::Fortress, BuildingType::Watchtower, BuildingType::Guardhouse];
            let built = |typ| state.command(self.player, &Command::Build { building: typ, at }).is_ok();
            if !types.into_iter().any(built) {
                continue;
            }
            let flag = state.world.next(at, Dir::SE);
            if connect(state, self.player, flag) {
                return;
            }
            let _ = state.command(self.player, &Command::DestroyFlag { at: flag });
        }
    }
}

/// Builds a road from a flag to the nearest other flag that is on the way to the
/// headquarters.
pub fn connect(state: &mut State, player: u8, from: Pt) -> bool {
    let Some(hq) = state.players[usize::from(player)].hq else { return false };
    let (Some(home), Some(start)) = (state.flag_at(state.world.next(hq, Dir::SE)), state.flag_at(from)) else {
        return false;
    };
    let mut flags: Vec<(u32, ObjId)> = state
        .objects()
        .filter(|&(id, o)| matches!(&o.kind, Kind::Flag(f) if f.node.player == player) && id != start)
        .map(|(id, o)| (state.world.size().distance(from, o.pos), id))
        .filter(|&(distance, _)| distance <= ROAD)
        .collect();
    flags.sort_unstable();
    for (_, flag) in flags {
        if flag != home && !connected(state, flag, home) {
            continue;
        }
        let to = state.pos(flag);
        let Some(route) = state.way_for_road(from, to, false, ROAD) else { continue };
        let road = Command::BuildRoad { from, route: route.clone(), boats: false };
        if state.command(player, &road).is_err() {
            continue;
        }
        let mut p = from;
        for dir in route {
            p = state.world.next(p, dir);
            let _ = state.command(player, &Command::SetFlag { at: p });
        }
        return true;
    }
    false
}

fn connected(state: &State, from: ObjId, to: ObjId) -> bool {
    let mut seen = vec![from];
    let mut i = 0;
    while let Some(&node) = seen.get(i) {
        if node == to {
            return true;
        }
        for road in state.node(node).routes.into_iter().flatten() {
            let next = state.other_end(road, node);
            if !seen.contains(&next) {
                seen.push(next);
            }
        }
        i += 1;
    }
    false
}
