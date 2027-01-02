// SPDX-License-Identifier: GPL-3.0-or-later

//! How well a house works where it stands, or would work somewhere: reckoned from the rules and from what
//! is there now, the same way its people go about it. Nothing is guessed, and nothing changes the match.

use crate::entity::{Id, Kind};
use crate::game::Game;
use crate::grid::{Pos, Spiral};
use crate::ids::{house, task};
use crate::job::nodes_ticks;
use crate::nature::{Search, look_around, stone_size};
use crate::path::{WalkerKind, fine_path};
use crate::production::{mine_kind, rest_rounds, round_ticks};
use std::collections::BTreeSet;
use wusel_formats::gamedata::{BuildingInfo, JobNode};

/// So many of the next things a worker goes for are looked at.
const NEXT: usize = 6;
/// So often he looks around for them at most, and waits so many ticks after a look for nothing.
const LOOKS: u32 = 200;
const PAUSE: u32 = 31;
/// Nobody has them nearer than so many fields: a hut that has them there works as well as it can.
const NEAR: u32 = 5;

/// What a house may be expected to do with what is there now, if it lacks neither food nor room.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Expected {
    /// Ticks from one piece to the next.
    pub ticks: u32,
    /// The same if everything were as good as it can be.
    pub best: u32,
    /// Of `ticks`: at work, on the way, at rest, in vain (looking for something counts, too).
    pub work: u32,
    pub way: u32,
    pub rest: u32,
    pub vain: u32,
    /// Of a hundred tries so many bring something.
    pub chance: u32,
    /// So many pieces are there: ore in the ground, trees, stones, fish. Of water only the places.
    pub left: u32,
    /// Fields to the next ones, on average.
    pub fields: u32,
}

impl Expected {
    /// 100: it could not be better. 0: there is nothing.
    pub fn percent(&self) -> u32 {
        if self.ticks == 0 { 0 } else { (self.best * 100).div_ceil(self.ticks).min(100) }
    }

    /// Pieces in ten minutes: with one more digit than those of one.
    pub fn in_ten_minutes(&self) -> u32 {
        let ten = crate::game::BEAT.minutes(10);
        if self.ticks == 0 { 0 } else { (ten + self.ticks / 2) / self.ticks }
    }
}

impl Game {
    /// What a house that stands does. None: nothing depends on its place.
    pub fn expected_of(&self, id: Id) -> Option<Expected> {
        let e = self.entities.get(id)?;
        let Kind::Building(b) = &e.kind else { return None };
        self.expected_from(e.owner, b.btype, e.pos, b.work_center, b.search[0])
    }

    /// The same for a house that would stand at `at`; the middle of its working area counts from there.
    pub fn expected_at(&self, player: u8, btype: u16, at: Pos, center: (i32, i32)) -> Option<Expected> {
        self.expected_from(player, btype, at, center, (0, 0))
    }

    fn expected_from(&self, player: u8, btype: u16, at: Pos, center: (i32, i32), seen: (u32, u32)) -> Option<Expected> {
        let tribe = self.tribe_of(player);
        let info = self.building_info(tribe, btype)?;
        match info.house_kind {
            house::MINE => self.expected_of_mine(tribe, btype, at, &info),
            house::GATHER => self.expected_of_gatherer(player, tribe, at, (center, seen), &info),
            _ => None,
        }
    }

    /// Each try takes one of the 64 cells around the mine, all alike: a cell with four or more of the ore always
    /// has some, one with a single piece once in four times. A try in vain costs a rest, a good one the work, too.
    fn expected_of_mine(&self, tribe: u8, btype: u16, at: Pos, info: &BuildingInfo) -> Option<Expected> {
        let (kind, _) = mine_kind(btype)?;
        let ore = |e: &crate::grid::SpiralEntry| {
            let c = at.offset(e.dx.into(), e.dy.into());
            let r = if self.world.inside(c) && !self.world.walled_off(at, c) { self.world.resource[self.world.idx(c)] } else { 0 };
            if r >> 4 == kind { u32::from(r & 15) } else { 0 }
        };
        let cells = &Spiral::get().entries[..64];
        let left: u32 = cells.iter().map(ore).sum();
        let surely = self.tweaks.agreed.mines & 1 != 0;
        // (out of 256)
        let good: u32 = if surely { 256 * u32::from(left > 0) } else { cells.iter().map(|e| ore(e).min(4)).sum() };
        let best = round_ticks(self.rules().as_ref(), tribe, btype)?;
        let rest = 14 * (u32::from(rest_rounds(info)) + 2);
        if good == 0 {
            return Some(Expected { best, ..Expected::default() });
        }
        let vain = (rest + 1) * (256 - good) / good;
        Some(Expected { ticks: best + vain, best, work: best - rest, rest, vain, chance: (good * 100).div_ceil(256), left, ..Expected::default() })
    }

