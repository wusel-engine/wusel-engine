// Copyright (c) 2015 - 2020
//
// Ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
//
// SPDX-License-Identifier: GPL-3.0-or-later AND MIT

//! The kinds of things in the game: goods, settlers, buildings, landscapes.
//! The names are JSettlers' constant names; the data files use them.
//!
//! The order of the values is part of the rules (and of savegames): new values
//! go to the end.

use serde::{Deserialize, Serialize};

/// Declares an enum whose values can be listed and named.
macro_rules! named {
    ($(#[$doc:meta])* $name:ident: $($(#[$vdoc:meta])* $value:ident = $text:literal,)*) => {
        $(#[$doc])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
        #[repr(u8)]
        pub enum $name { $($(#[$vdoc])* $value,)* }

        impl $name {
            pub const ALL: &'static [Self] = &[$(Self::$value,)*];
            pub const COUNT: usize = Self::ALL.len();

            pub fn name(self) -> &'static str {
                match self { $(Self::$value => $text,)* }
            }

            pub fn from_name(name: &str) -> Option<Self> {
                Self::ALL.iter().copied().find(|k| k.name() == name)
            }

            pub fn from_index(index: usize) -> Option<Self> {
                Self::ALL.get(index).copied()
            }

            pub fn index(self) -> usize {
                self as usize
            }
        }
    };
}

named! {
    /// The four peoples of the game, and those who come from The Settlers IV
    /// and live by the same rules with their own numbers.
    People:
    Roman = "ROMAN",
    Egyptian = "EGYPTIAN",
    Asian = "ASIAN",
    Amazon = "AMAZON",
    Viking = "VIKING",
    Mayan = "MAYAN",
    Trojan = "TROJAN",
    /// The Romans of The Settlers IV.
    RomanFour = "ROMAN_IV",
}

impl People {
    /// Those the game itself has.
    pub const NATIVE: [People; 4] = [People::Roman, People::Egyptian, People::Asian, People::Amazon];

    pub fn is_native(self) -> bool {
        self.index() < Self::NATIVE.len()
    }

    /// What the priests are given.
    pub fn drink(self) -> Good {
        match self {
            People::Roman | People::RomanFour => Good::Wine,
            People::Egyptian => Good::Keg,
            People::Asian => Good::Liquor,
            People::Amazon | People::Viking => Good::Mead,
            People::Mayan => Good::AgaveSpirit,
            People::Trojan => Good::SunflowerOil,
        }
    }

    /// Where the drink is made.
    pub fn drink_maker(self) -> BuildingKind {
        match self {
            People::Roman | People::RomanFour => BuildingKind::Winegrower,
            People::Egyptian => BuildingKind::Brewery,
            People::Asian => BuildingKind::Distillery,
            People::Amazon | People::Viking => BuildingKind::MeadBrewery,
            People::Mayan => BuildingKind::AgaveDistillery,
            People::Trojan => BuildingKind::OilPress,
        }
    }

    /// The farm that grows what the drink is made of, if it is another house.
    pub fn drink_farm(self) -> Option<BuildingKind> {
        Some(match self {
            People::Roman | People::RomanFour => return None,
            People::Egyptian => BuildingKind::Farm,
            People::Asian => BuildingKind::RiceFarm,
            People::Amazon | People::Viking => BuildingKind::Beekeeping,
            People::Mayan => BuildingKind::AgaveFarm,
            People::Trojan => BuildingKind::SunflowerFarm,
        })
    }

    /// The weapon that makes a soldier of an arm. The peoples of The Settlers
    /// IV have no pikemen, but fighters of their own.
    pub fn weapon(self, arm: Arm) -> Good {
        match (arm, self) {
            (Arm::Swordsman, _) => Good::Sword,
            (Arm::Bowman, _) => Good::Bow,
            (Arm::Pikeman, People::Viking) => Good::BattleAxe,
            (Arm::Pikeman, People::Mayan) => Good::Blowgun,
            (Arm::Pikeman, People::Trojan) => Good::BackpackCatapult,
            (Arm::Pikeman, People::RomanFour) => Good::MedicBag,
            (Arm::Pikeman, _) => Good::Spear,
        }
    }

    /// In the order of [`Good::WEAPONS`].
    pub fn weapons(self) -> [Good; 3] {
        [Arm::Swordsman, Arm::Pikeman, Arm::Bowman].map(|arm| self.weapon(arm))
    }

    /// Who fights in the place of the pikemen, on the first level.
    fn special(self) -> MovableKind {
        match self {
            People::Viking => MovableKind::AxeWarrior1,
            People::Mayan => MovableKind::Blowgunner1,
            People::Trojan => MovableKind::BackpackCatapultist1,
            People::RomanFour => MovableKind::Medic1,
            _ => MovableKind::Pikeman1,
        }
    }

    pub fn soldier(self, arm: Arm, level: u8) -> MovableKind {
        match arm {
            Arm::Pikeman => MovableKind::ALL[self.special().index() + level.min(2) as usize],
            _ => MovableKind::soldier(arm, level),
        }
    }

    /// Where soldiers of an arm stand in a tower.
    pub fn soldier_class(self, arm: Arm) -> SoldierClass {
        self.soldier(arm, 0).soldier_class().unwrap_or(SoldierClass::Infantry)
    }

    /// Somebody of the usual start, as this people has them.
    pub(crate) fn own(self, kind: MovableKind) -> MovableKind {
        kind.arm().map_or(kind, |arm| self.soldier(arm, kind.level()))
    }
}

named! {
    /// Everything a settler can carry. Those of [`Good::droppable`] can lie on
    /// the ground; the rest are only pictures in a settler's hand.
    Good:
    Axe = "AXE",
    Bow = "BOW",
    Blade = "BLADE",
    Bread = "BREAD",
    Coal = "COAL",
    Crop = "CROP",
    Fish = "FISH",
    FishingRod = "FISHINGROD",
    Flour = "FLOUR",
    Gold = "GOLD",
    GoldOre = "GOLDORE",
    Hammer = "HAMMER",
    Iron = "IRON",
    IronOre = "IRONORE",
    Meat = "MEAT",
    Pick = "PICK",
    Pig = "PIG",
    Plank = "PLANK",
    Saw = "SAW",
    Scythe = "SCYTHE",
    Spear = "SPEAR",
    Stone = "STONE",
    Sword = "SWORD",
    Trunk = "TRUNK",
    Water = "WATER",
    Wine = "WINE",
    Mead = "MEAD",
    Honey = "HONEY",
    Gems = "GEMS",
    Sulfur = "SULFUR",
    Rice = "RICE",
    Keg = "KEG",
    Liquor = "LIQUOR",
    GunPowder = "GUN_POWDER",
    CannonAmmo = "CANNON_AMMO",
    BallistaAmmo = "BALLISTA_AMMO",
    CatapultAmmo = "CATAPULT_AMMO",
    WhiteBread = "WHITE_BREAD",
    Basket = "BASKET",
    Tree = "TREE",
    Plant = "PLANT",
    EmptyBucket = "EMPTY_BUCKET",
    Chemicals = "CHEMICALS",
    Metals = "METALS",
    // of the peoples from The Settlers IV
    Agave = "AGAVE",
    AgaveSpirit = "AGAVE_SPIRIT",
    Sunflower = "SUNFLOWER",
    SunflowerOil = "SUNFLOWER_OIL",
    BattleAxe = "BATTLE_AXE",
    Blowgun = "BLOWGUN",
    BackpackCatapult = "BACKPACK_CATAPULT",
    MedicBag = "MEDIC_BAG",
}

impl Good {
    /// Number of kinds that can lie on the ground.
    pub const DROPPABLE: usize = Self::NATIVE + 8;
    /// So many of them the game itself has: the first ones.
    pub const NATIVE: usize = 34;
    /// The kinds after those are only pictures, up to this one.
    const LATER: usize = Self::Agave as usize;

    /// In their order in [`Good::ALL`]. Lists by [`Good::slot`] have it, too.
    pub fn droppable() -> &'static [Good] {
        static LIST: [Good; Good::DROPPABLE] = {
            let mut list = [Good::Axe; Good::DROPPABLE];
            let mut i = 0;
            while i < Good::DROPPABLE {
                list[i] = Good::ALL[if i < Good::NATIVE { i } else { i - Good::NATIVE + Good::LATER }];
                i += 1;
            }
            list
        };
        &LIST
    }

    pub fn is_droppable(self) -> bool {
        self.index() < Self::NATIVE || self.index() >= Self::LATER
    }

    /// The number of a good that can lie on the ground among all of them.
    pub fn slot(self) -> usize {
        let i = self.index();
        if i < Self::NATIVE { i } else { (i + Self::NATIVE).saturating_sub(Self::LATER).max(Self::NATIVE) }
    }

    /// Goods whose distribution between buildings the player can set.
    pub fn has_distribution(self) -> bool {
        use Good::*;
        matches!(self, Bread | Coal | Crop | Fish | Iron | Meat | Water | Honey | Rice | Plank | Stone | Trunk)
    }

    /// The order in which goods are carried when nothing else is set.
    pub const DEFAULT_PRIORITIES: [Good; Self::DROPPABLE] = {
        use Good::*;
        [
            Plank, Stone, Trunk, Iron, IronOre, Coal, Bread, Fish, Meat, Flour, Crop, Pig, Water,
            Sword, Bow, Spear, Blade, Hammer, Axe, Pick, Saw, FishingRod, Scythe, GoldOre, Gold,
            Wine, Mead, Honey, Gems, Sulfur, Rice, Keg, Liquor, GunPowder,
            BattleAxe, Blowgun, BackpackCatapult, MedicBag, AgaveSpirit, SunflowerOil, Agave, Sunflower,
        ]
    };

    pub const TOOLS: [Good; 7] =
        [Good::Hammer, Good::Blade, Good::Pick, Good::Axe, Good::Saw, Good::Scythe, Good::FishingRod];
    pub const WEAPONS: [Good; 3] = [Good::Sword, Good::Spear, Good::Bow];
    /// With those that only peoples of The Settlers IV make.
    pub const ALL_WEAPONS: [Good; 7] = [
        Good::Sword, Good::Spear, Good::Bow, Good::BattleAxe, Good::Blowgun, Good::BackpackCatapult, Good::MedicBag,
    ];
}

named! {
    /// Every kind of movable: settlers, animals and ships.
    MovableKind:
    Bearer = "BEARER",
    Smith = "SMITH",
    Lumberjack = "LUMBERJACK",
    Stonecutter = "STONECUTTER",
    Sawmiller = "SAWMILLER",
    Forester = "FORESTER",
    Melter = "MELTER",
    Miner = "MINER",
    Fisherman = "FISHERMAN",
    Farmer = "FARMER",
    Miller = "MILLER",
    Baker = "BAKER",
    PigFarmer = "PIG_FARMER",
    DonkeyFarmer = "DONKEY_FARMER",
    Slaughterer = "SLAUGHTERER",
    CharcoalBurner = "CHARCOAL_BURNER",
    Waterworker = "WATERWORKER",
    Winegrower = "WINEGROWER",
    Healer = "HEALER",
    Dockworker = "DOCKWORKER",
    Bricklayer = "BRICKLAYER",
    Digger = "DIGGER",
    Thief = "THIEF",
    Pioneer = "PIONEER",
    Geologist = "GEOLOGIST",
    Mage = "MAGE",
    Swordsman1 = "SWORDSMAN_L1",
    Swordsman2 = "SWORDSMAN_L2",
    Swordsman3 = "SWORDSMAN_L3",
    Pikeman1 = "PIKEMAN_L1",
    Pikeman2 = "PIKEMAN_L2",
    Pikeman3 = "PIKEMAN_L3",
    Bowman1 = "BOWMAN_L1",
    Bowman2 = "BOWMAN_L2",
    Bowman3 = "BOWMAN_L3",
    Donkey = "DONKEY",
    WhiteflaggedDonkey = "WHITEFLAGGED_DONKEY",
    Ferry = "FERRY",
    CargoShip = "CARGO_SHIP",
    Brewer = "BREWER",
    RiceFarmer = "RICE_FARMER",
    Beekeeper = "BEEKEEPER",
    Distiller = "DISTILLER",
    Alchemist = "ALCHEMIST",
    MeadBrewer = "MEAD_BREWER",
    PowderMaker = "POWDER_MAKER",
    /// Builds the machines of war in their hall.
    MachineBuilder = "MACHINE_BUILDER",
    Catapult = "CATAPULT",
    Ballista = "BALLISTA",
    Cannon = "CANNON",
    Gong = "GONG",
    // of the peoples from The Settlers IV
    AgaveFarmer = "AGAVE_FARMER",
    AgaveDistiller = "AGAVE_DISTILLER",
    SunflowerFarmer = "SUNFLOWER_FARMER",
    OilPresser = "OIL_PRESSER",
    /// Strikes hard and breaks doors, but falls soon.
    AxeWarrior1 = "AXE_WARRIOR_L1",
    AxeWarrior2 = "AXE_WARRIOR_L2",
    AxeWarrior3 = "AXE_WARRIOR_L3",
    /// Whoever is hit may be unable to move for a while.
    Blowgunner1 = "BLOWGUNNER_L1",
    Blowgunner2 = "BLOWGUNNER_L2",
    Blowgunner3 = "BLOWGUNNER_L3",
    /// Hits everybody around the place, too.
    BackpackCatapultist1 = "BACKPACK_CATAPULTIST_L1",
    BackpackCatapultist2 = "BACKPACK_CATAPULTIST_L2",
    BackpackCatapultist3 = "BACKPACK_CATAPULTIST_L3",
    /// Heals soldiers of the own side.
    Medic1 = "MEDIC_L1",
    Medic2 = "MEDIC_L2",
    Medic3 = "MEDIC_L3",
    /// Takes mana for every blow, and no ammunition.
    ThorsHammer = "THORS_HAMMER",
    PowderThrower = "POWDER_THROWER",
    ArrowThrower = "ARROW_THROWER",
    StoneThrower = "STONE_THROWER",
}

/// The three arms of soldiers. The special fighters of the peoples from The
/// Settlers IV are in the place of the pikemen ([`People::soldier`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Arm {
    Swordsman,
    Pikeman,
    Bowman,
}

/// Where a soldier stands in a tower.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SoldierClass {
    Infantry,
    Bowman,
}

impl MovableKind {
    /// Lives in the economy of its land: may only walk on its player's ground
    /// and cannot be ordered about.
    pub fn needs_own_ground(self) -> bool {
        let i = self.index();
        i <= Self::Digger.index()
            || (Self::Brewer.index()..Self::Catapult.index()).contains(&i)
            || (Self::AgaveFarmer.index()..=Self::OilPresser.index()).contains(&i)
    }

    pub fn is_controllable(self) -> bool {
        !self.needs_own_ground()
    }

    /// Fetches goods from market places or harbours.
    pub fn is_trader(self) -> bool {
        matches!(self, Self::Donkey | Self::WhiteflaggedDonkey | Self::CargoShip)
    }

    pub fn is_ship(self) -> bool {
        matches!(self, Self::Ferry | Self::CargoShip)
    }

    /// Catapults, ballistas, cannons, gongs and what the peoples from The
    /// Settlers IV have.
    pub fn is_machine(self) -> bool {
        let i = self.index();
        (Self::Catapult.index()..=Self::Gong.index()).contains(&i) || i >= Self::ThorsHammer.index()
    }

    /// Its blows take mana ([`crate::numbers::Machine::mana`]), and it has no
    /// ammunition.
    pub fn takes_mana(self) -> bool {
        self == Self::ThorsHammer
    }

    /// The machine a people builds.
    pub fn machine_of(people: People) -> Self {
        match people {
            People::Roman => Self::Catapult,
            People::Egyptian => Self::Ballista,
            People::Asian => Self::Cannon,
            People::Amazon => Self::Gong,
            People::Viking => Self::ThorsHammer,
            People::Mayan => Self::PowderThrower,
            People::Trojan => Self::ArrowThrower,
            People::RomanFour => Self::StoneThrower,
        }
    }

    /// Soldiers, specialists and machines may be hit; workers and ships not.
    pub fn is_attackable(self) -> bool {
        self.is_controllable() && !self.is_ship()
    }

    /// The tool a carrier needs to take up this work.
    pub fn tool(self) -> Option<Good> {
        use MovableKind::*;
        Some(match self {
            Smith | Dockworker | Bricklayer | MachineBuilder => Good::Hammer,
            Lumberjack | Slaughterer => Good::Axe,
            Stonecutter | Miner => Good::Pick,
            Sawmiller => Good::Saw,
            Fisherman => Good::FishingRod,
            Farmer => Good::Scythe,
            Digger => Good::Blade,
            _ => return None,
        })
    }

    /// Has this in the hands only as a tool: the farmer's scythe, and the
    /// baker's shovel, which looks like a blade. It is never put down.
    pub fn works_with(self, good: Good) -> bool {
        matches!((self, good), (Self::Farmer, Good::Scythe) | (Self::Baker, Good::Blade))
    }

    pub fn arm(self) -> Option<Arm> {
        let i = self.index();
        Some(match i {
            _ if (Self::Swordsman1.index()..=Self::Swordsman3.index()).contains(&i) => Arm::Swordsman,
            _ if (Self::Pikeman1.index()..=Self::Pikeman3.index()).contains(&i) => Arm::Pikeman,
            _ if (Self::Bowman1.index()..=Self::Bowman3.index()).contains(&i) => Arm::Bowman,
            _ if self.is_special_fighter() => Arm::Pikeman,
            _ => return None,
        })
    }

    /// The fighters only peoples from The Settlers IV have.
    pub fn is_special_fighter(self) -> bool {
        (Self::AxeWarrior1.index()..=Self::Medic3.index()).contains(&self.index())
    }

    pub fn is_axe_warrior(self) -> bool {
        matches!(self, Self::AxeWarrior1 | Self::AxeWarrior2 | Self::AxeWarrior3)
    }

    pub fn is_blowgunner(self) -> bool {
        matches!(self, Self::Blowgunner1 | Self::Blowgunner2 | Self::Blowgunner3)
    }

    pub fn is_backpack_catapultist(self) -> bool {
        matches!(self, Self::BackpackCatapultist1 | Self::BackpackCatapultist2 | Self::BackpackCatapultist3)
    }

    pub fn is_medic(self) -> bool {
        matches!(self, Self::Medic1 | Self::Medic2 | Self::Medic3)
    }

    /// Soldiers who hit from afar, and nobody who is close.
    pub fn shoots(self) -> bool {
        self.arm() == Some(Arm::Bowman) || self.is_blowgunner() || self.is_backpack_catapultist()
    }

    pub fn is_soldier(self) -> bool {
        self.arm().is_some()
    }

    /// Level of a soldier, 0 to 2.
    pub fn level(self) -> u8 {
        match self.arm() {
            Some(_) if self.is_special_fighter() => ((self.index() - Self::AxeWarrior1.index()) % 3) as u8,
            Some(_) => ((self.index() - Self::Swordsman1.index()) % 3) as u8,
            None => 0,
        }
    }

    /// One of the game itself. What a people has: [`People::soldier`].
    pub fn soldier(arm: Arm, level: u8) -> Self {
        let first = match arm {
            Arm::Swordsman => Self::Swordsman1,
            Arm::Pikeman => Self::Pikeman1,
            Arm::Bowman => Self::Bowman1,
        };
        Self::ALL[first.index() + level.min(2) as usize]
    }

    /// The same kind on another level; everybody else stays what they are.
    pub fn with_level(self, level: u8) -> Self {
        match self.arm() {
            Some(_) => Self::ALL[self.index() - self.level() as usize + level.min(2) as usize],
            None => self,
        }
    }

    pub fn soldier_class(self) -> Option<SoldierClass> {
        self.arm()?;
        Some(if self.shoots() { SoldierClass::Bowman } else { SoldierClass::Infantry })
    }

    /// Time for one step, in milliseconds.
    pub fn step_time(self) -> u32 {
        // measured in the original: 7, 8, 9, 11 and (machines) 12 beats of
        // 64 ms, here in whole slices of time
        match self.arm() {
            // (those of the peoples from The Settlers IV like pikemen, or a little slower)
            Some(_) if self.is_backpack_catapultist() => 600,
            Some(Arm::Swordsman) => 450,
            Some(Arm::Pikeman) => 525,
            Some(Arm::Bowman) => 575,
            None if self == Self::Mage => 700,
            None if self.is_machine() => 775,
            None => 575,
        }
    }

    /// Full health in [`HEALTH_UNIT`]s. The soldiers of the Amazons have
    /// [`AMAZONS_LESS`].
    pub fn health(self) -> i32 {
        let level = self.level() as usize;
        let points = match self {
            _ if self.is_axe_warrior() => [121, 141, 171][level],
            _ if self.is_blowgunner() => [106, 111, 116][level],
            _ if self.is_backpack_catapultist() => [71, 86, 111][level],
            _ if self.is_medic() => [101, 121, 141][level],
            _ if self.is_soldier() => [101, 121, 151][level],
            _ if self.is_machine() => 501,
            Self::Mage => 81,
            Self::Pioneer | Self::Geologist | Self::Thief => 21,
            _ => 100,
        };
        points * HEALTH_UNIT
    }

    /// Strength of one hit, in health points.
    pub fn strength(self) -> i32 {
        let level = self.level() as usize;
        match self.arm() {
            Some(_) if self.is_axe_warrior() => [19, 26, 33][level],
            Some(_) if self.is_blowgunner() => [5, 6, 7][level],
            Some(_) if self.is_backpack_catapultist() => [10, 13, 17][level],
            Some(_) if self.is_medic() => [4, 5, 6][level],
            Some(Arm::Swordsman) => [10, 14, 20][self.level() as usize],
            Some(Arm::Pikeman) => [4, 5, 6][self.level() as usize],
            Some(Arm::Bowman) => [5, 6, 7][self.level() as usize],
            None => 0,
        }
    }

    pub fn view_distance(self) -> i32 {
        match self {
            Self::Donkey => 0,
            // Not measured. From farther away a catapult without company would hit hardly anything.
            _ if self.is_machine() => 12,
            // Measured for swordsmen and workers.
            _ => 19,
        }
    }
}

/// Health is stored in thousandths of a health point.
pub const HEALTH_UNIT: i32 = 1000;
/// So much less than others the soldiers of the Amazons have.
pub const AMAZONS_LESS: i32 = 20 * HEALTH_UNIT;

named! {
    /// Every kind of building of all peoples.
    BuildingKind:
    Stonecutter = "STONECUTTER",
    Forester = "FORESTER",
    Lumberjack = "LUMBERJACK",
    Sawmill = "SAWMILL",
    CoalMine = "COALMINE",
    IronMine = "IRONMINE",
    GoldMine = "GOLDMINE",
    GoldMelt = "GOLDMELT",
    IronMelt = "IRONMELT",
    Toolsmith = "TOOLSMITH",
    Weaponsmith = "WEAPONSMITH",
    Farm = "FARM",
    PigFarm = "PIG_FARM",
    Mill = "MILL",
    Waterworks = "WATERWORKS",
    Slaughterhouse = "SLAUGHTERHOUSE",
    Baker = "BAKER",
    Fisher = "FISHER",
    Winegrower = "WINEGROWER",
    CharcoalBurner = "CHARCOAL_BURNER",
    DonkeyFarm = "DONKEY_FARM",
    SmallResidence = "SMALL_LIVINGHOUSE",
    MediumResidence = "MEDIUM_LIVINGHOUSE",
    BigResidence = "BIG_LIVINGHOUSE",
    LookoutTower = "LOOKOUT_TOWER",
    Tower = "TOWER",
    BigTower = "BIG_TOWER",
    Castle = "CASTLE",
    Hospital = "HOSPITAL",
    Barrack = "BARRACK",
    Dockyard = "DOCKYARD",
    Harbor = "HARBOR",
    Stock = "STOCK",
    Temple = "TEMPLE",
    BigTemple = "BIG_TEMPLE",
    MarketPlace = "MARKET_PLACE",
    SulfurMine = "SULFURMINE",
    GemsMine = "GEMSMINE",
    Brewery = "BREWERY",
    RiceFarm = "RICE_FARM",
    Beekeeping = "BEEKEEPING",
    Distillery = "DISTILLERY",
    Laboratory = "LABORATORY",
    MeadBrewery = "MEAD_BREWERY",
    /// Every people builds its machine of war here.
    MachineHall = "MACHINE_HALL",
    PowderMaker = "POWDER_MAKER",
    // of the peoples from The Settlers IV
    AgaveFarm = "AGAVE_FARM",
    AgaveDistillery = "AGAVE_DISTILLERY",
    SunflowerFarm = "SUNFLOWER_FARM",
    OilPress = "OIL_PRESS",
    /// Only for the peoples of the game itself, on maps of The Settlers IV
    /// (`Options::stone_mine`): that game has granite in its mountains.
    StoneMine = "STONEMINE",
}

impl BuildingKind {
    /// Takes land when soldiers are inside.
    pub fn is_military(self) -> bool {
        matches!(self, Self::Tower | Self::BigTower | Self::Castle)
    }

    pub fn is_mine(self) -> bool {
        self.mined().is_some()
    }

    /// What a mine digs for, and the good it gives.
    pub fn mined(self) -> Option<(Resource, Good)> {
        Some(match self {
            Self::CoalMine => (Resource::Coal, Good::Coal),
            Self::IronMine => (Resource::IronOre, Good::IronOre),
            Self::GoldMine => (Resource::GoldOre, Good::GoldOre),
            Self::SulfurMine => (Resource::Brimstone, Good::Sulfur),
            Self::GemsMine => (Resource::Gemstone, Good::Gems),
            // (what is granite in The Settlers IV are gems here)
            Self::StoneMine => (Resource::Gemstone, Good::Stone),
            _ => return None,
        })
    }
}

named! {
    Landscape:
    Grass = "GRASS",
    DryGrass = "DRY_GRASS",
    Desert = "DESERT",
    Earth = "EARTH",
    Mountain = "MOUNTAIN",
    Snow = "SNOW",
    Sand = "SAND",
    /// Trodden or levelled grass.
    Flattened = "FLATTENED",
    River1 = "RIVER1",
    River2 = "RIVER2",
    River3 = "RIVER3",
    River4 = "RIVER4",
    MountainBorder = "MOUNTAINBORDER",
    MountainBorderOuter = "MOUNTAINBORDEROUTER",
    Water1 = "WATER1",
    Water2 = "WATER2",
    Water3 = "WATER3",
    Water4 = "WATER4",
    Water5 = "WATER5",
    Water6 = "WATER6",
    Water7 = "WATER7",
    Water8 = "WATER8",
    Moor = "MOOR",
    MoorBorder = "MOORBORDER",
    MoorBorderOuter = "MOORBORDEROUTER",
    FlattenedDesert = "FLATTENED_DESERT",
    SharpFlattenedDesert = "SHARP_FLATTENED_DESERT",
    Gravel = "GRAVEL",
    DesertBorder = "DESERTBORDER",
    DesertBorderOuter = "DESERTBORDEROUTER",
    SnowBorder = "SNOWBORDER",
    SnowBorderOuter = "SNOWBORDEROUTER",
    Mud = "MUD",
    MudBorder = "MUDBORDER",
    MudBorderOuter = "MUDBORDEROUTER",
    Road = "ROAD",
    DryEarth = "DRY_EARTH",
}

/// What can move over a place.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Passage {
    Land,
    Sea,
    Blocked,
}

