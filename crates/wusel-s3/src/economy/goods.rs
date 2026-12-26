// Copyright (c) 2015 - 2018
//
// Ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
//
// SPDX-License-Identifier: GPL-3.0-or-later AND MIT

//! Goods to fetch and goods wanted. Together they are the docks of a
//! building: whoever carries goods goes from an [`Offer`] to a [`Request`] and
//! does not need to know what stands there.

use super::Partition;
use super::settings::STORES;
use crate::arena::{BuildingId, Key, PartitionId};
use crate::building::{barrack, piles};
use crate::geo::Pos;
use crate::kinds::{BuildingKind, Good, Priority, STACK_SIZE};
use crate::read::Reader;
use crate::state::World;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

/// Who may fetch an offered good.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum OfferPriority {
    /// Lies in a stock: for everybody but other stocks.
    Low,
    Normal,
}

/// Goods of one kind that lie at a place and may be fetched.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Offer {
    pub at: Pos,
    pub good: Good,
    pub priority: OfferPriority,
    pub amount: u16,
    /// Promised to somebody who is on the way.
    pub promised: u16,
    pub(super) home: PartitionId,
}

impl Offer {
    pub(super) fn is_active(&self) -> bool {
        self.amount > self.promised
    }
}

/// A place that wants goods of one kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Request {
    pub at: Pos,
    pub good: Good,
    pub building: BuildingId,
    pub kind: BuildingKind,
    pub priority: Priority,
    /// Goods still to be delivered. `None`: as many as there is room for, for
    /// ever.
    pub missing: Option<u16>,
    /// Goods on the way.
    pub coming: u16,
    /// Goods the building took from the stack.
    pub used: u16,
    /// Number of the stack in a stock, market place or harbour. Such a stack
    /// asks for every good and then stays with the first that comes.
    pub stock: Option<u8>,
    /// The partition in whose queue it waits.
    pub(super) home: Option<PartitionId>,
    /// Since when it waits for the next good, 0: it does not (only in the balanced order of
    /// transports); and since when for the first one.
    pub(super) since: u32,
    pub(super) asked: u32,
}

impl Request {
    /// Everything it asked for has come.
    fn is_finished(&self) -> bool {
        self.stock.is_none() && self.coming == 0 && self.missing == Some(0)
    }
}

/// The waiting requests for one good in a partition.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Queues {
    /// Kinds of buildings with a queue of their own; empty: one for all.
    groups: Vec<BuildingKind>,
    /// By priority, then by group.
    lists: Vec<VecDeque<Key>>,
}

impl Queues {
    pub(super) fn new(shares: Option<impl Iterator<Item = BuildingKind>>) -> Self {
        let groups: Vec<_> = shares.map_or(Vec::new(), |s| s.chain(STORES).collect());
        Queues { lists: vec![VecDeque::new(); 3 * groups.len().max(1)], groups }
    }

    fn count(&self) -> usize {
        self.groups.len().max(1)
    }

    fn list(&mut self, priority: Priority, kind: BuildingKind) -> &mut VecDeque<Key> {
        let count = self.count();
        let group = self.groups.iter().position(|&g| g == kind).unwrap_or(count - 1);
        &mut self.lists[priority as usize * count + group]
    }

    /// All that wait, the urgent ones first.
    pub(super) fn keys(&self) -> impl Iterator<Item = Key> + '_ {
        self.lists.iter().rev().flatten().copied()
    }

    /// Whether a building of this kind has a request here.
    fn are_waited_for(&self, kind: BuildingKind) -> bool {
        let group = self.groups.iter().position(|&g| g == kind);
        group.is_some_and(|group| self.lists.iter().skip(group).step_by(self.count()).any(|l| !l.is_empty()))
    }

    /// Takes out everything that `goes`, with its place in the queues.
    pub(super) fn take(&mut self, goes: impl Fn(Key) -> bool) -> Vec<Key> {
        let mut taken = Vec::new();
        for list in &mut self.lists {
            list.retain(|&k| {
                let goes = goes(k);
                if goes {
                    taken.push(k);
                }
                !goes
            });
        }
        taken
    }
}

impl<'a> Reader<'a> {
    /// Goods of a kind in the partition that nobody fetches yet.
    pub fn goods_offered(self, home: PartitionId, good: Good) -> u32 {
        let e = &self.s.economy;
        let lists = e.partitions.get(home).into_iter().flat_map(|p| p.offers[good.slot()].iter().flatten());
        lists.filter_map(|&k| e.offers.get(k)).map(|o| (o.amount - o.promised.min(o.amount)) as u32).sum()
    }
}

