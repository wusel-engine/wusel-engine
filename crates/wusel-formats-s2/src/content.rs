// Copyright (C) 2005 - 2026 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! What is where in the game's archives: numbers of the pictures and sounds
//! that a renderer and an interface need.
//!
//! All archives named here are drawn with the colours of [`PALETTE`]; the
//! terrain textures have their own ([`crate::terrain::Textures::palettes`]).
//! A shadow has its own entry; draw it at the same place as its picture.
//! Some entries are empty (a mine has no door, a few shadows are missing):
//! skip them.
//! Tables that depend on a direction use the order of
//! [`crate::bob::Direction`].

/// Colours of everything but the terrain and full-screen pictures.
pub const PALETTE: &str = "GFX/PALETTE/PAL5.BBM";
/// Overlay sets: the numbers in [`Job::bob_set`].
pub const JOBS_BOB: &str = "DATA/BOBS/JOBS.BOB";
/// Settlers carrying goods. Overlay sets: [`Good::carrier_set`].
pub const CARRIER_BOB: &str = "DATA/BOBS/CARRIER.BOB";
/// Settlers at work and fighting soldiers.
pub const WORK_ARCHIVE: &str = "DATA/CBOB/ROM_BOBS.LST";
/// Carrier in a boat: direction * 8 + step.
pub const BOAT_ARCHIVE: &str = "DATA/BOBS/BOAT.LST";
/// See [`ship`].
pub const SHIP_ARCHIVE: &str = "DATA/BOOT_Z.LST";
/// See [`io`].
pub const IO_ARCHIVE: &str = "DATA/IO/IO.DAT";
/// Window frames, cursors and fonts, see [`resource`].
pub const RESOURCE_ARCHIVE: &str = "DATA/RESOURCE.DAT";
/// Sounds of the Gold Edition, see [`sound`].
pub const SOUND_ARCHIVE: &str = "DATA/SOUNDDAT/SOUND.LST";

/// A picture and the shadow that belongs to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sprite {
    pub picture: usize,
    pub shadow: Option<usize>,
}

const fn sprite(picture: usize, shadow: usize) -> Sprite {
    Sprite { picture, shadow: Some(shadow) }
}

/// Where a map object's picture is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MapPicture {
    /// In the landscape's archive ([`crate::terrain::Landscape::map_file`]).
    Map(usize),
    /// In [`mission_file`]`(file)`.
    Mission { file: usize, index: usize },
    /// The number of the object in the worlds of Settlers I.
    First(usize),
}

impl MapPicture {
    /// Number of the shadow. Not every picture has one.
    pub fn shadow(self) -> usize {
        match self {
            Self::Map(n) => n + 100,
            Self::Mission { index, .. } => index + 1,
            Self::First(n) => n + 250,
        }
    }
}

/// Archives with the additional map objects of the campaign, 0-5.
pub fn mission_file(file: usize) -> String {
    format!("DATA/MIS{file}BOBS.LST")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Nation {
    Romans,
    Vikings,
    Japanese,
    Africans,
}

impl Nation {
    /// In the order of the numbers in the game's files.
    pub const ALL: [Self; 4] = [Self::Romans, Self::Vikings, Self::Japanese, Self::Africans];

    /// Buildings, flags and border stones, see [`nation`].
    pub fn file(self, winter: bool) -> &'static str {
        match (self, winter) {
            (Self::Romans, false) => "DATA/MBOB/ROM_Z.LST",
            (Self::Vikings, false) => "DATA/MBOB/VIK_Z.LST",
            (Self::Japanese, false) => "DATA/MBOB/JAP_Z.LST",
            (Self::Africans, false) => "DATA/MBOB/AFR_Z.LST",
            (Self::Romans, true) => "DATA/MBOB/WROM_Z.LST",
            (Self::Vikings, true) => "DATA/MBOB/WVIK_Z.LST",
            (Self::Japanese, true) => "DATA/MBOB/WJAP_Z.LST",
            (Self::Africans, true) => "DATA/MBOB/WAFR_Z.LST",
        }
    }

    /// Where [`map::harbor_light`] burns on the harbour building.
    pub fn harbor_light(self) -> Option<(i16, i16)> {
        match self {
            Self::Romans => Some((8, -115)),
            Self::Vikings => Some((5, -80)),
            Self::Japanese => None,
            Self::Africans => Some((36, -51)),
        }
    }

    /// Small pictures of the buildings for windows, by building number.
    pub fn icon_file(self) -> &'static str {
        match self {
            Self::Romans => "DATA/MBOB/ROM_ICON.LST",
            Self::Vikings => "DATA/MBOB/VIK_ICON.LST",
            Self::Japanese => "DATA/MBOB/JAP_ICON.LST",
            Self::Africans => "DATA/MBOB/AFR_ICON.LST",
        }
    }
}

