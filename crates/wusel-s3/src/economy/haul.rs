// SPDX-License-Identifier: GPL-3.0-or-later

//! The balanced order of transports ([`crate::state::Options::transport_order`]): see
//! `wusel_haul`. A partition lays everything side by side that is wanted, instead of giving
//! whoever is free to the first good on the player's list.

use super::goods::{OfferPriority, Request};
use super::settings::STORES;
use crate::arena::{BuildingId, Key, MovableId, PartitionId};
use crate::building::{Building, Phase};
use crate::geo::Pos;
use crate::kinds::{BuildingKind, Good, Priority};
use crate::movable::bearer;
use crate::state::World;
use crate::timer::SLICE;
use std::collections::BTreeMap;
use wusel_haul::ideas::{Ideas, ideas};
use wusel_haul::{Job, NO_KIND, Share, Source, Town, Trip};

/// A partition does this every so many of its turns.
const TURNS: u32 = 10;

fn place(p: Pos) -> (i32, i32) {
    (p.x.into(), p.y.into())
}

struct Pass<'a, 'w> {
    w: &'a mut World<'w>,
    home: PartitionId,
    /// The request of each job; without one the good goes to a stock.
    whose: Vec<Option<Key>>,
    jobs: &'a [Job],
    offers: &'a [Key],
    bearers: &'a mut Vec<Option<MovableId>>,
}

impl Town for Pass<'_, '_> {
    fn share(&mut self, good: u8, kinds: &[u16]) -> Share {
        let good = Good::droppable()[usize::from(good)];
        let Some(shares) = self.w.s.economy.partitions.get(self.home).and_then(|p| p.settings.distribution(good)) else { return Share::Anyone };
        let drawn = shares.draw_of(&mut self.w.s.rng, |kind| kinds.contains(&(kind as u16)));
        drawn.map_or(Share::Nobody, |kind| Share::Kind(kind as u16))
    }

    fn send(&mut self, trip: Trip) -> bool {
        let offer = self.offers[trip.source];
        let request = self.whose[trip.job].or_else(|| {
            let from = self.w.s.economy.offers.get(offer)?.at;
            self.w.nearest_stock(self.home, Good::droppable()[usize::from(self.jobs[trip.job].good)], from)
        });
        let Some(request) = request.filter(|&r| self.w.s.economy.requests.get(r).is_some_and(|r| self.w.takes_more(r))) else { return false };
        let Some(id) = self.bearers[trip.carrier].take() else { return false };
        let now = self.w.s.now;
        if let Some(r) = self.w.s.economy.requests.get_mut(request) {
            r.since = now;
        }
        bearer::carry(self.w, id, offer, request);
        true
    }
}

