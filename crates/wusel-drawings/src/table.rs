// SPDX-License-Identifier: GPL-3.0-or-later

//! Written by `art/buildings/pack.py`.

use crate::{Art, Kind, Manner, Picture, Plan, Yard};

#[rustfmt::skip]
static S2_ROMANS_CHARBURNER: [Picture; 7] = [
    Picture::new(include_bytes!("../pictures/s2-romans/charburner-house.png"), [46, 43], false),
    Picture::new(include_bytes!("../pictures/s2-romans/charburner-shadow.png"), [4, 11], true),
    Picture::new(include_bytes!("../pictures/s2-romans/charburner-frame.png"), [44, 44], false),
    Picture::new(include_bytes!("../pictures/s2-romans/charburner-frameshadow.png"), [42, 15], true),
    Picture::new(include_bytes!("../pictures/s2-romans/charburner-door.png"), [-7, 8], false),
    Picture::new(include_bytes!("../pictures/s2-romans/charburner-winter.png"), [46, 43], false),
    Picture::new(include_bytes!("../pictures/s2-romans/charburner-winterdoor.png"), [-7, 8], false),
];

#[rustfmt::skip]
static S2_ROMANS_RESIDENCE: [Picture; 7] = [
    Picture::new(include_bytes!("../pictures/s2-romans/residence-house.png"), [51, 56], false),
    Picture::new(include_bytes!("../pictures/s2-romans/residence-shadow.png"), [-5, 17], true),
    Picture::new(include_bytes!("../pictures/s2-romans/residence-frame.png"), [48, 57], false),
    Picture::new(include_bytes!("../pictures/s2-romans/residence-frameshadow.png"), [45, 18], true),
    Picture::new(include_bytes!("../pictures/s2-romans/residence-door.png"), [-7, 8], false),
    Picture::new(include_bytes!("../pictures/s2-romans/residence-winter.png"), [51, 56], false),
    Picture::new(include_bytes!("../pictures/s2-romans/residence-winterdoor.png"), [-7, 8], false),
];

#[rustfmt::skip]
static S2_ROMANS_HEALER: [Picture; 7] = [
    Picture::new(include_bytes!("../pictures/s2-romans/healer-house.png"), [40, 44], false),
    Picture::new(include_bytes!("../pictures/s2-romans/healer-shadow.png"), [-26, 15], true),
    Picture::new(include_bytes!("../pictures/s2-romans/healer-frame.png"), [30, 45], false),
    Picture::new(include_bytes!("../pictures/s2-romans/healer-frameshadow.png"), [28, 19], true),
    Picture::new(include_bytes!("../pictures/s2-romans/healer-door.png"), [-7, 8], false),
    Picture::new(include_bytes!("../pictures/s2-romans/healer-winter.png"), [40, 44], false),
    Picture::new(include_bytes!("../pictures/s2-romans/healer-winterdoor.png"), [-7, 8], false),
];

#[rustfmt::skip]
static S2_ROMANS_LABORATORY: [Picture; 7] = [
    Picture::new(include_bytes!("../pictures/s2-romans/laboratory-house.png"), [48, 52], false),
    Picture::new(include_bytes!("../pictures/s2-romans/laboratory-shadow.png"), [-39, 11], true),
    Picture::new(include_bytes!("../pictures/s2-romans/laboratory-frame.png"), [46, 47], false),
    Picture::new(include_bytes!("../pictures/s2-romans/laboratory-frameshadow.png"), [44, 14], true),
    Picture::new(include_bytes!("../pictures/s2-romans/laboratory-door.png"), [-9, 6], false),
    Picture::new(include_bytes!("../pictures/s2-romans/laboratory-winter.png"), [48, 52], false),
    Picture::new(include_bytes!("../pictures/s2-romans/laboratory-winterdoor.png"), [-9, 6], false),
];

#[rustfmt::skip]
static S3_ROMANS_HUNTER: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-romans/hunter-house.png"), [47, 63], false),
    Picture::new(include_bytes!("../pictures/s3-romans/hunter-shadow.png"), [41, 19], true),
    Picture::new(include_bytes!("../pictures/s3-romans/hunter-frame.png"), [52, 61], false),
    Picture::new(include_bytes!("../pictures/s3-romans/hunter-frameshadow.png"), [48, 27], true),
];

