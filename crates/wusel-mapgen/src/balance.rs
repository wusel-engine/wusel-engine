// Copyright (c) 2026 rxhan
// Ported from rttr-map-generator (https://github.com/rxhan/rttr-map-generator), commit 913a9ac60e84
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! What each start has near it, and making starts equal.
//!
//! The idea to count the goods of every home and to add or take away until
//! they are close enough comes from rttr-map-generator. What changes here:
//! coasts grow and shrink so that homes have the same room, and everything is
//! done for whole groups of images, so exact symmetry is not lost.

use crate::game::{ores as ores_of, stones as stones_of, trees};
use crate::nature::reach;
use crate::num::{at, hash};
use crate::plan::{Class, Plan, Spot};
use crate::recipe::Values;
use crate::sketch::Paint;
use crate::space::{FAR, STEP};
use wusel_map::doc::Resource;
use wusel_map::names::ObjectKind;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Good {
    /// Points houses can stand on.
    Land,
    /// Places for large houses.
    BigSites,
    Trees,
    Stones,
    Fish,
    Coal,
    Iron,
    Gold,
    Granite,
    Sulfur,
    Gems,
    /// Points of rivers, where the later games take their water.
    River,
    Harbours,
    /// Steps to the nearest other player who is no friend.
    Distance,
}

impl Good {
    pub const ALL: [Good; 14] = [
        Good::Land, Good::BigSites, Good::Trees, Good::Stones, Good::Fish, Good::Coal, Good::Iron, Good::Gold,
        Good::Granite, Good::Sulfur, Good::Gems, Good::River, Good::Harbours, Good::Distance,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Good::Land => "land",
            Good::BigSites => "big sites",
            Good::Trees => "trees",
            Good::Stones => "stones",
            Good::Fish => "fish",
            Good::Coal => "coal",
            Good::Iron => "iron",
            Good::Gold => "gold",
            Good::Granite => "granite",
            Good::Sulfur => "sulphur",
            Good::Gems => "gems",
            Good::River => "river",
            Good::Harbours => "harbours",
            Good::Distance => "distance",
        }
    }

    /// Whether the generator makes it equal; the others are only counted.
    pub fn is_repaired(self) -> bool {
        !matches!(self, Good::BigSites | Good::River | Good::Harbours | Good::Distance)
    }

    fn of(r: Resource) -> Option<Good> {
        Some(match r {
            Resource::Fish => Good::Fish,
            Resource::Coal => Good::Coal,
            Resource::Iron => Good::Iron,
            Resource::Gold => Good::Gold,
            Resource::Stone => Good::Granite,
            Resource::Sulfur => Good::Sulfur,
            Resource::Gems => Good::Gems,
            Resource::Water => return None,
        })
    }
}

pub type Goods = [i64; Good::ALL.len()];

/// What the starts of a map have.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Report {
    /// By player, in the order of [`Good::ALL`].
    pub goods: Vec<Goods>,
    /// How many steps away from a start things were counted.
    pub reach: i32,
    /// By player: the number of the land they begin on. Who has the same can
    /// reach the other on foot.
    pub lands: Vec<u32>,
    /// Largest difference between two players in one good, in percent of what
    /// the richer one has.
    pub difference: i32,
}

impl Report {
    /// Difference of one good between the poorest and the richest player, in
    /// percent of what the richest has; `None` if nobody has any.
    pub fn difference_of(&self, good: Good) -> Option<i32> {
        difference(self.goods.iter().map(|g| g[good as usize]))
    }
}

fn difference(values: impl Iterator<Item = i64> + Clone) -> Option<i32> {
    let (low, high) = (values.clone().min()?, values.max()?);
    (high > 0).then(|| ((high - low) * 100 / high) as i32)
}

/// To which home each point belongs: land on foot, water by distance.
fn owners(plan: &Plan) -> Vec<Option<u8>> {
    let reach = reach(plan);
    let mut out = plan.homes(reach);
    for (i, o) in out.iter_mut().enumerate() {
        if plan.class[i] == Class::Sea {
            let near = plan.first_distance[i] <= i32::from(reach) * STEP;
            *o = (near && plan.first_distance[i] < plan.second_distance[i]).then_some(plan.nearest[i]);
        }
        if plan.is_on_hill(i) {
            // whoever holds it, it is nobody's home
            *o = None;
        }
    }
    out
}

