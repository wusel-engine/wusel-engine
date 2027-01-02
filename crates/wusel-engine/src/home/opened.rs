// SPDX-License-Identifier: GPL-3.0-or-later

//! A file of ours that somebody opens in the system, by a double click for example: a savegame goes
//! on, a replay is shown, and a map is chosen for the next match. If this program runs already and
//! is in its menu, that one takes the file.

use super::{Act, Home};
use crate::{paths, releases, replay, savegame, settings};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use wusel_library::{Added, Got};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ours {
    Save,
    Replay,
    Map,
}

/// What a file is, by its name or by how it begins. `None`: none of ours.
pub fn what(file: &Path) -> Option<Ours> {
    let ends = |all: &[&str]| file.extension().is_some_and(|e| all.iter().any(|a| e.eq_ignore_ascii_case(a)));
    if savegame::is_named(file) {
        Some(Ours::Save)
    } else if ends(&[replay::EXTENSION, replay::EARLIER]) || replay::is_one(file) {
        Some(Ours::Replay)
    } else if ends(&[wusel_map::file::EXTENSION]) {
        Some(Ours::Map)
    } else {
        savegame::kind_of(file).map(|_| Ours::Save)
    }
}

/// So long the program that runs already has time to take a file. (While a match runs it does not.)
const PATIENCE: Duration = Duration::from_millis(1500);
/// It looks for one so often, in seconds.
const EVERY: f64 = 0.4;
/// Whoever wrote an older one has long opened it itself.
const OLD: Duration = Duration::from_secs(5);

fn folder() -> PathBuf {
    paths::handed_dir().join("opening")
}

/// Whether the program that runs already has taken this file; then this one is not needed.
pub fn pass_on(file: &Path) -> bool {
    wusel_formats::home::instance() > 1 && pass(&folder(), file, PATIENCE)
}

fn pass(folder: &Path, file: &Path, patience: Duration) -> bool {
    let Some(text) = file.to_str() else { return false };
    let note = folder.join(format!("{}.txt", std::process::id()));
    if let Err(e) = wusel_files::replace(&note, text.as_bytes()) {
        log::warn!("{}: {e}", note.display());
        return false;
    }
    let end = Instant::now() + patience;
    while Instant::now() < end {
        if !note.exists() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    // (taken at the last moment)
    std::fs::remove_file(&note).is_err() && !note.exists()
}

/// A file that another start of this program would like to see here.
fn take(folder: &Path) -> Option<PathBuf> {
    let notes = std::fs::read_dir(folder).ok()?.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "txt"));
    notes.into_iter().find_map(|note| {
        let old = note.metadata().and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().is_ok_and(|t| t > OLD));
        let text = std::fs::read_to_string(&note).ok()?;
        // (whoever removes it has it)
        std::fs::remove_file(&note).ok().filter(|()| !old).map(|()| text.into())
    })
}

#[derive(Default)]
pub(super) struct Opened {
    /// Not until there is a menu in which nothing else goes on.
    file: Option<PathBuf>,
    /// A map on its way into the library.
    map: Option<PathBuf>,
    /// When to look for one from another start, by the menu's clock.
    look: f64,
}

impl Home {
    /// A savegame, a replay or a map: as soon as the menu is ready for it.
    pub fn open_file(&mut self, file: PathBuf) {
        self.to_open.file = Some(file);
    }

    /// Every frame.
    pub(super) fn look_opened(&mut self) {
        let busy = ["loading", "welcome", "setup", "update"].contains(&self.menu.page());
        if busy || self.below.is_some() || self.in_room() || !settings::first_launch_done() {
            return;
        }
        if self.clock >= self.to_open.look {
            self.to_open.look = self.clock + EVERY;
            if let Some(file) = take(&folder()) {
                self.to_open.file = Some(file);
                self.acts.push(Act::Front);
            }
        }
        let Some(file) = self.to_open.file.take() else { return };
        log::info!("opened: {}", file.display());
        match what(&file) {
            Some(Ours::Save) => self.load(&file.display().to_string()),
            Some(Ours::Replay) => self.show_replay(file),
            _ => self.open_map(file),
        }
    }

    fn show_replay(&mut self, file: PathBuf) {
        match replay::open(&file) {
            Ok(r) if r.header.is_ours() => self.acts.push(Act::Watch(file)),
            Ok(r) => {
                let errand = wusel_menu::Errand::Replay(file.display().to_string());
                self.menu.other_release(&mut self.ui, &releases::needs(&r.header.version, true), errand);
            }
            Err(e) => self.error(&format!("{e:#}")),
        }
    }

    /// The library takes it in like every other map; then somebody can play on it.
    fn open_map(&mut self, file: PathBuf) {
        if self.menu.world.maps.iter().any(|m| m.path() == Some(&file)) {
            return self.play_map(file);
        }
        self.to_open.map = Some(file.clone());
        self.hand_over(vec![file], None, false);
    }

