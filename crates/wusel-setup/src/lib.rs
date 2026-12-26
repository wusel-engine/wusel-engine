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

pub use aside::{Alone, Later, aside, delete};
pub use system::{leave, usual_folder, was_last};
#[cfg(not(windows))]
pub use system::NAME;

use serde::{Deserialize, Serialize};
use std::fs::File;
use std::io::{ErrorKind, Read, Write};
use std::path::{Path, PathBuf};
use wusel_files::carry;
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
/// What updates and older releases bring besides.
const MORE: [&str; 5] = ["wusel-tool", "wusel-tool.exe", "wusel-engine-setup", "README.md", "update.lock"];

/// Written beside a program that was installed, not into a folder with everything in it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Installed {
    pub version: String,
    pub in_menu: bool,
    pub on_desktop: bool,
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
        later.write();
    }
    for (name, text) in papers() {
        wusel_files::replace(&to.join(name), &text)?;
    }
    if wish.portable {
        std::fs::create_dir_all(to.join(home::PORTABLE))?;
        return Ok(program);
    }
    let before = Installed::read(to).unwrap_or_default();
    let mut now = Installed { version: version.into(), in_menu: wish.in_menu, on_desktop: wish.on_desktop, folder: to.into(), ..before.clone() };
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
    if let Err(e) = now.write().and_then(|()| system::sign_up(&now)) {
        log::warn!("{MARK}: {e}");
    }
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
    [PROGRAM, MARK].into_iter().chain(PAPERS.iter().map(|p| p.0)).chain(MORE)
}

/// Takes the program and its entries away; with `all` also everything of the player's that lies in
/// `data` ([`home::usual`]). Without, what can be made again goes from there, and no more.
/// True if this very program was the one: its file goes when it ends ([`leave`]).
pub fn remove(there: &Installed, data: &Path, all: bool) -> Result<bool, Trouble> {
    if is_running(there, data) {
        return Err(Trouble::Running);
    }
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
    for copies in [there.folder.join("games"), home::usual_copies()] {
        _ = carry::clear(&copies);
        for (copy, _) in carry::all(&copies).iter().filter(|_| all) {
            _ = carry::remove(&copies, copy);
        }
    }
    // (only if it is empty: what else is there is the player's)
    _ = std::fs::remove_dir(&there.folder);
    if all { remove_all(data)? } else { tidy(data) }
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

/// Bytes of the program in this folder and what came beside it.
pub fn size(folder: &Path) -> u64 {
    ours().filter_map(|name| std::fs::metadata(folder.join(name)).ok()).map(|m| m.len()).sum()
}

fn is_running(there: &Installed, data: &Path) -> bool {
    let taken = |n: usize| {
        let place = data.join("running").join(n.to_string());
        place.is_file() && matches!(home::lock(&place), Lock::Taken)
    };
    // (with a folder for its data that we do not know)
    let own = std::env::current_exe().is_ok_and(|e| same(&e, &there.program()));
    let busy = || cfg!(windows) && !own && there.program().is_file() && File::options().append(true).open(there.program()).is_err();
    (1..=9).any(taken) || busy()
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

/// What is made again by itself.
const CACHES: [&str; 6] = ["cache", "lib-cache", "map-copies", "handed", "running", "updates"];

fn tidy(data: &Path) {
    for folder in CACHES {
        _ = std::fs::remove_dir_all(data.join(folder));
    }
    // other releases go, savegames that were made with them stay
    for release in std::fs::read_dir(data.join("releases")).into_iter().flatten().flatten().map(|e| e.path()) {
        for part in ["program", "new"] {
            _ = std::fs::remove_dir_all(release.join(part));
        }
        if !["saves", "replays"].iter().any(|f| has_files(&release.join("home").join(f))) {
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
    let new = to.with_extension("part");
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
    if let Err(e) = wusel_files::rename(&new, to) {
        _ = old.as_ref().map(|old| std::fs::rename(old, to));
        _ = std::fs::remove_file(&new);
        return Err(e);
    }
    later.0.extend(old.filter(|o| std::fs::remove_file(o).is_err()));
    Ok(())
}
