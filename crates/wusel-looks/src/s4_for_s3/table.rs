// SPDX-License-Identifier: GPL-3.0-or-later

//! What stands for what: the things of The Settlers III and their names in the data files of
//! The Settlers IV. Where a tribe has nothing of the kind another tribe's thing is lent, or one
//! that does a similar job; [`Found::note`] says so.

use crate::equals::Tribe;
use crate::s4::pictures::Paint;
use wusel_drawings::Kind as Own;
use wusel_formats_s3::contents::{Building, Good, People, Settler};
use wusel_view_s3::look::Crop;

/// A thing of Settlers IV and the tribe whose pictures show it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Found {
    pub name: &'static str,
    pub tribe: Tribe,
    /// Empty: the same thing. Else what the tribe has for this, or why it stands in.
    pub note: &'static str,
    /// Empty: the tribe's own. Else it only stands in until there is a drawing with this name,
    /// see [`super::drawings`].
    pub wanted: &'static str,
}

/// Which tribe a people looks like if nobody chooses.
pub fn tribe_for(people: People) -> Tribe {
    match people {
        People::Roman => Tribe::Roman,
        People::Egyptian => Tribe::Trojan,
        People::Asian => Tribe::Mayan,
        People::Amazon => Tribe::Viking,
    }
}

/// The Dark Tribe has no economy: Romans work for it.
fn settled(tribe: Tribe) -> Tribe {
    if tribe == Tribe::Dark { Tribe::Roman } else { tribe }
}

