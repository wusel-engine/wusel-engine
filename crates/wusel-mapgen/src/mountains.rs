// Copyright (c) 2026 Marian (meue)
// Copyright (c) 2026 rxhan
// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
// Ported from monogameSettlers (https://github.com/meue/monogameSettlers), commit 95df2da3d0d2
// Ported from rttr-map-generator (https://github.com/rxhan/rttr-map-generator), commit 913a9ac60e84
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Mountains, other grounds, rivers and heights.
//!
//! From monogameSettlers: a mountain, a wood and stones in reach of every
//! start. From rttr-map-generator: rivers as cheapest ways to the sea over
//! rough ground, fords. From s25client: heights of mountains that grow with
//! the distance to their foot.

use crate::hill;
use crate::land::mountain_share;
use crate::num::{Random, at, hash, ranks};
use crate::plan::{Class, Plan, Spot};
use crate::recipe::Values;
use crate::sketch::Paint;
use crate::space::{FAR, STEP};
use crate::starts::{Between, between};

/// Percent of the radius of a mountain at a start that is rock in any case.
const HOME_CORE: i32 = 55;

/// Finds places for what every start should have near it, each in another
/// direction. Images of a start get the images of its places.
fn home_spots(plan: &mut Plan, set: &Values, seed: u64) {
    let rules = plan.rules;
    let area = set.n("start_area");
    let small = plan.has_triangles();
    let shore = plan.from_water(40);
    let mut random = Random::new(hash(seed, "home"));
    // so far away, so large
    let r = rules.home_mountain;
    let reach = i32::from(crate::nature::reach(plan));
    let kinds = [
        (Spot::Mountain, area + r * 3 / 5, r),
        (Spot::Wood, area * 9 / 10, if small { 4 } else { 9 }),
        (Spot::Stones, area * 4 / 5, if small { 2 } else { 6 }),
    ];
    let (lands, _) = plan.lands();
    let sites = plan.sites.clone();
    let copies = !plan.same.near.is_empty();
    // water that may become land: not at the edge, nor between two lands
    let can_rise = |plan: &Plan, j: usize| {
        plan.class[j] == Class::Sea
            && !plan.space.is_at_edge(j)
            && i32::from(plan.apart[j]) * 2 > rules.strait
            && plan.may(j)
            && plan.guide.as_ref().is_none_or(|g| g.may_rise(j, false))
    };
    let solid = rules.home_mountain * HOME_CORE / 100 + if small { 1 } else { 2 };
    let first_angle = random.between(0, 1023);
    let mut taken: Vec<(usize, i32)> = Vec::new();
    for (n, &site) in sites.iter().enumerate() {
        if !plan.space.is_first(site) {
            continue;
        }
        let turn = if copies { first_angle } else { random.between(0, 1023) };
        for (k, &(spot, away, r)) in kinds.iter().enumerate() {
            let least = rules.clear + r * HOME_CORE / 100 + 1;
            let mut best: Option<(i32, usize)> = None;
            for t in 0..64 {
                let angle = turn + t * 16 + 341 * k as i32;
                // as far away as wanted, farther, or, on a small island, nearer
                for more in [0, 1, 2, -1, -2, -3] {
                    let d = (away + more * r / 2).max(least) * 256;
                    let (x, y) = (crate::num::cos(angle) * (d / 16) / 64, crate::num::sin(angle) * (d / 16) / 64);
                    let Some(i) = plan.space.go(site, x, y) else { continue };
                    // over the water it would be of no use
                    if lands[i] != lands[site] || plan.nearest[i] as usize != n && plan.space.first(plan.sites[plan.nearest[i] as usize]) != site {
                        continue;
                    }
                    let room = i32::from(shore[i]).min(r + 4) * 24;
                    // not in the way of what is there, not on the border
                    let others = taken.iter().map(|&(o, or)| plan.space.distance(o, i) / STEP - or - r).min().unwrap_or(99);
                    let border = (plan.second_distance[i] - plan.first_distance[i]) / STEP;
                    // farther away it would not belong to the home
                    let far = (d / 256 + r / 2 - reach).max(0);
                    let mut worth = room + others.clamp(-r, 4) * 24 + border.min(r * 2) * 4;
                    worth -= more.abs() * 8 + t.min(64 - t) * 2 + far * 40;
                    if let Some(g) = &plan.guide {
                        // where it is painted, and not on something else
                        worth += match (spot, g.tag[i]) {
                            (Spot::Mountain, p) if p.is_high() => 260,
                            (Spot::Wood, Paint::Forest) | (Spot::Stones, Paint::Stones) => 120,
                            (_, Paint::Chance | Paint::Land) if g.is_plain(i) => 0,
                            (Spot::Mountain, _) => -260,
                            _ => -90,
                        };
                    }
                    if spot == Spot::Mountain && best.is_none_or(|b| worth > b.0) {
                        // it needs ground under it, or water that can become ground
                        let core = plan.space.around(i, solid);
                        let bad = core.iter().filter(|&&j| plan.class[j] != Class::Grass && !can_rise(plan, j)).count();
                        worth -= (bad * 900 / core.len().max(1)) as i32;
                    }
                    if best.is_none_or(|b| worth > b.0) {
                        best = Some((worth, i));
                    }
                }
            }
            if let Some((_, i)) = best {
                if spot == Spot::Mountain {
                    // solid ground under it, also on a small island
                    for j in plan.space.around(i, solid) {
                        if can_rise(plan, j) {
                            plan.put(j, Class::Grass);
                        }
                    }
                }
                for j in plan.space.orbit(i) {
                    taken.push((j, r));
                    plan.spots.push((spot, j));
                }
            }
        }
    }
}

