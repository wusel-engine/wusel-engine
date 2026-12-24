// SPDX-License-Identifier: GPL-3.0-or-later

//! Written by `art/people/pack_folk.py`.

use crate::sheet::Sheet;

/// For each trade what is always worn, and what is only there while nothing else is carried.
#[rustfmt::skip]
pub static OUTFITS: [[Sheet; 2]; 36] = [
    [
        Sheet::new(include_bytes!("../folk/reed_farmer-dress.png"), [12, 8], [20, 32]),
        Sheet::new(include_bytes!("../folk/reed_farmer-tool.png"), [12, 8], [20, 32]),
    ],
    [
        Sheet::new(include_bytes!("../folk/gardener-dress.png"), [12, 8], [20, 32]),
        Sheet::new(include_bytes!("../folk/gardener-tool.png"), [12, 8], [20, 32]),
    ],
    [
        Sheet::new(include_bytes!("../folk/berry_farmer-dress.png"), [12, 8], [20, 32]),
        Sheet::new(include_bytes!("../folk/berry_farmer-tool.png"), [12, 8], [20, 32]),
    ],
    [
        Sheet::new(include_bytes!("../folk/cassava_farmer-dress.png"), [12, 8], [20, 32]),
        Sheet::new(include_bytes!("../folk/cassava_farmer-tool.png"), [12, 8], [20, 32]),
    ],
    [
        Sheet::new(include_bytes!("../folk/cocoa_farmer-dress.png"), [12, 8], [20, 32]),
        Sheet::new(include_bytes!("../folk/cocoa_farmer-tool.png"), [12, 8], [20, 32]),
    ],
    [
        Sheet::new(include_bytes!("../folk/blackroot_farmer-dress.png"), [12, 8], [20, 32]),
        Sheet::new(include_bytes!("../folk/blackroot_farmer-tool.png"), [12, 8], [20, 32]),
    ],
    [
        Sheet::new(include_bytes!("../folk/fruit_collector-dress.png"), [12, 8], [20, 32]),
        Sheet::new(include_bytes!("../folk/fruit_collector-tool.png"), [12, 8], [20, 32]),
    ],
    [
        Sheet::new(include_bytes!("../folk/liana_cutter-dress.png"), [12, 8], [20, 32]),
        Sheet::new(include_bytes!("../folk/liana_cutter-tool.png"), [12, 8], [20, 32]),
    ],
    [
        Sheet::new(include_bytes!("../folk/claydigger-dress.png"), [12, 8], [20, 32]),
        Sheet::new(include_bytes!("../folk/claydigger-tool.png"), [12, 8], [20, 32]),
    ],
    [
        Sheet::new(include_bytes!("../folk/diker-dress.png"), [12, 8], [20, 32]),
        Sheet::new(include_bytes!("../folk/diker-tool.png"), [12, 8], [20, 32]),
    ],
    [
        Sheet::new(include_bytes!("../folk/gamekeeper-dress.png"), [12, 8], [20, 32]),
        Sheet::new(include_bytes!("../folk/gamekeeper-tool.png"), [12, 8], [20, 32]),
    ],
    [
        Sheet::new(include_bytes!("../folk/wilderness_keeper-dress.png"), [12, 8], [20, 32]),
        Sheet::new(include_bytes!("../folk/wilderness_keeper-tool.png"), [12, 8], [20, 32]),
    ],
    [
        Sheet::new(include_bytes!("../folk/fishbreeder-dress.png"), [12, 8], [20, 32]),
        Sheet::new(include_bytes!("../folk/fishbreeder-tool.png"), [12, 8], [20, 32]),
    ],
    [
        Sheet::new(include_bytes!("../folk/beekeeper-dress.png"), [12, 8], [20, 32]),
        Sheet::new(include_bytes!("../folk/beekeeper-tool.png"), [12, 8], [20, 32]),
    ],
    [
        Sheet::new(include_bytes!("../folk/shepherd-dress.png"), [12, 8], [20, 32]),
        Sheet::new(include_bytes!("../folk/shepherd-tool.png"), [12, 8], [20, 32]),
    ],
    [
        Sheet::new(include_bytes!("../folk/spiderbreeder-dress.png"), [12, 8], [20, 32]),
        Sheet::new(include_bytes!("../folk/spiderbreeder-tool.png"), [12, 8], [20, 32]),
    ],
    [
        Sheet::new(include_bytes!("../folk/cattlebreeder-dress.png"), [12, 8], [20, 32]),
        Sheet::new(include_bytes!("../folk/cattlebreeder-tool.png"), [12, 8], [20, 32]),
    ],
    [
        Sheet::new(include_bytes!("../folk/horsebreeder-dress.png"), [12, 8], [20, 32]),
        Sheet::new(include_bytes!("../folk/horsebreeder-tool.png"), [12, 8], [20, 32]),
    ],
    [
        Sheet::new(include_bytes!("../folk/reindeer_breeder-dress.png"), [12, 8], [20, 32]),
        Sheet::new(include_bytes!("../folk/reindeer_breeder-tool.png"), [12, 8], [20, 32]),
    ],
    [
        Sheet::new(include_bytes!("../folk/tapir_breeder-dress.png"), [12, 8], [20, 32]),
        Sheet::new(include_bytes!("../folk/tapir_breeder-tool.png"), [12, 8], [20, 32]),
    ],
    [
        Sheet::new(include_bytes!("../folk/recruit-dress.png"), [12, 8], [20, 32]),
        Sheet::new(include_bytes!("../folk/recruit-tool.png"), [12, 8], [20, 32]),
    ],
    [
        Sheet::new(include_bytes!("../folk/trainer-dress.png"), [12, 8], [20, 32]),
        Sheet::new(include_bytes!("../folk/trainer-tool.png"), [12, 8], [20, 32]),
    ],
    [
        Sheet::new(include_bytes!("../folk/weaver-dress.png"), [12, 8], [20, 32]),
        Sheet::new(include_bytes!("../folk/weaver-tool.png"), [12, 8], [20, 32]),
    ],
    [
        Sheet::new(include_bytes!("../folk/seamstress-dress.png"), [12, 8], [20, 32]),
        Sheet::new(include_bytes!("../folk/seamstress-tool.png"), [12, 8], [20, 32]),
    ],
    [
        Sheet::new(include_bytes!("../folk/seamstress_master-dress.png"), [12, 8], [20, 32]),
        Sheet::new(include_bytes!("../folk/seamstress_master-tool.png"), [12, 8], [20, 32]),
    ],
    [
        Sheet::new(include_bytes!("../folk/dressmaker-dress.png"), [12, 8], [20, 32]),
        Sheet::new(include_bytes!("../folk/dressmaker-tool.png"), [12, 8], [20, 32]),
    ],
    [
        Sheet::new(include_bytes!("../folk/innkeeper-dress.png"), [12, 8], [20, 32]),
        Sheet::new(include_bytes!("../folk/innkeeper-tool.png"), [12, 8], [20, 32]),
    ],
    [
        Sheet::new(include_bytes!("../folk/landlady-dress.png"), [12, 8], [20, 32]),
        Sheet::new(include_bytes!("../folk/landlady-tool.png"), [12, 8], [20, 32]),
    ],
    [
        Sheet::new(include_bytes!("../folk/cook-dress.png"), [12, 8], [20, 32]),
        Sheet::new(include_bytes!("../folk/cook-tool.png"), [12, 8], [20, 32]),
    ],
    [
        Sheet::new(include_bytes!("../folk/smoker-dress.png"), [12, 8], [20, 32]),
        Sheet::new(include_bytes!("../folk/smoker-tool.png"), [12, 8], [20, 32]),
    ],
    [
        Sheet::new(include_bytes!("../folk/lime_burner-dress.png"), [12, 8], [20, 32]),
        Sheet::new(include_bytes!("../folk/lime_burner-tool.png"), [12, 8], [20, 32]),
    ],
    [
        Sheet::new(include_bytes!("../folk/brickmaker-dress.png"), [12, 8], [20, 32]),
        Sheet::new(include_bytes!("../folk/brickmaker-tool.png"), [12, 8], [20, 32]),
    ],
    [
        Sheet::new(include_bytes!("../folk/gold_smelter-dress.png"), [12, 8], [20, 32]),
        Sheet::new(include_bytes!("../folk/gold_smelter-tool.png"), [12, 8], [20, 32]),
    ],
    [
        Sheet::new(include_bytes!("../folk/stone_carver-dress.png"), [12, 8], [20, 32]),
        Sheet::new(include_bytes!("../folk/stone_carver-tool.png"), [12, 8], [20, 32]),
    ],
    [
        Sheet::new(include_bytes!("../folk/armorsmith-dress.png"), [12, 8], [20, 32]),
        Sheet::new(include_bytes!("../folk/armorsmith-tool.png"), [12, 8], [20, 32]),
    ],
    [
        Sheet::new(include_bytes!("../folk/helmsmith-dress.png"), [12, 8], [20, 32]),
        Sheet::new(include_bytes!("../folk/helmsmith-tool.png"), [12, 8], [20, 32]),
    ],
];

