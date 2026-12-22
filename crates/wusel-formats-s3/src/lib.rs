//! Readers for the data files of The Settlers III. Nothing here ships game
//! data; everything is read from the user's installation at runtime.
//!
//! The format knowledge comes from JSettlers (MIT License, see
//! `LICENSE-JSETTLERS`), an open-source remake.
//!
//! ```no_run
//! use std::path::Path;
//! use wusel_formats_s3::{contents::*, graphics::Graphics, map::{MapFile, types}};
//!
//! # fn main() -> wusel_formats_s3::Result<()> {
//! let game = std::env::var(wusel_formats_s3::DATA_VARIABLE).unwrap();
//! let graphics = Graphics::open(&Path::new(&game).join("GFX"))?;
//!
//! // a Roman castle: draw shadow, player layer (times the colour), picture,
//! // each at the building's place on the screen plus its offset
//! let castle = building(People::Roman, Building::Castle).unwrap();
//! for &part in castle.finished {
//!     let layers = graphics.picture(part)?;
//!     let (shadow, player, picture) = (&layers.shadow, &layers.player, &layers.picture);
//!     // or everything in one picture:
//!     let flat = layers.compose(ui::player_color(0));
//! }
//!
//! // ground: one texture for everything, and the triangles that use it
//! let map = MapFile::open(&Path::new(&game).join("S3/MIS_M/R/R3.MAP"))?;
//! let area = map.area()?;
//! let atlas = landscape::atlas(&*graphics.file(landscape::FILE)?)?; // 1024x1024 RGBA
//! let ground = |x: i32, y: i32| {
//!     let tile = area.tile(x.max(0) as u32, y.max(0) as u32);
//!     tile.and_then(|t| t.landscape_type()).unwrap_or(Landscape::Water8)
//! };
//! for triangle in landscape::triangles(10, 20, ground) {
//!     // triangle.points: map points (x, y); on the screen x * 16 - y * 8, y * 9
//!     // triangle.uv: atlas coordinates of the three corners
//! }
//!
//! // everything standing on the map
//! let players = map.players()?;
//! for b in map.buildings()? {
//!     let kind = types::building(b.kind); // None: not in JSettlers' tables
//!     let people = players.get(b.player as usize).and_then(|p| p.people);
//! }
//! # Ok(())
//! # }
//! ```

pub mod color;
pub mod contents;
pub mod gfx;
pub mod graphics;
pub mod map;
pub mod picture;
pub mod reader;
pub mod sound;
pub mod version;

/// Environment variable naming the installation folder.
pub const DATA_VARIABLE: &str = "WUSEL_DATA_S3";

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("I/O error on {path}: {source}")]
    Io {
        path: std::path::PathBuf,
        source: std::io::Error,
    },
    #[error("unexpected end of data at offset {0}")]
    Eof(usize),
    #[error("invalid data: {0}")]
    Invalid(String),
    #[error("not found: {0}")]
    NotFound(String),
}

pub type Result<T> = std::result::Result<T, Error>;

pub(crate) fn invalid<T>(message: impl Into<String>) -> Result<T> {
    Err(Error::Invalid(message.into()))
}

pub(crate) fn io_error(path: &std::path::Path, source: std::io::Error) -> Error {
    Error::Io {
        path: path.to_owned(),
        source,
    }
}

pub(crate) fn read_file(path: &std::path::Path) -> Result<Vec<u8>> {
    std::fs::read(path).map_err(|source| io_error(path, source))
}
