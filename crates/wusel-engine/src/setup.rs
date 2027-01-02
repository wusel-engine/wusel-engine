// SPDX-License-Identifier: GPL-3.0-or-later

//! The program as its own setup: the same file under a name with `-setup` in it (or started with
//! `--setup`) begins with the page `setup` of the menu. It copies itself to its place and starts
//! from there; the pages about the games and the first questions follow as at every first start.
//! What it does to the computer is in `wusel_setup`, the page in `wusel_menu`.
//!
//! Without a window, for administrators and tests:
//!
//! ```text
//! wusel-engine-<version>-setup --silent [--to <folder>] [--portable] [--no-menu] [--desktop]
//! wusel-engine --uninstall --silent [--all]
//! ```
//!
//! It puts itself in the start menu, and on the desktop only if somebody wants that. Over an older
//! one the entries stay as they are (`--menu`, `--no-desktop` … change that). A newer one that is
//! there already stays (`--older`: it goes back to this version). Who has an older one without the
//! icon, and has never said anything about it, is asked once by the menu ([`asks_desktop`]).
//!
//! With a window it looks for the newest release while people read, and offers that one instead of
//! itself: it is loaded, checked like an update, and installs itself (as above, without a window).
//! Where that does not work out, this one is installed.
//!
//! Until somebody has decided, nothing is written to the usual place: this program keeps its own
//! data in a temporary folder.

use crate::settings;
use crate::updater::{self, Package, VERSION};
use anyhow::{Context, Result};
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};
use wusel_formats::home;
use wusel_match::GameId;
use wusel_menu::world::Installing;
use wusel_setup::{Goes, Installed, Trouble, Wish};

/// What the installed program is started with for the first time, and this one when somebody
/// wants to play without installing anything.
const AFTER: &str = "--after-setup";

#[derive(Clone, Copy, Debug, PartialEq)]
enum Mode {
    Install,
    Remove,
}

/// Our arguments: how many words they are.
pub fn own_arg(name: &str) -> Option<usize> {
    match name {
        "--setup" | AFTER | wusel_setup::REMOVE | "--silent" | "--portable" | "--menu" | "--no-menu" | "--desktop" | "--no-desktop" | "--older" | "--all" => Some(1),
        "--to" => Some(2),
        _ => None,
    }
}

fn has(name: &str) -> bool {
    std::env::args_os().skip(1).any(|a| a == name)
}

fn mode() -> Option<Mode> {
    static MODE: OnceLock<Option<Mode>> = OnceLock::new();
    let find = || match () {
        _ if cfg!(target_os = "android") || cfg!(target_os = "macos") || has(AFTER) => None,
        // (a launcher does all of this)
        _ if crate::platform::get().manages_updates() => None,
        _ if has(wusel_setup::REMOVE) => Some(Mode::Remove),
        _ if has("--setup") || is_setup_file() || is_passing() => Some(Mode::Install),
        _ => None,
    };
    *MODE.get_or_init(find)
}

/// Whether the options offer it: on a computer, and not if it is installed or in others' care.
pub fn can_install() -> bool {
    let platform = crate::platform::get();
    let own = home::program_folder().filter(|_| cfg!(any(windows, target_os = "linux")) && variable("WUSEL_HOME").is_none());
    // (an AppImage is where somebody wants it already, and `desktop.rs` puts it in the menu)
    let free = platform.can_keep_beside() && !platform.manages_updates() && crate::releases::beside().is_none() && home::image().is_none();
    free && !wanted() && own.is_some_and(|p| !p.join(home::INSTALLED).exists())
}

/// Begins again, now with the page for it.
pub fn again() -> std::io::Result<()> {
    home::leave();
    home::command(&home::program()?).arg("--setup").spawn().map(|_| ())
}

/// Started for the first time from where browsers put what they load, or (Windows does that with a
/// ZIP that nobody has unpacked) from a temporary folder: somebody has to say once where the
/// program is to live. Never with an argument, and never where others look after the program or
/// where it is an AppImage, which people start from anywhere.
fn is_passing() -> bool {
    let plain = home::image().is_none() && std::env::args_os().len() < 2 && ["WUSEL_HOME", "WUSEL_PAGES"].iter().all(|v| variable(v).is_none());
    let Some(program) = home::program_folder().filter(|_| plain && crate::platform::get().can_keep_beside()) else { return false };
    let settled = program.join(home::PORTABLE).exists() || program.join(home::INSTALLED).exists() || crate::releases::beside().is_some();
    !settled && !home::usual().join("settings.cfg").exists() && passes(&program, &std::env::temp_dir())
}

