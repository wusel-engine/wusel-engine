// SPDX-License-Identifier: GPL-3.0-or-later

//! "Keep everything beside the program", at the end of the general options: copies what is the
//! player's into the folder `portable` beside the program, compares it and starts again, now from
//! there (`wusel_formats::home`). What was there before stays where it is until the next start has
//! asked whether it may go ([`old_place`]).

use super::Home;
use crate::{paths, platform, updater};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::time::SystemTime;
use wusel_files::carry;
use wusel_formats::home;
use wusel_menu::world::Keeping;

/// What is made again by itself, or belongs to the program where it is. Our copies of the games are
/// found where they are, too: gigabytes for nothing.
pub(crate) const LEFT_OUT: [&str; 9] = ["cache", "lib-cache", "handed", "releases", "running", "updates", "portable", "games", MOVED];

/// In the new place, until somebody has been asked about the old one: which one it was.
const MOVED: &str = "moved-from.txt";

/// At start: folders that lie beside the program are written down so that they move with it.
pub fn move_along() {
    crate::settings::move_along();
    wusel_library::kept::Kept::move_along(&super::gather::library_folders());
}

/// The work that is being done.
pub(super) struct Moving {
    /// Bytes: done, all.
    done: Arc<(AtomicU64, AtomicU64)>,
    end: Receiver<std::io::Result<()>>,
}

/// How it is now, and why it cannot be otherwise.
pub(super) fn keeping(over_match: bool) -> Keeping {
    let shown = |p: PathBuf| p.display().to_string();
    let beside = home::program_folder().map(|p| p.join(home::PORTABLE));
    let mut k = Keeping { here: shown(paths::user_dir()), beside: beside.map(shown).unwrap_or_default(), ..Keeping::default() };
    k.is_beside = home::is_portable();
    k.asks_desktop = !over_match && crate::setup::asks_desktop().is_some();
    if !k.is_beside {
        k.off = why_not(over_match);
        k.can_install = !over_match && crate::setup::can_install();
    } else if !over_match {
        k.old = old_place().map(|o| (shown(o.folder.clone()), crate::whereabouts::size(&o.folder)));
    }
    k
}

/// The place from which everything was copied beside the program.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Old {
    folder: PathBuf,
    /// When the copying began: what is older than that has been compared.
    since: SystemTime,
}

/// If nobody has been asked about it yet, and no other program of ours keeps its things there.
pub(super) fn old_place() -> Option<Old> {
    let own = home::program_folder();
    let others = wusel_setup::installed().is_some_and(|i| Some(&i.folder) != own.as_ref());
    old_in(&paths::user_dir()).filter(|_| !others && home::is_portable())
}

fn old_in(new: &Path) -> Option<Old> {
    let note = new.join(MOVED);
    let since = std::fs::metadata(&note).and_then(|m| m.modified()).ok()?;
    let folder = PathBuf::from(paths::text_of(&note).trim());
    // (the program may have been unpacked into the old place: then the new one is inside it)
    (folder.is_dir() && !crate::whereabouts::holds(&folder, new) && crate::whereabouts::is_data(&folder)).then_some(Old { folder, since })
}

impl Old {
    /// Away with what is in the new place, too. Whatever has changed since stays, and so do games.
    fn leave(&self, new: &Path) -> std::io::Result<()> {
        crate::whereabouts::take_releases(&self.folder)?;
        for name in LEFT_OUT.iter().filter(|n| !["games", "releases", MOVED].contains(n)) {
            _ = std::fs::remove_dir_all(self.folder.join(name));
        }
        for file in updater::walk(&self.folder) {
            let Ok(inside) = file.strip_prefix(&self.folder) else { continue };
            if ["games", "releases"].iter().any(|n| inside.starts_with(n)) {
                continue;
            }
            let there = new.join(inside);
            let old = || std::fs::metadata(&file).and_then(|m| m.modified()).is_ok_and(|when| when <= self.since);
            // (settings are written once more when the program ends)
            let settings = || inside.components().count() == 1;
            if there.is_file() && (settings() || old()) || same(&file, &there).unwrap_or(false) {
                std::fs::remove_file(&file)?;
            }
        }
        remove_empty(&self.folder);
        Ok(())
    }
}

/// Folders with nothing in them, this one, too.
fn remove_empty(folder: &Path) {
    for e in std::fs::read_dir(folder).into_iter().flatten().flatten().filter(|e| e.file_type().is_ok_and(|t| t.is_dir())) {
        remove_empty(&e.path());
    }
    _ = std::fs::remove_dir(folder);
}

/// Whether two files have the same in them.
fn same(a: &Path, b: &Path) -> std::io::Result<bool> {
    use std::io::Read;
    let (mut a, mut b) = (std::fs::File::open(a)?, std::fs::File::open(b)?);
    if a.metadata()?.len() != b.metadata()?.len() {
        return Ok(false);
    }
    let (mut one, mut other) = (Vec::with_capacity(1 << 18), Vec::with_capacity(1 << 18));
    loop {
        one.clear();
        other.clear();
        Read::by_ref(&mut a).take(1 << 18).read_to_end(&mut one)?;
        Read::by_ref(&mut b).take(1 << 18).read_to_end(&mut other)?;
        if one != other || one.is_empty() {
            return Ok(one == other);
        }
    }
}