pub fn building(kind: Building, own: Option<Own>, tribe: Tribe) -> Found {
    use Building as B;
    let tribe = settled(tribe);
    let same = |name| Found { name, tribe, note: "", wanted: "" };
    let near = |name, note| Found { name, tribe, note, wanted: "" };
    let stand = |name, tribe, note, wanted| Found { name, tribe, note, wanted };
    // Buildings that Settlers III lacks and that Settlers IV has.
    match own {
        Some(Own::Hunter) => return same("BUILDING_HUNTERHUT"),
        Some(Own::Healer) => return same("BUILDING_HEALERHUT"),
        Some(Own::Residence) => return same("BUILDING_RESIDENCEBIG"),
        Some(Own::Stonemine) => return same("BUILDING_STONEMINE"),
        _ => {}
    }
    match kind {
        B::Stonecutter => same("BUILDING_STONECUTTERHUT"),
        B::Forester => same("BUILDING_FORESTERHUT"),
        B::Lumberjack => same("BUILDING_WOODCUTTERHUT"),
        B::Sawmill => same("BUILDING_SAWMILL"),
        B::Coalmine => same("BUILDING_COALMINE"),
        B::Ironmine => same("BUILDING_IRONMINE"),
        B::Goldmine => same("BUILDING_GOLDMINE"),
        B::Sulfurmine => same("BUILDING_SULFURMINE"),
        B::Stonemine => same("BUILDING_STONEMINE"),
        B::Gemsmine => {
            stand("BUILDING_STONEMINE", tribe, "no gems in Settlers IV: the stone mine", "GemsMine")
        }
        B::Goldmelt => same("BUILDING_SMELTGOLD"),
        B::Ironmelt => same("BUILDING_SMELTIRON"),
        B::Toolsmith => same("BUILDING_TOOLSMITH"),
        B::Weaponsmith => same("BUILDING_WEAPONSMITH"),
        B::Farm => same("BUILDING_GRAINFARM"),
        B::PigFarm => same("BUILDING_ANIMALRANCH"),
        B::DonkeyFarm => same("BUILDING_DONKEYRANCH"),
        B::Mill => same("BUILDING_MILL"),
        B::Waterworks => same("BUILDING_WATERWORKHUT"),
        B::Slaughterhouse => same("BUILDING_SLAUGHTERHOUSE"),
        B::Baker => same("BUILDING_BAKERY"),
        B::Fisher => same("BUILDING_FISHERHUT"),
        B::Winegrower | B::Brewery | B::Distillery | B::MeadBrewery => match tribe {
            Tribe::Viking if kind == B::MeadBrewery => same("BUILDING_MEADMAKERHUT"),
            Tribe::Roman if kind == B::Winegrower => same("BUILDING_VINYARD"),
            Tribe::Viking => near("BUILDING_MEADMAKERHUT", "makes mead"),
            Tribe::Mayan => near("BUILDING_TEQUILAMAKERHUT", "makes tequila"),
            Tribe::Trojan => near("BUILDING_SUNFLOWEROILMAKERHUT", "presses sunflower oil"),
            _ => near("BUILDING_VINYARD", "makes wine"),
        },
        B::RiceFarm | B::Beekeeping => match tribe {
            Tribe::Viking if kind == B::Beekeeping => same("BUILDING_BEEKEEPERHUT"),
            Tribe::Viking => near("BUILDING_BEEKEEPERHUT", "keeps bees"),
            Tribe::Mayan => near("BUILDING_AGAVEFARMERHUT", "grows agaves"),
            Tribe::Trojan => near("BUILDING_SUNFLOWERFARMERHUT", "grows sunflowers"),
            _ => stand(
                "BUILDING_GRAINFARM",
                tribe,
                "grows corn; the Romans have no second farm",
                "DrinkFarm",
            ),
        },
        B::CharcoalBurner if tribe == Tribe::Viking => same("BUILDING_CHARCOALMAKER"),
        B::CharcoalBurner => {
            let note = "only the Vikings burn charcoal";
            stand("BUILDING_CHARCOALMAKER", Tribe::Viking, note, "Charburner")
        }
        B::SmallLivinghouse => same("BUILDING_RESIDENCESMALL"),
        B::MediumLivinghouse => same("BUILDING_RESIDENCEMEDIUM"),
        B::BigLivinghouse => same("BUILDING_RESIDENCEBIG"),
        B::LookoutTower => same("BUILDING_LOOKOUTTOWER"),
        B::Tower => same("BUILDING_GUARDTOWERSMALL"),
        B::BigTower => same("BUILDING_GUARDTOWERBIG"),
        B::Castle => same("BUILDING_CASTLE"),
        B::Hospital => same("BUILDING_HEALERHUT"),
        B::Barrack => same("BUILDING_BARRACKS"),
        B::Dockyard => same("BUILDING_SHIPYARDD"),
        B::Harbor => same("BUILDING_PORTD"),
        B::Stock => stand("BUILDING_STORAGEAREA", tribe, "a place without a house", "Storehouse"),
        B::Temple => same("BUILDING_SMALLTEMPLE"),
        B::BigTemple => same("BUILDING_BIGTEMPLE"),
        B::MarketPlace => same("BUILDING_MARKETPLACE"),
        B::Laboratory => {
            stand("BUILDING_HEALERHUT", tribe, "no alchemists: the healer's hut", "Laboratory")
        }
        B::MachineHall => same("BUILDING_VEHICLEHALL"),
        B::PowderMaker if tribe == Tribe::Viking => {
            let note = "the Vikings' machines need no powder";
            stand("BUILDING_AMMOMAKERHUT", Tribe::Mayan, note, "AmmoMaker")
        }
        B::PowderMaker if tribe == Tribe::Mayan => same("BUILDING_AMMOMAKERHUT"),
        B::PowderMaker => near("BUILDING_AMMOMAKERHUT", "makes other ammunition"),
    }
}

