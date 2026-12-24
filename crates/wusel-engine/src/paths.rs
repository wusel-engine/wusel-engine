//! Per-user directories. `user_dir` is the machine's (settings.cfg, caches;
//! `WUSEL_HOME` overrides it); savegames, progress and options are the
//! player's (`Platform::save_dir`: the platform may keep one per account).

use std::path::{Path, PathBuf};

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

/// What a settings file says; nothing if there is none. One wrong byte does not cost the rest.
pub fn text_of(path: &Path) -> String {
    std::fs::read(path).map_or(String::new(), |b| String::from_utf8_lossy(&b).into_owned())
}

/// Writes a small file so that a crash or a full disk in the middle leaves the old one.
pub fn replace(path: &Path, text: &str) -> std::io::Result<()> {
    let new = path.with_extension("new");
    std::fs::write(&new, text)?;
    std::fs::rename(&new, path)
}

/// A new file for a picture of the screen.
pub fn screenshot() -> PathBuf {
    let time = std::time::UNIX_EPOCH.elapsed().map_or(0, |t| t.as_secs());
    let dir = user_dir().join("screenshots");
    let name = |n: u32| dir.join(format!("{}.png", if n == 0 { time.to_string() } else { format!("{time}-{n}") }));
    (0..).map(name).find(|p| !p.exists()).unwrap_or_else(|| name(0))
}

/// On a phone: what another app gave us, until it is taken in.
pub fn handed_dir() -> PathBuf {
    user_dir().join("handed")
}

/// The current account's savegames.
pub fn saves_dir() -> PathBuf {
    crate::platform::get().save_dir().join("saves")
}