/// Whether what lies here is tidied up now and then.
fn passes(folder: &Path, temporary: &Path) -> bool {
    let downloads = |c: Component| c.as_os_str().to_str().is_some_and(|n| ["download", "downloads"].iter().any(|d| n.eq_ignore_ascii_case(d)));
    folder.starts_with(temporary) || folder.components().any(downloads) || crate::home::sources::downloads().is_some_and(|d| folder.starts_with(d))
}

/// What is known about the newest release.
#[derive(Clone)]
enum Newest {
    /// It is being asked for, since then.
    Asked(Instant),
    /// This is the newest, or nobody can say.
    This,
    Other(Arc<Newer>),
}

/// A newer version than this one.
pub struct Newer {
    pub version: String,
    package: Package,
}

static NEWEST: Mutex<Newest> = Mutex::new(Newest::This);

/// So long somebody who has pressed the button waits for the answer.
const PATIENCE: Duration = Duration::from_secs(3);

/// Asks for the newest release, beside whatever people do.
fn look_for_newest() {
    if !updater::is_built_in() {
        return;
    }
    *NEWEST.lock().unwrap() = Newest::Asked(Instant::now());
    std::thread::spawn(|| {
        let found = updater::newest().unwrap_or_else(|e| {
            log::info!("the newest version: {e:#}");
            None
        });
        *NEWEST.lock().unwrap() = found.map_or(Newest::This, |(version, package)| Newest::Other(Arc::new(Newer { version, package })));
    });
}

/// The newer version, as far as it is known, and how many bytes it has.
pub fn newest() -> Option<(String, u64)> {
    match &*NEWEST.lock().unwrap() {
        Newest::Other(n) => Some((n.version.clone(), n.package.size)),
        _ => None,
    }
}

/// The same for whoever needs it now: waits for the answer, but not for long.
pub fn newer() -> Option<Arc<Newer>> {
    loop {
        match NEWEST.lock().unwrap().clone() {
            Newest::Asked(since) if since.elapsed() < PATIENCE => {}
            Newest::Other(n) => return Some(n),
            _ => return None,
        }
        std::thread::sleep(Duration::from_millis(30));
    }
}

/// Whether this start is about installing.
pub fn wanted() -> bool {
    mode().is_some()
}

/// Whether it is the first start after it.
pub fn is_done() -> bool {
    has(AFTER)
}

/// Whether this is the file that people download to install the program, whatever it does now.
/// It lies among other downloads: nothing may be put beside it.
pub fn is_setup_file() -> bool {
    let stem = |p: PathBuf| p.file_stem().and_then(|s| s.to_str()).is_some_and(is_setup);
    // (a link has a name of its own, which only the first argument knows)
    std::env::current_exe().is_ok_and(stem) || std::env::args_os().next().is_some_and(|a| stem(a.into()))
}

/// `wusel-engine-0.5.1300-setup (1)`: a browser adds a number.
fn is_setup(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    name.starts_with("wusel-engine") && name.contains("-setup")
}

/// The settings as they were when this program began: what is chosen here goes to where the
/// program will look for them.
static BEFORE: OnceLock<String> = OnceLock::new();

/// Right at the start. True if everything is done and the program is to end.
pub fn begin() -> Result<bool> {
    if wusel_setup::was_last() {
        return Ok(true);
    }
    let Some(mode) = mode() else {
        wusel_setup::refresh(VERSION);
        return Ok(false);
    };
    if has("--silent") {
        silent(mode)?;
        return Ok(true);
    }
    let usual = crate::paths::text_of(&normal_home().join("settings.cfg"));
    let own = temporary();
    tidy_up();
    std::fs::create_dir_all(&own).with_context(|| own.display().to_string())?;
    if !usual.is_empty() {
        std::fs::write(own.join("settings.cfg"), &usual)?;
    }
    _ = BEFORE.set(usual);
    home::set_rule(home::Rule::Here(own));
    if mode == Mode::Install {
        look_for_newest();
    }
    Ok(false)
}

