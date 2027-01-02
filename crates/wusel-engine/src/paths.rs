//! Per-user directories. `user_dir` is the machine's (settings.cfg, caches;
//! `wusel_formats::home` says where); savegames, progress and options are the
//! player's (`Platform::save_dir`: the platform may keep one per account).

use std::path::{Path, PathBuf};

pub fn user_dir() -> PathBuf {
    wusel_formats::home::folder()
}

/// `--home <folder>`: everything of ours is kept there. The same as `WUSEL_HOME`, for whoever starts
/// two of us on one machine. Before anything asks for a folder, and before there is a second thread.
pub fn use_argument() {
    let Some(folder) = argument(std::env::args_os().skip(1)) else { return };
    let folder = std::path::absolute(&folder).unwrap_or(folder);
    // SAFETY: nothing else runs yet
    unsafe { std::env::set_var("WUSEL_HOME", folder) };
}

fn argument(all: impl Iterator<Item = std::ffi::OsString>) -> Option<PathBuf> {
    all.skip_while(|a| a != "--home").nth(1).filter(|f| !f.is_empty()).map(PathBuf::from)
}

/// A folder with what the player has set: settings, keys, presets. Tests have an empty one of their
/// own: they expect the usual settings and English, whatever whoever runs them plays with, and
/// change nothing of theirs.
pub fn set_in(folder: PathBuf) -> PathBuf {
    if cfg!(test) && std::env::var_os("WUSEL_HOME").is_none_or(|h| h.is_empty()) {
        return std::env::temp_dir().join(format!("wusel-engine-tests-{}", std::process::id()));
    }
    folder
}

/// What a settings file says; nothing if there is none. One wrong byte does not cost the rest.
pub fn text_of(path: &Path) -> String {
    std::fs::read(path).map_or(String::new(), |b| String::from_utf8_lossy(&b).into_owned())
}

/// A new file for a picture of the screen.
pub fn screenshot() -> PathBuf {
    new_file("screenshots", "png")
}

/// A new file for a film of a replay.
pub fn film() -> PathBuf {
    new_file("films", "mp4")
}

fn new_file(folder: &str, end: &str) -> PathBuf {
    let time = std::time::UNIX_EPOCH.elapsed().map_or(0, |t| t.as_secs());
    let dir = user_dir().join(folder);
    let name = |n: u32| dir.join(format!("{}.{end}", if n == 0 { time.to_string() } else { format!("{time}-{n}") }));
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

#[cfg(test)]
mod tests {
    /// A computer on which somebody plays in German gives the same as an empty one.
    #[test]
    fn tests_have_settings_of_their_own() {
        let theirs = super::user_dir();
        if std::env::var_os("WUSEL_HOME").is_none_or(|h| h.is_empty()) {
            assert_ne!(super::set_in(theirs.clone()), theirs);
            assert!(!crate::home::controls::file().starts_with(&theirs) && !crate::options::store().dir.starts_with(&theirs));
        }
    }

    #[test]
    fn the_argument() {
        let of = |line: &[&str]| super::argument(line.iter().map(|a| a.into())).map(|p| p.display().to_string());
        assert_eq!(of(&["--windowed", "--home", "D:/Größe 2", "map.s4m"]).as_deref(), Some("D:/Größe 2"));
        assert_eq!((of(&["--home"]), of(&["--home", ""]), of(&["map.s4m"])), (None, None, None));
    }
}
