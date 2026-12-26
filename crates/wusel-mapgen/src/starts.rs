// Copyright (c) 2026 rxhan
// Ported from rttr-map-generator (https://github.com/rxhan/rttr-map-generator), commit 913a9ac60e84
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Where players begin.
//!
//! From rttr-map-generator comes the way to spread them: of many tries the
//! one counts in which the closest two are farthest apart, and on a symmetric
//! map whole groups of images are placed. New are the wanted distance, layouts
//! by a penalty instead of fixed positions, the last small moves, teams, and
//! the edge of the map.

use crate::Note;
use crate::guide::Guide;
use crate::num::{Random, hash, root};
use crate::plan::{NO_BORDER, Plan};
use crate::recipe::Values;
use crate::space::{STEP, Space, symmetry};
use wusel_map::doc::Game;
use wusel_map::grid::{Grid, Images, Symmetry};

/// How large the map has to be for so many players.
pub fn least_size(game: Game, players: i32, edge: i32) -> i32 {
    let rules = crate::game::rules(game);
    let rows = root(i64::from(players) * 100);
    rules.starts * rows / 10 + if game.has_rings() { 2 * edge + 24 } else { 0 }
}

/// The symmetry for a map, by the word of the setting.
pub fn choose_symmetry(grid: &Grid, set: &Values, seed: u64, notes: &mut Vec<Note>) -> (Images, bool) {
    let word = set.word("symmetry");
    if word == "copies" {
        return (Images::none(), true);
    }
    if word != "auto" {
        return match symmetry(grid, word) {
            Some(images) => (images, false),
            None => {
                notes.push(Note::Instead { id: "symmetry", was: word.to_owned(), now: "copies".into() });
                (Images::none(), true)
            }
        };
    }
    let players = set.n("players") as usize;
    let words = [
        "half_turn", "diagonal", "antidiagonal", "left_right", "up_down", "repeat_across", "third_turns", "both_diagonals",
        "four_mirrors", "repeat_both", "sixth_turns", "eight",
    ];
    let all: Vec<Images> = words.iter().filter_map(|w| symmetry(grid, w)).collect();
    let most = all.iter().map(Images::parts).filter(|p| players.is_multiple_of(*p)).max().unwrap_or(0);
    let mut fit: Vec<Images> = all.into_iter().filter(|i| i.parts() == most).collect();
    if fit.is_empty() || players == 1 {
        return (Images::none(), true);
    }
    let n = Random::new(hash(seed, "symmetry")).below(fit.len());
    (fit.swap_remove(n), false)
}

/// How far it is to the end of what can be used of a map.
pub struct Room {
    /// Steps from the border that cannot be used; `None` if all can.
    border: Option<i32>,
    /// Centre, and how far from it the part with images can be used.
    turning: Option<(usize, i32)>,
}

impl Room {
    pub fn new(space: &Space, set: &Values) -> Self {
        let rings = space.game.has_rings();
        let border = if rings { Some(set.n("edge")) } else { (set.word("border") != "open").then_some(5) };
        let turning = match space.images.symmetry {
            Symmetry::ThirdTurns { centre, radius } | Symmetry::SixthTurns { centre, radius } => {
                Some((space.grid.at(centre).unwrap_or(0), radius - if rings { set.n("edge") / 2 } else { 3 }))
            }
            _ => None,
        };
        Self { border, turning }
    }

    /// Steps between a point and the end of what can be used.
    pub fn at(&self, space: &Space, i: usize) -> i32 {
        let room = self.border.map_or(i32::MAX, |b| space.from_border(i) - b);
        self.turning.map_or(room, |(c, r)| room.min(r - space.grid.distance(c, i)))
    }
}

struct Search<'a> {
    space: &'a Space,
    room: &'a Room,
    /// Wanted distance in sixteenths of a step.
    target: i32,
    /// Room to the edge every start needs, in steps.
    margin: i32,
    layout: String,
    /// Places that have to stay free, and how far around them.
    middle: Vec<usize>,
    clear: i32,
    guide: Option<&'a Guide>,
    /// Closer than this is no good match, in sixteenths of a step.
    hard: i32,
    /// Steps around a start that are its home.
    reach: i32,
    /// Points to choose from; empty = all.
    pool: Vec<u32>,
}