#[rustfmt::skip]
static S3_ROMANS_STONEMINE: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-romans/stonemine-house.png"), [52, 77], false),
    Picture::new(include_bytes!("../pictures/s3-romans/stonemine-shadow.png"), [42, 34], true),
    Picture::new(include_bytes!("../pictures/s3-romans/stonemine-frame.png"), [48, 77], false),
    Picture::new(include_bytes!("../pictures/s3-romans/stonemine-frameshadow.png"), [43, 34], true),
];

#[rustfmt::skip]
static S3_EGYPTIANS_CHARBURNER: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-egyptians/charburner-house.png"), [56, 74], false),
    Picture::new(include_bytes!("../pictures/s3-egyptians/charburner-shadow.png"), [54, 40], true),
    Picture::new(include_bytes!("../pictures/s3-egyptians/charburner-frame.png"), [35, 66], false),
    Picture::new(include_bytes!("../pictures/s3-egyptians/charburner-frameshadow.png"), [33, 35], true),
];

#[rustfmt::skip]
static S3_EGYPTIANS_HUNTER: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-egyptians/hunter-house.png"), [54, 77], false),
    Picture::new(include_bytes!("../pictures/s3-egyptians/hunter-shadow.png"), [52, 35], true),
    Picture::new(include_bytes!("../pictures/s3-egyptians/hunter-frame.png"), [54, 64], false),
    Picture::new(include_bytes!("../pictures/s3-egyptians/hunter-frameshadow.png"), [46, 28], true),
];

#[rustfmt::skip]
static S3_EGYPTIANS_STONEMINE: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-egyptians/stonemine-house.png"), [47, 75], false),
    Picture::new(include_bytes!("../pictures/s3-egyptians/stonemine-shadow.png"), [38, 34], true),
    Picture::new(include_bytes!("../pictures/s3-egyptians/stonemine-frame.png"), [47, 60], false),
    Picture::new(include_bytes!("../pictures/s3-egyptians/stonemine-frameshadow.png"), [39, 24], true),
];

#[rustfmt::skip]
static S3_ASIANS_CHARBURNER: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-asians/charburner-house.png"), [59, 84], false),
    Picture::new(include_bytes!("../pictures/s3-asians/charburner-shadow.png"), [52, 46], true),
    Picture::new(include_bytes!("../pictures/s3-asians/charburner-frame.png"), [54, 76], false),
    Picture::new(include_bytes!("../pictures/s3-asians/charburner-frameshadow.png"), [50, 43], true),
];

#[rustfmt::skip]
static S3_ASIANS_HUNTER: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-asians/hunter-house.png"), [79, 86], false),
    Picture::new(include_bytes!("../pictures/s3-asians/hunter-shadow.png"), [76, 28], true),
    Picture::new(include_bytes!("../pictures/s3-asians/hunter-frame.png"), [79, 86], false),
    Picture::new(include_bytes!("../pictures/s3-asians/hunter-frameshadow.png"), [75, 37], true),
];

#[rustfmt::skip]
static S3_ASIANS_STONEMINE: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-asians/stonemine-house.png"), [49, 83], false),
    Picture::new(include_bytes!("../pictures/s3-asians/stonemine-shadow.png"), [42, 43], true),
    Picture::new(include_bytes!("../pictures/s3-asians/stonemine-frame.png"), [45, 83], false),
    Picture::new(include_bytes!("../pictures/s3-asians/stonemine-frameshadow.png"), [34, 43], true),
];

#[rustfmt::skip]
static S3_AMAZONS_CHARBURNER: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-amazons/charburner-house.png"), [60, 71], false),
    Picture::new(include_bytes!("../pictures/s3-amazons/charburner-shadow.png"), [53, 35], true),
    Picture::new(include_bytes!("../pictures/s3-amazons/charburner-frame.png"), [58, 63], false),
    Picture::new(include_bytes!("../pictures/s3-amazons/charburner-frameshadow.png"), [50, 33], true),
];

#[rustfmt::skip]
static S3_AMAZONS_HUNTER: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-amazons/hunter-house.png"), [46, 68], false),
    Picture::new(include_bytes!("../pictures/s3-amazons/hunter-shadow.png"), [44, 33], true),
    Picture::new(include_bytes!("../pictures/s3-amazons/hunter-frame.png"), [38, 67], false),
    Picture::new(include_bytes!("../pictures/s3-amazons/hunter-frameshadow.png"), [28, 33], true),
];

