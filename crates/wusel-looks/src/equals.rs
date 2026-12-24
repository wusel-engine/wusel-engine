// SPDX-License-Identifier: GPL-3.0-or-later

//! What is the same in the four games: tables from the things of The
//! Settlers II to those of The Settlers III and IV.
//!
//! Things of Settlers IV have the names of its own data files
//! (`BUILDING_*`, `GOOD_*`, `OBJECT_*`, animations like `WC_WALK`); see
//! [`wusel_formats::defines`]. Things of Settlers I are to follow: it needs
//! one more column in each table.

use wusel_drawings::{Kind, Manner, people};
use wusel_formats_s2::content::{Building, Good, Job, MapPicture, Nation, map};
use wusel_formats_s2::terrain::Landscape;
use wusel_formats_s3::contents as s3;

/// The tribes of Settlers IV in the order of its files: buildings are in
/// graphics set 10 + tribe, settlers in 20 + tribe, vehicles in 30 + tribe.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Tribe {
    Roman,
    Viking,
    Mayan,
    Dark,
    Trojan,
}

impl Tribe {
    pub const ALL: [Self; 5] = [Self::Roman, Self::Viking, Self::Mayan, Self::Dark, Self::Trojan];

    pub fn name(self) -> &'static str {
        ["Roman", "Viking", "Mayan", "Dark Tribe", "Trojan"][self as usize]
    }

    /// Which tribe stands for a nation of Settlers II if nobody chooses.
    pub fn for_nation(nation: Nation) -> Self {
        match nation {
            Nation::Romans => Self::Roman,
            Nation::Vikings => Self::Viking,
            Nation::Japanese => Self::Trojan,
            Nation::Africans => Self::Mayan,
        }
    }
}

/// Among whose buildings our own drawings for a tribe stand. The Dark Tribe takes the Romans'.
pub fn manner_s4(tribe: Tribe) -> Manner {
    match tribe {
        Tribe::Roman | Tribe::Dark => Manner::S4Romans,
        Tribe::Viking => Manner::S4Vikings,
        Tribe::Mayan => Manner::S4Mayans,
        Tribe::Trojan => Manner::S4Trojans,
    }
}

/// The same for our own figures.
pub fn people_s4(tribe: Tribe) -> people::Tribe {
    match tribe {
        Tribe::Roman | Tribe::Dark => people::Tribe::S4Romans,
        Tribe::Viking => people::Tribe::S4Vikings,
        Tribe::Mayan => people::Tribe::S4Mayans,
        Tribe::Trojan => people::Tribe::S4Trojans,
    }
}

/// Which people of Settlers III stands for a nation of Settlers II if nobody chooses.
pub fn people_for(nation: Nation) -> s3::People {
    match nation {
        Nation::Romans => s3::People::Roman,
        Nation::Vikings => s3::People::Amazon,
        Nation::Japanese => s3::People::Asian,
        Nation::Africans => s3::People::Egyptian,
    }
}

