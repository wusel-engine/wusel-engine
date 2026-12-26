// SPDX-License-Identifier: GPL-3.0-or-later
//! The program for Windows has as much stack as elsewhere.

#[path = "../../packaging/windows/stack.rs"]
mod stack;

fn main() {
    println!("cargo::rerun-if-changed=../../packaging/windows/stack.rs");
    stack::roomy();
}
