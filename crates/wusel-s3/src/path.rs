// Copyright (c) 2015 - 2017
//
// Ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
//
// SPDX-License-Identifier: GPL-3.0-or-later AND MIT

//! Finding the way: A* over the tiles, with the costs and the order of
//! JSettlers, so that settlers take the same ways.

use crate::geo::{Pos, at, grid_distance};
use crate::ground::{Ground, Standing};
use crate::kinds::{Landscape, Passage};
use serde::{Deserialize, Serialize};
use std::cell::RefCell;

/// Around the walker, tiles somebody stands on cost more.
pub const NEAR: i32 = 10;
/// Costs count in halves, so that all of them are whole numbers.
const STEP: u32 = 2;
const STEP_ONTO_SOMEBODY: u32 = 3;

/// The way to a place, without the place where it begins.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Path {
    steps: Vec<Pos>,
    /// Steps already taken.
    done: u32,
}

impl Path {
    pub fn new(steps: Vec<Pos>) -> Self {
        Path { steps, done: 0 }
    }

    pub fn to(p: Pos) -> Self {
        Path::new(vec![p])
    }

    /// The step `n` steps ahead; 0 is the next one.
    pub fn ahead(&self, n: usize) -> Option<Pos> {
        self.steps.get(self.done as usize + n).copied()
    }

    pub fn next(&self) -> Option<Pos> {
        self.ahead(0)
    }

    pub fn target(&self) -> Option<Pos> {
        self.steps.last().copied()
    }

    pub fn remaining(&self) -> usize {
        self.steps.len() - self.done as usize
    }

    pub fn advance(&mut self) {
        self.done = (self.done + 1).min(self.steps.len() as u32);
    }

    /// The steps still to go.
    pub fn rest(&self) -> &[Pos] {
        &self.steps[self.done as usize..]
    }

    /// Replaces the next `count` steps by others.
    pub fn detour(&mut self, count: usize, steps: &[Pos]) {
        let rest = self.rest();
        let mut new = steps.to_vec();
        new.extend_from_slice(&rest[count.min(rest.len())..]);
        *self = Path::new(new);
    }
}

/// Who is looking for a way.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Walker {
    pub pos: Pos,
    pub player: u8,
    /// May not leave the land of its player.
    pub own_ground: bool,
    pub ship: bool,
    /// Too large for mountains and for places right beside trees, stones and
    /// houses.
    pub large: bool,
}

impl Walker {
    /// Whether the walker can never go to this place.
    pub fn is_blocked(&self, g: &dyn Ground, p: Pos) -> bool {
        if self.ship {
            // the water under a dock is land
            return !g.inside(p) || g.passage(p) != Passage::Sea;
        }
        g.is_blocked(p) || (self.own_ground && g.owner(p) != Some(self.player)) || (self.large && is_narrow(g, p))
    }

    /// Whoever stands where they may not be can leave over other such places,
    /// but what is large does not go through trees and houses then.
    fn may_leave_over(&self, g: &dyn Ground, p: Pos) -> bool {
        !self.large || !g.is_blocked(p)
    }
}

fn is_narrow(g: &dyn Ground, p: Pos) -> bool {
    use Landscape::{Gravel, Mountain, MountainBorder, SnowBorderOuter};
    matches!(g.landscape(p), Mountain | MountainBorder | Gravel | SnowBorderOuter)
        || p.neighbours().into_iter().any(|q| g.inside(q) && g.is_blocked(q))
}

/// A large walker who found no way over so many tiles, or over a sixteenth of a larger map, gives
/// up: what connects people may be too narrow for it, and nothing tells that before.
const MOST_TILES: u32 = 100_000;

/// After so many tiles without a way the search asks whether the goal is shut in: else it would
/// go over the whole continent, only to find that out.
const DOUBT: u32 = 4096;

thread_local! {
    static FINDER: RefCell<PathFinder> = RefCell::default();
}

/// With the working memory of this thread, whatever match it is for.
pub(crate) fn with_finder<A>(find: impl FnOnce(&mut PathFinder) -> A) -> A {
    FINDER.with_borrow_mut(find)
}

