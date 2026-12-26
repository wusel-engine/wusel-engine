// SPDX-License-Identifier: GPL-3.0-or-later

//! "Keep everything beside the program", at the end of the general options: copies what is the
//! player's into the folder `portable` beside the program and starts again, now from there
//! (`wusel_formats::home`). What was there before stays where it is.

use super::Home;
use crate::{paths, platform, updater};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, channel};
use wusel_formats::home;
use wusel_menu::world::Keeping;

/// What is made again by itself, or belongs to the program where it is. Our copies of the games are
/// found where they are, too: gigabytes for nothing.
pub(crate) const LEFT_OUT: [&str; 9] = ["cache", "lib-cache", "map-copies", "handed", "releases", "running", "updates", "portable", "games"];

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
    if !k.is_beside {
        k.off = why_not(over_match);
        k.can_install = !over_match && crate::setup::can_install();
    }
    k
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
fn copy_all(from: &Path, program: &Path, done: &(AtomicU64, AtomicU64)) -> std::io::Result<()> {
    let (new, to) = (program.join("portable.new"), program.join(home::PORTABLE));
    if to.exists() {
        // (one that could not be used, or somebody has just made it)
        return Err(std::io::ErrorKind::AlreadyExists.into());
    }
    _ = std::fs::remove_dir_all(&new);
    std::fs::create_dir_all(&new)?;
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
            // (lists are sorted by date)
            if let Ok(when) = std::fs::metadata(f).and_then(|m| m.modified()) {
                _ = std::fs::File::options().write(true).open(&target).and_then(|t| t.set_modified(when));
            }
            done.0.fetch_add(size(f), Ordering::Relaxed);
        }
        std::fs::rename(&new, &to)
    };
    work().inspect_err(|_| _ = std::fs::remove_dir_all(&new))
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
        for f in ["settings.cfg", "saves/network/a.s4mp", "library/s4/own/x/map.map", "cache/big", "updates/pending.json", "running/1", "games/The Settlers II/DATA/a"] {
            std::fs::create_dir_all(from.join(f).parent().unwrap()).unwrap();
            std::fs::write(from.join(f), f).unwrap();
        }
        let done = (AtomicU64::new(0), AtomicU64::new(1));
        copy_all(&from, &program, &done).unwrap();
        assert_eq!(done.0.into_inner(), done.1.into_inner());
        let to = program.join("portable");
        let mut there: Vec<String> = updater::walk(&to).iter().map(|f| f.strip_prefix(&to).unwrap().display().to_string().replace('\\', "/")).collect();
        there.sort();
        assert_eq!(there, ["library/s4/own/x/map.map", "saves/network/a.s4mp", "settings.cfg"]);
        assert!(from.join("settings.cfg").is_file(), "it is a copy");
        assert!(!program.join("portable.new").exists());
        // never over what is there
        let again = copy_all(&from, &program, &(AtomicU64::new(0), AtomicU64::new(1)));
        assert_eq!(again.unwrap_err().kind(), std::io::ErrorKind::AlreadyExists);
        std::fs::remove_dir_all(&top).unwrap();
    }
}
