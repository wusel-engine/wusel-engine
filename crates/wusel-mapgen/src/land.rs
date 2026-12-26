// Copyright (c) 2026 Marian (meue)
// Copyright (c) 2026 rxhan
// Ported from monogameSettlers (https://github.com/meue/monogameSettlers), commit 95df2da3d0d2
// Ported from rttr-map-generator (https://github.com/rxhan/rttr-map-generator), commit 913a9ac60e84
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Land and water.
//!
//! Every style is a formula that says how much a point would like to be land.
//! The highest ones become land until the wanted share is reached. From
//! monogameSettlers come the mix of round and square distance to the middle,
//! the bonus around the starts and the bridges to lands that would be cut
//! off; from rttr-map-generator the exact shares by rank, and water where two
//! homes are equally far.

use crate::Note;
use crate::hill::Hill;
use crate::num::{Random, hash, ranks, root};
use crate::plan::{Class, Plan};
use crate::recipe::Values;
use crate::space::{FAR, STEP};
use crate::starts::{Between, Room, between};
use wusel_map::doc::Game;

/// Usual shares by style, in thousandths: water on the maps of Settlers III
/// and IV (with the sea at the edge), on those of Settlers II, mountains on
/// the land.
fn usual(style: &str) -> (i32, i32, i32) {
    match style {
        "islands" => (590, 540, 160),
        "shared_islands" => (550, 500, 160),
        "lakes" => (460, 160, 170),
        "rivers" => (480, 230, 150),
        "inland_sea" => (430, 330, 170),
        "pangaea" => (390, 310, 240),
        "valleys" => (240, 60, 360),
        "archipelago" => (640, 580, 140),
        "fjords" => (510, 470, 200),
        "plateau" => (380, 280, 130),
        _ => (470, 420, 160),
    }
}

/// Moves a share by a setting of which 50 is the usual one.
fn scaled(usual: i32, setting: i32, most: i32) -> i32 {
    if setting <= 50 { usual * setting / 50 } else { usual + (most - usual).max(0) * (setting - 50) / 50 }
}

/// Share of the land that is mountains, in ten thousandths.
pub fn mountain_share(plan: &Plan, set: &Values) -> i32 {
    let usual = usual(&plan.style).2;
    let usual = if plan.has_triangles() { usual * 6 / 5 } else { usual };
    scaled(usual, set.n("mountains"), 620) * 10
}

/// "Like an original map": which style, and how far amounts go to both sides.
/// The shares follow a count of the maps that came with the games.
pub fn decide_style(plan: &mut Plan, set: &mut Values, seed: u64) {
    let mut style = set.word("style").to_owned();
    if style == "original" {
        let mut random = Random::new(hash(seed, "original"));
        let list: &[(&str, usize)] = match plan.game() {
            Game::S2 => &[("continent", 30), ("lakes", 20), ("pangaea", 15), ("valleys", 15), ("islands", 10), ("archipelago", 5), ("rivers", 5)],
            // its own worlds have small seas everywhere
            Game::S1 => &[("lakes", 60), ("pangaea", 20), ("inland_sea", 10), ("continent", 10)],
            Game::Widelands => &[("continent", 25), ("lakes", 20), ("islands", 15), ("archipelago", 10), ("valleys", 10), ("rivers", 10), ("inland_sea", 10)],
            Game::S3 => &[("continent", 45), ("shared_islands", 10), ("islands", 10), ("fjords", 15), ("lakes", 10), ("inland_sea", 10)],
            _ => &[("continent", 30), ("islands", 20), ("shared_islands", 10), ("lakes", 15), ("inland_sea", 10), ("fjords", 5), ("pangaea", 10)],
        };
        let mut n = random.below(list.iter().map(|l| l.1).sum());
        for &(name, share) in list {
            if n < share {
                style = name.to_owned();
                break;
            }
            n -= share;
        }
        for id in ["water", "mountains", "forest", "stone", "desert", "hills"] {
            let by = random.between(-18, 18);
            set.put(id, (set.n(id) + by).clamp(0, 100));
        }
    }
    plan.style = style;
}

