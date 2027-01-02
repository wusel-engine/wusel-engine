// SPDX-License-Identifier: GPL-3.0-or-later

//! What there is in the worlds of all games, in words that belong to none of them. A game says what is
//! to be seen in these words, and a set of models ([`crate::set::Set`]) says how it looks.
//!
//! Nobody has a model for everything. So each word may name another one that stands in for it, and each
//! people some others that look most like it.

macro_rules! terms {
    ($(#[$about:meta])* $all:ident { $($(#[$one_about:meta])* $one:ident $name:literal $(=> $like:ident)?),* $(,)? }) => {
        $(#[$about])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub enum $all { $($(#[$one_about])* $one),* }

        impl $all {
            pub const ALL: &'static [$all] = &[$($all::$one),*];

            /// Its name in lists of files and in settings.
            pub fn name(self) -> &'static str {
                match self { $($all::$one => $name),* }
            }

            pub fn named(name: &str) -> Option<$all> {
                $all::ALL.iter().copied().find(|one| one.name().eq_ignore_ascii_case(name))
            }

            /// What stands in for it where there is no model of it.
            pub fn like(self) -> Option<$all> {
                match self {
                    $($($all::$one => Some($all::$like),)?)*
                    #[allow(unreachable_patterns)]
                    _ => None,
                }
            }

            /// It, what stands in for it, what stands in for that …
            pub fn chain(self) -> impl Iterator<Item = $all> {
                std::iter::successors(Some(self), |one| one.like())
            }
        }
    };
}

terms! {
    /// Somebody's people, by how they and their houses look.
    Folk {
        Roman "roman",
        Viking "viking",
        /// Nubians in II
        African "african",
        Japanese "japanese",
        /// Asians in III
        Chinese "chinese",
        Egyptian "egyptian",
        Amazon "amazon",
        Mayan "mayan",
        Trojan "trojan",
        /// The Dark Tribe
        Dark "dark",
        Barbarian "barbarian",
        Atlantean "atlantean",
        Frisian "frisian",
        Scot "scot",
        Bavarian "bavarian",
    }
}

terms! {
    /// A house.
    House {
        Headquarters "headquarters",
        /// The seat of each player in I
        KnightsCastle "knights-castle" => Castle,
        /// What Romans sleep in who have just been washed ashore in II
        Tent "tent" => Headquarters,
        // For soldiers, from small to large
        Barracks "barracks",
        Guardhouse "guardhouse",
        Watchtower "watchtower",
        Fortress "fortress",
        /// Where soldiers are trained in III and IV
        Training "training" => Fortress,
        /// The largest one for soldiers in III and IV
        Castle "castle" => Headquarters,
        LookoutTower "lookout-tower",
        Catapult "catapult",
        GraniteMine "granite-mine",
        CoalMine "coal-mine",
        IronMine "iron-mine",
        GoldMine "gold-mine",
        SulfurMine "sulfur-mine" => CoalMine,
        GemMine "gem-mine" => GoldMine,
        Woodcutter "woodcutter",
        Forester "forester",
        Quarry "quarry",
        Fishery "fishery",
        Hunter "hunter",
        Well "well",
        Sawmill "sawmill",
        Farm "farm",
        Mill "mill",
        Bakery "bakery",
        Brewery "brewery",
        PigFarm "pig-farm",
        Slaughterhouse "slaughterhouse",
        DonkeyBreeding "donkey-breeding",
        IronSmelter "iron-smelter",
        /// Coins in II, bars of gold in III and IV
        Mint "mint",
        Metalworks "metalworks",
        Armory "armory",
        Storehouse "storehouse",
        Shipyard "shipyard",
        Harbor "harbor",
        // Only in some of the games
        Charburner "charburner" => IronSmelter,
        Vineyard "vineyard" => Farm,
        Winery "winery" => Brewery,
        Skinner "skinner" => Hunter,
        Tannery "tannery" => Slaughterhouse,
        LeatherWorks "leather-works" => Armory,
        SmallTemple "small-temple" => Mint,
        LargeTemple "large-temple" => Storehouse,
        SmallResidence "small-residence" => Storehouse,
        Residence "residence" => Storehouse,
        LargeResidence "large-residence" => Storehouse,
        Healer "healer" => Bakery,
        AmmoMaker "ammo-maker" => IronSmelter,
        VehicleHall "vehicle-hall" => Shipyard,
        Market "market" => Storehouse,
        Landing "landing" => Harbor,
        Laboratory "laboratory" => Brewery,
        Beekeeper "beekeeper" => Forester,
        Meadery "meadery" => Brewery,
        AgaveFarm "agave-farm" => Vineyard,
        Distillery "distillery" => Brewery,
        /// Its fields lie under water (only in III)
        RiceFarm "rice-farm" => Farm,
        SunflowerFarm "sunflower-farm" => Vineyard,
        OilPress "oil-press" => Mill,
        MushroomFarm "mushroom-farm" => Forester,
        DarkTemple "dark-temple" => LargeTemple,
        ManakopterHall "manakopter-hall" => VehicleHall,
        /// Piles of goods under the sky
        Stockyard "stockyard" => Storehouse,
        // Monuments, which are only there to be looked at
        Statue "statue",
        Obelisk "obelisk" => Statue,
        Fountain "fountain" => Statue,
        Shrine "shrine" => Statue,
        // Only with the rules of Widelands: where water or land is crossed, and for soldiers
        FerryYard "ferry-yard" => Shipyard,
        ScoutHouse "scout-house" => LookoutTower,
        Sentry "sentry" => LookoutTower,
        Outpost "outpost" => Guardhouse,
        Barrier "barrier" => Watchtower,
        HighTower "high-tower" => Watchtower,
        Citadel "citadel" => Fortress,
        /// Where somebody becomes a soldier (in II that is the smallest house with soldiers, [`House::Barracks`])
        RecruitHall "recruit-hall" => Training,
        /// Carves marble
        Stonemason "stonemason" => Quarry,
        ClayPit "clay-pit" => Quarry,
        Diker "diker" => Quarry,
        DeepMine "deep-mine" => CoalMine,
        LianaCutter "liana-cutter" => Woodcutter,
        RareTreeCutter "rare-tree-cutter" => Woodcutter,
        Collector "collector" => Woodcutter,
        RareTrees "rare-trees" => Forester,
        GardeningCentre "gardening-centre" => Forester,
        BerryFarm "berry-farm" => Forester,
        ReedYard "reed-yard" => Forester,
        // What grows and lives
        /// Blackroots, cassava, maize: what is no corn
        SecondCrop "second-crop" => Farm,
        /// Cocoa
        DrinkFarm "drink-farm" => Farm,
        SheepFarm "sheep-farm" => PigFarm,
        SpiderFarm "spider-farm" => PigFarm,
        Gamekeeper "gamekeeper" => Hunter,
        FishBreeder "fish-breeder" => Fishery,
        SecondBakery "second-bakery" => Bakery,
        Cook "cook" => Bakery,
        Smokery "smokery" => Slaughterhouse,
        Inn "inn" => Slaughterhouse,
        Tavern "tavern" => Slaughterhouse,
        BigInn "big-inn" => Slaughterhouse,
        CoalBurner "coal-burner" => Charburner,
        LimeKiln "lime-kiln" => Mint,
        GoldSmelter "gold-smelter" => Mint,
        RecyclingCentre "recycling-centre" => Metalworks,
        /// Of wood, stone and gold
        StoneWorkshop "stone-workshop" => Metalworks,
        WarMill "war-mill" => Armory,
        ArmorSmithy "armor-smithy" => Armory,
        GoldSpinner "gold-spinner" => Hunter,
        WeavingMill "weaving-mill" => Sawmill,
        SewingRoom "sewing-room" => Sawmill,
        Tailor "tailor" => Sawmill,
    }
}

terms! {
    /// What somebody does for a living, by the clothes.
    Trade {
        Carrier "carrier",
        Helper "helper" => Carrier,
        Builder "builder",
        /// Makes the ground of a building site even
        Digger "digger" => Builder,
        Woodcutter "woodcutter",
        Forester "forester",
        Stonemason "stonemason",
        Fisher "fisher",
        Hunter "hunter",
        Carpenter "carpenter",
        Farmer "farmer",
        Miller "miller",
        Baker "baker",
        Brewer "brewer",
        Butcher "butcher",
        PigBreeder "pig-breeder",
        DonkeyBreeder "donkey-breeder",
        Miner "miner",
        IronFounder "iron-founder",
        Minter "minter",
        Metalworker "metalworker",
        Armorer "armorer",
        Shipwright "shipwright",
        Geologist "geologist",
        Scout "scout",
        // Soldiers of II by rank; those with a sword of III and IV have the first ones
        Private "private",
        PrivateFirstClass "private-first-class" => Private,
        Sergeant "sergeant" => PrivateFirstClass,
        Officer "officer" => Sergeant,
        General "general" => Officer,
        // Only in some of the games
        CharBurner "char-burner" => IronFounder,
        Winegrower "winegrower" => Farmer,
        Vintner "vintner" => Brewer,
        TempleServant "temple-servant" => Helper,
        Skinner "skinner" => Hunter,
        Tanner "tanner" => Butcher,
        LeatherWorker "leather-worker" => Armorer,
        Healer "healer" => Baker,
        AmmoMaker "ammo-maker" => IronFounder,
        VehicleMaker "vehicle-maker" => Shipwright,
        Beekeeper "beekeeper" => Farmer,
        Gardener "gardener" => Forester,
        Pioneer "pioneer" => Digger,
        Thief "thief" => Scout,
        Saboteur "saboteur" => Helper,
        Priest "priest" => TempleServant,
        /// (a soldier with a bow, no hunter)
        Bowman "bowman" => Private,
        /// With a lance, a sling, an axe, a blowpipe: whatever is special for a people
        Warrior "warrior" => Private,
        SquadLeader "squad-leader" => General,
        Shaman "shaman" => Priest,
        Slave "slave" => Carrier,
        MushroomFarmer "mushroom-farmer" => Gardener,
        Medic "medic" => Healer,
        Blowgunner "blowgunner" => Bowman,
        Catapultist "catapultist" => Bowman,
        Landscaper "landscaper" => Gardener,
        Angel "angel" => TempleServant,
    }
}

terms! {
    /// Something that is carried, be it a ware or a tool.
    Ware {
        Wood "wood",
        Boards "boards",
        Stones "stones",
        Fish "fish",
        Meat "meat",
        Bread "bread",
        Grain "grain",
        Flour "flour",
        Water "water",
        EmptyBucket "empty-bucket" => Water,
        Beer "beer",
        Pig "pig",
        /// A dead one from the woods
        Game "game" => Meat,
        Coal "coal",
        IronOre "iron-ore",
        Iron "iron",
        Gold "gold",
        /// Bars of it
        GoldBar "gold-bar" => Gold,
        Coins "coins",
        Boat "boat",
        Sword "sword",
        Shield "shield",
        Axe "axe",
        Saw "saw",
        PickAxe "pick-axe",
        Hammer "hammer",
        Shovel "shovel",
        Crucible "crucible",
        Tongs "tongs",
        RodAndLine "rod-and-line",
        Scythe "scythe",
        Cleaver "cleaver",
        RollingPin "rolling-pin",
        Bow "bow",
        // Only in some of the games
        Sulfur "sulfur" => Coal,
        Gems "gems" => Gold,
        Grapes "grapes" => Grain,
        Wine "wine" => Beer,
        Skins "skins" => Flour,
        Leather "leather" => Boards,
        Armor "armor" => Shield,
        Honey "honey" => Beer,
        Mead "mead" => Beer,
        Agave "agave" => Grain,
        Tequila "tequila" => Beer,
        Sunflowers "sunflowers" => Grain,
        Oil "oil" => Beer,
        Gunpowder "gunpowder" => Coal,
        Ammo "ammo" => Stones,
        Sheep "sheep" => Pig,
        Goose "goose" => Meat,
        Rice "rice" => Grain,
        Lance "lance" => Bow,
        Clay "clay" => Stones,
        Goat "goat" => Sheep,
        Blowgun "blowgun" => Lance,
        /// For soldiers, where [`Ware::Bow`] is what hunters have
        Longbow "longbow" => Bow,
        BattleAxe "battle-axe" => Axe,
        BackpackCatapult "backpack-catapult" => Ammo,
        ExplosiveArrow "explosive-arrow" => Ammo,
        // On a ship
        Cargo "cargo",
        Expedition "expedition" => Cargo,
        // Of The Settlers III
        /// Metal that an alchemist has made, and what he makes it of
        Metals "metals" => Iron,
        Chemicals "chemicals" => Sulfur,
        Liquor "liquor" => Tequila,
        // What its machines shoot
        FirePots "fire-pots" => Ammo,
        CannonBalls "cannon-balls" => Ammo,
        Bolts "bolts" => Ammo,
        // Of Widelands: from here to the end (see [`Ware::of_widelands`]), by the names it has for them
        Ax "ax" => Axe, AxBronze "ax-bronze" => Axe, AxSharp "ax-sharp" => Axe, Machete "machete" => Axe, AxBattle "ax-battle" => BattleAxe,
        AxBroad "ax-broad" => BattleAxe, AxWarriors "ax-warriors" => BattleAxe, SwordLong "sword-long" => Sword, SwordBroad "sword-broad" => Sword,
        SwordDouble "sword-double" => Sword, Spear "spear" => Lance, SpearAdvanced "spear-advanced" => Lance, SpearHardened "spear-hardened" => Lance,
        SpearHeavy "spear-heavy" => Lance, SpearStoneTipped "spear-stone-tipped" => Lance, SpearWar "spear-war" => Lance,
        SpearWooden "spear-wooden" => Lance, TridentLight "trident-light" => Lance, TridentLong "trident-long" => Lance,
        TridentSteel "trident-steel" => Lance, TridentDouble "trident-double" => Lance, TridentHeavyDouble "trident-heavy-double" => Lance,
        HookPole "hook-pole" => RodAndLine, Chisel "chisel" => Hammer, Needles "needles" => Hammer, MilkingTongs "milking-tongs" => Tongs,
        Firestones "firestones" => Tongs, StoneBowl "stone-bowl" => Crucible, ArmorChain "armor-chain" => Armor, ArmorGilded "armor-gilded" => Armor,
        ArmorHelmet "armor-helmet" => Armor, Helmet "helmet" => Armor, HelmetGolden "helmet-golden" => Armor, HelmetMask "helmet-mask" => Armor,
        HelmetWarhelm "helmet-warhelm" => Armor, ArmorWooden "armor-wooden" => Shield, HelmetWooden "helmet-wooden" => Shield,
        ShieldAdvanced "shield-advanced" => Shield, FurGarment "fur-garment" => Leather, FurGarmentStudded "fur-garment-studded" => Leather,
        FurGarmentGolden "fur-garment-golden" => Leather, Tunic "tunic" => Leather, VestPadded "vest-padded" => Leather,
        ProtectorPadded "protector-padded" => Leather, Tabard "tabard" => Leather, TabardGolden "tabard-golden" => Leather,
        WarriorsCoat "warriors-coat" => Leather, BootsSturdy "boots-sturdy" => Leather, BootsSwift "boots-swift" => Leather,
        BootsHero "boots-hero" => Leather, FurGarmentOld "fur-garment-old" => Skins, Cloth "cloth" => Skins, Spidercloth "spidercloth" => Skins,
        SpiderSilk "spider-silk" => Skins, Wool "wool" => Skins, Liana "liana" => Skins, Rope "rope" => Skins, Balsa "balsa" => Wood,
        Ironwood "ironwood" => Wood, Rubber "rubber" => Wood, BeerStrong "beer-strong" => Beer, Chocolate "chocolate" => Beer,
        Basket "basket" => Grain, Blackroot "blackroot" => Grain, Cassavaroot "cassavaroot" => Grain, CocoaBeans "cocoa-beans" => Grain,
        Fruit "fruit" => Grain, Reed "reed" => Grain, BlackrootFlour "blackroot-flour" => Flour, Grout "grout" => Flour, Quartz "quartz" => Flour,
        Brick "brick" => Clay, ClayLump "clay-lump" => Clay, Marble "marble" => Stones, MarbleColumn "marble-column" => Stones,
        Diamond "diamond" => Gems, GoldDust "gold-dust" => Gold, GoldThread "gold-thread" => Gold, HoneyBread "honey-bread" => Bread,
        Ration "ration" => Bread, Snack "snack" => Bread, Meal "meal" => Meat, SmokedFish "smoked-fish" => Fish, ScrapIron "scrap-iron" => IronOre,
        ScrapMetalMixed "scrap-metal-mixed" => IronOre,
    }
}

terms! {
    /// Something in the air that belongs to nobody's movement.
    Puff {
        /// Dust where a house falls in
        Collapse "collapse",
        /// Of a house that burns: its flames, and what rises from them
        Flames "flames",
        Reek "reek",
        ShipWake "ship-wake",
        BoatWake "boat-wake",
        /// Out of the charburner's pile
        Smoulder "smoulder",
        /// A stone of a catapult in the air, and where it hits
        Shot "shot",
        Hit "hit",
        // What is wrong with a house, above its roof
        Asleep "asleep",
        Stopped "stopped",
        NoSoldiers "no-soldiers",
        NoCoins "no-coins",
        NoSoldiersNoCoins "no-soldiers-no-coins",
        // Only in some of the games
        /// Something falls into the water
        Splash "splash",
        /// Something bursts in fire
        Burst "burst",
        Lightning "lightning",
        /// Dark magic in the air
        Bolt "bolt",
        /// Slime in the air, and what it does where it arrives
        Slime "slime",
        Slimy "slimy",
        /// Of mushrooms, on their way
        Spores "spores",
        // Of any colour: sparks that rise and go out, and a cloud that comes once and is gone
        Glitter "glitter",
        Mist "mist",
    }
}

terms! {
    /// An animal that belongs to nobody.
    Beast {
        Rabbit "rabbit",
        Fox "fox" => Rabbit,
        Deer "deer",
        Stag "stag" => Deer,
        Elk "elk" => Stag,
        Sheep "sheep" => Deer,
        Bear "bear" => Elk,
        Duck "duck",
        Boar "boar" => Bear,
        Wolf "wolf" => Fox,
        Jaguar "jaguar" => Fox,
        Bull "bull" => Elk,
        Chicken "chicken" => Duck,
        Bug "bug" => Rabbit,
        // In the air
        Butterfly "butterfly",
        Bird "bird",
        Gull "gull" => Bird,
        // In the water
        Fish "fish",
        Dolphin "dolphin" => Fish,
        Shark "shark" => Dolphin,
        Monster "monster" => Dolphin,
        // At home with people; some of them have a cloth on the back and carry what lies there
        Pig "pig" => Boar,
        Horse "horse" => Bull,
        Ox "ox" => Bull,
        Reindeer "reindeer" => Stag,
        Tapir "tapir" => Boar,
    }
}

impl Ware {
    /// Is it something that only people with the rules of Widelands have? There are many of them, so they are only
    /// loaded for those.
    pub fn of_widelands(self) -> bool {
        self >= Ware::Ax
    }
}

impl Beast {
    /// Those that carry wares on the back.
    pub fn packs(self) -> bool {
        matches!(self, Beast::Horse | Beast::Ox | Beast::Reindeer | Beast::Tapir)
    }
}

impl House {
    /// Who works there.
    pub fn trade(self) -> Option<Trade> {
        Some(match self {
            House::Woodcutter => Trade::Woodcutter,
            House::Quarry => Trade::Stonemason,
            House::Forester => Trade::Forester,
            House::Fishery => Trade::Fisher,
            House::Hunter => Trade::Hunter,
            House::Well | House::Catapult => Trade::Helper,
            House::Sawmill => Trade::Carpenter,
            House::Mill => Trade::Miller,
            House::Bakery => Trade::Baker,
            House::Brewery => Trade::Brewer,
            House::Slaughterhouse => Trade::Butcher,
            House::PigFarm => Trade::PigBreeder,
            House::DonkeyBreeding => Trade::DonkeyBreeder,
            House::Farm | House::RiceFarm => Trade::Farmer,
            House::IronSmelter => Trade::IronFounder,
            House::Mint => Trade::Minter,
            House::Metalworks => Trade::Metalworker,
            House::Armory => Trade::Armorer,
            House::Shipyard => Trade::Shipwright,
            House::IronMine | House::GoldMine | House::CoalMine | House::GraniteMine | House::SulfurMine | House::GemMine => Trade::Miner,
            House::LookoutTower => Trade::Scout,
            House::Charburner => Trade::CharBurner,
            House::Vineyard => Trade::Winegrower,
            House::Winery => Trade::Vintner,
            House::Skinner => Trade::Skinner,
            House::Tannery => Trade::Tanner,
            House::LeatherWorks => Trade::LeatherWorker,
            _ => return None,
        })
    }
}

/// What somebody does. (Animals and ships only do some of it.)
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Doing {
    Stand,
    Walk,
    /// Passes the time while waiting: some ways to do it, any number
    Idle(u8),
    Pickup,
    PutDown,
    // At work outside
    Chop,
    Quarry,
    Plant,
    Sow,
    Harvest,
    Fish,
    Shoot,
    /// Takes home what was shot
    Gut,
    /// A geologist with the hammer
    Prospect,
    /// And who has found something, or nothing
    Cheer,
    Shrug,
    Level,
    Build,
    BuildShip,
    /// At work at the own house: goes about there
    Craft,
    // On the water
    Float,
    Row,
    // With arms
    Attack,
    Parry,
    Struck,
    Die,
}

impl Doing {
    /// Is it done over and over? All else begins somewhere and ends elsewhere.
    pub fn round(self) -> bool {
        matches!(self, Doing::Stand | Doing::Walk | Doing::Float | Doing::Row)
    }

    /// What is done instead by those who have no movement for it.
    pub fn like(self) -> Option<Doing> {
        Some(match self {
            Doing::Stand => return None,
            Doing::Row => Doing::Walk,
            Doing::Quarry | Doing::Prospect | Doing::Build => Doing::Chop,
            Doing::BuildShip => Doing::Build,
            Doing::Plant | Doing::Level => Doing::Prospect,
            Doing::Sow => Doing::Plant,
            Doing::Harvest => Doing::Sow,
            Doing::Parry => Doing::Attack,
            _ => Doing::Stand,
        })
    }

    pub fn chain(self) -> impl Iterator<Item = Doing> {
        std::iter::successors(Some(self), |one| one.like())
    }
}

terms! {
    /// What people build to drive, to shoot and to fly with, each in one people's own way.
    Machine {
        Catapult "catapult",
        /// Throws hammers
        HammerMachine "hammer-machine",
        /// Its arm swings a stone on a rope
        StoneMachine "stone-machine",
        Ballista "ballista",
        /// Carts are pulled by a donkey of their own, which isn't part of them
        RomanCart "roman-cart",
        VikingCart "viking-cart",
        MayanCart "mayan-cart",
        TrojanCart "trojan-cart",
        /// Somebody in the air below a screw
        Manakopter "manakopter",
        /// The one of the Asians in III
        Cannon "cannon",
        /// Its sound is what hurts: that of the Amazons in III
        Gong "gong",
    }
}

/// Somebody or something with bones.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Who {
    Person(Folk, Trade),
    Beast(Beast),
    /// Carries wares behind a carrier
    Donkey,
    /// What carriers on the water sit in
    Boat,
    Ship(Folk),
    Machine(Machine),
}

