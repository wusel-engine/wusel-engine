// SPDX-License-Identifier: GPL-3.0-or-later

//! What the terrain numbers of the games mean.
//!
//! In Settlers III and IV only some terrains may touch, because only for
//! those pairs there are transition pictures. The allowed pairs form a tree
//! with deep water at its root; it is the `parent` in the tables below.

use crate::doc::{Document, Game, Layer};
use std::sync::OnceLock;

/// Deepest water in Settlers III and IV; the edge of a map is made of it.
pub const DEEP: u16 = 7;
pub const SHORE: u16 = 0;
pub const GRASS: u16 = 16;
pub const BEACH: u16 = 48;
pub const RIVER: u16 = 99;
/// The part of mountains that holds ore.
pub const MOUNTAIN: u16 = 32;

/// What can be done on a terrain, the same for all games.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Kind {
    Water,
    River,
    Beach,
    Grass,
    DryGrass,
    Path,
    /// Foot of a mountain, without ore.
    Rock,
    /// Mines are built here.
    Mountain,
    Snow,
    Desert,
    Swamp,
    Mud,
    Lava,
}

impl Kind {
    /// Nobody can walk there.
    pub fn is_blocked(self) -> bool {
        matches!(self, Kind::Water | Kind::Snow | Kind::Swamp | Kind::Lava)
    }

    /// Houses (not mines) can stand there.
    pub fn is_building_land(self) -> bool {
        matches!(self, Kind::Grass | Kind::DryGrass | Kind::Path | Kind::Desert)
    }
}

/// A terrain of Settlers III or IV.
#[derive(Debug, Clone, Copy)]
pub struct Terrain {
    /// Number in the map file.
    pub id: u16,
    /// For texts and scripts.
    pub key: &'static str,
    pub kind: Kind,
    /// The terrain that lies between this one and the rest of the map.
    pub parent: u16,
    /// Only there to lead over to another terrain; not offered in the editor.
    pub is_edge: bool,
    /// Red, green, blue for maps seen from far away.
    pub colour: [u8; 3],
}

const fn t(id: u16, key: &'static str, kind: Kind, parent: u16, is_edge: bool, colour: u32) -> Terrain {
    let [_, r, g, b] = colour.to_be_bytes();
    Terrain { id, key, kind, parent, is_edge, colour: [r, g, b] }
}

/// Settlers III has the same numbers, but not all of them.
#[rustfmt::skip]
const S4: &[Terrain] = &[
    t(7, "water_8", Kind::Water, 7, false, 0x10386C),
    t(6, "water_7", Kind::Water, 7, false, 0x123E76),
    t(5, "water_6", Kind::Water, 6, false, 0x144480),
    t(4, "water_5", Kind::Water, 5, false, 0x174C8A),
    t(3, "water_4", Kind::Water, 4, false, 0x1B5594),
    t(2, "water_3", Kind::Water, 3, false, 0x205F9E),
    t(1, "water_2", Kind::Water, 2, false, 0x276BA8),
    t(0, "water_1", Kind::Water, 1, false, 0x3079B2),
    t(48, "beach", Kind::Beach, 0, false, 0xD2BE78),
    t(16, "grass", Kind::Grass, 48, false, 0x4A8A28),
    t(17, "grass_rock", Kind::Rock, 16, true, 0x5E7E3A),
    t(33, "rock", Kind::Rock, 17, true, 0x74705C),
    t(32, "mountain", Kind::Mountain, 33, false, 0x7C746A),
    t(35, "mountain_snow", Kind::Rock, 32, true, 0x9A9690),
    t(129, "snow_edge", Kind::Snow, 35, true, 0xC8C8CC),
    t(128, "snow", Kind::Snow, 129, false, 0xF0F0F4),
    t(20, "grass_desert", Kind::Desert, 16, true, 0x8E9C3E),
    t(65, "desert_edge", Kind::Desert, 20, true, 0xC2AE5C),
    t(64, "desert", Kind::Desert, 65, false, 0xD8B868),
    t(21, "grass_swamp", Kind::Grass, 16, true, 0x46782C),
    t(81, "swamp_edge", Kind::Swamp, 21, true, 0x3C5E34),
    t(80, "swamp", Kind::Swamp, 81, false, 0x344E32),
    t(23, "grass_mud", Kind::Mud, 16, true, 0x5C7030),
    t(145, "mud_edge", Kind::Mud, 23, true, 0x62502C),
    t(144, "mud", Kind::Mud, 145, false, 0x5C4428),
    t(25, "grass_dry", Kind::DryGrass, 16, true, 0x6C8E30),
    t(24, "dry_grass", Kind::DryGrass, 25, false, 0x8A9440),
    t(18, "dark_grass", Kind::Grass, 16, false, 0x3E7A26),
    t(28, "dusty_path", Kind::Path, 16, false, 0x8C8048),
    t(29, "paved_path", Kind::Path, 16, false, 0x8E8A7A),
    t(96, "river_1", Kind::River, 16, false, 0x3A84BC),
    t(97, "river_2", Kind::River, 16, false, 0x3A84BC),
    t(98, "river_3", Kind::River, 16, false, 0x3A84BC),
    t(99, "river_4", Kind::River, 16, false, 0x3A84BC),
];