/// Shapes of the land in steps: bays, lakes, islands.
fn feature(plan: &Plan, set: &Values) -> i32 {
    let side = plan.space.grid.w.min(plan.space.grid.h);
    let s = set.n("scale");
    // a sixth, a third and two thirds of the map
    let by = if s <= 50 { 17 + s * 17 / 50 } else { 34 + (s - 50) * 32 / 50 };
    (side * by / 100).max(6)
}

pub fn land(plan: &mut Plan, set: &Values, seed: u64) {
    let n = plan.len();
    let big = !plan.has_triangles();
    let style = plan.style.clone();
    let f = feature(plan, set);
    let coast = set.n("coast");
    let fine = (f * (100 - coast) / 100 * (100 - coast) / 300).max(if big { 3 } else { 2 });
    let noise = plan.noise(seed, "land", f, fine);
    let strength = 45 + coast * 11 / 10;
    let unit = (plan.spacing / 2 * STEP).max(1);
    let apart = plan.lands.iter().any(|&l| l != plan.lands[0]) && style != "archipelago" || set.word("connected") == "no";
    // a sketch has painted what lies between its lands
    let apart = apart && (plan.guide.is_none() || set.word("connected") != "auto");

    // 1. how much each point wants to be land
    let second = match style.as_str() {
        "rivers" => plan.noise(seed, "channels", f * 11 / 10, f / 4),
        "fjords" => plan.noise(seed, "fjords", f / 2, fine),
        "lakes" | "valleys" => plan.noise(seed, "lakes", f * 11 / 20, fine),
        "archipelago" => plan.noise(seed, "islands", f * 2 / 5, fine),
        _ => Vec::new(),
    };
    let third = if style == "rivers" { plan.noise(seed, "side channels", f * 9 / 10, f / 4) } else { Vec::new() };
    let teeth = plan.noise(seed, "teeth", f / 4, if big { 3 } else { 2 });
    // from the middle (0) to the edge (1024): in a circle, and nearly square
    let walls = set.word("border") == "mountains";
    let (mut rounds, mut shapes): (Vec<i32>, Vec<i32>) = (0..n)
        .map(|i| {
            let (x, y) = plan.space.from_middle(i);
            let round = root(i64::from(x * x + y * y));
            // with rock all around, land goes as far as that
            (round, if walls { 500 } else { (2 * x.abs().max(y.abs()) + round) / 3 })
        })
        .unzip();
    plan.space.least(&mut rounds);
    plan.space.least(&mut shapes);
    let mut want = vec![0i32; n];
    for i in 0..n {
        let (round, shape) = (rounds[i], shapes[i]);
        let wild = noise[i] * strength / 100;
        want[i] = match style.as_str() {
            "islands" | "shared_islands" => {
                let d = if style == "islands" { plan.first_distance[i] } else { to_own(plan, i) };
                wild * 7 / 10 - d * 1000 / unit
            }
            "lakes" => second[i],
            "valleys" => second[i],
            "rivers" => second[i].abs().min(third[i].abs() + 60) * 3 + wild / 8,
            "inland_sea" => round * 2 + wild,
            "pangaea" => wild * 8 / 10 - shape * shape / 512,
            "archipelago" => second[i] * 3 / 2 - shape / 5,
            "fjords" => {
                let deep = (180 - second[i].abs()).max(0) * 11;
                wild / 2 - shape * 13 / 10 - deep * shape / 1024
            }
            "plateau" => wild * 7 / 10 - shape * 13 / 10,
            _ => wild - shape * 2,
        } + teeth[i] * coast / if style == "rivers" { 500 } else { 170 };
    }

    // 2. what has to be water or land in any case
    let edge = if big { set.n("edge") } else if set.word("border") == "sea" { 4 } else { 0 };
    let soft = if big { 30 } else { 8 };
    let strait = plan.rules.strait;
    let area = set.n("start_area") * STEP;
    let room = Room::new(&plan.space, set);
    let sinks = set.word("frontier") == "water";
    // the first houses stand on land whatever else is wanted
    let core = if big { 15 } else { 5 } * STEP;
    // +1 = land, -1 = water
    let mut fixed = vec![0i8; n];
    for i in 0..n {
        // mountains at the edge need land
        let border = if walls { i32::MAX } else { room.at(&plan.space, i) };
        let d = plan.first_distance[i];
        let home = d <= area * 9 / 10;
        // the coast shall not run along the edge like a wall
        let bay = if home { 0 } else { (noise[i] + teeth[i] / 2 + 250).max(0) } * (30 + coast) / if big { 1200 } else { 7000 };
        let away = match &plan.guide {
            // Where a sketch has land up to the edge there are bays everywhere. How deep they are is
            // asked at the edge itself, or strips of land would be left outside of them.
            Some(_) if border != i32::MAX && !home => {
                let wide = plan.space.grid.w.min(plan.space.grid.h).min(512);
                let deep = |p: usize| (noise[p] * 6 / 10 + teeth[p] * 7 / 10 + 900).max(100) * (30 + coast) / 100 * wide / if big { 13_000 } else { 26_000 };
                let edge = if big { edge } else { 5 };
                border.min(sides(&plan.space, i).into_iter().map(|(far, p)| far - edge - deep(p)).min().unwrap_or(0))
            }
            _ => border.saturating_sub(bay),
        };
        if away < soft {
            want[i] -= (soft - away) * 1800 / soft;
        }
        if d < 2 * area {
            want[i] += 1500 * (2 * area - d.max(area)) / area;
        }
        let is_edge = away <= 0 || plan.space.is_at_edge(i);
        let divided = apart && i32::from(plan.apart[i]) * 2 < if home { strait } else { strait + strait * (noise[i] + 350).clamp(0, 700) / 450 };
        let sunk = sinks && between(plan, set, i, strait * 2 / 3, noise[i]) == Between::Wall;
        if d <= core {
            fixed[i] = 1;
        } else if is_edge || divided || sunk {
            fixed[i] = -1;
        } else if let Some(g) = plan.guide.as_ref().filter(|g| !g.free[i]) {
            // homes may push a painted coast back only a little
            fixed[i] = if g.side[i] > 0 || home && g.may_rise(i, false) { 1 } else { -1 };
        } else if home || walls && plan.space.from_border(i) < 6 {
            fixed[i] = 1;
        }
    }
    if let Some(g) = &plan.guide {
        // what is open goes on where the painted part ends
        want.iter_mut().zip(&g.side).for_each(|(w, s)| *w += i32::from(*s) * 5);
    }
    middle(plan, set, &mut fixed, &teeth, apart);
    plan.space.even(&mut fixed);
    plan.space.even(&mut want);

    // 3. the highest ones are land
    let (usual_big, usual_small, _) = usual(&style);
    let usual = if big { usual_big } else if edge > 0 { usual_small + 60 } else { usual_small };
    // no sea around a map with walls: water is lakes and bays
    let is_dry_edge = walls && matches!(style.as_str(), "continent" | "pangaea" | "fjords" | "plateau");
    let usual = if is_dry_edge { usual * 2 / 5 } else { usual };
    let share = i64::from(scaled(usual, set.n("water"), 900));
    let (sea, dry) = fixed.iter().fold((0i64, 0i64), |s, &f| (s.0 + i64::from(f < 0), s.1 + i64::from(f > 0)));
    let open = n as i64 - sea - dry;
    let limit = (((share * n as i64 / 1000 - sea) * 10_000) / open.max(1)).clamp(0, 9700) as i32;
    let limit = match &plan.guide {
        Some(g) => g.open_land.map_or(share as i32 * 10, |l| 10_000 - l * 100),
        None => limit,
    };
    let rank = ranks(&(0..n).map(|i| if fixed[i] == 0 { want[i] } else { i32::MIN }).collect::<Vec<_>>());
    let mut dry: Vec<bool> = (0..n).map(|i| fixed[i] > 0 || fixed[i] == 0 && rank[i] >= limit).collect();
    plan.smooth(&mut dry, 1 + (100 - coast) / 60);

    // 4. nothing tiny
    let settle = |plan: &Plan, dry: &mut Vec<bool>| {
        for i in 0..n {
            dry[i] = fixed[i] > 0 || fixed[i] == 0 && dry[i];
        }
        // small things somebody has painted are meant
        let part = if plan.guide.is_some() { 3 } else { 1 };
        plan.drop_small(dry, plan.rules.least_land / part);
        let mut wet: Vec<bool> = dry.iter().map(|d| !d).collect();
        plan.drop_small(&mut wet, plan.rules.least_lake);
        for i in 0..n {
            dry[i] = !wet[i];
        }
    };
    settle(plan, &mut dry);
    for i in 0..n {
        plan.class[i] = if dry[i] { Class::Grass } else { Class::Sea };
    }

    lakes(plan, set, seed);
    if set.is("start_kit") {
        ponds(plan, set, seed);
    }
    let kept: Vec<bool> = fixed.iter().map(|&f| f < 0).collect();
    connect(plan, set, seed, &kept, apart);
    islets(plan, set, seed);
}