impl World<'_> {
    // --- offers ---

    /// Tells everyone that one more `good` lies at `p`.
    pub(crate) fn offer(&mut self, p: Pos, good: Good, priority: OfferPriority) {
        let home = self.partition_at(p);
        let e = &mut self.s.economy;
        let Some(partition) = e.partitions.get_mut(home) else { return };
        let list = &mut partition.offers[good.slot()][priority as usize];
        let same = |k: &&Key| e.offers.get(**k).is_some_and(|o| o.at == p);
        match list.iter().find(same).copied().and_then(|k| e.offers.get_mut(k)) {
            Some(offer) => offer.amount += 1,
            None => list.push(e.offers.add(Offer { at: p, good, priority, amount: 1, promised: 0, home })),
        }
    }

    /// Offers what lies at a place and is not offered yet.
    pub(crate) fn offer_rest(&mut self, p: Pos, good: Good) {
        let e = &self.s.economy;
        let home = e.partitions.get(self.partition_at(p));
        let lists = home.into_iter().flat_map(|h| h.offers[good.slot()].iter().flatten());
        let offered: u16 = lists.filter_map(|&k| e.offers.get(k)).filter(|o| o.at == p).map(|o| o.amount).sum();
        for _ in offered..self.stack_size(p, good) as u16 {
            self.offer(p, good, OfferPriority::Normal);
        }
    }

    /// Whether the promised good can still be fetched. `least` is what the
    /// receiver accepts.
    pub fn is_offer_valid(&self, key: Key, least: OfferPriority) -> bool {
        self.s.economy.offers.get(key).is_some_and(|o| o.amount >= o.promised && o.priority >= least)
    }

    /// Somebody is on the way to fetch one.
    pub(crate) fn promise_offer(&mut self, key: Key) {
        if let Some(o) = self.s.economy.offers.get_mut(key) {
            o.promised += 1;
        }
    }

    /// Nobody will come after all.
    pub(crate) fn release_offer(&mut self, key: Key) {
        if let Some(o) = self.s.economy.offers.get_mut(key) {
            o.promised = o.promised.saturating_sub(1);
        }
    }

    /// The promised good was taken from its stack.
    pub(crate) fn offer_taken(&mut self, key: Key) {
        let Some(o) = self.s.economy.offers.get_mut(key) else { return };
        o.promised = o.promised.saturating_sub(1);
        o.amount = o.amount.saturating_sub(1);
        if o.amount == 0 {
            self.remove_offer(key);
        }
    }

    /// By magic a good that lies at `p` for everybody is gone. If somebody was
    /// on the way to fetch it, they notice. False if there is none.
    pub(crate) fn take_offered(&mut self, p: Pos, good: Good) -> bool {
        let e = &self.s.economy;
        let lists = e.partitions.get(self.partition_at(p)).into_iter().flat_map(|h| h.offers[good.slot()].iter());
        let is_here = |&&k: &&Key| e.offers.get(k).is_some_and(|o| o.at == p && o.amount > 0);
        let Some(&key) = lists.flatten().find(is_here) else { return false };
        let offer = e.offers[key];
        if offer.amount > offer.promised {
            self.s.economy.offers[key].amount -= 1;
            if offer.amount == 1 {
                self.remove_offer(key);
            }
        } else {
            self.remove_offer(key);
            for _ in 1..offer.amount {
                self.offer(p, good, offer.priority);
            }
        }
        self.take_good(p, good)
    }

    fn remove_offer(&mut self, key: Key) {
        let e = &mut self.s.economy;
        let Some(o) = e.offers.remove(key) else { return };
        let home = e.resolve(o.home);
        if let Some(partition) = e.partitions.get_mut(home) {
            partition.offers[o.good.slot()][o.priority as usize].retain(|&k| k != key);
        }
    }

    /// The goods at a place are not for everybody any more. Those who were on
    /// the way notice it.
    pub(crate) fn withdraw_offers(&mut self, p: Pos, good: Good) {
        let home = self.partition_at(p);
        let e = &mut self.s.economy;
        let Some(partition) = e.partitions.get_mut(home) else { return };
        for list in &mut partition.offers[good.slot()] {
            list.retain(|&k| {
                let stays = e.offers.get(k).is_some_and(|o| o.at != p);
                if !stays {
                    e.offers.remove(k);
                }
                stays
            });
        }
    }

    /// Changes who may fetch the goods offered at a place.
    pub(crate) fn set_offer_priority(&mut self, p: Pos, good: Good, priority: OfferPriority) {
        let home = self.partition_at(p);
        let e = &mut self.s.economy;
        let Some(partition) = e.partitions.get_mut(home) else { return };
        let [low, normal] = &mut partition.offers[good.slot()];
        let (from, to) = if priority == OfferPriority::Low { (normal, low) } else { (low, normal) };
        from.retain(|&k| {
            let Some(offer) = e.offers.get_mut(k).filter(|o| o.at == p) else { return true };
            offer.priority = priority;
            to.push(k);
            false
        });
    }

    /// The offer closest to `p` that has something left.
    pub(super) fn nearest_offer(&self, home: PartitionId, good: Good, least: OfferPriority, p: Pos) -> Option<Key> {
        let e = &self.s.economy;
        let lists = &e.partitions.get(home)?.offers[good.slot()];
        let mut best = None;
        // goods for all first; one from a stock must be closer
        for list in lists[least as usize..].iter().rev() {
            for &key in list {
                let Some(offer) = e.offers.get(key).filter(|o| o.is_active()) else { continue };
                let distance = offer.at.square(p);
                if best.is_none_or(|(d, _)| distance < d) {
                    best = Some((distance, key));
                }
            }
        }
        best.map(|b| b.1)
    }

    // --- requests ---

    /// Asks for goods at a place. The caller keeps the key and gives it back
    /// with [`World::drop_request`].
    pub(crate) fn request(&mut self, request: NewRequest) -> Key {
        let NewRequest { at, good, building, kind, priority, amount, stock } = request;
        let home = self.partition_at(at);
        let e = &mut self.s.economy;
        let key = e.requests.add(Request {
            at,
            good,
            building,
            kind,
            priority,
            missing: amount,
            coming: 0,
            used: 0,
            stock,
            home: Some(home),
            since: 0,
            asked: 0,
        });
        if let Some(partition) = e.partitions.get_mut(home) {
            let list = partition.requests[good.slot()].list(priority, kind);
            // as in JSettlers: everything but the usual priority jumps the queue
            if priority == Priority::Low { list.push_back(key) } else { list.push_front(key) }
        }
        key
    }

    pub(crate) fn drop_request(&mut self, key: Key) {
        self.unqueue(key);
        self.s.economy.requests.remove(key);
    }

    fn unqueue(&mut self, key: Key) {
        let e = &mut self.s.economy;
        let Some(r) = e.requests.get_mut(key) else { return };
        let Some(home) = r.home.take() else { return };
        let r = *r;
        let home = e.resolve(home);
        if let Some(partition) = e.partitions.get_mut(home) {
            partition.requests[r.good.slot()].list(r.priority, r.kind).retain(|&k| k != key);
        }
    }

    pub(crate) fn set_request_priority(&mut self, key: Key, priority: Priority) {
        let Some(r) = self.s.economy.requests.get(key).copied() else { return };
        if r.priority == priority {
            return;
        }
        self.unqueue(key);
        let e = &mut self.s.economy;
        let home = r.home.map(|h| e.resolve(h));
        e.requests[key] = Request { priority, home, ..r };
        if let Some(partition) = home.and_then(|h| e.partitions.get_mut(h)) {
            partition.requests[r.good.slot()].list(priority, r.kind).push_front(key);
        }
    }

    /// Goods still to be sent; those on the way do not count.
    pub(super) fn still_needed(&self, r: &Request) -> i32 {
        if let Some(stack) = r.stock {
            return piles::still_needed(self, r.building, stack, r.good);
        }
        r.missing.unwrap_or(i16::MAX as u16) as i32 - r.coming as i32
    }

    pub(super) fn room(&self, r: &Request) -> i32 {
        // what mines keep of their food; sites of mines get all they need
        let is_food = r.kind.is_mine() && r.missing.is_none();
        let most = if is_food { self.s.numbers.mine_stack } else { STACK_SIZE };
        most as i32 - self.stack_size(r.at, r.good) as i32
    }

    pub(super) fn takes_more(&self, r: &Request) -> bool {
        (r.coming as i32) < self.room(r) && self.still_needed(r) > 0
    }

    /// Whether a good on the way to this request is still welcome.
    pub fn is_request_active(&self, key: Key) -> bool {
        self.s.economy.requests.get(key).is_some_and(|r| {
            r.priority != Priority::Stopped && r.coming as i32 <= self.room(r) && self.still_needed(r) >= 0
        })
    }

    /// What the receiver accepts.
    pub fn least_offer(&self, key: Key) -> OfferPriority {
        match self.s.economy.requests.get(key) {
            Some(Request { kind: BuildingKind::Stock, stock: Some(_), .. }) => OfferPriority::Normal,
            _ => OfferPriority::Low,
        }
    }

    /// Somebody will bring one.
    pub(crate) fn promise_delivery(&mut self, key: Key) {
        let Some(r) = self.s.economy.requests.get_mut(key) else { return };
        r.coming += 1;
        let r = *r;
        if let Some(stack) = r.stock {
            piles::expect(self, r.building, stack, r.good);
        }
    }

    pub(crate) fn delivery_failed(&mut self, key: Key) {
        let Some(r) = self.s.economy.requests.get_mut(key) else { return };
        r.coming = r.coming.saturating_sub(1);
        let r = *r;
        if let Some(stack) = r.stock {
            piles::expect_no_more(self, r.building, stack, r.good);
        }
    }

    /// The good lies on its stack.
    pub(crate) fn delivered(&mut self, key: Key) {
        let Some(r) = self.s.economy.requests.get_mut(key) else { return };
        r.coming = r.coming.saturating_sub(1);
        if let Some(missing) = &mut r.missing {
            *missing = missing.saturating_sub(1);
        }
        let r = *r;
        if let Some(stack) = r.stock {
            piles::received(self, r.building, stack, r.good);
        }
        if r.kind == BuildingKind::Barrack && r.missing.is_none() {
            barrack::weapon_arrived(self, r.building);
        }
    }

    /// The building takes a good from the stack of a request.
    pub(crate) fn use_good(&mut self, key: Key) -> bool {
        let Some(r) = self.s.economy.requests.get(key).copied() else { return false };
        let done = self.take_good(r.at, r.good);
        if done {
            self.s.economy.requests[key].used = r.used.saturating_add(1);
        }
        done
    }

    /// The request for `good` that is served next. A stock gets what nobody
    /// else needs, as in the original.
    pub(super) fn next_request(&mut self, home: PartitionId, good: Good) -> Option<Key> {
        for priority in [Priority::High, Priority::Low] {
            for for_stock in [false, true] {
                let partition = self.s.economy.partitions.get(home)?;
                let queues = &partition.requests[good.slot()];
                let first = match partition.settings.distribution(good) {
                    Some(shares) if !for_stock => {
                        // who has no building or needs nothing leaves its share to the others
                        let drawn = shares.draw_of(&mut self.s.rng, |kind| queues.are_waited_for(kind));
                        drawn.and_then(|kind| queues.groups.iter().position(|&g| g == kind)).unwrap_or(0)
                    }
                    _ => 0,
                };
                let count = queues.count();
                for i in 0..count {
                    let group = (first + i) % count;
                    let list = priority as usize * count + group;
                    if let Some(key) = self.next_in_queue(home, good, list, group, for_stock) {
                        return Some(key);
                    }
                }
            }
        }
        None
    }

    /// The first request in a queue that takes one more good, of a stock or of
    /// all others.
    fn next_in_queue(&mut self, home: PartitionId, good: Good, list: usize, group: usize, for_stock: bool) -> Option<Key> {
        let partition = self.s.economy.partitions.get(home)?;
        let queues = &partition.requests[good.slot()];
        if let (Some(shares), Some(kind)) = (partition.settings.distribution(good), queues.groups.get(group))
            && !STORES.contains(kind)
            && shares.get(*kind) == 0
        {
            return None;
        }
        let e = &self.s.economy;
        let (mut finished, mut passed, mut found) = (Vec::new(), 0, None);
        for &key in &queues.lists[list] {
            let Some(r) = e.requests.get(key).filter(|r| !r.is_finished()) else {
                finished.push(key);
                continue;
            };
            if (r.kind == BuildingKind::Stock) == for_stock && self.takes_more(r) {
                found = Some(key);
                // who always wants more goes to the back, too
                passed += r.missing.is_none() as usize;
                break;
            }
            passed += 1;
        }
        if finished.is_empty() && passed == 0 {
            return found;
        }
        let e = &mut self.s.economy;
        let queue = &mut e.partitions.get_mut(home)?.requests[good.slot()].lists[list];
        if !finished.is_empty() {
            queue.retain(|k| !finished.contains(k));
            for key in finished {
                if let Some(r) = e.requests.get_mut(key) {
                    r.home = None;
                }
            }
        }
        // those that take nothing now wait behind the others
        queue.rotate_left(passed);
        found
    }
}

/// What [`World::request`] needs to know.
pub(crate) struct NewRequest {
    pub at: Pos,
    pub good: Good,
    pub building: BuildingId,
    pub kind: BuildingKind,
    pub priority: Priority,
    pub amount: Option<u16>,
    pub stock: Option<u8>,
}

impl Partition {
    /// Puts requests of another partition into the queues, behind those that
    /// wait already.
    pub(super) fn queue(&mut self, key: Key, r: &Request) {
        self.requests[r.good.slot()].list(r.priority, r.kind).push_back(key);
    }
}
