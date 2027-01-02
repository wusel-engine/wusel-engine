// SPDX-License-Identifier: GPL-3.0-or-later

//! Puts the program on a computer and takes it off again. There is no other file: the program
//! copies itself to its folder ([`install`]), with what has to lie beside it, and tells the system
//! about it: an entry in the menu, one on the desktop, one in the list of programs of Windows. All
//! for one person, without an administrator. What was done is written down beside the program
//! ([`Installed`]); [`remove`] goes by that and takes away nothing else.
//!
//! The pages, the languages and the arguments are the engine's (`setup.rs`).

mod aside;
#[cfg(not(windows))]
pub mod image;
#[cfg_attr(windows, path = "windows.rs")]
#[cfg_attr(not(windows), path = "desktop.rs")]
mod system;

pub use aside::{Alone, Later, aside, delete, swap};
#[cfg(windows)]
pub use system::{documents, downloads};
pub use system::{leave, usual_folder, was_last};
#[cfg(not(windows))]
pub use system::NAME;

use serde::{Deserialize, Serialize};
use std::fs::File;
use std::io::{ErrorKind, Read, Write};
use std::path::{Path, PathBuf};
use wusel_files::carry::{self, Plan, Watch};
use wusel_formats::home::{self, Lock};

/// The name of the folder, wherever it goes.
pub const FOLDER: &str = "Wusel Engine";
pub const PROGRAM: &str = if cfg!(windows) { "wusel-engine.exe" } else { "wusel-engine" };
/// What the installed program is started with to remove itself.
pub const REMOVE: &str = "--uninstall";

const MARK: &str = home::INSTALLED;

/// What lies beside the program, as in the packages of a release.
const PAPERS: [(&str, &str); 4] = [
    ("LICENSE", include_str!("../../../LICENSE")),
    ("LICENSE-fonts", include_str!("../../../assets/fonts/LICENSE")),
    ("NOTICE.md", include_str!("../../../NOTICE.md")),
    ("README.txt", include_str!("../../../packaging/README.txt")),
];
/// What a package has besides that the program does without (`.github/scripts/fetch-libwarpzone.sh`):
/// installed from there, it takes it along.
const LIBRARY: [&str; 4] = ["warpzone.dll", "libwarpzone.so", "LICENSE-libwarpzone", "NOTICE-libwarpzone.html"];
/// What updates and older releases bring besides.
const MORE: [&str; 5] = ["wusel-tool", "wusel-tool.exe", "wusel-engine-setup", "README.md", "update.lock"];

/// Written beside a program that was installed, not into a folder with everything in it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Installed {
    pub version: String,
    pub in_menu: bool,
    pub on_desktop: bool,
    /// Somebody has said whether they want the icon on the desktop. (Not what an older setup or
    /// one without a window has done by itself.)
    pub desktop_decided: bool,
    /// The files of these entries.
    entries: Vec<PathBuf>,
    /// What updates have put here, as seen from this folder.
    files: Vec<PathBuf>,
    #[serde(skip)]
    pub folder: PathBuf,
}

impl Installed {
    pub fn read(folder: &Path) -> Option<Installed> {
        let text = std::fs::read(folder.join(MARK)).ok()?;
        let all = serde_json::from_slice(&text).inspect_err(|e| log::warn!("{MARK}: {e}")).unwrap_or_default();
        Some(Installed { folder: folder.into(), ..all })
    }

    fn write(&self) -> std::io::Result<()> {
        wusel_files::replace(&self.folder.join(MARK), &serde_json::to_vec_pretty(self)?)
    }

    pub fn program(&self) -> PathBuf {
        self.folder.join(PROGRAM)
    }
}

/// The installed program: this one, or the one the system knows.
pub fn installed() -> Option<Installed> {
    home::program_folder().as_deref().and_then(Installed::read).or_else(|| Installed::read(&system::known_folder()?))
}

/// What somebody has chosen.
#[derive(Clone, Debug, PartialEq)]
pub struct Wish {
    pub folder: PathBuf,
    /// Everything in this folder: settings and savegames too, and no entries anywhere.
    pub portable: bool,
    pub in_menu: bool,
    pub on_desktop: bool,
}

#[derive(Debug)]
pub enum Trouble {
    /// Somebody plays.
    Running,
    /// Nothing can be written to this folder.
    Closed(PathBuf, std::io::Error),
    /// There is no room.
    Full,
    Other(std::io::Error),
}

