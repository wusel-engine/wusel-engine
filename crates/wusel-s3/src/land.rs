// Copyright (c) 2015 - 2018
//
// Ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
//
// SPDX-License-Identifier: GPL-3.0-or-later AND MIT

//! The land of a Settlers III map: surface, resources, trees, stones and
//! crops, and who owns and stands on every tile.

use crate::arena::{Key, MovableId, Things};
use crate::geo::{Circle, Dir, Pos, at, rings};
use crate::ground::{Crop, Ground, Standing};
use crate::kinds::{Landscape, MAX_RESOURCE, Passage, Resource};
use crate::rng::Rng;
use crate::rows::Rows;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use wusel_threads::pieces::Pieces;

const BLOCKED: u8 = 1;
const PROTECTED: u8 = 2;
const MARKED: u8 = 4;

/// What one step onto a tile counts, and from where on the tile is a path: the fourth step makes one.
const TREAD: i8 = 2;
const WORN: i8 = 8;
const MOST_TRODDEN: i8 = LEVELLED - 1;
/// Marks a tile somebody levels: it does not grow over.
const LEVELLED: i8 = i8::MAX;

/// Milliseconds between two looks at the growing things.
const GROWTH_PERIOD: u32 = 100;
/// Milliseconds in which every tile forgets an eighth of its steps (rounded up), row after row. As
/// in savegames of the original, 17 minutes apart: a tile that is stepped on once in a while never
/// becomes a path, one that was much used stays bare for a long time.
const FADING: u32 = 132_000;

const MAX_STONES: u8 = 12;

/// A tree burns so long. Twice before that the fire spreads.
const FIRE_TIME: u32 = 6000;
const FIRE_RADIUS: i32 = 6;
const MUD_RADIUS: i32 = 3;

/// How long a thing stays in each stage, in seconds.
pub(crate) struct Growth {
    pub(crate) grow: u32,
    /// Ripe until it dies by itself; 0: for ever.
    ripe: u32,
    /// Dead until it is gone.
    dead: u32,
}

// how long things usually grow; a game passes its own times to `plant`
pub(crate) const TREE: Growth = Growth { grow: 420, ripe: 0, dead: 120 };
pub(crate) const CORN: Growth = Growth { grow: 600, ripe: 180, dead: 120 };
pub(crate) const WINE: Growth = Growth { grow: 540, ripe: 180, dead: 120 };
pub(crate) const RICE: Growth = Growth { grow: 660, ripe: 180, dead: 120 };
pub(crate) const AGAVE: Growth = Growth { grow: 600, ripe: 240, dead: 120 };
pub(crate) const SUNFLOWER: Growth = Growth { grow: 540, ripe: 180, dead: 120 };
const STONE_REST: u32 = 400;

// Measured in the original, nine huts with one to nineteen trees for an hour: a
// hive is empty at first, then bees fly around it, then it is full, and each of
// these ends by chance, the sooner the more trees stand around.
/// So often it is seen whether the next stage begins.
const HIVE_TRY: u32 = 6000;
/// Every full-grown tree around is one chance in so many.
const HIVE_CHANCES: u32 = 270;
/// How far from the hive's own tree the others count, and how far the hives are
/// from each other.
const HIVE_REACH: i32 = 6;
/// What it comes to with ten trees: milliseconds until a hive is full.
pub(crate) const HIVE_TIME: u32 = 2 * HIVE_TRY * HIVE_CHANCES / 10;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum NatureKind {
    Tree,
    /// Stone to cut; blocks the tiles around it.
    Stone,
    /// What is left of a stone.
    StoneRest,
    Corn,
    Wine,
    Rice,
    Hive,
    /// Only to look at: the object number of the map file.
    Decoration(u8),
    Waves,
    BurningTree,
    Agave,
    Sunflower,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Stage {
    /// Hives only: the bees are away.
    Empty,
    Growing,
    Ripe,
    Dead,
}

/// Something that grows or lies on the land.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Nature {
    pub kind: NatureKind,
    pub stage: Stage,
    /// When this stage began, and how long it takes (0: does not end).
    pub since: u32,
    pub duration: u32,
    /// Stones: pieces left. Trees: which kind it is on the original's maps,
    /// counted from 1; 0 if nobody said.
    pub left: u8,
}

/// So many of the first kinds of trees are planted, see [`Nature::left`].
const PLANTED_KINDS: u32 = 10;
/// On which side of a hive its tree stands.
const HIVE_TREE: Dir = Dir::NorthEast;

/// What stands in two games of a match alike.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shared {
    Nothing,
    Tree { grown: bool },
    /// Pieces left, up to 12.
    Stone(u8),
}

const STONE_TILES: [(i32, i32); 7] = [(-1, -1), (0, -1), (-1, 0), (0, 0), (0, 1), (1, 0), (1, 1)];

impl Nature {
    fn is_grown_tree(&self) -> bool {
        self.kind == NatureKind::Tree && self.stage == Stage::Ripe
    }

    /// How far the stage has gone, 0 to 1000, for drawing.
    pub fn progress(&self, now: u32) -> u32 {
        match self.duration {
            0 => 0,
            d => (now.saturating_sub(self.since) as u64 * 1000 / d as u64).min(1000) as u32,
        }
    }

