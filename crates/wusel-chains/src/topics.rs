// SPDX-License-Identifier: GPL-3.0-or-later

//! What the chains are about, and which good belongs to which of them.
//!
//! Every item has one topic, its home: that is where the houses that make it are shown in full.
//! In other chains they come as short guests, so that nobody has to look up where the smith's
//! iron comes from.

use crate::model::{Fact, House, Item, Nature};
use wusel_s2::data::{Good as S2Good, Job};
use wusel_s3::kinds::{Good as S3Good, MovableKind};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Topic {
    /// Wood and stone, and what else a tribe builds with.
    Building,
    Food,
    /// Mines with their food, and the metals.
    Mines,
    Tools,
    /// Weapons, and those who carry them.
    Soldiers,
    /// The tribe's drink, temples, mana, priests.
    Magic,
    /// Machines of war and their ammunition.
    Machines,
    Ships,
    /// Donkeys, stores and trade.
    Trade,
    /// Beds, and somebody who heals.
    Homes,
    /// Towers and whoever looks far.
    Land,
    /// Everything else.
    Rest,
}

impl Topic {
    /// In the order of the page.
    pub const ALL: [Topic; 12] = [
        Topic::Building,
        Topic::Food,
        Topic::Mines,
        Topic::Tools,
        Topic::Soldiers,
        Topic::Magic,
        Topic::Machines,
        Topic::Ships,
        Topic::Trade,
        Topic::Homes,
        Topic::Land,
        Topic::Rest,
    ];

    /// For the keys of texts.
    pub fn word(self) -> &'static str {
        match self {
            Topic::Building => "building",
            Topic::Food => "food",
            Topic::Mines => "mines",
            Topic::Tools => "tools",
            Topic::Soldiers => "soldiers",
            Topic::Magic => "magic",
            Topic::Machines => "machines",
            Topic::Ships => "ships",
            Topic::Trade => "trade",
            Topic::Homes => "homes",
            Topic::Land => "land",
            Topic::Rest => "rest",
        }
    }
}

/// Where a house belongs that makes nothing.
pub(crate) fn of_house(house: &House) -> Topic {
    let has = |f: fn(&Fact) -> bool| house.facts.iter().any(f);
    if has(|f| matches!(f, Fact::Ornament)) {
        Topic::Rest
    } else if has(|f| matches!(f, Fact::Garrison { .. } | Fact::Territory(_) | Fact::Shoots)) {
        Topic::Land
    } else if has(|f| matches!(f, Fact::Trains)) {
        Topic::Soldiers
    } else if has(|f| matches!(f, Fact::Harbour)) {
        Topic::Ships
    } else if has(|f| matches!(f, Fact::Stores | Fact::Trades)) {
        Topic::Trade
    } else if has(|f| matches!(f, Fact::Heals | Fact::Beds(_))) {
        Topic::Homes
    } else if has(|f| matches!(f, Fact::Sight(_))) {
        Topic::Land
    } else {
        Topic::Rest
    }
}

/// What grows and lies on the map.
pub(crate) fn of_nature(nature: Nature) -> Topic {
    match nature {
        Nature::Tree | Nature::Rocks => Topic::Building,
        Nature::Coal | Nature::IronOre | Nature::GoldOre | Nature::Granite | Nature::Sulfur | Nature::Gems => Topic::Mines,
        Nature::Fish | Nature::Game | Nature::Water | Nature::Bush | Nature::Field | Nature::Pond => Topic::Food,
    }
}

