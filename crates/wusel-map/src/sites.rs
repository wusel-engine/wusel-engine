// SPDX-License-Identifier: GPL-3.0-or-later

//! What can be built where, for all games whose ground consists of triangles.

use crate::doc::{Document, Game, Resource};
use crate::grid::Grid;
pub use crate::s2::site;
use crate::{s1, s2, wl};

/// Everything needed to look at many points of one map.
pub enum Rules<'a> {
    S1(s1::Rules<'a>),
    S2(s2::Rules<'a>),
    Widelands(wl::Rules<'a>),
}

impl<'a> Rules<'a> {
    /// `None` for ground with rings, where every building needs other room.
    pub fn of(doc: &'a Document, grid: &'a Grid) -> Option<Self> {
        match doc.ground() {
            Game::S1 => Some(Rules::S1(s1::Rules::new(doc, grid))),
            Game::S2 => Some(Rules::S2(s2::Rules::new(doc, grid))),
            Game::Widelands => Some(Rules::Widelands(wl::Rules::new(doc, grid))),
            Game::S3 | Game::S4 => None,
        }
    }

    /// The largest thing that can be built at a point by ground, slopes and
    /// objects: values of [`mod@site`].
    pub fn place(&self, i: usize) -> u16 {
        match self {
            Rules::S1(r) => r.place(i),
            Rules::S2(r) => r.place(i),
            Rules::Widelands(r) => r.place(i),
        }
    }

    /// The same, with the headquarters around.
    pub fn site(&self, i: usize) -> u16 {
        match self {
            Rules::S1(r) => r.site(i),
            Rules::S2(r) => r.site(i),
            Rules::Widelands(r) => r.site(i),
        }
    }

    /// Whether something can lie in the ground at a point.
    pub fn resource_fits(&self, i: usize, kind: Resource) -> bool {
        match self {
            Rules::S1(r) => r.resource_fits(i, kind),
            Rules::S2(r) => r.resource_fits(i, kind),
            Rules::Widelands(r) => r.resource_fits(i, kind),
        }
    }

    /// A house, not a mine.
    pub fn is_building_land(&self, i: usize) -> bool {
        (site::HUT..=site::CASTLE).contains(&self.place(i))
    }
}
