// Copyright (c) 2015 - 2018
//
// Ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
//
// SPDX-License-Identifier: GPL-3.0-or-later AND MIT

//! Land changes hands: towers take it, partitions join, split and vanish.
//!
//! JSettlers walks along borders to find out what splits and joins. Here the
//! tiles are searched instead, which gives the same partitions and has no
//! special cases.

use super::settings::Settings;
use super::{NOBODY, Partition};
use crate::arena::{Key, PartitionId};
use crate::geo::{Land, Pos};
use crate::guests::Foreign;
use crate::kinds::{Good, Passage};
use crate::notify::Notice;
use crate::state::World;
use crate::timer::{SLICE, Task};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use wusel_threads::pieces::Pieces;

/// A tower or castle that holds land.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename = "BorderTower")]
pub struct Tower {
    pub player: u8,
    pub at: Pos,
    pub radius: i32,
    /// The tiles of the building. They always belong to its owner.
    ground: Vec<Pos>,
}

impl Tower {
    fn area(&self) -> Land {
        Land::new(self.at, self.radius)
    }
}

/// Marks tiles during a search. Holds nothing between two searches.
#[derive(Clone, Debug, Default)]
pub struct Seen {
    turn: u32,
    marks: Pieces<u32>,
}

impl Seen {
    fn begin(&mut self, tiles: usize) {
        if self.marks.len() != tiles || self.turn == u32::MAX {
            self.marks = Pieces::of(0, tiles);
            self.turn = 0;
        }
        self.turn += 1;
    }

    fn has(&self, tile: usize) -> bool {
        self.marks[tile] == self.turn
    }

    /// False when it was marked already.
    fn mark(&mut self, tile: usize) -> bool {
        std::mem::replace(&mut self.marks[tile], self.turn) != self.turn
    }
}