/// Settlers IV. The names are those of its files and of the tribes the engine adds.
pub(crate) fn of_s4(item: &Item) -> Topic {
    match item {
        Item::Nature(n) => of_nature(*n),
        Item::Mana => Topic::Magic,
        Item::Good(name) => match name.trim_start_matches("GOOD_") {
            "LOG" | "BOARD" | "STONE" => Topic::Building,
            "GRAIN" | "FLOUR" | "BREAD" | "WATER" | "FISH" | "MEAT" | "SHEEP" | "PIG" | "GOAT" | "GOOSE" => Topic::Food,
            "COAL" | "IRONORE" | "GOLDORE" | "SULFUR" | "IRONBAR" | "GOLDBAR" => Topic::Mines,
            "AXE" | "HAMMER" | "PICKAXE" | "ROD" | "SAW" | "SCYTHE" | "SHOVEL" => Topic::Tools,
            "SWORD" | "BOW" | "ARMOR" | "BATTLEAXE" | "BLOWGUN" | "BACKPACKCATAPULT" | "SLING" | "FIRELANCE" | "NET" => {
                Topic::Soldiers
            }
            "WINE" | "HONEY" | "MEAD" | "AGAVE" | "TEQUILA" | "SUNFLOWER" | "SUNFLOWEROIL" | "BEER" | "RICE" | "LIQUOR" => {
                Topic::Magic
            }
            "AMMO" | "GUNPOWDER" | "EXPLOSIVEARROW" | "BOLT" => Topic::Machines,
            _ => Topic::Rest,
        },
        Item::Unit(name) => match name.as_str() {
            "VEHICLE_WARMACHINE" => Topic::Machines,
            "VEHICLE_WARSHIP" | "VEHICLE_FERRY" | "VEHICLE_TRANSPORTSHIP" => Topic::Ships,
            "VEHICLE_CART" | "SETTLER_DONKEY" | "SETTLER_MANACOPTERMASTER" => Topic::Trade,
            "SETTLER_CARRIER" | "SETTLER_SLAVED_SETTLER" => Topic::Homes,
            "SETTLER_PRIEST" | "SETTLER_SHAMAN" | "SETTLER_DARKGARDENER" => Topic::Magic,
            _ => Topic::Soldiers,
        },
    }
}

/// Settlers III.
pub(crate) fn of_s3(item: &Item) -> Topic {
    use MovableKind as K;
    use S3Good::*;
    match item {
        Item::Nature(n) => of_nature(*n),
        Item::Mana => Topic::Magic,
        Item::Good(name) => match S3Good::from_name(name) {
            Some(good) => match good {
                Trunk | Plank | Stone | Tree | Plant => Topic::Building,
                Crop | Flour | Bread | WhiteBread | Water | Fish | Meat | Pig | Basket | EmptyBucket => Topic::Food,
                Coal | IronOre | GoldOre | Iron | Gold | Gems | Sulfur | Chemicals | Metals => Topic::Mines,
                Axe | Blade | FishingRod | Hammer | Pick | Saw | Scythe => Topic::Tools,
                Bow | Spear | Sword | BattleAxe | Blowgun | BackpackCatapult | MedicBag => Topic::Soldiers,
                Wine | Mead | Honey | Rice | Keg | Liquor | Agave | AgaveSpirit | Sunflower | SunflowerOil => Topic::Magic,
                GunPowder | CannonAmmo | BallistaAmmo | CatapultAmmo => Topic::Machines,
            },
            None => Topic::Rest,
        },
        Item::Unit(name) => match MovableKind::from_name(name) {
            Some(K::Bearer) => Topic::Homes,
            Some(K::Mage) => Topic::Magic,
            Some(K::Donkey | K::WhiteflaggedDonkey) => Topic::Trade,
            Some(kind) if kind.is_ship() => Topic::Ships,
            Some(kind) if kind.is_machine() => Topic::Machines,
            Some(_) => Topic::Soldiers,
            None => Topic::Rest,
        },
    }
}

/// Settlers I and II.
pub(crate) fn of_s2(item: &Item) -> Topic {
    use S2Good::*;
    match item {
        Item::Nature(n) => of_nature(*n),
        Item::Mana => Topic::Magic,
        Item::Good(name) => match S2Good::ALL.into_iter().find(|g| format!("{g:?}") == *name) {
            Some(good) => match good {
                Wood | Boards | Stones => Topic::Building,
                Grain | Flour | Bread | Water | WaterEmpty | Fish | Meat | Ham => Topic::Food,
                Coal | IronOre | Gold | Iron | Coins => Topic::Mines,
                Tongs | Hammer | Axe | Saw | PickAxe | Shovel | Crucible | RodAndLine | Scythe | Cleaver | RollingPin | Bow => {
                    Topic::Tools
                }
                Sword | Beer | ShieldRomans | ShieldVikings | ShieldAfricans | ShieldJapanese | Skins | Leather | Armor => {
                    Topic::Soldiers
                }
                // (the add-on with the temple)
                Grapes | Wine => Topic::Magic,
                Boat => Topic::Ships,
            },
            None => Topic::Rest,
        },
        Item::Unit(name) if name == wusel_s2::numbers::SHIP => Topic::Ships,
        Item::Unit(name) if *name == format!("{:?}", Job::PackDonkey) => Topic::Trade,
        Item::Unit(_) => Topic::Soldiers,
    }
}