const TEMPORARY: &str = "wusel-engine-setup-";
/// A newer version that somebody only wants to try is unpacked there.
const TRIED: &str = "wusel-engine-try-";

fn temporary() -> PathBuf {
    std::env::temp_dir().join(format!("{TEMPORARY}{}", std::process::id()))
}

/// Folders of earlier ones that nobody uses any more.
fn tidy_up() {
    for folder in std::fs::read_dir(std::env::temp_dir()).into_iter().flatten().flatten() {
        let ours = folder.file_name().to_str().is_some_and(|n| n.starts_with(TEMPORARY));
        let turn = folder.path().join("running").join("1");
        // (what was tried another time: a program that still runs cannot be deleted everywhere)
        if folder.file_name().to_str().is_some_and(|n| n.starts_with(TRIED)) {
            _ = std::fs::remove_dir_all(folder.path());
        }
        if ours && turn.is_file() && !matches!(home::lock(&turn), home::Lock::Taken) {
            _ = std::fs::remove_dir_all(folder.path());
        }
    }
}

/// At the very end.
pub fn end() {
    if BEFORE.get().is_some() {
        home::leave();
        _ = std::fs::remove_dir_all(temporary());
    }
}

/// Where this program keeps its things when it is not a setup.
fn normal_home() -> PathBuf {
    let beside = home::program_folder().map(|p| p.join(home::PORTABLE)).filter(|p| p.is_dir() && home::can_write(p).is_ok());
    std::env::var_os("WUSEL_HOME").filter(|h| !h.is_empty()).map(PathBuf::from).or(beside).unwrap_or_else(home::usual)
}

/// What the page begins with.
pub fn state() -> Installing {
    let shown = |p: &Path| p.display().to_string();
    let there = wusel_setup::installed();
    let folder = there.as_ref().map(|t| t.folder.clone()).or_else(wanted_folder).unwrap_or_else(wusel_setup::usual_folder);
    let (in_menu, on_desktop) = entries(there.as_ref());
    let copies = there.as_ref().map(wusel_setup::copies_of).unwrap_or_default();
    // (what was loaded can be loaded again)
    let lost = |g: &GameId| copies.iter().any(|(c, o)| g.is_in(c) && !o.from.is_dir());
    let only: Vec<String> = GameId::ALL.into_iter().filter(lost).map(|g| g.title().into()).collect();
    Installing {
        program: there.as_ref().map_or(0, |t| wusel_setup::size(&t.folder)),
        copies: copies.iter().map(|c| c.1.bytes).sum(),
        drops_copies: !copies.is_empty() && only.is_empty(),
        only,
        shorter: there.is_none().then(|| wusel_setup::shorter(&folder)).flatten().as_deref().map(shown),
        folder: shown(&folder),
        in_menu: Some(in_menu),
        // (where a desktop shows icons at all, it wants to be asked about each)
        on_desktop: cfg!(windows).then_some(on_desktop),
        installed: there.map(|t| t.version),
        removing: mode() == Some(Mode::Remove),
        passing: is_passing(),
        newest: newest(),
        ..Installing::default()
    }
}

/// Whether it is in the start menu and on the desktop, or would be put there: in both.
fn entries(there: Option<&Installed>) -> (bool, bool) {
    there.map_or((true, cfg!(windows)), |t| (t.in_menu, t.on_desktop))
}

/// The installed program that is running, if nobody has ever said whether it is to have an icon on
/// the desktop. Not where everything is in one folder, or where a launcher looks after the program.
pub fn asks_desktop() -> Option<PathBuf> {
    let ours = cfg!(windows) && !wanted() && !home::is_portable() && !crate::platform::get().manages_updates() && crate::releases::beside().is_none();
    let there = Installed::read(&home::program_folder().filter(|_| ours)?)?;
    is_open(&there).then_some(there.folder)
}

fn is_open(there: &Installed) -> bool {
    !there.on_desktop && !there.desktop_decided
}

/// `--to <folder>`
fn wanted_folder() -> Option<PathBuf> {
    std::env::args_os().skip_while(|a| a != "--to").nth(1).filter(|f| !f.is_empty()).map(PathBuf::from)
}

