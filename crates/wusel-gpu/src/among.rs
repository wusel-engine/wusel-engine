// SPDX-License-Identifier: GPL-3.0-or-later

//! Pictures of several games in one: a match on the land of one of them, in which each draws
//! its own buildings and people, row by row from back to front.

use crate::Camera;

/// Another game's land and things in the same picture. One's own rows are painted between them,
/// and it is one's own rows that are counted.
pub trait Other {
    /// The land, below everything.
    fn land(&self, pass: &mut wgpu::RenderPass);
    /// What stands in front of row `after`, up to row `upto`. `None`: from the first and to the
    /// last one.
    fn things(&self, pass: &mut wgpu::RenderPass, after: Option<i32>, upto: Option<i32>);
}

/// A seat's view of the world.
#[derive(Clone, Copy, Debug)]
pub struct WorldView {
    /// x, y, width and height in the window.
    pub area: [u32; 4],
    /// In pixels of the land.
    pub camera: Camera,
    /// Counted from 0.
    pub player: Option<u8>,
}
