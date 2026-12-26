// Copyright (c) 2026 Marian (meue)
// Ported from monogameSettlers (https://github.com/meue/monogameSettlers), commit 95df2da3d0d2
// SPDX-License-Identifier: GPL-3.0-or-later AND MIT

//! King of the Hill: the middle of the map becomes a hill worth holding.
//!
//! From monogameSettlers: a heap of gold and weapons on the top, mountains
//! full of ore between the ways up, and a ring of swamp with one pass towards
//! each start, so that few soldiers can hold it. What is different here: the
//! hill grows with the number of players and shrinks on small maps, passes
//! that would lie side by side are moved apart, everything is as symmetric as
//! the map, and Settlers II has it as well (without the heap: its maps have no
//! goods on the ground).
//!
//! It is no step of its own, as the other things in the middle are none:
//! [`Hill::new`] claims the room when the land rises, [`build`] lays out
//! the ground at the end of the mountains, and the later steps ask
//! [`Hill::is_on`] and leave it alone.

use crate::num::{angle, cos, hash, sin};
use crate::plan::{Class, Plan};
use crate::space::STEP;
use wusel_map::doc::{Game, Resource};

/// Widths in steps.
struct Sizes {
    /// Radius of all of it: at least, usually, and for each player.
    least: i32,
    usual: i32,
    each: i32,
    /// The ring of swamp, the grass around it, and a way through.
    moat: i32,
    collar: i32,
    pass: i32,
    /// Grass between the mountains and the swamp, and beside a pass.
    gap: i32,
    side: i32,
    /// The least room on the top.
    top: i32,
    /// How high it is.
    height: i32,
}

const SMALL: Sizes = Sizes { least: 13, usual: 17, each: 3, moat: 3, collar: 2, pass: 4, gap: 2, side: 1, top: 3, height: 5 };
const LARGE: Sizes = Sizes { least: 30, usual: 41, each: 5, moat: 6, collar: 4, pass: 7, gap: 4, side: 3, top: 6, height: 24 };

/// A small one that got less room than it wants: everything closer together, so that the mountains
/// stay.
const TINY: Sizes = Sizes { pass: 3, collar: 1, gap: 1, side: 0, top: 2, ..SMALL };

impl Sizes {
    /// The radius that is right for so many passes.
    fn wanted(&self, passes: i32) -> i32 {
        self.usual.max(self.moat + self.collar + self.each * passes)
    }
}

/// Players for each middle of the map.
fn players(plan: &Plan, centres: &[usize]) -> i32 {
    plan.sites.len().div_ceil(centres.len().max(1)) as i32
}

fn sizes(plan: &Plan, hill: &Hill) -> &'static Sizes {
    match plan.has_triangles() {
        true if hill.r < SMALL.wanted(players(plan, &hill.centres)) => &TINY,
        true => &SMALL,
        false => &LARGE,
    }
}

/// A full turn, see [`sin`].
const TURN: i32 = 1024;

pub struct Hill {
    pub centres: Vec<usize>,
    /// Radius in steps, with the grass around the swamp.
    pub r: i32,
    /// By point: whether it belongs to the hill.
    on: Vec<bool>,
}

impl Hill {
    /// Room for a hill around the middle, `None` if there is not enough:
    /// `near` is the distance from there to the nearest start area.
    pub fn new(plan: &Plan, centres: &[usize], near: i32) -> Option<Hill> {
        let size = if plan.has_triangles() { &SMALL } else { &LARGE };
        let wanted = size.wanted(players(plan, centres));
        // two hills of a map that repeats itself must not touch
        let first = centres.first()?;
        let next = centres[1..].iter().map(|&c| plan.space.distance(*first, c) / STEP).filter(|d| *d > 3).min();
        let r = wanted.min(near).min(next.map_or(wanted, |d| d / 2 - 1));
        if r < size.least {
            return None;
        }
        let near = plan.near(centres, r);
        // what somebody has drawn there stays
        let free = |i: usize| plan.guide.as_ref().is_none_or(|g| g.is_plain(i));
        let on = (0..plan.len()).map(|i| near[i] <= r * STEP && free(i)).collect();
        Some(Hill { centres: centres.to_vec(), r, on })
    }

    pub fn is_on(&self, i: usize) -> bool {
        self.on[i]
    }

    /// The distance to the middle in sixteenths of a step.
    fn distance(&self, plan: &Plan, i: usize) -> i32 {
        self.centres.iter().map(|&c| plan.space.distance(c, i)).min().unwrap_or(i32::MAX)
    }

