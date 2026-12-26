// SPDX-License-Identifier: GPL-3.0-or-later

//! The test files of this crate as one program: building it once takes much less than one program for
//! each. A new file needs a line here. `cargo test -p wusel-wl --test all markets::` runs one of them.

mod common;

mod markets;
mod play;
mod s2_maps;
mod scripted;
mod scripts;
mod ships;
