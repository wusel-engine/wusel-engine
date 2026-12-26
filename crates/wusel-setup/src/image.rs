// SPDX-License-Identifier: GPL-3.0-or-later

//! An AppImage in the start menu. It is one file that lies wherever somebody has put it, and
//! nothing is installed: only the menu learns where it is, and the desktop which picture belongs
//! to its window. Programs that look after AppImages do the same; what they have made stays.

use crate::system::{data, entry, escaped, icon, plain, usual};
use std::io::Result;
use std::path::{Path, PathBuf};

/// The line with the file, by which we know an entry of ours.
const FILE: &str = "X-Wusel-AppImage=";

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Known {
    No,
    /// By an entry that we have made.
    Ours,
    /// An installed program has the entry, or another program has made one for this file.
    Others,
}

/// Whether the menu knows this file.
pub fn known(image: &Path) -> Known {
    let own = entry();
    if let Ok(text) = std::fs::read_to_string(&own) {
        match file_of(&text) {
            Some(file) if file == image => return Known::Ours,
            Some(_) => {}
            // (an entry whose program is gone is nobody's)
            None if crate::installed().is_some_and(|i| i.program().is_file()) => return Known::Others,
            None => {}
        }
    }
    let image = image.display().to_string();
    let names_it = |text: String| text.lines().any(|l| l.starts_with("Exec=") && l.contains(&image));
    let all = std::fs::read_dir(data().join("applications")).into_iter().flatten().flatten().map(|e| e.path());
    let mut others = all.filter(|p| *p != own && p.extension().is_some_and(|e| e == "desktop"));
    if others.any(|p| std::fs::read_to_string(p).is_ok_and(names_it)) { Known::Others } else { Known::No }
}

fn file_of(text: &str) -> Option<PathBuf> {
    text.lines().find_map(|l| l.strip_prefix(FILE)).map(|p| plain(p).into())
}

pub fn put(image: &Path) -> Result<()> {
    let (to, picture) = icon();
    wusel_files::replace(&to, picture)?;
    wusel_files::replace(&entry(), text(image).as_bytes())
}

fn text(image: &Path) -> String {
    let file = escaped(&image.display().to_string());
    // (without the file the menu does not show it)
    format!("{}TryExec={file}\n{FILE}{file}\n", usual(image))
}

/// Takes our entry away, and nothing else.
pub fn take(image: &Path) -> Result<()> {
    if known(image) != Known::Ours {
        return Ok(());
    }
    _ = std::fs::remove_file(icon().0);
    std::fs::remove_file(entry())
}

/// At every start: the file of our entry was moved or has another name now, or a newer version
/// says something else.
pub fn refresh(image: &Path) {
    let Ok(now) = std::fs::read_to_string(entry()) else { return };
    let Some(file) = file_of(&now) else { return };
    if (file == image || !file.exists()) && now != text(image) {
        log::info!("the start menu leads to {} now", image.display());
        if let Err(e) = put(image) {
            log::warn!("{}: {e}", entry().display());
        }
    }
}
