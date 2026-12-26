// SPDX-License-Identifier: GPL-3.0-or-later

//! Written by `art/buildings/pack.py`.

use crate::{Kind, Manner, Picture};

#[rustfmt::skip]
static S4_ROMANS_CHARBURNER: [Picture; 2] = [
    Picture::new(include_bytes!("../pictures/s4-romans/large/charburner-house.png"), [123, 174], false),
    Picture::new(include_bytes!("../pictures/s4-romans/large/charburner-frame.png"), [120, 173], false),
];

#[rustfmt::skip]
static S4_ROMANS_WINERY: [Picture; 2] = [
    Picture::new(include_bytes!("../pictures/s4-romans/large/winery-house.png"), [228, 245], false),
    Picture::new(include_bytes!("../pictures/s4-romans/large/winery-frame.png"), [173, 236], false),
];

#[rustfmt::skip]
static S4_ROMANS_SKINNER: [Picture; 2] = [
    Picture::new(include_bytes!("../pictures/s4-romans/large/skinner-house.png"), [196, 215], false),
    Picture::new(include_bytes!("../pictures/s4-romans/large/skinner-frame.png"), [168, 203], false),
];

#[rustfmt::skip]
static S4_ROMANS_TANNERY: [Picture; 2] = [
    Picture::new(include_bytes!("../pictures/s4-romans/large/tannery-house.png"), [232, 244], false),
    Picture::new(include_bytes!("../pictures/s4-romans/large/tannery-frame.png"), [181, 233], false),
];

#[rustfmt::skip]
static S4_ROMANS_LEATHERWORKS: [Picture; 2] = [
    Picture::new(include_bytes!("../pictures/s4-romans/large/leatherworks-house.png"), [200, 255], false),
    Picture::new(include_bytes!("../pictures/s4-romans/large/leatherworks-frame.png"), [149, 246], false),
];

#[rustfmt::skip]
static S4_VIKINGS_VINEYARD: [Picture; 2] = [
    Picture::new(include_bytes!("../pictures/s4-vikings/large/vineyard-house.png"), [247, 283], false),
    Picture::new(include_bytes!("../pictures/s4-vikings/large/vineyard-frame.png"), [227, 285], false),
];

#[rustfmt::skip]
static S4_VIKINGS_WINERY: [Picture; 2] = [
    Picture::new(include_bytes!("../pictures/s4-vikings/large/winery-house.png"), [236, 303], false),
    Picture::new(include_bytes!("../pictures/s4-vikings/large/winery-frame.png"), [211, 304], false),
];

#[rustfmt::skip]
static S4_VIKINGS_SKINNER: [Picture; 2] = [
    Picture::new(include_bytes!("../pictures/s4-vikings/large/skinner-house.png"), [195, 262], false),
    Picture::new(include_bytes!("../pictures/s4-vikings/large/skinner-frame.png"), [122, 263], false),
];

#[rustfmt::skip]
static S4_VIKINGS_TANNERY: [Picture; 2] = [
    Picture::new(include_bytes!("../pictures/s4-vikings/large/tannery-house.png"), [221, 307], false),
    Picture::new(include_bytes!("../pictures/s4-vikings/large/tannery-frame.png"), [205, 308], false),
];

#[rustfmt::skip]
static S4_VIKINGS_LEATHERWORKS: [Picture; 2] = [
    Picture::new(include_bytes!("../pictures/s4-vikings/large/leatherworks-house.png"), [195, 304], false),
    Picture::new(include_bytes!("../pictures/s4-vikings/large/leatherworks-frame.png"), [140, 304], false),
];

#[rustfmt::skip]
static S4_MAYANS_CHARBURNER: [Picture; 2] = [
    Picture::new(include_bytes!("../pictures/s4-mayans/large/charburner-house.png"), [195, 206], false),
    Picture::new(include_bytes!("../pictures/s4-mayans/large/charburner-frame.png"), [196, 174], false),
];

#[rustfmt::skip]
static S4_MAYANS_VINEYARD: [Picture; 2] = [
    Picture::new(include_bytes!("../pictures/s4-mayans/large/vineyard-house.png"), [234, 236], false),
    Picture::new(include_bytes!("../pictures/s4-mayans/large/vineyard-frame.png"), [219, 223], false),
];

#[rustfmt::skip]
static S4_MAYANS_WINERY: [Picture; 2] = [
    Picture::new(include_bytes!("../pictures/s4-mayans/large/winery-house.png"), [218, 250], false),
    Picture::new(include_bytes!("../pictures/s4-mayans/large/winery-frame.png"), [166, 197], false),
];

#[rustfmt::skip]
static S4_MAYANS_SKINNER: [Picture; 2] = [
    Picture::new(include_bytes!("../pictures/s4-mayans/large/skinner-house.png"), [158, 200], false),
    Picture::new(include_bytes!("../pictures/s4-mayans/large/skinner-frame.png"), [143, 180], false),
];