/// How well a thing of the other game fits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Equal<T> {
    /// The same thing under the same or another name.
    Same(T),
    /// Another thing that does the same job or looks alike; why.
    Near(T, &'static str),
    /// Put together at run time from several pictures; the base and how.
    Composed(T, &'static str),
    /// The game has none, but there is one of our own that stands well among its buildings.
    Drawn(Kind, &'static str),
    /// The same for somebody.
    Figure(people::Job, &'static str),
    /// Nothing fits. What we propose to draw or to put together.
    None(&'static str),
}

impl<T: Copy> Equal<T> {
    pub fn thing(self) -> Option<T> {
        match self {
            Self::Same(t) | Self::Near(t, _) | Self::Composed(t, _) => Some(t),
            Self::Drawn(..) | Self::Figure(..) | Self::None(_) => None,
        }
    }

    /// The drawing of our own to take where the game has nothing.
    pub fn own(self) -> Option<Kind> {
        match self {
            Self::Drawn(kind, _) => Some(kind),
            _ => None,
        }
    }

    /// And the figure of our own.
    pub fn figure(self) -> Option<people::Job> {
        match self {
            Self::Figure(job, _) => Some(job),
            _ => None,
        }
    }

    pub fn note(self) -> &'static str {
        match self {
            Self::Same(_) => "",
            Self::Near(_, n) | Self::Composed(_, n) | Self::Drawn(_, n) | Self::Figure(_, n) => n,
            Self::None(n) => n,
        }
    }
}

use Equal::{Composed, Drawn, Figure, Near, Same};

const DARK_BUILDING: &str = "the Dark Tribe has no economy: use another tribe's building, \
    darkened, until there are drawings";

const OURS: &str = "our own, for each tribe or people in its manner";

const ADDON: &str = "of an addon for Settlers II: its stand-in there";

/// The building of Settlers IV that shows a building of Settlers II.
pub fn building_s4(kind: Building, tribe: Tribe) -> Equal<&'static str> {
    use Building as B;
    if tribe == Tribe::Dark {
        return match kind {
            B::Headquarters => Near("BUILDING_DARKTEMPLE", "centre of the Dark Tribe"),
            B::Fortress => Same("BUILDING_FORTRESS"),
            B::Farm => Near("BUILDING_MUSHROOMFARM", "grows mushrooms instead of corn"),
            _ => Equal::None(DARK_BUILDING),
        };
    }
    match kind {
        B::Headquarters => Drawn(Kind::Headquarters, OURS),
        B::Barracks => Drawn(Kind::GuardHut, OURS),
        B::Guardhouse => Same("BUILDING_GUARDTOWERSMALL"),
        B::Watchtower => Same("BUILDING_GUARDTOWERBIG"),
        B::Fortress => Same("BUILDING_CASTLE"),
        B::GraniteMine => Same("BUILDING_STONEMINE"),
        B::CoalMine => Same("BUILDING_COALMINE"),
        B::IronMine => Same("BUILDING_IRONMINE"),
        B::GoldMine => Same("BUILDING_GOLDMINE"),
        B::LookoutTower => Same("BUILDING_LOOKOUTTOWER"),
        B::Catapult => Drawn(Kind::Catapult, OURS),
        B::Woodcutter => Same("BUILDING_WOODCUTTERHUT"),
        B::Fishery => Same("BUILDING_FISHERHUT"),
        B::Quarry => Same("BUILDING_STONECUTTERHUT"),
        B::Forester => Same("BUILDING_FORESTERHUT"),
        B::Slaughterhouse => Same("BUILDING_SLAUGHTERHOUSE"),
        B::Hunter => Same("BUILDING_HUNTERHUT"),
        B::Brewery => match tribe {
            Tribe::Roman => Near("BUILDING_VINYARD", "makes wine"),
            Tribe::Viking => Near("BUILDING_MEADMAKERHUT", "makes mead"),
            Tribe::Mayan => Near("BUILDING_TEQUILAMAKERHUT", "makes tequila"),
            _ => Near("BUILDING_SUNFLOWEROILMAKERHUT", "presses sunflower oil"),
        },
        B::Armory => Same("BUILDING_WEAPONSMITH"),
        B::Metalworks => Same("BUILDING_TOOLSMITH"),
        B::IronSmelter => Same("BUILDING_SMELTIRON"),
        B::PigFarm => Same("BUILDING_ANIMALRANCH"),
        B::Storehouse => Composed("BUILDING_STORAGEAREA", "with goods lying on it, for show"),
        B::Mill => Same("BUILDING_MILL"),
        B::Bakery => Same("BUILDING_BAKERY"),
        B::Sawmill => Same("BUILDING_SAWMILL"),
        B::Mint => Near("BUILDING_SMELTGOLD", "makes gold bars, which stand for coins"),
        B::Well => Same("BUILDING_WATERWORKHUT"),
        B::Shipyard => Same("BUILDING_SHIPYARDD"),
        B::Farm => Same("BUILDING_GRAINFARM"),
        B::DonkeyBreeding => Same("BUILDING_DONKEYRANCH"),
        B::Harbor => Same("BUILDING_PORTD"),
        B::Temple => Same("BUILDING_SMALLTEMPLE"),
        // only the Vikings burn charcoal in their game
        B::Charburner if tribe == Tribe::Viking => Same("BUILDING_CHARCOALMAKER"),
        B::Charburner => Drawn(Kind::Charburner, OURS),
        // the Romans' vine grower is drawn already, for the economy of Settlers IV
        B::Vineyard if tribe == Tribe::Roman => Drawn(Kind::DrinkFarm, OURS),
        B::Vineyard => Drawn(Kind::Vineyard, OURS),
        B::Winery => Drawn(Kind::Winery, OURS),
        B::Skinner => Drawn(Kind::Skinner, OURS),
        B::Tannery => Drawn(Kind::Tannery, OURS),
        B::LeatherWorks => Drawn(Kind::LeatherWorks, OURS),
    }
}

/// Which of our own buildings stands for one of Settlers III where a game or a people has nothing
/// like it: for its economy with the graphics of Settlers II, or for that of another people of
/// Settlers III. [`wusel_drawings::art`] has the pictures; not every manner has every kind.
pub fn own_for_s3(kind: s3::Building) -> Option<Kind> {
    use s3::Building as T;
    use Kind as K;
    Some(match kind {
        T::CharcoalBurner => K::Charburner,
        T::BigLivinghouse => K::Residence,
        T::Hospital => K::Healer,
        T::Laboratory => K::Laboratory,
        T::Gemsmine => K::GemsMine,
        T::Sulfurmine => K::SulfurMine,
        T::Stonemine => K::Stonemine,
        T::PowderMaker => K::AmmoMaker,
        _ => return None,
    })
}

/// The same for the buildings of Settlers IV and its name in the data files.
pub fn own_for_s4(name: &str) -> Option<Kind> {
    use Kind as K;
    Some(match name {
        "BUILDING_CHARCOALMAKER" => K::Charburner,
        "BUILDING_RESIDENCEBIG" => K::Residence,
        "BUILDING_HEALERHUT" => K::Healer,
        "BUILDING_HUNTERHUT" => K::Hunter,
        "BUILDING_STONEMINE" => K::Stonemine,
        "BUILDING_SULFURMINE" => K::SulfurMine,
        "BUILDING_AMMOMAKERHUT" => K::AmmoMaker,
        "BUILDING_BEEKEEPERHUT" | "BUILDING_AGAVEFARMERHUT" | "BUILDING_SUNFLOWERFARMERHUT" => K::DrinkFarm,
        _ => {
            let number: u8 = name.strip_prefix("BUILDING_EYECATCHER")?.parse().ok()?;
            (1..=12).contains(&number).then_some(K::Ornament(number))?
        }
    })
}

pub fn building_s3(kind: Building, people: s3::People) -> Equal<s3::Building> {
    use Building as B;
    use s3::Building as T;
    match kind {
        B::Headquarters => Drawn(Kind::Headquarters, OURS),
        B::Barracks => Drawn(Kind::GuardHut, OURS),
        B::Guardhouse => Same(T::Tower),
        B::Watchtower => Same(T::BigTower),
        B::Fortress => Same(T::Castle),
        B::GraniteMine => Drawn(Kind::Stonemine, OURS),
        B::CoalMine => Same(T::Coalmine),
        B::IronMine => Same(T::Ironmine),
        B::GoldMine => Same(T::Goldmine),
        B::LookoutTower => Same(T::LookoutTower),
        B::Catapult => Drawn(Kind::Catapult, OURS),
        B::Woodcutter => Same(T::Lumberjack),
        B::Fishery => Same(T::Fisher),
        B::Quarry => Same(T::Stonecutter),
        B::Forester => Same(T::Forester),
        B::Slaughterhouse => Same(T::Slaughterhouse),
        B::Hunter => Drawn(Kind::Hunter, OURS),
        B::Brewery => Near(T::Brewery, "only one of the peoples brews; others make wine or mead"),
        B::Armory => Same(T::Weaponsmith),
        B::Metalworks => Same(T::Toolsmith),
        B::IronSmelter => Same(T::Ironmelt),
        B::PigFarm => Same(T::PigFarm),
        B::Storehouse => Same(T::Stock),
        B::Mill => Same(T::Mill),
        B::Bakery => Same(T::Baker),
        B::Sawmill => Same(T::Sawmill),
        B::Mint => Near(T::Goldmelt, "makes gold bars"),
        B::Well => Same(T::Waterworks),
        B::Shipyard => Same(T::Dockyard),
        B::Farm => Same(T::Farm),
        B::DonkeyBreeding => Same(T::DonkeyFarm),
        B::Harbor => Same(T::Harbor),
        B::Charburner => Same(T::CharcoalBurner),
        B::Temple => Same(T::Temple),
        // the Romans' vine grower is drawn already; the game's own house of that name makes the wine and shows their brewery
        B::Vineyard if people == s3::People::Roman => Drawn(Kind::DrinkFarm, OURS),
        B::Vineyard => Drawn(Kind::Vineyard, OURS),
        B::Winery => Drawn(Kind::Winery, OURS),
        B::Skinner => Drawn(Kind::Skinner, OURS),
        B::Tannery => Drawn(Kind::Tannery, OURS),
        B::LeatherWorks => Drawn(Kind::LeatherWorks, OURS),
    }
}

/// What our own figures carry, where there are pictures of it.
pub fn load(good: Good) -> Option<people::Good> {
    use people::Good as G;
    Some(match good {
        Good::Meat | Good::Ham => G::Meat,
        Good::Wood => G::Log,
        Good::Boards => G::Board,
        Good::Coal => G::Coal,
        Good::Stones => G::Stone,
        Good::Grain => G::Crop,
        _ => return None,
    })
}

/// The walking animation of a job; other animations have the same beginning.
pub fn job_s4(job: Job, tribe: Tribe) -> Equal<&'static str> {
    use Job as J;
    const NO: &str = "the Dark Tribe has no such settler: another tribe's in dark clothes";
    if tribe == Tribe::Dark {
        return match job {
            J::Helper => Same("SS_WALK"),
            J::Farmer => Near("MF_WALK", "mushroom farmer"),
            J::Forester => Near("DG_WALK", "dark gardener, makes the land dark"),
            J::Private => Same("SML01_WALK"),
            J::PrivateFirstClass => Near("BML01_WALK", "bowman"),
            J::General => Near("SHM_WALK", "shaman"),
            J::Metalworker => Near("MCM_WALK", "manakopter master"),
            _ => Equal::None(NO),
        };
    }
    match job {
        J::Helper => Same("C_WALK"),
        J::Woodcutter => Same("WC_WALK"),
        J::Fisher => Same("FI_WALK"),
        J::Forester => Same("F_WALK"),
        J::Carpenter => Same("SW_WALK"),
        J::Stonemason => Same("ST_WALK"),
        J::Hunter => Same("H_WALK"),
        J::Farmer => Same("FG_WALK"),
        J::Miller => Same("MI_WALK"),
        J::Baker => Same("BA_WALK"),
        J::Butcher => Same("BU_WALK"),
        J::Miner => Same("M_WALK"),
        J::Brewer => match tribe {
            Tribe::Roman => Near("V_WALK", "vintner"),
            Tribe::Viking => Near("MM_WALK", "mead maker"),
            Tribe::Mayan => Near("TM_WALK", "tequila maker"),
            _ => Near("SOM_WALK", "sunflower oil maker"),
        },
        J::PigBreeder => Same("FA_WALK"),
        J::DonkeyBreeder => Near("FA_WALK", "the animal farmer works on both ranches"),
        J::IronFounder => Same("SME_WALK"),
        J::Minter => Near("SME_WALK", "the smelter works in both houses"),
        J::Metalworker => Same("S_WALK"),
        J::Armorer => Near("S_WALK", "the smith works in both houses"),
        J::Builder => Same("B_WALK"),
        J::Planer => Same("D_WALK"),
        J::Private => Same("SML01_WALK"),
        J::PrivateFirstClass => Same("SML02_WALK"),
        J::Sergeant => Same("SML03_WALK"),
        J::Officer => Figure(people::Job::Officer, OURS),
        J::General => Same("SQL_WALK"),
        J::Geologist => Same("G_WALK"),
        J::Shipwright => Same("SYW_WALK"),
        J::Scout => Figure(people::Job::Scout, OURS),
        J::CharBurner if tribe == Tribe::Viking => Same("CO_WALK"),
        J::CharBurner => Figure(people::Job::Charburner, OURS),
        J::Winegrower | J::Vintner | J::TempleServant | J::Skinner | J::Tanner | J::LeatherWorker => {
            job_s4(job.like(), tribe)
        }
    }
}

pub fn job_s3(job: Job) -> Equal<s3::Settler> {
    use Job as J;
    use s3::Settler as T;
    match job {
        J::Helper => Same(T::Bearer),
        J::Woodcutter => Same(T::Lumberjack),
        J::Fisher => Same(T::Fisherman),
        J::Forester => Same(T::Forester),
        J::Carpenter => Same(T::Sawmiller),
        J::Stonemason => Same(T::Stonecutter),
        J::Hunter => Figure(people::Job::Hunter, OURS),
        J::Farmer => Same(T::Farmer),
        J::Miller => Same(T::Miller),
        J::Baker => Same(T::Baker),
        J::Butcher => Same(T::Slaughterer),
        J::Miner => Same(T::Miner),
        J::Brewer => Same(T::Brewer),
        J::PigBreeder => Same(T::PigFarmer),
        J::DonkeyBreeder => Same(T::DonkeyFarmer),
        J::IronFounder => Same(T::Melter),
        J::Minter => Near(T::Melter, "the melter works in both houses"),
        J::Metalworker => Same(T::Smith),
        J::Armorer => Near(T::Smith, "the smith works in both houses"),
        J::Builder => Same(T::Bricklayer),
        J::Planer => Same(T::Digger),
        J::Private => Same(T::SwordsmanL1),
        J::PrivateFirstClass => Same(T::SwordsmanL2),
        J::Sergeant => Same(T::SwordsmanL3),
        J::Officer => Figure(people::Job::Officer, OURS),
        J::General => Figure(people::Job::Leader, OURS),
        J::Geologist => Same(T::Geologist),
        J::Shipwright => Same(T::Dockworker),
        J::Scout => Figure(people::Job::Scout, OURS),
        J::CharBurner => Same(T::CharcoalBurner),
        J::Winegrower | J::Vintner | J::TempleServant | J::Skinner | J::Tanner | J::LeatherWorker => {
            job_s3(job.like())
        }
    }
}

pub fn good_s4(good: Good, tribe: Tribe) -> Equal<&'static str> {
    use Good as G;
    match good {
        G::Beer => match tribe {
            Tribe::Viking => Near("GOOD_MEAD", "the tribe's own drink"),
            Tribe::Mayan => Near("GOOD_TEQUILA", "the tribe's own drink"),
            Tribe::Trojan => Near("GOOD_SUNFLOWEROIL", "the tribe's own good for the temple"),
            _ => Near("GOOD_WINE", "the tribe's own drink"),
        },
        G::Hammer => Same("GOOD_HAMMER"),
        G::Axe => Same("GOOD_AXE"),
        G::Saw => Same("GOOD_SAW"),
        G::PickAxe => Same("GOOD_PICKAXE"),
        G::Shovel => Same("GOOD_SHOVEL"),
        G::RodAndLine => Same("GOOD_ROD"),
        G::Scythe => Same("GOOD_SCYTHE"),
        G::WaterEmpty => Composed("GOOD_WATER", "the bucket without its water"),
        G::Water => Same("GOOD_WATER"),
        G::Bow => Same("GOOD_BOW"),
        G::Sword => Same("GOOD_SWORD"),
        G::Iron => Same("GOOD_IRONBAR"),
        G::Flour => Same("GOOD_FLOUR"),
        G::Fish => Same("GOOD_FISH"),
        G::Bread => Same("GOOD_BREAD"),
        G::ShieldRomans | G::ShieldVikings | G::ShieldAfricans | G::ShieldJapanese => {
            Near("GOOD_ARMOR", "armour protects like a shield")
        }
        G::Wood => Same("GOOD_LOG"),
        G::Boards => Same("GOOD_BOARD"),
        G::Stones => Same("GOOD_STONE"),
        G::Grain => Same("GOOD_GRAIN"),
        G::Coins => Near("GOOD_GOLDBAR", "what the smelter makes of gold ore"),
        G::Gold => Same("GOOD_GOLDORE"),
        G::IronOre => Same("GOOD_IRONORE"),
        G::Coal => Same("GOOD_COAL"),
        G::Meat => Same("GOOD_MEAT"),
        G::Ham => Same("GOOD_PIG"),
        G::Tongs => Equal::None("new drawing: open iron tongs, lying like GOOD_PICKAXE"),
        G::Crucible => Equal::None("new drawing: a flat iron pan with two handles"),
        G::Cleaver => Equal::None("new drawing: broad blade with the wooden handle of GOOD_AXE"),
        G::RollingPin => Equal::None("new drawing: wooden roll with two handles, like GOOD_BOARD"),
        G::Boat => Equal::None("new drawing: rowing boat in the colours of the tribe's ferry"),
        G::Wine => Same("GOOD_WINE"),
        G::Armor => Same("GOOD_ARMOR"),
        G::Grapes | G::Skins | G::Leather => Equal::None(ADDON),
    }
}

