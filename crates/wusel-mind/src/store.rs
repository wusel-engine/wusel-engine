// SPDX-License-Identifier: GPL-3.0-or-later

//! The minds of a player as files: one JSON file each, in a folder of the player's data.
//!
//! A file is written beside the old one and then takes its place, so there is always a whole
//! one. A file that cannot be read is reported and stays where it is.

use crate::recipe::{Bad, Problem, Recipe};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use wusel_match::ai::MOST_RECIPE;

/// More files than this are not looked at.
const MOST_FILES: usize = 500;

#[derive(Serialize, Deserialize)]
struct File {
    /// Made here, not taken from somebody.
    #[serde(default)]
    own: bool,
    mind: Value,
}

/// One that could be read.
#[derive(Debug, Clone, PartialEq)]
pub struct Kept {
    pub recipe: Recipe,
    pub own: bool,
    pub problems: Vec<Problem>,
    pub path: PathBuf,
}

/// One that could not.
#[derive(Debug, Clone, PartialEq)]
pub struct Damaged {
    pub path: PathBuf,
    pub why: String,
}

pub struct Store {
    folder: PathBuf,
}

impl Store {
    /// `folder`: only for minds, for example `minds` in the player's data. It is made when
    /// something is kept.
    pub fn new(folder: impl Into<PathBuf>) -> Store {
        Store { folder: folder.into() }
    }

    /// All of them by name, and the files that are damaged.
    pub fn all(&self) -> (Vec<Kept>, Vec<Damaged>) {
        let (mut good, mut bad) = (Vec::new(), Vec::new());
        let files = std::fs::read_dir(&self.folder).into_iter().flatten().flatten().map(|f| f.path());
        let mut files: Vec<PathBuf> = files.filter(|p| p.extension().is_some_and(|e| e == "json")).take(MOST_FILES).collect();
        files.sort();
        for path in files {
            match read(&path) {
                Ok(kept) => good.push(kept),
                Err(why) => bad.push(Damaged { path, why }),
            }
        }
        good.sort_by_cached_key(|k| (k.recipe.name.to_lowercase(), k.recipe.id.clone()));
        (good, bad)
    }

    fn path(&self, recipe: &Recipe) -> io::Result<PathBuf> {
        // the id is the name of a file: nothing else may be in it
        if !recipe.has_own_id() {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "a mind without a good id"));
        }
        Ok(self.folder.join(format!("{}.json", recipe.id)))
    }

    /// Keep it, in place of the one with the same id.
    pub fn keep(&self, recipe: &Recipe, own: bool) -> io::Result<PathBuf> {
        if !recipe.fits() {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, Bad::TooBig));
        }
        let path = self.path(recipe)?;
        let mind = serde_json::to_value(recipe).map_err(io::Error::other)?;
        let text = serde_json::to_string_pretty(&File { own, mind }).map_err(io::Error::other)?;
        std::fs::create_dir_all(&self.folder)?;
        let new = self.folder.join(format!("{}.new", recipe.id));
        let mut file = std::fs::File::create(&new)?;
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
        drop(file);
        std::fs::rename(&new, &path)?;
        Ok(path)
    }

    /// Keep one that somebody has sent. If the player's own has the same id, the new one gets
    /// another; an older one from somebody is replaced.
    pub fn take(&self, mut recipe: Recipe) -> io::Result<Recipe> {
        let own_has_it = self.path(&recipe).ok().filter(|p| p.exists()).map(|p| read(&p).map_or(true, |k| k.own));
        if own_has_it.unwrap_or(false) || !recipe.has_own_id() {
            recipe.id = crate::recipe::fresh_id();
        }
        self.keep(&recipe, false)?;
        Ok(recipe)
    }

    pub fn delete(&self, recipe: &Recipe) -> io::Result<()> {
        std::fs::remove_file(self.path(recipe)?)
    }
}

fn read(path: &Path) -> Result<Kept, String> {
    // room for the spaces that make it readable
    let most = 8 * MOST_RECIPE as u64;
    let mut text = String::new();
    std::fs::File::open(path).and_then(|f| f.take(most + 1).read_to_string(&mut text)).map_err(|e| e.to_string())?;
    if text.len() as u64 > most {
        return Err(Bad::TooBig.to_string());
    }
    let file: File = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    let (recipe, problems) = Recipe::from_value(file.mind).map_err(|e| match e {
        Bad::Damaged(why) => why,
        e => e.to_string(),
    })?;
    if path.file_stem().is_none_or(|s| s != recipe.id.as_str()) || !recipe.has_own_id() {
        return Err(format!("the file and the id \"{}\" in it do not fit", recipe.id));
    }
    Ok(Kept { recipe, own: file.own, problems, path: path.to_owned() })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_come_back_and_damaged_ones_stay() {
        let folder = std::env::temp_dir().join(format!("wusel-minds-{}", std::process::id()));
        let store = Store::new(&folder);
        assert_eq!(store.all(), (vec![], vec![]), "nothing yet, and nothing made");
        assert!(!folder.exists());
        let make = |id: &str, name: &str| Recipe { id: id.into(), name: name.into(), games: vec!["s4".into()], ..Recipe::default() };
        let (anna, berta) = (make("mind-anna", "anna"), make("mind-berta", "Berta"));
        store.keep(&berta, false).unwrap();
        let path = store.keep(&anna, true).unwrap();
        std::fs::write(folder.join("mind-x.json"), "{ \"own\": true, \"mi").unwrap();
        std::fs::write(folder.join("mind-y.json"), std::fs::read(&path).unwrap()).unwrap();
        let (good, bad) = store.all();
        assert_eq!(good.iter().map(|k| (k.recipe.clone(), k.own)).collect::<Vec<_>>(), [(anna.clone(), true), (berta.clone(), false)]);
        assert_eq!(bad.len(), 2);
        assert!(bad.iter().all(|b| b.path.exists() && !b.why.is_empty()));
        assert!(std::fs::read_dir(&folder).unwrap().flatten().all(|f| f.path().extension().is_some_and(|e| e == "json")), "nothing half written");

        // somebody sends a changed one of mine, and a new version of theirs
        let theirs = store.take(Recipe { about: "changed".into(), ..anna.clone() }).unwrap();
        assert!(theirs.id != anna.id && store.all().0.len() == 3);
        assert_eq!(store.take(Recipe { about: "2".into(), ..berta.clone() }).unwrap().id, berta.id);
        assert_eq!(store.all().0.len(), 3);
        for bad in ["../mind-a", "mind-../x", "mind-", "style-rusher", "mind-A"] {
            assert!(store.keep(&make(bad, "x"), true).is_err(), "{bad}");
        }
        store.delete(&anna).unwrap();
        assert!(!path.exists());
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
