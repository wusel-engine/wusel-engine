// SPDX-License-Identifier: GPL-3.0-or-later

//! Computer players for Widelands. [`register`] makes them known to the lobby.
//!
//! | id | name | from |
//! |---|---|---|
//! | `wl-steward` | Steward | written for this engine, see [`steward`] |

pub mod steward;

/// Call it once when the program starts.
pub fn register() {
    wusel_match::ai::register(steward::Steward::new());
}
