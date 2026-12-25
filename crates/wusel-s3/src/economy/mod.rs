// Copyright (c) 2015 - 2018
//
// Ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
//
// SPDX-License-Identifier: GPL-3.0-or-later AND MIT

//! Partitions: connected pieces of a player's land. Each is an economy of its
//! own, with its goods, its workers and its settings.
//!
//! * [`goods`]: goods offered and wanted
//! * `borders`: land changes hands, partitions split and join
//! * `manager`: gives work to those who have none
//! * [`settings`]: what the player can set

mod borders;
pub mod goods;
mod haul;
mod manager;
pub mod settings;
pub mod targets;
mod theft;

use crate::arena::{Arena, BuildingId, Id, Key, MovableId, PartitionId, Slots};
use crate::geo::{Dir, Pos};
use crate::kinds::{Good, MovableKind, People};
use crate::read::Reader;
use crate::state::World;
pub use borders::{Seen, Tower};
use goods::{Offer, Queues, Request};
use serde::{Deserialize, Serialize};
use settings::Settings;
use std::collections::VecDeque;
use wusel_threads::pieces::Pieces;

impl Id for PartitionId {
    fn from_number(number: u32) -> Self {
        PartitionId(number)
    }
    fn number(self) -> u32 {
        self.0
    }
}

/// A building site needs diggers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct DiggerCall {
    building: BuildingId,
    at: Pos,
    amount: u8,
    /// Carriers that were asked to become diggers for this.
    coming: u8,
}

/// A building site needs a bricklayer at a place.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct BricklayerCall {
    building: BuildingId,
    /// The building's position decides which partition is asked.
    at: Pos,
    stand: Pos,
    dir: Dir,
    /// A carrier was asked to become a bricklayer.
    asked: bool,
}

/// A building needs its worker.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct WorkerCall {
    building: BuildingId,
    /// The door.
    at: Pos,
    kind: MovableKind,
    asked: bool,
}

/// A carrier shall take up a profession.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Opening {
    pub kind: MovableKind,
    /// The building that needs them.
    pub building: BuildingId,
    pub at: Pos,
    /// There is no tool for it: a smith should make one.
    tool_missing: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct SoldierCall {
    barrack: BuildingId,
    at: Pos,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Partition {
    /// None: the land of nobody.
    pub player: Option<u8>,
    pub tiles: u32,
    /// Sums of the coordinates of all tiles, for the middle of the partition.
    sum: (i64, i64),
    pub settings: Settings,
    /// By good and [`goods::OfferPriority`].
    offers: Pieces<[Vec<Key>; 2], 1>,
    requests: Pieces<Queues, 1>,
    /// People without work, in the order they came.
    pub(crate) bearers: Vec<MovableId>,
    pub(crate) workers: Vec<MovableId>,
    pub(crate) diggers: Vec<MovableId>,
    pub(crate) bricklayers: Vec<MovableId>,
    digger_calls: VecDeque<DiggerCall>,
    bricklayer_calls: VecDeque<BricklayerCall>,
    worker_calls: VecDeque<WorkerCall>,
    soldier_calls: VecDeque<SoldierCall>,
    openings: Vec<Opening>,
}

impl Partition {
    /// Saved by a version without the goods of the peoples from The Settlers IV.
    pub(crate) fn add_goods(&mut self) {
        self.settings.add_goods();
        while self.offers.len() < Good::DROPPABLE {
            self.offers.push([Vec::new(), Vec::new()]);
        }
        for good in Good::droppable().iter().skip(self.requests.len()) {
            let users = self.settings.distribution(*good).map(|s| s.iter().map(|(k, _)| k));
            self.requests.push(Queues::new(users));
        }
    }

    fn new(player: Option<u8>, settings: Settings) -> Self {
        let queues = |&g: &Good| Queues::new(settings.distribution(g).map(|s| s.iter().map(|(k, _)| k)));
        Partition {
            player,
            tiles: 0,
            sum: (0, 0),
            offers: Pieces::of([Vec::new(), Vec::new()], Good::DROPPABLE),
            requests: Good::droppable().iter().map(queues).collect(),
            settings,
            bearers: Vec::new(),
            workers: Vec::new(),
            diggers: Vec::new(),
            bricklayers: Vec::new(),
            digger_calls: VecDeque::new(),
            bricklayer_calls: VecDeque::new(),
            worker_calls: VecDeque::new(),
            soldier_calls: VecDeque::new(),
            openings: Vec::new(),
        }
    }

    /// The middle of the partition.
    pub fn middle(&self) -> Pos {
        let n = self.tiles.max(1) as i64;
        Pos::new((self.sum.0 / n) as i32, (self.sum.1 / n) as i32)
    }

    /// The lists of people without work, by number.
    fn people(&mut self, list: usize) -> &mut Vec<MovableId> {
        match list {
            0 => &mut self.bearers,
            1 => &mut self.workers,
            2 => &mut self.diggers,
            _ => &mut self.bricklayers,
        }
    }

    /// Carriers without work.
    pub fn idle_bearers(&self) -> usize {
        self.bearers.len()
    }

    /// People the partition lacks.
    pub fn openings(&self) -> &[Opening] {
        &self.openings
    }
}

/// All partitions of the map.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Economy {
    /// A label for every tile, row by row.
    labels: Pieces<u32>,
    /// The partition of every label. When partitions join, only this changes.
    homes: Vec<PartitionId>,
    pub partitions: Arena<Partition>,
    /// For every player, the partition of the tiles nobody can walk on. It
    /// has no economy and is never joined to others.
    pub(crate) outside: Vec<PartitionId>,
    /// How many towers of the owner protect each tile.
    guards: Pieces<u8>,
    pub towers: Vec<Tower>,
    pub offers: Slots<Offer>,
    pub requests: Slots<Request>,
    #[serde(skip)]
    seen: Seen,
}

