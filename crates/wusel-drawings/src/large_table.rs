// SPDX-License-Identifier: GPL-3.0-or-later

//! Written by `art/buildings/pack.py`.

use crate::pack::packed;
use crate::{Kind, Manner, Picture};

#[rustfmt::skip]
static S4_ROMANS_CHARBURNER: [Picture; 2] = [
    Picture::packed(packed!("pictures/s4-romans/large/charburner-house.png"), [123, 174], false),
    Picture::packed(packed!("pictures/s4-romans/large/charburner-frame.png"), [120, 173], false),
];

#[rustfmt::skip]
static S4_ROMANS_LABORATORY: [Picture; 2] = [
    Picture::packed(packed!("pictures/s4-romans/large/laboratory-house.png"), [233, 231], false),
    Picture::packed(packed!("pictures/s4-romans/large/laboratory-frame.png"), [201, 190], false),
];

#[rustfmt::skip]
static S4_ROMANS_GEMSMINE: [Picture; 2] = [
    Picture::packed(packed!("pictures/s4-romans/large/gemsmine-house.png"), [209, 298], false),
    Picture::packed(packed!("pictures/s4-romans/large/gemsmine-frame.png"), [203, 294], false),
];

#[rustfmt::skip]
static S4_ROMANS_DRINKFARM: [Picture; 2] = [
    Picture::packed(packed!("pictures/s4-romans/large/drinkfarm-house.png"), [215, 207], false),
    Picture::packed(packed!("pictures/s4-romans/large/drinkfarm-frame.png"), [210, 176], false),
];

#[rustfmt::skip]
static S4_ROMANS_STOREHOUSE: [Picture; 2] = [
    Picture::packed(packed!("pictures/s4-romans/large/storehouse-house.png"), [215, 347], false),
    Picture::packed(packed!("pictures/s4-romans/large/storehouse-frame.png"), [198, 339], false),
];

#[rustfmt::skip]
static S4_ROMANS_HEADQUARTERS: [Picture; 2] = [
    Picture::packed(packed!("pictures/s4-romans/large/headquarters-house.png"), [275, 367], false),
    Picture::packed(packed!("pictures/s4-romans/large/headquarters-frame.png"), [273, 337], false),
];

#[rustfmt::skip]
static S4_ROMANS_GUARDHUT: [Picture; 2] = [
    Picture::packed(packed!("pictures/s4-romans/large/guardhut-house.png"), [164, 203], false),
    Picture::packed(packed!("pictures/s4-romans/large/guardhut-frame.png"), [147, 233], false),
];

#[rustfmt::skip]
static S4_ROMANS_CATAPULT: [Picture; 2] = [
    Picture::packed(packed!("pictures/s4-romans/large/catapult-house.png"), [215, 209], false),
    Picture::packed(packed!("pictures/s4-romans/large/catapult-frame.png"), [171, 205], false),
];

#[rustfmt::skip]
static S4_ROMANS_WINERY: [Picture; 2] = [
    Picture::packed(packed!("pictures/s4-romans/large/winery-house.png"), [228, 245], false),
    Picture::packed(packed!("pictures/s4-romans/large/winery-frame.png"), [173, 236], false),
];

#[rustfmt::skip]
static S4_ROMANS_SKINNER: [Picture; 2] = [
    Picture::packed(packed!("pictures/s4-romans/large/skinner-house.png"), [196, 215], false),
    Picture::packed(packed!("pictures/s4-romans/large/skinner-frame.png"), [168, 203], false),
];

#[rustfmt::skip]
static S4_ROMANS_TANNERY: [Picture; 2] = [
    Picture::packed(packed!("pictures/s4-romans/large/tannery-house.png"), [232, 244], false),
    Picture::packed(packed!("pictures/s4-romans/large/tannery-frame.png"), [181, 233], false),
];