/// The space a building needs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Size {
    Hut,
    House,
    Castle,
    Mine,
    Harbor,
}

/// The numbers are those of the pictures. The game has none for those of
/// [`Self::EXTRA`]: see [`crate::extra`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[repr(u8)]
pub enum Building {
    Headquarters = 0,
    Barracks = 1,
    Guardhouse = 2,
    Skinner = 3,
    Watchtower = 4,
    Vineyard = 5,
    Winery = 6,
    Temple = 7,
    Tannery = 8,
    Fortress = 9,
    GraniteMine = 10,
    CoalMine = 11,
    IronMine = 12,
    GoldMine = 13,
    LookoutTower = 14,
    LeatherWorks = 15,
    Catapult = 16,
    Woodcutter = 17,
    Fishery = 18,
    Quarry = 19,
    Forester = 20,
    Slaughterhouse = 21,
    Hunter = 22,
    Brewery = 23,
    Armory = 24,
    Metalworks = 25,
    IronSmelter = 26,
    Charburner = 27,
    PigFarm = 28,
    Storehouse = 29,
    Mill = 31,
    Bakery = 32,
    Sawmill = 33,
    Mint = 34,
    Well = 35,
    Shipyard = 36,
    Farm = 37,
    DonkeyBreeding = 38,
    Harbor = 39,
}

impl Building {
    /// The game's own.
    #[rustfmt::skip]
    pub const ALL: [Self; 32] = [
        Self::Headquarters, Self::Barracks, Self::Guardhouse, Self::Watchtower,
        Self::Fortress, Self::GraniteMine, Self::CoalMine, Self::IronMine,
        Self::GoldMine, Self::LookoutTower, Self::Catapult, Self::Woodcutter,
        Self::Fishery, Self::Quarry, Self::Forester, Self::Slaughterhouse,
        Self::Hunter, Self::Brewery, Self::Armory, Self::Metalworks,
        Self::IronSmelter, Self::PigFarm, Self::Storehouse, Self::Mill,
        Self::Bakery, Self::Sawmill, Self::Mint, Self::Well,
        Self::Shipyard, Self::Farm, Self::DonkeyBreeding, Self::Harbor,
    ];

    /// Those of the addons of Return to the Roots.
    #[rustfmt::skip]
    pub const EXTRA: [Self; 7] = [
        Self::Skinner, Self::Vineyard, Self::Winery, Self::Temple, Self::Tannery,
        Self::LeatherWorks, Self::Charburner,
    ];

    pub fn every() -> impl Iterator<Item = Self> {
        Self::ALL.into_iter().chain(Self::EXTRA)
    }

    pub fn size(self) -> Size {
        match self as u8 {
            0 | 5 | 7 | 9 | 27 | 28 | 37 | 38 => Size::Castle,
            10..=13 => Size::Mine,
            39 => Size::Harbor,
            1..=3 | 14 | 17..=20 | 22 | 35 => Size::Hut,
            _ => Size::House,
        }
    }

    /// The finished building.
    pub fn sprite(self) -> Sprite {
        let n = 250 + self as usize * 5;
        sprite(n, n + 1)
    }

    /// The building's frame while it is built. The headquarters is never
    /// built; its frame is in [`mission_file`]`(0)`, see
    /// [`HEADQUARTERS_SKELETON`].
    pub fn skeleton(self) -> Option<Sprite> {
        let n = 252 + self as usize * 5;
        (self != Self::Headquarters).then(|| sprite(n, n + 1))
    }

    /// The open door, drawn over the building at the same place. Mines,
    /// harbours and some nations' other buildings have none.
    pub fn door(self) -> usize {
        254 + self as usize * 5
    }

    /// How far below the building's point its door is. The door lies on the
    /// line from the building to its flag, which gives the x position.
    pub fn door_y(self, nation: Nation) -> i8 {
        DOORS[nation as usize][crate::extra::like(self, nation) as usize]
    }

    /// Position of the sign for stopped production ([`map::STOP_SIGN`]).
    pub fn sign(self, nation: Nation) -> (i8, i8) {
        SIGNS[nation as usize][crate::extra::like(self, nation) as usize]
    }

    /// Kind of smoke for [`map::smoke`] while it works, and its position.
    pub fn smoke(self, nation: Nation) -> Option<(usize, (i8, i8))> {
        SMOKE[nation as usize]
            .iter()
            .find(|s| s.0 == crate::extra::like(self, nation) as u8)
            .map(|s| (s.1 as usize, (s.2, s.3)))
    }
}

