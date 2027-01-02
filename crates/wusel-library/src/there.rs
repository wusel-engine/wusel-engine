// SPDX-License-Identifier: GPL-3.0-or-later

//! Which maps are on this computer, whatever their files are called: a map is
//! known by its hash. Reading them all takes a while, so what has been read is
//! remembered until a file changes.

use crate::facts::{hex, sha256_of};
use crate::index::MAX_MAP;
use crate::store::{Folders, LIST};
use crate::update::replace;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

/// Files by their SHA-256.
pub(crate) type There = HashMap<String, PathBuf>;

/// A file as it was when it was read.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
struct Read {
    bytes: u64,
    /// Nanoseconds since 1970.
    changed: u64,
    sha256: String,
}

type Remembered = HashMap<PathBuf, Read>;

fn read_all(remembered: &Path) -> Remembered {
    std::fs::read(remembered).ok().and_then(|t| serde_json::from_slice(&t).ok()).unwrap_or_default()
}

fn write_all(remembered: &Path, all: &Remembered) {
    if let Err(e) = replace(remembered, &serde_json::to_vec(all).unwrap_or_default()) {
        log::warn!("{}: {e}", remembered.display());
    }
}

/// As it was read before, if it is still the same file.
fn read(path: &Path, before: &Remembered) -> Option<Read> {
    let (bytes, changed) = state_of(path)?;
    let same = before.get(path).filter(|r| (r.bytes, r.changed) == (bytes, changed)).cloned();
    same.or_else(|| Some(Read { bytes, changed, sha256: sha256_of(path).ok()? }))
}

/// `remembered`: our file with what was read before.
pub(crate) fn look(maps: &[PathBuf], remembered: &Path) -> There {
    let before = read_all(remembered);
    let mut now = HashMap::with_capacity(maps.len());
    let mut there = There::with_capacity(maps.len());
    for path in maps {
        let Some(read) = read(path, &before) else { continue };
        // the first of several copies, as they stand in the list of maps
        there.entry(read.sha256.clone()).or_insert_with(|| path.clone());
        now.insert(path.clone(), read);
    }
    if now != before {
        write_all(remembered, &now);
    }
    there
}

/// A number for a map as it is: two people who have the same number have the
/// same map, whatever they call it. A map can be a file, a folder (Widelands)
/// or only a name that says all (the worlds of Settlers I, the lessons of II, random maps of IV).
/// 0: cannot be read.
pub fn fingerprint(path: &Path) -> u64 {
    let of = |hash: &str| u64::from_str_radix(hash.get(..16).unwrap_or_default(), 16).unwrap_or(0);
    if path.is_dir() {
        return folder_hash(path).map_or(0, |h| of(&h));
    }
    if path.is_file() {
        return sha256_of(path).map_or(0, |h| of(&h));
    }
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    if [".s1world", ".s2lesson"].iter().any(|e| name.ends_with(e)) || name.starts_with("RD_") { of(&hex(&Sha256::digest(name.as_bytes()))) } else { 0 }
}

/// Of the names and hashes of all files in it.
fn folder_hash(folder: &Path) -> std::io::Result<String> {
    let (mut files, mut open) = (Vec::new(), vec![(folder.to_path_buf(), String::new())]);
    while let Some((at, before)) = open.pop() {
        for e in std::fs::read_dir(at)? {
            let e = e?;
            let name = format!("{before}/{}", e.file_name().to_string_lossy());
            if e.file_type()?.is_dir() { open.push((e.path(), name)) } else { files.push((name, e.path())) }
        }
        if files.len() + open.len() > MOST_FILES {
            return Err(std::io::Error::other("no map"));
        }
    }
    files.sort();
    let mut hash = Sha256::new();
    for (name, path) in files {
        hash.update(format!("{name} {}\n", sha256_of(&path)?));
    }
    Ok(hex(&hash.finalize()))
}

/// A map of Widelands has a few dozen.
const MOST_FILES: usize = 2000;

impl Folders {
    /// Where [`look`] keeps what it has read.
    pub(crate) fn remembered(&self) -> PathBuf {
        self.maps.join(LIST).join("files.json")
    }

