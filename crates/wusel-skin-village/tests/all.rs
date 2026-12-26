// SPDX-License-Identifier: GPL-3.0-or-later

//! The test files of this crate as one program: building it once takes much less than one program for
//! each. A new file needs a line here. `cargo test -p wusel-skin-village --test all memory::` runs one of them.

mod desk;
#[path = "../../wusel-ui/examples/pages/worked.rs"]
mod worked;

mod memory;
mod menu;