impl Who {
    /// Everybody who may stand in for them, the best first.
    pub fn chain(self) -> Vec<Who> {
        match self {
            // Who does what counts more than from where: that is what a player looks for
            Who::Person(folk, trade) => trade.chain().flat_map(|t| folk.near().map(move |f| Who::Person(f, t))).collect(),
            Who::Beast(beast) => beast.chain().map(Who::Beast).collect(),
            Who::Ship(folk) => folk.near().map(Who::Ship).collect(),
            Who::Donkey | Who::Boat | Who::Machine(_) => vec![self],
        }
    }
}

impl Folk {
    /// It, and who looks most like it, the best first; all others come after those.
    pub fn near(self) -> impl Iterator<Item = Folk> {
        use Folk::*;
        let near: &[Folk] = match self {
            Roman => &[Trojan, Atlantean],
            Viking => &[Frisian, Barbarian, Scot, Bavarian, Roman, Chinese],
            African => &[Egyptian, Mayan, Amazon],
            Japanese => &[Chinese],
            Chinese => &[Japanese],
            Egyptian => &[African, Trojan],
            Amazon => &[Mayan, African],
            Mayan => &[Amazon, African, Egyptian],
            Trojan => &[Atlantean, Roman, Chinese],
            // Nobody else is like them: as sober as it gets until they have models of their own
            Dark => &[Roman],
            Barbarian => &[Viking, Scot, Bavarian, Frisian, Roman],
            Atlantean => &[Trojan, Roman, Egyptian],
            Frisian => &[Viking, Bavarian, Roman],
            Scot => &[Barbarian, Viking, Roman],
            Bavarian => &[Frisian, Viking, Roman],
        };
        let rest = Folk::ALL.iter().filter(move |f| **f != self && !near.contains(f));
        [self].into_iter().chain(near.iter().copied()).chain(rest.copied())
    }
}

