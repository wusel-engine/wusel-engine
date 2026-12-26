// Copyright (C) 2002 - 2026 by the Widelands Development Team
//
// Ported from Widelands (https://github.com/widelands/widelands), commit 9746dcea8b5c
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! The world of Widelands as far as maps need it: its terrains, what stands
//! on them, its animals, and what can be built where.
//!
//! The tables are taken from the game's data, so that maps can be drawn,
//! checked and made without it. Terrains and things of add-ons are not in
//! them; maps keep those all the same.

use crate::doc::{Document, Game, Layer, Resource};
use crate::grid::{EAST, Grid, NORTH_EAST, NORTH_WEST, SOUTH_EAST, SOUTH_WEST, WEST};
use crate::names;
use crate::s2::site;
use crate::terrain::{Kind, layer_of};
use wusel_formats_wl::growth;
use wusel_formats_wl::model::TerrainAffinity;

/// The parts of the world, in the order of [`Document::landscape`].
pub const THEMES: [&str; 4] = ["summer", "wasteland", "winter", "desert"];
pub const SUMMER: u8 = 0;
pub const WASTELAND: u8 = 1;
pub const WINTER: u8 = 2;
pub const DESERT: u8 = 3;

/// What people and builders can do on a terrain.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Is {
    Arable,
    Walkable,
    Water,
    /// Nobody gets even near.
    Unreachable,
    Mineable,
    Unwalkable,
}

impl Is {
    fn is_unwalkable(self) -> bool {
        matches!(self, Is::Water | Is::Unreachable | Is::Unwalkable)
    }
}

/// What can lie in the ground.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Holds {
    Nothing,
    Water,
    Fish,
    /// Coal, iron, gold and granite.
    Ore,
}

#[derive(Debug, Clone, Copy)]
pub struct Terrain {
    pub name: &'static str,
    /// The part of the world it belongs to.
    pub theme: u8,
    pub is: Is,
    pub kind: Kind,
    pub holds: Holds,
    /// So much of what it holds is there if the map says nothing.
    pub natural: u8,
    /// Temperature in Kelvin, humidity and fertility from 0 to 1000.
    pub soil: [u32; 3],
    pub colour: [u8; 3],
}

#[allow(clippy::too_many_arguments)]
const fn t(name: &'static str, theme: u8, is: Is, kind: Kind, holds: Holds, natural: u8, soil: [u32; 3], colour: u32) -> Terrain {
    let colour = [(colour >> 16) as u8, (colour >> 8) as u8, colour as u8];
    Terrain { name, theme, is, kind, holds, natural, soil, colour }
}

