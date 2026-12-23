// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! The fixed tables: goods, tools, jobs and buildings with their costs, workers, needs and
//! products. The order of the entries is the one of Return to the Roots, because many
//! decisions go through these lists from top to bottom.
//!
//! Entries marked "add-on" do not exist in the original game; they only appear when the
//! matching option is on (see [`crate::settings::Options`]).

use crate::table::Key;
use serde::{Deserialize, Serialize};

/// Number of [`Good`]s.
pub const GOODS: usize = 40;
/// Number of [`Job`]s.
pub const JOBS: usize = 38;
/// Number of [`BuildingType`]s.
pub const BUILDINGS: usize = 40;
/// Number of [`Tool`]s.
pub const TOOLS: usize = 12;
/// Ranks of soldiers.
pub const RANKS: usize = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Good {
    Beer,
    Tongs,
    Hammer,
    Axe,
    Saw,
    PickAxe,
    Shovel,
    Crucible,
    RodAndLine,
    Scythe,
    WaterEmpty,
    Water,
    Cleaver,
    RollingPin,
    Bow,
    Boat,
    Sword,
    Iron,
    Flour,
    Fish,
    Bread,
    /// The shield as it is counted; see [`Good::for_nation`] for the one that is drawn.
    ShieldRomans,
    Wood,
    Boards,
    Stones,
    ShieldVikings,
    ShieldAfricans,
    Grain,
    Coins,
    Gold,
    IronOre,
    Coal,
    Meat,
    Ham,
    ShieldJapanese,
    /// Add-on (wine).
    Grapes,
    /// Add-on (wine).
    Wine,
    /// Add-on (leather).
    Skins,
    /// Add-on (leather).
    Leather,
    /// Add-on (leather).
    Armor,
}

impl Good {
    #[rustfmt::skip]
    pub const ALL: [Self; GOODS] = [
        Self::Beer, Self::Tongs, Self::Hammer, Self::Axe, Self::Saw, Self::PickAxe, Self::Shovel,
        Self::Crucible, Self::RodAndLine, Self::Scythe, Self::WaterEmpty, Self::Water,
        Self::Cleaver, Self::RollingPin, Self::Bow, Self::Boat, Self::Sword, Self::Iron,
        Self::Flour, Self::Fish, Self::Bread, Self::ShieldRomans, Self::Wood, Self::Boards,
        Self::Stones, Self::ShieldVikings, Self::ShieldAfricans, Self::Grain, Self::Coins,
        Self::Gold, Self::IronOre, Self::Coal, Self::Meat, Self::Ham, Self::ShieldJapanese,
        Self::Grapes, Self::Wine, Self::Skins, Self::Leather, Self::Armor,
    ];

    /// All shields count as one good.
    pub fn counted(self) -> Self {
        match self {
            Self::ShieldVikings | Self::ShieldAfricans | Self::ShieldJapanese => Self::ShieldRomans,
            good => good,
        }
    }

    /// The good as this nation makes it: only shields differ.
    pub fn for_nation(self, nation: Nation) -> Self {
        match (self, nation) {
            (Self::ShieldRomans, Nation::Africans) => Self::ShieldAfricans,
            (Self::ShieldRomans, Nation::Japanese) => Self::ShieldJapanese,
            (Self::ShieldRomans, Nation::Vikings) => Self::ShieldVikings,
            (good, _) => good,
        }
    }

    /// Goods that can turn a helper into a worker.
    pub fn is_tool(self) -> bool {
        (Self::Tongs..=Self::Boat).contains(&self)
    }
}

impl Key for Good {
    fn key(self) -> usize {
        self as usize
    }
}

/// The tools that can be ordered at the metalworks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Tool {
    Tongs,
    Hammer,
    Axe,
    Saw,
    PickAxe,
    Shovel,
    Crucible,
    RodAndLine,
    Scythe,
    Cleaver,
    RollingPin,
    Bow,
}

