// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
// `relieve_roads` and `find_detour`: by tost11, https://github.com/tost11/s25client, commit
// cd6bbc867102
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Roads after they have been built: flags along them, tearing down those that lead nowhere
//! any more, and relief for crowded ones.

use super::{Awaited, Mind};
use wusel_ai::s2::View;
use wusel_ai::s2::roads::{Distances, Plan};
use wusel_s2::ObjId;
use wusel_s2::commands::Command;
use wusel_s2::data::Job;
use wusel_s2::geometry::{Dir, Pt};
use wusel_s2::roads::{Road, RoadKind};

/// The nodes of a road, from one of its flags to the other.
fn nodes(v: View, road: &Road, back: bool) -> Vec<Pt> {
    let mut p = v.state().pos(road.ends[usize::from(back)]);
    let mut nodes = vec![p];
    for i in 0..road.len() {
        p = v.size().neighbour(p, road.step(back, i));
        nodes.push(p);
    }
    nodes
}

/// The roads at a flag: direction, road, does the flag stand at its second end?
fn roads_at<'a>(v: View<'a>, flag: ObjId) -> impl Iterator<Item = (Dir, &'a Road, bool)> {
    let state = v.state();
    let routes = state.node(flag).routes;
    Dir::ALL.into_iter().filter_map(move |dir| {
        let road = state.road(routes[dir as usize]?);
        // A road that comes back to the same flag has two directions there.
        let second = road.ends[1] == flag && road.dir_at(true) == dir;
        Some((dir, road, second))
    })
}

impl Mind {
    /// Sets flags along a new road, beginning at the end that is busier.
    pub(crate) fn set_flags_along(&mut self, v: View, from: Pt, dir: Dir) {
        let Some(flag) = v.own_flag(from) else { return };
        let Some((_, road, second)) = roads_at(v, flag).find(|r| r.0 == dir) else { return };
        if road.len() < 4 {
            return;
        }
        let other = v.state().pos(road.ends[usize::from(!second)]);
        let is_home = v.behind_flag(other).is_some_and(|b| b.is_warehouse());
        self.set_flags(v, &nodes(v, road, second != is_home));
    }

    /// Flags at every second node where there is room. Answers whether there is any.
    fn set_flags(&mut self, v: View, nodes: &[Pt]) -> bool {
        let mut set: Vec<Pt> = Vec::new();
        if v.own().is_first() && v.in_people(Job::Helper) < 4 {
            // Every piece of road needs somebody, and in the first game there are few.
            return false;
        }
        for &p in nodes.iter().take(nodes.len().saturating_sub(2)).skip(2) {
            let ordered = |u: &super::Underway| u.what == Awaited::Flag && v.distance(u.at, p) < 2;
            if v.flag_fits(p)
                && set.iter().all(|&q| v.distance(p, q) > 1)
                && !self.underway.iter().any(ordered)
            {
                set.push(p);
            }
        }
        for &p in &set {
            self.order(Command::SetFlag { at: p });
            self.wait_for(v, p, Awaited::Flag);
        }
        !set.is_empty()
    }

    /// Tears down a flag that nobody needs, its road, and so on from flag to flag. `except`:
    /// a direction that does not count, because what is there is going away. Answers whether
    /// the flag belongs to a building and shall be joined to the roads.
    pub(crate) fn remove_unused(&mut self, v: View, flag: ObjId, except: Option<Dir>, circles: bool) -> bool {
        self.remove_unused_from(v, flag, except, circles, false)
    }

    /// A military building gives up its road. Its flag has to stay, for it belongs to it.
    pub fn give_up_road(&mut self, v: View, flag: ObjId) {
        self.remove_unused_from(v, flag, Some(Dir::NW), true, true);
    }

    /// `keep`: the first flag stays, only its road goes.
    fn remove_unused_from(&mut self, v: View, flag: ObjId, except: Option<Dir>, circles: bool, keep: bool) -> bool {
        let mut todo = vec![(flag, except)];
        let mut first = true;
        while let Some((flag, except)) = todo.pop() {
            let is_first = std::mem::replace(&mut first, false);
            let p = v.state().pos(flag);
            if v.behind_flag(p).is_some() && except != Some(Dir::NW) {
                if is_first {
                    return true;
                }
                continue;
            }
            // Something is about to use it, or it is torn down already.
            if self.underway.iter().any(|u| u.at == p) {
                continue;
            }
            let roads: Vec<_> = roads_at(v, flag).filter(|r| Some(r.0) != except).collect();
            let unused = match roads.len() {
                0 | 1 => true,
                2 => is_first && circles && is_in_circle(v, flag, &roads),
                _ => false,
            };
            if !unused {
                continue;
            }
            if keep && is_first {
                if let Some(&(dir, ..)) = roads.first() {
                    self.order(Command::DestroyRoad { flag: p, dir });
                }
            } else {
                if roads.len() == 2 && v.own().is_first() {
                    // (else the two would become one)
                    for &(dir, ..) in &roads {
                        self.order(Command::DestroyRoad { flag: p, dir });
                    }
                }
                self.order(Command::DestroyFlag { at: p });
                self.wait_for(v, p, Awaited::Gone);
            }
            for (_, road, second) in roads {
                let other = road.ends[usize::from(!second)];
                if v.state().is_flag(other) && other != flag {
                    todo.push((other, Some(road.dir_at(!second))));
                }
            }
        }
        false
    }

