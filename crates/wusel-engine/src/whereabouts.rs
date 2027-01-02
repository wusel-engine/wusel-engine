// SPDX-License-Identifier: GPL-3.0-or-later

//! Where everything of ours lies on this computer ([`Places::ours`]), and what of it nobody needs
//! any more ([`Places::spare`]): copies of games, other versions, what was put aside, programs in
//! other folders. Whatever goes is something this module has found itself and looks at again before
//! it takes it away ([`Places::take`]); nothing else is ever touched. The pages are `places` and
//! `cleanup`, the work beside them is in `home/tidying.rs`.

use crate::{paths, platform, updater};
use std::io::Result;
use std::path::{Path, PathBuf};
use wusel_files::carry;
use wusel_formats::home;
use wusel_menu::world::Lies;
use wusel_setup::{Goes, Installed, MAP_COPIES, PROGRAM, Trouble};

/// What the setup and "as on the first day" put aside.
pub const OLD: &str = "wusel-engine-old-";
const BEFORE: &str = "before-reset-";
/// Our own folder for the data has one of these names.
const DATA: [&str; 2] = [OURS, home::PORTABLE];
const OURS: &str = "wusel-engine";
/// Made again by itself. (What is unpacked of the games, too: the next start does that.) Up to 0.5 there were two such folders
/// among our data; now there is one, [`home::cache`], and `home/tree.rs` moves the other into it.
pub const CACHES: [&str; 2] = ["cache", "lib-cache"];

/// The folders to begin with.
#[derive(Clone, Debug, Default)]
pub struct Places {
    /// The folder of this program.
    pub program: Option<PathBuf>,
    /// Our data, and the player's own (mostly the same one).
    pub data: PathBuf,
    pub player: PathBuf,
    /// Where the system keeps such data, whether we use it or not.
    pub usual: PathBuf,
    pub cache: PathBuf,
    pub copies: Vec<PathBuf>,
    /// Only if somebody has asked for it.
    pub downloads: Option<PathBuf>,
    pub installed: Option<Installed>,
    /// Where Warpzone's launcher keeps its things.
    pub launcher: PathBuf,
    /// A launcher looks after the program's folder and those beside it.
    pub managed: bool,
    /// Which of the running programs with this data this one is.
    pub turn: usize,
}

impl Places {
    pub fn here(downloads: bool) -> Places {
        let mut copies = vec![home::copies(), home::usual_copies()];
        copies.dedup();
        Places {
            program: home::program_folder(),
            data: paths::user_dir(),
            player: platform::get().save_dir(),
            usual: home::usual(),
            cache: home::cache(),
            copies,
            downloads: downloads.then(crate::home::sources::downloads).flatten(),
            installed: wusel_setup::installed(),
            launcher: launcher(),
            managed: platform::get().manages_updates(),
            turn: home::instance(),
        }
    }

    /// What there is, for people who look for it.
    pub fn ours(&self) -> Vec<Lies> {
        let mut all = Vec::new();
        let mut add = |id: &str, folder: PathBuf, bytes: u64| {
            if folder.is_dir() {
                all.push(Lies { id: id.into(), folder, bytes, ..Lies::default() });
            }
        };
        if let Some(p) = &self.program {
            add("program", p.clone(), wusel_setup::size(p));
        }
        // (the folder of the settings has all the rest in it, too)
        add("settings", self.data.clone(), 0);
        for (id, folder) in [("saves", self.player.join("saves")), ("replays", self.data.join("replays")), ("maps", self.data.join("maps")), ("fetched", self.player.join("library"))] {
            let bytes = size(&folder);
            add(id, folder, bytes);
        }
        for place in &self.copies {
            add("copies", place.clone(), carry::all(place).iter().map(|c| c.1.bytes).sum());
        }
        // the other build's
        if self.player == self.data {
            let theirs = self.launcher.join("saves");
            let of_us = |account: PathBuf| account.join("wusel-engine");
            let bytes = inside(&theirs).into_iter().map(|a| size(&of_us(a).join("saves"))).sum();
            if inside(&theirs).into_iter().any(|a| of_us(a).is_dir()) {
                add("launcher", theirs, bytes);
            }
        } else {
            let theirs = self.data.join("saves");
            let bytes = size(&theirs);
            add("plain", theirs, bytes);
        }
        all
    }