pub fn good_s3(good: Good) -> Equal<s3::Good> {
    use Good as G;
    use s3::Good as T;
    match good {
        G::Beer => Same(T::Keg),
        G::Hammer => Same(T::Hammer),
        G::Axe => Same(T::Axe),
        G::Saw => Same(T::Saw),
        G::PickAxe => Same(T::Pick),
        G::Shovel => Same(T::Blade),
        G::RodAndLine => Same(T::Fishingrod),
        G::Scythe => Same(T::Scythe),
        G::WaterEmpty => Near(T::EmptyBucket, "only in a carrier's hands"),
        G::Water => Same(T::Water),
        G::Bow => Same(T::Bow),
        G::Sword => Same(T::Sword),
        G::Iron => Same(T::Iron),
        G::Flour => Same(T::Flour),
        G::Fish => Same(T::Fish),
        G::Bread => Same(T::Bread),
        G::ShieldRomans | G::ShieldVikings | G::ShieldAfricans | G::ShieldJapanese => {
            Near(T::Spear, "the second weapon")
        }
        G::Wood => Same(T::Trunk),
        G::Boards => Same(T::Plank),
        G::Stones => Same(T::Stone),
        G::Grain => Same(T::Crop),
        G::Coins => Near(T::Gold, "gold bars"),
        G::Gold => Same(T::Goldore),
        G::IronOre => Same(T::Ironore),
        G::Coal => Same(T::Coal),
        G::Meat => Same(T::Meat),
        G::Ham => Same(T::Pig),
        G::Tongs | G::Crucible | G::Cleaver | G::RollingPin | G::Boat => {
            Equal::None("new drawing, as for Settlers IV")
        }
        G::Wine => Same(T::Wine),
        G::Grapes | G::Skins | G::Leather | G::Armor => Equal::None(ADDON),
    }
}

