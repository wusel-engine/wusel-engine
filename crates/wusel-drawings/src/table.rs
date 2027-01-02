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
static S2_ROMANS_TAVERN: [Picture; 7] = [
    Picture::new(include_bytes!("../pictures/s2-romans/tavern-house.png"), [31, 46], false),
    Picture::new(include_bytes!("../pictures/s2-romans/tavern-shadow.png"), [-20, 14], true),
    Picture::new(include_bytes!("../pictures/s2-romans/tavern-frame.png"), [21, 46], false),
    Picture::new(include_bytes!("../pictures/s2-romans/tavern-frameshadow.png"), [17, 17], true),
    Picture::new(include_bytes!("../pictures/s2-romans/tavern-door.png"), [-7, 8], false),
    Picture::new(include_bytes!("../pictures/s2-romans/tavern-winter.png"), [31, 46], false),
    Picture::new(include_bytes!("../pictures/s2-romans/tavern-winterdoor.png"), [-7, 8], false),
];

#[rustfmt::skip]
static S2_ROMANS_INN: [Picture; 7] = [
    Picture::new(include_bytes!("../pictures/s2-romans/inn-house.png"), [37, 67], false),
    Picture::new(include_bytes!("../pictures/s2-romans/inn-shadow.png"), [-20, 28], true),
    Picture::new(include_bytes!("../pictures/s2-romans/inn-frame.png"), [35, 68], false),
    Picture::new(include_bytes!("../pictures/s2-romans/inn-frameshadow.png"), [32, 28], true),
    Picture::new(include_bytes!("../pictures/s2-romans/inn-door.png"), [-8, 4], false),
    Picture::new(include_bytes!("../pictures/s2-romans/inn-winter.png"), [37, 67], false),
    Picture::new(include_bytes!("../pictures/s2-romans/inn-winterdoor.png"), [-8, 4], false),
];

#[rustfmt::skip]
static S2_ROMANS_BARRACKS: [Picture; 7] = [
    Picture::new(include_bytes!("../pictures/s2-romans/barracks-house.png"), [35, 50], false),
    Picture::new(include_bytes!("../pictures/s2-romans/barracks-shadow.png"), [-13, 18], true),
    Picture::new(include_bytes!("../pictures/s2-romans/barracks-frame.png"), [32, 51], false),
    Picture::new(include_bytes!("../pictures/s2-romans/barracks-frameshadow.png"), [27, 26], true),
    Picture::new(include_bytes!("../pictures/s2-romans/barracks-door.png"), [-8, 6], false),
    Picture::new(include_bytes!("../pictures/s2-romans/barracks-winter.png"), [35, 50], false),
    Picture::new(include_bytes!("../pictures/s2-romans/barracks-winterdoor.png"), [-8, 6], false),
];

#[rustfmt::skip]
static S2_ROMANS_SCOUTHOUSE: [Picture; 7] = [
    Picture::new(include_bytes!("../pictures/s2-romans/scouthouse-house.png"), [26, 71], false),
    Picture::new(include_bytes!("../pictures/s2-romans/scouthouse-shadow.png"), [-11, 27], true),
    Picture::new(include_bytes!("../pictures/s2-romans/scouthouse-frame.png"), [24, 55], false),
    Picture::new(include_bytes!("../pictures/s2-romans/scouthouse-frameshadow.png"), [22, 21], true),
    Picture::new(include_bytes!("../pictures/s2-romans/scouthouse-door.png"), [-7, 7], false),
    Picture::new(include_bytes!("../pictures/s2-romans/scouthouse-winter.png"), [26, 71], false),
    Picture::new(include_bytes!("../pictures/s2-romans/scouthouse-winterdoor.png"), [-7, 7], false),
];

#[rustfmt::skip]
static S2_ROMANS_DEEPMINE: [Picture; 7] = [
    Picture::new(include_bytes!("../pictures/s2-romans/deepmine-house.png"), [56, 51], false),
    Picture::new(include_bytes!("../pictures/s2-romans/deepmine-shadow.png"), [-22, 7], true),
    Picture::new(include_bytes!("../pictures/s2-romans/deepmine-frame.png"), [30, 49], false),
    Picture::new(include_bytes!("../pictures/s2-romans/deepmine-frameshadow.png"), [28, 15], true),
    Picture::new(include_bytes!("../pictures/s2-romans/deepmine-door.png"), [-6, 7], false),
    Picture::new(include_bytes!("../pictures/s2-romans/deepmine-winter.png"), [56, 51], false),
    Picture::new(include_bytes!("../pictures/s2-romans/deepmine-winterdoor.png"), [-6, 7], false),
];

#[rustfmt::skip]
static S2_ROMANS_ARENA: [Picture; 7] = [
    Picture::new(include_bytes!("../pictures/s2-romans/arena-house.png"), [64, 57], false),
    Picture::new(include_bytes!("../pictures/s2-romans/arena-shadow.png"), [-10, 18], true),
    Picture::new(include_bytes!("../pictures/s2-romans/arena-frame.png"), [64, 49], false),
    Picture::new(include_bytes!("../pictures/s2-romans/arena-frameshadow.png"), [61, 28], true),
    Picture::new(include_bytes!("../pictures/s2-romans/arena-door.png"), [-7, 7], false),
    Picture::new(include_bytes!("../pictures/s2-romans/arena-winter.png"), [64, 57], false),
    Picture::new(include_bytes!("../pictures/s2-romans/arena-winterdoor.png"), [-7, 7], false),
];

#[rustfmt::skip]
static S2_ROMANS_TRAININGCAMP: [Picture; 7] = [
    Picture::new(include_bytes!("../pictures/s2-romans/trainingcamp-house.png"), [45, 52], false),
    Picture::new(include_bytes!("../pictures/s2-romans/trainingcamp-shadow.png"), [-33, 16], true),
    Picture::new(include_bytes!("../pictures/s2-romans/trainingcamp-frame.png"), [34, 52], false),
    Picture::new(include_bytes!("../pictures/s2-romans/trainingcamp-frameshadow.png"), [32, 14], true),
    Picture::new(include_bytes!("../pictures/s2-romans/trainingcamp-door.png"), [-7, 7], false),
    Picture::new(include_bytes!("../pictures/s2-romans/trainingcamp-winter.png"), [45, 52], false),
    Picture::new(include_bytes!("../pictures/s2-romans/trainingcamp-winterdoor.png"), [-7, 7], false),
];

#[rustfmt::skip]
static S2_ROMANS_ARMORSMITHY: [Picture; 7] = [
    Picture::new(include_bytes!("../pictures/s2-romans/armorsmithy-house.png"), [60, 37], false),
    Picture::new(include_bytes!("../pictures/s2-romans/armorsmithy-shadow.png"), [-10, 7], true),
    Picture::new(include_bytes!("../pictures/s2-romans/armorsmithy-frame.png"), [58, 38], false),
    Picture::new(include_bytes!("../pictures/s2-romans/armorsmithy-frameshadow.png"), [55, 11], true),
    Picture::new(include_bytes!("../pictures/s2-romans/armorsmithy-door.png"), [-7, 7], false),
    Picture::new(include_bytes!("../pictures/s2-romans/armorsmithy-winter.png"), [60, 37], false),
    Picture::new(include_bytes!("../pictures/s2-romans/armorsmithy-winterdoor.png"), [-7, 7], false),
];

#[rustfmt::skip]
static S2_ROMANS_WEAVINGMILL: [Picture; 7] = [
    Picture::new(include_bytes!("../pictures/s2-romans/weavingmill-house.png"), [17, 59], false),
    Picture::new(include_bytes!("../pictures/s2-romans/weavingmill-shadow.png"), [-17, 21], true),
    Picture::new(include_bytes!("../pictures/s2-romans/weavingmill-frame.png"), [16, 61], false),
    Picture::new(include_bytes!("../pictures/s2-romans/weavingmill-frameshadow.png"), [13, 23], true),
    Picture::new(include_bytes!("../pictures/s2-romans/weavingmill-door.png"), [-7, 7], false),
    Picture::new(include_bytes!("../pictures/s2-romans/weavingmill-winter.png"), [17, 59], false),
    Picture::new(include_bytes!("../pictures/s2-romans/weavingmill-winterdoor.png"), [-7, 7], false),
];

#[rustfmt::skip]
static S2_ROMANS_FERRYYARD: [Picture; 7] = [
    Picture::new(include_bytes!("../pictures/s2-romans/ferryyard-house.png"), [80, 44], false),
    Picture::new(include_bytes!("../pictures/s2-romans/ferryyard-shadow.png"), [58, 6], true),
    Picture::new(include_bytes!("../pictures/s2-romans/ferryyard-frame.png"), [61, 45], false),
    Picture::new(include_bytes!("../pictures/s2-romans/ferryyard-frameshadow.png"), [58, 11], true),
    Picture::new(include_bytes!("../pictures/s2-romans/ferryyard-door.png"), [-7, 5], false),
    Picture::new(include_bytes!("../pictures/s2-romans/ferryyard-winter.png"), [80, 44], false),
    Picture::new(include_bytes!("../pictures/s2-romans/ferryyard-winterdoor.png"), [-7, 5], false),
];

#[rustfmt::skip]
static S2_ROMANS_MARKET: [Picture; 7] = [
    Picture::new(include_bytes!("../pictures/s2-romans/market-house.png"), [52, 35], false),
    Picture::new(include_bytes!("../pictures/s2-romans/market-shadow.png"), [33, 5], true),
    Picture::new(include_bytes!("../pictures/s2-romans/market-frame.png"), [48, 36], false),
    Picture::new(include_bytes!("../pictures/s2-romans/market-frameshadow.png"), [45, 10], true),
    Picture::new(include_bytes!("../pictures/s2-romans/market-door.png"), [-7, 7], false),
    Picture::new(include_bytes!("../pictures/s2-romans/market-winter.png"), [52, 35], false),
    Picture::new(include_bytes!("../pictures/s2-romans/market-winterdoor.png"), [-7, 7], false),
];

#[rustfmt::skip]
static S2_ROMANS_CITADEL: [Picture; 7] = [
    Picture::new(include_bytes!("../pictures/s2-romans/citadel-house.png"), [76, 72], false),
    Picture::new(include_bytes!("../pictures/s2-romans/citadel-shadow.png"), [28, 8], true),
    Picture::new(include_bytes!("../pictures/s2-romans/citadel-frame.png"), [63, 64], false),
    Picture::new(include_bytes!("../pictures/s2-romans/citadel-frameshadow.png"), [60, 17], true),
    Picture::new(include_bytes!("../pictures/s2-romans/citadel-door.png"), [-5, 2], false),
    Picture::new(include_bytes!("../pictures/s2-romans/citadel-winter.png"), [76, 72], false),
    Picture::new(include_bytes!("../pictures/s2-romans/citadel-winterdoor.png"), [-5, 2], false),
];

#[rustfmt::skip]
static S2_ROMANS_VINEYARD: [Picture; 7] = [
    Picture::new(include_bytes!("../pictures/s2-romans/vineyard-house.png"), [85, 39], false),
    Picture::new(include_bytes!("../pictures/s2-romans/vineyard-shadow.png"), [42, 5], true),
    Picture::new(include_bytes!("../pictures/s2-romans/vineyard-frame.png"), [60, 41], false),
    Picture::new(include_bytes!("../pictures/s2-romans/vineyard-frameshadow.png"), [58, 7], true),
    Picture::new(include_bytes!("../pictures/s2-romans/vineyard-door.png"), [-8, 5], false),
    Picture::new(include_bytes!("../pictures/s2-romans/vineyard-winter.png"), [85, 39], false),
    Picture::new(include_bytes!("../pictures/s2-romans/vineyard-winterdoor.png"), [-8, 5], false),
];

#[rustfmt::skip]
static S2_ROMANS_WINERY: [Picture; 7] = [
    Picture::new(include_bytes!("../pictures/s2-romans/winery-house.png"), [22, 46], false),
    Picture::new(include_bytes!("../pictures/s2-romans/winery-shadow.png"), [-21, 12], true),
    Picture::new(include_bytes!("../pictures/s2-romans/winery-frame.png"), [19, 45], false),
    Picture::new(include_bytes!("../pictures/s2-romans/winery-frameshadow.png"), [16, 20], true),
    Picture::new(include_bytes!("../pictures/s2-romans/winery-door.png"), [-8, 5], false),
    Picture::new(include_bytes!("../pictures/s2-romans/winery-winter.png"), [22, 46], false),
    Picture::new(include_bytes!("../pictures/s2-romans/winery-winterdoor.png"), [-8, 5], false),
];

#[rustfmt::skip]
static S2_ROMANS_SHEEPFARM: [Picture; 7] = [
    Picture::new(include_bytes!("../pictures/s2-romans/sheepfarm-house.png"), [29, 40], false),
    Picture::new(include_bytes!("../pictures/s2-romans/sheepfarm-shadow.png"), [-3, 13], true),
    Picture::new(include_bytes!("../pictures/s2-romans/sheepfarm-frame.png"), [26, 40], false),
    Picture::new(include_bytes!("../pictures/s2-romans/sheepfarm-frameshadow.png"), [22, 15], true),
    Picture::new(include_bytes!("../pictures/s2-romans/sheepfarm-door.png"), [-7, 6], false),
    Picture::new(include_bytes!("../pictures/s2-romans/sheepfarm-winter.png"), [29, 40], false),
    Picture::new(include_bytes!("../pictures/s2-romans/sheepfarm-winterdoor.png"), [-7, 6], false),
];

#[rustfmt::skip]
static S2_ROMANS_STONEMASON: [Picture; 7] = [
    Picture::new(include_bytes!("../pictures/s2-romans/stonemason-house.png"), [27, 45], false),
    Picture::new(include_bytes!("../pictures/s2-romans/stonemason-shadow.png"), [16, 14], true),
    Picture::new(include_bytes!("../pictures/s2-romans/stonemason-frame.png"), [19, 46], false),
    Picture::new(include_bytes!("../pictures/s2-romans/stonemason-frameshadow.png"), [16, 21], true),
    Picture::new(include_bytes!("../pictures/s2-romans/stonemason-door.png"), [-8, 6], false),
    Picture::new(include_bytes!("../pictures/s2-romans/stonemason-winter.png"), [27, 45], false),
    Picture::new(include_bytes!("../pictures/s2-romans/stonemason-winterdoor.png"), [-8, 6], false),
];

#[rustfmt::skip]
static S2_ROMANS_COLOSSEUM: [Picture; 7] = [
    Picture::new(include_bytes!("../pictures/s2-romans/colosseum-house.png"), [68, 64], false),
    Picture::new(include_bytes!("../pictures/s2-romans/colosseum-shadow.png"), [-16, 25], true),
    Picture::new(include_bytes!("../pictures/s2-romans/colosseum-frame.png"), [67, 57], false),
    Picture::new(include_bytes!("../pictures/s2-romans/colosseum-frameshadow.png"), [65, 30], true),
    Picture::new(include_bytes!("../pictures/s2-romans/colosseum-door.png"), [-7, 6], false),
    Picture::new(include_bytes!("../pictures/s2-romans/colosseum-winter.png"), [68, 64], false),
    Picture::new(include_bytes!("../pictures/s2-romans/colosseum-winterdoor.png"), [-7, 6], false),
];

#[rustfmt::skip]
static S2_ROMANS_OUTPOST: [Picture; 7] = [
    Picture::new(include_bytes!("../pictures/s2-romans/outpost-house.png"), [38, 59], false),
    Picture::new(include_bytes!("../pictures/s2-romans/outpost-shadow.png"), [9, 11], true),
    Picture::new(include_bytes!("../pictures/s2-romans/outpost-frame.png"), [36, 46], false),
    Picture::new(include_bytes!("../pictures/s2-romans/outpost-frameshadow.png"), [33, 9], true),
    Picture::new(include_bytes!("../pictures/s2-romans/outpost-door.png"), [-6, 2], false),
    Picture::new(include_bytes!("../pictures/s2-romans/outpost-winter.png"), [38, 59], false),
    Picture::new(include_bytes!("../pictures/s2-romans/outpost-winterdoor.png"), [-6, 2], false),
];

#[rustfmt::skip]
static S2_ROMANS_BARRIER: [Picture; 7] = [
    Picture::new(include_bytes!("../pictures/s2-romans/barrier-house.png"), [56, 59], false),
    Picture::new(include_bytes!("../pictures/s2-romans/barrier-shadow.png"), [-8, 8], true),
    Picture::new(include_bytes!("../pictures/s2-romans/barrier-frame.png"), [30, 45], false),
    Picture::new(include_bytes!("../pictures/s2-romans/barrier-frameshadow.png"), [27, 12], true),
    Picture::new(include_bytes!("../pictures/s2-romans/barrier-door.png"), [-5, 9], false),
    Picture::new(include_bytes!("../pictures/s2-romans/barrier-winter.png"), [56, 59], false),
    Picture::new(include_bytes!("../pictures/s2-romans/barrier-winterdoor.png"), [-5, 9], false),
];

#[rustfmt::skip]
static S2_ROMANS_CASTLE: [Picture; 7] = [
    Picture::new(include_bytes!("../pictures/s2-romans/castle-house.png"), [51, 150], false),
    Picture::new(include_bytes!("../pictures/s2-romans/castle-shadow.png"), [51, 46], true),
    Picture::new(include_bytes!("../pictures/s2-romans/castle-frame.png"), [46, 91], false),
    Picture::new(include_bytes!("../pictures/s2-romans/castle-frameshadow.png"), [42, 38], true),
    Picture::new(include_bytes!("../pictures/s2-romans/castle-door.png"), [-3, 27], false),
    Picture::new(include_bytes!("../pictures/s2-romans/castle-winter.png"), [51, 150], false),
    Picture::new(include_bytes!("../pictures/s2-romans/castle-winterdoor.png"), [-3, 27], false),
];