    /// What can go.
    pub fn spare(&self) -> Vec<Lies> {
        let mut all: Vec<Lies> = Vec::new();
        // (somebody may have unpacked the program into the usual folder for data)
        let used: Vec<&Path> = self.program.iter().chain([&self.data, &self.player]).map(PathBuf::as_path).collect();
        let mut add = |kind: &str, folder: &Path, name: String, bytes: u64, dear: bool| {
            let id = format!("{kind}:{}", folder.display());
            let in_use = kind != "caches" && used.iter().any(|u| holds(folder, u));
            if !in_use && !all.iter().any(|l| l.id == id) {
                all.push(Lies { id, name, folder: folder.into(), bytes, dear, on: false });
            }
        };
        for place in &self.copies {
            for (copy, origin) in carry::all(place) {
                // (without the folder it came from it is the only one)
                add("copy", &copy, name(&copy), origin.bytes, !origin.from.is_dir());
            }
            let begun = place.join(carry::UNFINISHED);
            if begun.is_dir() {
                add("begun", &begun, String::new(), size(&begun), false);
            }
        }
        for release in inside(&self.data.join("releases")) {
            let bytes = PARTS.iter().map(|p| size(&release.join(p))).sum();
            if bytes > 0 {
                add("release", &release, name(&release), bytes, false);
            }
        }
        // what was put aside, here and beside the program
        let beside = self.usual.parent().into_iter().chain(self.program.iter().flat_map(|p| [Some(p.as_path()), p.parent()]).flatten());
        for old in beside.flat_map(|f| inside(f).into_iter().filter(|f| begins(f, OLD))).chain(inside(&self.data).into_iter().filter(|f| begins(f, BEFORE))) {
            add("aside", &old, name(&old), size(&old), true);
        }
        // data that this program does not use, and other programs
        if self.usual != self.data && is_data(&self.usual) {
            add("data", &self.usual, name(&self.usual), without_games(&self.usual), true);
        }
        let installed = self.installed.as_ref().filter(|i| Some(&i.folder) != self.program.as_ref());
        if let Some(i) = installed {
            add("installed", &i.folder, i.version.clone(), wusel_setup::size(&i.folder), false);
        }
        let near = self.program.as_deref().filter(|_| !self.managed).and_then(Path::parent).into_iter().chain(self.downloads.as_deref());
        for folder in near.flat_map(inside).filter(|f| Some(f) != self.program.as_ref() && installed.is_none_or(|i| i.folder != *f)) {
            if is_program(&folder) {
                add("old", &folder, name(&folder), wusel_setup::size(&folder), false);
            }
            let data = folder.join(home::PORTABLE);
            if is_data(&data) {
                add("data", &data, name(&folder), without_games(&data), true);
            }
        }
        let running = home::program().ok();
        for file in self.downloads.iter().flat_map(|d| files_in(d)).filter(|f| is_package(&name(f)) && running.as_ref() != Some(f)) {
            add("file", &file, name(&file), std::fs::metadata(&file).map_or(0, |m| m.len()), false);
        }
        let bytes: u64 = cached(&self.cache).iter().map(|p| if p.is_dir() { size(p) } else { std::fs::metadata(p).map_or(0, |m| m.len()) }).sum();
        if bytes > 0 {
            add("caches", &self.cache, String::new(), bytes, false);
        }
        all
    }

    /// Takes these away, as far as they are still what they were. (Copies of games are read right
    /// now, and so are the caches: `home/tidying.rs` knows how these go.)
    pub fn take(&self, ids: &[String]) -> Vec<(Lies, std::result::Result<(), Trouble>)> {
        let there = self.spare().into_iter().filter(|l| ids.contains(&l.id));
        there.map(|l| (l.clone(), self.take_one(&l))).collect()
    }

