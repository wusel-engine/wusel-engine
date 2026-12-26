// SPDX-License-Identifier: GPL-3.0-or-later

//! The test files of this crate as one program: building it once takes much less than one program for
//! each. A new file needs a line here. `cargo test -p wusel-map-ui --test all data::` runs one of them.

#[path = "../examples/pictures/person.rs"]
#[allow(dead_code)]
mod person;
#[path = "../examples/pictures/scenes.rs"]
mod scenes;

mod data;
mod pages;
mod sketch;
mod speed;
mod tour;
mod walks;
