// Ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
// Copyright (c) 2015 - 2018
// The original is under the MIT License, see LICENSE-JSETTLERS.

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

pub struct Graphics {
    folder: PathBuf,
    files: HashMap<u8, PathBuf>,
    edition: Option<Edition>,
    loaded: Mutex<HashMap<u8, Arc<DatFile>>>,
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
        let files = dat_files(folder)?
            .into_iter()
            .filter_map(|p| Some((file_number(&p)?, p)))
            .collect();
        Ok(Self {
            folder: folder.to_owned(),
            files,
            edition: None,
            loaded: Mutex::default(),
        })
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
        let file = Arc::new(DatFile::open(path)?.with_mapping(mapping));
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
