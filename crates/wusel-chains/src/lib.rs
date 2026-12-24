// SPDX-License-Identifier: GPL-3.0-or-later

//! What every house of a tribe makes of what, who works there, what it costs, and how the
//! houses hang together: the facts behind the help page of all games.
//!
//! Nothing here is written down by hand. An [`Economy`] is read from the *rules in force*: the
//! data of the game with the changed numbers of a preset, of monoSettlers' balance or of the
//! player, and with the add-ons that are on. So the page says what the match does.
//!
//! | module | |
//! |---|---|
//! | [`model`] | the plain data: [`Economy`], [`House`], [`Recipe`], [`Item`] |
//! | [`topics`] | the [`Topic`]s and which good belongs to which |
//! | `layout` | makes [`Chain`]s of the houses: strands from left to right |
//! | [`rules`] | the rules of a running match, or those a menu has chosen |
//! | [`s4`], [`s3`], [`s2`], [`wl`] | one reader for every kind of rules |
//!
//! There are no names for people here: an [`Item`] and a [`House`] have the names of the rules,
//! as the portraits and the texts of the numbers know them.

mod layout;
pub mod model;
pub mod rules;
pub mod s2;
pub mod s3;
pub mod s4;
pub mod topics;
pub mod wl;

pub use model::{Chain, Economy, Fact, Ground, House, How, Item, Nature, Need, Recipe, Size, Step, Strand, Worker, Yield};
pub use rules::{economy, in_match, tribes, tribes_in, usual};
pub use topics::Topic;