pub fn mountains(plan: &mut Plan, set: &Values, seed: u64) {
    plan.spots.clear();
    if set.is("start_kit") && !plan.sites.is_empty() {
        home_spots(plan, set, seed);
    }
    let n = plan.len();
    let rules = plan.rules;
    let small = plan.has_triangles();
    let size = set.n("mountain_size");
    let width = (rules.mountain_width * (40 + size * 6 / 5) / 100).max(5);
    let blobs = plan.noise(seed, "mountains", width, if small { 3 } else { 6 });
    let lines = plan.noise(seed, "ridges", width * 3 / 2, if small { 3 } else { 6 });
    let chains = match plan.style.as_str() {
        "valleys" => 85,
        "pangaea" => set.n("ridges").max(70),
        _ => set.n("ridges"),
    };
    let feet = plan.noise(seed, "feet", rules.home_mountain * 3 / 2, 2);
    let shore = plan.from_water(12);
    let beach = if small { 2 } else { 4 };
    let area = set.n("start_area") * STEP;
    let homes: Vec<usize> = plan.spots.iter().filter(|s| s.0 == Spot::Mountain).map(|s| s.1).collect();
    let kept: Vec<usize> = plan.spots.iter().filter(|s| s.0 != Spot::Mountain).map(|s| s.1).collect();
    let r = rules.home_mountain * STEP;
    let walls = set.word("frontier") == "mountains";
    let edge = set.word("border") == "mountains";
    let rocky = matches!(set.word("middle"), "mountain" | "gold");
    let keep = if small { 5 } else { 11 };
    let to_home = plan.near(&homes, rules.home_mountain * 2);
    let to_kept = plan.near(&kept, keep);
    let to_middle = plan.middle.as_ref().map_or_else(Vec::new, |(c, r)| plan.near(c, *r));

    // mountains in any case (1), walls nobody can cross (2), never (-1)
    let mut fixed = vec![0i8; n];
    let mut want = vec![i32::MIN; n];
    for i in 0..n {
        if plan.class[i] != Class::Grass || !plan.may(i) {
            fixed[i] = -1;
            continue;
        }
        let d = plan.first_distance[i];
        let near = to_home[i];
        let wild = feet[i] / 11;
        // what somebody has painted may come nearer to a home than chance puts it
        let painted = plan.guide.as_ref().is_some_and(|g| g.tag[i].is_high() && !g.is_low(i)) && d > (plan.rules.clear + 2) * STEP && d > area / 2;
        if plan.is_on_hill(i) {
            // it gets its own
            fixed[i] = -1;
        } else if edge && plan.space.from_border(i) < 5 {
            fixed[i] = 2;
        } else if d < area * 9 / 10 && !painted {
            fixed[i] = -1;
        } else if walls && plan.sites.len() > 1 {
            match between(plan, set, i, if small { 4 } else { 10 }, feet[i] * 3 / 2) {
                Between::Wall => fixed[i] = 2,
                Between::Pass => fixed[i] = -1,
                Between::Nothing => {}
            }
        }
        if near * 100 < r * HOME_CORE && d > plan.rules.clear * STEP {
            fixed[i] = 1;
        } else if fixed[i] == 0 && i32::from(shore[i]) < beach {
            fixed[i] = -1;
        }
        if fixed[i] == 0 && near * 100 < r * (100 + wild.clamp(-32, 45)) {
            fixed[i] = 1;
        }
        if let (Some(g), 0) = (&plan.guide, fixed[i]) {
            if g.is_low(i) {
                fixed[i] = -1;
            } else if painted {
                fixed[i] = 1;
            }
        }
        if let (true, Some((_, m)), true) = (rocky, &plan.middle, fixed[i] <= 0) {
            let d = to_middle[i] / STEP;
            if d * 100 < m * (75 + wild.clamp(-15, 15)) && i32::from(shore[i]) >= beach {
                fixed[i] = 1;
            }
        }
        if fixed[i] != 0 {
            continue;
        }
        let ridge = 700 - lines[i].abs() * 4;
        let mut w = (blobs[i] * (100 - chains) + ridge * chains) / 100;
        // woods and stones of the starts keep their place
        let free = to_kept[i] / STEP;
        w -= (keep - free).max(0) * 120;
        w -= ((area * 3 / 2 - d).max(0) / STEP) * if small { 90 } else { 30 };
        w += (r * 2 - near).max(0) / STEP * 400 / (rules.home_mountain * 2);
        w -= (beach * 2 - i32::from(shore[i])).max(0) * 60;
        want[i] = w;
    }
    plan.space.even(&mut fixed);
    plan.space.even(&mut want);
    let land = plan.class.iter().filter(|&&c| c != Class::Sea).count() as i64;
    let have = fixed.iter().filter(|&&f| f > 0).count() as i64;
    let open = want.iter().zip(&fixed).filter(|(w, f)| **w != i32::MIN && **f == 0).count() as i64;
    let share = (i64::from(mountain_share(plan, set)) * land - have * 10_000) / open.max(1);
    // who paints some mountains has not forgotten the others
    let share = if plan.guide.as_ref().is_some_and(|g| g.has_high()) { share / 4 } else { share };
    let limit = 10_000 - share.clamp(0, 9000) as i32;
    let rank = ranks(&want);
    let mut high: Vec<bool> = (0..n).map(|i| fixed[i] > 0 || fixed[i] == 0 && rank[i] > limit).collect();
    plan.smooth(&mut high, 2);
    for i in 0..n {
        high[i] = (high[i] || fixed[i] > 0) && fixed[i] >= 0;
    }
    plan.drop_small(&mut high, if plan.guide.is_some() { rules.least_mountain / 3 } else { rules.least_mountain });
    for i in 0..n {
        // however little it is, a start keeps its rock
        high[i] |= fixed[i] > 0 && to_home[i] * 100 < r * HOME_CORE;
    }
    // no small meadows in the mountains nobody can use
    let mut low: Vec<bool> = high.iter().zip(&plan.class).map(|(h, c)| !h && *c != Class::Sea).collect();
    plan.drop_small(&mut low, rules.least_mountain / 3);
    for i in 0..n {
        if plan.may(i) && plan.class[i] == Class::Grass && (high[i] || !low[i]) {
            plan.class[i] = Class::Mountain;
        }
    }
    tops(plan, set, seed, &fixed);
    hill::build(plan, seed);
    plan.separate();
    plan.space.even(&mut plan.class);
}