impl Landscape {
    pub fn is_water(self) -> bool {
        (Self::Water1.index()..=Self::Water8.index()).contains(&self.index())
    }

    pub fn is_river(self) -> bool {
        (Self::River1.index()..=Self::River4.index()).contains(&self.index())
    }

    pub fn is_grass(self) -> bool {
        matches!(self, Self::Grass | Self::Flattened)
    }

    pub fn is_moor(self) -> bool {
        matches!(self, Self::Moor | Self::MoorBorder | Self::MoorBorderOuter)
    }

    /// Nobody can stand here.
    pub fn is_blocking(self) -> bool {
        self.is_water() || matches!(self, Self::Snow | Self::SnowBorder | Self::Moor | Self::MoorBorder)
    }

    pub fn passage(self) -> Passage {
        match self {
            _ if self.is_water() => Passage::Sea,
            _ if self.is_blocking() => Passage::Blocked,
            _ => Passage::Land,
        }
    }

    /// Landscapes that may lie beside this one. Changes of the ground that
    /// would break this are not made.
    pub fn neighbours(self) -> &'static [Landscape] {
        use Landscape::*;
        match self {
            Water1 => &[Water2, Water1, Sand, River1, River2, River3, River4],
            Water2 => &[Water1, Water2, Water3],
            Water3 => &[Water2, Water3, Water4],
            Water4 => &[Water3, Water4, Water5],
            Water5 => &[Water4, Water5, Water6],
            Water6 => &[Water5, Water6, Water7],
            Water7 => &[Water6, Water7, Water8],
            Water8 => &[Water7, Water8],
            Sand => &[Water1, Sand, River1, River2, River3, River4, Grass],
            River1 | River2 | River3 | River4 => &[Sand, River1, River2, River3, River4, Grass, Water1],
            Grass => &[
                Sand, Grass, River1, River2, River3, River4, Flattened, MoorBorderOuter, DryGrass, DryEarth,
                Earth, MudBorderOuter, MountainBorderOuter, DesertBorderOuter, Road,
            ],
            Road => &[Grass, Road],
            Flattened => &[Grass, Flattened],
            DryGrass => &[Grass, DryGrass, Desert],
            Earth => &[Grass, Earth],
            DryEarth => &[Grass, DryEarth],
            MountainBorderOuter => &[Grass, MountainBorderOuter, MountainBorder],
            MountainBorder => &[MountainBorderOuter, MountainBorder, Mountain, Gravel],
            Gravel => &[Mountain, Gravel],
            Mountain => &[MountainBorder, Mountain, SnowBorderOuter, Gravel],
            SnowBorderOuter => &[Mountain, SnowBorderOuter, SnowBorder],
            SnowBorder => &[SnowBorderOuter, SnowBorder, Snow],
            Snow => &[SnowBorder, Snow],
            DesertBorderOuter => &[Grass, DesertBorderOuter, DesertBorder],
            DesertBorder => &[DesertBorderOuter, DesertBorder, Desert],
            Desert => &[DesertBorder, Desert, DryGrass, SharpFlattenedDesert, FlattenedDesert],
            SharpFlattenedDesert | FlattenedDesert => &[Desert, SharpFlattenedDesert, FlattenedDesert],
            MoorBorderOuter => &[Grass, MoorBorderOuter, MoorBorder],
            MoorBorder => &[MoorBorderOuter, MoorBorder, Moor],
            Moor => &[MoorBorder, Moor],
            MudBorderOuter => &[Grass, MudBorderOuter, MudBorder],
            MudBorder => &[MudBorderOuter, MudBorder, Mud],
            Mud => &[MudBorder, Mud],
        }
    }
}