/// On the stick that the setup lies on, and where somebody has unpacked the ZIP. From anywhere else (say, the downloads, which are tidied
/// up now and then) into the folder of the player.
fn portable_folder() -> PathBuf {
    let own = variable(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).unwrap_or_default();
    let unpacked = |p: &PathBuf| !is_setup_file() && p.join("NOTICE.md").is_file() && !p.starts_with(std::env::temp_dir());
    let beside = home::program_folder().filter(|p| unpacked(p) || !same_drive(p, &own));
    wusel_setup::in_folder(&beside.unwrap_or(own))
}

fn same_drive(a: &Path, b: &Path) -> bool {
    if cfg!(windows) { a.components().next() == b.components().next() } else { a.starts_with(b) || !a.starts_with("/media") && !a.starts_with("/run/media") }
}

fn variable(name: &str) -> Option<PathBuf> {
    std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from)
}

/// Puts the program there, or `newer` instead; the program and its version.
pub fn install(wish: &Wish, newer: Option<&Newer>, tell: &dyn Fn(f32)) -> Result<(PathBuf, String), Trouble> {
    let other = newer.and_then(|n| match let_it_install(n, wish, tell) {
        Ok(program) => Some((program, n.version.clone())),
        Err(e) => {
            log::warn!("{} does not install itself, so this one does: {e:#}", n.version);
            None
        }
    });
    let done = match other {
        Some(done) => done,
        None => (wusel_setup::install(wish, VERSION, tell)?, VERSION.into()),
    };
    log::info!("installed {} in {}", done.1, wish.folder.display());
    Ok(done)
}

/// Loads a newer version into this folder; its program.
fn unpacked(newer: &Newer, to: &Path, tell: &dyn Fn(f32)) -> Result<PathBuf> {
    _ = std::fs::remove_dir_all(to);
    std::fs::create_dir_all(to)?;
    let file = newer.package.fetch(to, &mut |part| {
        tell(part * 0.8);
        true
    })?;
    updater::unpack(&file, &to.join("program"))?;
    _ = std::fs::remove_file(file);
    let program = updater::walk(&to.join("program")).into_iter().find(|f| f.file_name().is_some_and(|n| n == wusel_setup::PROGRAM));
    program.context("there is no program in the package")
}

/// A newer version installs itself as it is wanted here: it knows best what belongs to it.
fn let_it_install(newer: &Newer, wish: &Wish, tell: &dyn Fn(f32)) -> Result<PathBuf> {
    let own = crate::paths::user_dir().join("newer");
    let program = unpacked(newer, &own, tell)?;
    tell(0.85);
    let flags = |on: bool, yes, no| if on { yes } else { no };
    let folder = std::path::absolute(&wish.folder)?;
    let mut c = home::command(&program);
    c.args(["--setup", "--silent", "--to"]).arg(&folder);
    if wish.portable {
        c.arg("--portable");
    } else {
        c.arg(flags(wish.in_menu, "--menu", "--no-menu"));
        // (as it is already: nobody has decided anything about it)
        if wish.on_desktop != entries(wusel_setup::installed().as_ref()).1 {
            c.arg(flags(wish.on_desktop, "--desktop", "--no-desktop"));
        }
    }
    let end = c.status()?;
    _ = std::fs::remove_dir_all(&own);
    let program = folder.join(wusel_setup::PROGRAM);
    anyhow::ensure!(end.success() && program.is_file(), "it ended with {end}");
    tell(1.0);
    Ok(program)
}

/// Where the program that is installed like this keeps its things.
pub fn data_of(wish: &Wish) -> PathBuf {
    if wish.portable { wish.folder.join(home::PORTABLE) } else { home::usual() }
}

/// What was chosen here goes to where the program will look for it. It can be done again.
/// `afresh`: of what was chosen before only the folders of the games come along.
pub fn hand_on(to: &Path, afresh: bool) {
    let Some(before) = BEFORE.get() else { return };
    let now = crate::paths::text_of(&crate::paths::user_dir().join("settings.cfg"));
    if !now.is_empty() {
        settings::hand_on(&to.join("settings.cfg"), before, &if afresh { changed(before, &now) } else { now });
    }
}

/// Only what is not from before, and the games' folders.
fn changed(before: &str, now: &str) -> String {
    let old: Vec<&str> = before.lines().map(str::trim).collect();
    let new = |l: &&str| l.starts_with('#') || l.starts_with("folder_") || !old.contains(&l.trim());
    now.lines().filter(new).map(|l| format!("{l}\n")).collect()
}

