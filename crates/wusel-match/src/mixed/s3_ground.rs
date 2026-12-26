//! The land of a map of Settlers IV as the rules of Settlers III see it. Both games have the same
//! grid with cells of the same shape, so a tile of Settlers III is a cell of Settlers IV.
//!
//! On the screen a cell of Settlers IV is 24 × 12 pixels large and a tile of Settlers III 16 × 9:
//! the pictures of Settlers III are drawn at 3/2 of their size.

use std::sync::LazyLock;
use wusel_formats_s3::map::Tile as MapTile;
use wusel_game::game::Game;
use wusel_game::grid::Pos;
use wusel_game::world::World;
use wusel_s3::geo;
use wusel_s3::ground::Ground;
use wusel_s3::kinds::{Landscape, Resource};
use wusel_s3::land::{S3Ground, Tile};

/// Settlers IV has up to 15 of something on a cell, Settlers III up to 127.
const MOST_S4: u32 = 15;
const MOST_S3: u32 = 127;

pub fn to_s3(c: Pos) -> geo::Pos {
    geo::at(c.x, c.y)
}

pub fn to_s4(p: geo::Pos) -> Pos {
    let (x, y) = p.xy();
    Pos::new(x, y)
}

/// The landscape of a terrain of Settlers IV. The numbers of the map files mean the same in both
/// games, as far as Settlers III knows them.
pub fn landscape(terrain: u8) -> Landscape {
    static ALL: LazyLock<[Landscape; 256]> = LazyLock::new(|| std::array::from_fn(|t| find_landscape(t as u8)));
    ALL[usize::from(terrain)]
}

fn find_landscape(terrain: u8) -> Landscape {
    match terrain {
        // dark and dry grass, paths: houses can be built there in Settlers IV
        18 | 24 | 25 | 28 | 29 => Landscape::Grass,
        // (no map has it)
        8 => Landscape::Water8,
        _ => {
            let tile = MapTile { height: 0, landscape: terrain, object: 0, owner: None, accessible: 0, resource: 0, resource_amount: 0 };
            tile.landscape_type().and_then(|l| Landscape::from_name(l.name())).unwrap_or(Landscape::Grass)
        }
    }
}

/// A step of Settlers IV is 1.2375 pixels high, one of Settlers III 2 pixels at 3/2 of its size.
pub fn height_to_s3(height: u8) -> u8 {
    ((u32::from(height) * 33 + 40) / 80) as u8
}

/// The hills of Settlers III have slopes that are as many steps high as those of Settlers IV, and
/// its steps are so much higher, in percent.
pub const STEEPER: u32 = 142;

pub fn height_to_s4(height: u8) -> u8 {
    ((u32::from(height) * 80 + 16) / 33).min(255) as u8
}

/// What lies below a cell or swims in it, from the number that Settlers IV has there.
pub fn resource_to_s3(there: u8, terrain: u8) -> (Resource, u8) {
    let water = terrain <= 8;
    let kind = match there >> 4 {
        0 if water => Resource::Fish,
        1 => Resource::Coal,
        2 => Resource::IronOre,
        3 => Resource::GoldOre,
        4 => Resource::Brimstone,
        // granite, which nobody digs for in Settlers III; there are no gems in Settlers IV, and
        // Egyptians need them
        5 => Resource::Gemstone,
        _ => return (Resource::Nothing, 0),
    };
    match u32::from(there & 15) {
        0 => (Resource::Nothing, 0),
        n => (kind, (n * MOST_S3 / MOST_S4) as u8),
    }
}

/// The amount that Settlers IV has when Settlers III has so many.
pub fn amount_to_s4(amount: u8) -> u8 {
    (u32::from(amount) * MOST_S4).div_ceil(MOST_S3) as u8
}

fn tile(world: &World, c: Pos) -> Tile {
    let i = world.idx(c);
    let (resource, amount) = resource_to_s3(world.resource[i], world.ground[i]);
    Tile { landscape: landscape(world.ground[i]), height: height_to_s3(world.height[i]), resource, amount }
}

/// The whole map, without what stands on it.
pub fn of(game: &Game, seed: u64) -> S3Ground {
    let world = &game.world;
    let mut ground = S3Ground::new(world.w, world.h, seed, |p| tile(world, to_s4(p)));
    // Nobody can go to the very end of a map of Settlers IV.
    let ends: Vec<geo::Pos> = ground.places().filter(|&p| world.near_edge(to_s4(p), 1)).collect();
    for p in ends {
        ground.set_blocked(p, true, true);
    }
    ground
}

/// A map of Settlers III as one of Settlers IV: a match of several games is always played on one
/// of those.
pub fn map_of_s3(map: &wusel_formats_s3::map::MapFile) -> Result<wusel_formats::map::MapFile, String> {
    let convert = || {
        let there = wusel_map::formats::read(map.bytes().to_vec())?;
        wusel_map::formats::for_playing(&wusel_map::convert::s3_to_s4(&there)?)
    };
    let bytes = convert().map_err(|e: wusel_map::Error| e.to_string())?;
    wusel_formats::map::MapFile::parse(bytes).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_there_and_back() {
        for amount in 1..=15 {
            let (kind, there) = resource_to_s3(0x10 | amount, 0x20);
            assert_eq!((kind, amount_to_s4(there)), (Resource::Coal, amount));
        }
        assert_eq!((amount_to_s4(0), amount_to_s4(1), amount_to_s4(127)), (0, 1, 15));
        for height in 0..=105 {
            assert_eq!(height_to_s3(height_to_s4(height)), height, "{height}");
        }
        assert_eq!(resource_to_s3(0x07, 0), (Resource::Fish, 59));
        assert_eq!(resource_to_s3(0x07, 16), (Resource::Nothing, 0));
    }

    #[test]
    fn terrains() {
        use wusel_game::world::ground;
        for terrain in 0..=255u8 {
            let there = landscape(terrain);
            assert_eq!(there.is_water(), ground::is_water(terrain), "{terrain:#x}: {there:?}");
        }
        assert_eq!(landscape(0x20), Landscape::Mountain);
        assert_eq!(landscape(0x10), Landscape::Grass);
    }
}
