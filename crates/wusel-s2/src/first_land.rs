// SPDX-License-Identifier: GPL-3.0-or-later

//! A world of The Settlers I as land of this crate.
//!
//! The first game counts its cells along slanting columns, this crate in rows whose odd ones
//! lie half a node to the right: the cell in column `c` and row `r` is the node
//! `(c - ⌈r / 2⌉, r)`. Such a world is as wide below as above, but it goes on there half a
//! world to the side, which is the `shift` of [`Size::leaning`]. The directions and the two
//! triangles of a cell are the same in both games.

use crate::State;
use crate::data::Quality;
use crate::geometry::{Pt, Size};
use crate::ground::{Land, Resource, ResourceKind, S2Ground, Surface, SurfaceKind, Use};
use crate::loader::LoadError;
use crate::nature::{Decoration, Picture};
use crate::object::Kind;
use crate::settings::{PlayerSetup, Settings};
use wusel_formats_s1::map::{Map, Mineral, Size as WorldSize};
use wusel_stats::Changes;

/// Archive of the [`Picture`]s of things that only the first game has; the index is the
/// number of the thing in its worlds.
pub const FIRST_PICTURES: u8 = 201;

/// Most fish and ore of a cell.
const MOST: u8 = 31;

/// The node of a cell.
pub fn node(size: WorldSize, column: usize, row: usize) -> Pt {
    let columns = size.columns();
    let x = (column as i32 - row.div_ceil(2) as i32).rem_euclid(columns as i32);
    Pt::new(x as u16, row as u16)
}

/// The column and row of a node.
pub fn cell(size: WorldSize, p: Pt) -> (usize, usize) {
    let row = usize::from(p.y);
    ((usize::from(p.x) + row.div_ceil(2)) % size.columns(), row)
}

pub fn size(of: WorldSize) -> Size {
    let (w, h) = (of.columns() as u16, of.rows() as u16);
    Size::leaning(w, h, h / 2 % w)
}

/// What the sixteen kinds of ground allow.
pub fn surface(kind: u8) -> Surface {
    match kind {
        0..=3 => Surface::WATER,
        5 => Surface::MEADOW,
        4 | 6 | 7 => Surface { allows: Use::Uneven, ..Surface::MEADOW },
        8..=10 => Surface::DESERT,
        11..=13 => Surface::MOUNTAIN,
        // Nobody builds in the snow, but one can cross it.
        _ => Surface { kind: SurfaceKind::Snow, allows: Use::Walk, humidity: 0 },
    }
}

/// The land without what stands on it.
pub fn land(map: &Map) -> S2Ground {
    let mut land = S2Ground::flat(size(map.size), Surface::MEADOW);
    land.set_steep();
    for row in 0..map.size.rows() {
        for column in 0..map.size.columns() {
            use crate::ground::Ground;
            let (p, cell) = (node(map.size, column, row), map.cell(column as i32, row as i32));
            land.set_surfaces(p, surface(cell.up), surface(cell.down));
            land.set_height(p, cell.height);
            let kind = match cell.mineral {
                Some(Mineral::Gold) => ResourceKind::Gold,
                Some(Mineral::Iron) => ResourceKind::Iron,
                Some(Mineral::Coal) => ResourceKind::Coal,
                Some(Mineral::Stone) => ResourceKind::Granite,
                None if cell.up <= 3 && cell.down <= 3 => ResourceKind::Fish,
                None => ResourceKind::Nothing,
            };
            if kind != ResourceKind::Nothing && cell.amount > 0 {
                land.set_resource(p, Resource { kind, amount: cell.amount.min(MOST) });
            }
        }
    }
    land
}

impl State {
    /// A world of the first game. Players without a place for their castle choose it
    /// themselves.
    pub fn from_world(
        map: &Map,
        castles: &[Option<Pt>],
        players: &[PlayerSetup],
        settings: Settings,
        changes: &Changes,
        first: &Changes,
    ) -> Result<Self, LoadError> {
        let mut state = Self::new(Land::S2(land(map)), players, settings)?;
        state.set_numbers(changes);
        state.set_first_numbers(first);
        for row in 0..map.size.rows() {
            for column in 0..map.size.columns() {
                let object = map.cell(column as i32, row as i32).object;
                state.place_first_object(node(map.size, column, row), object);
            }
        }
        state.start(castles)?;
        Ok(state)
    }