    fn take_one(&self, l: &Lies) -> std::result::Result<(), Trouble> {
        let folder = l.folder.as_path();
        match l.id.split(':').next().unwrap_or_default() {
            "begun" => {
                let copies = folder.parent().unwrap_or(folder);
                carry::clear(copies, &|name| crate::home::tree::in_use(copies, name))?;
            },
            "release" => take_release(folder)?,
            "aside" => std::fs::remove_dir_all(folder)?,
            "data" => take_data(folder)?,
            "old" => wusel_setup::take_away(folder)?,
            "file" => wusel_setup::delete(folder)?,
            "installed" => {
                let there = self.installed.as_ref().ok_or(Trouble::Running)?;
                // (both have the same settings and savegames, and this one goes on with them)
                if self.data == self.usual { wusel_setup::remove_second(there, &self.usual, self.turn)? } else { _ = wusel_setup::remove(there, &self.usual, Goes::default())? }
            }
            _ => {}
        }
        Ok(())
    }
}

/// What is in the cache and can go. (Maps that nobody has saved yet lay there for a while, and the next start takes them out.)
fn cached(cache: &Path) -> Vec<PathBuf> {
    all_in(cache).filter(|p| !p.ends_with(MAP_COPIES)).collect()
}

/// Deletes the cache. (Not through links, should somebody have put one there.)
pub fn clear_cache(cache: &Path) {
    for path in cached(cache) {
        let done = if path.is_dir() && !path.is_symlink() { std::fs::remove_dir_all(&path) } else { std::fs::remove_file(&path) };
        if let Err(e) = done {
            log::debug!("{}: {e}", path.display());
        }
    }
    _ = std::fs::remove_dir(cache);
}

/// `WARPZONE_HOME`, or the usual place.
fn launcher() -> PathBuf {
    let set = std::env::var_os("WARPZONE_HOME").filter(|h| !h.is_empty()).map(PathBuf::from);
    let mac = || std::env::var_os("HOME").filter(|_| cfg!(target_os = "macos")).map(|h| PathBuf::from(h).join("Library/Application Support/warpzone"));
    set.or_else(mac).unwrap_or_else(|| home::usual().with_file_name("warpzone"))
}

/// Our settings and savegames among Warpzone's things, one folder for each of its accounts, go when somebody removes all of ours.
/// Its accounts and everything else there are not ours: its launcher and other games go on with them. If that launcher has
/// installed this game, too, that one goes on with the savegames.
pub fn drop_launcher_saves() {
    drop_saves(&launcher());
}

fn drop_saves(launcher: &Path) {
    if launcher.join("games").join(OURS).exists() {
        return log::info!("Warpzone's launcher has the game, too: its savegames stay");
    }
    let all = launcher.join("saves");
    // (a system that does not tell where such things are kept; and never through a link, as `inside`)
    if !launcher.is_absolute() || all.is_symlink() {
        return;
    }
    for account in inside(&all) {
        let ours = account.join(OURS);
        if ours.is_dir() && !ours.is_symlink()
            && let Err(e) = std::fs::remove_dir_all(&ours)
        {
            log::warn!("{}: {e}", ours.display());
        }
        _ = std::fs::remove_dir(&account);
    }
    _ = std::fs::remove_dir(all);
}

/// The program of another version. Beside it are savegames that were made with it.
const PARTS: [&str; 2] = ["program", "new"];

/// All of them, in this folder for data.
pub(crate) fn take_releases(data: &Path) -> Result<()> {
    inside(&data.join("releases")).iter().try_for_each(|r| take_release(r))?;
    _ = std::fs::remove_dir(data.join("releases"));
    Ok(())
}

fn take_release(folder: &Path) -> Result<()> {
    for part in PARTS.map(|p| folder.join(p)).iter().filter(|p| p.is_dir()) {
        std::fs::remove_dir_all(part)?;
    }
    if something_made(&folder.join("home")) { Ok(()) } else { std::fs::remove_dir_all(folder) }
}

/// Whether a folder for data has anything in it that somebody has made or fetched.
pub(crate) fn something_made(home: &Path) -> bool {
    wusel_setup::MADE.iter().any(|f| !updater::walk(&home.join(f)).is_empty())
}

