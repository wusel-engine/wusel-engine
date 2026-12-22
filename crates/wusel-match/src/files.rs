//! Where the files of every game are: `WUSEL_DATA` (Settlers IV) and
//! `WUSEL_DATA_S1` … `_S3`, a folder the player chose, else the places where
//! Ubisoft Connect and GOG install, on Windows or inside Wine and Proton.

use crate::GameId;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use wusel_formats::install;

impl GameId {
    fn variable(self) -> &'static str {
        match self {
            GameId::S4 => "WUSEL_DATA",
            GameId::S1 => "WUSEL_DATA_S1",
            GameId::S2 => "WUSEL_DATA_S2",
            GameId::S3 => "WUSEL_DATA_S3",
        }
    }

    /// The History Edition's number in Ubisoft Connect.
    fn ubisoft_id(self) -> u32 {
        match self {
            GameId::S1 => 11662,
            GameId::S2 => 11783,
            GameId::S3 => 11784,
            GameId::S4 => 11785,
        }
    }

    /// Does `folder` hold this game? (Upper and lower case differ between
    /// the editions.)
    pub fn is_in(self, folder: &Path) -> bool {
        let has = |path: &[&str]| {
            let mut at = folder.to_path_buf();
            path.iter().all(|name| match entry(&at, |n| n.eq_ignore_ascii_case(name)) {
                Some(p) => {
                    at = p;
                    true
                }
                None => false,
            })
        };
        match self {
            GameId::S1 => ["SPAD.PA", "SPAE.PA", "SPAF.PA"].iter().any(|a| has(&["loca", a]) || has(&[a])),
            GameId::S2 => has(&["DATA", "MAP_0_Z.LST"]) && has(&["GFX", "PALETTE"]),
            GameId::S3 => {
                has(&["Map"])
                    && entry(folder, |n| n.eq_ignore_ascii_case("GFX"))
                        .and_then(|gfx| entry(&gfx, |n| n.to_ascii_lowercase().starts_with("siedler3_")))
                        .is_some()
            }
            // on Windows, Settlers III's folders have the same names
            GameId::S4 => folder.join("Gfx").is_dir() && folder.join("Map").is_dir() && !GameId::S3.is_in(folder),
        }
    }
}

/// First entry of a folder whose name `wanted` accepts.
fn entry(folder: &Path, wanted: impl Fn(&str) -> bool) -> Option<PathBuf> {
    let mut found: Vec<PathBuf> = std::fs::read_dir(folder)
        .ok()?
        .flatten()
        .filter(|e| e.file_name().to_str().is_some_and(&wanted))
        .map(|e| e.path())
        .collect();
    found.sort();
    found.into_iter().next()
}

#[derive(Default)]
struct Search {
    /// Folders the player chose, or the platform knows about.
    given: Vec<PathBuf>,
    /// What the search found; `None` before it ran.
    found: Option<BTreeMap<GameId, PathBuf>>,
}

static SEARCH: Mutex<Search> = Mutex::new(Search { given: Vec::new(), found: None });

/// Look in these folders (and the folders in them) first.
pub fn add_folders(folders: impl IntoIterator<Item = PathBuf>) {
    let mut s = SEARCH.lock().unwrap();
    s.given.extend(folders);
    s.found = None;
}

/// The folder of `game`, if it is installed. The first call searches, which
/// can take a moment on a slow disk.
pub fn folder(game: GameId) -> Option<PathBuf> {
    let mut s = SEARCH.lock().unwrap();
    if s.found.is_none() {
        let found = search(&s.given);
        s.found = Some(found);
    }
    s.found.as_ref().and_then(|f| f.get(&game).cloned())
}

/// All games found.
pub fn installed() -> Vec<GameId> {
    GameId::ALL.into_iter().filter(|&g| folder(g).is_some()).collect()
}

/// Search again (after an installation).
pub fn forget() {
    SEARCH.lock().unwrap().found = None;
}

fn search(given: &[PathBuf]) -> BTreeMap<GameId, PathBuf> {
    let mut found = BTreeMap::new();
    for game in GameId::ALL {
        let Some(list) = std::env::var_os(game.variable()).filter(|v| !v.is_empty()) else { continue };
        match std::env::split_paths(&list).find(|p| game.is_in(p)) {
            Some(p) => {
                found.insert(game, p);
            }
            None => log::warn!("{}: {} is not in {}", game.variable(), game.title(), list.display()),
        }
    }
    for folder in given {
        look_in(folder, &mut found);
    }
    for game in GameId::ALL {
        if let Some(p) = install::ubisoft_folder(game.ubisoft_id()).filter(|p| game.is_in(p)) {
            found.entry(game).or_insert(p);
        }
    }
    // Settlers IV has its own search, which also unpacks the Gold Edition
    if !found.contains_key(&GameId::S4)
        && let Some(p) = install::find()
    {
        found.insert(GameId::S4, p);
    }
    // the others often lie next to it
    if let Some(next_to) = found.get(&GameId::S4).and_then(|p| p.parent()).map(Path::to_path_buf) {
        look_in(&next_to, &mut found);
    }
    if found.len() < GameId::ALL.len() {
        const PLACES: [&str; 5] = [
            "Program Files (x86)/Ubisoft/Ubisoft Game Launcher/games",
            "Program Files/Ubisoft/Ubisoft Game Launcher/games",
            "GOG Games",
            "GOG",
            "Program Files (x86)/GOG Galaxy/Games",
        ];
        for drive in install::drives() {
            for place in PLACES {
                look_in(&drive.join(place), &mut found);
            }
        }
    }
    for (game, p) in &found {
        log::info!("{}: {}", game.title(), p.display());
    }
    found
}

/// Games in `folder` itself or in the folders directly in it.
fn look_in(folder: &Path, found: &mut BTreeMap<GameId, PathBuf>) {
    let mut folders: Vec<PathBuf> =
        std::fs::read_dir(folder).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
    folders.sort();
    folders.insert(0, folder.to_path_buf());
    for game in GameId::ALL {
        if !found.contains_key(&game)
            && let Some(p) = folders.iter().find(|p| game.is_in(p))
        {
            found.insert(game, p.clone());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every game is told from the others by its files, whatever the case of
    /// their names.
    #[test]
    fn games_are_recognised() {
        let dir = std::env::temp_dir().join(format!("wusel-games-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for f in ["one/loca/SPAE.PA", "two/data/map_0_z.lst", "two/GFX/PALETTE/x", "three/Gfx/Siedler3_00.dat", "three/Map/x", "four/Gfx/2.gfx", "four/Map/x", "none/x"] {
            let p = dir.join(f);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, b"").unwrap();
        }
        let mut found = BTreeMap::new();
        look_in(&dir, &mut found);
        let names: Vec<_> = found.iter().map(|(g, p)| (*g, p.file_name().unwrap().to_str().unwrap())).collect();
        assert_eq!(names, [(GameId::S4, "four"), (GameId::S1, "one"), (GameId::S2, "two"), (GameId::S3, "three")]);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