/// Terrains of Settlers IV that Settlers III does not have.
const NOT_IN_S3: [u16; 5] = [18, 24, 25, 28, 29];

/// Steps between terrains, and which are how far away from which. Terrains
/// are numbered by their place in [`Table::terrains`], sets of them are bits.
#[derive(Debug)]
pub(crate) struct Steps {
    /// Everything at most one step away, itself included.
    pub near: Vec<u64>,
    /// `rings[t][d]`: everything exactly `d` steps from `t`.
    pub rings: Vec<Vec<u64>>,
}

impl Steps {
    fn new(near: Vec<u64>) -> Self {
        let rings = (0..near.len())
            .map(|i| {
                let mut rings = vec![1u64 << i];
                let mut all = 1u64 << i;
                loop {
                    let wider = widen(&near, all);
                    if wider == all {
                        return rings;
                    }
                    rings.push(wider & !all);
                    all = wider;
                }
            })
            .collect();
        Steps { near, rings }
    }

    pub fn widen(&self, set: u64) -> u64 {
        widen(&self.near, set)
    }

    /// The member of a set with the fewest steps to `t`.
    pub fn nearest(&self, set: u64, t: usize) -> usize {
        let ring = self.rings[t].iter().map(|r| r & set).find(|&r| r != 0);
        ring.map_or(t, |r| r.trailing_zeros() as usize)
    }

    pub fn within(&self, t: usize, d: usize) -> u64 {
        self.rings[t].iter().take(d + 1).fold(0, |a, b| a | b)
    }
}

fn widen(near: &[u64], mut set: u64) -> u64 {
    let mut out = 0;
    while set != 0 {
        out |= near[set.trailing_zeros() as usize];
        set &= set - 1;
    }
    out
}

/// The terrains of Settlers III or IV.
#[derive(Debug)]
pub struct Table {
    pub game: Game,
    pub terrains: Vec<Terrain>,
    /// Place in `terrains` by the number in the map, 0xFF = unknown.
    places: [u8; 256],
    /// Along the tree only. Rivers stand for the ground they run through.
    pub(crate) tree: Steps,
    /// The same with grass right at the water, as it is at river mouths.
    pub(crate) banks: Steps,
    /// Allowed neighbours by place, itself included.
    allowed: Vec<u64>,
}

impl Table {
    fn new(game: Game) -> Self {
        let mut terrains = S4.to_vec();
        if game == Game::S3 {
            terrains.retain(|t| !NOT_IN_S3.contains(&t.id));
            for t in &mut terrains {
                if t.kind == Kind::River {
                    t.parent = BEACH;
                }
            }
        }
        let mut places = [0xFF; 256];
        for (i, t) in terrains.iter().enumerate() {
            places[t.id as usize] = i as u8;
        }
        let place = |id: u16| places[id as usize] as usize;
        let mut near: Vec<u64> = (0..terrains.len()).map(|i| 1 << i).collect();
        let join = |near: &mut Vec<u64>, a: u16, b: u16| {
            near[place(a)] |= 1 << place(b);
            near[place(b)] |= 1 << place(a);
        };
        for t in &terrains {
            join(&mut near, t.id, t.parent);
        }
        let tree = Steps::new(near.clone());
        if game == Game::S4 {
            join(&mut near, SHORE, GRASS);
        }
        let banks = Steps::new(near.clone());
        let rivers = 96..=99;
        for a in rivers.clone() {
            for b in rivers.clone() {
                join(&mut near, a, b);
            }
            join(&mut near, a, GRASS);
            if game == Game::S3 || a == RIVER {
                join(&mut near, a, SHORE);
            }
        }
        Table { game, terrains, places, tree, banks, allowed: near }
    }

    /// `None` for games whose terrains belong to triangles.
    pub fn of(game: Game) -> Option<&'static Table> {
        static S3: OnceLock<Table> = OnceLock::new();
        static S4: OnceLock<Table> = OnceLock::new();
        match game {
            Game::S3 => Some(S3.get_or_init(|| Table::new(game))),
            Game::S4 => Some(S4.get_or_init(|| Table::new(game))),
            _ => None,
        }
    }

    pub fn get(&self, id: u16) -> Option<&Terrain> {
        self.terrains.get(self.place(id)?)
    }

    pub(crate) fn place(&self, id: u16) -> Option<usize> {
        let place = *self.places.get(id as usize)?;
        (place != 0xFF).then_some(place as usize)
    }

    /// Whether two terrains may lie next to each other.
    pub fn allowed(&self, a: u16, b: u16) -> bool {
        match (self.place(a), self.place(b)) {
            (Some(a), Some(b)) => self.allowed[a] & 1 << b != 0,
            _ => false,
        }
    }

    /// Pairs without a transition picture that shipped maps have all the
    /// same: rivers right on a beach, and paths of both kinds.
    pub fn tolerated(&self, a: u16, b: u16) -> bool {
        let river = |t| (96..=99).contains(&t);
        let (a, b) = (a.min(b), a.max(b));
        (river(b) && matches!(a, SHORE | BEACH)) || (a, b) == (28, 29)
    }
}

