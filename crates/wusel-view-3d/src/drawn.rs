// SPDX-License-Identifier: GPL-3.0-or-later

//! What a match of another game has beside what Settlers II knows, and what there are only flat drawings of
//! ([`wusel_drawings`]): the nearest of which there are models.

use std::sync::LazyLock;

use wusel_drawings::{Kind, folk, land, wares};

use crate::maps::{Sort, What, made, tree};
use crate::terms::{House, Trade, Ware};

/// Houses that Settlers II does not have, or not by itself: what each of them is here.
pub const HOUSES: [(Kind, House); 48] = [
    (Kind::Arena, House::Training),
    (Kind::TrainingCamp, House::Training),
    (Kind::Colosseum, House::Training),
    (Kind::Market, House::Market),
    (Kind::Beekeeper, House::Beekeeper),
    (Kind::SecondBrewery, House::Meadery),
    (Kind::Barracks, House::RecruitHall),
    (Kind::ReedYard, House::ReedYard),
    (Kind::LimeKiln, House::LimeKiln),
    (Kind::Tavern, House::Tavern),
    (Kind::Inn, House::Inn),
    (Kind::BigInn, House::BigInn),
    (Kind::ScoutHouse, House::ScoutHouse),
    (Kind::DeepMine, House::DeepMine),
    (Kind::ArmorSmithy, House::ArmorSmithy),
    (Kind::WarMill, House::WarMill),
    (Kind::WeavingMill, House::WeavingMill),
    (Kind::Gamekeeper, House::Gamekeeper),
    (Kind::FerryYard, House::FerryYard),
    (Kind::Citadel, House::Citadel),
    (Kind::SheepFarm, House::SheepFarm),
    (Kind::Stonemason, House::Stonemason),
    (Kind::Outpost, House::Outpost),
    (Kind::Barrier, House::Barrier),
    (Kind::GardeningCentre, House::GardeningCentre),
    (Kind::Tailor, House::Tailor),
    (Kind::SecondCrop, House::SecondCrop),
    (Kind::DrinkFarm, House::DrinkFarm),
    (Kind::Smokery, House::Smokery),
    (Kind::LianaCutter, House::LianaCutter),
    (Kind::RareTrees, House::RareTrees),
    (Kind::RareTreeCutter, House::RareTreeCutter),
    (Kind::FishBreeder, House::FishBreeder),
    (Kind::SpiderFarm, House::SpiderFarm),
    (Kind::GoldSpinner, House::GoldSpinner),
    (Kind::ClayPit, House::ClayPit),
    (Kind::CoalBurner, House::CoalBurner),
    (Kind::SewingRoom, House::SewingRoom),
    (Kind::BerryFarm, House::BerryFarm),
    (Kind::Collector, House::Collector),
    (Kind::Diker, House::Diker),
    (Kind::SecondBakery, House::SecondBakery),
    (Kind::RecyclingCentre, House::RecyclingCentre),
    (Kind::HighTower, House::HighTower),
    (Kind::Sentry, House::Sentry),
    (Kind::Cook, House::Cook),
    (Kind::GoldSmelter, House::GoldSmelter),
    (Kind::StoneWorkshop, House::StoneWorkshop),
];

/// The house that is more like it than the one of Settlers II that stands in for it.
pub fn house(kind: Kind) -> Option<House> {
    HOUSES.iter().find(|(drawn, _)| *drawn == kind).map(|(_, house)| *house)
}

pub fn trade(trade: folk::Trade) -> Trade {
    use folk::Trade as T;
    match trade {
        T::ReedFarmer | T::CassavaFarmer | T::BlackrootFarmer => Trade::Farmer,
        T::Gardener | T::BerryFarmer | T::CocoaFarmer => Trade::Gardener,
        T::FruitCollector => Trade::Winegrower,
        T::LianaCutter => Trade::Woodcutter,
        T::ClayDigger | T::Diker => Trade::Digger,
        T::Gamekeeper | T::WildernessKeeper => Trade::Hunter,
        T::FishBreeder => Trade::Fisher,
        T::Beekeeper => Trade::Beekeeper,
        T::Shepherd | T::SpiderBreeder | T::CattleBreeder => Trade::PigBreeder,
        T::HorseBreeder | T::ReindeerBreeder | T::TapirBreeder => Trade::DonkeyBreeder,
        T::Recruit => Trade::Private,
        T::Trainer => Trade::Officer,
        T::Weaver | T::Seamstress | T::MasterSeamstress | T::Dressmaker => Trade::LeatherWorker,
        T::Innkeeper | T::Landlady => Trade::Brewer,
        T::Cook => Trade::Baker,
        T::Smoker => Trade::Butcher,
        T::LimeBurner | T::Brickmaker => Trade::CharBurner,
        T::GoldSmelter => Trade::Minter,
        T::StoneCarver => Trade::Stonemason,
        T::Armorsmith | T::Helmsmith => Trade::Armorer,
    }
}

