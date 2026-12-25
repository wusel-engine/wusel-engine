// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! The land as the rules see it.
//!
//! Everything the rules want to know about the land goes through [`Ground`]: size, height,
//! what the triangles around a node allow, what lies in the ground, and what stands there
//! that does not belong to this game. [`S2Ground`] is the land of a Settlers II map.
//!
//! When games are mixed on one map, the match keeps the last two up to date: who owns land by
//! the rules of the other game, and what stands there ([`guests`](crate::guests)). The land is
//! owned by the state (and not borrowed for a step), because it has to be saved with it.

use crate::geometry::{Pt, Size};
use crate::object::Blocking;
use serde::{Deserialize, Serialize};
use wusel_threads::pieces::Pieces;
use wusel_formats_s2::terrain::{Kind, Landscape as FileLandscape, Property};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SurfaceKind {
    Land,
    Water,
    Lava,
    Snow,
    Mountain,
}

/// What a triangle of land allows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Use {
    /// Houses, roads, walking.
    Build,
    /// The same, but no large houses, no fields and no trees.
    Uneven,
    /// Mines, roads, walking.
    Mine,
    /// Roads and walking.
    Walk,
    Sail,
    /// Nothing, but one can stand next to it.
    Nothing,
    /// Nothing, and nobody goes near it.
    Danger,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Surface {
    pub kind: SurfaceKind,
    pub allows: Use,
    /// Water in the ground in percent, for wells.
    pub humidity: u8,
}

impl Surface {
    pub const MEADOW: Self = Self { kind: SurfaceKind::Land, allows: Use::Build, humidity: 100 };
    pub const WATER: Self = Self { kind: SurfaceKind::Water, allows: Use::Sail, humidity: 100 };
    pub const MOUNTAIN: Self = Self { kind: SurfaceKind::Mountain, allows: Use::Mine, humidity: 0 };
    pub const DESERT: Self = Self { kind: SurfaceKind::Land, allows: Use::Walk, humidity: 0 };
    pub const LAVA: Self = Self { kind: SurfaceKind::Lava, allows: Use::Danger, humidity: 0 };

    pub fn walkable(self) -> bool {
        matches!(self.allows, Use::Build | Use::Uneven | Use::Mine | Use::Walk)
    }

    /// Do wild animals walk here?
    pub fn for_animals(self) -> bool {
        matches!(self.kind, SurfaceKind::Land | SurfaceKind::Mountain) && self.allows == Use::Build
    }

    /// Do corn and trees grow here?
    pub fn fertile(self) -> bool {
        self.kind == SurfaceKind::Land && self.allows == Use::Build
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Default, Serialize, Deserialize)]
pub enum ResourceKind {
    #[default]
    Nothing,
    Iron,
    Gold,
    Coal,
    Granite,
    Water,
    Fish,
}

/// What lies under a node, at most 15 of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Resource {
    pub kind: ResourceKind,
    pub amount: u8,
}

impl Resource {
    pub const NOTHING: Self = Self { kind: ResourceKind::Nothing, amount: 0 };

    pub fn new(kind: ResourceKind, amount: u8) -> Self {
        if kind == ResourceKind::Nothing { Self::NOTHING } else { Self { kind, amount: amount.min(15) } }
    }

    pub fn has(self, kind: ResourceKind) -> bool {
        self.kind == kind && self.amount > 0
    }
}

/// The interface between the rules and the land. Every node has two triangles of its own:
/// the one right below it and the one to the lower right.
pub trait Ground {
    fn size(&self) -> Size;
    fn height(&self, p: Pt) -> u8;
    /// Planners level the ground.
    fn set_height(&mut self, p: Pt, height: u8);
    fn below(&self, p: Pt) -> Surface;
    fn lower_right(&self, p: Pt) -> Surface;
    fn resource(&self, p: Pt) -> Resource;
    fn set_resource(&mut self, p: Pt, resource: Resource);

    /// Land of the first game: houses stand on slopes of any kind, see
    /// [`first`](crate::first), and going down takes longer too.
    fn steep(&self) -> bool {
        false
    }

    /// Something on this node that belongs to another game, and how it is in the way.
    fn obstacle(&self, _p: Pt) -> Blocking {
        Blocking::None
    }

