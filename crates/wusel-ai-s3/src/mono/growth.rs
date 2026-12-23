// Copyright (c) 2026 Marian (meue)
//
// Ported from monogameSettlers (https://github.com/meue/monogameSettlers), commit 95df2da3d0d2
//
// SPDX-License-Identifier: GPL-3.0-or-later AND MIT

//! More of what has been missing for some time (`AiPlayer.Growth`): who waited for which good,
//! and who had work all the time?

use crate::jsettlers::Scene;
use crate::jsettlers::plan::PerKind;
use crate::jsettlers::shortage::maker;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, VecDeque};
use wusel_s3::building::status::Idle;
use wusel_s3::data;
use wusel_s3::kinds::BuildingKind::{self, *};
use wusel_s3::kinds::Good;

/// The time looked back at is divided into so many parts.
const PARTS: u32 = 12;
/// A good is missing when somebody waited for it so often, in percent, and nearly none is left.
const WAITED: u32 = 25;
const NEARLY_NONE: u32 = 4;
/// Another workshop helps only if those there are have been at work so often.
const BUSY: u32 = 70;
/// Those who are at work less often than this need no help.
const IDLE: u32 = 50;
/// Of what needs nobody else there may be one more at the same time for so many.
const MORE_AT_ONCE: u32 = 3;
/// Weapons that wait for a second barrack.
const MANY_WEAPONS: u32 = 8;

/// Who waits: a kind of building, or `None` for the building sites.
type Consumer = Option<BuildingKind>;

/// What happened in a part of the time.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct Part {
    since: u32,
    /// How often one of a kind was looked at, was at work, and waited for a good.
    seen: BTreeMap<Consumer, u32>,
    busy: BTreeMap<BuildingKind, u32>,
    waited: BTreeMap<(Consumer, Good), u32>,
    /// Finished buildings at the beginning.
    finished: PerKind,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Growth {
    parts: VecDeque<Part>,
}

impl Growth {
    /// Looks at all buildings once. `window`: how long that is remembered; 0: never.
    pub(super) fn note(&mut self, s: &Scene, window: u32) {
        if window == 0 {
            return;
        }
        let (r, now) = (s.v.reader(), s.v.now());
        if self.parts.back().is_none_or(|part| now >= part.since + window / PARTS) {
            let finished = s.census.finished.clone();
            self.parts.push_back(Part { since: now, finished, ..Part::default() });
        }
        while self.parts.len() > PARTS as usize {
            self.parts.pop_front();
        }
        let Some(part) = self.parts.back_mut() else { return };
        let requests = &s.v.state().economy.requests;
        for b in &s.census.buildings {
            if !b.is_finished() {
                if b.kind.is_military() {
                    continue;
                }
                *part.seen.entry(None).or_default() += 1;
                let missing = b.requests().filter_map(|key| requests.get(key)).filter(|q| q.missing.is_some_and(|n| n > 0));
                let mut goods: Vec<Good> = missing.map(|q| q.good).collect();
                goods.sort_unstable();
                goods.dedup();
                // it only waits when nothing is there to be brought
                for good in goods.into_iter().filter(|&good| s.census.offered(good) == 0) {
                    *part.waited.entry((None, good)).or_default() += 1;
                }
                continue;
            }
            if b.data().worker.is_none() || b.worker.is_none() {
                continue;
            }
            *part.seen.entry(Some(b.kind)).or_default() += 1;
            match r.why_idle(b.id) {
                None => *part.busy.entry(b.kind).or_default() += 1,
                Some(Idle::NoGoods(goods)) => {
                    for good in goods {
                        *part.waited.entry((Some(b.kind), good)).or_default() += 1;
                    }
                }
                _ => {}
            }
        }
    }

    fn sum(&self, count: impl Fn(&Part) -> Option<&u32>) -> u32 {
        self.parts.iter().filter_map(count).sum()
    }

    /// How often those of a kind were at work, in percent.
    fn busy(&self, kind: BuildingKind) -> u32 {
        self.sum(|part| part.busy.get(&kind)) * 100 / self.sum(|part| part.seen.get(&Some(kind))).max(1)
    }

    /// The whole time has been seen.
    fn is_ready(&self) -> bool {
        self.parts.len() >= PARTS as usize
    }

    /// Those who need goods, food or something to dig for hardly ever had any, or no room for
    /// what they made.
    pub(super) fn is_idle(&self, kind: BuildingKind) -> bool {
        // for these it is a part of their work to wait until something has grown
        let waits = matches!(kind, Farm | Winegrower | RiceFarm | Beekeeping | Forester | Fisher | Barrack);
        let is_seen = self.sum(|part| part.seen.get(&Some(kind))) > 0;
        !waits && self.is_ready() && is_seen && self.busy(kind) < IDLE
    }

