// SPDX-License-Identifier: GPL-3.0-or-later

//! Whether the newest patch of The Settlers IV is in its folder: one line beside the folder, and nothing more.
//! Everything can be played with an older one, too.
//!
//! The Gold Edition and the discs say it in their program. That of the History Edition says the same number whatever
//! was brought up to date since, so its data tell: the last update changed how far the healers of the Trojans see.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::SystemTime;
use wusel_formats::install;
use wusel_match::copies::{self, Edition};

type Version = [u16; 3];

/// The last patch of the Gold Edition.
const LAST: Version = [2, 50, 1516];
/// How far a healer sees since the last update of the History Edition, in cells.
const HEALERS: u32 = 5;

/// What was found, as long as the file is the same.
static FOUND: Mutex<Option<HashMap<PathBuf, (Option<SystemTime>, String)>>> = Mutex::new(None);

/// The line; empty if nothing tells.
pub fn line(folder: &Path, edition: Edition) -> String {
    let history = edition == Edition::History;
    let file = if history { copies::at(folder, "GameData/buildingInfo.xml") } else { install::exe_path(folder) };
    let Some(file) = file else { return String::new() };
    let date = file.metadata().and_then(|m| m.modified()).ok();
    let mut all = FOUND.lock().unwrap_or_else(PoisonError::into_inner);
    let all = all.get_or_insert_default();
    if let Some((_, line)) = all.get(&file).filter(|f| f.0 == date) {
        return line.clone();
    }
    let data = std::fs::read(&file).unwrap_or_default();
    let line = if history { updated(&String::from_utf8_lossy(&data)).map(said) } else { version(&data).map(named) };
    let line = line.unwrap_or_default();
    all.insert(file, (date, line.clone()));
    line
}

fn said(updated: bool) -> String {
    if updated { tr!("game-updated") } else { tr!("game-not-updated") }
}

fn named(v: Version) -> String {
    let words = |v: Version| v.map(|n| n.to_string()).join(".");
    if v >= LAST { tr!("game-patched", version = &words(v)) } else { tr!("game-not-patched", version = &words(v), last = &words(LAST)) }
}

/// The version that a Windows program carries in its resources.
fn version(exe: &[u8]) -> Option<Version> {
    // (the mark of that block, and the version of its form)
    const MARK: [u8; 8] = [0xbd, 0x04, 0xef, 0xfe, 0, 0, 1, 0];
    let at = exe.windows(MARK.len()).rposition(|w| w == MARK)? + MARK.len();
    let n = |i: usize| Some(u16::from_le_bytes(exe.get(at + i..at + i + 2)?.try_into().ok()?));
    Some([n(2)?, n(0)?, n(6)?])
}

/// Whether these buildings are those of the last update. `None`: there is no healer among them.
fn updated(buildings: &str) -> Option<bool> {
    let healers = buildings.split("<inhabitant>SETTLER_HEALER</inhabitant>").skip(1);
    let sees = |b: &str| b.split_once("<explorerRadius>")?.1.split_once('<')?.0.trim().parse::<u32>().ok();
    let all: Vec<u32> = healers.filter_map(sees).collect();
    (!all.is_empty()).then(|| all.iter().all(|n| *n <= HEALERS))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn programs_say_their_version() {
        let exe = |v: Version| {
            let mut b = vec![7; 100];
            b.extend([0xbd, 0x04, 0xef, 0xfe, 0, 0, 1, 0]);
            b.extend([v[1], v[0], 0, v[2]].iter().flat_map(|n| n.to_le_bytes()));
            b.extend([0; 20]);
            b
        };
        assert_eq!(version(&exe(LAST)), Some(LAST));
        assert_eq!(version(&exe([2, 47, 1300])), Some([2, 47, 1300]));
        assert!(version(&[0; 50]).is_none() && version(&exe(LAST)[..110]).is_none() && version(&[]).is_none());
        // (an older one is told, and which is the last)
        assert!(named([2, 47, 1300]).contains("2.47.1300") && named([2, 47, 1300]).contains("2.50.1516"));
        assert_ne!(named(LAST), named([2, 50, 1515]));
    }

    #[test]
    fn healers_tell_the_last_update() {
        let healer = |n: u32| format!("<inhabitant>SETTLER_HEALER</inhabitant>\n<influenceRadius>0</influenceRadius>\n<explorerRadius>{n}</explorerRadius>\n");
        let other = "<inhabitant>SETTLER_MINER</inhabitant><explorerRadius>15</explorerRadius>";
        assert_eq!(updated(&format!("{}{}{}", healer(5), healer(5), other.replace("explorer", "other"))), Some(true));
        assert_eq!(updated(&format!("{other}{}{}", healer(5), healer(15))), Some(false));
        assert_eq!(updated(other), None);
    }

    /// Whichever edition is installed here tells something (with the installed game only).
    #[test]
    fn the_installed_game_tells() {
        let Some(dir) = install::find() else { return };
        let edition = copies::look(wusel_match::GameId::S4, dir.clone()).edition;
        assert!(edition == Edition::Other || !line(&dir, edition).is_empty());
    }
}
