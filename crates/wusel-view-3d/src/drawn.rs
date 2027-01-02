// SPDX-License-Identifier: GPL-3.0-or-later

//! What a match of another game has beside what Settlers II knows, and what there are only flat drawings of
//! ([`wusel_drawings`]): the nearest of which there are models.

use wusel_drawings::{Kind, folk, land, wares};

use crate::maps::{What, made, rock, small, tree};
use crate::terms::{House, Trade, Ware};

/// The house that is more like it than the one of Settlers II that stands in for it.
pub fn house(kind: Kind) -> Option<House> {
    Some(match kind {
        Kind::Arena | Kind::TrainingCamp | Kind::Colosseum => House::Training,
        Kind::Market => House::Market,
        Kind::Beekeeper => House::Beekeeper,
        Kind::SecondBrewery => House::Meadery,
        _ => return None,
    })
}

/// All that [`house`] says.
pub const HOUSES: [House; 4] = [House::Training, House::Market, House::Beekeeper, House::Meadery];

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

pub fn ware(ware: wares::Ware) -> Ware {
    match ware.name() {
        "ax" | "ax_bronze" | "ax_sharp" | "machete" => Ware::Axe,
        "ax_battle" | "ax_broad" | "ax_warriors" => Ware::BattleAxe,
        "sword_broad" | "sword_double" | "sword_long" => Ware::Sword,
        "hook_pole" => Ware::RodAndLine,
        "chisel" | "needles" => Ware::Hammer,
        "milking_tongs" | "firestones" => Ware::Tongs,
        "buckets" => Ware::EmptyBucket,
        "stone_bowl" => Ware::Crucible,
        "armor_wooden" | "helmet_wooden" | "shield_advanced" => Ware::Shield,
        "balsa" | "ironwood" | "rubber" => Ware::Wood,
        "beer_strong" | "chocolate" => Ware::Beer,
        "mead" => Ware::Mead,
        "honey" => Ware::Honey,
        "blackroot" | "cassavaroot" | "cocoa_beans" | "fruit" | "reed" | "basket" => Ware::Grain,
        "blackroot_flour" | "grout" | "quartz" => Ware::Flour,
        "liana" | "rope" => Ware::Skins,
        "brick" | "clay" => Ware::Clay,
        "marble" | "marble_column" => Ware::Stones,
        "diamond" => Ware::Gems,
        "gold_dust" | "gold_thread" => Ware::Gold,
        "honey_bread" | "ration" | "snack" => Ware::Bread,
        "smoked_fish" => Ware::Fish,
        "meal" => Ware::Meat,
        "scrap_iron" | "scrap_metal_mixed" => Ware::IronOre,
        "cloth" | "spider_silk" | "spidercloth" | "wool" | "fur_garment_old" => Ware::Skins,
        name if name.starts_with("spear") || name.starts_with("trident") => Ware::Lance,
        name if name.starts_with("armor") || name.starts_with("helmet") => Ware::Armor,
        // (boots, coats, tabards and whatever else soldiers and workers wear)
        _ => Ware::Leather,
    }
}

/// What grows there, from 0 on, or lies there.
pub fn grows(thing: land::Thing, stage: u8) -> What {
    use land::Thing as T;
    let part = |last: u8| f32::from(stage.min(last)) / f32::from(last);
    // (bare when there is nothing on it yet)
    let fields = |file| match stage {
        4.. => small("grass", 0.55),
        _ => small(file, 0.35 + 0.65 * part(3)),
    };
    let bush = || rock("bush", 0.3 + 0.35 * part(3));
    match thing {
        T::Blackroot => fields("fern"),
        T::Cassava => fields("bush"),
        T::Cocoa => tree("round", 0.15 + 0.5 * part(3)),
        // (with fish in it there are plants at its edge)
        T::Pond => made("pond", 1.0),
        T::Dike => rock("palestone", 0.9),
        T::Strawberries => small("bush", 0.2 + 0.2 * part(3)),
        T::StinkTree | T::SeaBuckthorn | T::Juniper | T::Hackberries => rock("bush", 0.35 + 0.45 * part(3)),
        T::Blueberries | T::Blackcurrants | T::Redcurrants | T::Raspberries => bush(),
    }
}

/// The files that [`grows`] speaks of.
pub const PLANTS: [&str; 6] = ["bush", "fern", "grass", "palestone", "pond", "round"];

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
    fn weapons_and_tools_are_no_clothes() {
        let all: Vec<_> = wares::Ware::all().map(|w| (w.name(), ware(w))).collect();
        let is = |name: &str| all.iter().find(|(n, _)| *n == name).map(|(_, ware)| *ware);
        assert_eq!(is("trident_steel"), Some(Ware::Lance));
        assert_eq!(is("helmet_golden"), Some(Ware::Armor));
        assert_eq!(is("boots_hero"), Some(Ware::Leather));
        // (every name above is one of theirs)
        for name in ["ax", "sword_broad", "machete", "milking_tongs", "stone_bowl", "grout", "quartz", "snack", "scrap_iron", "fur_garment_old"] {
            assert!(is(name).is_some(), "{name}");
        }
        assert!(HOUSES.iter().all(|house| house.like().is_some()));
    }
}
