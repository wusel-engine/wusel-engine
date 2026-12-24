// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Roads between flags, and the short piece from a flag to its building.
//!
//! A road knows its two ends, its way and its carriers. The flags know their roads by
//! direction ([`RoadNode::routes`](crate::object::RoadNode)), the map knows how each piece
//! looks.

use crate::State;
use crate::arena::ObjId;
use crate::figures::carrier::{CarrierKind, CarrierState};
use crate::geometry::{Dir, Pt};
use crate::object::Kind;
use crate::pace::clock;
use crate::settings::Pace;
use crate::world::RoadLook;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RoadKind {
    Normal,
    /// Busy enough for a donkey.
    Donkey,
    /// Over water, with a boat.
    Water,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Road {
    pub kind: RoadKind,
    /// Start and end. The end is a building for the piece in front of a door, otherwise
    /// both are flags.
    pub ends: [ObjId; 2],
    /// From the first end to the second.
    pub route: Vec<Dir>,
    /// A person (or a boat) and a donkey.
    pub carriers: [Option<ObjId>; 2],
    /// More people on a busy road of the first game.
    pub extra: Vec<ObjId>,
    /// How much goes over it, for the rules of the original game, and when it was reckoned.
    traffic: u32,
    traffic_at: u32,
}

impl Road {
    pub fn len(&self) -> usize {
        self.route.len()
    }

    pub fn is_empty(&self) -> bool {
        self.route.is_empty()
    }

    /// Direction of step `i`, counted from the second end when `back`.
    pub fn step(&self, back: bool, i: usize) -> Dir {
        if back { self.route[self.route.len() - 1 - i].opposite() } else { self.route[i] }
    }

    /// All its carriers.
    pub fn staff(&self) -> impl Iterator<Item = ObjId> {
        self.carriers.into_iter().flatten().chain(self.extra.iter().copied())
    }

    /// The direction in which the road leaves an end.
    pub fn dir_at(&self, second_end: bool) -> Dir {
        self.step(second_end, 0)
    }
}

impl State {
    /// Creates the road between two nodes. The pieces on the map are set by the caller.
    pub(crate) fn new_road(&mut self, kind: RoadKind, ends: [ObjId; 2], route: Vec<Dir>) -> ObjId {
        let (first, last) = (route[0], route[route.len() - 1]);
        let pos = self.pos(ends[0]);
        let road = Road { kind, ends, route, carriers: [None; 2], extra: Vec::new(), traffic: 0, traffic_at: self.events.now() };
        let id = self.add(pos, Kind::Road(Box::new(road)));
        self.node_mut(ends[0]).routes[first as usize] = Some(id);
        self.node_mut(ends[1]).routes[last.opposite() as usize] = Some(id);
        id
    }

    /// Follows a road from a node on it to its flag; answers with the direction from the
    /// flag back. With several roads the first direction counts.
    pub fn road_flag(&self, mut p: Pt, mut came_from: Option<Dir>) -> Option<(ObjId, Dir)> {
        // A road cannot be longer than the map has nodes; this ends broken rings.
        for _ in 0..self.world.size().count() {
            let dir = Dir::ALL
                .into_iter()
                .find(|&d| Some(d) != came_from && self.world.road(p, d) != RoadLook::None)?;
            p = self.world.next(p, dir);
            if let Some(flag) = self.flag_at(p) {
                return Some((flag, dir.opposite()));
            }
            came_from = Some(dir.opposite());
        }
        None
    }

    /// Can the road that starts at a node in a direction become a donkey road?
    pub fn is_plain_road(&self, node: ObjId, dir: Dir) -> bool {
        self.node(node).routes[dir as usize].is_some_and(|id| {
            let road = self.road(id);
            road.kind == RoadKind::Normal && road.ends.iter().all(|&end| self.is_flag(end))
        })
    }

    /// Tears down the road that starts at a node in a direction.
    pub(crate) fn destroy_road_from(&mut self, node: ObjId, dir: Dir) {
        let Some(id) = self.node(node).routes[dir as usize] else { return };
        let road = self.road(id);
        let ends = road.ends;
        let mut p = self.pos(ends[0]);
        for step in road.route.clone() {
            self.world.set_road(p, step, RoadLook::None);
            self.update_quality_for_road(p);
            p = self.world.next(p, step);
        }
        for end in ends {
            for route in &mut self.node_mut(end).routes {
                if *route == Some(id) {
                    *route = None;
                }
            }
        }
        self.destroy(id);
        let player = self.node(node).player;
        self.road_destroyed(player);
    }

    pub(crate) fn destroy_all_roads(&mut self, node: ObjId) {
        for dir in Dir::ALL {
            self.destroy_road_from(node, dir);
        }
    }

    /// Called by [`State::destroy`]: sends everybody away who used the road.
    pub(crate) fn end_road(&mut self, id: ObjId) {
        let road = self.road(id);
        let (ends, route) = (road.ends, road.route.clone());
        let carriers: Vec<ObjId> = road.staff().collect();
        if self.is_flag(ends[1]) {
            let player = self.node(ends[0]).player;
            self.delete_road(player, id);
        }
        for carrier in carriers {
            self.carrier_lost_road(carrier);
        }
        let mut p = self.pos(ends[0]);
        for i in 0..=route.len() {
            for figure in self.world.figures(p).to_vec() {
                if self.is_figure_on_road(figure, id) {
                    self.abrogate(figure);
                    self.start_wandering(figure, None);
                }
            }
            self.node_available(p);
            if let Some(&dir) = route.get(i) {
                p = self.world.next(p, dir);
            }
        }
        self.road_mut(id).route.clear();
    }

    fn is_figure_on_road(&self, figure: ObjId, road: ObjId) -> bool {
        matches!(self.obj(figure).map(|o| &o.kind), Some(Kind::Figure(f)) if f.road == Some(road))
    }

    /// Puts a flag into a road: the first part keeps its id, the second one becomes a new
    /// road.
    pub(crate) fn split_road(&mut self, id: ObjId, flag: ObjId) {
        let at = self.pos(flag);
        let road = self.road(id);
        let (kind, [first, last], old_route) = (road.kind, road.ends, road.route.clone());
        let mut length = 0;
        let mut p = self.pos(first);
        while length < old_route.len() && p != at {
            p = self.world.next(p, old_route[length]);
            length += 1;
        }
        debug_assert!(length > 0 && length < old_route.len());

        // The ends take over the new road when it is created.
        let second = self.new_road(kind, [flag, last], old_route[length..].to_vec());
        if kind == RoadKind::Donkey {
            self.enlarge_flag(flag);
        }
        let road = self.road_mut(id);
        road.route.truncate(length);
        road.ends[1] = flag;
        let back = road.dir_at(true);
        self.node_mut(flag).routes[back as usize] = Some(id);

        // People on the second part.
        let mut p = self.pos(first);
        for i in 0..=old_route.len() {
            for figure in self.world.figures(p).to_vec() {
                if self.is_figure_on_road(figure, id) {
                    self.correct_split(figure, second);
                }
            }
            if let Some(&dir) = old_route.get(i) {
                p = self.world.next(p, dir);
            }
        }
        let player = self.node(first).player;
        self.add_road(player, second);
        for carrier in std::mem::take(&mut self.road_mut(id).extra) {
            let (own, _) = self.carrier_keeps_part(carrier, id, second);
            self.road_mut(own).extra.push(carrier);
        }
        for i in 0..2 {
            match self.road(id).carriers[i] {
                Some(carrier) => self.carrier_road_split(carrier, id, second),
                None if i == 0 => self.find_carrier_for_road(second),
                None => {}
            }
        }
    }

    /// Counts a road from its other end.
    fn turn_road(&mut self, id: ObjId) {
        let road = self.road_mut(id);
        road.ends.reverse();
        road.route = road.route.iter().rev().map(|d| d.opposite()).collect();
        for figure in self.people_of_road(id) {
            if self.fig(figure).road == Some(id) || self.carrier_in_building(figure) {
                self.fig_mut(figure).road_back ^= true;
            }
        }
    }

    /// Those who walk on a road, and its carriers wherever they are.
    fn people_of_road(&self, id: ObjId) -> Vec<ObjId> {
        let road = self.road(id);
        let mut p = self.pos(road.ends[0]);
        let mut people: Vec<ObjId> = road.staff().collect();
        for i in 0..=road.len() {
            people.extend(self.world.figures(p).iter().copied().filter(|&f| self.is_figure_on_road(f, id)));
            if let Some(&dir) = road.route.get(i) {
                p = self.world.next(p, dir);
            }
        }
        people.sort_unstable();
        people.dedup();
        people
    }

    /// Where a flag of the first game with nothing but two roads is taken away, these become one, with the
    /// carriers of both.
    pub(crate) fn join_roads_at(&mut self, flag: ObjId) {
        let roads: Vec<ObjId> = self.node(flag).routes.iter().copied().flatten().collect();
        let &[first, second] = &roads[..] else { return };
        let ends = [first, second].map(|road| self.other_end(road, flag));
        let same = self.road(first).kind == self.road(second).kind;
        if ends[0] == ends[1] || !same || !ends.iter().all(|&end| self.is_flag(end)) {
            return;
        }
        if self.road(first).ends[1] != flag {
            self.turn_road(first);
        }
        if self.road(second).ends[0] != flag {
            self.turn_road(second);
        }
        let lengths = [first, second].map(|road| self.road(road).len());
        for (road, other_length, back) in [(first, lengths[1], true), (second, lengths[0], false)] {
            for id in self.people_of_road(road) {
                let figure = self.fig_mut(id);
                if figure.road == Some(road) {
                    figure.road = Some(first);
                    if figure.road_back == back {
                        figure.road_pos += other_length;
                    }
                }
                // (who was on the way to his work at the flag goes to the end behind it)
                if figure.goal == Some(flag) && self.is_carrier_of(id, road) {
                    self.fig_mut(id).goal = Some(ends[usize::from(road == second)]);
                }
            }
        }
        let player = self.node(flag).player;
        let rest = std::mem::take(&mut self.road_mut(second).route);
        let mut people: Vec<ObjId> = self.road(first).staff().chain(self.road(second).staff()).collect();
        (self.road_mut(second).carriers, self.road_mut(second).extra) = ([None; 2], Vec::new());
        for &carrier in &people {
            self.carrier_works_on(carrier, first);
        }
        let far = rest[rest.len() - 1].opposite();
        self.node_mut(flag).routes = [None; 6];
        self.node_mut(ends[1]).routes[far as usize] = Some(first);
        let staff = people.split_off(people.len().min(1));
        let road = self.road_mut(first);
        road.route.extend(rest);
        road.ends[1] = ends[1];
        road.carriers[0] = people.pop();
        road.extra = staff;
        self.delete_road(player, second);
        self.objects.remove(second);
        for carrier in self.road(first).staff().collect::<Vec<_>>() {
            self.carrier_road_joined(carrier);
        }
        if self.road(first).carriers[0].is_none() {
            self.find_carrier_for_road(first);
        }
    }

    /// Is there something to carry at an end of the road? `at_once` is set when the carrier
    /// stands at the flag already.
    pub(crate) fn are_ware_jobs(&self, id: ObjId, second_end: bool, kind: CarrierKind, at_once: bool) -> bool {
        let road = self.road(id);
        let jobs = self.wares_for_road(road.ends[usize::from(second_end)], road.dir_at(second_end));
        if jobs == 1
            && !at_once
            && let [Some(person), Some(donkey)] = road.carriers
        {
            // Leave a single ware to the other carrier if he is on his way there anyway.
            let other = if kind == CarrierKind::Donkey { person } else { donkey };
            match self.carrier_state(other) {
                CarrierState::Fetch | CarrierState::Carry | CarrierState::WaitForSpace | CarrierState::ComeBack => {
                    if self.fig(other).road_back != second_end {
                        return false;
                    }
                }
                CarrierState::CarryToBuilding | CarrierState::LeaveBuilding => {
                    // The entrance he is on starts at the flag of one of our ends.
                    let entrance = self.fig(other).road.map(|r| self.road(r).ends[0]);
                    if entrance == Some(road.ends[usize::from(second_end)]) {
                        return false;
                    }
                }
                _ => {}
            }
        }
        jobs > 0
    }

    /// A ware at `from` wants to be carried along this road.
    pub(crate) fn add_ware_job(&mut self, id: ObjId, from: ObjId) {
        let road = self.road(id);
        let (end, short) = (road.ends[1], road.route.len() == 1);
        if short {
            if self.is_warehouse(end) {
                self.fetch_ware(end);
            } else {
                debug_assert!(self.is_flag(end), "a ware waits in front of a building nobody comes out of");
            }
        }
        let first = self.rng.rand(2) as usize;
        for i in 0..2 {
            if let Some(carrier) = self.road(id).carriers[(i + first) % 2]
                && self.carrier_add_ware_job(carrier, from)
            {
                return;
            }
        }
        for carrier in self.road(id).extra.clone() {
            if self.carrier_add_ware_job(carrier, from) {
                return;
            }
        }
        self.busy_road_gets_help(id, from);
    }

    /// On a road of the first game with three goods at one end there is work for another carrier, up to a number that
    /// goes with its length.
    fn busy_road_gets_help(&mut self, id: ObjId, from: ObjId) {
        const BUSY: usize = 3;
        /// Up to so many steps, and carriers.
        const MOST: [(usize, usize); 8] =
            [(3, 1), (5, 2), (6, 3), (9, 4), (12, 6), (17, 8), (23, 11), (usize::MAX, 15)];
        let road = self.road(id);
        if road.kind != RoadKind::Normal
            || road.carriers[0].is_none()
            || road.len() < 2
            || !self.as_first_original(self.node(from).player)
            || self.wares_for_road(from, road.dir_at(road.ends[1] == from)) < BUSY
        {
            return;
        }
        let most = MOST.iter().find(|&&(steps, _)| road.len() <= steps).map_or(1, |&(_, people)| people);
        let one_comes = || road.staff().any(|c| self.carrier_state(c) == CarrierState::OnTheWay);
        if road.staff().count() < most && !one_comes() {
            self.find_carrier_for_road(id);
        }
    }

    pub(crate) fn ware_job_removed(&mut self, id: ObjId, except: Option<ObjId>) {
        for carrier in self.road(id).staff().collect::<Vec<_>>() {
            if Some(carrier) != except {
                self.carrier_remove_ware_job(carrier);
            }
        }
    }

    /// A ware is carried over a road or a settler steps on it. In the original game a road
    /// over which much goes gets a donkey.
    pub(crate) fn road_is_used(&mut self, id: ObjId) {
        /// So much for a donkey.
        const BUSY: u32 = 100;
        /// One is forgotten after this time.
        const FORGETS: u32 = clock(500);
        let now = self.events.now();
        let road = self.road(id);
        // (A door has no carrier.)
        if road.kind != RoadKind::Normal
            || road.len() < 2
            || self.pace(self.node(road.ends[0]).player) == Pace::Roots
        {
            return;
        }
        let road = self.road_mut(id);
        let forgotten = (now - road.traffic_at) / FORGETS;
        road.traffic = road.traffic.saturating_sub(forgotten) + 1;
        road.traffic_at += forgotten * FORGETS;
        if road.traffic >= BUSY {
            self.upgrade_road(id);
        }
    }

    /// Makes a donkey road.
    pub(crate) fn upgrade_road(&mut self, id: ObjId) {
        let road = self.road_mut(id);
        if road.kind != RoadKind::Normal {
            return;
        }
        road.kind = RoadKind::Donkey;
        let (ends, route) = (road.ends, road.route.clone());
        let mut p = self.pos(ends[0]);
        for dir in route {
            self.world.set_road(p, dir, RoadLook::Donkey);
            p = self.world.next(p, dir);
        }
        self.enlarge_flag(ends[0]);
        self.enlarge_flag(ends[1]);
        self.try_get_donkey(id);
    }

    pub fn road_needs_donkey(&self, id: ObjId) -> bool {
        let road = self.road(id);
        road.kind == RoadKind::Donkey && road.carriers[0].is_some() && road.carriers[1].is_none()
    }

    pub(crate) fn try_get_donkey(&mut self, id: ObjId) {
        if self.road_needs_donkey(id) {
            let donkey = self.order_donkey(id);
            self.road_mut(id).carriers[1] = donkey;
        }
    }

    /// A carrier gives up his work.
    pub(crate) fn carrier_quits_road(&mut self, id: ObjId, kind: CarrierKind, who: ObjId) {
        if let Some(i) = self.road(id).extra.iter().position(|&c| c == who) {
            self.road_mut(id).extra.remove(i);
        } else if kind == CarrierKind::Donkey {
            self.road_mut(id).carriers[1] = None;
            let donkey = self.order_donkey(id);
            self.road_mut(id).carriers[1] = donkey;
        } else {
            let next = self.road_mut(id).extra.pop();
            self.road_mut(id).carriers[0] = next;
            if next.is_none() {
                self.find_carrier_for_road(id);
            }
        }
    }

    pub fn other_end(&self, id: ObjId, node: ObjId) -> ObjId {
        let ends = self.road(id).ends;
        if ends[1] == node { ends[0] } else { ends[1] }
    }
}
