// Copyright (c) 2015 - 2019
//
// Ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
//
// SPDX-License-Identifier: GPL-3.0-or-later AND MIT

//! What there is on the player's own land, and its buildings (`AiStatistics`,
//! `PlayerStatistic`).

use super::plan::{PerKind, Riches};
use serde::{Deserialize, Serialize};
use std::cmp::Reverse;
use wusel_ai::s3::{Area, Places, Raster, View};
use wusel_s3::arena::PartitionId;
use wusel_s3::building::Building;
use wusel_s3::geo::{Dir, Pos, at};
use wusel_s3::ground::{Crop, Ground};
use wusel_s3::kinds::{BuildingKind, Good, Landscape, MovableKind, Resource, SoldierClass};
use wusel_s3::land::{NatureKind, Stage};

/// So much farther than the own land goes is looked, for pioneers take more all the time.
const MARGIN: i32 = 12;
/// How far around the start is looked first.
const START: i32 = 60;

/// The own land, looked at row by row. The rules' partitions divide it: only on the one with
/// the first lumberjack anything is built.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Home {
    area: Area,
    /// The next row.
    row: i32,
    /// First and last column and row of the own land.
    bounds: Option<[i32; 4]>,
    /// Steps to the nearest tile where nothing can be built.
    pub room: Raster,
    pub trees: Places,
    pub stones: Places,
    pub rivers: Places,
    pub fish: Places,
    /// Vines that grow or are ripe.
    pub vines: u32,
    /// Where pioneers can go on: beside land of nobody or of an enemy that no tower holds.
    pub border: Places,
    /// The same of the other parts of the land.
    pub cut_off: Places,
    pub riches: Riches,
    /// Tiles something could be built on, and the sum of their columns and rows.
    free: i64,
    sum: (i64, i64),
}

/// So few stones do not keep a stonecutter busy.
const FEW_STONES: usize = 4;

impl Home {
    /// There are no stones worth a stonecutter in the own land.
    pub fn lacks_stones(&self) -> bool {
        self.stones.len() < FEW_STONES
    }

    /// Begins to look around, with what was found out `before`.
    pub fn begin(v: View, before: &Home) -> Self {
        let mut bounds = before.bounds.map(|[left, top, right, bottom]| {
            [left - MARGIN, top - MARGIN, right + MARGIN, bottom + MARGIN]
        });
        let mut add = |center: Pos, radius: i32| {
            let (x, y) = center.xy();
            let [left, top, right, bottom] = bounds.unwrap_or([x, y, x, y]);
            bounds = Some([left.min(x - radius), top.min(y - radius), right.max(x + radius), bottom.max(y + radius)]);
        };
        if before.bounds.is_none() {
            add(v.own().start, START);
        }
        let land = v.numbers().house(BuildingKind::Tower).territory;
        let own = v.state().buildings.iter().filter(|b| b.player == v.me());
        own.filter(|b| b.kind.is_military()).for_each(|b| add(b.pos, land + 12));
        let [left, top, right, bottom] = bounds.unwrap_or_default();
        let area = Area::from_to((left, top), (right, bottom), v.size());
        Self { area, room: Raster::new(area, 0), ..Self::default() }
    }

    pub fn is_complete(&self) -> bool {
        self.row >= self.area.height
    }

    /// The middle of the land to build on.
    pub fn middle(&self) -> Pos {
        let count = self.free.max(1);
        at((self.sum.0 / count) as i32, (self.sum.1 / count) as i32)
    }

    /// Looks at about so many more tiles. `base`: the part of the land where is built.
    pub fn look(&mut self, v: View, base: PartitionId, tiles: i32) {
        let rows = (tiles / self.area.width.max(1)).max(1);
        for _ in 0..rows {
            if self.is_complete() {
                return;
            }
            for p in self.area.row(self.row) {
                self.look_at(v, base, p);
            }
            self.row += 1;
        }
        if self.is_complete() {
            self.room.spread();
        }
    }

    fn look_at(&mut self, v: View, base: PartitionId, p: Pos) {
        let (r, land) = (v.reader(), v.land());
        let landscape = land.landscape(p);
        let is_own = |p: Pos| r.owner(p) == Some(v.me());
        if landscape == Landscape::Water1
            && [(3, 0), (-3, 0), (0, 3), (0, -3)].iter().any(|&o| is_own(p.plus(o)))
            && matches!(v.ore(p), Some((Resource::Fish, 1..)))
        {
            self.fish.push(p);
            self.riches.ore[Resource::Fish.index()] += 1;
        }
        if !is_own(p) {
            return;
        }
        let (x, y) = p.xy();
        let [left, top, right, bottom] = self.bounds.unwrap_or([x, y, x, y]);
        self.bounds = Some([left.min(x), top.min(y), right.max(x), bottom.max(y)]);
        self.riches.grass += u32::from(landscape.is_grass());
        self.riches.moor += u32::from(landscape.is_moor());
        if let Some((resource, 1..)) = v.ore(p)
            && resource != Resource::Fish
        {
            self.riches.ore[resource.index()] += v.tiles_per_sign(resource);
        }
        if landscape.is_river() {
            self.rivers.push(p);
        }
        let is_protected = land.is_protected(p);
        for nature in land.nature(p) {
            match (nature.kind, nature.stage) {
                // whoever fells it must be able to go around it
                (NatureKind::Tree, Stage::Growing | Stage::Ripe)
                    if [(2, 2), (-2, -2)].iter().all(|&o| is_own(p.plus(o))) =>
                {
                    self.trees.push(p)
                }
                (NatureKind::Stone, _) if land.can_harvest(p, Crop::Stone) => {
                    self.stones.push(p);
                    self.riches.stones += 1;
                }
                (NatureKind::Wine, Stage::Growing | Stage::Ripe) => self.vines += 1,
                _ => {}
            }
        }
        let is_base = r.partition_at(p) == base;
        if is_base && !is_protected && can_carry_buildings(landscape) {
            self.room.set(p, u16::MAX);
            self.free += 1;
            self.sum = (self.sum.0 + i64::from(x), self.sum.1 + i64::from(y));
        }
        if Dir::ALL.iter().any(|&d| can_be_claimed(v, p.step(d))) {
            if is_base { self.border.push(p) } else { self.cut_off.push(p) }
        }
    }
}

