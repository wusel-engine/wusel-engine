// SPDX-License-Identifier: GPL-3.0-or-later

//! Computer players for Settlers II. [`register`] makes them known to the lobby.
//!
//! | id | name | from |
//! |---|---|---|
//! | `aijh` | Return to the Roots | the computer player of Return to the Roots, see [`aijh`] |
//!
//! What they share with other computer players is in the crate `wusel-ai`.

pub mod aijh;

/// Call it once when the program starts.
pub fn register() {
    wusel_match::ai::register(aijh::Aijh::new());
}
