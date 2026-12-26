// SPDX-License-Identifier: GPL-3.0-or-later
//! The program for Windows has a picture and a version.

#[path = "../packaging/windows/resources.rs"]
mod resources;

fn main() {
    resources::link(std::path::Path::new(".."));
}
