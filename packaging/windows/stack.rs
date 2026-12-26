// SPDX-License-Identifier: GPL-3.0-or-later

//! The stack of a program's main thread. Windows gives it 1 MB if nobody says anything, which was
//! not enough for a match of two games; Linux and macOS give it 8. Only what is used takes memory.
//! Part of the build scripts of all programs; `.github/scripts/stack.py` looks whether it came in.

const BYTES: usize = 16 << 20;

pub fn roomy() {
    let is = |key: &str, value: &str| std::env::var(key).as_deref() == Ok(value);
    if is("CARGO_CFG_TARGET_OS", "windows") {
        let gnu = is("CARGO_CFG_TARGET_ENV", "gnu");
        println!("cargo::rustc-link-arg-bins={}", if gnu { format!("-Wl,--stack,{BYTES}") } else { format!("/STACK:{BYTES}") });
    }
}
