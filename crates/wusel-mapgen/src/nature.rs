// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
// Copyright (c) 2026 rxhan
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
// Ported from rttr-map-generator (https://github.com/rxhan/rttr-map-generator), commit 913a9ac60e84
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Everything that stands, lies, swims or is buried on a finished land.
//!
//! From s25client: trees by climate and by the distance to the water, animals
//! on land and ducks on the water, harbours along coasts. From
//! rttr-map-generator: woods and veins of ore by ranked noise, so that shares
//! are exact, and ores shared out for each home on its own.

use crate::Note;
use crate::hill;
use crate::game::{self, Mix, Wood, ores as ores_of, pick, small_things, stones as stones_of, treasures as goods_of, trees};
use crate::num::{Random, at, hash, ranks};
use crate::plan::{Class, Plan, Spot};
use crate::recipe::Values;
use crate::sketch::Paint;
use crate::space::STEP;
use crate::starts::Room;
use wusel_map::doc::{Game, Resource};

/// How far away from other things an object has to stand.
struct Places {
    /// By point: no object may stand here any more.
    busy: Vec<bool>,
}

impl Places {
    fn new(plan: &Plan) -> Self {
        let mut p = Places { busy: vec![false; plan.len()] };
        for i in 0..plan.len() {
            if plan.object_blocks(i) {
                p.take(plan, i, plan.rules.tree_gap - 1);
            }
            if plan.harbour[i] {
                p.take(plan, i, if plan.has_triangles() { 2 } else { 7 });
            }
        }
        for &s in &plan.sites {
            p.take(plan, s, plan.rules.clear);
        }
        for t in &plan.things {
            p.take(plan, t.0, 1);
        }
        p
    }

    /// Nothing grows on a hill to fight for: whoever comes up is seen.
    fn keep_hill(&mut self, plan: &Plan) {
        for (i, busy) in self.busy.iter_mut().enumerate() {
            *busy |= plan.is_on_hill(i);
        }
    }

    fn take(&mut self, plan: &Plan, i: usize, r: i32) {
        for j in plan.space.around(i, r.max(0)) {
            self.busy[j] = true;
        }
    }

    /// Puts an object on a point and all its images, if all of them have room.
    fn put(&mut self, plan: &mut Plan, i: usize, mix: Mix, chance: u32, r: i32) -> usize {
        let group = plan.space.orbit(i);
        let close = |a: usize| group.iter().any(|&b| a != b && plan.space.grid.distance(a, b) <= r);
        if group.iter().any(|&j| self.busy[j] || plan.object[j] != 0 && plan.object_blocks(j) || close(j)) {
            return 0;
        }
        let name = pick(mix, chance);
        let name = plan.name(&name);
        for &j in &group {
            plan.object[j] = name;
            self.take(plan, j, r);
        }
        group.len()
    }
}

/// Takes away the objects of one kind where the steps may change things.
fn clear(plan: &mut Plan, is: impl Fn(&str) -> bool) {
    let gone: Vec<bool> = plan.names.iter().map(|n| !n.is_empty() && is(n)).collect();
    for i in 0..plan.len() {
        if plan.may(i) && gone[plan.object[i] as usize] {
            plan.object[i] = 0;
        }
    }
}

fn is_kind(kind: wusel_map::names::ObjectKind) -> impl Fn(&str) -> bool {
    move |n| wusel_map::names::object_kind(n) == kind
}

/// The number of a point for chance: the same for all its images.
fn chance(plan: &Plan, seed: u64, i: usize) -> u32 {
    at(seed, plan.space.first(i))
}

/// Which trees grow at a point.
fn wood(set: &Values, game: Game, zone: i32, high: bool, dry: bool) -> Wood {
    let theme = set.word("theme");
    let (broad, firs) = match (set.word("trees"), theme) {
        ("broad", _) => (10_000, 0),
        ("firs", _) => (0, 10_000),
        ("palms", _) => (0, 0),
        ("mixed", _) => (3400, 3300),
        (_, "north" | "winter") => (1800, 8200),
        (_, "south") => (4500, 700),
        (_, "wet") => (8500, 1500),
        (_, "wasteland") => (4500, 4500),
        _ => (6500, 3500),
    };
    // (nobody fells the palms of Settlers I: they stand in deserts only; the trees of Widelands ask the soil)
    let green = matches!(theme, "north" | "winter") || matches!(game, Game::S1 | Game::Widelands);
    if set.word("trees") == "auto" && dry && !green {
        return Wood::Palms;
    }
    // firs climb the hills
    let zone = if high && game.has_rings() { zone + 2500 } else { zone };
    if zone < broad || game == Game::S1 && zone >= broad + firs {
        Wood::Broad
    } else if firs > 0 && (zone < broad + firs || broad + firs >= 10_000) {
        Wood::Firs
    } else {
        Wood::Palms
    }
}