    /// The kinds of trees a forester plants here.
    fn trees(&self) -> &[u8] {
        &TREES[0]
    }

    /// Who owns the node by the rules of another game.
    fn foreign_owner(&self, _p: Pt) -> Foreign {
        Foreign::NOBODY
    }
}

/// Land of a player of another game.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Foreign {
    /// Counted from 1, 0 is nobody.
    pub owner: u8,
    /// He still has a building that claims it. In Settlers IV land stays with its last owner
    /// until somebody else reaches it.
    pub held: bool,
}

impl Foreign {
    pub const NOBODY: Self = Self { owner: 0, held: false };

    pub fn held(owner: u8) -> Self {
        Self { owner, held: owner != 0 }
    }
}

/// What foresters plant in Greenland, in the wasteland and in the winter world.
const TREES: [&[u8]; 3] = [&[0, 1, 2, 6, 7, 8], &[0, 1, 7], &[0, 1, 6, 8]];

/// The land of a Settlers II map.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct S2Ground {
    size: Size,
    surfaces: Vec<Surface>,
    heights: Pieces<u8>,
    /// Indexes into `surfaces`: below the node and to the lower right.
    triangles: Pieces<[u8; 2]>,
    resources: Pieces<Resource>,
    /// Greenland, wasteland or winter world: index into [`TREES`].
    landscape: u8,
    steep: bool,
    /// Things and owners of another game, see [`Ground::obstacle`] and
    /// [`Ground::foreign_owner`]. Empty where only one game is played.
    obstacles: Pieces<Blocking>,
    foreign: Pieces<Foreign>,
}

/// The height most of a map lies at.
pub const LEVEL: u8 = 10;

impl S2Ground {
    /// Flat land of one kind, for tests and the map editor.
    pub fn flat(size: Size, surface: Surface) -> Self {
        let count = size.count();
        Self {
            size,
            surfaces: vec![surface],
            heights: Pieces::of(LEVEL, count),
            triangles: Pieces::of([0; 2], count),
            resources: Pieces::of(Resource::NOTHING, count),
            landscape: 0,
            steep: false,
            obstacles: Pieces::default(),
            foreign: Pieces::default(),
        }
    }

    /// See [`Ground::steep`].
    pub fn set_steep(&mut self) {
        self.steep = true;
    }

    /// Makes room for the things and owners of another game.
    pub fn share(&mut self) {
        if self.obstacles.is_empty() {
            self.obstacles = Pieces::of(Blocking::None, self.size.count());
            self.foreign = Pieces::of(Foreign::NOBODY, self.size.count());
        }
    }

    /// Only after [`S2Ground::share`].
    pub(crate) fn set_obstacle(&mut self, p: Pt, blocking: Blocking) {
        let i = self.size.index(p);
        self.obstacles[i] = blocking;
    }

    /// Only after [`S2Ground::share`].
    pub(crate) fn set_foreign_owner(&mut self, p: Pt, owner: Foreign) {
        let i = self.size.index(p);
        self.foreign[i] = owner;
    }

    pub fn set_landscape(&mut self, landscape: FileLandscape) {
        self.landscape = match landscape {
            FileLandscape::Greenland => 0,
            FileLandscape::Wasteland => 1,
            FileLandscape::Winterworld => 2,
        };
    }

    fn number(&mut self, surface: Surface) -> u8 {
        match self.surfaces.iter().position(|&s| s == surface) {
            Some(i) => i as u8,
            None if self.surfaces.len() < 256 => {
                self.surfaces.push(surface);
                self.surfaces.len() as u8 - 1
            }
            None => 0,
        }
    }

    /// Changes the two triangles of a node.
    pub fn set_surfaces(&mut self, p: Pt, below: Surface, lower_right: Surface) {
        let pair = [self.number(below), self.number(lower_right)];
        let i = self.size.index(p);
        self.triangles[i] = pair;
    }

    /// Makes all six triangles around a node the same.
    pub fn set_around(&mut self, p: Pt, surface: Surface) {
        use crate::geometry::Dir;
        let s = self.number(surface);
        let (nw, ne, w) = (
            self.size.index(self.size.neighbour(p, Dir::NW)),
            self.size.index(self.size.neighbour(p, Dir::NE)),
            self.size.index(self.size.neighbour(p, Dir::W)),
        );
        self.triangles[nw] = [s; 2];
        self.triangles[ne][0] = s;
        self.triangles[w][1] = s;
        let i = self.size.index(p);
        self.triangles[i] = [s; 2];
    }