/// Whether this folder is that one, or has it somewhere inside, however they are written.
pub(crate) fn holds(folder: &Path, inner: &Path) -> bool {
    let real = |p: &Path| p.canonicalize().unwrap_or_else(|_| p.to_path_buf());
    !inner.as_os_str().is_empty() && (inner.starts_with(folder) || real(inner).starts_with(real(folder)))
}

/// Settings and savegames, but no games that lie among them: those have rows of their own.
fn take_data(folder: &Path) -> std::result::Result<(), Trouble> {
    if !is_data(folder) {
        return Err(Trouble::Other(std::io::ErrorKind::NotFound.into()));
    }
    crate::edition::free_to_change(folder)?;
    for path in all_in(folder).filter(|p| !p.ends_with("games")) {
        if path.is_dir() && !path.is_symlink() { std::fs::remove_dir_all(path)? } else { std::fs::remove_file(path)? }
    }
    _ = std::fs::remove_dir(folder);
    Ok(())
}

fn all_in(folder: &Path) -> impl Iterator<Item = PathBuf> {
    std::fs::read_dir(folder).into_iter().flatten().flatten().map(|e| e.path())
}

/// The folders directly in this one.
fn inside(folder: &Path) -> Vec<PathBuf> {
    let mut all: Vec<PathBuf> = all_in(folder).filter(|p| p.is_dir() && !p.is_symlink()).collect();
    all.sort();
    all
}

fn files_in(folder: &Path) -> Vec<PathBuf> {
    let mut all: Vec<PathBuf> = all_in(folder).filter(|p| p.is_file()).collect();
    all.sort();
    all
}

fn name(path: &Path) -> String {
    path.file_name().unwrap_or(path.as_os_str()).to_string_lossy().into_owned()
}

fn begins(folder: &Path, with: &str) -> bool {
    // (with a date behind it)
    name(folder).strip_prefix(with).is_some_and(|rest| rest.starts_with(|c: char| c.is_ascii_digit()))
}

pub(crate) fn is_data(folder: &Path) -> bool {
    DATA.contains(&name(folder).as_str()) && ["settings.cfg", "saves", "replays"].iter().any(|n| folder.join(n).exists())
}

/// A folder with our program, as a package has it.
fn is_program(folder: &Path) -> bool {
    folder.join(PROGRAM).is_file() && folder.join("NOTICE.md").is_file()
}

/// What our releases are called: `wusel-engine-0.5.2700-windows-x86_64.zip`, `Wusel-Engine-Setup (1).exe`.
fn is_package(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    let ends = [".exe", ".zip", ".tar.gz", ".appimage", ".apk", ".dmg"].iter().any(|e| name.ends_with(e));
    ends && ["wusel-engine-", "wusel-tool-"].iter().any(|n| name.starts_with(n))
}

pub(crate) fn size(folder: &Path) -> u64 {
    updater::walk(folder).iter().filter_map(|f| std::fs::symlink_metadata(f).ok()).map(|m| m.len()).sum()
}

