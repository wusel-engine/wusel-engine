// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Roads with room for a flag at every second node. Computer players like them: many flags
//! mean many carriers.

use crate::State;
use crate::data::Quality;
use crate::geometry::{Dir, Pt};

/// How a node was reached.
#[derive(Clone, Copy, Default)]
struct Mark {
    /// Number of the search that touched it last.
    visited: u32,
    prev: u32,
    dir: u8,
}

/// Every node can be passed twice, after an even and after an odd number of steps.
#[derive(Default)]
pub struct FlaggedFinder {
    odd: Vec<Mark>,
    even: Vec<Mark>,
    visit: u32,
}

impl FlaggedFinder {
    /// A route for a new road, at most `max` steps. The ends are not checked. After every
    /// other step there is room for a flag, except next to the goal; no two of these places
    /// are neighbours, nor are they next to the ends. Room is what [`State::quality`] says,
    /// so another flag may be next to one of them.
    pub fn find(&mut self, state: &State, from: Pt, to: Pt, boats: bool, max: u32) -> Option<Vec<Dir>> {
        let size = state.world.size();
        if from == to {
            return Some(Vec::new());
        }
        if self.odd.len() != size.count() || self.visit == u32::MAX {
            self.odd = vec![Mark::default(); size.count()];
            self.even = self.odd.clone();
            self.visit = 0;
        }
        self.visit += 1;
        let visit = self.visit;
        let (start, goal) = (size.index(from) as u32, size.index(to) as u32);
        self.even[start as usize] = Mark { visited: visit, prev: start, dir: 0 };
        // Ring by ring, so the first way found is one of the shortest.
        let mut ring = vec![start];
        let mut flags = Vec::new();
        for steps in 1..=max {
            let to_even = steps % 2 == 0;
            let mut next_ring = Vec::new();
            for here in ring {
                if to_even {
                    self.flags_before(state, here, steps - 1, &mut flags);
                }
                let at = size.point(here as usize);
                for dir in Dir::W.around() {
                    let p = size.neighbour(at, dir);
                    let next = size.index(p) as u32;
                    let marks = if to_even { &self.even } else { &self.odd };
                    if marks[next as usize].visited == visit {
                        continue;
                    }
                    if next != goal {
                        let near = |&q: &Pt| size.distance(p, q) < 2;
                        if !state.road_node(p, boats)
                            || (to_even && !(boats || has_room(state, p)))
                            || (to_even && (near(&from) || near(&to) || flags.iter().any(near)))
                        {
                            continue;
                        }
                    }
                    let marks = if to_even { &mut self.even } else { &mut self.odd };
                    marks[next as usize] = Mark { visited: visit, prev: here, dir: dir as u8 };
                    if next == goal {
                        return Some(self.route(start, goal, steps));
                    }
                    next_ring.push(next);
                }
            }
            if next_ring.is_empty() {
                break;
            }
            ring = next_ring;
        }
        None
    }

    /// Where flags will stand on the way to `here`, which was reached after an odd number of
    /// steps.
    fn flags_before(&self, state: &State, here: u32, steps: u32, flags: &mut Vec<Pt>) {
        flags.clear();
        let mut at = here;
        for step in (2..steps).rev() {
            let marks = if step % 2 == 0 { &self.odd } else { &self.even };
            at = marks[at as usize].prev;
            if step % 2 == 0 {
                flags.push(state.world.size().point(at as usize));
            }
        }
    }

    fn route(&self, start: u32, goal: u32, steps: u32) -> Vec<Dir> {
        let (mut at, mut steps) = (goal, steps);
        let mut route = Vec::with_capacity(steps as usize);
        while at != start {
            let mark = if steps % 2 == 0 { self.even[at as usize] } else { self.odd[at as usize] };
            route.push(Dir::from_index(u32::from(mark.dir)));
            at = mark.prev;
            steps -= 1;
        }
        route.reverse();
        route
    }
}

fn has_room(state: &State, p: Pt) -> bool {
    let owner = state.world.owner(p);
    owner != 0 && state.quality(p, owner - 1) != Quality::Nothing
}
