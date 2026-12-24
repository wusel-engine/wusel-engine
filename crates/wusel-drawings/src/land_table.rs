// SPDX-License-Identifier: GPL-3.0-or-later

//! Written by `art/buildings/pack.py`.

use crate::Picture;

#[rustfmt::skip]
static BLACKROOT: [Picture; 10] = [
    Picture::new(include_bytes!("../pictures/land/blackroot0.png"), [33, 11], false),
    Picture::new(include_bytes!("../pictures/land/blackroot0-shadow.png"), [24, 10], true),
    Picture::new(include_bytes!("../pictures/land/blackroot1.png"), [32, 14], false),
    Picture::new(include_bytes!("../pictures/land/blackroot1-shadow.png"), [18, 10], true),
    Picture::new(include_bytes!("../pictures/land/blackroot2.png"), [34, 15], false),
    Picture::new(include_bytes!("../pictures/land/blackroot2-shadow.png"), [31, 9], true),
    Picture::new(include_bytes!("../pictures/land/blackroot3.png"), [36, 18], false),
    Picture::new(include_bytes!("../pictures/land/blackroot3-shadow.png"), [33, 9], true),
    Picture::new(include_bytes!("../pictures/land/blackroot4.png"), [33, 10], false),
    Picture::new(include_bytes!("../pictures/land/blackroot4-shadow.png"), [0, 0], true),
];

#[rustfmt::skip]
static CASSAVA: [Picture; 10] = [
    Picture::new(include_bytes!("../pictures/land/cassava0.png"), [29, 12], false),
    Picture::new(include_bytes!("../pictures/land/cassava0-shadow.png"), [26, 10], true),
    Picture::new(include_bytes!("../pictures/land/cassava1.png"), [28, 16], false),
    Picture::new(include_bytes!("../pictures/land/cassava1-shadow.png"), [25, 11], true),
    Picture::new(include_bytes!("../pictures/land/cassava2.png"), [28, 19], false),
    Picture::new(include_bytes!("../pictures/land/cassava2-shadow.png"), [22, 10], true),
    Picture::new(include_bytes!("../pictures/land/cassava3.png"), [30, 21], false),
    Picture::new(include_bytes!("../pictures/land/cassava3-shadow.png"), [25, 9], true),
    Picture::new(include_bytes!("../pictures/land/cassava4.png"), [28, 11], false),
    Picture::new(include_bytes!("../pictures/land/cassava4-shadow.png"), [25, 9], true),
];

#[rustfmt::skip]
static COCOA: [Picture; 8] = [
    Picture::new(include_bytes!("../pictures/land/cocoa0.png"), [3, 6], false),
    Picture::new(include_bytes!("../pictures/land/cocoa0-shadow.png"), [1, 1], true),
    Picture::new(include_bytes!("../pictures/land/cocoa1.png"), [9, 17], false),
    Picture::new(include_bytes!("../pictures/land/cocoa1-shadow.png"), [5, 3], true),
    Picture::new(include_bytes!("../pictures/land/cocoa2.png"), [14, 30], false),
    Picture::new(include_bytes!("../pictures/land/cocoa2-shadow.png"), [7, 5], true),
    Picture::new(include_bytes!("../pictures/land/cocoa3.png"), [19, 36], false),
    Picture::new(include_bytes!("../pictures/land/cocoa3-shadow.png"), [9, 6], true),
];

#[rustfmt::skip]
static POND: [Picture; 6] = [
    Picture::new(include_bytes!("../pictures/land/pond0.png"), [24, 11], false),
    Picture::new(include_bytes!("../pictures/land/pond0-shadow.png"), [22, 2], true),
    Picture::new(include_bytes!("../pictures/land/pond1.png"), [24, 11], false),
    Picture::new(include_bytes!("../pictures/land/pond1-shadow.png"), [22, 2], true),
    Picture::new(include_bytes!("../pictures/land/pond2.png"), [24, 16], false),
    Picture::new(include_bytes!("../pictures/land/pond2-shadow.png"), [22, 8], true),
];

#[rustfmt::skip]
static DIKE: [Picture; 2] = [
    Picture::new(include_bytes!("../pictures/land/dike0.png"), [23, 11], false),
    Picture::new(include_bytes!("../pictures/land/dike0-shadow.png"), [18, 8], true),
];

