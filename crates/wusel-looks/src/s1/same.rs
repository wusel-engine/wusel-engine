// SPDX-License-Identifier: GPL-3.0-or-later

//! What of Settlers I is the same as in Settlers II. Nearly everything is; what is missing
//! (beer, water, donkeys, catapults, hunters) has no answer.

use wusel_formats_s1::content as first;
use wusel_formats_s1::settler::{self, look};
use wusel_formats_s2::content::{Building, Good, Job};

pub fn building(b: Building) -> Option<first::Building> {
    use first::Building as F;
    Some(match b {
        Building::Headquarters => F::Castle,
        Building::Barracks => F::Hut,
        Building::Guardhouse | Building::Watchtower => F::Tower,
        Building::Fortress => F::Fortress,
        Building::GraniteMine => F::StoneMine,
        Building::CoalMine => F::CoalMine,
        Building::IronMine => F::IronMine,
        Building::GoldMine => F::GoldMine,
        Building::Woodcutter => F::Lumberjack,
        Building::Fishery => F::Fisher,
        Building::Quarry => F::Stonecutter,
        Building::Forester => F::Forester,
        Building::Slaughterhouse => F::Butcher,
        Building::Armory => F::WeaponSmith,
        Building::Metalworks => F::Toolmaker,
        Building::IronSmelter => F::SteelSmelter,
        Building::PigFarm => F::PigFarm,
        Building::Storehouse => F::Stock,
        Building::Mill => F::Mill,
        Building::Bakery => F::Baker,
        Building::Sawmill => F::Sawmill,
        Building::Mint => F::GoldSmelter,
        Building::Shipyard => F::BoatBuilder,
        Building::Farm => F::Farm,
        Building::LookoutTower
        | Building::Catapult
        | Building::Hunter
        | Building::Brewery
        | Building::Well
        | Building::DonkeyBreeding
        | Building::Harbor
        | Building::Skinner
        | Building::Vineyard
        | Building::Winery
        | Building::Temple
        | Building::Tannery
        | Building::LeatherWorks
        | Building::Charburner => return None,
    })
}

pub fn good(g: Good) -> Option<first::Good> {
    use first::Good as F;
    Some(match g {
        Good::Tongs => F::Pincers,
        Good::Hammer => F::Hammer,
        Good::Axe => F::Axe,
        Good::Saw => F::Saw,
        Good::PickAxe => F::Pick,
        Good::Shovel => F::Shovel,
        Good::RodAndLine => F::Rod,
        Good::Scythe => F::Scythe,
        Good::Cleaver => F::Cleaver,
        Good::Boat => F::Boat,
        Good::Sword => F::Sword,
        Good::Iron => F::Steel,
        Good::Flour => F::Flour,
        Good::Fish => F::Fish,
        Good::Bread => F::Bread,
        Good::ShieldRomans | Good::ShieldVikings | Good::ShieldAfricans | Good::ShieldJapanese => {
            F::Shield
        }
        Good::Wood => F::Trunk,
        Good::Boards => F::Plank,
        Good::Stones => F::Stone,
        Good::Grain => F::Wheat,
        Good::Coins => F::Gold,
        Good::Gold => F::GoldOre,
        Good::IronOre => F::IronOre,
        Good::Coal => F::Coal,
        Good::Meat => F::Meat,
        Good::Ham => F::Pig,
        Good::Beer
        | Good::Crucible
        | Good::WaterEmpty
        | Good::Water
        | Good::RollingPin
        | Good::Bow
        | Good::Grapes
        | Good::Wine
        | Good::Skins
        | Good::Leather
        | Good::Armor => return None,
    })
}

/// How somebody of a profession looks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Outfit {
    pub walks: settler::Look,
    pub works: settler::Look,
}

