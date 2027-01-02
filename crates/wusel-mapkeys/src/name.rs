// SPDX-License-Identifier: GPL-3.0-or-later

//! The names of maps that have no file: `RD_LSGN5SF0.s4world`.

use crate::key::{Mirror, NoKey};
use crate::{s3, s4};
use std::fmt;
use std::path::{Path, PathBuf};
use std::str::FromStr;
use std::sync::atomic::{AtomicBool, Ordering};

const PREFIX: &str = "RD_";
/// In the name of a map of Settlers IV whose rivers reach the sea: `RD_LSGN5SF0-sea.s4world`.
const SEA: &str = "-sea";
/// See [`rivers_reach_the_sea`].
static RIVERS: AtomicBool = AtomicBool::new(false);

/// Whether the rivers of new maps of Settlers IV reach the sea: from now on [`MapKey::path`] says so in the name, and
/// everybody who opens a map of this name gets the same one. In the original they end a little before it.
pub fn rivers_reach_the_sea(on: bool) {
    RIVERS.store(on, Ordering::Relaxed);
}

/// Whether the map of this name is one whose rivers do.
pub(crate) fn to_the_sea(path: &Path) -> bool {
    path.file_stem().and_then(|s| s.to_str()).is_some_and(|s| s.ends_with(SEA))
}

/// A key of one of the games. They differ in length.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MapKey {
    S3(s3::Key),
    S4(crate::Key),
}

pub(crate) fn key_in<K: FromStr>(path: &Path) -> Option<K> {
    let stem = path.file_stem()?.to_str()?;
    stem.strip_suffix(SEA).unwrap_or(stem).parse().ok()
}

impl MapKey {
    /// The key in the name of such a map, by the ending of the name.
    pub fn from_path(path: &Path) -> Option<MapKey> {
        let is = |ending: &str| path.extension().is_some_and(|e| e.eq_ignore_ascii_case(ending));
        if is(s3::ENDING) {
            key_in(path).map(MapKey::S3)
        } else if is(s4::ENDING) {
            key_in(path).map(MapKey::S4)
        } else {
            None
        }
    }

    /// `RD_LSGN5SF0.s4world`: a map nobody has to send or keep.
    pub fn path(&self) -> PathBuf {
        let (sea, ending) = match self {
            MapKey::S3(_) => ("", s3::ENDING),
            MapKey::S4(_) if RIVERS.load(Ordering::Relaxed) => (SEA, s4::ENDING),
            MapKey::S4(_) => ("", s4::ENDING),
        };
        format!("{}{sea}.{ending}", self.title()).into()
    }

    /// `RD_LSGN5SF0`: what Settlers IV calls such a map.
    pub fn title(&self) -> String {
        format!("{PREFIX}{self}")
    }

    pub fn size(&self) -> u16 {
        match self {
            MapKey::S3(k) => k.size,
            MapKey::S4(k) => k.size,
        }
    }

    pub fn players(&self) -> u8 {
        match self {
            MapKey::S3(k) => k.players,
            MapKey::S4(k) => k.players,
        }
    }

    pub fn seed(&self) -> u32 {
        match self {
            MapKey::S3(k) => k.seed,
            MapKey::S4(k) => k.seed,
        }
    }

    /// The team of each player, from 1, if there are so many teams; with fewer than two everybody
    /// has 0. The key says nothing of them. Settlers IV deals them out in turn. On a mirrored map
    /// in the manner of Settlers III those of the second half begin opposite those of the first:
    /// there neighbours in the list belong together.
    pub fn teams(&self, teams: u8) -> Vec<u8> {
        let all = self.players();
        let n = teams.min(all);
        let team = |p: u8| match self {
            _ if n < 2 => 0,
            MapKey::S3(_) => (u16::from(p) * u16::from(n) / u16::from(all)) as u8 + 1,
            MapKey::S4(_) => p % n + 1,
        };
        (0..all).map(team).collect()
    }
}