/// The same for wares. Nearly all have the name that they have in Widelands.
pub fn ware(ware: wares::Ware) -> Ware {
    static ALL: LazyLock<Vec<Ware>> = LazyLock::new(|| wares::Ware::all().map(|ware| named(ware.name())).collect());
    ALL[ware.number()]
}

fn named(name: &str) -> Ware {
    match name {
        "clay" => Ware::ClayLump,
        "buckets" => Ware::EmptyBucket,
        // (something to wear, as most of what an addon may have)
        _ => Ware::named(&name.replace('_', "-")).unwrap_or(Ware::Leather),
    }
}

/// What somebody has in the hand who has no other load, if it is not the tool of those that [`trade`] says.
pub fn tool(trade: folk::Trade) -> Option<Ware> {
    use folk::Trade as T;
    Some(match trade {
        T::LianaCutter => Ware::Machete,
        T::ClayDigger | T::Diker | T::Gardener | T::BerryFarmer | T::CassavaFarmer | T::BlackrootFarmer => Ware::Shovel,
        T::FruitCollector | T::CocoaFarmer => Ware::Basket,
        T::StoneCarver => Ware::Chisel,
        T::Smoker => Ware::HookPole,
        T::Seamstress | T::MasterSeamstress | T::Dressmaker => Ware::Needles,
        _ => return None,
    })
}

/// What grows there, from 0 on, or lies there.
pub fn grows(thing: land::Thing, stage: u8) -> What {
    use land::Thing as T;
    // (its models are the stages)
    let step = |file, of: u8, sort| What { file, size: 1.0, left: Some((f32::from(stage.min(of - 1)) + 0.5) / f32::from(of)), sort };
    let field = |file| step(file, 5, Sort::Small);
    let bush = |file| step(file, 4, Sort::Small);
    match thing {
        T::Blackroot => field("blackroot"),
        T::Cassava => field("cassava"),
        T::Cocoa => step("cocoa", 4, Sort::Tree),
        T::Pond => made(["fishpond-dry", "fishpond-young", "fishpond"][usize::from(stage.min(2))], 1.0),
        T::Dike => made("dike", 1.0),
        T::Strawberries => bush("strawberries"),
        T::StinkTree => bush("stinktree"),
        T::SeaBuckthorn => bush("seabuckthorn"),
        T::Juniper => bush("juniper"),
        T::Hackberries => bush("hackberries"),
        T::Blueberries => bush("blueberries"),
        T::Blackcurrants => bush("blackcurrants"),
        T::Redcurrants => bush("redcurrants"),
        T::Raspberries => bush("raspberries"),
    }
}

/// The trees from [`wusel_view_s2::look::RARE_TREES`] on.
pub fn rare(kind: u8) -> What {
    [tree("ironwood", 0.85), tree("rubber", 0.8), tree("balsa", 0.85)][usize::from(kind % 3)]
}

/// The files that [`grows`] and [`rare`] speak of.
pub const PLANTS: [&str; 19] = [
    "balsa", "blackcurrants", "blackroot", "blueberries", "cassava", "cocoa", "dike", "fishpond", "fishpond-dry", "fishpond-young", "hackberries",
    "ironwood", "juniper", "raspberries", "redcurrants", "rubber", "seabuckthorn", "stinktree", "strawberries",
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_plants_are_loaded() {
        for (thing, stage) in land::Thing::ALL.into_iter().flat_map(|thing| (0..6).map(move |stage| (thing, stage))) {
            let what = grows(thing, stage);
            assert!(PLANTS.contains(&what.file) && what.size > 0.1, "{thing:?} {stage}: {what:?}");
        }
    }

    #[test]
    fn every_ware_has_its_own_model() {
        let all: Vec<_> = wares::Ware::all().map(|w| (w.name(), ware(w))).collect();
        let different: std::collections::BTreeSet<_> = all.iter().map(|(_, ware)| *ware).collect();
        assert_eq!(different.len(), all.len());
        // (something to wear is what is not known)
        assert!(!different.contains(&Ware::Leather));
        let is = |name: &str| all.iter().find(|(n, _)| *n == name).map(|(_, ware)| *ware);
        assert_eq!(is("trident_steel"), Some(Ware::TridentSteel));
        assert_eq!(is("clay"), Some(Ware::ClayLump));
        // What only Widelands has is not loaded for the others
        assert!(all.iter().filter(|(_, ware)| !ware.of_widelands()).all(|(name, _)| ["buckets", "honey", "mead"].contains(name)), "{all:?}");
    }

    #[test]
    fn without_models_of_their_own_they_look_like_others() {
        for (_, house) in HOUSES {
            assert!(house.like().is_some(), "{}", house.name());
        }
        for ware in Ware::ALL.iter().filter(|ware| ware.of_widelands()) {
            assert!(ware.chain().any(|like| !like.of_widelands()), "{}", ware.name());
        }
    }
}
