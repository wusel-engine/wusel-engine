// SPDX-License-Identifier: GPL-3.0-or-later

//! Readers for the data files of The Settlers II (Gold and History Edition).
//! Nothing here ships game data; everything is read from the user's
//! installation at runtime. Most readers are ported from libsiedler2, the
//! tables in [`content`] and [`terrain`] from s25client; see the file headers.
//!
//! ```no_run
//! use std::path::Path;
//! use wusel_formats_s2::{Archive, Map, Palette, resolve};
//! use wusel_formats_s2::content::{Building, Nation, PALETTE};
//! use wusel_formats_s2::terrain::Textures;
//!
//! # fn main() -> wusel_formats_s2::Result<()> {
//! let root = Path::new("the game's folder");
//!
//! // The Roman headquarters in the second player's colour. Draw both pictures
//! // at the building's position minus their origin, the shadow first.
//! let palette = Palette::open(&resolve(root, PALETTE))?;
//! let romans = Archive::open(&resolve(root, Nation::Romans.file(false)))?;
//! let sprite = Building::Headquarters.sprite();
//! let shadow = sprite.shadow.and_then(|n| romans.picture(n));
//! let shadow = shadow.map(|p| p.rgba(&palette));
//! let house = romans.picture(sprite.picture);
//! let house = house.map(|p| p.rgba_player(&palette, palette.player_ramp(1)));
//!
//! // A map and the textures of its terrain.
//! let map = Map::open(&resolve(root, "DATA/MAPS/MISS200.WLD"))?;
//! let textures = Textures::open(root, map.landscape()?)?;
//! let atlas = textures.file.picture.rgba(&textures.file.palette);
//! let (below, right) = map.terrains(10, 20);
//! if let Some(t) = textures.landscape.terrain(below) {
//!     let corners = t.upright(); // in pixels of the atlas
//! }
//! if let Some(t) = textures.landscape.terrain(right) {
//!     let corners = t.upside_down();
//! }
//! let starts = map.start_positions();
//! # Ok(())
//! # }
//! ```

pub mod archive;
pub mod bob;
pub mod content;
pub mod extra;
pub mod font;
pub mod lbm;
pub mod map;
pub mod midi;
pub mod palette;
pub mod picture;
pub mod reader;
pub mod script;
pub mod shade;
pub mod sound;
pub mod terrain;
pub mod text;

use std::path::{Path, PathBuf};

pub use archive::{Archive, Item};
pub use map::Map;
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
pub fn resolve(root: &Path, relative: &str) -> PathBuf {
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
