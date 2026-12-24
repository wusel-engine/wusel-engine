// SPDX-License-Identifier: GPL-3.0-or-later

//! Names that stand for a map, and the map as a file of Settlers IV.

use crate::key::Key;
use crate::s4::{Map, Sizes, generate, ground};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use wusel_formats::map::{MapFile, kind, write_map};
use wusel_formats::{Error, Result};

/// Ending of the names.
pub const ENDING: &str = "s4world";
const PREFIX: &str = "RD_";
/// Pixels in a row of the picture in the file.
const PICTURE: usize = 256;
/// A map is opened several times until a match runs: for the list, for its
/// picture, for the match.
const KEPT: usize = 2;

impl Key {
    /// `RD_LSGN5SF0.s4world`: a map nobody has to send or keep.
    pub fn path(&self) -> PathBuf {
        format!("{PREFIX}{self}.{ENDING}").into()
    }

    /// `RD_LSGN5SF0`: what the original calls the map.
    pub fn title(&self) -> String {
        format!("{PREFIX}{self}")
    }

    /// The key in the name of such a map.
    pub fn from_path(path: &Path) -> Option<Key> {
        if !path.extension()?.eq_ignore_ascii_case(ENDING) {
            return None;
        }
        path.file_stem()?.to_str()?.parse().ok()
    }
}

/// Makes the map that a name stands for; `None` if it is the name of a file.
/// Settlers IV has to be installed.
pub fn open(path: &Path) -> Option<Result<MapFile>> {
    let is_one = path.extension().is_some_and(|e| e.eq_ignore_ascii_case(ENDING));
    is_one.then(|| {
        let key = Key::from_path(path).ok_or_else(|| Error::Invalid(format!("{}: {}", path.display(), crate::NoKey)))?;
        MapFile::parse(bytes(&key)?)
    })
}

fn bytes(key: &Key) -> Result<Vec<u8>> {
    type Kept = Vec<(Key, Sizes, Arc<Vec<u8>>)>;
    static MADE: Mutex<Kept> = Mutex::new(Vec::new());
    let game = wusel_formats::install::find().ok_or_else(|| Error::Invalid("Settlers IV is not installed".into()))?;
    let sizes = Sizes::read(&game)?;
    let made = || MADE.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some((.., b)) = made().iter().find(|m| m.0 == *key && m.1 == sizes) {
        return Ok(b.to_vec());
    }
    let new = Arc::new(generate(key, &sizes).file());
    let mut all = made();
    all.insert(0, (*key, sizes, new.clone()));
    all.truncate(KEPT);
    drop(all);
    Ok(new.to_vec())
}

impl Map {
    /// The map as a file of Settlers IV.
    pub fn file(&self) -> Vec<u8> {
        let players = self.starts.len();
        let number = |n: i32| (n as u32).to_le_bytes();
        let mut general = Vec::with_capacity(24);
        // a match for several players with a usual number of goods
        for n in [0, players as i32, 2] {
            general.extend(number(n));
        }
        general.extend((self.size as u16).to_le_bytes());
        general.resize(20, 0);
        // settling alone and trading are possible, too
        general.extend(0x13u32.to_le_bytes());

        let mut places = Vec::with_capacity(players * 45);
        // everybody chooses a tribe and a team
        let mut teams = vec![0; 33];
        for (p, (x, y)) in self.starts.iter().enumerate() {
            for n in [255, *x, *y] {
                places.extend(number(n));
            }
            places.resize((p + 1) * 45, 0);
            teams.extend([p as u8, 0]);
        }
        let points = 0..self.ground.len();
        let objects = points.clone().flat_map(|i| [self.object[i], 0, self.flags[i], self.resource[i]]).collect();
        let land = points.flat_map(|i| [self.height[i], self.ground[i], self.light[i], 0x40]).collect();
        let picture = self.picture().into_iter().flat_map(u16::to_le_bytes).collect();
        write_map(
            31,
            &[
                (kind::GENERAL, 0, 0, general),
                (kind::PLAYERS, 0, players as i32, places),
                (kind::TEAMS, 0, players as i32, teams),
                (kind::PREVIEW, 0, PICTURE as i32, picture),
                (kind::OBJECTS, 0, self.size, objects),
                (kind::LANDSCAPE, 0, self.size, land),
            ],
        )
    }

    /// Five binary digits for red, green and blue, of which such pictures use
    /// four.
    fn picture(&self) -> Vec<u16> {
        let side = self.size as usize;
        let pixel = |(px, py): (usize, usize)| {
            let i = py * side / PICTURE * side + px * side / PICTURE;
            let g = i32::from(self.ground[i]);
            let (red, green, blue) = match self.ground[i] {
                0..=ground::SEA => (4, 16 - g, 20 - g),
                ground::BEACH => (26, 24, 14),
                ground::RIVER..=ground::MOUTH => (4, 16, 20),
                16..=31 => (8, 18, 4),
                ground::DESERT..=79 => (26, 22, 10),
                ground::ROCK..=ground::NEAR_SNOW => (15, 14, 12),
                _ => (28, 28, 30),
            };
            let lit = |c: i32| ((c + i32::from(self.light[i]) - 8) / 2).clamp(0, 15) as u16;
            lit(red) << 10 | lit(green) << 5 | lit(blue)
        };
        (0..PICTURE * PICTURE).map(|n| pixel((n % PICTURE, n / PICTURE))).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names() {
        let key: Key = "LSGN5SF0".parse().unwrap();
        assert_eq!(key.path().to_str(), Some("RD_LSGN5SF0.s4world"));
        assert_eq!(Key::from_path(&key.path()), Some(key));
        assert_eq!(Key::from_path("/maps/lsgn5sf0.S4World".as_ref()), Some(key));
        // (names without an ending are those of an older generator)
        assert_eq!(Key::from_path("RD_LSGN5SF0".as_ref()), None);
        assert!(open("RD_LSGN5SF0.map".as_ref()).is_none());
        assert!(open("RD_LSGN5SF9.s4world".as_ref()).is_some_and(|m| m.is_err()));
    }

    #[test]
    fn a_file_that_can_be_read() {
        let key = Key { size: 256, players: 3, ..Key::default() };
        let map = generate(&key, &Sizes::all(1, 1));
        let file = MapFile::parse(map.file()).unwrap();
        assert!(file.checksum_ok && file.chunks.iter().all(|c| file.chunk_checksum_ok(c)));
        let general = file.general().unwrap();
        assert_eq!((general.size, general.player_count), (256, 3));
        let starts: Vec<(i32, i32)> = file.players().unwrap().iter().map(|p| (p.start.0 as i32, p.start.1 as i32)).collect();
        assert_eq!(starts, map.starts);
        let land = file.landscape().unwrap();
        for i in (0..256 * 256).step_by(77) {
            let t = land.tile(i as u32 % 256, i as u32 / 256);
            assert_eq!((t.height, t.terrain), (map.height[i], map.ground[i]));
        }
    }
}