/// The goods of every place to begin.
fn count(plan: &Plan, owners: &[Option<u8>]) -> Vec<Goods> {
    let mut out = vec![[0i64; Good::ALL.len()]; plan.sites.len()];
    for (i, owner) in owners.iter().enumerate() {
        let Some(o) = owner else { continue };
        let goods = &mut out[*o as usize];
        goods[Good::Land as usize] += plan.is_building_land(i) as i64;
        goods[Good::BigSites as usize] += plan.is_big_site(i) as i64;
        goods[Good::River as usize] += (plan.class[i] == Class::River) as i64;
        goods[Good::Harbours as usize] += plan.harbour[i] as i64;
        match plan.kind(i) {
            Some(ObjectKind::Tree) => goods[Good::Trees as usize] += 1,
            Some(ObjectKind::Stone) => goods[Good::Stones as usize] += 1,
            _ => {}
        }
        if let Some((good, n)) = plan.ore(i).and_then(|(r, n)| Some((Good::of(r)?, n))) {
            goods[good as usize] += i64::from(n);
        }
    }
    out
}

pub fn report(plan: &Plan) -> Report {
    let all = count(plan, &owners(plan));
    let site = |start: usize| plan.sites.iter().position(|&s| s == start).unwrap_or(0);
    let mut goods: Vec<Goods> = plan.starts.iter().map(|&s| all.get(site(s)).copied().unwrap_or_default()).collect();
    let (lands, _) = plan.lands();
    for (p, &s) in plan.starts.iter().enumerate() {
        let way = plan.walk(&[s], FAR);
        let foes = (0..plan.starts.len()).filter(|&q| q != p && (plan.teams[q] == 0 || plan.teams[q] != plan.teams[p]));
        // over the sea it is farther than it looks
        let far = foes.map(|q| match way[plan.starts[q]] {
            FAR => i64::from(plan.space.distance(s, plan.starts[q]) / STEP) * 3 / 2,
            n => i64::from(n),
        });
        goods[p][Good::Distance as usize] = far.min().unwrap_or(0);
    }
    let mut out = Report {
        reach: reach(plan).into(),
        lands: plan.starts.iter().map(|&s| lands[s]).collect(),
        goods,
        difference: 0,
    };
    out.difference = Good::ALL.into_iter().filter(|g| g.is_repaired()).filter_map(|g| out.difference_of(g)).max().unwrap_or(0);
    out
}

/// Limits for what a home may have: (least, most).
fn limits(sum: i64, homes: usize, limit: i32) -> (i64, i64) {
    let n = homes.max(1) as i64;
    let mean = (sum + n / 2) / n;
    // both together stay below the limit
    let play = i64::from(limit) * 2 / 5;
    (mean - mean * play / 100, mean + mean * play / 100)
}

/// Gives all homes the same room by moving coasts and borders of grounds.
pub fn balance_land(plan: &mut Plan, set: &Values, seed: u64) {
    even_land(plan, set, seed, false);
}

/// The same after the rivers of a sketch, which may have cut off a part of a home: only grass and
/// desert change, coasts and rivers stay. With triangles nobody builds on a desert.
pub fn balance_grounds(plan: &mut Plan, set: &Values, seed: u64) {
    if plan.guide.is_some() && plan.has_triangles() {
        even_land(plan, set, seed, true);
    }
}