#[rustfmt::skip]
static S3_AMAZONS_STONEMINE: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-amazons/stonemine-house.png"), [52, 74], false),
    Picture::new(include_bytes!("../pictures/s3-amazons/stonemine-shadow.png"), [47, 33], true),
    Picture::new(include_bytes!("../pictures/s3-amazons/stonemine-frame.png"), [52, 74], false),
    Picture::new(include_bytes!("../pictures/s3-amazons/stonemine-frameshadow.png"), [47, 35], true),
];

#[rustfmt::skip]
static S4_ROMANS_CHARBURNER: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-romans/charburner-house.png"), [60, 86], false),
    Picture::new(include_bytes!("../pictures/s4-romans/charburner-shadow.png"), [49, 34], true),
    Picture::new(include_bytes!("../pictures/s4-romans/charburner-frame.png"), [59, 86], false),
    Picture::new(include_bytes!("../pictures/s4-romans/charburner-frameshadow.png"), [54, 34], true),
];

#[rustfmt::skip]
static S4_ROMANS_GEMSMINE: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-romans/gemsmine-house.png"), [104, 149], false),
    Picture::new(include_bytes!("../pictures/s4-romans/gemsmine-shadow.png"), [99, 72], true),
    Picture::new(include_bytes!("../pictures/s4-romans/gemsmine-frame.png"), [87, 141], false),
    Picture::new(include_bytes!("../pictures/s4-romans/gemsmine-frameshadow.png"), [76, 65], true),
];

#[rustfmt::skip]
static S4_ROMANS_STOREHOUSE: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-romans/storehouse-house.png"), [106, 173], false),
    Picture::new(include_bytes!("../pictures/s4-romans/storehouse-shadow.png"), [101, 106], true),
    Picture::new(include_bytes!("../pictures/s4-romans/storehouse-frame.png"), [99, 169], false),
    Picture::new(include_bytes!("../pictures/s4-romans/storehouse-frameshadow.png"), [97, 104], true),
];

#[rustfmt::skip]
static S4_VIKINGS_LABORATORY: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-vikings/laboratory-house.png"), [122, 142], false),
    Picture::new(include_bytes!("../pictures/s4-vikings/laboratory-shadow.png"), [111, 39], true),
    Picture::new(include_bytes!("../pictures/s4-vikings/laboratory-frame.png"), [119, 142], false),
    Picture::new(include_bytes!("../pictures/s4-vikings/laboratory-frameshadow.png"), [98, 42], true),
];

#[rustfmt::skip]
static S4_VIKINGS_STOREHOUSE: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-vikings/storehouse-house.png"), [106, 183], false),
    Picture::new(include_bytes!("../pictures/s4-vikings/storehouse-shadow.png"), [101, 80], true),
    Picture::new(include_bytes!("../pictures/s4-vikings/storehouse-frame.png"), [104, 183], false),
    Picture::new(include_bytes!("../pictures/s4-vikings/storehouse-frameshadow.png"), [98, 78], true),
];

#[rustfmt::skip]
static S4_MAYANS_CHARBURNER: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-mayans/charburner-house.png"), [97, 102], false),
    Picture::new(include_bytes!("../pictures/s4-mayans/charburner-shadow.png"), [95, 47], true),
    Picture::new(include_bytes!("../pictures/s4-mayans/charburner-frame.png"), [97, 86], false),
    Picture::new(include_bytes!("../pictures/s4-mayans/charburner-frameshadow.png"), [95, 46], true),
];

#[rustfmt::skip]
static S4_TROJANS_CHARBURNER: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-trojans/charburner-house.png"), [59, 94], false),
    Picture::new(include_bytes!("../pictures/s4-trojans/charburner-shadow.png"), [53, 42], true),
    Picture::new(include_bytes!("../pictures/s4-trojans/charburner-frame.png"), [56, 93], false),
    Picture::new(include_bytes!("../pictures/s4-trojans/charburner-frameshadow.png"), [52, 41], true),
];