impl From<std::io::Error> for Trouble {
    fn from(e: std::io::Error) -> Trouble {
        if matches!(e.kind(), ErrorKind::StorageFull | ErrorKind::QuotaExceeded) { Trouble::Full } else { Trouble::Other(e) }
    }
}

impl std::fmt::Display for Trouble {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Trouble::Running => write!(f, "the program is running"),
            Trouble::Closed(folder, e) => write!(f, "nothing can be written to {}: {e}", folder.display()),
            Trouble::Full => write!(f, "the disk is full"),
            Trouble::Other(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for Trouble {}

/// The folder for the program if somebody has chosen this one: a new one in it, unless it is empty,
/// is named after the program or has the program already.
pub fn in_folder(chosen: &Path) -> PathBuf {
    let named = chosen.file_name().is_some_and(|n| n.eq_ignore_ascii_case(FOLDER));
    let empty = std::fs::read_dir(chosen).is_ok_and(|mut all| all.next().is_none());
    // (the root of a stick is no folder of its own, not even an empty one)
    let own = named || chosen.join(PROGRAM).is_file() || empty && chosen.parent().is_some();
    if own { chosen.into() } else { chosen.join(FOLDER) }
}

/// Windows allows a file only 260 signs with all its folders. If this folder for the program leaves too few for the files of the
/// games: a shorter one on the same disk.
pub fn shorter(folder: &Path) -> Option<PathBuf> {
    near(&folder.to_string_lossy()).filter(|_| cfg!(windows)).map(PathBuf::from)
}

fn near(folder: &str) -> Option<String> {
    // (below it come `games\unfinished`, the folder of a game, and up to a hundred signs of its own)
    const MOST: usize = 110;
    let disk = folder.get(..2).filter(|d| d.ends_with(':'))?;
    (folder.encode_utf16().count() > MOST).then(|| format!("{disk}\\{FOLDER}"))
}

/// What lies beside the program, by name.
pub fn papers() -> impl Iterator<Item = (&'static str, Vec<u8>)> {
    PAPERS.iter().map(|(name, text)| (*name, paper(text)))
}

/// Copies this program to its folder, over an older one that may even run, and makes the entries.
/// `tell` hears how much is done (0 to 1).
pub fn install(wish: &Wish, version: &str, tell: &dyn Fn(f32)) -> Result<PathBuf, Trouble> {
    let own = std::env::current_exe()?;
    install_from(&own, wish, version, tell)
}

fn install_from(own: &Path, wish: &Wish, version: &str, tell: &dyn Fn(f32)) -> Result<PathBuf, Trouble> {
    let to = std::path::absolute(&wish.folder)?;
    let to = to.as_path();
    let closed = |e: std::io::Error| match Trouble::from(e) {
        Trouble::Other(e) => Trouble::Closed(to.into(), e),
        other => other,
    };
    std::fs::create_dir_all(to).map_err(closed)?;
    home::can_write(to).map_err(closed)?;
    let _alone = Alone::in_folder(to).ok_or(Trouble::Running)?;
    let program = to.join(PROGRAM);
    // (the installed one, started again to change its entries)
    if !same(own, &program) {
        let data = if wish.portable { to.join(home::PORTABLE) } else { home::usual() };
        let mut later = Later::read(&data);
        copy(own, &program, &mut later, tell)?;
        for name in LIBRARY {
            let from = own.with_file_name(name);
            if from.is_file() {
                copy(&from, &to.join(name), &mut later, &|_| {})?;
            }
        }
        later.write();
    }
    for (name, text) in papers() {
        wusel_files::replace(&to.join(name), &text)?;
    }
    if wish.portable {
        std::fs::create_dir_all(to.join(home::PORTABLE))?;
        return Ok(program);
    }
    // (whoever has one already, here or in another folder, may never have been asked about the desktop)
    let known = Installed::read(to).or_else(installed);
    let decided = wish.on_desktop || known.is_none_or(|k| k.desktop_decided || k.on_desktop);
    let before = Installed::read(to).unwrap_or_default();
    let mut now = Installed { version: version.into(), in_menu: wish.in_menu, on_desktop: wish.on_desktop, desktop_decided: decided, folder: to.into(), ..before.clone() };
    now.entries = system::entries(&now);
    for old in before.entries.iter().filter(|e| !now.entries.contains(e)) {
        _ = delete(old);
    }
    // (written first: whatever is told to the system can be taken back)
    now.write()?;
    system::sign_up(&now)?;
    Ok(program)
}

/// At every start of the program: an update has changed what the system says about it.
pub fn refresh(version: &str) {
    let Some(mut now) = home::program_folder().as_deref().and_then(Installed::read).filter(|i| i.version != version) else { return };
    now.version = version.into();
    let new = system::renewed(&now);
    now.entries.extend(new.into_iter().filter(|e| !now.entries.contains(e)).collect::<Vec<_>>());
    if let Err(e) = now.write().and_then(|()| system::sign_up(&now)) {
        log::warn!("{MARK}: {e}");
    }
}

/// Somebody has said whether the program in this folder is to have an icon on the desktop. The
/// answer is kept, also if there can be none.
pub fn decide_desktop(folder: &Path, on: bool) -> std::io::Result<()> {
    let mut now = Installed::read(folder).ok_or(ErrorKind::NotFound)?;
    now.desktop_decided = true;
    let icon = if on && !now.on_desktop { system::on_desktop(&now) } else { None };
    let failed = on && !now.on_desktop && icon.is_none();
    now.on_desktop |= icon.is_some();
    now.entries.extend(icon.filter(|i| !now.entries.contains(i)));
    now.write()?;
    if failed { Err(std::io::Error::other("no icon on the desktop")) } else { Ok(()) }
}

/// Whoever has installed it without a window has said it with an argument.
pub fn note_decided(folder: &Path) -> std::io::Result<()> {
    let mut now = Installed::read(folder).ok_or(ErrorKind::NotFound)?;
    now.desktop_decided = true;
    now.write()
}

/// An update has put these files there, as seen from the folder.
pub fn note_files(folder: &Path, new: &[PathBuf]) {
    let Some(mut now) = Installed::read(folder) else { return };
    let before = now.files.len();
    now.files.extend(new.iter().filter(|f| !known(f)).cloned().collect::<Vec<_>>());
    now.files.sort();
    now.files.dedup();
    if now.files.len() != before
        && let Err(e) = now.write()
    {
        log::warn!("{MARK}: {e}");
    }
}

fn known(file: &Path) -> bool {
    ours().any(|n| Path::new(n) == file)
}

/// The names of all files we put into the folder.
fn ours() -> impl Iterator<Item = &'static str> {
    [PROGRAM, MARK].into_iter().chain(PAPERS.iter().map(|p| p.0)).chain(LIBRARY).chain(MORE)
}

/// What goes with the program, if somebody has said so. Its cache always does.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Goes {
    /// Everything of the player's in the folder for data: savegames and recordings, too.
    pub settings: bool,
    /// The copies of games that we have made, with what belongs to them.
    pub copies: bool,
}