fn even_land(plan: &mut Plan, set: &Values, seed: u64, only_grounds: bool) {
    if set.word("balance") != "repair" || plan.sites.len() < 2 || !plan.area.is_empty() {
        return;
    }
    // stricter than asked for: rivers and harbours still take some
    let limit = set.n("fairness") * 4 / 5;
    let area = set.n("start_area") * STEP;
    let strait = plan.rules.strait * STEP;
    let apart = |plan: &Plan| {
        let (lands, _) = plan.lands();
        let hills = plan.hill.iter().flat_map(|h| &h.centres);
        plan.sites.iter().chain(hills).map(|&s| lands[s]).collect::<Vec<_>>()
    };
    let wobble = plan.noise(seed, "coasts", if plan.has_triangles() { 9 } else { 30 }, 3);
    let least_edge = if plan.has_triangles() { 4 } else { 10 };
    let homes: Vec<usize> = plan.spots.iter().filter(|s| s.0 == Spot::Mountain).map(|s| s.1).collect();
    let to_home = plan.near(&homes, plan.rules.home_mountain + 3);
    let r = plan.rules.home_mountain * STEP;
    // the fairest coasts so far, and for how many rounds they stayed that
    let mut best = (i32::MAX, plan.class.clone());
    let mut stuck = 0;
    for round in 0..12 {
        let owner = owners(plan);
        let from_sea = plan.from_water(20);
        // the first steps from the water become a beach later
        let beach = if plan.has_triangles() { 0 } else { 3 };
        let land = |i: usize| plan.is_building_land(i) && from_sea[i] > beach;
        let mut have = vec![0i64; plan.sites.len()];
        // everybody keeps some water to fish in
        let mut wet = vec![if plan.has_triangles() { -40i64 } else { -350 }; plan.sites.len()];
        for (i, &o) in owner.iter().enumerate() {
            if let (Class::Sea, Some(o)) = (plan.class[i], o) {
                wet[o as usize] += 1;
            }
            if let (true, Some(o)) = (land(i), o) {
                have[o as usize] += 1;
            }
        }
        let Some(now) = difference(have.iter().copied()) else { return };
        stuck = if now < best.0 { 0 } else { stuck + 1 };
        if now < best.0 {
            best = (now, plan.class.clone());
        }
        if now < limit * 9 / 10 || stuck == 3 {
            break;
        }
        let (low, mut high) = limits(have.iter().sum(), have.len(), limit);
        if stuck > 0 || round > 4 {
            // somebody has no room to grow: the others give more away
            let least = have.iter().copied().min().unwrap_or(0);
            high = high.min(least * 100 / i64::from(100 - limit * 9 / 10));
        }
        // a painted coast stays about where it is
        let eager = round > 4 || stuck > 0;
        let may_sink = |plan: &Plan, i: usize| plan.guide.as_ref().is_none_or(|g| g.may_sink(i, eager));
        let may_rise = |plan: &Plan, i: usize| plan.guide.as_ref().is_none_or(|g| g.may_rise(i, eager));
        let is_wanted = |plan: &Plan, i: usize, what: fn(Paint) -> bool| plan.guide.as_ref().is_some_and(|g| what(g.tag[i]));
        let before = plan.class.clone();
        let connected = apart(plan);
        let shores = nearest_shore(plan);
        let from_land = plan.from_land(20);
        let deep = plan.space.depth(20, |i| plan.class[i].is_high());
        // Steps from the water over land that counts for a home. Behind a coast out of reach
        // nothing sinks: that would leave a strip of land with a long inlet behind it.
        let from_own_sea = plan.guide.as_ref().map(|_| {
            let sea = (0..plan.len()).filter(|&i| plan.class[i] == Class::Sea);
            plan.space.steps(sea, 13, |i| plan.class[i] != Class::Sea && owner[i].is_some())
        });
        // Water that cannot rise stops what is behind it as well: new land there would be a long
        // bank with a canal between it and the coast.
        let over_water = plan.guide.as_ref().map(|_| {
            let land = (0..plan.len()).filter(|&i| plan.class[i] != Class::Sea);
            plan.space.steps(land, 16, |i| plan.class[i] == Class::Sea && may_rise(plan, i))
        });
        // by home: what can become land, what can become sea, best first
        let mut more: Vec<Vec<(i32, u32)>> = vec![Vec::new(); plan.sites.len()];
        let mut less = more.clone();
        for i in 0..plan.len() {
            let Some(o) = owner[i].map(usize::from) else {
                // snow and swamps belong to nobody on foot
                let o = plan.nearest[i] as usize;
                let near = plan.first_distance[i] < i32::from(reach(plan)) * STEP;
                let is_swamp = plan.class[i] == Class::Swamp && !plan.is_on_hill(i) && !is_wanted(plan, i, |p| p == Paint::Swamp);
                if near && is_swamp && plan.space.is_first(plan.sites[o]) {
                    more[o].push((60, i as u32));
                }
                continue;
            };
            if !plan.space.is_first(plan.sites[o]) {
                continue;
            }
            let chance = wobble[i] / 12;
            match plan.class[i] {
                Class::Sea => {
                    let close = i32::from(plan.apart[i]) * 2 * STEP < strait * 5 / 4;
                    let shore = i32::from(from_land[i]);
                    let behind = over_water.as_ref().is_some_and(|s| s[i] > from_land[i] + 1);
                    let edge = match &plan.guide {
                        // new land up to one line along the edge would be a straight coast
                        Some(_) => (wobble[i] + 500).max(0) / if plan.has_triangles() { 150 } else { 30 },
                        None => (wobble[i] / 40).max(0),
                    };
                    let edge = plan.space.from_edge(i) <= least_edge + edge;
                    let middle = plan.middle.as_ref().is_some_and(|(c, r)| {
                        c.iter().any(|&c| plan.space.distance(c, i) < r * STEP + strait)
                    });
                    // never on to somebody else's land
                    let own = shores[plan.sites[o]];
                    let own = shores[i] == own && plan.space.neighbours(i).all(|j| shores[j] == own);
                    if !only_grounds && own && !edge && !middle && shore <= 14 && !close && !behind && may_rise(plan, i) {
                        more[o].push((shore * 10 + chance, i as u32));
                    }
                }
                Class::Desert | Class::Mud if !plan.is_building_land(i) && !is_wanted(plan, i, |p| p == Paint::Desert) => {
                    more[o].push((70 + chance, i as u32));
                }
                Class::Mountain if !only_grounds && to_home[i] > r && !is_wanted(plan, i, Paint::is_high) => {
                    more[o].push((110 + i32::from(deep[i]) * 8 + chance, i as u32));
                }
                // rock cannot stand at the water: some ground stays around it
                Class::Grass
                    if !only_grounds
                        && plan.first_distance[i] > area * 21 / 20
                        && !plan.harbour[i]
                        && to_home[i] > r + 2 * STEP
                        && may_sink(plan, i)
                        && from_own_sea.as_ref().is_none_or(|s| s[i] != FAR || from_sea[i] > 13) =>
                {
                    let shore = i32::from(from_sea[i]);
                    // away from the coast lakes would have to be dug
                    let worth = if shore <= 12 { shore * 10 } else { 300 - plan.first_distance[i] / STEP / 2 };
                    less[o].push((worth + chance, i as u32));
                }
                // a painted coast stays: with triangles a desert takes the room as well
                Class::Grass
                    if (eager || only_grounds)
                        && plan.has_triangles()
                        && plan.guide.as_ref().is_some_and(|g| g.is_plain(i) && (only_grounds || !g.may_sink(i, eager)))
                        && plan.first_distance[i] > area * 5 / 4
                        && i32::from(from_sea[i]) > 3
                        && !plan.harbour[i]
                        && to_home[i] > r + 3 * STEP =>
                {
                    less[o].push((1000 - wobble[i], i as u32));
                }
                _ => {}
            }
        }
        // a little less than needed: the next round sees what became of it
        for (o, &n) in have.iter().enumerate() {
            let (list, wanted, class) = if n < low {
                (&mut more[o], low - n, Class::Grass)
            } else if n > high {
                (&mut less[o], n - high, Class::Sea)
            } else {
                continue;
            };
            list.sort_unstable();
            let mut wet = wet[o].max(0);
            list.retain(|&(_, i)| {
                let is_wet = plan.class[i as usize] == Class::Sea;
                wet -= is_wet as i64;
                !is_wet || wet >= 0
            });
            for &(_, i) in list.iter().take(wanted as usize) {
                let i = i as usize;
                let stays = class == Class::Sea && (only_grounds || !may_sink(plan, i));
                plan.put(i, if stays { Class::Desert } else { class });
            }
        }
        if only_grounds {
            plan.separate();
        } else {
            tidy_coasts(plan);
        }
        // Nobody may lose their way to the others, or get a new one.
        let same = |a: &[u32], b: &[u32]| (0..a.len()).all(|i| (0..i).all(|j| (a[i] == a[j]) == (b[i] == b[j])));
        if !same(&connected, &apart(plan)) {
            // only what was added cannot cut anything off
            for i in 0..plan.len() {
                if before[i] != Class::Sea && plan.class[i] == Class::Sea || round % 2 == 1 {
                    plan.class[i] = before[i];
                }
            }
            if !same(&connected, &apart(plan)) {
                plan.class = before;
                break;
            }
        }
    }
    plan.class = best.1;
}

