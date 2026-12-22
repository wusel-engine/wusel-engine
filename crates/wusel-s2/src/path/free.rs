// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! A* across open land, with a binary heap as in Return to the Roots: the order of equal
//! nodes decides which of several shortest ways is taken.

use crate::State;
use crate::geometry::{Dir, Pt};
use crate::object::{Blocking, Kind};

#[derive(Clone, Copy, Default)]
struct Node {
    /// Number of the search that touched the node last.
    visited: u32,
    /// Position in the heap, `GONE` when it was taken out.
    place: u32,
    prev: u32,
    /// Steps from the start.
    distance: u32,
    /// Straight distance to the goal.
    rest: u32,
    dir: u8,
}

const GONE: u32 = u32::MAX;
const NO_NODE: u32 = u32::MAX;

#[derive(Default)]
pub struct FreeFinder {
    nodes: Vec<Node>,
    /// (estimate, node)
    heap: Vec<(u32, u32)>,
    visit: u32,
}

impl FreeFinder {
    /// `node_ok` is asked for every node but the start and the goal, `step_ok` for every
    /// step.
    pub fn find(
        &mut self,
        state: &State,
        from: Pt,
        to: Pt,
        max: u32,
        first: Dir,
        node_ok: impl Fn(Pt) -> bool,
        step_ok: impl Fn(Pt, Dir) -> bool,
    ) -> Option<Vec<Dir>> {
        let size = state.world.size();
        if self.nodes.len() != size.count() || self.visit == u32::MAX {
            self.nodes = vec![Node::default(); size.count()];
            self.visit = 0;
        }
        self.visit += 1;
        self.heap.clear();
        let (start, goal) = (size.index(from) as u32, size.index(to) as u32);
        let rest = size.distance(from, to);
        self.nodes[start as usize] =
            Node { visited: self.visit, place: 0, prev: NO_NODE, distance: 0, rest, dir: 0 };
        self.push(start);
        while let Some(best) = self.pop() {
            let Node { distance, prev, .. } = self.nodes[best as usize];
            if best == goal {
                return Some(self.route(best));
            }
            if distance >= max {
                continue;
            }
            let here = size.point(best as usize);
            for dir in first.around() {
                let p = size.neighbour(here, dir);
                let next = size.index(p) as u32;
                if next == prev {
                    continue;
                }
                let node = self.nodes[next as usize];
                if node.visited == self.visit {
                    if distance + 1 < node.distance && step_ok(here, dir) {
                        let node = &mut self.nodes[next as usize];
                        node.distance = distance + 1;
                        node.prev = best;
                        node.dir = dir as u8;
                        match node.place {
                            GONE => self.push(next),
                            place => self.rise(place as usize, next),
                        }
                    }
                } else if (next == goal || node_ok(p)) && step_ok(here, dir) {
                    self.nodes[next as usize] = Node {
                        visited: self.visit,
                        place: 0,
                        prev: best,
                        distance: distance + 1,
                        rest: size.distance(p, to),
                        dir: dir as u8,
                    };
                    self.push(next);
                }
            }
        }
        None
    }

    fn route(&self, goal: u32) -> Vec<Dir> {
        let mut route = Vec::with_capacity(self.nodes[goal as usize].distance as usize);
        let mut at = goal;
        while self.nodes[at as usize].prev != NO_NODE {
            let node = self.nodes[at as usize];
            route.push(Dir::from_index(u32::from(node.dir)));
            at = node.prev;
        }
        route.reverse();
        route
    }

    fn estimate(&self, node: u32) -> u32 {
        self.nodes[node as usize].distance + self.nodes[node as usize].rest
    }

    fn push(&mut self, node: u32) {
        self.heap.push((self.estimate(node), node));
        self.rise(self.heap.len() - 1, node);
    }

    /// Moves a node up after its estimate went down.
    fn rise(&mut self, mut place: usize, node: u32) {
        let key = self.estimate(node);
        self.heap[place].0 = key;
        while place > 0 {
            let parent = (place - 1) / 2;
            if key >= self.heap[parent].0 {
                break;
            }
            self.nodes[self.heap[parent].1 as usize].place = place as u32;
            self.heap.swap(parent, place);
            place = parent;
        }
        self.nodes[node as usize].place = place as u32;
    }

    fn pop(&mut self) -> Option<u32> {
        let (_, best) = *self.heap.first()?;
        self.nodes[best as usize].place = GONE;
        let last = self.heap.pop()?;
        let size = self.heap.len();
        if size == 0 {
            return Some(best);
        }
        let mut place = 0;
        loop {
            let (left, right) = (2 * place + 1, 2 * place + 2);
            if left >= size {
                break;
            }
            let key = self.heap[left].0;
            let down = if key < last.0 && (right >= size || key < self.heap[right].0) {
                left
            } else if right < size && self.heap[right].0 < last.0 {
                right
            } else {
                break;
            };
            self.heap[place] = self.heap[down];
            self.nodes[self.heap[place].1 as usize].place = place as u32;
            place = down;
        }
        self.heap[place] = last;
        self.nodes[last.1 as usize].place = place as u32;
        Some(best)
    }

    pub fn on_foot(&mut self, state: &State, from: Pt, to: Pt, max: u32, vary: bool) -> Option<Vec<Dir>> {
        let first = if vary {
            Dir::from_index((state.world.index(from) as u32).wrapping_mul(state.events.now()))
        } else {
            Dir::W
        };
        self.find(state, from, to, max, first, |p| state.person_node(p), |p, d| state.person_step(p, d))
    }

    /// A way for a new road; the ends are not checked.
    pub fn for_road(&mut self, state: &State, from: Pt, to: Pt, boats: bool, max: u32) -> Option<Vec<Dir>> {
        let node_ok = |p| state.world.inside_territory(p, None) && state.road_possible(p, boats);
        self.find(state, from, to, max, Dir::W, node_ok, |_, _| true)
    }

    /// Is there any way over land? Rocks and ruins stay for ever, but whatever else stands in
    /// the way may be gone one day.
    pub fn land_connects(&mut self, state: &State, from: Pt, to: Pt, max: u32) -> bool {
        let rock = |p| {
            let object = state.object_at(p).and_then(|id| state.obj(id));
            object.is_some_and(|o| matches!(&o.kind, Kind::Decoration(d) if d.blocking() != Blocking::None))
        };
        let safe = |p, d| !state.world.beside(p, d).iter().any(|s| s.allows == crate::ground::Use::Danger);
        self.find(state, from, to, max, Dir::W, |p| !rock(p) && state.world.reachable(p), safe).is_some()
    }

    /// Can a route found earlier still be walked, from step `done` on, starting at `p`?
    /// Returns where it leads.
    pub fn route_still_ok(state: &State, mut p: Pt, route: &[Dir], done: usize) -> Option<Pt> {
        for (i, &dir) in route.iter().enumerate().skip(done) {
            if !state.person_step(p, dir) {
                return None;
            }
            p = state.world.next(p, dir);
            if i + 1 < route.len() && !state.person_node(p) {
                return None;
            }
        }
        Some(p)
    }
}
