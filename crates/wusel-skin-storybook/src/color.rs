// SPDX-License-Identifier: GPL-3.0-or-later
//! The paper there is in the drawer.

pub type Rgb = [u8; 3];

const fn c(v: u32) -> Rgb {
    [(v >> 16) as u8, (v >> 8) as u8, v as u8]
}

pub const INK: Rgb = c(0x17232e);
pub const PAPER: Rgb = c(0xf5ecd8);
pub const WHITE: Rgb = c(0xffffff);
pub const CREAM: Rgb = c(0xfbf8ef);
pub const SLIP: Rgb = c(0xe2d5b6);
pub const PALE: Rgb = c(0xd3cebf);
pub const SEA: [Rgb; 5] = [c(0x123a50), c(0x195069), c(0x23697f), c(0x3a8c97), c(0x74b9b0)];
pub const SAND: Rgb = c(0xecd59d);
pub const GRASS: [Rgb; 4] = [c(0xa9bb4e), c(0x8aa840), c(0x6d9239), c(0x4f7a35)];
pub const LEAF: Rgb = c(0x38612a);
pub const WOOD: Rgb = c(0x2f5b3c);
pub const DESERT: [Rgb; 2] = [c(0xeabb63), c(0xd99a43)];
pub const ROCK: [Rgb; 3] = [c(0xb9a48a), c(0x95816d), c(0x71635a)];
pub const SNOW: [Rgb; 3] = [c(0xf4f6f1), c(0xcfdde2), c(0xa9c3cf)];
pub const RED: [Rgb; 3] = [c(0xc0392b), c(0x932b26), c(0x6d2123)];
pub const GOLD: [Rgb; 2] = [c(0xf7b52c), c(0xd58d1c)];
pub const CORAL: Rgb = c(0xe4724e);
pub const PLUM: [Rgb; 2] = [c(0x5b3c60), c(0x3d2a45)];
pub const STONE: [Rgb; 3] = [c(0xe4dccb), c(0xc2b7a3), c(0x988d7d)];
pub const SLATE: Rgb = c(0x4a4f50);