    fn blocks(&self) -> &'static [(i32, i32)] {
        match self.kind {
            NatureKind::Tree | NatureKind::BurningTree => &[(0, 0)],
            NatureKind::Stone => &STONE_TILES,
            NatureKind::Decoration(number) => match number {
                // dead trees, three of the cactuses
                43..=47 => &[(0, 0)],
                // a big stone, old stones with signs, graves
                1 | 13..=20 | 34 => &STONE_TILES,
                _ => &[],
            },
            _ => &[],
        }
    }

    /// Goes away when the ground is levelled.
    fn is_small(&self) -> bool {
        match self.kind {
            NatureKind::Corn | NatureKind::Wine | NatureKind::StoneRest => true,
            NatureKind::Agave | NatureKind::Sunflower => true,
            NatureKind::Decoration(_) => self.blocks().is_empty(),
            NatureKind::Tree => self.stage == Stage::Dead,
            _ => false,
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(crate) enum Change {
    NextStage,
    Remove,
    /// A fire sets others around it on fire.
    Spread,
}

/// One tile of a new land.
#[derive(Clone, Copy, Debug)]
pub struct Tile {
    pub landscape: Landscape,
    pub height: u8,
    pub resource: Resource,
    pub amount: u8,
}

impl Default for Tile {
    fn default() -> Self {
        Tile { landscape: Landscape::Grass, height: 0, resource: Resource::Nothing, amount: 0 }
    }
}

/// The land of a Settlers III map. It does not go around.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct S3Ground {
    width: i32,
    height: i32,
    heights: Pieces<u8>,
    landscapes: Pieces<Landscape8>,
    flags: Pieces<u8>,
    /// How trodden a tile is.
    trodden: Pieces<i8, 256>,
    resources: Pieces<Resource8>,
    amounts: Pieces<u8>,
    /// Island (above 0) or water (below 0) of every tile; 0: neither.
    regions: Pieces<i32>,
    /// Islands and waters that have become one: number → the number now used.
    joined: BTreeMap<i32, i32>,
    next_island: i32,
    next_water: i32,
    owners: Pieces<u8>,
    standing: Pieces<u32, 256>,
    nature: Things<Nature>,
    /// When something changes: (time, order of planning).
    changes: BTreeMap<(u32, u32), (Key, Change)>,
    planned: u32,
    rng: Rng,
    now: u32,
    #[serde(skip)]
    news: Rows,
}

/// Enums stored as one byte per tile.
type Landscape8 = u8;
type Resource8 = u8;

/// Set in `standing` for units of other games.
const OTHER: u32 = 1 << 31;

impl S3Ground {
    pub fn new(width: i32, height: i32, seed: u64, tile: impl Fn(Pos) -> Tile) -> Self {
        let count = (width * height) as usize;
        let tiles: Vec<Tile> =
            (0..height).flat_map(|y| (0..width).map(move |x| at(x, y))).map(tile).collect();
        let mut land = S3Ground {
            width,
            height,
            heights: tiles.iter().map(|t| t.height).collect(),
            landscapes: tiles.iter().map(|t| t.landscape as u8).collect(),
            flags: tiles.iter().map(|t| if t.landscape.is_blocking() { BLOCKED | PROTECTED } else { 0 }).collect(),
            trodden: Pieces::of(0, count),
            resources: tiles.iter().map(|t| t.resource as u8).collect(),
            amounts: tiles.iter().map(|t| t.amount.min(MAX_RESOURCE)).collect(),
            regions: Pieces::of(0, count),
            joined: BTreeMap::new(),
            next_island: 1,
            next_water: -1,
            owners: Pieces::of(0, count),
            standing: Pieces::of(0, count),
            nature: Things::new(count),
            changes: BTreeMap::new(),
            planned: 0,
            rng: Rng::new(seed),
            now: 0,
            news: Rows::default(),
        };
        let passages: Vec<Passage> = tiles.iter().map(|t| t.landscape.passage()).collect();
        land.find_regions(&passages, Passage::Land);
        land.find_regions(&passages, Passage::Sea);
        land
    }

    #[inline]
    fn index(&self, p: Pos) -> Option<usize> {
        let (x, y) = p.xy();
        ((0..self.width).contains(&x) && (0..self.height).contains(&y)).then(|| (x + y * self.width) as usize)
    }

    fn position(&self, tile: usize) -> Pos {
        at(tile as i32 % self.width, tile as i32 / self.width)
    }

    /// Whether the sizes of a loaded land fit together.
    pub(crate) fn is_sound(&self) -> bool {
        let count = self.width.max(0) as usize * self.height.max(0) as usize;
        let bytes = [&self.heights, &self.landscapes, &self.flags, &self.resources, &self.amounts, &self.owners];
        bytes.iter().all(|b| b.len() == count)
            && [self.trodden.len(), self.regions.len(), self.standing.len(), self.nature.tiles()] == [count; 4]
    }

    pub(crate) fn owner_of(&self, tile: usize) -> Option<u8> {
        self.owners.get(tile)?.checked_sub(1)
    }

    /// Where heights, landscapes and owners have changed.
    pub fn changed(&self) -> &Rows {
        &self.news
    }

    /// The tile looks different now.
    fn is_new(&mut self, tile: usize) {
        let row = tile / self.width as usize;
        self.news.add(row..=row);
    }

    /// Every place, row by row.
    pub fn places(&self) -> impl Iterator<Item = Pos> + use<> {
        let (w, h) = (self.width, self.height);
        (0..h).flat_map(move |y| (0..w).map(move |x| at(x, y)))
    }

    // --- nature ---

    /// What grows or lies on a place, for drawing.
    pub fn nature(&self, p: Pos) -> impl Iterator<Item = &Nature> {
        self.index(p).into_iter().flat_map(|i| self.nature.at(i))
    }

    /// Everything that grows or lies on the land.
    pub fn all_nature(&self) -> impl Iterator<Item = (Pos, &Nature)> {
        self.nature.iter().map(|(tile, n)| (self.position(tile), n))
    }

    fn has(&self, p: Pos, fits: impl Fn(&Nature) -> bool) -> bool {
        self.nature(p).any(fits)
    }

    /// Puts something on the land; false if there is no room for it.
    fn put(&mut self, p: Pos, nature: Nature) -> Option<Key> {
        let tile = self.index(p)?;
        let room = |&o: &(i32, i32)| self.inside(p.plus(o)) && !self.is_protected(p.plus(o));
        if !nature.blocks().iter().all(room) {
            return None;
        }
        Some(self.put_anyway(p, tile, nature))
    }

    fn put_anyway(&mut self, p: Pos, tile: usize, nature: Nature) -> Key {
        let key = self.nature.add(tile, nature);
        for &o in nature.blocks() {
            self.set_blocked(p.plus(o), true, true);
        }
        match nature.kind {
            NatureKind::Corn => rings(p, 0, 1).for_each(|q| self.set_landscape(q, Landscape::Earth)),
            NatureKind::Wine => self.set_landscape(p, Landscape::Earth),
            NatureKind::BurningTree => {
                for mud in [Landscape::MudBorderOuter, Landscape::MudBorder, Landscape::Mud] {
                    Circle::new(p, MUD_RADIUS).places().for_each(|q| self.set_landscape(q, mud));
                }
            }
            _ => {}
        }
        key
    }

    fn remove(&mut self, key: Key) {
        let Some((tile, nature)) = self.nature.remove(key) else { return };
        let p = self.position(tile);
        for &o in nature.blocks() {
            // on the maps some stand so close that two block the same place
            let q = p.plus(o);
            // (where another game has put them they may reach into the water)
            if self.landscape(q).is_blocking() {
                continue;
            }
            if !rings(q, 0, 1).any(|r| self.has(r, |n| n.blocks().iter().any(|&o| r.plus(o) == q))) {
                self.set_blocked(q, false, false);
            }
        }
        match nature.kind {
            NatureKind::Corn => {
                for q in rings(p, 0, 1) {
                    if !rings(q, 0, 1).any(|r| self.has(r, |n| n.kind == NatureKind::Corn)) {
                        self.set_landscape(q, Landscape::Grass);
                    }
                }
            }
            NatureKind::Wine => self.set_landscape(p, Landscape::Grass),
            _ => {}
        }
    }

    fn plan(&mut self, key: Key, after: u32, change: Change) {
        self.planned += 1;
        self.changes.insert((self.now + after, self.planned), (key, change));
    }

    fn change(&mut self, key: Key, change: Change) {
        if let Change::Remove = change {
            return self.remove(key);
        }
        if let Change::Spread = change {
            return self.spread_fire(key);
        }
        let now = self.now;
        let Some(nature) = self.nature.get_mut(key) else { return };
        if nature.kind == NatureKind::Hive {
            return self.fill_hive(key);
        }
        let ripe = match nature.kind {
            NatureKind::Corn => CORN.ripe,
            NatureKind::Wine => WINE.ripe,
            NatureKind::Rice => RICE.ripe,
            NatureKind::Agave => AGAVE.ripe,
            NatureKind::Sunflower => SUNFLOWER.ripe,
            _ => 0,
        };
        let (stage, duration) = match nature.stage {
            Stage::Growing => (Stage::Ripe, ripe * 1000),
            Stage::Ripe => (Stage::Dead, 120_000),
            stage => (stage, nature.duration),
        };
        if stage != nature.stage {
            *nature = Nature { stage, duration, since: now, ..*nature };
        }
    }

    /// Places a full-grown tree as on the original maps, where they may stand
    /// closer to each other than foresters plant them.
    pub fn put_tree(&mut self, p: Pos) -> bool {
        self.put_tree_of(p, 0)
    }

    /// The same with its kind, see [`Nature::left`].
    pub fn put_tree_of(&mut self, p: Pos, kind: u8) -> bool {
        self.put(p, Nature { kind: NatureKind::Tree, stage: Stage::Ripe, since: 0, duration: 0, left: kind }).is_some()
    }

    /// Places a tree that has just been planted.
    pub fn put_sapling(&mut self, p: Pos) -> bool {
        self.plant_growing(p, NatureKind::Tree, TREE, 100)
    }

    /// Places a stone with `left` pieces to cut.
    pub fn put_stone(&mut self, p: Pos, left: u8) -> bool {
        let left = left.min(MAX_STONES);
        let kind = if left == 0 { NatureKind::StoneRest } else { NatureKind::Stone };
        let duration = if left == 0 { STONE_REST * 1000 } else { 0 };
        let key = self.put(p, Nature { kind, stage: Stage::Ripe, since: self.now, duration, left });
        if let (0, Some(key)) = (left, key) {
            self.plan(key, duration, Change::Remove);
        }
        key.is_some()
    }

    /// Something to look at; reeds stand in swamps and reefs in the sea. A few
    /// kinds are in the way.
    pub fn put_decoration(&mut self, p: Pos, number: u8) -> bool {
        let kind = NatureKind::Decoration(number);
        self.put(p, Nature { kind, stage: Stage::Ripe, since: 0, duration: 0, left: 0 }).is_some()
    }

    /// Waves to be drawn on open water.
    pub fn put_waves(&mut self) {
        let water = |land: &Self, p: Pos| land.index(p).is_some() && land.landscape(p).is_water();
        for p in self.places() {
            let (x, y) = p.xy();
            if (x + y / 2) % 4 == 0 && y % 4 == 0 && p.neighbours().all(|n| water(self, n)) {
                self.put(p, Nature { kind: NatureKind::Waves, stage: Stage::Ripe, since: 0, duration: 0, left: 0 });
            }
        }
    }

    fn plant_growing(&mut self, p: Pos, kind: NatureKind, growth: Growth, time: u32) -> bool {
        let grow = growth.grow * 10 * time;
        // foresters mix the kinds, but palms grow by themselves only
        let mix = (p.x as u32 ^ (p.y as u32) << 16).wrapping_mul(0x9e37_79b1) >> 16 ^ self.now / 1000;
        let left = if kind == NatureKind::Tree { (mix % PLANTED_KINDS) as u8 + 1 } else { 0 };
        let nature = Nature { kind, stage: Stage::Growing, since: self.now, duration: grow, left };
        let Some(key) = self.put(p, nature) else { return false };
        self.plan(key, grow, Change::NextStage);
        if growth.ripe > 0 {
            self.plan(key, grow + growth.ripe * 1000, Change::NextStage);
            self.plan(key, grow + (growth.ripe + growth.dead) * 1000, Change::Remove);
        }
        true
    }

    /// Between two tries. Hives of older versions had other times there.
    fn hive_period(hive: &Nature) -> u32 {
        if (1..=10 * HIVE_TRY).contains(&hive.duration) { hive.duration } else { HIVE_TRY }
    }

    /// The bees begin again.
    fn empty_hive(&mut self, key: Key) {
        let since = self.now;
        let Some(hive) = self.nature.get_mut(key) else { return };
        let duration = Self::hive_period(hive);
        *hive = Nature { stage: Stage::Empty, since, duration, ..*hive };
        self.plan(key, duration, Change::NextStage);
    }

    /// Perhaps the bees have found something.
    fn fill_hive(&mut self, key: Key) {
        let Some(&hive) = self.nature.get(key) else { return };
        let next = match hive.stage {
            Stage::Empty => Stage::Growing,
            Stage::Growing => Stage::Ripe,
            _ => return,
        };
        let Some(p) = self.nature.tile_of(key).map(|t| self.position(t)) else { return };
        let around = Circle::new(p.step(HIVE_TREE), HIVE_REACH);
        let trees = around.places().filter(|&p| self.has(p, Nature::is_grown_tree)).count() as u32;
        let (duration, mut stage) = (Self::hive_period(&hive), hive.stage);
        if self.rng.chance(trees, HIVE_CHANCES) {
            stage = next;
            let since = self.now;
            if let Some(hive) = self.nature.get_mut(key) {
                *hive = Nature { stage, since, duration, ..*hive };
            }
        }
        if stage != Stage::Ripe {
            self.plan(key, duration, Change::NextStage);
        }
    }

    /// The closer a tree is to the fire, the more likely it burns, too.
    fn spread_fire(&mut self, key: Key) {
        let Some(p) = self.nature.tile_of(key).map(|t| self.position(t)) else { return };
        for q in Circle::new(p, FIRE_RADIUS).places() {
            if self.can_harvest(q, Crop::Tree) {
                // 60 % next to it, 30 % at the edge
                let chance = 60 - 30 * p.distance(q).min(FIRE_RADIUS) / FIRE_RADIUS;
                if self.rng.chance(chance as u32, 100) {
                    self.burn_tree(q);
                }
            }
        }
    }

    fn is_area_of(&self, p: Pos, radius: i32, allowed: &[Landscape]) -> bool {
        rings(p, 0, radius).all(|q| self.inside(q) && allowed.contains(&self.landscape(q)))
    }

    /// Vines grow in rows along slopes: across the slope there must be none.
    fn wine_fits(&self, p: Pos) -> bool {
        let is_wine = |n: &Nature| n.kind == NatureKind::Wine;
        if self.has(p, is_wine) || !self.is_area_of(p, 1, &[Landscape::Grass, Landscape::Earth]) {
            return false;
        }
        let height = self.height(p);
        let slope = Dir::ALL.into_iter().find(|&d| self.height(p.step(d)).abs_diff(height) >= 2);
        slope.is_some_and(|d| !self.has(p.step(d), is_wine) && !self.has(p.step(d.opposite()), is_wine))
    }

    /// Plants that stand alone on open ground.
    fn field_fits(&self, p: Pos, kind: NatureKind, allowed: &[Landscape]) -> bool {
        !rings(p, 0, 1).any(|n| self.has(n, |n| n.kind == kind)) && self.is_area_of(p, 1, allowed)
    }

    fn hive_fits(&self, p: Pos) -> bool {
        let is_near = |q: &Pos| Circle::square(p, *q) < HIVE_REACH * HIVE_REACH;
        self.has(p.step(HIVE_TREE), Nature::is_grown_tree)
            && self.is_area_of(p, 1, &[Landscape::Grass])
            && !Circle::new(p, HIVE_REACH).places().filter(is_near).any(|q| self.has(q, |n| n.kind == NatureKind::Hive))
    }

    fn find_crop(&self, p: Pos, crop: Crop) -> Option<Key> {
        let kind = match crop {
            Crop::Tree => NatureKind::Tree,
            Crop::Stone => NatureKind::Stone,
            Crop::Corn => NatureKind::Corn,
            Crop::Wine => NatureKind::Wine,
            Crop::Rice => NatureKind::Rice,
            Crop::Hive => NatureKind::Hive,
            Crop::Agave => NatureKind::Agave,
            Crop::Sunflower => NatureKind::Sunflower,
        };
        self.nature.find(self.index(p)?, |n| n.kind == kind && n.stage == Stage::Ripe)
    }

    // --- in a match with another game ---

    /// What stands here and can stand in another game, too.
    #[inline]
    pub fn shared(&self, p: Pos) -> Shared {
        let of = |n: &Nature| match (n.kind, n.stage) {
            (NatureKind::Tree, Stage::Growing | Stage::Ripe) => Some(Shared::Tree { grown: n.stage == Stage::Ripe }),
            (NatureKind::Stone, _) => Some(Shared::Stone(n.left)),
            _ => None,
        };
        self.nature(p).find_map(of).unwrap_or(Shared::Nothing)
    }

    /// Makes it so, whatever stands close to it. A tree that is not wanted any more is felled.
    pub fn set_shared(&mut self, p: Pos, wanted: Shared) {
        let Some(tile) = self.index(p) else { return };
        if let (Shared::Tree { grown: true }, Shared::Nothing) = (self.shared(p), wanted) {
            self.harvest(p, Crop::Tree);
            return;
        }
        while let Some(key) = self.nature.find(tile, |n| matches!(n.kind, NatureKind::Tree | NatureKind::Stone)) {
            self.remove(key);
        }
        let (kind, stage, duration, left) = match wanted {
            Shared::Nothing => return,
            Shared::Tree { grown: true } => (NatureKind::Tree, Stage::Ripe, 0, 0),
            Shared::Tree { grown: false } => (NatureKind::Tree, Stage::Growing, TREE.grow * 1000, 0),
            Shared::Stone(left) => (NatureKind::Stone, Stage::Ripe, 0, left.min(MAX_STONES)),
        };
        let key = self.put_anyway(p, tile, Nature { kind, stage, since: self.now, duration, left });
        if stage == Stage::Growing {
            self.plan(key, duration, Change::NextStage);
        }
    }

    /// Everything that grows or lies here is gone, and nothing is in the way.
    pub(crate) fn make_room(&mut self, p: Pos) {
        let Some(tile) = self.index(p) else { return };
        while let Some(key) = self.nature.find(tile, |_| true) {
            self.remove(key);
        }
        if !self.landscape(p).is_blocking() {
            self.set_blocked(p, false, false);
        }
    }

    /// Something of the other game stands here, or no longer does.
    pub fn set_obstacle(&mut self, p: Pos, on: bool) {
        if self.landscape(p).is_blocking() {
            return;
        }
        // what stands around here keeps the place
        let is_taken = |r: Pos| self.has(r, |n| n.blocks().iter().any(|&o| r.plus(o) == p));
        if on || !rings(p, 0, 1).any(is_taken) {
            self.set_blocked(p, on, on);
        }
    }

    pub fn set_height(&mut self, p: Pos, height: u8) {
        if let Some(i) = self.index(p)
            && std::mem::replace(&mut self.heights[i], height) != height
        {
            self.is_new(i);
        }
    }

    /// The ground is another one in the other game, which has rules of its own for what may lie
    /// next to what.
    pub fn replace_landscape(&mut self, p: Pos, to: Landscape) {
        let Some(tile) = self.index(p) else { return };
        let from = self.landscape(p);
        if from == to {
            return;
        }
        if to.is_blocking() || from.is_blocking() {
            self.set_blocked(p, to.is_blocking(), to.is_blocking());
        }
        self.landscapes[tile] = to as u8;
        self.is_new(tile);
        self.change_passage(p, to.passage());
    }

    // --- islands and waters ---

    fn region(&self, p: Pos) -> i32 {
        let region = self.index(p).map_or(0, |i| self.regions[i]);
        self.joined.get(&region).copied().unwrap_or(region)
    }

    /// Numbers the connected areas of one kind anew.
    fn find_regions(&mut self, passages: &[Passage], kind: Passage) {
        let sign = if kind == Passage::Land { 1 } else { -1 };
        let mut number = 0;
        let mut open = Vec::new();
        let mut seen = vec![false; passages.len()];
        for start in 0..passages.len() {
            if seen[start] || passages[start] != kind {
                continue;
            }
            number += sign;
            seen[start] = true;
            open.push(start);
            while let Some(i) = open.pop() {
                self.regions[i] = number;
                for n in self.position(i).neighbours() {
                    if let Some(n) = self.index(n)
                        && !seen[n]
                        && passages[n] == kind
                    {
                        seen[n] = true;
                        open.push(n);
                    }
                }
            }
        }
        self.joined.retain(|region, _| region.signum() != sign);
        if sign > 0 { self.next_island = number + 1 } else { self.next_water = number - 1 }
    }

    fn change_passage(&mut self, p: Pos, to: Passage) {
        let from = self.passage(p);
        let Some(tile) = self.index(p) else { return };
        if from == to {
            return;
        }
        if to == Passage::Blocked {
            self.regions[tile] = 0;
        } else {
            let sign = if to == Passage::Land { 1 } else { -1 };
            let mut around: Vec<i32> =
                p.neighbours().map(|n| self.region(n)).filter(|r| r.signum() == sign).collect();
            around.dedup();
            match around.first().copied() {
                None => {
                    let next = if sign > 0 { &mut self.next_island } else { &mut self.next_water };
                    self.regions[tile] = *next;
                    *next += sign;
                }
                Some(first) => {
                    self.regions[tile] = first;
                    for other in around.into_iter().filter(|&r| r != first) {
                        for target in self.joined.values_mut().filter(|t| **t == other) {
                            *target = first;
                        }
                        self.joined.insert(other, first);
                    }
                }
            }
        }
        // the change may have cut an area in two
        if from != Passage::Blocked {
            let passages: Vec<Passage> = self.places().map(|p| self.passage(p)).collect();
            self.find_regions(&passages, from);
        }
    }

    // --- paths ---

    /// The rows whose turn it is forget a part of the steps on them.
    fn fade(&mut self) {
        let turns = FADING / GROWTH_PERIOD;
        let turn = self.now / GROWTH_PERIOD % turns;
        let row = |turn: u32| (turn * self.height as u32 / turns) as i32;
        for y in row(turn)..row(turn + 1) {
            for x in 0..self.width {
                self.grow_over(at(x, y));
            }
        }
    }

    /// Lets a tile forget a part of the steps on it; what is worn no more gets its grass back.
    fn grow_over(&mut self, p: Pos) {
        let Some(tile) = self.index(p) else { return };
        let before = self.trodden[tile];
        let path = self.landscapes[tile] == Landscape::Flattened as u8;
        if before == LEVELLED || before == 0 && !path || self.is_protected(p) {
            return;
        }
        // (it may be less than nothing in old savegames)
        let now = (i32::from(before.max(0)) * 7 / 8) as i8;
        if now != before {
            self.trodden[tile] = now;
        }
        if now < WORN && (path || before >= WORN && self.landscape(p) == Landscape::FlattenedDesert) {
            self.set_landscape(p, Landscape::Grass);
        }
    }

    /// Levelled ground that is free again begins to grow over.
    fn unprotected(&mut self, p: Pos) {
        if let Some(tile) = self.index(p)
            && matches!(self.landscape(p), Landscape::Flattened | Landscape::FlattenedDesert)
        {
            self.trodden[tile] = WORN;
        }
    }

    fn set_flag(&mut self, p: Pos, flag: u8, on: bool) {
        if let Some(i) = self.index(p) {
            if on { self.flags[i] |= flag } else { self.flags[i] &= !flag }
        }
    }

    /// Tiles outside the map are blocked and protected.
    fn flag(&self, p: Pos, flag: u8) -> bool {
        self.index(p).map_or(flag != MARKED, |i| self.flags[i] & flag != 0)
    }
}

impl Ground for S3Ground {
    fn size(&self) -> (i32, i32) {
        (self.width, self.height)
    }

    #[inline]
    fn wrap(&self, p: Pos) -> Option<Pos> {
        self.index(p).map(|_| p)
    }

    #[inline]
    fn height(&self, p: Pos) -> u8 {
        self.index(p).map_or(0, |i| self.heights[i])
    }

    fn landscape(&self, p: Pos) -> Landscape {
        self.index(p).and_then(|i| Landscape::from_index(self.landscapes[i] as usize)).unwrap_or(Landscape::Snow)
    }

    fn can_change(&self, p: Pos, to: Landscape) -> bool {
        p.neighbours().all(|n| !self.inside(n) || self.landscape(n).neighbours().contains(&to))
    }

    fn set_landscape(&mut self, p: Pos, to: Landscape) {
        let Some(tile) = self.index(p) else { return };
        let from = self.landscape(p);
        if from == to || !self.can_change(p, to) {
            return;
        }
        if to.is_blocking() || from.is_blocking() {
            self.set_blocked(p, to.is_blocking(), to.is_blocking());
        }
        self.landscapes[tile] = to as u8;
        self.is_new(tile);
        self.change_passage(p, to.passage());
    }

    fn level(&mut self, p: Pos, height: u8) {
        let Some(tile) = self.index(p) else { return };
        let before = self.heights[tile];
        let now = if before < height { before + 1 } else { before.saturating_sub(1).max(height) };
        if now != before {
            self.heights[tile] = now;
            self.is_new(tile);
        }
        let flat =
            if self.can_change(p, Landscape::Flattened) { Landscape::Flattened } else { Landscape::FlattenedDesert };
        self.set_landscape(p, flat);
        self.trodden[tile] = LEVELLED;
    }

    fn tread(&mut self, p: Pos) {
        let Some(tile) = self.index(p) else { return };
        if self.trodden[tile] != LEVELLED {
            self.trodden[tile] = self.trodden[tile].max(0).saturating_add(TREAD).min(MOST_TRODDEN);
            if self.trodden[tile] >= WORN && self.is_area_of(p, 1, &[Landscape::Grass, Landscape::Flattened]) {
                self.set_landscape(p, Landscape::Flattened);
            }
        }
    }

    #[inline]
    fn is_blocked(&self, p: Pos) -> bool {
        self.flag(p, BLOCKED)
    }

    fn is_protected(&self, p: Pos) -> bool {
        self.flag(p, PROTECTED)
    }

    fn set_blocked(&mut self, p: Pos, blocked: bool, protected: bool) {
        let was_protected = self.is_protected(p);
        self.set_flag(p, BLOCKED, blocked);
        self.set_flag(p, PROTECTED, protected);
        if was_protected && !protected {
            self.unprotected(p);
        }
    }

    fn set_protected(&mut self, p: Pos, protected: bool) {
        self.set_flag(p, PROTECTED, protected);
        if !protected {
            self.unprotected(p);
        }
    }

    fn is_marked(&self, p: Pos) -> bool {
        self.flag(p, MARKED)
    }

    fn set_marked(&mut self, p: Pos, marked: bool) {
        self.set_flag(p, MARKED, marked);
    }

    fn passage(&self, p: Pos) -> Passage {
        match self.index(p).map_or(0, |i| self.regions[i].signum()) {
            1 => Passage::Land,
            -1 => Passage::Sea,
            _ => Passage::Blocked,
        }
    }

    fn set_passage(&mut self, p: Pos, passage: Passage) {
        self.change_passage(p, passage);
    }

    fn connected(&self, a: Pos, b: Pos, by_sea: bool) -> bool {
        let region = self.region(a);
        region.signum() == if by_sea { -1 } else { 1 } && region == self.region(b)
    }

    #[inline]
    fn resource(&self, p: Pos) -> (Resource, u8) {
        let Some(i) = self.index(p) else { return (Resource::Nothing, 0) };
        (Resource::from_index(self.resources[i] as usize).unwrap_or(Resource::Nothing), self.amounts[i])
    }

    fn set_resource(&mut self, p: Pos, resource: Resource, amount: u8) {
        if let Some(i) = self.index(p) {
            self.resources[i] = resource as u8;
            self.amounts[i] = amount.min(MAX_RESOURCE);
        }
    }

    fn take_resource(&mut self, p: Pos, resource: Resource) -> bool {
        let (kind, amount) = self.resource(p);
        let there = kind == resource && amount > 0;
        if there {
            self.set_resource(p, kind, amount - 1);
        }
        there
    }

    fn can_plant(&self, p: Pos, crop: Crop) -> bool {
        if self.is_protected(p) {
            return false;
        }
        match crop {
            Crop::Tree => self.landscape(p).is_grass() && !p.neighbours().any(|n| self.is_blocked(n)),
            Crop::Stone => STONE_TILES.iter().all(|&o| !self.is_protected(p.plus(o))),
            Crop::Corn => {
                let is_corn = |n: &Nature| n.kind == NatureKind::Corn && n.stage != Stage::Dead;
                !p.neighbours().any(|n| self.is_protected(n))
                    && !rings(p, 0, 1).any(|n| self.has(n, is_corn))
                    && self.is_area_of(p, 2, &[Landscape::Grass, Landscape::Earth])
            }
            Crop::Wine => self.wine_fits(p),
            Crop::Rice => self.landscape(p).is_moor() && !self.has(p, |n| n.kind == NatureKind::Rice),
            Crop::Hive => self.hive_fits(p),
            // agaves grow in the desert, too
            Crop::Agave => {
                self.field_fits(p, NatureKind::Agave, &[Landscape::Grass, Landscape::Earth, Landscape::Desert])
            }
            Crop::Sunflower => self.field_fits(p, NatureKind::Sunflower, &[Landscape::Grass, Landscape::Earth]),
        }
    }

    fn plant(&mut self, p: Pos, crop: Crop, time: u32) -> bool {
        match crop {
            Crop::Tree => self.plant_growing(p, NatureKind::Tree, TREE, time),
            Crop::Corn => self.plant_growing(p, NatureKind::Corn, CORN, time),
            Crop::Wine => self.plant_growing(p, NatureKind::Wine, WINE, time),
            Crop::Rice => self.plant_growing(p, NatureKind::Rice, RICE, time),
            Crop::Agave => self.plant_growing(p, NatureKind::Agave, AGAVE, time),
            Crop::Sunflower => self.plant_growing(p, NatureKind::Sunflower, SUNFLOWER, time),
            Crop::Stone => {
                let left = self.rng.range(1, MAX_STONES as i32) as u8;
                self.put_stone(p, left)
            }
            Crop::Hive => {
                let duration = (HIVE_TRY * time / 100).max(1);
                let hive = Nature { kind: NatureKind::Hive, stage: Stage::Empty, since: 0, duration, left: 0 };
                let key = self.put(p, hive);
                key.inspect(|&key| self.empty_hive(key)).is_some()
            }
        }
    }

    fn can_harvest(&self, p: Pos, crop: Crop) -> bool {
        self.find_crop(p, crop).is_some()
    }

    fn harvest(&mut self, p: Pos, crop: Crop) -> bool {
        let Some(key) = self.find_crop(p, crop) else { return false };
        let now = self.now;
        let dead = match crop {
            Crop::Tree => TREE.dead,
            Crop::Corn => CORN.dead,
            Crop::Wine => WINE.dead,
            Crop::Rice => RICE.dead,
            Crop::Agave => AGAVE.dead,
            Crop::Sunflower => SUNFLOWER.dead,
            Crop::Hive => {
                self.empty_hive(key);
                return true;
            }
            Crop::Stone => {
                let left = self.nature.get_mut(key).map_or(0, |stone| {
                    stone.left = stone.left.saturating_sub(1);
                    stone.left
                });
                if left == 0 {
                    self.remove(key);
                    self.put_stone(p, 0);
                }
                return true;
            }
        };
        if let Some(n) = self.nature.get_mut(key) {
            *n = Nature { stage: Stage::Dead, since: now, duration: dead * 1000, ..*n };
        }
        self.plan(key, dead * 1000, Change::Remove);
        true
    }

    fn burn_tree(&mut self, p: Pos) -> bool {
        let Some(tree) = self.find_crop(p, Crop::Tree) else { return false };
        let left = self.nature.get_mut(tree).map_or(0, |t| t.left);
        self.remove(tree);
        let kind = NatureKind::BurningTree;
        let fire = Nature { kind, stage: Stage::Ripe, since: self.now, duration: FIRE_TIME, left };
        if let Some(key) = self.put(p, fire) {
            self.plan(key, FIRE_TIME / 3, Change::Spread);
            self.plan(key, FIRE_TIME * 2 / 3, Change::Spread);
            self.plan(key, FIRE_TIME, Change::Remove);
        }
        true
    }

    fn clear(&mut self, p: Pos) {
        let Some(tile) = self.index(p) else { return };
        while let Some(key) = self.nature.find(tile, Nature::is_small) {
            self.nature.remove(key);
        }
    }

    fn owner(&self, p: Pos) -> Option<u8> {
        self.index(p).and_then(|i| self.owners[i].checked_sub(1))
    }

    fn set_owner(&mut self, p: Pos, owner: Option<u8>) {
        if let Some(i) = self.index(p) {
            let owner = owner.map_or(0, |o| o + 1);
            if std::mem::replace(&mut self.owners[i], owner) != owner {
                self.is_new(i);
            }
        }
    }

    fn standing(&self, p: Pos) -> Standing {
        match self.index(p).map_or(0, |i| self.standing[i]) {
            0 => Standing::Nobody,
            n if n & OTHER != 0 => Standing::Other(n & !OTHER),
            n => Standing::Own(MovableId(n - 1)),
        }
    }

    fn set_standing(&mut self, p: Pos, who: Standing) {
        if let Some(i) = self.index(p) {
            self.standing[i] = match who {
                Standing::Nobody => 0,
                Standing::Own(id) => id.0 + 1,
                Standing::Other(n) => n | OTHER,
            };
        }
    }

    fn tick(&mut self, now: u32) {
        self.now = now;
        if now.is_multiple_of(GROWTH_PERIOD) {
            while let Some(first) = self.changes.first_entry()
                && first.key().0 < now
            {
                let (key, change) = first.remove();
                self.change(key, change);
            }
            self.fade();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Landscape::*;

    fn meadow() -> S3Ground {
        S3Ground::new(40, 40, 1, |_| Tile { height: 10, ..Tile::default() })
    }

    fn run(land: &mut S3Ground, seconds: u32) {
        let end = land.now + seconds * 1000;
        while land.now < end {
            land.tick(land.now + 25);
        }
    }

    fn stage(land: &S3Ground, p: Pos) -> Option<Stage> {
        land.nature(p).next().map(|n| n.stage)
    }

    #[test]
    fn trees_grow_and_are_cut() {
        let mut land = meadow();
        let p = at(10, 10);
        assert!(land.can_plant(p, Crop::Tree) && land.plant(p, Crop::Tree, 100));
        assert!(land.is_blocked(p) && !land.can_harvest(p, Crop::Tree));
        assert!(!land.can_plant(at(11, 10), Crop::Tree), "trees need room");
        run(&mut land, 419);
        assert_eq!(stage(&land, p), Some(Stage::Growing));
        run(&mut land, 2);
        assert!(land.harvest(p, Crop::Tree) && !land.can_harvest(p, Crop::Tree));
        run(&mut land, 121);
        assert!(stage(&land, p).is_none() && !land.is_blocked(p));
    }

    #[test]
    fn corn_makes_earth_and_gives_it_back() {
        let mut land = meadow();
        let p = at(10, 10);
        assert!(land.plant(p, Crop::Corn, 100));
        assert_eq!(land.landscape(at(11, 11)), Earth);
        run(&mut land, 601);
        assert!(land.harvest(p, Crop::Corn));
        run(&mut land, 119);
        assert_eq!(stage(&land, p), Some(Stage::Dead));
        run(&mut land, 3);
        assert_eq!((stage(&land, p), land.landscape(at(11, 11))), (None, Grass));
        // left alone it dies and goes away too
        land.plant(p, Crop::Corn, 50);
        run(&mut land, 302);
        assert_eq!(stage(&land, p), Some(Stage::Ripe));
        run(&mut land, 180);
        assert_eq!(stage(&land, p), Some(Stage::Dead));
        run(&mut land, 120);
        assert_eq!(stage(&land, p), None);
    }

    #[test]
    fn stones_run_out() {
        let mut land = meadow();
        let p = at(20, 20);
        assert!(land.put_stone(p, 2));
        assert!(land.is_blocked(at(21, 21)));
        assert!(land.harvest(p, Crop::Stone) && land.harvest(p, Crop::Stone));
        assert!(!land.harvest(p, Crop::Stone) && !land.is_blocked(at(21, 21)));
        assert_eq!(land.nature(p).next().unwrap().kind, NatureKind::StoneRest);
        run(&mut land, 401);
        assert_eq!(land.nature(p).count(), 0);
    }

    #[test]
    fn hives_fill_again_and_again() {
        let mut land = meadow();
        land.put_tree(at(10, 10));
        let p = at(10, 11);
        assert!(land.can_plant(p, Crop::Hive) && !land.can_plant(at(20, 20), Crop::Hive));
        assert!(land.plant(p, Crop::Hive, 100));
        // the next one is some way off
        for (x, fits) in [(12, false), (15, false), (16, true)] {
            assert!(land.put_tree(at(x, 10)));
            assert_eq!(land.can_plant(at(x, 11), Crop::Hive), fits, "{x}");
        }
        for _ in 0..3 {
            assert_eq!(stage(&land, p), Some(Stage::Empty));
            let mut stages = vec![Stage::Empty];
            while stages.last() != Some(&Stage::Ripe) && land.now < 60 * 3_600_000 {
                run(&mut land, 1);
                let now = stage(&land, p).unwrap();
                if stages.last() != Some(&now) {
                    stages.push(now);
                }
            }
            assert_eq!(stages, [Stage::Empty, Stage::Growing, Stage::Ripe]);
            assert!(land.harvest(p, Crop::Hive));
        }
    }

    /// As in the original: an hour with one tree, ten minutes with four, and
    /// so on.
    #[test]
    fn hives_among_many_trees_are_full_sooner() {
        let minutes = |trees: usize, time: u32| {
            let mut land = S3Ground::new(40, 40, 3, |_| Tile::default());
            let p = at(20, 20);
            let places = [(0, 0), (2, 0), (4, 0), (-2, 0), (0, -2), (2, -2), (-2, -2), (0, -4), (-2, -4), (2, -4)];
            for &by in &places[..trees] {
                assert!(land.put_tree(p.step(HIVE_TREE).plus(by)));
            }
            assert!(land.plant(p, Crop::Hive, time));
            let mut full = 0;
            for _ in 0..200 * 60 {
                run(&mut land, 10);
                full += u32::from(land.harvest(p, Crop::Hive));
            }
            2000 / full
        };
        assert!((45..=65).contains(&minutes(1, 100)), "{}", minutes(1, 100));
        assert!((11..=16).contains(&minutes(4, 100)), "{}", minutes(4, 100));
        assert!((4..=7).contains(&minutes(10, 100)), "{}", minutes(10, 100));
        assert!((9..=13).contains(&minutes(10, 200)), "{}", minutes(10, 200));
    }

    /// Hives of older versions have both changes planned already.
    #[test]
    fn hives_of_older_versions_go_on() {
        let mut land = meadow();
        land.put_tree(at(10, 10));
        let p = at(11, 11);
        let hive = Nature { kind: NatureKind::Hive, stage: Stage::Empty, since: 0, duration: 120_000, left: 150 };
        let key = land.put(p, hive).unwrap();
        land.plan(key, 120_000, Change::NextStage);
        land.plan(key, 270_000, Change::NextStage);
        for _ in 0..2 {
            for _ in 0..1000 {
                run(&mut land, 60);
                if stage(&land, p) == Some(Stage::Ripe) {
                    break;
                }
            }
            assert!(land.harvest(p, Crop::Hive));
        }
    }

    #[test]
    fn feet_make_paths_that_grow_over() {
        let mut land = meadow();
        let p = at(5, 5);
        for (steps, times) in [(4, 1), (6, 3), (8, 5), (20, 11), (200, 19)] {
            for step in 0..steps {
                assert_eq!(land.landscape(p), if step < 4 { Grass } else { Flattened });
                land.tread(p);
            }
            run(&mut land, (times - 1) * FADING / 1000);
            assert_eq!(land.landscape(p), Flattened, "{steps}");
            run(&mut land, FADING / 1000);
            assert_eq!(land.landscape(p), Grass, "{steps}");
            run(&mut land, 8 * FADING / 1000);
            assert_eq!(land.trodden[land.index(p).unwrap()], 0);
        }
    }

    #[test]
    fn a_step_now_and_then_makes_no_path() {
        let mut land = meadow();
        let (now_and_then, often) = (at(5, 5), at(20, 20));
        for turn in 0..60 {
            if turn % 5 == 0 {
                land.tread(now_and_then);
            }
            land.tread(often);
            run(&mut land, 60);
            assert_eq!(land.landscape(now_and_then), Grass, "{turn}");
        }
        assert_eq!(land.landscape(often), Flattened);
    }

    #[test]
    fn levelling() {
        let mut land = meadow();
        let p = at(5, 5);
        land.set_protected(p, true);
        for _ in 0..3 {
            land.level(p, 12);
        }
        assert_eq!((land.height(p), land.landscape(p)), (12, Flattened));
        land.level(p, 0);
        assert_eq!(land.height(p), 11);
        run(&mut land, 600);
        assert_eq!(land.landscape(p), Flattened, "stays while something stands on it");
        land.set_protected(p, false);
        run(&mut land, 600);
        assert_eq!(land.landscape(p), Grass);
    }

    #[test]
    fn islands_join_and_part() {
        // a river of water between two meadows
        let mut land = S3Ground::new(20, 20, 1, |p| Tile {
            landscape: if p.y == 10 { Water1 } else if (9..=11).contains(&p.y) { Sand } else { Grass },
            ..Tile::default()
        });
        let (a, b, ford) = (at(5, 3), at(5, 15), at(5, 10));
        assert!(!land.connected(a, b, false) && land.connected(at(0, 10), at(19, 10), true));
        assert!(land.is_blocked(ford));
        land.set_passage(ford, Passage::Land);
        assert!(land.connected(a, b, false) && !land.connected(at(0, 10), at(19, 10), true));
        land.set_passage(ford, Passage::Sea);
        assert!(!land.connected(a, b, false) && land.connected(at(0, 10), at(19, 10), true));
    }

    #[test]
    fn outside_is_nothing() {
        let mut land = meadow();
        let p = at(-1, 3);
        assert!(land.is_blocked(p) && land.is_protected(p) && !land.is_marked(p));
        land.level(p, 3);
        land.tread(p);
        land.set_standing(p, Standing::Own(MovableId(1)));
        assert_eq!((land.standing(p), land.owner(p)), (Standing::Nobody, None));
        assert!(!land.plant(p, Crop::Tree, 100));
    }
}
