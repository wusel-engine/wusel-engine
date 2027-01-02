// SPDX-License-Identifier: GPL-3.0-or-later

//! A match of Widelands drawn by the view of Settlers II: with its pictures, those that others
//! have for it, and Widelands' own where nothing fits.
//!
//! | Module | What |
//! |---|---|
//! | [`equals`] | The tables: which thing of Settlers II stands for one of Widelands, and why |
//! | [`stage`] | From what a player sees to a scene of Settlers II |
//! | [`map`] | The looks of a map of Settlers II on which Widelands' tribes play |
//! | [`own`] | Widelands' own pictures as a look among the others |

pub mod equals;
pub mod map;
pub mod own;
pub mod stage;

pub use map::MapLook;
pub use own::OwnLook;
pub use stage::{GRID, Stage, Tables, split};
