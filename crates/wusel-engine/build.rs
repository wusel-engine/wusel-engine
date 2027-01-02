// SPDX-License-Identifier: GPL-3.0-or-later
//! What is new goes into the program: `WUSEL_HISTORY` names the file, seen from the root of the
//! repository, that `.github/scripts/history.sh` makes for a release. Without it there is only the
//! collection, `changes.json`.
//! The program for Windows has a picture, a version and as much stack as elsewhere.

use std::{env, fs, path::Path};

#[path = "../../packaging/windows/resources.rs"]
mod resources;
#[path = "../../packaging/windows/stack.rs"]
mod stack;

fn main() {
    resources::link(Path::new("../.."));
    stack::roomy();
    println!("cargo::rerun-if-env-changed=WUSEL_HISTORY");
    let here = env::var("CARGO_MANIFEST_DIR").unwrap();
    let file = match env::var("WUSEL_HISTORY") {
        Ok(f) if !f.is_empty() => Path::new(&here).join("../..").join(f),
        _ => Path::new(&here).join("changes.json"),
    };
    println!("cargo::rerun-if-changed={}", file.display());
    let text = fs::read_to_string(&file).unwrap_or_else(|e| panic!("{}: {e}", file.display()));
    fs::write(Path::new(&env::var("OUT_DIR").unwrap()).join("history.json"), text).unwrap();
}