#[rustfmt::skip]
static BLUEBERRY: [Picture; 8] = [
    Picture::new(include_bytes!("../pictures/land/blueberry0.png"), [12, 10], false),
    Picture::new(include_bytes!("../pictures/land/blueberry0-shadow.png"), [5, 7], true),
    Picture::new(include_bytes!("../pictures/land/blueberry1.png"), [15, 13], false),
    Picture::new(include_bytes!("../pictures/land/blueberry1-shadow.png"), [5, 7], true),
    Picture::new(include_bytes!("../pictures/land/blueberry2.png"), [18, 18], false),
    Picture::new(include_bytes!("../pictures/land/blueberry2-shadow.png"), [16, 8], true),
    Picture::new(include_bytes!("../pictures/land/blueberry3.png"), [21, 20], false),
    Picture::new(include_bytes!("../pictures/land/blueberry3-shadow.png"), [18, 8], true),
];

#[rustfmt::skip]
static CURRANTBLACK: [Picture; 8] = [
    Picture::new(include_bytes!("../pictures/land/currantblack0.png"), [13, 11], false),
    Picture::new(include_bytes!("../pictures/land/currantblack0-shadow.png"), [8, 7], true),
    Picture::new(include_bytes!("../pictures/land/currantblack1.png"), [15, 15], false),
    Picture::new(include_bytes!("../pictures/land/currantblack1-shadow.png"), [9, 8], true),
    Picture::new(include_bytes!("../pictures/land/currantblack2.png"), [17, 19], false),
    Picture::new(include_bytes!("../pictures/land/currantblack2-shadow.png"), [12, 8], true),
    Picture::new(include_bytes!("../pictures/land/currantblack3.png"), [19, 22], false),
    Picture::new(include_bytes!("../pictures/land/currantblack3-shadow.png"), [16, 9], true),
];

#[rustfmt::skip]
static CURRANTRED: [Picture; 8] = [
    Picture::new(include_bytes!("../pictures/land/currantred0.png"), [14, 10], false),
    Picture::new(include_bytes!("../pictures/land/currantred0-shadow.png"), [9, 6], true),
    Picture::new(include_bytes!("../pictures/land/currantred1.png"), [15, 14], false),
    Picture::new(include_bytes!("../pictures/land/currantred1-shadow.png"), [8, 7], true),
    Picture::new(include_bytes!("../pictures/land/currantred2.png"), [17, 18], false),
    Picture::new(include_bytes!("../pictures/land/currantred2-shadow.png"), [15, 7], true),
    Picture::new(include_bytes!("../pictures/land/currantred3.png"), [20, 20], false),
    Picture::new(include_bytes!("../pictures/land/currantred3-shadow.png"), [14, 8], true),
];

#[rustfmt::skip]
static HACKBERRY: [Picture; 8] = [
    Picture::new(include_bytes!("../pictures/land/hackberry0.png"), [12, 12], false),
    Picture::new(include_bytes!("../pictures/land/hackberry0-shadow.png"), [8, 8], true),
    Picture::new(include_bytes!("../pictures/land/hackberry1.png"), [15, 16], false),
    Picture::new(include_bytes!("../pictures/land/hackberry1-shadow.png"), [13, 9], true),
    Picture::new(include_bytes!("../pictures/land/hackberry2.png"), [18, 18], false),
    Picture::new(include_bytes!("../pictures/land/hackberry2-shadow.png"), [16, 9], true),
    Picture::new(include_bytes!("../pictures/land/hackberry3.png"), [21, 22], false),
    Picture::new(include_bytes!("../pictures/land/hackberry3-shadow.png"), [18, 10], true),
];

#[rustfmt::skip]
static JUNIPER: [Picture; 8] = [
    Picture::new(include_bytes!("../pictures/land/juniper0.png"), [13, 11], false),
    Picture::new(include_bytes!("../pictures/land/juniper0-shadow.png"), [9, 5], true),
    Picture::new(include_bytes!("../pictures/land/juniper1.png"), [14, 16], false),
    Picture::new(include_bytes!("../pictures/land/juniper1-shadow.png"), [8, 6], true),
    Picture::new(include_bytes!("../pictures/land/juniper2.png"), [16, 22], false),
    Picture::new(include_bytes!("../pictures/land/juniper2-shadow.png"), [7, 7], true),
    Picture::new(include_bytes!("../pictures/land/juniper3.png"), [17, 26], false),
    Picture::new(include_bytes!("../pictures/land/juniper3-shadow.png"), [7, 8], true),
];

