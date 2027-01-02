// SPDX-License-Identifier: GPL-3.0-or-later

//! The numbers of the files of The Settlers IV for people, their movements, goods, houses and animals, in the
//! words of [`crate::terms`]. From [`third::FROM`] on they are those of The Settlers III.

use crate::terms::{Beast, Doing, Folk, House, Puff, Trade, Ware};
use crate::third;
use std::sync::LazyLock;
use wusel_formats::defines::{GOODS, SETTLER_JOB_PARTS_ANIMATIONS};

pub fn folk(tribe: u8) -> Folk {
    match tribe {
        0 => Folk::Roman,
        1 => Folk::Viking,
        2 => Folk::Mayan,
        3 => Folk::Dark,
        4 => Folk::Trojan,
        third::TRIBES.. => third::folk(tribe),
        _ => Folk::Roman,
    }
}

/// Their trade by the number of their type. (Donkeys and the manakopter have none.)
pub fn trade(kind: u16) -> Option<Trade> {
    Some(match kind {
        1 => Trade::Carrier,
        2 => Trade::Digger,
        3 => Trade::Builder,
        4 => Trade::Woodcutter,
        5 => Trade::Stonemason,
        6 => Trade::Forester,
        7 => Trade::Farmer,
        8 => Trade::PigBreeder,
        9 => Trade::Fisher,
        10 => Trade::Helper,
        11 => Trade::Hunter,
        12 => Trade::Carpenter,
        13 => Trade::IronFounder,
        14 => Trade::Miner,
        15 => Trade::Metalworker,
        16 => Trade::Miller,
        17 => Trade::Baker,
        18 => Trade::Butcher,
        19 => Trade::Shipwright,
        20 => Trade::Healer,
        21 => Trade::CharBurner,
        22 => Trade::AmmoMaker,
        23 => Trade::VehicleMaker,
        24 => Trade::Vintner,
        25 => Trade::Beekeeper,
        26 | 28 => Trade::Brewer,
        27 | 64 => Trade::Winegrower,
        29 => Trade::Private,
        30 => Trade::Sergeant,
        31 => Trade::Officer,
        32..=34 => Trade::Bowman,
        35..=37 => Trade::Medic,
        38..=40 => Trade::Warrior,
        41..=43 => Trade::Blowgunner,
        44 => Trade::SquadLeader,
        45 => Trade::Priest,
        46 => Trade::Saboteur,
        47 => Trade::Pioneer,
        48 => Trade::Thief,
        49 => Trade::Geologist,
        50 | 52 => Trade::Gardener,
        51 => Trade::Landscaper,
        53 => Trade::MushroomFarmer,
        54 => Trade::Shaman,
        55 => Trade::Slave,
        56 => Trade::TempleServant,
        57..=59 => Trade::Angel,
        61..=63 => Trade::Catapultist,
        65 => Trade::Miller,
        66 => Trade::VehicleMaker,
        third::FROM.. => return third::trade(kind),
        _ => return None,
    })
}

/// The weapon that shows from afar what kind of soldier somebody is.
pub fn weapon(kind: u16) -> Option<Ware> {
    if kind >= third::FROM {
        return third::weapon(kind);
    }
    Some(match trade(kind)? {
        Trade::Private | Trade::Sergeant | Trade::Officer | Trade::SquadLeader => Ware::Sword,
        Trade::Bowman => Ware::Longbow,
        Trade::Warrior => Ware::BattleAxe,
        Trade::Blowgunner => Ware::Blowgun,
        Trade::Catapultist => Ware::BackpackCatapult,
        _ => return None,
    })
}

/// The rank of a soldier, from 1 to 3; everybody else has 0.
pub fn rank(kind: u16) -> u8 {
    match kind {
        29..=43 => ((kind - 29) % 3 + 1) as u8,
        57..=59 => (kind - 56) as u8,
        61..=63 => (kind - 60) as u8,
        third::FROM.. => third::rank(kind),
        _ => 0,
    }
}

