// SPDX-License-Identifier: GPL-3.0-or-later

//! Puts up buildings with roads, for tests and tools. This is no computer player: it takes
//! the first place near the headquarters that works, and goes through a fixed list
//! ([`Economy`]).

use crate::State;
use crate::arena::ObjId;
use crate::commands::Command;
use crate::data::BuildingType;
use crate::geometry::{Dir, Pt};
use crate::object::Kind;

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
        if state.command(player, &Command::Build { building: typ, at }).is_err() {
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

/// Orders the buildings of a list one after the other.
#[derive(Clone, Debug)]
pub struct Economy {
    pub player: u8,
    pub list: Vec<BuildingType>,
    next: usize,
    /// Those there was no place for.
    pub left_out: Vec<BuildingType>,
}

impl Economy {
    /// Sites at the same time.
    const SITES: usize = 3;

    pub fn new(player: u8) -> Self {
        Self { player, list: ECONOMY.to_vec(), next: 0, left_out: Vec::new() }
    }

    /// Call it now and then: orders something as long as there are not many sites.
    pub fn go_on(&mut self, state: &mut State) {
        while self.next < self.list.len() && state.players[usize::from(self.player)].sites.len() < Self::SITES {
            let typ = self.list[self.next];
            self.next += 1;
            if build_near_headquarters(state, self.player, typ).is_none() {
                self.left_out.push(typ);
            }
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
