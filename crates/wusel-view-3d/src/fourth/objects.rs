// SPDX-License-Identifier: GPL-3.0-or-later

//! What grows, lies and stands on the maps of The Settlers IV, by the numbers of its files. From [`third::FROM`] on they are
//! those of The Settlers III.

use crate::maps::{Game, What, made, rock, small, tree};
use crate::set::Found;
use crate::third;
use std::sync::LazyLock;
use wusel_formats::defines::MAP_OBJECT_TYPES;

/// How large our own models are that were made as large as they are beside people.
pub const OWN: f32 = 1.3;

/// How one of them is shown.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shown {
    Stands(What),
    /// A tree that falls just now
    Falls(What),
    /// One that has fallen
    Lies(What),
    /// What a geologist has found, and how much of it (0 to 2)
    Sign(Found, u8),
    /// A mark for the editor or the like, which nobody sees; waves, which the sea has by itself
    Nothing,
    /// Nobody has said yet what it looks like
    Unknown,
}

/// Its name in the files, without what they all have in common.
pub fn name(object: u16) -> &'static str {
    let name = MAP_OBJECT_TYPES.iter().find(|(n, _)| *n == i32::from(object)).map_or("", |(_, name)| *name);
    name.trim_start_matches("OBJECT_")
}

/// Two pictures of each tree, which differ a little.
const TREES: [[What; 2]; 11] = [
    [tree("round", 0.78), tree("roundblue", 0.78)],
    [tree("gnarled", 0.82); 2],
    [tree("birch", 0.78); 2],
    [tree("large", 0.78); 2],
    [tree("fir", 0.74); 2],
    [tree("palm", 0.86); 2],
    [tree("mossy", 0.78); 2],
    [tree("pine", 0.82); 2],
    [tree("willow", 0.78); 2],
    [tree("tallpalm", 0.9); 2],
    [tree("banana", 0.78); 2],
];

const TREE: std::ops::RangeInclusive<u16> = 1..=40;

/// The trees of the Dark Tribe, two pictures of each.
const DARK_TREES: [What; 5] = [tree("darktree", 0.8), tree("darktree", 0.6), tree("violettree", 0.75), tree("darkfir", 0.7), tree("darkpalm", 0.9)];

/// Single stones have four shapes: low, a lump, a tall block and a spire. Which of them the ten brown, grey and dark ones have:
const BROWN: [u8; 10] = [0, 0, 1, 2, 1, 3, 0, 2, 0, 1];
const GREY: [u8; 10] = [1, 0, 2, 0, 1, 0, 3, 2, 1, 3];
const DARK: [u8; 10] = [1, 1, 1, 3, 2, 1, 1, 0, 2, 2];

/// Dry leaves, which lie around in patches (`litter`).
pub const FOLIAGE: &str = "foliage";

fn stone(file: &'static str, shape: u8) -> What {
    What { left: Some((f32::from(shape) + 0.5) / 4.0), ..rock(file, 1.0) }
}