/// The four sides of a map that ends: how far away each is, and the point there.
fn sides(space: &crate::space::Space, i: usize) -> [(i32, usize); 4] {
    let (w, h) = (space.grid.w, space.grid.h);
    let (x, y) = (i as i32 % w, i as i32 / w);
    let at = |x: i32, y: i32| (y * w + x) as usize;
    [(x, at(0, y)), (w - 1 - x, at(w - 1, y)), (y, at(x, 0)), (h - 1 - y, at(x, h - 1))]
}

/// Distance to the own land's starts and the ways between them.
fn to_own(plan: &Plan, i: usize) -> i32 {
    let own = plan.lands[plan.nearest[i] as usize];
    let list: Vec<usize> = (0..plan.sites.len()).filter(|&s| plan.lands[s] == own).map(|s| plan.sites[s]).collect();
    // the ways between them hold the land together
    let ways = list.windows(2).map(|w| plan.space.distance_to_line(i, w[0], w[1]));
    ways.min().unwrap_or(i32::MAX).min(plan.first_distance[i])
}

/// Makes room for what the setting wants in the middle of the map.
fn middle(plan: &mut Plan, set: &Values, fixed: &mut [i8], wobble: &[i32], apart: bool) {
    let what = set.word("middle").to_owned();
    if what == "nothing" || what.is_empty() {
        return;
    }
    let centres = plan.space.orbit(plan.space.middle());
    let near = centres.iter().flat_map(|&c| plan.sites.iter().map(move |&s| (c, s)));
    let near = near.map(|(c, s)| plan.space.distance(c, s) / STEP).min().unwrap_or(0);
    let (least, most) = if plan.has_triangles() { (4, 12) } else { (11, 46) };
    let gap = if apart { plan.rules.strait } else { 3 };
    let mut r = (plan.spacing / 6).clamp(least, most).min((near - set.n("start_area") - gap - 2) * 3 / 4);
    // land beyond what stands in the middle
    let mut more = 0;
    if what == "hill" {
        // (swamp close to water becomes grass there, and the ring round the hill would be open)
        more = if plan.has_triangles() { 4 } else { 0 };
        let room = near - set.n("start_area") - gap;
        plan.hill = Hill::new(plan, &centres, if apart { room - more } else { room });
        r = plan.hill.as_ref().map_or(0, |h| h.r);
    }
    if r < least {
        plan.notes.push(Note::NoRoom("something in the middle"));
        return;
    }
    let ring = if apart { gap } else { 0 };
    for i in 0..fixed.len() {
        if plan.guide.as_ref().is_some_and(|g| !g.free[i] && !g.is_plain(i)) {
            continue;
        }
        let d = centres.iter().map(|&c| plan.space.distance(c, i)).min().unwrap_or(0) / STEP;
        // no perfect circles
        let d = if d <= r + more + ring + 6 { (d * (1000 + wobble[i].clamp(-600, 600) / 2) / 1000).min(d + 2) } else { d };
        if d <= r + more {
            fixed[i] = if what == "lake" { -1 } else { 1 };
        } else if d <= r + more + ring {
            fixed[i] = -1;
        } else if what == "lake" && d <= r + 6 {
            fixed[i] = fixed[i].max(1);
        }
    }
    plan.middle = Some((centres, r));
}

