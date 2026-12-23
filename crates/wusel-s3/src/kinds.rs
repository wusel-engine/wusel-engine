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
    /// The four peoples.
    People:
    Roman = "ROMAN",
    Egyptian = "EGYPTIAN",
    Asian = "ASIAN",
    Amazon = "AMAZON",
}

named! {
    /// Everything a settler can carry. The first [`Good::DROPPABLE`] kinds can
    /// lie on the ground; the rest are only pictures in a settler's hand.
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
}

impl Good {
    /// Number of kinds that can lie on the ground.
    pub const DROPPABLE: usize = 34;

    pub fn droppable() -> &'static [Good] {
        &Self::ALL[..Self::DROPPABLE]
    }

    pub fn is_droppable(self) -> bool {
        self.index() < Self::DROPPABLE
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
        ]
    };

    pub const TOOLS: [Good; 7] =
        [Good::Hammer, Good::Blade, Good::Pick, Good::Axe, Good::Saw, Good::Scythe, Good::FishingRod];
    pub const WEAPONS: [Good; 3] = [Good::Sword, Good::Spear, Good::Bow];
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
}

/// The three arms of soldiers.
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
        i <= Self::Digger.index() || (Self::Brewer.index()..Self::Catapult.index()).contains(&i)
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

    /// Catapults, ballistas, cannons and gongs.
    pub fn is_machine(self) -> bool {
        self.index() >= Self::Catapult.index()
    }

    /// The machine a people builds.
    pub fn machine_of(people: People) -> Self {
        match people {
            People::Roman => Self::Catapult,
            People::Egyptian => Self::Ballista,
            People::Asian => Self::Cannon,
            People::Amazon => Self::Gong,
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
            _ => return None,
        })
    }

    pub fn is_soldier(self) -> bool {
        self.arm().is_some()
    }

    /// Level of a soldier, 0 to 2.
    pub fn level(self) -> u8 {
        match self.arm() {
            Some(_) => ((self.index() - Self::Swordsman1.index()) % 3) as u8,
            None => 0,
        }
    }

    pub fn soldier(arm: Arm, level: u8) -> Self {
        let first = match arm {
            Arm::Swordsman => Self::Swordsman1,
            Arm::Pikeman => Self::Pikeman1,
            Arm::Bowman => Self::Bowman1,
        };
        Self::ALL[first.index() + level.min(2) as usize]
    }

    pub fn soldier_class(self) -> Option<SoldierClass> {
        Some(match self.arm()? {
            Arm::Bowman => SoldierClass::Bowman,
            _ => SoldierClass::Infantry,
        })
    }

    /// Time for one step, in milliseconds.
    pub fn step_time(self) -> u32 {
        // measured in the original: 7, 8, 9 and 11 beats of 64 ms, here in
        // whole slices of time
        match self.arm() {
            Some(Arm::Swordsman) => 450,
            Some(Arm::Pikeman) => 525,
            Some(Arm::Bowman) => 575,
            None if self == Self::Mage || self.is_machine() => 700,
            None => 575,
        }
    }

    /// Full health in [`HEALTH_UNIT`]s. The soldiers of the Amazons have
    /// [`AMAZONS_LESS`].
    pub fn health(self) -> i32 {
        let points = match self {
            _ if self.is_soldier() => [101, 121, 151][self.level() as usize],
            _ if self.is_machine() => 501,
            Self::Mage => 81,
            Self::Pioneer | Self::Geologist | Self::Thief => 21,
            _ => 100,
        };
        points * HEALTH_UNIT
    }

    /// Strength of one hit, in health points.
    pub fn strength(self) -> i32 {
        match self.arm() {
            Some(Arm::Swordsman) => [10, 14, 20][self.level() as usize],
            Some(Arm::Pikeman) => [4, 5, 6][self.level() as usize],
            Some(Arm::Bowman) => [5, 6, 7][self.level() as usize],
            None => 0,
        }
    }

    pub fn view_distance(self) -> i32 {
        match self {
            Self::Donkey => 0,
            Self::Thief => 14,
            _ if self.is_machine() => 12,
            _ => 8,
        }
    }
}

/// Health is stored in thousandths of a health point.
pub const HEALTH_UNIT: i32 = 1000;
/// So much less than others the soldiers of the Amazons have.
pub const AMAZONS_LESS: i32 = 20 * HEALTH_UNIT;

named! {
    /// Every kind of building of the four peoples.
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
        for k in contents::Good::ALL.iter().filter(|k| k.name() != "NO_MATERIAL") {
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
    fn soldiers() {
        assert_eq!(MovableKind::Pikeman3.level(), 2);
        assert_eq!(MovableKind::soldier(Arm::Bowman, 1), MovableKind::Bowman2);
        assert!(MovableKind::Alchemist.needs_own_ground() && !MovableKind::Thief.needs_own_ground());
        assert!(MovableKind::CargoShip.is_controllable() && !MovableKind::CargoShip.is_attackable());
        assert!(MovableKind::Donkey.is_attackable() && MovableKind::Donkey.is_trader());
    }
}