fn without_games(data: &Path) -> u64 {
    all_in(data).filter(|p| !p.ends_with("games")).map(|p| if p.is_dir() { size(&p) } else { std::fs::metadata(p).map_or(0, |m| m.len()) }).sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn made(name: &str, files: &[&str]) -> PathBuf {
        let top = std::env::temp_dir().join(format!("wusel-whereabouts-{name}-{}", std::process::id()));
        _ = std::fs::remove_dir_all(&top);
        for f in files {
            std::fs::create_dir_all(top.join(f).parent().unwrap()).unwrap();
            std::fs::write(top.join(f), f).unwrap();
        }
        top
    }

    fn ids(top: &Path, all: &[Lies]) -> Vec<String> {
        all.iter().map(|l| format!("{}{}", l.id.replace(&top.display().to_string(), "").replace('\\', "/"), if l.dear { " !" } else { "" })).collect()
    }

    #[test]
    fn what_lies_where_and_what_can_go() {
        let program = |folder: &str| [format!("{folder}/{PROGRAM}"), format!("{folder}/NOTICE.md")];
        let mut files: Vec<String> = [program("apps/Wusel Engine"), program("apps/wusel-engine-0.5.1"), program("load/wusel-engine-0.5.2")].concat();
        files.extend([
            "apps/Wusel Engine/portable/settings.cfg", "apps/Wusel Engine/portable/saves/a.s4save", "apps/Wusel Engine/portable/cache/x",
            "apps/Wusel Engine/portable/releases/0.5.3/program/x", "apps/Wusel Engine/portable/releases/0.5.3/home/saves/b.s4save", "apps/Wusel Engine/portable/releases/0.5.4/program/x",
            "apps/Wusel Engine/portable/before-reset-2026-12-20/contents.json", "apps/Wusel Engine/portable/before-reset-mine/x",
            "apps/Wusel Engine/wusel-engine-old-2026-12-26/settings.cfg", "apps/other/readme.txt",
            "share/wusel-engine/settings.cfg", "share/wusel-engine/saves/c.s4save", "share/wusel-engine/games/The Settlers II/x", "share/wusel-engine-old-2026-12-25/x",
            "share/warpzone/saves/7/wusel-engine/saves/d.s4save",
            "load/wusel-engine-0.5.2/portable/saves/e.s4save", "load/wusel-engine-0.5.2/my map.map", "load/Wusel-Engine-Setup (1).exe", "load/wusel-engine.txt", "load/letter.zip",
        ].map(String::from));
        let top = made("all", &files.iter().map(String::as_str).collect::<Vec<_>>());
        let data = top.join("apps/Wusel Engine/portable");
        let mut at = Places {
            program: Some(top.join("apps/Wusel Engine")),
            player: data.clone(),
            usual: top.join("share/wusel-engine"),
            copies: vec![top.join("apps/Wusel Engine/games")],
            launcher: top.join("share/warpzone"),
            cache: data.join("cache"),
            data,
            ..Places::default()
        };
        assert_eq!(ids(&top, &at.ours()), ["program", "settings", "saves", "launcher"]);
        let spare = [
            "release:/apps/Wusel Engine/portable/releases/0.5.3", "release:/apps/Wusel Engine/portable/releases/0.5.4",
            "aside:/share/wusel-engine-old-2026-12-25 !", "aside:/apps/Wusel Engine/wusel-engine-old-2026-12-26 !", "aside:/apps/Wusel Engine/portable/before-reset-2026-12-20 !",
            "data:/share/wusel-engine !", "old:/apps/wusel-engine-0.5.1", "caches:/apps/Wusel Engine/portable/cache",
        ];
        assert_eq!(ids(&top, &at.spare()), spare);
        assert!(at.spare().iter().all(|l| !l.on && l.bytes > 0));
        // the downloads only for whoever asks for them
        at.downloads = Some(top.join("load"));
        let more: Vec<String> = ids(&top, &at.spare()).into_iter().filter(|i| i.contains("/load/")).collect();
        assert_eq!(more, ["old:/load/wusel-engine-0.5.2", "data:/load/wusel-engine-0.5.2/portable !", "file:/load/Wusel-Engine-Setup (1).exe"]);
        // only what was chosen goes, and what is not ours stays in its folder
        let chosen: Vec<String> = at.spare().into_iter().filter(|l| !l.dear || l.name == "wusel-engine").map(|l| l.id).chain(["file:/etc/passwd".into()]).collect();
        assert!(at.take(&chosen).iter().all(|t| t.1.is_ok()));
        let left: Vec<String> = ids(&top, &at.spare());
        assert_eq!(left, [
            "aside:/share/wusel-engine-old-2026-12-25 !", "aside:/apps/Wusel Engine/wusel-engine-old-2026-12-26 !", "aside:/apps/Wusel Engine/portable/before-reset-2026-12-20 !",
            "data:/load/wusel-engine-0.5.2/portable !", "caches:/apps/Wusel Engine/portable/cache",
        ]);
        for stays in ["load/wusel-engine-0.5.2/my map.map", "load/wusel-engine-0.5.2/portable/saves/e.s4save", "load/letter.zip", "share/wusel-engine/games/The Settlers II/x", "apps/Wusel Engine/portable/releases/0.5.3/home/saves/b.s4save", "apps/other/readme.txt"] {
            assert!(top.join(stays).is_file(), "{stays}");
        }
        for gone in ["share/wusel-engine/settings.cfg", "apps/wusel-engine-0.5.1", "apps/Wusel Engine/portable/releases/0.5.4", "load/Wusel-Engine-Setup (1).exe"] {
            assert!(!top.join(gone).exists(), "{gone}");
        }
        std::fs::remove_dir_all(&top).unwrap();
    }

    /// The program was unpacked into the usual folder for data, and keeps everything beside it.
    #[test]
    fn what_is_in_use_is_never_offered() {
        let top = made("inside", &["wusel-engine/settings.cfg", "wusel-engine/saves/a.s4save", "wusel-engine/portable/settings.cfg", "wusel-engine/portable/saves/b.s4save"]);
        let usual = top.join("wusel-engine");
        let data = usual.join("portable");
        let at = Places { program: Some(usual.clone()), player: data.clone(), usual: usual.clone(), data: data.clone(), ..Places::default() };
        assert_eq!(ids(&top, &at.spare()), Vec::<String>::new());
        assert!(at.take(&[format!("data:{}", usual.display())]).is_empty());
        assert!(data.join("saves/b.s4save").is_file());
        assert!(holds(&usual, &usual) && holds(&usual, &data) && !holds(&data, &usual) && !holds(&usual, &top.join("wusel-engine-2")));
        std::fs::remove_dir_all(&top).unwrap();
    }

    #[test]
    fn what_was_made_with_an_old_version_stays() {
        let top = made("release", &["releases/1/program/x", "releases/1/home/library/s4/own/mine.map", "releases/2/program/x", "releases/2/home/settings.cfg"]);
        take_releases(&top).unwrap();
        assert!(top.join("releases/1/home/library/s4/own/mine.map").is_file());
        assert!(!top.join("releases/1/program").exists() && !top.join("releases/2").exists());
        std::fs::remove_dir_all(&top).unwrap();
    }

    #[test]
    fn warpzone_keeps_what_is_its_own() {
        let files = ["saves/aa/wusel-engine/saves/a.s4save", "saves/bb/wusel-engine/settings.cfg", "saves/bb/other/x", "identity.key", "accounts/active"];
        let top = made("warpzone", &files);
        std::fs::create_dir_all(top.join("games/wusel-engine")).unwrap();
        drop_saves(&top);
        assert!(top.join(files[0]).is_file(), "its launcher has the game, too");
        std::fs::remove_dir(top.join("games/wusel-engine")).unwrap();
        drop_saves(&top);
        assert!(!top.join("saves/aa").exists() && !top.join("saves/bb/wusel-engine").exists());
        assert!(files[2..].iter().all(|f| top.join(f).is_file()));
        #[cfg(unix)]
        {
            let (elsewhere, linked) = (made("warpzone-elsewhere", &files), made("warpzone-linked", &files[3..]));
            std::os::unix::fs::symlink(elsewhere.join("saves"), linked.join("saves")).unwrap();
            drop_saves(&linked);
            assert!(files.iter().all(|f| elsewhere.join(f).is_file()), "never through a link");
            std::fs::remove_dir_all(&linked).unwrap();
            std::fs::remove_dir_all(&elsewhere).unwrap();
        }
        std::fs::remove_dir_all(&top).unwrap();
    }

    #[test]
    fn our_packages_by_name() {
        for yes in ["wusel-engine-0.5.2700-windows-x86_64.zip", "Wusel-Engine-Setup (1).exe", "Wusel-Engine-Online-Setup.exe", "wusel-engine-0.5.1-x86_64.AppImage"] {
            assert!(is_package(yes), "{yes}");
        }
        for no in ["wusel-engine.txt", "my-wusel-engine-notes.zip", "wusel-engine-notes.pdf", "settlers.zip"] {
            assert!(!is_package(no), "{no}");
        }
    }
}