impl World<'_> {
    pub(super) fn balanced_goods(&mut self, home: PartitionId) {
        if self.s.now / SLICE % TURNS != home.0 % TURNS {
            return;
        }
        let Some(partition) = self.partition(home).filter(|p| !p.bearers.is_empty()) else { return };
        let ideas = ideas();
        // the sites: first those with level ground, of these the one that lacks least, then the oldest
        let mut sites: Vec<(bool, u32, BuildingId)> = Vec::new();
        for r in partition.requests.iter().flat_map(|q| q.keys()).filter_map(|k| self.s.economy.requests.get(k)).filter(|r| r.missing.is_some()) {
            let Some(b) = self.s.buildings.get(r.building) else { continue };
            sites.push((b.phase == Phase::Levelling, self.missing(b), b.id));
        }
        sites.sort_unstable();
        sites.dedup();
        let ranks: BTreeMap<BuildingId, usize> = sites.iter().enumerate().map(|(i, s)| (s.2, i)).collect();
        let (mut jobs, mut whose, mut sources, mut offers) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        // who begins to wait, and who has all he wants
        let (mut waiting, mut full): (Vec<Key>, Vec<Key>) = (Vec::new(), Vec::new());
        for (i, good) in partition.settings.priorities.iter().enumerate() {
            let slot = good.slot();
            let e = &self.s.economy;
            let from = sources.len();
            for &key in partition.offers[slot].iter().flatten() {
                if let Some(o) = e.offers.get(key).filter(|o| o.amount > o.promised) {
                    let left = u32::from(o.amount - o.promised);
                    sources.push(Source { good: slot as u8, at: place(o.at), left, fresh: false, stored: o.priority == OfferPriority::Low });
                    offers.push(key);
                }
            }
            if sources.len() == from {
                continue;
            }
            let weight = wusel_haul::weight(&ideas.n, i, partition.settings.priorities.len());
            let shares = partition.settings.distribution(*good);
            let before = jobs.len();
            for key in partition.requests[slot].keys() {
                let Some(r) = e.requests.get(key).filter(|r| r.kind != BuildingKind::Stock && r.priority != Priority::Stopped) else { continue };
                let kind = if shares.is_none() || STORES.contains(&r.kind) { NO_KIND } else { r.kind as u16 };
                if kind != NO_KIND && shares.is_some_and(|s| s.get(r.kind) == 0) {
                    continue;
                }
                let count = (self.room(r) - i32::from(r.coming)).min(self.still_needed(r));
                if count <= 0 {
                    full.push(key);
                    continue;
                }
                waiting.push(key);
                let waited = if r.since == 0 { 0 } else { (self.s.now - r.since) / 1000 };
                // (a workshop asks for one after the other, a site for all it lacks)
                let count = if r.missing.is_some() { count as u32 } else { 1 };
                jobs.push(Job { good: slot as u8, count, kind, to: place(r.at), from: None, not_stored: false, weight, need: self.need_of(ideas, r, ranks.get(&r.building).copied()), waited });
                whose.push(Some(key));
            }
            // what nobody wants goes to a stock
            if ideas.store && jobs.len() == before && self.nearest_stock(home, *good, Pos::default()).is_some() {
                for (k, s) in sources.iter().enumerate().skip(from).filter(|(_, s)| !s.stored) {
                    let need = if s.left >= 6 { 12 } else { 1 };
                    jobs.push(Job { good: s.good, count: 1, kind: NO_KIND, to: s.at, from: Some(k as u32), not_stored: true, weight: weight.max(16), need, waited: 0 });
                    whose.push(None);
                }
            }
        }
        for (keys, since) in [(waiting, self.s.now), (full, 0)] {
            for key in keys {
                if let Some(r) = self.s.economy.requests.get_mut(key).filter(|r| since == 0 || r.since == 0) {
                    r.since = since;
                }
            }
        }
        if jobs.is_empty() {
            return;
        }
        let Some(partition) = self.s.economy.partitions.get_mut(home) else { return };
        let list = std::mem::take(&mut partition.bearers);
        let mut bearers: Vec<Option<MovableId>> = Vec::with_capacity(list.len());
        let mut carriers = Vec::with_capacity(list.len());
        for id in list {
            if let Some(m) = self.s.movables.get(id) {
                bearers.push(Some(id));
                carriers.push(place(m.pos));
            }
        }
        wusel_haul::plan(&ideas.n, &jobs, &sources, &carriers, &mut Pass { w: self, home, whose, jobs: &jobs, offers: &offers, bearers: &mut bearers });
        // those who were not needed wait on, before anybody who has just come
        if let Some(partition) = self.s.economy.partitions.get_mut(home) {
            let new = std::mem::take(&mut partition.bearers);
            partition.bearers = bearers.into_iter().flatten().chain(new).collect();
        }
    }

    /// How badly the place needs one more, 1 to 160.
    fn need_of(&self, ideas: &Ideas, r: &Request, rank: Option<usize>) -> u32 {
        let there = u32::from(self.stack_size(r.at, r.good));
        let need = match r.missing {
            _ if r.stock.is_some() => 4,
            Some(_) if ideas.n.sites > 0 && rank.is_some() => wusel_haul::site_need(&ideas.n, rank.unwrap_or(0)),
            Some(_) => {
                // a house that lacks little is finished first
                let b = self.s.buildings.get(r.building);
                let missing = b.map_or(0, |b| self.missing(b));
                let need = ideas.least + ideas.little / (missing + 2);
                // nobody can use it before the ground is level
                if b.is_some_and(|b| b.phase == Phase::Levelling) { (need / 2).max(1) } else { need }
            }
            None => 16u32.saturating_sub(2 * there + u32::from(r.coming)).max(1),
        };
        // (the player said: this one first)
        if r.priority == Priority::High { need * 4 } else { need }
    }

    /// Pieces that a site still needs and that are not on their way.
    fn missing(&self, b: &Building) -> u32 {
        let open = |k: &Key| self.s.economy.requests.get(*k).and_then(|r| r.missing.map(|m| u32::from(m.saturating_sub(r.coming))));
        b.stacks.iter().filter_map(open).sum()
    }

    /// The stack in a stock that takes one more, as near as possible.
    fn nearest_stock(&self, home: PartitionId, good: Good, from: Pos) -> Option<Key> {
        let e = &self.s.economy;
        let stocks = e.partitions.get(home)?.requests[good.slot()].keys().filter_map(|k| Some((k, e.requests.get(k)?)));
        let takes = stocks.filter(|(_, r)| r.kind == BuildingKind::Stock && r.priority != Priority::Stopped && self.takes_more(r));
        takes.min_by_key(|(_, r)| r.at.distance(from)).map(|x| x.0)
    }
}
