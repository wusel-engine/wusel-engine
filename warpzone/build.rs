// SPDX-License-Identifier: GPL-3.0-or-later
//! The program for Windows has a picture, a version and as much stack as elsewhere.

#[path = "../packaging/windows/resources.rs"]
mod resources;
#[path = "../packaging/windows/stack.rs"]
mod stack;

fn main() {
    resources::link(std::path::Path::new(".."));
    stack::roomy();
}