#[rustfmt::skip]
static S2_VIKINGS_CHARBURNER: [Picture; 7] = [
    Picture::new(include_bytes!("../pictures/s2-vikings/charburner-house.png"), [29, 30], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/charburner-shadow.png"), [-7, 6], true),
    Picture::new(include_bytes!("../pictures/s2-vikings/charburner-frame.png"), [24, 31], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/charburner-frameshadow.png"), [24, 8], true),
    Picture::new(include_bytes!("../pictures/s2-vikings/charburner-door.png"), [-7, 2], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/charburner-winter.png"), [29, 30], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/charburner-winterdoor.png"), [-7, 2], false),
];

#[rustfmt::skip]
static S2_VIKINGS_REEDYARD: [Picture; 7] = [
    Picture::new(include_bytes!("../pictures/s2-vikings/reedyard-house.png"), [45, 37], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/reedyard-shadow.png"), [46, 14], true),
    Picture::new(include_bytes!("../pictures/s2-vikings/reedyard-frame.png"), [28, 38], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/reedyard-frameshadow.png"), [27, 13], true),
    Picture::new(include_bytes!("../pictures/s2-vikings/reedyard-door.png"), [-7, 5], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/reedyard-winter.png"), [45, 37], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/reedyard-winterdoor.png"), [-7, 5], false),
];

#[rustfmt::skip]
static S2_VIKINGS_LIMEKILN: [Picture; 7] = [
    Picture::new(include_bytes!("../pictures/s2-vikings/limekiln-house.png"), [39, 32], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/limekiln-shadow.png"), [-2, 7], true),
    Picture::new(include_bytes!("../pictures/s2-vikings/limekiln-frame.png"), [30, 33], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/limekiln-frameshadow.png"), [28, 8], true),
    Picture::new(include_bytes!("../pictures/s2-vikings/limekiln-door.png"), [-7, 5], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/limekiln-winter.png"), [39, 32], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/limekiln-winterdoor.png"), [-7, 5], false),
];

#[rustfmt::skip]
static S2_VIKINGS_TAVERN: [Picture; 7] = [
    Picture::new(include_bytes!("../pictures/s2-vikings/tavern-house.png"), [44, 50], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/tavern-shadow.png"), [-11, 14], true),
    Picture::new(include_bytes!("../pictures/s2-vikings/tavern-frame.png"), [41, 45], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/tavern-frameshadow.png"), [37, 19], true),
    Picture::new(include_bytes!("../pictures/s2-vikings/tavern-door.png"), [-6, 7], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/tavern-winter.png"), [44, 50], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/tavern-winterdoor.png"), [-6, 7], false),
];

#[rustfmt::skip]
static S2_VIKINGS_INN: [Picture; 7] = [
    Picture::new(include_bytes!("../pictures/s2-vikings/inn-house.png"), [31, 43], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/inn-shadow.png"), [-9, 11], true),
    Picture::new(include_bytes!("../pictures/s2-vikings/inn-frame.png"), [24, 44], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/inn-frameshadow.png"), [21, 16], true),
    Picture::new(include_bytes!("../pictures/s2-vikings/inn-door.png"), [-7, 4], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/inn-winter.png"), [31, 43], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/inn-winterdoor.png"), [-7, 4], false),
];

#[rustfmt::skip]
static S2_VIKINGS_BIGINN: [Picture; 7] = [
    Picture::new(include_bytes!("../pictures/s2-vikings/biginn-house.png"), [45, 63], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/biginn-shadow.png"), [-14, 20], true),
    Picture::new(include_bytes!("../pictures/s2-vikings/biginn-frame.png"), [40, 57], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/biginn-frameshadow.png"), [37, 22], true),
    Picture::new(include_bytes!("../pictures/s2-vikings/biginn-door.png"), [-7, 5], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/biginn-winter.png"), [45, 63], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/biginn-winterdoor.png"), [-7, 5], false),
];

#[rustfmt::skip]
static S2_VIKINGS_BARRACKS: [Picture; 7] = [
    Picture::new(include_bytes!("../pictures/s2-vikings/barracks-house.png"), [47, 38], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/barracks-shadow.png"), [2, 8], true),
    Picture::new(include_bytes!("../pictures/s2-vikings/barracks-frame.png"), [43, 40], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/barracks-frameshadow.png"), [42, 17], true),
    Picture::new(include_bytes!("../pictures/s2-vikings/barracks-door.png"), [-7, 6], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/barracks-winter.png"), [47, 38], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/barracks-winterdoor.png"), [-7, 6], false),
];

#[rustfmt::skip]
static S2_VIKINGS_SCOUTHOUSE: [Picture; 7] = [
    Picture::new(include_bytes!("../pictures/s2-vikings/scouthouse-house.png"), [39, 51], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/scouthouse-shadow.png"), [-10, 6], true),
    Picture::new(include_bytes!("../pictures/s2-vikings/scouthouse-frame.png"), [34, 31], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/scouthouse-frameshadow.png"), [30, 8], true),
    Picture::new(include_bytes!("../pictures/s2-vikings/scouthouse-door.png"), [-7, 0], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/scouthouse-winter.png"), [39, 51], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/scouthouse-winterdoor.png"), [-7, 0], false),
];

#[rustfmt::skip]
static S2_VIKINGS_DEEPMINE: [Picture; 7] = [
    Picture::new(include_bytes!("../pictures/s2-vikings/deepmine-house.png"), [47, 55], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/deepmine-shadow.png"), [-3, 8], true),
    Picture::new(include_bytes!("../pictures/s2-vikings/deepmine-frame.png"), [23, 47], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/deepmine-frameshadow.png"), [20, 8], true),
    Picture::new(include_bytes!("../pictures/s2-vikings/deepmine-door.png"), [-6, 6], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/deepmine-winter.png"), [47, 55], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/deepmine-winterdoor.png"), [-6, 6], false),
];

#[rustfmt::skip]
static S2_VIKINGS_ARENA: [Picture; 7] = [
    Picture::new(include_bytes!("../pictures/s2-vikings/arena-house.png"), [64, 45], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/arena-shadow.png"), [61, 20], true),
    Picture::new(include_bytes!("../pictures/s2-vikings/arena-frame.png"), [61, 47], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/arena-frameshadow.png"), [59, 25], true),
    Picture::new(include_bytes!("../pictures/s2-vikings/arena-door.png"), [-6, 8], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/arena-winter.png"), [64, 45], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/arena-winterdoor.png"), [-6, 8], false),
];

#[rustfmt::skip]
static S2_VIKINGS_TRAININGCAMP: [Picture; 7] = [
    Picture::new(include_bytes!("../pictures/s2-vikings/trainingcamp-house.png"), [67, 49], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/trainingcamp-shadow.png"), [-11, 12], true),
    Picture::new(include_bytes!("../pictures/s2-vikings/trainingcamp-frame.png"), [44, 43], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/trainingcamp-frameshadow.png"), [43, 14], true),
    Picture::new(include_bytes!("../pictures/s2-vikings/trainingcamp-door.png"), [-7, 6], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/trainingcamp-winter.png"), [67, 49], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/trainingcamp-winterdoor.png"), [-7, 6], false),
];

#[rustfmt::skip]
static S2_VIKINGS_ARMORSMITHY: [Picture; 7] = [
    Picture::new(include_bytes!("../pictures/s2-vikings/armorsmithy-house.png"), [37, 41], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/armorsmithy-shadow.png"), [-10, 13], true),
    Picture::new(include_bytes!("../pictures/s2-vikings/armorsmithy-frame.png"), [32, 42], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/armorsmithy-frameshadow.png"), [30, 17], true),
    Picture::new(include_bytes!("../pictures/s2-vikings/armorsmithy-door.png"), [-7, 5], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/armorsmithy-winter.png"), [37, 41], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/armorsmithy-winterdoor.png"), [-7, 5], false),
];

#[rustfmt::skip]
static S2_VIKINGS_WARMILL: [Picture; 7] = [
    Picture::new(include_bytes!("../pictures/s2-vikings/warmill-house.png"), [54, 42], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/warmill-shadow.png"), [18, 13], true),
    Picture::new(include_bytes!("../pictures/s2-vikings/warmill-frame.png"), [37, 43], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/warmill-frameshadow.png"), [35, 15], true),
    Picture::new(include_bytes!("../pictures/s2-vikings/warmill-door.png"), [-7, 6], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/warmill-winter.png"), [54, 42], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/warmill-winterdoor.png"), [-7, 6], false),
];

#[rustfmt::skip]
static S2_VIKINGS_SECONDBREWERY: [Picture; 7] = [
    Picture::new(include_bytes!("../pictures/s2-vikings/secondbrewery-house.png"), [39, 40], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/secondbrewery-shadow.png"), [-12, 20], true),
    Picture::new(include_bytes!("../pictures/s2-vikings/secondbrewery-frame.png"), [35, 44], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/secondbrewery-frameshadow.png"), [31, 22], true),
    Picture::new(include_bytes!("../pictures/s2-vikings/secondbrewery-door.png"), [-7, 5], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/secondbrewery-winter.png"), [39, 40], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/secondbrewery-winterdoor.png"), [-7, 5], false),
];

#[rustfmt::skip]
static S2_VIKINGS_WEAVINGMILL: [Picture; 7] = [
    Picture::new(include_bytes!("../pictures/s2-vikings/weavingmill-house.png"), [37, 48], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/weavingmill-shadow.png"), [-10, 20], true),
    Picture::new(include_bytes!("../pictures/s2-vikings/weavingmill-frame.png"), [32, 50], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/weavingmill-frameshadow.png"), [30, 23], true),
    Picture::new(include_bytes!("../pictures/s2-vikings/weavingmill-door.png"), [-7, 5], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/weavingmill-winter.png"), [37, 48], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/weavingmill-winterdoor.png"), [-7, 5], false),
];

#[rustfmt::skip]
static S2_VIKINGS_GAMEKEEPER: [Picture; 7] = [
    Picture::new(include_bytes!("../pictures/s2-vikings/gamekeeper-house.png"), [50, 30], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/gamekeeper-shadow.png"), [47, 6], true),
    Picture::new(include_bytes!("../pictures/s2-vikings/gamekeeper-frame.png"), [20, 31], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/gamekeeper-frameshadow.png"), [17, 9], true),
    Picture::new(include_bytes!("../pictures/s2-vikings/gamekeeper-door.png"), [-7, 0], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/gamekeeper-winter.png"), [50, 30], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/gamekeeper-winterdoor.png"), [-7, 0], false),
];

#[rustfmt::skip]
static S2_VIKINGS_FERRYYARD: [Picture; 7] = [
    Picture::new(include_bytes!("../pictures/s2-vikings/ferryyard-house.png"), [48, 41], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/ferryyard-shadow.png"), [24, 10], true),
    Picture::new(include_bytes!("../pictures/s2-vikings/ferryyard-frame.png"), [30, 42], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/ferryyard-frameshadow.png"), [28, 13], true),
    Picture::new(include_bytes!("../pictures/s2-vikings/ferryyard-door.png"), [-7, 6], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/ferryyard-winter.png"), [48, 41], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/ferryyard-winterdoor.png"), [-7, 6], false),
];

#[rustfmt::skip]
static S2_VIKINGS_MARKET: [Picture; 7] = [
    Picture::new(include_bytes!("../pictures/s2-vikings/market-house.png"), [59, 33], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/market-shadow.png"), [58, 5], true),
    Picture::new(include_bytes!("../pictures/s2-vikings/market-frame.png"), [35, 34], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/market-frameshadow.png"), [34, 7], true),
    Picture::new(include_bytes!("../pictures/s2-vikings/market-door.png"), [-8, -1], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/market-winter.png"), [59, 33], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/market-winterdoor.png"), [-8, -1], false),
];

#[rustfmt::skip]
static S2_VIKINGS_CITADEL: [Picture; 7] = [
    Picture::new(include_bytes!("../pictures/s2-vikings/citadel-house.png"), [64, 70], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/citadel-shadow.png"), [-35, 9], true),
    Picture::new(include_bytes!("../pictures/s2-vikings/citadel-frame.png"), [50, 62], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/citadel-frameshadow.png"), [49, 17], true),
    Picture::new(include_bytes!("../pictures/s2-vikings/citadel-door.png"), [-5, 4], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/citadel-winter.png"), [64, 70], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/citadel-winterdoor.png"), [-5, 4], false),
];

#[rustfmt::skip]
static S2_VIKINGS_OUTPOST: [Picture; 7] = [
    Picture::new(include_bytes!("../pictures/s2-vikings/outpost-house.png"), [29, 53], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/outpost-shadow.png"), [-18, 7], true),
    Picture::new(include_bytes!("../pictures/s2-vikings/outpost-frame.png"), [23, 38], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/outpost-frameshadow.png"), [22, 9], true),
    Picture::new(include_bytes!("../pictures/s2-vikings/outpost-door.png"), [-7, 1], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/outpost-winter.png"), [29, 53], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/outpost-winterdoor.png"), [-7, 1], false),
];

#[rustfmt::skip]
static S2_VIKINGS_TAILOR: [Picture; 7] = [
    Picture::new(include_bytes!("../pictures/s2-vikings/tailor-house.png"), [29, 47], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/tailor-shadow.png"), [-20, 13], true),
    Picture::new(include_bytes!("../pictures/s2-vikings/tailor-frame.png"), [21, 49], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/tailor-frameshadow.png"), [19, 16], true),
    Picture::new(include_bytes!("../pictures/s2-vikings/tailor-door.png"), [-7, 6], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/tailor-winter.png"), [29, 47], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/tailor-winterdoor.png"), [-7, 6], false),
];

#[rustfmt::skip]
static S2_VIKINGS_SMOKERY: [Picture; 7] = [
    Picture::new(include_bytes!("../pictures/s2-vikings/smokery-house.png"), [26, 44], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/smokery-shadow.png"), [-21, 7], true),
    Picture::new(include_bytes!("../pictures/s2-vikings/smokery-frame.png"), [20, 41], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/smokery-frameshadow.png"), [17, 14], true),
    Picture::new(include_bytes!("../pictures/s2-vikings/smokery-door.png"), [-7, 6], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/smokery-winter.png"), [26, 44], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/smokery-winterdoor.png"), [-7, 6], false),
];

#[rustfmt::skip]
static S2_VIKINGS_FISHBREEDER: [Picture; 7] = [
    Picture::new(include_bytes!("../pictures/s2-vikings/fishbreeder-house.png"), [33, 34], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/fishbreeder-shadow.png"), [-14, 3], true),
    Picture::new(include_bytes!("../pictures/s2-vikings/fishbreeder-frame.png"), [30, 35], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/fishbreeder-frameshadow.png"), [19, 11], true),
    Picture::new(include_bytes!("../pictures/s2-vikings/fishbreeder-door.png"), [-7, -1], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/fishbreeder-winter.png"), [33, 34], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/fishbreeder-winterdoor.png"), [-7, -1], false),
];

#[rustfmt::skip]
static S2_VIKINGS_CLAYPIT: [Picture; 7] = [
    Picture::new(include_bytes!("../pictures/s2-vikings/claypit-house.png"), [31, 29], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/claypit-shadow.png"), [-10, 1], true),
    Picture::new(include_bytes!("../pictures/s2-vikings/claypit-frame.png"), [27, 30], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/claypit-frameshadow.png"), [16, 9], true),
    Picture::new(include_bytes!("../pictures/s2-vikings/claypit-door.png"), [-7, -1], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/claypit-winter.png"), [31, 29], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/claypit-winterdoor.png"), [-7, -1], false),
];

#[rustfmt::skip]
static S2_VIKINGS_BEEKEEPER: [Picture; 7] = [
    Picture::new(include_bytes!("../pictures/s2-vikings/beekeeper-house.png"), [26, 38], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/beekeeper-shadow.png"), [-10, 15], true),
    Picture::new(include_bytes!("../pictures/s2-vikings/beekeeper-frame.png"), [21, 36], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/beekeeper-frameshadow.png"), [18, 13], true),
    Picture::new(include_bytes!("../pictures/s2-vikings/beekeeper-door.png"), [-7, 0], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/beekeeper-winter.png"), [26, 38], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/beekeeper-winterdoor.png"), [-7, 0], false),
];

#[rustfmt::skip]
static S2_VIKINGS_COALBURNER: [Picture; 7] = [
    Picture::new(include_bytes!("../pictures/s2-vikings/coalburner-house.png"), [29, 37], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/coalburner-shadow.png"), [-1, 5], true),
    Picture::new(include_bytes!("../pictures/s2-vikings/coalburner-frame.png"), [26, 38], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/coalburner-frameshadow.png"), [20, 12], true),
    Picture::new(include_bytes!("../pictures/s2-vikings/coalburner-door.png"), [-7, 1], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/coalburner-winter.png"), [29, 37], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/coalburner-winterdoor.png"), [-7, 1], false),
];

#[rustfmt::skip]
static S2_VIKINGS_SEWINGROOM: [Picture; 7] = [
    Picture::new(include_bytes!("../pictures/s2-vikings/sewingroom-house.png"), [39, 46], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/sewingroom-shadow.png"), [-19, 15], true),
    Picture::new(include_bytes!("../pictures/s2-vikings/sewingroom-frame.png"), [32, 47], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/sewingroom-frameshadow.png"), [31, 21], true),
    Picture::new(include_bytes!("../pictures/s2-vikings/sewingroom-door.png"), [-7, 6], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/sewingroom-winter.png"), [39, 46], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/sewingroom-winterdoor.png"), [-7, 6], false),
];

#[rustfmt::skip]
static S2_VIKINGS_BERRYFARM: [Picture; 7] = [
    Picture::new(include_bytes!("../pictures/s2-vikings/berryfarm-house.png"), [34, 37], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/berryfarm-shadow.png"), [-15, 13], true),
    Picture::new(include_bytes!("../pictures/s2-vikings/berryfarm-frame.png"), [28, 38], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/berryfarm-frameshadow.png"), [26, 16], true),
    Picture::new(include_bytes!("../pictures/s2-vikings/berryfarm-door.png"), [-7, 5], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/berryfarm-winter.png"), [34, 37], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/berryfarm-winterdoor.png"), [-7, 5], false),
];

#[rustfmt::skip]
static S2_VIKINGS_COLLECTOR: [Picture; 7] = [
    Picture::new(include_bytes!("../pictures/s2-vikings/collector-house.png"), [36, 40], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/collector-shadow.png"), [-11, 15], true),
    Picture::new(include_bytes!("../pictures/s2-vikings/collector-frame.png"), [30, 42], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/collector-frameshadow.png"), [24, 18], true),
    Picture::new(include_bytes!("../pictures/s2-vikings/collector-door.png"), [-7, 5], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/collector-winter.png"), [36, 40], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/collector-winterdoor.png"), [-7, 5], false),
];

#[rustfmt::skip]
static S2_VIKINGS_DIKER: [Picture; 7] = [
    Picture::new(include_bytes!("../pictures/s2-vikings/diker-house.png"), [58, 39], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/diker-shadow.png"), [-20, 11], true),
    Picture::new(include_bytes!("../pictures/s2-vikings/diker-frame.png"), [51, 40], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/diker-frameshadow.png"), [48, 13], true),
    Picture::new(include_bytes!("../pictures/s2-vikings/diker-door.png"), [-7, 6], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/diker-winter.png"), [58, 39], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/diker-winterdoor.png"), [-7, 6], false),
];

#[rustfmt::skip]
static S2_VIKINGS_SECONDBAKERY: [Picture; 7] = [
    Picture::new(include_bytes!("../pictures/s2-vikings/secondbakery-house.png"), [26, 38], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/secondbakery-shadow.png"), [0, 10], true),
    Picture::new(include_bytes!("../pictures/s2-vikings/secondbakery-frame.png"), [24, 39], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/secondbakery-frameshadow.png"), [18, 13], true),
    Picture::new(include_bytes!("../pictures/s2-vikings/secondbakery-door.png"), [-7, 2], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/secondbakery-winter.png"), [26, 38], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/secondbakery-winterdoor.png"), [-7, 2], false),
];

#[rustfmt::skip]
static S2_VIKINGS_RECYCLINGCENTRE: [Picture; 7] = [
    Picture::new(include_bytes!("../pictures/s2-vikings/recyclingcentre-house.png"), [27, 41], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/recyclingcentre-shadow.png"), [-13, 14], true),
    Picture::new(include_bytes!("../pictures/s2-vikings/recyclingcentre-frame.png"), [21, 42], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/recyclingcentre-frameshadow.png"), [20, 18], true),
    Picture::new(include_bytes!("../pictures/s2-vikings/recyclingcentre-door.png"), [-7, 2], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/recyclingcentre-winter.png"), [27, 41], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/recyclingcentre-winterdoor.png"), [-7, 2], false),
];

#[rustfmt::skip]
static S2_VIKINGS_HIGHTOWER: [Picture; 7] = [
    Picture::new(include_bytes!("../pictures/s2-vikings/hightower-house.png"), [36, 81], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/hightower-shadow.png"), [-28, 15], true),
    Picture::new(include_bytes!("../pictures/s2-vikings/hightower-frame.png"), [27, 63], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/hightower-frameshadow.png"), [26, 17], true),
    Picture::new(include_bytes!("../pictures/s2-vikings/hightower-door.png"), [-6, 5], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/hightower-winter.png"), [36, 81], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/hightower-winterdoor.png"), [-6, 5], false),
];

#[rustfmt::skip]
static S2_VIKINGS_SENTRY: [Picture; 7] = [
    Picture::new(include_bytes!("../pictures/s2-vikings/sentry-house.png"), [41, 74], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/sentry-shadow.png"), [-8, 6], true),
    Picture::new(include_bytes!("../pictures/s2-vikings/sentry-frame.png"), [35, 63], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/sentry-frameshadow.png"), [33, 4], true),
    Picture::new(include_bytes!("../pictures/s2-vikings/sentry-door.png"), [-7, -1], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/sentry-winter.png"), [41, 74], false),
    Picture::new(include_bytes!("../pictures/s2-vikings/sentry-winterdoor.png"), [-7, -1], false),
];

#[rustfmt::skip]
static S2_NUBIANS_CHARBURNER: [Picture; 7] = [
    Picture::new(include_bytes!("../pictures/s2-nubians/charburner-house.png"), [42, 33], false),
    Picture::new(include_bytes!("../pictures/s2-nubians/charburner-shadow.png"), [-13, -5], true),
    Picture::new(include_bytes!("../pictures/s2-nubians/charburner-frame.png"), [45, 32], false),
    Picture::new(include_bytes!("../pictures/s2-nubians/charburner-frameshadow.png"), [41, 12], true),
    Picture::new(include_bytes!("../pictures/s2-nubians/charburner-door.png"), [-7, 5], false),
    Picture::new(include_bytes!("../pictures/s2-nubians/charburner-winter.png"), [42, 33], false),
    Picture::new(include_bytes!("../pictures/s2-nubians/charburner-winterdoor.png"), [-7, 5], false),
];

#[rustfmt::skip]
static S2_NUBIANS_DRINKFARM: [Picture; 7] = [
    Picture::new(include_bytes!("../pictures/s2-nubians/drinkfarm-house.png"), [47, 53], false),
    Picture::new(include_bytes!("../pictures/s2-nubians/drinkfarm-shadow.png"), [-22, 14], true),
    Picture::new(include_bytes!("../pictures/s2-nubians/drinkfarm-frame.png"), [42, 53], false),
    Picture::new(include_bytes!("../pictures/s2-nubians/drinkfarm-frameshadow.png"), [40, 12], true),
    Picture::new(include_bytes!("../pictures/s2-nubians/drinkfarm-door.png"), [-7, 4], false),
    Picture::new(include_bytes!("../pictures/s2-nubians/drinkfarm-winter.png"), [47, 53], false),
    Picture::new(include_bytes!("../pictures/s2-nubians/drinkfarm-winterdoor.png"), [-7, 4], false),
];

#[rustfmt::skip]
static S2_NUBIANS_BARRACKS: [Picture; 7] = [
    Picture::new(include_bytes!("../pictures/s2-nubians/barracks-house.png"), [51, 47], false),
    Picture::new(include_bytes!("../pictures/s2-nubians/barracks-shadow.png"), [51, 3], true),
    Picture::new(include_bytes!("../pictures/s2-nubians/barracks-frame.png"), [50, 41], false),
    Picture::new(include_bytes!("../pictures/s2-nubians/barracks-frameshadow.png"), [48, 19], true),
    Picture::new(include_bytes!("../pictures/s2-nubians/barracks-door.png"), [-6, 5], false),
    Picture::new(include_bytes!("../pictures/s2-nubians/barracks-winter.png"), [51, 47], false),
    Picture::new(include_bytes!("../pictures/s2-nubians/barracks-winterdoor.png"), [-6, 5], false),
];

#[rustfmt::skip]
static S2_NUBIANS_SCOUTHOUSE: [Picture; 7] = [
    Picture::new(include_bytes!("../pictures/s2-nubians/scouthouse-house.png"), [29, 93], false),
    Picture::new(include_bytes!("../pictures/s2-nubians/scouthouse-shadow.png"), [30, 17], true),
    Picture::new(include_bytes!("../pictures/s2-nubians/scouthouse-frame.png"), [25, 87], false),
    Picture::new(include_bytes!("../pictures/s2-nubians/scouthouse-frameshadow.png"), [24, 18], true),
    Picture::new(include_bytes!("../pictures/s2-nubians/scouthouse-door.png"), [-7, 6], false),
    Picture::new(include_bytes!("../pictures/s2-nubians/scouthouse-winter.png"), [29, 93], false),
    Picture::new(include_bytes!("../pictures/s2-nubians/scouthouse-winterdoor.png"), [-7, 6], false),
];

#[rustfmt::skip]
static S2_NUBIANS_ARENA: [Picture; 7] = [
    Picture::new(include_bytes!("../pictures/s2-nubians/arena-house.png"), [39, 62], false),
    Picture::new(include_bytes!("../pictures/s2-nubians/arena-shadow.png"), [-30, 5], true),
    Picture::new(include_bytes!("../pictures/s2-nubians/arena-frame.png"), [26, 39], false),
    Picture::new(include_bytes!("../pictures/s2-nubians/arena-frameshadow.png"), [24, 5], true),
    Picture::new(include_bytes!("../pictures/s2-nubians/arena-door.png"), [-7, 4], false),
    Picture::new(include_bytes!("../pictures/s2-nubians/arena-winter.png"), [39, 62], false),
    Picture::new(include_bytes!("../pictures/s2-nubians/arena-winterdoor.png"), [-7, 4], false),
];

#[rustfmt::skip]
static S2_NUBIANS_TRAININGCAMP: [Picture; 7] = [
    Picture::new(include_bytes!("../pictures/s2-nubians/trainingcamp-house.png"), [75, 66], false),
    Picture::new(include_bytes!("../pictures/s2-nubians/trainingcamp-shadow.png"), [60, 34], true),
    Picture::new(include_bytes!("../pictures/s2-nubians/trainingcamp-frame.png"), [76, 67], false),
    Picture::new(include_bytes!("../pictures/s2-nubians/trainingcamp-frameshadow.png"), [74, 32], true),
    Picture::new(include_bytes!("../pictures/s2-nubians/trainingcamp-door.png"), [-6, 6], false),
    Picture::new(include_bytes!("../pictures/s2-nubians/trainingcamp-winter.png"), [75, 66], false),
    Picture::new(include_bytes!("../pictures/s2-nubians/trainingcamp-winterdoor.png"), [-6, 6], false),
];

#[rustfmt::skip]
static S2_NUBIANS_SECONDBREWERY: [Picture; 7] = [
    Picture::new(include_bytes!("../pictures/s2-nubians/secondbrewery-house.png"), [24, 50], false),
    Picture::new(include_bytes!("../pictures/s2-nubians/secondbrewery-shadow.png"), [-6, 8], true),
    Picture::new(include_bytes!("../pictures/s2-nubians/secondbrewery-frame.png"), [27, 51], false),
    Picture::new(include_bytes!("../pictures/s2-nubians/secondbrewery-frameshadow.png"), [23, 16], true),
    Picture::new(include_bytes!("../pictures/s2-nubians/secondbrewery-door.png"), [-7, 6], false),
    Picture::new(include_bytes!("../pictures/s2-nubians/secondbrewery-winter.png"), [24, 50], false),
    Picture::new(include_bytes!("../pictures/s2-nubians/secondbrewery-winterdoor.png"), [-7, 6], false),
];

#[rustfmt::skip]
static S2_NUBIANS_WEAVINGMILL: [Picture; 7] = [
    Picture::new(include_bytes!("../pictures/s2-nubians/weavingmill-house.png"), [65, 46], false),
    Picture::new(include_bytes!("../pictures/s2-nubians/weavingmill-shadow.png"), [-13, 7], true),
    Picture::new(include_bytes!("../pictures/s2-nubians/weavingmill-frame.png"), [65, 47], false),
    Picture::new(include_bytes!("../pictures/s2-nubians/weavingmill-frameshadow.png"), [64, 5], true),
    Picture::new(include_bytes!("../pictures/s2-nubians/weavingmill-door.png"), [-7, 7], false),
    Picture::new(include_bytes!("../pictures/s2-nubians/weavingmill-winter.png"), [65, 46], false),
    Picture::new(include_bytes!("../pictures/s2-nubians/weavingmill-winterdoor.png"), [-7, 7], false),
];

#[rustfmt::skip]
static S2_NUBIANS_GAMEKEEPER: [Picture; 7] = [
    Picture::new(include_bytes!("../pictures/s2-nubians/gamekeeper-house.png"), [51, 44], false),
    Picture::new(include_bytes!("../pictures/s2-nubians/gamekeeper-shadow.png"), [15, 7], true),
    Picture::new(include_bytes!("../pictures/s2-nubians/gamekeeper-frame.png"), [51, 43], false),
    Picture::new(include_bytes!("../pictures/s2-nubians/gamekeeper-frameshadow.png"), [48, 6], true),
    Picture::new(include_bytes!("../pictures/s2-nubians/gamekeeper-door.png"), [-6, 8], false),
    Picture::new(include_bytes!("../pictures/s2-nubians/gamekeeper-winter.png"), [51, 44], false),
    Picture::new(include_bytes!("../pictures/s2-nubians/gamekeeper-winterdoor.png"), [-6, 8], false),
];

#[rustfmt::skip]
static S2_NUBIANS_FERRYYARD: [Picture; 7] = [
    Picture::new(include_bytes!("../pictures/s2-nubians/ferryyard-house.png"), [56, 42], false),
    Picture::new(include_bytes!("../pictures/s2-nubians/ferryyard-shadow.png"), [11, 6], true),
    Picture::new(include_bytes!("../pictures/s2-nubians/ferryyard-frame.png"), [56, 43], false),
    Picture::new(include_bytes!("../pictures/s2-nubians/ferryyard-frameshadow.png"), [54, 4], true),
    Picture::new(include_bytes!("../pictures/s2-nubians/ferryyard-door.png"), [-7, 7], false),
    Picture::new(include_bytes!("../pictures/s2-nubians/ferryyard-winter.png"), [56, 42], false),
    Picture::new(include_bytes!("../pictures/s2-nubians/ferryyard-winterdoor.png"), [-7, 7], false),
];

#[rustfmt::skip]
static S2_NUBIANS_MARKET: [Picture; 7] = [
    Picture::new(include_bytes!("../pictures/s2-nubians/market-house.png"), [60, 33], false),
    Picture::new(include_bytes!("../pictures/s2-nubians/market-shadow.png"), [58, -1], true),
    Picture::new(include_bytes!("../pictures/s2-nubians/market-frame.png"), [53, 28], false),
    Picture::new(include_bytes!("../pictures/s2-nubians/market-frameshadow.png"), [51, 5], true),
    Picture::new(include_bytes!("../pictures/s2-nubians/market-door.png"), [-8, 4], false),
    Picture::new(include_bytes!("../pictures/s2-nubians/market-winter.png"), [60, 33], false),
    Picture::new(include_bytes!("../pictures/s2-nubians/market-winterdoor.png"), [-8, 4], false),
];

#[rustfmt::skip]
static S2_NUBIANS_CITADEL: [Picture; 7] = [
    Picture::new(include_bytes!("../pictures/s2-nubians/citadel-house.png"), [78, 92], false),
    Picture::new(include_bytes!("../pictures/s2-nubians/citadel-shadow.png"), [78, 13], true),
    Picture::new(include_bytes!("../pictures/s2-nubians/citadel-frame.png"), [69, 72], false),
    Picture::new(include_bytes!("../pictures/s2-nubians/citadel-frameshadow.png"), [67, 28], true),
    Picture::new(include_bytes!("../pictures/s2-nubians/citadel-door.png"), [-4, 10], false),
    Picture::new(include_bytes!("../pictures/s2-nubians/citadel-winter.png"), [78, 92], false),
    Picture::new(include_bytes!("../pictures/s2-nubians/citadel-winterdoor.png"), [-4, 10], false),
];

#[rustfmt::skip]
static S2_NUBIANS_GARDENINGCENTRE: [Picture; 7] = [
    Picture::new(include_bytes!("../pictures/s2-nubians/gardeningcentre-house.png"), [58, 42], false),
    Picture::new(include_bytes!("../pictures/s2-nubians/gardeningcentre-shadow.png"), [45, 8], true),
    Picture::new(include_bytes!("../pictures/s2-nubians/gardeningcentre-frame.png"), [35, 42], false),
    Picture::new(include_bytes!("../pictures/s2-nubians/gardeningcentre-frameshadow.png"), [33, 9], true),
    Picture::new(include_bytes!("../pictures/s2-nubians/gardeningcentre-door.png"), [-7, 5], false),
    Picture::new(include_bytes!("../pictures/s2-nubians/gardeningcentre-winter.png"), [58, 42], false),
    Picture::new(include_bytes!("../pictures/s2-nubians/gardeningcentre-winterdoor.png"), [-7, 5], false),
];

#[rustfmt::skip]
static S2_NUBIANS_TAILOR: [Picture; 7] = [
    Picture::new(include_bytes!("../pictures/s2-nubians/tailor-house.png"), [39, 58], false),
    Picture::new(include_bytes!("../pictures/s2-nubians/tailor-shadow.png"), [-2, 11], true),
    Picture::new(include_bytes!("../pictures/s2-nubians/tailor-frame.png"), [39, 53], false),
    Picture::new(include_bytes!("../pictures/s2-nubians/tailor-frameshadow.png"), [36, 18], true),
    Picture::new(include_bytes!("../pictures/s2-nubians/tailor-door.png"), [-7, 6], false),
    Picture::new(include_bytes!("../pictures/s2-nubians/tailor-winter.png"), [39, 58], false),
    Picture::new(include_bytes!("../pictures/s2-nubians/tailor-winterdoor.png"), [-7, 6], false),
];

#[rustfmt::skip]
static S2_NUBIANS_SECONDCROP: [Picture; 7] = [
    Picture::new(include_bytes!("../pictures/s2-nubians/secondcrop-house.png"), [66, 40], false),
    Picture::new(include_bytes!("../pictures/s2-nubians/secondcrop-shadow.png"), [58, 7], true),
    Picture::new(include_bytes!("../pictures/s2-nubians/secondcrop-frame.png"), [65, 40], false),
    Picture::new(include_bytes!("../pictures/s2-nubians/secondcrop-frameshadow.png"), [64, 10], true),
    Picture::new(include_bytes!("../pictures/s2-nubians/secondcrop-door.png"), [-7, 6], false),
    Picture::new(include_bytes!("../pictures/s2-nubians/secondcrop-winter.png"), [66, 40], false),
    Picture::new(include_bytes!("../pictures/s2-nubians/secondcrop-winterdoor.png"), [-7, 6], false),
];

#[rustfmt::skip]
static S2_NUBIANS_SMOKERY: [Picture; 7] = [
    Picture::new(include_bytes!("../pictures/s2-nubians/smokery-house.png"), [41, 29], false),
    Picture::new(include_bytes!("../pictures/s2-nubians/smokery-shadow.png"), [7, 2], true),
    Picture::new(include_bytes!("../pictures/s2-nubians/smokery-frame.png"), [44, 28], false),
    Picture::new(include_bytes!("../pictures/s2-nubians/smokery-frameshadow.png"), [42, 9], true),
    Picture::new(include_bytes!("../pictures/s2-nubians/smokery-door.png"), [-7, 4], false),
    Picture::new(include_bytes!("../pictures/s2-nubians/smokery-winter.png"), [41, 29], false),
    Picture::new(include_bytes!("../pictures/s2-nubians/smokery-winterdoor.png"), [-7, 4], false),
];

#[rustfmt::skip]
static S2_NUBIANS_LIANACUTTER: [Picture; 7] = [
    Picture::new(include_bytes!("../pictures/s2-nubians/lianacutter-house.png"), [43, 53], false),
    Picture::new(include_bytes!("../pictures/s2-nubians/lianacutter-shadow.png"), [-24, 14], true),
    Picture::new(include_bytes!("../pictures/s2-nubians/lianacutter-frame.png"), [43, 53], false),
    Picture::new(include_bytes!("../pictures/s2-nubians/lianacutter-frameshadow.png"), [40, 12], true),
    Picture::new(include_bytes!("../pictures/s2-nubians/lianacutter-door.png"), [-7, 8], false),
    Picture::new(include_bytes!("../pictures/s2-nubians/lianacutter-winter.png"), [43, 53], false),
    Picture::new(include_bytes!("../pictures/s2-nubians/lianacutter-winterdoor.png"), [-7, 8], false),
];

#[rustfmt::skip]
static S2_NUBIANS_RARETREES: [Picture; 7] = [
    Picture::new(include_bytes!("../pictures/s2-nubians/raretrees-house.png"), [93, 56], false),
    Picture::new(include_bytes!("../pictures/s2-nubians/raretrees-shadow.png"), [74, 13], true),
    Picture::new(include_bytes!("../pictures/s2-nubians/raretrees-frame.png"), [93, 54], false),
    Picture::new(include_bytes!("../pictures/s2-nubians/raretrees-frameshadow.png"), [91, 19], true),
    Picture::new(include_bytes!("../pictures/s2-nubians/raretrees-door.png"), [-7, 6], false),
    Picture::new(include_bytes!("../pictures/s2-nubians/raretrees-winter.png"), [93, 56], false),
    Picture::new(include_bytes!("../pictures/s2-nubians/raretrees-winterdoor.png"), [-7, 6], false),
];

#[rustfmt::skip]
static S2_NUBIANS_RARETREECUTTER: [Picture; 7] = [
    Picture::new(include_bytes!("../pictures/s2-nubians/raretreecutter-house.png"), [53, 43], false),
    Picture::new(include_bytes!("../pictures/s2-nubians/raretreecutter-shadow.png"), [17, 6], true),
    Picture::new(include_bytes!("../pictures/s2-nubians/raretreecutter-frame.png"), [53, 44], false),
    Picture::new(include_bytes!("../pictures/s2-nubians/raretreecutter-frameshadow.png"), [52, 4], true),
    Picture::new(include_bytes!("../pictures/s2-nubians/raretreecutter-door.png"), [-7, 6], false),
    Picture::new(include_bytes!("../pictures/s2-nubians/raretreecutter-winter.png"), [53, 43], false),
    Picture::new(include_bytes!("../pictures/s2-nubians/raretreecutter-winterdoor.png"), [-7, 6], false),
];

#[rustfmt::skip]
static S2_NUBIANS_HIGHTOWER: [Picture; 7] = [
    Picture::new(include_bytes!("../pictures/s2-nubians/hightower-house.png"), [38, 100], false),
    Picture::new(include_bytes!("../pictures/s2-nubians/hightower-shadow.png"), [39, 16], true),
    Picture::new(include_bytes!("../pictures/s2-nubians/hightower-frame.png"), [37, 78], false),
    Picture::new(include_bytes!("../pictures/s2-nubians/hightower-frameshadow.png"), [34, 17], true),
    Picture::new(include_bytes!("../pictures/s2-nubians/hightower-door.png"), [-7, 6], false),
    Picture::new(include_bytes!("../pictures/s2-nubians/hightower-winter.png"), [38, 100], false),
    Picture::new(include_bytes!("../pictures/s2-nubians/hightower-winterdoor.png"), [-7, 6], false),
];

#[rustfmt::skip]
static S2_NUBIANS_SENTRY: [Picture; 7] = [
    Picture::new(include_bytes!("../pictures/s2-nubians/sentry-house.png"), [58, 72], false),
    Picture::new(include_bytes!("../pictures/s2-nubians/sentry-shadow.png"), [35, 3], true),
    Picture::new(include_bytes!("../pictures/s2-nubians/sentry-frame.png"), [33, 62], false),
    Picture::new(include_bytes!("../pictures/s2-nubians/sentry-frameshadow.png"), [31, 9], true),
    Picture::new(include_bytes!("../pictures/s2-nubians/sentry-door.png"), [-7, 5], false),
    Picture::new(include_bytes!("../pictures/s2-nubians/sentry-winter.png"), [58, 72], false),
    Picture::new(include_bytes!("../pictures/s2-nubians/sentry-winterdoor.png"), [-7, 5], false),
];

#[rustfmt::skip]
static S2_NUBIANS_COOK: [Picture; 7] = [
    Picture::new(include_bytes!("../pictures/s2-nubians/cook-house.png"), [32, 46], false),
    Picture::new(include_bytes!("../pictures/s2-nubians/cook-shadow.png"), [27, 11], true),
    Picture::new(include_bytes!("../pictures/s2-nubians/cook-frame.png"), [30, 46], false),
    Picture::new(include_bytes!("../pictures/s2-nubians/cook-frameshadow.png"), [28, 15], true),
    Picture::new(include_bytes!("../pictures/s2-nubians/cook-door.png"), [-7, 6], false),
    Picture::new(include_bytes!("../pictures/s2-nubians/cook-winter.png"), [32, 46], false),
    Picture::new(include_bytes!("../pictures/s2-nubians/cook-winterdoor.png"), [-7, 6], false),
];

#[rustfmt::skip]
static S2_NUBIANS_GOLDSMELTER: [Picture; 7] = [
    Picture::new(include_bytes!("../pictures/s2-nubians/goldsmelter-house.png"), [45, 34], false),
    Picture::new(include_bytes!("../pictures/s2-nubians/goldsmelter-shadow.png"), [6, 3], true),
    Picture::new(include_bytes!("../pictures/s2-nubians/goldsmelter-frame.png"), [48, 29], false),
    Picture::new(include_bytes!("../pictures/s2-nubians/goldsmelter-frameshadow.png"), [46, 9], true),
    Picture::new(include_bytes!("../pictures/s2-nubians/goldsmelter-door.png"), [-7, 6], false),
    Picture::new(include_bytes!("../pictures/s2-nubians/goldsmelter-winter.png"), [45, 34], false),
    Picture::new(include_bytes!("../pictures/s2-nubians/goldsmelter-winterdoor.png"), [-7, 6], false),
];

#[rustfmt::skip]
static S2_NUBIANS_STONEWORKSHOP: [Picture; 7] = [
    Picture::new(include_bytes!("../pictures/s2-nubians/stoneworkshop-house.png"), [19, 46], false),
    Picture::new(include_bytes!("../pictures/s2-nubians/stoneworkshop-shadow.png"), [-8, 8], true),
    Picture::new(include_bytes!("../pictures/s2-nubians/stoneworkshop-frame.png"), [19, 45], false),
    Picture::new(include_bytes!("../pictures/s2-nubians/stoneworkshop-frameshadow.png"), [17, 17], true),
    Picture::new(include_bytes!("../pictures/s2-nubians/stoneworkshop-door.png"), [-7, 6], false),
    Picture::new(include_bytes!("../pictures/s2-nubians/stoneworkshop-winter.png"), [19, 46], false),
    Picture::new(include_bytes!("../pictures/s2-nubians/stoneworkshop-winterdoor.png"), [-7, 6], false),
];

#[rustfmt::skip]
static S2_JAPANESE_CHARBURNER: [Picture; 7] = [
    Picture::new(include_bytes!("../pictures/s2-japanese/charburner-house.png"), [36, 40], false),
    Picture::new(include_bytes!("../pictures/s2-japanese/charburner-shadow.png"), [-3, 9], true),
    Picture::new(include_bytes!("../pictures/s2-japanese/charburner-frame.png"), [19, 37], false),
    Picture::new(include_bytes!("../pictures/s2-japanese/charburner-frameshadow.png"), [16, 13], true),
    Picture::new(include_bytes!("../pictures/s2-japanese/charburner-door.png"), [-7, 7], false),
    Picture::new(include_bytes!("../pictures/s2-japanese/charburner-winter.png"), [36, 40], false),
    Picture::new(include_bytes!("../pictures/s2-japanese/charburner-winterdoor.png"), [-7, 7], false),
];

#[rustfmt::skip]
static S2_JAPANESE_BARRACKS: [Picture; 7] = [
    Picture::new(include_bytes!("../pictures/s2-japanese/barracks-house.png"), [45, 55], false),
    Picture::new(include_bytes!("../pictures/s2-japanese/barracks-shadow.png"), [1, 12], true),
    Picture::new(include_bytes!("../pictures/s2-japanese/barracks-frame.png"), [40, 52], false),
    Picture::new(include_bytes!("../pictures/s2-japanese/barracks-frameshadow.png"), [37, 15], true),
    Picture::new(include_bytes!("../pictures/s2-japanese/barracks-door.png"), [-5, 11], false),
    Picture::new(include_bytes!("../pictures/s2-japanese/barracks-winter.png"), [45, 55], false),
    Picture::new(include_bytes!("../pictures/s2-japanese/barracks-winterdoor.png"), [-5, 11], false),
];

#[rustfmt::skip]
static S2_JAPANESE_SCOUTHOUSE: [Picture; 7] = [
    Picture::new(include_bytes!("../pictures/s2-japanese/scouthouse-house.png"), [24, 87], false),
    Picture::new(include_bytes!("../pictures/s2-japanese/scouthouse-shadow.png"), [-13, 24], true),
    Picture::new(include_bytes!("../pictures/s2-japanese/scouthouse-frame.png"), [19, 84], false),
    Picture::new(include_bytes!("../pictures/s2-japanese/scouthouse-frameshadow.png"), [17, 25], true),
    Picture::new(include_bytes!("../pictures/s2-japanese/scouthouse-door.png"), [-7, 6], false),
    Picture::new(include_bytes!("../pictures/s2-japanese/scouthouse-winter.png"), [24, 87], false),
    Picture::new(include_bytes!("../pictures/s2-japanese/scouthouse-winterdoor.png"), [-7, 6], false),
];

#[rustfmt::skip]
static S2_JAPANESE_ARENA: [Picture; 7] = [
    Picture::new(include_bytes!("../pictures/s2-japanese/arena-house.png"), [49, 85], false),
    Picture::new(include_bytes!("../pictures/s2-japanese/arena-shadow.png"), [-34, 19], true),
    Picture::new(include_bytes!("../pictures/s2-japanese/arena-frame.png"), [50, 82], false),
    Picture::new(include_bytes!("../pictures/s2-japanese/arena-frameshadow.png"), [48, 19], true),
    Picture::new(include_bytes!("../pictures/s2-japanese/arena-door.png"), [-6, 5], false),
    Picture::new(include_bytes!("../pictures/s2-japanese/arena-winter.png"), [49, 85], false),
    Picture::new(include_bytes!("../pictures/s2-japanese/arena-winterdoor.png"), [-6, 5], false),
];

#[rustfmt::skip]
static S2_JAPANESE_TRAININGCAMP: [Picture; 7] = [
    Picture::new(include_bytes!("../pictures/s2-japanese/trainingcamp-house.png"), [76, 65], false),
    Picture::new(include_bytes!("../pictures/s2-japanese/trainingcamp-shadow.png"), [-11, 6], true),
    Picture::new(include_bytes!("../pictures/s2-japanese/trainingcamp-frame.png"), [77, 62], false),
    Picture::new(include_bytes!("../pictures/s2-japanese/trainingcamp-frameshadow.png"), [74, 32], true),
    Picture::new(include_bytes!("../pictures/s2-japanese/trainingcamp-door.png"), [-6, 2], false),
    Picture::new(include_bytes!("../pictures/s2-japanese/trainingcamp-winter.png"), [76, 65], false),
    Picture::new(include_bytes!("../pictures/s2-japanese/trainingcamp-winterdoor.png"), [-6, 2], false),
];

#[rustfmt::skip]
static S2_JAPANESE_ARMORSMITHY: [Picture; 7] = [
    Picture::new(include_bytes!("../pictures/s2-japanese/armorsmithy-house.png"), [26, 56], false),
    Picture::new(include_bytes!("../pictures/s2-japanese/armorsmithy-shadow.png"), [-17, 19], true),
    Picture::new(include_bytes!("../pictures/s2-japanese/armorsmithy-frame.png"), [21, 45], false),
    Picture::new(include_bytes!("../pictures/s2-japanese/armorsmithy-frameshadow.png"), [19, 22], true),
    Picture::new(include_bytes!("../pictures/s2-japanese/armorsmithy-door.png"), [-7, 8], false),
    Picture::new(include_bytes!("../pictures/s2-japanese/armorsmithy-winter.png"), [26, 56], false),
    Picture::new(include_bytes!("../pictures/s2-japanese/armorsmithy-winterdoor.png"), [-7, 8], false),
];

#[rustfmt::skip]
static S2_JAPANESE_WEAVINGMILL: [Picture; 7] = [
    Picture::new(include_bytes!("../pictures/s2-japanese/weavingmill-house.png"), [47, 61], false),
    Picture::new(include_bytes!("../pictures/s2-japanese/weavingmill-shadow.png"), [40, 17], true),
    Picture::new(include_bytes!("../pictures/s2-japanese/weavingmill-frame.png"), [19, 59], false),
    Picture::new(include_bytes!("../pictures/s2-japanese/weavingmill-frameshadow.png"), [16, 17], true),
    Picture::new(include_bytes!("../pictures/s2-japanese/weavingmill-door.png"), [-7, 7], false),
    Picture::new(include_bytes!("../pictures/s2-japanese/weavingmill-winter.png"), [47, 61], false),
    Picture::new(include_bytes!("../pictures/s2-japanese/weavingmill-winterdoor.png"), [-7, 7], false),
];

#[rustfmt::skip]
static S2_JAPANESE_FERRYYARD: [Picture; 7] = [
    Picture::new(include_bytes!("../pictures/s2-japanese/ferryyard-house.png"), [60, 40], false),
    Picture::new(include_bytes!("../pictures/s2-japanese/ferryyard-shadow.png"), [3, 6], true),
    Picture::new(include_bytes!("../pictures/s2-japanese/ferryyard-frame.png"), [55, 36], false),
    Picture::new(include_bytes!("../pictures/s2-japanese/ferryyard-frameshadow.png"), [52, 9], true),
    Picture::new(include_bytes!("../pictures/s2-japanese/ferryyard-door.png"), [-7, 6], false),
    Picture::new(include_bytes!("../pictures/s2-japanese/ferryyard-winter.png"), [60, 40], false),
    Picture::new(include_bytes!("../pictures/s2-japanese/ferryyard-winterdoor.png"), [-7, 6], false),
];

#[rustfmt::skip]
static S2_JAPANESE_MARKET: [Picture; 7] = [
    Picture::new(include_bytes!("../pictures/s2-japanese/market-house.png"), [42, 66], false),
    Picture::new(include_bytes!("../pictures/s2-japanese/market-shadow.png"), [-13, 29], true),
    Picture::new(include_bytes!("../pictures/s2-japanese/market-frame.png"), [37, 63], false),
    Picture::new(include_bytes!("../pictures/s2-japanese/market-frameshadow.png"), [32, 31], true),
    Picture::new(include_bytes!("../pictures/s2-japanese/market-door.png"), [-7, 6], false),
    Picture::new(include_bytes!("../pictures/s2-japanese/market-winter.png"), [42, 66], false),
    Picture::new(include_bytes!("../pictures/s2-japanese/market-winterdoor.png"), [-7, 6], false),
];

#[rustfmt::skip]
static S2_JAPANESE_OUTPOST: [Picture; 7] = [
    Picture::new(include_bytes!("../pictures/s2-japanese/outpost-house.png"), [44, 77], false),
    Picture::new(include_bytes!("../pictures/s2-japanese/outpost-shadow.png"), [-14, 18], true),
    Picture::new(include_bytes!("../pictures/s2-japanese/outpost-frame.png"), [41, 64], false),
    Picture::new(include_bytes!("../pictures/s2-japanese/outpost-frameshadow.png"), [39, 21], true),
    Picture::new(include_bytes!("../pictures/s2-japanese/outpost-door.png"), [-7, 8], false),
    Picture::new(include_bytes!("../pictures/s2-japanese/outpost-winter.png"), [44, 77], false),
    Picture::new(include_bytes!("../pictures/s2-japanese/outpost-winterdoor.png"), [-7, 8], false),
];

#[rustfmt::skip]
static S2_JAPANESE_SECONDCROP: [Picture; 7] = [
    Picture::new(include_bytes!("../pictures/s2-japanese/secondcrop-house.png"), [27, 50], false),
    Picture::new(include_bytes!("../pictures/s2-japanese/secondcrop-shadow.png"), [-16, 15], true),
    Picture::new(include_bytes!("../pictures/s2-japanese/secondcrop-frame.png"), [21, 48], false),
    Picture::new(include_bytes!("../pictures/s2-japanese/secondcrop-frameshadow.png"), [18, 19], true),
    Picture::new(include_bytes!("../pictures/s2-japanese/secondcrop-door.png"), [-7, 2], false),
    Picture::new(include_bytes!("../pictures/s2-japanese/secondcrop-winter.png"), [27, 50], false),
    Picture::new(include_bytes!("../pictures/s2-japanese/secondcrop-winterdoor.png"), [-7, 2], false),
];

#[rustfmt::skip]
static S2_JAPANESE_SMOKERY: [Picture; 7] = [
    Picture::new(include_bytes!("../pictures/s2-japanese/smokery-house.png"), [27, 46], false),
    Picture::new(include_bytes!("../pictures/s2-japanese/smokery-shadow.png"), [-16, 12], true),
    Picture::new(include_bytes!("../pictures/s2-japanese/smokery-frame.png"), [22, 43], false),
    Picture::new(include_bytes!("../pictures/s2-japanese/smokery-frameshadow.png"), [19, 15], true),
    Picture::new(include_bytes!("../pictures/s2-japanese/smokery-door.png"), [-7, 4], false),
    Picture::new(include_bytes!("../pictures/s2-japanese/smokery-winter.png"), [27, 46], false),
    Picture::new(include_bytes!("../pictures/s2-japanese/smokery-winterdoor.png"), [-7, 4], false),
];

#[rustfmt::skip]
static S2_JAPANESE_FISHBREEDER: [Picture; 7] = [
    Picture::new(include_bytes!("../pictures/s2-japanese/fishbreeder-house.png"), [44, 40], false),
    Picture::new(include_bytes!("../pictures/s2-japanese/fishbreeder-shadow.png"), [-16, 9], true),
    Picture::new(include_bytes!("../pictures/s2-japanese/fishbreeder-frame.png"), [45, 37], false),
    Picture::new(include_bytes!("../pictures/s2-japanese/fishbreeder-frameshadow.png"), [42, 13], true),
    Picture::new(include_bytes!("../pictures/s2-japanese/fishbreeder-door.png"), [-7, 7], false),
    Picture::new(include_bytes!("../pictures/s2-japanese/fishbreeder-winter.png"), [44, 40], false),
    Picture::new(include_bytes!("../pictures/s2-japanese/fishbreeder-winterdoor.png"), [-7, 7], false),
];

#[rustfmt::skip]
static S2_JAPANESE_SPIDERFARM: [Picture; 7] = [
    Picture::new(include_bytes!("../pictures/s2-japanese/spiderfarm-house.png"), [47, 65], false),
    Picture::new(include_bytes!("../pictures/s2-japanese/spiderfarm-shadow.png"), [41, 19], true),
    Picture::new(include_bytes!("../pictures/s2-japanese/spiderfarm-frame.png"), [20, 62], false),
    Picture::new(include_bytes!("../pictures/s2-japanese/spiderfarm-frameshadow.png"), [18, 19], true),
    Picture::new(include_bytes!("../pictures/s2-japanese/spiderfarm-door.png"), [-7, 9], false),
    Picture::new(include_bytes!("../pictures/s2-japanese/spiderfarm-winter.png"), [47, 65], false),
    Picture::new(include_bytes!("../pictures/s2-japanese/spiderfarm-winterdoor.png"), [-7, 9], false),
];

#[rustfmt::skip]
static S2_JAPANESE_GOLDSPINNER: [Picture; 7] = [
    Picture::new(include_bytes!("../pictures/s2-japanese/goldspinner-house.png"), [25, 63], false),
    Picture::new(include_bytes!("../pictures/s2-japanese/goldspinner-shadow.png"), [-16, 24], true),
    Picture::new(include_bytes!("../pictures/s2-japanese/goldspinner-frame.png"), [19, 60], false),
    Picture::new(include_bytes!("../pictures/s2-japanese/goldspinner-frameshadow.png"), [16, 25], true),
    Picture::new(include_bytes!("../pictures/s2-japanese/goldspinner-door.png"), [-7, 8], false),
    Picture::new(include_bytes!("../pictures/s2-japanese/goldspinner-winter.png"), [25, 63], false),
    Picture::new(include_bytes!("../pictures/s2-japanese/goldspinner-winterdoor.png"), [-7, 8], false),
];

#[rustfmt::skip]
static S2_JAPANESE_HIGHTOWER: [Picture; 7] = [
    Picture::new(include_bytes!("../pictures/s2-japanese/hightower-house.png"), [39, 109], false),
    Picture::new(include_bytes!("../pictures/s2-japanese/hightower-shadow.png"), [-27, 19], true),
    Picture::new(include_bytes!("../pictures/s2-japanese/hightower-frame.png"), [39, 97], false),
    Picture::new(include_bytes!("../pictures/s2-japanese/hightower-frameshadow.png"), [36, 16], true),
    Picture::new(include_bytes!("../pictures/s2-japanese/hightower-door.png"), [-7, 7], false),
    Picture::new(include_bytes!("../pictures/s2-japanese/hightower-winter.png"), [39, 109], false),
    Picture::new(include_bytes!("../pictures/s2-japanese/hightower-winterdoor.png"), [-7, 7], false),
];

#[rustfmt::skip]
static S3_ROMANS_LABORATORY: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-romans/laboratory-house.png"), [55, 82], false),
    Picture::new(include_bytes!("../pictures/s3-romans/laboratory-shadow.png"), [46, 42], true),
    Picture::new(include_bytes!("../pictures/s3-romans/laboratory-frame.png"), [52, 75], false),
    Picture::new(include_bytes!("../pictures/s3-romans/laboratory-frameshadow.png"), [48, 42], true),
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
static S3_ROMANS_GEMSMINE: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-romans/gemsmine-house.png"), [69, 63], false),
    Picture::new(include_bytes!("../pictures/s3-romans/gemsmine-shadow.png"), [60, 32], true),
    Picture::new(include_bytes!("../pictures/s3-romans/gemsmine-frame.png"), [47, 61], false),
    Picture::new(include_bytes!("../pictures/s3-romans/gemsmine-frameshadow.png"), [42, 35], true),
];

#[rustfmt::skip]
static S3_ROMANS_AMMOMAKER: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-romans/ammomaker-house.png"), [60, 67], false),
    Picture::new(include_bytes!("../pictures/s3-romans/ammomaker-shadow.png"), [60, 29], true),
    Picture::new(include_bytes!("../pictures/s3-romans/ammomaker-frame.png"), [60, 61], false),
    Picture::new(include_bytes!("../pictures/s3-romans/ammomaker-frameshadow.png"), [60, 29], true),
];

#[rustfmt::skip]
static S3_ROMANS_DRINKFARM: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-romans/drinkfarm-house.png"), [62, 77], false),
    Picture::new(include_bytes!("../pictures/s3-romans/drinkfarm-shadow.png"), [58, 33], true),
    Picture::new(include_bytes!("../pictures/s3-romans/drinkfarm-frame.png"), [59, 70], false),
    Picture::new(include_bytes!("../pictures/s3-romans/drinkfarm-frameshadow.png"), [56, 34], true),
];

#[rustfmt::skip]
static S3_ROMANS_SULFURMINE: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-romans/sulfurmine-house.png"), [58, 85], false),
    Picture::new(include_bytes!("../pictures/s3-romans/sulfurmine-shadow.png"), [53, 32], true),
    Picture::new(include_bytes!("../pictures/s3-romans/sulfurmine-frame.png"), [52, 63], false),
    Picture::new(include_bytes!("../pictures/s3-romans/sulfurmine-frameshadow.png"), [48, 26], true),
];

#[rustfmt::skip]
static S3_ROMANS_ORNAMENT1: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-romans/ornament1-house.png"), [20, 71], false),
    Picture::new(include_bytes!("../pictures/s3-romans/ornament1-shadow.png"), [0, 22], true),
    Picture::new(include_bytes!("../pictures/s3-romans/ornament1-frame.png"), [23, 56], false),
    Picture::new(include_bytes!("../pictures/s3-romans/ornament1-frameshadow.png"), [20, 25], true),
];

#[rustfmt::skip]
static S3_ROMANS_ORNAMENT2: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-romans/ornament2-house.png"), [26, 38], false),
    Picture::new(include_bytes!("../pictures/s3-romans/ornament2-shadow.png"), [20, 20], true),
    Picture::new(include_bytes!("../pictures/s3-romans/ornament2-frame.png"), [31, 38], false),
    Picture::new(include_bytes!("../pictures/s3-romans/ornament2-frameshadow.png"), [28, 17], true),
];

#[rustfmt::skip]
static S3_ROMANS_ORNAMENT3: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-romans/ornament3-house.png"), [24, 36], false),
    Picture::new(include_bytes!("../pictures/s3-romans/ornament3-shadow.png"), [22, 14], true),
    Picture::new(include_bytes!("../pictures/s3-romans/ornament3-frame.png"), [39, 51], false),
    Picture::new(include_bytes!("../pictures/s3-romans/ornament3-frameshadow.png"), [36, 32], true),
];

#[rustfmt::skip]
static S3_ROMANS_ORNAMENT4: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-romans/ornament4-house.png"), [24, 38], false),
    Picture::new(include_bytes!("../pictures/s3-romans/ornament4-shadow.png"), [13, 13], true),
    Picture::new(include_bytes!("../pictures/s3-romans/ornament4-frame.png"), [40, 54], false),
    Picture::new(include_bytes!("../pictures/s3-romans/ornament4-frameshadow.png"), [37, 33], true),
];

#[rustfmt::skip]
static S3_ROMANS_ORNAMENT5: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-romans/ornament5-house.png"), [26, 63], false),
    Picture::new(include_bytes!("../pictures/s3-romans/ornament5-shadow.png"), [11, 29], true),
    Picture::new(include_bytes!("../pictures/s3-romans/ornament5-frame.png"), [37, 56], false),
    Picture::new(include_bytes!("../pictures/s3-romans/ornament5-frameshadow.png"), [34, 32], true),
];

#[rustfmt::skip]
static S3_ROMANS_ORNAMENT6: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-romans/ornament6-house.png"), [25, 63], false),
    Picture::new(include_bytes!("../pictures/s3-romans/ornament6-shadow.png"), [21, 28], true),
    Picture::new(include_bytes!("../pictures/s3-romans/ornament6-frame.png"), [33, 55], false),
    Picture::new(include_bytes!("../pictures/s3-romans/ornament6-frameshadow.png"), [31, 26], true),
];

#[rustfmt::skip]
static S3_ROMANS_ORNAMENT7: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-romans/ornament7-house.png"), [19, 41], false),
    Picture::new(include_bytes!("../pictures/s3-romans/ornament7-shadow.png"), [-3, 17], true),
    Picture::new(include_bytes!("../pictures/s3-romans/ornament7-frame.png"), [33, 45], false),
    Picture::new(include_bytes!("../pictures/s3-romans/ornament7-frameshadow.png"), [30, 27], true),
];

#[rustfmt::skip]
static S3_ROMANS_ORNAMENT8: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-romans/ornament8-house.png"), [16, 49], false),
    Picture::new(include_bytes!("../pictures/s3-romans/ornament8-shadow.png"), [0, 14], true),
    Picture::new(include_bytes!("../pictures/s3-romans/ornament8-frame.png"), [22, 49], false),
    Picture::new(include_bytes!("../pictures/s3-romans/ornament8-frameshadow.png"), [19, 23], true),
];

#[rustfmt::skip]
static S3_ROMANS_ORNAMENT9: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-romans/ornament9-house.png"), [15, 61], false),
    Picture::new(include_bytes!("../pictures/s3-romans/ornament9-shadow.png"), [5, 16], true),
    Picture::new(include_bytes!("../pictures/s3-romans/ornament9-frame.png"), [22, 45], false),
    Picture::new(include_bytes!("../pictures/s3-romans/ornament9-frameshadow.png"), [19, 22], true),
];

#[rustfmt::skip]
static S3_ROMANS_ORNAMENT10: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-romans/ornament10-house.png"), [34, 49], false),
    Picture::new(include_bytes!("../pictures/s3-romans/ornament10-shadow.png"), [20, 16], true),
    Picture::new(include_bytes!("../pictures/s3-romans/ornament10-frame.png"), [36, 43], false),
    Picture::new(include_bytes!("../pictures/s3-romans/ornament10-frameshadow.png"), [33, 28], true),
];

#[rustfmt::skip]
static S3_ROMANS_ORNAMENT11: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-romans/ornament11-house.png"), [21, 43], false),
    Picture::new(include_bytes!("../pictures/s3-romans/ornament11-shadow.png"), [8, 15], true),
    Picture::new(include_bytes!("../pictures/s3-romans/ornament11-frame.png"), [35, 53], false),
    Picture::new(include_bytes!("../pictures/s3-romans/ornament11-frameshadow.png"), [32, 31], true),
];

#[rustfmt::skip]
static S3_ROMANS_ORNAMENT12: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-romans/ornament12-house.png"), [28, 52], false),
    Picture::new(include_bytes!("../pictures/s3-romans/ornament12-shadow.png"), [19, 26], true),
    Picture::new(include_bytes!("../pictures/s3-romans/ornament12-frame.png"), [38, 60], false),
    Picture::new(include_bytes!("../pictures/s3-romans/ornament12-frameshadow.png"), [35, 34], true),
];

#[rustfmt::skip]
static S3_ROMANS_HEADQUARTERS: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-romans/headquarters-house.png"), [86, 120], false),
    Picture::new(include_bytes!("../pictures/s3-romans/headquarters-shadow.png"), [75, 59], true),
    Picture::new(include_bytes!("../pictures/s3-romans/headquarters-frame.png"), [86, 120], false),
    Picture::new(include_bytes!("../pictures/s3-romans/headquarters-frameshadow.png"), [75, 59], true),
];

#[rustfmt::skip]
static S3_ROMANS_GUARDHUT: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-romans/guardhut-house.png"), [41, 72], false),
    Picture::new(include_bytes!("../pictures/s3-romans/guardhut-shadow.png"), [33, 37], true),
    Picture::new(include_bytes!("../pictures/s3-romans/guardhut-frame.png"), [41, 71], false),
    Picture::new(include_bytes!("../pictures/s3-romans/guardhut-frameshadow.png"), [26, 37], true),
];

#[rustfmt::skip]
static S3_ROMANS_CATAPULT: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-romans/catapult-house.png"), [69, 73], false),
    Picture::new(include_bytes!("../pictures/s3-romans/catapult-shadow.png"), [65, 49], true),
    Picture::new(include_bytes!("../pictures/s3-romans/catapult-frame.png"), [67, 71], false),
    Picture::new(include_bytes!("../pictures/s3-romans/catapult-frameshadow.png"), [65, 48], true),
];

#[rustfmt::skip]
static S3_ROMANS_WINERY: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-romans/winery-house.png"), [56, 68], false),
    Picture::new(include_bytes!("../pictures/s3-romans/winery-shadow.png"), [52, 30], true),
    Picture::new(include_bytes!("../pictures/s3-romans/winery-frame.png"), [40, 68], false),
    Picture::new(include_bytes!("../pictures/s3-romans/winery-frameshadow.png"), [38, 41], true),
];

#[rustfmt::skip]
static S3_ROMANS_SITESTONE: [Picture; 2] = [
    Picture::new(include_bytes!("../pictures/s3-romans/sitestone-house.png"), [19, 13], false),
    Picture::new(include_bytes!("../pictures/s3-romans/sitestone-shadow.png"), [16, 11], true),
];

#[rustfmt::skip]
static S3_ROMANS_SKINNER: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-romans/skinner-house.png"), [57, 59], false),
    Picture::new(include_bytes!("../pictures/s3-romans/skinner-shadow.png"), [51, 27], true),
    Picture::new(include_bytes!("../pictures/s3-romans/skinner-frame.png"), [37, 60], false),
    Picture::new(include_bytes!("../pictures/s3-romans/skinner-frameshadow.png"), [29, 34], true),
];

#[rustfmt::skip]
static S3_ROMANS_TANNERY: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-romans/tannery-house.png"), [59, 70], false),
    Picture::new(include_bytes!("../pictures/s3-romans/tannery-shadow.png"), [51, 38], true),
    Picture::new(include_bytes!("../pictures/s3-romans/tannery-frame.png"), [41, 65], false),
    Picture::new(include_bytes!("../pictures/s3-romans/tannery-frameshadow.png"), [33, 37], true),
];

#[rustfmt::skip]
static S3_ROMANS_LEATHERWORKS: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-romans/leatherworks-house.png"), [58, 67], false),
    Picture::new(include_bytes!("../pictures/s3-romans/leatherworks-shadow.png"), [53, 31], true),
    Picture::new(include_bytes!("../pictures/s3-romans/leatherworks-frame.png"), [56, 67], false),
    Picture::new(include_bytes!("../pictures/s3-romans/leatherworks-frameshadow.png"), [53, 40], true),
];

#[rustfmt::skip]
static S3_ROMANS_TENT: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-romans/tent-house.png"), [79, 74], false),
    Picture::new(include_bytes!("../pictures/s3-romans/tent-shadow.png"), [62, 35], true),
    Picture::new(include_bytes!("../pictures/s3-romans/tent-frame.png"), [79, 74], false),
    Picture::new(include_bytes!("../pictures/s3-romans/tent-frameshadow.png"), [62, 39], true),
];

#[rustfmt::skip]
static S3_ROMANS_CASTLE: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-romans/castle-house.png"), [77, 211], false),
    Picture::new(include_bytes!("../pictures/s3-romans/castle-shadow.png"), [77, 85], true),
    Picture::new(include_bytes!("../pictures/s3-romans/castle-frame.png"), [70, 134], false),
    Picture::new(include_bytes!("../pictures/s3-romans/castle-frameshadow.png"), [4, 72], true),
];

#[rustfmt::skip]
static S3_EGYPTIANS_CHARBURNER: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-egyptians/charburner-house.png"), [56, 74], false),
    Picture::new(include_bytes!("../pictures/s3-egyptians/charburner-shadow.png"), [54, 40], true),
    Picture::new(include_bytes!("../pictures/s3-egyptians/charburner-frame.png"), [35, 66], false),
    Picture::new(include_bytes!("../pictures/s3-egyptians/charburner-frameshadow.png"), [33, 35], true),
];

#[rustfmt::skip]
static S3_EGYPTIANS_LABORATORY: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-egyptians/laboratory-house.png"), [74, 79], false),
    Picture::new(include_bytes!("../pictures/s3-egyptians/laboratory-shadow.png"), [32, 38], true),
    Picture::new(include_bytes!("../pictures/s3-egyptians/laboratory-frame.png"), [73, 51], false),
    Picture::new(include_bytes!("../pictures/s3-egyptians/laboratory-frameshadow.png"), [72, 32], true),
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
static S3_EGYPTIANS_AMMOMAKER: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-egyptians/ammomaker-house.png"), [61, 77], false),
    Picture::new(include_bytes!("../pictures/s3-egyptians/ammomaker-shadow.png"), [57, 36], true),
    Picture::new(include_bytes!("../pictures/s3-egyptians/ammomaker-frame.png"), [61, 49], false),
    Picture::new(include_bytes!("../pictures/s3-egyptians/ammomaker-frameshadow.png"), [58, 23], true),
];

#[rustfmt::skip]
static S3_EGYPTIANS_DRINKFARM: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-egyptians/drinkfarm-house.png"), [56, 81], false),
    Picture::new(include_bytes!("../pictures/s3-egyptians/drinkfarm-shadow.png"), [52, 45], true),
    Picture::new(include_bytes!("../pictures/s3-egyptians/drinkfarm-frame.png"), [56, 48], false),
    Picture::new(include_bytes!("../pictures/s3-egyptians/drinkfarm-frameshadow.png"), [52, 35], true),
];

#[rustfmt::skip]
static S3_EGYPTIANS_SULFURMINE: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-egyptians/sulfurmine-house.png"), [61, 71], false),
    Picture::new(include_bytes!("../pictures/s3-egyptians/sulfurmine-shadow.png"), [61, 36], true),
    Picture::new(include_bytes!("../pictures/s3-egyptians/sulfurmine-frame.png"), [61, 54], false),
    Picture::new(include_bytes!("../pictures/s3-egyptians/sulfurmine-frameshadow.png"), [60, 29], true),
];

#[rustfmt::skip]
static S3_EGYPTIANS_ORNAMENT1: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-egyptians/ornament1-house.png"), [18, 64], false),
    Picture::new(include_bytes!("../pictures/s3-egyptians/ornament1-shadow.png"), [-1, 18], true),
    Picture::new(include_bytes!("../pictures/s3-egyptians/ornament1-frame.png"), [24, 56], false),
    Picture::new(include_bytes!("../pictures/s3-egyptians/ornament1-frameshadow.png"), [21, 26], true),
];

#[rustfmt::skip]
static S3_EGYPTIANS_ORNAMENT2: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-egyptians/ornament2-house.png"), [17, 40], false),
    Picture::new(include_bytes!("../pictures/s3-egyptians/ornament2-shadow.png"), [1, 12], true),
    Picture::new(include_bytes!("../pictures/s3-egyptians/ornament2-frame.png"), [23, 44], false),
    Picture::new(include_bytes!("../pictures/s3-egyptians/ornament2-frameshadow.png"), [21, 22], true),
];

#[rustfmt::skip]
static S3_EGYPTIANS_ORNAMENT3: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-egyptians/ornament3-house.png"), [35, 31], false),
    Picture::new(include_bytes!("../pictures/s3-egyptians/ornament3-shadow.png"), [32, 24], true),
    Picture::new(include_bytes!("../pictures/s3-egyptians/ornament3-frame.png"), [43, 40], false),
    Picture::new(include_bytes!("../pictures/s3-egyptians/ornament3-frameshadow.png"), [39, 31], true),
];

#[rustfmt::skip]
static S3_EGYPTIANS_ORNAMENT4: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-egyptians/ornament4-house.png"), [27, 54], false),
    Picture::new(include_bytes!("../pictures/s3-egyptians/ornament4-shadow.png"), [8, 23], true),
    Picture::new(include_bytes!("../pictures/s3-egyptians/ornament4-frame.png"), [32, 54], false),
    Picture::new(include_bytes!("../pictures/s3-egyptians/ornament4-frameshadow.png"), [29, 29], true),
];

#[rustfmt::skip]
static S3_EGYPTIANS_ORNAMENT5: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-egyptians/ornament5-house.png"), [26, 30], false),
    Picture::new(include_bytes!("../pictures/s3-egyptians/ornament5-shadow.png"), [7, 17], true),
    Picture::new(include_bytes!("../pictures/s3-egyptians/ornament5-frame.png"), [32, 45], false),
    Picture::new(include_bytes!("../pictures/s3-egyptians/ornament5-frameshadow.png"), [29, 28], true),
];

#[rustfmt::skip]
static S3_EGYPTIANS_ORNAMENT6: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-egyptians/ornament6-house.png"), [26, 51], false),
    Picture::new(include_bytes!("../pictures/s3-egyptians/ornament6-shadow.png"), [15, 19], true),
    Picture::new(include_bytes!("../pictures/s3-egyptians/ornament6-frame.png"), [34, 47], false),
    Picture::new(include_bytes!("../pictures/s3-egyptians/ornament6-frameshadow.png"), [30, 27], true),
];

#[rustfmt::skip]
static S3_EGYPTIANS_ORNAMENT7: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-egyptians/ornament7-house.png"), [13, 54], false),
    Picture::new(include_bytes!("../pictures/s3-egyptians/ornament7-shadow.png"), [2, 20], true),
    Picture::new(include_bytes!("../pictures/s3-egyptians/ornament7-frame.png"), [24, 50], false),
    Picture::new(include_bytes!("../pictures/s3-egyptians/ornament7-frameshadow.png"), [21, 25], true),
];

