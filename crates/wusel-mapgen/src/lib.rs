// SPDX-License-Identifier: GPL-3.0-or-later

//! Random maps for all games, with many settings.
//!
//! A [`Recipe`] holds the game, a seed and all settings. The same recipe gives
//! the same map on every machine: there are no floating point numbers, no
//! clock and no order that could differ. So a match does not send the map, it
//! sends the recipe, and so does a player who pastes a code into a chat.
//!
//! ```
//! use wusel_map::doc::Game;
//! use wusel_mapgen::{Recipe, generate};
//!
//! let mut recipe = Recipe::new(Game::S2, "quiet otter 7");
//! recipe.set("style", "islands")?;
//! recipe.set("size", 64)?;
//! recipe.set("players", 2)?;
//! let map = generate(&recipe)?;
//! assert_eq!(map.report.goods.len(), 2);
//!
//! // for a chat, and back
//! let code = recipe.code("0.3.0");
//! let (same, notes) = Recipe::from_text(&code)?;
//! assert!(same == recipe && notes.is_empty());
//! # Ok::<(), wusel_mapgen::Error>(())
//! ```
//!
//! - [`settings::about`]: all settings of a game as data, for an interface.
//! - [`presets::presets`]: named sets of settings.
//! - [`Generator`]: runs step by step, for a progress bar and for stopping;
//!   [`Generator::preview`] gives a small picture at any time.
//! - [`apply`]: runs single steps (only forests, only ores) on a map that is
//!   open in the editor, or on a part of it, as one undo step.
//!
//! # Sketches
//!
//! A recipe can hold a [`Sketch`]: a coarse sheet with a few colours (land,
//! water, mountain, forest …) and places where players begin, drawn by hand
//! ([`sketch`]). What is painted is a strong wish; what is left to chance the
//! settings decide as always. Before the first step the sheet becomes a guide
//! for every point, with coasts and borders bent by chance, and every step
//! asks it: where is land, where may a home be, which mountain, wood or river
//! was meant. Without a sketch there is no guide, and the steps do what they
//! always did. `examples/sketches` draws some and shows them beside their
//! maps.
//!
//! # Codes that go on working
//!
//! - Every step has its own chance, from the seed and the step's name. A new
//!   step, or a changed one, does not disturb the others.
//! - Steps have versions ([`steps::STEPS`]). A recipe says with which
//!   [`GENERATOR`] it was made, and gets the versions of that time. **To
//!   change what a step does, add a version and leave the old one alone**;
//!   raise [`GENERATOR`]. `tests/codes.txt` finds out if you did not.
//! - If a version is gone, the newest one is used and a note says so.
//! - How recipes are read: [`recipe`]; rules for the settings: [`settings`].
//!
//! # Where the ideas come from
//!
//! | Project | What | What is different here |
//! |---|---|---|
//! | s25client (GPL-2.0-or-later) | trees by climate and water, animals, heights by the distance to the foot, harbours at coasts, meadows by humidity | whole numbers, exact shares, all games |
//! | rttr-map-generator (GPL-2.0-or-later) | spreading starts, ranked noise, borders from the two nearest starts, rivers as cheapest ways, triangles by the strongest corner, counting and repairing homes | whole numbers, whole groups of images, coasts move to make homes equal |
//! | monogameSettlers (MIT) | mix of round and square land, mountain, wood and stones for every start, bridges, a prize in the middle, King of the Hill | the same formulas with other weights, twelve styles |
//!
//! Widelands, Settlers2MapGenerator, settlers2.net and JSettlers were looked at too;
//! what they do is covered by the above or by `wusel-map` (rings of terrain).

// A point is a number that is used in many lists at once, and `from_water`
// is a distance, not a conversion.
#![allow(clippy::needless_range_loop, clippy::wrong_self_convention)]

/// The names of the settings, their choices and the presets, by language
/// (`gen-<id>`, `gen-<id>-help`, `gen-<id>-<choice>`, `gen-preset-<id>`).
pub const TEXTS: [(&str, &str); 7] = [
    ("en", include_str!("../i18n/en.ftl")),
    ("de", include_str!("../i18n/de.ftl")),
    ("es", include_str!("../i18n/es.ftl")),
    ("fr", include_str!("../i18n/fr.ftl")),
    ("ru", include_str!("../i18n/ru.ftl")),
    ("zh-Hans", include_str!("../i18n/zh-Hans.ftl")),
    ("pl", include_str!("../i18n/pl.ftl")),
];