/// Finds ways. Only holds working memory, nothing of the game's state: what is found does not
/// depend on earlier searches.
#[derive(Clone, Debug, Default)]
pub struct PathFinder {
    /// Marks the tiles seen in the current search.
    turn: u32,
    nodes: Vec<Node>,
    /// Open tiles by estimated length of the way, modulo 4: (tile, cost).
    buckets: [Vec<(u32, u32)>; 4],
    /// Around the goal: tiles and marks of what is in there. Without marks between searches.
    yard: Vec<Pos>,
    in_yard: Vec<u64>,
    /// Tiles looked at in the last search.
    pub(crate) work: u32,
}

#[derive(Clone, Copy, Debug, Default)]
struct Node {
    turn: u32,
    closed: bool,
    cost: u32,
    parent: u32,
}

impl PathFinder {
    /// The way from `from` to `to`; `None` if there is none or it is empty.
    /// `walker.pos` is where the walker stands now, which may be elsewhere.
    pub fn find(&mut self, g: &dyn Ground, walker: Walker, from: Pos, to: Pos) -> Option<Path> {
        self.find_within(g, walker, from, to, u32::MAX)
    }

    /// The same, but gives up after `most` tiles.
    pub fn find_within(&mut self, g: &dyn Ground, walker: Walker, from: Pos, to: Pos, most: u32) -> Option<Path> {
        self.work = 0;
        if from == to || !g.inside(from) || walker.is_blocked(g, to) || !g.connected(from, to, walker.ship) {
            return None;
        }
        let (width, height) = g.size();
        let index = |p: Pos| (p.x as i32 + p.y as i32 * width) as u32;
        let place = |i: u32| at(i as i32 % width, i as i32 / width);
        let count = (width * height) as usize;
        if self.nodes.len() != count || self.turn == u32::MAX {
            self.nodes = vec![Node::default(); count];
            self.turn = 0;
        }
        self.turn += 1;
        self.buckets.iter_mut().for_each(Vec::clear);

        let guess = |p: Pos| STEP * p.distance(to) as u32;
        let bucket = |cost: u32, p: Pos| ((cost + guess(p)) / STEP % 4) as usize;
        let (start, goal) = (index(from), index(to));
        // someone who stands in a blocked place may leave it over blocked tiles
        let start_blocked = walker.is_blocked(g, from);
        let most = if walker.large { most.min(MOST_TILES.max(count as u32 / 16)) } else { most };
        self.nodes[start as usize] = Node { turn: self.turn, closed: false, cost: 0, parent: start };
        let mut current = bucket(0, from);
        self.buckets[current].push((start, 0));

        loop {
            let Some((tile, cost)) = self.buckets[current].pop() else {
                current = (1..4).map(|n| (current + n) % 4).find(|&b| !self.buckets[b].is_empty())?;
                continue;
            };
            let node = &mut self.nodes[tile as usize];
            if node.closed || node.cost != cost {
                continue; // a cheaper way here was found meanwhile
            }
            node.closed = true;
            if tile == goal {
                return Some(self.trace(goal, start, place));
            }
            if self.work == most || self.work == DOUBT && !start_blocked && self.is_shut_in(g, walker, from, to) {
                return None;
            }
            self.work += 1;
            let here = place(tile);
            let here_blocked = start_blocked && walker.is_blocked(g, here);
            let near = grid_distance(here.x as i32 - walker.pos.x as i32, here.y as i32 - walker.pos.y as i32) <= NEAR;
            for next in here.neighbours() {
                if !g.inside(next) {
                    continue;
                }
                if walker.is_blocked(g, next) && !(here_blocked && walker.may_leave_over(g, next)) {
                    continue;
                }
                let i = index(next) as usize;
                let seen = self.nodes[i].turn == self.turn;
                if seen && self.nodes[i].closed {
                    continue;
                }
                let occupied = near && g.standing(next) != Standing::Nobody;
                let cost = cost + if occupied { STEP_ONTO_SOMEBODY } else { STEP };
                if !seen || cost < self.nodes[i].cost {
                    self.nodes[i] = Node { turn: self.turn, closed: false, cost, parent: tile };
                    self.buckets[bucket(cost, next)].push((i as u32, cost));
                }
            }
        }
    }

