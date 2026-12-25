// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! The map: the land and everything that is kept per node.
//!
//! Each kind of value has its own list over all nodes. What a value means for the objects
//! standing there (blocking, roads as objects) is up to [`State`](crate::State); this file
//! only knows ids. Copies of a match share the parts of the lists that are the same in them.

use crate::arena::ObjId;
use crate::data::Quality;
use crate::geometry::{Dir, Pt, Size};
use crate::ground::{Ground, Land, ResourceKind, Surface, SurfaceKind, Use};
use crate::seas::Seas;
use crate::visibility::{Fog, Sight};
use serde::{Deserialize, Serialize};
use wusel_threads::pieces::Pieces;

/// The road between two neighbouring nodes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum RoadLook {
    #[default]
    None,
    Normal,
    /// Wide enough for a donkey.
    Donkey,
    Boat,
}

/// Side of the squares in which military buildings are listed.
const SQUARE: u16 = 20;

#[derive(Clone, Serialize, Deserialize)]
pub struct World {
    pub land: Land,
    size: Size,
    /// To the east, south east and south west; the other three belong to the neighbours.
    roads: Pieces<[RoadLook; 3]>,
    /// Player counted from 1, 0 for nobody.
    owner: Pieces<u8>,
    /// Border stones on the node and half way to the east, south east and south west,
    /// as owners.
    pub(crate) stones: Pieces<[u8; 4]>,
    pub(crate) quality: Pieces<Quality>,
    objects: Pieces<Option<ObjId>, 256>,
    figures: Pieces<Vec<ObjId>, 256>,
    /// Someone is on the way to work here.
    reserved: Pieces<bool>,
    pub seas: Seas,
    /// What each player knows, as savegames up to format 2 have it: now in `sight`.
    pub(crate) fog: Vec<Vec<Fog>>,
    /// Military buildings, headquarters and harbours by square of the map.
    squares: Vec<Vec<ObjId>>,
    /// What each player knows.
    pub(crate) sight: Pieces<Sight, 1>,
    /// The land before the start, if the players know it from the beginning.
    pub(crate) first_look: Pieces<Fog>,
    /// How much gold lay in the ground when somebody counted it last, for the morale of the first game's knights.
    pub(crate) gold: u32,
}

impl World {
    /// `visible`: everybody sees everything.
    pub fn new(land: Land, players: usize, visible: bool) -> Self {
        let size = land.size();
        let count = size.count();
        let squares = usize::from(size.w.div_ceil(SQUARE)) * usize::from(size.h.div_ceil(SQUARE));
        Self {
            land,
            size,
            roads: Pieces::of([RoadLook::None; 3], count),
            owner: Pieces::of(0, count),
            stones: Pieces::of([0; 4], count),
            quality: Pieces::of(Quality::Nothing, count),
            objects: Pieces::of(None, count),
            figures: Pieces::of(Vec::new(), count),
            reserved: Pieces::of(false, count),
            seas: Seas::empty(count),
            fog: Vec::new(),
            squares: vec![Vec::new(); squares],
            gold: 0,
            sight: Pieces::of(Sight::new(count, visible), players),
            first_look: Pieces::default(),
        }
    }

    pub fn size(&self) -> Size {
        self.size
    }

    pub fn index(&self, p: Pt) -> usize {
        self.size.index(p)
    }

    pub fn next(&self, p: Pt, dir: Dir) -> Pt {
        self.size.neighbour(p, dir)
    }

    pub fn height(&self, p: Pt) -> u8 {
        self.land.height(p)
    }

    /// Player who owns the node, counted from 1, 0 for nobody.
    pub(crate) fn gold_in_the_ground(&self) -> u32 {
        let amount = |p| Some(self.land.resource(p)).filter(|r| r.kind == ResourceKind::Gold).map_or(0, |r| r.amount.into());
        self.size.points().map(amount).sum()
    }

    pub fn owner(&self, p: Pt) -> u8 {
        self.owner[self.index(p)]
    }

    pub(crate) fn set_owner(&mut self, p: Pt, owner: u8) {
        let i = self.index(p);
        self.owner[i] = owner;
    }

    /// The border stones: on the node, half way to the east, south east and south west.
    pub fn stones(&self, p: Pt) -> [u8; 4] {
        self.stones[self.index(p)]
    }

    pub fn object(&self, p: Pt) -> Option<ObjId> {
        self.objects[self.index(p)]
    }

    pub(crate) fn set_object(&mut self, p: Pt, object: Option<ObjId>) {
        let i = self.index(p);
        self.objects[i] = object;
    }

    /// Figures, animals and fights on a node (or on their way from it to the next).
    pub fn figures(&self, p: Pt) -> &[ObjId] {
        &self.figures[self.index(p)]
    }

    pub(crate) fn add_figure(&mut self, p: Pt, id: ObjId) {
        let i = self.index(p);
        debug_assert!(!self.figures[i].contains(&id));
        self.figures[i].push(id);
    }

    pub(crate) fn remove_figure(&mut self, p: Pt, id: ObjId) {
        let i = self.index(p);
        self.figures[i].retain(|&f| f != id);
    }

    pub fn reserved(&self, p: Pt) -> bool {
        self.reserved[self.index(p)]
    }

    pub fn set_reserved(&mut self, p: Pt, reserved: bool) {
        let i = self.index(p);
        self.reserved[i] = reserved;
    }

    /// Takes one unit out of the ground.
    pub fn reduce_resource(&mut self, p: Pt) {
        let mut resource = self.land.resource(p);
        resource.amount = resource.amount.saturating_sub(1);
        self.land.set_resource(p, resource);
    }

    // Terrain