fn lakes(plan: &mut Plan, set: &Values, seed: u64) {
    let amount = set.n("lakes");
    if amount == 0 {
        return;
    }
    let noise = plan.noise(seed, "small lakes", if plan.has_triangles() { 11 } else { 38 }, 3);
    let shore = plan.from_water(9);
    let away = if plan.has_triangles() { 4 } else { 8 };
    let near = set.n("start_area") * STEP * 11 / 10;
    let in_middle = |plan: &Plan, i: usize| {
        plan.middle.as_ref().is_some_and(|(c, r)| c.iter().any(|&c| plan.space.distance(c, i) < (r + 6) * STEP))
    };
    let field: Vec<i32> = (0..plan.len())
        .map(|i| {
            let free = plan.class[i] == Class::Grass && shore[i] as i32 >= away && plan.first_distance[i] > near;
            // land somebody has painted has no holes
            let free = free && plan.guide.as_ref().is_none_or(|g| g.free[i]);
            if free && !in_middle(plan, i) { noise[i] } else { i32::MIN }
        })
        .collect();
    let rank = ranks(&field);
    let mut wet: Vec<bool> = rank.iter().map(|&r| r > 10_000 - amount * 12).collect();
    plan.smooth(&mut wet, 1);
    plan.drop_small(&mut wet, plan.rules.least_lake * 2);
    for i in 0..plan.len() {
        if wet[i] && field[i] != i32::MIN {
            plan.class[i] = Class::Sea;
        }
    }
}