impl Tool {
    #[rustfmt::skip]
    pub const ALL: [Self; TOOLS] = [
        Self::Tongs, Self::Hammer, Self::Axe, Self::Saw, Self::PickAxe, Self::Shovel,
        Self::Crucible, Self::RodAndLine, Self::Scythe, Self::Cleaver, Self::RollingPin, Self::Bow,
    ];

    pub fn good(self) -> Good {
        match self {
            Self::Tongs => Good::Tongs,
            Self::Hammer => Good::Hammer,
            Self::Axe => Good::Axe,
            Self::Saw => Good::Saw,
            Self::PickAxe => Good::PickAxe,
            Self::Shovel => Good::Shovel,
            Self::Crucible => Good::Crucible,
            Self::RodAndLine => Good::RodAndLine,
            Self::Scythe => Good::Scythe,
            Self::Cleaver => Good::Cleaver,
            Self::RollingPin => Good::RollingPin,
            Self::Bow => Good::Bow,
        }
    }
}

impl Key for Tool {
    fn key(self) -> usize {
        self as usize
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Job {
    Helper,
    Woodcutter,
    Fisher,
    Forester,
    Carpenter,
    Stonemason,
    Hunter,
    Farmer,
    Miller,
    Baker,
    Butcher,
    Miner,
    Brewer,
    PigBreeder,
    DonkeyBreeder,
    IronFounder,
    Minter,
    Metalworker,
    Armorer,
    Builder,
    Planner,
    Private,
    PrivateFirstClass,
    Sergeant,
    Officer,
    General,
    Geologist,
    Shipwright,
    Scout,
    PackDonkey,
    /// A helper with a boat; never stored, a warehouse counts both apart.
    BoatCarrier,
    /// Add-on (charburner).
    CharBurner,
    /// Add-on (wine).
    Winegrower,
    /// Add-on (wine).
    Vintner,
    /// Add-on (wine).
    TempleServant,
    /// Add-on (leather).
    Skinner,
    /// Add-on (leather).
    Tanner,
    /// Add-on (leather).
    LeatherWorker,
}

/// How a warehouse gets a worker it does not have.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Recruit {
    /// Not at all (soldiers, donkeys).
    Never,
    /// Any helper will do.
    Helper,
    /// A helper takes this tool.
    With(Good),
    /// Two of them.
    Both(Good, Good),
}

impl Recruit {
    /// The tools he takes.
    pub fn tools(self) -> impl Iterator<Item = Good> + Clone {
        let (a, b) = match self {
            Self::Never | Self::Helper => (None, None),
            Self::With(tool) => (Some(tool), None),
            Self::Both(a, b) => (Some(a), Some(b)),
        };
        a.into_iter().chain(b)
    }
}

/// What a job needs and how long its work steps take, in game frames.
#[derive(Clone, Copy, Debug)]
pub struct JobInfo {
    pub recruit: Recruit,
    /// The usual time; a match has its own in [`numbers`](crate::numbers).
    pub(crate) work: u32,
    /// Pause before the work, the usual one as well.
    pub(crate) wait1: u32,
    /// Pause after the work.
    pub(crate) wait2: u32,
}

/// Soldiers by rank, the weak ones first.
pub const SOLDIERS: [Job; RANKS] = [Job::Private, Job::PrivateFirstClass, Job::Sergeant, Job::Officer, Job::General];

impl Job {
    #[rustfmt::skip]
    pub const ALL: [Self; JOBS] = [
        Self::Helper, Self::Woodcutter, Self::Fisher, Self::Forester, Self::Carpenter,
        Self::Stonemason, Self::Hunter, Self::Farmer, Self::Miller, Self::Baker, Self::Butcher,
        Self::Miner, Self::Brewer, Self::PigBreeder, Self::DonkeyBreeder, Self::IronFounder,
        Self::Minter, Self::Metalworker, Self::Armorer, Self::Builder, Self::Planner,
        Self::Private, Self::PrivateFirstClass, Self::Sergeant, Self::Officer, Self::General,
        Self::Geologist, Self::Shipwright, Self::Scout, Self::PackDonkey, Self::BoatCarrier,
        Self::CharBurner, Self::Winegrower, Self::Vintner, Self::TempleServant, Self::Skinner,
        Self::Tanner, Self::LeatherWorker,
    ];

