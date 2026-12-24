// SPDX-License-Identifier: GPL-3.0-or-later

//! The map editor without its window: the map as a document, tools with undo,
//! checks and repairs, files. Drawing, input and playing belong to the engine.
//!
//! A map has the ground of one game ([`doc::Game`]); objects and things can
//! come from all of them, each with a name such as `s2:bakery`.
//!
//! # Using it
//!
//! ```
//! use wusel_map::brush::Brush;
//! use wusel_map::doc::{Document, Game};
//! use wusel_map::{check, edit::Editor, file, formats, grid::Symmetry};
//! use wusel_map::{rings::Grow, terrain::GRASS, tools::Tool};
//!
//! # fn main() -> wusel_map::Result<()> {
//! let mut editor = Editor::new(Document::new(Game::S4, 0, 128, 128)?);
//!
//! // Mirroring while painting: from now on every tool works on all images.
//! // The error says why a symmetry does not fit the map.
//! editor.set_symmetry(Symmetry::HalfTurn)?;
//!
//! // A stroke: pointer down, moves, up. All of it is one undo step.
//! let grass = Tool::Ground { mix: vec![(GRASS, 1)], grow: Grow::Auto };
//! let brush = Brush::round(12);
//! let (a, b) = (30 + 40 * 128, 60 + 50 * 128); // points: x + y * width
//! let seed = 1; // another one for every stroke, the same within it
//! editor.begin(grass.label());
//! editor.stroke(&grass, &brush, a, a, seed)?; // down
//! editor.stroke(&grass, &brush, a, b, seed)?; // move: from the last point to the new one
//! let changed = editor.take_changes(); // once per picture: what to draw again
//! assert!(!changed.is_empty());
//! editor.commit(); // up; `abort` for Escape
//! editor.place_start(0, a)?; // player 2 gets the mirror image
//!
//! // "Try it": the map as the game's own file, straight into a new match.
//! // The editor stays as it is and goes on afterwards.
//! let map = formats::for_playing(editor.doc())?;
//! # assert!(!map.is_empty());
//!
//! // Autosave: copy the document, write the copy in another thread.
//! let mut autosaved = 0;
//! if editor.state() != autosaved && !editor.is_open() {
//!     autosaved = editor.state();
//!     let copy = editor.doc().clone();
//!     std::thread::spawn(move || file::write(&copy)); // file::save(&copy, path)
//! }
//!
//! // Checks: errors are for refusing the map online, never for saving.
//! for problem in check::check(editor.doc()) {
//!     if let Some(fix) = problem.fix {
//!         editor.repair(fix); // one undo step
//!     }
//! }
//! assert!(editor.undo());
//! # Ok(())
//! # }
//! ```
//!
//! # Where things are
//!
//! | | |
//! |---|---|
//! | [`doc`], [`names`], [`terrain`] | the map, names of objects, tables of terrains |
//! | [`edit`], [`tools`], [`brush`], [`select`] | undo, tools, brushes, copy and paste |
//! | [`grid`] | neighbours and symmetries of the two kinds of grid |
//! | [`rings`], [`heights`], [`light`] | rules of the ground, kept after every stroke |
//! | [`sites`], [`s1`], [`s2`], [`wl`] | what can be built where, and each game's own ground |
//! | [`whole`] | turn, mirror, shift and resize a map |
//! | [`check`], [`land`], [`fair`] | problems and repairs, connected land, equal starts |
//! | [`mod@file`], [`formats`] | the editor's own files; the games' files |
//! | [`picture`] | the whole map as a small picture |
//!
//! # Differences from the originals
//!
//! What the games' own editors do is known only from the maps they made; the
//! numbers were counted in the maps that come with the games.
//!
//! | | Original | Here |
//! |---|---|---|
//! | Slopes, Settlers III | JSettlers allows 3 between two points, the maps have up to 12 | 12 |
//! | Slopes, Settlers II | up to 5 in all maps but one | 5 |
//! | Rings of terrain | JSettlers refuses points that do not fit | a solution is always found; rings can also grow out of the brush |
//! | Rivers, Settlers IV | touch grass, beach and shallow water | the same |
//! | Odd neighbours in a few maps | there | kept until something is painted there; a warning |
//! | Light, Settlers II and IV | from the slope | the same value at every point |
//! | Blocked ground, Settlers III and IV | stored | worked out; the same at 99.9 % of all points |
//! | Building sites, Settlers II | stored | worked out; the same at 99.4 % |
//! | Connected areas, Settlers II | stored | kept if the ground is as it was, else worked out; 95 % of all records are the same |
//! | More than 8 (7) players | impossible | in the editor's own files only |
//! | Texts, Settlers IV | German, and one for all others | any language in the own files |
//! | Texts, Settlers III | one | any language in the own files |
//! | Errors in a map | cannot be played | can be tried alone, not played online |
//!
//! | Maps of Settlers I | the game has only numbered worlds | any land, in the editor's own files |
//! | Maps of Widelands | scripts, objectives and the like belong to the map | kept as they are, not shown |

pub mod brush;
pub mod check;
pub mod convert;
pub mod doc;
pub mod edit;
pub mod fair;
pub mod file;
pub mod formats;
pub mod grid;
pub mod heights;
pub mod houses;
pub mod land;
pub mod light;
pub mod memory;
pub mod names;
pub mod pattern;
pub mod picture;
pub mod repeat;
pub mod rings;
pub mod s1;
pub mod s2;
pub mod select;
mod sheet;
pub mod sites;
pub mod terrain;
mod tidy;
pub mod tools;
pub mod whole;
pub mod wl;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0}")]
    Io(#[from] std::io::Error),
    #[error("{0}")]
    Invalid(String),
    #[error("too many {0}")]
    TooMany(&'static str),
    /// In MB ([`memory`]).
    #[error("this land needs about {need} MB of memory, and this device can give it {have} MB")]
    Memory { need: u32, have: u32 },
    #[error("{0}")]
    Symmetry(#[from] grid::WhyNot),
    #[error("{0}")]
    S4(#[from] wusel_formats::Error),
    #[error("{0}")]
    S2(#[from] wusel_formats_s2::Error),
    #[error("{0}")]
    S3(#[from] wusel_formats_s3::Error),
    #[error("{0}")]
    Widelands(#[from] wusel_formats_wl::Error),
}

pub type Result<T, E = Error> = std::result::Result<T, E>;