#[rustfmt::skip]
static S3_EGYPTIANS_ORNAMENT8: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-egyptians/ornament8-house.png"), [28, 39], false),
    Picture::new(include_bytes!("../pictures/s3-egyptians/ornament8-shadow.png"), [-16, 11], true),
    Picture::new(include_bytes!("../pictures/s3-egyptians/ornament8-frame.png"), [31, 43], false),
    Picture::new(include_bytes!("../pictures/s3-egyptians/ornament8-frameshadow.png"), [28, 8], true),
];

#[rustfmt::skip]
static S3_EGYPTIANS_ORNAMENT9: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-egyptians/ornament9-house.png"), [22, 29], false),
    Picture::new(include_bytes!("../pictures/s3-egyptians/ornament9-shadow.png"), [22, 17], true),
    Picture::new(include_bytes!("../pictures/s3-egyptians/ornament9-frame.png"), [29, 39], false),
    Picture::new(include_bytes!("../pictures/s3-egyptians/ornament9-frameshadow.png"), [29, 24], true),
];

#[rustfmt::skip]
static S3_EGYPTIANS_ORNAMENT10: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-egyptians/ornament10-house.png"), [17, 43], false),
    Picture::new(include_bytes!("../pictures/s3-egyptians/ornament10-shadow.png"), [14, 15], true),
    Picture::new(include_bytes!("../pictures/s3-egyptians/ornament10-frame.png"), [30, 51], false),
    Picture::new(include_bytes!("../pictures/s3-egyptians/ornament10-frameshadow.png"), [27, 28], true),
];

#[rustfmt::skip]
static S3_EGYPTIANS_ORNAMENT11: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-egyptians/ornament11-house.png"), [21, 47], false),
    Picture::new(include_bytes!("../pictures/s3-egyptians/ornament11-shadow.png"), [-11, 17], true),
    Picture::new(include_bytes!("../pictures/s3-egyptians/ornament11-frame.png"), [27, 49], false),
    Picture::new(include_bytes!("../pictures/s3-egyptians/ornament11-frameshadow.png"), [24, 22], true),
];

#[rustfmt::skip]
static S3_EGYPTIANS_ORNAMENT12: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-egyptians/ornament12-house.png"), [33, 60], false),
    Picture::new(include_bytes!("../pictures/s3-egyptians/ornament12-shadow.png"), [30, 29], true),
    Picture::new(include_bytes!("../pictures/s3-egyptians/ornament12-frame.png"), [41, 57], false),
    Picture::new(include_bytes!("../pictures/s3-egyptians/ornament12-frameshadow.png"), [38, 34], true),
];

#[rustfmt::skip]
static S3_EGYPTIANS_HEADQUARTERS: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-egyptians/headquarters-house.png"), [83, 89], false),
    Picture::new(include_bytes!("../pictures/s3-egyptians/headquarters-shadow.png"), [78, 27], true),
    Picture::new(include_bytes!("../pictures/s3-egyptians/headquarters-frame.png"), [83, 61], false),
    Picture::new(include_bytes!("../pictures/s3-egyptians/headquarters-frameshadow.png"), [79, 26], true),
];

#[rustfmt::skip]
static S3_EGYPTIANS_GUARDHUT: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-egyptians/guardhut-house.png"), [53, 59], false),
    Picture::new(include_bytes!("../pictures/s3-egyptians/guardhut-shadow.png"), [49, 26], true),
    Picture::new(include_bytes!("../pictures/s3-egyptians/guardhut-frame.png"), [52, 42], false),
    Picture::new(include_bytes!("../pictures/s3-egyptians/guardhut-frameshadow.png"), [50, 18], true),
];

#[rustfmt::skip]
static S3_EGYPTIANS_CATAPULT: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-egyptians/catapult-house.png"), [66, 76], false),
    Picture::new(include_bytes!("../pictures/s3-egyptians/catapult-shadow.png"), [56, 44], true),
    Picture::new(include_bytes!("../pictures/s3-egyptians/catapult-frame.png"), [65, 45], false),
    Picture::new(include_bytes!("../pictures/s3-egyptians/catapult-frameshadow.png"), [62, 9], true),
];

#[rustfmt::skip]
static S3_EGYPTIANS_VINEYARD: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-egyptians/vineyard-house.png"), [71, 83], false),
    Picture::new(include_bytes!("../pictures/s3-egyptians/vineyard-shadow.png"), [69, 48], true),
    Picture::new(include_bytes!("../pictures/s3-egyptians/vineyard-frame.png"), [71, 67], false),
    Picture::new(include_bytes!("../pictures/s3-egyptians/vineyard-frameshadow.png"), [69, 42], true),
];

#[rustfmt::skip]
static S3_EGYPTIANS_WINERY: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-egyptians/winery-house.png"), [58, 72], false),
    Picture::new(include_bytes!("../pictures/s3-egyptians/winery-shadow.png"), [49, 37], true),
    Picture::new(include_bytes!("../pictures/s3-egyptians/winery-frame.png"), [37, 53], false),
    Picture::new(include_bytes!("../pictures/s3-egyptians/winery-frameshadow.png"), [33, 34], true),
];

#[rustfmt::skip]
static S3_EGYPTIANS_SKINNER: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-egyptians/skinner-house.png"), [71, 73], false),
    Picture::new(include_bytes!("../pictures/s3-egyptians/skinner-shadow.png"), [69, 34], true),
    Picture::new(include_bytes!("../pictures/s3-egyptians/skinner-frame.png"), [51, 46], false),
    Picture::new(include_bytes!("../pictures/s3-egyptians/skinner-frameshadow.png"), [48, 31], true),
];

#[rustfmt::skip]
static S3_EGYPTIANS_TANNERY: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-egyptians/tannery-house.png"), [44, 91], false),
    Picture::new(include_bytes!("../pictures/s3-egyptians/tannery-shadow.png"), [40, 48], true),
    Picture::new(include_bytes!("../pictures/s3-egyptians/tannery-frame.png"), [44, 63], false),
    Picture::new(include_bytes!("../pictures/s3-egyptians/tannery-frameshadow.png"), [32, 42], true),
];

#[rustfmt::skip]
static S3_EGYPTIANS_LEATHERWORKS: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-egyptians/leatherworks-house.png"), [66, 81], false),
    Picture::new(include_bytes!("../pictures/s3-egyptians/leatherworks-shadow.png"), [61, 40], true),
    Picture::new(include_bytes!("../pictures/s3-egyptians/leatherworks-frame.png"), [57, 50], false),
    Picture::new(include_bytes!("../pictures/s3-egyptians/leatherworks-frameshadow.png"), [54, 33], true),
];

#[rustfmt::skip]
static S3_EGYPTIANS_TENT: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-egyptians/tent-house.png"), [83, 58], false),
    Picture::new(include_bytes!("../pictures/s3-egyptians/tent-shadow.png"), [49, 25], true),
    Picture::new(include_bytes!("../pictures/s3-egyptians/tent-frame.png"), [83, 55], false),
    Picture::new(include_bytes!("../pictures/s3-egyptians/tent-frameshadow.png"), [81, 39], true),
];

#[rustfmt::skip]
static S3_ASIANS_CHARBURNER: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-asians/charburner-house.png"), [59, 84], false),
    Picture::new(include_bytes!("../pictures/s3-asians/charburner-shadow.png"), [52, 46], true),
    Picture::new(include_bytes!("../pictures/s3-asians/charburner-frame.png"), [54, 76], false),
    Picture::new(include_bytes!("../pictures/s3-asians/charburner-frameshadow.png"), [50, 43], true),
];

#[rustfmt::skip]
static S3_ASIANS_LABORATORY: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-asians/laboratory-house.png"), [58, 77], false),
    Picture::new(include_bytes!("../pictures/s3-asians/laboratory-shadow.png"), [48, 46], true),
    Picture::new(include_bytes!("../pictures/s3-asians/laboratory-frame.png"), [58, 77], false),
    Picture::new(include_bytes!("../pictures/s3-asians/laboratory-frameshadow.png"), [35, 46], true),
];

#[rustfmt::skip]
static S3_ASIANS_HUNTER: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-asians/hunter-house.png"), [71, 89], false),
    Picture::new(include_bytes!("../pictures/s3-asians/hunter-shadow.png"), [66, 52], true),
    Picture::new(include_bytes!("../pictures/s3-asians/hunter-frame.png"), [70, 89], false),
    Picture::new(include_bytes!("../pictures/s3-asians/hunter-frameshadow.png"), [65, 52], true),
];

#[rustfmt::skip]
static S3_ASIANS_STONEMINE: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-asians/stonemine-house.png"), [49, 83], false),
    Picture::new(include_bytes!("../pictures/s3-asians/stonemine-shadow.png"), [42, 43], true),
    Picture::new(include_bytes!("../pictures/s3-asians/stonemine-frame.png"), [45, 83], false),
    Picture::new(include_bytes!("../pictures/s3-asians/stonemine-frameshadow.png"), [34, 43], true),
];

#[rustfmt::skip]
static S3_ASIANS_GEMSMINE: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-asians/gemsmine-house.png"), [62, 88], false),
    Picture::new(include_bytes!("../pictures/s3-asians/gemsmine-shadow.png"), [58, 47], true),
    Picture::new(include_bytes!("../pictures/s3-asians/gemsmine-frame.png"), [53, 87], false),
    Picture::new(include_bytes!("../pictures/s3-asians/gemsmine-frameshadow.png"), [38, 47], true),
];

#[rustfmt::skip]
static S3_ASIANS_ORNAMENT1: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-asians/ornament1-house.png"), [21, 54], false),
    Picture::new(include_bytes!("../pictures/s3-asians/ornament1-shadow.png"), [12, 24], true),
    Picture::new(include_bytes!("../pictures/s3-asians/ornament1-frame.png"), [32, 51], false),
    Picture::new(include_bytes!("../pictures/s3-asians/ornament1-frameshadow.png"), [29, 25], true),
];

#[rustfmt::skip]
static S3_ASIANS_ORNAMENT2: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-asians/ornament2-house.png"), [32, 70], false),
    Picture::new(include_bytes!("../pictures/s3-asians/ornament2-shadow.png"), [16, 33], true),
    Picture::new(include_bytes!("../pictures/s3-asians/ornament2-frame.png"), [28, 55], false),
    Picture::new(include_bytes!("../pictures/s3-asians/ornament2-frameshadow.png"), [25, 25], true),
];

#[rustfmt::skip]
static S3_ASIANS_ORNAMENT3: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-asians/ornament3-house.png"), [21, 45], false),
    Picture::new(include_bytes!("../pictures/s3-asians/ornament3-shadow.png"), [11, 18], true),
    Picture::new(include_bytes!("../pictures/s3-asians/ornament3-frame.png"), [24, 46], false),
    Picture::new(include_bytes!("../pictures/s3-asians/ornament3-frameshadow.png"), [21, 24], true),
];

#[rustfmt::skip]
static S3_ASIANS_ORNAMENT4: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-asians/ornament4-house.png"), [29, 33], false),
    Picture::new(include_bytes!("../pictures/s3-asians/ornament4-shadow.png"), [16, 21], true),
    Picture::new(include_bytes!("../pictures/s3-asians/ornament4-frame.png"), [43, 47], false),
    Picture::new(include_bytes!("../pictures/s3-asians/ornament4-frameshadow.png"), [38, 33], true),
];

#[rustfmt::skip]
static S3_ASIANS_ORNAMENT5: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-asians/ornament5-house.png"), [17, 36], false),
    Picture::new(include_bytes!("../pictures/s3-asians/ornament5-shadow.png"), [0, 15], true),
    Picture::new(include_bytes!("../pictures/s3-asians/ornament5-frame.png"), [23, 43], false),
    Picture::new(include_bytes!("../pictures/s3-asians/ornament5-frameshadow.png"), [20, 23], true),
];

#[rustfmt::skip]
static S3_ASIANS_ORNAMENT6: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-asians/ornament6-house.png"), [27, 56], false),
    Picture::new(include_bytes!("../pictures/s3-asians/ornament6-shadow.png"), [26, 27], true),
    Picture::new(include_bytes!("../pictures/s3-asians/ornament6-frame.png"), [36, 56], false),
    Picture::new(include_bytes!("../pictures/s3-asians/ornament6-frameshadow.png"), [33, 32], true),
];

#[rustfmt::skip]
static S3_ASIANS_ORNAMENT7: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-asians/ornament7-house.png"), [30, 65], false),
    Picture::new(include_bytes!("../pictures/s3-asians/ornament7-shadow.png"), [0, 31], true),
    Picture::new(include_bytes!("../pictures/s3-asians/ornament7-frame.png"), [33, 57], false),
    Picture::new(include_bytes!("../pictures/s3-asians/ornament7-frameshadow.png"), [31, 29], true),
];

#[rustfmt::skip]
static S3_ASIANS_ORNAMENT8: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-asians/ornament8-house.png"), [40, 47], false),
    Picture::new(include_bytes!("../pictures/s3-asians/ornament8-shadow.png"), [-1, 16], true),
    Picture::new(include_bytes!("../pictures/s3-asians/ornament8-frame.png"), [43, 47], false),
    Picture::new(include_bytes!("../pictures/s3-asians/ornament8-frameshadow.png"), [39, 33], true),
];

#[rustfmt::skip]
static S3_ASIANS_ORNAMENT9: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-asians/ornament9-house.png"), [18, 55], false),
    Picture::new(include_bytes!("../pictures/s3-asians/ornament9-shadow.png"), [3, 22], true),
    Picture::new(include_bytes!("../pictures/s3-asians/ornament9-frame.png"), [23, 39], false),
    Picture::new(include_bytes!("../pictures/s3-asians/ornament9-frameshadow.png"), [20, 17], true),
];

#[rustfmt::skip]
static S3_ASIANS_ORNAMENT10: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-asians/ornament10-house.png"), [26, 56], false),
    Picture::new(include_bytes!("../pictures/s3-asians/ornament10-shadow.png"), [20, 25], true),
    Picture::new(include_bytes!("../pictures/s3-asians/ornament10-frame.png"), [33, 55], false),
    Picture::new(include_bytes!("../pictures/s3-asians/ornament10-frameshadow.png"), [30, 30], true),
];

#[rustfmt::skip]
static S3_ASIANS_ORNAMENT11: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-asians/ornament11-house.png"), [21, 43], false),
    Picture::new(include_bytes!("../pictures/s3-asians/ornament11-shadow.png"), [0, 21], true),
    Picture::new(include_bytes!("../pictures/s3-asians/ornament11-frame.png"), [29, 52], false),
    Picture::new(include_bytes!("../pictures/s3-asians/ornament11-frameshadow.png"), [26, 26], true),
];

#[rustfmt::skip]
static S3_ASIANS_ORNAMENT12: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-asians/ornament12-house.png"), [18, 55], false),
    Picture::new(include_bytes!("../pictures/s3-asians/ornament12-shadow.png"), [9, 17], true),
    Picture::new(include_bytes!("../pictures/s3-asians/ornament12-frame.png"), [25, 52], false),
    Picture::new(include_bytes!("../pictures/s3-asians/ornament12-frameshadow.png"), [21, 25], true),
];

#[rustfmt::skip]
static S3_ASIANS_HEADQUARTERS: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-asians/headquarters-house.png"), [92, 114], false),
    Picture::new(include_bytes!("../pictures/s3-asians/headquarters-shadow.png"), [71, 51], true),
    Picture::new(include_bytes!("../pictures/s3-asians/headquarters-frame.png"), [92, 113], false),
    Picture::new(include_bytes!("../pictures/s3-asians/headquarters-frameshadow.png"), [74, 51], true),
];

#[rustfmt::skip]
static S3_ASIANS_GUARDHUT: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-asians/guardhut-house.png"), [47, 72], false),
    Picture::new(include_bytes!("../pictures/s3-asians/guardhut-shadow.png"), [43, 42], true),
    Picture::new(include_bytes!("../pictures/s3-asians/guardhut-frame.png"), [47, 71], false),
    Picture::new(include_bytes!("../pictures/s3-asians/guardhut-frameshadow.png"), [34, 42], true),
];

#[rustfmt::skip]
static S3_ASIANS_CATAPULT: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-asians/catapult-house.png"), [63, 86], false),
    Picture::new(include_bytes!("../pictures/s3-asians/catapult-shadow.png"), [61, 56], true),
    Picture::new(include_bytes!("../pictures/s3-asians/catapult-frame.png"), [59, 85], false),
    Picture::new(include_bytes!("../pictures/s3-asians/catapult-frameshadow.png"), [60, 56], true),
];

#[rustfmt::skip]
static S3_ASIANS_VINEYARD: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-asians/vineyard-house.png"), [66, 77], false),
    Picture::new(include_bytes!("../pictures/s3-asians/vineyard-shadow.png"), [65, 52], true),
    Picture::new(include_bytes!("../pictures/s3-asians/vineyard-frame.png"), [62, 76], false),
    Picture::new(include_bytes!("../pictures/s3-asians/vineyard-frameshadow.png"), [60, 52], true),
];

#[rustfmt::skip]
static S3_ASIANS_WINERY: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-asians/winery-house.png"), [57, 77], false),
    Picture::new(include_bytes!("../pictures/s3-asians/winery-shadow.png"), [54, 50], true),
    Picture::new(include_bytes!("../pictures/s3-asians/winery-frame.png"), [51, 76], false),
    Picture::new(include_bytes!("../pictures/s3-asians/winery-frameshadow.png"), [32, 49], true),
];

#[rustfmt::skip]
static S3_ASIANS_SKINNER: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-asians/skinner-house.png"), [51, 68], false),
    Picture::new(include_bytes!("../pictures/s3-asians/skinner-shadow.png"), [49, 43], true),
    Picture::new(include_bytes!("../pictures/s3-asians/skinner-frame.png"), [47, 67], false),
    Picture::new(include_bytes!("../pictures/s3-asians/skinner-frameshadow.png"), [31, 43], true),
];

#[rustfmt::skip]
static S3_ASIANS_TANNERY: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-asians/tannery-house.png"), [61, 76], false),
    Picture::new(include_bytes!("../pictures/s3-asians/tannery-shadow.png"), [57, 50], true),
    Picture::new(include_bytes!("../pictures/s3-asians/tannery-frame.png"), [56, 75], false),
    Picture::new(include_bytes!("../pictures/s3-asians/tannery-frameshadow.png"), [40, 50], true),
];

#[rustfmt::skip]
static S3_ASIANS_LEATHERWORKS: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-asians/leatherworks-house.png"), [58, 74], false),
    Picture::new(include_bytes!("../pictures/s3-asians/leatherworks-shadow.png"), [51, 47], true),
    Picture::new(include_bytes!("../pictures/s3-asians/leatherworks-frame.png"), [50, 73], false),
    Picture::new(include_bytes!("../pictures/s3-asians/leatherworks-frameshadow.png"), [34, 47], true),
];

#[rustfmt::skip]
static S3_ASIANS_TENT: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-asians/tent-house.png"), [80, 69], false),
    Picture::new(include_bytes!("../pictures/s3-asians/tent-shadow.png"), [58, 46], true),
    Picture::new(include_bytes!("../pictures/s3-asians/tent-frame.png"), [80, 63], false),
    Picture::new(include_bytes!("../pictures/s3-asians/tent-frameshadow.png"), [58, 35], true),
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
static S3_AMAZONS_AMMOMAKER: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-amazons/ammomaker-house.png"), [68, 92], false),
    Picture::new(include_bytes!("../pictures/s3-amazons/ammomaker-shadow.png"), [65, 51], true),
    Picture::new(include_bytes!("../pictures/s3-amazons/ammomaker-frame.png"), [68, 71], false),
    Picture::new(include_bytes!("../pictures/s3-amazons/ammomaker-frameshadow.png"), [63, 41], true),
];

