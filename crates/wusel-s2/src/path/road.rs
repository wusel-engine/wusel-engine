// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! The way along roads, for people and goods.

use crate::State;
use crate::arena::ObjId;
use crate::geometry::{Dir, Pt};
use crate::object::Kind;
use crate::roads::RoadKind;
use crate::wares::Next;

/// Who travels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Traveller {
    /// People do not take boats.
    Person,
    /// Goods take every road, but rather not the crowded ones.
    Ware,
    /// Only asks whether there is a way at all, boats included.
    Anyone,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RoadWay {
    pub length: u32,
    pub first: Next,
    /// The first node on the way after the start.
    pub node: ObjId,
    /// The harbour the voyage leads to, when the first step is one.
    pub harbor: Option<Pt>,
}

#[derive(Clone, Copy)]
struct Node {
    visited: u32,
    id: ObjId,
    prev: Option<ObjId>,
    first: Next,
    cost: u32,
    rest: u32,
}

#[derive(Default)]
pub struct RoadFinder {
    /// By slot of the object.
    nodes: Vec<Option<Node>>,
    /// Unsorted, as in Return to the Roots: the first of the best is taken, and the last
    /// one moves to its place. That decides between ways of equal length. The estimate of the
    /// whole way stands next to each, because the search for the best one takes most of the
    /// time.
    todo: Vec<(u32, ObjId)>,
    visit: u32,
}

impl RoadFinder {
    pub fn find(
        &mut self,
        state: &State,
        start: ObjId,
        goal: ObjId,
        who: Traveller,
        max: u32,
        without: Option<ObjId>,
    ) -> Option<RoadWay> {
        if start == goal {
            return Some(RoadWay { length: 0, first: Next::None, node: start, harbor: None });
        }
        if self.visit == u32::MAX {
            self.nodes.clear();
            self.visit = 0;
        }
        self.visit += 1;
        self.nodes.resize(self.nodes.len().max(state.objects.slots()), None);
        self.todo.clear();
        let size = state.world.size();
        let target = state.pos(goal);
        let goal_building = if state.is_flag(goal) { None } else { Some(goal) };
        let rest = |id| size.distance(state.pos(id), target);
        self.reach(start, None, Next::None, 0, rest(start));

        while let Some(best) = self.next() {
            let node = self.nodes[best.slot()]?;
            if best == goal {
                return Some(self.way(state, start, node));
            }
            let object = state.get(best);
            let routes = object.node().map_or([None; 6], |n| n.routes);
            for dir in Dir::ALL {
                let Some(road_id) = routes[dir as usize] else { continue };
                let road = state.road(road_id);
                let next = if road.ends[0] == best { road.ends[1] } else { road.ends[0] };
                if Some(next) == node.prev {
                    continue;
                }
                // The way does not lead through buildings, except harbours.
                if dir == Dir::NW && next != goal && !state.is_flag(next) && !state.is_harbor(next) {
                    continue;
                }
                if Some(road_id) == without || (who == Traveller::Person && road.kind == RoadKind::Water) {
                    continue;
                }
                let mut cost = node.cost + road.route.len() as u32;
                if who == Traveller::Ware && Some(next) != goal_building && matches!(object.kind, Kind::Flag(_)) {
                    cost += state.road_penalty(best, dir);
                }
                if cost <= max {
                    self.offer(best, next, Next::Road(dir), cost, || rest(next));
                }
            }
            if state.is_harbor(best) {
                for (next, voyage) in state.ship_connections(best) {
                    let cost = node.cost + voyage;
                    if cost <= max {
                        self.offer(best, next, Next::Ship, cost, || rest(next));
                    }
                }
            }
        }
        None
    }

    fn reach(&mut self, id: ObjId, prev: Option<ObjId>, first: Next, cost: u32, rest: u32) {
        self.nodes[id.slot()] = Some(Node { visited: self.visit, id, prev, first, cost, rest });
        self.todo.push((cost + rest, id));
    }

    fn offer(&mut self, from: ObjId, to: ObjId, by: Next, cost: u32, rest: impl Fn() -> u32) {
        match &mut self.nodes[to.slot()] {
            Some(node) if node.visited == self.visit => {
                if cost < node.cost {
                    node.cost = cost;
                    node.prev = Some(from);
                    node.first = by;
                    let estimate = cost + node.rest;
                    if let Some(waiting) = self.todo.iter_mut().find(|(_, id)| *id == to) {
                        waiting.0 = estimate;
                    }
                }
            }
            _ => self.reach(to, Some(from), by, cost, rest()),
        }
    }

    fn next(&mut self) -> Option<ObjId> {
        let (best, _) = self.todo.iter().enumerate().min_by_key(|(_, (estimate, _))| *estimate)?;
        Some(self.todo.swap_remove(best).1)
    }

    /// Goes back from the goal to the first step.
    fn way(&self, state: &State, start: ObjId, goal: Node) -> RoadWay {
        let mut node = goal;
        while let Some(prev) = node.prev
            && prev != start
            && let Some(before) = self.nodes[prev.slot()]
        {
            node = before;
        }
        let harbor = (node.first == Next::Ship).then(|| state.pos(node.id));
        RoadWay { length: goal.cost, first: node.first, node: node.id, harbor }
    }
}
