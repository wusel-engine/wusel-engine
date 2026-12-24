// Copyright (C) 2002-2026 by the Widelands Development Team
//
// Ported from Widelands (https://github.com/widelands/widelands), commit 9746dcea8b5c
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! What the view gets: the land, and pictures with their places in the order
//! in which they are drawn.

use bytemuck::{Pod, Zeroable};
use wusel_s2::geometry::{Pt, Size};
use wusel_wl::Id;

/// Land pixels from node to node, from row to row and for a step of height.
pub const WIDTH: i32 = 64;
pub const ROW: i32 = 32;
pub const LIFT: i32 = 5;

/// Colour of a player from 0: the first sixteen are the game's own.
pub fn color(player: usize) -> [u8; 3] {
    COLORS.get(player).copied().unwrap_or_else(|| wusel_players::color::color(player))
}

pub const COLORS: [[u8; 3]; 16] = [
    [65, 105, 225],
    [255, 41, 0],
    [255, 232, 0],
    [59, 223, 3],
    [128, 128, 128],
    [255, 172, 0],
    [215, 0, 218],
    [255, 255, 255],
    [0, 120, 255],
    [104, 0, 40],
    [120, 108, 0],
    [0, 112, 0],
    [255, 120, 160],
    [148, 56, 0],
    [96, 0, 84],
    [192, 192, 192],
];

/// A node as the graphics card gets it.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Pod, Zeroable)]
pub struct Node {
    pub height: u8,
    /// 255: as in the picture. 0: nobody has been there.
    pub light: u8,
    /// Two bits for each road to the east, south-east and south-west, see
    /// [`road`].
    pub roads: u8,
    /// Whose roads: a tribe's number.
    pub tribe: u8,
    /// The right and the lower triangle, low byte first.
    pub terrains: [[u8; 2]; 2],
}

pub mod road {
    pub const USUAL: u8 = 1;
    pub const BUSY: u8 = 2;
    pub const WATER: u8 = 3;
}

/// Stays for the whole match; the view finds changes by itself.
#[derive(Clone, Debug, Default)]
pub struct Land {
    pub size: Size,
    pub nodes: Vec<Node>,
}

impl Land {
    /// Where the node is drawn, in land pixels. Also beyond the edges.
    pub fn place(&self, x: i32, y: i32) -> [f32; 2] {
        let height = i32::from(self.nodes[self.size.index(self.size.wrap(x, y))].height);
        [(x * WIDTH + (y & 1) * WIDTH / 2) as f32, (y * ROW - height * LIFT) as f32]
    }

    /// In land pixels.
    pub fn extent(&self) -> [f32; 2] {
        [f32::from(self.size.w) * WIDTH as f32, f32::from(self.size.h) * ROW as f32]
    }

    /// The node nearest to a place, not brought into the map.
    pub fn node_at(&self, [x, y]: [f32; 2]) -> (i32, i32) {
        let far = |(nx, ny): (i32, i32)| {
            let p = self.place(nx, ny);
            // (rows are half as far from each other)
            (p[0] - x).powi(2) + (2.0 * (p[1] - y)).powi(2)
        };
        let row = (y / ROW as f32).floor() as i32;
        let highest = i32::from(wusel_wl::ground::MAX_HEIGHT) * LIFT / ROW + 2;
        let all = (row - 1..=row + highest).flat_map(|ny| {
            let nx = ((x - ((ny & 1) * WIDTH / 2) as f32) / WIDTH as f32).round() as i32;
            [(nx - 1, ny), (nx, ny), (nx + 1, ny)]
        });
        all.min_by(|a, b| far(*a).total_cmp(&far(*b))).unwrap_or_default()
    }
}

/// A rectangle of nodes. It may lie beyond the edges of the map.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Window {
    pub x: i32,
    pub y: i32,
    pub columns: u32,
    pub rows: u32,
}

/// A picture of an animation, see [`crate::pictures::Index`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sprite {
    pub animation: u32,
    /// Milliseconds since it began.
    pub time: u32,
    /// Land pixels, of the point that stands on the ground.
    pub place: [f32; 2],
    /// 0 for nobody, else a player from 1 on.
    pub player: u8,
    pub alpha: u8,
    /// Only so many percent, from the bottom.
    pub part: u8,
    /// What one points at.
    pub id: Option<Id>,
    pub node: Pt,
}

/// A coloured rectangle in land pixels, drawn after the sprite before it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bar {
    pub after: usize,
    pub rect: [f32; 4],
    pub color: [u8; 4],
}

#[derive(Clone, Debug, Default)]
pub struct Scene {
    pub sprites: Vec<Sprite>,
    pub bars: Vec<Bar>,
}