#[rustfmt::skip]
static S4_ROMANS_LEATHERWORKS: [Picture; 2] = [
    Picture::packed(packed!("pictures/s4-romans/large/leatherworks-house.png"), [200, 255], false),
    Picture::packed(packed!("pictures/s4-romans/large/leatherworks-frame.png"), [149, 246], false),
];

#[rustfmt::skip]
static S4_ROMANS_TENT: [Picture; 2] = [
    Picture::packed(packed!("pictures/s4-romans/large/tent-house.png"), [226, 179], false),
    Picture::packed(packed!("pictures/s4-romans/large/tent-frame.png"), [226, 179], false),
];

#[rustfmt::skip]
static S4_ROMANS_CASTLE: [Picture; 2] = [
    Picture::packed(packed!("pictures/s4-romans/large/castle-house.png"), [217, 594], false),
    Picture::packed(packed!("pictures/s4-romans/large/castle-frame.png"), [218, 378], false),
];

#[rustfmt::skip]
static S4_VIKINGS_LABORATORY: [Picture; 2] = [
    Picture::packed(packed!("pictures/s4-vikings/large/laboratory-house.png"), [245, 283], false),
    Picture::packed(packed!("pictures/s4-vikings/large/laboratory-frame.png"), [239, 283], false),
];

#[rustfmt::skip]
static S4_VIKINGS_GEMSMINE: [Picture; 2] = [
    Picture::packed(packed!("pictures/s4-vikings/large/gemsmine-house.png"), [197, 328], false),
    Picture::packed(packed!("pictures/s4-vikings/large/gemsmine-frame.png"), [135, 329], false),
];

#[rustfmt::skip]
static S4_VIKINGS_AMMOMAKER: [Picture; 2] = [
    Picture::packed(packed!("pictures/s4-vikings/large/ammomaker-house.png"), [196, 270], false),
    Picture::packed(packed!("pictures/s4-vikings/large/ammomaker-frame.png"), [196, 270], false),
];

#[rustfmt::skip]
static S4_VIKINGS_STOREHOUSE: [Picture; 2] = [
    Picture::packed(packed!("pictures/s4-vikings/large/storehouse-house.png"), [213, 365], false),
    Picture::packed(packed!("pictures/s4-vikings/large/storehouse-frame.png"), [209, 365], false),
];

#[rustfmt::skip]
static S4_VIKINGS_HEADQUARTERS: [Picture; 2] = [
    Picture::packed(packed!("pictures/s4-vikings/large/headquarters-house.png"), [233, 393], false),
    Picture::packed(packed!("pictures/s4-vikings/large/headquarters-frame.png"), [180, 385], false),
];

#[rustfmt::skip]
static S4_VIKINGS_GUARDHUT: [Picture; 2] = [
    Picture::packed(packed!("pictures/s4-vikings/large/guardhut-house.png"), [171, 253], false),
    Picture::packed(packed!("pictures/s4-vikings/large/guardhut-frame.png"), [132, 242], false),
];

#[rustfmt::skip]
static S4_VIKINGS_CATAPULT: [Picture; 2] = [
    Picture::packed(packed!("pictures/s4-vikings/large/catapult-house.png"), [190, 305], false),
    Picture::packed(packed!("pictures/s4-vikings/large/catapult-frame.png"), [148, 293], false),
];

#[rustfmt::skip]
static S4_VIKINGS_VINEYARD: [Picture; 2] = [
    Picture::packed(packed!("pictures/s4-vikings/large/vineyard-house.png"), [247, 283], false),
    Picture::packed(packed!("pictures/s4-vikings/large/vineyard-frame.png"), [227, 285], false),
];

#[rustfmt::skip]
static S4_VIKINGS_WINERY: [Picture; 2] = [
    Picture::packed(packed!("pictures/s4-vikings/large/winery-house.png"), [236, 303], false),
    Picture::packed(packed!("pictures/s4-vikings/large/winery-frame.png"), [211, 304], false),
];