/// A good as the names of goods and movements have it.
fn ware_named(name: &str) -> Option<Ware> {
    Some(match name {
        "AGAVE" | "SMALLAGAVE" => Ware::Agave,
        "AMMO" => Ware::Ammo,
        "ARMOR" => Ware::Armor,
        "AXE" => Ware::Axe,
        "BATTLEAXE" => Ware::BattleAxe,
        "BLOWGUN" => Ware::Blowgun,
        "BOARD" => Ware::Boards,
        "BOW" => Ware::Longbow,
        "BREAD" => Ware::Bread,
        "COAL" => Ware::Coal,
        "FISH" => Ware::Fish,
        "FLOUR" | "DOUGH" => Ware::Flour,
        "GOAT" => Ware::Goat,
        "SHEEP" => Ware::Sheep,
        "GOLDBAR" => Ware::GoldBar,
        "GOLDORE" => Ware::Gold,
        "GRAIN" | "PLANT" | "FULL_FOOD" => Ware::Grain,
        "GUNPOWDER" => Ware::Gunpowder,
        "HAMMER" => Ware::Hammer,
        "HONEY" | "BEEHIVE" => Ware::Honey,
        "IRONBAR" | "STEEL" | "GLOWSTEEL" => Ware::Iron,
        "IRONORE" => Ware::IronOre,
        "LOG" => Ware::Wood,
        "MEAD" => Ware::Mead,
        "MEAT" => Ware::Meat,
        "PICKAXE" => Ware::PickAxe,
        "PIG" | "ANIMAL" => Ware::Pig,
        "ROD" => Ware::RodAndLine,
        "SAW" => Ware::Saw,
        "SCYTHE" | "MACHETE" => Ware::Scythe,
        "SHOVEL" => Ware::Shovel,
        "STONE" => Ware::Stones,
        "SULFUR" => Ware::Sulfur,
        "SWORD" => Ware::Sword,
        "TEQUILA" => Ware::Tequila,
        "WATER" | "FULL_WATER" => Ware::Water,
        "EMPTY_WATER" | "EMPTY_FOOD" | "EMPTYHONEY" => Ware::EmptyBucket,
        "WINE" => Ware::Wine,
        "GRAPE" => Ware::Grapes,
        "BACKPACKCATAPULT" => Ware::BackpackCatapult,
        "GOOSE" => Ware::Goose,
        "EXPLOSIVEARROW" => Ware::ExplosiveArrow,
        "SUNFLOWEROIL" | "OIL" => Ware::Oil,
        "SUNFLOWER" | "SMALL_PLANT" => Ware::Sunflowers,
        _ => return None,
    })
}

/// Goods of tribes that the game did not have come as the good they look like.
pub fn ware(good: u8) -> Option<Ware> {
    if good >= third::GOODS {
        return third::ware(good);
    }
    let name = GOODS.iter().find(|(n, _)| *n == i32::from(good))?.1;
    ware_named(name.trim_start_matches("GOOD_"))
}

/// What somebody does in one of the movements of the files, and what they hold.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Act {
    /// `None`: they are on their way
    pub doing: Option<Doing>,
    pub holds: Option<Ware>,
}

/// For names like `C_WALK_LOG`: who, what, and with what.
fn act(name: &str) -> Act {
    let (who, does) = name.split_once('_').unwrap_or(("", name));
    let does = does.trim_start_matches("0").trim_start_matches(|c: char| c.is_ascii_digit()).trim_start_matches('_');
    let with = |after: &str| does.strip_prefix(after).map(|rest| ware_named(rest.trim_start_matches('_')));
    let act = |doing| Act { doing: Some(doing), holds: None };
    if let Some(holds) = with("WALK") {
        return Act { doing: None, holds };
    }
    if let Some(holds) = with("PUSHIN").or_else(|| with("PUSHOUT")) {
        return Act { doing: None, holds };
    }
    if let Some(holds) = with("PICKUP").or_else(|| with("GET")) {
        return Act { doing: Some(Doing::Pickup), holds };
    }
    if let Some(holds) = with("DOWN").or_else(|| with("DROP")).or_else(|| with("TIP")).or_else(|| with("PUTAWAY")) {
        return Act { doing: Some(Doing::PutDown), holds };
    }
    act(match (who, does) {
        (_, "CUT_TREE") => Doing::Chop,
        (_, "HACK") => Doing::Quarry,
        (_, "CUT_GRAIN") => Doing::Harvest,
        ("V" | "SFF", "WORK_PLANT") | ("AF", "WORK_MACHETE") | (_, "FILL_GRAPE") => Doing::Harvest,
        (_, does) if does.starts_with("PLANT") || does == "CREATE_FARM" => Doing::Plant,
        (_, does) if does.starts_with("SEED") || does == "FEED" || does == "WORK_WATER" => Doing::Sow,
        ("FI", _) => Doing::Fish,
        (_, "SHOOT" | "THROW_STONE") => Doing::Shoot,
        ("G", _) => Doing::Prospect,
        ("D" | "LS" | "P", _) | (_, "SHOVEL" | "WORK_SHOVEL" | "SHOVEL_UP") => Doing::Level,
        ("B", _) => Doing::Build,
        ("SYW", _) => Doing::BuildShip,
        (_, "FIGHT" | "DUEL" | "STEAL") => Doing::Attack,
        ("SA", _) => Doing::Quarry,
        (_, "HEAL" | "CASTSPELL" | "CONJURE" | "ENSLAVE") => Doing::Cheer,
        (_, does) if does.starts_with("STRIKE") => Doing::Cheer,
        (_, does) if does.starts_with("IDLE") || does.starts_with("FUDDEL") => Doing::Idle(does.bytes().last().unwrap_or(0) % 16),
        (_, "IMPATIENT_STAND" | "ANIM" | "STAND" | "FLY") => Doing::Stand,
        _ => Doing::Craft,
    })
}

