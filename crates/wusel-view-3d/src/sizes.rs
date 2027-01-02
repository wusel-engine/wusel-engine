// SPDX-License-Identifier: GPL-3.0-or-later

//! How large the Roman houses are on the pictures of the four old games, measured there without
//! their shadows (`examples/originals.rs`), and what they are in words that all games share.

use crate::maps::Game;
use crate::terms::House;

/// A house of an old game.
pub struct Kind {
    pub name: &'static str,
    /// Width and height of its picture in pixels
    pub size: [i16; 2],
    /// Its left and its upper edge, seen from the node it stands on
    pub from: [i16; 2],
    pub house: House,
}

const fn kind(name: &'static str, size: [i16; 2], from: [i16; 2], house: House) -> Kind {
    Kind { name, size, from, house }
}

pub fn kinds(game: Game) -> &'static [Kind] {
    match game {
        Game::First => FIRST,
        // (whose own models are as large as they are)
        Game::Second | Game::Tenth => SECOND,
        Game::Third => THIRD,
        Game::Fourth => FOURTH,
    }
}

/// Where the picture of one of the third game's houses is, seen from its node, and how large.
pub fn third(house: House) -> Option<([i16; 2], [i16; 2])> {
    THIRD.iter().find(|kind| kind.house == house).map(|kind| (kind.from, kind.size))
}

const FIRST: &[Kind] = &[
    kind("Headquarters", [55, 97], [-28, -78], House::KnightsCastle),
    kind("Barracks", [31, 26], [-15, -20], House::Barracks),
    kind("Guardhouse", [34, 44], [-18, -38], House::Guardhouse),
    kind("Watchtower", [34, 44], [-18, -38], House::Watchtower),
    kind("Fortress", [56, 59], [-29, -43], House::Fortress),
    kind("GraniteMine", [32, 61], [-16, -55], House::GraniteMine),
    kind("CoalMine", [32, 65], [-16, -55], House::CoalMine),
    kind("IronMine", [32, 63], [-16, -55], House::IronMine),
    kind("GoldMine", [32, 63], [-16, -55], House::GoldMine),
    kind("Woodcutter", [32, 23], [-16, -19], House::Woodcutter),
    kind("Fishery", [31, 29], [-15, -21], House::Fishery),
    kind("Quarry", [32, 28], [-16, -22], House::Quarry),
    kind("Forester", [32, 25], [-16, -20], House::Forester),
    kind("Slaughterhouse", [54, 25], [-25, -21], House::Slaughterhouse),
    kind("Armory", [54, 25], [-25, -21], House::Armory),
    kind("Metalworks", [51, 47], [-28, -39], House::Metalworks),
    kind("IronSmelter", [46, 38], [-24, -32], House::IronSmelter),
    kind("PigFarm", [59, 42], [-28, -28], House::PigFarm),
    kind("Storehouse", [56, 55], [-28, -36], House::Storehouse),
    kind("Mill", [30, 57], [-14, -51], House::Mill),
    kind("Bakery", [46, 32], [-22, -24], House::Bakery),
    kind("Sawmill", [48, 41], [-24, -28], House::Sawmill),
    kind("Mint", [45, 39], [-23, -33], House::Mint),
    kind("Shipyard", [32, 36], [-16, -24], House::Shipyard),
    kind("Farm", [59, 43], [-29, -28], House::Farm),
];

