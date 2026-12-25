// SPDX-License-Identifier: GPL-3.0-or-later

//! The test files of this crate as one program: building it once takes much less than one program for
//! each. A new file needs a line here. `cargo test -p wusel-mapgen --test all codes::` runs one of them.

#[path = "../examples/sketches/sheets.rs"]
mod sheets;

mod codes;
mod editor;
mod maps;
mod sketches;
mod texts;