/// In the order of the original's editor. New maps number their terrains like
/// this; files store the names, so more can be added.
#[rustfmt::skip]
pub const TERRAINS: [Terrain; 69] = [
    t("summer_meadow1", SUMMER, Is::Arable, Kind::Grass, Holds::Water, 10, [100, 600, 700], 0x315826),
    t("summer_meadow2", SUMMER, Is::Arable, Kind::Grass, Holds::Water, 10, [100, 600, 650], 0x24540F),
    t("summer_meadow3", SUMMER, Is::Arable, Kind::Grass, Holds::Water, 10, [105, 550, 800], 0x23530F),
    t("summer_meadow4", SUMMER, Is::Arable, Kind::Grass, Holds::Water, 10, [110, 650, 750], 0x215100),
    t("summer_steppe", SUMMER, Is::Arable, Kind::DryGrass, Holds::Water, 5, [100, 400, 400], 0x787E2F),
    t("summer_steppe_barren", SUMMER, Is::Arable, Kind::DryGrass, Holds::Water, 4, [100, 150, 150], 0xB79E52),
    t("summer_mountain_meadow", SUMMER, Is::Arable, Kind::Grass, Holds::Nothing, 0, [75, 800, 450], 0x5F6F4D),
    t("summer_forested_mountain1", SUMMER, Is::Mineable, Kind::Mountain, Holds::Ore, 0, [50, 750, 500], 0x7B8763),
    t("summer_forested_mountain2", SUMMER, Is::Mineable, Kind::Mountain, Holds::Ore, 0, [50, 750, 500], 0x6F7F5A),
    t("summer_mountain1", SUMMER, Is::Mineable, Kind::Mountain, Holds::Ore, 0, [80, 100, 100], 0x747F66),
    t("summer_mountain2", SUMMER, Is::Mineable, Kind::Mountain, Holds::Ore, 0, [80, 100, 100], 0x6C765E),
    t("summer_mountain3", SUMMER, Is::Mineable, Kind::Mountain, Holds::Ore, 0, [80, 100, 100], 0x6C765E),
    t("summer_mountain4", SUMMER, Is::Mineable, Kind::Mountain, Holds::Ore, 0, [80, 100, 100], 0x747F66),
    t("summer_beach", SUMMER, Is::Walkable, Kind::Beach, Holds::Nothing, 0, [120, 600, 200], 0xEBDBA2),
    t("summer_swamp", SUMMER, Is::Unwalkable, Kind::Swamp, Holds::Water, 20, [105, 999, 100], 0x142D01),
    t("summer_snow", SUMMER, Is::Unreachable, Kind::Snow, Holds::Nothing, 0, [50, 999, 1], 0xC4E1F9),
    t("lava", SUMMER, Is::Unreachable, Kind::Lava, Holds::Nothing, 0, [1273, 1, 1], 0xD07907),
    t("summer_water", SUMMER, Is::Water, Kind::Water, Holds::Fish, 4, [100, 999, 1], 0x164274),
    t("ashes1", WASTELAND, Is::Arable, Kind::DryGrass, Holds::Water, 5, [120, 150, 900], 0x5D5A53),
    t("ashes2", WASTELAND, Is::Arable, Kind::DryGrass, Holds::Water, 4, [118, 130, 999], 0x8D7D6A),
    t("hardground1", WASTELAND, Is::Arable, Kind::Grass, Holds::Water, 10, [100, 250, 800], 0x7B6959),
    t("hardground2", WASTELAND, Is::Arable, Kind::Grass, Holds::Water, 10, [95, 150, 850], 0x6C6350),
    t("hardground3", WASTELAND, Is::Arable, Kind::Grass, Holds::Water, 10, [105, 200, 900], 0x5E5F4F),
    t("hardground4", WASTELAND, Is::Arable, Kind::Grass, Holds::Water, 10, [90, 200, 800], 0x5A584D),
    t("hardlava", WASTELAND, Is::Arable, Kind::DryGrass, Holds::Water, 0, [120, 100, 200], 0x2C3224),
    t("wasteland_forested_mountain1", WASTELAND, Is::Mineable, Kind::Mountain, Holds::Ore, 0, [110, 150, 950], 0x303625),
    t("wasteland_forested_mountain2", WASTELAND, Is::Mineable, Kind::Mountain, Holds::Ore, 0, [95, 200, 400], 0x2F3426),
    t("wasteland_mountain1", WASTELAND, Is::Mineable, Kind::Mountain, Holds::Ore, 0, [80, 50, 200], 0x21281B),
    t("wasteland_mountain2", WASTELAND, Is::Mineable, Kind::Mountain, Holds::Ore, 0, [80, 50, 200], 0x22281B),
    t("wasteland_mountain3", WASTELAND, Is::Mineable, Kind::Mountain, Holds::Ore, 0, [80, 50, 200], 0x262D1F),
    t("wasteland_mountain4", WASTELAND, Is::Mineable, Kind::Mountain, Holds::Ore, 0, [80, 50, 200], 0x2F3527),
    t("wasteland_beach", WASTELAND, Is::Walkable, Kind::Beach, Holds::Nothing, 0, [60, 400, 200], 0xA4917A),
    t("lava-stone1", WASTELAND, Is::Unreachable, Kind::Lava, Holds::Nothing, 0, [1273, 1, 1], 0x7F5716),
    t("lava-stone2", WASTELAND, Is::Unreachable, Kind::Lava, Holds::Nothing, 0, [1273, 1, 1], 0x2B2A1D),
    t("wasteland_water", WASTELAND, Is::Water, Kind::Water, Holds::Fish, 4, [100, 999, 1], 0x003F55),
    t("winter_taiga1", WINTER, Is::Arable, Kind::Grass, Holds::Water, 10, [50, 850, 450], 0xAEDADC),
    t("winter_taiga2", WINTER, Is::Arable, Kind::Grass, Holds::Water, 10, [55, 750, 450], 0xA5CDC7),
    t("winter_taiga3", WINTER, Is::Arable, Kind::Grass, Holds::Water, 10, [50, 800, 400], 0xA0C9BF),
    t("tundra_taiga", WINTER, Is::Arable, Kind::Grass, Holds::Water, 10, [40, 750, 400], 0xBFE6ED),
    t("winter_tundra", WINTER, Is::Arable, Kind::DryGrass, Holds::Water, 10, [35, 750, 300], 0xC7EDF7),
    t("snow", WINTER, Is::Arable, Kind::DryGrass, Holds::Water, 0, [25, 800, 100], 0xCBF1FD),
    t("winter_forested_mountain1", WINTER, Is::Mineable, Kind::Mountain, Holds::Ore, 0, [35, 700, 400], 0x9AAA87),
    t("winter_forested_mountain2", WINTER, Is::Mineable, Kind::Mountain, Holds::Ore, 0, [35, 700, 400], 0x91A18D),
    t("winter_mountain1", WINTER, Is::Mineable, Kind::Mountain, Holds::Ore, 0, [20, 300, 50], 0x8D9F90),
    t("winter_mountain2", WINTER, Is::Mineable, Kind::Mountain, Holds::Ore, 0, [20, 300, 50], 0x8EA398),
    t("winter_mountain3", WINTER, Is::Mineable, Kind::Mountain, Holds::Ore, 0, [20, 300, 50], 0x9B9189),
    t("winter_mountain4", WINTER, Is::Mineable, Kind::Mountain, Holds::Ore, 0, [20, 300, 50], 0x9D9289),
    t("ice", WINTER, Is::Walkable, Kind::Desert, Holds::Nothing, 0, [25, 500, 100], 0x8EC0E4),
    t("winter_beach", WINTER, Is::Walkable, Kind::Beach, Holds::Nothing, 0, [60, 500, 100], 0xC0BAB2),
    t("ice_floes", WINTER, Is::Water, Kind::Water, Holds::Fish, 0, [50, 999, 1], 0x4765A1),
    t("ice_floes2", WINTER, Is::Water, Kind::Water, Holds::Fish, 0, [50, 999, 1], 0x4562A0),
    t("winter_water", WINTER, Is::Water, Kind::Water, Holds::Fish, 4, [50, 999, 1], 0x1B3479),
    t("desert4", DESERT, Is::Arable, Kind::DryGrass, Holds::Water, 2, [168, 1, 100], 0xE4C856),
    t("drysoil", DESERT, Is::Arable, Kind::DryGrass, Holds::Water, 4, [172, 200, 200], 0xE7BA2C),
    t("desert_steppe", DESERT, Is::Arable, Kind::DryGrass, Holds::Water, 5, [155, 500, 500], 0x459314),
    t("meadow", DESERT, Is::Arable, Kind::Grass, Holds::Water, 10, [160, 600, 600], 0x3D7506),
    t("mountainmeadow", DESERT, Is::Arable, Kind::Grass, Holds::Water, 0, [145, 500, 500], 0x54740D),
    t("highmountainmeadow", DESERT, Is::Arable, Kind::Grass, Holds::Water, 0, [140, 400, 400], 0x72791C),
    t("desert_forested_mountain1", DESERT, Is::Mineable, Kind::Mountain, Holds::Ore, 0, [141, 500, 500], 0xA18730),
    t("desert_forested_mountain2", DESERT, Is::Mineable, Kind::Mountain, Holds::Ore, 0, [120, 500, 500], 0xB08428),
    t("mountain1", DESERT, Is::Mineable, Kind::Mountain, Holds::Ore, 0, [130, 50, 50], 0xB97A2C),
    t("mountain2", DESERT, Is::Mineable, Kind::Mountain, Holds::Ore, 0, [130, 50, 50], 0xAB742F),
    t("mountain3", DESERT, Is::Mineable, Kind::Mountain, Holds::Ore, 0, [130, 50, 50], 0xAB7F41),
    t("mountain4", DESERT, Is::Mineable, Kind::Mountain, Holds::Ore, 0, [130, 50, 50], 0x8D743C),
    t("desert1", DESERT, Is::Walkable, Kind::Desert, Holds::Nothing, 0, [167, 1, 1], 0xE6D16B),
    t("desert2", DESERT, Is::Walkable, Kind::Desert, Holds::Nothing, 0, [168, 1, 1], 0xF0E072),
    t("desert3", DESERT, Is::Walkable, Kind::Desert, Holds::Nothing, 0, [178, 1, 1], 0xEEDD63),
    t("desert_beach", DESERT, Is::Walkable, Kind::Beach, Holds::Nothing, 0, [179, 500, 100], 0xE3D382),
    t("desert_water", DESERT, Is::Water, Kind::Water, Holds::Fish, 4, [150, 999, 1], 0x006DAC),
];