/// The movement with such a number.
pub fn movement(number: u16) -> Act {
    if number >= third::FROM {
        return third::act(number);
    }
    static ALL: LazyLock<Vec<Act>> = LazyLock::new(|| {
        let most = SETTLER_JOB_PARTS_ANIMATIONS.iter().map(|(n, _)| *n).max().unwrap_or(0);
        let mut all = vec![Act { doing: Some(Doing::Stand), holds: None }; most as usize + 1];
        for (number, name) in SETTLER_JOB_PARTS_ANIMATIONS.iter().filter(|(n, _)| *n >= 0) {
            all[*number as usize] = act(name);
        }
        all
    });
    ALL.get(usize::from(number)).copied().unwrap_or_default()
}

pub fn house(kind: u16) -> Option<House> {
    Some(match kind {
        1 => House::Woodcutter,
        2 => House::Forester,
        3 => House::Sawmill,
        4 => House::Quarry,
        5 => House::Well,
        6 => House::Fishery,
        7 => House::Hunter,
        8 => House::Slaughterhouse,
        9 => House::Mill,
        10 => House::Bakery,
        11 | 84 => House::Farm,
        12 => House::PigFarm,
        13 => House::DonkeyBreeding,
        14 => House::GraniteMine,
        15 => House::IronMine,
        16 => House::GoldMine,
        17 => House::CoalMine,
        18 => House::SulfurMine,
        19 => House::Mint,
        20 => House::IronSmelter,
        21 => House::Metalworks,
        22 => House::Armory,
        23 => House::VehicleHall,
        24 => House::Barracks,
        25 => House::Charburner,
        26 => House::Training,
        27 => House::Healer,
        28 | 29 => House::AmmoMaker,
        30 => House::Forester,
        31 | 58..=63 | 76 | 77 => House::Shipyard,
        32 | 52..=57 | 78 | 79 => House::Harbor,
        33 => House::Market,
        34 => House::Stockyard,
        35 => House::Vineyard,
        36 => House::AgaveFarm,
        37 | 85 => House::Distillery,
        38 => House::Beekeeper,
        39 => House::Meadery,
        40 => House::SmallResidence,
        41 => House::Residence,
        42 => House::LargeResidence,
        43 => House::SmallTemple,
        44 => House::LargeTemple,
        45 => House::LookoutTower,
        46 => House::Guardhouse,
        47 => House::Watchtower,
        48 => House::Castle,
        49 => House::MushroomFarm,
        50 => House::DarkTemple,
        51 => House::Fortress,
        80 => House::ManakopterHall,
        81 => House::OilPress,
        82 => House::SunflowerFarm,
        83 => House::Brewery,
        86 => House::Laboratory,
        third::FROM.. => return third::house(kind),
        _ => return None,
    })
}

/// The twelve monuments of each people, which nobody lives in: a model for each.
const MONUMENTS: [[&str; 12]; 4] = [
    ["roman-1", "roman-2", "roman-3", "roman-4", "roman-5", "roman-6", "roman-7", "roman-8", "roman-9", "roman-10", "roman-11", "roman-12"],
    ["viking-1", "viking-2", "viking-3", "viking-4", "viking-5", "viking-6", "viking-7", "viking-8", "viking-9", "viking-10", "viking-11", "viking-12"],
    ["maya-1", "maya-2", "maya-3", "maya-4", "maya-5", "maya-6", "maya-7", "maya-8", "maya-9", "maya-10", "maya-11", "maya-12"],
    ["trojan-1", "trojan-2", "trojan-3", "trojan-4", "trojan-5", "trojan-6", "trojan-7", "trojan-8", "trojan-9", "trojan-10", "trojan-11", "trojan-12"],
];