/// Snow and lava.
fn tops(plan: &mut Plan, set: &Values, seed: u64, fixed: &[i8]) {
    let small = plan.has_triangles();
    let depth = plan.space.depth(40, |i| plan.class[i].is_high());
    let least = if small { 3 } else { 5 };
    let noise = plan.noise_at(seed, "tops", plan.rules.mountain_width / 2, 3, |i| depth[i] > 0);
    let north = if set.word("theme") == "north" { 3 } else { 2 };
    let snow = if set.word("theme") == "south" { set.n("snow") / 3 } else { set.n("snow") * north / 2 };
    let homes: Vec<usize> = plan.spots.iter().filter(|s| s.0 == Spot::Mountain).map(|s| s.1).collect();
    let home = plan.rules.home_mountain * STEP;
    let to_home = plan.near(&homes, plan.rules.home_mountain);
    let field: Vec<i32> = (0..plan.len())
        .map(|i| {
            let near = to_home[i] < home;
            // the mountains of the starts are for mines
            if plan.may(i) && plan.class[i] == Class::Mountain && i32::from(depth[i]) > least && !near {
                i32::from(depth[i]) * if small { 150 } else { 60 } + noise[i]
            } else {
                i32::MIN
            }
        })
        .collect();
    let rock = depth.iter().filter(|&&d| d > 0).count() as i64;
    let open = field.iter().filter(|&&f| f != i32::MIN).count().max(1) as i64;
    let rank = ranks(&field);
    let part = |share: i64| 10_000 - (share * rock * 10 / open).min(10_000) as i32;
    // in thousandths of all mountains
    let (white, red) = (part(i64::from(snow) * 3 / 2), part(i64::from(set.n("lava")) * 3));
    let lava = plan.noise_at(seed, "lava", plan.rules.mountain_width, 4, |i| field[i] != i32::MIN);
    let lava = ranks(&(0..plan.len()).map(|i| if field[i] == i32::MIN { i32::MIN } else { lava[i] }).collect::<Vec<_>>());
    for i in 0..plan.len() {
        let painted = plan.guide.as_ref().is_some_and(|g| g.tag[i] == Paint::Snow) && plan.class[i] == Class::Mountain;
        if (fixed[i] == 2 || painted) && i32::from(depth[i]) > least - 1 {
            plan.class[i] = Class::Snow;
        } else if lava[i] > red {
            plan.class[i] = Class::Lava;
        } else if rank[i] > white {
            plan.class[i] = Class::Snow;
        }
    }
}

