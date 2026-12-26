// SPDX-License-Identifier: GPL-3.0-or-later

//! What differs between the games: sizes in steps, heights, and the names of
//! trees, stones and small things. The mixes follow the maps that came with
//! the games.

use crate::plan::Class;
use wusel_map::doc::{Game, Resource};
use wusel_map::wl;

pub struct Rules {
    /// Largest difference between neighbours, a little under what the game
    /// allows.
    pub slope: i32,
    pub top: i32,
    /// Height of the sea, and of the land right behind the beach.
    pub sea: i32,
    pub shore: i32,
    /// Usual height of hills and mountains over their surroundings.
    pub hill: i32,
    pub mountain: i32,
    /// Steps around a start where nothing stands.
    pub clear: i32,
    /// Distance between two starts below which the game gets no good match.
    pub starts: i32,
    /// How far single points are higher or lower than the ground around them,
    /// in sixteenths.
    pub bumpy: i32,
    /// Radius of a mountain at a start.
    pub home_mountain: i32,
    /// Smallest width of water between two lands that must stay apart.
    pub strait: i32,
    /// Smaller lands, lakes and mountains are left out (points).
    pub least_land: u32,
    pub least_lake: u32,
    pub least_mountain: u32,
    /// Usual size of a mountain, a wood, a desert, a vein of ore, in steps.
    pub mountain_width: i32,
    pub wood_width: i32,
    pub ground_width: i32,
    pub vein_width: i32,
    /// Steps between two trees, two stones.
    pub tree_gap: i32,
    pub stone_gap: i32,
    /// Usual number of trees and stones on 10000 points of grass.
    pub trees: i32,
    pub stones: i32,
    /// Stones in a group.
    pub stone_group: (i32, i32),
    /// Small things on 10000 points of land.
    pub small_things: i32,
    /// Trees and stones each start should have near it.
    pub home_trees: i32,
    pub home_stones: i32,
    /// How far a player's home reaches at most, in steps.
    pub reach: i32,
    /// Largest and usual amount of a resource at one point.
    pub most: i32,
    pub usual: i32,
    /// Steps of water around coasts that have fish.
    pub fish: (i32, i32),
}

const S2: Rules = Rules {
    slope: 4, top: 60, sea: 10, shore: 10, hill: 7, bumpy: 18, mountain: 13, clear: 5, starts: 20, home_mountain: 6, strait: 5,
    least_land: 30, least_lake: 7, least_mountain: 19, mountain_width: 22, wood_width: 14, ground_width: 24,
    vein_width: 8, tree_gap: 1, stone_gap: 1, trees: 1500, stones: 420, stone_group: (3, 8), small_things: 900,
    home_trees: 45, home_stones: 12, reach: 36, most: 7, usual: 6, fish: (1, 4),
};
const S4: Rules = Rules {
    slope: 11, top: 215, sea: 0, shore: 2, hill: 40, bumpy: 50, mountain: 80, clear: 11, starts: 56, home_mountain: 15, strait: 14,
    least_land: 150, least_lake: 40, least_mountain: 130, mountain_width: 95, wood_width: 45, ground_width: 90,
    vein_width: 22, tree_gap: 3, stone_gap: 4, trees: 170, stones: 22, stone_group: (6, 13), small_things: 210,
    home_trees: 45, home_stones: 9, reach: 100, most: 15, usual: 10, fish: (2, 9),
};
const S3: Rules = Rules {
    hill: 36, stones: 45, stone_gap: 3, stone_group: (7, 16), trees: 160, small_things: 110, home_stones: 12, ..S4
};

const WIDELANDS: Rules = Rules {
    top: 55, mountain: 15, clear: 6, starts: 27, home_mountain: 7, tree_gap: 1, trees: 1300, stones: 260,
    stone_gap: 2, stone_group: (3, 7), small_things: 420, home_stones: 9, reach: 40, most: 20, usual: 13, ..S2
};
/// Its land rises from the water itself, and not very far.
const S1: Rules = Rules {
    slope: 3, top: 30, sea: 0, shore: 0, hill: 6, bumpy: 12, mountain: 14, clear: 5, home_mountain: 6, trees: 1500,
    stones: 260, stone_group: (2, 6), small_things: 160, home_stones: 9, most: 31, usual: 11, ..S2
};