#[rustfmt::skip]
pub static BEASTS: [Sheet; 4] = [
    Sheet::new(include_bytes!("../folk/ox.png"), [6, 8], [20, 32]),
    Sheet::new(include_bytes!("../folk/horse.png"), [6, 8], [20, 32]),
    Sheet::new(include_bytes!("../folk/reindeer.png"), [6, 8], [20, 32]),
    Sheet::new(include_bytes!("../folk/tapir.png"), [6, 8], [20, 32]),
];

/// Where the foot of the ware in the basket of a pack animal is, from its point, for each direction and step.
#[rustfmt::skip]
pub static LOADS: [[[[i8; 2]; 8]; 6]; 4] = [
    [
        [[0, -9], [0, -9], [0, -9], [0, -9], [0, -9], [0, -9], [0, -9], [0, -9]],
        [[-3, -10], [-3, -10], [-3, -9], [-3, -9], [-3, -10], [-3, -10], [-3, -9], [-3, -9]],
        [[-3, -13], [-3, -13], [-3, -12], [-3, -12], [-3, -13], [-3, -13], [-3, -12], [-3, -12]],
        [[0, -13], [0, -13], [0, -13], [0, -13], [0, -13], [0, -13], [0, -13], [0, -13]],
        [[3, -13], [3, -13], [3, -12], [3, -12], [3, -13], [3, -13], [3, -12], [3, -12]],
        [[3, -10], [3, -10], [3, -9], [3, -9], [3, -10], [3, -10], [3, -9], [3, -9]],
    ],
    [
        [[0, -10], [0, -10], [0, -9], [0, -9], [0, -10], [0, -10], [0, -9], [0, -9]],
        [[-3, -10], [-3, -10], [-3, -10], [-3, -10], [-3, -10], [-3, -10], [-3, -10], [-3, -10]],
        [[-3, -13], [-3, -13], [-3, -13], [-3, -13], [-3, -13], [-3, -13], [-3, -13], [-3, -13]],
        [[0, -14], [0, -14], [0, -13], [0, -13], [0, -14], [0, -14], [0, -13], [0, -13]],
        [[3, -13], [3, -13], [3, -13], [3, -13], [3, -13], [3, -13], [3, -13], [3, -13]],
        [[3, -10], [3, -10], [3, -10], [3, -10], [3, -10], [3, -10], [3, -10], [3, -10]],
    ],
    [
        [[0, -10], [0, -10], [0, -9], [0, -9], [0, -10], [0, -10], [0, -9], [0, -9]],
        [[-3, -10], [-3, -10], [-3, -10], [-3, -10], [-3, -10], [-3, -10], [-3, -10], [-3, -10]],
        [[-3, -13], [-3, -13], [-3, -12], [-3, -12], [-3, -13], [-3, -13], [-3, -12], [-3, -12]],
        [[0, -13], [0, -13], [0, -13], [0, -13], [0, -13], [0, -13], [0, -13], [0, -13]],
        [[3, -13], [3, -13], [3, -12], [3, -12], [3, -13], [3, -13], [3, -12], [3, -12]],
        [[3, -10], [3, -10], [3, -10], [3, -10], [3, -10], [3, -10], [3, -10], [3, -10]],
    ],
    [
        [[-1, -8], [-1, -8], [-1, -8], [-1, -8], [-1, -8], [-1, -8], [-1, -8], [-1, -8]],
        [[-4, -9], [-4, -9], [-4, -9], [-4, -9], [-4, -9], [-4, -9], [-4, -9], [-4, -9]],
        [[-2, -12], [-2, -12], [-2, -12], [-2, -12], [-2, -12], [-2, -12], [-2, -12], [-2, -12]],
        [[1, -12], [1, -12], [1, -12], [1, -12], [1, -12], [1, -12], [1, -12], [1, -12]],
        [[4, -12], [4, -12], [4, -11], [4, -11], [4, -12], [4, -12], [4, -11], [4, -11]],
        [[2, -9], [2, -9], [2, -8], [2, -8], [2, -9], [2, -9], [2, -8], [2, -8]],
    ],
];