/// The terrain with this name; `at` is where it probably is in the table.
pub fn terrain(name: &str, at: usize) -> Option<&'static Terrain> {
    match TERRAINS.get(at) {
        Some(t) if t.name == name => Some(t),
        _ => TERRAINS.iter().find(|t| t.name == name),
    }
}

/// The number of a terrain in a new map.
pub fn number(name: &str) -> Option<u16> {
    TERRAINS.iter().position(|t| t.name == name).map(|n| n as u16)
}

/// The meadow a new map of a theme consists of.
pub fn meadow(theme: u8) -> u16 {
    let name = ["summer_meadow1", "hardground1", "winter_taiga1", "meadow"];
    number(name.get(usize::from(theme)).unwrap_or(&name[0])).unwrap_or(0)
}

/// Kinds of trees: their name without the age, the theme they belong to, and
/// the soil they like: temperature, humidity, fertility, and how much a bad
/// soil matters.
#[rustfmt::skip]
pub const TREES: [(&str, u8, [u32; 4]); 22] = [
    ("alder_summer", SUMMER, [125, 650, 600, 60]),
    ("aspen_summer", SUMMER, [100, 600, 700, 80]),
    ("beech_summer", SUMMER, [110, 400, 600, 60]),
    ("birch_summer", SUMMER, [80, 650, 600, 60]),
    ("larch_summer", WINTER, [50, 800, 450, 80]),
    ("maple_winter", SUMMER, [110, 550, 800, 80]),
    ("oak_summer", SUMMER, [90, 700, 500, 60]),
    ("rowan_summer", SUMMER, [105, 650, 750, 80]),
    ("spruce_summer", WINTER, [60, 700, 500, 60]),
    ("palm_borassus_desert", DESERT, [180, 400, 400, 60]),
    ("palm_coconut_desert", DESERT, [130, 500, 600, 60]),
    ("palm_date_desert", DESERT, [160, 500, 500, 80]),
    ("palm_oil_desert", DESERT, [150, 550, 500, 80]),
    ("palm_roystonea_desert", DESERT, [160, 600, 600, 90]),
    ("cirrus_wasteland", WASTELAND, [110, 150, 950, 80]),
    ("liana_wasteland", WASTELAND, [120, 200, 700, 60]),
    ("mushroom_dark_wasteland", WASTELAND, [100, 200, 800, 80]),
    ("mushroom_green_wasteland", WASTELAND, [105, 200, 900, 80]),
    ("mushroom_red_wasteland", WASTELAND, [80, 350, 850, 60]),
    ("twine_wasteland", WASTELAND, [95, 200, 400, 80]),
    ("umbrella_green_wasteland", WASTELAND, [110, 200, 850, 80]),
    ("umbrella_red_wasteland", WASTELAND, [90, 150, 825, 80]),
];
/// How old a tree is, as its name says it.
pub const AGES: [&str; 4] = ["sapling", "pole", "mature", "old"];

