// SPDX-License-Identifier: GPL-3.0-or-later

//! The minds of a player as files: one JSON file each, in a folder of the player's data.
//!
//! A file is written beside the old one and then takes its place, so there is always a whole
//! one. A file that cannot be read is reported and stays where it is.
//!
//! Who writes programs puts `<name>.lua` into the same folder: it is a mind too, with the id
//! `mind-<name>`. If the editor has kept one with that id, the script and what its head says take
//! their places in there as soon as the program is the newer file.

use crate::recipe::{Bad, ID, Problem, Recipe};
use crate::script;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::time::SystemTime;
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
        for path in self.files("json") {
            match read(&path) {
                Ok(kept) => good.push(kept),
                Err(why) => bad.push(Damaged { path, why }),
            }
        }
        for path in self.files("lua") {
            let id = id_of(&path);
            let kept = good.iter().position(|k: &Kept| k.recipe.id == id);
            if kept.is_some_and(|i| changed(&good[i].path) >= changed(&path)) {
                continue;
            }
            let base = kept.map_or_else(|| Recipe { id, ..Recipe::default() }, |i| good[i].recipe.clone());
            let read = text(&path, MOST_RECIPE as u64).and_then(|t| script::read(&t, &base));
            match read {
                Ok(mut recipe) => {
                    let problems = recipe.tidy();
                    if let Some(i) = kept {
                        good.remove(i);
                    }
                    good.push(Kept { recipe, own: true, problems, path });
                }
                Err(why) => bad.push(Damaged { path, why }),
            }
        }
        good.sort_by_cached_key(|k| (k.recipe.name.to_lowercase(), k.recipe.id.clone()));
        (good, bad)
    }

    fn files(&self, kind: &str) -> Vec<PathBuf> {
        let files = std::fs::read_dir(&self.folder).into_iter().flatten().flatten().map(|f| f.path());
        let mut files: Vec<PathBuf> = files.filter(|p| p.extension().is_some_and(|e| e == kind)).take(MOST_FILES).collect();
        files.sort();
        files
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
        wusel_files::replace(&path, text.as_bytes())?;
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

    /// The program it comes from goes as well: otherwise it would be back at once.
    pub fn delete(&self, recipe: &Recipe) -> io::Result<()> {
        let path = self.path(recipe)?;
        let programs = self.files("lua").into_iter().filter(|p| id_of(p) == recipe.id).collect::<Vec<_>>();
        if programs.is_empty() || path.exists() {
            std::fs::remove_file(path)?;
        }
        programs.iter().try_for_each(std::fs::remove_file)
    }
}

/// Of a program, by the name of its file.
fn id_of(path: &Path) -> String {
    let name = path.file_stem().unwrap_or_default().to_string_lossy().to_lowercase();
    let letters: String = name.chars().filter(char::is_ascii_alphanumeric).take(24).collect();
    if letters.is_empty() {
        // (FNV: nothing of it can stand in an id)
        let hash = name.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3));
        return format!("{ID}{hash:x}");
    }
    format!("{ID}{letters}")
}

fn changed(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).and_then(|m| m.modified()).ok()
}

fn text(path: &Path, most: u64) -> Result<String, String> {
    let mut text = String::new();
    std::fs::File::open(path).and_then(|f| f.take(most + 1).read_to_string(&mut text)).map_err(|e| e.to_string())?;
    if text.len() as u64 > most { Err(Bad::TooBig.to_string()) } else { Ok(text) }
}

fn read(path: &Path) -> Result<Kept, String> {
    // room for the spaces that make it readable
    let text = text(path, 8 * MOST_RECIPE as u64)?;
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

    #[test]
    fn a_program_is_a_mind_too() {
        let folder = std::env::temp_dir().join(format!("wusel-programs-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let store = Store::new(&folder);
        let program = folder.join("Night Owl.lua");
        std::fs::write(&program, "computer{ name = \"Owl\", character = { attack = 90 } }\nme:expand(1)").unwrap();
        std::fs::write(folder.join("broken.lua"), "computer{ name = ").unwrap();
        std::fs::write(folder.join("猫.lua"), "computer{ name = \"猫\" }").unwrap();
        let (good, bad) = store.all();
        let names: Vec<_> = good.iter().map(|k| (k.recipe.name.as_str(), k.own, k.recipe.has_own_id())).collect();
        assert_eq!((names, bad.len()), (vec![("Owl", true, true), ("猫", true, true)], 1));
        let mut owl = good[0].recipe.clone();
        assert_eq!((owl.id.as_str(), owl.games.len(), owl.character["attack"]), ("mind-nightowl", 2, 90));

        // changed in the editor: what stands there counts, until the program is changed again
        let age = |path: &Path, seconds: u64| {
            std::fs::File::options()
                .write(true)
                .open(path)
                .unwrap()
                .set_modified(SystemTime::now() - std::time::Duration::from_secs(seconds))
                .unwrap()
        };
        age(&program, 60);
        owl.name = "Uhu".into();
        owl.plan.push(crate::recipe::Stage { key: 1, minutes: 5, ..Default::default() });
        let kept = store.keep(&owl, true).unwrap();
        let named = |name: &str| store.all().0.into_iter().find(|k| k.recipe.name == name);
        assert_eq!(named("Uhu").unwrap().recipe, owl);
        age(&kept, 90);
        let again = named("Owl").unwrap().recipe;
        assert!(named("Uhu").is_none() && again.plan == owl.plan, "the plan stays, the head says the name");
        store.delete(&again).unwrap();
        assert!(named("Owl").is_none() && !program.exists() && !kept.exists());
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