    /// The six triangles around a node, clockwise from the upper left.
    pub fn around(&self, p: Pt) -> [Surface; 6] {
        let nw = self.next(p, Dir::NW);
        let ne = self.next(p, Dir::NE);
        let w = self.next(p, Dir::W);
        let land = &self.land;
        [land.below(nw), land.lower_right(nw), land.below(ne), land.lower_right(p), land.below(p), land.lower_right(w)]
    }

    /// The triangles left and right of the way to a neighbour.
    pub fn beside(&self, p: Pt, dir: Dir) -> [Surface; 2] {
        let land = &self.land;
        match dir {
            Dir::W => [land.lower_right(self.next(p, Dir::W)), land.below(self.next(p, Dir::NW))],
            Dir::NW => {
                let nw = self.next(p, Dir::NW);
                [land.below(nw), land.lower_right(nw)]
            }
            Dir::NE => [land.lower_right(self.next(p, Dir::NW)), land.below(self.next(p, Dir::NE))],
            Dir::E => [land.below(self.next(p, Dir::NE)), land.lower_right(p)],
            Dir::SE => [land.lower_right(p), land.below(p)],
            Dir::SW => [land.below(p), land.lower_right(self.next(p, Dir::W))],
        }
    }

    pub fn is_sea(&self, p: Pt) -> bool {
        self.around(p).iter().all(|s| s.allows == Use::Sail)
    }

    pub fn is_water(&self, p: Pt) -> bool {
        self.around(p).iter().all(|s| s.kind == SurfaceKind::Water)
    }

    /// Can a person stand here, as far as the land is concerned?
    pub fn reachable(&self, p: Pt) -> bool {
        let mut good = false;
        for surface in self.around(p) {
            if surface.allows == Use::Danger {
                return false;
            }
            good |= surface.walkable();
        }
        good
    }

    /// Does the land let a person walk from here to a neighbour?
    pub fn step_possible(&self, p: Pt, dir: Dir) -> bool {
        let sides = self.beside(p, dir);
        !sides.iter().any(|s| s.allows == Use::Danger) && sides.iter().any(|s| s.walkable())
    }

    // Roads

    /// The node that keeps the piece of road, and its place there.
    fn road_place(&self, p: Pt, dir: Dir) -> (usize, usize) {
        match dir {
            Dir::E => (self.index(p), 0),
            Dir::SE => (self.index(p), 1),
            Dir::SW => (self.index(p), 2),
            Dir::W => (self.index(self.next(p, dir)), 0),
            Dir::NW => (self.index(self.next(p, dir)), 1),
            Dir::NE => (self.index(self.next(p, dir)), 2),
        }
    }

    pub fn road(&self, p: Pt, dir: Dir) -> RoadLook {
        let (node, place) = self.road_place(p, dir);
        self.roads[node][place]
    }

    pub(crate) fn set_road(&mut self, p: Pt, dir: Dir, look: RoadLook) {
        let (node, place) = self.road_place(p, dir);
        self.roads[node][place] = look;
    }

    /// The three pieces of road that belong to a node.
    pub fn roads(&self, p: Pt) -> [RoadLook; 3] {
        self.roads[self.index(p)]
    }

    pub fn on_road(&self, p: Pt) -> bool {
        Dir::ALL.iter().any(|&d| self.road(p, d) != RoadLook::None)
    }

    // Territory

    /// The node and all its neighbours belong to the same player (`owner` counted from 1,
    /// `None` for whoever owns the node, nobody included).
    pub fn inside_territory(&self, p: Pt, owner: Option<u8>) -> bool {
        let own = self.owner(p);
        owner.is_none_or(|o| o == own) && self.size.neighbours(p).iter().all(|&n| self.owner(n) == own)
    }

    pub fn is_border(&self, p: Pt, owner: u8) -> bool {
        self.owner(p) == owner && !self.inside_territory(p, Some(owner))
    }

    // Military buildings

    fn square(&self, p: Pt) -> usize {
        usize::from(p.y / SQUARE) * usize::from(self.size.w.div_ceil(SQUARE)) + usize::from(p.x / SQUARE)
    }

    pub(crate) fn add_military(&mut self, p: Pt, id: ObjId) {
        let square = self.square(p);
        self.squares[square].push(id);
    }

    pub(crate) fn remove_military(&mut self, p: Pt, id: ObjId) {
        let square = self.square(p);
        self.squares[square].retain(|&m| m != id);
    }

    /// Military buildings, headquarters and harbours in the squares around a node, the
    /// youngest first; in a leaning world all of them.
    pub fn military_near(&self, p: Pt, radius: u16) -> Vec<ObjId> {
        if self.size.shift != 0 {
            // (squares would not meet squares at its edge; these worlds have few houses)
            let mut all: Vec<ObjId> = self.squares.iter().flatten().copied().collect();
            all.sort_unstable_by(|a, b| b.cmp(a));
            return all;
        }
        let (w, h) = (self.size.w.div_ceil(SQUARE), self.size.h.div_ceil(SQUARE));
        let (rx, ry) = (i32::from(w.div_ceil(2).min(radius)), i32::from(h.div_ceil(2).min(radius)));
        let (cx, cy) = (i32::from(p.x / SQUARE), i32::from(p.y / SQUARE));
        let grid = Size::new(w, h);
        let mut found: Vec<ObjId> = Vec::new();
        for y in cy - ry..=cy + ry {
            for x in cx - rx..=cx + rx {
                found.extend(&self.squares[grid.index(grid.wrap(x, y))]);
            }
        }
        found.sort_unstable_by(|a, b| b.cmp(a));
        found.dedup();
        found
    }
}