    /// The map that was opened is here now: on to the match on it.
    pub(super) fn is_opened(&mut self, all: &[Added]) -> bool {
        let Some(file) = self.to_open.map.take_if(|m| all.iter().any(|a| a.path == *m)) else { return false };
        let [Added { result: Ok(Got { maps: 1, ids, .. }), .. }] = all else { return false };
        // (the player's own folder has it already)
        let known = |s: &Self| ids.first().and_then(|id| s.shelf.map(id));
        let Some(to) = known(self) else {
            log::warn!("{}: taken, and not found", file.display());
            return false;
        };
        self.shelf_changed();
        self.play_map(to);
        true
    }

    fn play_map(&mut self, file: PathBuf) {
        let title = file.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        self.menu.play_on(&mut self.ui, None, file, &title);
    }

    /// Another app gives us a copy, which nobody keeps: a savegame and a replay get their place in our
    /// folders and are opened there. Everything else comes back.
    #[cfg_attr(not(target_os = "android"), allow(dead_code))]
    pub(super) fn keep_ours(&mut self, copy: PathBuf) -> Option<PathBuf> {
        let to = match what(&copy) {
            Some(Ours::Save) => paths::saves_dir(),
            Some(Ours::Replay) => paths::user_dir().join("replays"),
            _ => return Some(copy),
        };
        let kept = keep(&copy, &to);
        if let Err(e) = &kept {
            log::warn!("{}: {e}", to.display());
        }
        self.open_file(kept.unwrap_or(copy));
        None
    }
}

/// Moves a file into this folder; nothing there is written over.
fn keep(copy: &Path, to: &Path) -> std::io::Result<PathBuf> {
    std::fs::create_dir_all(to)?;
    let (name, end) = (copy.file_stem().unwrap_or_default().to_string_lossy(), copy.extension().unwrap_or_default().to_string_lossy());
    let names = std::iter::once(format!("{name}.{end}")).chain((2..).map(|n| format!("{name} {n}.{end}")));
    let new = names.map(|n| to.join(n)).find(|p| !p.exists()).unwrap_or_else(|| to.join("opened"));
    std::fs::rename(copy, &new).or_else(|_| std::fs::copy(copy, &new).and_then(|_| std::fs::remove_file(copy)))?;
    Ok(new)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let f = std::env::temp_dir().join(format!("wusel-opened-{name}-{}", std::process::id()));
        _ = std::fs::remove_dir_all(&f);
        std::fs::create_dir_all(&f).unwrap();
        f
    }

    #[test]
    fn our_files_are_known() {
        let of = |name: &str| what(Path::new(name));
        assert_eq!((of("Abend.wuselsave"), of("alt.s4save"), of("Runde.WUSELSAVE")), (Some(Ours::Save), Some(Ours::Save), Some(Ours::Save)));
        assert_eq!((of("a.wuselreplay"), of("17-x.replay"), of("Tal.wuselmap")), (Some(Ours::Replay), Some(Ours::Replay), Some(Ours::Map)));
        // the maps of the games start a match at once, as ever
        assert_eq!((of("Map/Campaign/roman01.map"), of("a.swd"), of("notes.txt"), of("wuselsave")), (None, None, None, None));
    }

    #[test]
    fn whoever_runs_already_takes_the_file() {
        let f = folder("pass");
        let file = f.join("Größe 2.wuselsave");
        // nobody there: it is opened here, and nothing is left for later
        assert!(!pass(&f, &file, Duration::from_millis(60)));
        assert_eq!(take(&f), None);
        std::thread::scope(|s| {
            let other = s.spawn(|| pass(&f, &file, Duration::from_secs(20)));
            let took = std::iter::repeat_with(|| take(&f)).find_map(|t| {
                std::thread::sleep(Duration::from_millis(5));
                t
            });
            assert_eq!(took.as_ref(), Some(&file));
            assert!(other.join().unwrap());
        });
        assert_eq!(take(&f), None);
        std::fs::remove_dir_all(f).unwrap();
    }

    #[test]
    fn a_copy_finds_its_place() {
        let f = folder("keep");
        let to = f.join("saves");
        let given = |text: &str| {
            std::fs::write(f.join("Abend.wuselsave"), text).unwrap();
            keep(&f.join("Abend.wuselsave"), &to).unwrap()
        };
        assert_eq!((given("1"), given("2")), (to.join("Abend.wuselsave"), to.join("Abend 2.wuselsave")));
        assert_eq!(std::fs::read_to_string(to.join("Abend.wuselsave")).unwrap(), "1");
        assert!(!f.join("Abend.wuselsave").exists());
        std::fs::remove_dir_all(f).unwrap();
    }
}
