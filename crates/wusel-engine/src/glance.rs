// SPDX-License-Identifier: GPL-3.0-or-later

//! What the bar in the upper right corner of a match counts (option `counters`), as the player
//! has chosen it: kept in the settings, for each game its own. The interfaces of the games draw
//! it, `wusel_players::glance` says where.

use crate::settings;

/// Is there one?
pub fn on() -> bool {
    crate::options::on("counters")
}

/// What it counts for somebody who has never chosen.
fn usual(game: &str) -> &'static [&'static str] {
    match game {
        "s3" => &["carriers", "diggers", "builders", "plank", "stone", "coal", "iron"],
        _ => &["carriers", "diggers", "builders", "board", "stone", "coal", "ironbar"],
    }
}

/// `game`: its tag, `s3` or `s4`. The names of what is counted are those of its interface.
pub fn chosen(game: &str) -> Vec<String> {
    match settings::get().counters.get(game) {
        Some(all) => all.split(',').filter(|c| !c.is_empty()).map(str::to_string).collect(),
        None => usual(game).iter().map(|c| c.to_string()).collect(),
    }
}

pub fn choose(game: &str, all: &[String]) {
    settings::update(|s| {
        s.counters.insert(game.to_string(), all.join(","));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The games know all of it, or a new player would miss something without a word.
    #[test]
    fn everybody_can_count_the_usual() {
        use wusel_ui_s3::game::Counted;
        assert!(usual("s3").iter().all(|id| Counted::from_id(id).is_some()));
        assert!(usual("s4").iter().all(|id| crate::ui::glance::What::from_id(id).is_some()));
    }
}
