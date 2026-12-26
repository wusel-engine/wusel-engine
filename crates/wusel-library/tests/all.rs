// SPDX-License-Identifier: GPL-3.0-or-later

//! The test files of this crate as one program: building it once takes much less than one program for
//! each. A new file needs a line here. `cargo test -p wusel-library --test all archives::` runs one of them.

mod common;
/// Makes setups, for the crate that reads them and for us.
#[path = "../../wusel-inno/tests/maker/mod.rs"]
#[allow(dead_code)]
mod maker;

mod archives;
mod collections;
mod downloads;
mod handing;
mod index_file;
mod known;
mod library;
mod lists;
mod real;
mod same_name;