/// In [`mission_file`]`(0)`.
pub const HEADQUARTERS_SKELETON: Sprite = sprite(6, 7);

/// Pictures in [`Nation::file`].
pub mod nation {
    use super::{Sprite, sprite};

    /// Has player colours.
    pub const BORDER_STONE: Sprite = sprite(0, 1);
    /// The sign while the ground is levelled.
    pub const SITE_SIGN: Sprite = sprite(450, 451);
    /// The stone before anything is built.
    pub const SITE_STONE: Sprite = sprite(455, 456);

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Flag {
        Normal,
        /// On a road for donkeys.
        Large,
        Water,
    }

    /// `step` 0-7. Has player colours.
    pub fn flag(kind: Flag, step: usize) -> Sprite {
        let n = 100 + 20 * kind as usize + step % 8;
        sprite(n, n + 10)
    }

    /// The turning sails of the mill, `step` 0-7.
    pub fn mill_sails(step: usize) -> Sprite {
        let n = 250 + 5 * (42 + step % 8);
        sprite(n, n + 1)
    }

    /// Fire on the harbour building, `step` 0-7. Only Romans and Japanese
    /// have it; see also [`super::Nation::harbor_light`].
    pub fn harbor_fire(step: usize) -> usize {
        500 + 5 * (step % 8)
    }
}

/// `kind` 0-8 (which plant it is depends on the landscape) and `phase` as in
/// [`crate::map::Object::Tree`]: 0-7 swaying, 8-10 growing, 11-13 falling,
/// 14 lying on the ground. Kind 5 only has the phases 0-7.
pub fn tree(kind: u8, phase: u8) -> Sprite {
    let n = 200 + kind as usize * 15 + phase.min(14) as usize;
    sprite(n, n + 150)
}

/// `kind` 0-1, `size` 0-5.
pub fn granite(kind: u8, size: u8) -> Sprite {
    let n = 516 + kind as usize * 6 + size.min(5) as usize;
    sprite(n, n + 100)
}

/// `kind` 0-1, `size` 0-3 (ripe).
pub fn grain(kind: u8, size: u8) -> Sprite {
    let n = 532 + kind as usize * 5 + size.min(3) as usize;
    sprite(n, n + 100)
}

/// Pictures in the landscape's archive that are the same in all landscapes.
pub mod map {
    use super::{Sprite, sprite};
    use crate::map::Resource;

    pub const SELECTED: usize = 20;
    pub const ROAD_POINT: usize = 21;
    pub const CURSOR: usize = 22;
    pub const MINIMAP_BUTTON: usize = 23;
    pub const CURSOR_FLAG: usize = 40;
    pub const CURSOR_MINE: usize = 41;
    pub const CURSOR_HUT: usize = 42;
    pub const CURSOR_HOUSE: usize = 43;
    pub const CURSOR_CASTLE: usize = 44;
    pub const CURSOR_HARBOR: usize = 45;
    pub const STOP_SIGN: usize = 46;
    pub const SITE_FLAG: usize = 50;
    /// Next point of a new road: 60 flat, 61-63 ever steeper up, 64-66 down.
    pub const ROAD_SLOPES: usize = 60;
    pub const ROAD_BACK: usize = 67;
    /// What is left of a felled tree.
    pub const STUMP: usize = 531;
    /// A harvested field; the one of the other kind is five further.
    pub const CUT_FIELD: usize = 536;
    /// Its colours 248-251 move.
    pub const GATEWAY: Sprite = sprite(561, 661);
    /// What a fire leaves of a small building and of a large one.
    pub const RUINS: [usize; 2] = [2524, 2525];
    pub const CATAPULT_STONE: Sprite = sprite(3100, 3101);
    /// Behind the icons of goods and jobs in windows.
    pub const ICON_BACKGROUND: usize = 2298;
    pub const COUNT_BACKGROUND: usize = 2299;

    /// What can be built at a point.
    pub fn site(size: super::Size) -> usize {
        match size {
            super::Size::Hut => 51,
            super::Size::House => 52,
            super::Size::Castle => 53,
            super::Size::Mine => 54,
            super::Size::Harbor => 55,
        }
    }

    /// The geologist's sign; `amount` 0-7 is that of the map.
    pub fn resource_sign(found: Option<(Resource, u8)>) -> Sprite {
        let of = |n: usize, amount: u8| n + (amount as usize / 3).min(2);
        let n = match found {
            Some((Resource::Iron, a)) => of(680, a),
            Some((Resource::Gold, a)) => of(683, a),
            Some((Resource::Coal, a)) => of(686, a),
            Some((Resource::Granite, a)) => of(689, a),
            Some((Resource::Water, _)) => 692,
            _ => 695,
        };
        sprite(n, 700)
    }