impl Search<'_> {
    /// The distance within a group of images and to the edge, and how much is
    /// wrong with its place.
    fn alone(&self, group: &[usize]) -> (i32, i32) {
        if group.len() < self.space.parts() {
            return (0, i32::MAX / 4);
        }
        let i = group[0];
        let room = self.room.at(self.space, i).min(1 << 16);
        // the edge counts like a neighbour behind it
        let mut worth = self.target.min(2 * room * STEP);
        let mut wrong = (self.margin - room).max(0) * 64 * STEP;
        // what lies in the middle needs its place
        for &c in &self.middle {
            let near = group.iter().map(|&i| self.space.distance(c, i) / STEP).min().unwrap_or(0);
            wrong += (self.clear - near).max(0) * 4 * STEP;
        }
        let (x, y) = self.space.from_middle(i);
        let off = match self.layout.as_str() {
            "ring" => (root(i64::from(x * x + y * y)) - 700).abs(),
            "line" if self.space.grid.wraps => y.abs(),
            // the long way through a slanted map
            "line" => (x + y).abs(),
            _ => 0,
        };
        wrong += off * self.space.grid.w / 1024 * 12;
        wrong += self.guide.map_or(0, |g| g.bad(i));
        for (n, &a) in group.iter().enumerate() {
            for &b in &group[n + 1..] {
                worth = worth.min(self.apart(a, b));
            }
        }
        (worth, wrong)
    }

    fn apart(&self, a: usize, b: usize) -> i32 {
        self.space.distance(a, b).min(self.target)
    }

    /// How many groups more than wanted lie on a land of the sketch.
    fn crowd(&self, groups: &[Vec<usize>]) -> i32 {
        let Some(g) = self.guide else { return 0 };
        let mut count = vec![0usize; g.quota.len() + 1];
        groups.iter().flatten().for_each(|&i| count[g.part(i)] += 1);
        count.iter().skip(1).zip(&g.quota).map(|(n, most)| n.saturating_sub(*most) as i32).sum()
    }

    /// With a sketch: what it costs that homes have more and less land. Coasts
    /// somebody has drawn cannot move far to make them equal later.
    fn uneven(&self, groups: &[Vec<usize>]) -> i64 {
        let Some(g) = self.guide else { return 0 };
        let all: Vec<usize> = groups.iter().flatten().copied().collect();
        i64::from(g.uneven(&all, self.reach)) * i64::from(self.target) * 15
    }

    /// With a sketch: how far the closest two are below what the game needs. It
    /// counts more than on which land somebody begins.
    fn crush(&self, groups: &[Vec<usize>]) -> i64 {
        if self.guide.is_none() {
            return 0;
        }
        let all: Vec<usize> = groups.iter().flatten().copied().collect();
        let near = all.iter().enumerate().flat_map(|(n, &a)| all[n + 1..].iter().map(move |&b| self.space.distance(a, b))).min();
        near.map_or(0, |d| i64::from((self.hard - d).max(0)))
    }

    /// Any point, or with a sketch one where somebody could begin.
    fn any(&self, random: &mut Random) -> usize {
        if self.pool.is_empty() { random.below(self.space.len()) } else { self.pool[random.below(self.pool.len())] as usize }
    }

    fn worth(&self, groups: &[Vec<usize>]) -> i64 {
        let mut least = i32::MAX;
        let mut sum = 0i64;
        for (n, g) in groups.iter().enumerate() {
            let (mut near, wrong) = self.alone(g);
            for (m, other) in groups.iter().enumerate() {
                if m != n {
                    near = other.iter().fold(near, |d, &o| d.min(self.apart(g[0], o)));
                }
            }
            least = least.min(near - wrong);
            sum += i64::from(near - wrong);
        }
        i64::from(least) * 1000 + sum - i64::from(self.crowd(groups)) * 4_000_000 - self.crush(groups) * 40_000 - self.uneven(groups)
    }

    /// `fixed`: groups that are there already; they stay the first ones.
    fn run(&self, fixed: &[Vec<usize>], count: usize, random: &mut Random) -> Vec<Vec<usize>> {
        if count <= fixed.len() {
            return fixed.to_vec();
        }
        let mut best: (i64, Vec<Vec<usize>>) = (i64::MIN, Vec::new());
        for _ in 0..24 {
            let mut groups: Vec<Vec<usize>> = fixed.to_vec();
            for _ in fixed.len()..count {
                let mut choice = (i32::MIN, Vec::new());
                for _ in 0..48 {
                    let g = self.space.orbit(self.any(random));
                    let (near, mut wrong) = self.alone(&g);
                    if self.guide.is_some() {
                        groups.push(g.clone());
                        wrong += self.crowd(&groups) * 4000;
                        groups.pop();
                    }
                    let near = groups.iter().flatten().fold(near, |d, &o| d.min(self.apart(g[0], o)));
                    if near - wrong > choice.0 {
                        choice = (near - wrong, g);
                    }
                }
                groups.push(choice.1);
            }
            let worth = self.worth(&groups);
            if worth > best.0 {
                best = (worth, groups);
            }
        }
        let (mut worth, mut groups) = best;
        // small moves, getting smaller
        for n in 0..400 {
            let k = fixed.len() + random.below(groups.len() - fixed.len());
            let reach = (self.target / STEP / (2 + n / 25)).max(2);
            let (x, y) = (random.between(-reach, reach) * 256, random.between(-reach, reach) * 256);
            let Some(i) = self.space.go(groups[k][0], x, y) else { continue };
            let old = std::mem::replace(&mut groups[k], self.space.orbit(i));
            let new = self.worth(&groups);
            if new > worth {
                worth = new;
            } else {
                groups[k] = old;
            }
        }
        groups
    }
}

