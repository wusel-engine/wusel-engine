// SPDX-License-Identifier: GPL-3.0-or-later

//! Draws a match of Widelands with the pictures of its data files.
//!
//! | Module | What |
//! |---|---|
//! | [`eyes`] | What a player sees and remembers: from a [`wusel_wl::State`] to a scene |
//! | [`scene`] | The land and the pictures on it, with their places |
//! | [`pictures`] | Reads animations when they are needed, in the background |
//! | [`minimap`] | The small map |
//! | [`view`] | Draws all that; which things and nodes are under the pointer |
//! | [`second`] | The same match with the pictures of Settlers II |
//!
//! `wl-view` draws maps and matches into PNGs.
//!
//! What is different from the original: pictures of the ground have smaller
//! copies for views from far away, and nothing is drawn darker or lighter at
//! the edges of pictures because of neighbours in the same texture.

pub mod eyes;
mod ground;
pub mod minimap;
pub mod pictures;
pub mod scene;
pub mod second;
pub mod view;

pub use eyes::Eyes;
pub use view::View;
