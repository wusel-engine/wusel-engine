// SPDX-License-Identifier: GPL-3.0-or-later

//! Written by `art/pointers/pointers.py`.

/// How large one is, and all of them.
pub static SHEETS: [(u32, &[u8]); 5] = [
    (40, include_bytes!("../pointers/40.png")),
    (60, include_bytes!("../pointers/60.png")),
    (80, include_bytes!("../pointers/80.png")),
    (120, include_bytes!("../pointers/120.png")),
    (160, include_bytes!("../pointers/160.png")),
];

/// The point that clicks, in hundredths of the usual size's pixels.
pub static POINTS: [[u32; 2]; 24] = [
    [190, 190], // arrow
    [233, 233], // hand
    [1810, 1810], // scroll
    [190, 190], // attack
    [190, 190], // build
    [190, 190], // move
    [190, 190], // patrol
    [190, 190], // way
    [190, 190], // area
    [190, 190], // dig
    [190, 190], // geologist
    [190, 190], // gardener
    [190, 190], // sabotage
    [190, 190], // steal
    [1810, 1810], // magic
    [190, 190], // trade
    [190, 190], // cart
    [190, 190], // ship
    [190, 190], // enter
    [190, 190], // forbidden
    [1810, 1810], // look
    [1810, 1810], // wait
    [1810, 1810], // paused
    [190, 190], // road
];
