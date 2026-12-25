// SPDX-License-Identifier: GPL-3.0-or-later

//! Where the data of Widelands is: in our own folder, once its pack is
//! installed, or in an installed Widelands. The result is the folder that
//! `wusel_formats_wl` mounts.

use crate::entry::Kind;
use crate::store::{Folders, Installed};
use std::path::{Path, PathBuf};

/// The name in `needs` of maps and add-ons.
pub const NEEDS: &str = "wl:data";
/// A list of folders, as in `PATH`.
pub const VARIABLE: &str = "WUSEL_DATA_WL";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    /// Named by [`VARIABLE`].
    Given,
    /// Installed from the list; can be removed again.
    Pack,
    /// Belongs to an installed Widelands.
    Program,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Data {
    /// With `tribes`, `world`, `scripting` in it.
    pub folder: PathBuf,
    /// Known for packs; a program's folder does not tell it.
    pub version: Option<String>,
    pub origin: Origin,
}

/// Does `folder` hold the data?
pub fn is_in(folder: &Path) -> bool {
    ["tribes/initialization", "world", "scripting"].iter().all(|f| folder.join(f).is_dir())
}

/// All of them, the best first: what the player named, the packs (newest
/// first), then what is installed. Looks at a dozen places, nothing is
/// searched.
pub fn find(folders: &Folders) -> Vec<Data> {
    find_in(&given(), &folders.scan(), &program_folders())
}

/// Folders of games that are in ours, of all games: from the list, or from an
/// archive of the player's; and Widelands wherever it is.
pub fn games(folders: &Folders) -> Vec<PathBuf> {
    let installed = folders.scan();
    let handed = installed.iter().filter(|i| i.entry.unlocks.iter().any(|u| u.what == "game"));
    let handed: Vec<PathBuf> = handed.map(|i| i.folder.clone()).collect();
    find_in(&given(), &installed, &program_folders()).into_iter().map(|d| d.folder).chain(handed).collect()
}

pub(crate) fn given() -> Vec<PathBuf> {
    let list = std::env::var_os(VARIABLE).unwrap_or_default();
    std::env::split_paths(&list).filter(|f| !f.as_os_str().is_empty()).collect()
}

pub(crate) fn find_in(given: &[PathBuf], installed: &[Installed], programs: &[PathBuf]) -> Vec<Data> {
    let mut out = Vec::new();
    let mut add = |folder: PathBuf, version: Option<String>, origin| {
        // the folder itself, or `data` in it
        let found = [folder.join("data"), folder].into_iter().find(|f| is_in(f));
        if let Some(folder) = found.filter(|f| out.iter().all(|d: &Data| d.folder != *f)) {
            out.push(Data { folder, version, origin });
        }
    };
    given.iter().for_each(|f| add(f.clone(), None, Origin::Given));
    let mut packs: Vec<&Installed> = installed.iter().filter(|i| i.entry.kind == Kind::Data && i.entry.game == "wl").collect();
    packs.sort_by_key(|i| std::cmp::Reverse(number(&i.version)));
    packs.iter().for_each(|i| add(i.folder.clone(), Some(i.version.clone()), Origin::Pack));
    programs.iter().for_each(|f| add(f.clone(), None, Origin::Program));
    out
}

/// `1.10` is newer than `1.9`.
fn number(version: &str) -> Vec<u32> {
    version.split(|c: char| !c.is_ascii_digit()).filter_map(|p| p.parse().ok()).collect()
}

/// Where Widelands' own packages put it.
pub(crate) fn program_folders() -> Vec<PathBuf> {
    let variable = |name: &str| std::env::var_os(name).map(PathBuf::from);
    let mut out: Vec<PathBuf> = Vec::new();
    if cfg!(windows) {
        for base in ["ProgramFiles", "ProgramFiles(x86)", "ProgramW6432"].into_iter().filter_map(variable) {
            out.push(base.join("Widelands"));
        }
        out.extend(variable("LOCALAPPDATA").map(|b| b.join("Programs/Widelands")));
    } else if cfg!(target_os = "macos") {
        out.push("/Applications/Widelands.app/Contents/MacOS".into());
    } else if cfg!(target_os = "linux") {
        for base in ["/usr/share/games/widelands", "/usr/share/widelands", "/usr/local/share/widelands", "/usr/local/share/games/widelands"] {
            out.push(base.into());
        }
        let flatpak = "flatpak/app/org.widelands.Widelands/current/active/files/share/widelands";
        out.push(Path::new("/var/lib").join(flatpak));
        out.extend(variable("HOME").map(|h| h.join(".local/share").join(flatpak)));
    }
    out
}