pub fn rules(game: Game) -> &'static Rules {
    match game {
        Game::S1 => &S1,
        Game::Widelands => &WIDELANDS,
        Game::S3 => &S3,
        Game::S4 => &S4,
        _ => &S2,
    }
}

/// Trees that grow together.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wood {
    Broad,
    Firs,
    Palms,
}

/// Names with shares; `#` stands for one of the numbers of the range.
pub type Mix = &'static [(&'static str, (u16, u16), u32)];

/// (Which trees of Widelands really stand there depends on the soil: see
/// [`crate::write`].)
pub fn trees(game: Game, wood: Wood) -> Mix {
    match (game, wood) {
        (Game::S1, Wood::Broad) => &[("s1:tree_#", (1, 8), 1)],
        (Game::S1, Wood::Firs) => &[("s1:pine_#", (1, 8), 1)],
        (Game::S1, Wood::Palms) => &[("s1:palm_#", (1, 4), 1)],
        (Game::Widelands, Wood::Broad) => &[("wl:oak_summer_old", (0, 0), 1)],
        (Game::Widelands, Wood::Firs) => &[("wl:spruce_summer_old", (0, 0), 1)],
        (Game::Widelands, Wood::Palms) => &[("wl:palm_date_desert_old", (0, 0), 1)],
        (Game::S4, Wood::Broad) => {
            &[("s4:tree01#", (10, 11), 3), ("s4:tree02#", (10, 11), 3), ("s4:tree03#", (10, 11), 3), ("s4:tree04#", (10, 11), 3), ("s4:tree05#", (10, 11), 2)]
        }
        (Game::S4, Wood::Firs) => &[("s4:tree05#", (10, 11), 7), ("s4:tree04#", (10, 11), 1), ("s4:tree01#", (10, 11), 1)],
        (Game::S4, Wood::Palms) => &[("s4:tree06#", (10, 11), 1)],
        (Game::S3, Wood::Broad) => &[("s3:tree_#", (1, 5), 10), ("s3:tree_#", (6, 9), 1)],
        (Game::S3, Wood::Firs) => &[("s3:tree_#", (6, 9), 6), ("s3:tree_#", (1, 5), 1)],
        (Game::S3, Wood::Palms) => &[("s3:tree_#", (11, 12), 1)],
        (_, Wood::Broad) => &[("s2:tree_2.#", (0, 7), 5), ("s2:tree_3.#", (0, 7), 5), ("s2:tree_8.#", (0, 7), 1)],
        (_, Wood::Firs) => &[("s2:tree_1.#", (0, 7), 5), ("s2:tree_9.#", (0, 7), 3), ("s2:tree_2.#", (0, 7), 1)],
        (_, Wood::Palms) => &[("s2:tree_4.#", (0, 7), 4), ("s2:tree_5.#", (0, 7), 4), ("s2:tree_7.#", (0, 7), 1)],
    }
}

/// Stones to cut, from many cuts to few.
pub fn stones(game: Game, landscape: u8) -> Mix {
    match game {
        Game::S1 => &[("s1:stone_#", (1, 4), 3), ("s1:stone_#", (5, 7), 1)],
        Game::Widelands => match landscape {
            wl::WASTELAND => &[("wl:blackland_rocks#", (4, 6), 3), ("wl:blackland_rocks#", (1, 3), 1)],
            wl::WINTER => &[("wl:winterland_rocks#", (4, 6), 3), ("wl:winterland_rocks#", (1, 3), 1)],
            wl::DESERT => &[("wl:desert_rocks#", (4, 6), 3), ("wl:desert_rocks#", (1, 3), 1)],
            _ => &[("wl:greenland_rocks#", (4, 6), 3), ("wl:greenland_rocks#", (1, 3), 1)],
        },
        Game::S4 => &[("s4:stonemine1_0#", (0, 9), 10), ("s4:stonemine1_1#", (0, 2), 3)],
        Game::S3 => &[("s3:cuttable_stone_#", (1, 1), 4), ("s3:cuttable_stone_#", (2, 11), 6)],
        _ => &[("s2:granite_1.#", (3, 6), 1), ("s2:granite_2.#", (3, 6), 2)],
    }
}

