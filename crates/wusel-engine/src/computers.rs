// SPDX-License-Identifier: GPL-3.0-or-later

//! How the computer players are called on the screen.

use wusel_match::ai::{self, About, Computer};

/// "Computer (easy)", "Lazy (normal, cheats)", without the level if there is
/// only one. Whoever cheats is always marked, also on machines that do not
/// have that computer player.
pub fn name(c: &Computer) -> String {
    let known = ai::find(c);
    let about = known.as_ref().map(|a| a.about());
    let name = about.map_or_else(|| c.name.clone(), title);
    let details: Vec<String> = of_level(c).into_iter().chain(c.cheats.iter().any(|x| x.is_cheating()).then(|| tr!("ai-cheats"))).collect();
    if details.is_empty() { name } else { tr!("ai-with-level", name = name.as_str(), level = details.join(", ").as_str()) }
}

/// Its level in words, if there are several.
pub fn of_level(c: &Computer) -> Option<String> {
    let known = ai::find(c);
    match known.as_ref().map(|a| a.about()) {
        Some(a) if a.levels.len() == 1 && a.id != ai::S4_CLASSIC => None,
        Some(a) => a.levels.get(usize::from(c.level).saturating_sub(1)).map(|l| level(l)),
        None => Some(c.level.to_string()),
    }
}

/// The one of the original game has no name of its own.
pub fn title(about: &About) -> String {
    if about.original { tr!("ai-computer") } else { about.name.clone() }
}

pub fn level(name: &str) -> String {
    match name {
        "beginner" => tr!("ai-level-beginner"),
        "very easy" => tr!("ai-level-very-easy"),
        "easy" => tr!("ai-level-easy"),
        "normal" => tr!("ai-level-normal"),
        "hard" => tr!("ai-level-hard"),
        "very hard" => tr!("ai-level-very-hard"),
        "classic" => tr!("ai-level-classic"),
        own => own.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wusel_match::ai::Cheat;

    #[test]
    fn cheating_is_marked() {
        // (it knows the map, as in the original: that is not called cheating)
        let own = |level| name(&Computer::new(ai::S4_OWN, level));
        assert!(own(1).contains(&tr!("ai-level-easy")) && !own(1).contains(&tr!("ai-cheats")), "{}", own(1));
        // from the second level on its soldiers fight better than a person's, as in the original
        assert!(own(2).contains(&tr!("ai-level-normal")) && own(2).contains(&tr!("ai-cheats")), "{}", own(2));
        // only the host has this one
        let mut other = Computer { name: "Anna".into(), ..Computer::new("anna", 1) };
        assert!(name(&other).contains("Anna") && !name(&other).contains(&tr!("ai-cheats")));
        other.cheats = vec![Cheat::Sight, Cheat::Mines];
        assert!(!name(&other).contains(&tr!("ai-cheats")));
        other.cheats = vec![Cheat::Sight, Cheat::Goods];
        assert!(name(&other).contains(&tr!("ai-cheats")));
    }
}