impl Goes {
    pub const ALL: Goes = Goes { settings: true, copies: true };
}

/// Takes the program and its entries away, the cache, and what else `goes` from `data` ([`home::usual`]) and from the folders
/// with copies. Whatever is not ours stays where it is, and so do the games that somebody has installed.
/// True if this very program was the one: its file goes when it ends ([`leave`]).
pub fn remove(there: &Installed, data: &Path, goes: Goes) -> Result<bool, Trouble> {
    if is_running(there, data, 0) {
        return Err(Trouble::Running);
    }
    let own = take_program(there)?;
    for copies in places(there) {
        _ = carry::clear(&copies, &|_| false);
        for (copy, _) in carry::all(&copies).iter().filter(|_| goes.copies) {
            if let Err(e) = carry::remove(&copies, copy) {
                log::warn!("{}: {e}", copy.display());
            }
        }
    }
    // (only if it is empty: what else is there is the player's)
    _ = std::fs::remove_dir(&there.folder);
    if data == home::usual() {
        let cache = home::usual_cache();
        if goes.settings { _ = std::fs::remove_dir_all(&cache) } else { drop_cache(&cache, data) }
        _ = cache.parent().map(std::fs::remove_dir);
    }
    if goes.settings { remove_all(data)? } else { tidy(data) }
    Ok(own)
}

/// Where it may have put copies of games.
fn places(there: &Installed) -> [PathBuf; 2] {
    [there.folder.join("games"), home::usual_copies()]
}