    /// Radius of the swamp's inner edge and of the top.
    fn rings(&self, size: &Sizes) -> (i32, i32) {
        let inner = self.r - size.moat - size.collar;
        (inner, (inner * 3 / 10).max(size.top))
    }
}

impl Plan {
    pub fn is_on_hill(&self, i: usize) -> bool {
        self.hill.as_ref().is_some_and(|h| h.is_on(i))
    }
}

/// The directions of the passes of one hill, sorted: towards the starts, but
/// never so close together that two players would share one.
fn passes(plan: &Plan, hill: &Hill, centre: usize) -> Vec<i32> {
    let size = sizes(plan, hill);
    let nearest = |s: usize| hill.centres.iter().map(|&c| plan.space.distance(c, s)).min();
    let own = plan.sites.iter().filter(|&&s| Some(plan.space.distance(centre, s)) == nearest(s));
    let mut out: Vec<i32> = own.map(|&s| { let (x, y) = plan.space.way(centre, s); angle(x, y) }).collect();
    out.sort_unstable();
    let n = out.len();
    if n < 2 {
        return out;
    }
    // a pass and as much swamp again beside it, at the inner edge
    let least = (size.pass * 2 * TURN * 7 / (hill.rings(size).0 * 44)).min(TURN * 9 / 10 / n as i32);
    for _ in 0..64 {
        let lack = |k: usize| {
            let next = if k + 1 < n { out[k + 1] } else { out[0] + TURN };
            (least - (next - out[k])).max(0)
        };
        // everybody at once, so that symmetric ones stay it
        let push: Vec<i32> = (0..n).map(|k| (lack((k + n - 1) % n) + 1) / 2 - (lack(k) + 1) / 2).collect();
        if push.iter().all(|&p| p == 0) {
            break;
        }
        out.iter_mut().zip(push).for_each(|(a, p)| *a += p);
    }
    out
}

/// Lays out the ground of the hill.
pub fn build(plan: &mut Plan, seed: u64) {
    let Some(hill) = plan.hill.take() else { return };
    let size = sizes(plan, &hill);
    let small = plan.has_triangles();
    let wobble = plan.noise_at(hash(seed, "hill"), "edges", if small { 5 } else { 12 }, 2, |i| hill.is_on(i));
    let (inner, top) = hill.rings(size);
    let (low, high) = ((top + if small { 1 } else { 2 }) * STEP, (inner - size.gap) * STEP);
    // as long as wide, or a little longer
    let half_length = (high - low) * 6 / 10;
    let ways: Vec<Vec<i32>> = hill.centres.iter().map(|&c| passes(plan, &hill, c)).collect();
    let mut rock = vec![false; plan.len()];
    for i in (0..plan.len()).filter(|&i| hill.is_on(i)) {
        let of = (0..hill.centres.len()).min_by_key(|&k| (plan.space.distance(hill.centres[k], i), k)).unwrap_or(0);
        let ((x, y), ways) = (plan.space.way(hill.centres[of], i), &ways[of]);
        // how far beside a line from the middle a point is, and how far along it, in sixteenths
        let beside = |a: i32| {
            let (c, s) = (i64::from(cos(a)), i64::from(sin(a)));
            (((x * s - y * c).abs() / 1024 / 16) as i32, ((x * c + y * s) / 1024 / 16) as i32)
        };
        let to_pass = ways.iter().map(|&a| beside(a)).filter(|b| b.1 > 0).map(|b| b.0).min().unwrap_or(i32::MAX);
        let d = plan.space.distance(hill.centres[of], i);
        // no perfect circles
        let wild = wobble[i].clamp(-600, 600) * STEP / 600;
        // halfway between two passes stands a mountain
        let halfway = (0..ways.len()).map(|k| {
            let next = if k + 1 < ways.len() { ways[k + 1] } else { ways[0] + TURN };
            (ways[k] + next) / 2
        });
        let to_mountain = halfway.map(beside).filter(|b| b.1 > 0).map(|b| b.0).min().unwrap_or(i32::MAX);
        let edge = (d - low).min(high - d).min(half_length - to_mountain).min(to_pass - (size.pass * STEP / 2 + size.side * STEP));
        rock[i] = edge + wild.min(0) > 0;
        let ring = d - inner * STEP - if small { 0 } else { wild };
        let is_moat = ring >= 0 && ring < size.moat * STEP && to_pass > size.pass * STEP / 2;
        plan.class[i] = if is_moat { Class::Swamp } else { Class::Grass };
    }
    // nothing too small for a mine
    plan.drop_small(&mut rock, if small { 7 } else { 40 });
    for i in 0..plan.len() {
        if rock[i] {
            plan.class[i] = Class::Mountain;
        }
    }
    plan.hill = Some(hill);
}