fn why_not(over_match: bool) -> Option<String> {
    let Some(program) = home::program_folder() else { return Some(tr!("beside-not-phone")) };
    if !platform::get().can_keep_beside() {
        return Some(tr!("beside-not-launcher"));
    }
    if std::env::var_os("WUSEL_HOME").is_some_and(|h| !h.is_empty()) || crate::releases::beside().is_some() {
        return Some(tr!("beside-not-started"));
    }
    if home::can_write(&program).is_err() {
        return Some(tr!("beside-not-writable", folder = program.display().to_string().as_str()));
    }
    over_match.then(|| tr!("beside-not-now"))
}

impl Home {
    /// Somebody has been asked about the place where everything was before (`gone`: and it may go).
    pub(super) fn old_place(&mut self, gone: bool) {
        if !gone {
            self.old_place = old_place();
            self.menu.world.keeping.old = None;
            _ = std::fs::remove_file(paths::user_dir().join(MOVED));
        } else if let Some(old) = self.old_place.take() {
            match old.leave(&paths::user_dir()) {
                Ok(()) if old.folder.exists() => {
                    log::info!("{} still has something of its own", old.folder.display());
                    self.ui.notify(&tr!("beside-old-rest", folder = old.folder.display().to_string().as_str()), 6.0);
                }
                Ok(()) => log::info!("{} is gone", old.folder.display()),
                Err(e) => self.error(&tr!("cleanup-failed", why = e.to_string().as_str())),
            }
        }
    }

    /// Somebody has said whether they want an icon on the desktop.
    pub(super) fn desktop_icon(&mut self, on: bool) {
        let Some(folder) = crate::setup::asks_desktop() else { return };
        if let Err(e) = wusel_setup::decide_desktop(&folder, on) {
            self.error(&tr!("desktop-failed", why = e.to_string().as_str()));
        }
    }

    pub(super) fn keep_beside(&mut self) {
        let Some(program) = home::program_folder().filter(|_| self.moving.is_none() && why_not(self.below.is_some()).is_none()) else { return };
        let (tell, end) = channel();
        let done = Arc::new((AtomicU64::new(0), AtomicU64::new(1)));
        self.moving = Some(Moving { done: done.clone(), end });
        self.menu.world.keeping.progress = Some(0.0);
        self.menu.refresh(&mut self.ui);
        let from = paths::user_dir();
        std::thread::spawn(move || {
            let result = copy_all(&from, &program, &done);
            _ = tell.send(result);
        });
    }

    /// Every frame. True if the page has to be drawn again.
    pub(super) fn look_beside(&mut self) -> bool {
        let Some(m) = &self.moving else { return false };
        let part = m.done.0.load(Ordering::Relaxed) as f32 / m.done.1.load(Ordering::Relaxed).max(1) as f32;
        let part = Some((part.min(1.0) * 100.0).round() / 100.0);
        let Ok(result) = m.end.try_recv() else {
            return std::mem::replace(&mut self.menu.world.keeping.progress, part) != part;
        };
        self.moving = None;
        self.menu.world.keeping.progress = None;
        match result {
            Ok(()) => {
                log::info!("everything is beside the program now");
                updater::start_again();
            }
            Err(e) => {
                log::warn!("copying everything beside the program: {e}");
                self.error(&tr!("beside-failed", why = e.to_string().as_str()));
            }
        }
        true
    }
}

