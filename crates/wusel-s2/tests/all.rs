// SPDX-License-Identifier: GPL-3.0-or-later

//! The test files of this crate as one program: building it once takes much less than one program for
//! each. A new file needs a line here. `cargo test -p wusel-s2 --test all campaigns::` runs one of them.

mod common;

mod campaigns;
mod first;
mod maps;
mod numbers;
mod random;
mod small;
mod whole;