/// Small things to look at on a ground.
pub fn small_things(game: Game, landscape: u8, on: Class) -> Mix {
    match (game, on) {
        (Game::S1, Class::Grass | Class::Dry) => &[
            ("s1:stump", (0, 0), 4), ("s1:small_stone_#", (1, 2), 5), ("s1:dead_tree", (0, 0), 3), ("s1:sandstone_#", (1, 2), 3),
            ("s1:cross", (0, 0), 1),
        ],
        (Game::S1, Class::Desert) => {
            &[("s1:cactus_#", (1, 2), 8), ("s1:skeleton_#", (1, 2), 3), ("s1:sandstone_#", (1, 2), 3), ("s1:small_stone_#", (1, 2), 2)]
        }
        (Game::S1, Class::Sea) => &[("s1:water_tree_#", (1, 4), 3), ("s1:water_stone_#", (1, 2), 2)],
        (Game::Widelands, Class::Grass | Class::Dry) => match landscape {
            wl::WASTELAND => &[
                ("wl:pebble#", (1, 6), 10), ("wl:mushroom#", (1, 2), 14), ("wl:deadtree#", (1, 6), 6), ("wl:standing_stone6", (0, 0), 1),
                ("wl:skeleton#", (1, 4), 1),
            ],
            wl::WINTER => &[
                ("wl:pebble#", (1, 6), 14), ("wl:deadtree#", (1, 6), 4), ("wl:fallentree", (0, 0), 3), ("wl:snowman", (0, 0), 1),
                ("wl:track_winter", (0, 0), 5), ("wl:bush#", (1, 3), 4),
            ],
            wl::DESERT => &[
                ("wl:cactus#", (1, 4), 14), ("wl:grass#", (1, 3), 14), ("wl:bush#", (1, 5), 14), ("wl:pebble#", (1, 6), 6),
                ("wl:skeleton#", (1, 4), 1),
            ],
            _ => &[
                ("wl:grass#", (1, 3), 30), ("wl:bush#", (1, 5), 26), ("wl:mushroom#", (1, 2), 12), ("wl:pebble#", (1, 6), 8),
                ("wl:fallentree", (0, 0), 2), ("wl:standing_stone7", (0, 0), 1),
            ],
        },
        (Game::Widelands, Class::Mountain) => &[("wl:pebble#", (1, 6), 3), ("wl:deadtree#", (1, 6), 1)],
        (Game::Widelands, Class::Desert) if matches!(landscape, wl::DESERT | wl::WASTELAND) => {
            &[("wl:cactus#", (1, 4), 8), ("wl:pebble#", (1, 6), 5), ("wl:skeleton#", (1, 4), 2), ("wl:deadtree#", (1, 6), 1)]
        }
        (Game::Widelands, Class::Desert) => &[("wl:pebble#", (1, 6), 5), ("wl:skeleton#", (2, 2), 2), ("wl:skeleton#", (4, 4), 2)],
        (Game::S4, Class::Grass | Class::Dry) => &[
            ("s4:grass#", (1, 5), 168), ("s4:grass#", (6, 10), 94), ("s4:flower#", (1, 5), 38), ("s4:bush#", (1, 7), 29),
            ("s4:mushroom#", (1, 3), 8), ("s4:stonebrownish9", (0, 0), 5), ("s4:stonegreyish4", (0, 0), 2),
        ],
        (Game::S4, Class::Mountain) => &[("s4:grass#", (1, 7), 8), ("s4:stonebrownish9", (0, 0), 1)],
        (Game::S4, Class::Desert) => {
            &[("s4:cactus#", (1, 4), 64), ("s4:skeletondesert#", (1, 2), 20), ("s4:desertbush1", (0, 0), 10), ("s4:desertbush3", (0, 0), 9)]
        }
        (Game::S4, Class::Beach) => {
            &[("s4:seeweed2", (0, 0), 12), ("s4:mussel#", (1, 2), 20), ("s4:reed#", (1, 3), 12), ("s4:seeweed3", (0, 0), 3)]
        }
        (Game::S4, Class::Sea) => &[("s4:seeweed#", (1, 3), 19), ("s4:reed#", (1, 3), 20), ("s4:waterlily#", (1, 2), 8)],
        (Game::S3, Class::Grass | Class::Dry) => &[
            ("s3:small_shrub_#", (1, 4), 99), ("s3:small_plant_#", (1, 3), 71), ("s3:mushroom_#", (1, 3), 62),
            ("s3:flower_#", (1, 3), 28), ("s3:shrub_#", (1, 5), 36), ("s3:stone_#", (1, 4), 18), ("s3:big_stone_#", (2, 8), 32),
        ],
        (Game::S3, Class::Desert) => {
            &[("s3:cactus_#", (1, 4), 14), ("s3:bones", (0, 0), 2), ("s3:small_shrub_#", (1, 4), 2), ("s3:stone_#", (1, 4), 2)]
        }
        (Game::S3, Class::Swamp) => &[("s3:reed_#", (1, 6), 1)],
        (Game::S3, Class::Sea) => &[("s3:reef_#", (1, 4), 1)],
        (Game::S2, Class::Grass) => &[
            ("s2:decoration_#", (0, 4), 365), ("s2:decoration_34", (0, 0), 42), ("s2:decoration_#", (14, 15), 60),
            ("s2:decoration_#", (19, 20), 50), ("s2:decoration_#", (5, 8), 80), ("s2:decoration_#", (37, 39), 40),
        ],
        (Game::S2, Class::Mountain) => &[("s2:decoration_#", (37, 39), 107), ("s2:decoration_#", (40, 42), 56)],
        (Game::S2, Class::Desert) => &[("s2:decoration_#", (11, 13), 30), ("s2:decoration_#", (2, 4), 31), ("s2:decoration_#", (7, 8), 21)],
        (Game::S2, Class::Swamp) => &[("s2:decoration_#", (14, 15), 18), ("s2:decoration_#", (19, 20), 20), ("s2:decoration_#", (5, 6), 9)],
        _ => &[],
    }
}