/// Pioneers can take it: it is not ours, and no tower holds it.
fn can_be_claimed(v: View, p: Pos) -> bool {
    let (r, land) = (v.reader(), v.land());
    let Some(tile) = r.tile(p) else { return false };
    r.owner(p).is_none_or(|o| !r.same_team(o, v.me()))
        && !land.is_blocked(p)
        && !v.state().economy.is_guarded(tile)
}

/// Some building or other can stand here.
fn can_carry_buildings(landscape: Landscape) -> bool {
    use Landscape::*;
    landscape.is_grass()
        || matches!(landscape, Mountain | MountainBorder | MountainBorderOuter | Earth | DryGrass)
        || matches!(landscape, Desert | DesertBorder | DesertBorderOuter | FlattenedDesert | SharpFlattenedDesert)
}

/// The player's buildings and settlers at one moment.
pub struct Census<'a> {
    pub v: View<'a>,
    /// Where the economy is.
    pub center: Pos,
    pub base: PartitionId,
    pub buildings: Vec<&'a Building>,
    /// Buildings with those under construction.
    pub all: PerKind,
    pub finished: PerKind,
    pub movables: Vec<u32>,
}

impl<'a> Census<'a> {
    /// `None`: there is neither a lumberjack nor a tower.
    pub fn new(v: View<'a>) -> Option<Self> {
        use BuildingKind::*;
        let state = v.state();
        let buildings: Vec<&Building> = state.buildings.iter().filter(|b| b.player == v.me()).collect();
        let r = v.reader();
        // some maps begin with buildings on more than one island
        let bearers = |b: &Building| r.partition(r.partition_at(b.pos)).map_or(0, |p| p.idle_bearers());
        let first = |kind| {
            let all = buildings.iter().filter(move |b| b.kind == kind);
            all.max_by_key(|b| (if kind == Lumberjack { 0 } else { bearers(b) }, Reverse(b.id)))
        };
        let center = [Lumberjack, Tower, BigTower, Castle].into_iter().find_map(first)?.pos;
        let (mut all, mut finished) = (PerKind::default(), PerKind::default());
        for b in &buildings {
            all[b.kind] += 1;
            finished[b.kind] += u32::from(b.is_finished());
        }
        let mut movables = vec![0; MovableKind::COUNT];
        state.movables.iter().filter(|m| m.player == v.me()).for_each(|m| movables[m.kind.index()] += 1);
        Some(Self { v, center, base: v.reader().partition_at(center), buildings, all, finished, movables })
    }

    pub fn of(&self, kind: BuildingKind) -> impl Iterator<Item = &'a Building> {
        self.buildings.iter().copied().filter(move |b| b.kind == kind)
    }

    pub fn movables(&self, kind: MovableKind) -> u32 {
        self.movables[kind.index()]
    }

    pub fn soldiers(&self) -> u32 {
        let soldiers = MovableKind::ALL.iter().filter(|k| k.is_soldier());
        soldiers.map(|&k| self.movables(k)).sum()
    }

    /// Those who can hold a tower.
    pub fn infantry(&self) -> u32 {
        let is_infantry = |k: &&MovableKind| k.soldier_class() == Some(SoldierClass::Infantry);
        MovableKind::ALL.iter().filter(is_infantry).map(|&k| self.movables(k)).sum()
    }

    /// Goods lying around where the economy is, which nobody has asked for yet.
    pub fn offered(&self, good: Good) -> u32 {
        self.v.reader().goods_offered(self.base, good)
    }

    /// Carriers without work where the economy is.
    pub fn idle_bearers(&self) -> u32 {
        self.v.reader().partition(self.base).map_or(0, |p| p.idle_bearers() as u32)
    }

    /// Beds nobody sleeps in.
    pub fn free_beds(&self) -> u32 {
        let (beds, used) = self.v.own().beds();
        beds.saturating_sub(used)
    }

    /// Grass that is not under a building.
    pub fn free_grass(&self, home: &Home) -> i64 {
        let built = self.buildings.iter().map(|b| b.data()).filter(|d| !d.mine).map(|d| d.area.len() as i64);
        i64::from(home.riches.grass) - built.sum::<i64>()
    }

    /// Most of the land is used up. From now on only the army counts.
    pub fn is_endgame(&self, home: &Home) -> bool {
        let left = self.free_grass(home) - home.trees.len() as i64 - home.stones.len() as i64;
        left * 10 <= i64::from(home.riches.grass) * 6
    }
}

/// The nearest of some buildings.
pub fn nearest<'a>(buildings: impl Iterator<Item = &'a Building>, p: Pos) -> Option<&'a Building> {
    buildings.min_by_key(|b| b.pos.distance(p))
}