/// The coarse kind of a terrain number; `None` if the game has no such
/// terrain. For Widelands the numbers of a new map: see [`kinds`] and
/// [`Document::terrain_kind`] for others.
pub fn kind(ground: Game, landscape: u8, id: u16) -> Option<Kind> {
    use wusel_formats_s2::terrain::{Kind as S2Kind, Landscape, Property};
    match ground {
        Game::S3 | Game::S4 => Some(Table::of(ground)?.get(id)?.kind),
        Game::S2 => {
            let t = Landscape::from_map(landscape)?.terrain(id as u8)?;
            Some(match (t.kind, t.property) {
                (S2Kind::Water, _) => Kind::Water,
                (S2Kind::Lava, _) => Kind::Lava,
                (S2Kind::Snow, _) => Kind::Snow,
                (S2Kind::Mountain, Property::Mineable) => Kind::Mountain,
                (_, Property::Buildable) => Kind::Grass,
                (_, Property::Mineable) => Kind::Mountain,
                (_, Property::Walkable) => Kind::Desert,
                (_, Property::Shippable) => Kind::Water,
                (_, Property::Unwalkable | Property::Unreachable) => Kind::Swamp,
            })
        }
        Game::S1 => crate::s1::kind(id),
        Game::Widelands => crate::wl::TERRAINS.get(usize::from(id)).map(|t| t.kind),
    }
}

/// The kind of every number, for looking up many points.
pub fn kinds(doc: &Document) -> Vec<Option<Kind>> {
    let count = doc.terrains().len().max(256) as u16;
    (0..count).map(|id| doc.terrain_kind(id)).collect()
}

impl Document {
    /// What a terrain number of this map means.
    pub fn terrain_kind(&self, id: u16) -> Option<Kind> {
        match self.ground() {
            Game::Widelands => {
                let name = self.terrains().get(usize::from(id))?;
                crate::wl::terrain(name, id.into()).map(|t| t.kind)
            }
            ground => kind(ground, self.landscape(), id),
        }
    }

    /// Whether a point is under water: with triangles all six around it.
    pub fn is_water(&self, i: usize) -> bool {
        self.around_point(i).all(|k| k == Some(Kind::Water))
    }

    /// The kinds of ground a point touches: one with rings, six with
    /// triangles.
    pub fn around_point(&self, i: usize) -> impl Iterator<Item = Option<Kind>> + use<> {
        let of = |v: u16| self.terrain_kind(v);
        let mut out = [None; 6];
        let mut n = 1;
        if self.ground().has_triangles() {
            for (o, t) in out.iter_mut().zip(self.grid().triangles_around(i)) {
                *o = t.and_then(|(j, second)| of(self.get(layer_of(second), j)));
            }
            n = 6;
        } else {
            out[0] = of(self.get(Layer::Ground, i));
        }
        out.into_iter().take(n)
    }
}

pub fn layer_of(second: bool) -> Layer {
    if second { Layer::Ground2 } else { Layer::Ground }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trees_hang_together() {
        for game in [Game::S3, Game::S4] {
            let table = Table::of(game).unwrap();
            assert!(table.terrains.len() <= 64);
            for t in &table.terrains {
                let all: u32 = table.tree.rings[table.place(t.id).unwrap()].iter().map(|r| r.count_ones()).sum();
                assert_eq!(all as usize, table.terrains.len());
            }
            // from deep water to the snow
            let (deep, snow) = (table.place(DEEP).unwrap(), table.place(128).unwrap());
            assert_eq!(table.tree.rings[deep].iter().position(|r| r & 1 << snow != 0), Some(15));
            assert!(table.allowed(16, 48) && table.allowed(99, 0) && table.allowed(96, 98));
            assert!(!table.allowed(16, 32) && !table.allowed(48, 17) && !table.allowed(200, 200));
        }
        let s4 = Table::of(Game::S4).unwrap();
        assert!(s4.allowed(0, 16) && !s4.allowed(0, 96) && !s4.allowed(48, 99));
        let s3 = Table::of(Game::S3).unwrap();
        assert!(!s3.allowed(0, 16) && s3.allowed(0, 96) && s3.allowed(48, 99) && s3.get(28).is_none());
        assert_eq!(kind(Game::S2, 0, 5), Some(Kind::Water));
        assert_eq!(kind(Game::S2, 0, 8), Some(Kind::Grass));
    }
}
