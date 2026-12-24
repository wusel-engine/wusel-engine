// SPDX-License-Identifier: GPL-3.0-or-later

//! The random maps of the original games: the same key gives the same map.
//!
//! A [`Key`] of Settlers IV (`LSGN5SF0`) holds all settings of its page and a
//! seed. [`s4::generate`] makes the map from it, point by point as the
//! original does, with its random numbers and its way to cut numbers
//! ([`real`]), but with whole numbers only, so every machine gets the same.
//!
//! There is no file of such a map. Its name stands for it everywhere
//! ([`Key::path`]: `RD_LSGN5SF0.s4world`): in the list of maps, in matches,
//! savegames and replays, and in network games, which send only the name.
//! [`open`] makes the map when somebody opens it.
//!
//! How much room trees and stones need is read from the player's own files.
//!
//! **What a key gives must never change.** `tests/keys.rs` holds sums of
//! maps, and numbers of maps the original has made.
//!
//! Our own generator with many more settings, for all games, is
//! `wusel-mapgen`.

mod chance;
mod file;
mod key;
mod real;
pub mod s4;

pub use file::{ENDING, open};
pub use key::{Key, Mirror, NoKey};