#[rustfmt::skip]
static S3_AMAZONS_ORNAMENT1: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-amazons/ornament1-house.png"), [15, 55], false),
    Picture::new(include_bytes!("../pictures/s3-amazons/ornament1-shadow.png"), [5, 17], true),
    Picture::new(include_bytes!("../pictures/s3-amazons/ornament1-frame.png"), [24, 51], false),
    Picture::new(include_bytes!("../pictures/s3-amazons/ornament1-frameshadow.png"), [21, 25], true),
];

#[rustfmt::skip]
static S3_AMAZONS_ORNAMENT2: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-amazons/ornament2-house.png"), [30, 47], false),
    Picture::new(include_bytes!("../pictures/s3-amazons/ornament2-shadow.png"), [29, 20], true),
    Picture::new(include_bytes!("../pictures/s3-amazons/ornament2-frame.png"), [36, 57], false),
    Picture::new(include_bytes!("../pictures/s3-amazons/ornament2-frameshadow.png"), [32, 32], true),
];

#[rustfmt::skip]
static S3_AMAZONS_ORNAMENT3: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-amazons/ornament3-house.png"), [26, 47], false),
    Picture::new(include_bytes!("../pictures/s3-amazons/ornament3-shadow.png"), [20, 22], true),
    Picture::new(include_bytes!("../pictures/s3-amazons/ornament3-frame.png"), [43, 53], false),
    Picture::new(include_bytes!("../pictures/s3-amazons/ornament3-frameshadow.png"), [40, 34], true),
];

#[rustfmt::skip]
static S3_AMAZONS_ORNAMENT4: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-amazons/ornament4-house.png"), [21, 35], false),
    Picture::new(include_bytes!("../pictures/s3-amazons/ornament4-shadow.png"), [12, 16], true),
    Picture::new(include_bytes!("../pictures/s3-amazons/ornament4-frame.png"), [37, 51], false),
    Picture::new(include_bytes!("../pictures/s3-amazons/ornament4-frameshadow.png"), [35, 32], true),
];

#[rustfmt::skip]
static S3_AMAZONS_ORNAMENT5: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-amazons/ornament5-house.png"), [24, 35], false),
    Picture::new(include_bytes!("../pictures/s3-amazons/ornament5-shadow.png"), [7, 13], true),
    Picture::new(include_bytes!("../pictures/s3-amazons/ornament5-frame.png"), [39, 50], false),
    Picture::new(include_bytes!("../pictures/s3-amazons/ornament5-frameshadow.png"), [36, 32], true),
];

#[rustfmt::skip]
static S3_AMAZONS_ORNAMENT6: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-amazons/ornament6-house.png"), [25, 38], false),
    Picture::new(include_bytes!("../pictures/s3-amazons/ornament6-shadow.png"), [19, 18], true),
    Picture::new(include_bytes!("../pictures/s3-amazons/ornament6-frame.png"), [31, 35], false),
    Picture::new(include_bytes!("../pictures/s3-amazons/ornament6-frameshadow.png"), [26, 11], true),
];

#[rustfmt::skip]
static S3_AMAZONS_ORNAMENT7: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-amazons/ornament7-house.png"), [17, 65], false),
    Picture::new(include_bytes!("../pictures/s3-amazons/ornament7-shadow.png"), [10, 26], true),
    Picture::new(include_bytes!("../pictures/s3-amazons/ornament7-frame.png"), [29, 38], false),
    Picture::new(include_bytes!("../pictures/s3-amazons/ornament7-frameshadow.png"), [27, 22], true),
];

#[rustfmt::skip]
static S3_AMAZONS_ORNAMENT8: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-amazons/ornament8-house.png"), [18, 48], false),
    Picture::new(include_bytes!("../pictures/s3-amazons/ornament8-shadow.png"), [4, 14], true),
    Picture::new(include_bytes!("../pictures/s3-amazons/ornament8-frame.png"), [28, 50], false),
    Picture::new(include_bytes!("../pictures/s3-amazons/ornament8-frameshadow.png"), [25, 25], true),
];

#[rustfmt::skip]
static S3_AMAZONS_ORNAMENT9: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-amazons/ornament9-house.png"), [15, 48], false),
    Picture::new(include_bytes!("../pictures/s3-amazons/ornament9-shadow.png"), [4, 14], true),
    Picture::new(include_bytes!("../pictures/s3-amazons/ornament9-frame.png"), [27, 51], false),
    Picture::new(include_bytes!("../pictures/s3-amazons/ornament9-frameshadow.png"), [24, 26], true),
];

#[rustfmt::skip]
static S3_AMAZONS_ORNAMENT10: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-amazons/ornament10-house.png"), [19, 46], false),
    Picture::new(include_bytes!("../pictures/s3-amazons/ornament10-shadow.png"), [4, 18], true),
    Picture::new(include_bytes!("../pictures/s3-amazons/ornament10-frame.png"), [32, 41], false),
    Picture::new(include_bytes!("../pictures/s3-amazons/ornament10-frameshadow.png"), [29, 25], true),
];

#[rustfmt::skip]
static S3_AMAZONS_ORNAMENT11: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-amazons/ornament11-house.png"), [21, 36], false),
    Picture::new(include_bytes!("../pictures/s3-amazons/ornament11-shadow.png"), [9, 12], true),
    Picture::new(include_bytes!("../pictures/s3-amazons/ornament11-frame.png"), [36, 51], false),
    Picture::new(include_bytes!("../pictures/s3-amazons/ornament11-frameshadow.png"), [33, 31], true),
];

#[rustfmt::skip]
static S3_AMAZONS_ORNAMENT12: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-amazons/ornament12-house.png"), [24, 39], false),
    Picture::new(include_bytes!("../pictures/s3-amazons/ornament12-shadow.png"), [22, 18], true),
    Picture::new(include_bytes!("../pictures/s3-amazons/ornament12-frame.png"), [36, 44], false),
    Picture::new(include_bytes!("../pictures/s3-amazons/ornament12-frameshadow.png"), [32, 26], true),
];

#[rustfmt::skip]
static S3_AMAZONS_HEADQUARTERS: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-amazons/headquarters-house.png"), [81, 87], false),
    Picture::new(include_bytes!("../pictures/s3-amazons/headquarters-shadow.png"), [57, 36], true),
    Picture::new(include_bytes!("../pictures/s3-amazons/headquarters-frame.png"), [81, 81], false),
    Picture::new(include_bytes!("../pictures/s3-amazons/headquarters-frameshadow.png"), [63, 43], true),
];

#[rustfmt::skip]
static S3_AMAZONS_GUARDHUT: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-amazons/guardhut-house.png"), [55, 58], false),
    Picture::new(include_bytes!("../pictures/s3-amazons/guardhut-shadow.png"), [37, 23], true),
    Picture::new(include_bytes!("../pictures/s3-amazons/guardhut-frame.png"), [55, 55], false),
    Picture::new(include_bytes!("../pictures/s3-amazons/guardhut-frameshadow.png"), [48, 26], true),
];

#[rustfmt::skip]
static S3_AMAZONS_CATAPULT: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-amazons/catapult-house.png"), [53, 71], false),
    Picture::new(include_bytes!("../pictures/s3-amazons/catapult-shadow.png"), [49, 38], true),
    Picture::new(include_bytes!("../pictures/s3-amazons/catapult-frame.png"), [45, 70], false),
    Picture::new(include_bytes!("../pictures/s3-amazons/catapult-frameshadow.png"), [33, 38], true),
];

#[rustfmt::skip]
static S3_AMAZONS_VINEYARD: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-amazons/vineyard-house.png"), [42, 66], false),
    Picture::new(include_bytes!("../pictures/s3-amazons/vineyard-shadow.png"), [38, 37], true),
    Picture::new(include_bytes!("../pictures/s3-amazons/vineyard-frame.png"), [42, 62], false),
    Picture::new(include_bytes!("../pictures/s3-amazons/vineyard-frameshadow.png"), [38, 36], true),
];

#[rustfmt::skip]
static S3_AMAZONS_WINERY: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-amazons/winery-house.png"), [53, 62], false),
    Picture::new(include_bytes!("../pictures/s3-amazons/winery-shadow.png"), [50, 33], true),
    Picture::new(include_bytes!("../pictures/s3-amazons/winery-frame.png"), [32, 59], false),
    Picture::new(include_bytes!("../pictures/s3-amazons/winery-frameshadow.png"), [14, 35], true),
];

#[rustfmt::skip]
static S3_AMAZONS_SKINNER: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-amazons/skinner-house.png"), [56, 60], false),
    Picture::new(include_bytes!("../pictures/s3-amazons/skinner-shadow.png"), [53, 30], true),
    Picture::new(include_bytes!("../pictures/s3-amazons/skinner-frame.png"), [33, 56], false),
    Picture::new(include_bytes!("../pictures/s3-amazons/skinner-frameshadow.png"), [17, 33], true),
];

#[rustfmt::skip]
static S3_AMAZONS_TANNERY: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-amazons/tannery-house.png"), [64, 59], false),
    Picture::new(include_bytes!("../pictures/s3-amazons/tannery-shadow.png"), [61, 28], true),
    Picture::new(include_bytes!("../pictures/s3-amazons/tannery-frame.png"), [53, 55], false),
    Picture::new(include_bytes!("../pictures/s3-amazons/tannery-frameshadow.png"), [40, 28], true),
];

#[rustfmt::skip]
static S3_AMAZONS_LEATHERWORKS: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-amazons/leatherworks-house.png"), [45, 62], false),
    Picture::new(include_bytes!("../pictures/s3-amazons/leatherworks-shadow.png"), [38, 31], true),
    Picture::new(include_bytes!("../pictures/s3-amazons/leatherworks-frame.png"), [33, 59], false),
    Picture::new(include_bytes!("../pictures/s3-amazons/leatherworks-frameshadow.png"), [18, 34], true),
];

#[rustfmt::skip]
static S3_AMAZONS_TENT: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s3-amazons/tent-house.png"), [84, 64], false),
    Picture::new(include_bytes!("../pictures/s3-amazons/tent-shadow.png"), [72, 28], true),
    Picture::new(include_bytes!("../pictures/s3-amazons/tent-frame.png"), [84, 64], false),
    Picture::new(include_bytes!("../pictures/s3-amazons/tent-frameshadow.png"), [72, 35], true),
];

#[rustfmt::skip]
static S4_ROMANS_CHARBURNER: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-romans/charburner-house.png"), [60, 86], false),
    Picture::new(include_bytes!("../pictures/s4-romans/charburner-shadow.png"), [49, 34], true),
    Picture::new(include_bytes!("../pictures/s4-romans/charburner-frame.png"), [59, 86], false),
    Picture::new(include_bytes!("../pictures/s4-romans/charburner-frameshadow.png"), [54, 34], true),
];

#[rustfmt::skip]
static S4_ROMANS_LABORATORY: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-romans/laboratory-house.png"), [116, 115], false),
    Picture::new(include_bytes!("../pictures/s4-romans/laboratory-shadow.png"), [113, 37], true),
    Picture::new(include_bytes!("../pictures/s4-romans/laboratory-frame.png"), [101, 94], false),
    Picture::new(include_bytes!("../pictures/s4-romans/laboratory-frameshadow.png"), [97, 40], true),
];

#[rustfmt::skip]
static S4_ROMANS_GEMSMINE: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-romans/gemsmine-house.png"), [104, 149], false),
    Picture::new(include_bytes!("../pictures/s4-romans/gemsmine-shadow.png"), [99, 72], true),
    Picture::new(include_bytes!("../pictures/s4-romans/gemsmine-frame.png"), [101, 147], false),
    Picture::new(include_bytes!("../pictures/s4-romans/gemsmine-frameshadow.png"), [87, 71], true),
];

#[rustfmt::skip]
static S4_ROMANS_DRINKFARM: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-romans/drinkfarm-house.png"), [107, 104], false),
    Picture::new(include_bytes!("../pictures/s4-romans/drinkfarm-shadow.png"), [92, 32], true),
    Picture::new(include_bytes!("../pictures/s4-romans/drinkfarm-frame.png"), [105, 88], false),
    Picture::new(include_bytes!("../pictures/s4-romans/drinkfarm-frameshadow.png"), [96, 39], true),
];

#[rustfmt::skip]
static S4_ROMANS_STOREHOUSE: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-romans/storehouse-house.png"), [106, 173], false),
    Picture::new(include_bytes!("../pictures/s4-romans/storehouse-shadow.png"), [101, 106], true),
    Picture::new(include_bytes!("../pictures/s4-romans/storehouse-frame.png"), [99, 169], false),
    Picture::new(include_bytes!("../pictures/s4-romans/storehouse-frameshadow.png"), [97, 104], true),
];

#[rustfmt::skip]
static S4_ROMANS_HEADQUARTERS: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-romans/headquarters-house.png"), [137, 183], false),
    Picture::new(include_bytes!("../pictures/s4-romans/headquarters-shadow.png"), [122, 78], true),
    Picture::new(include_bytes!("../pictures/s4-romans/headquarters-frame.png"), [135, 168], false),
    Picture::new(include_bytes!("../pictures/s4-romans/headquarters-frameshadow.png"), [127, 80], true),
];

#[rustfmt::skip]
static S4_ROMANS_GUARDHUT: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-romans/guardhut-house.png"), [82, 101], false),
    Picture::new(include_bytes!("../pictures/s4-romans/guardhut-shadow.png"), [77, 49], true),
    Picture::new(include_bytes!("../pictures/s4-romans/guardhut-frame.png"), [73, 116], false),
    Picture::new(include_bytes!("../pictures/s4-romans/guardhut-frameshadow.png"), [69, 47], true),
];

#[rustfmt::skip]
static S4_ROMANS_CATAPULT: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-romans/catapult-house.png"), [107, 104], false),
    Picture::new(include_bytes!("../pictures/s4-romans/catapult-shadow.png"), [93, 55], true),
    Picture::new(include_bytes!("../pictures/s4-romans/catapult-frame.png"), [85, 101], false),
    Picture::new(include_bytes!("../pictures/s4-romans/catapult-frameshadow.png"), [81, 53], true),
];

#[rustfmt::skip]
static S4_ROMANS_TAVERN: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-romans/tavern-house.png"), [99, 118], false),
    Picture::new(include_bytes!("../pictures/s4-romans/tavern-shadow.png"), [100, 55], true),
    Picture::new(include_bytes!("../pictures/s4-romans/tavern-frame.png"), [67, 112], false),
    Picture::new(include_bytes!("../pictures/s4-romans/tavern-frameshadow.png"), [56, 57], true),
];

#[rustfmt::skip]
static S4_ROMANS_INN: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-romans/inn-house.png"), [112, 129], false),
    Picture::new(include_bytes!("../pictures/s4-romans/inn-shadow.png"), [103, 64], true),
    Picture::new(include_bytes!("../pictures/s4-romans/inn-frame.png"), [85, 123], false),
    Picture::new(include_bytes!("../pictures/s4-romans/inn-frameshadow.png"), [74, 66], true),
];

#[rustfmt::skip]
static S4_ROMANS_BARRACKS: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-romans/barracks-house.png"), [123, 128], false),
    Picture::new(include_bytes!("../pictures/s4-romans/barracks-shadow.png"), [108, 58], true),
    Picture::new(include_bytes!("../pictures/s4-romans/barracks-frame.png"), [86, 123], false),
    Picture::new(include_bytes!("../pictures/s4-romans/barracks-frameshadow.png"), [72, 65], true),
];

#[rustfmt::skip]
static S4_ROMANS_SCOUTHOUSE: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-romans/scouthouse-house.png"), [85, 112], false),
    Picture::new(include_bytes!("../pictures/s4-romans/scouthouse-shadow.png"), [61, 56], true),
    Picture::new(include_bytes!("../pictures/s4-romans/scouthouse-frame.png"), [69, 107], false),
    Picture::new(include_bytes!("../pictures/s4-romans/scouthouse-frameshadow.png"), [67, 58], true),
];

#[rustfmt::skip]
static S4_ROMANS_DEEPMINE: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-romans/deepmine-house.png"), [114, 98], false),
    Picture::new(include_bytes!("../pictures/s4-romans/deepmine-shadow.png"), [94, 25], true),
    Picture::new(include_bytes!("../pictures/s4-romans/deepmine-frame.png"), [98, 88], false),
    Picture::new(include_bytes!("../pictures/s4-romans/deepmine-frameshadow.png"), [59, 46], true),
];

#[rustfmt::skip]
static S4_ROMANS_ARENA: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-romans/arena-house.png"), [75, 83], false),
    Picture::new(include_bytes!("../pictures/s4-romans/arena-shadow.png"), [63, 39], true),
    Picture::new(include_bytes!("../pictures/s4-romans/arena-frame.png"), [66, 63], false),
    Picture::new(include_bytes!("../pictures/s4-romans/arena-frameshadow.png"), [62, 44], true),
];

#[rustfmt::skip]
static S4_ROMANS_TRAININGCAMP: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-romans/trainingcamp-house.png"), [129, 142], false),
    Picture::new(include_bytes!("../pictures/s4-romans/trainingcamp-shadow.png"), [121, 74], true),
    Picture::new(include_bytes!("../pictures/s4-romans/trainingcamp-frame.png"), [123, 136], false),
    Picture::new(include_bytes!("../pictures/s4-romans/trainingcamp-frameshadow.png"), [122, 78], true),
];

#[rustfmt::skip]
static S4_ROMANS_ARMORSMITHY: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-romans/armorsmithy-house.png"), [101, 125], false),
    Picture::new(include_bytes!("../pictures/s4-romans/armorsmithy-shadow.png"), [83, 57], true),
    Picture::new(include_bytes!("../pictures/s4-romans/armorsmithy-frame.png"), [77, 120], false),
    Picture::new(include_bytes!("../pictures/s4-romans/armorsmithy-frameshadow.png"), [76, 63], true),
];

#[rustfmt::skip]
static S4_ROMANS_WEAVINGMILL: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-romans/weavingmill-house.png"), [100, 123], false),
    Picture::new(include_bytes!("../pictures/s4-romans/weavingmill-shadow.png"), [94, 55], true),
    Picture::new(include_bytes!("../pictures/s4-romans/weavingmill-frame.png"), [72, 118], false),
    Picture::new(include_bytes!("../pictures/s4-romans/weavingmill-frameshadow.png"), [62, 62], true),
];

#[rustfmt::skip]
static S4_ROMANS_FERRYYARD: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-romans/ferryyard-house.png"), [125, 129], false),
    Picture::new(include_bytes!("../pictures/s4-romans/ferryyard-shadow.png"), [122, 66], true),
    Picture::new(include_bytes!("../pictures/s4-romans/ferryyard-frame.png"), [69, 123], false),
    Picture::new(include_bytes!("../pictures/s4-romans/ferryyard-frameshadow.png"), [58, 71], true),
];

#[rustfmt::skip]
static S4_ROMANS_MARKET: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-romans/market-house.png"), [125, 136], false),
    Picture::new(include_bytes!("../pictures/s4-romans/market-shadow.png"), [123, 70], true),
    Picture::new(include_bytes!("../pictures/s4-romans/market-frame.png"), [85, 130], false),
    Picture::new(include_bytes!("../pictures/s4-romans/market-frameshadow.png"), [81, 74], true),
];

#[rustfmt::skip]
static S4_ROMANS_CITADEL: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-romans/citadel-house.png"), [168, 207], false),
    Picture::new(include_bytes!("../pictures/s4-romans/citadel-shadow.png"), [156, 115], true),
    Picture::new(include_bytes!("../pictures/s4-romans/citadel-frame.png"), [159, 178], false),
    Picture::new(include_bytes!("../pictures/s4-romans/citadel-frameshadow.png"), [159, 110], true),
];

#[rustfmt::skip]
static S4_ROMANS_WINERY: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-romans/winery-house.png"), [113, 122], false),
    Picture::new(include_bytes!("../pictures/s4-romans/winery-shadow.png"), [105, 57], true),
    Picture::new(include_bytes!("../pictures/s4-romans/winery-frame.png"), [86, 117], false),
    Picture::new(include_bytes!("../pictures/s4-romans/winery-frameshadow.png"), [84, 61], true),
];

#[rustfmt::skip]
static S4_ROMANS_SHEEPFARM: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-romans/sheepfarm-house.png"), [100, 128], false),
    Picture::new(include_bytes!("../pictures/s4-romans/sheepfarm-shadow.png"), [89, 61], true),
    Picture::new(include_bytes!("../pictures/s4-romans/sheepfarm-frame.png"), [78, 123], false),
    Picture::new(include_bytes!("../pictures/s4-romans/sheepfarm-frameshadow.png"), [70, 68], true),
];

#[rustfmt::skip]
static S4_ROMANS_STONEMASON: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-romans/stonemason-house.png"), [114, 124], false),
    Picture::new(include_bytes!("../pictures/s4-romans/stonemason-shadow.png"), [99, 57], true),
    Picture::new(include_bytes!("../pictures/s4-romans/stonemason-frame.png"), [70, 118], false),
    Picture::new(include_bytes!("../pictures/s4-romans/stonemason-frameshadow.png"), [55, 63], true),
];

#[rustfmt::skip]
static S4_ROMANS_COLOSSEUM: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-romans/colosseum-house.png"), [106, 124], false),
    Picture::new(include_bytes!("../pictures/s4-romans/colosseum-shadow.png"), [91, 57], true),
    Picture::new(include_bytes!("../pictures/s4-romans/colosseum-frame.png"), [91, 102], false),
    Picture::new(include_bytes!("../pictures/s4-romans/colosseum-frameshadow.png"), [87, 61], true),
];

#[rustfmt::skip]
static S4_ROMANS_OUTPOST: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-romans/outpost-house.png"), [91, 132], false),
    Picture::new(include_bytes!("../pictures/s4-romans/outpost-shadow.png"), [66, 51], true),
    Picture::new(include_bytes!("../pictures/s4-romans/outpost-frame.png"), [67, 104], false),
    Picture::new(include_bytes!("../pictures/s4-romans/outpost-frameshadow.png"), [65, 45], true),
];

#[rustfmt::skip]
static S4_ROMANS_BARRIER: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-romans/barrier-house.png"), [98, 118], false),
    Picture::new(include_bytes!("../pictures/s4-romans/barrier-shadow.png"), [99, 53], true),
    Picture::new(include_bytes!("../pictures/s4-romans/barrier-frame.png"), [81, 108], false),
    Picture::new(include_bytes!("../pictures/s4-romans/barrier-frameshadow.png"), [77, 53], true),
];

#[rustfmt::skip]
static S4_ROMANS_SITESTONE: [Picture; 2] = [
    Picture::new(include_bytes!("../pictures/s4-romans/sitestone-house.png"), [22, 15], false),
    Picture::new(include_bytes!("../pictures/s4-romans/sitestone-shadow.png"), [18, 12], true),
];

#[rustfmt::skip]
static S4_ROMANS_SKINNER: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-romans/skinner-house.png"), [96, 107], false),
    Picture::new(include_bytes!("../pictures/s4-romans/skinner-shadow.png"), [93, 56], true),
    Picture::new(include_bytes!("../pictures/s4-romans/skinner-frame.png"), [83, 100], false),
    Picture::new(include_bytes!("../pictures/s4-romans/skinner-frameshadow.png"), [83, 51], true),
];

#[rustfmt::skip]
static S4_ROMANS_TANNERY: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-romans/tannery-house.png"), [115, 122], false),
    Picture::new(include_bytes!("../pictures/s4-romans/tannery-shadow.png"), [110, 55], true),
    Picture::new(include_bytes!("../pictures/s4-romans/tannery-frame.png"), [71, 116], false),
    Picture::new(include_bytes!("../pictures/s4-romans/tannery-frameshadow.png"), [60, 61], true),
];

#[rustfmt::skip]
static S4_ROMANS_LEATHERWORKS: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-romans/leatherworks-house.png"), [99, 127], false),
    Picture::new(include_bytes!("../pictures/s4-romans/leatherworks-shadow.png"), [94, 66], true),
    Picture::new(include_bytes!("../pictures/s4-romans/leatherworks-frame.png"), [74, 123], false),
    Picture::new(include_bytes!("../pictures/s4-romans/leatherworks-frameshadow.png"), [53, 61], true),
];

#[rustfmt::skip]
static S4_ROMANS_TENT: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-romans/tent-house.png"), [113, 89], false),
    Picture::new(include_bytes!("../pictures/s4-romans/tent-shadow.png"), [101, 48], true),
    Picture::new(include_bytes!("../pictures/s4-romans/tent-frame.png"), [113, 89], false),
    Picture::new(include_bytes!("../pictures/s4-romans/tent-frameshadow.png"), [101, 48], true),
];

#[rustfmt::skip]
static S4_ROMANS_CASTLE: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-romans/castle-house.png"), [108, 296], false),
    Picture::new(include_bytes!("../pictures/s4-romans/castle-shadow.png"), [-36, 72], true),
    Picture::new(include_bytes!("../pictures/s4-romans/castle-frame.png"), [108, 189], false),
    Picture::new(include_bytes!("../pictures/s4-romans/castle-frameshadow.png"), [-36, 71], true),
];

#[rustfmt::skip]
static S4_VIKINGS_LABORATORY: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-vikings/laboratory-house.png"), [122, 141], false),
    Picture::new(include_bytes!("../pictures/s4-vikings/laboratory-shadow.png"), [111, 39], true),
    Picture::new(include_bytes!("../pictures/s4-vikings/laboratory-frame.png"), [119, 141], false),
    Picture::new(include_bytes!("../pictures/s4-vikings/laboratory-frameshadow.png"), [98, 42], true),
];

#[rustfmt::skip]
static S4_VIKINGS_GEMSMINE: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-vikings/gemsmine-house.png"), [98, 164], false),
    Picture::new(include_bytes!("../pictures/s4-vikings/gemsmine-shadow.png"), [92, 50], true),
    Picture::new(include_bytes!("../pictures/s4-vikings/gemsmine-frame.png"), [67, 164], false),
    Picture::new(include_bytes!("../pictures/s4-vikings/gemsmine-frameshadow.png"), [53, 46], true),
];

#[rustfmt::skip]
static S4_VIKINGS_AMMOMAKER: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-vikings/ammomaker-house.png"), [97, 134], false),
    Picture::new(include_bytes!("../pictures/s4-vikings/ammomaker-shadow.png"), [92, 38], true),
    Picture::new(include_bytes!("../pictures/s4-vikings/ammomaker-frame.png"), [97, 134], false),
    Picture::new(include_bytes!("../pictures/s4-vikings/ammomaker-frameshadow.png"), [89, 46], true),
];

#[rustfmt::skip]
static S4_VIKINGS_STOREHOUSE: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-vikings/storehouse-house.png"), [106, 183], false),
    Picture::new(include_bytes!("../pictures/s4-vikings/storehouse-shadow.png"), [99, 80], true),
    Picture::new(include_bytes!("../pictures/s4-vikings/storehouse-frame.png"), [104, 183], false),
    Picture::new(include_bytes!("../pictures/s4-vikings/storehouse-frameshadow.png"), [98, 78], true),
];

#[rustfmt::skip]
static S4_VIKINGS_HEADQUARTERS: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-vikings/headquarters-house.png"), [116, 196], false),
    Picture::new(include_bytes!("../pictures/s4-vikings/headquarters-shadow.png"), [117, 61], true),
    Picture::new(include_bytes!("../pictures/s4-vikings/headquarters-frame.png"), [89, 192], false),
    Picture::new(include_bytes!("../pictures/s4-vikings/headquarters-frameshadow.png"), [78, 64], true),
];

#[rustfmt::skip]
static S4_VIKINGS_GUARDHUT: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-vikings/guardhut-house.png"), [85, 126], false),
    Picture::new(include_bytes!("../pictures/s4-vikings/guardhut-shadow.png"), [60, 33], true),
    Picture::new(include_bytes!("../pictures/s4-vikings/guardhut-frame.png"), [65, 121], false),
    Picture::new(include_bytes!("../pictures/s4-vikings/guardhut-frameshadow.png"), [62, 35], true),
];

#[rustfmt::skip]
static S4_VIKINGS_CATAPULT: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-vikings/catapult-house.png"), [94, 151], false),
    Picture::new(include_bytes!("../pictures/s4-vikings/catapult-shadow.png"), [89, 57], true),
    Picture::new(include_bytes!("../pictures/s4-vikings/catapult-frame.png"), [74, 146], false),
    Picture::new(include_bytes!("../pictures/s4-vikings/catapult-frameshadow.png"), [59, 55], true),
];

#[rustfmt::skip]
static S4_VIKINGS_REEDYARD: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-vikings/reedyard-house.png"), [100, 145], false),
    Picture::new(include_bytes!("../pictures/s4-vikings/reedyard-shadow.png"), [85, 60], true),
    Picture::new(include_bytes!("../pictures/s4-vikings/reedyard-frame.png"), [66, 145], false),
    Picture::new(include_bytes!("../pictures/s4-vikings/reedyard-frameshadow.png"), [51, 62], true),
];

#[rustfmt::skip]
static S4_VIKINGS_LIMEKILN: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-vikings/limekiln-house.png"), [111, 154], false),
    Picture::new(include_bytes!("../pictures/s4-vikings/limekiln-shadow.png"), [100, 67], true),
    Picture::new(include_bytes!("../pictures/s4-vikings/limekiln-frame.png"), [62, 154], false),
    Picture::new(include_bytes!("../pictures/s4-vikings/limekiln-frameshadow.png"), [37, 67], true),
];

#[rustfmt::skip]
static S4_VIKINGS_TAVERN: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-vikings/tavern-house.png"), [99, 146], false),
    Picture::new(include_bytes!("../pictures/s4-vikings/tavern-shadow.png"), [91, 55], true),
    Picture::new(include_bytes!("../pictures/s4-vikings/tavern-frame.png"), [68, 146], false),
    Picture::new(include_bytes!("../pictures/s4-vikings/tavern-frameshadow.png"), [54, 58], true),
];

#[rustfmt::skip]
static S4_VIKINGS_INN: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-vikings/inn-house.png"), [112, 158], false),
    Picture::new(include_bytes!("../pictures/s4-vikings/inn-shadow.png"), [102, 65], true),
    Picture::new(include_bytes!("../pictures/s4-vikings/inn-frame.png"), [86, 158], false),
    Picture::new(include_bytes!("../pictures/s4-vikings/inn-frameshadow.png"), [74, 61], true),
];

#[rustfmt::skip]
static S4_VIKINGS_BIGINN: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-vikings/biginn-house.png"), [129, 167], false),
    Picture::new(include_bytes!("../pictures/s4-vikings/biginn-shadow.png"), [127, 62], true),
    Picture::new(include_bytes!("../pictures/s4-vikings/biginn-frame.png"), [100, 167], false),
    Picture::new(include_bytes!("../pictures/s4-vikings/biginn-frameshadow.png"), [86, 68], true),
];

#[rustfmt::skip]
static S4_VIKINGS_BARRACKS: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-vikings/barracks-house.png"), [118, 155], false),
    Picture::new(include_bytes!("../pictures/s4-vikings/barracks-shadow.png"), [108, 61], true),
    Picture::new(include_bytes!("../pictures/s4-vikings/barracks-frame.png"), [87, 156], false),
    Picture::new(include_bytes!("../pictures/s4-vikings/barracks-frameshadow.png"), [74, 64], true),
];

#[rustfmt::skip]
static S4_VIKINGS_SCOUTHOUSE: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-vikings/scouthouse-house.png"), [86, 142], false),
    Picture::new(include_bytes!("../pictures/s4-vikings/scouthouse-shadow.png"), [85, 63], true),
    Picture::new(include_bytes!("../pictures/s4-vikings/scouthouse-frame.png"), [69, 142], false),
    Picture::new(include_bytes!("../pictures/s4-vikings/scouthouse-frameshadow.png"), [65, 60], true),
];

#[rustfmt::skip]
static S4_VIKINGS_DEEPMINE: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-vikings/deepmine-house.png"), [110, 111], false),
    Picture::new(include_bytes!("../pictures/s4-vikings/deepmine-shadow.png"), [100, 30], true),
    Picture::new(include_bytes!("../pictures/s4-vikings/deepmine-frame.png"), [101, 111], false),
    Picture::new(include_bytes!("../pictures/s4-vikings/deepmine-frameshadow.png"), [35, 56], true),
];

#[rustfmt::skip]
static S4_VIKINGS_ARENA: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-vikings/arena-house.png"), [78, 93], false),
    Picture::new(include_bytes!("../pictures/s4-vikings/arena-shadow.png"), [66, 41], true),
    Picture::new(include_bytes!("../pictures/s4-vikings/arena-frame.png"), [65, 68], false),
    Picture::new(include_bytes!("../pictures/s4-vikings/arena-frameshadow.png"), [65, 44], true),
];

#[rustfmt::skip]
static S4_VIKINGS_TRAININGCAMP: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-vikings/trainingcamp-house.png"), [130, 170], false),
    Picture::new(include_bytes!("../pictures/s4-vikings/trainingcamp-shadow.png"), [123, 75], true),
    Picture::new(include_bytes!("../pictures/s4-vikings/trainingcamp-frame.png"), [123, 170], false),
    Picture::new(include_bytes!("../pictures/s4-vikings/trainingcamp-frameshadow.png"), [120, 78], true),
];

#[rustfmt::skip]
static S4_VIKINGS_ARMORSMITHY: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-vikings/armorsmithy-house.png"), [100, 154], false),
    Picture::new(include_bytes!("../pictures/s4-vikings/armorsmithy-shadow.png"), [83, 62], true),
    Picture::new(include_bytes!("../pictures/s4-vikings/armorsmithy-frame.png"), [77, 154], false),
    Picture::new(include_bytes!("../pictures/s4-vikings/armorsmithy-frameshadow.png"), [73, 62], true),
];

#[rustfmt::skip]
static S4_VIKINGS_WARMILL: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-vikings/warmill-house.png"), [97, 156], false),
    Picture::new(include_bytes!("../pictures/s4-vikings/warmill-shadow.png"), [76, 61], true),
    Picture::new(include_bytes!("../pictures/s4-vikings/warmill-frame.png"), [65, 156], false),
    Picture::new(include_bytes!("../pictures/s4-vikings/warmill-frameshadow.png"), [54, 64], true),
];

#[rustfmt::skip]
static S4_VIKINGS_SECONDBREWERY: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-vikings/secondbrewery-house.png"), [104, 152], false),
    Picture::new(include_bytes!("../pictures/s4-vikings/secondbrewery-shadow.png"), [81, 59], true),
    Picture::new(include_bytes!("../pictures/s4-vikings/secondbrewery-frame.png"), [71, 152], false),
    Picture::new(include_bytes!("../pictures/s4-vikings/secondbrewery-frameshadow.png"), [57, 62], true),
];

#[rustfmt::skip]
static S4_VIKINGS_WEAVINGMILL: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-vikings/weavingmill-house.png"), [101, 153], false),
    Picture::new(include_bytes!("../pictures/s4-vikings/weavingmill-shadow.png"), [102, 60], true),
    Picture::new(include_bytes!("../pictures/s4-vikings/weavingmill-frame.png"), [73, 153], false),
    Picture::new(include_bytes!("../pictures/s4-vikings/weavingmill-frameshadow.png"), [64, 62], true),
];

#[rustfmt::skip]
static S4_VIKINGS_GAMEKEEPER: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-vikings/gamekeeper-house.png"), [77, 147], false),
    Picture::new(include_bytes!("../pictures/s4-vikings/gamekeeper-shadow.png"), [66, 69], true),
    Picture::new(include_bytes!("../pictures/s4-vikings/gamekeeper-frame.png"), [70, 147], false),
    Picture::new(include_bytes!("../pictures/s4-vikings/gamekeeper-frameshadow.png"), [69, 62], true),
];

#[rustfmt::skip]
static S4_VIKINGS_FERRYYARD: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-vikings/ferryyard-house.png"), [126, 158], false),
    Picture::new(include_bytes!("../pictures/s4-vikings/ferryyard-shadow.png"), [122, 70], true),
    Picture::new(include_bytes!("../pictures/s4-vikings/ferryyard-frame.png"), [70, 158], false),
    Picture::new(include_bytes!("../pictures/s4-vikings/ferryyard-frameshadow.png"), [56, 71], true),
];

#[rustfmt::skip]
static S4_VIKINGS_MARKET: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-vikings/market-house.png"), [120, 165], false),
    Picture::new(include_bytes!("../pictures/s4-vikings/market-shadow.png"), [103, 72], true),
    Picture::new(include_bytes!("../pictures/s4-vikings/market-frame.png"), [85, 165], false),
    Picture::new(include_bytes!("../pictures/s4-vikings/market-frameshadow.png"), [84, 75], true),
];

#[rustfmt::skip]
static S4_VIKINGS_CITADEL: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-vikings/citadel-house.png"), [172, 246], false),
    Picture::new(include_bytes!("../pictures/s4-vikings/citadel-shadow.png"), [157, 117], true),
    Picture::new(include_bytes!("../pictures/s4-vikings/citadel-frame.png"), [162, 179], false),
    Picture::new(include_bytes!("../pictures/s4-vikings/citadel-frameshadow.png"), [158, 109], true),
];

#[rustfmt::skip]
static S4_VIKINGS_VINEYARD: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-vikings/vineyard-house.png"), [122, 142], false),
    Picture::new(include_bytes!("../pictures/s4-vikings/vineyard-shadow.png"), [115, 65], true),
    Picture::new(include_bytes!("../pictures/s4-vikings/vineyard-frame.png"), [113, 142], false),
    Picture::new(include_bytes!("../pictures/s4-vikings/vineyard-frameshadow.png"), [110, 60], true),
];

