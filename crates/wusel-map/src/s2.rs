// Copyright (C) 2009 - 2021 Marc Vester (XaserLE)
// Copyright (C) 2009 - 2021 Settlers Freaks <sf-team at siedler25.org>
// Ported from s25edit (https://github.com/Return-To-The-Roots/s25edit), commit 611d49a02578
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the map editor of Settlers II works out for every point: what can be
//! built there, what is in the ground, and a level place for a large
//! building.

use crate::doc::{Document, Layer, Resource};
use crate::grid::{Grid, SOUTH_EAST};
use crate::names;
use wusel_formats_s2::terrain::{Landscape, Property};

/// Values of [`Layer::Site`] (the lowest three bits; the others have no known
/// meaning).
pub mod site {
    pub const NOTHING: u16 = 0;
    pub const FLAG: u16 = 1;
    pub const HUT: u16 = 2;
    pub const HOUSE: u16 = 3;
    pub const CASTLE: u16 = 4;
    pub const MINE: u16 = 5;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Blocks {
    Nothing,
    /// Only its own place.
    Own,
    Tree,
    Granite,
}

fn blocks(object: u16) -> Blocks {
    match (object >> 8, object & 0xFF) {
        (0xC4..=0xC6, _) => Blocks::Tree,
        (0xCC | 0xCD, _) => Blocks::Granite,
        (0xC8 | 0xC9, 0x0B | 0x16..=0x21 | 0x2C..=0x35) => Blocks::Own,
        _ => Blocks::Nothing,
    }
}

/// Everything needed to look at many points of one map.
pub struct Rules<'a> {
    doc: &'a Document,
    grid: &'a Grid,
    /// By terrain number.
    properties: Vec<Option<Property>>,
    /// By number of the object's name.
    blocks: Vec<Blocks>,
    starts: Vec<usize>,
}

impl<'a> Rules<'a> {
    pub fn new(doc: &'a Document, grid: &'a Grid) -> Self {
        let landscape = Landscape::from_map(doc.landscape()).unwrap_or(Landscape::Greenland);
        let game = crate::doc::Game::S2;
        let block = |name: &str| {
            // things of other games block like trees or stone
            match names::object_number(game, name) {
                Some(n) => blocks(n),
                None if names::footprint(name).walk.is_some() => Blocks::Granite,
                None => Blocks::Nothing,
            }
        };
        let mut by_name = vec![Blocks::Nothing];
        by_name.extend(doc.names().iter().map(|(_, n)| block(n)));
        Rules {
            doc,
            grid,
            properties: (0..64).map(|id| landscape.terrain(id).map(|t| t.property)).collect(),
            blocks: by_name,
            starts: doc
                .info()
                .players
                .iter()
                .filter_map(|p| p.start)
                .filter_map(|(x, y)| grid.index(x, y))
                .collect(),
        }
    }

    /// What the six triangles around a point allow.
    fn around(&self, i: usize) -> [Option<Property>; 6] {
        self.grid.triangles_around(i).map(|t| {
            let (j, second) = t?;
            let terrain = self.doc.get(crate::terrain::layer_of(second), j);
            *self.properties.get(terrain as usize)?
        })
    }

    fn all(&self, i: usize, p: Property) -> bool {
        self.around(i).iter().all(|&t| t == Some(p))
    }

    fn blocks(&self, i: usize) -> Blocks {
        self.blocks.get(self.doc.get(Layer::Object, i) as usize).copied().unwrap_or(Blocks::Nothing)
    }

