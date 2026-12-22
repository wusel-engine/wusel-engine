// SPDX-License-Identifier: GPL-3.0-or-later

//! The player's presets: JSON files in one folder.

use crate::preset::{Preset, RECOMMENDED, clean_name};
use crate::{OPTIONS, Report};
use std::io::{Error, Result};
use std::path::PathBuf;

pub struct Store {
    pub dir: PathBuf,
}

impl Store {
    fn path(&self, id: &str) -> PathBuf {
        self.dir.join(format!("{id}.json"))
    }

    /// The built-in presets, then the player's by name.
    pub fn list(&self) -> Vec<Preset> {
        let mut own: Vec<Preset> = std::fs::read_dir(&self.dir)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| {
                let p = e.path();
                let id = p.file_stem()?.to_str().filter(|_| p.extension().is_some_and(|x| x == "json"))?;
                Some(self.read(id)?.0)
            })
            .collect();
        own.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()).then(a.id.cmp(&b.id)));
        (0..=RECOMMENDED).map(Preset::builtin).chain(own).collect()
    }

    pub fn load(&self, id: &str) -> Option<Preset> {
        Preset::by_id(id).or_else(|| Some(self.read(id)?.0))
    }

    /// One of the player's own, with what could not be read.
    pub fn read(&self, id: &str) -> Option<(Preset, Report)> {
        let id = Some(id).filter(|id| valid_id(id) && Preset::by_id(id).is_none())?;
        Preset::from_json(id, &std::fs::read_to_string(self.path(id)).ok()?)
    }

    pub fn save(&self, p: &Preset) -> Result<()> {
        if !p.custom || !valid_id(&p.id) || Preset::by_id(&p.id).is_some() {
            return Err(Error::other("not a custom preset"));
        }
        std::fs::create_dir_all(&self.dir)?;
        // a crash in the middle must not cost a preset
        let new = self.dir.join(format!("{}.new", p.id));
        std::fs::write(&new, p.to_json())?;
        std::fs::rename(&new, self.path(&p.id))
    }

    /// Give a preset without a file (from a text, or [`Preset::own`]) one of its
    /// own.
    pub fn add(&self, mut p: Preset) -> Result<Preset> {
        p.custom = true;
        p.id = self.new_id(&p.name);
        self.save(&p)?;
        Ok(p)
    }

    /// A personal copy of `from` named `name` (saved).
    pub fn copy(&self, from: &Preset, name: &str) -> Result<Preset> {
        let mut p = Preset { name: clean_name(name), ..from.clone() };
        // what a built-in one is today, not what it will be some day
        for o in OPTIONS.iter().filter(|o| o.in_presets()) {
            p.values.insert(o.key.into(), from.value(o));
        }
        self.add(p)
    }

    pub fn rename(&self, id: &str, name: &str) -> Result<Preset> {
        let mut p = self.load(id).filter(|p| p.custom).ok_or_else(|| Error::other("no such preset"))?;
        let name = clean_name(name);
        if !name.is_empty() {
            p.name = name;
        }
        self.save(&p)?;
        Ok(p)
    }

    pub fn delete(&self, id: &str) -> Result<()> {
        if Preset::by_id(id).is_some() || !valid_id(id) {
            return Err(Error::other("a built-in preset"));
        }
        std::fs::remove_file(self.path(id))
    }

    /// A file id for a new preset named `name`.
    fn new_id(&self, name: &str) -> String {
        let letters: String = name.to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
        let mut slug = letters.split('-').filter(|s| !s.is_empty()).collect::<Vec<_>>().join("-");
        slug.truncate(24);
        if slug.is_empty() {
            slug = "preset".into();
        }
        let mut id = format!("my-{slug}");
        let mut n = 2;
        while self.path(&id).exists() {
            id = format!("my-{slug}-{n}");
            n += 1;
        }
        id
    }
}

/// Ids are file names: letters, digits and dashes.
fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 40 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}