/// Order around the middle of the map without angles: grows from 0 to 4096.
fn around_middle(space: &Space, i: usize) -> i32 {
    let (x, y) = space.from_middle(i);
    let (x, y) = if space.grid.wraps { (x, y) } else { (2 * x - y, 2 * y) };
    let sum = (x.abs() + y.abs()).max(1);
    let along = y * 1024 / sum;
    match (x >= 0, y >= 0) {
        (true, true) => along,
        (false, _) => 2048 - along,
        (true, false) => 4096 + along,
    }
}

pub fn starts(plan: &mut Plan, set: &Values, seed: u64) {
    let players = set.n("players").max(1) as usize;
    let parts = plan.space.parts();
    let count = players.div_ceil(parts);
    let mut random = Random::new(seed);

    let room = Room::new(&plan.space, set);
    let is_dry = |i: usize| plan.guide.as_ref().is_none_or(|g| g.is_possible(i));
    let usable = (0..plan.len()).filter(|&i| room.at(&plan.space, i) > 0 && is_dry(i)).count().max(1);
    // so far apart the points of an even grid would be
    let ideal = root(usable as i64 * i64::from(STEP * STEP) / (count * parts) as i64);
    let mut target = ideal * set.n("distance") / 100;
    if set.word("layout") == "free" {
        target = target * 6 / 10;
    }
    target = target.max(plan.rules.starts * STEP);
    let half = plan.space.grid.w.min(plan.space.grid.h) / 2 - if plan.has_triangles() { 0 } else { set.n("edge") };
    let widest = (half * 2 / 5).max(1);
    let margin = (set.n("start_area") * 3 / 4 + if plan.has_triangles() { 2 } else { 6 }).min(widest);
    let layout = set.word("layout").to_owned();
    let is_free = matches!(set.word("middle"), "nothing" | "");
    let middle = if is_free { Vec::new() } else { plan.space.orbit(plan.space.middle()) };
    // between the middle and the edge there has to be a ring for the starts
    let room_there = match (set.word("middle"), plan.has_triangles()) {
        ("hill", true) => 20,
        ("hill", false) => 48,
        (_, true) => 12,
        (_, false) => 40,
    };
    let clear = (set.n("start_area") + room_there).min(widest).min((half - margin) * 3 / 4);
    let guide = plan.guide.as_ref();
    let mut fixed: Vec<Vec<usize>> = Vec::new();
    for &(_, i) in guide.iter().flat_map(|g| &g.starts) {
        if !fixed.iter().any(|g| g.contains(&i)) {
            fixed.push(plan.space.orbit(i));
        }
    }
    let count = count.max(fixed.len());
    let pool = guide.map_or_else(Vec::new, |g| {
        let good = |i: &usize| g.is_possible(*i) && room.at(&plan.space, *i) > 0;
        (0..plan.len()).filter(good).map(|i| i as u32).collect()
    });
    let reach = (ideal / STEP * 56 / 100).clamp(8, plan.rules.reach);
    let search = Search { space: &plan.space, room: &room, target, margin, layout, middle, clear, guide, hard: plan.rules.starts * STEP * 3 / 4, reach, pool };
    let groups = search.run(&fixed, count, &mut random);

    let mut sites: Vec<usize> = groups.into_iter().flatten().collect();
    sites.sort_by_key(|&i| (around_middle(&plan.space, i), i));
    let first = random.below(sites.len());
    sites.rotate_left(first);
    plan.spacing = (ideal / STEP).min(plan.space.grid.w.min(plan.space.grid.h));
    let mut close = i32::MAX;
    for (n, &a) in sites.iter().enumerate() {
        for &b in &sites[n + 1..] {
            close = close.min(plan.space.distance(a, b) / STEP);
        }
    }
    plan.spacing = plan.spacing.min(close);

    // Not all places are needed if the groups of images are too large.
    let used: Vec<usize> = (0..players).map(|p| p * sites.len() / players).collect();
    let teams = (set.n("teams") as usize).min(players);
    let slanted = !plan.space.grid.wraps;
    // how far in the east a place is, as the land is seen, and how far in the south
    let lies = |p: usize| {
        let (x, y) = plan.space.from_middle(sites[used[p]]);
        if slanted { (x - y, x + y) } else { (x, y) }
    };
    let across = set.word("team_layout") == "west_east" && teams > 1;
    let team_of: Vec<u8> = if teams < 2 {
        (0..players).map(|p| p as u8).collect()
    } else {
        match set.word("team_layout") {
            "opposite" => (0..players).map(|p| (p % teams) as u8).collect(),
            "mixed" => {
                let mut list: Vec<u8> = (0..players).map(|p| (p % teams) as u8).collect();
                random.shuffle(&mut list);
                list
            }
            "west_east" => {
                let mut from_west: Vec<usize> = (0..players).collect();
                from_west.sort_by_key(|&p| (lies(p), p));
                let mut list = vec![0; players];
                from_west.into_iter().enumerate().for_each(|(n, p)| list[p] = (n * teams / players) as u8);
                list
            }
            _ => (0..players).map(|p| (p * teams / players) as u8).collect(),
        }
    };
    // players 1, 2 and so on are of the first team
    let mut order: Vec<usize> = (0..players).collect();
    // (west against east: from the north to the south, so that the first of one team faces the first of the other)
    order.sort_by_key(|&p| (team_of[p], if across { lies(p).1 } else { 0 }, p));
    plan.starts = order.iter().map(|&p| sites[used[p]]).collect();
    if let Some(g) = plan.guide.as_ref().filter(|g| !g.starts.is_empty()) {
        // who has a place of their own gets it, the others what is left
        let own = |p: usize| g.starts.iter().find(|s| s.0 == p).map(|s| s.1);
        let mut left: Vec<usize> = plan.starts.iter().chain(&sites).copied().filter(|i| !g.starts.iter().any(|s| s.1 == *i)).collect();
        for p in 0..players {
            plan.starts[p] = own(p).unwrap_or_else(|| if left.is_empty() { sites[0] } else { left.remove(0) });
            left.retain(|i| *i != plan.starts[p]);
        }
    }
    plan.teams = if teams < 2 { vec![0; players] } else { order.iter().map(|&p| team_of[p] + 1).collect() };
    plan.sites = sites;
    plan.lands = groups_on_land(plan, set);
    plan.measure_starts();
    let is_used: Vec<bool> = (0..plan.len()).map(|i| room.at(&plan.space, i) > 0).collect();
    borders(plan, &is_used, seed);
}

