// SPDX-License-Identifier: GPL-3.0-or-later

//! Everything that the script of a computer player can say, as tables for the players' handbook.
//!
//! ```text
//! cargo run -p wusel-mind --example mind_script_reference [language]
//! ```

fn main() {
    let language = std::env::args().nth(1).unwrap_or_else(|| "en".into());
    print!("{}", wusel_mind::script::reference(&language));
}
