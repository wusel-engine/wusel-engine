// Ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
// Copyright (c) 2015 - 2018
// The original is under the MIT License, see LICENSE-JSETTLERS.

//! Trees, stones, fields, marks, flags, smoke and animals: settler sequences
//! of file 1 unless a constant names another file.

use super::PictureRef;

/// DAT file with the objects of the map.
pub const FILE: u8 = 1;

/// Kinds of trees: sequence of the swaying tree and sequence of its changes.
/// JSettlers draws two kinds with the changes of another.
pub const TREES: [(u16, u16); 7] = [(1, 3), (2, 3), (4, 6), (7, 9), (8, 9), (16, 18), (17, 18)];

/// Frames in a tree's sequence of changes: it falls (4 frames), lies there
/// with fewer and fewer branches (3), rots (4) ...
pub const TREE_FALLING: std::ops::Range<u16> = 0..4;
pub const TREE_CUT: std::ops::Range<u16> = 4..7;
pub const TREE_ROTTING: std::ops::Range<u16> = 7..11;
/// ... and grows, after the sapling.
pub const TREE_MEDIUM: u16 = 11;
pub const TREE_SMALL: u16 = 12;
pub const SAPLING: u16 = 22;
pub const BURNING_TREE: u16 = 124;

/// A field plant: growing in frames `0..ripe`, then ripe, then harvested.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Crop {
    pub sequence: u16,
    pub ripe: u16,
    pub harvested: u16,
}

pub const CORN: Crop = Crop {
    sequence: 23,
    ripe: 7,
    harvested: 8,
};
pub const RICE: Crop = Crop {
    sequence: 24,
    ripe: 5,
    harvested: 0,
};
pub const WINE: Crop = Crop {
    sequence: 25,
    ripe: 3,
    harvested: 0,
};

pub const WAVES: u16 = 26;
/// Decorations; which frames belong to which ground:
pub const DECORATIONS: u16 = 27;
pub const PLANTS: std::ops::Range<u16> = 0..8;
pub const DESERT_DECORATIONS: std::ops::Range<u16> = 10..15;
pub const SWAMP_DECORATIONS: std::ops::Range<u16> = 27..33;
/// Stone to cut; the last frame is the empty place, the one before it has one
/// piece left, and so on.
pub const STONE: u16 = 31;

pub const WORK_AREA_MARK: u16 = 91;
pub const BUILDING_SITE_POST: u16 = 92;
pub const BUILDING_SITE_SIGN: u16 = 93;
/// The geologist's signs: coal, gems, gold, iron, sulfur, nothing. The frame
/// tells the amount.
pub const FOUND: [u16; 6] = [94, 95, 96, 97, 98, 99];
/// Flying arrows to south-west, west, north-west, north-east, east,
/// south-east; frames rising, level, falling. JSettlers uses 104 twice.
pub const ARROWS: [u16; 6] = [100, 101, 102, 103, 104, 104];
pub const DOCK: u16 = 112;
/// Marks above bewitched settlers: motivated swordsman, higher morale,
/// defeatism, shield, no arrows, frozen, green thumb.
pub const EFFECTS: [u16; 7] = [128, 129, 130, 131, 132, 133, 134];

/// Smoke, flags and border posts, for all peoples in the Romans' building file.
pub const FLAG_FILE: u8 = 13;
pub const COLLAPSE_SMOKE: u16 = 38;
pub const SMOKE: u16 = 42;
pub const SMOKE_WITH_FIRE: u16 = 43;
pub const DOOR_FLAG: u16 = 63;
pub const ROOF_FLAG: u16 = 64;
pub const BORDER_POST: u16 = 65;

/// Soul of a dying settler: file and sequence.
pub const DYING_SETTLER: (u8, u16) = (12, 27);

pub const ANIMAL_FILE: u8 = 6;
pub const PIG: u16 = 0;
/// Four jumps of 15 frames.
pub const FISH: u16 = 7;
pub const EMPTY_HIVE: u16 = 8;
/// Beehives, filling up; the last one is ripe.
pub const HIVES: std::ops::RangeInclusive<u16> = 9..=14;
/// Grazing donkey, six frames from this one on.
pub const DONKEY: PictureRef = PictureRef::settler(ANIMAL_FILE, 17, 72);

pub const MARK_FILE: u8 = 4;
/// Health of a settler and places to build, from green to red.
pub const HEALTH: u16 = 6;
pub const SELECTED_SETTLER: u16 = 7;
pub const SELECTED_BUILDING: u16 = 11;
/// Shown where settlers are sent: file and sequence.
pub const MOVE_TARGET: (u8, u16) = (3, 1);
