// SPDX-License-Identifier: GPL-3.0-or-later

//! The player's own buildings and goods, counted now and then.

use super::Memory;
use std::collections::{BTreeMap, BTreeSet};
use wusel_formats_wl::model::{BuildingId, Item, WareId, WorkerId};
use wusel_s2::geometry::{Dir, Pt};
use wusel_wl::ground::caps;
use wusel_wl::state::{Class, What};
use wusel_wl::{Id, State};

#[derive(Clone, Debug)]
pub struct House {
    pub id: Id,
    pub kind: BuildingId,
    pub at: Pt,
    pub flag: Pt,
    /// It is finished; not being built or taken down.
    pub done: bool,
    /// It is being taken down.
    pub leaves: bool,
    /// Percent; 0 for what does not work.
    pub productivity: u32,
    /// All workers are there.
    pub manned: bool,
    /// Seconds since it was finished.
    pub age: u32,
    /// These stores are empty.
    pub lacks: Vec<WareId>,
}

#[derive(Default)]
pub struct Town {
    pub houses: Vec<House>,
    /// Own flags; those that are joined with a warehouse.
    pub flags: Vec<(Id, Pt)>,
    pub joined: BTreeSet<Id>,
    /// By number, in all warehouses.
    pub wares: Vec<u32>,
    pub men: Vec<u32>,
    pub targets: Vec<u32>,
    /// What the building sites still wait for.
    pub owed: Vec<u32>,
    /// Finished ones, and sites.
    counts: BTreeMap<BuildingId, (u32, u32)>,
    /// Own nodes.
    pub land: Vec<Pt>,
    /// Places for houses of at least medium size.
    pub large: u32,
    /// Goods that wait at flags.
    pub waiting: usize,
}

impl Town {
    /// `before`: the own land of the last time.
    pub fn look(s: &State, player: u8, memory: &mut Memory, before: Option<Vec<Pt>>) -> Town {
        let data = &s.data;
        let mut t = Town { wares: vec![0; data.wares.len()], men: vec![0; data.workers.len()], targets: vec![0; data.wares.len()], owed: vec![0; data.wares.len()], ..Town::default() };
        for (_, e) in s.economies(player) {
            if e.warehouses.is_empty() {
                continue;
            }
            // (the economy's own count has the goods in the houses' stores, too)
            for house in e.warehouses.iter().filter_map(|w| s.as_building(*w)?.warehouse()) {
                if e.class == Class::Wares {
                    t.wares.iter_mut().enumerate().for_each(|(n, a)| *a += house.stock(Item::Ware(WareId(n as u16))));
                } else {
                    t.men.iter_mut().enumerate().for_each(|(n, a)| *a += house.stock(Item::Worker(WorkerId(n as u16))));
                }
            }
            if e.class == Class::Wares {
                t.joined.extend(&e.flags);
                t.targets.iter_mut().zip(&e.targets).for_each(|(a, b)| *a = (*a).max(b.amount));
            }
        }
        let now = s.time / 1000;
        for (id, thing) in s.flags_and_buildings(player) {
            match &thing.what {
                What::Flag(f) => {
                    t.flags.push((id, f.at));
                    t.waiting += f.wares.len();
                }
                What::Building(b) => {
                    let kind = b.meant();
                    let done = b.site().is_none();
                    let leaves = b.site().is_some() && b.construction().is_none();
                    let since = done.then(|| *memory.finished.entry((b.at.x, b.at.y)).or_insert(now));
                    if !done {
                        memory.finished.remove(&(b.at.x, b.at.y));
                    }
                    if !done && !leaves {
                        for q in &b.queues {
                            if let Item::Ware(w) = q.item {
                                t.owed[w.index()] += q.wanted.saturating_sub(q.filled());
                            }
                        }
                    }
                    let production = b.production();
                    let lacks = b.queues.iter().filter(|q| q.filled() == 0 && q.size > 0);
                    let lacks = lacks.filter_map(|q| if let Item::Ware(w) = q.item { Some(w) } else { None }).collect();
                    let count = t.counts.entry(kind).or_default();
                    if done {
                        count.0 += 1;
                    } else if !leaves {
                        count.1 += 1;
                    }
                    t.houses.push(House {
                        id,
                        kind,
                        at: b.at,
                        flag: s.ground.next(b.at, Dir::SE),
                        done,
                        leaves,
                        productivity: production.map_or(0, |p| p.productivity()),
                        manned: production.is_none_or(|p| p.complete()),
                        age: since.map_or(0, |s| now.saturating_sub(s)),
                        lacks,
                    });
                }
                _ => {}
            }
        }
        let own = |p: &Pt| s.ground[*p].owner == player;
        t.land = match before {
            // (land without soldiers near is there from the beginning, or a script gives it)
            Some(before) => {
                let mut land: Vec<Pt> = s.land_of(player).collect();
                land.extend(before.into_iter().filter(own));
                land.sort_unstable_by_key(|p| s.ground.size.index(*p));
                land.dedup();
                land
            }
            None => s.ground.size.points().filter(own).collect(),
        };
        t.large = t.land.iter().filter(|p| (2..=3).contains(&(s.ground[**p].caps & caps::SIZE))).count() as u32;
        t
    }

    pub fn count(&self, kind: BuildingId) -> (u32, u32) {
        self.counts.get(&kind).copied().unwrap_or_default()
    }

    /// With those that are being built.
    pub fn all(&self, kind: BuildingId) -> u32 {
        let (done, sites) = self.count(kind);
        done + sites
    }

    pub fn of(&self, kind: BuildingId) -> impl Iterator<Item = &House> {
        self.houses.iter().filter(move |h| h.kind == kind && !h.leaves)
    }

    pub fn sites(&self) -> impl Iterator<Item = &House> {
        self.houses.iter().filter(|h| !h.done && !h.leaves)
    }

    pub fn ware(&self, w: WareId) -> u32 {
        self.wares[w.index()]
    }

    pub fn worker(&self, w: WorkerId) -> u32 {
        self.men[w.index()]
    }
}