/// Everything else that stands around: name and size, 0 for things in
/// nobody's way.
#[rustfmt::skip]
pub const THINGS: [(&str, u8); 95] = [
    ("pebble1", 0), ("pebble2", 0), ("pebble3", 0), ("pebble4", 0), ("pebble5", 0), ("pebble6", 0),
    ("mushroom1", 0), ("mushroom2", 0), ("snowman", 0), ("ruin1", 0), ("ruin2", 0), ("track_winter", 0),
    ("ruin3", 0), ("ruin4", 0), ("ruin5", 0), ("debris00", 1), ("debris02", 1), ("debris01", 1),
    ("bar-ruin00", 1), ("bar-ruin02", 2), ("bar-ruin03", 3), ("bar-ruin01", 3), ("skeleton1", 0),
    ("skeleton3", 0), ("skeleton2", 0), ("skeleton4", 0), ("artifact00", 1), ("artifact01", 1),
    ("artifact02", 1), ("artifact03", 1), ("grass1", 0), ("grass2", 0), ("grass3", 0), ("bush1", 0),
    ("bush2", 0), ("bush3", 0), ("bush4", 0), ("bush5", 0), ("cactus1", 0), ("cactus3", 0), ("cactus4", 0),
    ("cactus2", 0), ("standing_stone1_desert", 3), ("standing_stone1_summer", 3),
    ("standing_stone1_wasteland", 3), ("standing_stone1_winter", 3), ("standing_stone2_desert", 3),
    ("standing_stone2_summer", 3), ("standing_stone2_wasteland", 3), ("standing_stone2_winter", 3),
    ("standing_stone3_desert", 3), ("standing_stone3_summer", 3), ("standing_stone3_wasteland", 3),
    ("standing_stone3_winter", 3), ("standing_stone4_desert", 3), ("standing_stone4_summer", 3),
    ("standing_stone4_wasteland", 3), ("standing_stone4_winter", 3), ("standing_stone5_desert", 3),
    ("standing_stone5_summer", 3), ("standing_stone5_wasteland", 3), ("standing_stone5_winter", 3),
    ("standing_stone6", 0), ("standing_stone7", 0), ("blackland_rocks1", 3), ("blackland_rocks2", 3),
    ("blackland_rocks3", 3), ("blackland_rocks4", 3), ("blackland_rocks5", 3), ("blackland_rocks6", 3),
    ("desert_rocks1", 3), ("desert_rocks2", 3), ("desert_rocks3", 3), ("desert_rocks4", 3),
    ("desert_rocks5", 3), ("desert_rocks6", 3), ("greenland_rocks1", 3), ("greenland_rocks2", 3),
    ("greenland_rocks3", 3), ("greenland_rocks4", 3), ("greenland_rocks5", 3), ("greenland_rocks6", 3),
    ("winterland_rocks1", 3), ("winterland_rocks2", 3), ("winterland_rocks3", 3), ("winterland_rocks4", 3),
    ("winterland_rocks5", 3), ("winterland_rocks6", 3), ("deadtree1", 0), ("deadtree2", 0), ("deadtree3", 0),
    ("deadtree4", 0), ("deadtree5", 0), ("deadtree6", 0), ("fallentree", 0),
];