/// The partition of the land that belongs to nobody.
pub const NOBODY: PartitionId = PartitionId(0);

impl Economy {
    /// `settings`: how a people begins.
    pub fn new(tiles: usize, players: &[People], settings: impl Fn(People) -> Settings) -> Self {
        let mut e = Economy {
            labels: Pieces::of(0, tiles),
            homes: Vec::new(),
            partitions: Arena::default(),
            outside: Vec::new(),
            guards: Pieces::of(0, tiles),
            towers: Vec::new(),
            offers: Slots::default(),
            requests: Slots::default(),
            seen: Seen::default(),
        };
        let nobody = e.add_partition(None, settings(People::Roman));
        if let Some(nobody) = e.partitions.get_mut(nobody) {
            nobody.tiles = tiles as u32;
        }
        for (player, &people) in players.iter().enumerate() {
            let id = e.add_partition(Some(player as u8), settings(people));
            e.outside.push(id);
        }
        e
    }

    /// Saved by a version without the goods of the peoples from The Settlers IV.
    pub(crate) fn add_goods(&mut self) {
        for id in self.partitions.ids::<PartitionId>() {
            if let Some(p) = self.partitions.get_mut(id) {
                p.add_goods();
            }
        }
    }

    /// Whether the sizes fit the map.
    pub(crate) fn is_sound(&self, tiles: usize, players: usize) -> bool {
        self.labels.len() == tiles
            && self.guards.len() == tiles
            && self.outside.len() == players
            && self.labels.iter().all(|&l| (l as usize) < self.homes.len())
    }

    fn add_partition(&mut self, player: Option<u8>, settings: Settings) -> PartitionId {
        let id = PartitionId(self.partitions.add(Partition::new(player, settings)));
        self.homes.push(id);
        id
    }

    /// The partition a joined one became part of.
    pub fn resolve(&self, id: PartitionId) -> PartitionId {
        self.homes[id.0 as usize]
    }

    pub fn partition_of(&self, tile: usize) -> PartitionId {
        self.homes[self.labels[tile] as usize]
    }

    /// Whether towers keep others from taking the tile.
    pub fn is_guarded(&self, tile: usize) -> bool {
        self.guards[tile] > 0
    }

    /// Everything but the land of nobody and the tiles nobody can walk on.
    pub fn working(&self) -> impl Iterator<Item = PartitionId> {
        self.partitions.ids().into_iter().filter(|&id| id != NOBODY && !self.outside.contains(&id))
    }
}

impl<'a> Reader<'a> {
    pub fn partition_at(self, p: Pos) -> PartitionId {
        self.tile(p).map_or(NOBODY, |t| self.s.economy.partition_of(t))
    }

    pub fn partition(self, id: PartitionId) -> Option<&'a Partition> {
        self.s.economy.partitions.get(id)
    }

    /// The land at `p` belongs to a player of this game.
    pub fn owner(self, p: Pos) -> Option<u8> {
        self.partition(self.partition_at(p))?.player
    }
}

impl World<'_> {
    pub(crate) fn partition_mut(&mut self, p: Pos) -> Option<&mut Partition> {
        let id = self.partition_at(p);
        self.s.economy.partitions.get_mut(id)
    }
}