named! {
    /// What lies in the ground or swims in the water.
    Resource:
    Coal = "COAL",
    GoldOre = "GOLDORE",
    IronOre = "IRONORE",
    Fish = "FISH",
    Gemstone = "GEMSTONE",
    Brimstone = "BRIMSTONE",
    Nothing = "NOTHING",
}

/// Largest amount of a resource at one place.
pub const MAX_RESOURCE: u8 = 50;
/// Goods in one stack.
pub const STACK_SIZE: u8 = 8;

/// How urgently a building is supplied.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Priority {
    /// Gets nothing, and does not work.
    Stopped,
    #[default]
    Low,
    High,
}

/// What a movable is doing, for drawing it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Action {
    #[default]
    None,
    Walking,
    Action1,
    Action2,
    Action3,
    BendDown,
    RaiseUp,
    Homeless1,
    Homeless2,
    Homeless3,
    Homeless4,
    HomelessIdle,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn landscapes_agree_on_their_neighbours() {
        for &a in Landscape::ALL {
            for &b in a.neighbours() {
                // the one-sided pairs JSettlers has too
                if (a, b) == (Landscape::MountainBorder, Landscape::Gravel) {
                    continue;
                }
                assert!(b.neighbours().contains(&a), "{a:?} allows {b:?} but not the other way round");
            }
        }
    }

    #[test]
    fn kinds_match_the_file_readers() {
        use wusel_formats_s3::contents;
        let own = |k: &&contents::Good| k.name() != "NO_MATERIAL" && !contents::Good::GUESTS.contains(k);
        for k in contents::Good::ALL.iter().filter(own) {
            assert!(Good::from_name(k.name()).is_some(), "{}", k.name());
        }
        for k in contents::Settler::ALL {
            assert!(MovableKind::from_name(k.name()).is_some(), "{}", k.name());
        }
        for k in contents::Building::ALL {
            assert!(BuildingKind::from_name(k.name()).is_some(), "{}", k.name());
        }
        for k in contents::Landscape::ALL {
            assert!(Landscape::from_name(k.name()).is_some(), "{}", k.name());
        }
    }

    #[test]
    fn priorities_name_every_good_once() {
        for g in Good::droppable() {
            assert_eq!(Good::DEFAULT_PRIORITIES.iter().filter(|p| *p == g).count(), 1, "{g:?}");
        }
    }

    #[test]
    fn goods_on_the_ground_have_a_number() {
        for (i, g) in Good::droppable().iter().enumerate() {
            assert!(g.is_droppable() && g.slot() == i, "{g:?}");
        }
        assert_eq!(Good::ALL.iter().filter(|g| g.is_droppable()).count(), Good::DROPPABLE);
        assert!(Good::ALL.iter().all(|g| g.slot() < Good::DROPPABLE || !g.is_droppable()));
        assert_eq!((Good::GunPowder.slot(), Good::Agave.slot()), (33, 34));
    }

    #[test]
    fn everybody_has_three_arms() {
        for &people in People::ALL {
            for (arm, weapon) in [Arm::Swordsman, Arm::Pikeman, Arm::Bowman].into_iter().zip(people.weapons()) {
                assert!(weapon.is_droppable() && people.weapon(arm) == weapon);
                for level in 0..3 {
                    let soldier = people.soldier(arm, level);
                    assert_eq!((soldier.arm(), soldier.level()), (Some(arm), level), "{people:?}");
                    assert_eq!(people.own(MovableKind::soldier(arm, level)), soldier);
                    assert_eq!(soldier.with_level(2).with_level(level), soldier);
                    assert!(!soldier.needs_own_ground() && !soldier.is_machine() && soldier.strength() > 0);
                }
            }
            assert_eq!(people.is_native(), People::NATIVE.contains(&people));
            assert!(MovableKind::machine_of(people).is_machine());
        }
        assert!(MovableKind::Blowgunner2.shoots() && !MovableKind::AxeWarrior2.shoots());
        assert!(MovableKind::OilPresser.needs_own_ground() && !MovableKind::OilPresser.is_machine());
    }

    #[test]
    fn soldiers() {
        assert_eq!(MovableKind::Pikeman3.level(), 2);
        assert_eq!(MovableKind::soldier(Arm::Bowman, 1), MovableKind::Bowman2);
        assert!(MovableKind::Alchemist.needs_own_ground() && !MovableKind::Thief.needs_own_ground());
        assert!(MovableKind::CargoShip.is_controllable() && !MovableKind::CargoShip.is_attackable());
        assert!(MovableKind::Donkey.is_attackable() && MovableKind::Donkey.is_trader());
    }
}