/// The animals, by their numbers in [`Layer::Animal`] from 1. The numbers are
/// in files of the editor: new ones come last.
#[rustfmt::skip]
pub const CRITTERS: [&str; 16] = [
    "bunny", "sheep", "wisent", "wildboar", "chamois", "deer", "reindeer", "stag", "moose",
    "marten", "badger", "lynx", "fox", "wolf", "brownbear", "duck",
];

/// The largest amount of a resource.
pub fn most(kind: Resource) -> i32 {
    if kind == Resource::Water { 50 } else { 20 }
}

/// Steps between two starts, less the original's editor does not allow.
pub const START_DISTANCE: i32 = 24;

/// The kind of tree a name without its game belongs to, and its age.
pub fn tree(name: &str) -> Option<(usize, usize)> {
    let (kind, age) = name.rsplit_once('_')?;
    let age = AGES.iter().position(|a| *a == age)?;
    Some((TREES.iter().position(|t| t.0 == kind)?, age))
}

/// How much room a thing takes, 0 to 3; `None` if nobody knows it.
pub fn size(name: &str) -> Option<u8> {
    match tree(name) {
        Some(_) => Some(1),
        None => THINGS.iter().find(|t| t.0 == name).map(|t| t.1),
    }
}

/// The chance in 1000 that a tree of this kind survives on soil with this
/// temperature, humidity and fertility.
pub fn growth(tree: usize, [temperature, humidity, fertility]: [u32; 3]) -> u32 {
    let Some((_, _, likes)) = TREES.get(tree) else { return 0 };
    let affinity =
        TerrainAffinity { temperature: likes[0], humidity: likes[1], fertility: likes[2], pickiness: likes[3] };
    let chance = growth::chance(&affinity, fertility, humidity, temperature);
    (u64::from(chance) * 1000 / u64::from(growth::PRECISION)) as u32
}

