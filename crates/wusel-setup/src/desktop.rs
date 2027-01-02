// SPDX-License-Identifier: GPL-3.0-or-later

//! What the desktops of Linux keep about a program: a small file in the player's own folder, by the
//! rules of freedesktop.org, and the picture that belongs to it.

use crate::{FOLDER, Installed, REMOVE};
use std::io::Result;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Also what the window says it is, so that both have the same picture.
pub const NAME: &str = "io.github.wusel_engine";
const ICON: &[u8] = include_bytes!("../../../packaging/icon-256.png");
/// As it is in an AppImage.
const ENTRY: &str = include_str!("../../../packaging/linux/io.github.wusel_engine.desktop");
/// What our files are called and how they are known; the entry says that the program opens them.
const TYPES: &str = include_str!("../../../packaging/linux/io.github.wusel_engine.mime.xml");

/// Their symbols, in the sizes that desktops ask for (`art/brand/files.py`).
macro_rules! symbols {
    ($($kind:literal: $($size:literal)*;)*) => {
        [$($(($kind, $size, include_bytes!(concat!("../../../packaging/files/", $kind, "-", $size, ".png")).as_slice()),)*)*]
    };
}
const SYMBOLS: [(&str, &str, &[u8]); 28] = symbols! {
    "save": "16" "24" "32" "48" "64" "128" "256";
    "replay": "16" "24" "32" "48" "64" "128" "256";
    "map": "16" "24" "32" "48" "64" "128" "256";
    "match": "16" "24" "32" "48" "64" "128" "256";
};

fn home() -> PathBuf {
    std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default()
}

pub(crate) fn data() -> PathBuf {
    std::env::var_os("XDG_DATA_HOME").filter(|v| !v.is_empty()).map_or_else(|| home().join(".local/share"), PathBuf::from)
}

pub fn usual_folder() -> PathBuf {
    home().join(".local/opt/wusel-engine")
}

pub(crate) fn entry() -> PathBuf {
    data().join("applications").join(format!("{NAME}.desktop"))
}

/// What stands beside the entry: the program's picture, the kinds of our files, and a symbol for each.
pub(crate) fn beside() -> Vec<(PathBuf, &'static [u8])> {
    let icons = data().join("icons/hicolor");
    let symbol = |(kind, size, what): (&str, &str, &'static [u8])| (icons.join(format!("{size}x{size}/mimetypes/{NAME}.{kind}.png")), what);
    let first = [(icons.join("256x256/apps").join(format!("{NAME}.png")), ICON), (data().join("mime/packages").join(format!("{NAME}.xml")), TYPES.as_bytes())];
    first.into_iter().chain(SYMBOLS.into_iter().map(symbol)).collect()
}

/// The desktops look at lists that are made of these files, where there is somebody who makes them.
pub(crate) fn tell() {
    for (program, folder) in [("update-mime-database", "mime"), ("update-desktop-database", "applications")] {
        let folder = data().join(folder);
        if folder.is_dir() {
            _ = Command::new(program).arg(folder).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status();
        }
    }
}

/// The folder of the program that is in the menu.
pub(crate) fn known_folder() -> Option<PathBuf> {
    let text = std::fs::read_to_string(entry()).ok()?;
    text.lines().find_map(|l| l.strip_prefix("Path=")).map(|p| plain(p).into())
}

pub(crate) fn entries(of: &Installed) -> Vec<PathBuf> {
    if !of.in_menu {
        return Vec::new();
    }
    let all = beside().into_iter().map(|(to, what)| (to, what.to_vec())).chain([(entry(), text(&of.program()).into_bytes())]);
    let made = all.filter(|(to, what)| wusel_files::replace(to, what).inspect_err(|e| log::warn!("{}: {e}", to.display())).is_ok()).map(|e| e.0).collect();
    tell();
    made
}

/// An update may say more in its entries. (Whoever has thrown them away does not get them back.)
pub(crate) fn renewed(of: &Installed) -> Vec<PathBuf> {
    if entry().is_file() { entries(of) } else { Vec::new() }
}

/// (where a desktop shows icons at all, it wants to be asked about each)
pub(crate) fn on_desktop(_: &Installed) -> Option<PathBuf> {
    None
}

fn text(program: &Path) -> String {
    let start = quoted(&program.display().to_string());
    let folder = escaped(&program.parent().unwrap_or(program).display().to_string());
    let more = format!(
        "Path={folder}\nActions=Remove;\n\n\
         [Desktop Action Remove]\nName=Remove {FOLDER}\nName[de]={FOLDER} entfernen\nExec={start} {REMOVE}\n"
    );
    usual(program) + &more
}

/// What every such file says about the program.
pub(crate) fn usual(program: &Path) -> String {
    ENTRY.replace("Exec=wusel-engine", &format!("Exec={}", quoted(&program.display().to_string())))
}

/// A value of such a file.
pub(crate) fn escaped(text: &str) -> String {
    text.replace('\\', "\\\\").replace('\n', "\\n")
}

pub(crate) fn plain(text: &str) -> String {
    text.replace("\\n", "\n").replace("\\\\", "\\")
}

/// An argument in a line that starts something: in quotes, with its own signs for what has a
/// meaning in there, and then as every value.
fn quoted(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' | '`' | '$' | '\\' => out.extend(['\\', c]),
            '%' => out.push_str("%%"),
            c => out.push(c),
        }
    }
    out.push('"');
    escaped(&out)
}

pub(crate) fn sign_up(_: &Installed) -> Result<()> {
    Ok(())
}

pub(crate) fn sign_off() {
    tell();
}

/// The file of a program that runs can go: it is open until the end.
pub fn leave(folder: &Path) -> Result<()> {
    crate::delete(&folder.join(crate::PROGRAM))?;
    _ = std::fs::remove_dir(folder);
    Ok(())
}

/// (only Windows needs a second program for the last step)
pub fn was_last() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_entry_for_a_strange_folder() {
        let t = text(Path::new("/home/anna/Spiele & \"mehr\"/100 % $5/wusel-engine"));
        assert!(t.contains("\nExec=\"/home/anna/Spiele & \\\\\"mehr\\\\\"/100 %% \\\\$5/wusel-engine\" %f\n"), "{t}");
        assert!(t.starts_with("[Desktop Entry]\n") && ["Name=Wusel Engine", "Icon=io.github.wusel_engine", "StartupWMClass=io.github.wusel_engine"].iter().all(|l| t.lines().any(|t| t == *l)), "{t}");
        assert!(t.contains("\nPath=/home/anna/Spiele & \"mehr\"/100 % $5\n"), "{t}");
        assert_eq!(plain(&escaped("a\\b\nc")), "a\\b\nc");
    }
}