/// How the names of a settler's animations begin ("WC" of `WC_WALK`).
pub fn settler(kind: Settler, tribe: Tribe) -> Found {
    use Settler as S;
    let tribe = settled(tribe);
    let same = |name| Found { name, tribe, note: "", wanted: "" };
    let near = |name, note| Found { name, tribe, note, wanted: "" };
    let stand = |name, tribe, note, wanted| Found { name, tribe, note, wanted };
    match kind {
        S::Bearer => same("C"),
        S::Smith => same("S"),
        S::Lumberjack => same("WC"),
        S::Stonecutter => same("ST"),
        S::Sawmiller => same("SW"),
        S::Forester => same("F"),
        S::Melter => same("SME"),
        S::Miner => same("M"),
        S::Fisherman => same("FI"),
        S::Farmer => same("FG"),
        S::Miller => same("MI"),
        S::Baker => same("BA"),
        S::PigFarmer => same("FA"),
        S::DonkeyFarmer => same("FA"),
        S::Slaughterer => same("BU"),
        S::CharcoalBurner if tribe == Tribe::Viking => same("CO"),
        S::CharcoalBurner => {
            stand("CO", Tribe::Viking, "only the Vikings burn charcoal", "Charburner")
        }
        S::Waterworker => same("W"),
        S::Winegrower | S::Brewer | S::Distiller | S::MeadBrewer => match tribe {
            Tribe::Viking => near("MM", "mead maker"),
            Tribe::Mayan => near("TM", "tequila maker"),
            Tribe::Trojan => near("SOM", "sunflower oil maker"),
            _ => near("V", "vintner"),
        },
        S::RiceFarmer | S::Beekeeper => match tribe {
            Tribe::Viking => near("BK", "beekeeper"),
            Tribe::Mayan => near("AF", "agave farmer"),
            Tribe::Trojan => near("SFF", "sunflower farmer"),
            _ => stand("FG", tribe, "farmer; the Romans have no second one", "Grower"),
        },
        S::Healer => same("HE"),
        S::Dockworker => same("SYW"),
        S::Bricklayer => same("B"),
        S::Digger => same("D"),
        S::Thief => same("TH"),
        S::Pioneer => same("P"),
        S::Geologist => same("G"),
        S::Mage => same("PR"),
        S::Alchemist => stand("HE", tribe, "no alchemists: the healer", "Alchemist"),
        S::PowderMaker if tribe == Tribe::Viking => {
            stand("AM", Tribe::Mayan, "the Vikings' machines need no powder", "AmmunitionMaker")
        }
        S::PowderMaker => same("AM"),
        S::MachineBuilder => same("VM"),
        S::SwordsmanL1 => same("SML01"),
        S::SwordsmanL2 => same("SML02"),
        S::SwordsmanL3 => same("SML03"),
        S::BowmanL1 => same("BML01"),
        S::BowmanL2 => same("BML02"),
        S::BowmanL3 => same("BML03"),
        S::PikemanL1 | S::PikemanL2 | S::PikemanL3 => {
            let names = match tribe {
                Tribe::Viking => ["AWL01", "AWL02", "AWL03"],
                Tribe::Mayan => ["BGWL01", "BGWL02", "BGWL03"],
                Tribe::Trojan => ["BCL01", "BCL02", "BCL03"],
                _ => ["MEL01", "MEL02", "MEL03"],
            };
            let rank = kind as usize - S::PikemanL1 as usize;
            let note = "no pikemen: the tribe's own kind of soldiers";
            let wanted = ["Pikeman(1)", "Pikeman(2)", "Pikeman(3)"][rank];
            stand(names[rank], tribe, note, wanted)
        }
        S::Donkey | S::WhiteflaggedDonkey => same("DONKEY"),
        S::Ferry => same("VEHICLE_FERRY"),
        S::CargoShip => same("VEHICLE_TRANSPORTSHIP"),
        S::Catapult | S::Ballista | S::Cannon | S::Gong => same("VEHICLE_WARMACHINE"),
    }
}