/// How a tree is changed to fit a landscape.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dress {
    Plain,
    /// Leaves in another colour (multiplied).
    Tint([u8; 3]),
    Snow,
    /// Dry leaves in pale and in reddish brown.
    Pale,
    Rust,
}

/// The tree for a kind (0-8) of Settlers II: beginning of its names
/// (`_GROW_01` to `_03`, `_GROWNUP`, `_FALLDOWN`, `_LYING`).
pub fn tree_s4(kind: u8, landscape: Landscape) -> (Equal<&'static str>, Dress) {
    const BLOSSOM: Dress = Dress::Tint([255, 190, 165]);
    let bare = "leaves dried by colouring them: Settlers IV has leafless trees only fully grown";
    match landscape {
        Landscape::Greenland | Landscape::Winterworld => {
            let snow = if landscape == Landscape::Winterworld { Dress::Snow } else { Dress::Plain };
            let (tree, dress) = match kind {
                0 => (Same("OBJECT_TREE05A"), snow),
                1 => (Same("OBJECT_TREE03A"), snow),
                2 if landscape == Landscape::Winterworld => (Same("OBJECT_TREE05B"), snow),
                2 => (Same("OBJECT_TREE01A"), snow),
                3 => (Same("OBJECT_TREE10A"), Dress::Plain),
                4 => (Same("OBJECT_TREE11A"), Dress::Plain),
                5 => (Near("OBJECT_TREE06A", "a low palm for the pineapple"), Dress::Plain),
                6 => (Near("OBJECT_TREE08A", "stone pine for the flat cypress"), snow),
                7 if landscape == Landscape::Winterworld => (Same("OBJECT_TREE05A"), snow),
                7 => (Composed("OBJECT_TREE04B", "a leaf tree tinted like blossoms"), BLOSSOM),
                _ => (Same("OBJECT_TREE05B"), snow),
            };
            (tree, dress)
        }
        Landscape::Wasteland => match kind {
            0 | 4 => (Composed("OBJECT_TREE09A", bare), Dress::Pale),
            2 | 6 => (Composed("OBJECT_TREE02A", bare), Dress::Pale),
            1 | 8 => (Composed("OBJECT_TREE07A", bare), Dress::Rust),
            3 => (Composed("OBJECT_TREE07B", bare), Dress::Rust),
            5 => (Near("OBJECT_TREE06A", "a low palm for the pineapple"), Dress::Plain),
            _ => (Composed("OBJECT_TREE04B", "a leaf tree tinted like blossoms"), BLOSSOM),
        },
    }
}

