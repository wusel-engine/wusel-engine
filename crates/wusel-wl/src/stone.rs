// SPDX-License-Identifier: GPL-3.0-or-later

//! Stone in the mountains of maps that have too little of it, for the option `mountain_stone`.
//!
//! In Settlers II a mountain without granite only means that stones come from the rocks on the
//! meadows. Widelands' tribes need the mountain: the Atlanteans get diamonds and quartz nowhere
//! else, the Empire most of its marble. These maps have hardly any empty rock, so part of the
//! coal, of which there is most, makes room. Every so many-th node of all mountains, the same
//! everywhere and nothing drawn by lot: so it is fair, and the same on every machine.

use crate::ground::{Ground, Size, caps};
use wusel_formats_wl::map::{Deposit, Map};

/// So much stone the mountains of a map shall have for every player.
pub const STONES: u32 = 500;
/// What a node gets: as much as it can hold.
const AMOUNT: u32 = 20;
/// Every so many-th node: the first that is enough, else the last.
const EVERY: [u16; 3] = [5, 4, 3];

const STONE: &str = "resource_stones";
const COAL: &str = "resource_coal";

/// The stone in the mountains of a map.
pub fn stones(map: &Map) -> u32 {
    let Some(kind) = number(map, STONE) else { return 0 };
    map.resources.iter().flatten().filter(|d| d.resource == kind).map(|d| d.amount).sum()
}

fn number(map: &Map, name: &str) -> Option<u16> {
    map.resource_names.iter().position(|n| n == name).map(|n| n as u16)
}

/// Before the match begins: more stone if there is less than [`STONES`] for each of so many
/// players. `ground`: the land of the map. Says how many nodes got some.
pub fn enrich(map: &mut Map, ground: &Ground, players: u32) -> usize {
    let missing = (players * STONES).saturating_sub(stones(map));
    if missing == 0 {
        return 0;
    }
    let (stone, coal) = (number(map, STONE), number(map, COAL));
    let size: Size = ground.size;
    let rock = |i: usize| ground[size.point(i)].max_caps & caps::MINE != 0;
    let has_room = |d: &Option<Deposit>| d.is_none_or(|d| d.amount == 0 || Some(d.resource) == coal);
    let room: Vec<usize> = (0..size.count()).filter(|i| has_room(&map.resources[*i]) && rock(*i)).collect();
    let chosen = |every: u16| -> Vec<usize> {
        // (spread evenly: with every fifth or fourth no two of them are neighbours)
        let on = |i: &usize| {
            let p = size.point(*i);
            (u32::from(p.x) + 2 * u32::from(p.y)) % u32::from(every) == 0
        };
        room.iter().copied().filter(on).collect()
    };
    let mut nodes = Vec::new();
    for every in EVERY {
        nodes = chosen(every);
        if nodes.len() as u32 * AMOUNT >= missing {
            break;
        }
    }
    let resource = stone.unwrap_or_else(|| {
        map.resource_names.push(STONE.into());
        map.resource_names.len() as u16 - 1
    });
    for i in &nodes {
        map.resources[*i] = Some(Deposit { resource, amount: AMOUNT, at_first: AMOUNT });
    }
    nodes.len()
}