pub static ALL: [Art; 22] = [
    Art {
        kind: Kind::Charburner,
        manner: Manner::S2Romans,
        pictures: &S2_ROMANS_CHARBURNER,
        snow: true,
        door_y: 13,
        smoke: Some((2, [-20, -16])),
        yard: None,
        plan: None,
    },
    Art {
        kind: Kind::Residence,
        manner: Manner::S2Romans,
        pictures: &S2_ROMANS_RESIDENCE,
        snow: true,
        door_y: 13,
        smoke: None,
        yard: None,
        plan: None,
    },
    Art {
        kind: Kind::Healer,
        manner: Manner::S2Romans,
        pictures: &S2_ROMANS_HEALER,
        snow: true,
        door_y: 13,
        smoke: None,
        yard: None,
        plan: None,
    },
    Art {
        kind: Kind::Laboratory,
        manner: Manner::S2Romans,
        pictures: &S2_ROMANS_LABORATORY,
        snow: true,
        door_y: 14,
        smoke: Some((1, [13, -48])),
        yard: None,
        plan: None,
    },
    Art {
        kind: Kind::Hunter,
        manner: Manner::S3Romans,
        pictures: &S3_ROMANS_HUNTER,
        snow: false,
        door_y: 0,
        smoke: Some((0, [-6, -62])),
        yard: Some(Yard { flag: [32, -27], door: [25, 16], goods: [-18, 22] }),
        plan: None,
    },
    Art {
        kind: Kind::Stonemine,
        manner: Manner::S3Romans,
        pictures: &S3_ROMANS_STONEMINE,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [-19, -73], door: [-29, 17], goods: [-2, 28] }),
        plan: None,
    },
    Art {
        kind: Kind::Charburner,
        manner: Manner::S3Egyptians,
        pictures: &S3_EGYPTIANS_CHARBURNER,
        snow: false,
        door_y: 0,
        smoke: Some((0, [61, -67])),
        yard: Some(Yard { flag: [9, -53], door: [-10, 10], goods: [22, 27] }),
        plan: None,
    },
    Art {
        kind: Kind::Hunter,
        manner: Manner::S3Egyptians,
        pictures: &S3_EGYPTIANS_HUNTER,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [-14, -58], door: [-29, 6], goods: [-15, 29] }),
        plan: None,
    },
    Art {
        kind: Kind::Stonemine,
        manner: Manner::S3Egyptians,
        pictures: &S3_EGYPTIANS_STONEMINE,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [-20, -53], door: [-21, 11], goods: [-14, 29] }),
        plan: None,
    },
    Art {
        kind: Kind::Charburner,
        manner: Manner::S3Asians,
        pictures: &S3_ASIANS_CHARBURNER,
        snow: false,
        door_y: 0,
        smoke: Some((0, [39, -9])),
        yard: Some(Yard { flag: [17, -45], door: [-18, 15], goods: [-1, 27] }),
        plan: None,
    },
    Art {
        kind: Kind::Hunter,
        manner: Manner::S3Asians,
        pictures: &S3_ASIANS_HUNTER,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [0, -57], door: [0, 23], goods: [-27, 18] }),
        plan: None,
    },
    Art {
        kind: Kind::Stonemine,
        manner: Manner::S3Asians,
        pictures: &S3_ASIANS_STONEMINE,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [0, -63], door: [-14, 12], goods: [-3, 29] }),
        plan: None,
    },
    Art {
        kind: Kind::Charburner,
        manner: Manner::S3Amazons,
        pictures: &S3_AMAZONS_CHARBURNER,
        snow: false,
        door_y: 0,
        smoke: Some((0, [-28, -21])),
        yard: Some(Yard { flag: [6, -63], door: [24, 9], goods: [33, 14] }),
        plan: None,
    },
    Art {
        kind: Kind::Hunter,
        manner: Manner::S3Amazons,
        pictures: &S3_AMAZONS_HUNTER,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [0, -61], door: [-12, 15], goods: [4, 30] }),
        plan: None,
    },
    Art {
        kind: Kind::Stonemine,
        manner: Manner::S3Amazons,
        pictures: &S3_AMAZONS_STONEMINE,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [0, -68], door: [-36, 29], goods: [-2, 33] }),
        plan: None,
    },
    Art {
        kind: Kind::Charburner,
        manner: Manner::S4Romans,
        pictures: &S4_ROMANS_CHARBURNER,
        snow: false,
        door_y: 0,
        smoke: Some((0, [-25, -15])),
        yard: Some(Yard { flag: [31, -50], door: [38, 13], goods: [57, 39] }),
        plan: Some(Plan { blocked: &[(-2, -1, -1), (-1, -1, 1), (0, 0, 2), (1, -1, 3), (2, -1, 4), (3, 0, 2), (4, 1, 3)], door: [3, 3], takes: [5, 3], gives: [4, 5], works: [2, 5] }),
    },
    Art {
        kind: Kind::GemsMine,
        manner: Manner::S4Romans,
        pictures: &S4_ROMANS_GEMSMINE,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [-17, -135], door: [-25, 19], goods: [-17, 53] }),
        plan: Some(Plan { blocked: &[(-5, -3, -3), (-4, -3, -2), (-3, -5, -1), (-2, -4, -1), (-1, -4, 1), (0, -3, 2), (1, 0, 2), (2, 0, 3), (3, -1, -1), (3, 3, 3)], door: [-1, 1], takes: [4, 4], gives: [1, 4], works: [-1, 4] }),
    },
    Art {
        kind: Kind::Storehouse,
        manner: Manner::S4Romans,
        pictures: &S4_ROMANS_STOREHOUSE,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [0, -161], door: [46, -22], goods: [21, 14] }),
        plan: Some(Plan { blocked: &[(-8, -4, -4), (-7, -4, -3), (-6, -4, -1), (-5, -4, 0), (-4, -4, 1), (-3, -4, -3), (-3, 0, 2), (-2, -4, -4), (-2, 1, 3), (-1, 2, 3)], door: [1, -1], takes: [-2, -1], gives: [1, 1], works: [1, 0] }),
    },
    Art {
        kind: Kind::Laboratory,
        manner: Manner::S4Vikings,
        pictures: &S4_VIKINGS_LABORATORY,
        snow: false,
        door_y: 0,
        smoke: Some((0, [-29, 9])),
        yard: Some(Yard { flag: [32, -50], door: [3, 43], goods: [-11, 83] }),
        plan: Some(Plan { blocked: &[(-3, -2, -2), (-2, -2, -1), (-1, -5, 1), (0, -4, 2), (1, -4, 3), (2, -3, 2), (3, -2, 1), (4, 0, 1)], door: [2, 4], takes: [-1, 5], gives: [3, 7], works: [3, 6] }),
    },
    Art {
        kind: Kind::Storehouse,
        manner: Manner::S4Vikings,
        pictures: &S4_VIKINGS_STOREHOUSE,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [92, -93], door: [30, -24], goods: [21, 14] }),
        plan: Some(Plan { blocked: &[(-6, -1, -1), (-5, -4, -4), (-5, -2, 0), (-4, -4, 1), (-3, -4, -3), (-3, -1, 2), (-2, -4, -4), (-2, 1, 3), (-1, -4, -4), (-1, 2, 3), (0, 3, 3)], door: [0, -2], takes: [-2, -1], gives: [1, 1], works: [0, -1] }),
    },
    Art {
        kind: Kind::Charburner,
        manner: Manner::S4Mayans,
        pictures: &S4_MAYANS_CHARBURNER,
        snow: false,
        door_y: 0,
        smoke: Some((0, [-39, -24])),
        yard: Some(Yard { flag: [12, -44], door: [36, 11], goods: [52, 33] }),
        plan: Some(Plan { blocked: &[(-4, 0, 0), (-3, -1, 1), (-2, -1, 2), (-1, -2, 2), (0, -1, 2), (1, -2, 3), (2, -2, 1), (3, -2, 3), (4, -1, 3), (5, 1, 1)], door: [2, 2], takes: [4, 2], gives: [4, 3], works: [2, 5] }),
    },
    Art {
        kind: Kind::Charburner,
        manner: Manner::S4Trojans,
        pictures: &S4_TROJANS_CHARBURNER,
        snow: false,
        door_y: 0,
        smoke: Some((0, [53, -9])),
        yard: Some(Yard { flag: [19, -58], door: [-14, 13], goods: [-44, 28] }),
        plan: Some(Plan { blocked: &[(-2, -1, -1), (-1, -2, 0), (0, -2, 2), (1, 1, 3), (2, 2, 4), (3, 1, 4), (4, 4, 4)], door: [0, 1], takes: [-1, 2], gives: [1, 4], works: [3, 4] }),
    },
];
