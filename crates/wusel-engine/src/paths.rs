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

/// What a settings file says; nothing if there is none. One wrong byte does not cost the rest.
pub fn text_of(path: &Path) -> String {
    std::fs::read(path).map_or(String::new(), |b| String::from_utf8_lossy(&b).into_owned())
}

/// Writes a small file so that a crash or a full disk in the middle leaves the old one.
pub fn replace(path: &Path, text: &str) -> std::io::Result<()> {
    wusel_formats::home::replace(path, text.as_bytes())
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

#[cfg(test)]
mod tests {
    #[test]
    fn the_argument() {
        let of = |line: &[&str]| super::argument(line.iter().map(|a| a.into())).map(|p| p.display().to_string());
        assert_eq!(of(&["--windowed", "--home", "D:/Größe 2", "map.s4m"]).as_deref(), Some("D:/Größe 2"));
        assert_eq!((of(&["--home"]), of(&["--home", ""]), of(&["map.s4m"])), (None, None, None));
    }
}
