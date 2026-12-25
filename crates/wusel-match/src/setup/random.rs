// SPDX-License-Identifier: GPL-3.0-or-later

//! Random maps by their names: there is no file of them.
//!
//! - `RD_LSGN5SF0.s4world`: Settlers IV's own, `RD_7001AB.s3world`: in the
//!   manner of Settlers III (`wusel-mapkeys`).
//! - `RD_LSGN5SF0`: an older generator of ours with the same settings
//!   (`wusel_game::randmap`). It stays for older lists and setups, for
//!   mirrored maps of more than 8 players, and where Settlers IV is not
//!   installed.
//!
//! (Here and not beside the rules of a game: these maps can become better or
//! more without new rules, since whoever arranges a match sends all of it.)

use std::path::{Path, PathBuf};
use wusel_formats::map::MapFile;
use wusel_formats_s3::map::MapFile as S3Map;
use wusel_game::randmap::{self, Params};
use wusel_mapkeys::{Key, MapKey, s3, s4};

/// What a new map of Settlers IV with these settings is opened as: the
/// original's own if the original can make it, else ours.
pub fn path_of(p: &Params) -> PathBuf {
    let name = randmap::name_of(p);
    match name.parse::<Key>() {
        Ok(key) => MapKey::S4(key).path(),
        Err(_) => name.into(),
    }
}

/// Whether a path stands for a random map, so that no file has to be there.
pub fn is_name(path: &Path) -> bool {
    MapKey::from_path(path).is_some() || randmap::key_of_name(&path.to_string_lossy()).and_then(Params::from_key).is_some()
}

/// A map of Settlers IV: made if it has such a name, else read.
pub fn settlers_iv(path: &Path) -> wusel_formats::Result<MapFile> {
    s4::open(path).unwrap_or_else(|| randmap::open_map(path))
}

/// A map of Settlers III: made if it has such a name, else read.
pub fn settlers_iii(path: &Path) -> wusel_formats_s3::Result<S3Map> {
    s3::open(path).unwrap_or_else(|| S3Map::open(path))
}
