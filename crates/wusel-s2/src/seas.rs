// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Seas and places for harbours.
//!
//! Worked out once when the map is loaded. Ships, harbours and expeditions only read this.

use crate::geometry::{Dir, Pt, Size};
use crate::ground::Use;
use crate::world::World;
use serde::{Deserialize, Serialize};
use wusel_threads::pieces::Pieces;
use std::collections::VecDeque;

/// Direction in which a ship leaves.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ShipDir {
    North,
    NorthEast,
    SouthEast,
    South,
    SouthWest,
    NorthWest,
}

impl ShipDir {
    pub const ALL: [Self; 6] =
        [Self::North, Self::NorthEast, Self::SouthEast, Self::South, Self::SouthWest, Self::NorthWest];
}

/// Another harbour place that ships can reach.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Route {
    /// Index into [`Seas::harbors`].
    pub to: u16,
    pub sea: u16,
    pub distance: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct HarborPlace {
    pub pos: Pt,
    /// The sea a ship reaches from the neighbour in each direction, 0 for none. Only one
    /// direction per sea is set.
    pub seas: [u16; 6],
    /// Reachable places by direction, nearest first.
    pub routes: [Vec<Route>; 6],
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Seas {
    /// Sea per node, counted from 1, 0 for land.
    sea: Pieces<u16>,
    /// Nodes per sea; the first entry stands for "no sea".
    sizes: Vec<u32>,
    pub harbors: Vec<HarborPlace>,
    /// Harbour place per node (index + 1).
    pub(crate) harbor: Pieces<u16>,
}

/// Smaller waters are ponds, no ship goes there.
const SMALLEST_SEA: u32 = 20;
/// Behind so many waters ponds get no number any more.
const MANY_WATERS: usize = if cfg!(test) { 60 } else { 30_000 };

impl Seas {
    pub(crate) fn empty(count: usize) -> Self {
        Self { sea: Pieces::of(0, count), sizes: vec![0], harbors: Vec::new(), harbor: Pieces::of(0, count) }
    }

    /// The harbour place on a node (by index of the node).
    pub fn harbor_at(&self, node: usize) -> Option<usize> {
        usize::from(self.harbor[node]).checked_sub(1)
    }

    pub fn sea_at(&self, node: usize) -> u16 {
        self.sea[node]
    }

    pub fn count(&self) -> usize {
        self.sizes.len() - 1
    }

    pub fn sea_size(&self, sea: u16) -> u32 {
        self.sizes[usize::from(sea)]
    }

    /// The node from which people board ships of a sea.
    pub fn coast(&self, size: Size, harbor: usize, sea: u16) -> Option<Pt> {
        let place = &self.harbors[harbor];
        // The north west comes last, a harbour often has no way to it.
        Dir::NE
            .around()
            .into_iter()
            .find(|&d| sea != 0 && place.seas[d as usize] == sea)
            .map(|d| size.neighbour(place.pos, d))
    }

    /// Distance between two harbour places over one sea.
    pub fn distance(&self, from: usize, to: usize, sea: u16) -> Option<u32> {
        if from == to {
            return Some(0);
        }
        let mut routes = self.harbors[from].routes.iter().flatten();
        routes.find(|r| usize::from(r.to) == to && r.sea == sea).map(|r| r.distance)
    }
}

impl Size {
    /// Rough direction of a voyage.
    pub fn ship_dir(self, from: Pt, to: Pt) -> ShipDir {
        let (mut from, mut to) = (from, to);
        let mut dy = u32::from(from.y.abs_diff(to.y));
        let mut dx = u32::from(from.x.abs_diff(to.x));
        if dy > u32::from(self.h / 2) {
            dy = u32::from(self.h) - dy;
            std::mem::swap(&mut from.y, &mut to.y);
        }
        if dx > u32::from(self.w / 2) {
            dx = u32::from(self.w) - dx;
            std::mem::swap(&mut from.x, &mut to.x);
        }
        // Steeper than 60 degrees.
        let straight = dy * 1000 > dx * 1732;
        match (to.y < from.y, straight, to.x < from.x) {
            (true, true, _) => ShipDir::North,
            (true, false, true) => ShipDir::NorthWest,
            (true, false, false) => ShipDir::NorthEast,
            (false, true, _) => ShipDir::South,
            (false, false, true) => ShipDir::SouthWest,
            (false, false, false) => ShipDir::SouthEast,
        }
    }
}

impl World {
    /// The sea next to a node on the coast, 0 for none.
    pub fn sea_from_coast(&self, p: Pt) -> u16 {
        if self.seas.sea_at(self.index(p)) != 0 || self.is_water(p) {
            return 0;
        }
        let near = self.size().neighbours(p).map(|n| self.seas.sea_at(self.index(n)));
        near.into_iter().find(|&s| s != 0 && self.seas.sea_size(s) > SMALLEST_SEA).unwrap_or(0)
    }

    /// Can a ship go this way?
    pub fn sail_possible(&self, p: Pt, dir: Dir) -> bool {
        self.beside(p, dir).iter().all(|s| s.allows == Use::Sail)
    }

    /// Finds the seas and drops harbour places without a coast.
    pub(crate) fn find_seas(&mut self, places: &[Pt]) {
        let size = self.size();
        self.seas = Seas::empty(size.count());
        let mut todo = VecDeque::new();
        for start in size.points() {
            // Every sea has a number of its own. Where there are very many waters the ponds, which no
            // ship uses, go without one, so that there are always enough for the seas.
            if self.seas.sea_at(size.index(start)) != 0 || !self.is_sea(start) || self.seas.sizes.len() > 65_000 {
                continue;
            }
            let number = self.seas.sizes.len() as u16;
            let mut count = 1;
            self.seas.sea[size.index(start)] = number;
            todo.push_back(start);
            let mut pond = vec![start];
            while let Some(p) = todo.pop_front() {
                for n in size.neighbours(p) {
                    if self.seas.sea_at(size.index(n)) == 0 && self.is_sea(n) {
                        self.seas.sea[size.index(n)] = number;
                        count += 1;
                        todo.push_back(n);
                        if count <= SMALLEST_SEA {
                            pond.push(n);
                        }
                    }
                }
            }
            if count <= SMALLEST_SEA && self.seas.sizes.len() > MANY_WATERS {
                pond.into_iter().for_each(|p| self.seas.sea[size.index(p)] = 0);
            } else {
                self.seas.sizes.push(count);
            }
        }

        for &pos in places {
            let mut seas = [0; 6];
            for dir in Dir::ALL {
                if dir == Dir::NW {
                    continue;
                }
                let sea = self.sea_from_coast(size.neighbour(pos, dir));
                if !seas.contains(&sea) {
                    seas[dir as usize] = sea;
                }
            }
            if seas != [0; 6] && self.seas.harbors.len() < usize::from(u16::MAX) {
                self.seas.harbors.push(HarborPlace { pos, seas, routes: Default::default() });
                self.seas.harbor[size.index(pos)] = self.seas.harbors.len() as u16;
            }
        }
        for start in 0..self.seas.harbors.len() {
            self.find_routes(start);
        }
    }

    /// Distances from one harbour place to all others, over water.
    fn find_routes(&mut self, start: usize) {
        #[derive(Clone, Copy, PartialEq)]
        enum Mark {
            No,
            Water,
            Coast,
        }
        let size = self.size();
        let mut marks: Vec<Mark> =
            (0..size.count()).map(|i| if self.seas.sea_at(i) != 0 { Mark::Water } else { Mark::No }).collect();
        // Coasts of the other places: (sea, node, place), in the order of the places.
        let mut coasts: Vec<(u16, usize, usize)> = Vec::new();
        let mut own = Vec::new();
        for (id, place) in self.seas.harbors.iter().enumerate() {
            for dir in Dir::ALL {
                let sea = place.seas[dir as usize];
                if sea == 0 {
                    continue;
                }
                let coast = size.neighbour(place.pos, dir);
                if id == start {
                    own.push(coast);
                } else {
                    marks[size.index(coast)] = Mark::Coast;
                    coasts.push((sea, size.index(coast), id));
                }
            }
        }
        let mut found = vec![false; self.seas.harbors.len()];
        let mut todo = VecDeque::new();
        for coast in own {
            // Places that share this very node with us.
            let sea = self.sea_from_coast(coast);
            for &(_, _, id) in coasts.iter().filter(|&&(s, n, _)| s == sea && n == size.index(coast)) {
                let dir = size.ship_dir(coast, coast);
                self.seas.harbors[start].routes[dir as usize].push(Route { to: id as u16, sea, distance: 0 });
                found[id] = true;
            }
            todo.push_back((coast, 0));
        }
        while let Some((from, distance)) = todo.pop_front() {
            for dir in Dir::ALL {
                let p = size.neighbour(from, dir);
                let node = size.index(p);
                if marks[node] == Mark::No || !self.sail_possible(from, dir) {
                    continue;
                }
                if marks[node] == Mark::Coast {
                    let ship_dir = size.ship_dir(self.seas.harbors[start].pos, p);
                    let sea = self.sea_from_coast(p);
                    for &(_, _, id) in coasts.iter().filter(|&&(s, n, _)| s == sea && n == node) {
                        if std::mem::replace(&mut found[id], true) {
                            continue;
                        }
                        let route = Route { to: id as u16, sea, distance: distance + 1 };
                        self.seas.harbors[start].routes[ship_dir as usize].push(route);
                        // From now on this is the only coast of that place for this sea.
                        let place = &mut self.seas.harbors[id];
                        for d in Dir::ALL {
                            if place.seas[d as usize] == sea && size.neighbour(place.pos, d) != p {
                                place.seas[d as usize] = 0;
                            }
                        }
                    }
                }
                todo.push_back((p, distance + 1));
                marks[node] = Mark::No;
            }
        }
    }
}
