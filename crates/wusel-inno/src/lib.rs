// SPDX-License-Identifier: GPL-3.0-or-later

//! The files in a setup program made with Inno Setup, such as those of GOG, without running it:
//! which ones there are, and what is in them. Nothing in the program is believed: sizes are
//! counted, names are only names, and every file is compared with the checksum it came with.
//!
//! Written after innoextract (<https://constexpr.org/innoextract/>, commit 6e9e34ed0876),
//! Copyright (C) 2011-2020 Daniel Scharrer <daniel@constexpr.org>, under the zlib licence (see
//! `NOTICE.md`). This is not innoextract but an altered part of it in another language: only
//! setups since Inno Setup 5.3.9 (2010), and only what is needed for the files.
//!
//! ```no_run
//! let setup = wusel_inno::Setup::open("setup_game.exe".as_ref())?;
//! let mut unpack = setup.unpack();
//! for file in setup.files() {
//!     std::io::copy(&mut unpack.file(file), &mut std::io::sink())?;
//! }
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

mod data;
mod gog;
mod head;
mod pe;

pub use data::{Content, Unpack};

use std::fs::File as OnDisk;
use std::io::{BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("not made with Inno Setup")]
    NotInno,
    /// Older than 2010, or newer than what we know.
    #[error("made with an Inno Setup we do not read: {0}")]
    Version(String),
    /// Only half of it: another file has to lie beside it.
    #[error("the file {0} belongs beside it")]
    Missing(String),
    #[error("needs a password")]
    Locked,
    #[error("damaged: {0}")]
    Broken(String),
    #[error(transparent)]
    Io(#[from] std::io::Error),
}

pub type Result<T> = std::result::Result<T, Error>;

pub(crate) fn broken<T>(why: impl Into<String>) -> Result<T> {
    Err(Error::Broken(why.into()))
}

/// One that the setup would put into the folder of the program.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct File {
    /// Below that folder, with `/`. As the setup says it: never a path to use unchecked.
    pub name: String,
    pub bytes: u64,
    /// Only for these languages (`en-US`), as it is written there. Empty: for all.
    pub languages: Vec<String>,
    /// Where its parts lie, one after the other.
    parts: Vec<data::Part>,
}

impl File {
    /// Those with less of it are quicker to unpack first.
    fn place(&self) -> (u32, u32, u64) {
        self.parts.first().map_or((0, 0, 0), |p| (p.chunk.slice, p.chunk.at, p.at))
    }
}

/// A setup program that was read; it stays closed until something is unpacked.
#[derive(Debug, Clone)]
pub struct Setup {
    /// The name of what it installs.
    pub name: String,
    /// Who made it: `GOG.com`.
    pub publisher: String,
    /// Its version, as the maker writes it.
    pub version: String,
    /// Of Inno Setup.
    pub made_with: String,
    place: data::Place,
    files: Vec<File>,
}

impl Setup {
    /// Is it such a program? A short look at a few places of the file.
    pub fn is_one(path: &Path) -> bool {
        OnDisk::open(path).is_ok_and(|f| pe::table(&mut BufReader::new(f)).is_ok())
    }

    pub fn open(path: &Path) -> Result<Setup> {
        let mut file = BufReader::new(OnDisk::open(path)?);
        let table = pe::table(&mut file)?;
        file.seek(SeekFrom::Start(table.head.into()))?;
        let mut id = [0; 64];
        file.read_exact(&mut id)?;
        let head = head::read(&mut file, &id)?;
        let place = data::Place {
            setup: path.to_path_buf(),
            inside: (table.data != 0).then_some(table.data.into()),
            names: [path.file_stem().map(|s| s.to_string_lossy().into_owned()), Some(head.base.clone())]
                .into_iter()
                .flatten()
                .filter(|n| !n.is_empty() && !n.contains(['/', '\\', ':']))
                .collect(),
            each: head.slices_per_disk.max(1),
        };
        let mut files = gog::join(head.files, &head.data)?;
        // in this order nothing has to be unpacked twice
        files.sort_by_key(File::place);
        Ok(Setup { name: head.name, publisher: head.publisher, version: head.version, made_with: head.made_with, place, files })
    }

    /// In the order in which unpacking them is quickest.
    pub fn files(&self) -> &[File] {
        &self.files
    }

    pub fn unpack(&self) -> Unpack {
        Unpack::new(self.place.clone())
    }

    /// The other files that hold a part of it and have to lie beside it: which one is not there?
    pub fn missing(&self) -> Option<PathBuf> {
        let last = self.files.iter().flat_map(|f| &f.parts).map(|p| p.chunk.last_slice).max()?;
        (0..=last).find_map(|n| self.place.missing(n))
    }
}