/// Deserts, swamps, mud, dry grass.
pub fn grounds(plan: &mut Plan, set: &Values, seed: u64) {
    let small = plan.has_triangles();
    let shore = plan.from_water(8);
    let area = set.n("start_area") * STEP;
    let theme = set.word("theme").to_owned();
    let land = plan.class.iter().filter(|&&c| c != Class::Sea).count() as i64;
    let kept: Vec<usize> = plan.spots.iter().filter(|s| s.0 != Spot::Mountain).map(|s| s.1).collect();
    let (few, much) = ((0, 1), (2, 1));
    // of 1000 points of land with the setting at 100; more or less by climate
    let list = [
        ("desert", Class::Desert, if small { 300 } else { 330 }, match theme.as_str() { "south" => much, "north" | "wet" | "winter" => (1, 3), _ => (1, 1) }, 100),
        ("swamp", Class::Swamp, 130, match theme.as_str() { "wet" => much, "south" | "wasteland" => (1, 3), _ => (1, 1) }, 55),
        ("mud", Class::Mud, 130, match theme.as_str() { "wet" => much, _ => (1, 1) }, 50),
        ("dry_grass", Class::Dry, 300, match theme.as_str() { "south" => much, "wet" => few, _ => (1, 1) }, 70),
    ];
    let used = plan.space.depth(if small { 5 } else { 10 }, |i| !kept.contains(&i));
    for (id, class, most, (by, of), width) in list {
        let share = set.n(id) * most / 100 * by / of;
        let paint = match class {
            Class::Desert => Paint::Desert,
            Class::Swamp => Paint::Swamp,
            _ => Paint::Chance,
        };
        let is_painted = paint != Paint::Chance && plan.guide.as_ref().is_some_and(|g| g.has(paint));
        if share == 0 && !is_painted {
            continue;
        }
        let noise = plan.noise(seed, id, plan.rules.ground_width * width / 100, 3);
        let blocked = class == Class::Swamp;
        let beach = if small && blocked { 4 } else { 3 };
        let field: Vec<i32> = (0..plan.len())
            .map(|i| {
                let near = plan.first_distance[i] < area;
                let free = plan.may(i) && plan.class[i] == Class::Grass && i32::from(shore[i]) >= beach;
                let free = free && !plan.is_on_hill(i) && plan.guide.as_ref().is_none_or(|g| g.is_plain(i));
                if free && !near && i32::from(used[i]) >= if small { 5 } else { 10 } { noise[i] } else { i32::MIN }
            })
            .collect();
        let open = field.iter().filter(|&&f| f != i32::MIN).count().max(1) as i64;
        let rank = ranks(&field);
        let share = if is_painted { share / 4 } else { share };
        let limit = 10_000 - (i64::from(share) * land * 10 / open).min(9000) as i32;
        let mut inside: Vec<bool> = rank.iter().map(|&r| r > limit).collect();
        let clear = (plan.rules.clear + 2) * STEP;
        let painted = |plan: &Plan, i: usize| {
            is_painted
                && plan.guide.as_ref().is_some_and(|g| g.tag[i] == paint)
                && plan.class[i] == Class::Grass
                && i32::from(shore[i]) >= beach
                && plan.first_distance[i] > clear
        };
        if is_painted {
            (0..plan.len()).for_each(|i| inside[i] |= painted(plan, i));
        }
        plan.smooth(&mut inside, 2);
        plan.drop_small(&mut inside, plan.rules.least_mountain / 2);
        for i in 0..plan.len() {
            if inside[i] && (field[i] != i32::MIN || painted(plan, i)) {
                plan.class[i] = class;
            }
        }
    }
    plan.separate();
    plan.space.even(&mut plan.class);
}

