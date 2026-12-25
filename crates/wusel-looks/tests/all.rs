// SPDX-License-Identifier: GPL-3.0-or-later

//! The test files of this crate as one program: building it once takes much less than one program for
//! each. A new file needs a line here. `cargo test -p wusel-looks --test all game_data::` runs one of them.

mod game_data;
mod game_data_s3;
mod the_first_game;