    /// `kind` 1-4 from [`super::Building::smoke`], `step` 0-7. The game
    /// draws it see-through.
    pub fn smoke(kind: usize, step: usize) -> usize {
        692 + kind * 8 + step % 8
    }

    /// A burning building, `step` 0-7.
    pub fn fire(large: bool, step: usize) -> Sprite {
        let n = 2500 + large as usize * 8 + step % 8;
        sprite(n, n + 30)
    }

    /// Fire on harbour buildings, `step` 0-7; for its position see
    /// [`super::Nation::harbor_light`].
    pub fn harbor_light(step: usize) -> usize {
        740 + step % 8
    }

    /// Shadow of a walking settler.
    pub fn figure_shadow(dir: crate::bob::Direction, step: usize) -> usize {
        900 + dir as usize * 8 + step % 8
    }

    pub fn donkey(dir: crate::bob::Direction, step: usize) -> Sprite {
        sprite(2000 + dir as usize * 8 + step % 8, 2048 + dir as usize % 3)
    }

    /// Rank of a soldier 0-4.
    pub fn rank_icon(rank: usize) -> usize {
        2321 + rank.min(4)
    }
}

/// Pictures of an animal in the landscape's archive.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AnimalPictures {
    walking: usize,
    shadow: Option<usize>,
    /// The animal after the hunter shot it.
    pub dead: Option<Sprite>,
    /// Steps of the walking animation.
    pub steps: usize,
}

impl AnimalPictures {
    const fn new(walking: usize, shadow: usize, dead: usize, dead_shadow: usize, steps: usize) -> Self {
        const fn some(n: usize) -> Option<usize> {
            if n == 0 { None } else { Some(n) }
        }
        let dead = match some(dead) {
            Some(picture) => Some(Sprite { picture, shadow: some(dead_shadow) }),
            None => None,
        };
        Self { walking, shadow: some(shadow), dead, steps }
    }

    pub fn walking(&self, dir: crate::bob::Direction, step: usize) -> Sprite {
        // The duck has one shadow for all directions.
        let turn = if self.steps == 1 { 0 } else { dir as usize };
        Sprite {
            picture: self.walking + dir as usize * self.steps + step % self.steps,
            shadow: self.shadow.map(|s| s + turn),
        }
    }
}

pub const POLAR_BEAR: AnimalPictures = AnimalPictures::new(1600, 0, 1648, 1649, 8);
pub const WHITE_RABBIT: AnimalPictures = AnimalPictures::new(1700, 0, 1736, 1737, 6);
pub const GREY_RABBIT: AnimalPictures = AnimalPictures::new(1740, 0, 1776, 1777, 6);
pub const FOX: AnimalPictures = AnimalPictures::new(1800, 1840, 1836, 0, 6);
pub const STAG: AnimalPictures = AnimalPictures::new(1850, 1900, 1898, 0, 8);
pub const DEER: AnimalPictures = AnimalPictures::new(1910, 1960, 1958, 0, 8);
pub const DUCK: AnimalPictures = AnimalPictures::new(1970, 1976, 0, 0, 1);
pub const SHEEP: AnimalPictures = AnimalPictures::new(2060, 0, 2072, 2073, 2);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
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
    // Of the addons.
    Grapes,
    Wine,
    Skins,
    Leather,
    Armor,
}

impl Good {
    /// The game's own.
    #[rustfmt::skip]
    pub const ALL: [Self; 35] = [
        Self::Beer, Self::Tongs, Self::Hammer, Self::Axe, Self::Saw, Self::PickAxe,
        Self::Shovel, Self::Crucible, Self::RodAndLine, Self::Scythe,
        Self::WaterEmpty, Self::Water, Self::Cleaver, Self::RollingPin, Self::Bow,
        Self::Boat, Self::Sword, Self::Iron, Self::Flour, Self::Fish, Self::Bread,
        Self::ShieldRomans, Self::Wood, Self::Boards, Self::Stones,
        Self::ShieldVikings, Self::ShieldAfricans, Self::Grain, Self::Coins,
        Self::Gold, Self::IronOre, Self::Coal, Self::Meat, Self::Ham,
        Self::ShieldJapanese,
    ];

    /// Those of the addons of Return to the Roots. The game has no pictures of them: ask
    /// [`crate::extra::good`] first.
    pub const EXTRA: [Self; 5] =
        [Self::Grapes, Self::Wine, Self::Skins, Self::Leather, Self::Armor];

