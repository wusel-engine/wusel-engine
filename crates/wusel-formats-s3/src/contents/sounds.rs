// Ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
// Copyright (c) 2015 - 2018
// The original is under the MIT License, see LICENSE-JSETTLERS.

//! Sounds and music.

use super::People;

/// `SND/Siedler3_00.dat` holds the sounds of the game.
pub const FILE_NAME: &str = "Siedler3_00.dat";

/// Sounds JSettlers knows, by number in the sound file. Several entries are
/// guesses, as its authors note.
#[rustfmt::skip]
pub static SOUNDS: &[(u16, &str)] = &[
    (0, "lumberjack"), (1, "bricklayer"), (2, "digger"), (3, "stonecutter"), (5, "sawmiller"),
    (6, "smith"), (7, "smith"), (8, "farmer"), (9, "farmer sowing"), (12, "farmer harvesting"),
    (13, "fire"), (14, "slaughterhouse"), (15, "fisherman"), (16, "fisherman"), (17, "fisherman"),
    (20, "dockyard"), (21, "healer"), (24, "geologist"), (25, "bowman"), (30, "swordsman"),
    (31, "soldier"), (32, "soldier"), (33, "bowman"), (34, "pikeman"), (35, "settler killed"),
    (36, "falling tree"), (37, "molten metal"), (38, "melter"), (39, "pigs"), (40, "donkey"),
    (41, "donkey"), (42, "mill"), (43, "distillery"), (44, "distillery"), (45, "charcoal burner"),
    (51, "building being destroyed"), (56, "lock"), (57, "notification"), (58, "notification"),
    (59, "notification"), (62, "click"), (67, "desert"), (68, "sea"), (69, "bird"), (70, "bird"),
    (71, "river"), (72, "moor"), (73, "wind"), (74, "strong wind"), (75, "thunder"), (76, "rain"),
    (80, "you are being attacked"), (81, "mill"), (82, "older mill"), (83, "very old mill"),
    (84, "catapult"), (85, "arrow"), (86, "cannon"), (87, "cannon"), (88, "cannon"),
    (89, "cannon"), (90, "cannon"), (91, "fire"), (92, "small fire"), (93, "collapsing building"),
    (106, "tool missing"), (111, "gong"), (112, "gong"), (113, "Amazon killed"),
    (116, "work area refused"), (117, "bees"),
];

/// First sound with this name.
pub fn find(name: &str) -> Option<u16> {
    SOUNDS.iter().find(|s| s.1 == name).map(|s| s.0)
}

/// Numbers of the music tracks `Theme/TrackNN.mp3` played for a people.
pub fn music(people: People) -> [u8; 3] {
    match people {
        People::Roman => [2, 3, 4],
        People::Egyptian => [5, 6, 7],
        People::Asian => [8, 9, 10],
        People::Amazon => [13, 14, 15],
    }
}

/// The same for the tracks of the Ultimate Collection (`TrackNN.ogg`).
pub fn music_ultimate(people: People) -> [u8; 3] {
    match people {
        People::Roman => [2, 3, 12],
        People::Egyptian => [6, 7, 14],
        People::Asian => [4, 5, 13],
        People::Amazon => [8, 9, 10],
    }
}
