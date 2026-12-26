// SPDX-License-Identifier: GPL-3.0-or-later

//! Named sets of settings to begin with. A preset says only what differs from
//! the defaults. Players share their own as codes, see [`Recipe::code`].

use crate::recipe::Recipe;
use crate::settings::Value;
use wusel_map::doc::Game;

pub struct Preset {
    pub id: &'static str,
    /// English name and description.
    pub name: &'static str,
    pub text: &'static str,
    /// Setting, value for Settlers III and IV, value for Settlers II.
    /// Empty = as it is.
    changes: &'static [(&'static str, &'static str, &'static str)],
}

const fn preset(
    id: &'static str,
    name: &'static str,
    text: &'static str,
    changes: &'static [(&'static str, &'static str, &'static str)],
) -> Preset {
    Preset { id, name, text, changes }
}

#[rustfmt::skip]
pub const PRESETS: &[Preset] = &[
    preset("west_east", "West against east", "Two teams of four, mirrored: much land, much of everything", &[
        ("players", "8", "8"), ("teams", "2", "2"), ("team_layout", "west_east", "west_east"), ("size", "1024", "256"), ("symmetry", "both_diagonals", "left_right"),
        ("style", "pangaea", "pangaea"), ("water", "0", "20"), ("edge", "9", ""), ("coast", "15", "30"), ("lakes", "5", "10"), ("mountains", "45", "50"),
        ("richness", "75", "75"), ("ore_cover", "70", "90"), ("forest", "60", "60"), ("stone", "75", "75"), ("fish", "70", "70"), ("start_goods", "many", "many"),
    ]),
    preset("balanced", "Balanced", "One continent for four, with all that is needed", &[]),
    preset("duel", "Duel", "Two players on an exactly symmetric small map", &[
        ("players", "2", "2"), ("size", "320", "80"), ("symmetry", "auto", "auto"), ("fairness", "5", "5"), ("frontier", "mountains", "mountains"), ("passes", "2", "2"),
    ]),
    preset("teams", "Four teams of two", "Friends side by side, mountains between the teams", &[
        ("players", "8", "8"), ("teams", "4", "4"), ("size", "704", "184"), ("team_layout", "together", "together"), ("frontier", "mountains", "mountains"), ("passes", "1", "1"), ("water", "35", "30"),
    ]),
    preset("two_teams", "Two teams, one river", "Two sides with a wide river and three crossings between them", &[
        ("players", "6", "6"), ("teams", "2", "2"), ("size", "608", "160"), ("style", "lakes", "lakes"), ("frontier", "water", "water"), ("passes", "3", "3"),
    ]),
    preset("peaceful", "Peaceful building", "A large friendly land with much of everything", &[
        ("players", "2", "2"), ("size", "704", "192"), ("water", "35", "35"), ("mountains", "45", "45"), ("forest", "70", "65"), ("stone", "80", "80"), ("richness", "80", "80"), ("near_start", "85", "85"),
        ("swamp", "0", "0"), ("desert", "5", "5"), ("start_area", "48", "16"), ("start_flat", "85", "85"), ("rivers", "65", "15"), ("decoration", "75", "75"),
    ]),
    preset("scarce", "Scarce", "Little wood, stone and ore: every tree counts", &[
        ("forest", "15", "15"), ("stone", "20", "20"), ("richness", "15", "15"), ("ore_cover", "20", "35"), ("fish", "20", "20"), ("desert", "55", "50"), ("near_start", "35", "35"), ("theme", "south", "wasteland"),
    ]),
    preset("sea_trade", "Sea trade", "An island for everybody, more islands to take, harbours everywhere", &[
        ("style", "islands", "islands"), ("islands", "10", "8"), ("harbours", "3", "4"), ("fish", "75", "75"), ("size", "640", "160"), ("gold", "8", "8"), ("treasures", "6", ""),
    ]),
    preset("gold_rush", "Gold rush", "A mountain full of gold in the middle, hardly any elsewhere", &[
        ("middle", "gold", "gold"), ("gold", "3", "4"), ("near_start", "60", "60"), ("layout", "ring", "ring"), ("water", "40", "40"),
    ]),
    preset("king_of_the_hill", "King of the Hill", "Gold, weapons and full mountains on a hill in the middle, with one pass for each player", &[
        ("middle", "hill", "hill"), ("layout", "ring", "ring"), ("water", "35", "35"), ("gold", "6", "6"), ("near_start", "75", "75"),
    ]),
    preset("twelve", "Twelve players", "A huge continent for a long evening", &[
        ("players", "12", "8"), ("size", "1024", "256"), ("water", "35", "35"), ("rivers", "60", "15"),
    ]),
    preset("valleys", "Mountain valleys", "Narrow valleys, rich mountains, much snow", &[
        ("style", "valleys", "valleys"), ("theme", "north", "winter"), ("snow", "65", "60"), ("mountain_height", "70", "70"), ("ore_cover", "65", "95"),
    ]),
    preset("shared_islands", "Neighbours on islands", "Two share an island; the others are overseas", &[
        ("style", "shared_islands", "shared_islands"), ("players", "6", "6"), ("size", "672", "176"), ("harbours", "2", "3"), ("islands", "5", "4"),
    ]),
    preset("fjords", "Fjords", "Deep inlets, firs and fish", &[
        ("style", "fjords", "fjords"), ("theme", "north", "winter"), ("fish", "80", "80"), ("trees", "firs", "firs"), ("coast", "70", "70"),
    ]),
    preset("lake_land", "Land of lakes", "No sea far and wide, but a lake behind every wood", &[
        ("style", "lakes", "lakes"), ("lakes", "45", "45"), ("scale", "35", "35"), ("forest", "65", "65"), ("theme", "wet", "greenland"),
    ]),
    preset("desert", "Desert", "Sand, palms and a few green places", &[
        ("theme", "south", "wasteland"), ("desert", "85", "80"), ("lakes", "30", "30"), ("trees", "palms", "palms"), ("hills", "60", "60"), ("forest", "30", "30"),
    ]),
    preset("fortress", "Closed homes", "Mountains without a way through: nobody meets early", &[
        ("frontier", "mountains", "mountains"), ("passes", "0", "0"), ("style", "lakes", "lakes"), ("water", "25", "25"), ("size", "576", "144"),
    ]),
    preset("original", "Like the original", "What the maps that came with the game look like", &[
        ("style", "original", "original"),
    ]),
];