impl World<'_> {
    /// Tiles nobody can walk on do not connect a partition.
    fn is_walkable(&self, p: Pos) -> bool {
        self.g.passage(p) == Passage::Land
    }

    fn outside_of(&self, player: Option<u8>) -> Option<PartitionId> {
        self.s.economy.outside.get(player? as usize).copied()
    }

    fn is_outside(&self, id: PartitionId) -> bool {
        self.s.economy.outside.contains(&id)
    }

    // --- towers ---

    /// A tower takes the land around it that no enemy tower holds.
    pub(crate) fn add_tower(&mut self, player: u8, at: Pos, radius: i32, ground: Vec<Pos>) {
        for &p in &ground {
            if let Some(t) = self.tile(p) {
                self.s.economy.guards[t] = 0;
            }
        }
        let tower = Tower { player, at, radius, ground };
        let tiles: Vec<Pos> = tower.area().places().filter(|&p| self.g.inside(p)).collect();
        self.s.economy.towers.push(tower);
        let taken = self.take_tiles(player, &tiles);
        self.count_guards(&tiles);
        self.swallow_pockets(player, &tiles);
        self.destroy_foreign_buildings(player, &taken);
    }

    /// The tower is gone. The land stays with its owner, except where towers
    /// of others were waiting for it.
    pub(crate) fn remove_tower(&mut self, at: Pos) {
        let Some(tower) = self.take_down(at) else { return };
        let tiles: Vec<Pos> = tower.area().around().filter(|&p| self.g.inside(p)).collect();
        self.count_guards(&tiles);
        self.give_to_other_towers(&tower, tiles);
    }

    /// The tower was conquered. The building must belong to the new player
    /// already, or it is destroyed like everything else of the loser here.
    pub(crate) fn hand_over_tower(&mut self, at: Pos, player: u8) {
        let Some(tower) = self.take_down(at) else { return };
        let ground: BTreeSet<Pos> = tower.ground.iter().copied().collect();
        let around = |p: &Pos| self.g.inside(*p) && !ground.contains(p);
        let tiles: Vec<Pos> = tower.area().around().filter(around).collect();
        self.count_guards(&tiles);
        self.give_to_other_towers(&tower, tiles);
        self.add_tower(player, at, tower.radius, tower.ground);
    }

    fn take_down(&mut self, at: Pos) -> Option<Tower> {
        let towers = &mut self.s.economy.towers;
        let number = towers.iter().position(|t| t.at == at)?;
        Some(towers.remove(number))
    }

    fn give_to_other_towers(&mut self, tower: &Tower, mut tiles: Vec<Pos>) {
        let is_free = |w: &Self, p: Pos| w.tile(p).is_some_and(|t| !w.s.economy.is_guarded(t));
        tiles.retain(|&p| is_free(self, p));
        let others = self.s.economy.towers.iter().filter(|t| t.player != tower.player);
        let mut others: Vec<(u8, Land)> = others.map(|t| (t.player, t.area())).collect();
        others.sort_by_key(|(_, area)| area.center.square(tower.at));
        let mut all_taken = Vec::new();
        for (player, area) in others {
            let taken: Vec<Pos> = tiles.iter().copied().filter(|&p| area.contains(p) && is_free(self, p)).collect();
            if !taken.is_empty() {
                self.take_tiles(player, &taken);
                self.count_guards(&taken);
                all_taken.push((player, taken));
            }
        }
        for (player, taken) in all_taken {
            self.destroy_foreign_buildings(player, &taken);
        }
    }

    fn count_guards(&mut self, tiles: &[Pos]) {
        for &p in tiles {
            let Some(t) = self.tile(p) else { continue };
            let owner = self.owner(p);
            if owner.is_none() && self.g.owner(p).is_some() {
                continue; // (the other game says whether somebody holds it)
            }
            let e = &mut self.s.economy;
            let guards = e.towers.iter().filter(|t| Some(t.player) == owner && t.area().contains(p)).count();
            e.guards[t] = guards.min(u8::MAX as usize) as u8;
        }
        self.s.guard_changes = self.s.guard_changes.wrapping_add(1);
    }

    // --- land of guests ---

    /// Land of players of other games has changed hands. They take it from anybody, only the
    /// ground of a tower stays with its owner. What is free or held by no tower any more goes to
    /// towers of this game that reach it.
    pub(crate) fn set_foreign_land(&mut self, changes: &[(Pos, Foreign)]) {
        let mut lost: BTreeMap<PartitionId, Vec<usize>> = BTreeMap::new();
        // (whose, by whom), how much, and one of the places
        let mut losers: BTreeMap<(u8, u8), (u32, Pos)> = BTreeMap::new();
        let (mut taken, mut open) = (Vec::new(), Vec::new());
        let ground: BTreeSet<Pos> = self.s.economy.towers.iter().flat_map(|t| t.ground.iter().copied()).collect();
        for &(p, Foreign { owner: to, held }) in changes {
            let Some(t) = self.tile(p) else { continue };
            let home = self.partition_at(p);
            let owner = self.partition(home).and_then(|h| h.player);
            match (to, owner) {
                (Some(_), Some(_)) if ground.contains(&p) => continue,
                (Some(to), _) => {
                    if let Some(owner) = owner {
                        lost.entry(home).or_default().push(t);
                        losers.entry((owner, to)).or_insert((0, p)).0 += 1;
                        self.relabel(t, p, NOBODY);
                    }
                    self.g.set_owner(p, Some(to));
                    self.s.economy.guards[t] = held as u8;
                    taken.push(p);
                }
                (None, Some(_)) => continue,
                (None, None) => {
                    self.g.set_owner(p, None);
                    self.s.economy.guards[t] = 0;
                }
            }
            if !held {
                open.push(p);
            }
        }
        for (home, tiles) in lost {
            self.sweep(home);
            self.split(home, &tiles);
        }
        self.s.border_changes = self.s.border_changes.wrapping_add(1);
        for p in taken {
            let stands = |id| self.s.buildings.get(id).is_some_and(|b| !self.s.is_guest(b.player));
            if let Some(id) = self.building_at(p).filter(|&id| stands(id)) {
                self.destroy_building(id, self.g.owner(p));
            }
        }
        for ((loser, by), (tiles, at)) in losers {
            self.notify(Notice::LandLost { player: loser, by, tiles, at });
        }
        if !open.is_empty() {
            self.give_to_towers(open);
        }
    }

    /// Land that nobody holds goes to the towers that reach it, the oldest first.
    fn give_to_towers(&mut self, mut tiles: Vec<Pos>) {
        let towers: Vec<(u8, Land)> = self.s.economy.towers.iter().map(|t| (t.player, t.area())).collect();
        for (player, area) in towers {
            let (reached, rest) = tiles.into_iter().partition(|&p| area.contains(p));
            tiles = rest;
            if !Vec::is_empty(&reached) {
                let taken = self.take_tiles(player, &reached);
                self.count_guards(&reached);
                self.destroy_foreign_buildings(player, &taken);
            }
        }
    }

    /// `player` has given up, and no tower holds the land any more. It is the ally's now, or free
    /// for everybody whose towers reach it.
    pub(crate) fn leave_land(&mut self, player: u8, heir: Option<u8>) {
        let tiles = (self.s.size().0 * self.s.size().1) as usize;
        let own: Vec<Pos> = (0..tiles).map(|t| self.place(t)).filter(|&p| self.g.owner(p) == Some(player)).collect();
        if let Some(heir) = heir {
            self.take_tiles(heir, &own);
            self.count_guards(&own);
            return;
        }
        let mut lost: BTreeMap<PartitionId, Vec<usize>> = BTreeMap::new();
        for &p in &own {
            let Some(t) = self.tile(p) else { continue };
            lost.entry(self.partition_at(p)).or_default().push(t);
            self.relabel(t, p, NOBODY);
            self.g.set_owner(p, None);
            self.s.economy.guards[t] = 0;
        }
        for (home, tiles) in lost {
            self.sweep(home);
            self.split(home, &tiles);
        }
        self.s.border_changes = self.s.border_changes.wrapping_add(1);
        self.s.guard_changes = self.s.guard_changes.wrapping_add(1);
        self.give_to_towers(own);
    }

    // --- taking land ---

    /// A pioneer claims one place; false when a tower holds it or it is
    /// already the player's.
    pub(crate) fn claim(&mut self, p: Pos, player: u8) -> bool {
        !self.claim_all(&[p], player).is_empty()
    }

    /// The same for many places at once: those that changed hands.
    pub(crate) fn claim_all(&mut self, tiles: &[Pos], player: u8) -> Vec<Pos> {
        let taken = self.take_tiles(player, tiles);
        if !taken.is_empty() {
            self.swallow_pockets(player, &taken);
            self.destroy_foreign_buildings(player, &taken);
        }
        taken
    }

    /// Buildings of others fall as soon as one of their tiles is `player`'s.
    fn destroy_foreign_buildings(&mut self, player: u8, tiles: &[Pos]) {
        for &p in tiles {
            if let Some(id) = self.building_at(p)
                && self.owner(p) == Some(player)
                && self.s.buildings.get(id).is_some_and(|b| b.player != player)
            {
                self.destroy_building(id, Some(player));
            }
        }
    }

    /// Gives the tiles to `player` where nobody holds them, and returns those
    /// that changed. Also used when land becomes walkable or stops being so.
    pub(crate) fn take_tiles(&mut self, player: u8, tiles: &[Pos]) -> Vec<Pos> {
        let Some(outside) = self.outside_of(Some(player)) else { return Vec::new() };
        let mut changed = Vec::new();
        let mut lost: BTreeMap<PartitionId, Vec<usize>> = BTreeMap::new();
        let mut land: BTreeMap<usize, Pos> = BTreeMap::new();
        // from whom, how much, and one of the places
        let mut losers: BTreeMap<u8, (u32, Pos)> = BTreeMap::new();
        for &p in tiles {
            let Some(p) = self.g.wrap(p) else { continue };
            let Some(t) = self.tile(p) else { continue };
            let home = self.partition_at(p);
            let owner = self.partition(home).and_then(|h| h.player);
            let walkable = self.is_walkable(p);
            if owner == Some(player) && (home != outside) == walkable {
                continue; // already as it should be
            }
            // (land of a player of another game is guarded, too, where a tower holds it)
            if owner != Some(player) && self.s.economy.is_guarded(t) {
                continue;
            }
            // nobody loses land in peace
            if owner != Some(player) && (self.spared(player, p) || self.beyond_axis(player, p)) {
                continue;
            }
            lost.entry(home).or_default().push(t);
            changed.push(p);
            if let Some(loser) = owner.filter(|&o| o != player) {
                losers.entry(loser).or_insert((0, p)).0 += 1;
            }
            if walkable {
                land.insert(t, p);
            } else {
                self.relabel(t, p, outside);
            }
        }
        while let Some((_, first)) = land.pop_first() {
            self.add_piece(player, first, &mut land);
        }
        for &p in &changed {
            self.g.set_owner(p, Some(player));
        }
        for (home, tiles) in lost {
            self.sweep(home);
            self.split(home, &tiles);
        }
        if !changed.is_empty() {
            self.s.border_changes = self.s.border_changes.wrapping_add(1);
        }
        for (loser, (tiles, at)) in losers {
            self.notify(Notice::LandLost { player: loser, by: player, tiles, at });
        }
        changed
    }

    /// Takes the connected piece of `land` that starts at `first` and joins it
    /// with the partitions it touches.
    fn add_piece(&mut self, player: u8, first: Pos, land: &mut BTreeMap<usize, Pos>) {
        let mut piece = vec![first];
        let mut touches = BTreeSet::new();
        let mut next = 0;
        while let Some(&p) = piece.get(next) {
            next += 1;
            for n in p.neighbours() {
                let Some(t) = self.tile(n) else { continue };
                if let Some(q) = land.remove(&t) {
                    piece.push(q);
                    continue;
                }
                let home = self.s.economy.partition_of(t);
                if !self.is_outside(home) && self.partition(home).is_some_and(|h| h.player == Some(player)) {
                    touches.insert(home);
                }
            }
        }
        let size = |id: &PartitionId| self.partition(*id).map_or(0, |p| p.tiles);
        // the first of the biggest
        let biggest = touches.iter().copied().rev().max_by_key(size);
        let home = biggest.unwrap_or_else(|| {
            let settings = self.s.first_settings(self.s.players[player as usize].people);
            self.new_partition(player, settings)
        });
        for p in piece {
            if let Some(t) = self.tile(p) {
                self.relabel(t, p, home);
            }
        }
        for other in touches {
            if other != home {
                self.join(other, home);
            }
        }
    }

    fn new_partition(&mut self, player: u8, settings: Settings) -> PartitionId {
        let id = self.s.economy.add_partition(Some(player), settings);
        self.s.timer.add(Task::Partition(id), SLICE);
        id
    }

    fn relabel(&mut self, tile: usize, p: Pos, to: PartitionId) {
        let e = &mut self.s.economy;
        let from = e.partition_of(tile);
        let (x, y) = (p.x as i64, p.y as i64);
        if let Some(from) = e.partitions.get_mut(from) {
            from.tiles = from.tiles.saturating_sub(1);
            from.sum = (from.sum.0 - x, from.sum.1 - y);
        }
        if let Some(to) = e.partitions.get_mut(to) {
            to.tiles += 1;
            to.sum = (to.sum.0 + x, to.sum.1 + y);
        }
        e.labels[tile] = to.0;
    }

    /// Two partitions of the same player become one.
    fn join(&mut self, from: PartitionId, into: PartitionId) {
        let e = &mut self.s.economy;
        let Some(mut old) = e.partitions.remove(from) else { return };
        for home in e.homes.iter_mut().filter(|h| **h == from) {
            *home = into;
        }
        let Some(new) = e.partitions.get_mut(into) else { return };
        new.tiles += old.tiles;
        new.sum = (new.sum.0 + old.sum.0, new.sum.1 + old.sum.1);
        new.settings.professions.join(&old.settings.professions);
        for (new, old) in new.offers.iter_mut().zip(old.offers.iter_mut()) {
            for (new, old) in new.iter_mut().zip(old) {
                for &k in old.iter() {
                    if let Some(o) = e.offers.get_mut(k) {
                        o.home = into;
                    }
                }
                new.append(old);
            }
        }
        for queues in old.requests.iter_mut() {
            for key in queues.take(|_| true) {
                if let Some(r) = e.requests.get_mut(key) {
                    r.home = Some(into);
                    new.queue(key, r);
                }
            }
        }
        new.bearers.append(&mut old.bearers);
        new.workers.append(&mut old.workers);
        new.diggers.append(&mut old.diggers);
        new.bricklayers.append(&mut old.bricklayers);
        new.digger_calls.append(&mut old.digger_calls);
        new.bricklayer_calls.append(&mut old.bricklayer_calls);
        new.worker_calls.append(&mut old.worker_calls);
        new.soldier_calls.append(&mut old.soldier_calls);
        new.openings.append(&mut old.openings);
    }

    /// Brings everything that lies on land that no longer belongs to the
    /// partition to its new one. Offers always go with the land, the rest only
    /// if the player is the same.
    fn sweep(&mut self, home: PartitionId) {
        let Some(mut old) = self.s.economy.partitions.remove(home) else { return };
        let player = old.player;
        for good in Good::droppable() {
            for priority in 0..2 {
                old.offers[good.slot()][priority].retain(|&key| {
                    let Some(at) = self.s.economy.offers.get(key).map(|o| o.at) else { return false };
                    let to = self.partition_at(at);
                    if to != home {
                        self.s.economy.offers[key].home = to;
                        if let Some(to) = self.s.economy.partitions.get_mut(to) {
                            to.offers[good.slot()][priority].push(key);
                        }
                    }
                    to == home
                });
            }
        }
        for good in Good::droppable() {
            let goes = |k: Key| self.s.economy.requests.get(k).is_none_or(|r| self.partition_at(r.at) != home);
            for key in old.requests[good.slot()].take(goes) {
                let Some(r) = self.s.economy.requests.get(key).copied() else { continue };
                let to = self.partition_at(r.at);
                let same = self.partition(to).is_some_and(|p| p.player == player);
                let e = &mut self.s.economy;
                // on foreign land it waits in no queue
                e.requests[key].home = same.then_some(to);
                if same && let Some(to) = e.partitions.get_mut(to) {
                    to.queue(key, &r);
                }
            }
        }
        for list in 0..4 {
            let mut ids = std::mem::take(old.people(list));
            ids.retain(|&id| {
                let Some(at) = self.s.movables.get(id).map(|m| m.pos) else { return false };
                let to = self.partition_at(at);
                let same = to != home && self.partition(to).is_some_and(|p| p.player == player);
                if same && let Some(to) = self.s.economy.partitions.get_mut(to) {
                    to.people(list).push(id);
                }
                // who stands on foreign land will notice by themselves
                !same
            });
            *old.people(list) = ids;
        }
        self.sweep_calls(home, player, &mut old.digger_calls, |c| c.at, |p| &mut p.digger_calls);
        self.sweep_calls(home, player, &mut old.bricklayer_calls, |c| c.at, |p| &mut p.bricklayer_calls);
        self.sweep_calls(home, player, &mut old.worker_calls, |c| c.at, |p| &mut p.worker_calls);
        self.sweep_calls(home, player, &mut old.soldier_calls, |c| c.at, |p| &mut p.soldier_calls);
        let mut openings: VecDeque<_> = std::mem::take(&mut old.openings).into();
        openings.retain(|o| {
            let to = self.partition_at(o.at);
            if to != home
                && let Some(to) = self.s.economy.partitions.get_mut(to).filter(|p| p.player == player)
            {
                to.openings.push(*o);
            }
            to == home
        });
        old.openings = openings.into();

        let keep = old.tiles > 0 || home == NOBODY || self.is_outside(home);
        if keep {
            self.s.economy.partitions.put_back(home, old);
        }
    }

    fn sweep_calls<T: Copy>(
        &mut self,
        home: PartitionId,
        player: Option<u8>,
        calls: &mut VecDeque<T>,
        at: impl Fn(&T) -> Pos,
        list: impl Fn(&mut Partition) -> &mut VecDeque<T>,
    ) {
        calls.retain(|call| {
            let to = self.partition_at(at(call));
            if to != home
                && let Some(to) = self.s.economy.partitions.get_mut(to).filter(|p| p.player == player)
            {
                list(to).push_back(*call);
            }
            to == home
        });
    }

    /// `home` lost some tiles. If it fell into pieces, the biggest one keeps
    /// the partition and the others get new ones, with the same settings.
    fn split(&mut self, home: PartitionId, lost: &[usize]) {
        let Some(partition) = self.partition(home) else { return };
        let Some(player) = partition.player else { return };
        if self.is_outside(home) {
            return;
        }
        let settings = partition.settings.clone();
        if let [only] = lost
            && !self.may_split_at(home, *only)
        {
            return;
        }
        let mut edge = BTreeSet::new();
        for &t in lost {
            edge.extend(self.around(t).filter(|&(n, _)| self.s.economy.partition_of(n) == home).map(|(n, _)| n));
        }
        let mut seen = std::mem::take(&mut self.s.economy.seen);
        seen.begin(self.s.economy.labels.len());
        let mut pieces: Vec<Vec<(usize, Pos)>> = Vec::new();
        while let Some(start) = edge.pop_first() {
            seen.mark(start);
            let mut piece = vec![(start, self.place(start))];
            let mut next = 0;
            while let Some(&(t, _)) = piece.get(next) {
                if edge.is_empty() && pieces.is_empty() {
                    piece.clear(); // everything hangs together
                    break;
                }
                next += 1;
                for (n, q) in self.around(t) {
                    if self.s.economy.partition_of(n) == home && seen.mark(n) {
                        edge.remove(&n);
                        piece.push((n, q));
                    }
                }
            }
            if !piece.is_empty() {
                pieces.push(piece);
            }
        }
        self.s.economy.seen = seen;
        if pieces.len() < 2 {
            return;
        }
        let biggest = (0..pieces.len()).rev().max_by_key(|&i| pieces[i].len()).unwrap_or(0);
        pieces.remove(biggest);
        for piece in pieces {
            let mut settings = settings.clone();
            settings.professions.forget_people();
            let new = self.new_partition(player, settings);
            for (t, p) in piece {
                self.relabel(t, p, new);
            }
        }
        self.sweep(home);
    }

    /// Whether the neighbours of a tile that belong to `home` do not all hang
    /// together around it.
    fn may_split_at(&self, home: PartitionId, tile: usize) -> bool {
        let p = self.place(tile);
        let ring: Vec<bool> = p.neighbours().map(|n| self.partition_at(n) == home).collect();
        let starts = (0..6).filter(|&i| ring[i] && !ring[(i + 5) % 6]).count();
        starts > 1
    }

    fn around(&self, tile: usize) -> impl Iterator<Item = (usize, Pos)> {
        self.place(tile).neighbours().filter_map(|n| Some((self.tile(n)?, self.g.wrap(n)?)))
    }

    // --- pockets ---

    /// Buildings, trees and the like that stand on foreign land but are
    /// completely surrounded by the player's fall to the player. Buildings of
    /// others are torn down.
    fn swallow_pockets(&mut self, player: u8, tiles: &[Pos]) {
        let mut seen = std::mem::take(&mut self.s.economy.seen);
        seen.begin(self.s.economy.labels.len());
        let mut found: Vec<Pos> = Vec::new();
        for &p in tiles {
            if self.owner(p) != Some(player) {
                continue;
            }
            for n in p.neighbours() {
                let Some(t) = self.tile(n) else { continue };
                if self.owner(n) != Some(player) && self.is_pocket(n) && !seen.has(t) {
                    found.extend(self.pocket(player, n, &mut seen).unwrap_or_default());
                }
            }
        }
        self.s.economy.seen = seen;
        let blocked: Vec<Pos> = found.iter().copied().filter(|&p| self.g.is_blocked(p)).collect();
        self.take_tiles(player, &blocked);
        for p in found {
            if let Some(id) = self.building_at(p)
                && self.s.buildings.get(id).is_some_and(|b| b.player != player)
            {
                self.destroy_building(id, Some(player));
            }
        }
    }

    /// Nobody can work here, but the land could be walked on otherwise.
    fn is_pocket(&self, p: Pos) -> bool {
        (self.g.is_blocked(p) || self.g.is_protected(p))
            && self.is_walkable(p)
            && self.tile(p).is_some_and(|t| !self.s.economy.is_guarded(t))
    }

    /// All tiles of a pocket; `None` if it has an open side.
    fn pocket(&self, player: u8, start: Pos, seen: &mut Seen) -> Option<Vec<Pos>> {
        let first = self.tile(start)?;
        let mut tiles = vec![start];
        let mut known = BTreeSet::from([first]);
        seen.mark(first);
        let mut next = 0;
        while let Some(&p) = tiles.get(next) {
            next += 1;
            for n in p.neighbours() {
                let Some(t) = self.tile(n) else { continue };
                if self.is_pocket(n) {
                    if seen.mark(t) {
                        known.insert(t);
                        tiles.push(self.g.wrap(n)?);
                    } else if !known.contains(&t) {
                        return None; // seen before from another side, and open
                    }
                } else if self.owner(n) != Some(player) && self.is_walkable(n) {
                    return None;
                }
            }
        }
        Some(tiles)
    }
}