#[rustfmt::skip]
static S4_VIKINGS_WINERY: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-vikings/winery-house.png"), [117, 151], false),
    Picture::new(include_bytes!("../pictures/s4-vikings/winery-shadow.png"), [114, 55], true),
    Picture::new(include_bytes!("../pictures/s4-vikings/winery-frame.png"), [105, 151], false),
    Picture::new(include_bytes!("../pictures/s4-vikings/winery-frameshadow.png"), [100, 55], true),
];

#[rustfmt::skip]
static S4_VIKINGS_OUTPOST: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-vikings/outpost-house.png"), [93, 172], false),
    Picture::new(include_bytes!("../pictures/s4-vikings/outpost-shadow.png"), [81, 53], true),
    Picture::new(include_bytes!("../pictures/s4-vikings/outpost-frame.png"), [69, 107], false),
    Picture::new(include_bytes!("../pictures/s4-vikings/outpost-frameshadow.png"), [66, 46], true),
];

#[rustfmt::skip]
static S4_VIKINGS_TAILOR: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-vikings/tailor-house.png"), [98, 148], false),
    Picture::new(include_bytes!("../pictures/s4-vikings/tailor-shadow.png"), [86, 56], true),
    Picture::new(include_bytes!("../pictures/s4-vikings/tailor-frame.png"), [65, 148], false),
    Picture::new(include_bytes!("../pictures/s4-vikings/tailor-frameshadow.png"), [50, 57], true),
];

#[rustfmt::skip]
static S4_VIKINGS_SMOKERY: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-vikings/smokery-house.png"), [103, 144], false),
    Picture::new(include_bytes!("../pictures/s4-vikings/smokery-shadow.png"), [104, 57], true),
    Picture::new(include_bytes!("../pictures/s4-vikings/smokery-frame.png"), [69, 144], false),
    Picture::new(include_bytes!("../pictures/s4-vikings/smokery-frameshadow.png"), [55, 59], true),
];

#[rustfmt::skip]
static S4_VIKINGS_FISHBREEDER: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-vikings/fishbreeder-house.png"), [103, 152], false),
    Picture::new(include_bytes!("../pictures/s4-vikings/fishbreeder-shadow.png"), [94, 65], true),
    Picture::new(include_bytes!("../pictures/s4-vikings/fishbreeder-frame.png"), [65, 152], false),
    Picture::new(include_bytes!("../pictures/s4-vikings/fishbreeder-frameshadow.png"), [50, 65], true),
];

#[rustfmt::skip]
static S4_VIKINGS_CLAYPIT: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-vikings/claypit-house.png"), [102, 152], false),
    Picture::new(include_bytes!("../pictures/s4-vikings/claypit-shadow.png"), [97, 68], true),
    Picture::new(include_bytes!("../pictures/s4-vikings/claypit-frame.png"), [65, 152], false),
    Picture::new(include_bytes!("../pictures/s4-vikings/claypit-frameshadow.png"), [51, 68], true),
];

#[rustfmt::skip]
static S4_VIKINGS_BEEKEEPER: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-vikings/beekeeper-house.png"), [100, 147], false),
    Picture::new(include_bytes!("../pictures/s4-vikings/beekeeper-shadow.png"), [101, 64], true),
    Picture::new(include_bytes!("../pictures/s4-vikings/beekeeper-frame.png"), [64, 147], false),
    Picture::new(include_bytes!("../pictures/s4-vikings/beekeeper-frameshadow.png"), [48, 61], true),
];

#[rustfmt::skip]
static S4_VIKINGS_COALBURNER: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-vikings/coalburner-house.png"), [104, 150], false),
    Picture::new(include_bytes!("../pictures/s4-vikings/coalburner-shadow.png"), [70, 69], true),
    Picture::new(include_bytes!("../pictures/s4-vikings/coalburner-frame.png"), [61, 150], false),
    Picture::new(include_bytes!("../pictures/s4-vikings/coalburner-frameshadow.png"), [49, 66], true),
];

#[rustfmt::skip]
static S4_VIKINGS_SEWINGROOM: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-vikings/sewingroom-house.png"), [98, 147], false),
    Picture::new(include_bytes!("../pictures/s4-vikings/sewingroom-shadow.png"), [83, 64], true),
    Picture::new(include_bytes!("../pictures/s4-vikings/sewingroom-frame.png"), [67, 147], false),
    Picture::new(include_bytes!("../pictures/s4-vikings/sewingroom-frameshadow.png"), [55, 64], true),
];

#[rustfmt::skip]
static S4_VIKINGS_BERRYFARM: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-vikings/berryfarm-house.png"), [103, 149], false),
    Picture::new(include_bytes!("../pictures/s4-vikings/berryfarm-shadow.png"), [96, 69], true),
    Picture::new(include_bytes!("../pictures/s4-vikings/berryfarm-frame.png"), [61, 149], false),
    Picture::new(include_bytes!("../pictures/s4-vikings/berryfarm-frameshadow.png"), [49, 66], true),
];

#[rustfmt::skip]
static S4_VIKINGS_COLLECTOR: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-vikings/collector-house.png"), [93, 139], false),
    Picture::new(include_bytes!("../pictures/s4-vikings/collector-shadow.png"), [84, 59], true),
    Picture::new(include_bytes!("../pictures/s4-vikings/collector-frame.png"), [60, 139], false),
    Picture::new(include_bytes!("../pictures/s4-vikings/collector-frameshadow.png"), [51, 56], true),
];

#[rustfmt::skip]
static S4_VIKINGS_DIKER: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-vikings/diker-house.png"), [107, 148], false),
    Picture::new(include_bytes!("../pictures/s4-vikings/diker-shadow.png"), [104, 67], true),
    Picture::new(include_bytes!("../pictures/s4-vikings/diker-frame.png"), [63, 148], false),
    Picture::new(include_bytes!("../pictures/s4-vikings/diker-frameshadow.png"), [50, 64], true),
];

#[rustfmt::skip]
static S4_VIKINGS_SECONDBAKERY: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-vikings/secondbakery-house.png"), [106, 147], false),
    Picture::new(include_bytes!("../pictures/s4-vikings/secondbakery-shadow.png"), [101, 58], true),
    Picture::new(include_bytes!("../pictures/s4-vikings/secondbakery-frame.png"), [66, 147], false),
    Picture::new(include_bytes!("../pictures/s4-vikings/secondbakery-frameshadow.png"), [52, 60], true),
];

#[rustfmt::skip]
static S4_VIKINGS_RECYCLINGCENTRE: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-vikings/recyclingcentre-house.png"), [116, 153], false),
    Picture::new(include_bytes!("../pictures/s4-vikings/recyclingcentre-shadow.png"), [109, 61], true),
    Picture::new(include_bytes!("../pictures/s4-vikings/recyclingcentre-frame.png"), [69, 153], false),
    Picture::new(include_bytes!("../pictures/s4-vikings/recyclingcentre-frameshadow.png"), [56, 61], true),
];

#[rustfmt::skip]
static S4_VIKINGS_HIGHTOWER: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-vikings/hightower-house.png"), [82, 205], false),
    Picture::new(include_bytes!("../pictures/s4-vikings/hightower-shadow.png"), [83, 41], true),
    Picture::new(include_bytes!("../pictures/s4-vikings/hightower-frame.png"), [50, 130], false),
    Picture::new(include_bytes!("../pictures/s4-vikings/hightower-frameshadow.png"), [47, 33], true),
];

#[rustfmt::skip]
static S4_VIKINGS_SENTRY: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-vikings/sentry-house.png"), [63, 124], false),
    Picture::new(include_bytes!("../pictures/s4-vikings/sentry-shadow.png"), [48, 31], true),
    Picture::new(include_bytes!("../pictures/s4-vikings/sentry-frame.png"), [33, 81], false),
    Picture::new(include_bytes!("../pictures/s4-vikings/sentry-frameshadow.png"), [28, 23], true),
];

#[rustfmt::skip]
static S4_VIKINGS_SKINNER: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-vikings/skinner-house.png"), [97, 131], false),
    Picture::new(include_bytes!("../pictures/s4-vikings/skinner-shadow.png"), [90, 56], true),
    Picture::new(include_bytes!("../pictures/s4-vikings/skinner-frame.png"), [60, 131], false),
    Picture::new(include_bytes!("../pictures/s4-vikings/skinner-frameshadow.png"), [39, 56], true),
];

#[rustfmt::skip]
static S4_VIKINGS_TANNERY: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-vikings/tannery-house.png"), [109, 153], false),
    Picture::new(include_bytes!("../pictures/s4-vikings/tannery-shadow.png"), [103, 57], true),
    Picture::new(include_bytes!("../pictures/s4-vikings/tannery-frame.png"), [102, 153], false),
    Picture::new(include_bytes!("../pictures/s4-vikings/tannery-frameshadow.png"), [99, 60], true),
];

#[rustfmt::skip]
static S4_VIKINGS_LEATHERWORKS: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-vikings/leatherworks-house.png"), [97, 152], false),
    Picture::new(include_bytes!("../pictures/s4-vikings/leatherworks-shadow.png"), [90, 53], true),
    Picture::new(include_bytes!("../pictures/s4-vikings/leatherworks-frame.png"), [69, 152], false),
    Picture::new(include_bytes!("../pictures/s4-vikings/leatherworks-frameshadow.png"), [50, 55], true),
];

#[rustfmt::skip]
static S4_VIKINGS_TENT: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-vikings/tent-house.png"), [116, 115], false),
    Picture::new(include_bytes!("../pictures/s4-vikings/tent-shadow.png"), [88, 48], true),
    Picture::new(include_bytes!("../pictures/s4-vikings/tent-frame.png"), [116, 115], false),
    Picture::new(include_bytes!("../pictures/s4-vikings/tent-frameshadow.png"), [88, 48], true),
];

#[rustfmt::skip]
static S4_MAYANS_CHARBURNER: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-mayans/charburner-house.png"), [97, 102], false),
    Picture::new(include_bytes!("../pictures/s4-mayans/charburner-shadow.png"), [95, 47], true),
    Picture::new(include_bytes!("../pictures/s4-mayans/charburner-frame.png"), [97, 86], false),
    Picture::new(include_bytes!("../pictures/s4-mayans/charburner-frameshadow.png"), [95, 46], true),
];

#[rustfmt::skip]
static S4_MAYANS_LABORATORY: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-mayans/laboratory-house.png"), [87, 116], false),
    Picture::new(include_bytes!("../pictures/s4-mayans/laboratory-shadow.png"), [88, 39], true),
    Picture::new(include_bytes!("../pictures/s4-mayans/laboratory-frame.png"), [59, 112], false),
    Picture::new(include_bytes!("../pictures/s4-mayans/laboratory-frameshadow.png"), [54, 44], true),
];

#[rustfmt::skip]
static S4_MAYANS_GEMSMINE: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-mayans/gemsmine-house.png"), [94, 112], false),
    Picture::new(include_bytes!("../pictures/s4-mayans/gemsmine-shadow.png"), [88, 41], true),
    Picture::new(include_bytes!("../pictures/s4-mayans/gemsmine-frame.png"), [62, 101], false),
    Picture::new(include_bytes!("../pictures/s4-mayans/gemsmine-frameshadow.png"), [62, 50], true),
];

#[rustfmt::skip]
static S4_MAYANS_DRINKFARM: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-mayans/drinkfarm-house.png"), [103, 124], false),
    Picture::new(include_bytes!("../pictures/s4-mayans/drinkfarm-shadow.png"), [101, 62], true),
    Picture::new(include_bytes!("../pictures/s4-mayans/drinkfarm-frame.png"), [49, 117], false),
    Picture::new(include_bytes!("../pictures/s4-mayans/drinkfarm-frameshadow.png"), [48, 59], true),
];

#[rustfmt::skip]
static S4_MAYANS_STOREHOUSE: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-mayans/storehouse-house.png"), [102, 183], false),
    Picture::new(include_bytes!("../pictures/s4-mayans/storehouse-shadow.png"), [96, 101], true),
    Picture::new(include_bytes!("../pictures/s4-mayans/storehouse-frame.png"), [98, 174], false),
    Picture::new(include_bytes!("../pictures/s4-mayans/storehouse-frameshadow.png"), [96, 99], true),
];

#[rustfmt::skip]
static S4_MAYANS_HEADQUARTERS: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-mayans/headquarters-house.png"), [137, 174], false),
    Picture::new(include_bytes!("../pictures/s4-mayans/headquarters-shadow.png"), [131, 70], true),
    Picture::new(include_bytes!("../pictures/s4-mayans/headquarters-frame.png"), [126, 145], false),
    Picture::new(include_bytes!("../pictures/s4-mayans/headquarters-frameshadow.png"), [124, 67], true),
];

#[rustfmt::skip]
static S4_MAYANS_GUARDHUT: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-mayans/guardhut-house.png"), [83, 103], false),
    Picture::new(include_bytes!("../pictures/s4-mayans/guardhut-shadow.png"), [80, 37], true),
    Picture::new(include_bytes!("../pictures/s4-mayans/guardhut-frame.png"), [51, 86], false),
    Picture::new(include_bytes!("../pictures/s4-mayans/guardhut-frameshadow.png"), [47, 30], true),
];

#[rustfmt::skip]
static S4_MAYANS_CATAPULT: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-mayans/catapult-house.png"), [102, 103], false),
    Picture::new(include_bytes!("../pictures/s4-mayans/catapult-shadow.png"), [98, 49], true),
    Picture::new(include_bytes!("../pictures/s4-mayans/catapult-frame.png"), [89, 96], false),
    Picture::new(include_bytes!("../pictures/s4-mayans/catapult-frameshadow.png"), [86, 46], true),
];

#[rustfmt::skip]
static S4_MAYANS_BARRACKS: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-mayans/barracks-house.png"), [118, 130], false),
    Picture::new(include_bytes!("../pictures/s4-mayans/barracks-shadow.png"), [118, 60], true),
    Picture::new(include_bytes!("../pictures/s4-mayans/barracks-frame.png"), [72, 124], false),
    Picture::new(include_bytes!("../pictures/s4-mayans/barracks-frameshadow.png"), [68, 61], true),
];

#[rustfmt::skip]
static S4_MAYANS_SCOUTHOUSE: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-mayans/scouthouse-house.png"), [86, 93], false),
    Picture::new(include_bytes!("../pictures/s4-mayans/scouthouse-shadow.png"), [85, 61], true),
    Picture::new(include_bytes!("../pictures/s4-mayans/scouthouse-frame.png"), [68, 89], false),
    Picture::new(include_bytes!("../pictures/s4-mayans/scouthouse-frameshadow.png"), [62, 55], true),
];

#[rustfmt::skip]
static S4_MAYANS_ARENA: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-mayans/arena-house.png"), [77, 83], false),
    Picture::new(include_bytes!("../pictures/s4-mayans/arena-shadow.png"), [68, 39], true),
    Picture::new(include_bytes!("../pictures/s4-mayans/arena-frame.png"), [65, 63], false),
    Picture::new(include_bytes!("../pictures/s4-mayans/arena-frameshadow.png"), [61, 44], true),
];

#[rustfmt::skip]
static S4_MAYANS_TRAININGCAMP: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-mayans/trainingcamp-house.png"), [130, 144], false),
    Picture::new(include_bytes!("../pictures/s4-mayans/trainingcamp-shadow.png"), [123, 74], true),
    Picture::new(include_bytes!("../pictures/s4-mayans/trainingcamp-frame.png"), [123, 138], false),
    Picture::new(include_bytes!("../pictures/s4-mayans/trainingcamp-frameshadow.png"), [119, 74], true),
];

#[rustfmt::skip]
static S4_MAYANS_SECONDBREWERY: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-mayans/secondbrewery-house.png"), [105, 118], false),
    Picture::new(include_bytes!("../pictures/s4-mayans/secondbrewery-shadow.png"), [105, 58], true),
    Picture::new(include_bytes!("../pictures/s4-mayans/secondbrewery-frame.png"), [55, 96], false),
    Picture::new(include_bytes!("../pictures/s4-mayans/secondbrewery-frameshadow.png"), [52, 58], true),
];

#[rustfmt::skip]
static S4_MAYANS_WEAVINGMILL: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-mayans/weavingmill-house.png"), [98, 104], false),
    Picture::new(include_bytes!("../pictures/s4-mayans/weavingmill-shadow.png"), [89, 60], true),
    Picture::new(include_bytes!("../pictures/s4-mayans/weavingmill-frame.png"), [68, 98], false),
    Picture::new(include_bytes!("../pictures/s4-mayans/weavingmill-frameshadow.png"), [62, 60], true),
];

#[rustfmt::skip]
static S4_MAYANS_GAMEKEEPER: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-mayans/gamekeeper-house.png"), [77, 99], false),
    Picture::new(include_bytes!("../pictures/s4-mayans/gamekeeper-shadow.png"), [71, 63], true),
    Picture::new(include_bytes!("../pictures/s4-mayans/gamekeeper-frame.png"), [70, 94], false),
    Picture::new(include_bytes!("../pictures/s4-mayans/gamekeeper-frameshadow.png"), [66, 58], true),
];

#[rustfmt::skip]
static S4_MAYANS_FERRYYARD: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-mayans/ferryyard-house.png"), [125, 109], false),
    Picture::new(include_bytes!("../pictures/s4-mayans/ferryyard-shadow.png"), [109, 73], true),
    Picture::new(include_bytes!("../pictures/s4-mayans/ferryyard-frame.png"), [54, 104], false),
    Picture::new(include_bytes!("../pictures/s4-mayans/ferryyard-frameshadow.png"), [53, 67], true),
];

#[rustfmt::skip]
static S4_MAYANS_MARKET: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-mayans/market-house.png"), [128, 139], false),
    Picture::new(include_bytes!("../pictures/s4-mayans/market-shadow.png"), [128, 70], true),
    Picture::new(include_bytes!("../pictures/s4-mayans/market-frame.png"), [85, 132], false),
    Picture::new(include_bytes!("../pictures/s4-mayans/market-frameshadow.png"), [82, 71], true),
];

#[rustfmt::skip]
static S4_MAYANS_CITADEL: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-mayans/citadel-house.png"), [171, 203], false),
    Picture::new(include_bytes!("../pictures/s4-mayans/citadel-shadow.png"), [154, 119], true),
    Picture::new(include_bytes!("../pictures/s4-mayans/citadel-frame.png"), [159, 178], false),
    Picture::new(include_bytes!("../pictures/s4-mayans/citadel-frameshadow.png"), [153, 109], true),
];

#[rustfmt::skip]
static S4_MAYANS_VINEYARD: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-mayans/vineyard-house.png"), [117, 117], false),
    Picture::new(include_bytes!("../pictures/s4-mayans/vineyard-shadow.png"), [114, 66], true),
    Picture::new(include_bytes!("../pictures/s4-mayans/vineyard-frame.png"), [109, 111], false),
    Picture::new(include_bytes!("../pictures/s4-mayans/vineyard-frameshadow.png"), [105, 56], true),
];

#[rustfmt::skip]
static S4_MAYANS_WINERY: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-mayans/winery-house.png"), [108, 124], false),
    Picture::new(include_bytes!("../pictures/s4-mayans/winery-shadow.png"), [101, 59], true),
    Picture::new(include_bytes!("../pictures/s4-mayans/winery-frame.png"), [82, 98], false),
    Picture::new(include_bytes!("../pictures/s4-mayans/winery-frameshadow.png"), [76, 58], true),
];

#[rustfmt::skip]
static S4_MAYANS_GARDENINGCENTRE: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-mayans/gardeningcentre-house.png"), [108, 123], false),
    Picture::new(include_bytes!("../pictures/s4-mayans/gardeningcentre-shadow.png"), [107, 59], true),
    Picture::new(include_bytes!("../pictures/s4-mayans/gardeningcentre-frame.png"), [51, 117], false),
    Picture::new(include_bytes!("../pictures/s4-mayans/gardeningcentre-frameshadow.png"), [47, 59], true),
];

#[rustfmt::skip]
static S4_MAYANS_TAILOR: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-mayans/tailor-house.png"), [97, 121], false),
    Picture::new(include_bytes!("../pictures/s4-mayans/tailor-shadow.png"), [87, 54], true),
    Picture::new(include_bytes!("../pictures/s4-mayans/tailor-frame.png"), [49, 115], false),
    Picture::new(include_bytes!("../pictures/s4-mayans/tailor-frameshadow.png"), [40, 54], true),
];

#[rustfmt::skip]
static S4_MAYANS_SECONDCROP: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-mayans/secondcrop-house.png"), [119, 106], false),
    Picture::new(include_bytes!("../pictures/s4-mayans/secondcrop-shadow.png"), [111, 69], true),
    Picture::new(include_bytes!("../pictures/s4-mayans/secondcrop-frame.png"), [59, 103], false),
    Picture::new(include_bytes!("../pictures/s4-mayans/secondcrop-frameshadow.png"), [56, 64], true),
];

#[rustfmt::skip]
static S4_MAYANS_SMOKERY: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-mayans/smokery-house.png"), [104, 108], false),
    Picture::new(include_bytes!("../pictures/s4-mayans/smokery-shadow.png"), [95, 55], true),
    Picture::new(include_bytes!("../pictures/s4-mayans/smokery-frame.png"), [53, 88], false),
    Picture::new(include_bytes!("../pictures/s4-mayans/smokery-frameshadow.png"), [52, 54], true),
];

#[rustfmt::skip]
static S4_MAYANS_LIANACUTTER: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-mayans/lianacutter-house.png"), [87, 93], false),
    Picture::new(include_bytes!("../pictures/s4-mayans/lianacutter-shadow.png"), [80, 61], true),
    Picture::new(include_bytes!("../pictures/s4-mayans/lianacutter-frame.png"), [44, 88], false),
    Picture::new(include_bytes!("../pictures/s4-mayans/lianacutter-frameshadow.png"), [36, 55], true),
];

#[rustfmt::skip]
static S4_MAYANS_RARETREES: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-mayans/raretrees-house.png"), [101, 98], false),
    Picture::new(include_bytes!("../pictures/s4-mayans/raretrees-shadow.png"), [102, 66], true),
    Picture::new(include_bytes!("../pictures/s4-mayans/raretrees-frame.png"), [44, 94], false),
    Picture::new(include_bytes!("../pictures/s4-mayans/raretrees-frameshadow.png"), [42, 60], true),
];

#[rustfmt::skip]
static S4_MAYANS_RARETREECUTTER: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-mayans/raretreecutter-house.png"), [103, 95], false),
    Picture::new(include_bytes!("../pictures/s4-mayans/raretreecutter-shadow.png"), [91, 60], true),
    Picture::new(include_bytes!("../pictures/s4-mayans/raretreecutter-frame.png"), [46, 90], false),
    Picture::new(include_bytes!("../pictures/s4-mayans/raretreecutter-frameshadow.png"), [45, 55], true),
];

#[rustfmt::skip]
static S4_MAYANS_HIGHTOWER: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-mayans/hightower-house.png"), [82, 154], false),
    Picture::new(include_bytes!("../pictures/s4-mayans/hightower-shadow.png"), [81, 40], true),
    Picture::new(include_bytes!("../pictures/s4-mayans/hightower-frame.png"), [48, 129], false),
    Picture::new(include_bytes!("../pictures/s4-mayans/hightower-frameshadow.png"), [44, 33], true),
];

#[rustfmt::skip]
static S4_MAYANS_SENTRY: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-mayans/sentry-house.png"), [61, 87], false),
    Picture::new(include_bytes!("../pictures/s4-mayans/sentry-shadow.png"), [46, 31], true),
    Picture::new(include_bytes!("../pictures/s4-mayans/sentry-frame.png"), [32, 83], false),
    Picture::new(include_bytes!("../pictures/s4-mayans/sentry-frameshadow.png"), [32, 23], true),
];

#[rustfmt::skip]
static S4_MAYANS_COOK: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-mayans/cook-house.png"), [103, 98], false),
    Picture::new(include_bytes!("../pictures/s4-mayans/cook-shadow.png"), [102, 62], true),
    Picture::new(include_bytes!("../pictures/s4-mayans/cook-frame.png"), [77, 91], false),
    Picture::new(include_bytes!("../pictures/s4-mayans/cook-frameshadow.png"), [73, 55], true),
];

#[rustfmt::skip]
static S4_MAYANS_GOLDSMELTER: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-mayans/goldsmelter-house.png"), [103, 127], false),
    Picture::new(include_bytes!("../pictures/s4-mayans/goldsmelter-shadow.png"), [95, 61], true),
    Picture::new(include_bytes!("../pictures/s4-mayans/goldsmelter-frame.png"), [51, 120], false),
    Picture::new(include_bytes!("../pictures/s4-mayans/goldsmelter-frameshadow.png"), [42, 60], true),
];

#[rustfmt::skip]
static S4_MAYANS_STONEWORKSHOP: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-mayans/stoneworkshop-house.png"), [105, 96], false),
    Picture::new(include_bytes!("../pictures/s4-mayans/stoneworkshop-shadow.png"), [101, 56], true),
    Picture::new(include_bytes!("../pictures/s4-mayans/stoneworkshop-frame.png"), [66, 89], false),
    Picture::new(include_bytes!("../pictures/s4-mayans/stoneworkshop-frameshadow.png"), [63, 55], true),
];

#[rustfmt::skip]
static S4_MAYANS_SKINNER: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-mayans/skinner-house.png"), [79, 100], false),
    Picture::new(include_bytes!("../pictures/s4-mayans/skinner-shadow.png"), [74, 51], true),
    Picture::new(include_bytes!("../pictures/s4-mayans/skinner-frame.png"), [71, 89], false),
    Picture::new(include_bytes!("../pictures/s4-mayans/skinner-frameshadow.png"), [65, 48], true),
];

#[rustfmt::skip]
static S4_MAYANS_TANNERY: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-mayans/tannery-house.png"), [105, 106], false),
    Picture::new(include_bytes!("../pictures/s4-mayans/tannery-shadow.png"), [99, 60], true),
    Picture::new(include_bytes!("../pictures/s4-mayans/tannery-frame.png"), [91, 99], false),
    Picture::new(include_bytes!("../pictures/s4-mayans/tannery-frameshadow.png"), [87, 58], true),
];

#[rustfmt::skip]
static S4_MAYANS_LEATHERWORKS: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-mayans/leatherworks-house.png"), [95, 108], false),
    Picture::new(include_bytes!("../pictures/s4-mayans/leatherworks-shadow.png"), [91, 52], true),
    Picture::new(include_bytes!("../pictures/s4-mayans/leatherworks-frame.png"), [89, 100], false),
    Picture::new(include_bytes!("../pictures/s4-mayans/leatherworks-frameshadow.png"), [82, 50], true),
];

#[rustfmt::skip]
static S4_MAYANS_TENT: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-mayans/tent-house.png"), [113, 87], false),
    Picture::new(include_bytes!("../pictures/s4-mayans/tent-shadow.png"), [106, 49], true),
    Picture::new(include_bytes!("../pictures/s4-mayans/tent-frame.png"), [113, 76], false),
    Picture::new(include_bytes!("../pictures/s4-mayans/tent-frameshadow.png"), [106, 42], true),
];

#[rustfmt::skip]
static S4_TROJANS_CHARBURNER: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-trojans/charburner-house.png"), [59, 94], false),
    Picture::new(include_bytes!("../pictures/s4-trojans/charburner-shadow.png"), [53, 42], true),
    Picture::new(include_bytes!("../pictures/s4-trojans/charburner-frame.png"), [56, 93], false),
    Picture::new(include_bytes!("../pictures/s4-trojans/charburner-frameshadow.png"), [52, 41], true),
];

#[rustfmt::skip]
static S4_TROJANS_LABORATORY: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-trojans/laboratory-house.png"), [93, 115], false),
    Picture::new(include_bytes!("../pictures/s4-trojans/laboratory-shadow.png"), [89, 32], true),
    Picture::new(include_bytes!("../pictures/s4-trojans/laboratory-frame.png"), [82, 91], false),
    Picture::new(include_bytes!("../pictures/s4-trojans/laboratory-frameshadow.png"), [75, 37], true),
];

#[rustfmt::skip]
static S4_TROJANS_GEMSMINE: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-trojans/gemsmine-house.png"), [101, 160], false),
    Picture::new(include_bytes!("../pictures/s4-trojans/gemsmine-shadow.png"), [101, 71], true),
    Picture::new(include_bytes!("../pictures/s4-trojans/gemsmine-frame.png"), [59, 156], false),
    Picture::new(include_bytes!("../pictures/s4-trojans/gemsmine-frameshadow.png"), [56, 69], true),
];

#[rustfmt::skip]
static S4_TROJANS_STOREHOUSE: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-trojans/storehouse-house.png"), [103, 189], false),
    Picture::new(include_bytes!("../pictures/s4-trojans/storehouse-shadow.png"), [94, 100], true),
    Picture::new(include_bytes!("../pictures/s4-trojans/storehouse-frame.png"), [98, 180], false),
    Picture::new(include_bytes!("../pictures/s4-trojans/storehouse-frameshadow.png"), [88, 99], true),
];

#[rustfmt::skip]
static S4_TROJANS_HEADQUARTERS: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-trojans/headquarters-house.png"), [122, 178], false),
    Picture::new(include_bytes!("../pictures/s4-trojans/headquarters-shadow.png"), [118, 75], true),
    Picture::new(include_bytes!("../pictures/s4-trojans/headquarters-frame.png"), [124, 162], false),
    Picture::new(include_bytes!("../pictures/s4-trojans/headquarters-frameshadow.png"), [119, 74], true),
];

#[rustfmt::skip]
static S4_TROJANS_GUARDHUT: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-trojans/guardhut-house.png"), [82, 108], false),
    Picture::new(include_bytes!("../pictures/s4-trojans/guardhut-shadow.png"), [73, 32], true),
    Picture::new(include_bytes!("../pictures/s4-trojans/guardhut-frame.png"), [54, 68], false),
    Picture::new(include_bytes!("../pictures/s4-trojans/guardhut-frameshadow.png"), [42, 25], true),
];

#[rustfmt::skip]
static S4_TROJANS_CATAPULT: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-trojans/catapult-house.png"), [92, 123], false),
    Picture::new(include_bytes!("../pictures/s4-trojans/catapult-shadow.png"), [88, 49], true),
    Picture::new(include_bytes!("../pictures/s4-trojans/catapult-frame.png"), [73, 106], false),
    Picture::new(include_bytes!("../pictures/s4-trojans/catapult-frameshadow.png"), [58, 40], true),
];

#[rustfmt::skip]
static S4_TROJANS_BARRACKS: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-trojans/barracks-house.png"), [118, 125], false),
    Picture::new(include_bytes!("../pictures/s4-trojans/barracks-shadow.png"), [118, 59], true),
    Picture::new(include_bytes!("../pictures/s4-trojans/barracks-frame.png"), [86, 123], false),
    Picture::new(include_bytes!("../pictures/s4-trojans/barracks-frameshadow.png"), [72, 65], true),
];

#[rustfmt::skip]
static S4_TROJANS_SCOUTHOUSE: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-trojans/scouthouse-house.png"), [97, 111], false),
    Picture::new(include_bytes!("../pictures/s4-trojans/scouthouse-shadow.png"), [97, 61], true),
    Picture::new(include_bytes!("../pictures/s4-trojans/scouthouse-frame.png"), [68, 107], false),
    Picture::new(include_bytes!("../pictures/s4-trojans/scouthouse-frameshadow.png"), [62, 58], true),
];

#[rustfmt::skip]
static S4_TROJANS_ARENA: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-trojans/arena-house.png"), [76, 83], false),
    Picture::new(include_bytes!("../pictures/s4-trojans/arena-shadow.png"), [77, 39], true),
    Picture::new(include_bytes!("../pictures/s4-trojans/arena-frame.png"), [65, 63], false),
    Picture::new(include_bytes!("../pictures/s4-trojans/arena-frameshadow.png"), [61, 44], true),
];

#[rustfmt::skip]
static S4_TROJANS_TRAININGCAMP: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-trojans/trainingcamp-house.png"), [130, 137], false),
    Picture::new(include_bytes!("../pictures/s4-trojans/trainingcamp-shadow.png"), [119, 73], true),
    Picture::new(include_bytes!("../pictures/s4-trojans/trainingcamp-frame.png"), [123, 136], false),
    Picture::new(include_bytes!("../pictures/s4-trojans/trainingcamp-frameshadow.png"), [119, 78], true),
];

#[rustfmt::skip]
static S4_TROJANS_ARMORSMITHY: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-trojans/armorsmithy-house.png"), [100, 122], false),
    Picture::new(include_bytes!("../pictures/s4-trojans/armorsmithy-shadow.png"), [101, 56], true),
    Picture::new(include_bytes!("../pictures/s4-trojans/armorsmithy-frame.png"), [78, 120], false),
    Picture::new(include_bytes!("../pictures/s4-trojans/armorsmithy-frameshadow.png"), [75, 62], true),
];

#[rustfmt::skip]
static S4_TROJANS_WEAVINGMILL: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-trojans/weavingmill-house.png"), [100, 123], false),
    Picture::new(include_bytes!("../pictures/s4-trojans/weavingmill-shadow.png"), [101, 59], true),
    Picture::new(include_bytes!("../pictures/s4-trojans/weavingmill-frame.png"), [73, 118], false),
    Picture::new(include_bytes!("../pictures/s4-trojans/weavingmill-frameshadow.png"), [62, 62], true),
];

#[rustfmt::skip]
static S4_TROJANS_FERRYYARD: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-trojans/ferryyard-house.png"), [126, 126], false),
    Picture::new(include_bytes!("../pictures/s4-trojans/ferryyard-shadow.png"), [123, 65], true),
    Picture::new(include_bytes!("../pictures/s4-trojans/ferryyard-frame.png"), [70, 124], false),
    Picture::new(include_bytes!("../pictures/s4-trojans/ferryyard-frameshadow.png"), [57, 71], true),
];

#[rustfmt::skip]
static S4_TROJANS_MARKET: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-trojans/market-house.png"), [127, 132], false),
    Picture::new(include_bytes!("../pictures/s4-trojans/market-shadow.png"), [127, 68], true),
    Picture::new(include_bytes!("../pictures/s4-trojans/market-frame.png"), [84, 131], false),
    Picture::new(include_bytes!("../pictures/s4-trojans/market-frameshadow.png"), [82, 74], true),
];

#[rustfmt::skip]
static S4_TROJANS_VINEYARD: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-trojans/vineyard-house.png"), [123, 108], false),
    Picture::new(include_bytes!("../pictures/s4-trojans/vineyard-shadow.png"), [119, 50], true),
    Picture::new(include_bytes!("../pictures/s4-trojans/vineyard-frame.png"), [118, 106], false),
    Picture::new(include_bytes!("../pictures/s4-trojans/vineyard-frameshadow.png"), [114, 57], true),
];

#[rustfmt::skip]
static S4_TROJANS_WINERY: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-trojans/winery-house.png"), [120, 115], false),
    Picture::new(include_bytes!("../pictures/s4-trojans/winery-shadow.png"), [113, 55], true),
    Picture::new(include_bytes!("../pictures/s4-trojans/winery-frame.png"), [68, 113], false),
    Picture::new(include_bytes!("../pictures/s4-trojans/winery-frameshadow.png"), [53, 60], true),
];

#[rustfmt::skip]
static S4_TROJANS_OUTPOST: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-trojans/outpost-house.png"), [95, 132], false),
    Picture::new(include_bytes!("../pictures/s4-trojans/outpost-shadow.png"), [95, 51], true),
    Picture::new(include_bytes!("../pictures/s4-trojans/outpost-frame.png"), [67, 104], false),
    Picture::new(include_bytes!("../pictures/s4-trojans/outpost-frameshadow.png"), [61, 45], true),
];

#[rustfmt::skip]
static S4_TROJANS_SECONDCROP: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-trojans/secondcrop-house.png"), [116, 127], false),
    Picture::new(include_bytes!("../pictures/s4-trojans/secondcrop-shadow.png"), [116, 69], true),
    Picture::new(include_bytes!("../pictures/s4-trojans/secondcrop-frame.png"), [75, 122], false),
    Picture::new(include_bytes!("../pictures/s4-trojans/secondcrop-frameshadow.png"), [63, 68], true),
];

#[rustfmt::skip]
static S4_TROJANS_SMOKERY: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-trojans/smokery-house.png"), [104, 112], false),
    Picture::new(include_bytes!("../pictures/s4-trojans/smokery-shadow.png"), [93, 54], true),
    Picture::new(include_bytes!("../pictures/s4-trojans/smokery-frame.png"), [69, 109], false),
    Picture::new(include_bytes!("../pictures/s4-trojans/smokery-frameshadow.png"), [55, 58], true),
];

#[rustfmt::skip]
static S4_TROJANS_FISHBREEDER: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-trojans/fishbreeder-house.png"), [126, 120], false),
    Picture::new(include_bytes!("../pictures/s4-trojans/fishbreeder-shadow.png"), [126, 62], true),
    Picture::new(include_bytes!("../pictures/s4-trojans/fishbreeder-frame.png"), [64, 118], false),
    Picture::new(include_bytes!("../pictures/s4-trojans/fishbreeder-frameshadow.png"), [52, 66], true),
];

#[rustfmt::skip]
static S4_TROJANS_SPIDERFARM: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-trojans/spiderfarm-house.png"), [101, 119], false),
    Picture::new(include_bytes!("../pictures/s4-trojans/spiderfarm-shadow.png"), [92, 62], true),
    Picture::new(include_bytes!("../pictures/s4-trojans/spiderfarm-frame.png"), [66, 115], false),
    Picture::new(include_bytes!("../pictures/s4-trojans/spiderfarm-frameshadow.png"), [50, 62], true),
];

#[rustfmt::skip]
static S4_TROJANS_GOLDSPINNER: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-trojans/goldspinner-house.png"), [101, 119], false),
    Picture::new(include_bytes!("../pictures/s4-trojans/goldspinner-shadow.png"), [100, 56], true),
    Picture::new(include_bytes!("../pictures/s4-trojans/goldspinner-frame.png"), [66, 117], false),
    Picture::new(include_bytes!("../pictures/s4-trojans/goldspinner-frameshadow.png"), [50, 62], true),
];

