// SPDX-License-Identifier: GPL-3.0-or-later

//! The online setup for Windows. It looks nothing like the program, on purpose: a small window with
//! what Windows itself has for windows. It loads the newest full setup, checks it against the sums
//! of its release and starts it; all questions are asked there.
//!
//! The same file is in every release, so that Windows and virus scanners get to know it. Whatever may
//! change it learns from the release: `SHA256SUMS`, and the setup under the name that stays.

#![cfg_attr(windows, windows_subsystem = "windows")]

mod sums;
mod words;

#[cfg(windows)]
mod load;
#[cfg(windows)]
mod window;

#[cfg(windows)]
fn main() {
    window::run();
}

#[cfg(not(windows))]
fn main() {
    let w = words::of(0);
    println!("{}: {}", w.title, sums::SETUP);
    eprintln!("only for Windows");
}