/// A good, without the `GOOD_` of its name. `None`: nothing of the kind.
pub fn good(good: Good, tribe: Tribe) -> Option<&'static str> {
    use Good as G;
    Some(match good {
        G::Axe => "AXE",
        G::Bow => "BOW",
        G::Blade => "SHOVEL",
        G::Bread | G::WhiteBread => "BREAD",
        G::Coal => "COAL",
        G::Crop => "GRAIN",
        G::Fish => "FISH",
        G::Fishingrod => "ROD",
        G::Flour => "FLOUR",
        G::Gold | G::Metals => "GOLDBAR",
        G::Goldore => "GOLDORE",
        G::Hammer => "HAMMER",
        G::Iron => "IRONBAR",
        G::Ironore => "IRONORE",
        G::Meat => "MEAT",
        G::Pick => "PICKAXE",
        // what lives on the tribe's ranches
        G::Pig => match settled(tribe) {
            Tribe::Viking => "PIG",
            Tribe::Mayan => "GOAT",
            Tribe::Trojan => "GOOSE",
            _ => "SHEEP",
        },
        G::Plank => "BOARD",
        G::Saw => "SAW",
        G::Scythe => "SCYTHE",
        G::Spear => match settled(tribe) {
            Tribe::Viking => "BATTLEAXE",
            Tribe::Mayan => "BLOWGUN",
            Tribe::Trojan => "BACKPACKCATAPULT",
            _ => "ARMOR",
        },
        G::Stone => "STONE",
        G::Sword => "SWORD",
        G::Trunk => "LOG",
        G::Water | G::EmptyBucket => "WATER",
        G::Wine | G::Mead | G::Keg | G::Liquor => match settled(tribe) {
            Tribe::Viking => "MEAD",
            Tribe::Mayan => "TEQUILA",
            Tribe::Trojan => "SUNFLOWEROIL",
            _ => "WINE",
        },
        G::Honey | G::Rice => match settled(tribe) {
            Tribe::Mayan => "AGAVE",
            Tribe::Trojan => "SUNFLOWER",
            _ if good == G::Rice => "GRAIN",
            _ => "HONEY",
        },
        // Settlers IV has no gems: the miners' carts of ore, see `paint`. Everywhere else they are
        // our own.
        G::Gems => "GOLDORE",
        G::Sulfur | G::Chemicals => "SULFUR",
        G::GunPowder => "GUNPOWDER",
        G::CannonAmmo | G::BallistaAmmo | G::CatapultAmmo => "AMMO",
        // what the tribes of Settlers III bring along: drawn by ourselves, see `own_small`
        G::Sling | G::FireLance | G::Net | G::Standard | G::FirePots | G::Grapes => return None,
        G::NoMaterial | G::Basket | G::Tree | G::Plant => return None,
    })
}

/// What happens to the pictures of [`good`].
pub fn paint(good: Good) -> Paint {
    if good == Good::Gems { Paint::Gems } else { Paint::None }
}

/// What grows on the fields, how its pictures' names begin.
pub fn crop(crop: Crop, tribe: Tribe) -> &'static str {
    match (crop, settled(tribe)) {
        (Crop::Corn, _) => "WHEAT1",
        (_, Tribe::Mayan) => "AGAVE",
        (_, Tribe::Trojan) => "SUNFLOWER",
        (Crop::Wine, _) => "GRAPE",
        (Crop::Rice, _) => "WHEAT2",
    }
}

/// The beginning of the names of a tree's pictures; two kinds of Settlers III after each other
/// are always variants of one.
pub fn tree(kind: u8) -> &'static str {
    const TREES: [&str; 14] = [
        "TREE01A", "TREE01B", "TREE02A", "TREE02B", "TREE03A", "TREE03B", "TREE04A", "TREE04B",
        "TREE05A", "TREE05B", "TREE06A", "TREE06B", "TREE07A", "TREE07B",
    ];
    TREES[kind as usize % TREES.len()]
}