/// By how much each of them has to be larger or smaller than its kind, so that it is as large as in the flat picture. The test
/// `everything_is_as_large_as_in_the_flat_picture` of the client compares them; `WUSEL_SHOW_SIZES=1` lists all.
#[rustfmt::skip]
const AGAINST_THE_FLAT: &[(u16, f32)] = &[
    (1, 1.04), (2, 1.07), (3, 1.16), (4, 1.19), (5, 1.07), (6, 1.16), (7, 1.08), (8, 1.05), (9, 1.15), (10, 1.14),
    (11, 1.09), (12, 0.96), (13, 1.13), (14, 1.05), (15, 1.15), (16, 1.19), (17, 1.17), (18, 0.92), (19, 1.21), (20, 1.08),
    (21, 1.3), (22, 1.15), (23, 1.22), (24, 1.12), (25, 1.14), (26, 1.14), (28, 1.07), (29, 1.23), (31, 1.24), (41, 1.07),
    (43, 0.78), (44, 1.52), (45, 1.13), (46, 0.88), (47, 1.12), (48, 0.88), (50, 1.18), (51, 0.91), (52, 1.38), (53, 1.1),
    (56, 0.89), (57, 1.28), (58, 1.08), (59, 0.92), (60, 0.62), (61, 0.96), (63, 1.26), (64, 0.8), (65, 0.9), (66, 1.27),
    (67, 0.86), (69, 1.1), (70, 1.07), (72, 0.85), (73, 0.87), (74, 0.57), (75, 0.8), (76, 0.61), (77, 0.56), (78, 0.4),
    (79, 0.26), (80, 0.24), (81, 0.71), (82, 0.51), (83, 0.59), (84, 0.54), (85, 0.37), (89, 0.94), (90, 1.04), (91, 0.92),
    (92, 1.51), (93, 0.88), (94, 0.83), (97, 0.95), (98, 0.85), (99, 1.5), (100, 1.33), (101, 1.35), (102, 0.77), (103, 1.2),
    (104, 0.96), (105, 0.88), (106, 0.96), (107, 1.18), (108, 1.1), (109, 1.05), (110, 0.87), (111, 1.09), (112, 1.24), (113, 1.05),
    (116, 0.95), (117, 1.34), (118, 1.39), (119, 1.2), (121, 0.76), (122, 0.51), (123, 1.04), (124, 1.24), (125, 1.24), (126, 1.15),
    (127, 1.15), (128, 0.95), (129, 0.95), (130, 0.83), (131, 0.88), (132, 0.82), (133, 0.82), (134, 0.76), (135, 0.8), (136, 0.8),
    (137, 1.26), (138, 1.26), (139, 1.08), (140, 1.08), (143, 0.8), (144, 0.85), (145, 0.85), (146, 0.85), (147, 0.75), (148, 0.79),
    (149, 0.79), (150, 0.93), (151, 0.63), (152, 0.91), (153, 0.86), (154, 0.95), (155, 0.86), (156, 0.9), (157, 1.05), (158, 0.78),
    (159, 1.23), (160, 0.91), (162, 1.1), (163, 1.25), (165, 1.6), (166, 0.81), (167, 0.96), (168, 1.05), (169, 1.43), (170, 1.5),
    (171, 1.34), (172, 1.19), (173, 1.98), (174, 1.43), (175, 1.05), (176, 0.78), (177, 1.18), (178, 1.27), (179, 1.54), (180, 1.28),
    (182, 1.67), (183, 1.78), (184, 1.24), (185, 1.31), (186, 1.44), (187, 1.49), (188, 1.3), (192, 0.95), (209, 1.59), (210, 1.61),
    (213, 0.96), (214, 0.84), (215, 1.07), (216, 1.14), (217, 1.05), (219, 0.78), (220, 0.85), (222, 1.12), (224, 1.19), (225, 1.15),
    (226, 0.78), (227, 0.96), (231, 0.91), (232, 0.67), (233, 0.86), (234, 1.21), (235, 1.06), (236, 0.86), (237, 0.61), (239, 0.59),
    (240, 1.31), (241, 0.77), (242, 0.89), (243, 1.21), (244, 0.88), (245, 1.06), (246, 1.14), (248, 1.07), (249, 0.86), (250, 0.9),
    (251, 0.53), (252, 0.83), (253, 1.08), (254, 0.85), (255, 1.9),
];

/// `stage`: how far it has grown. Trees: 0 to 2 while they grow, 3 grown, 4 falling, then lying, and from 10 on
/// there is only the stump. Plants of fields: 3 is ripe, 4 cut, 5 rotten.
pub fn object(number: u16, stage: u8) -> Shown {
    if number >= third::FROM {
        return third::object(number, stage);
    }
    // (a large map asks for hundreds of thousands)
    static ALL: LazyLock<Vec<[Shown; STAGES]>> = LazyLock::new(|| (0..=290).map(|number| std::array::from_fn(|stage| find(number, stage as u8))).collect());
    ALL.get(usize::from(number)).map_or(Shown::Unknown, |stages| stages[usize::from(stage).min(STAGES - 1)])
}

/// From the last of them on they look alike.
const STAGES: usize = 11;

fn find(number: u16, stage: u8) -> Shown {
    let Some(mut what) = looks(number, stage) else { return Shown::Unknown };
    if let Shown::Stands(what) = &mut what {
        what.size *= AGAINST_THE_FLAT.iter().find(|(n, _)| *n == number).map_or(1.0, |(_, times)| *times);
    }
    if !TREE.contains(&number) {
        return what;
    }
    let Shown::Stands(what) = what else { return what };
    match stage {
        0..=2 => Shown::Stands(What { size: what.size * (0.25 + 0.2 * f32::from(stage)), ..what }),
        3 => Shown::Stands(what),
        4 => Shown::Falls(what),
        5..=9 => Shown::Lies(what),
        _ => Shown::Stands(small("stump", 1.0)),
    }
}