/// All monuments of a people. (The Dark Tribe has none of its own.)
pub fn monuments(tribe: u8) -> &'static [&'static str] {
    if tribe >= third::TRIBES {
        return &[];
    }
    match folk(tribe) {
        Folk::Viking => &MONUMENTS[1],
        Folk::Mayan => &MONUMENTS[2],
        Folk::Trojan => &MONUMENTS[3],
        _ => &MONUMENTS[0],
    }
}

/// The model of a monument, if this kind of house is one.
pub fn monument(tribe: u8, kind: u16) -> Option<&'static str> {
    monuments(tribe).get(usize::from(kind.checked_sub(64)?)).copied()
}

/// All of a people's houses in the fourth game.
pub fn houses() -> impl Iterator<Item = House> {
    (1..=86).filter_map(house).collect::<std::collections::BTreeSet<_>>().into_iter()
}

/// All animals there are.
pub fn beasts() -> Vec<Beast> {
    let all = (0..=17).filter_map(beast).chain((11..=16).filter_map(flier)).chain([25, 26, 28, 36].into_iter().filter_map(swimmer));
    all.collect::<std::collections::BTreeSet<_>>().into_iter().collect()
}

/// An animal in the air, by its number among the effects.
pub fn flier(effect: u16) -> Option<Beast> {
    Some(match effect {
        11..=13 => Beast::Butterfly,
        14 => Beast::Bird,
        15 | 16 => Beast::Gull,
        _ => return None,
    })
}

/// One that comes out of the water, by its number among the pictures of animals.
pub fn swimmer(picture: u16) -> Option<Beast> {
    Some(match picture {
        25 => Beast::Dolphin,
        26 => Beast::Monster,
        28 => Beast::Shark,
        36 => Beast::Fish,
        _ => return None,
    })
}

/// The effect that is an arrow over a place, for whoever learns the game.
pub const POINTER: u16 = 57;

/// A cloud of an effect.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Part {
    pub puff: Puff,
    /// Beside the size of the picture, if it goes by that, else by itself
    pub size: f32,
    /// Seconds until it begins
    pub late: f32,
    pub look: Look,
}

/// Where the colour and the size of a cloud come from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Look {
    /// It is as it is
    Own,
    /// Those of the effect's picture
    Picture,
    /// This colour, and the size of the picture
    Of([f32; 3]),
}

pub(crate) const fn own(puff: Puff, size: f32) -> Part {
    Part { puff, size, late: 0.0, look: Look::Own }
}

pub(crate) const fn seen(puff: Puff, size: f32) -> Part {
    Part { puff, size, late: 0.0, look: Look::Picture }
}

/// A cloud of this colour, as large as the picture.
pub(crate) const fn dust(colour: [f32; 3], size: f32, late: f32) -> Part {
    Part { puff: Puff::Mist, size, late, look: Look::Of(colour) }
}

const SOOT: [f32; 3] = [0.42, 0.36, 0.33];
const GREY: [f32; 3] = [0.66, 0.66, 0.68];
const EARTH: [f32; 3] = [0.5, 0.36, 0.2];
const FLASH: [f32; 3] = [1.0, 0.95, 0.62];

/// What an effect of the files is in the air. What belongs to a house, flies or is an animal is told in another way.
pub fn effect(number: u16) -> &'static [Part] {
    match number {
        2 => const { &[own(Puff::Hit, 1.2)] },
        3 | 85 => const { &[own(Puff::Splash, 1.0)] },
        4 | 62 | 63 => const { &[own(Puff::Collapse, 1.1), dust(EARTH, 0.35, 0.0)] },
        6 => const { &[own(Puff::Slimy, 0.5)] },
        20 | 21 => const { &[own(Puff::Spores, 1.0)] },
        // Fire from the sky, snow that melts in it
        22 | 30..=32 => const { &[own(Puff::Burst, 1.6), dust(SOOT, 0.4, 0.5)] },
        // Whatever flies and falls: a flash of light. A manacopter burns longer, and black smoke is left of it
        66 => const { &[dust(FLASH, 1.4, 0.0), own(Puff::Burst, 1.0), dust(GREY, 0.8, 0.3)] },
        114 => const { &[dust(SOOT, 1.0, 0.0), own(Puff::Burst, 2.8), Part { late: 0.25, ..own(Puff::Burst, 2.2) }, dust(SOOT, 0.8, 0.7)] },
        23 | 49 | 50 => const { &[own(Puff::Lightning, 1.0), Part { late: 0.1, ..own(Puff::Burst, 0.5) }] },
        // Gifts, other goods, and all that comes or is gone by magic; a shield, courage; land bears fruit, animals
        // and fish come; somebody freezes
        24..=29 | 33..=39 | 41..=45 | 47 | 48 | 51..=56 => const { &[seen(Puff::Glitter, 1.0), seen(Puff::Mist, 0.6)] },
        40 | 46 => const { &[seen(Puff::Mist, 1.0), Part { late: 0.2, ..seen(Puff::Glitter, 0.7) }] },
        // (dark smoke has a light edge in the pictures)
        67..=69 => const { &[own(Puff::Reek, 0.7)] },
        58 | 60 | 61 | 77 => const { &[dust(GREY, 1.6, 0.0), own(Puff::Collapse, 0.7)] },
        65 => const { &[own(Puff::Slimy, 1.0)] },
        59 | 64 | 70..=76 | 79..=83 => const { &[own(Puff::Smoulder, 0.6)] },
        78 => const { &[own(Puff::Flames, 0.9), own(Puff::Burst, 0.5)] },
        107 | 112 | 113 => const { &[own(Puff::Hit, 0.6)] },
        third::FROM.. => third::effect(number),
        100.. => const { &[seen(Puff::Glitter, 1.0)] },
        _ => &[],
    }
}