/// Rivers from the foot of the mountains to the sea.
pub fn rivers(plan: &mut Plan, set: &Values, seed: u64) {
    plan.rivers.clear();
    let small = plan.has_triangles();
    let mut random = Random::new(hash(seed, "sources"));
    let rough = plan.noise(seed, "river beds", if small { 7 } else { 16 }, 2);
    let bends = hash(seed, "bends");
    let area = set.n("start_area");
    // cheapest ways from the water up into the land, by a list for each cost
    let cost = |plan: &Plan, i: usize| -> Option<usize> {
        let near = plan.first_distance[i] / STEP;
        let bed = plan.guide.as_ref().is_some_and(|g| g.bed[i] > 90);
        if bed && near > plan.rules.clear && matches!(plan.class[i], Class::Grass | Class::Dry | Class::Beach) {
            // along the line that is drawn
            return Some(1 + (rough[i] + 500).clamp(0, 1000) as usize / 400);
        }
        match plan.class[i] {
            Class::Grass | Class::Dry | Class::Beach => {}
            Class::Desert | Class::Mud | Class::Swamp if !small => {}
            _ => return None,
        }
        if near < area * 3 / 5 || !plan.may(i) || plan.is_on_hill(i) {
            return None;
        }
        // chance at every point, or there would be long straight pieces
        let bend = crate::num::at(bends, plan.space.first(i)) as usize % 7;
        Some(1 + (rough[i] + 500).clamp(0, 1000) as usize / 60 + bend)
    };
    let mut total = vec![u32::MAX; plan.len()];
    let mut next = vec![u32::MAX; plan.len()];
    let mut lists: Vec<Vec<u32>> = vec![Vec::new(); 32];
    for i in 0..plan.len() {
        if plan.class[i] == Class::Sea {
            total[i] = 0;
            if plan.space.neighbours(i).any(|j| plan.class[j] != Class::Sea) {
                lists[0].push(i as u32);
            }
        }
    }
    let (mut at, mut empty) = (0usize, 0);
    while empty < lists.len() {
        let slot = at % lists.len();
        let list = std::mem::take(&mut lists[slot]);
        empty = if list.is_empty() { empty + 1 } else { 0 };
        for i in list {
            if total[i as usize] != at as u32 {
                continue;
            }
            for j in plan.space.neighbours(i as usize) {
                let Some(c) = cost(plan, j) else { continue };
                let new = at + c;
                if (new as u32) < total[j] {
                    total[j] = new as u32;
                    next[j] = i;
                    lists[new % 32].push(j as u32);
                }
            }
        }
        at += 1;
    }
    // Sources: grass near a mountain, or anywhere far from the sea.
    let foot = plan.space.far(12, |i| plan.class[i].is_high());
    let good = |i: usize| total[i] != u32::MAX && total[i] > 0 && plan.space.is_first(i);
    let away = if small { 2..=3 } else { 3..=5 };
    let mut sources: Vec<u32> =
        (0..plan.len()).filter(|&i| good(i) && away.contains(&foot[i])).map(|i| i as u32).collect();
    if sources.len() < 20 {
        let least = if small { 60 } else { 200 };
        sources = (0..plan.len()).filter(|&i| good(i) && total[i] > least).map(|i| i as u32).collect();
    }
    if sources.is_empty() && plan.guide.as_ref().is_none_or(|g| !g.has(Paint::River)) {
        return;
    }
    let trace = |i: usize| {
        let mut way = vec![i as u32];
        let mut i = i;
        while next[i] != u32::MAX && plan.class[next[i] as usize] != Class::Sea {
            i = next[i] as usize;
            way.push(i as u32);
        }
        way
    };
    let mut ways: Vec<Vec<u32>> = Vec::new();
    let mut taken = vec![false; plan.len()];
    let mark = |taken: &mut Vec<bool>, way: &[u32]| {
        for &i in way {
            for j in plan.space.orbit(i as usize) {
                taken[j] = true;
            }
        }
    };
    let mut amount = set.n("rivers");
    let theme = if set.word("theme") == "wet" { 3 } else { 2 };
    if let Some(g) = plan.guide.as_ref().filter(|g| g.has(Paint::River)) {
        // each painted line from its far end, then what branches off
        amount = 0;
        let mut left: Vec<u32> = (0..plan.len()).filter(|&i| g.bed[i] > 150 && good(i)).map(|i| i as u32).collect();
        left.sort_unstable_by_key(|&i| (std::cmp::Reverse(total[i as usize]), i));
        let mut covered = vec![false; plan.len()];
        let least = (g.step * 2) as usize;
        for i in left {
            if covered[i as usize] {
                continue;
            }
            let way = trace(i as usize);
            let all = way.iter().flat_map(|&i| plan.space.orbit(i as usize));
            let near = plan.space.steps(all, (g.step * 7 / 4) as u16, |_| true);
            covered.iter_mut().zip(near).for_each(|(c, d)| *c |= d != FAR);
            if way.len() >= least {
                mark(&mut taken, &way);
                ways.push(way);
            }
        }
    }
    // a river everybody can reach: the later games take their water there
    if amount > 0 && !small && set.is("start_kit") {
        for &s in &plan.sites {
            if !plan.space.is_first(s) {
                continue;
            }
            let mut best: Option<(i32, Vec<u32>)> = None;
            let near: Vec<u32> = sources.iter().copied().filter(|&i| plan.space.distance(s, i as usize) < area * 3 * STEP).collect();
            for _ in 0..if near.is_empty() { 0 } else { 40 } {
                let way = trace(near[random.below(near.len())] as usize);
                let close = way.iter().map(|&i| plan.space.distance(s, i as usize)).min().unwrap_or(0) / STEP;
                let worth = -(close - area).abs() * 3 - (way.len() as i32 - 40).abs() / 4;
                if way.len() > 8 && best.as_ref().is_none_or(|b| worth > b.0) {
                    best = Some((worth, way));
                }
            }
            if let Some((_, way)) = best {
                mark(&mut taken, &way);
                ways.push(way);
            }
        }
    }
    let land = plan.class.iter().filter(|&&c| c != Class::Sea).count() as i32;
    let one = if small { 900 } else { 11_000 };
    let wanted = land / one * amount * theme / 100 / plan.space.parts() as i32;
    let apart = if small { 7 } else { 24 };
    let mut free: Vec<bool> = plan.space.far(apart, |i| taken[i]).into_iter().map(|d| d == FAR).collect();
    for _ in 0..wanted * 6 {
        if ways.len() as i32 >= wanted.max(1) {
            break;
        }
        let i = sources[random.below(sources.len())] as usize;
        if !free[i] {
            continue;
        }
        let way = trace(i);
        if (way.len() as i32) < if small { 8 } else { 25 } {
            continue;
        }
        mark(&mut taken, &way);
        let all = way.iter().flat_map(|&i| plan.space.orbit(i as usize));
        let near = plan.space.steps(all, apart, |_| true);
        free.iter_mut().zip(near).filter(|(_, d)| *d != FAR).for_each(|(f, _)| *f = false);
        ways.push(way);
    }
    // Settlers II: rivers stop people, so some points stay dry.
    let dry = if small { (26 - set.n("fords") / 5).max(5) as usize } else { usize::MAX };
    // somebody who paints a river wants to see it: half as many, and narrower
    let is_painted = plan.guide.as_ref().is_some_and(|g| g.has(Paint::River));
    for way in &ways {
        for (n, &i) in way.iter().rev().enumerate() {
            let ford = small && if is_painted { (dry..dry + 2).contains(&(n % (2 * dry))) } else { n % dry >= dry - 3 };
            if !ford {
                plan.put(i as usize, Class::River);
            }
        }
    }
    plan.rivers = ways;
    // grass on both banks
    let river: Vec<usize> = (0..plan.len()).filter(|&i| plan.class[i] == Class::River).collect();
    for i in river {
        for j in plan.space.around(i, if small { 1 } else { 2 }) {
            if plan.class[j].is_special() && !plan.class[j].is_high() {
                plan.class[j] = Class::Grass;
            }
        }
    }
    plan.separate();
}