#[rustfmt::skip]
static S4_VIKINGS_SKINNER: [Picture; 2] = [
    Picture::packed(packed!("pictures/s4-vikings/large/skinner-house.png"), [195, 262], false),
    Picture::packed(packed!("pictures/s4-vikings/large/skinner-frame.png"), [122, 263], false),
];

#[rustfmt::skip]
static S4_VIKINGS_TANNERY: [Picture; 2] = [
    Picture::packed(packed!("pictures/s4-vikings/large/tannery-house.png"), [221, 307], false),
    Picture::packed(packed!("pictures/s4-vikings/large/tannery-frame.png"), [205, 308], false),
];

#[rustfmt::skip]
static S4_VIKINGS_LEATHERWORKS: [Picture; 2] = [
    Picture::packed(packed!("pictures/s4-vikings/large/leatherworks-house.png"), [195, 304], false),
    Picture::packed(packed!("pictures/s4-vikings/large/leatherworks-frame.png"), [140, 304], false),
];

#[rustfmt::skip]
static S4_VIKINGS_TENT: [Picture; 2] = [
    Picture::packed(packed!("pictures/s4-vikings/large/tent-house.png"), [234, 230], false),
    Picture::packed(packed!("pictures/s4-vikings/large/tent-frame.png"), [234, 230], false),
];

#[rustfmt::skip]
static S4_MAYANS_CHARBURNER: [Picture; 2] = [
    Picture::packed(packed!("pictures/s4-mayans/large/charburner-house.png"), [195, 206], false),
    Picture::packed(packed!("pictures/s4-mayans/large/charburner-frame.png"), [196, 174], false),
];

#[rustfmt::skip]
static S4_MAYANS_LABORATORY: [Picture; 2] = [
    Picture::packed(packed!("pictures/s4-mayans/large/laboratory-house.png"), [176, 232], false),
    Picture::packed(packed!("pictures/s4-mayans/large/laboratory-frame.png"), [119, 225], false),
];

#[rustfmt::skip]
static S4_MAYANS_GEMSMINE: [Picture; 2] = [
    Picture::packed(packed!("pictures/s4-mayans/large/gemsmine-house.png"), [190, 225], false),
    Picture::packed(packed!("pictures/s4-mayans/large/gemsmine-frame.png"), [125, 203], false),
];

#[rustfmt::skip]
static S4_MAYANS_STOREHOUSE: [Picture; 2] = [
    Picture::packed(packed!("pictures/s4-mayans/large/storehouse-house.png"), [208, 367], false),
    Picture::packed(packed!("pictures/s4-mayans/large/storehouse-frame.png"), [196, 350], false),
];

#[rustfmt::skip]
static S4_MAYANS_HEADQUARTERS: [Picture; 2] = [
    Picture::packed(packed!("pictures/s4-mayans/large/headquarters-house.png"), [276, 348], false),
    Picture::packed(packed!("pictures/s4-mayans/large/headquarters-frame.png"), [254, 292], false),
];

#[rustfmt::skip]
static S4_MAYANS_GUARDHUT: [Picture; 2] = [
    Picture::packed(packed!("pictures/s4-mayans/large/guardhut-house.png"), [167, 208], false),
    Picture::packed(packed!("pictures/s4-mayans/large/guardhut-frame.png"), [103, 174], false),
];

#[rustfmt::skip]
static S4_MAYANS_CATAPULT: [Picture; 2] = [
    Picture::packed(packed!("pictures/s4-mayans/large/catapult-house.png"), [208, 208], false),
    Picture::packed(packed!("pictures/s4-mayans/large/catapult-frame.png"), [178, 194], false),
];

#[rustfmt::skip]
static S4_MAYANS_VINEYARD: [Picture; 2] = [
    Picture::packed(packed!("pictures/s4-mayans/large/vineyard-house.png"), [234, 236], false),
    Picture::packed(packed!("pictures/s4-mayans/large/vineyard-frame.png"), [219, 223], false),
];

