//! Readers for the data files of the original game. Nothing here ships game
//! data; everything is read from the user's installation at runtime.

pub mod bink;
pub mod cfg;
pub mod checksum;
pub mod compress;
pub mod crypt;
pub mod cur;
pub mod defines;
pub mod exe;
pub mod gamedata;
pub mod gfx;
pub mod guidat;
pub mod home;
pub mod install;
pub mod landtex;
pub mod libarchive;
pub mod map;
pub mod own;
pub mod reader;
pub mod sound;
mod sound_ids;
pub mod text;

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
}

pub type Result<T> = std::result::Result<T, Error>;

pub(crate) fn read_file(path: &std::path::Path) -> Result<Vec<u8>> {
    std::fs::read(install::resolve(path)).map_err(|source| Error::Io {
        path: path.to_owned(),
        source,
    })
}
