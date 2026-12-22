// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Finding the way across open land and along roads.
//!
//! The finders keep scratch memory that is not part of the game. The state has a pair for
//! itself; whoever only looks at the state (a computer player, a road preview) uses his own
//! [`Finder`].

pub mod flagged;
pub mod free;
pub mod road;

use crate::State;
use crate::arena::ObjId;
use crate::geometry::{Dir, Pt};
use crate::object::Blocking;
use crate::world::RoadLook;
pub use road::{RoadWay, Traveller};

/// Longest way a settler looks for when nothing else is said.
pub const FAR: u32 = u32::MAX;

#[derive(Default)]
pub struct Finder {
    pub free: free::FreeFinder,
    pub flagged: flagged::FlaggedFinder,
    pub road: road::RoadFinder,
}

impl Clone for Finder {
    /// Scratch memory is not worth copying.
    fn clone(&self) -> Self {
        Self::default()
    }
}

impl State {
    /// Can a person be on this node (as long as it is not the start or the goal)?
    pub fn person_node(&self, p: Pt) -> bool {
        matches!(self.blocking(p), Blocking::None | Blocking::Tree | Blocking::Flag) && self.world.reachable(p)
    }

    /// Can a new road pass here (its ends are checked elsewhere)?
    pub fn road_node(&self, p: Pt, boats: bool) -> bool {
        self.world.inside_territory(p, None) && self.road_possible(p, boats)
    }

    /// Can a person take this step?
    pub fn person_step(&self, p: Pt, dir: Dir) -> bool {
        !matches!(self.world.road(p, dir), RoadLook::None | RoadLook::Boat) || self.world.step_possible(p, dir)
    }

    /// A way for people across open land, at most `max` steps. `vary` starts with another
    /// direction each time, so that not everybody takes the same way.
    pub fn way_on_foot(&mut self, from: Pt, to: Pt, max: u32, vary: bool) -> Option<Vec<Dir>> {
        let mut finder = std::mem::take(&mut self.finder.free);
        let way = finder.on_foot(self, from, to, max, vary);
        self.finder.free = finder;
        way
    }

    /// The way along roads.
    pub(crate) fn way_on_roads(
        &mut self,
        from: ObjId,
        to: ObjId,
        who: Traveller,
        max: u32,
        without: Option<ObjId>,
    ) -> Option<RoadWay> {
        let mut finder = std::mem::take(&mut self.finder.road);
        let way = finder.find(self, from, to, who, max, without);
        self.finder.road = finder;
        way
    }

    /// The way for a ware; busy roads count as longer.
    pub(crate) fn path_for_ware(&mut self, from: ObjId, to: ObjId, max: Option<u32>) -> Option<RoadWay> {
        self.way_on_roads(from, to, Traveller::Ware, max.unwrap_or(FAR), None)
    }

    pub(crate) fn path_for_person(&mut self, from: ObjId, to: ObjId, without: Option<ObjId>) -> Option<RoadWay> {
        self.way_on_roads(from, to, Traveller::Person, FAR, without)
    }

    /// A way over water for boats and ships.
    pub(crate) fn way_by_ship(&mut self, from: Pt, to: Pt, max: u32) -> Option<Vec<Dir>> {
        let mut finder = std::mem::take(&mut self.finder.free);
        let node_ok = |p| self.world.is_sea(p);
        let way = finder.find(self, from, to, max, Dir::W, node_ok, |p, d| self.world.sail_possible(p, d));
        self.finder.free = finder;
        way
    }

    /// Can a road be built from `from` to `to`, and how?
    pub fn way_for_road(&mut self, from: Pt, to: Pt, boats: bool, max: u32) -> Option<Vec<Dir>> {
        let mut finder = std::mem::take(&mut self.finder.free);
        let way = finder.for_road(self, from, to, boats, max);
        self.finder.free = finder;
        way
    }
}