/// Water for every start that has none within reach.
fn ponds(plan: &mut Plan, set: &Values, seed: u64) {
    let (r, least) = if plan.has_triangles() { (3, 30) } else { (9, 260) };
    let area = set.n("start_area");
    let core = if plan.has_triangles() { 5 } else { 15 };
    let reach = i32::from(crate::nature::reach(plan)) * STEP * 9 / 10;
    let room = Room::new(&plan.space, set);
    let edges = plan.noise(seed, "ponds", r * 2, 2);
    let mut random = Random::new(hash(seed, "ponds"));
    for n in 0..plan.sites.len() {
        let site = plan.sites[n];
        if !plan.space.is_first(site) {
            continue;
        }
        let near = |plan: &Plan, i: usize| usize::from(plan.nearest[i]) == n && plan.first_distance[i] < reach;
        if (0..plan.len()).filter(|&i| plan.class[i] == Class::Sea && near(plan, i)).count() >= least {
            continue;
        }
        let turn = random.between(0, 1023);
        let mut best = (i32::MIN, site);
        for t in 0..32 {
            for more in 0..3 {
                let d = (area + r + 2 + more * r).min(reach / STEP - r).max(plan.rules.clear + r);
                let (x, y) = (crate::num::cos(turn + t * 32) * d / 4, crate::num::sin(turn + t * 32) * d / 4);
                let Some(i) = plan.space.go(site, x, y) else { continue };
                let border = (plan.second_distance[i] - plan.first_distance[i]) / STEP;
                let worth = border.min(r * 4) * 4 - more * r - t.min(32 - t);
                // not under the feet of somebody else
                let free = plan.second_distance[i] / STEP > core + r;
                if free && plan.is_land(i) && room.at(&plan.space, i) > r + 10 && worth > best.0 {
                    best = (worth, i);
                }
            }
        }
        if best.1 == site {
            continue;
        }
        for j in plan.space.around(best.1, r * 3 / 2) {
            if plan.space.distance(best.1, j) * 100 < r * STEP * (100 + (edges[j] / 12).clamp(-30, 40)) {
                plan.put(j, Class::Sea);
            }
        }
    }
}