    pub fn every() -> impl Iterator<Item = Self> {
        Self::ALL.into_iter().chain(Self::EXTRA)
    }

    /// Lying at a flag; in the landscape's archive, like the next two.
    pub fn at_flag(self) -> usize {
        2200 + self as usize
    }

    pub fn icon(self) -> usize {
        2250 + self as usize
    }

    pub fn on_donkey(self) -> usize {
        2350 + self as usize
    }

    /// Overlay set in [`CARRIER_BOB`].
    pub fn carrier_set(self) -> usize {
        match self {
            Self::ShieldJapanese => Self::ShieldRomans as usize,
            good => good as usize,
        }
    }
}

/// The numbers are those of the icons.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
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
    Planer,
    Private,
    PrivateFirstClass,
    Sergeant,
    Officer,
    General,
    Geologist,
    Shipwright,
    Scout,
    // Of the addons. (Two numbers are left out: donkeys and boatmen.)
    CharBurner = 31,
    Winegrower,
    Vintner,
    TempleServant,
    Skinner,
    Tanner,
    LeatherWorker,
}

impl Job {
    /// The game's own.
    #[rustfmt::skip]
    pub const ALL: [Self; 29] = [
        Self::Helper, Self::Woodcutter, Self::Fisher, Self::Forester,
        Self::Carpenter, Self::Stonemason, Self::Hunter, Self::Farmer,
        Self::Miller, Self::Baker, Self::Butcher, Self::Miner, Self::Brewer,
        Self::PigBreeder, Self::DonkeyBreeder, Self::IronFounder, Self::Minter,
        Self::Metalworker, Self::Armorer, Self::Builder, Self::Planer,
        Self::Private, Self::PrivateFirstClass, Self::Sergeant, Self::Officer,
        Self::General, Self::Geologist, Self::Shipwright, Self::Scout,
    ];

    /// Those of the addons of Return to the Roots.
    #[rustfmt::skip]
    pub const EXTRA: [Self; 7] = [
        Self::CharBurner, Self::Winegrower, Self::Vintner, Self::TempleServant, Self::Skinner,
        Self::Tanner, Self::LeatherWorker,
    ];

    pub fn every() -> impl Iterator<Item = Self> {
        Self::ALL.into_iter().chain(Self::EXTRA)
    }

    /// Himself, or who he looks like if the game has no pictures of him.
    pub fn like(self) -> Self {
        crate::extra::job(self).map_or(self, |j| j.0)
    }

    /// In the landscape's archive.
    pub fn icon(self) -> usize {
        2300 + self.like() as usize
    }

    /// Overlay set in [`JOBS_BOB`] and whether the body is the fat one.
    pub fn bob_set(self, nation: Nation) -> (usize, bool) {
        let own = nation as usize * 6;
        let like = self.like();
        let set = match like {
            Self::Helper => 0,
            Self::Woodcutter => 5,
            Self::Fisher => 12,
            Self::Forester => 8,
            Self::Carpenter => 6,
            Self::Stonemason => 7,
            Self::Hunter => 20,
            Self::Farmer => 13,
            Self::Miller => 16,
            Self::Baker => 17,
            Self::Butcher => 15,
            Self::Miner => 10,
            Self::Brewer => 3,
            Self::PigBreeder => 14,
            Self::DonkeyBreeder => 24,
            Self::IronFounder => 11,
            Self::Minter => 9,
            Self::Metalworker => 18,
            Self::Armorer => 4,
            Self::Builder => 23,
            Self::Planer => 22,
            Self::Private => 30 + own,
            Self::PrivateFirstClass => 31 + own,
            Self::Sergeant => 32 + own,
            Self::Officer => 33 + own,
            Self::General => 34 + own,
            Self::Geologist => 26,
            Self::Shipwright => 25,
            Self::Scout => 35 + own,
            // Nobody looks like one of these.
            Self::CharBurner
            | Self::Winegrower
            | Self::Vintner
            | Self::TempleServant
            | Self::Skinner
            | Self::Tanner
            | Self::LeatherWorker => 0,
        };
        let fat = matches!(like, Self::Miller | Self::Baker | Self::Brewer | Self::Armorer);
        (set, fat)
    }
}

/// Pictures in [`SHIP_ARCHIVE`].
pub mod ship {
    use super::{Sprite, sprite};
    use crate::bob::Direction;

    pub fn waiting(dir: Direction) -> Sprite {
        let n = dir as usize * 2;
        sprite(n, n + 1)
    }

    pub fn sailing(dir: Direction) -> Sprite {
        let n = 12 + dir as usize * 2;
        sprite(n, n + 1)
    }