#[rustfmt::skip]
static S4_MAYANS_TANNERY: [Picture; 2] = [
    Picture::new(include_bytes!("../pictures/s4-mayans/large/tannery-house.png"), [211, 213], false),
    Picture::new(include_bytes!("../pictures/s4-mayans/large/tannery-frame.png"), [182, 200], false),
];

#[rustfmt::skip]
static S4_MAYANS_LEATHERWORKS: [Picture; 2] = [
    Picture::new(include_bytes!("../pictures/s4-mayans/large/leatherworks-house.png"), [192, 216], false),
    Picture::new(include_bytes!("../pictures/s4-mayans/large/leatherworks-frame.png"), [178, 201], false),
];

#[rustfmt::skip]
static S4_TROJANS_CHARBURNER: [Picture; 2] = [
    Picture::new(include_bytes!("../pictures/s4-trojans/large/charburner-house.png"), [118, 187], false),
    Picture::new(include_bytes!("../pictures/s4-trojans/large/charburner-frame.png"), [114, 187], false),
];

#[rustfmt::skip]
static S4_TROJANS_VINEYARD: [Picture; 2] = [
    Picture::new(include_bytes!("../pictures/s4-trojans/large/vineyard-house.png"), [248, 215], false),
    Picture::new(include_bytes!("../pictures/s4-trojans/large/vineyard-frame.png"), [237, 211], false),
];

#[rustfmt::skip]
static S4_TROJANS_WINERY: [Picture; 2] = [
    Picture::new(include_bytes!("../pictures/s4-trojans/large/winery-house.png"), [241, 229], false),
    Picture::new(include_bytes!("../pictures/s4-trojans/large/winery-frame.png"), [137, 227], false),
];

#[rustfmt::skip]
static S4_TROJANS_SKINNER: [Picture; 2] = [
    Picture::new(include_bytes!("../pictures/s4-trojans/large/skinner-house.png"), [202, 249], false),
    Picture::new(include_bytes!("../pictures/s4-trojans/large/skinner-frame.png"), [168, 196], false),
];

#[rustfmt::skip]
static S4_TROJANS_TANNERY: [Picture; 2] = [
    Picture::new(include_bytes!("../pictures/s4-trojans/large/tannery-house.png"), [227, 241], false),
    Picture::new(include_bytes!("../pictures/s4-trojans/large/tannery-frame.png"), [195, 232], false),
];

#[rustfmt::skip]
static S4_TROJANS_LEATHERWORKS: [Picture; 2] = [
    Picture::new(include_bytes!("../pictures/s4-trojans/large/leatherworks-house.png"), [198, 229], false),
    Picture::new(include_bytes!("../pictures/s4-trojans/large/leatherworks-frame.png"), [134, 224], false),
];

/// The house and the frame of a building, with their shadows.
pub static ALL: [(Kind, Manner, &[Picture; 2]); 22] = [
    (Kind::Charburner, Manner::S4Romans, &S4_ROMANS_CHARBURNER),
    (Kind::Winery, Manner::S4Romans, &S4_ROMANS_WINERY),
    (Kind::Skinner, Manner::S4Romans, &S4_ROMANS_SKINNER),
    (Kind::Tannery, Manner::S4Romans, &S4_ROMANS_TANNERY),
    (Kind::LeatherWorks, Manner::S4Romans, &S4_ROMANS_LEATHERWORKS),
    (Kind::Vineyard, Manner::S4Vikings, &S4_VIKINGS_VINEYARD),
    (Kind::Winery, Manner::S4Vikings, &S4_VIKINGS_WINERY),
    (Kind::Skinner, Manner::S4Vikings, &S4_VIKINGS_SKINNER),
    (Kind::Tannery, Manner::S4Vikings, &S4_VIKINGS_TANNERY),
    (Kind::LeatherWorks, Manner::S4Vikings, &S4_VIKINGS_LEATHERWORKS),
    (Kind::Charburner, Manner::S4Mayans, &S4_MAYANS_CHARBURNER),
    (Kind::Vineyard, Manner::S4Mayans, &S4_MAYANS_VINEYARD),
    (Kind::Winery, Manner::S4Mayans, &S4_MAYANS_WINERY),
    (Kind::Skinner, Manner::S4Mayans, &S4_MAYANS_SKINNER),
    (Kind::Tannery, Manner::S4Mayans, &S4_MAYANS_TANNERY),
    (Kind::LeatherWorks, Manner::S4Mayans, &S4_MAYANS_LEATHERWORKS),
    (Kind::Charburner, Manner::S4Trojans, &S4_TROJANS_CHARBURNER),
    (Kind::Vineyard, Manner::S4Trojans, &S4_TROJANS_VINEYARD),
    (Kind::Winery, Manner::S4Trojans, &S4_TROJANS_WINERY),
    (Kind::Skinner, Manner::S4Trojans, &S4_TROJANS_SKINNER),
    (Kind::Tannery, Manner::S4Trojans, &S4_TROJANS_TANNERY),
    (Kind::LeatherWorks, Manner::S4Trojans, &S4_TROJANS_LEATHERWORKS),
];