/// Goods of a treasure.
pub fn treasures(game: Game) -> &'static [(&'static str, u16)] {
    match game {
        Game::S4 => &[
            ("s4:goldbar", 8), ("s4:ironbar", 8), ("s4:sword", 6), ("s4:bow", 6), ("s4:coal", 8), ("s4:armor", 4),
            ("s4:pickaxe", 4), ("s4:board", 8), ("s4:stone", 8),
        ],
        Game::S3 => &[
            ("s3:gold", 8), ("s3:iron", 8), ("s3:sword", 6), ("s3:bow", 6), ("s3:spear", 6), ("s3:coal", 8), ("s3:gems", 6),
            ("s3:pick", 4), ("s3:plank", 8), ("s3:stone", 8),
        ],
        _ => &[],
    }
}

/// Animals on land with their shares, by their numbers in the map.
pub fn animals(game: Game, landscape: u8) -> &'static [(u8, u32)] {
    match (game, landscape) {
        // rabbits, foxes, stags, deer, sheep
        (Game::S2, _) => &[(1, 5), (2, 2), (3, 3), (4, 4), (6, 3)],
        // see [`wl::CRITTERS`]: rabbits, wisents, wild boars, foxes, wolves
        (Game::Widelands, wl::WASTELAND) => &[(1, 4), (3, 3), (4, 4), (13, 2), (14, 1)],
        // rabbits, reindeer, moose, lynxes, foxes, wolves, bears
        (Game::Widelands, wl::WINTER) => &[(1, 4), (7, 6), (9, 3), (12, 1), (13, 1), (14, 1), (15, 1)],
        // rabbits, sheep, wild boars, chamois, foxes
        (Game::Widelands, wl::DESERT) => &[(1, 5), (2, 3), (4, 2), (5, 3), (13, 2)],
        // rabbits, sheep, wisents, wild boars, deer, stags, martens, badgers, foxes, wolves
        (Game::Widelands, _) => &[(1, 5), (2, 2), (3, 1), (4, 3), (6, 5), (8, 3), (10, 1), (11, 1), (13, 2), (14, 1)],
        _ => &[],
    }
}

