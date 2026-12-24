// Copyright (C) 2002-2026 by the Widelands Development Team
//
// Ported from Widelands (https://github.com/widelands/widelands), commit 9746dcea8b5c
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! A map of The Settlers II (or Return to the Roots) as one of Widelands: `S2MapLoader`.
//!
//! What is different on purpose:
//!
//! - The ground follows II's rules: where people can walk or build there, they can here, as far as
//!   Widelands has such a ground. The original calls some beaches meadows, reefs lava and flat
//!   mountains snow.
//! - II's trees on the map are all grown up. The original takes the place in their animation for
//!   an age.
//! - Of the trees that look like one of II's, the one that likes the ground best is taken.
//! - Fish and water are where the map has them, see [`Lies`].

use crate::ground::{Dir, Ground, Node, Pt, Size, caps};
use wusel_formats_s2::map::{Layer, Map as S2Map, Object, Resource};
use wusel_formats_s2::terrain::Landscape;
use wusel_formats_wl::growth::probability_to_grow;
use wusel_formats_wl::map::{Deposit, Immovable, Info, Map, Origin, Player};
use wusel_formats_wl::model::{Data, Terrain, TerrainId};

/// The steepest that somebody may make the land; the same as in II.
const STEEPEST: u8 = 5;
const HIGHEST: u8 = 60;
/// How far a place for somebody to begin or for a port is moved if nothing fits there.
const MOVE: u32 = 3;

/// How much lies in the ground where II's map has fish or water, which never end there. `None`:
/// what Widelands gives to such a ground on all maps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lies {
    pub fish: Option<u8>,
    pub water: Option<u8>,
}

impl Default for Lies {
    fn default() -> Self {
        Lies { fish: Some(20), water: Some(20) }
    }
}

/// Widelands' ground for a number in II's map.
pub fn terrain(landscape: Landscape, id: u8) -> &'static str {
    match landscape {
        Landscape::Greenland => match id {
            0 => "summer_steppe",
            1 => "summer_mountain1",
            2 => "summer_snow",
            3 => "summer_swamp",
            5 | 19 => "summer_water",
            // (6 is water so shallow that people walk through it)
            4 | 6 | 7 => "summer_beach",
            9 => "summer_meadow2",
            10 => "summer_meadow3",
            11 => "summer_mountain2",
            12 => "summer_mountain3",
            13 => "summer_mountain4",
            14 => "summer_steppe_barren",
            15 => "summer_meadow4",
            16 | 17 | 20..=22 => "lava",
            18 | 34 => "summer_mountain_meadow",
            _ => "summer_meadow1",
        },
        Landscape::Wasteland => match id {
            0 => "ashes1",
            1 => "wasteland_mountain1",
            2 => "lava-stone1",
            3 => "lava-stone2",
            4 | 6 | 7 => "wasteland_beach",
            5 | 19 => "wasteland_water",
            9 => "hardground2",
            10 => "hardground3",
            11 => "wasteland_mountain2",
            12 => "wasteland_mountain3",
            13 => "wasteland_mountain4",
            14 => "ashes2",
            15 => "hardground4",
            16 | 17 | 20..=22 => "lava",
            18 | 34 => "hardlava",
            _ => "hardground1",
        },
        Landscape::Winterworld => match id {
            0 => "winter_taiga1",
            1 => "winter_mountain1",
            2 => "ice_floes",
            3 => "ice_floes2",
            4 | 6 => "ice",
            5 | 19 => "winter_water",
            7 => "winter_beach",
            9 => "winter_taiga2",
            10 => "winter_taiga3",
            11 => "winter_mountain2",
            12 => "winter_mountain3",
            13 => "winter_mountain4",
            14 | 15 => "winter_tundra",
            16 | 17 | 20..=22 => "lava",
            18 | 34 => "snow",
            _ => "tundra_taiga",
        },
    }
}

/// The kinds that look like II's tree. A picture of II's for each of them is the same tree again.
fn trees(landscape: Landscape, kind: u8) -> &'static [&'static str] {
    if landscape == Landscape::Wasteland {
        return match kind {
            0 => &["twine_wasteland", "spruce_summer"],
            1 => &["liana_wasteland"],
            2 => &["mushroom_green_wasteland"],
            3 => &["umbrella_red_wasteland"],
            4 | 5 => &["umbrella_green_wasteland"],
            6 => &["cirrus_wasteland"],
            7 => &["mushroom_red_wasteland"],
            _ => &["mushroom_dark_wasteland"],
        };
    }
    match kind {
        0 => &["spruce_summer"],
        1 => &["birch_summer", "aspen_summer"],
        2 => &["oak_summer", "beech_summer", "maple_winter"],
        3 => &["palm_coconut_desert", "palm_borassus_desert", "palm_roystonea_desert"],
        4 | 5 => &["palm_date_desert", "palm_oil_desert"],
        6 => &["alder_summer"],
        7 => &["rowan_summer"],
        _ => &["larch_summer"],
    }
}