pub fn forest(plan: &mut Plan, set: &Values, seed: u64) {
    clear(plan, is_kind(wusel_map::names::ObjectKind::Tree));
    let rules = plan.rules;
    let small = plan.has_triangles();
    let mut places = Places::new(plan);
    places.keep_hill(plan);
    let woods = plan.noise(seed, "woods", rules.wood_width * 2, if small { 2 } else { 6 });
    let zones = ranks(&plan.noise(seed, "kinds", rules.wood_width * 3, rules.wood_width / 2));
    let shore = plan.from_water(6);
    let desert = plan.space.far(3, |i| plan.class[i] == Class::Desert);
    let clump = set.n("forest_clump");
    let theme = match set.word("theme") {
        "wet" => 130,
        "south" | "wasteland" => 75,
        _ => 100,
    };
    let share = rules.trees * set.n("forest") / 50 * theme / 100;
    let spots: Vec<usize> = plan.spots.iter().filter(|s| s.0 == Spot::Wood).map(|s| s.1).collect();
    let area = set.n("start_area") * STEP;
    let green = |plan: &Plan, i: usize| matches!(plan.class[i], Class::Grass | Class::Dry);
    let single = hash(seed, "single trees");
    // even in a dense wood not every point has a tree
    let dense = hash(seed, "gaps");
    let thick = if small { 42 } else { 12 };
    let mut list: Vec<(i32, u32)> = Vec::new();
    let mut grass = 0i64;
    let mut painted = 0i64;
    for i in 0..plan.len() {
        if !green(plan, i) || !plan.may(i) || small && shore[i] < 2 {
            continue;
        }
        grass += 1;
        if !plan.space.is_first(i) || at(dense, i) % 100 >= thick {
            continue;
        }
        let near = spots.iter().map(|&s| plan.space.distance(s, i)).min().unwrap_or(i32::MAX);
        let mut worth = (woods[i] * clump * 2 + (at(single, i) % 1000) as i32 * (110 - clump)) / 100;
        if near < if small { 4 } else { 9 } * STEP {
            worth += 4000;
        } else if plan.first_distance[i] < area * 2 / 3 {
            // the first houses need the room more
            worth -= 500;
        }
        match plan.guide.as_ref().map(|g| g.tag[i]) {
            Some(Paint::Forest) => {
                worth += 8000;
                painted += plan.space.orbit(i).len() as i64;
            }
            Some(Paint::Stones | Paint::Swamp) => worth -= 1500,
            _ => {}
        }
        list.push((worth, i as u32));
    }
    list.sort_unstable_by_key(|&(w, i)| (std::cmp::Reverse(w), i));
    let mut left = grass * i64::from(share) / 10_000;
    if painted > 0 {
        left = painted + left / 3;
    }
    let kinds = hash(seed, "each tree");
    for (worth, i) in list {
        if left <= 0 {
            break;
        }
        // in a painted wood every place counts, taken or not
        if worth > 6000 {
            left -= plan.space.orbit(i as usize).len() as i64;
        }
        let i = i as usize;
        let dry = desert[i] <= 2 || shore[i] <= 2;
        let mix = trees(plan.game(), wood(set, plan.game(), zones[i], plan.height[i] > 45, dry));
        let put = places.put(plan, i, mix, at(kinds, i), rules.tree_gap - 1) as i64;
        left -= if worth > 6000 { 0 } else { put };
    }
    // a few palms in deserts and on beaches
    if set.word("trees") != "firs" && !matches!(set.word("theme"), "north" | "winter") {
        let palms = hash(seed, "palms");
        let often = share as u32 / if small { 8 } else { 1 } * if set.word("theme") == "south" { 3 } else { 2 } / 2;
        for i in 0..plan.len() {
            let place = matches!(plan.class[i], Class::Desert | Class::Beach);
            if place && plan.may(i) && plan.space.is_first(i) && at(palms, i) % 10_000 < often {
                places.put(plan, i, trees(plan.game(), Wood::Palms), at(kinds, i), rules.tree_gap - 1);
            }
        }
    }
}

