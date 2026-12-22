// SPDX-License-Identifier: GPL-3.0-or-later

//! Computer players for Settlers III. [`register`] makes them known to the lobby.
//!
//! | id | name | from |
//! |---|---|---|
//! | `jsettlers` | JSettlers | the computer player of JSettlers, see [`jsettlers`] |
//!
//! What they share with other computer players is in the crate `wusel-ai`.

pub mod jsettlers;

/// Call it once when the program starts.
pub fn register() {
    wusel_match::ai::register(jsettlers::JSettlers::new());
}
