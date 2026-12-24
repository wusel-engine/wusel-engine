// SPDX-License-Identifier: GPL-3.0-or-later

//! The balanced order of transports ([`crate::state::Options::transport_order`]): see
//! `wusel_haul`. A partition lays everything side by side that is wanted, instead of giving
//! whoever is free to the first good on the player's list.

use super::goods::{OfferPriority, Request};
use super::settings::STORES;
use crate::arena::{BuildingId, Key, MovableId, PartitionId};
use crate::building::Building;
use crate::geo::Pos;
use crate::kinds::{BuildingKind, Good, Priority};
use crate::movable::bearer;
use crate::state::World;
use crate::timer::SLICE;
use std::collections::BTreeMap;
use wusel_haul::{Job, NO_KIND, Share, Source, Town, Trip, site_need, store_need, work_need};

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
    digs: &'a BTreeMap<BuildingId, u32>,
    bearers: &'a mut Vec<Option<MovableId>>,
}

impl Town for Pass<'_, '_> {
    fn need(&self, job: usize) -> u32 {
        self.whose[job].and_then(|r| self.w.s.economy.requests.get(r)).map_or(1, |r| self.w.need_of(r, self.digs))
    }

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
        // the sites in the order in which they get level ground
        let digs: BTreeMap<BuildingId, u32> = partition.digger_calls.iter().enumerate().map(|(i, c)| (c.building, i as u32 + 1)).collect();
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
            let weight = wusel_haul::weight(i);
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
                let ago = |since: u32| if since == 0 { 0 } else { (self.s.now - since) / 1000 };
                let mut waited = ago(r.since);
                let site = r.missing.is_some().then_some(r.building.0);
                if site.is_some() {
                    waited = waited.max(ago(r.asked).min(wusel_haul::tune("cap", 600)));
                }
                // (a workshop asks for one after the other, a site for all it lacks)
                let count = if r.missing.is_some() && wusel_haul::tune("whole", 1) > 0 { count as u32 } else { 1 };
                jobs.push(Job { good: slot as u8, count, kind, to: place(r.at), from: None, not_stored: false, weight, need: self.need_of(r, &digs), waited, site });
                whose.push(Some(key));
            }
            // what nobody wants goes to a stock
            if jobs.len() == before && self.nearest_stock(home, *good, Pos::default()).is_some() {
                for (k, s) in sources.iter().enumerate().skip(from).filter(|(_, s)| !s.stored) {
                    let (from, need) = (Some(k as u32), store_need(s.left));
                    jobs.push(Job { good: s.good, count: 1, kind: NO_KIND, to: s.at, from, not_stored: true, weight: weight.max(16), need, waited: 0, site: None });
                    whose.push(None);
                }
            }
        }
        for (keys, since) in [(waiting, self.s.now), (full, 0)] {
            for key in keys {
                if let Some(r) = self.s.economy.requests.get_mut(key).filter(|r| since == 0 || r.since == 0) {
                    r.since = since;
                    if r.asked == 0 {
                        r.asked = since;
                    }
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
        wusel_haul::plan(&jobs, &sources, &carriers, &mut Pass { w: self, home, whose, jobs: &jobs, offers: &offers, digs: &digs, bearers: &mut bearers });
        // those who were not needed wait on, before anybody who has just come
        if let Some(partition) = self.s.economy.partitions.get_mut(home) {
            let new = std::mem::take(&mut partition.bearers);
            partition.bearers = bearers.into_iter().flatten().chain(new).collect();
        }
    }

    /// How badly the place needs one more, 1 to 160.
    fn need_of(&self, r: &Request, digs: &BTreeMap<BuildingId, u32>) -> u32 {
        let need = match r.missing {
            _ if r.stock.is_some() => 4,
            Some(_) => {
                let missing = self.s.buildings.get(r.building).map_or(0, |b| self.missing(b));
                site_need(missing, digs.get(&r.building).copied().unwrap_or(0))
            }
            None => work_need(self.stack_size(r.at, r.good).into(), r.coming.into()),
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