    /// The same for all flags around, and joins the buildings there to the roads again.
    pub(crate) fn remove_all_unused(&mut self, v: View, around: Pt) {
        const RADIUS: u32 = 25;
        let Some(home) = self.home_flag(v, around) else { return };
        let homes = Distances::from(v, home);
        self.budget.spend(homes.looked_at * 6 + 2000);
        for p in std::iter::once(around).chain(v.size().around(around, RADIUS)) {
            if let Some(flag) = v.own_flag(p)
                && self.remove_unused(v, flag, None, false)
                && homes.to(flag).is_none()
            {
                self.want_connection(p);
            }
        }
        self.update_reach(v, around, RADIUS);
    }

    /// A road could not be built. Tries again if the flag is still of use.
    pub(crate) fn road_failed(&mut self, v: View, from: Pt) {
        if let Some(flag) = v.own_flag(from)
            && self.remove_unused(v, flag, None, false)
        {
            self.want_connection(from);
        }
    }

    /// Where goods pile up at a flag, the roads from there get more flags or a shorter way.
    pub(crate) fn relieve_roads(&mut self, v: View) {
        /// A flag has room for eight.
        const CROWDED: usize = 7;
        const LONG: usize = 3;
        let state = v.state();
        let mut flags: Vec<ObjId> = v.own().roads.iter().flat_map(|&r| state.road(r).ends).collect();
        flags.sort_unstable();
        flags.dedup();
        flags.retain(|&f| state.is_flag(f) && state.goods_at_flag(f).count() >= CROWDED);
        for flag in flags {
            for (_, road, second) in roads_at(v, flag) {
                let other = road.ends[usize::from(!second)];
                if road.kind == RoadKind::Water || road.len() < LONG || !state.is_flag(other) || other == flag {
                    continue;
                }
                let along = nodes(v, road, !second);
                // Not if something happens there already.
                if along.iter().any(|p| self.underway.iter().any(|u| u.at == *p)) || self.set_flags(v, &along) {
                    continue;
                }
                if let Some(detour) = self.find_detour(v, road, &along) {
                    self.order(Command::DestroyRoad { flag: state.pos(road.ends[0]), dir: road.dir_at(false) });
                    self.build_road(v, &detour);
                }
            }
        }
    }

    /// A road that could take the place of another one: from one of its ends to a flag close
    /// to the other end.
    fn find_detour(&mut self, v: View, road: &Road, along: &[Pt]) -> Option<Plan> {
        let mut best: Option<(u32, Plan)> = None;
        for back in [false, true] {
            let [near, far] = [road.ends[usize::from(back)], road.ends[usize::from(!back)]];
            let goals = close_flags(v, near, far);
            let longest = if back { road.len() as u32 - 1 } else { wusel_ai::s2::roads::LONGEST };
            let mut found: Option<(u32, Pt)> = None;
            self.roads.spread(v, v.state().pos(far), longest, along, |p, length| {
                let hops = goals.iter().filter(|g| g.0 == p).map(|g| g.1).min();
                if let Some(cost) = hops.map(|hops| hops + length)
                    && found.is_none_or(|(least, _)| cost < least)
                {
                    found = Some((cost, p));
                }
                found.is_some_and(|(least, _)| length >= least)
            });
            if let Some((cost, goal)) = found
                && best.as_ref().is_none_or(|(least, _)| cost < *least)
                && let Some(plan) = self.roads.plan(v, goal)
            {
                best = Some((cost, plan));
            }
        }
        self.budget.spend(std::mem::take(&mut self.roads.looked_at));
        best.map(|(_, plan)| plan)
    }
}

/// Flags that are one or two short roads away, and how far.
fn close_flags(v: View, from: ObjId, except: ObjId) -> Vec<(Pt, u32)> {
    const SHORT: usize = 3;
    let state = v.state();
    let next = |flag: ObjId| {
        let short = roads_at(v, flag).filter(|(_, road, _)| road.len() <= SHORT && road.kind != RoadKind::Water);
        short.map(|(_, road, second)| (road.ends[usize::from(!second)], road.len() as u32))
    };
    let good = |flag: ObjId| state.is_flag(flag) && flag != except && flag != from;
    let mut flags = Vec::new();
    for (a, to_a) in next(from).filter(|f| good(f.0)) {
        flags.push((state.pos(a), to_a));
        flags.extend(next(a).filter(|f| good(f.0)).map(|(b, to_b)| (state.pos(b), to_a + to_b)));
    }
    flags
}

/// Is there a short way from one road at the flag to the other, not over the flag?
fn is_in_circle(v: View, flag: ObjId, roads: &[(Dir, &Road, bool)]) -> bool {
    /// Roads in the circle.
    const LONGEST: usize = 10;
    let state = v.state();
    let other = |&(_, road, second): &(Dir, &Road, bool)| road.ends[usize::from(!second)];
    let (start, goal) = (other(&roads[0]), other(&roads[1]));
    let mut seen = vec![flag, start];
    let mut ring = vec![start];
    for _ in 2..=LONGEST {
        if ring.contains(&goal) {
            return true;
        }
        let mut next = Vec::new();
        for flag in ring {
            for road in roads_at(v, flag) {
                let there = other(&road);
                if state.is_flag(there) && !seen.contains(&there) {
                    seen.push(there);
                    next.push(there);
                }
            }
        }
        ring = next;
    }
    ring.contains(&goal)
}
