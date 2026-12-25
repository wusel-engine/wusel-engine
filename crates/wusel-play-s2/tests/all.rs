// SPDX-License-Identifier: GPL-3.0-or-later

//! The test files of this crate as one program: building it once takes much less than one program for
//! each. A new file needs a line here. `cargo test -p wusel-play-s2 --test all figures::` runs one of them.

mod common;

mod figures;
mod input;
mod looks;
mod mission;
mod table;
mod war;
