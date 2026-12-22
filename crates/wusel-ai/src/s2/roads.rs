// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Planning roads: where a new one can go, with room for a flag at every second node, and how
//! far it is along the roads there are.
//!
//! Return to the Roots looks for a way to each flag around, one after the other. Here one
//! search spreads out from the start and meets all of them, the nearest first. It finds the
//! same roads and is much faster.

use super::View;
use std::cmp::Reverse;
use std::collections::BinaryHeap;
use wusel_s2::ObjId;
use wusel_s2::data::Quality;
use wusel_s2::geometry::{Dir, Pt, Size};
use wusel_s2::object::Blocking;
use wusel_s2::roads::RoadKind;

/// How far it is along the roads from one flag to all others. People walk, so boats do not
/// count.
pub struct Distances {
    by_slot: Vec<u32>,
    /// Flags that were looked at.
    pub looked_at: usize,
}

impl Distances {
    pub fn from(view: View, flag: ObjId) -> Self {
        let state = view.state();
        let mut found = Self { by_slot: Vec::new(), looked_at: 0 };
        let mut todo = BinaryHeap::from([Reverse((0, flag))]);
        found.offer(flag, 0);
        while let Some(Reverse((distance, id))) = todo.pop() {
            if found.to(id) != Some(distance) {
                continue;
            }
            found.looked_at += 1;
            for road in state.node(id).routes.into_iter().flatten() {
                let next = state.other_end(road, id);
                let road = state.road(road);
                let there = distance + road.route.len() as u32;
                if road.kind != RoadKind::Water && state.is_flag(next) && found.offer(next, there) {
                    todo.push(Reverse((there, next)));
                }
            }
        }
        found
    }

    fn offer(&mut self, id: ObjId, distance: u32) -> bool {
        if self.by_slot.len() <= id.slot() {
            self.by_slot.resize(id.slot() + 1, u32::MAX);
        }
        let better = distance < self.by_slot[id.slot()];
        if better {
            self.by_slot[id.slot()] = distance;
        }
        better
    }

    /// `None` if no road leads there.
    pub fn to(&self, flag: ObjId) -> Option<u32> {
        self.by_slot.get(flag.slot()).copied().filter(|&d| d != u32::MAX)
    }
}

/// A road that could be built.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    pub from: Pt,
    pub to: Pt,
    pub route: Vec<Dir>,
}

#[derive(Clone, Copy, Default)]
struct Node {
    /// Number of the search that was here last.
    search: u32,
    steps: u16,
    dir: u8,
}

/// Finds places for roads. Keeps its memory from one search to the next.
#[derive(Default)]
pub struct RoadFinder {
    /// Two for each node: reached after an even and after an odd number of steps.
    nodes: Vec<Node>,
    search: u32,
    todo: Vec<u32>,
    start: Pt,
    /// Nodes that were looked at since somebody has set this to zero.
    pub looked_at: usize,
}

impl RoadFinder {
    /// Spreads out from an own flag. `reached` is told every own flag that a road could lead
    /// to, with its length, the shortest first, and ends the search with `true`.
    /// `replaced`: nodes of a road that would be torn down before.
    pub fn spread(
        &mut self,
        view: View,
        start: Pt,
        longest: u32,
        replaced: &[Pt],
        mut reached: impl FnMut(Pt, u32) -> bool,
    ) {
        let (state, size) = (view.state(), view.size());
        if self.nodes.len() != size.count() * 2 || self.search == u32::MAX {
            self.nodes = vec![Node::default(); size.count() * 2];
            self.search = 0;
        }
        self.search += 1;
        self.start = start;
        self.todo.clear();
        self.todo.push(size.index(start) as u32 * 2);
        self.nodes[size.index(start) * 2] = Node { search: self.search, steps: 0, dir: 0 };
        let mut next = 0;
        while let Some(&here) = self.todo.get(next) {
            next += 1;
            let steps = self.nodes[here as usize].steps + 1;
            if u32::from(steps) > longest {
                break;
            }
            let place = size.point(here as usize / 2);
            for dir in Dir::ALL {
                let p = size.neighbour(place, dir);
                let both = size.index(p) * 2;
                let there = both + usize::from(steps % 2 == 1);
                if p == start || self.nodes[there].search == self.search {
                    continue;
                }
                self.looked_at += 1;
                if view.own_flag(p).is_some() {
                    let first = self.nodes[both ^ 1].search != self.search && self.nodes[both].search != self.search;
                    self.nodes[there] = Node { search: self.search, steps, dir: dir as u8 };
                    if first && steps > 1 && reached(p, steps.into()) {
                        self.looked_at += next;
                        return;
                    }
                    continue;
                }
                let ok = if replaced.contains(&p) {
                    state.blocking(p) == Blocking::None && state.world.reachable(p)
                } else {
                    state.world.inside_territory(p, Some(view.me() + 1)) && state.road_possible(p, false)
                };
                let flag_fits = || view.quality(p) != Quality::Nothing && self.is_apart(size, here as usize, p);
                if ok && (steps % 2 == 1 || flag_fits()) {
                    self.nodes[there] = Node { search: self.search, steps, dir: dir as u8 };
                    self.todo.push(there as u32);
                }
            }
        }
    }

    /// Is a node apart from every second node on the way to `at`? Flags cannot stand next
    /// to each other. It also keeps a road from crossing itself, which the rules refuse.
    fn is_apart(&self, size: Size, mut at: usize, p: Pt) -> bool {
        let mut place = size.point(at / 2);
        while self.nodes[at].steps > 0 {
            place = size.neighbour(place, Dir::from_index(self.nodes[at].dir.into()).opposite());
            at = size.index(place) * 2 + usize::from(at % 2 == 0);
            if at % 2 == 0 && size.distance(place, p) < 2 {
                return false;
            }
        }
        true
    }

    /// The way to a flag that the last search has reached.
    pub fn plan(&self, view: View, to: Pt) -> Option<Plan> {
        let size = view.size();
        let both = size.index(to) * 2;
        let reached = [both, both + 1].into_iter().filter(|&n| self.nodes.get(n).is_some_and(|n| n.search == self.search));
        let mut at = reached.min_by_key(|&n| self.nodes[n].steps)?;
        let mut place = to;
        let mut route = Vec::new();
        while self.nodes[at].steps > 0 {
            let dir = Dir::from_index(self.nodes[at].dir.into());
            route.push(dir);
            place = size.neighbour(place, dir.opposite());
            at = size.index(place) * 2 + usize::from(at % 2 == 0);
        }
        route.reverse();
        Some(Plan { from: self.start, to, route })
    }

    /// The best new road from a flag to a flag around it. `onwards` says how far it is from
    /// there to the goal (`None`: no way), `cost` what a road of this length and this way
    /// onwards costs; it must not fall with the length.
    pub fn best(
        &mut self,
        view: View,
        start: Pt,
        radius: u32,
        onwards: impl Fn(Pt) -> Option<u32>,
        cost: impl Fn(u32, u32) -> u32,
    ) -> Option<Plan> {
        let mut best: Option<(u32, Pt)> = None;
        self.spread(view, start, LONGEST, &[], |flag, length| {
            if best.is_some_and(|(least, _)| cost(length, 0) >= least) {
                return true;
            }
            if view.distance(start, flag) <= radius
                && let Some(rest) = onwards(flag)
                && best.is_none_or(|(least, _)| cost(length, rest) < least)
            {
                best = Some((cost(length, rest), flag));
            }
            false
        });
        self.plan(view, best?.1)
    }
}

/// Longest new road.
pub const LONGEST: u32 = 100;
