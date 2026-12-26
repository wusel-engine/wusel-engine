// SPDX-License-Identifier: GPL-3.0-or-later
//! Its picture, its name and what it asks of Windows, as the program itself has them.

use std::path::Path;

#[path = "../windows/resources.rs"]
mod resources;

fn main() {
    let manifest = Path::new("online.manifest");
    println!("cargo::rerun-if-changed={}", manifest.display());
    resources::link_as(Path::new("../.."), "Wusel Engine Online Setup", "Wusel-Engine-Online-Setup.exe", manifest);
}