pub mod balance;
mod game;
mod guide;
mod hill;
mod land;
pub mod measure;
mod mountains;
mod nature;
mod num;
mod picture;
mod plan;
pub mod presets;
pub mod recipe;
pub mod settings;
pub mod sketch;
mod space;
mod starts;
pub mod steps;
mod write;

pub use balance::{Good, Report};
pub use picture::Preview;
pub use recipe::{Recipe, words};
pub use sketch::Sketch;
pub use steps::{Generator, Map, apply, generate, preview, sum};

/// A small picture of one of the choices of the setting `symmetry`; `None` if
/// the game does not have it, or if chance decides.
pub fn pattern(game: wusel_map::doc::Game, choice: &str, width: u32, height: u32) -> Option<wusel_map::pattern::Pattern> {
    use wusel_map::grid::{Grid, Symmetry};
    let symmetry = match choice {
        "auto" => return None,
        // every start has the same around it, wherever it is
        "copies" => Symmetry::Repeat { across: 2, down: 2 },
        _ => space::symmetry(&Grid::new(game, 48, 48), choice)?.symmetry,
    };
    wusel_map::pattern::draw(game, symmetry, width, height)
}

/// Version of the generator as a whole. It goes up with every new version of
/// a step.
pub const GENERATOR: u32 = 2;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Map(#[from] wusel_map::Error),
    #[error(transparent)]
    Share(#[from] wusel_share::Error),
    #[error("this is no recipe of a map")]
    NoRecipe,
    #[error("there are no random maps for the game \"{0}\" yet")]
    Game(String),
    #[error("Settlers I makes this world itself")]
    World,
    #[error("there is no setting \"{0}\" for this game")]
    Setting(String),
    #[error("\"{1}\" is not possible for \"{0}\"")]
    Value(String, String),
    #[error("there is no step \"{0}\" that can run alone")]
    Step(String),
}

pub type Result<T, E = Error> = std::result::Result<T, E>;

/// Something the player should know about a recipe or a map. None of it stops
/// anything.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Note {
    /// This version does not know a setting; it is kept in the recipe.
    UnknownSetting(String),
    /// The same for the value of a setting.
    UnknownChoice { id: &'static str, value: String },
    /// A number was beyond the limits.
    Limited { id: &'static str, was: String, now: String },
    /// The recipe comes from a later version.
    Newer { generator: u32 },
    /// A step cannot run as it did when the recipe was made.
    StepGone { step: &'static str },
    /// Something was not possible on this map, so something else was taken.
    Instead { id: &'static str, was: String, now: String },
    /// Too small for so many players.
    Larger { from: i32, to: i32 },
    /// There was no place for something.
    NoRoom(&'static str),
    /// Something would have broken the symmetry.
    Symmetry(&'static str),
    /// The game's own file format keeps only so many players.
    FileHolds { players: usize },
}

impl std::fmt::Display for Note {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Note::UnknownSetting(id) => write!(f, "This version does not know the setting \"{id}\"."),
            Note::UnknownChoice { id, value } => write!(f, "This version does not know \"{value}\" for \"{id}\"."),
            Note::Limited { id, was, now } => write!(f, "\"{id}\" was {was}, possible is {now}."),
            Note::Newer { .. } => f.write_str("Made with a newer version: the map may look different."),
            Note::StepGone { step } => {
                write!(f, "Made with an old version: the map may look different (\"{step}\" has changed).")
            }
            Note::Instead { id, was, now } => write!(f, "\"{was}\" is not possible for \"{id}\" on this map: \"{now}\"."),
            Note::Larger { from, to } => write!(f, "The map got larger ({from} → {to}) to have room for all players."),
            Note::NoRoom(what) => write!(f, "There was no room for {what}."),
            Note::Symmetry(what) => write!(f, "The symmetry does not allow {what}."),
            Note::FileHolds { players } => write!(f, "A map file of this game keeps only {players} players."),
        }
    }
}