    fn place_first_object(&mut self, p: Pt, object: u8) {
        // Eight looks of a tree and of a pine; the kinds of the second game stand for them.
        const TREES: [u8; 8] = [2, 1, 7, 6, 2, 1, 7, 6];
        const PINES: [u8; 8] = [0, 8, 0, 8, 0, 8, 0, 8];
        match object {
            8..=15 => drop(self.plant_tree(p, TREES[usize::from(object - 8)], 3)),
            16..=23 => drop(self.plant_tree(p, PINES[usize::from(object - 16)], 3)),
            // Eight blocks at most.
            72..=79 => drop(self.place_granite(p, object % 2, 79 - object)),
            24..=31 | 80..=92 => {
                let blocks = !matches!(object, 83..=87);
                let picture = Picture { archive: FIRST_PICTURES, index: object.into() };
                self.place(p, Kind::Decoration(Decoration { picture, size: u8::from(blocks) }));
            }
            _ => {}
        }
    }

    /// A good place for the castle of a player who does not choose himself: even ground,
    /// trees, stones and mountains close by, and nobody else near.
    pub fn best_castle(&self) -> Option<Pt> {
        self.best_castle_of(&mut Places::new(self))
    }

    /// The same where several players choose one after the other: what `places` found out about
    /// the land for the first of them is not looked at again.
    pub fn best_castle_of(&self, places: &mut Places) -> Option<Pt> {
        let size = self.world.size();
        for at in self.players.iter().filter_map(|p| p.hq) {
            places.taken(size, at);
        }
        let mut best: Option<(u32, Pt)> = None;
        for (i, p) in size.points().filter(|p| p.x % 2 == 0 && p.y % 2 == 0).enumerate() {
            let better = |land: u32| best.is_none_or(|(most, _)| land + 12 * places.near[i] > most);
            // (the rows from the top: of equal places the first one stays)
            if self.world.owner(p) != 0 || !places.land[i].is_none_or(better) || !self.castle_possible(p) {
                continue;
            }
            let land = places.land[i].unwrap_or_else(|| self.worth_for_castle(p));
            if better(land) {
                best = Some((land + 12 * places.near[i], p));
            }
            places.land[i] = Some(land);
        }
        best.map(|(_, p)| p)
    }

    /// What the land around a place is worth for a castle.
    fn worth_for_castle(&self, p: Pt) -> u32 {
        use crate::ground::Ground;
        let (mut room, mut trees, mut stones, mut ore, mut water) = (0u32, 0u32, 0u32, 0u32, 0u32);
        for q in self.world.size().around(p, 9) {
            room += u32::from(self.calc_quality(q) >= Quality::Castle);
            match self.object_at(q).map(|id| &self.get(id).kind) {
                Some(Kind::Tree(_)) => trees += 1,
                Some(Kind::Granite(_)) => stones += 1,
                _ => {}
            }
            let below = self.world.land.resource(q);
            ore += u32::from(matches!(below.kind, ResourceKind::Coal | ResourceKind::Iron | ResourceKind::Gold));
            water += u32::from(below.has(ResourceKind::Fish));
        }
        4 * room.min(40) + 3 * trees.min(25) + 12 * stones.min(6) + 2 * ore.min(30) + water.min(15)
    }
}

/// What is known of the places for castles, of every second node of every second row (which is
/// close enough).
pub struct Places {
    /// What the land is worth; nobody has looked yet where there is nothing.
    land: Vec<Option<u32>>,
    /// How far the next castle is, up to a third of the world.
    near: Vec<u32>,
    castles: Vec<Pt>,
}

impl Places {
    /// A castle changes the land as far as this at most: the places near it are looked at again.
    const CHANGED: u32 = 16;

    pub fn new(state: &State) -> Self {
        let size = state.world.size();
        let count = size.points().filter(|p| p.x % 2 == 0 && p.y % 2 == 0).count();
        Self { land: vec![None; count], near: vec![u32::from(size.w.min(size.h)) / 3; count], castles: Vec::new() }
    }

    fn taken(&mut self, size: Size, at: Pt) {
        if self.castles.contains(&at) {
            return;
        }
        self.castles.push(at);
        for (i, p) in size.points().filter(|p| p.x % 2 == 0 && p.y % 2 == 0).enumerate() {
            let distance = size.distance(p, at);
            self.near[i] = self.near[i].min(distance);
            if distance <= Self::CHANGED {
                self.land[i] = None;
            }
        }
    }
}