/// How much wider or narrower than usual the beach of each home has to be so
/// that all have the same room after rivers and harbours took some. `shore`:
/// steps to the water; `width`: that of the beach at a point, if it is so much
/// wider than usual.
pub fn even_beaches(plan: &Plan, set: &Values, shore: &[u16], width: impl Fn(usize, i32) -> u16) -> (Vec<Option<u8>>, Vec<i32>) {
    let owner = owners(plan);
    let mut by = vec![0; plan.sites.len()];
    if set.word("balance") != "repair" || plan.sites.len() < 2 || !plan.area.is_empty() {
        return (owner, by);
    }
    // by home: the land nothing is taken from, and the points a beach can take
    let mut sure = vec![0i64; plan.sites.len()];
    let mut coast: Vec<Vec<u32>> = vec![Vec::new(); plan.sites.len()];
    for (i, o) in owner.iter().enumerate() {
        let Some(o) = o.map(usize::from).filter(|_| plan.is_building_land(i)) else { continue };
        if plan.class[i] == Class::Grass && shore[i] <= width(i, 10_000) { coast[o].push(i as u32) } else { sure[o] += 1 }
    }
    let have = |o: usize, by: i32| {
        sure[o] + coast[o].iter().filter(|&&i| shore[i as usize] > width(i as usize, by)).count() as i64
    };
    let homes = 0..plan.sites.len();
    let usual: i64 = homes.clone().map(|o| have(o, 0)).sum::<i64>() / plan.sites.len() as i64;
    let (most, least) = (1200, -1200);
    // what everybody can have
    let goal = usual.min(homes.clone().map(|o| have(o, least)).min().unwrap_or(0));
    for o in homes {
        if (have(o, 0) - goal).abs() * 100 <= goal * 2 {
            continue;
        }
        let (mut low, mut high) = (least, most);
        while high - low > 20 {
            let middle = (low + high) / 2;
            if have(o, middle) > goal { low = middle } else { high = middle }
        }
        by[o] = low;
    }
    (owner, by)
}