#[rustfmt::skip]
static S4_MAYANS_WINERY: [Picture; 2] = [
    Picture::packed(packed!("pictures/s4-mayans/large/winery-house.png"), [218, 250], false),
    Picture::packed(packed!("pictures/s4-mayans/large/winery-frame.png"), [166, 197], false),
];

#[rustfmt::skip]
static S4_MAYANS_SKINNER: [Picture; 2] = [
    Picture::packed(packed!("pictures/s4-mayans/large/skinner-house.png"), [158, 200], false),
    Picture::packed(packed!("pictures/s4-mayans/large/skinner-frame.png"), [143, 180], false),
];

#[rustfmt::skip]
static S4_MAYANS_TANNERY: [Picture; 2] = [
    Picture::packed(packed!("pictures/s4-mayans/large/tannery-house.png"), [211, 213], false),
    Picture::packed(packed!("pictures/s4-mayans/large/tannery-frame.png"), [182, 200], false),
];

#[rustfmt::skip]
static S4_MAYANS_LEATHERWORKS: [Picture; 2] = [
    Picture::packed(packed!("pictures/s4-mayans/large/leatherworks-house.png"), [192, 216], false),
    Picture::packed(packed!("pictures/s4-mayans/large/leatherworks-frame.png"), [178, 201], false),
];

#[rustfmt::skip]
static S4_MAYANS_TENT: [Picture; 2] = [
    Picture::packed(packed!("pictures/s4-mayans/large/tent-house.png"), [227, 177], false),
    Picture::packed(packed!("pictures/s4-mayans/large/tent-frame.png"), [228, 153], false),
];

#[rustfmt::skip]
static S4_TROJANS_CHARBURNER: [Picture; 2] = [
    Picture::packed(packed!("pictures/s4-trojans/large/charburner-house.png"), [118, 187], false),
    Picture::packed(packed!("pictures/s4-trojans/large/charburner-frame.png"), [114, 187], false),
];

#[rustfmt::skip]
static S4_TROJANS_LABORATORY: [Picture; 2] = [
    Picture::packed(packed!("pictures/s4-trojans/large/laboratory-house.png"), [189, 230], false),
    Picture::packed(packed!("pictures/s4-trojans/large/laboratory-frame.png"), [162, 182], false),
];

#[rustfmt::skip]
static S4_TROJANS_GEMSMINE: [Picture; 2] = [
    Picture::packed(packed!("pictures/s4-trojans/large/gemsmine-house.png"), [203, 322], false),
    Picture::packed(packed!("pictures/s4-trojans/large/gemsmine-frame.png"), [119, 312], false),
];

#[rustfmt::skip]
static S4_TROJANS_STOREHOUSE: [Picture; 2] = [
    Picture::packed(packed!("pictures/s4-trojans/large/storehouse-house.png"), [207, 380], false),
    Picture::packed(packed!("pictures/s4-trojans/large/storehouse-frame.png"), [198, 362], false),
];

#[rustfmt::skip]
static S4_TROJANS_HEADQUARTERS: [Picture; 2] = [
    Picture::packed(packed!("pictures/s4-trojans/large/headquarters-house.png"), [244, 356], false),
    Picture::packed(packed!("pictures/s4-trojans/large/headquarters-frame.png"), [249, 325], false),
];

#[rustfmt::skip]
static S4_TROJANS_GUARDHUT: [Picture; 2] = [
    Picture::packed(packed!("pictures/s4-trojans/large/guardhut-house.png"), [165, 215], false),
    Picture::packed(packed!("pictures/s4-trojans/large/guardhut-frame.png"), [107, 136], false),
];

