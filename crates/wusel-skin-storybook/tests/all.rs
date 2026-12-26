// SPDX-License-Identifier: GPL-3.0-or-later

//! The test files of this crate as one program: building it once takes much less than one program for
//! each. A new file needs a line here. `cargo test -p wusel-skin-storybook --test all menu::` runs one of them.

#[path = "../../wusel-ui/examples/pages/app.rs"]
#[allow(dead_code)]
mod app;
#[path = "../examples/pictures/desk.rs"]
#[allow(dead_code)]
mod desk;
#[path = "../examples/pictures/real.rs"]
#[allow(dead_code)]
mod real;
#[path = "../../wusel-ui/examples/pages/words.rs"]
#[allow(dead_code)]
mod words;
#[path = "../../wusel-ui/examples/pages/worked.rs"]
mod worked;

mod menu;
mod pages;