fn looks(number: u16, stage: u8) -> Option<Shown> {
    let name = name(number);
    // (the last number in it, which is the first one for most)
    let digits = name.trim_end_matches(|c: char| !c.is_ascii_digit());
    let last = digits.len() - digits.chars().rev().take_while(char::is_ascii_digit).count();
    let which = digits[last..].parse::<usize>().unwrap_or(1);
    let begins = |with: &str| name.starts_with(with);
    // Plants of fields and gardens grow in three steps
    let grown = [0.3, 0.55, 0.8, 1.0, 0.3, 0.5][usize::from(stage.min(5))];
    let plant = |file, size: f32| small(file, size * grown);
    Some(Shown::Stands(match number {
        1..=22 => TREES[usize::from((number - 1) / 2)][usize::from((number - 1) % 2)],
        23..=32 => DARK_TREES[usize::from((number - 23) / 2)],
        33..=40 => tree("dead", 0.75),
        // Editors' marks
        86 | 272..=278 => return Some(Shown::Nothing),
        256..=271 => return Some(Shown::Nothing),
        _ if begins("STONEMINE") => Game::Fourth.granite(which as f32 / 12.0),
        _ if begins("DARKSTONEMINE") => What { file: "darkgranite", ..Game::Fourth.granite(which as f32 / 12.0) },
        56..=65 => stone("brownstones", BROWN[usize::from(number - 56)]),
        66..=75 => stone("greystones", GREY[usize::from(number - 66)]),
        // (some of them are red)
        93 | 95..=98 => stone("redstones", DARK[usize::from(number - 93)]),
        93..=102 => stone("blackstones", DARK[usize::from(number - 93)]),
        // The brown and the grey ones again, in black
        233..=242 => stone("blackstones", BROWN[usize::from(number - 233)]),
        243..=252 => stone("blackstones", GREY[usize::from(number - 243)]),
        _ if begins("REEVE") => rock("reef", 1.0),
        _ if begins("CACTUS") => rock("cactus", 1.0),
        _ if begins("GRASS") => small("grass", 1.5),
        43 | 48 | 49 => rock("flowerbush", 1.0),
        111 => rock("purplebush", 1.0),
        112 => rock("coralbush", 1.0),
        113 => rock("darkbush", 1.0),
        114 => rock("blackbush", 1.0),
        178..=180 => rock("drybush", 1.0),
        222 => rock("silverbush", 1.0),
        _ if begins("BUSH") => rock("bush", 1.0),
        _ if begins("REED") || begins("SEEWEED") => rock("cattails", 1.0),
        _ if begins("MUSSEL") => rock("shells", 1.0),
        _ if begins("WATERLILY") => small("lily", 1.0),
        _ if begins("BRANCH") => small("branch", 1.0),
        // (the largest one is brown, the others are grey)
        _ if begins("FOLIAGE") => What { left: Some(if which == 3 { 0.6 } else { 0.0 }), ..small(FOLIAGE, 1.0) },
        _ if begins("MUSHROOMCYCLE") => small("mushroomring", 1.0),
        _ if begins("EVILMUSHROOM") => made(["evilmushroom-red", "evilmushroom-green", "evilmushroom-grey"][(which - 1) % 3], OWN),
        _ if begins("MUSHROOM_DARK") => small("darkmushroom", 0.9),
        _ if begins("MUSHROOM") => [small("toadstool", 1.25), small("mushroom", 1.1), small("mushroom", 1.2)][(which + 2) % 3],
        _ if begins("FLOWERPATCH") => small("redflowers", 1.2),
        _ if begins("SPECIAL_FLOWER") => small("orchid", 1.0),
        188 => small("foxglove", 1.0),
        _ if begins("FLOWER") => small(["flowers", "whiteflowers"][which / 2 % 2], 1.0),
        _ if begins("SUNFLOWER") => plant("sunflowers", 1.0),
        _ if begins("WHEAT") => match stage {
            0..=3 => Game::Fourth.field(false, (f32::from(stage) + 0.5) / 4.0),
            _ => small(crate::maps::STUBBLE, 0.5),
        },
        _ if begins("GRAPE") => What { left: Some((f32::from(stage.min(3)) + 0.5) / 4.0), ..small("vine", 1.0) },
        _ if begins("AGAVE") => plant("bloomingagave", 1.0),
        _ if begins("SHADOWHERB") => plant("fern", 1.3),
        _ if begins("HIVE") => made("hive", OWN),
        _ if begins("SHIELD") => {
            let found = [("COAL", Found::Coal), ("GOLD", Found::Gold), ("IRON", Found::Iron), ("STONE", Found::Stones), ("SULFUR", Found::Sulfur)];
            let found = found.into_iter().find(|(word, _)| name.contains(word));
            return Some(found.map_or(Shown::Sign(Found::Nothing, 0), |(_, found)| Shown::Sign(found, (which.clamp(1, 3) - 1) as u8)));
        }
        _ if begins("SKELETON") => made(["skeleton", "carcass"][which % 2], 1.0),
        _ if begins("WRECK") => made("shipwreck", OWN),
        _ if begins("WAGGON") => made("wagon-wreck", OWN),
        _ if begins("CELTICCROSS") => made("celtic-cross", OWN),
        _ if begins("GRAVE") => made(["grave-bones", "grave-mound"][which % 2], OWN),
        _ if begins("GATE") => made("stone-gate", OWN),
        _ if begins("RUIN") => made("ruin", OWN),
        _ if begins("SNOWMAN") => made("snowman", 1.0),
        _ if begins("DARKSNOWMAN") => made("dark-snowman", OWN),
        _ if begins("DARKROPE") => made("tangle", OWN),
        _ if begins("JUNGLE_TREE") => tree("large", 0.95),
        _ if begins("PALMPLANT") => tree("lowpalm", 0.85),
        _ if begins("WELL") => made("well", OWN),
        _ if begins("POND") => made("pond", OWN),
        _ if begins("DARKPOND") => made("dark-pond", OWN),
        _ if begins("SCARECROW") => made("scarecrow", OWN),
        _ if begins("PEG") => made("peg", OWN),
        _ if begins("RUNESTONE") => made("runestone", OWN),
        _ if begins("MOAI") => made(["leaning-moai", "moai"][which % 2], OWN),
        _ if begins("COLUMNRUINS_A") => made("column", OWN),
        _ if begins("COLUMNRUINS_S") => made(["fallen-column", "broken-column", "column-rubble"][(which - 1) % 3], OWN),
        _ if begins("COLUMNRUINS") => made(match number {
            153 => "three-columns",
            154..=156 => "three-columns-ivy",
            218 => "two-columns",
            _ => "two-columns-ivy",
        }, OWN),
        _ if begins("CASTLE") => made("castle", OWN),
        _ if begins("PHAROS") => made("pharos", OWN),
        _ if begins("COLOSSUS") => made("colossus", OWN),
        _ if begins("ALCHEMIST") => made("alchemist", OWN),
        _ if begins("TROJANHORSEDESTR") => made("horse-wreck", OWN),
        _ if begins("TROJANHORSE_BUILD") => made("horse-frame", OWN),
        _ if begins("TROJANHORSE") => made("horse", OWN),
        _ if begins("MINESET") => made("mineset", OWN),
        _ if begins("DARKMINESET") => made("dark-mineset", OWN),
        _ if begins("DARKSPITTER") => made("spitter", OWN),
        _ if begins("BASE_MORBUS") => made("morbus", OWN),
        _ if begins("FLAG") || begins("STANDARTE") => What { file: "flag", size: 1.0, left: None, sort: crate::maps::Sort::Flag(which) },
        _ => return None,
    }))
}

