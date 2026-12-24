// Ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
// Copyright (c) 2015 - 2018
// The original is under the MIT License, see NOTICE.md.

//! The kinds of things the tables speak about. `name()` is JSettlers' own
//! constant name; the settler animation tables use these names.

macro_rules! named_enum {
    ($(#[$m:meta])* $t:ident { $($(#[$d:meta])* $v:ident = $n:literal,)* }) => {
        $(#[$m])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub enum $t { $($(#[$d])* $v,)* }

        impl $t {
            pub const ALL: &'static [$t] = &[$($t::$v,)*];

            pub fn name(self) -> &'static str {
                match self { $($t::$v => $n,)* }
            }

            pub fn from_name(name: &str) -> Option<Self> {
                match name { $($n => Some($t::$v),)* _ => None }
            }
        }
    };
}

named_enum! {
    /// The four peoples.
    People {
        Roman = "ROMAN",
        Egyptian = "EGYPTIAN",
        Asian = "ASIAN",
        Amazon = "AMAZON",
    }
}

impl People {
    /// First digit of the people's DAT files (Romans 10–18, Egyptians 20–27,
    /// Asians 30–37, Amazons 40–48).
    pub fn file_digit(self) -> u8 {
        self as u8 + 1
    }

    /// DAT file `digit` of this people, e.g. 3 = buildings.
    pub fn file(self, digit: u8) -> u8 {
        self.file_digit() * 10 + digit
    }
}

named_enum! {
    /// Building types.
    Building {
        Stonecutter = "STONECUTTER",
        Forester = "FORESTER",
        Lumberjack = "LUMBERJACK",
        Sawmill = "SAWMILL",
        Coalmine = "COALMINE",
        Ironmine = "IRONMINE",
        Goldmine = "GOLDMINE",
        Goldmelt = "GOLDMELT",
        Ironmelt = "IRONMELT",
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
        SmallLivinghouse = "SMALL_LIVINGHOUSE",
        MediumLivinghouse = "MEDIUM_LIVINGHOUSE",
        BigLivinghouse = "BIG_LIVINGHOUSE",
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
        Sulfurmine = "SULFURMINE",
        Gemsmine = "GEMSMINE",
        Brewery = "BREWERY",
        RiceFarm = "RICE_FARM",
        Beekeeping = "BEEKEEPING",
        Distillery = "DISTILLERY",
        Laboratory = "LABORATORY",
        MeadBrewery = "MEAD_BREWERY",
        // JSettlers does not have these.
        /// Catapults, ballistas, cannons or gongs are made here.
        MachineHall = "MACHINE_HALL",
        /// Gunpowder is made here (Asians).
        PowderMaker = "POWDER_MAKER",
        /// Not in the game: a mine for stones, as in The Settlers IV.
        Stonemine = "STONEMINE",
    }
}

named_enum! {
    /// Settler types (with animals and ships).
    Settler {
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
        SwordsmanL1 = "SWORDSMAN_L1",
        SwordsmanL2 = "SWORDSMAN_L2",
        SwordsmanL3 = "SWORDSMAN_L3",
        PikemanL1 = "PIKEMAN_L1",
        PikemanL2 = "PIKEMAN_L2",
        PikemanL3 = "PIKEMAN_L3",
        BowmanL1 = "BOWMAN_L1",
        BowmanL2 = "BOWMAN_L2",
        BowmanL3 = "BOWMAN_L3",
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
        // JSettlers does not have these.
        PowderMaker = "POWDER_MAKER",
        MachineBuilder = "MACHINE_BUILDER",
        /// The Romans' machine of war.
        Catapult = "CATAPULT",
        /// The Egyptians'.
        Ballista = "BALLISTA",
        /// The Asians'.
        Cannon = "CANNON",
        /// The Amazons'.
        Gong = "GONG",
    }
}

impl Settler {
    /// Catapults, ballistas, cannons and gongs.
    pub fn is_machine(self) -> bool {
        matches!(self, Settler::Catapult | Settler::Ballista | Settler::Cannon | Settler::Gong)
    }
}

named_enum! {
    /// What a settler is doing.
    Action {
        NoAction = "NO_ACTION",
        Walking = "WALKING",
        Action1 = "ACTION1",
        Action2 = "ACTION2",
        Action3 = "ACTION3",
        BendDown = "BEND_DOWN",
        RaiseUp = "RAISE_UP",
        Homeless1 = "HOMELESS1",
        Homeless2 = "HOMELESS2",
        Homeless3 = "HOMELESS3",
        Homeless4 = "HOMELESS4",
        HomelessIdle = "HOMELESS_IDLE",
    }
}

named_enum! {
    /// Directions on the hexagonal grid, clockwise.
    Direction {
        NorthEast = "NORTH_EAST",
        East = "EAST",
        SouthEast = "SOUTH_EAST",
        SouthWest = "SOUTH_WEST",
        West = "WEST",
        NorthWest = "NORTH_WEST",
    }
}

named_enum! {
    /// Goods; most of the ones after `GunPowder` are only carried, never stacked. The last ones
    /// are [`Good::GUESTS`].
    Good {
        Axe = "AXE",
        Bow = "BOW",
        Blade = "BLADE",
        Bread = "BREAD",
        Coal = "COAL",
        Crop = "CROP",
        Fish = "FISH",
        Fishingrod = "FISHINGROD",
        Flour = "FLOUR",
        Gold = "GOLD",
        Goldore = "GOLDORE",
        Hammer = "HAMMER",
        Iron = "IRON",
        Ironore = "IRONORE",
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
        NoMaterial = "NO_MATERIAL",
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
        /// The weapon of the Egyptians' fighter in the economy of Settlers IV.
        Sling = "SLING",
        /// The Asians' one.
        FireLance = "FIRE_LANCE",
        /// The Amazons' one.
        Net = "NET",
        /// The Romans' one.
        Standard = "STANDARD",
        /// What the Amazons shoot there.
        FirePots = "FIRE_POTS",
        /// What the Romans make their wine of there.
        Grapes = "GRAPES",
    }
}

named_enum! {
    /// Landscape types.
    Landscape {
        Grass = "GRASS",
        DryGrass = "DRY_GRASS",
        Desert = "DESERT",
        Earth = "EARTH",
        Mountain = "MOUNTAIN",
        Snow = "SNOW",
        Sand = "SAND",
        Flattened = "FLATTENED",
        River1 = "RIVER1",
        River2 = "RIVER2",
        River3 = "RIVER3",
        River4 = "RIVER4",
        Mountainborder = "MOUNTAINBORDER",
        Mountainborderouter = "MOUNTAINBORDEROUTER",
        Water1 = "WATER1",
        Water2 = "WATER2",
        Water3 = "WATER3",
        Water4 = "WATER4",
        Water5 = "WATER5",
        Water6 = "WATER6",
        Water7 = "WATER7",
        Water8 = "WATER8",
        Moor = "MOOR",
        Moorborder = "MOORBORDER",
        Moorborderouter = "MOORBORDEROUTER",
        FlattenedDesert = "FLATTENED_DESERT",
        SharpFlattenedDesert = "SHARP_FLATTENED_DESERT",
        Gravel = "GRAVEL",
        Desertborder = "DESERTBORDER",
        Desertborderouter = "DESERTBORDEROUTER",
        Snowborder = "SNOWBORDER",
        Snowborderouter = "SNOWBORDEROUTER",
        Mud = "MUD",
        Mudborder = "MUDBORDER",
        Mudborderouter = "MUDBORDEROUTER",
        Road = "ROAD",
        DryEarth = "DRY_EARTH",
    }
}