pub fn stones(plan: &mut Plan, set: &Values, seed: u64) {
    clear(plan, is_kind(wusel_map::names::ObjectKind::Stone));
    let rules = plan.rules;
    let mut places = Places::new(plan);
    places.keep_hill(plan);
    let mut random = Random::new(hash(seed, "quarries"));
    let grass = (0..plan.len()).filter(|&i| plan.class[i] == Class::Grass && plan.may(i)).count() as i64;
    let mut left = grass * i64::from(rules.stones) * i64::from(set.n("stone")) / 500_000;
    let each = hash(seed, "each stone");
    let jitter = hash(seed, "shapes");
    let mut centres: Vec<usize> = Vec::new();
    let homes: Vec<usize> = plan.spots.iter().filter(|s| s.0 == Spot::Stones).map(|s| s.1).collect();
    let mut homes: Vec<usize> = homes.into_iter().filter(|&i| plan.space.is_first(i)).collect();
    let shore = plan.from_water(4);
    if let Some(g) = &plan.guide {
        // beside the place if it cannot be right there
        let fits = |i: &usize| plan.class[*i] == Class::Grass && plan.may(*i) && shore[*i] >= 3;
        let beside = |i: usize| {
            let near = plan.space.around(i, g.step * 5 / 2).into_iter().filter(fits);
            near.min_by_key(|&j| (plan.space.distance(i, j), j)).map(|j| plan.space.first(j))
        };
        let painted: Vec<usize> = g.places(&plan.space, Paint::Stones, 3).into_iter().filter_map(beside).collect();
        // these come on top
        left += painted.len() as i64 * i64::from(rules.stone_group.1) * plan.space.parts() as i64;
        homes.extend(painted);
    }
    let mut tries = 0;
    let (least, most) = rules.stone_group;
    while left > 0 && tries < 4000 {
        let home = homes.get(tries).copied();
        tries += 1;
        let c = home.unwrap_or_else(|| plan.space.first(random.below(plan.len())));
        let apart = if home.is_some() { 0 } else { (plan.spacing / 5).max(rules.stone_gap * 5) - tries as i32 / 100 };
        let far = centres.iter().all(|&o| plan.space.grid.distance(o, c) >= apart);
        if plan.class[c] != Class::Grass || !plan.may(c) || shore[c] < 2 || !far {
            continue;
        }
        let want = if home.is_some() { (most * 3 / 4).max(least) } else { random.between(least, most) };
        // the nearest points, with some disorder
        let mut near: Vec<(i32, usize)> = plan
            .space
            .around(c, rules.stone_gap * 4)
            .into_iter()
            .map(|j| (plan.space.distance(c, j) + (at(jitter, j) % (rules.stone_gap as u32 * 24)) as i32, j))
            .collect();
        near.sort_unstable();
        let mut n = 0;
        for (_, j) in near {
            if n >= want {
                break;
            }
            if matches!(plan.class[j], Class::Grass | Class::Dry) && plan.may(j) && shore[j] >= 2 {
                let put = places.put(plan, j, stones_of(plan.game(), plan.landscape), chance(plan, each, j), rules.stone_gap - 1);
                n += (put > 0) as i32;
                left -= put as i64;
            }
        }
        if n > 0 {
            centres.extend(plan.space.orbit(c));
        }
    }
}

/// How far a home reaches when goods are counted, in steps.
pub fn reach(plan: &Plan) -> u16 {
    (plan.spacing * 56 / 100).clamp(8, plan.rules.reach) as u16
}