/// Which starts belong on one land.
fn groups_on_land(plan: &mut Plan, set: &Values) -> Vec<u8> {
    let n = plan.sites.len();
    let team = |s: usize| plan.starts.iter().position(|&i| i == plan.sites[s]).map_or(0, |p| plan.teams[p]);
    let alone: Vec<u8> = (0..n).map(|s| s as u8).collect();
    // places nobody begins at get numbers that no team has, from the top
    let mut free = u8::MAX;
    let mut by_team = Vec::with_capacity(n);
    for s in 0..n {
        by_team.push(if team(s) == 0 { free } else { team(s) });
        free = free.wrapping_sub(u8::from(team(s) == 0));
    }
    let teams = set.n("teams") >= 2;
    if let Some(g) = plan.guide.as_ref().filter(|_| set.word("connected") == "auto") {
        // lands as they are drawn
        return plan.sites.iter().map(|&s| g.part(s) as u8).collect();
    }
    let wanted = match (set.word("connected"), plan.style.as_str()) {
        ("yes", _) => return vec![0; n],
        ("no", _) | ("auto", "islands" | "archipelago") => return alone,
        ("teams", _) if teams => by_team,
        (_, "shared_islands") if teams => by_team,
        (_, "shared_islands") => {
            let groups = (n / 2).max(1);
            (0..n).map(|s| (s * groups / n) as u8).collect()
        }
        _ if set.word("frontier") == "water" && set.n("passes") == 0 => return alone,
        _ => return vec![0; n],
    };
    if keeps_groups(plan, &wanted) {
        return wanted;
    }
    // Pairs of a point and its image are the same everywhere.
    for k in 1..plan.space.parts() {
        let image = |s: usize| site_image(plan, s, k);
        let pairs: Option<Vec<u8>> = (0..n).map(|s| Some(s.min(image(s)?) as u8)).collect();
        if let Some(p) = pairs.filter(|p| keeps_groups(plan, p)) {
            return p;
        }
    }
    plan.notes.push(Note::Symmetry("lands for several players"));
    alone
}