/// Sand between land and water, two to six steps wide, more or less where
/// that makes homes equal.
pub fn beaches(plan: &mut Plan, set: &Values, seed: u64) {
    if plan.has_triangles() {
        return;
    }
    let shore = plan.from_water(12);
    let sand = plan.noise(seed, "sand", 40, 6);
    let width = |i: usize, by: i32| match sand[i] + by {
        n if n <= -400 => 1,
        n if n <= 200 => 2 + (n > -200) as u16 + (n > 0) as u16,
        n => (6 + (n - 200) as u16 / 250).min(9),
    };
    let (home, by) = crate::balance::even_beaches(plan, set, &shore, width);
    for i in 0..plan.len() {
        let wide = width(i, home[i].map_or(0, |o| by[o as usize]));
        let special = plan.space.neighbours(i).any(|j| plan.class[j].is_special());
        if plan.class[i] == Class::Grass && shore[i] <= wide && !special && plan.may(i) {
            plan.class[i] = Class::Beach;
        }
    }
}

pub fn heights(plan: &mut Plan, set: &Values, seed: u64) {
    let rules = plan.rules;
    let small = plan.has_triangles();
    let n = plan.len();
    let area = set.n("start_area") * STEP;
    let (wide, middle, fine) = if small { (26, 10, 3) } else { (110, 34, 9) };
    let hills = plan.noise(seed, "hills", wide, middle);
    let bumps = plan.noise(seed, "bumps", middle, fine);
    let rough = plan.noise(seed, "rocks", if small { 5 } else { 14 }, 2);
    let single = hash(seed, "points");
    let shore = plan.from_water(60);
    let foot = plan.space.depth(60, |i| plan.class[i].is_high());
    let steep = plan.noise(seed, "steepness", rules.mountain_width, 8);
    let much = rules.hill * set.n("hills") / 50;
    let tall = rules.mountain * set.n("mountain_height") / 50;
    let calm = set.n("start_flat");
    let ramp = if small { 5 } else { 16 };
    let levels = plan.style == "plateau";
    let mut h = vec![0i32; n];
    for i in 0..n {
        if plan.class[i] == Class::Sea {
            h[i] = rules.sea;
            continue;
        }
        // hills in 16ths; most land is low, some is high
        let base = (hills[i] + 450).clamp(0, 1400);
        let mut up = if levels {
            // steps with slopes between them
            let (floor, part) = (base * 4 / 1000, base * 4 % 1000);
            (floor * 1000 + ((part - 700).max(0) * 10 / 3)) * much / 1500
        } else {
            base * much * 16 / 1000 * base / 16 / 700
        };
        up = up.max(0) * 16 + bumps[i] * much / if small { 120 } else { 90 } + rough[i] * much / if small { 300 } else { 125 };
        up += ((at(single, i) % 2001) as i32 - 1000) * rules.bumpy / 1000 * set.n("hills").min(75) / 50;
        // flat near the starts and at the coast
        let d = plan.first_distance[i];
        let near = (d - area / 3).clamp(0, area * 5 / 4) * 100 / (area * 5 / 4).max(1);
        up = up * (100 - calm + calm * near / 100) / 100;
        let (usual, hill) = hill::rise(plan, i);
        up = up * usual / 100 + hill;
        let coast = i32::from(shore[i]).min(ramp);
        up = up * coast / ramp;
        let mut high = rules.shore * 16 + up + coast * if small { 0 } else { 6 };
        let f = i32::from(foot[i]);
        if f > 0 {
            // half of the way up within the first steps
            let full = if small { 6 } else { 24 };
            let part = (f * 1000 / full).min(1000);
            let rise = part * (2000 - part) / 1000;
            let wild = 1000 + steep[i] / 3 + rough[i] / 4;
            high += tall * 16 * rise / 1000 * wild.clamp(500, 1500) / 1000;
        }
        h[i] = high / 16;
    }
    plan.space.even(&mut h);
    for v in &mut h {
        *v = (*v).clamp(0, rules.top);
    }
    // rivers only run down
    for way in &plan.rivers {
        let mut last = rules.shore;
        for &i in way.iter().rev() {
            let i = i as usize;
            last = h[i].clamp(last, last + 1);
            for j in plan.space.orbit(i) {
                h[j] = last;
            }
        }
    }
    let beds: Vec<usize> = plan.rivers.iter().flatten().flat_map(|&i| plan.space.orbit(i as usize)).collect();
    let banks = if small { 2 } else { 6 };
    let mut lower: Vec<(usize, i32)> = Vec::new();
    for &i in &beds {
        for j in plan.space.around(i, banks) {
            let most = h[i] + plan.space.grid.distance(i, j) * if small { 2 } else { 4 };
            if h[j] > most && plan.class[j] != Class::Sea {
                lower.push((j, most));
            }
        }
    }
    for (j, most) in lower {
        h[j] = h[j].min(most);
    }
    for &s in &plan.sites {
        for j in first_houses(plan, s) {
            h[j] = h[s].max(rules.shore);
        }
    }
    settle(plan, &mut h);
    for i in 0..n {
        if plan.may(i) {
            plan.height[i] = h[i] as i16;
        }
    }
}

