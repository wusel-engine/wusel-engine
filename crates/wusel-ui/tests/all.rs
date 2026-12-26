// SPDX-License-Identifier: GPL-3.0-or-later

//! The test files of this crate as one program: building it once takes much less than one program for
//! each. A new file needs a line here. `cargo test -p wusel-ui --test all files::` runs one of them.

#[path = "../examples/pages/app.rs"]
mod app;
#[path = "../examples/pages/desk.rs"]
#[allow(dead_code)]
mod desk;
#[path = "../examples/pages/paper.rs"]
mod paper;
#[path = "../examples/pages/pictures.rs"]
mod pictures;
#[path = "../examples/pages/words.rs"]
mod words;
#[path = "../examples/pages/worked.rs"]
mod worked;

mod entry;
mod files;
mod looks;
mod pages;
mod scene;