pub fn ores(plan: &mut Plan, set: &Values, seed: u64) {
    let rules = plan.rules;
    let list = ores_of(plan.game());
    let ground = plan.ore_ground();
    let all: i64 = list.iter().map(|&(_, id)| i64::from(set.n(id))).sum();
    for i in 0..plan.len() {
        if plan.may(i) && plan.ore(i).is_some_and(|(r, _)| r.is_ore()) {
            plan.resource[i] = 0;
        }
    }
    if all == 0 {
        return hill::fill(plan, &ground, seed);
    }
    let width = (rules.vein_width * (40 + set.n("vein_size") * 6 / 5) / 100).max(2);
    let holes = plan.noise_at(seed, "holes", width, 2, |i| ground[i]);
    let bias = set.n("near_start") - 50;
    let close = |plan: &Plan, i: usize| {
        // 1000 at a start, -1000 halfway to the next and beyond
        (1000 - plan.first_distance[i] * 4 / (plan.spacing * STEP / 1000).max(1)).clamp(-1000, 1000)
    };
    let field: Vec<i32> = (0..plan.len())
        .map(|i| if ground[i] && plan.may(i) && !plan.is_on_hill(i) { holes[i] + close(plan, i) * bias / 60 } else { i32::MIN })
        .collect();
    let rank = ranks(&field);
    let rich_middle = matches!(set.word("middle"), "mountain" | "gold");
    let in_middle = |plan: &Plan, i: usize| {
        rich_middle && plan.middle.as_ref().is_some_and(|(c, r)| c.iter().any(|&c| plan.space.distance(c, i) <= r * STEP))
    };
    let limit = 10_000 - set.n("ore_cover") * 100;
    let painted = |plan: &Plan, i: usize| plan.guide.as_ref().is_some_and(|g| g.tag[i] == Paint::Ore);
    let covered: Vec<bool> =
        (0..plan.len()).map(|i| field[i] != i32::MIN && (rank[i] >= limit || in_middle(plan, i) || painted(plan, i))).collect();

    // each home gets the same shares, and so does the rest of the map
    let homes = plan.homes(reach(plan));
    let regions = plan.sites.len() + 2;
    let region = |plan: &Plan, i: usize| {
        if in_middle(plan, i) { regions - 1 } else { homes[i].map_or(0, |h| h as usize + 1) }
    };
    let mut open: Vec<Vec<u32>> = vec![Vec::new(); regions];
    for i in (0..plan.len()).filter(|&i| covered[i]) {
        open[region(plan, i)].push(i as u32);
    }
    let mut kind: Vec<Option<Resource>> = vec![None; plan.len()];
    let gold_only = set.word("middle") == "gold";
    let mut rest = all;
    let whole: Vec<usize> = open.iter().map(Vec::len).collect();
    for (n, &(ore, id)) in list.iter().enumerate() {
        let share = i64::from(set.n(id));
        rest -= share;
        if share == 0 {
            continue;
        }
        let veins = plan.noise_at(seed, id, width * 2, 2, |i| covered[i]);
        for (k, cells) in open.iter_mut().enumerate() {
            let last = rest == 0 || n + 1 == list.len();
            let count = if gold_only && k == regions - 1 {
                if ore == Resource::Gold { cells.len() } else { 0 }
            } else if last {
                cells.len()
            } else {
                (whole[k] as i64 * share / all) as usize
            };
            // the lowest place decides between equal values: images are equal
            cells.sort_unstable_by_key(|&i| (std::cmp::Reverse(veins[i as usize]), plan.space.first(i as usize), i));
            let end = whole_groups(plan, cells, count);
            for i in cells.drain(..end) {
                kind[i as usize] = Some(ore);
            }
        }
    }

    let richness = set.n("richness");
    let factor = if richness <= 50 { 25 + richness * 3 / 2 } else { 100 + (richness - 50) * 2 };
    let amounts = plan.noise_at(seed, "amounts", width, 2, |i| kind[i].is_some());
    for i in 0..plan.len() {
        let Some(ore) = kind[i] else { continue };
        let rich = in_middle(plan, i) || painted(plan, i);
        let near = 100 + close(plan, i) * bias / 1500 + if rich { 60 } else { 0 };
        let n = rules.usual * 16 * factor / 100 * near / 100 * (1000 + amounts[i] / 2) / 1000;
        plan.resource[i] = ore.value((n / 16).clamp(1, rules.most) as u8);
    }
    hill::fill(plan, &ground, seed);
}

/// As many of the sorted points as wanted, but no group of images in halves.
/// In a symmetric map the images can lie in other homes; then nothing is cut.
fn whole_groups(plan: &Plan, cells: &[u32], count: usize) -> usize {
    let mut end = count.min(cells.len());
    while end > 0 && end < cells.len() && plan.space.first(cells[end] as usize) == plan.space.first(cells[end - 1] as usize) {
        end += 1;
    }
    end
}

