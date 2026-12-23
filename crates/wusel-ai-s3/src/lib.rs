// SPDX-License-Identifier: GPL-3.0-or-later

//! Computer players for Settlers III. [`register`] makes them known to the lobby.
//!
//! | id | name | from |
//! |---|---|---|
//! | `jsettlers` | JSettlers | the computer player of JSettlers, see [`jsettlers`] |
//! | `monosettlers` | monoSettlers | the computer player of monoSettlers with the character of its tribe, see [`mono`] |
//! | `hothead`, `unyielding`, `legion`, `skirmisher` | Hothead, … | its characters, each with any tribe |
//! | `general`, `standard` | General, Standard | those it plays all tribes with |
//!
//! What they share with other computer players is in the crate `wusel-ai`.

pub mod jsettlers;
pub mod mono;

/// Call it once when the program starts.
pub fn register() {
    wusel_match::ai::register(jsettlers::JSettlers::new());
    mono::Mono::all().for_each(wusel_match::ai::register);
}
