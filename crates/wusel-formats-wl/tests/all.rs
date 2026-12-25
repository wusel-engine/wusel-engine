// SPDX-License-Identifier: GPL-3.0-or-later

//! The test files of this crate as one program: building it once takes much less than one program for
//! each. A new file needs a line here. `cargo test -p wusel-formats-wl --test all addon::` runs one of them.

mod addon;
mod data;
mod files;
mod lua;
mod map;
mod pictures;