#[rustfmt::skip]
static S4_TROJANS_HIGHTOWER: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-trojans/hightower-house.png"), [82, 159], false),
    Picture::new(include_bytes!("../pictures/s4-trojans/hightower-shadow.png"), [82, 39], true),
    Picture::new(include_bytes!("../pictures/s4-trojans/hightower-frame.png"), [48, 129], false),
    Picture::new(include_bytes!("../pictures/s4-trojans/hightower-frameshadow.png"), [47, 33], true),
];

#[rustfmt::skip]
static S4_TROJANS_SKINNER: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-trojans/skinner-house.png"), [101, 124], false),
    Picture::new(include_bytes!("../pictures/s4-trojans/skinner-shadow.png"), [99, 53], true),
    Picture::new(include_bytes!("../pictures/s4-trojans/skinner-frame.png"), [83, 97], false),
    Picture::new(include_bytes!("../pictures/s4-trojans/skinner-frameshadow.png"), [83, 51], true),
];

#[rustfmt::skip]
static S4_TROJANS_TANNERY: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-trojans/tannery-house.png"), [112, 121], false),
    Picture::new(include_bytes!("../pictures/s4-trojans/tannery-shadow.png"), [106, 66], true),
    Picture::new(include_bytes!("../pictures/s4-trojans/tannery-frame.png"), [98, 116], false),
    Picture::new(include_bytes!("../pictures/s4-trojans/tannery-frameshadow.png"), [91, 62], true),
];

#[rustfmt::skip]
static S4_TROJANS_LEATHERWORKS: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-trojans/leatherworks-house.png"), [97, 114], false),
    Picture::new(include_bytes!("../pictures/s4-trojans/leatherworks-shadow.png"), [92, 56], true),
    Picture::new(include_bytes!("../pictures/s4-trojans/leatherworks-frame.png"), [67, 112], false),
    Picture::new(include_bytes!("../pictures/s4-trojans/leatherworks-frameshadow.png"), [51, 59], true),
];

#[rustfmt::skip]
static S4_TROJANS_TENT: [Picture; 4] = [
    Picture::new(include_bytes!("../pictures/s4-trojans/tent-house.png"), [118, 102], false),
    Picture::new(include_bytes!("../pictures/s4-trojans/tent-shadow.png"), [108, 47], true),
    Picture::new(include_bytes!("../pictures/s4-trojans/tent-frame.png"), [118, 74], false),
    Picture::new(include_bytes!("../pictures/s4-trojans/tent-frameshadow.png"), [108, 47], true),
];