    /// Goods on deck, drawn over the ship.
    pub fn load(dir: Direction) -> usize {
        30 + dir as usize
    }

    /// `step` 0-5. Has player colours.
    pub fn flag(step: usize) -> usize {
        40 + step % 6
    }
}

/// Pictures in [`IO_ARCHIVE`]; both editions have the same.
pub mod io {
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum ButtonColor {
        Grey,
        Red,
        Green,
        LightGreen,
        LightRed,
        Bricks,
    }

    /// Texture of a button's face, to be repeated.
    pub fn button(color: ButtonColor, highlighted: bool) -> usize {
        color as usize * 2 + !highlighted as usize
    }

    /// Texture of a button's edge.
    pub fn button_edge(color: ButtonColor) -> usize {
        12 + color as usize
    }

    pub const TAB_BUILD: usize = 18;
    pub const REMOVE_ROAD: usize = 19;
    pub const GEOLOGIST: usize = 20;
    pub const DEMOLISH: usize = 23;
    pub const ATTACK: usize = 25;
    pub const TRUMPETER: usize = 27;
    pub const SOLDIERS_WEAK: usize = 30;
    pub const SOLDIERS_STRONG: usize = 31;
    pub const YES: usize = 32;
    pub const UP: usize = 33;
    pub const DOWN: usize = 34;
    pub const OBSERVE: usize = 36;
    pub const NO: usize = 40;
    pub const FOLLOW: usize = 43;
    pub const SET_FLAG: usize = 44;
    pub const SAVE: usize = 47;
    pub const LOAD: usize = 48;
    pub const MAP: usize = 50;
    pub const NEW_MESSAGE: usize = 59;
    pub const NO_MESSAGE: usize = 62;
    pub const BUILD_ROAD: usize = 65;
    pub const TAB_HUTS: usize = 67;
    pub const TAB_HOUSES: usize = 68;
    pub const TAB_CASTLES: usize = 69;
    pub const TAB_FLAG: usize = 70;
    pub const TAB_MINES: usize = 76;
    pub const NOTE: usize = 79;
    pub const BUILDING_HELP: usize = 83;
    pub const NEXT_PAGE: usize = 84;
    pub const BUILD_WATERWAY: usize = 95;
    pub const SCOUT: usize = 96;
    pub const FIRST: usize = 102;
    pub const PREVIOUS: usize = 103;
    pub const NEXT: usize = 104;
    pub const LAST: usize = 105;
    pub const GO_TO_PLACE: usize = 107;
    pub const STOP_ROAD: usize = 110;
    pub const SOUND_ON: usize = 114;
    pub const SOUND_OFF: usize = 115;
    pub const MUSIC_ON: usize = 116;
    pub const MUSIC_OFF: usize = 117;
    pub const HOURGLASS: usize = 131;
    pub const TOOLS: usize = 137;
    pub const MORE: usize = 138;
    pub const LESS: usize = 139;
    /// Seven kinds of statistics, 167-173.
    pub const STATISTICS: usize = 167;
    pub const SEA_ATTACK: usize = 177;
    pub const SHOW_NAMES: usize = 179;
    pub const SHOW_PRODUCTIVITY: usize = 180;
    /// The same picture: to the headquarters.
    pub const HOME: usize = 180;
    /// Six directions a ship can explore, 181-186.
    pub const SHIP_DIRECTIONS: usize = 181;
    pub const DEFAULTS: usize = 191;
    pub const MAIN_MENU: usize = 192;
    pub const STOCK: usize = 214;
    pub const SHIP: usize = 218;
    pub const BOAT: usize = 219;
    pub const HELP: usize = 225;
    /// Pictures of the computer players, 251-263.
    pub const PORTRAITS: usize = 251;
}

/// Names of entries in [`RESOURCE_ARCHIVE`]. The editions have them in
/// different places: look them up with [`crate::Archive::find`].
pub mod resource {
    pub const FONT_SMALL: &str = "font09";
    pub const FONT_MEDIUM: &str = "font11";
    pub const FONT_LARGE: &str = "font14";
    pub const CURSOR: &str = "handa";
    pub const CURSOR_PRESSED: &str = "handb";
    /// While the map is moved.
    pub const CURSOR_SCROLL: &str = "handc";
    /// Background of a window, to be repeated.
    pub const WINDOW_BACKGROUND: &str = "patter01";
    pub const TITLE: &str = "titlepas";
    pub const TITLE_ACTIVE: &str = "titleact";
    pub const TITLE_SELECTED: &str = "titleslc";
    pub const FRAME_LEFT: &str = "leftfram";
    pub const FRAME_RIGHT: &str = "rghtfram";
    pub const FRAME_BOTTOM: &str = "bottfram";
    pub const CORNER_LEFT: &str = "leftbord";
    pub const CORNER_RIGHT: &str = "rghtbord";
}

