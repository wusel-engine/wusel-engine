//! Per-user directories. `user_dir` is the machine's (settings.cfg, caches;
//! `WUSEL_HOME` overrides it); savegames, progress and options are the
//! player's (`Platform::save_dir`: the platform may keep one per account).

use std::path::PathBuf;

pub fn user_dir() -> PathBuf {
    if let Some(h) = std::env::var_os("WUSEL_HOME").filter(|v| !v.is_empty()) {
        return PathBuf::from(h);
    }
    if cfg!(windows) {
        if let Some(a) = std::env::var_os("APPDATA") {
            return PathBuf::from(a).join("wusel-engine");
        }
    }
    if let Some(x) = std::env::var_os("XDG_DATA_HOME").filter(|v| !v.is_empty()) {
        return PathBuf::from(x).join("wusel-engine");
    }
    std::env::var_os("HOME")
        .map(|h| PathBuf::from(h).join(".local/share/wusel-engine"))
        .unwrap_or_else(|| PathBuf::from("wusel-engine-data"))
}

/// The current account's savegames.
pub fn saves_dir() -> PathBuf {
    crate::platform::get().save_dir().join("saves")
}