pub fn fish(plan: &mut Plan, set: &Values, seed: u64) {
    let rules = plan.rules;
    let far = plan.from_land(rules.fish.1 as u16 + 1);
    let amount = set.n("fish");
    let shoal = |i: usize| (rules.fish.0..=rules.fish.1).contains(&i32::from(far[i]));
    let noise = plan.noise_at(seed, "shoals", rules.vein_width * 2, 2, shoal);
    let field: Vec<i32> = (0..plan.len())
        .map(|i| {
            let good = plan.class[i] == Class::Sea && shoal(i) && plan.space.from_edge(i) > 3 && plan.may(i);
            if good { noise[i] } else { i32::MIN }
        })
        .collect();
    let rank = ranks(&field);
    let share = if plan.game() == Game::S3 { 9000 } else { 6000 } * amount / 100;
    let usual = match plan.game() {
        // as many as the game gives its own waters
        Game::S1 => 5,
        Game::S2 => 7,
        Game::S3 | Game::S4 => 8,
        Game::Widelands => 12,
    };
    let one = (usual * (60 + amount * 4 / 5) / 100).max(1);
    for i in 0..plan.len() {
        if !plan.may(i) || plan.class[i] != Class::Sea {
            continue;
        }
        let there = rank[i] >= 0 && rank[i] >= 10_000 - share;
        let n = (one + noise[i] / 400).clamp(1, rules.most);
        plan.resource[i] = if there { Resource::Fish.value(n as u8) } else { 0 };
    }
}

pub fn animals(plan: &mut Plan, set: &Values, seed: u64) {
    let (all_kinds, duck) = (game::animals(plan.game(), plan.landscape), game::duck(plan.game()));
    if all_kinds.is_empty() {
        return;
    }
    let often = set.n("animals") as u32 * 24;
    let far = plan.from_land(4);
    let all: u32 = all_kinds.iter().map(|a| a.1).sum();
    let near = plan.rules.clear * STEP;
    for i in 0..plan.len() {
        if !plan.may(i) {
            continue;
        }
        let c = chance(plan, seed, i);
        plan.animal[i] = 0;
        let wild = c % 100_000 < often;
        if matches!(plan.class[i], Class::Grass) && !plan.object_blocks(i) && plan.first_distance[i] > near && wild {
            let mut n = c.rotate_left(13) % all;
            for &(id, share) in all_kinds {
                if n < share {
                    plan.animal[i] = id;
                    break;
                }
                n -= share;
            }
        } else if plan.class[i] == Class::Sea && far[i] < 4 && c % 100_000 < often / 2 {
            plan.animal[i] = duck;
        }
    }
}