    /// The largest thing that can be built at a point, going by ground,
    /// slopes and objects.
    pub fn place(&self, i: usize) -> u16 {
        let around = self.around(i);
        if around.contains(&Some(Property::Unreachable)) || self.blocks(i) != Blocks::Nothing {
            return site::NOTHING;
        }
        let count = |p| around.iter().filter(|&&t| t == Some(p)).count();
        let (houses, mines, flags) =
            (count(Property::Buildable), count(Property::Mineable), count(Property::Walkable));
        let mut best = match (houses, mines, flags) {
            (6, ..) => site::CASTLE,
            (_, 6, _) => site::MINE,
            (0, 0, 0) => return site::NOTHING,
            _ => site::FLAG,
        };

        // slopes
        let h = |j: usize| self.doc.get(Layer::Height, j) as i32;
        let here = h(i);
        let near: Vec<usize> = self.grid.neighbours(i).collect();
        let door = near.get(SOUTH_EAST).map_or(here, |&j| h(j));
        if best == site::CASTLE {
            if door > here + 1 || near.iter().any(|&j| (h(j) - here).abs() > 3) {
                best = site::FLAG;
            } else if self.ring(i).iter().any(|&j| (h(j) - here).abs() > 2) {
                best = site::HUT;
            }
        } else if best == site::MINE && door > here + 3 {
            best = site::FLAG;
        }

        // objects next to it
        for (n, &j) in near.iter().enumerate() {
            if best <= site::FLAG {
                break;
            }
            let b = self.blocks(j);
            if b == Blocks::Granite || (n == SOUTH_EAST && b != Blocks::Nothing) {
                best = site::FLAG;
            } else if b == Blocks::Tree && best != site::MINE {
                best = site::HUT;
            } else if b == Blocks::Own && best == site::CASTLE && matches!(n, 3..=5) {
                // a castle also covers the points to its left and above
                best = site::HOUSE;
            }
        }
        best
    }

    /// The same, with the headquarters around.
    pub fn site(&self, i: usize) -> u16 {
        let mut best = self.place(i);
        if best == site::NOTHING {
            return best;
        }
        for &s in &self.starts {
            match self.grid.distance(i, s) {
                1 => return site::NOTHING,
                2 if best > site::FLAG => {
                    // the points below and to the right are its door
                    let d = self.grid.way(i, s);
                    if d.a >= 1 && d.b >= 1 {
                        best = site::FLAG;
                    } else if best == site::CASTLE {
                        best = site::HOUSE;
                    }
                }
                _ => {}
            }
        }
        best
    }

    /// The twelve points two steps away.
    fn ring(&self, i: usize) -> Vec<usize> {
        let p = self.grid.hex(i);
        let two = crate::grid::Hex::within(2).filter(|d| d.steps() == 2);
        two.filter_map(|d| self.grid.at(p + d)).collect()
    }

    /// Whether something can lie in the ground at a point.
    pub fn resource_fits(&self, i: usize, kind: Resource) -> bool {
        match kind {
            Resource::Fish => self.all(i, Property::Shippable),
            Resource::Water => self.all(i, Property::Buildable),
            _ => self.all(i, Property::Mineable),
        }
    }

    /// The value of [`Layer::Resource`] after the ground around has changed:
    /// what was painted stays if it can; else drinking water under meadows,
    /// fish near a shore, and mountains without ore.
    pub fn resource(&self, i: usize) -> u16 {
        let old = self.doc.get(Layer::Resource, i);
        let fish = Resource::Fish.value(7);
        let kind = Resource::read(old).map(|r| r.0);
        if old != fish && kind.is_some_and(|k| self.resource_fits(i, k)) {
            return old;
        }
        if self.all(i, Property::Buildable) {
            Resource::Water.value(1)
        } else if self.all(i, Property::Mineable) {
            Resource::Coal.value(0)
        } else if self.all(i, Property::Shippable)
            && self.grid.neighbours(i).any(|j| !self.all(j, Property::Shippable))
        {
            fish
        } else {
            0
        }
    }

    /// Whether what is stored in the ground cannot be there.
    pub fn is_unfit(&self, i: usize) -> bool {
        let kind = Resource::read(self.doc.get(Layer::Resource, i));
        kind.is_some_and(|k| !self.resource_fits(i, k.0))
    }
}

/// The heights around a point that a large building needs: neighbours nearly
/// level, the one towards the door not higher, the ring around them close to
/// the middle.
pub fn level_site(doc: &Document, grid: &Grid, at: usize) -> Vec<(usize, i32)> {
    let h = |i: usize| doc.get(Layer::Height, i) as i32;
    let middle = h(at);
    let mut out = vec![(at, middle)];
    for (n, j) in grid.neighbours(at).enumerate() {
        let up = if n == SOUTH_EAST { 1 } else { 3 };
        out.push((j, h(j).clamp(middle - 3, middle + up)));
    }
    for j in grid.around(at, 2) {
        if grid.distance(at, j) == 2 {
            out.push((j, h(j).clamp(middle - 2, middle + 2)));
        }
    }
    out
}