    /// He goes for what is nearest to the middle of his working area, and walks from his door and back.
    fn expected_of_gatherer(&self, player: u8, tribe: u8, at: Pos, (center, mut seen): ((i32, i32), (u32, u32)), info: &BuildingInfo) -> Option<Expected> {
        let person = self.rules().data.settlers.get(usize::from(tribe))?.get(&info.inhabitant)?.clone();
        let wanted = person.searches.iter().copied().find(|&x| x > 0).unwrap_or(info.search_type);
        if wanted == crate::animals::SEARCH_VENISON {
            return None;
        }
        let search = Search::from_id(wanted);
        let list = person.anim_lists.get(1).or(info.anim_lists.first())?;
        let nodes = self.rules().data.job(tribe.into(), *list)?.to_vec();
        let step = u32::from(self.numbers().step_ticks(info.inhabitant as u16, false));
        let middle = at.offset(center.0, center.1);
        let radius = info.working_area_radius.clamp(1, 60) as usize;
        let door = at.offset(info.door.0, info.door.1);
        let around = [door, at.offset(info.flag.0, info.flag.1)].into_iter().chain((0..6).map(|d| door.step(d)));
        let eco = around.map(|c| self.eco_of(c)).find(|&eco| eco != 0).unwrap_or(0);
        let spiral = Spiral::get();
        let cells = spiral.last(radius.min(crate::grid::SPIRAL_MAX_RING as usize)) as u32;
        let place = |i: u32| {
            let e = spiral.entries[i as usize];
            middle.offset(e.dx.into(), e.dy.into())
        };
        let there = |i: u32| self.search_target_ok(search, place(i), eco);
        let places: Vec<Pos> = (0..cells).filter(|&i| there(i)).map(place).collect();
        // (as he will look around himself; a tree is there for one, a heap for as many as it has pieces)
        let heap = |p: Pos| stone_size(self.world.deco[self.world.idx(p)]).map_or(1, |n| usize::from(n) + 1);
        let pieces = |p: Pos| match search {
            Search::Tree => 1,
            Search::Stone => heap(p),
            _ => usize::MAX,
        };
        let left = match search {
            Search::Stone => places.iter().map(|&p| heap(p) as u32).sum(),
            Search::Fish => {
                let waters: BTreeSet<usize> = places.iter().filter_map(|&p| self.fish_cell(p)).map(|c| self.world.idx(c)).collect();
                waters.into_iter().map(|i| u32::from(self.world.resource[i] & 15)).sum()
            }
            _ => places.len() as u32,
        };
        let taken = |next: &[Pos], p: Pos| next.iter().filter(|&&q| q == p).count();
        let (mut next, mut looks) = (Vec::new(), 0);
        while left > 0 && next.len() < NEXT && looks < LOOKS {
            let (found, empty) = look_around(&mut seen, cells, |i| there(i) && taken(&next, place(i)) < pieces(place(i)));
            next.extend(found.map(place));
            looks += u32::from(found.is_none());
            if empty && !next.is_empty() {
                break;
            }
        }
        let standing: u32 = self.standing(tribe, &nodes, info)?;
        let rest = 14 * (u32::from(rest_rounds(info)) + 2) + 2;
        let miss = if search == Search::Fish { self.numbers().fisher_miss.clamp(0, 99) as u32 } else { 0 };
        // (a fisherman who catches nothing has been there all the same)
        let tries = |round: u32| round * 100 / (100 - miss);
        let best = tries(standing + 2 * NEAR * step + rest);
        if next.is_empty() {
            return Some(Expected { best, ..Expected::default() });
        }
        let (dx, dy) = search.work_offset();
        let pile = info.piles.iter().find(|p| p.kind == 0).map_or(door, |p| at.offset(p.offset.0, p.offset.1));
        let home = self.fields(player, pile, door);
        // (from the door to the place, with it to the pile, and home)
        let (mut out, mut all) = (0, 0);
        for p in next.iter().map(|p| p.offset(dx, dy)) {
            let there = self.fields(player, door, p);
            out += there;
            all += there + self.fields(player, p, pile) + home;
        }
        let count = next.len() as u32;
        let way = all * step / count;
        let round = standing + way + rest;
        let ticks = tries(round) + looks * PAUSE / count;
        Some(Expected { ticks, best, work: standing, way, rest, vain: ticks - round, chance: 100 - miss, left, fields: out.div_ceil(count) })
    }

    /// Fields of a way for somebody who works there, as he plans it bit by bit; as the crow flies if there is none.
    fn fields(&self, player: u8, from: Pos, to: Pos) -> u32 {
        let Some(tiling) = self.tiling.as_ref() else { return from.dist(to).max(0) as u32 };
        let (mut at, mut fields) = (from, 0);
        for _ in 0..12 {
            let bit = fine_path(&self.world, tiling, WalkerKind::Worker { owner: player }, &|_: Pos| None, at, to);
            let Some(bit) = bit.filter(|b| !b.is_empty()) else { break };
            fields += bit.len() as u32;
            at = bit.iter().fold(at, |p, &d| p.step(d));
            if at == to {
                break;
            }
        }
        fields + at.dist(to).max(0) as u32
    }

    /// Ticks of a list without its ways through the land.
    fn standing(&self, tribe: u8, nodes: &[JobNode], info: &BuildingInfo) -> Option<u32> {
        let outside = |n: &&JobNode| {
            matches!(n.task, task::GO_TO_SOURCE_PILE | task::GO_TO_DESTINATION_PILE | task::GO_TO_TARGET | task::GO_TO_POS | task::GO_HOME)
        };
        nodes.split(|n| outside(&n)).map(|part| nodes_ticks(self.rules().as_ref(), tribe, part, info.door)).sum()
    }
}