/// Who shows each people of a match, given those that there are models of: `chosen` by the player, or
/// whoever looks most like it. `apart`: two peoples only look alike if there are not enough.
pub fn casting(match_has: &[Folk], there: &[Folk], chosen: &[(Folk, Folk)], apart: bool) -> Vec<(Folk, Folk)> {
    let mut cast: Vec<(Folk, Folk)> = Vec::new();
    let picked = |folk| chosen.iter().find(|(f, by)| *f == folk && there.contains(by)).map(|(_, by)| *by);
    let mut rest: Vec<Folk> = Vec::new();
    for folk in match_has {
        if cast.iter().any(|(f, _)| f == folk) || rest.contains(folk) {
            continue;
        }
        // Whom the player chose, and who is there as such, comes before all who need somebody
        match picked(*folk).or(there.contains(folk).then_some(*folk)) {
            Some(by) => cast.push((*folk, by)),
            None => rest.push(*folk),
        }
    }
    // Whose best likeness nobody has comes first: Mayans are the Africans, also beside Vikings who need somebody
    let best = |folk: &Folk| folk.near().find(|by| there.contains(by));
    rest.sort_by_key(|folk| cast.iter().any(|(_, taken)| Some(*taken) == best(folk)));
    for folk in rest {
        let able = || folk.near().filter(|by| there.contains(by));
        let free = able().find(|by| !cast.iter().any(|(_, taken)| taken == by));
        if let Some(by) = free.filter(|_| apart).or_else(|| able().next()) {
            cast.push((folk, by));
        }
    }
    cast
}