/// The copies that [`remove`] can take with it. (Not those that somebody else has made: they stay.)
pub fn copies_of(there: &Installed) -> Vec<(PathBuf, carry::Origin)> {
    let [beside, usual] = places(there);
    let second = Some(&usual).filter(|u| **u != beside).map(|u| carry::all(u)).unwrap_or_default();
    carry::all(&beside).into_iter().chain(second).filter(|(_, o)| o.made).collect()
}

/// Takes the installed program away while another one goes on with the same `data`, the one that
/// asks for it: nothing of that is touched. `turn`: which of the running ones that is
/// ([`home::instance`]).
pub fn remove_second(there: &Installed, data: &Path, turn: usize) -> Result<(), Trouble> {
    if is_running(there, data, turn) || std::env::current_exe().is_ok_and(|e| same(&e, &there.program())) {
        return Err(Trouble::Running);
    }
    take_program(there)?;
    _ = std::fs::remove_dir(&there.folder);
    Ok(())
}

/// The program's files and entries, and nothing else. True if it is this very program.
fn take_program(there: &Installed) -> Result<bool, Trouble> {
    home::can_write(&there.folder).map_err(|e| Trouble::Closed(there.folder.clone(), e))?;
    for entry in &there.entries {
        _ = delete(entry);
    }
    system::sign_off();
    let own = std::env::current_exe().is_ok_and(|e| same(&e, &there.program()));
    let program = Path::new(PROGRAM);
    let files = ours().map(PathBuf::from).chain(there.files.iter().cloned()).filter(|f| !own || f != program);
    for file in files.filter(|f| f.components().all(|c| matches!(c, std::path::Component::Normal(_)))) {
        if delete(&there.folder.join(&file)).is_ok()
            && let Some(inside) = file.parent().filter(|p| !p.as_os_str().is_empty())
        {
            _ = std::fs::remove_dir(there.folder.join(inside));
        }
    }
    aside::sweep(&there.folder);
    Ok(own)
}

/// Takes a program away that was only unpacked somewhere, with what came beside it. Whatever else
/// lies in its folder stays, and so does the folder then.
pub fn take_away(folder: &Path) -> Result<(), Trouble> {
    home::can_write(folder).map_err(|e| Trouble::Closed(folder.into(), e))?;
    // (the program first: one that runs cannot be deleted everywhere, and then all of it stays)
    ours().try_for_each(|name| delete(&folder.join(name)))?;
    aside::sweep(folder);
    _ = std::fs::remove_dir(folder);
    Ok(())
}

/// Bytes of the program in this folder and what came beside it. Never with the games in it: they have a line of their own wherever
/// this is shown.
pub fn size(folder: &Path) -> u64 {
    ours().filter_map(|name| std::fs::metadata(folder.join(name)).ok()).map(|m| m.len()).sum()
}

/// `but`: the one that asks, among those that run with this `data` (0: it is none of them).
fn is_running(there: &Installed, data: &Path, but: usize) -> bool {
    let taken = |n: usize| {
        let place = data.join("running").join(n.to_string());
        place.is_file() && matches!(home::lock(&place), Lock::Taken)
    };
    // (with a folder for its data that we do not know)
    let own = std::env::current_exe().is_ok_and(|e| same(&e, &there.program()));
    let busy = || cfg!(windows) && !own && there.program().is_file() && File::options().append(true).open(there.program()).is_err();
    (1..=9).any(|n| n != but && taken(n)) || busy()
}

/// Everything of the player's. Only from the folder that has our name, and no game that somebody
/// has put there: our copies are gone already.
fn remove_all(data: &Path) -> Result<(), Trouble> {
    if data.file_name().is_none_or(|n| n != "wusel-engine") {
        return Ok(());
    }
    for path in std::fs::read_dir(data).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| !p.ends_with("games")) {
        if path.is_dir() && !path.is_symlink() { std::fs::remove_dir_all(path)? } else { std::fs::remove_file(path)? }
    }
    _ = std::fs::remove_dir(data);
    Ok(())
}

/// In the folder for data: what the editor of maps has saved by itself. Whoever has not saved a map yet has it only here, so it
/// is no cache.
pub const MAP_COPIES: &str = "map-copies";

