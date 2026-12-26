// SPDX-License-Identifier: GPL-3.0-or-later

//! What the rules and the pictures of all games need so that any number of people can play:
//! sets of players that grow, and a colour and a sign for everybody. Beside that what all
//! interfaces show in the same way ([`fingers`], [`glance`], [`marks`], [`ranges`], [`signs`], [`sites`]).
//!
//! There is no limit of our own. Memory, the processor and the network end a match that is too
//! large, and the menus say so before. One thing is left that has an end: the number of a player
//! is a byte in all stored states, orders and cells of the maps ([`MOST`]).

pub mod color;
pub mod fingers;
pub mod glance;
mod handicap;
pub mod marks;
mod numbers;
pub mod ranges;
mod set;
pub mod signs;
pub mod sites;

pub use handicap::Handicap;
pub use numbers::{Numbers, Show};
pub use set::Players;

/// How many players the byte can tell apart that holds their number. Settlers III, IV and
/// Widelands store the owner of a piece of land from 1 on and 0 for nobody, Settlers II
/// as well; the interfaces use 255 for nobody. The values between are kept free, so that a
/// kind of owner that is no player finds one.
///
/// Whoever needs more changes the type of these numbers (`u8` in `owner`, `player`,
/// orders and messages) and the layouts of the savegames; nothing else counts on it.
pub const MOST: usize = 250;