/// By point the number of the land that is nearest.
fn nearest_shore(plan: &Plan) -> Vec<u32> {
    let (mut out, _) = plan.space.connected(|i| plan.is_land(i), |_, _| true);
    let mut list: Vec<u32> = (0..plan.len()).filter(|&i| out[i] != 0).map(|i| i as u32).collect();
    let mut at = 0;
    while let Some(&i) = list.get(at) {
        at += 1;
        for j in plan.space.neighbours(i as usize) {
            if out[j] == 0 {
                out[j] = out[i as usize];
                list.push(j as u32);
            }
        }
    }
    out
}

/// No single points of land or water at coasts.
fn tidy_coasts(plan: &mut Plan) {
    let mut dry: Vec<bool> = (0..plan.len()).map(|i| plan.is_land(i)).collect();
    plan.smooth(&mut dry, 1);
    plan.drop_small(&mut dry, plan.rules.least_land / 2);
    let mut wet: Vec<bool> = dry.iter().map(|d| !d).collect();
    plan.drop_small(&mut wet, plan.rules.least_lake);
    for i in 0..plan.len() {
        let edge = plan.space.is_at_edge(i);
        match (plan.is_land(i), !wet[i] && !edge) {
            (false, true) => plan.class[i] = Class::Grass,
            (true, false) if plan.class[i] == Class::Grass => plan.class[i] = Class::Sea,
            _ => {}
        }
    }
    plan.separate();
}

