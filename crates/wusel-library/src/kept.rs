// SPDX-License-Identifier: GPL-3.0-or-later

//! What the player has decided about their sources: folders that are only
//! watched where they are, sources that are switched off, packs that are a
//! campaign. A small file beside the maps, `library/sources.json`.

use crate::known::Known;
use crate::store::Folders;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use wusel_formats::home;

const FILE: &str = "sources.json";
/// The newest layout this version reads. Fields it does not know are kept.
const FORMAT: u32 = 1;

/// A folder of the player's own. Nothing in it is ever changed.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Watched {
    #[serde(serialize_with = "written", deserialize_with = "read")]
    pub folder: PathBuf,
    /// Id of the known source, or [`crate::index::OWN`].
    pub source: String,
    /// `maps`, or `graphics`, `music` or `instruments` of the game.
    pub what: String,
    /// `s1` … `wl`; empty for maps, which may be of several.
    pub game: String,
    /// Seconds since 1970.
    pub added: u64,
}

/// (what lies beside the program moves with it)
fn written<S: Serializer>(folder: &Path, to: S) -> Result<S::Ok, S::Error> {
    home::written(folder).serialize(to)
}

fn read<'a, D: Deserializer<'a>>(from: D) -> Result<PathBuf, D::Error> {
    PathBuf::deserialize(from).map(|p| home::read(&p))
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Kept {
    format: u32,
    pub watched: Vec<Watched>,
    /// Ids of known sources, or [`crate::index::OWN`].
    pub off: BTreeSet<String>,
    /// Ids of packs whose maps belong together.
    pub campaigns: BTreeSet<String>,
    #[serde(flatten)]
    other: serde_json::Map<String, serde_json::Value>,
}

impl Kept {
    /// A damaged file is as good as none, and stays beside the new one.
    pub fn read(folders: &Folders) -> Kept {
        let path = folders.maps.join(FILE);
        let Ok(text) = std::fs::read(&path) else { return Kept::default() };
        serde_json::from_slice(&text).unwrap_or_else(|e| {
            log::warn!("{}: {e}", path.display());
            _ = std::fs::copy(&path, path.with_extension("damaged"));
            Kept::default()
        })
    }

    pub fn write(&mut self, folders: &Folders) -> std::io::Result<()> {
        self.format = self.format.max(FORMAT);
        wusel_files::replace(&folders.maps.join(FILE), &serde_json::to_vec_pretty(self)?)
    }

    /// At start, if everything is beside the program: folders that move with it are written as seen
    /// from there, whenever they were added.
    pub fn move_along(folders: &Folders) {
        let path = folders.maps.join(FILE);
        if !home::is_portable() || !path.is_file() {
            return;
        }
        let mut kept = Kept::read(folders);
        let now = std::fs::read(path).unwrap_or_default();
        if serde_json::to_vec_pretty(&kept).is_ok_and(|new| new != now)
            && let Err(e) = kept.write(folders)
        {
            log::warn!("{FILE}: {e}");
        }
    }

    pub fn is_on(&self, source: &str) -> bool {
        !self.off.contains(source)
    }
}

/// Folders for the list of maps, and those in them that it leaves out. Reads
/// only the small file, so it can be asked before everything else is known.
pub fn map_places(folders: &Folders) -> (Vec<PathBuf>, Vec<PathBuf>) {
    places(folders, &Kept::read(folders))
}

pub(crate) fn places(folders: &Folders, kept: &Kept) -> (Vec<PathBuf>, Vec<PathBuf>) {
    let mut wanted = folders.map_folders();
    let mut without = Vec::new();
    let known = |id: &str| crate::known::find(id);
    for off in &kept.off {
        let parts = [off.as_str()].into_iter().chain(known(off).into_iter().flat_map(|k| k.parts.iter().map(String::as_str)));
        let games: Vec<&str> = known(off).map_or(crate::store::GAMES.to_vec(), |k| k.games.iter().map(String::as_str).collect());
        without.extend(parts.flat_map(|p| games.iter().map(move |g| (g, p))).map(|(g, p)| folders.maps.join(g).join(p)));
    }
    for w in kept.watched.iter().filter(|w| w.what == MAPS && kept.is_on(&w.source)) {
        wanted.push(w.folder.clone());
        without.extend(known(&w.source).into_iter().flat_map(|k| left_out(k, &w.folder)));
    }
    without.retain(|f| f.is_dir());
    (wanted, without)
}

pub const MAPS: &str = "maps";
pub const GRAPHICS: &str = "graphics";
pub const MUSIC: &str = "music";
/// A SoundFont, for the notes of the games.
pub const INSTRUMENTS: &str = "instruments";
/// People, houses and wares for the view in 3D.
pub const MODELS: &str = "models";
/// Trees, stones and ground for the view in 3D.
pub const NATURE: &str = "nature";
/// Our own pictures for mixed games.
pub const DRAWINGS: &str = "drawings";

/// Folders of a pack that stay out: in it, or in the one folder it consists of.
fn left_out(known: &Known, folder: &Path) -> Vec<PathBuf> {
    let below = |f: &Path| -> Vec<PathBuf> { std::fs::read_dir(f).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect() };
    let first = if known.leave_out.is_empty() { Vec::new() } else { below(folder) };
    let second: Vec<PathBuf> = first.iter().flat_map(|f| below(f)).collect();
    let name = |p: &PathBuf| p.file_name().is_some_and(|n| known.leave_out.contains(&crate::names::safe(&n.to_string_lossy())));
    first.into_iter().chain(second).filter(name).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_kept_with_what_a_later_version_added() {
        let dir = std::env::temp_dir().join(format!("wusel-kept-{}", std::process::id()));
        _ = std::fs::remove_dir_all(&dir);
        let folders = Folders { maps: dir.join("library"), data: dir.join("data"), games: None };
        assert_eq!(Kept::read(&folders), Kept::default());
        let mut kept = Kept { off: ["su-s4".to_string()].into(), ..Kept::default() };
        let pack = dir.join("RttR_Campaigns");
        for f in ["NintendoDs", "ScriptedMaps"] {
            std::fs::create_dir_all(pack.join("master").join(f)).unwrap();
        }
        kept.watched.push(Watched { folder: pack.clone(), source: "rttr-campaigns".into(), what: MAPS.into(), ..Watched::default() });
        kept.other.insert("later".into(), 7.into());
        kept.write(&folders).unwrap();
        assert_eq!(Kept::read(&folders), kept);
        for f in ["s4/su-s4/x", "s4/su/x", "s3/su/x", "s4/own/x"] {
            std::fs::create_dir_all(folders.maps.join(f)).unwrap();
        }
        let (wanted, mut without) = map_places(&folders);
        without.sort();
        assert_eq!(wanted, [folders.maps.join("s3"), folders.maps.join("s4"), pack.clone()]);
        // (what is off for IV is not off for III)
        let mut right = [folders.maps.join("s4/su"), folders.maps.join("s4/su-s4"), pack.join("master/NintendoDs")];
        right.sort();
        assert_eq!(without, right);

        std::fs::write(folders.maps.join(FILE), b"{broken").unwrap();
        assert_eq!(Kept::read(&folders), Kept::default());
        assert!(folders.maps.join("sources.damaged").is_file());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