/// Entries of [`SOUND_ARCHIVE`], 51-114 with gaps.
pub mod sound {
    pub const BREWER: usize = 51;
    pub const ARMORER: usize = 52;
    pub const WOODCUTTER: usize = 53;
    pub const CARPENTER: usize = 54;
    pub const STONEMASON: usize = 56;
    pub const FORESTER: usize = 57;
    pub const FURNACE: usize = 58;
    pub const MINER: usize = 59;
    pub const FISHER: usize = 62;
    pub const FARMER: usize = 64;
    pub const PIGS: usize = 65;
    pub const BUTCHER: usize = 66;
    pub const BAKER: usize = 68;
    pub const HAMMER_KNEELING: usize = 72;
    pub const HUNTER: usize = 74;
    pub const SHOVEL: usize = 76;
    pub const MILLER: usize = 77;
    pub const HAMMER: usize = 78;
    pub const WELL: usize = 82;
    pub const CARRIER: usize = 84;
    pub const TREE_FALLS: usize = 85;
    pub const PIG_BREEDER: usize = 86;
    /// Five birds, 87-91.
    pub const BIRDS: usize = 87;
    pub const FIRE: usize = 96;
    /// Four sounds: 101 and 103-105.
    pub const FIGHT: [usize; 4] = [101, 103, 104, 105];
    pub const GEOLOGIST_FOUND: usize = 107;
    pub const FANFARE: usize = 110;
    pub const PIN_WINDOW: usize = 111;
    pub const CLICK: usize = 112;
    pub const FOLD_WINDOW: usize = 113;
    pub const PIGEON: usize = 114;
}

/// Samples per second of a sound in [`SOUND_ARCHIVE`], which has no headers.
pub fn sound_rate(index: usize) -> u32 {
    match index {
        78 | 94 => 6000,
        82 | 107 | 110 => 9000,
        104 => 6500,
        105 => 10025,
        _ => crate::sound::DEFAULT_RATE,
    }
}

#[rustfmt::skip]
const DOORS: [[i8; 40]; 4] = [
    [
        4, 6, 8, 11, 12, 8, 16, 4, 8, -3, 8, 8, 8, 8, 6, 8, 10, 12, 14, 12,
        9, 12, 12, 16, 19, 14, 16, 0, -8, 17, 0, 6, 9, 8, 14, 6, 4, -13, -8, 2,
    ],
    [
        10, 12, 11, 12, 11, -5, 9, 19, 17, 14, 9, 9, 9, 9, 4, 8, 10, 10, 10, 12,
        12, 19, 11, 13, 6, 11, 14, 0, -3, 11, 0, 9, 11, 10, 16, 0, 16, -6, -2, 10,
    ],
    [
        9, 1, 5, 9, 12, -6, 9, -4, 9, 7, 8, 8, 8, 8, 5, 13, 10, 9, 5, 3,
        9, 10, 3, 12, 10, 13, 7, 0, -8, 14, 0, 11, 10, 9, 11, 0, 15, -7, -5, 16,
    ],
    [
        5, 10, 13, 12, 10, 0, 11, 19, 4, 6, 8, 8, 8, 8, 6, 10, 10, 10, 12, 14,
        9, 5, 11, 19, 19, 12, 18, 0, -6, 19, 0, 12, 11, 6, 10, 0, 0, -1, 4, 13,
    ],
];