/// Of the two values for large maps and for small ones. Themes have other names in Widelands,
/// and Settlers I has none, and no swamps, harbours or palms that give wood.
fn game_value(game: Game, &(id, big, small): &(&str, &'static str, &'static str)) -> &'static str {
    match (game, small) {
        (Game::S1, "greenland" | "wasteland" | "winter" | "palms") => "",
        (Game::S1, "left_right") => "both_diagonals",
        (Game::S1, _) if matches!(id, "swamp" | "harbours") => "",
        (Game::Widelands, "greenland") => "summer",
        (Game::Widelands, "wasteland") if big == "south" => "desert",
        _ if game.has_triangles() => small,
        _ => big,
    }
}

pub fn presets() -> &'static [Preset] {
    PRESETS
}

/// What a page for such maps begins with: in Settlers III and IV two teams, west against east.
/// `modest`: for a device that has trouble with a match on so much land.
pub fn beginning(game: Game, modest: bool) -> Recipe {
    let id = if game.has_rings() { "west_east" } else { "balanced" };
    let mut out = PRESETS.iter().find(|p| p.id == id).map_or_else(|| Recipe::new(game, ""), |p| p.recipe(game, ""));
    if modest && game.has_rings() {
        for (id, value) in MODEST {
            let _ = out.set(id, value);
        }
    }
    out
}

/// Less land and fewer players.
pub const MODEST: [(&str, i32); 2] = [("size", 512), ("players", 4)];

impl Preset {
    pub fn recipe(&self, game: Game, seed: &str) -> Recipe {
        let mut out = Recipe::new(game, seed);
        for change in self.changes {
            let value = game_value(game, change);
            if !value.is_empty() {
                // a test makes sure that all of them exist
                let _ = out.set_text(change.0, value);
            }
        }
        out
    }

    /// What it changes for a game.
    pub fn changes(&self, game: Game) -> Vec<(&'static str, Value)> {
        let recipe = self.recipe(game, "");
        self.changes.iter().filter_map(|c| Some((c.0, recipe.get(c.0)?.clone()))).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::recipe::setting;

    #[test]
    fn all_changes_are_possible() {
        for game in crate::settings::GAMES {
            for p in PRESETS {
                for change in p.changes {
                    let (id, value) = (change.0, game_value(game, change));
                    if !value.is_empty() {
                        let s = setting(game, id).unwrap_or_else(|| panic!("{}: {id}", p.id));
                        let v = s.parse(value).unwrap_or_else(|| panic!("{}: {id} = {value}", p.id));
                        // (sizes go in larger steps in Widelands)
                        let near = |a: &str, b: &str| Some((a.parse::<i32>().ok()? - b.parse::<i32>().ok()?).abs() <= 8);
                        let is_same = v.to_string() == value || id == "size" && near(&v.to_string(), value) == Some(true);
                        assert!(is_same, "{game:?} {}: {id} = {value}, not {v}", p.id);
                    }
                }
            }
        }
    }
}