/// The same in Settlers III: the number of its kind of tree. It has leaf trees and palms only, no
/// firs; darker leaves tell them from the others.
pub fn tree_s3(kind: u8, landscape: Landscape) -> (Equal<u8>, Dress) {
    const NO_FIR: &str = "a slender leaf tree with darker leaves: Settlers III has no firs";
    const DARK: Dress = Dress::Tint([165, 205, 180]);
    const DARKER: Dress = Dress::Tint([140, 185, 165]);
    let (tree, dress) = match kind {
        0 => (Near(1, NO_FIR), DARK),
        1 => (Near(0, "two crowns on a light trunk, like a birch"), Dress::Plain),
        2 => (Same(2), Dress::Plain),
        3 => (Same(10), Dress::Plain),
        4 => (Same(11), Dress::Plain),
        5 => (Near(11, "a palm for the pineapple"), Dress::Plain),
        6 => (Near(7, "a slender leaf tree for the flat cypress"), Dress::Plain),
        7 => (Near(4, "a tree with fruit for the one in blossom"), Dress::Plain),
        _ => (Near(9, NO_FIR), DARKER),
    };
    let palm = matches!(kind, 3..=5);
    match landscape {
        Landscape::Greenland => (tree, dress),
        _ if palm => (tree, dress),
        Landscape::Winterworld => (tree, Dress::Snow),
        Landscape::Wasteland if matches!(kind, 1 | 7 | 8) => (tree, Dress::Rust),
        Landscape::Wasteland => (tree, Dress::Pale),
    }
}

/// What stands for things lying around on a map (without `OBJECT_` and
/// `_OBJECT`), and its size: 1 is the usual one. `None`: nothing fits.
pub fn decoration_s4(picture: MapPicture) -> Option<(&'static str, f32)> {
    use MapPicture::{Map, Mission};
    Some(match picture {
        // Mushrooms, pebbles, small flowers.
        Map(500 | 550) => ("MUSHROOM2", 0.8),
        Map(501) => ("MUSHROOM1", 0.7),
        Map(502 | 555) => ("STONEGREYISH9", 0.8),
        Map(503) => ("FLOWER2", 0.8),
        Map(504 | 551) => ("STONEGREYISH2", 0.7),
        Map(552) => ("STONEGREYISH2", 1.0),
        Map(553) => ("STONEGREYISH5", 1.0),
        Map(554) => ("STONEGREYISH6", 0.8),
        // A fallen trunk, dead trees, bones.
        Map(505) => ("BRANCH1", 1.2),
        Map(506) => ("DESERTBUSH2", 1.4),
        Mission { file: 1, index: 20 } => ("DESERTBUSH3", 1.4),
        Mission { file: 1, index: 22 } => ("DESERTBUSH2", 1.5),
        Map(507) => ("SKELETONDESERT1", 1.3),
        Map(508) => ("SKELETONDESERT1", 0.7),
        Map(509) => ("FLOWER4", 0.9),
        Map(557) => ("FLOWER1", 0.9),
        // Bushes, reeds, grass, cacti.
        Map(510 | 542) => ("BUSH2", 1.0),
        Map(543) => ("BUSH5", 1.1),
        Map(544) => ("BUSH4", 0.9),
        Map(556) => ("BUSH8", 1.0),
        Map(512) => ("CACTUS1", 1.0),
        Map(513) => ("CACTUS3", 1.2),
        Map(514) => ("REED3", 0.7),
        Map(545) => ("GRASS7", 0.8),
        Map(515 | 546) => ("GRASS3", 0.9),
        Map(558) => ("GRASS5", 0.9),
        // Rocks that are in the way.
        Map(511) => ("STONEGREYISH8", 1.5),
        Mission { file: 1, index: 0 } => ("STONEGREYISH4", 1.0),
        Mission { file: 1, index: 2 } => ("STONEGREYISH1", 1.2),
        Mission { file: 1, index: 4 | 6 } => ("STONEGREYISH7", 1.2),
        Mission { file: 1, index: 8 } => ("STONEGREYISH3", 1.5),
        Mission { file: 1, index: 10 } => ("STONEGREYISH7", 1.7),
        Mission { file: 1, index: 12 } => ("STONEGREYISH3", 1.3),
        Map(559) => ("SNOWMAN", 1.0),
        // The gateway, closed and open.
        Map(560) => ("COLUMNRUINS_E2", 1.0),
        Map(561) => ("GATE", 1.0),
        Mission { file: 0, index: 0 } => ("WRECK1", 1.6),
        // Things of the campaign: a ruined guardhouse, a dead soldier, whales.
        // Tent, tower and castle in ruins, boats on land, scrolls and the cave
        // have no counterpart.
        Mission { file: 2, index: 2 } => ("RUIN1", 1.3),
        Mission { file: 2, index: 8 } => ("SKELETONDESERT2", 0.8),
        Mission { file: 5, index: 0 | 2 } => ("SKELETONDESERT1", 1.5),
        _ => return None,
    })
}

/// The same in Settlers III: the number of its decoration, and its size.
pub fn decoration_s3(picture: MapPicture) -> Option<(u8, f32)> {
    use MapPicture::{Map, Mission};
    Some(match picture {
        // Mushrooms, pebbles, small flowers.
        Map(500 | 550) => (40, 0.8),
        Map(501) => (38, 0.8),
        Map(502 | 555) => (22, 0.9),
        Map(503) => (50, 1.0),
        Map(504 | 551) => (5, 0.8),
        Map(552) => (7, 1.0),
        Map(553) => (4, 1.0),
        Map(554) => (6, 1.0),
        // A fallen trunk, a stump, dead trees, bones.
        Map(505) => (42, 1.2),
        Map(map::STUMP) => (41, 1.0),
        Map(506) => (44, 1.0),
        Mission { file: 1, index: 20 } => (43, 1.0),
        Mission { file: 1, index: 22 } => (44, 1.2),
        Map(507) => (49, 1.0),
        Map(508) => (49, 0.7),
        Map(509) => (51, 0.8),
        Map(557) => (50, 1.2),
        // Bushes, reeds, grass, cacti.
        Map(510 | 542) => (59, 1.0),
        Map(543) => (60, 1.0),
        Map(544) => (57, 1.0),
        Map(556) => (61, 1.0),
        Map(512) => (45, 1.0),
        Map(513) => (47, 1.0),
        Map(514) => (63, 0.9),
        Map(545) => (37, 0.9),
        Map(515 | 546) => (35, 1.0),
        Map(558) => (53, 1.0),
        // Rocks that are in the way.
        Map(511) => (8, 1.2),
        Mission { file: 1, index: 0 } => (1, 1.2),
        Mission { file: 1, index: 2 } => (8, 1.2),
        Mission { file: 1, index: 4 | 6 } => (113, 1.0),
        Mission { file: 1, index: 8 } => (13, 1.0),
        Mission { file: 1, index: 10 } => (112, 1.1),
        Mission { file: 1, index: 12 } => (15, 1.0),
        Mission { file: 0, index: 0 } => (33, 1.4),
        // Things of the campaign: a ruined guardhouse has no counterpart, a dead soldier, whales.
        Mission { file: 2, index: 8 } => (49, 0.9),
        Mission { file: 5, index: 0 | 2 } => (49, 1.5),
        // Snowmen and gateways have none.
        _ => return None,
    })
}

