// SPDX-License-Identifier: GPL-3.0-or-later
//! The notes of all releases go into the program ("What's new"): `WUSEL_HISTORY` names the file, seen from
//! the root of the repository, that `.github/scripts/history.sh` makes. Without it there are none.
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
    let text = match env::var("WUSEL_HISTORY") {
        Ok(f) if !f.is_empty() => {
            let f = Path::new(&env::var("CARGO_MANIFEST_DIR").unwrap()).join("../..").join(f);
            println!("cargo::rerun-if-changed={}", f.display());
            fs::read_to_string(&f).unwrap_or_else(|e| panic!("{}: {e}", f.display()))
        }
        _ => "[]".into(),
    };
    fs::write(Path::new(&env::var("OUT_DIR").unwrap()).join("history.json"), text).unwrap();
}