#[cfg(test)]
mod tests {
    use super::*;

    const TENTH: [Folk; 3] = [Folk::Roman, Folk::African, Folk::Chinese];

    /// Who shows somebody, with the peoples of the 10th Anniversary.
    fn by(folk: Folk) -> Folk {
        casting(&[folk], &TENTH, &[], false)[0].1
    }

    #[test]
    fn names_are_unique_and_every_chain_ends() {
        macro_rules! check {
            ($($all:ident)*) => {$({
                for one in $all::ALL {
                    assert_eq!($all::named(one.name()), Some(*one));
                    assert!(one.chain().take(10).count() < 10, "{one:?}");
                }
            })*};
        }
        check!(Folk House Trade Ware Beast Machine Puff);
        for doing in [Doing::BuildShip, Doing::Harvest, Doing::Die, Doing::Idle(3), Doing::Row] {
            assert_eq!(doing.chain().last(), Some(Doing::Stand));
        }
    }

    #[test]
    fn everybody_finds_all_others_once() {
        for folk in Folk::ALL {
            let mut near: Vec<Folk> = folk.near().collect();
            assert_eq!(near[0], *folk);
            near.sort();
            assert_eq!(near, Folk::ALL, "{folk:?}");
        }
    }

    #[test]
    fn who_shows_whom_with_the_tenth() {
        // II
        assert_eq!([Folk::Roman, Folk::Viking, Folk::African, Folk::Japanese].map(by), [Folk::Roman, Folk::Roman, Folk::African, Folk::Chinese]);
        // III
        assert_eq!([Folk::Egyptian, Folk::Chinese, Folk::Amazon].map(by), [Folk::African, Folk::Chinese, Folk::African]);
        // IV
        assert_eq!([Folk::Mayan, Folk::Trojan, Folk::Dark].map(by), [Folk::African, Folk::Roman, Folk::Roman]);
        // A set with Vikings changes only them
        let more = [&TENTH[..], &[Folk::Viking]].concat();
        assert_eq!(casting(&[Folk::Viking, Folk::Mayan], &more, &[], false), [(Folk::Viking, Folk::Viking), (Folk::Mayan, Folk::African)]);
    }