/// The ground of Settlers IV by the number in its maps.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Soil {
    pub name: &'static str,
    /// Texture page with a piece that can be repeated; in Settlers III the number of the texture.
    pub page: u8,
    /// Multiplied with the texture; 255 changes nothing.
    pub tint: [u8; 3],
    /// How much of it snow covers in patches, in percent.
    pub snow: u8,
    /// Small flowers are strewn over it.
    pub flowers: bool,
}

const fn soil(name: &'static str, page: u8) -> Soil {
    Soil { name, page, tint: [255; 3], snow: 0, flowers: false }
}

const fn tinted(name: &'static str, page: u8, tint: [u8; 3]) -> Soil {
    Soil { name, page, tint, snow: 0, flowers: false }
}

const fn snowy(name: &'static str, page: u8, snow: u8) -> Soil {
    Soil { name, page, tint: [225, 230, 240], snow, flowers: false }
}

const fn flowery(soil: Soil) -> Soil {
    Soil { flowers: true, ..soil }
}

/// Fresh snow, also for the patches of [`Soil::snow`].
pub const SNOW_PAGE: u8 = 17;

/// Lava is made from this page by colouring it by brightness.
pub const LAVA_PAGE: u8 = 10;

/// The ground for a terrain of Settlers II (its number in map files).
pub fn terrain_s4(landscape: Landscape, terrain: u8) -> Equal<Soil> {
    const LAVA: Equal<Soil> =
        Composed(soil("lava", LAVA_PAGE), "no lava: the desert's relief in glowing colours");
    const GRASS: Soil = soil("grass", 0);
    const MEADOW: Soil = soil("grass, dark", 1);
    const WATER: Soil = soil("water", 4);
    const ROCK: Soil = soil("rock", 8);
    const DESERT: Soil = soil("desert", 10);
    const MUD: Soil = soil("mud", 13);
    const SWAMP: Soil = soil("swamp", 15);
    const SNOW: Soil = soil("snow", SNOW_PAGE);
    const EARTH: Soil = soil("dusty path", 20);
    match landscape {
        Landscape::Greenland => match terrain {
            0 => Near(tinted("grass, dry", 2, [255, 245, 200]), "savannah"),
            1 => Same(tinted("rock", 8, [255, 250, 240])),
            2 => Same(SNOW),
            3 => Same(SWAMP),
            4 | 7 => Same(DESERT),
            5 | 19 => Same(WATER),
            6 => Same(tinted("water, shallow", 4, [255; 3])),
            8 => Same(GRASS),
            9 => Same(tinted("grass", 0, [238, 245, 238])),
            10 => Same(MEADOW),
            11 | 34 => Same(ROCK),
            12 => Same(tinted("rock", 8, [240, 235, 230])),
            13 => Same(tinted("rock", 8, [225, 218, 212])),
            14 => Near(EARTH, "steppe"),
            15 => Composed(flowery(tinted("grass", 0, [245, 250, 245])), "grass with flowers"),
            18 => Near(tinted("grass, dark", 1, [225, 225, 215]), "mountain meadow"),
            _ => LAVA,
        },
        Landscape::Wasteland => match terrain {
            0 | 9 => Near(MUD, "dark pasture"),
            8 => Near(tinted("mud", 13, [255, 240, 235]), "dark pasture"),
            10 => Near(tinted("mud", 13, [235, 255, 225]), "dark pasture"),
            15 => Composed(flowery(tinted("mud", 13, [235, 255, 225])), "pasture with flowers"),
            1 | 11 | 34 => Same(tinted("rock", 8, [215, 195, 170])),
            12 | 13 => Same(tinted("rock", 8, [190, 165, 140])),
            3 => Near(tinted("rock", 8, [80, 75, 85]), "cold lava with many stones"),
            4 | 7 => Same(tinted("desert", 10, [225, 200, 190])),
            5 | 6 | 19 => Composed(tinted("water", 4, [150, 150, 75]), "moor: brown green water"),
            14 => Near(tinted("dusty path", 20, [215, 215, 185]), "light steppe"),
            18 => Near(tinted("mud", 13, [150, 165, 160]), "alpine pasture"),
            _ => LAVA,
        },
        Landscape::Winterworld => match terrain {
            0 => Composed(snowy("dusty path", 20, 90), "taiga: snow with bare patches"),
            10 => Composed(snowy("grass, dark", 1, 68), "tundra: grass under melting snow"),
            1 | 11 | 34 => Same(tinted("rock", 8, [205, 212, 235])),
            12 | 13 => Same(tinted("rock", 8, [225, 232, 255])),
            2 | 3 => Composed(tinted("water", 4, [215, 240, 255]), "ice floes: light water"),
            4 | 7 => Composed(tinted("snow", 17, [150, 205, 240]), "ice: snow in blue"),
            5 | 6 | 19 => Same(WATER),
            8 => Composed(snowy("dusty path", 20, 72), "tundra: earth under melting snow"),
            9 => Composed(snowy("grass, dry", 2, 60), "tundra: grass under melting snow"),
            14 => Composed(snowy("grass, dark", 1, 50), "tundra: grass under melting snow"),
            15 => Composed(flowery(snowy("grass, dry", 2, 82)), "tundra with flowers: the same"),
            18 => Same(SNOW),
            _ => LAVA,
        },
    }
}

/// A texture of Settlers III.
pub const fn soil_of_three(name: &'static str, texture: s3::Landscape, tint: [u8; 3]) -> Soil {
    Soil { name, page: number_of(texture), tint, snow: 0, flowers: false }
}

const fn number_of(texture: s3::Landscape) -> u8 {
    use s3::Landscape as T;
    match texture {
        T::Grass => 0,
        T::DryGrass => 1,
        T::Earth => 2,
        T::Mud => 4,
        T::Moor => 7,
        T::Water8 => 10,
        T::Water7 => 11,
        T::Water6 => 12,
        T::Water5 => 13,
        T::Water4 => 14,
        T::Water3 => 15,
        T::Water2 => 16,
        T::Water1 => 17,
        T::Desert => 18,
        T::Mountain => 21,
        T::Snow => 24,
        T::Sand => 31,
        T::Road => 34,
        T::Flattened => 35,
        T::DryEarth => 36,
        T::FlattenedDesert => 217,
        _ => 230,
    }
}

