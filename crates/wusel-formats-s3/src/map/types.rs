// Ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
// Copyright (c) 2015 - 2018
// The original is under the MIT License, see NOTICE.md.

//! What the numbers in map files mean. `None` = unknown to JSettlers, or
//! known but without a counterpart in its tables (then named in a comment).

use crate::contents::{Building, Good, Settler};

/// Buildings and settlers JSettlers has no names for: where catapults,
/// ballistas, cannons and gongs are built, where gunpowder is made and by whom,
/// and a machine of war.
pub const MACHINE_HALLS: [u8; 4] = [31, 47, 48, 50];
pub const POWDER_WORKS: u8 = 40;
pub const POWDER_WORKER: u8 = 27;
pub const MACHINE: u8 = 41;

/// Building types. All temples of a size share one type here: their number
/// tells the people, but so does the player.
pub fn building(id: u8) -> Option<Building> {
    Some(match id {
        1 => Building::Stock,
        2 => Building::Lumberjack,
        3 => Building::Stonecutter,
        4 => Building::Sawmill,
        5 => Building::Forester,
        6 => Building::LookoutTower,
        7 => Building::Coalmine,
        8 => Building::Goldmine,
        9 => Building::Ironmine,
        10 => Building::Goldmelt,
        11 => Building::Ironmelt,
        12 => Building::Toolsmith,
        13 => Building::Weaponsmith,
        14 => Building::Winegrower,
        15 => Building::Tower,
        16 => Building::BigTower,
        17 => Building::Mill,
        18 => Building::Castle,
        19 => Building::Barrack,
        20 => Building::Baker,
        21 => Building::Slaughterhouse,
        22 => Building::Distillery,
        23 => Building::PigFarm,
        24 => Building::Farm,
        25 => Building::Fisher,
        26 => Building::SmallLivinghouse,
        27 => Building::MediumLivinghouse,
        28 => Building::BigLivinghouse,
        29 => Building::Sulfurmine,
        30 => Building::Waterworks,
        // 31: see MACHINE_HALLS
        32 => Building::Dockyard,
        33 => Building::Harbor,
        34 => Building::MarketPlace,
        35 => Building::Hospital,
        36 => Building::RiceFarm,
        37 => Building::Gemsmine,
        38 => Building::Brewery,
        39 => Building::CharcoalBurner,
        // 40: see POWDER_WORKS
        41 => Building::BigTemple,
        42 => Building::Temple,
        43 => Building::BigTemple,
        44 => Building::Temple,
        45 => Building::BigTemple,
        46 => Building::Temple,
        // 47, 48: see MACHINE_HALLS
        49 => Building::DonkeyFarm,
        // 50: see MACHINE_HALLS
        51 => Building::Beekeeping,
        52 => Building::MeadBrewery,
        53 => Building::Laboratory,
        54 => Building::Temple,
        55 => Building::BigTemple,
        56 => Building::Sulfurmine,
        _ => return None,
    })
}

pub fn settler(id: u8) -> Option<Settler> {
    Some(match id {
        0 => Settler::Bearer,
        1 => Settler::Digger,
        2 => Settler::Bricklayer,
        3 => Settler::Lumberjack,
        4 => Settler::Stonecutter,
        5 => Settler::SwordsmanL1,
        6 => Settler::Sawmiller,
        7 => Settler::Forester,
        8 => Settler::BowmanL1,
        9 => Settler::Melter,
        10 => Settler::Miner,
        11 => Settler::Smith,
        12 => Settler::Miller,
        13 => Settler::Baker,
        14 => Settler::Slaughterer,
        15 => Settler::PikemanL1,
        16 => Settler::Farmer,
        17 => Settler::Fisherman,
        18 => Settler::Waterworker,
        19 => Settler::Dockworker,
        // 20: unknown
        21 => Settler::Healer,
        22 => Settler::Geologist,
        23 => Settler::Thief,
        24 => Settler::CharcoalBurner,
        25 => Settler::Distiller,
        26 => Settler::Brewer,
        // 27: see POWDER_WORKER
        28 => Settler::PigFarmer,
        29 => Settler::Winegrower,
        30 => Settler::BowmanL2,
        31 => Settler::PikemanL2,
        32 => Settler::SwordsmanL2,
        33 => Settler::BowmanL3,
        34 => Settler::PikemanL3,
        35 => Settler::SwordsmanL3,
        36 => Settler::Mage,
        // 37: unknown
        38 => Settler::RiceFarmer,
        39 => Settler::Donkey,
        40 => Settler::Pioneer,
        // 41: see MACHINE
        // 42: unknown
        43 => Settler::CargoShip,
        44 => Settler::Ferry,
        45 => Settler::Beekeeper,
        46 => Settler::MeadBrewer,
        47 => Settler::Alchemist,
        _ => return None,
    })
}