/// Plants, stones and bones by their number in II's map, if Widelands has something like it.
pub fn ornament(landscape: Landscape, index: u8) -> Option<&'static str> {
    const STANDING: [[&str; 5]; 3] = [
        ["standing_stone1_summer", "standing_stone2_summer", "standing_stone3_summer", "standing_stone4_summer", "standing_stone5_summer"],
        ["standing_stone1_wasteland", "standing_stone2_wasteland", "standing_stone3_wasteland", "standing_stone4_wasteland", "standing_stone5_wasteland"],
        ["standing_stone1_winter", "standing_stone2_winter", "standing_stone3_winter", "standing_stone4_winter", "standing_stone5_winter"],
    ];
    let winter = landscape.is_winter();
    Some(match index {
        0x01 => "mushroom1",
        0x02 => "pebble1",
        0x03 => "pebble2",
        0x04 => "pebble3",
        0x05 => "deadtree1",
        0x06 => "deadtree2",
        0x07 => "skeleton1",
        0x08 => "skeleton2",
        0x0A => "bush5",
        0x0C if winter => "snowman",
        0x0C => "cactus1",
        0x0D if winter => "track_winter",
        0x0D => "cactus2",
        0x0E => "grass1",
        0x0F => "grass3",
        0x10 => "bush3",
        0x11 => "bush1",
        0x12 => "bush4",
        0x13 => "bush2",
        0x14 => "grass2",
        0x18..=0x1C => STANDING[landscape as usize][usize::from(index - 0x18)],
        0x1D => "standing_stone6",
        0x1E => "standing_stone7",
        0x1F => "deadtree4",
        0x20 => "deadtree3",
        0x21 => "skeleton3",
        0x22 => "mushroom2",
        0x25 => "pebble4",
        0x26 => "pebble5",
        0x27 => "pebble6",
        _ => return None,
    })
}

fn animal(landscape: Landscape, value: u8) -> Option<&'static str> {
    Some(match value {
        1 => "bunny",
        2 => "fox",
        3 if landscape.is_winter() => "reindeer",
        3 => "stag",
        4 | 7 => "deer",
        5 | 8 => "duck",
        6 => "sheep",
        9 => "moose",
        _ => return None,
    })
}

/// The names of a map; each is there once.
#[derive(Default)]
struct Names(Vec<String>);

impl Names {
    fn number(&mut self, name: &str) -> u16 {
        let found = self.0.iter().position(|n| n == name);
        found.unwrap_or_else(|| {
            self.0.push(name.to_owned());
            self.0.len() - 1
        }) as u16
    }
}

/// `stone_for`: the mountains get stone if they have too little for so many players
/// ([`crate::stone`]); 0: they stay as they are.
pub fn convert(from: &S2Map, data: &Data, stone_for: u32) -> Result<Map, String> {
    let mut lies = Lies::default();
    if let Ok(v) = std::env::var("WUSEL_LIES") {
        let mut n = v.split(',').map(|n| n.parse::<u8>().ok());
        lies = Lies { fish: n.next().flatten(), water: n.next().flatten() };
    }
    convert_with(from, data, stone_for, lies)
}