/// Builds bridges of land until all starts that belong on one land can reach
/// each other on foot.
fn connect(plan: &mut Plan, set: &Values, seed: u64, keep: &[bool], apart: bool) {
    let wide = if plan.has_triangles() { 2 } else { 6 };
    let wobble = plan.noise(seed, "bridges", if plan.has_triangles() { 10 } else { 30 }, 4);
    let mut number = plan.lands().0;
    let own = |a: usize| (0..a).rev().find(|&b| plan.lands[a] == plan.lands[b]).map(|b| (plan.sites[a], plan.sites[b]));
    let mut pairs: Vec<(usize, usize)> = (1..plan.sites.len()).filter_map(own).collect();
    if let Some(hill) = plan.hill.as_ref().filter(|_| !apart) {
        // a hill nobody can reach would be of no use
        let nearest = |c: usize| plan.sites.iter().copied().min_by_key(|&s| (plan.space.distance(c, s), s));
        pairs.extend(hill.centres.iter().filter_map(|&c| Some((c, nearest(c)?))));
    }
    for (from, to) in pairs {
        for _ in 0..8 {
            if number[from] != 0 && number[from] == number[to] {
                break;
            }
            // Straight through the water from everything that can be reached,
            // on bent ways: some points take longer.
            let target = number[to];
            let free = |j: usize| {
                plan.space.from_edge(j) > set.n("edge")
                    && !(apart && i32::from(plan.apart[j]) * 2 < plan.rules.strait)
                    && !(plan.guide.as_ref().is_some_and(|g| g.is_sea(j)) && set.word("connected") == "auto")
                    && !(keep[j] && set.word("frontier") == "water" && between(plan, set, j, 1, 0) == Between::Wall)
            };
            let start = (0..plan.len()).filter(|&i| number[from] != 0 && number[i] == number[from] || i == from);
            let steps = plan.space.steps(start, FAR, free);
            let goal = (0..plan.len()).filter(|&i| i == to || target != 0 && number[i] == target);
            let Some(mut at) = goal.filter(|&i| steps[i] != FAR).min_by_key(|&i| (steps[i], i)) else {
                plan.notes.push(Note::NoRoom("a way by land between all starts"));
                break;
            };
            let mut way = vec![at];
            while steps[at] > 0 {
                let less = plan.space.neighbours(at).filter(|&j| steps[j] < steps[at]);
                let Some(next) = less.min_by_key(|&j| (wobble[j].abs(), j)) else { break };
                at = next;
                way.push(at);
            }
            for i in way {
                let r = wide + (wobble[i].abs() / 250).min(wide / 2);
                for j in plan.space.around(i, r) {
                    if !plan.space.is_at_edge(j) {
                        plan.put(j, Class::Grass);
                    }
                }
            }
            number = plan.lands().0;
        }
    }
}

/// Small islands in the open sea.
fn islets(plan: &mut Plan, set: &Values, seed: u64) {
    let count = set.n("islands");
    if count == 0 {
        return;
    }
    let mut random = Random::new(hash(seed, "small islands"));
    let size = set.n("island_size");
    let (low, high) = if plan.has_triangles() { (3, 9) } else { (9, 34) };
    let usual = low + (high - low) * size / 100;
    let noise = plan.noise(seed, "small islands", usual * 2, 2);
    let room = Room::new(&plan.space, set);
    let gap = plan.rules.strait * 2 / 3;
    let mut done = 0;
    while done < count {
        let far = plan.from_land(80);
        let r = (usual + random.between(-usual / 4, usual / 3)).max(low);
        let fits = |i: usize, r: i32| {
            i32::from(far[i]) > r + gap && room.at(&plan.space, i) > r + 2
        };
        // rather small than none
        let found = [r, low.max(r * 2 / 3), low].into_iter().find_map(|r| {
            let list: Vec<usize> = (0..plan.len()).filter(|&i| plan.space.is_first(i) && fits(i, r)).collect();
            if list.is_empty() { None } else { Some((r, list[random.below(list.len())])) }
        });
        let Some((r, centre)) = found else {
            plan.notes.push(Note::NoRoom("all small islands"));
            break;
        };
        let group = plan.space.orbit(centre);
        for &c in &group {
            for j in plan.space.around(c, r) {
                let d = plan.space.distance(c, j) / STEP;
                if d * 100 <= r * (82 + (noise[j] / 20).clamp(-30, 18)) {
                    plan.put(j, Class::Grass);
                }
            }
        }
        done += group.len() as i32;
    }
}