/// For the heights: how much of the usual hills there is at a point, in
/// percent, and how much higher it is, in sixteenths.
pub fn rise(plan: &Plan, i: usize) -> (i32, i32) {
    let Some(hill) = &plan.hill else { return (100, 0) };
    let size = sizes(plan, hill);
    let foot = (hill.r + hill.r / 5) * STEP;
    let (inner, top) = hill.rings(size);
    let d = hill.distance(plan, i);
    if d >= foot {
        return (100, 0);
    }
    // from the foot (0) to the level top (1000), soft at both ends
    let up = ((foot - d) * 1000 / (foot - top * STEP)).min(1000);
    let soft = up * up / 1000 * (3000 - 2 * up) / 1000;
    let in_moat = d >= inner * STEP && plan.class[i] == Class::Swamp;
    ((1000 - up) / 10, size.height * 16 * soft / 1000 - if in_moat { size.height * 2 } else { 0 })
}

/// What the mountains of the hill hold, in percent.
fn veins(game: Game) -> [(Resource, usize); 3] {
    let third = if game == Game::S3 { Resource::Gems } else { Resource::Iron };
    [(Resource::Gold, 45), (third, 20), (Resource::Coal, 35)]
}

/// Fills the mountains of the hill: every point, and as much as it can hold.
pub fn fill(plan: &mut Plan, ground: &[bool], seed: u64) {
    let Some(hill) = &plan.hill else { return };
    let mut cells: Vec<usize> = (0..plan.len()).filter(|&i| hill.is_on(i) && ground[i]).collect();
    let small = plan.has_triangles();
    let place = plan.noise_at(hash(seed, "hill"), "veins", if small { 3 } else { 7 }, 2, |i| hill.is_on(i));
    cells.sort_unstable_by_key(|&i| (place[i], plan.space.first(i), i));
    let all = cells.len();
    let (mut at, mut part) = (0, 0);
    for (ore, share) in veins(plan.game()) {
        part += share;
        while at < all && (at < all * part / 100 || at > 0 && plan.space.first(cells[at]) == plan.space.first(cells[at - 1])) {
            plan.resource[cells[at]] = ore.value(plan.rules.most as u8);
            at += 1;
        }
    }
}

/// The heap on the top: piles, one kind after the other.
pub fn hoard(game: Game) -> &'static [&'static str] {
    match game {
        Game::S4 => &["s4:goldbar", "s4:sword", "s4:goldbar", "s4:bow", "s4:goldbar", "s4:sword", "s4:armor"],
        Game::S3 => &["s3:gold", "s3:sword", "s3:gold", "s3:bow", "s3:gold", "s3:sword", "s3:spear"],
        _ => &[],
    }
}

