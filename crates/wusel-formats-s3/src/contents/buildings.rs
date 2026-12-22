// Ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
// Copyright (c) 2015 - 2018
// The original is under the MIT License, see NOTICE.md.

//! Pictures of the buildings of all four peoples (from JSettlers' building
//! description files).

use super::{Building, People, PictureRef};

#[derive(Debug, Clone, Copy)]
pub struct BuildingPictures {
    pub people: People,
    pub building: Building,
    /// Button of the user interface, smallest of three sizes.
    pub icon: PictureRef,
    /// The finished building. Further pictures are drawn over the first one:
    /// front walls of towers (in front of the garrison), parts of the store.
    pub finished: &'static [PictureRef],
    /// Skeleton shown first during construction; the finished pictures grow
    /// over it.
    pub skeleton: &'static [PictureRef],
}

const fn b(
    people: People,
    building: Building,
    icon: PictureRef,
    finished: &'static [PictureRef],
    skeleton: &'static [PictureRef],
) -> BuildingPictures {
    BuildingPictures {
        people,
        building,
        icon,
        finished,
        skeleton,
    }
}

const fn s(file: u8, sequence: u16, frame: u16) -> PictureRef {
    PictureRef::settler(file, sequence, frame)
}

const fn g(file: u8, index: u16) -> PictureRef {
    PictureRef::gui(file, index)
}

/// `None` when the people cannot build this type.
pub fn building(people: People, building: Building) -> Option<&'static BuildingPictures> {
    BUILDINGS
        .iter()
        .find(|b| b.people == people && b.building == building)
}

/// Sequence with the turning sails of the mill.
pub fn mill_sequence(people: People) -> (u8, u16) {
    (people.file(3), [15, 22, 21, 20][people as usize])
}

/// Sequence with the filling bowl of the drink offered to the gods.
pub fn manna_bowl_sequence(people: People) -> (u8, u16) {
    (people.file(3), [46, 47, 49, 49][people as usize])
}

/// Sequence with the molten metal running out of a smelter.
pub fn molten_metal_sequence(people: People, gold: bool) -> (u8, u16) {
    let (iron_seq, gold_seq) = match people {
        People::Amazon => (40, 39),
        People::Asian => (39, 38),
        People::Roman | People::Egyptian => (37, 36),
    };
    (people.file(3), if gold { gold_seq } else { iron_seq })
}

