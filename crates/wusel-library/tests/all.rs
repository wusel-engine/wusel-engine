// SPDX-License-Identifier: GPL-3.0-or-later

//! The test files of this crate as one program: building it once takes much less than one program for
//! each. A new file needs a line here. `cargo test -p wusel-library --test all archives::` runs one of them.

mod common;

mod archives;
mod downloads;
mod index_file;
mod library;
mod lists;
mod real;
