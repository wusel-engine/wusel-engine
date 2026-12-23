// SPDX-License-Identifier: GPL-3.0-or-later

//! Written by `art/buildings/pack.py`.

use crate::{Art, Kind, Manner, Picture};

#[rustfmt::skip]
static CHARBURNER: [Picture; 7] = [
    Picture::new(include_bytes!("../pictures/s2-romans/charburner-house.png"), [46, 43], false),
    Picture::new(include_bytes!("../pictures/s2-romans/charburner-shadow.png"), [4, 11], true),
    Picture::new(include_bytes!("../pictures/s2-romans/charburner-frame.png"), [44, 44], false),
    Picture::new(include_bytes!("../pictures/s2-romans/charburner-frameshadow.png"), [42, 15], true),
    Picture::new(include_bytes!("../pictures/s2-romans/charburner-door.png"), [-7, 8], false),
    Picture::new(include_bytes!("../pictures/s2-romans/charburner-winter.png"), [46, 43], false),
    Picture::new(include_bytes!("../pictures/s2-romans/charburner-winterdoor.png"), [-7, 8], false),
];

#[rustfmt::skip]
static RESIDENCE: [Picture; 7] = [
    Picture::new(include_bytes!("../pictures/s2-romans/residence-house.png"), [51, 56], false),
    Picture::new(include_bytes!("../pictures/s2-romans/residence-shadow.png"), [-5, 17], true),
    Picture::new(include_bytes!("../pictures/s2-romans/residence-frame.png"), [48, 57], false),
    Picture::new(include_bytes!("../pictures/s2-romans/residence-frameshadow.png"), [45, 18], true),
    Picture::new(include_bytes!("../pictures/s2-romans/residence-door.png"), [-7, 8], false),
    Picture::new(include_bytes!("../pictures/s2-romans/residence-winter.png"), [51, 56], false),
    Picture::new(include_bytes!("../pictures/s2-romans/residence-winterdoor.png"), [-7, 8], false),
];

#[rustfmt::skip]
static HEALER: [Picture; 7] = [
    Picture::new(include_bytes!("../pictures/s2-romans/healer-house.png"), [40, 44], false),
    Picture::new(include_bytes!("../pictures/s2-romans/healer-shadow.png"), [-26, 15], true),
    Picture::new(include_bytes!("../pictures/s2-romans/healer-frame.png"), [30, 45], false),
    Picture::new(include_bytes!("../pictures/s2-romans/healer-frameshadow.png"), [28, 19], true),
    Picture::new(include_bytes!("../pictures/s2-romans/healer-door.png"), [-7, 8], false),
    Picture::new(include_bytes!("../pictures/s2-romans/healer-winter.png"), [40, 44], false),
    Picture::new(include_bytes!("../pictures/s2-romans/healer-winterdoor.png"), [-7, 8], false),
];

#[rustfmt::skip]
static LABORATORY: [Picture; 7] = [
    Picture::new(include_bytes!("../pictures/s2-romans/laboratory-house.png"), [48, 52], false),
    Picture::new(include_bytes!("../pictures/s2-romans/laboratory-shadow.png"), [-39, 11], true),
    Picture::new(include_bytes!("../pictures/s2-romans/laboratory-frame.png"), [46, 47], false),
    Picture::new(include_bytes!("../pictures/s2-romans/laboratory-frameshadow.png"), [44, 14], true),
    Picture::new(include_bytes!("../pictures/s2-romans/laboratory-door.png"), [-9, 6], false),
    Picture::new(include_bytes!("../pictures/s2-romans/laboratory-winter.png"), [48, 52], false),
    Picture::new(include_bytes!("../pictures/s2-romans/laboratory-winterdoor.png"), [-9, 6], false),
];

#[rustfmt::skip]
static HUNTER: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-romans/hunter-house.png"), [47, 63], false),
    Picture::new(include_bytes!("../pictures/s3-romans/hunter-shadow.png"), [41, 19], true),
    Picture::new(include_bytes!("../pictures/s3-romans/hunter-frame.png"), [52, 61], false),
    Picture::new(include_bytes!("../pictures/s3-romans/hunter-frameshadow.png"), [48, 27], true),
];

pub static ALL: [Art; 5] = [
    Art {
        kind: Kind::Charburner,
        manner: Manner::S2Romans,
        pictures: &CHARBURNER,
        snow: true,
        door_y: 13,
        smoke: Some((2, [-20, -16])),
    },
    Art {
        kind: Kind::Residence,
        manner: Manner::S2Romans,
        pictures: &RESIDENCE,
        snow: true,
        door_y: 13,
        smoke: None,
    },
    Art {
        kind: Kind::Healer,
        manner: Manner::S2Romans,
        pictures: &HEALER,
        snow: true,
        door_y: 13,
        smoke: None,
    },
    Art {
        kind: Kind::Laboratory,
        manner: Manner::S2Romans,
        pictures: &LABORATORY,
        snow: true,
        door_y: 14,
        smoke: Some((1, [13, -48])),
    },
    Art {
        kind: Kind::Hunter,
        manner: Manner::S3Romans,
        pictures: &HUNTER,
        snow: false,
        door_y: 0,
        smoke: Some((0, [-6, -62])),
    },
];