pub static ALL: [Art; 348] = [
    Art {
        kind: Kind::Charburner,
        manner: Manner::S2Romans,
        pictures: &S2_ROMANS_CHARBURNER,
        snow: true,
        door_y: 13,
        smoke: Some((2, [-20, -16])),
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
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
        stand: None,
        tips: &[],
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
        stand: None,
        tips: &[],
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
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Tavern,
        manner: Manner::S2Romans,
        pictures: &S2_ROMANS_TAVERN,
        snow: true,
        door_y: 13,
        smoke: Some((1, [28, -46])),
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Inn,
        manner: Manner::S2Romans,
        pictures: &S2_ROMANS_INN,
        snow: true,
        door_y: 13,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Barracks,
        manner: Manner::S2Romans,
        pictures: &S2_ROMANS_BARRACKS,
        snow: true,
        door_y: 13,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::ScoutHouse,
        manner: Manner::S2Romans,
        pictures: &S2_ROMANS_SCOUTHOUSE,
        snow: true,
        door_y: 13,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::DeepMine,
        manner: Manner::S2Romans,
        pictures: &S2_ROMANS_DEEPMINE,
        snow: true,
        door_y: 13,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Arena,
        manner: Manner::S2Romans,
        pictures: &S2_ROMANS_ARENA,
        snow: true,
        door_y: 13,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::TrainingCamp,
        manner: Manner::S2Romans,
        pictures: &S2_ROMANS_TRAININGCAMP,
        snow: true,
        door_y: 13,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::ArmorSmithy,
        manner: Manner::S2Romans,
        pictures: &S2_ROMANS_ARMORSMITHY,
        snow: true,
        door_y: 13,
        smoke: Some((2, [-30, -36])),
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::WeavingMill,
        manner: Manner::S2Romans,
        pictures: &S2_ROMANS_WEAVINGMILL,
        snow: true,
        door_y: 13,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::FerryYard,
        manner: Manner::S2Romans,
        pictures: &S2_ROMANS_FERRYYARD,
        snow: true,
        door_y: 13,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Market,
        manner: Manner::S2Romans,
        pictures: &S2_ROMANS_MARKET,
        snow: true,
        door_y: 13,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Citadel,
        manner: Manner::S2Romans,
        pictures: &S2_ROMANS_CITADEL,
        snow: true,
        door_y: 13,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Vineyard,
        manner: Manner::S2Romans,
        pictures: &S2_ROMANS_VINEYARD,
        snow: true,
        door_y: 13,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Winery,
        manner: Manner::S2Romans,
        pictures: &S2_ROMANS_WINERY,
        snow: true,
        door_y: 13,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::SheepFarm,
        manner: Manner::S2Romans,
        pictures: &S2_ROMANS_SHEEPFARM,
        snow: true,
        door_y: 13,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Stonemason,
        manner: Manner::S2Romans,
        pictures: &S2_ROMANS_STONEMASON,
        snow: true,
        door_y: 13,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Colosseum,
        manner: Manner::S2Romans,
        pictures: &S2_ROMANS_COLOSSEUM,
        snow: true,
        door_y: 13,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Outpost,
        manner: Manner::S2Romans,
        pictures: &S2_ROMANS_OUTPOST,
        snow: true,
        door_y: 13,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Barrier,
        manner: Manner::S2Romans,
        pictures: &S2_ROMANS_BARRIER,
        snow: true,
        door_y: 13,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Castle,
        manner: Manner::S2Romans,
        pictures: &S2_ROMANS_CASTLE,
        snow: true,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [-36, -133], door: [9, -7], goods: [-15, 12] }),
        plan: None,
        stand: None,
        tips: &[[-36, -133], [-15, -150], [11, -117], [-1, -48], [17, -53], [-45, -110], [21, -76]],
    },
    Art {
        kind: Kind::Charburner,
        manner: Manner::S2Vikings,
        pictures: &S2_VIKINGS_CHARBURNER,
        snow: true,
        door_y: 13,
        smoke: Some((2, [-10, -3])),
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::ReedYard,
        manner: Manner::S2Vikings,
        pictures: &S2_VIKINGS_REEDYARD,
        snow: true,
        door_y: 13,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::LimeKiln,
        manner: Manner::S2Vikings,
        pictures: &S2_VIKINGS_LIMEKILN,
        snow: true,
        door_y: 13,
        smoke: Some((2, [-12, -10])),
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Tavern,
        manner: Manner::S2Vikings,
        pictures: &S2_VIKINGS_TAVERN,
        snow: true,
        door_y: 13,
        smoke: Some((1, [11, -34])),
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Inn,
        manner: Manner::S2Vikings,
        pictures: &S2_VIKINGS_INN,
        snow: true,
        door_y: 13,
        smoke: Some((1, [8, -41])),
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::BigInn,
        manner: Manner::S2Vikings,
        pictures: &S2_VIKINGS_BIGINN,
        snow: true,
        door_y: 13,
        smoke: Some((1, [7, -54])),
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Barracks,
        manner: Manner::S2Vikings,
        pictures: &S2_VIKINGS_BARRACKS,
        snow: true,
        door_y: 13,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::ScoutHouse,
        manner: Manner::S2Vikings,
        pictures: &S2_VIKINGS_SCOUTHOUSE,
        snow: true,
        door_y: 13,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::DeepMine,
        manner: Manner::S2Vikings,
        pictures: &S2_VIKINGS_DEEPMINE,
        snow: true,
        door_y: 13,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Arena,
        manner: Manner::S2Vikings,
        pictures: &S2_VIKINGS_ARENA,
        snow: true,
        door_y: 13,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::TrainingCamp,
        manner: Manner::S2Vikings,
        pictures: &S2_VIKINGS_TRAININGCAMP,
        snow: true,
        door_y: 13,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::ArmorSmithy,
        manner: Manner::S2Vikings,
        pictures: &S2_VIKINGS_ARMORSMITHY,
        snow: true,
        door_y: 13,
        smoke: Some((2, [-22, -35])),
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::WarMill,
        manner: Manner::S2Vikings,
        pictures: &S2_VIKINGS_WARMILL,
        snow: true,
        door_y: 13,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::SecondBrewery,
        manner: Manner::S2Vikings,
        pictures: &S2_VIKINGS_SECONDBREWERY,
        snow: true,
        door_y: 13,
        smoke: Some((1, [22, -36])),
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::WeavingMill,
        manner: Manner::S2Vikings,
        pictures: &S2_VIKINGS_WEAVINGMILL,
        snow: true,
        door_y: 13,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Gamekeeper,
        manner: Manner::S2Vikings,
        pictures: &S2_VIKINGS_GAMEKEEPER,
        snow: true,
        door_y: 13,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::FerryYard,
        manner: Manner::S2Vikings,
        pictures: &S2_VIKINGS_FERRYYARD,
        snow: true,
        door_y: 13,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Market,
        manner: Manner::S2Vikings,
        pictures: &S2_VIKINGS_MARKET,
        snow: true,
        door_y: 13,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Citadel,
        manner: Manner::S2Vikings,
        pictures: &S2_VIKINGS_CITADEL,
        snow: true,
        door_y: 13,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Outpost,
        manner: Manner::S2Vikings,
        pictures: &S2_VIKINGS_OUTPOST,
        snow: true,
        door_y: 13,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Tailor,
        manner: Manner::S2Vikings,
        pictures: &S2_VIKINGS_TAILOR,
        snow: true,
        door_y: 13,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Smokery,
        manner: Manner::S2Vikings,
        pictures: &S2_VIKINGS_SMOKERY,
        snow: true,
        door_y: 13,
        smoke: Some((1, [14, -43])),
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::FishBreeder,
        manner: Manner::S2Vikings,
        pictures: &S2_VIKINGS_FISHBREEDER,
        snow: true,
        door_y: 13,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::ClayPit,
        manner: Manner::S2Vikings,
        pictures: &S2_VIKINGS_CLAYPIT,
        snow: true,
        door_y: 13,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Beekeeper,
        manner: Manner::S2Vikings,
        pictures: &S2_VIKINGS_BEEKEEPER,
        snow: true,
        door_y: 13,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::CoalBurner,
        manner: Manner::S2Vikings,
        pictures: &S2_VIKINGS_COALBURNER,
        snow: true,
        door_y: 13,
        smoke: Some((2, [-14, 4])),
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::SewingRoom,
        manner: Manner::S2Vikings,
        pictures: &S2_VIKINGS_SEWINGROOM,
        snow: true,
        door_y: 13,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::BerryFarm,
        manner: Manner::S2Vikings,
        pictures: &S2_VIKINGS_BERRYFARM,
        snow: true,
        door_y: 13,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Collector,
        manner: Manner::S2Vikings,
        pictures: &S2_VIKINGS_COLLECTOR,
        snow: true,
        door_y: 13,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Diker,
        manner: Manner::S2Vikings,
        pictures: &S2_VIKINGS_DIKER,
        snow: true,
        door_y: 13,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::SecondBakery,
        manner: Manner::S2Vikings,
        pictures: &S2_VIKINGS_SECONDBAKERY,
        snow: true,
        door_y: 13,
        smoke: Some((1, [-18, -30])),
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::RecyclingCentre,
        manner: Manner::S2Vikings,
        pictures: &S2_VIKINGS_RECYCLINGCENTRE,
        snow: true,
        door_y: 13,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::HighTower,
        manner: Manner::S2Vikings,
        pictures: &S2_VIKINGS_HIGHTOWER,
        snow: true,
        door_y: 13,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Sentry,
        manner: Manner::S2Vikings,
        pictures: &S2_VIKINGS_SENTRY,
        snow: true,
        door_y: 13,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Charburner,
        manner: Manner::S2Nubians,
        pictures: &S2_NUBIANS_CHARBURNER,
        snow: true,
        door_y: 13,
        smoke: Some((2, [-3, -6])),
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::DrinkFarm,
        manner: Manner::S2Nubians,
        pictures: &S2_NUBIANS_DRINKFARM,
        snow: true,
        door_y: 13,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Barracks,
        manner: Manner::S2Nubians,
        pictures: &S2_NUBIANS_BARRACKS,
        snow: true,
        door_y: 13,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::ScoutHouse,
        manner: Manner::S2Nubians,
        pictures: &S2_NUBIANS_SCOUTHOUSE,
        snow: true,
        door_y: 13,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Arena,
        manner: Manner::S2Nubians,
        pictures: &S2_NUBIANS_ARENA,
        snow: true,
        door_y: 13,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::TrainingCamp,
        manner: Manner::S2Nubians,
        pictures: &S2_NUBIANS_TRAININGCAMP,
        snow: true,
        door_y: 13,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::SecondBrewery,
        manner: Manner::S2Nubians,
        pictures: &S2_NUBIANS_SECONDBREWERY,
        snow: true,
        door_y: 13,
        smoke: Some((1, [-8, 3])),
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::WeavingMill,
        manner: Manner::S2Nubians,
        pictures: &S2_NUBIANS_WEAVINGMILL,
        snow: true,
        door_y: 13,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Gamekeeper,
        manner: Manner::S2Nubians,
        pictures: &S2_NUBIANS_GAMEKEEPER,
        snow: true,
        door_y: 13,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::FerryYard,
        manner: Manner::S2Nubians,
        pictures: &S2_NUBIANS_FERRYYARD,
        snow: true,
        door_y: 13,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Market,
        manner: Manner::S2Nubians,
        pictures: &S2_NUBIANS_MARKET,
        snow: true,
        door_y: 13,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Citadel,
        manner: Manner::S2Nubians,
        pictures: &S2_NUBIANS_CITADEL,
        snow: true,
        door_y: 13,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::GardeningCentre,
        manner: Manner::S2Nubians,
        pictures: &S2_NUBIANS_GARDENINGCENTRE,
        snow: true,
        door_y: 13,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Tailor,
        manner: Manner::S2Nubians,
        pictures: &S2_NUBIANS_TAILOR,
        snow: true,
        door_y: 13,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::SecondCrop,
        manner: Manner::S2Nubians,
        pictures: &S2_NUBIANS_SECONDCROP,
        snow: true,
        door_y: 13,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Smokery,
        manner: Manner::S2Nubians,
        pictures: &S2_NUBIANS_SMOKERY,
        snow: true,
        door_y: 13,
        smoke: Some((1, [-24, -11])),
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::LianaCutter,
        manner: Manner::S2Nubians,
        pictures: &S2_NUBIANS_LIANACUTTER,
        snow: true,
        door_y: 13,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::RareTrees,
        manner: Manner::S2Nubians,
        pictures: &S2_NUBIANS_RARETREES,
        snow: true,
        door_y: 13,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::RareTreeCutter,
        manner: Manner::S2Nubians,
        pictures: &S2_NUBIANS_RARETREECUTTER,
        snow: true,
        door_y: 13,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::HighTower,
        manner: Manner::S2Nubians,
        pictures: &S2_NUBIANS_HIGHTOWER,
        snow: true,
        door_y: 13,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Sentry,
        manner: Manner::S2Nubians,
        pictures: &S2_NUBIANS_SENTRY,
        snow: true,
        door_y: 13,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Cook,
        manner: Manner::S2Nubians,
        pictures: &S2_NUBIANS_COOK,
        snow: true,
        door_y: 13,
        smoke: Some((1, [54, -9])),
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::GoldSmelter,
        manner: Manner::S2Nubians,
        pictures: &S2_NUBIANS_GOLDSMELTER,
        snow: true,
        door_y: 13,
        smoke: Some((2, [-25, -29])),
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::StoneWorkshop,
        manner: Manner::S2Nubians,
        pictures: &S2_NUBIANS_STONEWORKSHOP,
        snow: true,
        door_y: 13,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Charburner,
        manner: Manner::S2Japanese,
        pictures: &S2_JAPANESE_CHARBURNER,
        snow: true,
        door_y: 13,
        smoke: Some((2, [-18, -22])),
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Barracks,
        manner: Manner::S2Japanese,
        pictures: &S2_JAPANESE_BARRACKS,
        snow: true,
        door_y: 13,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::ScoutHouse,
        manner: Manner::S2Japanese,
        pictures: &S2_JAPANESE_SCOUTHOUSE,
        snow: true,
        door_y: 13,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Arena,
        manner: Manner::S2Japanese,
        pictures: &S2_JAPANESE_ARENA,
        snow: true,
        door_y: 13,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::TrainingCamp,
        manner: Manner::S2Japanese,
        pictures: &S2_JAPANESE_TRAININGCAMP,
        snow: true,
        door_y: 13,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::ArmorSmithy,
        manner: Manner::S2Japanese,
        pictures: &S2_JAPANESE_ARMORSMITHY,
        snow: true,
        door_y: 13,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::WeavingMill,
        manner: Manner::S2Japanese,
        pictures: &S2_JAPANESE_WEAVINGMILL,
        snow: true,
        door_y: 13,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::FerryYard,
        manner: Manner::S2Japanese,
        pictures: &S2_JAPANESE_FERRYYARD,
        snow: true,
        door_y: 13,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Market,
        manner: Manner::S2Japanese,
        pictures: &S2_JAPANESE_MARKET,
        snow: true,
        door_y: 13,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Outpost,
        manner: Manner::S2Japanese,
        pictures: &S2_JAPANESE_OUTPOST,
        snow: true,
        door_y: 13,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::SecondCrop,
        manner: Manner::S2Japanese,
        pictures: &S2_JAPANESE_SECONDCROP,
        snow: true,
        door_y: 13,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Smokery,
        manner: Manner::S2Japanese,
        pictures: &S2_JAPANESE_SMOKERY,
        snow: true,
        door_y: 13,
        smoke: Some((1, [9, -43])),
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::FishBreeder,
        manner: Manner::S2Japanese,
        pictures: &S2_JAPANESE_FISHBREEDER,
        snow: true,
        door_y: 13,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::SpiderFarm,
        manner: Manner::S2Japanese,
        pictures: &S2_JAPANESE_SPIDERFARM,
        snow: true,
        door_y: 13,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::GoldSpinner,
        manner: Manner::S2Japanese,
        pictures: &S2_JAPANESE_GOLDSPINNER,
        snow: true,
        door_y: 13,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::HighTower,
        manner: Manner::S2Japanese,
        pictures: &S2_JAPANESE_HIGHTOWER,
        snow: true,
        door_y: 13,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Laboratory,
        manner: Manner::S3Romans,
        pictures: &S3_ROMANS_LABORATORY,
        snow: false,
        door_y: 0,
        smoke: Some((0, [15, -80])),
        yard: Some(Yard { flag: [4, -32], door: [16, 18], goods: [25, 37] }),
        plan: None,
        stand: None,
        tips: &[],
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
        stand: None,
        tips: &[],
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
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::GemsMine,
        manner: Manner::S3Romans,
        pictures: &S3_ROMANS_GEMSMINE,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [13, -54], door: [-22, 29], goods: [13, 36] }),
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::AmmoMaker,
        manner: Manner::S3Romans,
        pictures: &S3_ROMANS_AMMOMAKER,
        snow: false,
        door_y: 0,
        smoke: Some((0, [-1, -63])),
        yard: Some(Yard { flag: [-12, -52], door: [20, 14], goods: [14, 35] }),
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::DrinkFarm,
        manner: Manner::S3Romans,
        pictures: &S3_ROMANS_DRINKFARM,
        snow: false,
        door_y: 0,
        smoke: Some((0, [-3, -72])),
        yard: Some(Yard { flag: [-14, -60], door: [26, 20], goods: [35, 35] }),
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::SulfurMine,
        manner: Manner::S3Romans,
        pictures: &S3_ROMANS_SULFURMINE,
        snow: false,
        door_y: 0,
        smoke: Some((0, [-37, -80])),
        yard: Some(Yard { flag: [-6, -49], door: [-32, 21], goods: [27, 35] }),
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Ornament(1),
        manner: Manner::S3Romans,
        pictures: &S3_ROMANS_ORNAMENT1,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Ornament(2),
        manner: Manner::S3Romans,
        pictures: &S3_ROMANS_ORNAMENT2,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Ornament(3),
        manner: Manner::S3Romans,
        pictures: &S3_ROMANS_ORNAMENT3,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Ornament(4),
        manner: Manner::S3Romans,
        pictures: &S3_ROMANS_ORNAMENT4,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Ornament(5),
        manner: Manner::S3Romans,
        pictures: &S3_ROMANS_ORNAMENT5,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Ornament(6),
        manner: Manner::S3Romans,
        pictures: &S3_ROMANS_ORNAMENT6,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Ornament(7),
        manner: Manner::S3Romans,
        pictures: &S3_ROMANS_ORNAMENT7,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Ornament(8),
        manner: Manner::S3Romans,
        pictures: &S3_ROMANS_ORNAMENT8,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Ornament(9),
        manner: Manner::S3Romans,
        pictures: &S3_ROMANS_ORNAMENT9,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Ornament(10),
        manner: Manner::S3Romans,
        pictures: &S3_ROMANS_ORNAMENT10,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Ornament(11),
        manner: Manner::S3Romans,
        pictures: &S3_ROMANS_ORNAMENT11,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Ornament(12),
        manner: Manner::S3Romans,
        pictures: &S3_ROMANS_ORNAMENT12,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Headquarters,
        manner: Manner::S3Romans,
        pictures: &S3_ROMANS_HEADQUARTERS,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [43, -110], door: [47, 31], goods: [16, 55] }),
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::GuardHut,
        manner: Manner::S3Romans,
        pictures: &S3_ROMANS_GUARDHUT,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [0, -67], door: [19, 13], goods: [18, 34] }),
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Catapult,
        manner: Manner::S3Romans,
        pictures: &S3_ROMANS_CATAPULT,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [0, -66], door: [23, 20], goods: [20, 43] }),
        plan: None,
        stand: Some([-1, -13]),
        tips: &[],
    },
    Art {
        kind: Kind::Winery,
        manner: Manner::S3Romans,
        pictures: &S3_ROMANS_WINERY,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [9, -43], door: [-14, 7], goods: [56, 13] }),
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::SiteStone,
        manner: Manner::S3Romans,
        pictures: &S3_ROMANS_SITESTONE,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Skinner,
        manner: Manner::S3Romans,
        pictures: &S3_ROMANS_SKINNER,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [5, -38], door: [18, 7], goods: [48, 5] }),
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Tannery,
        manner: Manner::S3Romans,
        pictures: &S3_ROMANS_TANNERY,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [8, -39], door: [-29, -2], goods: [31, 30] }),
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::LeatherWorks,
        manner: Manner::S3Romans,
        pictures: &S3_ROMANS_LEATHERWORKS,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [7, -43], door: [19, 5], goods: [59, 5] }),
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Tent,
        manner: Manner::S3Romans,
        pictures: &S3_ROMANS_TENT,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [22, -31], door: [47, 49], goods: [35, 71] }),
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Castle,
        manner: Manner::S3Romans,
        pictures: &S3_ROMANS_CASTLE,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [-50, -181], door: [16, -6], goods: [-13, 34] }),
        plan: None,
        stand: None,
        tips: &[[-50, -181], [-25, -211], [14, -162], [2, -56], [25, -68], [-62, -149], [27, -108]],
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
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Laboratory,
        manner: Manner::S3Egyptians,
        pictures: &S3_EGYPTIANS_LABORATORY,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [-1, -55], door: [32, 19], goods: [64, 14] }),
        plan: None,
        stand: None,
        tips: &[],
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
        stand: None,
        tips: &[],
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
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::AmmoMaker,
        manner: Manner::S3Egyptians,
        pictures: &S3_EGYPTIANS_AMMOMAKER,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [1, -54], door: [21, 14], goods: [44, 38] }),
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::DrinkFarm,
        manner: Manner::S3Egyptians,
        pictures: &S3_EGYPTIANS_DRINKFARM,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [20, -75], door: [19, 19], goods: [33, 35] }),
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::SulfurMine,
        manner: Manner::S3Egyptians,
        pictures: &S3_EGYPTIANS_SULFURMINE,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [-16, -53], door: [22, 15], goods: [57, 14] }),
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Ornament(1),
        manner: Manner::S3Egyptians,
        pictures: &S3_EGYPTIANS_ORNAMENT1,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Ornament(2),
        manner: Manner::S3Egyptians,
        pictures: &S3_EGYPTIANS_ORNAMENT2,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Ornament(3),
        manner: Manner::S3Egyptians,
        pictures: &S3_EGYPTIANS_ORNAMENT3,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Ornament(4),
        manner: Manner::S3Egyptians,
        pictures: &S3_EGYPTIANS_ORNAMENT4,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Ornament(5),
        manner: Manner::S3Egyptians,
        pictures: &S3_EGYPTIANS_ORNAMENT5,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Ornament(6),
        manner: Manner::S3Egyptians,
        pictures: &S3_EGYPTIANS_ORNAMENT6,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Ornament(7),
        manner: Manner::S3Egyptians,
        pictures: &S3_EGYPTIANS_ORNAMENT7,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Ornament(8),
        manner: Manner::S3Egyptians,
        pictures: &S3_EGYPTIANS_ORNAMENT8,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Ornament(9),
        manner: Manner::S3Egyptians,
        pictures: &S3_EGYPTIANS_ORNAMENT9,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Ornament(10),
        manner: Manner::S3Egyptians,
        pictures: &S3_EGYPTIANS_ORNAMENT10,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Ornament(11),
        manner: Manner::S3Egyptians,
        pictures: &S3_EGYPTIANS_ORNAMENT11,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Ornament(12),
        manner: Manner::S3Egyptians,
        pictures: &S3_EGYPTIANS_ORNAMENT12,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Headquarters,
        manner: Manner::S3Egyptians,
        pictures: &S3_EGYPTIANS_HEADQUARTERS,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [-9, -86], door: [37, 24], goods: [23, 53] }),
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::GuardHut,
        manner: Manner::S3Egyptians,
        pictures: &S3_EGYPTIANS_GUARDHUT,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [0, -58], door: [23, 16], goods: [24, 37] }),
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Catapult,
        manner: Manner::S3Egyptians,
        pictures: &S3_EGYPTIANS_CATAPULT,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [0, -57], door: [23, 26], goods: [21, 49] }),
        plan: None,
        stand: Some([0, -11]),
        tips: &[],
    },
    Art {
        kind: Kind::Vineyard,
        manner: Manner::S3Egyptians,
        pictures: &S3_EGYPTIANS_VINEYARD,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [0, -50], door: [47, 17], goods: [69, 8] }),
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Winery,
        manner: Manner::S3Egyptians,
        pictures: &S3_EGYPTIANS_WINERY,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [2, -50], door: [24, 8], goods: [43, 16] }),
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Skinner,
        manner: Manner::S3Egyptians,
        pictures: &S3_EGYPTIANS_SKINNER,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [-2, -44], door: [22, 10], goods: [52, 7] }),
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Tannery,
        manner: Manner::S3Egyptians,
        pictures: &S3_EGYPTIANS_TANNERY,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [-4, -63], door: [31, 10], goods: [48, 25] }),
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::LeatherWorks,
        manner: Manner::S3Egyptians,
        pictures: &S3_EGYPTIANS_LEATHERWORKS,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [0, -50], door: [24, 8], goods: [55, 7] }),
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Tent,
        manner: Manner::S3Egyptians,
        pictures: &S3_EGYPTIANS_TENT,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [-2, -47], door: [37, 54], goods: [18, 77] }),
        plan: None,
        stand: None,
        tips: &[],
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
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Laboratory,
        manner: Manner::S3Asians,
        pictures: &S3_ASIANS_LABORATORY,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [-4, -56], door: [13, 17], goods: [24, 35] }),
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Hunter,
        manner: Manner::S3Asians,
        pictures: &S3_ASIANS_HUNTER,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [-5, -56], door: [-24, 12], goods: [5, 34] }),
        plan: None,
        stand: None,
        tips: &[],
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
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::GemsMine,
        manner: Manner::S3Asians,
        pictures: &S3_ASIANS_GEMSMINE,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [0, -67], door: [-19, 26], goods: [20, 33] }),
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Ornament(1),
        manner: Manner::S3Asians,
        pictures: &S3_ASIANS_ORNAMENT1,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Ornament(2),
        manner: Manner::S3Asians,
        pictures: &S3_ASIANS_ORNAMENT2,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Ornament(3),
        manner: Manner::S3Asians,
        pictures: &S3_ASIANS_ORNAMENT3,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Ornament(4),
        manner: Manner::S3Asians,
        pictures: &S3_ASIANS_ORNAMENT4,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Ornament(5),
        manner: Manner::S3Asians,
        pictures: &S3_ASIANS_ORNAMENT5,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Ornament(6),
        manner: Manner::S3Asians,
        pictures: &S3_ASIANS_ORNAMENT6,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Ornament(7),
        manner: Manner::S3Asians,
        pictures: &S3_ASIANS_ORNAMENT7,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Ornament(8),
        manner: Manner::S3Asians,
        pictures: &S3_ASIANS_ORNAMENT8,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Ornament(9),
        manner: Manner::S3Asians,
        pictures: &S3_ASIANS_ORNAMENT9,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Ornament(10),
        manner: Manner::S3Asians,
        pictures: &S3_ASIANS_ORNAMENT10,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Ornament(11),
        manner: Manner::S3Asians,
        pictures: &S3_ASIANS_ORNAMENT11,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Ornament(12),
        manner: Manner::S3Asians,
        pictures: &S3_ASIANS_ORNAMENT12,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Headquarters,
        manner: Manner::S3Asians,
        pictures: &S3_ASIANS_HEADQUARTERS,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [0, -97], door: [47, 31], goods: [30, 50] }),
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::GuardHut,
        manner: Manner::S3Asians,
        pictures: &S3_ASIANS_GUARDHUT,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [0, -51], door: [29, 19], goods: [17, 33] }),
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Catapult,
        manner: Manner::S3Asians,
        pictures: &S3_ASIANS_CATAPULT,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [0, -67], door: [40, 29], goods: [23, 41] }),
        plan: None,
        stand: Some([-1, -15]),
        tips: &[],
    },
    Art {
        kind: Kind::Vineyard,
        manner: Manner::S3Asians,
        pictures: &S3_ASIANS_VINEYARD,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [4, -59], door: [25, 0], goods: [52, 6] }),
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Winery,
        manner: Manner::S3Asians,
        pictures: &S3_ASIANS_WINERY,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [0, -56], door: [26, 11], goods: [44, 22] }),
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Skinner,
        manner: Manner::S3Asians,
        pictures: &S3_ASIANS_SKINNER,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [-1, -51], door: [20, 9], goods: [48, 5] }),
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Tannery,
        manner: Manner::S3Asians,
        pictures: &S3_ASIANS_TANNERY,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [-3, -54], door: [23, 11], goods: [45, 25] }),
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::LeatherWorks,
        manner: Manner::S3Asians,
        pictures: &S3_ASIANS_LEATHERWORKS,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [-1, -52], door: [22, 9], goods: [52, 6] }),
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Tent,
        manner: Manner::S3Asians,
        pictures: &S3_ASIANS_TENT,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [-1, -59], door: [39, 51], goods: [20, 74] }),
        plan: None,
        stand: None,
        tips: &[],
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
        stand: None,
        tips: &[],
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
        stand: None,
        tips: &[],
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
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::AmmoMaker,
        manner: Manner::S3Amazons,
        pictures: &S3_AMAZONS_AMMOMAKER,
        snow: false,
        door_y: 0,
        smoke: Some((0, [16, -87])),
        yard: Some(Yard { flag: [-18, -58], door: [30, 23], goods: [-18, 47] }),
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Ornament(1),
        manner: Manner::S3Amazons,
        pictures: &S3_AMAZONS_ORNAMENT1,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Ornament(2),
        manner: Manner::S3Amazons,
        pictures: &S3_AMAZONS_ORNAMENT2,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Ornament(3),
        manner: Manner::S3Amazons,
        pictures: &S3_AMAZONS_ORNAMENT3,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Ornament(4),
        manner: Manner::S3Amazons,
        pictures: &S3_AMAZONS_ORNAMENT4,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Ornament(5),
        manner: Manner::S3Amazons,
        pictures: &S3_AMAZONS_ORNAMENT5,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Ornament(6),
        manner: Manner::S3Amazons,
        pictures: &S3_AMAZONS_ORNAMENT6,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Ornament(7),
        manner: Manner::S3Amazons,
        pictures: &S3_AMAZONS_ORNAMENT7,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Ornament(8),
        manner: Manner::S3Amazons,
        pictures: &S3_AMAZONS_ORNAMENT8,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Ornament(9),
        manner: Manner::S3Amazons,
        pictures: &S3_AMAZONS_ORNAMENT9,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Ornament(10),
        manner: Manner::S3Amazons,
        pictures: &S3_AMAZONS_ORNAMENT10,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Ornament(11),
        manner: Manner::S3Amazons,
        pictures: &S3_AMAZONS_ORNAMENT11,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Ornament(12),
        manner: Manner::S3Amazons,
        pictures: &S3_AMAZONS_ORNAMENT12,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Headquarters,
        manner: Manner::S3Amazons,
        pictures: &S3_AMAZONS_HEADQUARTERS,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [-2, -84], door: [45, 30], goods: [31, 52] }),
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::GuardHut,
        manner: Manner::S3Amazons,
        pictures: &S3_AMAZONS_GUARDHUT,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [4, -51], door: [31, 19], goods: [27, 39] }),
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Catapult,
        manner: Manner::S3Amazons,
        pictures: &S3_AMAZONS_CATAPULT,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [0, -69], door: [28, 24], goods: [20, 46] }),
        plan: None,
        stand: Some([0, -17]),
        tips: &[],
    },
    Art {
        kind: Kind::Vineyard,
        manner: Manner::S3Amazons,
        pictures: &S3_AMAZONS_VINEYARD,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [1, -56], door: [38, 16], goods: [65, 9] }),
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Winery,
        manner: Manner::S3Amazons,
        pictures: &S3_AMAZONS_WINERY,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [3, -55], door: [31, 11], goods: [54, 8] }),
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Skinner,
        manner: Manner::S3Amazons,
        pictures: &S3_AMAZONS_SKINNER,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [-1, -53], door: [24, 10], goods: [49, 6] }),
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Tannery,
        manner: Manner::S3Amazons,
        pictures: &S3_AMAZONS_TANNERY,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [3, -52], door: [28, 11], goods: [52, 8] }),
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::LeatherWorks,
        manner: Manner::S3Amazons,
        pictures: &S3_AMAZONS_LEATHERWORKS,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [1, -53], door: [28, 11], goods: [53, 6] }),
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Tent,
        manner: Manner::S3Amazons,
        pictures: &S3_AMAZONS_TENT,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [-1, -58], door: [36, 49], goods: [19, 72] }),
        plan: None,
        stand: None,
        tips: &[],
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
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Laboratory,
        manner: Manner::S4Romans,
        pictures: &S4_ROMANS_LABORATORY,
        snow: false,
        door_y: 0,
        smoke: Some((0, [-2, -110])),
        yard: Some(Yard { flag: [31, -49], door: [-32, 50], goods: [-30, 76] }),
        plan: Some(Plan { blocked: &[(-2, -2, 0), (-1, -2, 1), (0, -3, 2), (1, -3, 2), (2, -2, 1), (3, -1, 2), (4, 2, 2)], door: [1, 4], takes: [4, 6], gives: [2, 6], works: [0, 4] }),
        stand: None,
        tips: &[],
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
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::DrinkFarm,
        manner: Manner::S4Romans,
        pictures: &S4_ROMANS_DRINKFARM,
        snow: false,
        door_y: 0,
        smoke: Some((0, [-6, -94])),
        yard: Some(Yard { flag: [32, -42], door: [-3, 28], goods: [-10, 79] }),
        plan: Some(Plan { blocked: &[(-2, -2, -1), (-1, -2, 1), (0, -2, 2), (1, -2, 2), (2, -2, 3), (3, -2, 3), (4, 0, 3), (5, 1, 3)], door: [3, 6], takes: [4, 6], gives: [3, 7], works: [2, 6] }),
        stand: None,
        tips: &[],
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
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Headquarters,
        manner: Manner::S4Romans,
        pictures: &S4_ROMANS_HEADQUARTERS,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [-12, -139], door: [84, 27], goods: [70, 57] }),
        plan: Some(Plan { blocked: &[(-5, -3, -3), (-4, -3, -1), (-3, -4, 0), (-2, -4, 1), (-1, -4, 3), (0, -5, 3), (1, -4, -2), (1, 0, 4), (2, -3, -2), (2, 1, 3)], door: [5, 3], takes: [3, 4], gives: [5, 4], works: [-1, 4] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::GuardHut,
        manner: Manner::S4Romans,
        pictures: &S4_ROMANS_GUARDHUT,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [-3, -89], door: [36, 21], goods: [-12, 60] }),
        plan: Some(Plan { blocked: &[(-3, -2, -2), (-2, -2, 0), (-1, -2, 1), (0, -2, 2), (1, -2, 1), (2, -1, 1), (3, 0, 1)], door: [2, 1], takes: [4, 5], gives: [2, 5], works: [-1, 4] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Catapult,
        manner: Manner::S4Romans,
        pictures: &S4_ROMANS_CATAPULT,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [-4, -96], door: [31, 44], goods: [-14, 81] }),
        plan: Some(Plan { blocked: &[(-3, -2, -1), (-2, -2, 0), (-1, -2, 1), (0, -2, 2), (1, -3, 3), (2, -2, 2), (3, -1, 2), (4, 0, 2), (5, 1, 1)], door: [3, 4], takes: [4, 6], gives: [3, 7], works: [-1, 4] }),
        stand: Some([-4, -7]),
        tips: &[],
    },
    Art {
        kind: Kind::Tavern,
        manner: Manner::S4Romans,
        pictures: &S4_ROMANS_TAVERN,
        snow: false,
        door_y: 0,
        smoke: Some((0, [-5, -108])),
        yard: Some(Yard { flag: [28, -67], door: [31, 3], goods: [70, 22] }),
        plan: Some(Plan { blocked: &[(-4, -3, -2), (-3, -3, -1), (-2, -3, 0), (-1, -2, 1), (0, -2, 1), (1, -1, 1), (2, 0, 1), (3, 1, 1), (4, 1, 1)], door: [2, 1], takes: [3, 4], gives: [4, 2], works: [-1, 4] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Inn,
        manner: Manner::S4Romans,
        pictures: &S4_ROMANS_INN,
        snow: false,
        door_y: 0,
        smoke: Some((0, [-20, -121])),
        yard: Some(Yard { flag: [8, -80], door: [-47, -3], goods: [44, 52] }),
        plan: Some(Plan { blocked: &[(-4, -4, -2), (-3, -4, -1), (-2, -4, 0), (-1, -2, 1), (0, -1, 2), (1, 0, 3), (2, 0, 3), (3, 1, 1), (3, 3, 3)], door: [-2, 0], takes: [3, 5], gives: [4, 4], works: [-1, 4] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Barracks,
        manner: Manner::S4Romans,
        pictures: &S4_ROMANS_BARRACKS,
        snow: false,
        door_y: 0,
        smoke: Some((0, [-24, -120])),
        yard: Some(Yard { flag: [15, -75], door: [-49, -5], goods: [44, 51] }),
        plan: Some(Plan { blocked: &[(-4, -4, -2), (-3, -4, -1), (-2, -4, 0), (-1, -2, 1), (0, -1, 2), (1, 0, 3), (2, 2, 3), (4, 2, 2)], door: [-2, 0], takes: [3, 5], gives: [4, 4], works: [-1, 4] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::ScoutHouse,
        manner: Manner::S4Romans,
        pictures: &S4_ROMANS_SCOUTHOUSE,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [-41, -76], door: [-21, -13], goods: [66, 12] }),
        plan: Some(Plan { blocked: &[(-4, -2, -2), (-3, -3, 0), (-2, -2, 0), (-1, -2, 0), (0, -2, 0), (1, -2, 1), (2, -1, 0)], door: [-3, -2], takes: [4, 5], gives: [3, 1], works: [-1, 3] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::DeepMine,
        manner: Manner::S4Romans,
        pictures: &S4_ROMANS_DEEPMINE,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [68, -40], door: [-46, 15], goods: [-5, 65] }),
        plan: Some(Plan { blocked: &[(-4, -4, -2), (-3, -4, -1), (-2, -4, 1), (-1, -4, 2), (0, -3, 3), (1, -2, 0), (1, 2, 3), (2, -1, 0), (2, 3, 3), (3, -2, 1), (4, 0, 0), (4, 2, 2)], door: [-2, 2], takes: [-4, 1], gives: [2, 5], works: [-2, 4] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Arena,
        manner: Manner::S4Romans,
        pictures: &S4_ROMANS_ARENA,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [0, -57], door: [-54, 36], goods: [36, 61] }),
        plan: Some(Plan { blocked: &[(-3, -2, -1), (-2, -3, 1), (-1, -2, -2), (-1, 0, 1), (0, -2, -2), (0, 2, 2), (1, -2, -2), (1, 2, 2), (2, -1, 0), (2, 2, 3), (3, 0, 2)], door: [-1, 3], takes: [2, 5], gives: [4, 5], works: [-1, 4] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::TrainingCamp,
        manner: Manner::S4Romans,
        pictures: &S4_ROMANS_TRAININGCAMP,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [14, -88], door: [-51, -19], goods: [-117, 26] }),
        plan: Some(Plan { blocked: &[(-6, -4, -4), (-5, -4, -3), (-4, -5, -2), (-3, -4, 0), (-2, -3, 0), (-1, -2, -1), (0, 3, 3), (1, 1, 1), (2, -2, -2), (3, -2, -2), (3, 1, 1), (4, 3, 3), (6, 2, 3), (7, 3, 3)], door: [-3, -1], takes: [4, 7], gives: [-4, 2], works: [-1, 5] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::ArmorSmithy,
        manner: Manner::S4Romans,
        pictures: &S4_ROMANS_ARMORSMITHY,
        snow: false,
        door_y: 0,
        smoke: Some((0, [-9, -115])),
        yard: Some(Yard { flag: [31, -73], door: [35, -2], goods: [78, 16] }),
        plan: Some(Plan { blocked: &[(-5, -3, -3), (-4, -3, -2), (-3, -3, -1), (-2, -3, 1), (-1, -2, 1), (0, -3, 1), (1, -2, -1), (2, -1, -1), (3, 2, 2)], door: [2, 0], takes: [4, 5], gives: [4, 1], works: [-2, 3] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::WeavingMill,
        manner: Manner::S4Romans,
        pictures: &S4_ROMANS_WEAVINGMILL,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [30, -69], door: [33, 2], goods: [70, 17] }),
        plan: Some(Plan { blocked: &[(-5, -3, -3), (-4, -3, -2), (-3, -3, -1), (-2, -3, 1), (-1, -2, 1), (0, -2, 1), (1, -2, 1), (2, -1, 0)], door: [2, 1], takes: [3, 4], gives: [4, 2], works: [-2, 3] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::FerryYard,
        manner: Manner::S4Romans,
        pictures: &S4_ROMANS_FERRYYARD,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [19, -82], door: [-39, -20], goods: [80, 33] }),
        plan: Some(Plan { blocked: &[(-5, -3, -3), (-4, -4, -2), (-3, -3, 0), (-2, -2, 0), (-1, -1, 0), (0, 2, 2), (1, 2, 3), (2, 0, 1), (6, 1, 1)], door: [-2, -1], takes: [4, 5], gives: [5, 3], works: [-3, 2] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Market,
        manner: Manner::S4Romans,
        pictures: &S4_ROMANS_MARKET,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [18, -84], door: [-44, -17], goods: [-104, 24] }),
        plan: Some(Plan { blocked: &[(-6, -4, -4), (-5, -4, -3), (-4, -4, -1), (-3, -4, 0), (-2, -3, 0), (-1, -1, 0), (0, 3, 3), (1, 0, 0), (1, 3, 3), (2, -2, 0), (2, 3, 3), (3, 0, 3), (4, 1, 2), (5, 2, 3)], door: [-2, -1], takes: [4, 7], gives: [-3, 2], works: [-1, 5] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Citadel,
        manner: Manner::S4Romans,
        pictures: &S4_ROMANS_CITADEL,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [41, -93], door: [-85, 57], goods: [42, 90] }),
        plan: Some(Plan { blocked: &[(-8, -4, -4), (-7, -4, -3), (-6, -3, -3), (-5, -4, -1), (-4, -4, 0), (-3, -4, 1), (-2, -4, 2), (-1, -6, -5), (-1, -2, 2), (-1, 4, 5), (0, -6, -5), (0, -1, 2), (0, 5, 6), (1, -5, -4), (1, 0, 1), (1, 5, 6), (2, -4, -3), (2, 1, 1), (2, 5, 5), (3, -3, -2), (5, 0, 1), (5, 4, 4), (6, 2, 4), (7, 3, 5), (8, 4, 4)], door: [-1, 5], takes: [2, 7], gives: [6, 8], works: [-2, 6] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Winery,
        manner: Manner::S4Romans,
        pictures: &S4_ROMANS_WINERY,
        snow: false,
        door_y: 0,
        smoke: Some((0, [-7, -116])),
        yard: Some(Yard { flag: [31, -70], door: [-21, 9], goods: [7, 66] }),
        plan: Some(Plan { blocked: &[(-5, -3, -3), (-4, -3, -2), (-3, -3, -1), (-2, -3, 1), (-1, -2, 2), (0, -2, 3), (1, -2, -2), (1, 1, 3), (2, -1, -1), (2, 2, 3), (3, 0, 0)], door: [0, 1], takes: [3, 4], gives: [3, 5], works: [-1, 4] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::SheepFarm,
        manner: Manner::S4Romans,
        pictures: &S4_ROMANS_SHEEPFARM,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [16, -78], door: [-45, -15], goods: [-98, 23] }),
        plan: Some(Plan { blocked: &[(-5, -4, -3), (-4, -4, -2), (-3, -4, -1), (-2, -3, 0), (-1, -2, 0), (0, 0, 1), (1, 0, 0), (1, 3, 3), (2, 3, 3), (3, 3, 3), (4, 2, 2), (5, 2, 2)], door: [-3, -1], takes: [3, 6], gives: [-3, 2], works: [-1, 4] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Stonemason,
        manner: Manner::S4Romans,
        pictures: &S4_ROMANS_STONEMASON,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [25, -74], door: [-47, -16], goods: [76, 12] }),
        plan: Some(Plan { blocked: &[(-5, -3, -3), (-4, -3, -2), (-3, -3, -1), (-2, -3, 1), (-1, -2, 1), (0, 0, 0), (1, -2, -2), (2, -1, -1), (2, 2, 2)], door: [-3, -1], takes: [4, 5], gives: [4, 1], works: [-1, 4] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Colosseum,
        manner: Manner::S4Romans,
        pictures: &S4_ROMANS_COLOSSEUM,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [0, -94], door: [-72, 48], goods: [39, 78] }),
        plan: Some(Plan { blocked: &[(-4, -4, 0), (-3, -4, 1), (-2, -4, -3), (-2, 1, 2), (-1, -3, -3), (-1, 2, 2), (0, -3, -3), (0, 3, 3), (1, -3, -2), (1, 3, 4), (2, -2, -1), (2, 3, 4), (3, -2, 4), (4, 0, 4)], door: [-1, 4], takes: [2, 6], gives: [5, 7], works: [-2, 5] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Outpost,
        manner: Manner::S4Romans,
        pictures: &S4_ROMANS_OUTPOST,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [-27, -123], door: [-53, -2], goods: [46, 53] }),
        plan: Some(Plan { blocked: &[(-3, -3, -2), (-2, -3, 0), (-1, -3, 1), (0, -1, 2), (1, 1, 3), (2, 2, 3), (3, 2, 3), (4, 2, 2)], door: [-2, 0], takes: [3, 6], gives: [4, 4], works: [-1, 4] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Barrier,
        manner: Manner::S4Romans,
        pictures: &S4_ROMANS_BARRIER,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [-44, -87], door: [-30, 16], goods: [46, 65] }),
        plan: Some(Plan { blocked: &[(-4, -4, -4), (-3, -4, -3), (-2, -4, -2), (-1, -2, -1), (0, -1, 0), (1, 1, 2), (2, 2, 3), (3, 3, 3)], door: [-1, 1], takes: [3, 6], gives: [5, 6], works: [-1, 4] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::SiteStone,
        manner: Manner::S4Romans,
        pictures: &S4_ROMANS_SITESTONE,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: None,
        plan: None,
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Skinner,
        manner: Manner::S4Romans,
        pictures: &S4_ROMANS_SKINNER,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [14, -64], door: [20, 5], goods: [68, 7] }),
        plan: Some(Plan { blocked: &[(-4, -2, -1), (-3, -2, 0), (-2, -2, 0), (-1, -2, 1), (0, -3, 1), (1, -1, 2), (2, 2, 2), (3, 0, 0)], door: [1, 2], takes: [3, 5], gives: [3, 0], works: [-1, 3] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Tannery,
        manner: Manner::S4Romans,
        pictures: &S4_ROMANS_TANNERY,
        snow: false,
        door_y: 0,
        smoke: Some((0, [-7, -114])),
        yard: Some(Yard { flag: [31, -70], door: [-19, 10], goods: [-5, 72] }),
        plan: Some(Plan { blocked: &[(-5, -3, -3), (-4, -3, -2), (-3, -3, 0), (-2, -3, 1), (-1, -2, 1), (0, -3, -3), (0, -1, 2), (1, -3, -3), (1, 1, 3), (2, -1, -1), (2, 1, 3), (3, -1, 1), (3, 3, 3), (4, 1, 1)], door: [0, 1], takes: [4, 5], gives: [3, 6], works: [0, 5] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::LeatherWorks,
        manner: Manner::S4Romans,
        pictures: &S4_ROMANS_LEATHERWORKS,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [30, -76], door: [-34, 0], goods: [0, 59] }),
        plan: Some(Plan { blocked: &[(-4, -3, -2), (-3, -3, 0), (-2, -3, 1), (-1, -3, 1), (0, -3, 1), (1, -1, 2), (2, 0, 0)], door: [-1, 2], takes: [3, 4], gives: [2, 4], works: [-2, 2] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Tent,
        manner: Manner::S4Romans,
        pictures: &S4_ROMANS_TENT,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [29, -36], door: [62, 68], goods: [63, 83] }),
        plan: Some(Plan { blocked: &[(-3, -3, -2), (-2, -4, -1), (-1, -4, 1), (0, -3, 2), (1, -3, 2), (2, -2, -2), (2, 0, 2), (3, 1, 1)], door: [3, 2], takes: [2, 5], gives: [4, 5], works: [0, 4] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Castle,
        manner: Manner::S4Romans,
        pictures: &S4_ROMANS_CASTLE,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [-70, -254], door: [22, -8], goods: [-19, 46] }),
        plan: Some(Plan { blocked: &[(-6, -4, -4), (-5, -5, -1), (-4, -5, 0), (-3, -5, 1), (-2, -4, 1), (-1, -4, 2), (0, -3, 2), (1, -2, 1), (2, -1, 3)], door: [2, 1], takes: [2, 4], gives: [1, 4], works: [-3, 2] }),
        stand: None,
        tips: &[[-70, -254], [-35, -296], [19, -229], [3, -78], [35, -95], [-88, -209], [37, -151]],
    },
    Art {
        kind: Kind::Laboratory,
        manner: Manner::S4Vikings,
        pictures: &S4_VIKINGS_LABORATORY,
        snow: false,
        door_y: 0,
        smoke: Some((0, [-29, 9])),
        yard: Some(Yard { flag: [32, -50], door: [3, 43], goods: [6, 76] }),
        plan: Some(Plan { blocked: &[(-3, -2, -2), (-2, -2, -1), (-1, -5, 1), (0, -4, 2), (1, -4, 3), (2, -3, 2), (3, -2, 1), (4, 0, 1)], door: [2, 4], takes: [-1, 5], gives: [3, 6], works: [2, 5] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::GemsMine,
        manner: Manner::S4Vikings,
        pictures: &S4_VIKINGS_GEMSMINE,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [31, -77], door: [-27, 18], goods: [-42, 67] }),
        plan: Some(Plan { blocked: &[(-3, -2, -1), (-2, -2, 0), (-1, -2, 1), (0, -3, 2), (1, -2, 2), (2, -1, 2), (3, 0, 2), (4, 2, 2)], door: [1, 4], takes: [-3, 2], gives: [1, 6], works: [-1, 4] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::AmmoMaker,
        manner: Manner::S4Vikings,
        pictures: &S4_VIKINGS_AMMOMAKER,
        snow: false,
        door_y: 0,
        smoke: Some((0, [-70, -62])),
        yard: Some(Yard { flag: [32, -48], door: [-15, 21], goods: [17, 71] }),
        plan: Some(Plan { blocked: &[(-3, -2, -2), (-2, -2, 0), (-1, -2, 1), (0, -3, 2), (1, -3, 3), (2, -2, 3), (3, -1, 1), (4, 0, 1), (5, 1, 1)], door: [2, 3], takes: [-2, 3], gives: [4, 6], works: [2, 6] }),
        stand: None,
        tips: &[],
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
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Headquarters,
        manner: Manner::S4Vikings,
        pictures: &S4_VIKINGS_HEADQUARTERS,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [-15, -136], door: [57, 18], goods: [84, 60] }),
        plan: Some(Plan { blocked: &[(-5, -3, -3), (-4, -4, -2), (-3, -4, -1), (-2, -4, 0), (-1, -3, 2), (0, -4, 3), (1, -2, 3), (2, -1, 4), (3, 0, 4), (4, 1, 1), (4, 3, 3)], door: [4, 1], takes: [4, 6], gives: [6, 5], works: [-1, 4] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::GuardHut,
        manner: Manner::S4Vikings,
        pictures: &S4_VIKINGS_GUARDHUT,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [4, -70], door: [41, 22], goods: [-20, 59] }),
        plan: Some(Plan { blocked: &[(-2, -2, -1), (-1, -2, 1), (0, -3, 2), (1, -2, 2), (2, 0, 2), (3, 1, 2)], door: [3, 2], takes: [3, 5], gives: [2, 5], works: [-1, 3] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Catapult,
        manner: Manner::S4Vikings,
        pictures: &S4_VIKINGS_CATAPULT,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [-5, -95], door: [55, 36], goods: [0, 72] }),
        plan: Some(Plan { blocked: &[(-4, -2, -2), (-3, -2, -1), (-2, -3, 0), (-1, -3, 1), (0, -2, 2), (1, -2, 3), (2, -2, 3), (3, -1, 3), (4, 1, 2)], door: [4, 3], takes: [4, 6], gives: [3, 6], works: [-1, 4] }),
        stand: Some([-5, -12]),
        tips: &[],
    },
    Art {
        kind: Kind::ReedYard,
        manner: Manner::S4Vikings,
        pictures: &S4_VIKINGS_REEDYARD,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [22, -73], door: [-31, -11], goods: [73, 12] }),
        plan: Some(Plan { blocked: &[(-5, -3, -3), (-4, -3, -2), (-3, -3, -1), (-2, -3, 0), (-1, -1, 0), (0, -2, 0), (3, 0, 0)], door: [-2, -1], takes: [4, 5], gives: [4, 1], works: [-1, 4] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::LimeKiln,
        manner: Manner::S4Vikings,
        pictures: &S4_VIKINGS_LIMEKILN,
        snow: false,
        door_y: 0,
        smoke: Some((0, [-22, -21])),
        yard: Some(Yard { flag: [23, -82], door: [-30, -19], goods: [75, 9] }),
        plan: Some(Plan { blocked: &[(-5, -3, -3), (-4, -3, -2), (-3, -3, 0), (-2, -2, 0), (-1, -1, 1), (1, -1, 0), (2, -2, -2), (2, 0, 1), (2, 3, 3)], door: [-2, -1], takes: [4, 5], gives: [3, 0], works: [-1, 4] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Tavern,
        manner: Manner::S4Vikings,
        pictures: &S4_VIKINGS_TAVERN,
        snow: false,
        door_y: 0,
        smoke: Some((0, [-5, -108])),
        yard: Some(Yard { flag: [30, -70], door: [31, 3], goods: [70, 22] }),
        plan: Some(Plan { blocked: &[(-4, -3, -2), (-3, -3, -1), (-2, -3, 1), (-1, -2, 1), (0, -2, 1), (1, -1, 1), (2, 0, 1), (3, 1, 1), (4, 1, 1)], door: [2, 1], takes: [3, 4], gives: [4, 2], works: [-1, 4] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Inn,
        manner: Manner::S4Vikings,
        pictures: &S4_VIKINGS_INN,
        snow: false,
        door_y: 0,
        smoke: Some((0, [-20, -121])),
        yard: Some(Yard { flag: [10, -82], door: [-47, -3], goods: [44, 52] }),
        plan: Some(Plan { blocked: &[(-5, -4, -4), (-4, -4, -2), (-3, -4, -1), (-2, -4, 0), (-1, -3, 1), (0, -1, 2), (1, 0, 4), (2, 0, 4), (3, 1, 1), (3, 3, 3)], door: [-2, 0], takes: [3, 5], gives: [4, 4], works: [-1, 4] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::BigInn,
        manner: Manner::S4Vikings,
        pictures: &S4_VIKINGS_BIGINN,
        snow: false,
        door_y: 0,
        smoke: Some((0, [-24, -130])),
        yard: Some(Yard { flag: [29, -74], door: [-42, 11], goods: [48, 61] }),
        plan: Some(Plan { blocked: &[(-5, -4, -3), (-4, -4, -2), (-3, -4, -1), (-2, -4, 0), (-1, -3, 2), (0, -4, 2), (1, -3, -3), (1, -1, 3), (2, 0, 4), (3, 1, 4), (4, 1, 4), (5, 2, 2)], door: [-1, 2], takes: [4, 7], gives: [5, 6], works: [-1, 5] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Barracks,
        manner: Manner::S4Vikings,
        pictures: &S4_VIKINGS_BARRACKS,
        snow: false,
        door_y: 0,
        smoke: Some((0, [-24, -120])),
        yard: Some(Yard { flag: [17, -77], door: [-49, -5], goods: [44, 51] }),
        plan: Some(Plan { blocked: &[(-5, -4, -4), (-4, -4, -2), (-3, -4, -1), (-2, -4, 0), (-1, -2, 1), (0, -1, 2), (1, 0, 4), (2, 2, 4), (4, 2, 2)], door: [-2, 0], takes: [3, 5], gives: [4, 4], works: [-1, 4] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::ScoutHouse,
        manner: Manner::S4Vikings,
        pictures: &S4_VIKINGS_SCOUTHOUSE,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [-24, -69], door: [-21, -13], goods: [66, 12] }),
        plan: Some(Plan { blocked: &[(-4, -3, -2), (-3, -3, 0), (-2, -2, 0), (-1, -2, 1), (0, -2, 0), (1, -2, 1), (2, -1, 1), (3, 1, 1)], door: [-3, -2], takes: [4, 5], gives: [3, 1], works: [-1, 3] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::DeepMine,
        manner: Manner::S4Vikings,
        pictures: &S4_VIKINGS_DEEPMINE,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [70, -42], door: [-46, 15], goods: [-5, 65] }),
        plan: Some(Plan { blocked: &[(-4, -4, -2), (-3, -4, 0), (-2, -4, 1), (-1, -3, 2), (0, -3, 3), (1, -2, 3), (2, -1, 0), (2, 3, 3), (3, -2, 1), (4, 0, 2)], door: [-2, 2], takes: [-4, 1], gives: [2, 5], works: [-2, 4] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Arena,
        manner: Manner::S4Vikings,
        pictures: &S4_VIKINGS_ARENA,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [0, -76], door: [-54, 36], goods: [36, 61] }),
        plan: Some(Plan { blocked: &[(-3, -1, -1), (-2, -2, 0), (-1, -2, -2), (-1, 0, 1)], door: [-1, 3], takes: [2, 5], gives: [4, 5], works: [-1, 4] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::TrainingCamp,
        manner: Manner::S4Vikings,
        pictures: &S4_VIKINGS_TRAININGCAMP,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [15, -91], door: [-51, -19], goods: [-117, 26] }),
        plan: Some(Plan { blocked: &[(-6, -4, -4), (-5, -5, -3), (-4, -5, -1), (-3, -4, 0), (-2, -3, 0), (-1, -2, 0), (0, 0, 0), (0, 3, 3), (1, 1, 1), (2, -2, -2), (3, -2, -2), (3, 1, 1), (4, 3, 3), (6, 3, 3)], door: [-3, -1], takes: [4, 7], gives: [-4, 2], works: [-1, 5] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::ArmorSmithy,
        manner: Manner::S4Vikings,
        pictures: &S4_VIKINGS_ARMORSMITHY,
        snow: false,
        door_y: 0,
        smoke: Some((0, [-9, -115])),
        yard: Some(Yard { flag: [33, -75], door: [35, -2], goods: [78, 16] }),
        plan: Some(Plan { blocked: &[(-5, -3, -3), (-4, -3, -2), (-3, -3, 0), (-2, -3, 1), (-1, -2, 1), (0, -3, 1), (1, -2, -1), (1, 1, 1), (3, 2, 2)], door: [2, 0], takes: [4, 5], gives: [4, 1], works: [-2, 3] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::WarMill,
        manner: Manner::S4Vikings,
        pictures: &S4_VIKINGS_WARMILL,
        snow: false,
        door_y: 0,
        smoke: Some((0, [-2, -118])),
        yard: Some(Yard { flag: [36, -77], door: [-43, -16], goods: [-31, 61] }),
        plan: Some(Plan { blocked: &[(-5, -3, -3), (-4, -3, -2), (-3, -3, 0), (-2, -3, 1), (-1, -2, 1), (0, 0, 2), (1, 1, 2)], door: [-2, 0], takes: [3, 5], gives: [1, 5], works: [-2, 3] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::SecondBrewery,
        manner: Manner::S4Vikings,
        pictures: &S4_VIKINGS_SECONDBREWERY,
        snow: false,
        door_y: 0,
        smoke: Some((0, [-6, -113])),
        yard: Some(Yard { flag: [28, -74], door: [-47, -12], goods: [71, 18] }),
        plan: Some(Plan { blocked: &[(-5, -3, -3), (-4, -3, -2), (-3, -3, -1), (-2, -3, 1), (-1, -2, 1), (0, -1, 1), (1, -3, -3), (1, -1, 0), (1, 2, 2), (2, -1, 0), (3, 0, 0)], door: [-2, 0], takes: [4, 5], gives: [4, 2], works: [-2, 3] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::WeavingMill,
        manner: Manner::S4Vikings,
        pictures: &S4_VIKINGS_WEAVINGMILL,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [31, -72], door: [33, 2], goods: [70, 17] }),
        plan: Some(Plan { blocked: &[(-5, -3, -3), (-4, -4, -2), (-3, -3, -1), (-2, -3, 1), (-1, -2, 1), (0, -2, 1), (1, -2, 1), (2, -1, 0)], door: [2, 1], takes: [3, 4], gives: [4, 2], works: [-2, 3] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Gamekeeper,
        manner: Manner::S4Vikings,
        pictures: &S4_VIKINGS_GAMEKEEPER,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [14, -77], door: [-38, -13], goods: [-97, 22] }),
        plan: Some(Plan { blocked: &[(-5, -3, -3), (-4, -4, -2), (-3, -4, -1), (-2, -3, 0), (-1, -2, 0), (0, 1, 1)], door: [-2, 0], takes: [3, 5], gives: [-3, 2], works: [-1, 4] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::FerryYard,
        manner: Manner::S4Vikings,
        pictures: &S4_VIKINGS_FERRYYARD,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [20, -85], door: [-39, -20], goods: [80, 33] }),
        plan: Some(Plan { blocked: &[(-5, -4, -3), (-4, -4, -1), (-3, -4, 0), (-2, -2, 0), (-1, -1, 0), (0, 0, 2), (1, 1, 3), (2, 0, 1), (6, 1, 1)], door: [-2, -1], takes: [4, 5], gives: [5, 3], works: [-3, 2] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Market,
        manner: Manner::S4Vikings,
        pictures: &S4_VIKINGS_MARKET,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [20, -86], door: [-44, -17], goods: [-104, 24] }),
        plan: Some(Plan { blocked: &[(-6, -4, -4), (-5, -4, -3), (-4, -4, -1), (-3, -4, 0), (-2, -3, 0), (-1, -2, 0), (0, 3, 3), (1, -3, -3), (1, 0, 0), (1, 3, 3), (2, -2, 0), (2, 3, 3), (3, 0, 3), (4, 1, 2), (5, 2, 3), (6, 3, 3)], door: [-3, -1], takes: [4, 7], gives: [-3, 2], works: [-1, 5] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Citadel,
        manner: Manner::S4Vikings,
        pictures: &S4_VIKINGS_CITADEL,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [41, -93], door: [-85, 57], goods: [42, 90] }),
        plan: Some(Plan { blocked: &[(-8, -5, -3), (-7, -4, -3), (-6, -3, -3), (-5, -4, -1), (-4, -4, 0), (-3, -4, 1), (-2, -4, 2), (-1, -6, -5), (-1, -2, 5), (0, -6, -4), (0, -1, 2), (0, 4, 6), (1, -5, -4), (1, 0, 2), (1, 5, 6), (2, -4, -3), (2, 1, 1), (2, 5, 5), (3, -3, -2), (4, 0, 0), (4, 4, 4), (5, 0, 1), (5, 4, 4), (6, 1, 4), (7, 2, 5), (8, 3, 5)], door: [-1, 5], takes: [2, 8], gives: [6, 8], works: [-2, 6] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Vineyard,
        manner: Manner::S4Vikings,
        pictures: &S4_VIKINGS_VINEYARD,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [28, -68], door: [29, -6], goods: [46, 31] }),
        plan: Some(Plan { blocked: &[(-4, -3, -2), (-3, -3, 0), (-2, -3, 1), (-1, -3, 1), (0, -3, 2), (1, -3, 2), (2, -3, 1), (3, -1, 1), (4, 0, 1)], door: [2, 2], takes: [3, 4], gives: [3, 2], works: [2, 5] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Winery,
        manner: Manner::S4Vikings,
        pictures: &S4_VIKINGS_WINERY,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [32, -71], door: [-15, 8], goods: [-14, 70] }),
        plan: Some(Plan { blocked: &[(-4, -3, -2), (-3, -3, -1), (-2, -3, 0), (-1, -3, 2), (0, -3, 2), (1, -3, 2), (2, -2, 2), (3, -1, 1), (4, 0, 1)], door: [2, 3], takes: [3, 5], gives: [2, 5], works: [0, 5] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Outpost,
        manner: Manner::S4Vikings,
        pictures: &S4_VIKINGS_OUTPOST,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [-5, -113], door: [-53, -2], goods: [46, 53] }),
        plan: Some(Plan { blocked: &[(-3, -3, -2), (-2, -3, 0), (-1, -3, 1), (0, -1, 2), (1, 1, 3), (2, 2, 3), (3, 2, 3)], door: [-2, 0], takes: [3, 6], gives: [4, 4], works: [-1, 4] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Tailor,
        manner: Manner::S4Vikings,
        pictures: &S4_VIKINGS_TAILOR,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [30, -72], door: [-42, -11], goods: [-15, 69] }),
        plan: Some(Plan { blocked: &[(-4, -3, -2), (-3, -3, -1), (-2, -3, 1), (-1, -2, 1), (0, -1, 2), (1, -1, 2), (2, 0, 0), (3, 1, 1)], door: [-2, 0], takes: [3, 4], gives: [2, 5], works: [-2, 3] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Smokery,
        manner: Manner::S4Vikings,
        pictures: &S4_VIKINGS_SMOKERY,
        snow: false,
        door_y: 0,
        smoke: Some((0, [-10, -103])),
        yard: Some(Yard { flag: [20, -72], door: [-30, -3], goods: [66, 17] }),
        plan: Some(Plan { blocked: &[(-5, -3, -3), (-4, -3, -2), (-3, -3, -1), (-2, -3, 0), (-1, -2, 1), (0, -1, 0), (0, 2, 2), (1, -3, -3)], door: [-1, 1], takes: [4, 5], gives: [3, 1], works: [-1, 4] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::FishBreeder,
        manner: Manner::S4Vikings,
        pictures: &S4_VIKINGS_FISHBREEDER,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [20, -81], door: [-35, -18], goods: [76, 10] }),
        plan: Some(Plan { blocked: &[(-5, -3, -3), (-4, -3, -2), (-3, -4, 0), (-2, -2, 0), (-1, -1, 0), (0, -1, 1), (1, -2, -2), (1, 0, 1)], door: [-2, -1], takes: [4, 6], gives: [4, 1], works: [-1, 4] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::ClayPit,
        manner: Manner::S4Vikings,
        pictures: &S4_VIKINGS_CLAYPIT,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [18, -81], door: [-35, -20], goods: [75, 7] }),
        plan: Some(Plan { blocked: &[(-5, -4, -3), (-4, -3, -2), (-3, -3, 0), (-2, -2, 0), (-1, -2, 0), (0, 2, 2), (4, 1, 1)], door: [-3, -2], takes: [4, 5], gives: [3, 0], works: [-1, 4] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Beekeeper,
        manner: Manner::S4Vikings,
        pictures: &S4_VIKINGS_BEEKEEPER,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [23, -76], door: [-30, -10], goods: [70, 10] }),
        plan: Some(Plan { blocked: &[(-5, -3, -3), (-4, -3, -2), (-3, -3, -1), (-2, -3, 0), (-1, -1, 1), (0, 0, 1), (1, 1, 1), (2, -1, -1), (2, 2, 2), (3, 0, 2), (4, 2, 2)], door: [-2, -1], takes: [4, 5], gives: [3, 0], works: [-2, 3] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::CoalBurner,
        manner: Manner::S4Vikings,
        pictures: &S4_VIKINGS_COALBURNER,
        snow: false,
        door_y: 0,
        smoke: Some((0, [28, 6])),
        yard: Some(Yard { flag: [19, -81], door: [-32, -20], goods: [78, 9] }),
        plan: Some(Plan { blocked: &[(-5, -3, -3), (-4, -3, -2), (-3, -3, 0), (-2, -2, 0), (-1, -1, 1), (0, -3, -3), (1, -2, -1), (2, -1, 0), (2, 2, 2), (3, 0, 0), (3, 3, 3)], door: [-2, -1], takes: [4, 5], gives: [4, 1], works: [-1, 4] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::SewingRoom,
        manner: Manner::S4Vikings,
        pictures: &S4_VIKINGS_SEWINGROOM,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [27, -72], door: [-36, -12], goods: [66, 12] }),
        plan: Some(Plan { blocked: &[(-5, -3, -3), (-4, -3, -2), (-3, -3, -1), (-2, -3, 1), (-1, -2, 1), (0, -3, -3), (0, 0, 1), (1, 0, 0)], door: [-2, 0], takes: [3, 4], gives: [3, 1], works: [-2, 3] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::BerryFarm,
        manner: Manner::S4Vikings,
        pictures: &S4_VIKINGS_BERRYFARM,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [19, -81], door: [-31, -20], goods: [-75, -11] }),
        plan: Some(Plan { blocked: &[(-5, -3, -3), (-4, -3, -2), (-3, -3, 0), (-2, -2, 0), (-1, -1, 0), (0, 0, 0)], door: [-2, -1], takes: [4, 6], gives: [-4, -1], works: [-1, 4] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Collector,
        manner: Manner::S4Vikings,
        pictures: &S4_VIKINGS_COLLECTOR,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [26, -68], door: [-28, -6], goods: [66, 12] }),
        plan: Some(Plan { blocked: &[(-4, -3, -2), (-3, -3, -1), (-2, -3, 0), (-1, -1, 1), (0, 0, 1), (2, 1, 1)], door: [-1, 0], takes: [3, 4], gives: [3, 1], works: [-1, 3] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Diker,
        manner: Manner::S4Vikings,
        pictures: &S4_VIKINGS_DIKER,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [21, -76], door: [-31, -15], goods: [71, 11] }),
        plan: Some(Plan { blocked: &[(-5, -3, -3), (-4, -3, -2), (-3, -3, -1), (-2, -2, 0), (-1, -3, 0), (0, -2, -2), (0, 0, 0), (3, 0, 0), (4, 1, 1)], door: [-1, 0], takes: [4, 4], gives: [3, 0], works: [-3, 1] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::SecondBakery,
        manner: Manner::S4Vikings,
        pictures: &S4_VIKINGS_SECONDBAKERY,
        snow: false,
        door_y: 0,
        smoke: Some((0, [-5, -110])),
        yard: Some(Yard { flag: [31, -71], door: [-38, -9], goods: [-15, 69] }),
        plan: Some(Plan { blocked: &[(-5, -3, -3), (-4, -3, -2), (-3, -3, -1), (-2, -3, 1), (-1, -2, 1), (0, -1, 1), (1, -3, -3), (1, 0, 2), (2, 0, 0), (2, 2, 2)], door: [-2, 0], takes: [3, 4], gives: [2, 5], works: [-2, 3] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::RecyclingCentre,
        manner: Manner::S4Vikings,
        pictures: &S4_VIKINGS_RECYCLINGCENTRE,
        snow: false,
        door_y: 0,
        smoke: Some((0, [-46, -14])),
        yard: Some(Yard { flag: [24, -79], door: [-45, -18], goods: [75, 11] }),
        plan: Some(Plan { blocked: &[(-5, -3, -3), (-4, -4, -2), (-3, -3, -1), (-2, -3, 1), (-1, -2, 1), (0, -1, 0), (1, -1, -1), (1, 1, 1), (2, -1, -1), (2, 2, 2)], door: [-3, -1], takes: [4, 5], gives: [4, 1], works: [-1, 4] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::HighTower,
        manner: Manner::S4Vikings,
        pictures: &S4_VIKINGS_HIGHTOWER,
        snow: false,
        door_y: 0,
        smoke: Some((0, [-14, 37])),
        yard: Some(Yard { flag: [27, -139], door: [-31, 20], goods: [35, 59] }),
        plan: Some(Plan { blocked: &[(-2, -2, -1), (-1, -2, 1), (0, -2, 2), (1, 0, 2), (2, 1, 2)], door: [0, 2], takes: [3, 6], gives: [4, 5], works: [-1, 4] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Sentry,
        manner: Manner::S4Vikings,
        pictures: &S4_VIKINGS_SENTRY,
        snow: false,
        door_y: 0,
        smoke: Some((0, [-37, -5])),
        yard: Some(Yard { flag: [20, -73], door: [-34, 23], goods: [36, 49] }),
        plan: Some(Plan { blocked: &[(-2, -1, -1), (-1, -2, 1), (0, -1, 1), (1, 0, 2), (2, 1, 1)], door: [0, 2], takes: [3, 5], gives: [4, 5], works: [-1, 3] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Skinner,
        manner: Manner::S4Vikings,
        pictures: &S4_VIKINGS_SKINNER,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [18, -58], door: [20, 7], goods: [70, 6] }),
        plan: Some(Plan { blocked: &[(-4, -2, -2), (-3, -2, 0), (-2, -2, 1), (-1, -3, 1), (0, -3, 0), (1, -1, 2), (2, 0, 2), (3, 1, 2)], door: [1, 0], takes: [4, 5], gives: [3, 0], works: [-1, 3] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Tannery,
        manner: Manner::S4Vikings,
        pictures: &S4_VIKINGS_TANNERY,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [33, -70], door: [-15, 8], goods: [-29, 62] }),
        plan: Some(Plan { blocked: &[(-5, -3, -3), (-4, -3, -2), (-3, -3, -1), (-2, -3, 1), (-1, -4, 2), (0, -3, 1), (1, -2, 1), (2, -1, 1), (3, 0, 2)], door: [1, 4], takes: [3, 5], gives: [1, 5], works: [-1, 3] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::LeatherWorks,
        manner: Manner::S4Vikings,
        pictures: &S4_VIKINGS_LEATHERWORKS,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [30, -72], door: [-19, 8], goods: [-15, 62] }),
        plan: Some(Plan { blocked: &[(-4, -3, -2), (-3, -3, -1), (-2, -3, 0), (-1, -2, 1), (0, -1, 2), (1, -1, 2), (2, 0, 2), (3, 1, 1)], door: [-2, 0], takes: [3, 4], gives: [2, 5], works: [-1, 3] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Tent,
        manner: Manner::S4Vikings,
        pictures: &S4_VIKINGS_TENT,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [35, -33], door: [54, 69], goods: [57, 83] }),
        plan: Some(Plan { blocked: &[(-3, -3, -2), (-2, -2, -1), (-1, -2, 0), (0, -2, 2), (1, -2, 2), (2, -1, 1), (3, 0, 1)], door: [3, 2], takes: [1, 4], gives: [3, 4], works: [-1, 3] }),
        stand: None,
        tips: &[],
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
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Laboratory,
        manner: Manner::S4Mayans,
        pictures: &S4_MAYANS_LABORATORY,
        snow: false,
        door_y: 0,
        smoke: Some((0, [-31, -8])),
        yard: Some(Yard { flag: [2, -111], door: [-49, 17], goods: [17, 78] }),
        plan: Some(Plan { blocked: &[(-2, -2, 0), (-1, -2, 1), (0, -2, 2), (1, -1, 2), (2, 0, 1), (3, 0, 2), (4, 1, 2), (5, 2, 2)], door: [-1, 2], takes: [-2, 3], gives: [4, 7], works: [1, 6] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::GemsMine,
        manner: Manner::S4Mayans,
        pictures: &S4_MAYANS_GEMSMINE,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [11, -104], door: [-43, 29], goods: [-41, 67] }),
        plan: Some(Plan { blocked: &[(-3, -1, -1), (-2, -2, 0), (-1, -2, 1), (0, -2, 3), (1, -2, 2), (2, 0, 3), (3, 1, 3), (4, 2, 3)], door: [-1, 2], takes: [-4, 1], gives: [1, 5], works: [-1, 4] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::DrinkFarm,
        manner: Manner::S4Mayans,
        pictures: &S4_MAYANS_DRINKFARM,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [-14, -125], door: [-36, -16], goods: [-76, -10] }),
        plan: Some(Plan { blocked: &[(-4, -3, -3), (-3, -3, -1), (-2, -2, -1), (-1, -1, -1), (2, 0, 0)], door: [-2, -1], takes: [4, 6], gives: [-4, -1], works: [-1, 4] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Storehouse,
        manner: Manner::S4Mayans,
        pictures: &S4_MAYANS_STOREHOUSE,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [2, -174], door: [37, -25], goods: [21, 14] }),
        plan: Some(Plan { blocked: &[(-7, -4, -3), (-6, -4, -2), (-5, -5, -1), (-4, -5, -3), (-4, -1, 1), (-3, -5, -3), (-3, 0, 2), (-2, -4, -3), (-2, 1, 3), (-1, 2, 3)], door: [0, -2], takes: [-2, -1], gives: [1, 1], works: [0, -1] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Headquarters,
        manner: Manner::S4Mayans,
        pictures: &S4_MAYANS_HEADQUARTERS,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [17, -109], door: [38, -3], goods: [65, 60] }),
        plan: Some(Plan { blocked: &[(-5, -3, -3), (-4, -3, -2), (-3, -4, -1), (-2, -4, 1), (-1, -4, 2), (0, -4, 3), (1, -4, 3), (2, -3, 4), (3, -1, 3), (4, 0, 2), (5, 1, 2), (6, 2, 2)], door: [5, 4], takes: [4, 6], gives: [5, 5], works: [-1, 5] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::GuardHut,
        manner: Manner::S4Mayans,
        pictures: &S4_MAYANS_GUARDHUT,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [-1, -95], door: [35, 24], goods: [0, 48] }),
        plan: Some(Plan { blocked: &[(-2, -2, 0), (-1, -2, 1), (0, -1, 1), (1, -2, 2), (2, -1, -1), (2, 1, 1)], door: [2, 2], takes: [3, 4], gives: [2, 4], works: [-1, 4] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Catapult,
        manner: Manner::S4Mayans,
        pictures: &S4_MAYANS_CATAPULT,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [-4, -98], door: [39, 33], goods: [0, 72] }),
        plan: Some(Plan { blocked: &[(-3, -2, -1), (-2, -2, 0), (-1, -3, 1), (0, -3, 2), (1, -2, 3), (2, -2, 3), (3, -1, 3), (4, 1, 3)], door: [5, 5], takes: [4, 6], gives: [3, 6], works: [-1, 4] }),
        stand: Some([-4, -14]),
        tips: &[],
    },
    Art {
        kind: Kind::Barracks,
        manner: Manner::S4Mayans,
        pictures: &S4_MAYANS_BARRACKS,
        snow: false,
        door_y: 0,
        smoke: Some((0, [-24, -120])),
        yard: Some(Yard { flag: [-26, -131], door: [-49, -5], goods: [44, 51] }),
        plan: Some(Plan { blocked: &[(-4, -3, -3), (-3, -4, -2), (-2, -3, 0), (-1, -2, 1), (0, -1, 2), (1, 2, 3), (2, 3, 3), (4, 2, 2)], door: [-2, 0], takes: [3, 5], gives: [4, 4], works: [-1, 4] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::ScoutHouse,
        manner: Manner::S4Mayans,
        pictures: &S4_MAYANS_SCOUTHOUSE,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [-41, -74], door: [-21, -13], goods: [66, 12] }),
        plan: Some(Plan { blocked: &[(-5, -3, -3), (-4, -3, -1), (-3, -3, 0), (-2, -2, 1), (-1, -2, 1), (0, -2, 1), (1, -2, 1), (2, -1, 1), (3, 1, 1)], door: [-3, -2], takes: [4, 5], gives: [3, 1], works: [-1, 3] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Arena,
        manner: Manner::S4Mayans,
        pictures: &S4_MAYANS_ARENA,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [0, -57], door: [-54, 36], goods: [36, 61] }),
        plan: Some(Plan { blocked: &[(-3, -2, -1), (-2, -3, 1), (-1, -2, -2), (-1, 0, 1), (0, -2, -2), (0, 2, 2), (1, -2, -2), (1, 2, 2), (2, -1, 0), (2, 2, 3), (3, 0, 2)], door: [-1, 3], takes: [2, 5], gives: [4, 5], works: [-1, 4] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::TrainingCamp,
        manner: Manner::S4Mayans,
        pictures: &S4_MAYANS_TRAININGCAMP,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [-25, -145], door: [-51, -19], goods: [-117, 26] }),
        plan: Some(Plan { blocked: &[(-5, -4, -3), (-4, -4, -2), (-3, -3, -1), (-2, -2, -1), (-1, -1, -1), (0, 3, 3), (1, 1, 1), (2, -2, -2), (3, -2, -2), (3, 1, 1), (4, 3, 3), (6, 2, 3)], door: [-3, -2], takes: [4, 7], gives: [-4, 2], works: [-1, 5] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::SecondBrewery,
        manner: Manner::S4Mayans,
        pictures: &S4_MAYANS_SECONDBREWERY,
        snow: false,
        door_y: 0,
        smoke: Some((0, [-6, -113])),
        yard: Some(Yard { flag: [-12, -99], door: [-47, -12], goods: [71, 18] }),
        plan: Some(Plan { blocked: &[(-4, -3, -2), (-3, -3, -1), (-2, -2, 0), (-1, -1, 0), (0, -1, 1), (1, -3, 0), (1, 2, 2), (2, 0, 0), (3, 0, 0)], door: [-2, -1], takes: [4, 5], gives: [4, 2], works: [-2, 3] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::WeavingMill,
        manner: Manner::S4Mayans,
        pictures: &S4_MAYANS_WEAVINGMILL,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [-5, -87], door: [33, 2], goods: [70, 17] }),
        plan: Some(Plan { blocked: &[(-5, -3, -3), (-4, -4, -1), (-3, -4, 0), (-2, -3, 1), (-1, -3, 2), (0, -3, 1), (1, -2, 1), (2, 0, 0)], door: [2, 1], takes: [3, 4], gives: [4, 2], works: [-2, 3] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Gamekeeper,
        manner: Manner::S4Mayans,
        pictures: &S4_MAYANS_GAMEKEEPER,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [-14, -87], door: [-38, -13], goods: [-97, 22] }),
        plan: Some(Plan { blocked: &[(-5, -4, -3), (-4, -4, -2), (-3, -4, 0), (-2, -3, 0), (-1, -2, 0), (0, -1, 1), (1, 0, 0)], door: [-2, 0], takes: [3, 5], gives: [-3, 2], works: [-1, 4] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::FerryYard,
        manner: Manner::S4Mayans,
        pictures: &S4_MAYANS_FERRYYARD,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [-10, -96], door: [-39, -20], goods: [80, 33] }),
        plan: Some(Plan { blocked: &[(-6, -4, -3), (-5, -4, -2), (-4, -4, -1), (-3, -4, 0), (-2, -3, 0), (-1, -3, 0), (0, -1, 2), (1, 1, 3), (2, 0, 1), (2, 3, 3), (6, 1, 1)], door: [-2, 0], takes: [4, 5], gives: [5, 3], works: [-3, 2] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Market,
        manner: Manner::S4Mayans,
        pictures: &S4_MAYANS_MARKET,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [-20, -140], door: [-44, -17], goods: [-104, 24] }),
        plan: Some(Plan { blocked: &[(-5, -3, -3), (-4, -4, -2), (-3, -3, -1), (-2, -2, -1), (-1, -1, -1), (0, 3, 3), (1, -3, -3), (1, 0, 0), (1, 3, 3), (2, -2, 0), (2, 3, 3), (3, 0, 3), (4, 1, 2), (5, 2, 3), (6, 3, 3)], door: [-3, -2], takes: [4, 7], gives: [-3, 2], works: [-1, 5] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Citadel,
        manner: Manner::S4Mayans,
        pictures: &S4_MAYANS_CITADEL,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [4, -117], door: [-85, 57], goods: [42, 90] }),
        plan: Some(Plan { blocked: &[(-9, -5, -4), (-8, -5, -3), (-7, -4, -3), (-6, -4, -2), (-5, -4, -1), (-4, -4, 0), (-3, -4, 1), (-2, -6, -6), (-2, -3, 2), (-1, -7, -5), (-1, -2, 1), (-1, 3, 6), (0, -6, -4), (0, -1, 1), (0, 5, 6), (1, -6, -4), (1, 1, 1), (1, 5, 7), (2, -4, -3), (2, 5, 6), (3, -3, -2), (5, 0, 4), (6, 1, 4), (7, 3, 5), (8, 3, 5), (9, 4, 5)], door: [-1, 5], takes: [2, 7], gives: [6, 8], works: [-2, 6] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Vineyard,
        manner: Manner::S4Mayans,
        pictures: &S4_MAYANS_VINEYARD,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [2, -117], door: [-83, 26], goods: [31, 59] }),
        plan: Some(Plan { blocked: &[(-4, -3, -1), (-3, -3, 0), (-2, -3, 1), (-1, -3, 2), (0, -4, 3), (1, -3, 3), (2, -3, 3), (3, -1, 2), (4, 0, 2), (5, 1, 2)], door: [-2, 3], takes: [2, 6], gives: [4, 5], works: [0, 5] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Winery,
        manner: Manner::S4Mayans,
        pictures: &S4_MAYANS_WINERY,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [-5, -121], door: [-19, 6], goods: [-7, 55] }),
        plan: Some(Plan { blocked: &[(-4, -2, -2), (-3, -2, -1), (-2, -3, 0), (-1, -1, 1), (0, -1, 2), (1, -2, -2), (1, 2, 2), (2, -2, -1), (3, -1, -1)], door: [0, 1], takes: [3, 3], gives: [2, 5], works: [-1, 4] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::GardeningCentre,
        manner: Manner::S4Mayans,
        pictures: &S4_MAYANS_GARDENINGCENTRE,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [-14, -125], door: [-35, -13], goods: [76, 10] }),
        plan: Some(Plan { blocked: &[(-4, -3, -3), (-3, -3, -1), (-2, -2, 0), (-1, -1, 0), (0, 1, 1), (1, -1, -1), (2, 0, 0), (2, 3, 3), (3, 3, 3), (5, 2, 2)], door: [-2, -1], takes: [4, 6], gives: [4, 1], works: [-1, 4] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Tailor,
        manner: Manner::S4Mayans,
        pictures: &S4_MAYANS_TAILOR,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [-8, -123], door: [-42, -11], goods: [-15, 69] }),
        plan: Some(Plan { blocked: &[(-3, -2, -1), (-2, -2, 0), (-1, -1, 0), (0, -1, 0), (1, -1, 0), (2, 0, 0), (3, 1, 1)], door: [-2, -1], takes: [3, 4], gives: [2, 5], works: [-2, 3] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::SecondCrop,
        manner: Manner::S4Mayans,
        pictures: &S4_MAYANS_SECONDCROP,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [-14, -94], door: [-43, -16], goods: [-85, -9] }),
        plan: Some(Plan { blocked: &[(-5, -4, -3), (-4, -4, -1), (-3, -4, 0), (-2, -3, 0), (-1, -2, 1), (0, -2, 0), (1, -1, -1), (2, -1, 0), (3, 0, 1), (4, 3, 3)], door: [-3, -1], takes: [4, 6], gives: [-4, -1], works: [-1, 4] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Smokery,
        manner: Manner::S4Mayans,
        pictures: &S4_MAYANS_SMOKERY,
        snow: false,
        door_y: 0,
        smoke: Some((0, [-10, -103])),
        yard: Some(Yard { flag: [-14, -92], door: [-30, -3], goods: [66, 17] }),
        plan: Some(Plan { blocked: &[(-3, -3, -2), (-2, -2, 0), (-1, -1, 0), (0, 2, 2), (1, -3, -3)], door: [-1, 0], takes: [4, 5], gives: [3, 1], works: [-1, 4] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::LianaCutter,
        manner: Manner::S4Mayans,
        pictures: &S4_MAYANS_LIANACUTTER,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [-8, -82], door: [-32, -14], goods: [66, 12] }),
        plan: Some(Plan { blocked: &[(-4, -3, -2), (-3, -3, 0), (-2, -3, 0), (-1, -2, 0), (0, 0, 0), (2, -1, 0), (3, 0, 0)], door: [-1, 0], takes: [4, 5], gives: [3, 1], works: [-1, 4] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::RareTrees,
        manner: Manner::S4Mayans,
        pictures: &S4_MAYANS_RARETREES,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [-8, -88], door: [-32, -20], goods: [-78, -9] }),
        plan: Some(Plan { blocked: &[(-5, -4, -2), (-4, -4, -1), (-3, -3, -1), (-2, -2, 0), (-1, -1, 0), (3, 3, 3)], door: [-2, -1], takes: [4, 6], gives: [-4, -1], works: [-1, 4] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::RareTreeCutter,
        manner: Manner::S4Mayans,
        pictures: &S4_MAYANS_RARETREECUTTER,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [-6, -82], door: [-31, -11], goods: [71, 11] }),
        plan: Some(Plan { blocked: &[(-4, -3, -2), (-3, -3, 0), (-2, -3, 0), (-1, -2, 1), (0, -1, 0), (1, -1, -1), (1, 2, 2), (2, -1, 0), (2, 2, 2)], door: [-2, 0], takes: [4, 5], gives: [3, 0], works: [-2, 3] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::HighTower,
        manner: Manner::S4Mayans,
        pictures: &S4_MAYANS_HIGHTOWER,
        snow: false,
        door_y: 0,
        smoke: Some((0, [-14, 37])),
        yard: Some(Yard { flag: [0, -150], door: [-31, 20], goods: [35, 59] }),
        plan: Some(Plan { blocked: &[(-2, -2, 0), (-1, -2, 1), (0, -1, 2), (1, -1, 2), (2, 0, 2)], door: [0, 3], takes: [3, 6], gives: [4, 5], works: [-1, 4] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Sentry,
        manner: Manner::S4Mayans,
        pictures: &S4_MAYANS_SENTRY,
        snow: false,
        door_y: 0,
        smoke: Some((0, [-37, -5])),
        yard: Some(Yard { flag: [0, -80], door: [-31, 20], goods: [36, 49] }),
        plan: Some(Plan { blocked: &[(-2, -1, -1), (-1, -2, 1), (0, -1, 1), (1, 0, 2), (2, 1, 1)], door: [0, 2], takes: [3, 5], gives: [4, 5], works: [-1, 3] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Cook,
        manner: Manner::S4Mayans,
        pictures: &S4_MAYANS_COOK,
        snow: false,
        door_y: 0,
        smoke: Some((0, [-41, 2])),
        yard: Some(Yard { flag: [-9, -85], door: [-28, -4], goods: [68, 18] }),
        plan: Some(Plan { blocked: &[(-4, -3, -2), (-3, -4, 0), (-2, -3, 0), (-1, -2, 0), (0, -2, 0), (1, -3, 1), (2, -2, 1), (3, -1, 1), (4, 0, 2), (5, 2, 2)], door: [-3, -1], takes: [4, 6], gives: [4, 2], works: [-1, 4] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::GoldSmelter,
        manner: Manner::S4Mayans,
        pictures: &S4_MAYANS_GOLDSMELTER,
        snow: false,
        door_y: 0,
        smoke: Some((0, [-37, -18])),
        yard: Some(Yard { flag: [-12, -128], door: [-40, -16], goods: [76, 12] }),
        plan: Some(Plan { blocked: &[(-4, -3, -2), (-3, -3, -1), (-2, -2, 0), (-1, -1, 0), (0, -3, -3), (1, -3, -1), (2, -1, 0)], door: [-2, -1], takes: [4, 5], gives: [4, 1], works: [-1, 4] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::StoneWorkshop,
        manner: Manner::S4Mayans,
        pictures: &S4_MAYANS_STONEWORKSHOP,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [-12, -93], door: [-42, -13], goods: [73, 12] }),
        plan: Some(Plan { blocked: &[(-3, -3, -1), (-2, -2, 0), (-1, -2, 0), (0, -2, 0), (1, -1, -1), (1, 2, 2), (2, 2, 2)], door: [-3, -2], takes: [4, 5], gives: [4, 1], works: [-1, 4] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Skinner,
        manner: Manner::S4Mayans,
        pictures: &S4_MAYANS_SKINNER,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [0, -88], door: [31, 5], goods: [68, 5] }),
        plan: Some(Plan { blocked: &[(-3, -2, -1), (-2, -2, 0), (-1, -2, 1), (0, -2, 1), (1, -1, 0), (2, 0, 1)], door: [2, 1], takes: [3, 4], gives: [3, 0], works: [0, 4] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Tannery,
        manner: Manner::S4Mayans,
        pictures: &S4_MAYANS_TANNERY,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [-5, -103], door: [-19, 6], goods: [-14, 70] }),
        plan: Some(Plan { blocked: &[(-4, -2, -2), (-3, -2, -1), (-2, -3, 0), (-1, -1, 2), (0, -3, -3), (0, 0, 2), (1, -3, -2), (1, 1, 2), (2, -1, 2), (3, 0, 0)], door: [-1, 0], takes: [3, 5], gives: [2, 5], works: [0, 4] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::LeatherWorks,
        manner: Manner::S4Mayans,
        pictures: &S4_MAYANS_LEATHERWORKS,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [0, -101], door: [-15, 10], goods: [-36, 47] }),
        plan: Some(Plan { blocked: &[(-3, -2, -1), (-2, -2, 0), (-1, -3, 2), (0, -3, 2), (1, 3, 3)], door: [0, 1], takes: [2, 3], gives: [0, 3], works: [-1, 2] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Tent,
        manner: Manner::S4Mayans,
        pictures: &S4_MAYANS_TENT,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [-3, -72], door: [54, 70], goods: [54, 85] }),
        plan: Some(Plan { blocked: &[(-3, -2, -1), (-2, -2, 0), (-1, -2, 1), (0, -2, 2), (1, -2, 2), (2, -1, 2), (3, 1, 1)], door: [3, 2], takes: [2, 5], gives: [4, 5], works: [0, 4] }),
        stand: None,
        tips: &[],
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
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Laboratory,
        manner: Manner::S4Trojans,
        pictures: &S4_TROJANS_LABORATORY,
        snow: false,
        door_y: 0,
        smoke: Some((0, [76, -77])),
        yard: Some(Yard { flag: [-5, -84], door: [-17, 20], goods: [36, 70] }),
        plan: Some(Plan { blocked: &[(-2, -2, 1), (-1, -2, 3), (0, -3, 4), (1, -2, 4), (2, 0, 3), (3, 3, 4)], door: [1, 3], takes: [-1, 4], gives: [4, 5], works: [2, 5] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::GemsMine,
        manner: Manner::S4Trojans,
        pictures: &S4_TROJANS_GEMSMINE,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [-3, -147], door: [-35, 23], goods: [-36, 69] }),
        plan: Some(Plan { blocked: &[(-5, -3, -3), (-4, -3, -1), (-3, -2, -1), (-2, -1, -1), (-1, -2, 3), (0, -3, 3), (1, -2, 4), (2, -1, 4), (3, -1, -1), (3, 1, 1), (3, 3, 4)], door: [0, 3], takes: [-3, 2], gives: [1, 5], works: [-1, 5] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Storehouse,
        manner: Manner::S4Trojans,
        pictures: &S4_TROJANS_STOREHOUSE,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [93, -100], door: [40, -26], goods: [21, 14] }),
        plan: Some(Plan { blocked: &[(-7, -4, -3), (-6, -4, -1), (-5, -4, 1), (-4, -4, 2), (-3, -4, -3), (-3, -1, 3), (-2, -4, -4), (-2, 1, 3), (-1, 2, 3), (0, 3, 3)], door: [1, -1], takes: [-2, -1], gives: [1, 1], works: [0, -1] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Headquarters,
        manner: Manner::S4Trojans,
        pictures: &S4_TROJANS_HEADQUARTERS,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [-20, -140], door: [76, 22], goods: [67, 57] }),
        plan: Some(Plan { blocked: &[(-5, -3, -3), (-4, -4, -1), (-3, -3, 0), (-2, -3, 1), (-1, -4, 2), (0, -4, 3), (1, -3, -3), (1, 1, 4), (2, -3, -2), (2, 2, 4), (3, 3, 4)], door: [5, 3], takes: [4, 5], gives: [5, 5], works: [-1, 4] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::GuardHut,
        manner: Manner::S4Trojans,
        pictures: &S4_TROJANS_GUARDHUT,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [24, -61], door: [41, 30], goods: [-12, 60] }),
        plan: Some(Plan { blocked: &[(-2, -1, -1), (-1, -2, 1), (0, -1, 2), (1, -1, 2), (2, -1, 2), (3, 1, 1)], door: [3, 3], takes: [3, 5], gives: [2, 5], works: [-1, 4] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Catapult,
        manner: Manner::S4Trojans,
        pictures: &S4_TROJANS_CATAPULT,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [-5, -120], door: [53, 35], goods: [0, 72] }),
        plan: Some(Plan { blocked: &[(-3, -2, -1), (-2, -3, 0), (-1, -3, 1), (0, -2, 2), (1, -2, 3), (2, -2, 3), (3, -1, 3), (4, 1, 3)], door: [4, 3], takes: [4, 6], gives: [3, 6], works: [-1, 5] }),
        stand: Some([-5, -13]),
        tips: &[],
    },
    Art {
        kind: Kind::Barracks,
        manner: Manner::S4Trojans,
        pictures: &S4_TROJANS_BARRACKS,
        snow: false,
        door_y: 0,
        smoke: Some((0, [-24, -120])),
        yard: Some(Yard { flag: [15, -77], door: [-49, -5], goods: [44, 51] }),
        plan: Some(Plan { blocked: &[(-4, -4, -2), (-3, -4, -1), (-2, -4, 0), (-1, -2, 1), (0, -1, 2), (1, 0, 4), (2, 2, 3), (4, 2, 2)], door: [-2, 0], takes: [3, 5], gives: [4, 4], works: [-1, 4] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::ScoutHouse,
        manner: Manner::S4Trojans,
        pictures: &S4_TROJANS_SCOUTHOUSE,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [-41, -76], door: [-21, -13], goods: [66, 12] }),
        plan: Some(Plan { blocked: &[(-5, -2, -2), (-4, -2, -1), (-3, -3, 0), (-2, -3, 0), (-1, -2, 0), (0, -2, 0), (1, -2, 1), (2, -1, 1), (3, 1, 1)], door: [-3, -4], takes: [4, 5], gives: [3, 1], works: [-1, 3] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Arena,
        manner: Manner::S4Trojans,
        pictures: &S4_TROJANS_ARENA,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [0, -57], door: [-54, 36], goods: [36, 61] }),
        plan: Some(Plan { blocked: &[(-3, -2, -1), (-2, -3, 1), (-1, -2, -2), (-1, 0, 1), (0, -2, -2), (0, 2, 2), (1, -2, -2), (1, 2, 2), (2, -1, 0), (2, 2, 3), (3, 0, 2)], door: [-1, 3], takes: [2, 5], gives: [4, 5], works: [-1, 4] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::TrainingCamp,
        manner: Manner::S4Trojans,
        pictures: &S4_TROJANS_TRAININGCAMP,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [13, -91], door: [-51, -19], goods: [-117, 26] }),
        plan: Some(Plan { blocked: &[(-6, -4, -4), (-5, -4, -3), (-4, -5, -2), (-3, -4, 0), (-2, -3, 0), (-1, -2, -1), (0, 3, 3), (1, 1, 1), (2, -2, -2), (3, -2, -2), (3, 1, 1), (4, 3, 3), (6, 2, 3), (7, 3, 3)], door: [-3, -1], takes: [4, 7], gives: [-4, 2], works: [-1, 5] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::ArmorSmithy,
        manner: Manner::S4Trojans,
        pictures: &S4_TROJANS_ARMORSMITHY,
        snow: false,
        door_y: 0,
        smoke: Some((0, [-9, -115])),
        yard: Some(Yard { flag: [31, -75], door: [35, -2], goods: [78, 16] }),
        plan: Some(Plan { blocked: &[(-5, -3, -3), (-4, -3, -2), (-3, -3, -1), (-2, -3, 1), (-1, -2, 1), (0, -3, 1), (1, -2, -1), (3, 2, 2)], door: [2, 0], takes: [4, 5], gives: [4, 1], works: [-2, 3] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::WeavingMill,
        manner: Manner::S4Trojans,
        pictures: &S4_TROJANS_WEAVINGMILL,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [29, -72], door: [33, 2], goods: [70, 17] }),
        plan: Some(Plan { blocked: &[(-5, -3, -2), (-4, -3, -1), (-3, -3, 0), (-2, -4, 1), (-1, -3, 1), (0, -3, 1), (1, -2, 1), (2, -1, 0)], door: [2, 1], takes: [3, 4], gives: [4, 2], works: [-2, 3] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::FerryYard,
        manner: Manner::S4Trojans,
        pictures: &S4_TROJANS_FERRYYARD,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [18, -85], door: [-39, -20], goods: [80, 33] }),
        plan: Some(Plan { blocked: &[(-5, -3, -3), (-4, -4, -1), (-3, -4, 0), (-2, -2, 0), (-1, -1, 0), (0, 2, 2), (1, 2, 3), (2, 0, 1), (6, 1, 1)], door: [-2, -1], takes: [4, 5], gives: [5, 3], works: [-3, 2] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Market,
        manner: Manner::S4Trojans,
        pictures: &S4_TROJANS_MARKET,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [17, -86], door: [-44, -17], goods: [-104, 24] }),
        plan: Some(Plan { blocked: &[(-6, -4, -4), (-5, -4, -3), (-4, -4, -1), (-3, -4, 0), (-2, -3, 0), (-1, -1, 0), (0, 3, 3), (1, -3, -3), (1, 0, 0), (1, 3, 3), (2, -2, 0), (2, 3, 3), (3, 0, 3), (4, 1, 2), (5, 2, 3), (6, 3, 3)], door: [-2, -1], takes: [4, 7], gives: [-3, 2], works: [-1, 5] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Vineyard,
        manner: Manner::S4Trojans,
        pictures: &S4_TROJANS_VINEYARD,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [30, -65], door: [31, -2], goods: [48, 25] }),
        plan: Some(Plan { blocked: &[(-4, -2, -2), (-3, -3, -1), (-2, -3, 1), (-1, -3, 2), (0, -3, 0), (1, -3, 0), (2, -3, 1), (3, -2, 0), (4, -1, 0)], door: [1, 0], takes: [2, 4], gives: [3, 2], works: [1, 5] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Winery,
        manner: Manner::S4Trojans,
        pictures: &S4_TROJANS_WINERY,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [31, -68], door: [-17, 7], goods: [-12, 72] }),
        plan: Some(Plan { blocked: &[(-4, -3, -2), (-3, -3, -1), (-2, -3, 1), (-1, -2, 1), (0, -4, -4), (0, -2, 2), (1, -2, -2), (1, 1, 2), (2, -1, -1), (3, 0, 0)], door: [0, 1], takes: [3, 5], gives: [2, 5], works: [-1, 4] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Outpost,
        manner: Manner::S4Trojans,
        pictures: &S4_TROJANS_OUTPOST,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [-27, -123], door: [-53, -2], goods: [46, 53] }),
        plan: Some(Plan { blocked: &[(-3, -3, -2), (-2, -3, 0), (-1, -3, 1), (0, -1, 2), (1, 1, 3), (2, 2, 3), (3, 2, 3), (4, 2, 2)], door: [-2, 0], takes: [3, 6], gives: [4, 4], works: [-1, 4] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::SecondCrop,
        manner: Manner::S4Trojans,
        pictures: &S4_TROJANS_SECONDCROP,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [14, -82], door: [-43, -16], goods: [-85, -9] }),
        plan: Some(Plan { blocked: &[(-5, -3, -2), (-4, -4, -1), (-3, -4, 0), (-2, -3, 0), (-1, -2, 0), (0, -2, -1), (1, -2, -1), (2, -2, 0), (3, -1, 1), (3, 3, 3), (4, 3, 3)], door: [-3, -1], takes: [4, 6], gives: [-4, -1], works: [-1, 4] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Smokery,
        manner: Manner::S4Trojans,
        pictures: &S4_TROJANS_SMOKERY,
        snow: false,
        door_y: 0,
        smoke: Some((0, [-10, -103])),
        yard: Some(Yard { flag: [18, -72], door: [-30, -3], goods: [66, 17] }),
        plan: Some(Plan { blocked: &[(-4, -3, -2), (-3, -3, -1), (-2, -3, 0), (-1, -2, 1), (0, -1, 0), (0, 2, 2)], door: [-1, 1], takes: [4, 5], gives: [3, 1], works: [-1, 4] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::FishBreeder,
        manner: Manner::S4Trojans,
        pictures: &S4_TROJANS_FISHBREEDER,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [18, -81], door: [-35, -18], goods: [76, 10] }),
        plan: Some(Plan { blocked: &[(-5, -3, -3), (-4, -3, -2), (-3, -3, 0), (-2, -2, 0), (-1, -1, 0), (0, -1, -1), (1, -2, -2), (1, 0, 0)], door: [-2, -1], takes: [4, 6], gives: [4, 1], works: [-1, 4] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::SpiderFarm,
        manner: Manner::S4Trojans,
        pictures: &S4_TROJANS_SPIDERFARM,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [23, -75], door: [-31, -9], goods: [68, 14] }),
        plan: Some(Plan { blocked: &[(-5, -3, -2), (-4, -3, -1), (-3, -3, 0), (-2, -3, 1), (-1, -2, 0), (0, -1, 0), (1, 0, 0)], door: [-2, 0], takes: [3, 4], gives: [3, 1], works: [-2, 3] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::GoldSpinner,
        manner: Manner::S4Trojans,
        pictures: &S4_TROJANS_GOLDSPINNER,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [28, -74], door: [-43, -12], goods: [70, 15] }),
        plan: Some(Plan { blocked: &[(-4, -3, -2), (-3, -3, -1), (-2, -3, 1), (-1, -2, 1), (0, -1, 1)], door: [-2, 0], takes: [3, 4], gives: [4, 2], works: [-2, 3] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::HighTower,
        manner: Manner::S4Trojans,
        pictures: &S4_TROJANS_HIGHTOWER,
        snow: false,
        door_y: 0,
        smoke: Some((0, [-14, 37])),
        yard: Some(Yard { flag: [0, -152], door: [-31, 20], goods: [35, 59] }),
        plan: Some(Plan { blocked: &[(-2, -1, -1), (-1, -2, 1), (0, -1, 2), (1, 0, 2), (2, 1, 2)], door: [0, 2], takes: [3, 6], gives: [4, 5], works: [-1, 4] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Skinner,
        manner: Manner::S4Trojans,
        pictures: &S4_TROJANS_SKINNER,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [14, -62], door: [18, 4], goods: [68, 7] }),
        plan: Some(Plan { blocked: &[(-3, -2, -1), (-2, -2, 0), (-1, -4, 1), (0, -3, 0), (1, -1, 1), (2, -2, 0), (2, 2, 2), (3, -1, -1), (3, 2, 2)], door: [1, 0], takes: [3, 5], gives: [3, 0], works: [-1, 4] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Tannery,
        manner: Manner::S4Trojans,
        pictures: &S4_TROJANS_TANNERY,
        snow: false,
        door_y: 0,
        smoke: Some((0, [-78, -30])),
        yard: Some(Yard { flag: [28, -69], door: [-19, 6], goods: [-15, 72] }),
        plan: Some(Plan { blocked: &[(-5, -3, -2), (-4, -3, -1), (-3, -3, 0), (-2, -3, 1), (-1, -3, 1), (0, -3, 1), (1, -2, 0), (2, -2, 0), (3, 0, 1), (4, 1, 1)], door: [1, 2], takes: [3, 5], gives: [2, 6], works: [0, 4] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::LeatherWorks,
        manner: Manner::S4Trojans,
        pictures: &S4_TROJANS_LEATHERWORKS,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [30, -69], door: [-17, 7], goods: [-39, 49] }),
        plan: Some(Plan { blocked: &[(-4, -3, -2), (-3, -3, 0), (-2, -3, 1), (-1, -3, 1), (0, -3, 1), (1, -2, -2), (1, 2, 2), (2, -1, -1)], door: [0, 1], takes: [2, 3], gives: [0, 4], works: [-2, 2] }),
        stand: None,
        tips: &[],
    },
    Art {
        kind: Kind::Tent,
        manner: Manner::S4Trojans,
        pictures: &S4_TROJANS_TENT,
        snow: false,
        door_y: 0,
        smoke: None,
        yard: Some(Yard { flag: [0, -73], door: [45, 63], goods: [49, 77] }),
        plan: Some(Plan { blocked: &[(-2, -2, 0), (-1, -2, 1), (0, -1, 2), (1, -3, 2), (2, -1, 2), (3, -1, 0), (4, 0, 0)], door: [3, 3], takes: [1, 5], gives: [3, 5], works: [-1, 4] }),
        stand: None,
        tips: &[],
    },
];

/// For each crop its stages, each with its shadow.
#[rustfmt::skip]
pub static FIELDS: [[Picture; 12]; 2] = [
    [
        Picture::new(include_bytes!("../pictures/fields/vine-grow0.png"), [9, 25], false),
        Picture::new(include_bytes!("../pictures/fields/vine-grow0-shadow.png"), [5, 10], true),
        Picture::new(include_bytes!("../pictures/fields/vine-grow1.png"), [11, 25], false),
        Picture::new(include_bytes!("../pictures/fields/vine-grow1-shadow.png"), [5, 10], true),
        Picture::new(include_bytes!("../pictures/fields/vine-grow2.png"), [14, 27], false),
        Picture::new(include_bytes!("../pictures/fields/vine-grow2-shadow.png"), [5, 10], true),
        Picture::new(include_bytes!("../pictures/fields/vine-grow3.png"), [14, 28], false),
        Picture::new(include_bytes!("../pictures/fields/vine-grow3-shadow.png"), [5, 10], true),
        Picture::new(include_bytes!("../pictures/fields/vine-ripe.png"), [14, 28], false),
        Picture::new(include_bytes!("../pictures/fields/vine-ripe-shadow.png"), [8, 10], true),
        Picture::new(include_bytes!("../pictures/fields/vine-harvested.png"), [11, 25], false),
        Picture::new(include_bytes!("../pictures/fields/vine-harvested-shadow.png"), [5, 10], true),
    ],
    [
        Picture::new(include_bytes!("../pictures/fields/barley-grow0.png"), [9, 7], false),
        Picture::new(include_bytes!("../pictures/fields/barley-grow0-shadow.png"), [4, 7], true),
        Picture::new(include_bytes!("../pictures/fields/barley-grow1.png"), [9, 11], false),
        Picture::new(include_bytes!("../pictures/fields/barley-grow1-shadow.png"), [-4, 5], true),
        Picture::new(include_bytes!("../pictures/fields/barley-grow2.png"), [12, 23], false),
        Picture::new(include_bytes!("../pictures/fields/barley-grow2-shadow.png"), [-4, 11], true),
        Picture::new(include_bytes!("../pictures/fields/barley-grow3.png"), [14, 27], false),
        Picture::new(include_bytes!("../pictures/fields/barley-grow3-shadow.png"), [-4, 13], true),
        Picture::new(include_bytes!("../pictures/fields/barley-ripe.png"), [15, 25], false),
        Picture::new(include_bytes!("../pictures/fields/barley-ripe-shadow.png"), [-4, 14], true),
        Picture::new(include_bytes!("../pictures/fields/barley-harvested.png"), [9, 8], false),
        Picture::new(include_bytes!("../pictures/fields/barley-harvested-shadow.png"), [4, 7], true),
    ],
];
