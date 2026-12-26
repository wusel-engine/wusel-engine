// SPDX-License-Identifier: GPL-3.0-or-later

//! The numbers of a match its player wants to have an eye on (option `counters`): kept in the
//! settings, for each game its own, with ready sets to begin with. The interfaces of the games
//! draw them, `wusel_players::glance` says where.

use crate::settings;

/// Are there any?
pub fn on() -> bool {
    crate::options::on("counters")
}

/// In Settlers IV one block of numbers and groups takes the lower part of the side panel, where the
/// original has its overview and the second view of the map (option `side_block`).
pub fn block() -> bool {
    crate::options::value("side_block") == 1
}

/// The original's overview is there, if the window is high enough.
pub fn overview() -> bool {
    crate::options::value("side_block") == 0
}

/// Its second view of the map, too (option `second_view`).
pub fn second_view() -> bool {
    !block() && crate::options::value("second_view") == 0
}

/// Where they stand.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Place {
    /// In the room below the side panel, if all of them fit there; else as [`Self::Corner`].
    #[default]
    Below,
    /// A bar in the upper right corner.
    Corner,
    /// Where the side panel has something that can be done without.
    Window,
}

const PLACES: [(Place, &str); 3] = [(Place::Below, "below"), (Place::Corner, "corner"), (Place::Window, "window")];

pub fn place(game: &str) -> Place {
    let settings = settings::get();
    let name = settings.counters_place.get(game);
    PLACES.iter().find(|p| name.is_some_and(|n| n == p.1)).map(|p| p.0).unwrap_or_default()
}

pub fn put(game: &str, place: Place) {
    let name = PLACES.iter().find(|p| p.0 == place).map_or("", |p| p.1);
    settings::update(|s| _ = s.counters_place.insert(game.into(), name.into()));
}

/// The ready sets, the first one for somebody who has never chosen.
pub const SETS: [&str; 4] = ["little", "economy", "war", "everything"];

/// One more for the block of Settlers IV, which begins with it.
pub const OVERVIEW: &str = "overview";

/// The block's own numbers in the settings, beside those of `s4`.
pub const BLOCK: &str = "s4_block";

/// What is in a ready set. `game`: its tag, `s3` or `s4`.
pub fn set(game: &str, name: &str) -> Vec<String> {
    let ready: &[&str] = match (game, name) {
        ("s3", "little") => &["carriers", "diggers", "builders", "plank", "stone", "coal", "iron"],
        ("s3", "economy") => &["carriers", "diggers", "builders", "workers", "plank", "stone", "trunk", "coal", "iron", "gold", "bread", "meat", "fish"],
        ("s3", "war") => &["soldiers", "strength", "sword", "bow", "spear", "coal", "iron", "gold", "carriers"],
        ("s3", "everything") => {
            return wusel_ui_s3::game::Counted::all().map(|c| c.id()).collect();
        }
        // (what the original counts below its panel)
        ("s4", OVERVIEW) => &["board", "stone", "goldbar", "weapons", "food", "carriers", "beds", "soldiers", "offence", "defence", "mana"],
        (_, "little") => &["carriers", "diggers", "builders", "board", "stone", "coal", "ironbar"],
        (_, "economy") => &["carriers", "diggers", "builders", "workers", "beds", "tools", "log", "board", "stone", "coal", "ironbar", "goldbar", "food"],
        (_, "war") => &["soldiers", "offence", "defence", "mana", "weapons", "sword", "bow", "armor", "coal", "ironbar", "goldbar", "carriers"],
        (_, "everything") => &[
            "carriers", "diggers", "builders", "workers", "beds", "soldiers", "offence", "defence", "mana", "weapons", "tools", "food", "log", "board", "stone",
            "coal", "ironore", "ironbar", "goldore", "goldbar", "sulfur", "grain", "flour", "water", "bread", "fish", "meat",
        ],
        _ => &[],
    };
    ready.iter().map(|id| id.to_string()).collect()
}

/// The player's presets that have numbers of their own: names and numbers.
pub fn own_sets(game: &str) -> Vec<(String, Vec<String>)> {
    crate::options::pinned(game).into_iter().map(|(name, all)| (name, listed(&all))).collect()
}

/// The preset that would keep the numbers of now, if the player has one of his own.
pub fn keeper() -> Option<String> {
    Some(crate::options::active()).filter(|p| p.custom).map(|p| crate::options::title(&p))
}

/// The active preset keeps them.
pub fn keep(game: &str, all: &[String]) {
    crate::options::pin(game, &all.join(","));
}

/// What a ready set is called.
pub fn set_name(name: &str) -> String {
    match name {
        "little" => tr!("counters-set-little"),
        "economy" => tr!("counters-set-economy"),
        "war" => tr!("counters-set-war"),
        OVERVIEW => tr!("counters-set-overview"),
        _ => tr!("counters-set-everything"),
    }
}

fn listed(all: &str) -> Vec<String> {
    all.split(',').filter(|c| !c.is_empty()).map(str::to_string).collect()
}

/// The names of what is counted are those of the game's interface.
pub fn chosen(game: &str) -> Vec<String> {
    chosen_or(game, set(game, SETS[0]))
}

/// The same; `ready`: for somebody who has never chosen.
pub fn chosen_or(kept: &str, ready: Vec<String>) -> Vec<String> {
    settings::get().counters.get(kept).map_or(ready, |all| listed(all))
}

pub fn choose(game: &str, all: &[String]) {
    settings::update(|s| {
        s.counters.insert(game.to_string(), all.join(","));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The games know all of it, or a player would miss something without a word.
    #[test]
    fn everybody_can_count_what_is_ready() {
        use wusel_ui_s3::game::Counted;
        assert_eq!(set("s4", OVERVIEW).len(), 11);
        assert!(set("s4", OVERVIEW).iter().all(|id| crate::ui::glance::What::from_id(id).is_some()));
        for name in SETS {
            for id in set("s3", name) {
                assert!(Counted::from_id(&id).is_some(), "{name}: {id}");
            }
            for id in set("s4", name) {
                assert!(crate::ui::glance::What::from_id(&id).is_some(), "{name}: {id}");
            }
        }
    }
}