/// Goods in stacks and win conditions.
pub fn good(id: u8) -> Option<Good> {
    Some(match id {
        1 => Good::Plank,
        2 => Good::Stone,
        3 => Good::Trunk,
        4 => Good::Bread,
        5 => Good::Coal,
        6 => Good::Goldore,
        7 => Good::Ironore,
        8 => Good::Fish,
        9 => Good::Crop,
        10 => Good::Gold,
        11 => Good::Iron,
        12 => Good::Blade,
        13 => Good::Hammer,
        14 => Good::Axe,
        15 => Good::Pick,
        16 => Good::Saw,
        17 => Good::Fishingrod,
        18 => Good::Sword,
        19 => Good::Bow,
        20 => Good::Spear,
        21 => Good::Wine,
        22 => Good::Flour,
        23 => Good::Pig,
        24 => Good::Meat,
        25 => Good::Sulfur,
        26 => Good::Water,
        27 => Good::Rice,
        28 => Good::Gems,
        29 => Good::Keg,
        30 => Good::GunPowder,
        // 31: unknown
        32 => Good::Scythe,
        33 => Good::Liquor,
        34 => Good::Mead,
        35 => Good::Honey,
        _ => return None,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Resource {
    Fish,
    Coal,
    IronOre,
    GoldOre,
    Gems,
    Sulfur,
}

impl Resource {
    pub fn from_map_id(id: u8) -> Option<Self> {
        [
            Resource::Fish,
            Resource::Coal,
            Resource::IronOre,
            Resource::GoldOre,
            Resource::Gems,
            Resource::Sulfur,
        ]
        .get(id as usize)
        .copied()
    }
}

/// Things standing on the ground. JSettlers only uses trees and stones to cut;
/// the other names are notes in its source.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MapObject {
    /// Which of the kinds, 0 to 13.
    Tree(u8),
    /// A tree just planted.
    Sapling,
    /// Stone to cut with the number of pieces left (0–12).
    CuttableStone(u8),
    /// Name and number within its kind.
    Decoration(&'static str, u8),
}

pub fn map_object(id: u8) -> Option<MapObject> {
    use MapObject::*;
    let numbered = |name, first: u8| Some(Decoration(name, id - first + 1));
    match id {
        1..=8 => numbered("big stone", 1),
        9..=12 => numbered("stone", 9),
        13..=20 => numbered("boundary stone", 13),
        21..=28 => numbered("small stone", 21),
        29..=33 => numbered("wreck", 29),
        34 => numbered("grave", 34),
        35..=37 => numbered("small plant", 35),
        38..=40 => numbered("mushroom", 38),
        41..=42 => numbered("tree stump", 41),
        43..=44 => numbered("dead tree", 43),
        45..=48 => numbered("cactus", 45),
        49 => numbered("bones", 49),
        50..=52 => numbered("flower", 50),
        53..=56 => numbered("small shrub", 53),
        57..=61 => numbered("shrub", 57),
        62..=67 => numbered("reed", 62),
        68..=81 => Some(Tree(id - 68)),
        84 => Some(Sapling),
        111..=114 => numbered("reef", 111),
        115..=127 => Some(CuttableStone(127 - id)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers() {
        assert_eq!(building(1), Some(Building::Stock));
        assert_eq!(building(15), Some(Building::Tower));
        assert_eq!(building(56), Some(Building::Sulfurmine));
        assert_eq!((building(0), building(57)), (None, None));
        assert_eq!(settler(0), Some(Settler::Bearer));
        assert_eq!(settler(47), Some(Settler::Alchemist));
        assert_eq!((good(1), good(35)), (Some(Good::Plank), Some(Good::Honey)));
        assert_eq!((good(0), good(36)), (None, None));
        assert_eq!(map_object(115), Some(MapObject::CuttableStone(12)));
        assert_eq!(map_object(127), Some(MapObject::CuttableStone(0)));
        assert_eq!(map_object(2), Some(MapObject::Decoration("big stone", 2)));
        assert_eq!(map_object(81), Some(MapObject::Tree(13)));
        assert_eq!(map_object(84), Some(MapObject::Sapling));
        assert_eq!((map_object(0), map_object(200)), (None, None));
    }
}