    /// Takes over a triangle as the map file has it. Unknown numbers become land nobody can
    /// use, so that a damaged map still loads.
    pub fn set_terrain(&mut self, p: Pt, landscape: FileLandscape, below: u8, lower_right: u8) {
        let [a, b] = [below, lower_right].map(|id| surface(landscape, id));
        self.set_surfaces(p, a, b);
    }
}

/// What a terrain number of a landscape allows.
pub fn surface(landscape: FileLandscape, id: u8) -> Surface {
    let Some(terrain) = landscape.terrain(id) else {
        return Surface { kind: SurfaceKind::Lava, allows: Use::Nothing, humidity: 0 };
    };
    Surface {
        kind: match terrain.kind {
            Kind::Land => SurfaceKind::Land,
            Kind::Water => SurfaceKind::Water,
            Kind::Lava => SurfaceKind::Lava,
            Kind::Snow => SurfaceKind::Snow,
            Kind::Mountain => SurfaceKind::Mountain,
        },
        allows: match terrain.property {
            Property::Buildable => Use::Build,
            Property::Mineable => Use::Mine,
            Property::Walkable => Use::Walk,
            Property::Shippable => Use::Sail,
            Property::Unwalkable => Use::Nothing,
            Property::Unreachable => Use::Danger,
        },
        humidity: terrain.humidity,
    }
}

impl Ground for S2Ground {
    fn size(&self) -> Size {
        self.size
    }

    fn height(&self, p: Pt) -> u8 {
        self.heights[self.size.index(p)]
    }

    fn set_height(&mut self, p: Pt, height: u8) {
        let i = self.size.index(p);
        self.heights[i] = height;
    }

    fn below(&self, p: Pt) -> Surface {
        self.surfaces[usize::from(self.triangles[self.size.index(p)][0])]
    }

    fn lower_right(&self, p: Pt) -> Surface {
        self.surfaces[usize::from(self.triangles[self.size.index(p)][1])]
    }

    fn resource(&self, p: Pt) -> Resource {
        self.resources[self.size.index(p)]
    }

    fn set_resource(&mut self, p: Pt, resource: Resource) {
        let i = self.size.index(p);
        self.resources[i] = resource;
    }

    fn steep(&self) -> bool {
        self.steep
    }

    fn trees(&self) -> &[u8] {
        TREES[usize::from(self.landscape)]
    }

    fn obstacle(&self, p: Pt) -> Blocking {
        self.obstacles.get(self.size.index(p)).copied().unwrap_or_default()
    }

    fn foreign_owner(&self, p: Pt) -> Foreign {
        self.foreign.get(self.size.index(p)).copied().unwrap_or_default()
    }
}

/// The land a state stands on.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Land {
    S2(S2Ground),
}

impl Ground for Land {
    fn size(&self) -> Size {
        let Self::S2(g) = self;
        g.size()
    }

    fn height(&self, p: Pt) -> u8 {
        let Self::S2(g) = self;
        g.height(p)
    }

    fn set_height(&mut self, p: Pt, height: u8) {
        let Self::S2(g) = self;
        g.set_height(p, height);
    }

    fn below(&self, p: Pt) -> Surface {
        let Self::S2(g) = self;
        g.below(p)
    }

    fn lower_right(&self, p: Pt) -> Surface {
        let Self::S2(g) = self;
        g.lower_right(p)
    }

    fn resource(&self, p: Pt) -> Resource {
        let Self::S2(g) = self;
        g.resource(p)
    }

    fn set_resource(&mut self, p: Pt, resource: Resource) {
        let Self::S2(g) = self;
        g.set_resource(p, resource);
    }

    fn steep(&self) -> bool {
        let Self::S2(g) = self;
        g.steep()
    }

    fn trees(&self) -> &[u8] {
        let Self::S2(g) = self;
        g.trees()
    }

    fn obstacle(&self, p: Pt) -> Blocking {
        let Self::S2(g) = self;
        g.obstacle(p)
    }

    fn foreign_owner(&self, p: Pt) -> Foreign {
        let Self::S2(g) = self;
        g.foreign_owner(p)
    }
}