/// Places for harbours. For Settlers II they are marked on the map; the
/// other games get a level piece of coast.
pub fn harbours(plan: &mut Plan, set: &Values, seed: u64) {
    plan.harbour.iter_mut().for_each(|h| *h = false);
    let count = set.n("harbours");
    if count == 0 {
        return;
    }
    let small = plan.has_triangles();
    let (sea, sizes) = plan.space.connected(|i| plan.class[i] == Class::Sea, |_, _| true);
    let least = if small { 120 } else { 4000 };
    let open = |i: usize| sea[i] != 0 && sizes[sea[i] as usize - 1] >= least;
    let shore = plan.space.far(4, open);
    let (at_shore, flat) = if small { (2, 1) } else { (4, 3) };
    let room = Room::new(&plan.space, set);
    let green = |i: usize| matches!(plan.class[i], Class::Grass | Class::Dry);
    let good: Vec<u32> = (0..plan.len())
        .filter(|&i| {
            shore[i] == at_shore
                && plan.space.is_first(i)
                && plan.space.around(i, flat).into_iter().all(green)
                && room.at(&plan.space, i) > 2
        })
        .map(|i| i as u32)
        .collect();
    let mut random = Random::new(hash(seed, "harbours"));
    let (lands, _) = plan.lands();
    let apart = if small { 9 } else { 40 };
    let mut done: Vec<usize> = Vec::new();
    // by point: nearer than `apart` to a harbour
    let mut close = vec![false; plan.len()];
    let put = |plan: &mut Plan, done: &mut Vec<usize>, close: &mut [bool], i: usize| {
        for j in plan.space.orbit(i) {
            plan.harbour[j] = true;
            done.push(j);
            plan.space.around(j, apart - 1).into_iter().for_each(|k| close[k] = true);
            for k in plan.space.around(j, if small { 2 } else { 6 }) {
                if plan.class[k].is_special() {
                    plan.class[k] = Class::Grass;
                }
            }
        }
    };
    let sites = plan.sites.clone();
    let mut missing = false;
    for &s in &sites {
        if !plan.space.is_first(s) {
            continue;
        }
        let area = set.n("start_area");
        // where one could be reached from here, and how far that is
        let known: Vec<(usize, i32)> = good
            .iter()
            .map(|&i| i as usize)
            .filter(|&i| lands[i] == lands[s])
            .map(|i| (i, plan.space.distance(s, i) / STEP))
            .filter(|&(_, far)| far > plan.rules.clear + 2)
            .collect();
        for n in 0..count {
            // near for the first one, the others farther along the coast
            let want = area * 3 / 4 + n * apart;
            let mut best: Option<(i32, usize)> = None;
            for &(i, far) in &known {
                if close[i] {
                    continue;
                }
                let w = (far - want).abs() * 4 + random.between(0, apart);
                if best.is_none_or(|b| w < b.0) {
                    best = Some((w, i));
                }
            }
            match best {
                Some((_, i)) => put(plan, &mut done, &mut close, i),
                None => missing |= n == 0 && good.iter().any(|&i| lands[i as usize] == lands[s]),
            }
        }
    }
    if missing {
        plan.notes.push(Note::NoRoom("a harbour for every start"));
    }
    // lands without a start can only be reached with one
    if small {
        let mut seen: Vec<u32> = done.iter().map(|&i| lands[i]).collect();
        for &i in &good {
            let i = i as usize;
            if lands[i] != 0 && !seen.contains(&lands[i]) {
                put(plan, &mut done, &mut close, i);
                seen.extend(plan.space.orbit(i).into_iter().map(|j| lands[j]));
            }
        }
    }
    plan.separate();
}

/// The heap on a hill to fight for.
fn heap(plan: &mut Plan, places: &mut Places) {
    let goods = hill::hoard(plan.game());
    let centres = plan.hill.as_ref().map_or_else(Vec::new, |h| h.centres.clone());
    if goods.is_empty() {
        return;
    }
    let mut n = 0;
    for c in centres.into_iter().filter(|&c| plan.space.is_first(c)) {
        for j in plan.space.around(c, hill::HOARD.0) {
            let group = plan.space.orbit(j);
            // room to walk between them
            let apart = |&k: &usize| group.iter().all(|&o| o == k || plan.space.grid.distance(o, k) > 1);
            if !group.iter().all(|k| !places.busy[*k] && plan.object[*k] == 0 && plan.is_on_hill(*k) && apart(k)) {
                continue;
            }
            for k in group {
                plan.things.push((k, goods[n % goods.len()], hill::HOARD.1));
                places.take(plan, k, 1);
            }
            n += 1;
        }
    }
}

/// Piles of goods to be found.
pub fn treasures(plan: &mut Plan, set: &Values, seed: u64) {
    if plan.area.is_empty() {
        plan.things.clear();
    }
    let goods = goods_of(plan.game());
    if goods.is_empty() {
        return;
    }
    let mut random = Random::new(hash(seed, "treasures"));
    let mut places = Places::new(plan);
    heap(plan, &mut places);
    let mut centres: Vec<usize> = Vec::new();
    if set.word("middle") == "treasure" {
        centres.extend(plan.middle.iter().flat_map(|m| m.0.iter().copied()));
    }
    let middle = centres.len();
    let count = set.n("treasures") as usize + middle;
    if count > middle {
        // on lands nobody begins on, then far away from everybody
        let (lands, sizes) = plan.lands();
        let homes: Vec<u32> = plan.sites.iter().map(|&s| lands[s]).collect();
        let shore = plan.from_water(5);
        let mut list: Vec<(i32, usize)> = (0..plan.len())
            .filter(|&i| {
                plan.space.is_first(i) && lands[i] != 0 && plan.may(i) && shore[i] >= 4 && plan.class[i] == Class::Grass && !places.busy[i] && !plan.is_on_hill(i)
            })
            .map(|i| {
                let alone = !homes.contains(&lands[i]) && sizes[lands[i] as usize - 1] > 60;
                (plan.first_distance[i].min(60_000) + alone as i32 * 100_000 + random.between(0, 300), i)
            })
            .collect();
        list.sort_unstable_by_key(|&(w, i)| (std::cmp::Reverse(w), i));
        for (_, i) in list {
            if centres.len() >= count {
                break;
            }
            if centres.iter().all(|&c| plan.space.grid.distance(c, i) > 30) {
                centres.extend(plan.space.orbit(i));
            }
        }
    }
    for c in centres {
        if !plan.space.is_first(c) {
            continue;
        }
        let piles = random.between(4, 8);
        let mut n = 0;
        for j in plan.space.around(c, 5) {
            let group = plan.space.orbit(j);
            let free = |&k: &usize| !places.busy[k] && plan.object[k] == 0 && !plan.class[k].is_water() && plan.class[k] != Class::Snow;
            if n >= piles || random.below(3) != 0 || !group.iter().all(free) {
                continue;
            }
            let (name, most) = goods[random.below(goods.len())];
            let amount = random.between(i32::from(most) / 2, i32::from(most)) as u16;
            for k in group {
                plan.things.push((k, name, amount));
                places.take(plan, k, 1);
            }
            n += 1;
        }
    }
}