#[rustfmt::skip]
static RASPBERRY: [Picture; 8] = [
    Picture::new(include_bytes!("../pictures/land/raspberry0.png"), [12, 13], false),
    Picture::new(include_bytes!("../pictures/land/raspberry0-shadow.png"), [6, 7], true),
    Picture::new(include_bytes!("../pictures/land/raspberry1.png"), [15, 16], false),
    Picture::new(include_bytes!("../pictures/land/raspberry1-shadow.png"), [4, 8], true),
    Picture::new(include_bytes!("../pictures/land/raspberry2.png"), [17, 21], false),
    Picture::new(include_bytes!("../pictures/land/raspberry2-shadow.png"), [13, 9], true),
    Picture::new(include_bytes!("../pictures/land/raspberry3.png"), [19, 23], false),
    Picture::new(include_bytes!("../pictures/land/raspberry3-shadow.png"), [14, 7], true),
];

#[rustfmt::skip]
static SEABUCKTHORN: [Picture; 8] = [
    Picture::new(include_bytes!("../pictures/land/seabuckthorn0.png"), [13, 11], false),
    Picture::new(include_bytes!("../pictures/land/seabuckthorn0-shadow.png"), [8, 7], true),
    Picture::new(include_bytes!("../pictures/land/seabuckthorn1.png"), [15, 15], false),
    Picture::new(include_bytes!("../pictures/land/seabuckthorn1-shadow.png"), [9, 8], true),
    Picture::new(include_bytes!("../pictures/land/seabuckthorn2.png"), [17, 20], false),
    Picture::new(include_bytes!("../pictures/land/seabuckthorn2-shadow.png"), [9, 9], true),
    Picture::new(include_bytes!("../pictures/land/seabuckthorn3.png"), [19, 23], false),
    Picture::new(include_bytes!("../pictures/land/seabuckthorn3-shadow.png"), [16, 9], true),
];

#[rustfmt::skip]
static STINKTREE: [Picture; 8] = [
    Picture::new(include_bytes!("../pictures/land/stinktree0.png"), [12, 14], false),
    Picture::new(include_bytes!("../pictures/land/stinktree0-shadow.png"), [7, 7], true),
    Picture::new(include_bytes!("../pictures/land/stinktree1.png"), [14, 21], false),
    Picture::new(include_bytes!("../pictures/land/stinktree1-shadow.png"), [7, 9], true),
    Picture::new(include_bytes!("../pictures/land/stinktree2.png"), [17, 26], false),
    Picture::new(include_bytes!("../pictures/land/stinktree2-shadow.png"), [10, 10], true),
    Picture::new(include_bytes!("../pictures/land/stinktree3.png"), [19, 32], false),
    Picture::new(include_bytes!("../pictures/land/stinktree3-shadow.png"), [12, 15], true),
];

#[rustfmt::skip]
static STRAWBERRY: [Picture; 8] = [
    Picture::new(include_bytes!("../pictures/land/strawberry0.png"), [14, 8], false),
    Picture::new(include_bytes!("../pictures/land/strawberry0-shadow.png"), [7, 5], true),
    Picture::new(include_bytes!("../pictures/land/strawberry1.png"), [17, 9], false),
    Picture::new(include_bytes!("../pictures/land/strawberry1-shadow.png"), [16, 6], true),
    Picture::new(include_bytes!("../pictures/land/strawberry2.png"), [19, 11], false),
    Picture::new(include_bytes!("../pictures/land/strawberry2-shadow.png"), [3, 6], true),
    Picture::new(include_bytes!("../pictures/land/strawberry3.png"), [22, 13], false),
    Picture::new(include_bytes!("../pictures/land/strawberry3-shadow.png"), [9, 6], true),
];

/// For each thing its stages, each with its shadow.
pub static LAND: [&[Picture]; 14] = [
    &BLACKROOT,
    &CASSAVA,
    &COCOA,
    &POND,
    &DIKE,
    &BLUEBERRY,
    &CURRANTBLACK,
    &CURRANTRED,
    &HACKBERRY,
    &JUNIPER,
    &RASPBERRY,
    &SEABUCKTHORN,
    &STINKTREE,
    &STRAWBERRY,
];