const SECOND: &[Kind] = &[
    kind("Headquarters", [114, 130], [-71, -116], House::Headquarters),
    kind("Tent", [112, 58], [-70, -44], House::Tent),
    kind("Barracks", [67, 53], [-32, -39], House::Barracks),
    kind("Guardhouse", [67, 79], [-32, -65], House::Guardhouse),
    kind("Watchtower", [60, 96], [-36, -83], House::Watchtower),
    kind("Fortress", [117, 91], [-70, -78], House::Fortress),
    kind("GraniteMine", [63, 63], [-18, -44], House::GraniteMine),
    kind("CoalMine", [64, 51], [-20, -39], House::CoalMine),
    kind("IronMine", [64, 64], [-22, -52], House::IronMine),
    kind("GoldMine", [64, 59], [-23, -45], House::GoldMine),
    kind("LookoutTower", [30, 73], [-19, -65], House::LookoutTower),
    kind("Catapult", [69, 42], [-40, -32], House::Catapult),
    kind("Woodcutter", [82, 49], [-43, -37], House::Woodcutter),
    kind("Fishery", [68, 53], [-33, -36], House::Fishery),
    kind("Quarry", [73, 50], [-35, -35], House::Quarry),
    kind("Forester", [65, 47], [-35, -37], House::Forester),
    kind("Slaughterhouse", [73, 63], [-31, -48], House::Slaughterhouse),
    kind("Hunter", [65, 58], [-32, -45], House::Hunter),
    kind("Brewery", [78, 67], [-39, -49], House::Brewery),
    kind("Armory", [81, 55], [-44, -35], House::Armory),
    kind("Metalworks", [82, 63], [-37, -46], House::Metalworks),
    kind("IronSmelter", [72, 62], [-30, -46], House::IronSmelter),
    kind("PigFarm", [100, 58], [-52, -49], House::PigFarm),
    kind("Storehouse", [75, 72], [-37, -52], House::Storehouse),
    kind("Mill", [47, 76], [-26, -62], House::Mill),
    kind("Bakery", [68, 61], [-33, -51], House::Bakery),
    kind("Sawmill", [88, 59], [-45, -49], House::Sawmill),
    kind("Mint", [90, 67], [-45, -53], House::Mint),
    kind("Well", [70, 63], [-39, -48], House::Well),
    kind("Shipyard", [81, 79], [-39, -74], House::Shipyard),
    kind("Farm", [113, 74], [-56, -70], House::Farm),
    kind("DonkeyBreeder", [107, 64], [-56, -52], House::DonkeyBreeding),
    kind("HarborBuilding", [87, 129], [-51, -117], House::Harbor),
];

const THIRD: &[Kind] = &[
    kind("Lumberjack", [108, 90], [-68, -57], House::Woodcutter),
    kind("Forester", [92, 95], [-47, -65], House::Forester),
    kind("Stonecutter", [92, 101], [-42, -63], House::Quarry),
    kind("Sawmill", [118, 112], [-54, -67], House::Sawmill),
    kind("CoalMine", [84, 96], [-47, -66], House::CoalMine),
    kind("IronMine", [89, 95], [-43, -62], House::IronMine),
    kind("GoldMine", [93, 98], [-49, -62], House::GoldMine),
    kind("GoldMelt", [112, 125], [-61, -88], House::Mint),
    kind("IronMelt", [122, 131], [-61, -91], House::IronSmelter),
    kind("Toolsmith", [107, 107], [-56, -80], House::Metalworks),
    kind("Weaponsmith", [130, 137], [-64, -108], House::Armory),
    kind("Farm", [146, 128], [-74, -65], House::Farm),
    kind("PigFarm", [140, 135], [-61, -84], House::PigFarm),
    kind("Mill", [87, 108], [-38, -86], House::Mill),
    kind("Waterworks", [100, 105], [-51, -69], House::Well),
    kind("Slaughterhouse", [137, 131], [-63, -82], House::Slaughterhouse),
    kind("Baker", [89, 99], [-37, -64], House::Bakery),
    kind("Fisher", [89, 87], [-42, -55], House::Fishery),
    kind("Winegrower", [95, 107], [-54, -79], House::Winery),
    kind("CharcoalBurner", [124, 91], [-47, -61], House::Charburner),
    kind("DonkeyFarm", [156, 138], [-67, -71], House::DonkeyBreeding),
    kind("SmallResidence", [94, 112], [-35, -73], House::SmallResidence),
    kind("MediumResidence", [125, 118], [-40, -80], House::Residence),
    kind("BigResidence", [140, 138], [-56, -90], House::LargeResidence),
    kind("LookoutTower", [77, 118], [-33, -90], House::LookoutTower),
    kind("Tower", [77, 117], [-31, -93], House::Guardhouse),
    kind("BigTower", [116, 158], [-56, -118], House::Watchtower),
    kind("Castle", [167, 191], [-90, -130], House::Castle),
    kind("Hospital", [123, 101], [-52, -74], House::Healer),
    kind("Barrack", [130, 112], [-42, -83], House::Training),
    kind("Dockyard", [92, 101], [-45, -74], House::Shipyard),
    kind("Harbor", [97, 120], [-39, -81], House::Harbor),
    kind("Stock", [121, 103], [-61, -71], House::Storehouse),
    kind("Temple", [112, 174], [-52, -113], House::SmallTemple),
    kind("BigTemple", [170, 190], [-70, -125], House::LargeTemple),
    // Those that the Romans don't have, as large as others that do the same (nobody has measured them)
    kind("MarketPlace", [140, 100], [-70, -60], House::Market),
    kind("SulfurMine", [89, 95], [-43, -62], House::SulfurMine),
    kind("GemsMine", [93, 98], [-49, -62], House::GemMine),
    kind("StoneMine", [89, 95], [-43, -62], House::GraniteMine),
    kind("Brewery", [112, 110], [-54, -75], House::Brewery),
    kind("RiceFarm", [130, 115], [-65, -65], House::RiceFarm),
    kind("Beekeeping", [92, 95], [-45, -65], House::Beekeeper),
    kind("Distillery", [110, 110], [-54, -75], House::Distillery),
    kind("Laboratory", [110, 115], [-54, -78], House::Laboratory),
    kind("MeadBrewery", [112, 110], [-54, -75], House::Meadery),
    kind("MachineHall", [130, 115], [-60, -75], House::VehicleHall),
    kind("PowderMaker", [110, 110], [-54, -75], House::AmmoMaker),
];

