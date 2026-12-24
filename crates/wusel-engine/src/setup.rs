// SPDX-License-Identifier: GPL-3.0-or-later

//! The program as its own setup: the same file under a name with `-setup` in it (or started with
//! `--setup`) begins with the page `setup` of the menu. It copies itself to its place and starts
//! from there; the pages about the games and the first questions follow as at every first start.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use wusel_formats::home;
use wusel_menu::world::Installing;

/// The name of its folder, wherever it goes.
const FOLDER: &str = "Wusel Engine";

/// Somebody wants to play without installing anything.
static ONLY_STARTED: AtomicBool = AtomicBool::new(false);

pub fn only_start() {
    ONLY_STARTED.store(true, Ordering::Relaxed);
}

/// Whether this start is about installing.
pub fn wanted() -> bool {
    if ONLY_STARTED.load(Ordering::Relaxed) {
        return false;
    }
    if cfg!(target_os = "android") || cfg!(target_os = "macos") {
        return false;
    }
    let name = std::env::current_exe().ok().and_then(|e| Some(e.file_stem()?.to_str()?.to_owned()));
    std::env::args_os().skip(1).any(|a| a == "--setup") || name.is_some_and(|n| is_setup(&n))
}

/// `wusel-engine-0.5.1300-setup (1)`: a browser adds a number.
fn is_setup(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    name.starts_with("wusel-engine") && name.contains("-setup")
}

/// What the page begins with.
pub fn state() -> Installing {
    let shown = |p: PathBuf| p.display().to_string();
    Installing { folder: shown(usual_folder()), portable: shown(portable_folder()), in_menu: Some(true), on_desktop: Some(true), ..Installing::default() }
}

/// Where a program goes that is for one person only. No administrator is needed.
fn usual_folder() -> PathBuf {
    match variable("LOCALAPPDATA").filter(|_| cfg!(windows)) {
        Some(local) => local.join("Programs").join(FOLDER),
        None => variable("HOME").unwrap_or_default().join(".local/opt/wusel-engine"),
    }
}

/// On the stick that the setup lies on. From anywhere else (say, the downloads, which are tidied
/// up now and then) into the folder of the player.
fn portable_folder() -> PathBuf {
    let own = variable(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).unwrap_or_default();
    let beside = home::program_folder().filter(|p| !same_drive(p, &own));
    beside.unwrap_or(own).join(FOLDER)
}

fn same_drive(a: &Path, b: &Path) -> bool {
    if cfg!(windows) { a.components().next() == b.components().next() } else { a.starts_with(b) || !a.starts_with("/media") && !a.starts_with("/run/media") }
}

fn variable(name: &str) -> Option<PathBuf> {
    std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_by_its_name() {
        for yes in ["wusel-engine-0.5.1300-setup", "wusel-engine-0.5.1300-setup (1)", "Wusel-Engine-Setup"] {
            assert!(is_setup(yes), "{yes}");
        }
        for no in ["wusel-engine", "wusel-engine-0.5.1300", "setup", "my-setup"] {
            assert!(!is_setup(no), "{no}");
        }
    }
}