    /// The rank of a soldier, 0 to 4.
    pub fn rank(self) -> Option<usize> {
        SOLDIERS.iter().position(|&s| s == self)
    }

    pub fn is_soldier(self) -> bool {
        self.rank().is_some()
    }

    #[rustfmt::skip]
    pub fn info(self) -> JobInfo {
        use Recruit::{Helper, Never, With};
        let (recruit, work, wait1, wait2) = match self {
            Self::Helper => (Helper, 385, 190, 5),
            Self::Woodcutter => (With(Good::Axe), 148, 789, 5),
            Self::Fisher => (With(Good::RodAndLine), 129, 825, 5),
            Self::Forester => (With(Good::Shovel), 66, 304, 5),
            Self::Carpenter => (With(Good::Saw), 479, 96, 5),
            Self::Stonemason => (With(Good::PickAxe), 129, 825, 5),
            Self::Hunter => (With(Good::Bow), 0, 300, 5),
            Self::Farmer => (With(Good::Scythe), 117, 106, 5),
            Self::Miller => (Helper, 470, 95, 5),
            Self::Baker => (With(Good::RollingPin), 470, 94, 5),
            Self::Butcher => (With(Good::Cleaver), 478, 80, 5),
            Self::Miner => (With(Good::PickAxe), 583, 558, 5),
            Self::Brewer => (Helper, 530, 93, 5),
            Self::PigBreeder => (Helper, 390, 160, 5),
            Self::DonkeyBreeder => (Helper, 370, 278, 205),
            Self::IronFounder => (With(Good::Crucible), 950, 160, 5),
            Self::Minter => (With(Good::Crucible), 1050, 170, 5),
            Self::Metalworker => (With(Good::Tongs), 850, 400, 5),
            Self::Armorer => (With(Good::Hammer), 940, 170, 5),
            Self::Builder => (With(Good::Hammer), 0, 0, 5),
            Self::Planner => (With(Good::Shovel), 130, 0, 5),
            Self::Private | Self::PrivateFirstClass | Self::Sergeant | Self::Officer | Self::General
            | Self::PackDonkey | Self::BoatCarrier => (Never, 0, 0, 0),
            Self::Geologist => (With(Good::Hammer), 0, 0, 0),
            Self::Shipwright => (With(Good::Hammer), 1250, 100, 5),
            Self::Scout => (With(Good::Bow), 0, 0, 0),
            Self::CharBurner | Self::Winegrower => (With(Good::Shovel), 117, 106, 5),
            Self::Vintner => (Helper, 470, 95, 5),
            Self::TempleServant => (With(Good::Crucible), 470, 95, 5),
            Self::Skinner => (With(Good::Cleaver), 470, 95, 5),
            Self::Tanner => (With(Good::Saw), 470, 95, 5),
            Self::LeatherWorker => (With(Good::Tongs), 470, 95, 5),
        };
        JobInfo { recruit, work, wait1, wait2 }
    }
}

impl Key for Job {
    fn key(self) -> usize {
        self as usize
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Nation {
    Africans,
    Japanese,
    Romans,
    Vikings,
}

/// What a node allows, from worst to best. A mine is worth less than a hut, a harbour more
/// than a castle, and [`Quality::fits`] knows that they are not simply bigger or smaller.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize)]
pub enum Quality {
    #[default]
    Nothing,
    Flag,
    Mine,
    Hut,
    House,
    Castle,
    Harbor,
}

impl Quality {
    /// Can something that needs `need` stand on a place of this quality?
    pub fn fits(self, need: Self) -> bool {
        match need {
            Self::Nothing => true,
            Self::Flag => self != Self::Nothing,
            Self::Mine => self == Self::Mine,
            Self::Harbor => self == Self::Harbor,
            size => self >= size,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum BuildingType {
    Headquarters,
    Barracks,
    Guardhouse,
    /// Add-on (leather).
    Skinner,
    Watchtower,
    /// Add-on (wine).
    Vineyard,
    /// Add-on (wine).
    Winery,
    /// Add-on (wine).
    Temple,
    /// Add-on (leather).
    Tannery,
    Fortress,
    GraniteMine,
    CoalMine,
    IronMine,
    GoldMine,
    LookoutTower,
    /// Add-on (leather).
    LeatherWorks,
    Catapult,
    Woodcutter,
    Fishery,
    Quarry,
    Forester,
    Slaughterhouse,
    Hunter,
    Brewery,
    Armory,
    Metalworks,
    IronSmelter,
    /// Add-on (charburner).
    Charburner,
    PigFarm,
    Storehouse,
    /// A gap in the original list, never a building.
    Unused,
    Mill,
    Bakery,
    Sawmill,
    Mint,
    Well,
    Shipyard,
    Farm,
    DonkeyBreeder,
    HarborBuilding,
}

/// Which part of the rules a building belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Class {
    /// Headquarters, storehouse, harbour.
    Warehouse,
    Military,
    /// One worker, maybe goods in and out.
    Usual,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Product {
    Nothing,
    Good(Good),
    Job(Job),
    /// Counts as productive, but nothing is carried out (the forester's trees).
    Work,
}

/// One row of the building table.
#[derive(Clone, Copy, Debug)]
pub struct BuildingInfo {
    /// The usual costs; a match has its own in [`numbers`](crate::numbers).
    pub(crate) boards: u8,
    pub(crate) stones: u8,
    pub needs: Quality,
    pub job: Option<Job>,
    pub product: Product,
    /// Goods the building uses up.
    pub goods: &'static [Good],
    /// Room for each of them, usually.
    pub(crate) space: u8,
    /// `true`: one of each per work step. `false`: one of whatever there is most of.
    pub one_of_each: bool,
}

impl BuildingType {
    #[rustfmt::skip]
    pub const ALL: [Self; BUILDINGS] = [
        Self::Headquarters, Self::Barracks, Self::Guardhouse, Self::Skinner, Self::Watchtower,
        Self::Vineyard, Self::Winery, Self::Temple, Self::Tannery, Self::Fortress,
        Self::GraniteMine, Self::CoalMine, Self::IronMine, Self::GoldMine, Self::LookoutTower,
        Self::LeatherWorks, Self::Catapult, Self::Woodcutter, Self::Fishery, Self::Quarry,
        Self::Forester, Self::Slaughterhouse, Self::Hunter, Self::Brewery, Self::Armory,
        Self::Metalworks, Self::IronSmelter, Self::Charburner, Self::PigFarm, Self::Storehouse,
        Self::Unused, Self::Mill, Self::Bakery, Self::Sawmill, Self::Mint, Self::Well,
        Self::Shipyard, Self::Farm, Self::DonkeyBreeder, Self::HarborBuilding,
    ];

    pub fn class(self) -> Class {
        match self {
            Self::Headquarters | Self::Storehouse | Self::HarborBuilding => Class::Warehouse,
            Self::Barracks | Self::Guardhouse | Self::Watchtower | Self::Fortress => Class::Military,
            _ => Class::Usual,
        }
    }

    pub fn is_warehouse(self) -> bool {
        self.class() == Class::Warehouse
    }

    pub fn is_military(self) -> bool {
        self.class() == Class::Military
    }

    /// Does it hold land?
    pub fn holds_land(self) -> bool {
        self.is_military() || matches!(self, Self::Headquarters | Self::HarborBuilding)
    }

    /// Barracks 0, guardhouse 1, watchtower 2, fortress 3.
    pub(crate) fn size(self) -> usize {
        match self {
            Self::Barracks => 0,
            Self::Guardhouse => 1,
            Self::Watchtower => 2,
            _ => 3,
        }
    }

    /// The land it holds usually reaches this far, 0 for buildings that hold none.
    pub(crate) fn military_radius(self) -> u32 {
        match self {
            Self::Headquarters => HQ_RADIUS,
            Self::HarborBuilding => HARBOR_RADIUS,
            Self::Barracks => MILITARY_RADIUS[0],
            Self::Guardhouse => MILITARY_RADIUS[1],
            Self::Watchtower => MILITARY_RADIUS[2],
            Self::Fortress => MILITARY_RADIUS[3],
            _ => 0,
        }
    }

    pub fn is_mine(self) -> bool {
        matches!(self, Self::GraniteMine | Self::CoalMine | Self::IronMine | Self::GoldMine)
    }

    #[rustfmt::skip]
    pub fn info(self) -> BuildingInfo {
        use Good as G;
        use Quality::{Castle, Harbor, House, Hut, Mine};
        const FOOD: &[Good] = &[Good::Fish, Good::Meat, Good::Bread];
        const GOLD: &[Good] = &[Good::Coins];
        let made = |good| Product::Good(good);
        let none = Product::Nothing;
        // Boards, stones, place, worker, product, goods used, room for each good
        let (boards, stones, needs, job, product, goods, space): (_, _, _, _, _, &'static [Good], _) = match self {
            Self::Headquarters => (0, 0, Castle, None, none, &[], 6),
            Self::Barracks => (2, 0, Hut, Some(Job::Private), none, GOLD, 1),
            Self::Guardhouse => (2, 3, Hut, Some(Job::Private), none, GOLD, 2),
            Self::Skinner => (2, 0, Hut, Some(Job::Skinner), made(G::Skins), &[G::Ham], 3),
            Self::Watchtower => (3, 5, House, Some(Job::Private), none, GOLD, 4),
            Self::Vineyard => (4, 4, Castle, Some(Job::Winegrower), made(G::Grapes), &[G::Wood, G::Water], 6),
            Self::Winery => (2, 3, House, Some(Job::Vintner), made(G::Wine), &[G::Grapes], 6),
            Self::Temple => (4, 7, Castle, Some(Job::TempleServant), made(G::Gold), &[G::Wine, G::Meat, G::Bread], 6),
            Self::Tannery => (2, 2, House, Some(Job::Tanner), made(G::Leather), &[G::Skins, G::Boards], 6),
            Self::Fortress => (4, 7, Castle, Some(Job::Private), none, GOLD, 6),
            Self::GraniteMine => (4, 0, Mine, Some(Job::Miner), made(G::Stones), FOOD, 2),
            Self::CoalMine => (4, 0, Mine, Some(Job::Miner), made(G::Coal), FOOD, 2),
            Self::IronMine => (4, 0, Mine, Some(Job::Miner), made(G::IronOre), FOOD, 2),
            Self::GoldMine => (4, 0, Mine, Some(Job::Miner), made(G::Gold), FOOD, 2),
            Self::LookoutTower => (4, 0, Hut, Some(Job::Scout), none, &[], 6),
            Self::LeatherWorks => (2, 2, House, Some(Job::LeatherWorker), made(G::Armor), &[G::Leather], 6),
            Self::Catapult => (4, 2, House, Some(Job::Helper), none, &[G::Stones], 4),
            Self::Woodcutter => (2, 0, Hut, Some(Job::Woodcutter), made(G::Wood), &[], 6),
            Self::Fishery => (2, 0, Hut, Some(Job::Fisher), made(G::Fish), &[], 6),
            Self::Quarry => (2, 0, Hut, Some(Job::Stonemason), made(G::Stones), &[], 6),
            Self::Forester => (2, 0, Hut, Some(Job::Forester), Product::Work, &[], 6),
            Self::Slaughterhouse => (2, 2, House, Some(Job::Butcher), made(G::Meat), &[G::Ham], 6),
            Self::Hunter => (2, 0, Hut, Some(Job::Hunter), made(G::Meat), &[], 6),
            Self::Brewery => (2, 2, House, Some(Job::Brewer), made(G::Beer), &[G::Grain, G::Water], 6),
            Self::Armory => (2, 2, House, Some(Job::Armorer), made(G::Sword), &[G::Iron, G::Coal], 6),
            Self::Metalworks => (2, 2, House, Some(Job::Metalworker), made(G::Tongs), &[G::Iron, G::Boards], 6),
            Self::IronSmelter => (2, 2, House, Some(Job::IronFounder), made(G::Iron), &[G::IronOre, G::Coal], 6),
            Self::Charburner => (4, 3, Castle, Some(Job::CharBurner), made(G::Coal), &[G::Wood, G::Grain], 6),
            Self::PigFarm => (3, 3, Castle, Some(Job::PigBreeder), made(G::Ham), &[G::Grain, G::Water], 6),
            Self::Storehouse => (4, 3, House, None, none, &[], 6),
            Self::Unused => (0, 0, Quality::Nothing, None, none, &[], 6),
            Self::Mill => (2, 2, House, Some(Job::Miller), made(G::Flour), &[G::Grain], 6),
            Self::Bakery => (2, 2, House, Some(Job::Baker), made(G::Bread), &[G::Flour, G::Water], 6),
            Self::Sawmill => (2, 2, House, Some(Job::Carpenter), made(G::Boards), &[G::Wood], 6),
            Self::Mint => (2, 2, House, Some(Job::Minter), made(G::Coins), &[G::Gold, G::Coal], 6),
            Self::Well => (2, 0, Hut, Some(Job::Helper), made(G::Water), &[], 6),
            Self::Shipyard => (2, 3, House, Some(Job::Shipwright), made(G::Boat), &[G::Boards], 6),
            Self::Farm => (3, 3, Castle, Some(Job::Farmer), made(G::Grain), &[], 6),
            Self::DonkeyBreeder => (3, 3, Castle, Some(Job::DonkeyBreeder), Product::Job(Job::PackDonkey), &[G::Grain, G::Water], 6),
            Self::HarborBuilding => (4, 6, Harbor, None, none, &[], 6),
        };
        BuildingInfo { boards, stones, needs, job, product, goods, space, one_of_each: !self.is_mine() }
    }
}

impl Key for BuildingType {
    fn key(self) -> usize {
        self as usize
    }
}

/// Which building gets how much of a good by default: good, building, share. The
/// headquarters stands for all building sites. Food counts as fish.
#[rustfmt::skip]
pub const DISTRIBUTION: [(Good, BuildingType, u8); 29] = [
    (Good::Fish, BuildingType::GraniteMine, 3),
    (Good::Fish, BuildingType::CoalMine, 5),
    (Good::Fish, BuildingType::IronMine, 7),
    (Good::Fish, BuildingType::GoldMine, 10),
    (Good::Fish, BuildingType::Temple, 8),
    (Good::Grain, BuildingType::Mill, 5),
    (Good::Grain, BuildingType::PigFarm, 3),
    (Good::Grain, BuildingType::DonkeyBreeder, 2),
    (Good::Grain, BuildingType::Brewery, 3),
    (Good::Grain, BuildingType::Charburner, 3),
    (Good::Iron, BuildingType::Armory, 8),
    (Good::Iron, BuildingType::Metalworks, 4),
    (Good::Coal, BuildingType::Armory, 8),
    (Good::Coal, BuildingType::IronSmelter, 7),
    (Good::Coal, BuildingType::Mint, 10),
    (Good::Wood, BuildingType::Sawmill, 8),
    (Good::Wood, BuildingType::Charburner, 3),
    (Good::Wood, BuildingType::Vineyard, 2),
    (Good::Boards, BuildingType::Headquarters, 10),
    (Good::Boards, BuildingType::Metalworks, 4),
    (Good::Boards, BuildingType::Shipyard, 2),
    (Good::Boards, BuildingType::Tannery, 1),
    (Good::Water, BuildingType::Bakery, 6),
    (Good::Water, BuildingType::Brewery, 3),
    (Good::Water, BuildingType::PigFarm, 2),
    (Good::Water, BuildingType::DonkeyBreeder, 3),
    (Good::Water, BuildingType::Vineyard, 2),
    (Good::Ham, BuildingType::Slaughterhouse, 8),
    (Good::Ham, BuildingType::Skinner, 3),
];

/// Largest value of each military setting: share of recruits, strength of defenders, chance
/// of helping neighbours, share of attackers, then how full buildings are inland, in the
/// middle, near a harbour and at the border.
pub const MILITARY_SCALE: [u8; 8] = [10, 4, 4, 4, 10, 10, 10, 10];

/// The military settings a game starts with.
pub const MILITARY_DEFAULT: [u8; 8] = [10, 2, 4, 2, 1, 3, 10, 10];

/// Priorities of the tools (0 to 10) a game starts with, by [`Tool`].
pub const TOOLS_DEFAULT: [u8; TOOLS] = [1, 7, 4, 2, 5, 1, 3, 1, 2, 1, 2, 1];

/// Groups of goods that share one place in the transport order.
pub const TRANSPORT_GROUPS: usize = 15;

/// The transport group of each good; also the order the game starts with (0 goes first).
#[rustfmt::skip]
pub const TRANSPORT_GROUP: [u8; GOODS] = [
    2, 13, 13, 13, 13, 13, 13, 13, 13, 13, 11, 11, 13, 13, 13, 14, 1, 3, 12, 12,
    12, 1, 10, 8, 9, 1, 1, 12, 0, 4, 5, 6, 12, 12, 1, 12, 12, 7, 7, 1,
];

// The usual numbers. A match has its own, see [`numbers`](crate::numbers).

/// Radius of the land a military building takes, from barracks to fortress.
pub(crate) const MILITARY_RADIUS: [u32; 4] = [8, 9, 10, 11];
/// What a colony holds from the landing on. Harbours that were built at home hold nothing.
pub(crate) const HARBOR_RADIUS: u32 = 4;
pub(crate) const HQ_RADIUS: u32 = 9;
/// Soldiers that fit in, from barracks to fortress.
pub(crate) const TROOPS: [u32; 4] = [2, 3, 6, 9];
/// How far military buildings see beyond their border.
pub(crate) const SIGHT_MILITARY: u32 = 3;
/// So much farther in a match with guests: their land may reach farther around a building than
/// an own barracks sees, and what cannot be seen cannot be attacked.
pub(crate) const SIGHT_GUESTS: u32 = 4;
pub(crate) const SIGHT_LOOKOUT_TOWER: u32 = 20;
pub(crate) const SIGHT_SCOUT: u32 = 3;
pub(crate) const SIGHT_SOLDIER: u32 = 2;
pub(crate) const SIGHT_SHIP: u32 = 2;
pub(crate) const SIGHT_EXPLORATION_SHIP: u32 = 12;

/// Hit points of soldiers by rank.
pub(crate) const HIT_POINTS: [u8; RANKS] = [3, 4, 5, 6, 7];

/// Length of a game frame at normal speed in milliseconds.
pub const FRAME_MS: u32 = 50;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_are_in_order() {
        assert!(Good::ALL.iter().enumerate().all(|(i, &g)| g as usize == i));
        assert!(Job::ALL.iter().enumerate().all(|(i, &j)| j as usize == i));
        assert!(BuildingType::ALL.iter().enumerate().all(|(i, &b)| b as usize == i));
        assert!(Tool::ALL.iter().enumerate().all(|(i, &t)| t as usize == i));
    }

    #[test]
    fn every_group_has_a_good() {
        for group in 0..TRANSPORT_GROUPS as u8 {
            assert!(TRANSPORT_GROUP.contains(&group), "{group}");
        }
    }
}