/// Where the houses at the very start stand: on even ground.
fn first_houses(plan: &Plan, site: usize) -> Vec<usize> {
    let mut out = plan.space.around(site, if plan.has_triangles() { 3 } else { 9 });
    out.retain(|&j| plan.class[j] != Class::Sea);
    out
}

/// Takes away what is too steep, and levels the starts again where the sea or
/// a valley has pulled an edge of them down.
fn settle(plan: &Plan, h: &mut [i32]) {
    limit(plan, h, plan.rules.slope);
    // two starts close together can pull each other down more than once
    for _ in 0..4 {
        let mut done = true;
        for &s in &plan.sites {
            let here = first_houses(plan, s);
            let low = here.iter().map(|&j| h[j]).min().unwrap_or(0);
            done &= here.iter().all(|&j| h[j] == low);
            here.into_iter().for_each(|j| h[j] = low);
        }
        if done {
            break;
        }
        limit(plan, h, plan.rules.slope);
    }
}

/// Lowers everything that is too steep; the lower one of two neighbours
/// stays. The order does not matter, so symmetric maps stay symmetric.
fn limit(plan: &Plan, h: &mut [i32], slope: i32) {
    let top = h.iter().copied().max().unwrap_or(0).max(0) as usize;
    let mut lists: Vec<Vec<u32>> = vec![Vec::new(); top + 1];
    for (i, &v) in h.iter().enumerate() {
        lists[v.max(0) as usize].push(i as u32);
    }
    for level in 0..=top {
        let list = std::mem::take(&mut lists[level]);
        for i in list {
            if h[i as usize] != level as i32 {
                continue;
            }
            for j in plan.space.neighbours(i as usize) {
                let most = level as i32 + slope;
                if h[j] > most {
                    h[j] = most;
                    lists[most as usize].push(j as u32);
                }
            }
        }
    }
}

/// Level ground around the harbours.
pub fn level_harbours(plan: &mut Plan) {
    let small = plan.has_triangles();
    let r = if small { 2 } else { 6 };
    let mut h: Vec<i32> = plan.height.iter().map(|&h| h.into()).collect();
    for i in (0..plan.len()).filter(|&i| plan.harbour[i]) {
        for j in plan.space.around(i, r) {
            if plan.class[j] != Class::Sea {
                h[j] = plan.rules.shore;
            }
        }
    }
    settle(plan, &mut h);
    for (to, h) in plan.height.iter_mut().zip(h) {
        *to = h as i16;
    }
}