/// Adds and takes away trees, stones, fish and ores until all homes have the
/// same.
pub fn balance_goods(plan: &mut Plan, set: &Values, seed: u64) {
    if set.word("balance") != "repair" || plan.sites.len() < 2 || !plan.area.is_empty() {
        return;
    }
    let limit = set.n("fairness");
    let owner = owners(plan);
    let firsts: Vec<usize> = (0..plan.sites.len()).filter(|&o| plan.space.is_first(plan.sites[o])).collect();
    // By home: the points, in an order by chance that is the same for images.
    let mut cells: Vec<Vec<u32>> = vec![Vec::new(); plan.sites.len()];
    let order = hash(seed, "order");
    for (i, o) in owner.iter().enumerate() {
        if let Some(o) = o {
            cells[*o as usize].push(i as u32);
        }
    }
    for &o in &firsts {
        cells[o].sort_by_cached_key(|&i| (at(order, i as usize), i));
    }

    for (good, kind) in [(Good::Trees, ObjectKind::Tree), (Good::Stones, ObjectKind::Stone)] {
        let have: Vec<i64> = count(plan, &owner).iter().map(|g| g[good as usize]).collect();
        let (low, high) = limits(have.iter().sum(), have.len(), limit);
        for &o in &firsts {
            if have[o] > high {
                take_objects(plan, &cells[o], kind, have[o] - high);
            } else if have[o] < low {
                add_objects(plan, &cells[o], kind, low - have[o], hash(seed, good.name()));
            }
        }
    }

    let ground = plan.ore_ground();
    let mut list = vec![(Resource::Fish, "fish")];
    list.extend(ores_of(plan.game()));
    // Twice: an ore can take the place of another. What cannot be raised in a
    // home limits the others in the last round.
    for round in 0..3 {
        for &(ore, id) in &list {
            let mut have = vec![0i64; plan.sites.len()];
            for (i, o) in owner.iter().enumerate() {
                if let (Some(o), Some((r, n))) = (o, plan.ore(i)) {
                    have[*o as usize] += if r == ore { i64::from(n) } else { 0 };
                }
            }
            if set.n(id) == 0 {
                continue;
            }
            // small islands have little rock, but nobody goes without
            let some = i64::from(plan.rules.usual) * if ore == Resource::Fish { 8 } else { 1 };
            let sum = have.iter().sum::<i64>().max(some * have.len() as i64);
            let (low, mut high) = limits(sum, have.len(), limit);
            let least = have.iter().copied().min().unwrap_or(0);
            if round == 2 && least > 0 {
                high = high.min(least * 100 / i64::from(100 - limit * 9 / 10));
            }
            for &o in &firsts {
                let there: Vec<usize> =
                    cells[o].iter().map(|&i| i as usize).filter(|&i| plan.ore(i).is_some_and(|r| r.0 == ore)).collect();
                if have[o] > high {
                    lower(plan, &there, ore, have[o] - high);
                } else if have[o] < low {
                    let left = raise(plan, &there, ore, low - have[o]);
                    if left > 0 {
                        spread(plan, &cells[o], &ground, ore, left);
                    }
                }
            }
        }
    }
}

fn take_objects(plan: &mut Plan, cells: &[u32], kind: ObjectKind, mut n: i64) {
    for &i in cells {
        if n <= 0 {
            break;
        }
        if plan.kind(i as usize) == Some(kind) {
            for j in plan.space.orbit(i as usize) {
                plan.object[j] = 0;
            }
            n -= 1;
        }
    }
}

/// Puts trees next to trees and stones next to stones, or where the first
/// ones should have been.
fn add_objects(plan: &mut Plan, cells: &[u32], kind: ObjectKind, mut n: i64, seed: u64) {
    let (gap, spot, mix) = match kind {
        ObjectKind::Tree => (plan.rules.tree_gap, Spot::Wood, trees(plan.game(), crate::game::Wood::Broad)),
        _ => (plan.rules.stone_gap, Spot::Stones, stones_of(plan.game(), plan.landscape)),
    };
    let spots: Vec<usize> = plan.spots.iter().filter(|s| s.0 == spot).map(|s| s.1).collect();
    let sites = plan.sites.clone();
    let near_start = |plan: &Plan, i: usize| {
        sites.iter().any(|&s| plan.space.grid.distance(s, i) <= plan.rules.clear)
    };
    let shore = plan.from_water(3);
    for wide in [3, 8, 24, 200] {
        let near = plan.space.far(wide, |i| plan.kind(i) == Some(kind) || spots.contains(&i));
        for &i in cells {
            if n <= 0 {
                return;
            }
            let i = i as usize;
            let grass = matches!(plan.class[i], Class::Grass | Class::Dry) && shore[i] >= 2;
            // not every free point: woods have gaps, also those made later
            if near[i] == FAR || !grass || plan.object[i] != 0 && plan.object_blocks(i) || near_start(plan, i) {
                continue;
            }
            if plan.has_triangles() && at(seed ^ 5, i) % 100 >= 55 && wide < 100 {
                continue;
            }
            let group = plan.space.orbit(i);
            let blocked = |j: usize, r: i32| {
                plan.space.around(j, r).into_iter().any(|k| plan.object[k] != 0 && plan.object_blocks(k) || plan.harbour[k])
            };
            let r = gap.max(plan.rules.tree_gap) - 1;
            let close = group.iter().any(|&a| a != i && plan.space.grid.distance(a, i) < gap);
            if blocked(i, r) || close {
                continue;
            }
            let name = crate::game::pick(mix, at(seed, i));
            let name = plan.name(&name);
            for j in group {
                plan.object[j] = name;
            }
            n -= 1;
        }
    }
}

