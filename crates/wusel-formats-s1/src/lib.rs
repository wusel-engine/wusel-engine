// SPDX-License-Identifier: GPL-3.0-or-later

//! Readers for the data files of The Settlers (the first one, History
//! Edition), and the generator that makes its worlds from their numbers.
//! Nothing here ships game data; everything is read from the user's
//! installation at runtime.
//!
//! ```no_run
//! use std::path::Path;
//! use wusel_formats_s1::content::{Building, Good, palette, shadow};
//! use wusel_formats_s1::map::{Direction, Map, Size};
//! use wusel_formats_s1::{Game, Language, animation, ground, mission, settler};
//!
//! # fn main() -> wusel_formats_s1::Result<()> {
//! let game = Game::open(Path::new("the game's folder"))?;
//! let archive = game.archive(Language::from_code("en"))?;
//! let colors = archive.palette(palette::GAME)?;
//!
//! // A house. Draw both pictures at the building's point plus their own
//! // offset, the shadow first.
//! let house = Building::Sawmill.picture();
//! let shadow = archive.picture(shadow(house))?.rgba(&colors);
//! let house = archive.picture(house)?.rgba(&colors);
//!
//! // The second player's carrier with a fish, walking uphill to the right.
//! let animations = archive.animations()?;
//! let walk = animation::walking(Direction::Right, 1).unwrap_or(0);
//! let look = settler::carrier_with(Good::Fish);
//! if let Some(phase) = animations.phase(walk, 100)
//!     && let Some(parts) = settler::parts(look, phase.frame)
//! {
//!     let carrier = settler::figure(&archive, parts, 1)?.rgba(&colors);
//!     let feet = (phase.x, phase.y); // from the settler's map point
//! }
//!
//! // The first mission's world and a piece of it.
//! let map = Map::generate(mission::MISSIONS[0].map, Size::MISSION);
//! let picture = ground::draw(&archive, &map, (0, 0), (640, 480))?.rgba(&colors);
//! # Ok(())
//! # }
//! ```

pub mod animation;
pub mod archive;
pub mod content;
pub mod game;
mod generator;
pub mod ground;
pub mod map;
pub mod mission;
pub mod palette;
pub mod picture;
pub mod random;
pub mod reader;
pub mod save;
pub mod settler;
pub mod sound;
pub mod text;

use std::path::{Path, PathBuf};

pub use archive::Archive;
pub use game::{Game, Language};
pub use map::{Map, MapNumber};
pub use palette::Palette;
pub use picture::{Image, Picture};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("I/O error on {path}: {source}")]
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("unexpected end of data at offset {0}")]
    Eof(usize),
    #[error("invalid data: {0}")]
    Invalid(String),
}

pub type Result<T> = std::result::Result<T, Error>;

pub(crate) fn invalid<T>(msg: impl Into<String>) -> Result<T> {
    Err(Error::Invalid(msg.into()))
}

/// Finds `relative` (with `/`) below `root`, ignoring upper and lower case.
/// Returns the plain joined path when there is no such file.
pub(crate) fn resolve(root: &Path, relative: &str) -> PathBuf {
    let mut path = root.to_owned();
    for part in relative.split('/').filter(|p| !p.is_empty()) {
        let exact = path.join(part);
        path = if exact.exists() {
            exact
        } else {
            std::fs::read_dir(&path)
                .into_iter()
                .flatten()
                .flatten()
                .find(|e| e.file_name().to_string_lossy().eq_ignore_ascii_case(part))
                .map_or(exact, |e| e.path())
        };
    }
    path
}

pub(crate) fn read_file(path: &Path) -> Result<Vec<u8>> {
    std::fs::read(path).map_err(|source| Error::Io {
        path: path.to_owned(),
        source,
    })
}