/// What stands for the decorations of a map by their numbers in its file, without `OBJECT_` and
/// `_OBJECT`, and its size: 1 is the usual one.
pub fn decoration(number: u8) -> Option<(&'static str, f32)> {
    const BIG: [&str; 8] = [
        "STONEGREYISH1", "STONEGREYISH2", "STONEGREYISH3", "STONEGREYISH4", "STONEGREYISH5",
        "STONEGREYISH6", "STONEGREYISH7", "STONEGREYISH8",
    ];
    const SMALL: [&str; 8] = [
        "STONEBROWNISH3", "STONEBROWNISH4", "STONEBROWNISH5", "STONEBROWNISH6", "STONEBROWNISH7",
        "STONEBROWNISH8", "STONEBROWNISH9", "STONEBROWNISH10",
    ];
    Some(match number {
        1..=8 => (BIG[number as usize - 1], 1.0),
        9..=12 => (BIG[number as usize - 5], 0.9),
        21..=28 => (SMALL[number as usize - 21], 0.8),
        29..=33 => ("WRECK1", 1.0),
        34 => ("GRAVE1", 1.0),
        35 => ("GRASS1", 1.0),
        36 => ("GRASS4", 1.0),
        37 => ("GRASS7", 1.0),
        38 => ("MUSHROOM1", 1.0),
        39 => ("MUSHROOM2", 1.0),
        40 => ("MUSHROOM3", 1.0),
        41 => ("BRANCH1", 1.0),
        42 => ("BRANCH2", 1.0),
        43 => ("DESERTBUSH2", 1.4),
        44 => ("DESERTBUSH3", 1.4),
        45 => ("CACTUS1", 1.0),
        46 => ("CACTUS2", 1.0),
        47 => ("CACTUS3", 1.0),
        48 => ("CACTUS4", 1.0),
        49 => ("SKELETONDESERT1", 1.0),
        50 => ("FLOWER1", 1.0),
        51 => ("FLOWER2", 1.0),
        52 => ("FLOWER3", 1.0),
        53 => ("BUSH1", 0.8),
        54 => ("BUSH2", 0.8),
        55 => ("BUSH3", 0.8),
        56 => ("BUSH4", 0.8),
        57 => ("BUSH5", 1.0),
        58 => ("BUSH6", 1.0),
        59 => ("BUSH7", 1.0),
        60 => ("BUSH8", 1.0),
        61 => ("BUSH9", 1.0),
        62 | 65 => ("REED1", 1.0),
        63 | 66 => ("REED2", 1.0),
        64 | 67 => ("REED3", 1.0),
        // boundary stones and reefs of the sea
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use wusel_formats::defines;

    #[test]
    fn everything_exists_in_the_files() {
        let known = |table: &[(i32, &'static str)], name: &str| {
            assert!(defines::value(table, name).is_some(), "{name}");
        };
        for tribe in Tribe::ALL {
            for &kind in Building::ALL {
                let found = building(kind, None, tribe);
                assert!(found.tribe != Tribe::Dark);
                known(defines::BUILDING_TYPES, found.name);
            }
            for own in Own::ALL {
                known(defines::BUILDING_TYPES, building(Building::Stock, Some(own), tribe).name);
            }
            for &kind in Settler::ALL {
                let found = settler(kind, tribe);
                if found.name.starts_with("VEHICLE") {
                    known(defines::VEHICLE_GFX_JOBS, &format!("{}_MOVE", found.name));
                } else {
                    let walk = format!("{}_WALK", found.name);
                    known(defines::SETTLER_JOB_PARTS_ANIMATIONS, &walk);
                }
            }
            for &kind in Good::ALL {
                if let Some(name) = good(kind, tribe) {
                    known(defines::GOODS, &format!("GOOD_{name}"));
                }
            }
            for number in 0..=255 {
                if let Some((name, _)) = decoration(number) {
                    known(defines::MAP_OBJECT_ANIMATION_JOBS, &format!("OBJECT_{name}_OBJECT"));
                }
                let grown = format!("OBJECT_{}_GROWNUP", tree(number));
                known(defines::MAP_OBJECT_ANIMATION_JOBS, &grown);
            }
            for kind in [Crop::Corn, Crop::Rice, Crop::Wine] {
                let name = format!("OBJECT_{}_GROWNUP", crop(kind, tribe));
                known(defines::MAP_OBJECT_ANIMATION_JOBS, &name);
            }
        }
    }
}