    /// Whether the goal lies in a small place without a way out, and `from` elsewhere. Both are
    /// places where the walker may be.
    fn is_shut_in(&mut self, g: &dyn Ground, walker: Walker, from: Pos, goal: Pos) -> bool {
        let width = g.size().0;
        let bit = |p: Pos| {
            let i = (p.x as i32 + p.y as i32 * width) as usize;
            (i / 64, 1u64 << (i % 64))
        };
        self.in_yard.resize(self.nodes.len().div_ceil(64), 0);
        self.yard.push(goal);
        self.in_yard[bit(goal).0] |= bit(goal).1;
        let (mut next, mut open) = (0, false);
        while let Some(&here) = self.yard.get(next) {
            next += 1;
            if here == from || self.yard.len() > DOUBT as usize {
                open = true;
                break;
            }
            for p in here.neighbours() {
                if g.inside(p) && self.in_yard[bit(p).0] & bit(p).1 == 0 && !walker.is_blocked(g, p) {
                    self.in_yard[bit(p).0] |= bit(p).1;
                    self.yard.push(p);
                }
            }
        }
        for p in self.yard.drain(..) {
            self.in_yard[bit(p).0] = 0;
        }
        !open
    }

    fn trace(&self, goal: u32, start: u32, place: impl Fn(u32) -> Pos) -> Path {
        let mut steps = Vec::new();
        let mut tile = goal;
        while tile != start {
            steps.push(place(tile));
            tile = self.nodes[tile as usize].parent;
        }
        steps.reverse();
        Path::new(steps)
    }
}

