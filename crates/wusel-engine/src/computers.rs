// SPDX-License-Identifier: GPL-3.0-or-later

//! How the computer players are called on the screen.

use wusel_match::ai::{self, About, Computer};

/// "Computer (easy)", "Lazy (normal)", or without the level if there is only
/// one.
pub fn name(c: &Computer) -> String {
    let Some(ai) = ai::get(&c.ai) else { return c.ai.clone() };
    let about = ai.about();
    match about.levels.get(usize::from(c.level).saturating_sub(1)) {
        Some(l) if about.levels.len() > 1 => tr!("ai-with-level", name = title(about).as_str(), level = level(l).as_str()),
        _ => title(about),
    }
}

/// The one of the original game has no name of its own.
pub fn title(about: &About) -> String {
    if about.original { tr!("ai-computer") } else { about.name.clone() }
}

pub fn level(name: &str) -> String {
    match name {
        "easy" => tr!("ai-level-easy"),
        "normal" => tr!("ai-level-normal"),
        "hard" => tr!("ai-level-hard"),
        own => own.to_owned(),
    }
}