fn set_ore(plan: &mut Plan, i: usize, ore: Resource, amount: i32) {
    let value = if amount > 0 { ore.value(amount as u8) } else { 0 };
    for j in plan.space.orbit(i) {
        plan.resource[j] = value;
    }
}

/// Takes one away here and there until enough is gone.
fn lower(plan: &mut Plan, there: &[usize], ore: Resource, mut n: i64) {
    while n > 0 {
        let before = n;
        for &i in there {
            let amount = plan.ore(i).map_or(0, |o| i32::from(o.1));
            if n > 0 && amount > 1 {
                set_ore(plan, i, ore, amount - 1);
                n -= 1;
            }
        }
        if n == before {
            // one at every place and still too much
            for &i in there {
                if n > 0 && plan.ore(i).is_some() {
                    set_ore(plan, i, ore, 0);
                    n -= 1;
                }
            }
            return;
        }
    }
}

/// Adds one here and there; returns what did not fit.
fn raise(plan: &mut Plan, there: &[usize], ore: Resource, mut n: i64) -> i64 {
    let most = plan.rules.most.min(plan.rules.usual * 7 / 4);
    while n > 0 {
        let before = n;
        for &i in there {
            let amount = plan.ore(i).map_or(0, |o| i32::from(o.1));
            if n > 0 && amount > 0 && amount < most {
                set_ore(plan, i, ore, amount + 1);
                n -= 1;
            }
        }
        if n == before {
            break;
        }
    }
    n
}

/// Puts a resource where there was none yet: empty rock, or water farther
/// from the shore; then in the place of ores there are more of.
fn spread(plan: &mut Plan, cells: &[u32], ground: &[bool], ore: Resource, mut n: i64) {
    let usual = plan.rules.usual;
    let fish = ore == Resource::Fish;
    let far = plan.from_land(plan.rules.fish.1 as u16 * 2);
    let mut counts = [0i64; Good::ALL.len()];
    for (good, n) in cells.iter().filter_map(|&i| plan.ore(i as usize)).filter_map(|(r, n)| Some((Good::of(r)?, n))) {
        counts[good as usize] += i64::from(n);
    }
    let own = Good::of(ore).map_or(0, |g| g as usize);
    for replace in [false, true] {
        for &i in cells {
            if n <= 0 {
                return;
            }
            let i = i as usize;
            let fits = if fish {
                plan.class[i] == Class::Sea && i32::from(far[i]) <= plan.rules.fish.1 * 3 / 2 && plan.space.from_edge(i) > 3
            } else {
                ground[i]
            };
            if !fits {
                continue;
            }
            // another ore only gives way while the home has much more of it
            let amount = (n.min(i64::from(usual)) as i32).max(1);
            let free = match plan.ore(i).and_then(|(r, n)| Some((Good::of(r)? as usize, i64::from(n)))) {
                None => true,
                Some((other, there)) => {
                    let gives = replace && !fish && other != own && counts[other] - there >= counts[own] + i64::from(amount);
                    if gives {
                        counts[other] -= there;
                    }
                    gives
                }
            };
            if free {
                set_ore(plan, i, ore, amount);
                counts[own] += i64::from(amount);
                n -= i64::from(amount);
            }
        }
    }
}