/// Sine of `angle` (65536 is a full turn), times 4096. An approximation
/// that is exact enough to scatter places in a circle.
pub fn sine(angle: u32) -> i64 {
    const HALF: i64 = 32768;
    let a = (angle % 65536) as i64;
    let (a, sign) = if a >= HALF { (a - HALF, -1) } else { (a, 1) };
    let t = a * (HALF - a);
    sign * 4096 * 16 * t / (5 * HALF * HALF - 4 * t)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::land::{S3Ground, Tile};

    fn walker(pos: Pos) -> Walker {
        Walker { pos, player: 0, own_ground: false, ship: false, large: false }
    }

    fn check(land: &S3Ground, from: Pos, path: &Path) {
        let mut at = from;
        for &p in path.rest() {
            assert_eq!(at.distance(p), 1);
            assert!(!land.is_blocked(p));
            at = p;
        }
    }

    #[test]
    fn straight_and_around_a_wall() {
        let mut land = S3Ground::new(60, 60, 1, |_| Tile::default());
        let mut finder = PathFinder::default();
        let (a, b) = (at(10, 10), at(30, 20));
        let path = finder.find(&land, walker(a), a, b).unwrap();
        assert_eq!(path.remaining() as i32, a.distance(b));
        check(&land, a, &path);
        for y in 0..50 {
            land.set_blocked(at(20, y), true, true);
        }
        let path = finder.find(&land, walker(a), a, b).unwrap();
        assert!(path.remaining() > 40);
        check(&land, a, &path);
        for y in 50..60 {
            land.set_blocked(at(20, y), true, true);
        }
        assert_eq!(finder.find(&land, walker(a), a, b), None);
        assert_eq!(finder.find(&land, walker(a), a, a), None);
    }

    #[test]
    fn a_goal_that_is_shut_in() {
        let mut land = S3Ground::new(300, 300, 1, |_| Tile::default());
        let (from, goal) = (at(20, 20), at(200, 200));
        let fence = |land: &mut S3Ground, on: bool| {
            crate::geo::rings(goal, 9, 10).for_each(|p| land.set_blocked(p, on, on));
        };
        fence(&mut land, true);
        let mut finder = PathFinder::default();
        assert_eq!(finder.find(&land, walker(from), from, goal), None);
        assert_eq!(finder.work, DOUBT, "not the whole land");
        // both in the same yard, and out of it
        assert!(finder.find(&land, walker(goal), at(196, 200), goal).is_some());
        assert_eq!(finder.find(&land, walker(goal), goal, from), None);
        fence(&mut land, false);
        assert!(finder.find(&land, walker(from), from, goal).is_some());
        assert!(finder.in_yard.iter().all(|m| *m == 0) && finder.yard.is_empty());
        // whoever gives up earlier
        (0..300).filter(|y| *y != 290).for_each(|y| land.set_blocked(at(100, y), true, true));
        let (a, b) = (at(95, 100), at(105, 100));
        assert!(finder.find(&land, walker(a), a, b).is_some());
        assert_eq!(finder.find_within(&land, walker(a), a, b, 2000), None);
        assert_eq!(finder.work, 2000);
    }

    /// Asking whether the goal is shut in changes nothing about what is found.
    #[test]
    fn doubts_do_not_hide_a_way() {
        let mut rng = crate::rng::Rng::new(3);
        let mut finder = PathFinder::default();
        for _ in 0..30 {
            let mut land = S3Ground::new(140, 140, 1, |_| Tile::default());
            for y in 0..140 {
                for x in 0..140 {
                    if rng.below(100) < 38 {
                        land.set_blocked(at(x, y), true, true);
                    }
                }
            }
            let mut place = || (0..).map(|_| at(rng.below(140) as i32, rng.below(140) as i32)).find(|p| !land.is_blocked(*p)).unwrap();
            let (a, b) = (place(), place());
            let (mut reached, mut todo) = (std::collections::BTreeSet::from([(a.x, a.y)]), vec![a]);
            while let Some(p) = todo.pop() {
                todo.extend(p.neighbours().into_iter().filter(|q| land.inside(*q) && !land.is_blocked(*q) && reached.insert((q.x, q.y))));
            }
            assert_eq!(finder.find(&land, walker(a), a, b).is_some(), a != b && reached.contains(&(b.x, b.y)));
        }
    }

    #[test]
    fn leaves_blocked_ground_but_does_not_enter_it() {
        let mut land = S3Ground::new(40, 40, 1, |_| Tile::default());
        for p in crate::geo::rings(at(20, 20), 0, 3) {
            land.set_blocked(p, true, true);
        }
        let mut finder = PathFinder::default();
        let (inside, outside) = (at(20, 20), at(30, 30));
        assert!(finder.find(&land, walker(inside), inside, outside).is_some());
        assert!(finder.find(&land, walker(outside), outside, inside).is_none());
    }

    #[test]
    fn what_is_large_needs_room() {
        let mut land = S3Ground::new(60, 60, 1, |p| {
            let landscape = if p.x >= 50 { Landscape::Mountain } else { Landscape::Grass };
            Tile { landscape, ..Tile::default() }
        });
        // a wall with a hole of one tile
        for y in (0..60).filter(|&y| y != 30) {
            land.set_blocked(at(25, y), true, true);
        }
        let (a, b) = (at(10, 30), at(40, 30));
        let mut finder = PathFinder::default();
        let large = |pos| Walker { large: true, ..walker(pos) };
        assert!(finder.find(&land, walker(a), a, b).is_some());
        assert_eq!(finder.find(&land, large(a), a, b), None);
        assert_eq!(finder.find(&land, large(b), b, at(55, 30)), None);
        for y in 28..33 {
            land.set_blocked(at(25, y), false, false);
        }
        let path = finder.find(&land, large(a), a, b).unwrap();
        assert!(path.rest().iter().all(|&p| !large(p).is_blocked(&land, p)));
        // it gets away from a wall, but not through it
        let beside = at(26, 10);
        assert!(large(beside).is_blocked(&land, beside));
        let path = finder.find(&land, large(beside), beside, b).unwrap();
        check(&land, beside, &path);
    }

    #[test]
    fn walks_around_others_nearby() {
        let mut land = S3Ground::new(40, 40, 1, |_| Tile::default());
        let (a, b) = (at(5, 20), at(15, 20));
        for x in 7..9 {
            land.set_standing(at(x, 20), Standing::Other(1));
        }
        let path = PathFinder::default().find(&land, walker(a), a, b).unwrap();
        assert!(path.rest().iter().filter(|&&p| land.standing(p) != Standing::Nobody).count() <= 1);
    }

    #[test]
    fn detours() {
        let mut p = Path::new((1..=5).map(|x| at(x, 0)).collect());
        p.advance();
        p.detour(1, &[at(9, 9), at(8, 8)]);
        assert_eq!(p.rest(), [at(9, 9), at(8, 8), at(3, 0), at(4, 0), at(5, 0)]);
        assert_eq!((p.remaining(), p.target()), (5, Some(at(5, 0))));
    }

    #[test]
    fn sines() {
        for (angle, expected) in [(0, 0), (16384, 4096), (32768, 0), (49152, -4096)] {
            assert_eq!(sine(angle), expected);
        }
        assert!((sine(8192) - 2896).abs() < 20);
    }
}