/// How far the heap reaches, in steps, and how much a pile has.
pub const HOARD: (i32, u16) = (4, 8);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::space::FAR;
    use crate::{Generator, Note, Recipe};

    fn made(game: Game, players: i32, style: &str, more: &[(&str, &str)]) -> Plan {
        let mut r = Recipe::new(game, &format!("{style} {players}"));
        let size = if game == Game::S2 { 104 + players * 12 } else { 320 + players * 32 };
        for (id, v) in [("players", players), ("size", size)] {
            r.set(id, v).unwrap();
        }
        for (id, v) in [("middle", "hill"), ("style", style)].iter().chain(more) {
            r.set_text(id, v).unwrap();
        }
        let mut g = Generator::new(&r).unwrap();
        while g.step() {}
        assert!(!g.plan.notes.iter().any(|n| matches!(n, Note::NoRoom(_))), "{game:?} {style} {players}: {:?}", g.plan.notes);
        g.plan
    }

    /// The parts of the swamp's ring one can walk through: their number, and whether one of them is
    /// no pass.
    fn openings(plan: &Plan) -> (usize, bool) {
        let hill = plan.hill.as_ref().unwrap();
        let size = sizes(plan, &hill);
        // without the edges, which are no perfect circles
        let edge = if plan.has_triangles() { 0 } else { STEP * 3 / 2 };
        let ring = hill.rings(size).0 * STEP + edge..(hill.rings(size).0 + size.moat) * STEP - edge;
        let d = (ring.start + ring.end) / 2;
        let of = |c: usize| passes(plan, hill, c).into_iter().filter_map(move |a| plan.space.go(c, cos(a) * d / 64, sin(a) * d / 64));
        let ways: Vec<usize> = hill.centres.iter().flat_map(|&c| of(c)).collect();
        let open = |i: usize| ring.contains(&hill.distance(plan, i)) && plan.class[i] != Class::Swamp;
        let mut seen = vec![false; plan.len()];
        let (mut through, mut hole) = (0, false);
        for from in (0..plan.len()).filter(|&i| open(i)) {
            if seen[from] {
                continue;
            }
            seen[from] = true;
            let (mut group, mut next) = (vec![from], 0);
            while next < group.len() {
                for j in plan.space.neighbours(group[next]) {
                    if open(j) && !std::mem::replace(&mut seen[j], true) {
                        group.push(j);
                    }
                }
                next += 1;
            }
            let far = |i: &usize| hill.distance(plan, *i);
            if group.iter().any(|i| far(i) < ring.start + STEP) && group.iter().any(|i| far(i) >= ring.end - STEP) {
                through += 1;
                hole |= !ways.iter().any(|w| group.contains(w));
            }
        }
        (through, hole)
    }

    #[test]
    fn everybody_has_a_pass() {
        let styles = ["continent", "lakes", "inland_sea", "valleys", "pangaea", "rivers"];
        // small ones have the least room, so they get every kind of land
        let all = |players: [i32; 3]| styles.iter().flat_map(|s| players.map(|n| (n, *s))).collect::<Vec<_>>();
        let some = || (2..=12).step_by(2).map(|n| (n, styles[(n / 2) as usize % styles.len()])).collect::<Vec<_>>();
        let games = [(Game::S2, all([2, 4, 6])), (Game::S3, some()), (Game::S4, some())];
        std::thread::scope(|s| {
            for (game, maps) in games {
                s.spawn(move || {
                    for (players, style) in maps {
                        let plan = made(game, players, style, &[]);
                        let what = format!("{game:?} {style} {players}");
                        assert_eq!(openings(&plan), (plan.sites.len(), false), "{what}");
                        let hill = plan.hill.as_ref().unwrap();
                        for &s in &plan.starts {
                            assert_ne!(plan.walk(&[s], FAR)[hill.centres[0]], FAR, "{what}: no way up");
                            assert!(!plan.is_on_hill(s), "{what}: a start on the hill");
                        }
                        let ores: Vec<(Resource, u8)> = (0..plan.len()).filter(|&i| hill.is_on(i)).filter_map(|i| plan.ore(i)).collect();
                        for (ore, _) in veins(game) {
                            let n = ores.iter().filter(|o| o.0 == ore && i32::from(o.1) == plan.rules.most).count();
                            assert!(n >= if game == Game::S2 { 3 } else { 30 }, "{what}: {n} full places of {ore:?}");
                        }
                        let heap = plan.things.iter().filter(|t| hill.distance(&plan, t.0) <= (HOARD.0 + 1) * STEP).count();
                        assert!(game == Game::S2 || (12..30).contains(&heap), "{what}: {heap} piles");
                        let high = plan.height[hill.centres[0]];
                        assert!(plan.space.around(hill.centres[0], 2).iter().all(|&j| plan.height[j] == high), "{what}: not level");
                        assert!(plan.starts.iter().all(|&s| plan.height[s] < high), "{what}: no hill");
                    }
                });
            }
        });
    }

    #[test]
    fn it_is_as_symmetric_as_the_map() {
        for (game, word, players) in [(Game::S3, "half_turn", 4), (Game::S4, "third_turns", 3), (Game::S4, "diagonal", 4), (Game::S2, "half_turn", 2)] {
            let plan = made(game, players, "continent", &[("symmetry", word)]);
            assert!((0..plan.len()).all(|i| plan.space.orbit(i).iter().all(|&j| plan.class[i] == plan.class[j] && plan.resource[i] == plan.resource[j])));
            assert_eq!(openings(&plan), (plan.sites.len(), false), "{word}");
        }
    }

    #[test]
    fn walls_and_islands() {
        // behind walls without a gap the only way to the others goes over the hill
        let plan = made(Game::S4, 4, "lakes", &[("frontier", "mountains"), ("passes", "0"), ("water", "25")]);
        assert_eq!(openings(&plan), (4, false));
        let centre = plan.hill.as_ref().unwrap().centres[0];
        assert!(plan.starts.iter().all(|&s| plan.walk(&[s], FAR)[centre] != FAR));
        // an island of its own
        let plan = made(Game::S3, 4, "islands", &[("size", "640")]);
        let (lands, _) = plan.lands();
        assert!(plan.starts.iter().all(|&s| lands[s] != lands[plan.hill.as_ref().unwrap().centres[0]]));
    }
}