pub fn convert_with(from: &S2Map, data: &Data, stone_for: u32, lies: Lies) -> Result<Map, String> {
    let header = &from.header;
    let landscape = from.landscape().map_err(|e| e.to_string())?;
    let size = Size::new(header.width, header.height);
    let place = |p: Pt| (p.x, p.y);

    let mut names = Names::default();
    let mut terrains = Vec::with_capacity(size.count());
    let mut kinds: Vec<TerrainId> = Vec::new();
    for p in size.points() {
        let (below, right) = from.terrains(p.x, p.y);
        terrains.push([right, below].map(|t| names.number(terrain(landscape, t))));
    }
    for name in &names.0 {
        kinds.push(data.terrain(name).ok_or_else(|| format!("no ground {name}"))?);
    }
    let heights: Vec<u8> = size.points().map(|p| from.at(Layer::Height, p.x, p.y).min(HIGHEST)).collect();
    let nodes = heights.iter().zip(&terrains).map(|(h, t)| Node { height: *h, terrains: t.map(|t| kinds[usize::from(t)].0), ..Default::default() });
    let mut ground = Ground::new(size, nodes.collect(), data, STEEPEST);
    ground.recalc_all();

    let mut out = Map {
        info: Info {
            name: header.title.clone(),
            author: header.author.clone(),
            theme: ["summer", "wasteland", "winter"][landscape as usize].into(),
            width: header.width,
            height: header.height,
            origin: Origin::default(),
            ..Default::default()
        },
        waterway_max_length: 0,
        max_height_difference: STEEPEST,
        heights,
        terrain_names: names.0,
        terrains,
        ..Default::default()
    };

    // ------------------------------------------------------------ what stands and walks there
    let (mut things, mut critters) = (Names::default(), Names::default());
    for p in size.points() {
        if let Some(name) = animal(landscape, from.at(Layer::Animals, p.x, p.y)) {
            out.critters.push((critters.number(name), place(p)));
        }
        let rocks = ["greenland", "blackland", "winterland"][landscape as usize];
        let name = match from.object(p.x, p.y) {
            Some(Object::Tree { kind, .. }) => {
                let around: [&Terrain; 6] = ground.terrains_around(p).map(|t| &data.terrains[t.index()]);
                best_tree(trees(landscape, kind), around, data).map(|t| format!("{t}_old"))
            }
            Some(Object::Granite { size, .. }) => Some(format!("{rocks}_rocks{}", size + 1)),
            Some(Object::Decoration { .. }) => ornament(landscape, from.at(Layer::ObjectIndex, p.x, p.y)).map(str::to_owned),
            Some(Object::Headquarters { .. } | Object::Unknown { .. }) | None => None,
        };
        if let Some(name) = name {
            out.immovables.push(Immovable { kind: things.number(&name), place: place(p), owner: 0 });
        }
    }
    (out.immovable_names, out.critter_names) = (things.0, critters.0);

    // ------------------------------------------------------------ what lies in the ground
    // (some maps say nothing about one of them)
    let water = lies.water.filter(|_| size.points().any(|p| from.has_water(p.x, p.y)));
    let fish = lies.fish.filter(|_| size.points().any(|p| matches!(from.resource(p.x, p.y), Some((Resource::Fish, _)))));
    let mut resources = Names::default();
    for p in size.points() {
        let found = match from.resource(p.x, p.y) {
            // (from 1 to 7 there, up to 20 here)
            Some((Resource::Coal, n)) => Some(("resource_coal", ore(n))),
            Some((Resource::Iron, n)) => Some(("resource_iron", ore(n))),
            Some((Resource::Gold, n)) => Some(("resource_gold", ore(n))),
            Some((Resource::Granite, n)) => Some(("resource_stones", ore(n))),
            Some((Resource::Fish, _)) => fish.map(|n| ("resource_fish", n)),
            Some((Resource::Water, _)) => water.map(|n| ("resource_water", if from.has_water(p.x, p.y) { n } else { 0 })),
            None => {
                // (no fish is there, or Widelands would put some)
                let sea = ground[p].max_caps & caps::SWIM != 0;
                fish.filter(|_| sea).map(|_| ("resource_fish", 0))
            }
        };
        out.resources.push(found.map(|(name, n)| Deposit { resource: resources.number(name), amount: u32::from(n), at_first: u32::from(n) }));
    }
    out.resource_names = resources.0;
    if stone_for > 0 {
        crate::stone::enrich(&mut out, &ground, stone_for);
    }

    // ------------------------------------------------------------ places to begin and for ports
    let big = |p: Pt| ground[p].max_caps & caps::SIZE == caps::BIG && ground[ground.next(p, Dir::SE)].max_caps & caps::FLAG != 0;
    for start in from.start_positions() {
        let p = start.map(|(x, y)| Pt::new(x, y));
        // (nothing fits: it stays, and what can be built there is built)
        out.starting_positions.push(p.map(|p| place(ground.region(p, MOVE).find(|q| big(*q)).unwrap_or(p))));
        out.info.players.push(Player::default());
    }
    for p in size.points().filter(|p| from.is_harbor(p.x, p.y)) {
        let fits = ground.region(p, MOVE).find(|q| {
            ground.port_spaces = vec![*q];
            ground.recalc(*q, 0);
            ground[*q].max_caps & caps::PORT != 0 && !ground.docks(*q, true).is_empty()
        });
        if let Some(q) = fits.map(place).filter(|q| !out.port_spaces.contains(q)) {
            out.port_spaces.push(q);
        }
    }
    Ok(out)
}

/// II counts from 1 to 7.
fn ore(n: u8) -> u8 {
    (u32::from(n) * 286 / 100) as u8
}

/// The first of those that like the ground best.
fn best_tree(kinds: &[&'static str], around: [&Terrain; 6], data: &Data) -> Option<&'static str> {
    let mut best: Option<(&'static str, u32)> = None;
    for kind in kinds {
        let Some(tree) = data.immovable(&format!("{kind}_old")) else { continue };
        let chance = data.immovables[tree.index()].terrain_affinity.as_ref().map_or(0, |a| probability_to_grow(a, around));
        if best.is_none_or(|b| chance > b.1) {
            best = Some((kind, chance));
        }
    }
    best.map(|b| b.0)
}
