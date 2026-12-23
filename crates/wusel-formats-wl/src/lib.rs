// SPDX-License-Identifier: GPL-3.0-or-later

//! Reads the data of [Widelands](https://www.widelands.org/): tribes, world,
//! add-ons, maps and pictures. The result is plain data without behaviour, so
//! that a simulation can interpret it.
//!
//! ```no_run
//! use wusel_formats_wl::addon::Addon;
//! use wusel_formats_wl::map::Map;
//! use wusel_formats_wl::sheet::{Scale, sprites};
//! use wusel_formats_wl::{Files, Options, load};
//!
//! # fn main() -> Result<(), Box<dyn std::error::Error>> {
//! let mut files = Files::new();
//! files.mount("", "widelands/data".as_ref())?;
//! let addon = Addon::mount(&mut files, "elves.wad.zip".as_ref())?;
//! let data = load(&files, &[addon], &Options::default())?;
//!
//! // Ids are positions in the lists of `data`.
//! let id = data.building("barbarians_micro_brewery").ok_or("no brewery")?;
//! let brewery = &data.buildings[id.index()];
//! for program in &brewery.site().ok_or("makes nothing")?.programs {
//!     println!("{}: {:?}", program.descname, program.program.actions);
//! }
//! if let Some(idle) = brewery.object.animation("idle") {
//!     let sprites = sprites(&files, idle, Scale::One)?;
//!     println!("{} frames", sprites.frames.len());
//! }
//!
//! files.mount("map", "widelands/data/maps/Crater.wmf".as_ref())?;
//! let map = Map::read(&files, "map")?;
//! let ids = map.ids(&data)?;
//! println!("{} terrains", ids.terrains.len());
//! # Ok(())
//! # }
//! ```
//!
//! [`model`] and [`program`] describe the data, [`start`] the starting
//! conditions, [`growth`] where trees grow. The tool `wl-inspect` shows
//! everything as text.
//!
//! # All players must read the same
//!
//! Ids depend on the loaded files, so a savegame or a network message must
//! keep names. [`Data::fingerprint`](model::Data::fingerprint) is a number
//! over all rule files; players with different numbers cannot play together.
//! [`addon::needed_for_match`] and [`addon::check`] tell which add-ons are
//! missing. Nothing depends on the order in which the system lists files, on
//! hash tables or on the mathematical functions of the system.
//!
//! # Why an evaluator of our own
//!
//! The data files are Lua scripts, and add-ons come from strangers. They use
//! a small part of the language: tables, local functions, string functions
//! and calls with one big table. [`lua`] interprets just that.
//!
//! - The pure Rust implementations were either unfinished or only a few
//!   months old when this was written, and all are much larger than what is
//!   needed here. Those with C code need a C compiler for every system.
//! - Limits on steps, memory and depth are exact, and the same everywhere.
//! - `pairs` goes through a table in the order in which it was filled.
//! - Starting conditions are functions that act on a running game. Values of
//!   the host can record what such a function does (see [`start`]).
//!
//! It has no metatables, coroutines, `goto`, `load`, `os`, `io` or random
//! numbers. Win conditions and campaigns need some of these: running them
//! takes an extension or another implementation.
//!
//! # Differences from the original
//!
//! | What | Original | Here |
//! |---|---|---|
//! | Loading | units when somebody needs them | all at once, ids sorted by name |
//! | State of the scripts | one for all files | a new one for each file |
//! | Order of `pairs` | random | as filled |
//! | Fields that nobody reads | a line in the log | [`Data::warnings`](model::Data::warnings) |
//! | Pictures | must exist | only looked for by [`sheet`] |
//! | `playsound=… allow_multiple` after the priority | ignored | read |
//! | Arguments of `removeobject` | ignored | an error |
//! | More than three `not` in a row | allowed | an error |
//! | Two terrains with the same `dither_layer` | an error | a warning |
//! | Chance that a tree grows | `exp` of the system | the same on all computers; may differ by 1 of 67 million |
//! | Starting conditions | any script | only the usual functions, else an error |
//! | Refills of a trading outpost | 100 000 times (a year) | without end |
//! | Immovables and critters of a map | go on with what they did in the editor | begin anew |
//! | Units that a map brings along | loaded | only reported, [`map::Info::own_units`] |
//!
//! Not read: savegames, win conditions, the campaigns' scripts,
//! `world/map_generation.lua` (settings for random maps). Translations are in
//! [`po::Texts`]; [`Options::translate`] puts them into the data, without it
//! all texts are English.
//!
//! # The data package
//!
//! The files are free and can be offered as a download. Sizes are those of
//! commit 9746dcea8b5c; pictures and sounds hardly get smaller in an archive.
//!
//! | Folder of `data` | MB | |
//! |---|---|---|
//! | `tribes` | 233 | needed. 150 of it are the pictures `*_4*.png` for the largest scale and 47 those of scale 2; without `_4` they are 83 |
//! | `world` | 2.7 | needed |
//! | `scripting` | 0.2 | needed by the starting conditions |
//! | `sound` | 3.5 | wanted |
//! | `maps` | 33 | wanted; `campaigns` (22) only once they can be played |
//! | `music` | 116 | optional, 33 files |
//! | `i18n` | 144 | optional: translations as `.po` files (124) and fonts |
//! | `images` | 0.7 | wanted: the pictures of the interface |
//! | `templates/default/wui` | 0.4 | wanted: the frames and backgrounds of its windows |
//!
//! The rest of `templates` (82), `ai` and `shaders` are not needed. The files `COPYING`
//! and `CREDITS` and all files with licences below must be in the package.
//!
//! The project as a whole is under the GPL, version 2 or later. That holds
//! for the scripts, the maps and the tribes' pictures. Exceptions:
//!
//! - Music (`music/LICENSE.txt`): `ingame_24`, `ingame_25` and `ingame_27`
//!   are under CC BY-SA 3.0, `ingame_29` under CC BY 4.0. The file names the
//!   authors, who must be mentioned.
//! - Sounds: `sound/wl-sound-docu.csv` lists the origin of 48 sounds. 18 are
//!   under "CC-3" (by their sources CC BY 3.0: mention the authors), 9 under
//!   CC0, 6 in the public domain, 14 have no entry. `animals/boar.ogg` is
//!   marked "personal": better leave it out. All others fall under the GPL.
//! - Fonts (only with `i18n`): each has its licence in its folder — GPL 2 or
//!   later, Apache 2.0 or GPL 3, the licence of Bitstream Vera, and the SIL
//!   Open Font License.
//!
//! The GPL also asks for the source of the pictures as far as there is one:
//! a link to the project's repositories next to the download is enough.
//!
//! ## Getting single parts
//!
//! The repository can be fetched without its pictures, and folders added
//! later. For the rules, the pictures of one tribe and one map (some 60 MB):
//!
//! ```text
//! git clone --filter=blob:none --no-checkout https://github.com/widelands/widelands
//! cd widelands
//! git sparse-checkout set --no-cone '/data/**/*.lua' '/data/world/' \
//!     '/data/tribes/**/atlanteans/' '/data/tribes/**/*atlanteans*/' \
//!     '/data/tribes/wares/' '/data/tribes/immovables/' \
//!     '/data/tribes/buildings/partially_finished/' '/data/maps/Crater.wmf/'
//! git checkout 9746dcea8b5c1ad8b3bbb60a7c0fce9ff61d85ea
//! ```
//!
//! The tests use such a folder: set `WUSEL_DATA_WL` to its `data`. Without it
//! they only read the small tribe in `tests/tiny`.

pub mod addon;
pub mod campaigns;
pub mod compat;
pub mod files;
pub mod growth;
pub mod ini;
mod loader;
pub mod lua;
pub mod map;
pub mod model;
mod names;
mod objects;
pub mod po;
pub mod program;
pub mod save;
pub mod sheet;
pub mod start;
pub mod text;
mod tree;

use std::path::PathBuf;

pub use files::Files;
pub use loader::{Options, Translate, animations, load};
pub use model::Data;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("I/O error on {path}: {source}")]
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("file {0} is missing")]
    Missing(String),
    #[error("invalid data: {0}")]
    Invalid(String),
    /// All units that cannot be used, one text for each.
    #[error("{} units are wrong: {}", .0.len(), .0.join("; "))]
    Units(Vec<String>),
}

pub type Result<T> = std::result::Result<T, Error>;