/// Copies into a folder with another name first: half of it is never taken for all.
pub(super) fn copy_all(from: &Path, program: &Path, done: &(AtomicU64, AtomicU64)) -> std::io::Result<()> {
    let (new, to) = (program.join("portable.new"), program.join(home::PORTABLE));
    if to.exists() {
        // (one that could not be used, or somebody has just made it)
        return Err(std::io::ErrorKind::AlreadyExists.into());
    }
    carry::unlock_all(&new);
    _ = std::fs::remove_dir_all(&new);
    std::fs::create_dir_all(&new)?;
    std::fs::write(new.join(MOVED), from.display().to_string())?;
    let work = || {
        let first = |f: &Path| f.strip_prefix(from).ok().and_then(|r| r.components().next()?.as_os_str().to_str().map(str::to_owned));
        let all = std::fs::read_dir(from).into_iter().flatten().flatten().map(|e| e.path());
        let ours = all.filter(|f| !first(f).is_some_and(|n| LEFT_OUT.contains(&n.as_str())));
        // (the player's own folders may be links: what is in them comes along)
        let files: Vec<PathBuf> = ours.flat_map(|f| if f.is_dir() { updater::walk(&f) } else { vec![f] }).collect();
        let size = |f: &PathBuf| std::fs::metadata(f).map_or(0, |m| m.len());
        done.1.store(files.iter().map(size).sum::<u64>().max(1), Ordering::Relaxed);
        for f in &files {
            let target = new.join(f.strip_prefix(from).unwrap_or(f));
            target.parent().map_or(Ok(()), std::fs::create_dir_all)?;
            std::fs::copy(f, &target)?;
            if !same(f, &target)? {
                // (written to by another program meanwhile, or the disk is broken)
                carry::unlock(&target);
                std::fs::copy(f, &target)?;
                if !same(f, &target)? {
                    return Err(std::io::Error::other(format!("{} is not the same afterwards", target.display())));
                }
            }
            // (lists are sorted by date)
            if let Ok(when) = std::fs::metadata(f).and_then(|m| m.modified()) {
                // (our copies of the games are locked)
                carry::unlock(&target);
                _ = std::fs::File::options().write(true).open(&target).and_then(|t| t.set_modified(when));
                if carry::is_locked(f) {
                    carry::lock(&target);
                }
            }
            done.0.fetch_add(size(f), Ordering::Relaxed);
        }
        platform::get().copy_along(&new)?;
        std::fs::rename(&new, &to)
    };
    work().inspect_err(|_| {
        carry::unlock_all(&new);
        _ = std::fs::remove_dir_all(&new);
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_that_is_the_players_comes_along() {
        let top = std::env::temp_dir().join(format!("wusel-beside-{}", std::process::id()));
        _ = std::fs::remove_dir_all(&top);
        let (from, program) = (top.join("usual"), top.join("Wusel Engine Größe"));
        std::fs::create_dir_all(&program).unwrap();
        for f in ["settings.cfg", "saves/network/a.s4mp", "library/s4/own/x/map.map", "map-copies/x.map", "cache/big", "updates/pending.json", "running/1", "games/The Settlers II/DATA/a"] {
            std::fs::create_dir_all(from.join(f).parent().unwrap()).unwrap();
            std::fs::write(from.join(f), f).unwrap();
        }
        let done = (AtomicU64::new(0), AtomicU64::new(1));
        copy_all(&from, &program, &done).unwrap();
        assert_eq!(done.0.into_inner(), done.1.into_inner());
        let to = program.join("portable");
        let mut there: Vec<String> = updater::walk(&to).iter().map(|f| f.strip_prefix(&to).unwrap().display().to_string().replace('\\', "/")).collect();
        there.sort();
        assert_eq!(there, ["library/s4/own/x/map.map", "map-copies/x.map", MOVED, "saves/network/a.s4mp", "settings.cfg"]);
        assert!(from.join("settings.cfg").is_file(), "it is a copy");
        assert!(!program.join("portable.new").exists());
        // never over what is there
        let again = copy_all(&from, &program, &(AtomicU64::new(0), AtomicU64::new(1)));
        assert_eq!(again.unwrap_err().kind(), std::io::ErrorKind::AlreadyExists);
        std::fs::remove_dir_all(&top).unwrap();
    }

    /// The old place goes if somebody wants that, but nothing that is only there.
    #[test]
    fn the_old_place_may_go() {
        let top = std::env::temp_dir().join(format!("wusel-moved-{}", std::process::id()));
        _ = std::fs::remove_dir_all(&top);
        let (from, program) = (top.join("wusel-engine"), top.join("Wusel Engine"));
        std::fs::create_dir_all(&program).unwrap();
        let put = |to: &Path, name: &str, text: &str| {
            std::fs::create_dir_all(to.join(name).parent().unwrap()).unwrap();
            std::fs::write(to.join(name), text).unwrap();
        };
        for f in ["settings.cfg", "saves/a.s4save", "saves/b.s4save", "cache/big", "releases/0.5.1/program/x", "releases/0.5.1/home/saves/r.s4save", "games/The Settlers II/DATA/a"] {
            put(&from, f, f);
        }
        copy_all(&from, &program, &(AtomicU64::new(0), AtomicU64::new(1))).unwrap();
        let new = program.join("portable");
        let old = old_in(&new).unwrap();
        assert_eq!(old.folder, from);
        // never if the new place is inside the old one
        let inside = from.join("portable");
        put(&inside, MOVED, &from.display().to_string());
        assert_eq!(old_in(&inside), None);
        std::fs::remove_dir_all(&inside).unwrap();
        // played on in both places
        std::thread::sleep(std::time::Duration::from_millis(30));
        put(&from, "settings.cfg", "written when it ended");
        put(&from, "saves/late.s4save", "only here");
        put(&from, "map-copies/x.map", "only here, too");
        put(&new, "saves/b.s4save", "played on");
        old.leave(&new).unwrap();
        let mut left: Vec<String> = updater::walk(&from).iter().map(|f| f.strip_prefix(&from).unwrap().display().to_string().replace('\\', "/")).collect();
        left.sort();
        assert_eq!(left, ["games/The Settlers II/DATA/a", "map-copies/x.map", "releases/0.5.1/home/saves/r.s4save", "saves/late.s4save"]);
        assert_eq!(std::fs::read_to_string(new.join("saves/b.s4save")).unwrap(), "played on");
        std::fs::remove_dir_all(&top).unwrap();
    }
}