/// Where a symmetry takes a start.
fn site_image(plan: &Plan, site: usize, transform: usize) -> Option<usize> {
    let all = plan.space.images.of(&plan.space.grid, plan.sites[site]);
    let (j, _) = all.into_iter().find(|p| p.1 == transform)?;
    plan.sites.iter().position(|&s| s == j)
}

/// Whether the images of a group are a group again.
fn keeps_groups(plan: &Plan, groups: &[u8]) -> bool {
    (1..plan.space.parts()).all(|k| {
        let images: Vec<Option<usize>> = (0..groups.len()).map(|s| site_image(plan, s, k)).collect();
        (0..groups.len()).all(|a| {
            (0..a).all(|b| match (images[a], images[b]) {
                (Some(x), Some(y)) => (groups[a] == groups[b]) == (groups[x] == groups[y]),
                _ => false,
            })
        })
    })
}

/// What lies at the border between two starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Between {
    Nothing,
    Wall,
    Pass,
}

/// Draws the borders between all starts. Every start walks off at the same
/// time over ground of uneven roughness: borders come out bent, never
/// straight, and still about in the middle. Who would get much more of what
/// can be used sets off a little later.
pub fn borders(plan: &mut Plan, is_used: &[bool], seed: u64) {
    if plan.sites.len() < 2 {
        return;
    }
    let small = plan.has_triangles();
    let rough = plan.noise(seed, "borders", (plan.spacing * 2 / 5).max(8), if small { 2 } else { 4 });
    let near = plan.spacing * STEP / 4;
    let mut cost: Vec<u8> = (0..plan.len())
        .map(|i| if plan.first_distance[i] < near { 24 } else { (26 + rough[i] / 14).clamp(7, 80) as u8 })
        .collect();
    // starts on one land hold together: their ways are quick
    let wide = plan.spacing * STEP / 8;
    for land in (0..plan.sites.len()).map(|l| l as u8) {
        let list: Vec<usize> = (0..plan.sites.len()).filter(|&s| plan.lands.get(s) == Some(&land)).map(|s| plan.sites[s]).collect();
        if list.len() == plan.sites.len() {
            break;
        }
        for pair in list.windows(2) {
            for (i, c) in cost.iter_mut().enumerate() {
                if plan.space.distance_to_line(i, pair[0], pair[1]) < wide {
                    *c = 7;
                }
            }
        }
    }
    plan.space.even(&mut cost);
    let mut delay = vec![0i32; plan.sites.len()];
    let reach = i32::from(crate::nature::reach(plan)) * STEP;
    let mut best = (i64::MAX, Vec::new());
    for _ in 0..4 {
        let home = plan.space.share(&plan.sites, &delay, &cost);
        let mut size = vec![0i64; plan.sites.len()];
        for i in (0..plan.len()).filter(|&i| is_used[i] && plan.first_distance[i] < reach) {
            size[home[i] as usize] += 1;
        }
        let mean = (size.iter().sum::<i64>() / size.len() as i64).max(1);
        let worst = size.iter().map(|s| (s - mean).abs() * 100 / mean).max().unwrap_or(0);
        if worst < best.0 {
            best = (worst, home);
        }
        // the rest is made equal by the coasts
        if worst <= 9 {
            break;
        }
        // small steps: over even ground a delay moves a border far
        let side = i64::from(root(mean)).max(1);
        for (d, s) in delay.iter_mut().zip(&size) {
            *d += ((s - mean) * 6 / side) as i32;
        }
        let first = delay.iter().copied().min().unwrap_or(0);
        delay.iter_mut().for_each(|d| *d = (*d - first).clamp(0, (plan.spacing * 5).min(4000)));
    }
    let home = best.1;
    let team = |s: u8| plan.starts.iter().position(|&i| i == plan.sites[s as usize]).map_or(0, |p| plan.teams[p]);
    let teams: Vec<u8> = (0..plan.sites.len()).map(|s| team(s as u8)).collect();
    let foes = |a: u8, b: u8| a != b && (teams[a as usize] == 0 || teams[a as usize] != teams[b as usize]);
    let lands = |a: u8, b: u8| plan.lands.get(a as usize) != plan.lands.get(b as usize);
    let border = to_border(plan, &home, foes);
    let apart = to_border(plan, &home, lands).into_iter().map(|b| b.0).collect();
    (plan.border, plan.apart) = (border, apart);
    plan.space.even(&mut plan.border);
    plan.space.even(&mut plan.apart);
}

