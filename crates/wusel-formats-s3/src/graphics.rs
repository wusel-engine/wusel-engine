// Ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
// Copyright (c) 2015 - 2018
// The original is under the MIT License, see NOTICE.md.

//! The game's `GFX` folder: finds the graphics files and loads them on demand.

use crate::{
    Error, Result,
    color::ColorFormat,
    contents::{Action, Direction, Good, People, PictureRef, Settler, settlers},
    gfx::{DatFile, file_number},
    io_error,
    picture::LayeredPicture,
    version::{Edition, Hashes},
};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, PoisonError},
};

/// Where other graphics were handed over, see [`use_pack`].
static PACK: Mutex<Option<PathBuf>> = Mutex::new(None);

/// Names the folder that [`pack`] answers with from now on: graphics made by
/// players, `Siedler3_….dat` like the game's own.
pub fn use_pack(folder: Option<PathBuf>) {
    *PACK.lock().unwrap_or_else(PoisonError::into_inner) = folder;
}

pub fn pack() -> Option<PathBuf> {
    PACK.lock().unwrap_or_else(PoisonError::into_inner).clone()
}

pub struct Graphics {
    folder: PathBuf,
    files: HashMap<u8, PathBuf>,
    /// Drawn in place of the game's own.
    others: HashMap<u8, PathBuf>,
    edition: Option<Edition>,
    loaded: Mutex<HashMap<u8, Arc<DatFile>>>,
}

/// The files by their numbers.
fn numbered(folder: &Path) -> Result<HashMap<u8, PathBuf>> {
    Ok(dat_files(folder)?.into_iter().filter_map(|p| Some((file_number(&p)?, p))).collect())
}

fn same_numbers(a: &DatFile, b: &DatFile) -> bool {
    let of = |f: &DatFile| (f.settler_count(), f.gui_count(), f.landscape_count());
    of(a) == of(b)
}

/// All `.dat` files of a folder, one per name in case both colour formats are
/// there, sorted by name.
fn dat_files(folder: &Path) -> Result<Vec<PathBuf>> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(folder).map_err(|e| io_error(folder, e))? {
        let path = entry.map_err(|e| io_error(folder, e))?.path();
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        found.push((name.to_ascii_uppercase(), path));
    }
    found.sort();
    let stem = |name: &str| name.split('.').next().unwrap_or_default().to_owned();
    found.dedup_by(|b, a| stem(&a.0) == stem(&b.0));
    found.retain(|(name, path)| {
        ColorFormat::ALL
            .iter()
            .any(|f| name.ends_with(&f.file_suffix().to_ascii_uppercase()))
            && path.is_file()
    });
    Ok(found.into_iter().map(|(_, path)| path).collect())
}

impl Graphics {
    /// Looks for the files; reads none of them yet.
    pub fn open(folder: &Path) -> Result<Self> {
        Ok(Self {
            folder: folder.to_owned(),
            files: numbered(folder)?,
            others: HashMap::new(),
            edition: None,
            loaded: Mutex::default(),
        })
    }

    /// Draws what this folder has in place of the game's own files. One that
    /// cannot be read, or that this copy of the game has nothing for, is left
    /// out.
    pub fn with_pack(mut self, folder: &Path) -> Self {
        self.others = numbered(folder).unwrap_or_default();
        self.others.retain(|n, _| self.files.contains_key(n));
        self.loaded = Mutex::default();
        self
    }

    /// Uses the numbering of an edition, see [`Graphics::detect_edition`].
    pub fn with_edition(mut self, edition: Option<Edition>) -> Self {
        self.edition = edition;
        self.loaded = Mutex::default();
        self
    }

    /// JSettlers' number for the edition these files belong to. Decodes a few
    /// thousand pictures, so keep the result. Unreadable files are skipped.
    pub fn edition_id(&self) -> Result<i64> {
        let mut all = Vec::new();
        for path in dat_files(&self.folder)? {
            if let Ok(file) = DatFile::open(&path) {
                all.extend(file.settler_hashes().0);
                all.extend(file.gui_hashes().0);
            }
        }
        Ok(Hashes(all).hash())
    }

    /// `None` = numbered like the Gold Edition.
    pub fn detect_edition(&self) -> Result<Option<Edition>> {
        self.edition_id().map(Edition::from_id)
    }

    /// Numbers of the files present, sorted.
    pub fn numbers(&self) -> Vec<u8> {
        let mut numbers: Vec<_> = self.files.keys().copied().collect();
        numbers.sort();
        numbers
    }

    pub fn path(&self, number: u8) -> Option<&Path> {
        self.files.get(&number).map(PathBuf::as_path)
    }

    /// The file `Siedler3_<number>`, read on first use and then kept.
    pub fn file(&self, number: u8) -> Result<Arc<DatFile>> {
        let mut loaded = self.loaded.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(file) = loaded.get(&number) {
            return Ok(file.clone());
        }
        let path = self
            .path(number)
            .ok_or_else(|| Error::NotFound(format!("graphics file {number:02}")))?;
        let mapping = self.edition.and_then(|e| e.file(number));
        let own = DatFile::open(path)?;
        let other = self.others.get(&number).and_then(|p| DatFile::open(p).ok());
        let file = Arc::new(match other {
            // made from this edition's files, else from those of the Gold Edition
            Some(other) if same_numbers(&other, &own) => other.with_mapping(mapping),
            Some(other) => other,
            None => own.with_mapping(mapping),
        });
        loaded.insert(number, file.clone());
        Ok(file)
    }

    /// Forgets the files read so far.
    pub fn unload(&self) {
        self.loaded
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clear();
    }

    /// Any picture named by the tables in [`crate::contents`].
    pub fn picture(&self, link: PictureRef) -> Result<LayeredPicture> {
        let plain = |picture| LayeredPicture {
            picture,
            player: None,
            shadow: None,
        };
        match link {
            PictureRef::Settler {
                file,
                sequence,
                frame,
            } => self.file(file)?.settler(sequence as usize, frame as usize),
            PictureRef::Gui { file, index } => self.file(file)?.gui(index as usize).map(plain),
            PictureRef::Landscape { file, index } => {
                self.file(file)?.landscape(index as usize).map(plain)
            }
        }
    }

    /// A settler doing something, at a progress of 0 to 1. Takes the Romans'
    /// picture if the people has none of its own.
    pub fn settler(
        &self,
        people: People,
        settler: Settler,
        action: Action,
        good: Good,
        direction: Direction,
        progress: f32,
    ) -> Result<LayeredPicture> {
        let picture = |people| {
            let animation = settlers::animation(people, settler, action, good, direction);
            self.picture(animation.at(progress))
        };
        match picture(people) {
            Err(Error::NotFound(_)) if people != People::Roman => picture(People::Roman),
            other => other,
        }
    }
}
