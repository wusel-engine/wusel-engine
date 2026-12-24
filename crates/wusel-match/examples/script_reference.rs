// SPDX-License-Identifier: GPL-3.0-or-later

//! The reference of the script language: `wiki` for the page, `types` for editors that know Lua.

use wusel_match::script::reference;

fn main() {
    match std::env::args().nth(1).as_deref() {
        Some("wiki") => print!("{}", reference::wiki()),
        Some("types") => print!("{}", reference::types()),
        _ => eprintln!("script_reference wiki|types"),
    }
}