/// Two teams on a mirrored map of Settlers IV: everybody on one side against their images.
impl MapKey {
    pub fn sides(&self, teams: u8) -> Vec<u8> {
        let all = usize::from(self.players());
        let half = |p: usize| match self {
            MapKey::S4(k) if teams == 2 && k.mirror != Mirror::None => {
                // (first come those that were drawn, then their images, part by part)
                match k.mirror {
                    // (one of three parts lies between two others: in turn is as good)
                    Mirror::ThirdTurns => None,
                    // the parts go round the middle: one half of them against the other
                    _ if k.mirror.only_ours() => Some((p * 2 / all) as u8 + 1),
                    _ => {
                        let parts = usize::from(k.mirror.parts());
                        all.is_multiple_of(parts).then(|| (p * parts / all) as u8 % 2 + 1)
                    }
                }
            }
            _ => None,
        };
        let sides: Option<Vec<u8>> = (0..all).map(half).collect();
        sides.unwrap_or_else(|| self.teams(teams))
    }
}

impl From<s3::Key> for MapKey {
    fn from(key: s3::Key) -> MapKey {
        MapKey::S3(key)
    }
}

impl From<crate::Key> for MapKey {
    fn from(key: crate::Key) -> MapKey {
        MapKey::S4(key)
    }
}

impl fmt::Display for MapKey {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            MapKey::S3(k) => k.fmt(f),
            MapKey::S4(k) => k.fmt(f),
        }
    }
}

impl FromStr for MapKey {
    type Err = NoKey;

    fn from_str(s: &str) -> Result<MapKey, NoKey> {
        s.parse().map(MapKey::S4).or_else(|_| s.parse().map(MapKey::S3))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names() {
        let four = MapKey::S4("LSGN5SF0".parse().unwrap());
        assert_eq!(four.path().to_str(), Some("RD_LSGN5SF0.s4world"));
        assert_eq!(MapKey::from_path(&four.path()), Some(four));
        assert_eq!(MapKey::from_path("/maps/lsgn5sf0.S4World".as_ref()), Some(four));
        let three = MapKey::S3(s3::Key { seed: 77, ..s3::Key::default() });
        assert_eq!(MapKey::from_path(&three.path()), Some(three));
        rivers_reach_the_sea(true);
        assert_eq!((four.path().to_str(), three.path()), (Some("RD_LSGN5SF0-sea.s4world"), format!("RD_{three}.s3world").into()));
        assert_eq!((MapKey::from_path(&four.path()), to_the_sea(&four.path())), (Some(four), true));
        rivers_reach_the_sea(false);
        assert!(!to_the_sea(&four.path()));
        // (names without an ending are those of an older generator)
        for no in ["RD_LSGN5SF0", "RD_LSGN5SF0.map", "RD_LSGN5SF0.s3world", "RD_LSGN5SF9.s4world"] {
            assert_eq!(MapKey::from_path(no.as_ref()), None, "{no}");
        }
        assert_eq!((four.players(), four.teams(2), four.teams(1)), (6, vec![1, 2, 1, 2, 1, 2], vec![0; 6]));
        let mirrored = |mirror, players| MapKey::S4(crate::Key { mirror, players, ..crate::Key::default() });
        assert_eq!(mirrored(Mirror::Short, 8).sides(2), [1, 1, 1, 1, 2, 2, 2, 2]);
        assert_eq!(mirrored(Mirror::Both, 8).sides(2), [1, 1, 2, 2, 1, 1, 2, 2]);
        assert_eq!((mirrored(Mirror::Short, 7).sides(2), mirrored(Mirror::None, 4).sides(2)), (vec![1, 2, 1, 2, 1, 2, 1], vec![1, 2, 1, 2]));
        assert_eq!((mirrored(Mirror::Cross, 4).sides(2), mirrored(Mirror::SixthTurns, 6).sides(2)), (vec![1, 1, 2, 2], vec![1, 1, 1, 2, 2, 2]));
        assert_eq!((mirrored(Mirror::ThirdTurns, 6).sides(2), mirrored(Mirror::SixthTurns, 6).sides(3)), (vec![1, 2, 1, 2, 1, 2], vec![1, 2, 3, 1, 2, 3]));
        assert_eq!((three.players(), three.teams(2), three.teams(9)), (4, vec![1, 1, 2, 2], vec![1, 2, 3, 4]));
        for key in [three, four] {
            assert_eq!(key.to_string().parse(), Ok(key));
            assert_eq!(key.title().to_lowercase().parse(), Ok(key));
        }
    }
}
