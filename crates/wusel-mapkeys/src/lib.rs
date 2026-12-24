// SPDX-License-Identifier: GPL-3.0-or-later

//! The random maps of the original games, from keys.
//!
//! **Settlers IV**: a [`Key`] (`LSGN5SF0`) holds all settings of its page and a
//! seed. [`s4::generate`] makes the same map from it as the original, point by
//! point, with its random numbers and its way to cut numbers ([`real`]), but
//! with whole numbers only, so every machine gets the same. How much room
//! trees and stones need is read from the player's own files.
//!
//! **Settlers III** has random maps too, but shows no seed. [`s3::generate`]
//! makes maps *like* them; its [`s3::Key`] is ours.
//!
//! There is no file of such a map. Its name stands for it everywhere
//! ([`MapKey::path`]: `RD_LSGN5SF0.s4world`): in the list of maps, in saved
//! setups, wherever a map is opened. [`s3::open`] and [`s4::open`] make it
//! when somebody does. Running matches, savegames and replays hold the whole
//! land and need neither the key nor this crate.
//!
//! **What a key gives must never change.** `tests/` holds sums of maps, and
//! numbers of maps the original has made.
//!
//! Our own generator with many more settings, for all games, is
//! `wusel-mapgen`.

mod chance;
mod kept;
mod key;
mod name;
mod real;
pub mod s3;
pub mod s4;

pub use key::{Key, Mirror, NoKey};
pub use name::MapKey;