#[rustfmt::skip]
static S4_TROJANS_CATAPULT: [Picture; 2] = [
    Picture::packed(packed!("pictures/s4-trojans/large/catapult-house.png"), [184, 246], false),
    Picture::packed(packed!("pictures/s4-trojans/large/catapult-frame.png"), [146, 213], false),
];

#[rustfmt::skip]
static S4_TROJANS_VINEYARD: [Picture; 2] = [
    Picture::packed(packed!("pictures/s4-trojans/large/vineyard-house.png"), [248, 215], false),
    Picture::packed(packed!("pictures/s4-trojans/large/vineyard-frame.png"), [237, 211], false),
];

#[rustfmt::skip]
static S4_TROJANS_WINERY: [Picture; 2] = [
    Picture::packed(packed!("pictures/s4-trojans/large/winery-house.png"), [241, 229], false),
    Picture::packed(packed!("pictures/s4-trojans/large/winery-frame.png"), [137, 227], false),
];

#[rustfmt::skip]
static S4_TROJANS_SKINNER: [Picture; 2] = [
    Picture::packed(packed!("pictures/s4-trojans/large/skinner-house.png"), [202, 249], false),
    Picture::packed(packed!("pictures/s4-trojans/large/skinner-frame.png"), [168, 196], false),
];

#[rustfmt::skip]
static S4_TROJANS_TANNERY: [Picture; 2] = [
    Picture::packed(packed!("pictures/s4-trojans/large/tannery-house.png"), [227, 241], false),
    Picture::packed(packed!("pictures/s4-trojans/large/tannery-frame.png"), [195, 232], false),
];

#[rustfmt::skip]
static S4_TROJANS_LEATHERWORKS: [Picture; 2] = [
    Picture::packed(packed!("pictures/s4-trojans/large/leatherworks-house.png"), [198, 229], false),
    Picture::packed(packed!("pictures/s4-trojans/large/leatherworks-frame.png"), [134, 224], false),
];

#[rustfmt::skip]
static S4_TROJANS_TENT: [Picture; 2] = [
    Picture::packed(packed!("pictures/s4-trojans/large/tent-house.png"), [235, 204], false),
    Picture::packed(packed!("pictures/s4-trojans/large/tent-frame.png"), [235, 149], false),
];