pub fn outfit(job: Job) -> Option<Outfit> {
    let (walks, works) = match job.like() {
        Job::Helper => (look::CARRIER, look::CARRIER),
        Job::Woodcutter => (look::LUMBERJACK, look::LUMBERJACK_WORKS),
        Job::Fisher => (look::FISHER, look::FISHER_WORKS),
        Job::Forester => (look::FORESTER, look::FORESTER_WORKS),
        Job::Carpenter => (look::SAWMILLER, look::SAWMILLER_WORKS),
        Job::Stonemason => (look::STONECUTTER, look::STONECUTTER_WORKS),
        Job::Farmer => (look::FARMER, look::FARMER_MOWS),
        Job::Miller => (look::MILLER, look::MILLER_WORKS),
        Job::Baker => (look::BAKER, look::BAKER_WORKS),
        Job::Butcher => (look::BUTCHER, look::BUTCHER_WORKS),
        Job::Miner => (look::MINER, look::MINER_WORKS),
        Job::PigBreeder => (look::PIG_FARMER, look::PIG_FARMER_WORKS),
        Job::IronFounder | Job::Minter => (look::SMELTER, look::SMELTER_WORKS),
        Job::Metalworker => (look::TOOLMAKER, look::TOOLMAKER_WORKS),
        Job::Armorer => (look::WEAPON_SMITH, look::WEAPON_SMITH_WORKS),
        Job::Builder => (look::BUILDER, look::BUILDER_WORKS),
        Job::Planer => (look::DIGGER, look::DIGGER_WORKS),
        Job::Geologist => (look::GEOLOGIST, look::GEOLOGIST_WORKS),
        Job::Shipwright => (look::BOAT_BUILDER, look::BOAT_BUILDER_WORKS),
        Job::Private
        | Job::PrivateFirstClass
        | Job::Sergeant
        | Job::Officer
        | Job::General => {
            let knight = look::KNIGHT[rank(job)?];
            (knight, knight)
        }
        _ => return None,
    };
    Some(Outfit { walks, works })
}

/// 0 to 4 for soldiers.
pub fn rank(job: Job) -> Option<usize> {
    const RANKS: [Job; 5] =
        [Job::Private, Job::PrivateFirstClass, Job::Sergeant, Job::Officer, Job::General];
    RANKS.iter().position(|&j| j == job)
}

/// Somebody who carries what he has made. Everything else he carries like a carrier.
pub fn with_own_good(job: Job, good: first::Good) -> Option<settler::Look> {
    use first::Good as F;
    Some(match (job, good) {
        (Job::Woodcutter, F::Trunk) => look::LUMBERJACK_TRUNK,
        (Job::Carpenter, F::Plank) => look::SAWMILLER_PLANKS,
        (Job::Stonemason, F::Stone) => look::STONECUTTER_STONE,
        (Job::Miner, F::GoldOre) => look::MINER_GOLD_ORE,
        (Job::Miner, F::IronOre) => look::MINER_IRON_ORE,
        (Job::Miner, F::Coal) => look::MINER_COAL,
        (Job::Miner, F::Stone) => look::MINER_STONE,
        (Job::IronFounder, F::Steel) => look::SMELTER_STEEL,
        (Job::Minter, F::Gold) => look::SMELTER_GOLD,
        (Job::Fisher, F::Fish) => look::FISHER_FISH,
        (Job::PigBreeder, F::Pig) => look::PIG_FARMER_PIG,
        (Job::Butcher, F::Meat) => look::BUTCHER_MEAT,
        (Job::Farmer, F::Wheat) => look::FARMER_WHEAT,
        (Job::Miller, F::Flour) => look::MILLER_FLOUR,
        (Job::Baker, F::Bread) => look::BAKER_BREAD,
        (Job::Shipwright, F::Boat) => look::BOAT_BUILDER_BOAT,
        (Job::Armorer, F::Shield) => look::WEAPON_SMITH_SHIELD,
        (Job::Armorer, F::Sword) => look::WEAPON_SMITH_SWORD,
        (Job::Metalworker, tool) => {
            let tool = (tool as usize).checked_sub(F::Shovel as usize)?;
            *look::TOOLMAKER_TOOL.get(tool)?
        }
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_building_and_good_of_the_first_game_is_shown() {
        for f in first::Building::ALL {
            assert!(Building::ALL.iter().any(|&b| building(b) == Some(f)), "{f:?}");
        }
        for f in first::Good::ALL {
            assert!(Good::ALL.iter().any(|&g| good(g) == Some(f)), "{f:?}");
        }
        assert_eq!(with_own_good(Job::Metalworker, first::Good::Pincers), Some(0x64));
        assert_eq!(with_own_good(Job::Metalworker, first::Good::Sword), None);
        assert_eq!(with_own_good(Job::Metalworker, first::Good::Coal), None);
    }
}