/// Which way something of our own stands, clockwise from the south: each kind once, but in several directions.
pub fn turned(number: u16) -> f32 {
    const EIGHTH: f32 = std::f32::consts::FRAC_PI_4;
    match number {
        // (rows of columns)
        153 | 155 => -EIGHTH,
        154 | 156 | 157 | 192 | 219 => EIGHTH,
        218 | 220 => -EIGHTH,
        _ => 0.0,
    }
}

/// How far one stands beside its node, to the east and to the south.
pub fn beside(number: u16) -> [f32; 2] {
    match number {
        // (the horse of the Trojans that has fallen in)
        42 => [-6.8, -2.2],
        _ => [0.0; 2],
    }
}

/// Where the patches of dry leaves lie that are one object, seen from its node.
pub fn litter(number: u16) -> impl Iterator<Item = [f32; 2]> {
    let (middle, wide, many) = match number {
        189 => ([0.0, 2.8], [1.7, 3.3], 5),
        190 => ([-0.6, 2.1], [3.1, 2.9], 8),
        _ => ([-0.3, 6.1], [4.7, 7.0], 20),
    };
    (0..many).map(move |i| {
        let (sin, cos) = (i as f32 * 2.4).sin_cos();
        let far = ((i as f32 + 0.5) / many as f32).sqrt();
        [middle[0] + cos * far * wide[0], middle[1] + sin * far * wide[1]]
    })
}