/// In a folder for data: what people have made or fetched, besides the settings.
pub const MADE: [&str; 5] = ["saves", "replays", "maps", "library", MAP_COPIES];

/// They lay in the cache for a while: now they are in `data`, and none is lost.
pub fn maps_out(cache: &Path, data: &Path) -> std::io::Result<()> {
    let (old, to) = (cache.join(MAP_COPIES), data.join(MAP_COPIES));
    if !std::fs::symlink_metadata(&old).is_ok_and(|m| m.is_dir()) {
        return Ok(());
    }
    std::fs::create_dir_all(data)?;
    if !to.exists() && wusel_files::rename(&old, &to).is_ok() {
        return Ok(());
    }
    Plan::new(&old, &["".into()]).bring(&to, true, &Watch::default())?;
    std::fs::remove_dir_all(old)
}

/// It goes, but no map that somebody has not saved yet.
fn drop_cache(cache: &Path, data: &Path) {
    match maps_out(cache, data) {
        Ok(()) => _ = std::fs::remove_dir_all(cache),
        Err(e) => log::warn!("{} stays: {e}", cache.display()),
    }
}

/// What is made again by itself. (Up to 0.5 there were two caches.)
const AGAIN: [&str; 4] = ["lib-cache", "handed", "running", "updates"];

fn tidy(data: &Path) {
    drop_cache(&data.join("cache"), data);
    for folder in AGAIN {
        _ = std::fs::remove_dir_all(data.join(folder));
    }
    // (only if it is empty)
    _ = std::fs::remove_dir(data.join(MAP_COPIES));
    // other releases go, what was made with them stays
    for release in std::fs::read_dir(data.join("releases")).into_iter().flatten().flatten().map(|e| e.path()) {
        for part in ["program", "new"] {
            _ = std::fs::remove_dir_all(release.join(part));
        }
        if !MADE.iter().any(|f| has_files(&release.join("home").join(f))) {
            _ = std::fs::remove_dir_all(release);
        }
    }
    _ = std::fs::remove_dir(data.join("releases"));
    _ = std::fs::remove_dir(data);
}

fn has_files(folder: &Path) -> bool {
    std::fs::read_dir(folder).into_iter().flatten().flatten().any(|e| !e.path().is_dir() || has_files(&e.path()))
}

fn same(a: &Path, b: &Path) -> bool {
    a.canonicalize().is_ok_and(|a| b.canonicalize().is_ok_and(|b| a == b))
}

/// As the editors of this system like it.
fn paper(text: &str) -> Vec<u8> {
    if cfg!(windows) { format!("\u{feff}{}", text.replace("\r\n", "\n").replace('\n', "\r\n")).into_bytes() } else { text.into() }
}

fn copy(from: &Path, to: &Path, later: &mut Later, tell: &dyn Fn(f32)) -> std::io::Result<()> {
    let new = aside::part(to);
    let work = || {
        let (mut from, mut file) = (File::open(from)?, File::create(&new)?);
        let all = from.metadata()?.len().max(1);
        let (mut block, mut done) = (vec![0; 1 << 20], 0);
        loop {
            let n = from.read(&mut block)?;
            if n == 0 {
                break;
            }
            file.write_all(&block[..n])?;
            done += n as u64;
            // (the entries come after it)
            tell(done as f32 / all as f32 * 0.95);
        }
        file.sync_all()
    };
    work().inspect_err(|_| _ = std::fs::remove_file(&new))?;
    #[cfg(unix)]
    std::fs::set_permissions(&new, std::os::unix::fs::PermissionsExt::from_mode(0o755))?;
    let old = aside(to)?;
    if let Err(e) = swap(&new, to) {
        _ = old.as_ref().map(|old| swap(old, to));
        _ = delete(&new);
        return Err(e);
    }
    later.0.extend(old.filter(|o| std::fs::remove_file(o).is_err()));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::near;

    #[test]
    fn a_folder_that_lies_too_deep() {
        assert_eq!(near(r"D:\Spiele\Wusel Engine"), None);
        let deep = format!(r"D:\{}\Wusel Engine", "sehr tief".repeat(12));
        assert_eq!(near(&deep).as_deref(), Some(r"D:\Wusel Engine"));
        // (nobody knows a better one on another computer)
        assert_eq!(near(&deep.replace("D:", r"\\haus")), None);
    }
}
