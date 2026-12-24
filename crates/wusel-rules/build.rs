// SPDX-License-Identifier: GPL-3.0-or-later

//! Reads the sources of the rules and writes their numbers for `src/lib.rs`.

#[path = "src/read.rs"]
#[allow(dead_code)]
mod read;

use std::path::{Path, PathBuf};

fn main() {
    let here = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").expect("cargo sets it"));
    let root = here.join("../..");
    // Without all of the sources there is no number, and a wrong one would be worse than none.
    let parts = read::read(&root).unwrap_or_else(|e| panic!("the number of the rules: {e}"));
    let lines: String = parts.iter().map(|p| format!("(\"{}\", {:#018x}),\n", p.tag, p.number())).collect();
    let to = Path::new(&std::env::var_os("OUT_DIR").expect("cargo sets it")).join("numbers.rs");
    std::fs::write(to, format!("[\n{lines}]\n")).expect("write the numbers");
    println!("cargo::rerun-if-changed=src/read.rs");
    println!("cargo::rerun-if-changed={}", root.join("Cargo.lock").display());
    for folder in parts.iter().flat_map(|p| &p.folders).collect::<std::collections::BTreeSet<_>>() {
        for at in ["Cargo.toml", "src", "data", "extra"] {
            let at = root.join(folder).join(at);
            if at.exists() {
                println!("cargo::rerun-if-changed={}", at.display());
            }
        }
    }
}