/// The ground of Settlers III for a terrain of Settlers II.
pub fn terrain_s3(landscape: Landscape, terrain: u8) -> Equal<Soil> {
    use s3::Landscape as T;
    const fn plain(name: &'static str, texture: T) -> Soil {
        soil_of_three(name, texture, [255; 3])
    }
    const fn snowy(name: &'static str, texture: T, snow: u8) -> Soil {
        Soil { snow, ..soil_of_three(name, texture, [225, 230, 240]) }
    }
    const LAVA: Equal<Soil> = Composed(
        soil_of_three("lava", T::Mountain, [255; 3]),
        "no lava: the mountain's relief in glowing colours",
    );
    const WATER: Soil = plain("water", T::Water5);
    const GRASS: Soil = plain("grass", T::Grass);
    let tinted = soil_of_three;
    match landscape {
        Landscape::Greenland => match terrain {
            0 => Near(plain("dry grass", T::DryGrass), "savannah"),
            1 => Same(tinted("mountain", T::Mountain, [255, 250, 240])),
            2 => Same(plain("snow", T::Snow)),
            3 => Same(plain("moor", T::Moor)),
            4 | 7 => Same(plain("desert", T::Desert)),
            5 | 19 => Same(WATER),
            6 => Same(plain("shallow water", T::Water2)),
            8 => Same(GRASS),
            9 => Same(tinted("grass", T::Grass, [240, 245, 238])),
            10 => Same(tinted("grass", T::Grass, [226, 238, 226])),
            11 | 34 => Same(plain("mountain", T::Mountain)),
            12 => Same(tinted("mountain", T::Mountain, [240, 235, 230])),
            13 => Same(tinted("mountain", T::Mountain, [225, 218, 212])),
            14 => Near(plain("dry earth", T::DryEarth), "steppe"),
            15 => Composed(flowery(tinted("grass", T::Grass, [245, 250, 245])), "grass with flowers"),
            18 => Near(tinted("grass", T::Grass, [205, 215, 200]), "mountain meadow"),
            _ => LAVA,
        },
        Landscape::Wasteland => match terrain {
            0 | 9 => Near(plain("mud", T::Mud), "dark pasture"),
            8 => Near(tinted("mud", T::Mud, [255, 240, 235]), "dark pasture"),
            10 => Near(tinted("mud", T::Mud, [235, 255, 225]), "dark pasture"),
            15 => Composed(flowery(tinted("mud", T::Mud, [235, 255, 225])), "pasture with flowers"),
            1 | 11 | 34 => Same(tinted("mountain", T::Mountain, [215, 195, 170])),
            12 | 13 => Same(tinted("mountain", T::Mountain, [190, 165, 140])),
            3 => Near(tinted("mountain", T::Mountain, [80, 75, 85]), "cold lava with many stones"),
            4 | 7 => Same(tinted("desert", T::Desert, [225, 200, 190])),
            5 | 6 | 19 => Composed(
                tinted("murky water", T::FlattenedDesert, [140, 205, 255]),
                "moor: smooth earth in brown green that moves like water",
            ),
            14 => Near(tinted("dry earth", T::Flattened, [225, 245, 255]), "light steppe"),
            18 => Near(tinted("mud", T::Mud, [150, 165, 160]), "alpine pasture"),
            _ => LAVA,
        },
        Landscape::Winterworld => match terrain {
            0 => Composed(snowy("earth", T::DryEarth, 90), "taiga: snow with bare patches"),
            10 => Composed(snowy("grass", T::Grass, 68), "tundra: grass under melting snow"),
            1 | 11 | 34 => Same(tinted("mountain", T::Mountain, [205, 212, 235])),
            12 | 13 => Same(tinted("mountain", T::Mountain, [225, 232, 255])),
            2 | 3 => Composed(tinted("water", T::Water1, [225, 245, 255]), "ice floes: light water"),
            4 | 7 => Composed(tinted("snow", T::Snow, [150, 205, 240]), "ice: snow in blue"),
            5 | 6 | 19 => Same(WATER),
            8 => Composed(snowy("earth", T::DryEarth, 72), "tundra: earth under melting snow"),
            9 => Composed(snowy("dry grass", T::DryGrass, 60), "tundra: grass under melting snow"),
            14 => Composed(snowy("grass", T::Grass, 50), "tundra: grass under melting snow"),
            15 => Composed(flowery(snowy("dry grass", T::DryGrass, 82)), "tundra with flowers"),
            18 => Same(plain("snow", T::Snow)),
            _ => LAVA,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;
    use wusel_formats::defines;

    fn known(table: &[(i32, &'static str)], name: &str) -> bool {
        defines::value(table, name).is_some()
    }

    #[test]
    fn names_exist_in_the_games_files() {
        for tribe in Tribe::ALL {
            for b in Building::ALL {
                let equal = building_s4(b, tribe);
                let table = defines::BUILDING_TYPES;
                assert!(equal.thing().is_none_or(|n| known(table, n)), "{b:?} {equal:?}");
            }
            for j in Job::ALL {
                let equal = job_s4(j, tribe);
                let table = defines::SETTLER_JOB_PARTS_ANIMATIONS;
                assert!(equal.thing().is_none_or(|n| known(table, n)), "{j:?} {equal:?}");
            }
            for g in Good::ALL {
                let equal = good_s4(g, tribe);
                assert!(equal.thing().is_none_or(|n| known(defines::GOODS, n)), "{g:?} {equal:?}");
            }
        }
        for landscape in Landscape::ALL {
            for kind in 0..9 {
                let (tree, _) = tree_s4(kind, landscape);
                let name = tree.thing().expect("every tree has an equal");
                for part in ["GROW_01", "GROW_02", "GROW_03", "GROWNUP", "FALLDOWN", "LYING"] {
                    let table = defines::MAP_OBJECT_ANIMATION_JOBS;
                    assert!(known(table, &format!("{name}_{part}")), "{name}_{part}");
                }
            }
        }
        let maps = (500..562).map(MapPicture::Map);
        let mission = |file| (0..24).map(move |index| MapPicture::Mission { file, index });
        let files = (0..6).flat_map(mission);
        let found = maps.chain(files).filter_map(decoration_s4).inspect(|(name, size)| {
            let table = defines::MAP_OBJECT_ANIMATION_JOBS;
            assert!(known(table, &format!("OBJECT_{name}_OBJECT")), "{name}");
            assert!((0.5..=2.0).contains(size));
        });
        assert!(found.count() > 40);
    }

    #[test]
    fn settlers_three_has_these_things() {
        use s3::Landscape as T;
        use wusel_formats_s3::map::types::{MapObject, map_object};
        for &texture in T::ALL {
            let ours = number_of(texture);
            assert!(ours as u16 == texture.texture() || ours == 230, "{texture:?}");
        }
        for landscape in Landscape::ALL {
            for t in landscape.terrains() {
                assert!(terrain_s3(landscape, t.id).thing().is_some_and(|s| s.page != 230));
            }
            assert!((0..9).all(|k| tree_s3(k, landscape).0.thing().is_some_and(|t| t < 14)));
        }
        let maps = (500..562).map(MapPicture::Map);
        let mission = |file| (0..24).map(move |index| MapPicture::Mission { file, index });
        let known: Vec<_> = maps.chain((0..6).flat_map(mission)).filter_map(decoration_s3).collect();
        assert!(known.len() > 35, "{}", known.len());
        for (number, size) in known {
            assert!(matches!(map_object(number), Some(MapObject::Decoration(..))), "{number}");
            assert!((0.5..=2.0).contains(&size));
        }
        let peoples: HashSet<_> = Nation::ALL.map(people_for).into_iter().collect();
        assert_eq!(peoples.len(), 4);
    }

    #[test]
    fn four_tribes_have_every_building_and_job() {
        for tribe in [Tribe::Roman, Tribe::Viking, Tribe::Mayan, Tribe::Trojan] {
            let (manner, people) = (manner_s4(tribe), people_s4(tribe));
            for b in Building::every() {
                let equal = building_s4(b, tribe);
                let ours = equal.own().is_some_and(|k| wusel_drawings::art(k, manner).is_some());
                assert!(equal.thing().is_some() || ours, "{tribe:?} {b:?}");
            }
            for j in Job::ALL {
                let equal = job_s4(j, tribe);
                let ours = equal.figure().is_some_and(|j| people::person(j, people).is_some());
                assert!(equal.thing().is_some() || ours, "{tribe:?} {j:?}");
            }
            assert!(people::person(people::Job::Rower, people).is_some());
            assert!(people::person(people::Job::Catapult, people).is_some());
            // Only the Vikings have a charcoal burner and his house in the game's own files.
            let own = building_s4(Building::Charburner, tribe).thing().is_some();
            assert_eq!(own, tribe == Tribe::Viking);
            let own = job_s4(Job::CharBurner, tribe).thing().is_some();
            assert_eq!(own, tribe == Tribe::Viking);
        }
        // Military buildings must not be mistaken for each other.
        let military = [
            Building::Headquarters,
            Building::Barracks,
            Building::Guardhouse,
            Building::Watchtower,
            Building::Fortress,
        ];
        for tribe in Tribe::ALL {
            let name = |&b: &Building| match building_s4(b, tribe) {
                Drawn(kind, _) => Some(format!("{kind:?}")),
                other => other.thing().map(String::from),
            };
            let names: Vec<_> = military.iter().filter_map(name).collect();
            assert_eq!(names.iter().collect::<HashSet<_>>().len(), names.len());
        }
    }

    #[test]
    fn our_own_buildings_have_pictures_and_real_names() {
        use wusel_drawings::art;
        let peoples = [Manner::S3Romans, Manner::S3Egyptians, Manner::S3Asians, Manner::S3Amazons];
        let drawn = [
            (Building::Hunter, Kind::Hunter),
            (Building::GraniteMine, Kind::Stonemine),
            (Building::Headquarters, Kind::Headquarters),
            (Building::Barracks, Kind::GuardHut),
            (Building::Catapult, Kind::Catapult),
        ];
        for (building, kind) in drawn {
            for people in s3::People::ALL {
                let equal = building_s3(building, *people);
                assert_eq!((equal.own(), equal.thing()), (Some(kind), None));
            }
            assert!(peoples.iter().all(|&m| art(kind, m).is_some()), "{kind:?}");
        }
        for (people, manner) in s3::People::ALL.iter().zip(peoples) {
            for building in Building::every() {
                let equal = building_s3(building, *people);
                let ours = equal.own().is_some_and(|k| art(k, manner).is_some());
                assert!(equal.thing().is_some() || ours, "{people:?} {building:?}");
            }
        }
        assert!(peoples.iter().all(|&m| art(Kind::Catapult, m).is_some_and(|a| a.stand.is_some())));
        // These two have a charcoal burner in their game, all others one of ours.
        let has = |m: &Manner| matches!(m, Manner::S3Romans | Manner::S4Vikings);
        assert!(Manner::ALL.iter().all(|m| art(Kind::Charburner, *m).is_none() == has(m)));
        let lent: Vec<_> = s3::Building::ALL.iter().filter_map(|&b| own_for_s3(b)).collect();
        assert_eq!(lent.len(), 8);
        let romans = lent.iter().filter(|&&k| art(k, Manner::S2Romans).is_some());
        assert_eq!(romans.count(), 4);
        // Every people of Settlers III has all of them, from its game or from us.
        for (people, manner) in s3::People::ALL.iter().zip(peoples) {
            for &building in s3::Building::ALL {
                let Some(kind) = own_for_s3(building) else { continue };
                let theirs = s3::building(*people, building).is_some();
                assert!(theirs || art(kind, manner).is_some(), "{people:?} {building:?}");
            }
        }
        let names: Vec<_> = defines::BUILDING_TYPES.iter().filter_map(|(_, n)| own_for_s4(n)).collect();
        assert_eq!(names.len(), 10 + 12);
        assert_eq!(own_for_s4("BUILDING_EYECATCHER12"), Some(Kind::Ornament(12)));
        assert_eq!(own_for_s4("BUILDING_EYECATCHER13"), None);
    }

    #[test]
    fn whatever_is_not_the_same_says_why() {
        fn check<T: Copy + std::fmt::Debug>(equal: Equal<T>) {
            assert!(matches!(equal, Same(_)) || !equal.note().is_empty(), "{equal:?}");
        }
        for tribe in Tribe::ALL {
            Building::every().for_each(|b| check(building_s4(b, tribe)));
            Job::ALL.iter().for_each(|&j| check(job_s4(j, tribe)));
            Good::ALL.iter().for_each(|&g| check(good_s4(g, tribe)));
        }
        for people in s3::People::ALL {
            Building::every().for_each(|b| check(building_s3(b, *people)));
        }
        Job::ALL.iter().for_each(|&j| check(job_s3(j)));
        Good::ALL.iter().for_each(|&g| check(good_s3(g)));
    }
}