    #[test]
    fn players_may_choose_and_peoples_may_be_kept_apart() {
        let four = [Folk::Trojan, Folk::Roman, Folk::Viking, Folk::Roman];
        let one = |apart, chosen: &[(Folk, Folk)], who| casting(&four, &TENTH, chosen, apart).iter().find(|c| c.0 == who).unwrap().1;
        assert_eq!(casting(&four, &TENTH, &[], false).len(), 3);
        assert_eq!(one(false, &[], Folk::Trojan), Folk::Roman);
        // Romans are Romans, so Trojans take the next best, and what is left is for the Vikings
        assert_eq!([Folk::Roman, Folk::Trojan, Folk::Viking].map(|w| one(true, &[], w)), [Folk::Roman, Folk::Chinese, Folk::African]);
        assert_eq!(one(false, &[(Folk::Viking, Folk::Chinese)], Folk::Viking), Folk::Chinese);
        let fourth = casting(&[Folk::Roman, Folk::Viking, Folk::Mayan], &TENTH, &[], true);
        assert_eq!(fourth, [(Folk::Roman, Folk::Roman), (Folk::Mayan, Folk::African), (Folk::Viking, Folk::Chinese)]);
        // Nobody can choose who isn't there
        assert_eq!(one(false, &[(Folk::Viking, Folk::Mayan)], Folk::Viking), Folk::Roman);
        assert_eq!(casting(&four, &[], &[], true), []);
    }
}