/// Land of the Dark Tribe: as far away from everybody as possible.
pub fn dark(plan: &mut Plan, set: &Values, seed: u64) {
    let share = set.n("dark") * 45;
    for i in 0..plan.len() {
        plan.dark[i] &= !plan.may(i);
    }
    if share == 0 {
        return;
    }
    let noise = plan.noise(seed, "dark land", 60, 6);
    let near = (set.n("start_area") * 3 / 2) * STEP;
    let field: Vec<i32> = (0..plan.len())
        .map(|i| {
            let good = plan.is_land(i) && plan.first_distance[i] > near && plan.may(i);
            if good { plan.first_distance[i].min(1 << 20) + noise[i] } else { i32::MIN }
        })
        .collect();
    let rank = ranks(&field);
    let mut inside: Vec<bool> = rank.iter().map(|&r| r >= 0 && r > 10_000 - share).collect();
    plan.smooth(&mut inside, 1);
    for i in 0..plan.len() {
        plan.dark[i] |= inside[i] && field[i] != i32::MIN;
    }
}

pub fn decoration(plan: &mut Plan, set: &Values, seed: u64) {
    use wusel_map::names::ObjectKind::{Stone, Tree};
    let kind = wusel_map::names::object_kind;
    clear(plan, |n| !matches!(kind(n), Tree | Stone));
    let game = plan.game();
    let often = plan.rules.small_things * set.n("decoration") / 50;
    let far = plan.from_land(4);
    let patches = plan.noise(seed, "patches", if plan.has_triangles() { 9 } else { 24 }, 2);
    let busy = Places::new(plan);
    let which = hash(seed, "which");
    let there = hash(seed, "there");
    let small = plan.has_triangles();
    let deep = plan.space.depth(4, |i| plan.class[i].is_high());
    for i in 0..plan.len() {
        if plan.object[i] != 0 || !plan.may(i) || !plan.space.is_first(i) {
            continue;
        }
        let (class, times) = match plan.class[i] {
            Class::Sea if far[i] <= 2 && plan.space.from_edge(i) > 3 => (Class::Sea, 60),
            Class::Sea | Class::River | Class::Snow | Class::Lava => continue,
            // plants in the mountains only stand on real rock
            Class::Mountain if !small && deep[i] < 3 => continue,
            Class::Mountain => (Class::Mountain, if small { 130 } else { 40 }),
            Class::Beach => (Class::Beach, 130),
            Class::Desert => (Class::Desert, 60),
            c => (c, 100),
        };
        let mix = small_things(game, plan.landscape, class);
        // more here, less there
        let here = (100 + patches[i] / 6).clamp(10, 250);
        if mix.is_empty() || (chance(plan, there, i) % 1_000_000) as i32 >= often * times / 100 * here {
            continue;
        }
        let name = pick(mix, chance(plan, which, i));
        let foot = wusel_map::names::footprint(&name);
        let group = plan.space.orbit(i);
        if foot.walk.is_some() && group.iter().any(|&j| busy.busy[j]) {
            continue;
        }
        let name = plan.name(&name);
        for j in group {
            plan.object[j] = name;
        }
    }
}
