// Copyright (c) 2015 - 2018
//
// Ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
//
// SPDX-License-Identifier: GPL-3.0-or-later AND MIT

//! Every partition looks 40 times a second who has nothing to do and gives
//! them work.

use super::goods::OfferPriority;
use super::{BricklayerCall, DiggerCall, Opening, Partition, SoldierCall, WorkerCall};
use crate::arena::{BuildingId, Key, MovableId, PartitionId};
use crate::building::Phase;
use crate::geo::{Dir, Pos};
use crate::kinds::{Good, MovableKind};
use crate::movable::{bearer, bricklayer, digger, worker};
use crate::state::World;
use crate::timer::{SLICE, Task};

/// Time between two counts of the professions.
const COUNT_PERIOD: u32 = 10_000;

/// Which list of people without work a movable waits in.
fn waiting_list(partition: &mut Partition, kind: MovableKind) -> &mut Vec<MovableId> {
    match kind {
        MovableKind::Bearer => &mut partition.bearers,
        MovableKind::Digger => &mut partition.diggers,
        MovableKind::Bricklayer => &mut partition.bricklayers,
        _ => &mut partition.workers,
    }
}

impl World<'_> {
    /// Somebody has nothing to do and waits for work.
    pub(crate) fn wait_for_work(&mut self, id: MovableId) {
        let Some(m) = self.s.movables.get(id) else { return };
        let (at, kind) = (m.pos, m.kind);
        if let Some(partition) = self.partition_mut(at) {
            let list = waiting_list(partition, kind);
            if !list.contains(&id) {
                list.push(id);
            }
        }
    }

    pub(crate) fn wait_no_more(&mut self, id: MovableId) {
        let Some(kind) = self.s.movables.get(id).map(|m| m.kind) else { return };
        for partition in self.s.economy.partitions.ids::<PartitionId>() {
            if let Some(partition) = self.s.economy.partitions.get_mut(partition) {
                waiting_list(partition, kind).retain(|&m| m != id);
            }
        }
    }

    /// The one closest to `p` who waits for work; they wait no more.
    fn take_nearest(&mut self, home: PartitionId, kind: MovableKind, p: Pos) -> Option<MovableId> {
        let movables = &self.s.movables;
        let list = waiting_list(self.s.economy.partitions.get_mut(home)?, kind);
        let mut best = None;
        for &id in list.iter() {
            let Some(m) = movables.get(id).filter(|m| m.kind == kind) else { continue };
            let distance = m.pos.square(p);
            if best.is_none_or(|(d, _)| distance < d) {
                best = Some((distance, id));
            }
        }
        let (_, id) = best?;
        list.retain(|&m| m != id);
        Some(id)
    }

    // --- calls for help ---

    pub(crate) fn call_diggers(&mut self, building: BuildingId, at: Pos, amount: u8) {
        if let Some(p) = self.partition_mut(at) {
            p.digger_calls.push_back(DiggerCall { building, at, amount, coming: 0 });
        }
    }

    pub(crate) fn call_bricklayer(&mut self, building: BuildingId, at: Pos, stand: Pos, dir: Dir) {
        if let Some(p) = self.partition_mut(at) {
            p.bricklayer_calls.push_back(BricklayerCall { building, at, stand, dir, asked: false });
        }
    }

    /// `at` is the door of the building.
    pub(crate) fn call_worker(&mut self, building: BuildingId, at: Pos, kind: MovableKind) {
        if let Some(p) = self.partition_mut(at) {
            p.worker_calls.push_back(WorkerCall { building, at, kind, asked: false });
        }
    }

    /// A barrack has a weapon and wants somebody to take it. `at` is its door.
    pub(crate) fn call_soldier(&mut self, barrack: BuildingId, at: Pos) {
        if let Some(p) = self.partition_mut(at) {
            p.soldier_calls.push_back(SoldierCall { barrack, at });
        }
    }

    /// How many a barrack has called who are not on the way yet.
    pub(crate) fn soldiers_called(&self, barrack: BuildingId, at: Pos) -> usize {
        let calls = |p: &Partition| p.soldier_calls.iter().filter(|c| c.barrack == barrack).count();
        self.partition(self.partition_at(at)).map_or(0, calls)
    }

    // --- a partition's turn ---

    pub(crate) fn partition_turn(&mut self, home: PartitionId) {
        if self.partition(home).is_none() {
            return; // it was joined to another one, or is gone
        }
        if self.s.options.transport_order > 0 { self.balanced_goods(home) } else { self.distribute_goods(home) }
        self.send_digger(home);
        self.send_bricklayer(home);
        self.send_worker(home);
        self.fill_openings(home);
        self.send_recruit(home);
        self.s.timer.add(Task::Partition(home), SLICE);
    }

    /// One transport for every kind of good, the most urgent first.
    fn distribute_goods(&mut self, home: PartitionId) {
        for i in 0..Good::DROPPABLE {
            let Some(partition) = self.partition(home) else { return };
            if partition.bearers.is_empty() {
                return;
            }
            let good = partition.settings.priorities[i];
            if !self.has_offer(home, good, OfferPriority::Low) {
                continue;
            }
            let Some(request) = self.next_request(home, good) else { continue };
            let Some(at) = self.s.economy.requests.get(request).map(|r| r.at) else { continue };
            let least = self.least_offer(request);
            let Some(offer) = self.nearest_offer(home, good, least, at) else { continue };
            let from = self.s.economy.offers[offer].at;
            if let Some(id) = self.take_nearest(home, MovableKind::Bearer, from) {
                bearer::carry(self, id, offer, request);
            }
        }
    }

    fn has_offer(&self, home: PartitionId, good: Good, least: OfferPriority) -> bool {
        let e = &self.s.economy;
        let is_active = |&key: &Key| e.offers.get(key).is_some_and(|o| o.is_active());
        e.partitions.get(home).is_some_and(|p| p.offers[good.slot()][least as usize..].iter().flatten().any(is_active))
    }

    fn is_site_in(&self, building: BuildingId, phase: Phase) -> bool {
        self.s.buildings.get(building).is_some_and(|b| b.phase == phase)
    }

    fn send_digger(&mut self, home: PartitionId) {
        let Some(call) = self.partition(home).and_then(|p| p.digger_calls.front().copied()) else { return };
        let mut left = self.is_site_in(call.building, Phase::Levelling).then_some(call);
        if let Some(call) = &mut left {
            if let Some(id) = self.take_nearest(home, MovableKind::Digger, call.at) {
                if digger::dig(self, id, call.building) {
                    call.amount -= 1;
                    call.coming = call.coming.saturating_sub(1);
                }
            } else if call.amount > call.coming {
                call.coming += 1;
                self.open(home, MovableKind::Digger, call.building, call.at);
            }
        }
        let Some(partition) = self.s.economy.partitions.get_mut(home) else { return };
        match left.filter(|c| c.amount > 0) {
            Some(call) => partition.digger_calls[0] = call,
            None => drop(partition.digger_calls.pop_front()),
        }
        self.recruit_diggers(home);
    }

    /// The sites that wait do not wait for the first one: as long as there are shovels and nobody
    /// is free, carriers take them for all sites at once. (In the original 14 have done so a minute
    /// after four houses were ordered.) Whoever comes first goes to the first site.
    fn recruit_diggers(&mut self, home: PartitionId) {
        let is_waiting = |p: &Partition| p.diggers.is_empty() && p.digger_calls.iter().skip(1).any(|c| c.amount > c.coming);
        let Some(shovel) = MovableKind::Digger.tool() else { return };
        if !self.partition(home).is_some_and(is_waiting) || !self.has_offer(home, shovel, OfferPriority::Low) {
            return;
        }
        let Some(partition) = self.s.economy.partitions.get_mut(home) else { return };
        let mut calls = Vec::new();
        for call in partition.digger_calls.iter_mut().skip(1).filter(|c| c.amount > c.coming) {
            call.coming += 1;
            calls.push(*call);
        }
        for call in calls {
            self.open(home, MovableKind::Digger, call.building, call.at);
        }
    }

    fn send_bricklayer(&mut self, home: PartitionId) {
        let Some(partition) = self.s.economy.partitions.get_mut(home) else { return };
        let Some(mut call) = partition.bricklayer_calls.pop_front() else { return };
        if !self.is_site_in(call.building, Phase::Bricklaying) {
            return;
        }
        if let Some(id) = self.take_nearest(home, MovableKind::Bricklayer, call.at) {
            if bricklayer::build(self, id, call.building, call.stand, call.dir) {
                return;
            }
        } else if !call.asked {
            call.asked = true;
            self.open(home, MovableKind::Bricklayer, call.building, call.at);
        }
        if let Some(partition) = self.s.economy.partitions.get_mut(home) {
            partition.bricklayer_calls.push_back(call);
        }
    }

    fn send_worker(&mut self, home: PartitionId) {
        let Some(partition) = self.s.economy.partitions.get_mut(home) else { return };
        let Some(mut call) = partition.worker_calls.pop_front() else { return };
        if self.s.buildings.get(call.building).is_none() {
            return;
        }
        if let Some(id) = self.take_nearest(home, call.kind, call.at) {
            worker::employ(self, id, call.building);
            return;
        }
        if !call.asked {
            call.asked = true;
            self.open(home, call.kind, call.building, call.at);
        }
        if let Some(partition) = self.s.economy.partitions.get_mut(home) {
            partition.worker_calls.push_back(call);
        }
    }

    // --- new professions ---

    fn open(&mut self, home: PartitionId, kind: MovableKind, building: BuildingId, at: Pos) {
        if let Some(partition) = self.s.economy.partitions.get_mut(home) {
            partition.openings.push(Opening { kind, building, at, tool_missing: false });
        }
    }

    fn is_open(&self, opening: &Opening) -> bool {
        match opening.kind {
            MovableKind::Digger => self.is_site_in(opening.building, Phase::Levelling),
            MovableKind::Bricklayer => self.is_site_in(opening.building, Phase::Bricklaying),
            _ => self.s.buildings.get(opening.building).is_some(),
        }
    }

    fn fill_openings(&mut self, home: PartitionId) {
        let mut i = 0;
        loop {
            let Some(partition) = self.partition(home) else { return };
            let Some(&opening) = partition.openings.get(i) else { return };
            if partition.bearers.is_empty() {
                return;
            }
            let done = !self.is_open(&opening) || self.fill(home, i, opening);
            let Some(partition) = self.s.economy.partitions.get_mut(home) else { return };
            if done {
                partition.openings.remove(i);
            } else {
                i += 1;
            }
        }
    }

    fn fill(&mut self, home: PartitionId, number: usize, opening: Opening) -> bool {
        if !self.partition(home).is_some_and(|p| p.settings.professions.allows(opening.kind)) {
            return false;
        }
        let mut offer: Option<Key> = None;
        if let Some(tool) = opening.kind.tool() {
            offer = self.nearest_offer(home, tool, OfferPriority::Low, opening.at);
            if offer.is_none() {
                if let Some(partition) = self.s.economy.partitions.get_mut(home) {
                    partition.openings[number].tool_missing = true;
                }
                return false;
            }
        }
        let Some(id) = self.take_nearest(home, MovableKind::Bearer, opening.at) else { return false };
        let done = bearer::take_profession(self, id, Opening { tool_missing: false, ..opening }, offer);
        if done && let Some(partition) = self.s.economy.partitions.get_mut(home) {
            partition.settings.professions.planned(opening.kind);
        }
        done
    }

    /// A carrier could not take up the profession after all.
    pub(crate) fn profession_failed(&mut self, opening: Opening) {
        let is_needed = self.s.buildings.get(opening.building).is_some();
        if let Some(partition) = self.partition_mut(opening.at) {
            partition.settings.professions.failed(opening.kind);
            if is_needed {
                partition.openings.push(opening);
            }
        }
    }

    pub(crate) fn profession_taken(&mut self, opening: Opening) {
        if let Some(partition) = self.partition_mut(opening.at) {
            partition.settings.professions.done(opening.kind);
        }
    }

    fn send_recruit(&mut self, home: PartitionId) {
        let Some(partition) = self.s.economy.partitions.get_mut(home) else { return };
        let Some(call) = partition.soldier_calls.pop_front() else { return };
        if self.s.buildings.get(call.barrack).is_none() {
            return;
        }
        let bearer = self.take_nearest(home, MovableKind::Bearer, call.at);
        if !bearer.is_some_and(|id| bearer::take_weapon(self, id, call.barrack))
            && let Some(partition) = self.s.economy.partitions.get_mut(home)
        {
            partition.soldier_calls.push_back(call);
        }
    }

    /// How many weapons of a kind a player has that wait for somebody, those in
    /// somebody's hands, too.
    pub(crate) fn weapons_around(&self, player: u8, weapon: Good) -> u32 {
        let carried = self.s.movables.iter().filter(|m| m.player == player && m.carries == Some(weapon));
        self.goods_stored(player, weapon) + carried.count() as u32
    }

    /// The tool that is needed most to fill the openings. The smith who asks
    /// makes it, so nobody else is told about these openings until the next
    /// carrier looks for the tool in vain.
    pub(crate) fn next_missing_tool(&mut self, p: Pos) -> Option<Good> {
        let mut openings = std::mem::take(&mut self.partition_mut(p)?.openings);
        let mut best = None;
        for opening in &mut openings {
            if !opening.tool_missing || !self.is_open(opening) {
                continue;
            }
            opening.tool_missing = false;
            let Some(tool) = opening.kind.tool() else { continue };
            let urgency = match tool {
                Good::Axe | Good::Saw | Good::Pick => 10,
                Good::Scythe | Good::FishingRod => 5,
                _ => 1,
            };
            if best.is_none_or(|(u, _)| urgency > u) {
                best = Some((urgency, tool));
            }
        }
        self.partition_mut(p)?.openings = openings;
        best.map(|b| b.1)
    }

    // --- counting ---

    /// Counts everybody anew. Between two counts the numbers may be wrong,
    /// when land changes hands while somebody learns.
    pub(crate) fn professions_turn(&mut self) {
        let homes: Vec<PartitionId> = self.s.economy.partitions.ids();
        for &home in &homes {
            if let Some(p) = self.s.economy.partitions.get_mut(home) {
                p.settings.professions.forget_people();
            }
        }
        for id in self.s.movables.ids::<MovableId>() {
            let Some(m) = self.s.movables.get(id).filter(|m| !m.kind.is_controllable()) else { continue };
            let (kind, player, home) = (m.kind, m.player, self.partition_at(m.pos));
            let learns = bearer::learns(m).map(|o| (o.kind, self.partition_at(o.at)));
            let partitions = &mut self.s.economy.partitions;
            if let Some(p) = partitions.get_mut(home).filter(|p| p.player == Some(player)) {
                p.settings.professions.count(kind);
            }
            if let Some((kind, home)) = learns
                && let Some(p) = partitions.get_mut(home).filter(|p| p.player == Some(player))
            {
                p.settings.professions.planned(kind);
            }
        }
        for home in homes {
            for kind in [MovableKind::Bricklayer, MovableKind::Digger] {
                self.dismiss(home, kind);
            }
        }
        self.s.timer.add(Task::Professions, COUNT_PERIOD);
    }

    /// Those beyond the limit become carriers again.
    fn dismiss(&mut self, home: PartitionId, kind: MovableKind) {
        let Some(p) = self.partition(home) else { return };
        for _ in 0..p.settings.professions.too_many(kind) {
            let Some(p) = self.s.economy.partitions.get_mut(home) else { return };
            let list = waiting_list(p, kind);
            if list.is_empty() {
                return;
            }
            let id = list.remove(0);
            p.settings.professions.changed(kind, MovableKind::Bearer);
            bearer::give_up_profession(self, id);
        }
    }
}