/// The terrains of a map by their numbers.
pub fn terrains(doc: &Document) -> Vec<Option<&'static Terrain>> {
    doc.terrains().iter().enumerate().map(|(n, name)| terrain(name, n)).collect()
}

const LARGE: [usize; 3] = [WEST, NORTH_WEST, NORTH_EAST];
/// The way around a large building, from its door.
const AROUND_LARGE: [usize; 10] = [
    NORTH_EAST, NORTH_EAST, NORTH_WEST, WEST, WEST, SOUTH_WEST, SOUTH_WEST, SOUTH_EAST, EAST, EAST,
];
const AROUND_SMALL: [usize; 6] = [NORTH_EAST, NORTH_WEST, WEST, SOUTH_WEST, SOUTH_EAST, EAST];
/// Where a port looks for water, from two steps to its lower right.
const AROUND_PORT: [usize; 16] = [
    NORTH_EAST, NORTH_EAST, NORTH_EAST, NORTH_WEST, NORTH_WEST, WEST, WEST, WEST, SOUTH_WEST, SOUTH_WEST,
    SOUTH_WEST, SOUTH_EAST, SOUTH_EAST, EAST, EAST, EAST,
];

/// Everything needed to look at many points of one map.
pub struct Rules<'a> {
    doc: &'a Document,
    grid: &'a Grid,
    terrains: Vec<Option<&'static Terrain>>,
    /// By number of the object's name.
    sizes: Vec<u8>,
    starts: Vec<usize>,
}

impl<'a> Rules<'a> {
    pub fn new(doc: &'a Document, grid: &'a Grid) -> Self {
        let room = |name: &str| match name.split_once(':') {
            Some(("wl", own)) => size(own).unwrap_or(0),
            // things of other games are in the way like trees
            _ => u8::from(names::footprint(name).walk.is_some()),
        };
        let mut sizes = vec![0];
        sizes.extend(doc.names().iter().map(|(_, n)| room(n)));
        let starts = doc.info().players.iter().filter_map(|p| p.start);
        let starts = starts.filter_map(|(x, y)| grid.index(x, y)).collect();
        Rules { doc, grid, terrains: terrains(doc), sizes, starts }
    }

    pub fn around(&self, i: usize) -> [Option<&'static Terrain>; 6] {
        self.grid.triangles_around(i).map(|t| {
            let (j, second) = t?;
            *self.terrains.get(usize::from(self.doc.get(layer_of(second), j)))?
        })
    }

    /// (Terrains of add-ons are taken for land like any other.)
    fn is(&self, i: usize) -> [Is; 6] {
        self.around(i).map(|t| t.map_or(Is::Arable, |t| t.is))
    }

    fn step(&self, i: usize, dir: usize) -> usize {
        self.grid.step(i, dir).unwrap_or(i)
    }

    fn size(&self, i: usize) -> u8 {
        self.sizes.get(usize::from(self.doc.get(Layer::Object, i))).copied().unwrap_or(0)
    }