/// An animal on land. (What swims is shown by its movement in the water alone.)
pub fn beast(kind: u16) -> Option<Beast> {
    Some(match kind {
        1 => Beast::Boar,
        2 | 3 => Beast::Bug,
        4 => Beast::Deer,
        5 => Beast::Stag,
        6 => Beast::Fox,
        7 => Beast::Chicken,
        8 => Beast::Jaguar,
        9 | 16 => Beast::Rabbit,
        13 => Beast::Bear,
        14 => Beast::Wolf,
        17 => Beast::Bull,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use wusel_formats::defines::{ANIMAL_TYPES, BUILDING_TYPES, SETTLER_TYPES};

    #[test]
    fn everybody_and_everything_has_a_word() {
        let goods: Vec<_> = (1..=42).filter(|good| ware(*good).is_none()).collect();
        assert!(goods.is_empty(), "{goods:?}");
        let houses: Vec<_> = BUILDING_TYPES.iter().filter(|(n, _)| (1..=82).contains(n) && house(*n as u16).is_none() && monument(0, *n as u16).is_none()).collect();
        assert!(houses.is_empty(), "{houses:?}");
        let people: Vec<_> = SETTLER_TYPES.iter().filter(|(n, _)| (1..=66).contains(n) && *n != 60 && trade(*n as u16).is_none()).collect();
        assert!(people.is_empty(), "{people:?}");
        // (what flies, belongs to somebody or is an animal is no effect of its own)
        let others = [0, 1, 5, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 84];
        let effects: Vec<_> = wusel_formats::defines::EFFECTS.iter().filter(|(n, _)| !others.contains(n) && effect(*n as u16).is_empty() && *n != POINTER as i32).collect();
        assert!(effects.is_empty(), "{effects:?}");
        let swims = [10, 11, 12, 15];
        let animals: Vec<_> = ANIMAL_TYPES.iter().filter(|(n, _)| (1..=17).contains(n) && !swims.contains(n) && beast(*n as u16).is_none()).collect();
        assert!(animals.is_empty(), "{animals:?}");
    }

    /// The names of the movements say it all: here is what is made of them.
    #[test]
    fn movements_are_understood() {
        let find = |name: &str| SETTLER_JOB_PARTS_ANIMATIONS.iter().find(|(_, n)| *n == name).map(|(number, _)| movement(*number as u16)).unwrap_or_else(|| panic!("{name}"));
        assert_eq!(find("C_WALK_LOG"), Act { doing: None, holds: Some(Ware::Wood) });
        assert_eq!(find("C_WALK"), Act { doing: None, holds: None });
        assert_eq!(find("WC_CUT_TREE").doing, Some(Doing::Chop));
        assert_eq!(find("WC_PICKUP_LOG"), Act { doing: Some(Doing::Pickup), holds: Some(Ware::Wood) });
        assert_eq!(find("SML01_FIGHT").doing, Some(Doing::Attack));
        assert_eq!(find("BML02_SHOOT").doing, Some(Doing::Shoot));
        assert_eq!(find("W_WALK_EMPTY_WATER").holds, Some(Ware::EmptyBucket));
        assert_eq!(find("FG_CUT_GRAIN").doing, Some(Doing::Harvest));
        // Whoever goes with something has it in a hand or on the back
        let carriers = SETTLER_JOB_PARTS_ANIMATIONS.iter().filter(|(_, name)| name.starts_with("C_WALK_"));
        let empty: Vec<_> = carriers.filter(|(number, _)| movement(*number as u16).holds.is_none()).collect();
        assert!(empty.is_empty(), "{empty:?}");
    }
}