/// The house and the frame of a building, with their shadows.
pub static ALL: [(Kind, Manner, &[Picture; 2]); 53] = [
    (Kind::Charburner, Manner::S4Romans, &S4_ROMANS_CHARBURNER),
    (Kind::Laboratory, Manner::S4Romans, &S4_ROMANS_LABORATORY),
    (Kind::GemsMine, Manner::S4Romans, &S4_ROMANS_GEMSMINE),
    (Kind::DrinkFarm, Manner::S4Romans, &S4_ROMANS_DRINKFARM),
    (Kind::Storehouse, Manner::S4Romans, &S4_ROMANS_STOREHOUSE),
    (Kind::Headquarters, Manner::S4Romans, &S4_ROMANS_HEADQUARTERS),
    (Kind::GuardHut, Manner::S4Romans, &S4_ROMANS_GUARDHUT),
    (Kind::Catapult, Manner::S4Romans, &S4_ROMANS_CATAPULT),
    (Kind::Winery, Manner::S4Romans, &S4_ROMANS_WINERY),
    (Kind::Skinner, Manner::S4Romans, &S4_ROMANS_SKINNER),
    (Kind::Tannery, Manner::S4Romans, &S4_ROMANS_TANNERY),
    (Kind::LeatherWorks, Manner::S4Romans, &S4_ROMANS_LEATHERWORKS),
    (Kind::Tent, Manner::S4Romans, &S4_ROMANS_TENT),
    (Kind::Castle, Manner::S4Romans, &S4_ROMANS_CASTLE),
    (Kind::Laboratory, Manner::S4Vikings, &S4_VIKINGS_LABORATORY),
    (Kind::GemsMine, Manner::S4Vikings, &S4_VIKINGS_GEMSMINE),
    (Kind::AmmoMaker, Manner::S4Vikings, &S4_VIKINGS_AMMOMAKER),
    (Kind::Storehouse, Manner::S4Vikings, &S4_VIKINGS_STOREHOUSE),
    (Kind::Headquarters, Manner::S4Vikings, &S4_VIKINGS_HEADQUARTERS),
    (Kind::GuardHut, Manner::S4Vikings, &S4_VIKINGS_GUARDHUT),
    (Kind::Catapult, Manner::S4Vikings, &S4_VIKINGS_CATAPULT),
    (Kind::Vineyard, Manner::S4Vikings, &S4_VIKINGS_VINEYARD),
    (Kind::Winery, Manner::S4Vikings, &S4_VIKINGS_WINERY),
    (Kind::Skinner, Manner::S4Vikings, &S4_VIKINGS_SKINNER),
    (Kind::Tannery, Manner::S4Vikings, &S4_VIKINGS_TANNERY),
    (Kind::LeatherWorks, Manner::S4Vikings, &S4_VIKINGS_LEATHERWORKS),
    (Kind::Tent, Manner::S4Vikings, &S4_VIKINGS_TENT),
    (Kind::Charburner, Manner::S4Mayans, &S4_MAYANS_CHARBURNER),
    (Kind::Laboratory, Manner::S4Mayans, &S4_MAYANS_LABORATORY),
    (Kind::GemsMine, Manner::S4Mayans, &S4_MAYANS_GEMSMINE),
    (Kind::Storehouse, Manner::S4Mayans, &S4_MAYANS_STOREHOUSE),
    (Kind::Headquarters, Manner::S4Mayans, &S4_MAYANS_HEADQUARTERS),
    (Kind::GuardHut, Manner::S4Mayans, &S4_MAYANS_GUARDHUT),
    (Kind::Catapult, Manner::S4Mayans, &S4_MAYANS_CATAPULT),
    (Kind::Vineyard, Manner::S4Mayans, &S4_MAYANS_VINEYARD),
    (Kind::Winery, Manner::S4Mayans, &S4_MAYANS_WINERY),
    (Kind::Skinner, Manner::S4Mayans, &S4_MAYANS_SKINNER),
    (Kind::Tannery, Manner::S4Mayans, &S4_MAYANS_TANNERY),
    (Kind::LeatherWorks, Manner::S4Mayans, &S4_MAYANS_LEATHERWORKS),
    (Kind::Tent, Manner::S4Mayans, &S4_MAYANS_TENT),
    (Kind::Charburner, Manner::S4Trojans, &S4_TROJANS_CHARBURNER),
    (Kind::Laboratory, Manner::S4Trojans, &S4_TROJANS_LABORATORY),
    (Kind::GemsMine, Manner::S4Trojans, &S4_TROJANS_GEMSMINE),
    (Kind::Storehouse, Manner::S4Trojans, &S4_TROJANS_STOREHOUSE),
    (Kind::Headquarters, Manner::S4Trojans, &S4_TROJANS_HEADQUARTERS),
    (Kind::GuardHut, Manner::S4Trojans, &S4_TROJANS_GUARDHUT),
    (Kind::Catapult, Manner::S4Trojans, &S4_TROJANS_CATAPULT),
    (Kind::Vineyard, Manner::S4Trojans, &S4_TROJANS_VINEYARD),
    (Kind::Winery, Manner::S4Trojans, &S4_TROJANS_WINERY),
    (Kind::Skinner, Manner::S4Trojans, &S4_TROJANS_SKINNER),
    (Kind::Tannery, Manner::S4Trojans, &S4_TROJANS_TANNERY),
    (Kind::LeatherWorks, Manner::S4Trojans, &S4_TROJANS_LEATHERWORKS),
    (Kind::Tent, Manner::S4Trojans, &S4_TROJANS_TENT),
];