    /// Whether the ground lets people walk here.
    fn is_walkable(&self, i: usize) -> bool {
        let around = self.is(i);
        around.iter().any(|t| !t.is_unwalkable()) && !around.contains(&Is::Unreachable)
    }

    fn is_open(&self, i: usize) -> bool {
        self.size(i) == 0 && self.is_walkable(i)
    }

    /// Whether ships pass here.
    pub fn is_swimmable(&self, i: usize) -> bool {
        self.is(i).iter().all(|t| *t == Is::Water)
    }

    /// The size that terrain and neighbours allow, and whether it is a mine.
    /// `nature`: things need more distance.
    fn fits(&self, i: usize, nature: bool) -> (u8, bool) {
        if !self.is_open(i) {
            return (0, false);
        }
        let around = self.is(i);
        let mines = around.iter().filter(|t| **t == Is::Mineable).count();
        if around.iter().any(|t| !matches!(t, Is::Arable | Is::Mineable)) || (mines > 0 && mines < 6) {
            return (0, false);
        }
        let near = self.grid.neighbours(i).map(|j| self.size(j)).filter(|&s| s > 0);
        let room = near.map(|s| 4u8.saturating_sub(s + u8::from(nature))).min().unwrap_or(3);
        (room.min(3), mines == 6)
    }

    /// Whether all points on a way are walkable without what stands there.
    fn is_way(&self, start: usize, way: &[usize]) -> bool {
        let mut at = start;
        self.is_walkable(start)
            && way.iter().all(|&d| {
                at = self.step(at, d);
                self.is_walkable(at)
            })
    }

    /// The largest thing that can be built at a point: values of
    /// [`mod@site`].
    pub fn place(&self, i: usize) -> u16 {
        if !self.is_open(i) {
            return site::NOTHING;
        }
        let door = self.step(i, SOUTH_EAST);
        let (mut fits, mine) = self.fits(i, true);
        if !self.is_open(door) || fits == 0 {
            return site::FLAG;
        }
        if fits == 3 && LARGE.iter().any(|&d| self.fits(self.step(i, d), false).0 < 3) {
            fits = 2;
        }
        // people can still walk around it
        if fits == 3 && !self.is_way(door, &AROUND_LARGE) {
            fits = 2;
        }
        if fits < 3 && !self.is_way(door, &AROUND_SMALL) {
            return site::FLAG;
        }
        let up = |j: usize| i32::from(self.doc.get(Layer::Height, j)) - i32::from(self.doc.get(Layer::Height, i));
        if mine {
            return if up(door) < 4 { site::MINE } else { site::FLAG };
        }
        let slope = self.grid.neighbours(i).map(|j| up(j).abs()).max().unwrap_or(0);
        if slope >= 4 || up(door).abs() >= 2 {
            return site::FLAG;
        }
        let ring = || self.grid.around(i, 2).into_iter().filter(|&j| self.grid.distance(i, j) == 2);
        if slope >= 3 || (fits >= 2 && ring().any(|j| up(j).abs() >= 3)) {
            fits = 1;
        }
        [site::HUT, site::HOUSE, site::CASTLE][usize::from(fits.clamp(1, 3)) - 1]
    }

    /// The same, with the headquarters around.
    pub fn site(&self, i: usize) -> u16 {
        let best = self.place(i);
        let near = self.starts.iter().map(|&s| self.grid.distance(i, s)).min().unwrap_or(i32::MAX);
        match near {
            1 => site::NOTHING,
            2 => best.min(site::HUT),
            _ => best,
        }
    }

    /// Whether ships reach a port at this point.
    pub fn has_dock(&self, i: usize) -> bool {
        let mut at = self.step(self.step(i, SOUTH_EAST), SOUTH_EAST);
        AROUND_PORT.iter().any(|&d| {
            let found = self.is_swimmable(at);
            at = self.step(at, d);
            found
        })
    }

    /// Whether a port can be built here.
    pub fn is_port(&self, i: usize) -> bool {
        self.place(i) == site::CASTLE && self.has_dock(i)
    }