#[rustfmt::skip]
const SIGNS: [[(i8, i8); 40]; 4] = [
    [
        (0, 0), (15, -3), (14, -2), (13, -7), (0, 0), (36, -12), (-8, -8), (12, -19),
        (-6, -2), (20, -39), (15, -2), (26, 4), (21, 4), (21, 4), (0, 0), (-15, -8),
        (0, 0), (-29, -10), (0, 0), (-4, 4), (7, -20), (3, -13), (0, 0), (22, -8),
        (18, -11), (6, -14), (23, -10), (-28, -12), (35, -27), (0, 0), (0, 0), (2, -21),
        (15, -13), (11, -30), (23, -5), (10, -9), (0, -25), (41, -43), (-34, -19), (0, 0),
    ],
    [
        (0, 0), (-5, 0), (-5, 0), (-7, -4), (-7, -5), (-7, -32), (-10, -1), (-4, 5),
        (-7, 1), (17, -10), (20, 2), (20, 0), (20, -2), (20, 0), (0, 0), (-15, -8),
        (13, -5), (15, -6), (-7, 2), (17, -8), (-5, 0), (-3, 2), (-6, 0), (-7, 0),
        (-32, -2), (-13, -3), (-8, -2), (-22, -18), (-25, -8), (0, 0), (0, 0), (-8, -2),
        (-17, -4), (28, -16), (-1, 0), (8, -9), (16, -15), (-2, -25), (-29, -9), (0, 0),
    ],
    [
        (0, 0), (12, -10), (13, -10), (13, -1), (25, -22), (-26, -13), (-8, -8), (9, -10),
        (-6, 2), (10, -14), (20, -2), (12, -14), (14, -13), (13, -14), (0, 0), (4, -18),
        (0, 0), (-8, -6), (0, 0), (-13, -7), (14, -11), (15, -10), (-13, -7), (16, -11),
        (21, -3), (-6, -2), (14, -14), (-26, -17), (30, -25), (0, 0), (0, 0), (0, -22),
        (-30, -13), (35, -20), (13, -34), (19, -15), (-22, -10), (37, -13), (-15, -36), (0, 0),
    ],
    [
        (0, 0), (19, -4), (19, -3), (-14, -1), (23, -19), (22, -7), (-8, -10), (9, -24),
        (-16, -10), (29, -23), (-2, -15), (2, -13), (-5, -16), (-5, -15), (0, 0), (22, -6),
        (0, 0), (4, -16), (9, -12), (7, -10), (28, -18), (-6, -16), (-3, -15), (21, -11),
        (14, -7), (-14, -9), (11, -9), (-5, -24), (-18, -34), (0, 0), (0, 0), (3, -13),
        (13, -13), (-4, -20), (7, -14), (15, -4), (0, 0), (-22, -16), (-14, -8), (0, 0),
    ],
];

/// Building number, kind of smoke 1-4, position.
#[rustfmt::skip]
const SMOKE: [&[(u8, u8, i8, i8)]; 4] = [
    &[
        (23, 1, -26, -45), (24, 2, -36, -34), (26, 1, -16, -34), (32, 4, -15, -26), (34, 4, 20, -50),
    ],
    &[
        (17, 1, 2, -36), (18, 1, 4, -36), (19, 1, 0, -34), (20, 1, -5, -29), (21, 1, 7, -41),
        (22, 1, -6, -38), (23, 3, 5, -39), (24, 3, -23, -36), (25, 1, -9, -35), (26, 2, -2, -38),
        (28, 2, -30, -37), (32, 4, -21, -26), (33, 1, -11, -45), (34, 1, 16, -38), (37, 1, -17, -48),
        (38, 4, -27, -40),
    ],
    &[
        (24, 1, -22, -43), (32, 4, -30, -39), (34, 3, 18, -58),
    ],
    &[
        (19, 1, 3, -32), (24, 1, -32, -23), (25, 4, -26, -47), (26, 2, -20, -37), (32, 4, 27, -39),
        (34, 1, 17, -52),
    ],
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bob::Direction;

    #[test]
    fn numbers() {
        assert_eq!(Building::Headquarters.sprite(), sprite(250, 251));
        assert!(Building::Headquarters.skeleton().is_none());
        assert_eq!(Building::Harbor.door(), 449);
        assert_eq!(nation::flag(nation::Flag::Water, 9), sprite(141, 151));
        assert_eq!(tree(8, 14), sprite(334, 484));
        assert_eq!(granite(1, 5).picture + 1, 528);
        assert_eq!(Good::ALL[34], Good::ShieldJapanese);
        assert_eq!(Good::Ham as usize, 33);
        assert_eq!(Job::Scout as usize, 28);
        assert_eq!(Job::Scout.bob_set(Nation::Africans), (53, false));
        assert_eq!(FOX.walking(Direction::NorthEast, 7), sprite(1831, 1845));
        assert_eq!(DUCK.walking(Direction::NorthEast, 3), sprite(1975, 1976));
        assert_eq!(io::button(io::ButtonColor::Red, true), 2);
        assert_eq!(io::button(io::ButtonColor::Red, false), 3);
    }

    #[test]
    fn tables() {
        for (i, g) in Good::ALL.iter().enumerate() {
            assert_eq!(*g as usize, i);
        }
        for (i, j) in Job::ALL.iter().enumerate() {
            assert_eq!(*j as usize, i);
        }
        assert!(Building::ALL.windows(2).all(|b| (b[0] as u8) < b[1] as u8));
        for s in SMOKE.iter().flat_map(|s| s.iter()) {
            assert!((1..=4).contains(&s.1));
            assert!(Building::ALL.iter().any(|b| *b as u8 == s.0));
        }
    }
}