/// Starts the installed program, or this one without its setup. This one is to end then. `tried`:
/// it is not installed, and nobody has told it yet what was chosen here.
pub fn start(program: Option<&Path>, tried: bool) -> std::io::Result<()> {
    let own = home::program()?;
    if tried {
        hand_on(&if program.is_some() { home::usual() } else { normal_home() }, false);
    }
    let program = program.unwrap_or(&own);
    home::leave();
    home::command(program).arg(AFTER).current_dir(program.parent().unwrap_or(program)).spawn().map(|_| ())
}

/// Takes the installed program away. If it is this one, the last of it goes when it ends.
pub fn remove(goes: Goes) -> Result<(), Trouble> {
    let there = wusel_setup::installed().ok_or_else(|| Trouble::Other(std::io::ErrorKind::NotFound.into()))?;
    log::info!("removing the program in {}: {goes:?}", there.folder.display());
    let own = wusel_setup::remove(&there, &home::usual(), goes)?;
    if goes.settings {
        crate::whereabouts::drop_launcher_saves();
    }
    if own {
        wusel_setup::leave(&there.folder)?;
    }
    Ok(())
}

/// What went wrong, for the player.
pub fn words(e: &Trouble) -> String {
    match e {
        Trouble::Running => tr!("setup-running"),
        Trouble::Closed(folder, e) => {
            log::warn!("{}: {e}", folder.display());
            tr!("setup-closed", folder = folder.display().to_string().as_str())
        }
        Trouble::Full => tr!("setup-full"),
        Trouble::Other(e) => e.to_string(),
    }
}

fn silent(mode: Mode) -> Result<()> {
    if mode == Mode::Remove {
        remove(if has("--all") { Goes::ALL } else { Goes::default() })?;
        println!("removed");
        return Ok(());
    }
    let portable = has("--portable");
    let there = wusel_setup::installed().filter(|_| !portable);
    // (an old file that somebody has kept: what is there is better)
    if let Some(there) = there.as_ref().filter(|t| updater::newer(&t.version, VERSION) && !has("--older") && wanted_folder().is_none()) {
        println!("{} is there already, which is newer than {VERSION} (--older: go back)", there.version);
        return Ok(());
    }
    let (in_menu, on_desktop) = entries(there.as_ref());
    let usual = || if portable { portable_folder() } else { there.map_or_else(wusel_setup::usual_folder, |t| t.folder) };
    let folder = wanted_folder().unwrap_or_else(usual);
    let (in_menu, on_desktop) = ((in_menu || has("--menu")) && !has("--no-menu"), (on_desktop || has("--desktop")) && !has("--no-desktop"));
    let (program, _) = install(&Wish { folder, portable, in_menu, on_desktop }, None, &|_| {})?;
    if !portable && (has("--desktop") || has("--no-desktop")) {
        wusel_setup::note_decided(program.parent().unwrap_or(&program))?;
    }
    println!("installed {VERSION}: {}", program.display());
    Ok(())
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

    #[test]
    fn asked_about_the_desktop_once() {
        let there = |on_desktop, decided| {
            let mut i = Installed::default();
            (i.on_desktop, i.desktop_decided) = (on_desktop, decided);
            is_open(&i)
        };
        assert_eq!([there(false, false), there(true, false), there(false, true), there(true, true)], [true, false, false, false]);
    }

    /// Whoever begins afresh keeps nothing of the old settings but where the games are.
    #[test]
    fn afresh() {
        let before = "language = ru\nvolume = 20\nfolder_s2 = /games/II\n";
        let now = "# Wusel Engine\nlanguage = de\nvolume = 20\nfolder_s2 = /games/II\nfolder_s4 = /games/IV\n";
        assert_eq!(changed(before, now), "# Wusel Engine\nlanguage = de\nfolder_s2 = /games/II\nfolder_s4 = /games/IV\n");
    }

    #[test]
    fn where_nothing_stays() {
        let at = |folder: &str| passes(Path::new(folder), Path::new("/var/tmp"));
        assert!(at("/home/anna/Downloads/wusel-engine-0.5.1300-linux") && at("/data/download") && at("/var/tmp/Temp1_wusel.zip"));
        assert!(!at("/home/anna/Spiele/Wusel Engine") && !at("/opt/Downloads of Anna"));
    }
}