    /// Whether something can lie in the ground at a point: two of the
    /// triangles around have to hold it.
    pub fn resource_fits(&self, i: usize, kind: Resource) -> bool {
        let holds = |t: &Terrain| match t.holds {
            Holds::Nothing => false,
            Holds::Water => kind == Resource::Water,
            Holds::Fish => kind == Resource::Fish,
            Holds::Ore => matches!(kind, Resource::Coal | Resource::Iron | Resource::Gold | Resource::Stone),
        };
        let known = !matches!(kind, Resource::Sulfur | Resource::Gems);
        known && self.around(i).iter().filter(|t| t.is_none_or(holds)).count() > 1
    }

    /// Temperature, humidity and fertility at a point.
    pub fn soil(&self, i: usize) -> [u32; 3] {
        let around = self.around(i);
        let known = around.iter().flatten().count().max(1) as u32;
        [0, 1, 2].map(|n| (around.iter().flatten().map(|t| t.soil[n]).sum::<u32>() + known / 2) / known)
    }
}

/// The heights around a point that a large building needs.
pub fn level_site(doc: &Document, grid: &Grid, at: usize) -> Vec<(usize, i32)> {
    let h = |i: usize| i32::from(doc.get(Layer::Height, i));
    let middle = h(at);
    let mut out = vec![(at, middle)];
    for (n, j) in grid.neighbours(at).enumerate() {
        let most = if n == SOUTH_EAST { 1 } else { 2 };
        out.push((j, h(j).clamp(middle - most, middle + most)));
    }
    let ring = grid.around(at, 2).into_iter().filter(|&j| grid.distance(at, j) == 2);
    out.extend(ring.map(|j| (j, h(j).clamp(middle - 2, middle + 2))));
    out
}

/// The name with its game: `wl:bush1`.
pub fn full(name: &str) -> String {
    format!("{}:{name}", Game::Widelands.prefix())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tables() {
        let mut names: Vec<&str> = TERRAINS.iter().map(|t| t.name).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), TERRAINS.len());
        for theme in 0..4 {
            let t = &TERRAINS[usize::from(meadow(theme))];
            assert_eq!((t.theme, t.is), (theme, Is::Arable));
            assert!(TREES.iter().any(|t| t.1 == theme));
        }
        assert_eq!(tree("palm_oil_desert_old"), Some((12, 3)));
        assert_eq!((size("alder_summer_pole"), size("bar-ruin02"), size("nothing")), (Some(1), Some(2), None));
        // an alder on wet meadow, and on lava
        assert!(growth(0, [110, 650, 750]) > 500);
        assert_eq!(growth(0, [1273, 1, 1]), 0);
    }

    #[test]
    fn large_buildings_need_room() {
        let mut doc = Document::new(Game::Widelands, 0, 64, 64).unwrap();
        let grid = doc.grid();
        let at = 20 * 64 + 20;
        assert_eq!(Rules::new(&doc, &grid).place(at), site::CASTLE);
        assert!(!Rules::new(&doc, &grid).is_port(at));
        let tree = doc.names.add("wl:alder_summer_old").unwrap();
        doc.put(Layer::Object, at + 1, tree);
        let rules = Rules::new(&doc, &grid);
        assert_eq!((rules.place(at + 1), rules.place(at), rules.place(at + 5)), (site::NOTHING, site::HOUSE, site::CASTLE));
        drop(rules);
        doc.put(Layer::Height, at, 14);
        assert_eq!(Rules::new(&doc, &grid).place(at), site::FLAG);
        let mountain = number("summer_mountain1").unwrap();
        for i in grid.around(at + 640, 4) {
            doc.put(Layer::Ground, i, mountain);
            doc.put(Layer::Ground2, i, mountain);
        }
        let rules = Rules::new(&doc, &grid);
        assert_eq!(rules.place(at + 640), site::MINE);
        assert!(rules.resource_fits(at + 640, Resource::Coal) && !rules.resource_fits(at + 640, Resource::Water));
        assert!(rules.resource_fits(at + 5, Resource::Water) && !rules.resource_fits(at + 5, Resource::Coal));
    }
}