/// Steps to the nearest border between two homes that are apart, and which
/// homes these are.
fn to_border(plan: &Plan, home: &[u8], are_apart: impl Fn(u8, u8) -> bool) -> Vec<(u8, u8, u8)> {
    let mut out = vec![(NO_BORDER, 0, 0); plan.len()];
    let mut list = Vec::new();
    for i in 0..plan.len() {
        out[i].1 = home[i];
        if let Some(j) = plan.space.neighbours(i).find(|&j| are_apart(home[i], home[j])) {
            out[i] = (0, home[i], home[j]);
            list.push(i);
        }
    }
    let mut at = 0;
    while let Some(&i) = list.get(at) {
        at += 1;
        let (steps, _, there) = out[i];
        for j in plan.space.neighbours(i) {
            if out[j].0 == NO_BORDER && steps + 1 < NO_BORDER {
                out[j] = (steps + 1, out[i].1, there);
                list.push(j);
            }
        }
    }
    out
}

/// What lies at the border between two starts: a band `wide` steps wide with
/// ways through it. How far along the border a point is follows from its
/// distances to the two starts, after rttr-map-generator.
pub fn between(plan: &Plan, set: &Values, i: usize, wide: i32, wobble: i32) -> Between {
    let (steps, a, b) = plan.border[i];
    if steps == NO_BORDER || i32::from(steps) * 2 > wide + wide * wobble.abs() / 700 {
        return Between::Nothing;
    }
    let (a, b) = (plan.sites[a as usize], plan.sites[b as usize]);
    let half = i64::from(plan.space.distance(a, b) / 2);
    let mean = i64::from((plan.space.distance(a, i) + plan.space.distance(b, i)) / 2);
    let along = root(mean * mean - half * half);
    let whole = plan.spacing * STEP;
    let ways: &[i32] = match set.n("passes") {
        0 => &[],
        1 => &[0],
        2 => &[whole * 3 / 10],
        _ => &[0, whole * 45 / 100],
    };
    let open = set.n("pass_width") * STEP / 2;
    if ways.iter().any(|w| (along - w).abs() <= open) { Between::Pass } else { Between::Wall }
}