    // DEBUG: to be removed
    pub(super) fn idle_kinds(&self) -> Vec<(BuildingKind, u32)> {
        BuildingKind::ALL.iter().copied().filter(|&k| self.is_idle(k)).map(|k| (k, self.busy(k))).collect()
    }

    /// They were at work nearly all the time.
    pub(super) fn is_busy(&self, kind: BuildingKind) -> bool {
        self.is_ready() && self.busy(kind) >= BUSY
    }

    /// Somebody has waited for it, and there is nearly none.
    pub(super) fn is_short(&self, s: &Scene, good: Good) -> bool {
        let consumers = self.parts.iter().flat_map(|part| part.waited.keys()).filter(|k| k.1 == good);
        let mut consumers: Vec<Consumer> = consumers.map(|k| k.0).collect();
        consumers.sort_unstable();
        consumers.dedup();
        self.is_ready() && s.census.offered(good) < NEARLY_NONE && consumers.iter().any(|&k| self.share(k, good) >= WAITED)
    }

    /// How often one of a kind waited for a good, in percent.
    fn share(&self, consumer: Consumer, good: Good) -> u32 {
        let times = self.sum(|part| part.waited.get(&(consumer, good)));
        times * 100 / self.sum(|part| part.seen.get(&consumer)).max(1)
    }

    /// What there should be more of: first what others have been waiting for, then who has always
    /// been at work.
    pub(super) fn wishes(&self, s: &Scene, list: &[(BuildingKind, u32)]) -> (Vec<BuildingKind>, Vec<BuildingKind>) {
        let c = s.census;
        let Some(first) = self.parts.front().filter(|_| self.is_ready()) else { return Default::default() };
        let mut waited: BTreeMap<Good, u32> = BTreeMap::new();
        let consumers = self.parts.iter().flat_map(|part| part.waited.keys().copied());
        let consumers: Vec<(Consumer, Good)> = consumers.collect::<std::collections::BTreeSet<_>>().into_iter().collect();
        for (consumer, good) in consumers {
            let most = waited.entry(good).or_default();
            *most = self.share(consumer, good).max(*most);
        }
        let mut missing: Vec<(u32, Good)> = waited.into_iter().map(|(good, share)| (share, good)).collect();
        missing.retain(|&(share, good)| share >= WAITED && c.offered(good) < NEARLY_NONE);
        missing.sort_unstable_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        // never so many that nobody could have noticed the last ones yet
        let is_enough = |kind: BuildingKind| {
            let most = if needs_goods(s, kind) { 1 } else { 1 + c.finished[kind] / MORE_AT_ONCE };
            c.all[kind] >= first.finished[kind] + most
        };
        let mut kinds: Vec<BuildingKind> = missing.iter().filter_map(|&(_, good)| self.producer(s, good, list)).collect();
        kinds.retain(|&kind| !is_enough(kind));
        // whoever works all the time gets company
        let is_busy = |kind| c.all[kind] > 0 && self.busy(kind) >= BUSY;
        let weapons: u32 = [Good::Sword, Good::Spear, Good::Bow].map(|good| c.offered(good)).iter().sum();
        let company = [Weaponsmith, Temple, Barrack].into_iter().filter(|&kind| {
            is_busy(kind) && !is_enough(kind) && (kind != Barrack || weapons >= MANY_WEAPONS)
        });
        (kinds, company.collect())
    }

    /// Who shall make more of a good; `None`: more of them would not help.
    fn producer(&self, s: &Scene, good: Good, list: &[(BuildingKind, u32)]) -> Option<BuildingKind> {
        let (c, people) = (s.census, s.v.people());
        let makes = |kind: BuildingKind| {
            data::building(people, kind).is_some_and(|d| d.gives.iter().any(|stack| stack.good == Some(good)))
        };
        let owned = BuildingKind::ALL.iter().copied().filter(|&kind| c.all[kind] > 0 && makes(kind));
        let most = owned.max_by_key(|&kind| (c.all[kind], std::cmp::Reverse(kind)));
        let kind = most.or_else(|| list.iter().map(|o| o.0).find(|&kind| makes(kind))).or_else(|| maker(people, good))?;
        if kind == Lumberjack && c.all[kind] > 0 && self.busy(kind) < IDLE {
            return Some(Forester);
        }
        (!needs_goods(s, kind) || c.all[kind] == 0 || self.busy(kind) >= BUSY).then_some(kind)
    }
}

fn needs_goods(s: &Scene, kind: BuildingKind) -> bool {
    data::building(s.v.people(), kind).is_some_and(|d| !d.wants.is_empty())
}