/// Lives on the water.
pub fn duck(game: Game) -> u8 {
    match game {
        Game::S2 => 5,
        Game::Widelands => wl::CRITTERS.len() as u8,
        _ => 0,
    }
}

/// All ores of a game with the setting for each.
pub fn ores(game: Game) -> &'static [(Resource, &'static str)] {
    match game {
        Game::S3 => &[
            (Resource::Gems, "gems"), (Resource::Sulfur, "sulfur"), (Resource::Gold, "gold"), (Resource::Iron, "iron"),
            (Resource::Coal, "coal"),
        ],
        Game::S4 => &[
            (Resource::Sulfur, "sulfur"), (Resource::Gold, "gold"), (Resource::Stone, "granite"), (Resource::Iron, "iron"),
            (Resource::Coal, "coal"),
        ],
        _ => &[
            (Resource::Stone, "granite"), (Resource::Gold, "gold"), (Resource::Iron, "iron"), (Resource::Coal, "coal"),
        ],
    }
}

/// One name of a mix.
pub fn pick(mix: Mix, chance: u32) -> String {
    let all: u32 = mix.iter().map(|m| m.2).sum();
    let mut n = ((u64::from(chance) * u64::from(all)) >> 32) as u32;
    for &(name, (low, high), share) in mix {
        if n >= share {
            n -= share;
            continue;
        }
        let number = low + (crate::num::mix(chance.into()) % u64::from(high - low + 1)) as u16;
        // 10 and 11 stand for the letters of tree01a and tree01b
        let word = match number {
            10 | 11 if name.starts_with("s4:tree") => ["a", "b"][usize::from(number) - 10].to_owned(),
            n => n.to_string(),
        };
        return name.replace('#', &word);
    }
    String::new()
}

#[cfg(test)]
mod tests {
    use super::*;
    use wusel_map::doc::ThingKind;
    use wusel_map::names::{ObjectKind, object_kind, object_number, thing_number};

    #[test]
    fn all_names_exist() {
        for game in crate::settings::GAMES {
            let check = |mix: Mix, kind: Option<ObjectKind>| {
                for n in 0..400u32 {
                    let name = pick(mix, n.wrapping_mul(0x9e37_79b9));
                    let is_there = match name.strip_prefix("wl:") {
                        Some(own) => game == Game::Widelands && wl::size(own).is_some(),
                        None => object_number(game, &name).is_some(),
                    };
                    assert!(is_there, "{name}");
                    assert!(kind.is_none_or(|k| object_kind(&name) == k), "{name}");
                }
            };
            for w in [Wood::Broad, Wood::Firs, Wood::Palms] {
                let is_plant = game == Game::S1 && w == Wood::Palms;
                check(trees(game, w), Some(if is_plant { ObjectKind::DesertPlant } else { ObjectKind::Tree }));
            }
            for landscape in 0..4 {
                check(stones(game, landscape), Some(ObjectKind::Stone));
                for c in Class::ALL {
                    let mix = small_things(game, landscape, c);
                    if !mix.is_empty() {
                        check(mix, None);
                    }
                }
                let most = wusel_map::tools::animals(game);
                assert!(animals(game, landscape).iter().all(|a| (1..=most).contains(&a.0)));
            }
            assert_eq!(duck(Game::Widelands), wl::CRITTERS.iter().position(|c| *c == "duck").unwrap() as u8 + 1);
            for (name, _) in treasures(game) {
                assert!(thing_number(game, ThingKind::Goods, name).is_some(), "{name}");
            }
        }
    }
}