/// Where a fire burns on something that stands on the land: on a thing that burns, or on one of our own models.
pub fn fires(number: u16, file: &str) -> &'static [[f32; 3]] {
    if number >= third::FROM { third::fires(number) } else { burning(file) }
}

/// Where a fire burns on one of our own models, in its own directions.
pub fn burning(file: &str) -> &'static [[f32; 3]] {
    match file {
        "pharos" => &[[0.0, 13.99, 0.0]],
        "colossus" => &[[-2.8, 18.28, 0.7]],
        "alchemist" => &[[1.6, 0.2, 3.0]],
        "maya-4" => &[[0.52, 2.93, 1.47], [-1.47, 2.93, -0.52]],
        "maya-9" => &[[0.0, 5.95, 0.0]],
        "trojan-12" => &[[-0.02, 5.61, 0.02]],
        _ => &[],
    }
}

/// The models of one of them, however far it has grown.
pub fn files(number: u16) -> impl Iterator<Item = &'static str> {
    let shown = (0..=5).filter_map(move |stage| match object(number, stage) {
        Shown::Stands(what) | Shown::Falls(what) | Shown::Lies(what) => Some(what.file),
        _ => None,
    });
    shown.chain((TREE.contains(&number) || third::grows(number)).then_some("stump"))
}

/// Can it come to any map while a match runs, because somebody plants it or drives it into the ground?
pub fn sown(number: u16) -> bool {
    const SOWN: [&str; 9] = ["PEG", "WHEAT", "GRAPE", "AGAVE", "SUNFLOWER", "HIVE", "SHADOWHERB", "MUSHROOM_DARK", "FLOWER"];
    (1..=22).contains(&number) || SOWN.iter().any(|with| name(number).starts_with(with))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A number that is forgotten here is a hole in somebody's map.
    #[test]
    fn everything_has_a_look() {
        let known = MAP_OBJECT_TYPES.iter().filter(|(n, _)| *n > 0);
        let missing: Vec<_> = known.filter(|(n, _)| object(*n as u16, 3) == Shown::Unknown).collect();
        assert!(missing.is_empty(), "{missing:?}");
    }

    /// What is sown has to be there from the beginning: nobody waits for a model while the corn grows.
    #[test]
    fn what_is_planted_is_known() {
        use wusel_formats::defines::MAP_OBJECT_TYPES;
        for with in ["PEG01", "WHEAT1", "WHEAT2", "GRAPE", "AGAVE", "SUNFLOWER", "HIVE", "MUSHROOM_DARK1", "MUSHROOM_DARK3", "FLOWER1", "FLOWER5"] {
            let number = MAP_OBJECT_TYPES.iter().find(|(_, name)| name.trim_start_matches("OBJECT_") == with).map(|(n, _)| *n as u16);
            assert!(number.is_some_and(|n| sown(n) && files(n).next().is_some()), "{with}");
        }
        assert!(files(1).any(|file| file == "stump") && !sown(60));
    }

    #[test]
    fn trees_grow_and_fall() {
        let size = |stage| match object(1, stage) {
            Shown::Stands(what) => what.size,
            _ => 0.0,
        };
        assert!(size(0) < size(1) && size(1) < size(2) && size(2) < size(3));
        assert!(matches!((object(1, 4), object(1, 6)), (Shown::Falls(_), Shown::Lies(_))));
        assert!(matches!(object(1, 12), Shown::Stands(What { file: "stump", .. })));
        assert_eq!(object(202, 0), Shown::Sign(Found::Iron, 2));
    }
}
