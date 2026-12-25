// SPDX-License-Identifier: GPL-3.0-or-later

//! The test files of this crate as one program: building it once takes much less than one program for
//! each. A new file needs a line here. `cargo test -p wusel-skin-living --test all pages::` runs one of them.

#[path = "../../wusel-ui/examples/pages/app.rs"]
mod app;
#[path = "../../wusel-menu/tests/desk/mod.rs"]
#[allow(dead_code)]
mod desk;
#[path = "../../wusel-ui/examples/pages/paper.rs"]
mod paper;
#[path = "../../wusel-ui/examples/pages/pictures.rs"]
mod pictures;
#[path = "../examples/pages/scene.rs"]
#[allow(dead_code)]
mod scene;
#[path = "../examples/pages/watched.rs"]
#[allow(dead_code)]
mod watched;
#[path = "../../wusel-ui/examples/pages/words.rs"]
mod words;

mod pages;
mod toolkit;