/// JSettlers does not have the halls for machines of war and the powder
/// maker's house; the third picture of a hall is its front, before a machine
/// that comes out. The files give the Amazons that of the Romans' hall, so it
/// is left out.
///
/// JSettlers names a third picture for the Amazons' small temple (43, 35, 2),
/// which the files do not have; it is left out.
#[rustfmt::skip]
pub static BUILDINGS: &[BuildingPictures] = &[
    b(People::Roman, Building::Stonecutter, g(14, 42), &[s(13, 3, 0)], &[s(13, 3, 1)]),
    b(People::Roman, Building::Forester, g(14, 3), &[s(13, 7, 0)], &[s(13, 7, 1)]),
    b(People::Roman, Building::Lumberjack, g(14, 0), &[s(13, 0, 0)], &[s(13, 0, 1)]),
    b(People::Roman, Building::Sawmill, g(14, 6), &[s(13, 1, 0)], &[s(13, 1, 1)]),
    b(People::Roman, Building::Coalmine, g(14, 51), &[s(13, 6, 0)], &[s(13, 6, 1)]),
    b(People::Roman, Building::Ironmine, g(14, 45), &[s(13, 4, 0)], &[s(13, 4, 1)]),
    b(People::Roman, Building::Goldmine, g(14, 48), &[s(13, 5, 0)], &[s(13, 5, 1)]),
    b(People::Roman, Building::Goldmelt, g(14, 21), &[s(13, 8, 0)], &[s(13, 8, 1)]),
    b(People::Roman, Building::Ironmelt, g(14, 24), &[s(13, 9, 0)], &[s(13, 9, 1)]),
    b(People::Roman, Building::Toolsmith, g(14, 30), &[s(13, 10, 0)], &[s(13, 10, 1)]),
    b(People::Roman, Building::Weaponsmith, g(14, 27), &[s(13, 11, 0)], &[s(13, 11, 1)]),
    b(People::Roman, Building::Farm, g(14, 69), &[s(13, 21, 0)], &[s(13, 21, 1)]),
    b(People::Roman, Building::PigFarm, g(14, 66), &[s(13, 20, 0)], &[s(13, 20, 1)]),
    b(People::Roman, Building::Mill, g(14, 15), &[s(13, 14, 0)], &[s(13, 14, 1)]),
    b(People::Roman, Building::Waterworks, g(14, 36), &[s(13, 19, 0)], &[s(13, 19, 1)]),
    b(People::Roman, Building::Slaughterhouse, g(14, 12), &[s(13, 13, 0)], &[s(13, 13, 1)]),
    b(People::Roman, Building::Baker, g(14, 39), &[s(13, 23, 0)], &[s(13, 23, 1)]),
    b(People::Roman, Building::Fisher, g(14, 18), &[s(13, 22, 0)], &[s(13, 22, 1)]),
    b(People::Roman, Building::Winegrower, g(14, 90), &[s(13, 33, 0)], &[s(13, 33, 1)]),
    b(People::Roman, Building::CharcoalBurner, g(14, 81), &[s(13, 30, 0)], &[s(13, 30, 1)]),
    b(People::Roman, Building::DonkeyFarm, g(14, 87), &[s(13, 35, 0)], &[s(13, 35, 1)]),
    b(People::Roman, Building::SmallLivinghouse, g(14, 72), &[s(13, 24, 0)], &[s(13, 24, 1)]),
    b(People::Roman, Building::MediumLivinghouse, g(14, 75), &[s(13, 25, 0)], &[s(13, 25, 1)]),
    b(People::Roman, Building::BigLivinghouse, g(14, 78), &[s(13, 26, 0)], &[s(13, 26, 1)]),
    b(People::Roman, Building::LookoutTower, g(14, 9), &[s(13, 2, 0)], &[s(13, 2, 1)]),
    b(People::Roman, Building::Tower, g(14, 54), &[s(13, 17, 0), s(13, 17, 2)], &[s(13, 17, 1)]),
    b(People::Roman, Building::BigTower, g(14, 60), &[s(13, 18, 0), s(13, 18, 2)], &[s(13, 18, 1)]),
    b(People::Roman, Building::Castle, g(14, 63), &[s(13, 16, 0), s(13, 16, 2)], &[s(13, 16, 1)]),
    b(People::Roman, Building::Hospital, g(14, 93), &[s(13, 29, 0)], &[s(13, 29, 1)]),
    b(People::Roman, Building::Barrack, g(14, 57), &[s(13, 34, 0)], &[s(13, 34, 1)]),
    b(People::Roman, Building::Dockyard, g(14, 108), &[s(13, 44, 0)], &[s(13, 44, 1)]),
    b(People::Roman, Building::Harbor, g(14, 84), &[s(13, 45, 0)], &[s(13, 45, 1)]),
    b(People::Roman, Building::Stock, g(14, 33), &[s(13, 12, 0), s(13, 12, 1), s(13, 12, 2), s(13, 12, 3), s(13, 12, 4), s(13, 12, 5)], &[]),
    b(People::Roman, Building::Temple, g(14, 102), &[s(13, 31, 0), s(13, 31, 2)], &[s(13, 31, 1)]),
    b(People::Roman, Building::BigTemple, g(14, 105), &[s(13, 32, 0)], &[s(13, 32, 1)]),
    b(People::Roman, Building::MarketPlace, g(14, 99), &[s(13, 28, 0), s(13, 28, 1)], &[s(13, 28, 2), s(13, 28, 3)]),
    b(People::Roman, Building::MachineHall, g(14, 96), &[s(13, 27, 0), s(13, 27, 2)], &[s(13, 27, 1)]),
    b(People::Egyptian, Building::Stonecutter, g(24, 42), &[s(23, 3, 0)], &[s(23, 3, 1)]),
    b(People::Egyptian, Building::Forester, g(24, 3), &[s(23, 7, 0)], &[s(23, 7, 1)]),
    b(People::Egyptian, Building::Lumberjack, g(24, 0), &[s(23, 0, 0)], &[s(23, 0, 1)]),
    b(People::Egyptian, Building::Sawmill, g(24, 6), &[s(23, 1, 0)], &[s(23, 1, 1)]),
    b(People::Egyptian, Building::Coalmine, g(24, 51), &[s(23, 6, 0)], &[s(23, 6, 1)]),
    b(People::Egyptian, Building::Ironmine, g(24, 45), &[s(23, 4, 0)], &[s(23, 4, 1)]),
    b(People::Egyptian, Building::Goldmine, g(24, 48), &[s(23, 5, 0)], &[s(23, 5, 1)]),
    b(People::Egyptian, Building::Goldmelt, g(24, 21), &[s(23, 8, 0)], &[s(23, 8, 1)]),
    b(People::Egyptian, Building::Ironmelt, g(24, 24), &[s(23, 9, 0)], &[s(23, 9, 1)]),
    b(People::Egyptian, Building::Toolsmith, g(24, 30), &[s(23, 10, 0)], &[s(23, 10, 1)]),
    b(People::Egyptian, Building::Weaponsmith, g(24, 27), &[s(23, 11, 0)], &[s(23, 11, 1)]),
    b(People::Egyptian, Building::Farm, g(24, 69), &[s(23, 17, 0)], &[s(23, 17, 1)]),
    b(People::Egyptian, Building::PigFarm, g(24, 66), &[s(23, 18, 0)], &[s(23, 18, 1)]),
    b(People::Egyptian, Building::Mill, g(24, 15), &[s(23, 21, 0)], &[s(23, 21, 1)]),
    b(People::Egyptian, Building::Waterworks, g(24, 36), &[s(23, 19, 0)], &[s(23, 19, 1)]),
    b(People::Egyptian, Building::Slaughterhouse, g(24, 12), &[s(23, 23, 0)], &[s(23, 23, 1)]),
    b(People::Egyptian, Building::Baker, g(24, 39), &[s(23, 24, 0)], &[s(23, 24, 1)]),
    b(People::Egyptian, Building::Fisher, g(24, 18), &[s(23, 20, 0)], &[s(23, 20, 1)]),
    b(People::Egyptian, Building::DonkeyFarm, g(24, 81), &[s(23, 35, 0)], &[s(23, 35, 1)]),
    b(People::Egyptian, Building::SmallLivinghouse, g(24, 72), &[s(23, 25, 0)], &[s(23, 25, 1)]),
    b(People::Egyptian, Building::MediumLivinghouse, g(24, 75), &[s(23, 26, 0)], &[s(23, 26, 1)]),
    b(People::Egyptian, Building::BigLivinghouse, g(24, 78), &[s(23, 27, 0)], &[s(23, 27, 1)]),
    b(People::Egyptian, Building::LookoutTower, g(24, 9), &[s(23, 2, 0)], &[s(23, 2, 1)]),
    b(People::Egyptian, Building::Tower, g(24, 54), &[s(23, 14, 0), s(23, 14, 2)], &[s(23, 14, 1)]),
    b(People::Egyptian, Building::BigTower, g(24, 60), &[s(23, 13, 0), s(23, 13, 2)], &[s(23, 13, 1)]),
    b(People::Egyptian, Building::Castle, g(24, 63), &[s(23, 15, 0), s(23, 15, 2)], &[s(23, 15, 1)]),
    b(People::Egyptian, Building::Hospital, g(24, 72), &[s(23, 29, 0)], &[s(23, 29, 1)]),
    b(People::Egyptian, Building::Barrack, g(24, 57), &[s(23, 33, 0)], &[s(23, 33, 1)]),
    b(People::Egyptian, Building::Dockyard, g(24, 108), &[s(23, 45, 0)], &[s(23, 45, 1)]),
    b(People::Egyptian, Building::Harbor, g(24, 108), &[s(23, 46, 0)], &[s(23, 46, 1)]),
    b(People::Egyptian, Building::Stock, g(24, 33), &[s(23, 12, 0), s(23, 12, 1), s(23, 12, 2), s(23, 12, 3), s(23, 12, 4), s(23, 12, 5)], &[]),
    b(People::Egyptian, Building::Temple, g(24, 105), &[s(23, 32, 0)], &[s(23, 32, 1)]),
    b(People::Egyptian, Building::BigTemple, g(24, 102), &[s(23, 16, 0)], &[s(23, 16, 1)]),
    b(People::Egyptian, Building::MarketPlace, g(24, 93), &[s(23, 28, 0), s(23, 28, 1)], &[s(23, 28, 2), s(23, 28, 3)]),
    b(People::Egyptian, Building::Gemsmine, g(24, 96), &[s(23, 30, 0)], &[s(23, 30, 1)]),
    b(People::Egyptian, Building::Brewery, g(24, 90), &[s(23, 34, 0)], &[s(23, 34, 1)]),
    b(People::Egyptian, Building::MachineHall, g(24, 99), &[s(23, 31, 0), s(23, 31, 2)], &[s(23, 31, 1)]),
    b(People::Asian, Building::Stonecutter, g(34, 45), &[s(33, 2, 0)], &[s(33, 2, 1)]),
    b(People::Asian, Building::Forester, g(34, 3), &[s(33, 36, 0)], &[s(33, 36, 1)]),
    b(People::Asian, Building::Lumberjack, g(34, 0), &[s(33, 37, 0)], &[s(33, 37, 1)]),
    b(People::Asian, Building::Sawmill, g(34, 6), &[s(33, 0, 0)], &[s(33, 0, 1)]),
    b(People::Asian, Building::Coalmine, g(34, 54), &[s(33, 5, 0)], &[s(33, 5, 1)]),
    b(People::Asian, Building::Ironmine, g(34, 48), &[s(33, 3, 0)], &[s(33, 3, 1)]),
    b(People::Asian, Building::Goldmine, g(34, 108), &[s(33, 4, 0)], &[s(33, 4, 1)]),
    b(People::Asian, Building::Goldmelt, g(34, 24), &[s(33, 6, 0)], &[s(33, 6, 1)]),
    b(People::Asian, Building::Ironmelt, g(34, 27), &[s(33, 7, 0)], &[s(33, 7, 1)]),
    b(People::Asian, Building::Toolsmith, g(34, 33), &[s(33, 8, 0)], &[s(33, 8, 1)]),
    b(People::Asian, Building::Weaponsmith, g(34, 30), &[s(33, 9, 0)], &[s(33, 9, 1)]),
    b(People::Asian, Building::Farm, g(34, 72), &[s(33, 19, 0)], &[s(33, 19, 1)]),
    b(People::Asian, Building::PigFarm, g(34, 69), &[s(33, 18, 0)], &[s(33, 18, 1)]),
    b(People::Asian, Building::Mill, g(34, 18), &[s(33, 20, 0)], &[s(33, 20, 1)]),
    b(People::Asian, Building::Waterworks, g(34, 39), &[s(33, 26, 0)], &[s(33, 26, 1)]),
    b(People::Asian, Building::Slaughterhouse, g(34, 12), &[s(33, 14, 0)], &[s(33, 14, 1)]),
    b(People::Asian, Building::Baker, g(34, 42), &[s(33, 24, 0)], &[s(33, 24, 1)]),
    b(People::Asian, Building::Fisher, g(34, 21), &[s(33, 25, 0)], &[s(33, 25, 1)]),
    b(People::Asian, Building::DonkeyFarm, g(34, 90), &[s(33, 35, 0)], &[s(33, 35, 1)]),
    b(People::Asian, Building::SmallLivinghouse, g(34, 75), &[s(33, 15, 0)], &[s(33, 15, 1)]),
    b(People::Asian, Building::MediumLivinghouse, g(34, 78), &[s(33, 16, 0)], &[s(33, 16, 1)]),
    b(People::Asian, Building::BigLivinghouse, g(34, 81), &[s(33, 17, 0)], &[s(33, 17, 1)]),
    b(People::Asian, Building::LookoutTower, g(34, 9), &[s(33, 1, 0)], &[s(33, 1, 1)]),
    b(People::Asian, Building::Tower, g(34, 57), &[s(33, 11, 0), s(33, 11, 2)], &[s(33, 11, 1)]),
    b(People::Asian, Building::BigTower, g(34, 63), &[s(33, 12, 0), s(33, 12, 2)], &[s(33, 12, 1)]),
    b(People::Asian, Building::Castle, g(34, 66), &[s(33, 13, 0), s(33, 13, 2)], &[s(33, 13, 1)]),
    b(People::Asian, Building::Hospital, g(34, 93), &[s(33, 30, 0)], &[s(33, 30, 1)]),
    b(People::Asian, Building::Barrack, g(34, 60), &[s(33, 27, 0)], &[s(33, 27, 1)]),
    b(People::Asian, Building::Dockyard, g(34, 114), &[s(33, 47, 0)], &[s(33, 47, 1)]),
    b(People::Asian, Building::Harbor, g(34, 15), &[s(33, 48, 0)], &[s(33, 48, 1)]),
    b(People::Asian, Building::Stock, g(34, 36), &[s(33, 10, 0), s(33, 10, 1), s(33, 10, 2), s(33, 10, 3), s(33, 10, 4), s(33, 10, 5)], &[]),
    b(People::Asian, Building::Temple, g(34, 84), &[s(33, 32, 0)], &[s(33, 32, 1)]),
    b(People::Asian, Building::BigTemple, g(34, 87), &[s(33, 33, 0)], &[s(33, 33, 1)]),
    b(People::Asian, Building::MarketPlace, g(34, 99), &[s(33, 31, 0), s(33, 31, 1)], &[s(33, 31, 2), s(33, 31, 3)]),
    b(People::Asian, Building::Sulfurmine, g(34, 51), &[s(33, 23, 0)], &[s(33, 23, 1)]),
    b(People::Asian, Building::RiceFarm, g(34, 102), &[s(33, 29, 0)], &[s(33, 29, 1)]),
    b(People::Asian, Building::Distillery, g(34, 96), &[s(33, 22, 0)], &[s(33, 22, 1)]),
    b(People::Asian, Building::MachineHall, g(34, 111), &[s(33, 34, 0), s(33, 34, 2)], &[s(33, 34, 1)]),
    b(People::Asian, Building::PowderMaker, g(34, 105), &[s(33, 28, 0)], &[s(33, 28, 1)]),
    b(People::Amazon, Building::Stonecutter, g(44, 48), &[s(43, 8, 0)], &[s(43, 8, 1)]),
    b(People::Amazon, Building::Forester, g(44, 3), &[s(43, 12, 0)], &[s(43, 12, 1)]),
    b(People::Amazon, Building::Lumberjack, g(44, 0), &[s(43, 5, 0)], &[s(43, 5, 1)]),
    b(People::Amazon, Building::Sawmill, g(44, 6), &[s(43, 6, 0)], &[s(43, 6, 1)]),
    b(People::Amazon, Building::Coalmine, g(44, 57), &[s(43, 11, 0)], &[s(43, 11, 1)]),
    b(People::Amazon, Building::Ironmine, g(44, 51), &[s(43, 9, 0)], &[s(43, 9, 1)]),
    b(People::Amazon, Building::Goldmine, g(44, 54), &[s(43, 10, 0)], &[s(43, 10, 1)]),
    b(People::Amazon, Building::Goldmelt, g(44, 24), &[s(43, 13, 0)], &[s(43, 13, 1)]),
    b(People::Amazon, Building::Ironmelt, g(44, 27), &[s(43, 14, 0)], &[s(43, 14, 1)]),
    b(People::Amazon, Building::Toolsmith, g(44, 33), &[s(43, 15, 0)], &[s(43, 15, 1)]),
    b(People::Amazon, Building::Weaponsmith, g(44, 30), &[s(43, 16, 0)], &[s(43, 16, 1)]),
    b(People::Amazon, Building::Farm, g(44, 75), &[s(43, 26, 0)], &[s(43, 26, 1)]),
    b(People::Amazon, Building::PigFarm, g(44, 72), &[s(43, 25, 0)], &[s(43, 25, 1)]),
    b(People::Amazon, Building::Mill, g(44, 18), &[s(43, 19, 0)], &[s(43, 19, 1)]),
    b(People::Amazon, Building::Waterworks, g(44, 39), &[s(43, 24, 0)], &[s(43, 24, 1)]),
    b(People::Amazon, Building::Slaughterhouse, g(44, 12), &[s(43, 18, 0)], &[s(43, 18, 1)]),
    b(People::Amazon, Building::Baker, g(44, 42), &[s(43, 28, 0)], &[s(43, 28, 1)]),
    b(People::Amazon, Building::Fisher, g(44, 21), &[s(43, 27, 0)], &[s(43, 27, 1)]),
    b(People::Amazon, Building::DonkeyFarm, g(44, 93), &[s(43, 38, 0)], &[s(43, 38, 1)]),
    b(People::Amazon, Building::SmallLivinghouse, g(44, 78), &[s(43, 29, 0)], &[s(43, 29, 1)]),
    b(People::Amazon, Building::MediumLivinghouse, g(44, 81), &[s(43, 30, 0)], &[s(43, 30, 1)]),
    b(People::Amazon, Building::BigLivinghouse, g(44, 84), &[s(43, 31, 0)], &[s(43, 31, 1)]),
    b(People::Amazon, Building::LookoutTower, g(44, 9), &[s(43, 7, 0)], &[s(43, 7, 1)]),
    b(People::Amazon, Building::Tower, g(44, 60), &[s(43, 22, 0), s(43, 22, 2)], &[s(43, 22, 1)]),
    b(People::Amazon, Building::BigTower, g(44, 66), &[s(43, 23, 0), s(43, 23, 2)], &[s(43, 23, 1)]),
    b(People::Amazon, Building::Castle, g(44, 69), &[s(43, 21, 0), s(43, 21, 2)], &[s(43, 21, 1)]),
    b(People::Amazon, Building::Hospital, g(44, 99), &[s(43, 34, 0)], &[s(43, 34, 1)]),
    b(People::Amazon, Building::Barrack, g(44, 63), &[s(43, 37, 0)], &[s(43, 37, 1)]),
    b(People::Amazon, Building::Dockyard, g(44, 114), &[s(43, 47, 0)], &[s(43, 47, 1)]),
    b(People::Amazon, Building::Harbor, g(44, 90), &[s(43, 48, 0)], &[s(43, 48, 1)]),
    b(People::Amazon, Building::Stock, g(44, 36), &[s(43, 17, 0), s(43, 17, 1), s(43, 17, 2), s(43, 17, 3), s(43, 17, 4), s(43, 17, 5)], &[]),
    b(People::Amazon, Building::Temple, g(44, 108), &[s(43, 35, 0)], &[s(43, 35, 1)]),
    b(People::Amazon, Building::BigTemple, g(44, 111), &[s(43, 36, 0)], &[s(43, 36, 1)]),
    b(People::Amazon, Building::MarketPlace, g(44, 105), &[s(43, 33, 0), s(43, 33, 1)], &[s(43, 33, 2), s(43, 33, 3)]),
    b(People::Amazon, Building::Sulfurmine, g(44, 45), &[s(43, 2, 0)], &[s(43, 2, 1)]),
    b(People::Amazon, Building::Gemsmine, g(44, 15), &[s(43, 1, 0)], &[s(43, 1, 1)]),
    b(People::Amazon, Building::Beekeeping, g(44, 117), &[s(43, 3, 0)], &[s(43, 3, 1)]),
    b(People::Amazon, Building::Laboratory, g(44, 87), &[s(43, 0, 0)], &[s(43, 0, 1)]),
    b(People::Amazon, Building::MeadBrewery, g(44, 96), &[s(43, 4, 0)], &[s(43, 4, 1)]),
    b(People::Amazon, Building::MachineHall, g(44, 102), &[s(43, 32, 0)], &[s(43, 32, 1)]),
];