const FOURTH: &[Kind] = &[
    kind("WOODCUTTERHUT", [153, 140], [-65, -99], House::Woodcutter),
    kind("FORESTERHUT", [148, 119], [-66, -72], House::Forester),
    kind("SAWMILL", [178, 178], [-84, -119], House::Sawmill),
    kind("STONECUTTERHUT", [153, 142], [-73, -94], House::Quarry),
    kind("WATERWORKHUT", [126, 124], [-74, -93], House::Well),
    kind("FISHERHUT", [111, 109], [-62, -69], House::Fishery),
    kind("HUNTERHUT", [133, 185], [-54, -141], House::Hunter),
    kind("SLAUGHTERHOUSE", [172, 188], [-89, -117], House::Slaughterhouse),
    kind("MILL", [160, 221], [-99, -167], House::Mill),
    kind("BAKERY", [198, 184], [-114, -150], House::Bakery),
    kind("GRAINFARM", [208, 192], [-75, -141], House::Farm),
    kind("ANIMALRANCH", [248, 210], [-133, -142], House::PigFarm),
    kind("DONKEYRANCH", [219, 189], [-94, -120], House::DonkeyBreeding),
    kind("STONEMINE", [113, 149], [-43, -98], House::GraniteMine),
    kind("IRONMINE", [107, 116], [-66, -89], House::IronMine),
    kind("GOLDMINE", [105, 137], [-43, -92], House::GoldMine),
    kind("COALMINE", [105, 96], [-60, -53], House::CoalMine),
    kind("SULFURMINE", [93, 134], [-64, -94], House::SulfurMine),
    kind("SMELTGOLD", [145, 192], [-49, -138], House::Mint),
    kind("SMELTIRON", [193, 163], [-92, -104], House::IronSmelter),
    kind("TOOLSMITH", [164, 165], [-66, -107], House::Metalworks),
    kind("WEAPONSMITH", [151, 148], [-99, -113], House::Armory),
    kind("BARRACKS", [231, 260], [-149, -146], House::Training),
    kind("TRAININGCENTER", [173, 193], [-70, -133], House::Training),
    kind("HEALERHUT", [163, 176], [-65, -120], House::Healer),
    kind("VINYARD", [155, 127], [-105, -85], House::Winery),
    kind("RESIDENCESMALL", [183, 173], [-94, -128], House::SmallResidence),
    kind("RESIDENCEMEDIUM", [186, 210], [-92, -153], House::Residence),
    kind("RESIDENCEBIG", [262, 229], [-124, -177], House::LargeResidence),
    kind("LOOKOUTTOWER", [78, 156], [-38, -121], House::LookoutTower),
    kind("GUARDTOWERSMALL", [105, 163], [-52, -119], House::Guardhouse),
    kind("GUARDTOWERBIG", [181, 177], [-82, -121], House::Watchtower),
    kind("CASTLE", [309, 336], [-147, -227], House::Castle),
];