    /// The first of these maps with that [`fingerprint`]. Reads those it does
    /// not know yet: not for the thread that draws.
    pub fn find_map(&self, maps: &[PathBuf], wanted: u64) -> Option<PathBuf> {
        let mut known = read_all(&self.remembered());
        let mut new = false;
        let found = maps.iter().find(|path| {
            let Some(read) = read(path, &known) else { return wanted == fingerprint(path) };
            let same = u64::from_str_radix(read.sha256.get(..16).unwrap_or_default(), 16) == Ok(wanted);
            if known.get(*path) != Some(&read) {
                known.insert(path.to_path_buf(), read);
                new = true;
            }
            same
        });
        if new {
            write_all(&self.remembered(), &known);
        }
        found.filter(|_| wanted != 0).cloned()
    }
}

/// Size and date of a file that can be a map.
fn state_of(path: &Path) -> Option<(u64, u64)> {
    let m = path.metadata().ok().filter(|m| m.is_file() && m.len() <= MAX_MAP)?;
    let changed = m.modified().ok()?.duration_since(UNIX_EPOCH).ok()?;
    Some((m.len(), changed.as_nanos() as u64))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_by_what_is_in_them() {
        let folder = std::env::temp_dir().join(format!("wusel-there-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let at = |name: &str| folder.join(name);
        std::fs::write(at("one.map"), "one").unwrap();
        std::fs::write(at("also one.map"), "one").unwrap();
        std::fs::write(at("two.map"), "two").unwrap();
        let maps = ["one.map", "also one.map", "two.map", "gone.map", "."].map(at);
        let remembered = at("list/files.json");
        let there = look(&maps, &remembered);
        assert_eq!(there.len(), 2);
        assert!(there.values().any(|p| *p == at("one.map")) && there.values().any(|p| *p == at("two.map")));

        // what is remembered counts as long as the file is the same
        let text = std::fs::read_to_string(&remembered).unwrap();
        let sha = sha256_of(&at("two.map")).unwrap();
        std::fs::write(&remembered, text.replace(&sha, "marked")).unwrap();
        assert_eq!(look(&maps, &remembered).get("marked"), Some(&at("two.map")));
        std::fs::write(at("two.map"), "another two").unwrap();
        let there = look(&maps, &remembered);
        assert!(there.len() == 2 && !there.contains_key("marked") && !there.contains_key(&sha));
        _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn two_maps_of_the_same_name() {
        let root = std::env::temp_dir().join(format!("wusel-same-{}", std::process::id()));
        let at = |name: &str| root.join(name);
        for folder in ["mine/Isle.wmf/binary", "theirs/Isle.wmf/binary", "copy/Other.wmf/binary"] {
            std::fs::create_dir_all(at(folder)).unwrap();
        }
        std::fs::write(at("mine/Isle.map"), "mine").unwrap();
        std::fs::write(at("theirs/Isle.map"), "theirs").unwrap();
        std::fs::write(at("copy/Other.map"), "theirs").unwrap();
        for (map, text) in [("mine/Isle", "mine"), ("theirs/Isle", "theirs"), ("copy/Other", "theirs")] {
            std::fs::write(at(&format!("{map}.wmf/binary/terrain")), text).unwrap();
            std::fs::write(at(&format!("{map}.wmf/elemental")), "the same").unwrap();
        }
        let folders = Folders { maps: at("library"), data: at("data"), games: None };
        for ending in ["map", "wmf"] {
            let of = |name: &str| at(name).with_extension(ending);
            let wanted = fingerprint(&of("theirs/Isle"));
            assert_ne!(wanted, fingerprint(&of("mine/Isle")));
            assert_eq!(wanted, fingerprint(&of("copy/Other")));
            for _ in 0..2 {
                let found = folders.find_map(&[of("mine/Isle"), at("gone.map"), of("copy/Other")], wanted);
                assert_eq!(found, Some(of("copy/Other")), "not the one that is only called the same");
            }
            assert_eq!(folders.find_map(&[of("mine/Isle")], wanted), None);
        }
        assert_eq!((fingerprint(&at("gone.map")), folders.find_map(&[at("gone.map")], 0)), (0, None));
        let world = |name: &str| fingerprint(Path::new(name));
        assert!(world("123-3.s1world") != 0 && world("123-3.s1world") != world("124-3.s1world"));
        assert!(world("lesson-1.s2lesson") != 0 && world("lesson-1.s2lesson") != world("lesson-2.s2lesson"));
        _ = std::fs::remove_dir_all(&root);
    }
}
