// SPDX-License-Identifier: GPL-3.0-or-later

//! Where everything of ours is kept: settings, savegames, replays, downloads,
//! caches. One rule for all crates, in this order:
//!
//! 1. `WUSEL_HOME` (`--home <folder>` sets it),
//! 2. a folder named `portable` beside the program (macOS: beside the .app; an AppImage: beside
//!    that file),
//! 3. the usual place of the system for the data of a program.
//!
//! Games are only read, wherever they are.

use std::fs::{File, TryLockError};
use std::path::{Component, Path, PathBuf};
use std::sync::{Mutex, OnceLock, PoisonError};

/// Whoever makes a folder of this name beside the program keeps everything there.
pub const PORTABLE: &str = "portable";

/// Written beside a program that was installed (`wusel-setup`).
pub const INSTALLED: &str = "installed.json";

/// What a launcher may have to say about it, before anybody asks for [`folder`].
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Rule {
    /// As above.
    #[default]
    Beside,
    /// A `portable` beside the program is not ours: the program lies in a launcher's own folder.
    Usual,
    /// Here, unless `WUSEL_HOME` says something else.
    Here(PathBuf),
}

static RULE: Mutex<Rule> = Mutex::new(Rule::Beside);

pub fn set_rule(rule: Rule) {
    *RULE.lock().unwrap_or_else(PoisonError::into_inner) = rule;
}

/// Everything is kept in here.
pub fn folder() -> PathBuf {
    if let Some(h) = variable("WUSEL_HOME") {
        return h;
    }
    match RULE.lock().unwrap_or_else(PoisonError::into_inner).clone() {
        Rule::Beside => portable().unwrap_or_else(usual),
        Rule::Usual => usual(),
        Rule::Here(folder) => folder,
    }
}

/// Beside the program, if the folder is there and can be written to.
fn portable() -> Option<PathBuf> {
    static FOUND: OnceLock<Option<PathBuf>> = OnceLock::new();
    let find = || {
        let folder = program_folder()?.join(PORTABLE);
        if !folder.is_dir() {
            return None;
        }
        let why = can_write(&folder).err();
        if let Some(e) = &why {
            log::warn!("{} is there, but nothing can be written to it: {e}", folder.display());
        }
        why.is_none().then_some(folder)
    };
    FOUND.get_or_init(find).clone()
}

/// Whether everything lies in the folder [`PORTABLE`] beside the program.
pub fn is_portable() -> bool {
    program_folder().is_some_and(|p| p.join(PORTABLE) == folder())
}

/// Whether everything lies in or beside the folder of the program, whatever its
/// name is: people who move the one take the other along.
fn moves_along(program: &Path) -> bool {
    let all = folder();
    all != usual() && all.parent().is_some_and(|p| p == program || Some(p) == program.parent())
}

/// Where the system keeps the data of programs.
pub fn usual() -> PathBuf {
    if cfg!(windows) && let Some(a) = variable("APPDATA") {
        return a.join("wusel-engine");
    }
    if let Some(x) = variable("XDG_DATA_HOME") {
        return x.join("wusel-engine");
    }
    variable("HOME").map_or_else(|| "wusel-engine-data".into(), |h| h.join(".local/share/wusel-engine"))
}

fn variable(name: &str) -> Option<PathBuf> {
    std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from)
}

/// The AppImage that this program runs from: one file that somebody has put anywhere. The program
/// itself is somewhere in a folder that is there only as long as it runs, and never written to.
pub fn image() -> Option<PathBuf> {
    static FOUND: OnceLock<Option<PathBuf>> = OnceLock::new();
    let find = || image_of(&variable("APPIMAGE")?, &std::env::current_exe().ok()?.canonicalize().ok()?);
    FOUND.get_or_init(find).clone()
}

/// `exe` is in what has been unpacked from `file`. (Whatever an AppImage starts knows its name,
/// too, for example the terminal in which somebody starts an installed program.)
fn image_of(file: &Path, exe: &Path) -> Option<PathBuf> {
    let inside = exe.ends_with("usr/bin/wusel-engine") && exe.ancestors().nth(3)?.join("AppRun").exists();
    (cfg!(target_os = "linux") && inside && file.is_absolute() && file.is_file()).then(|| file.canonicalize().unwrap_or(file.into()))
}

/// Where the AppImage this runs from has been unpacked, on a system that cannot look into such a
/// file. Whatever does that should remove the folder in the end, but forgets it, and every version
/// gets one of its own.
pub fn unpacked() -> Option<PathBuf> {
    image()?;
    unpacked_of(&std::env::current_exe().ok()?).map(Path::to_path_buf)
}

fn unpacked_of(exe: &Path) -> Option<&Path> {
    exe.ancestors().nth(3).filter(|f| f.file_name().is_some_and(|n| n.to_string_lossy().starts_with("appimage_extracted_")))
}

/// The file that somebody starts to play: the AppImage, or this program.
pub fn program() -> std::io::Result<PathBuf> {
    image().map_or_else(std::env::current_exe, Ok)
}

/// Starts this program, or another one that may be an AppImage.
pub fn command(program: &Path) -> std::process::Command {
    let mut c = std::process::Command::new(program);
    // (where the system cannot show what is in such a file, it had to be unpacked: the next one, too)
    let unpacked = |exe: PathBuf| exe.ancestors().nth(3).and_then(Path::file_name).is_some_and(|n| !n.to_string_lossy().starts_with(".mount_"));
    if image().is_some() && std::env::current_exe().is_ok_and(unpacked) {
        c.env("APPIMAGE_EXTRACT_AND_RUN", "1");
    }
    c
}

/// The folder the program lies in; on macOS the one with the .app, for an AppImage the one with
/// that file. A phone has none.
pub fn program_folder() -> Option<PathBuf> {
    static FOUND: OnceLock<Option<PathBuf>> = OnceLock::new();
    let find = || {
        if cfg!(target_os = "android") {
            return None;
        }
        let exe = program().ok()?;
        around(&plain(exe.canonicalize().unwrap_or(exe)), cfg!(target_os = "macos"))
    };
    FOUND.get_or_init(find).clone()
}

/// The folder of this program, or of the bundle it is in.
fn around(exe: &Path, bundles: bool) -> Option<PathBuf> {
    let bundle = exe.ancestors().skip(1).find(|a| bundles && a.extension().is_some_and(|e| e == "app"));
    Some(bundle.unwrap_or(exe).parent()?.to_path_buf())
}

/// Windows writes `\\?\C:\Games` for the real place of `C:\Games`. Many
/// programs do not know that, and nobody wants to read it.
pub fn plain(path: PathBuf) -> PathBuf {
    let Some(rest) = path.to_str().and_then(|p| p.strip_prefix(r"\\?\")) else { return path };
    match rest.strip_prefix(r"UNC\") {
        Some(share) => format!(r"\\{share}").into(),
        None => rest.into(),
    }
}

/// Makes a file there and takes it away again.
pub fn can_write(folder: &Path) -> std::io::Result<()> {
    let file = folder.join(format!(".wusel-{}", std::process::id()));
    std::fs::write(&file, b"")?;
    std::fs::remove_file(file)
}

// ---- several running programs with the same folder ----

/// Which of the running programs with this [`folder`] this is: 1 for the first.
/// What is written under a fixed name needs another one for the second.
pub fn instance() -> usize {
    let mut turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    turn.get_or_insert_with(|| take_turn(&folder().join("running"))).0
}

/// This program is about to start its successor, which takes its place.
pub fn leave() {
    TURN.lock().unwrap_or_else(PoisonError::into_inner).take();
}

/// Held as long as the program runs, however it ends.
type Turn = (usize, Option<File>);
static TURN: Mutex<Option<Turn>> = Mutex::new(None);

fn take_turn(folder: &Path) -> Turn {
    for n in 1..=9 {
        match lock(&folder.join(n.to_string())) {
            Lock::Ours(file) => return (n, Some(file)),
            Lock::Taken => {}
            // nobody can tell then
            Lock::Impossible => return (1, None),
        }
    }
    (10, None)
}

pub enum Lock {
    /// Until the file is dropped.
    Ours(File),
    /// Another running program has it.
    Taken,
    /// The system cannot lock files, or nothing can be written there.
    Impossible,
}

/// For what only one program may do at a time.
pub fn lock(path: &Path) -> Lock {
    _ = path.parent().map(std::fs::create_dir_all);
    let Ok(file) = File::options().create(true).truncate(false).write(true).open(path) else { return Lock::Impossible };
    match file.try_lock() {
        Ok(()) => Lock::Ours(file),
        Err(TryLockError::WouldBlock) => Lock::Taken,
        Err(TryLockError::Error(_)) => Lock::Impossible,
    }
}

// ---- games beside the program ----

/// Where games lie that somebody has put beside the program, and our own copies
/// ([`copies`]): these folders themselves, or folders directly in them.
pub fn near() -> Vec<PathBuf> {
    let mut all = program_folder().map(|p| near_to(&p)).unwrap_or_default();
    for own in [copies(), usual_copies()] {
        if !all.contains(&own) && own.is_dir() {
            all.push(own);
        }
    }
    all
}

/// Where copies of the games go if somebody wants them: beside a program that has a place of its
/// own, else to our other data.
pub fn copies() -> PathBuf {
    // (asked often, and each time would write something)
    static CAN: OnceLock<bool> = OnceLock::new();
    let can = |p: &PathBuf| *CAN.get_or_init(|| can_write(p).is_ok());
    let settled = |p: &PathBuf| variable("WUSEL_HOME").is_none() && (p.join(PORTABLE) == folder() || p.join(INSTALLED).is_file()) && can(p);
    program_folder().filter(settled).unwrap_or_else(|| large(folder())).join("games")
}

/// The same for a program without one, whatever [`folder`] is now.
pub fn usual_copies() -> PathBuf {
    large(usual()).join("games")
}

/// In [`folder`], or where [`large`] puts it.
const CACHE: &str = "cache";

/// What is made again by itself, all of it in one folder: whoever deletes it loses nothing. (Up to 0.5 there were three of them,
/// all in [`folder`].)
pub fn cache() -> PathBuf {
    large(folder()).join(CACHE)
}

/// The same for a program without a place of its own, whatever [`folder`] is now.
pub fn usual_cache() -> PathBuf {
    large(usual()).join(CACHE)
}

/// Windows may carry the usual folder from one computer to the next: that is nothing for
/// gigabytes.
fn large(all: PathBuf) -> PathBuf {
    let local = variable("LOCALAPPDATA").filter(|_| cfg!(windows) && all == usual());
    local.map_or(all, |l| l.join("wusel-engine"))
}

fn near_to(program: &Path) -> Vec<PathBuf> {
    let places = std::iter::once(program).chain(program.parent());
    places.flat_map(|p| ["games", "data"].map(|n| p.join(n))).filter(|p| p.is_dir()).collect()
}

// ---- paths that move with the program ----

/// How a folder of the player is written down. What moves with the program is
/// written as seen from its folder, with `/`: a stick has another letter on
/// every machine. That is all that lies in the folder of the program, and what
/// lies beside it if our own folder does, too.
pub fn written(path: &Path) -> PathBuf {
    program_folder().and_then(|p| seen_from(&p, path, moves_along(&p))).unwrap_or_else(|| path.into())
}

/// What [`written`] has written.
pub fn read(path: &Path) -> PathBuf {
    match program_folder() {
        Some(p) if path.is_relative() && !path.as_os_str().is_empty() => joined(&p, path),
        _ => path.into(),
    }
}

fn seen_from(program: &Path, path: &Path, beside: bool) -> Option<PathBuf> {
    let (up, rest) = match path.strip_prefix(program) {
        Ok(rest) => (".", rest),
        Err(_) => ("..", path.strip_prefix(program.parent().filter(|_| beside)?).ok()?),
    };
    let mut out = String::from(up);
    for c in rest.components() {
        let Component::Normal(name) = c else { return None };
        out.push('/');
        out.push_str(name.to_str()?);
    }
    Some(out.into())
}

fn joined(program: &Path, path: &Path) -> PathBuf {
    let mut out = program.to_path_buf();
    for c in path.components() {
        match c {
            Component::ParentDir => _ = out.pop(),
            Component::Normal(name) => out.push(name),
            _ => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_folder_of_the_program() {
        let of = |exe: &str, mac| around(Path::new(exe), mac).unwrap().display().to_string();
        assert_eq!(of("/opt/Wusel Engine/wusel-engine", false), "/opt/Wusel Engine");
        assert_eq!(of("/Volumes/Stick/Wusel Engine.app/Contents/MacOS/wusel-engine", true), "/Volumes/Stick");
        assert_eq!(of("/home/a/target/release/wusel-engine", true), "/home/a/target/release");
        assert_eq!(plain(r"\\?\C:\Spiele\Wusel".into()), PathBuf::from(r"C:\Spiele\Wusel"));
        assert_eq!(plain(r"\\?\UNC\nas\Spiele".into()), PathBuf::from(r"\\nas\Spiele"));
        assert_eq!(plain("/opt/wusel".into()), PathBuf::from("/opt/wusel"));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn from_an_appimage() {
        let top = std::env::temp_dir().join(format!("wusel-image-{}", std::process::id()));
        std::fs::create_dir_all(top.join("mount/usr/bin")).unwrap();
        let (file, exe) = (top.join("Mein Spiel.AppImage"), top.join("mount/usr/bin/wusel-engine"));
        std::fs::write(&file, b"").unwrap();
        assert_eq!(image_of(&file, &exe), None, "anybody may have a folder like this");
        std::fs::write(top.join("mount/AppRun"), b"").unwrap();
        assert_eq!(image_of(&file, &exe), Some(file.canonicalize().unwrap()));
        // started from another program's AppImage, or that file is gone
        assert_eq!(image_of(&file, Path::new("/opt/wusel/usr/bin/wusel-engine")), None);
        assert_eq!(image_of(&top.join("other.AppImage"), &exe), None);
        assert_eq!(image_of(Path::new("other.AppImage"), &exe), None);
        // never anything else than the folder made for it
        assert_eq!(unpacked_of(Path::new("/tmp/appimage_extracted_2cef/usr/bin/wusel-engine")), Some(Path::new("/tmp/appimage_extracted_2cef")));
        for other in ["/tmp/.mount_WuselAbc/usr/bin/wusel-engine", "/opt/wusel/usr/bin/wusel-engine", "/tmp/appimage_extracted_2cef/wusel-engine", "/usr/bin/wusel-engine"] {
            assert_eq!(unpacked_of(Path::new(other)), None, "{other}");
        }
        std::fs::remove_dir_all(top).unwrap();
    }

    /// The same stick on two machines.
    #[test]
    fn what_moves_with_the_program() {
        let (here, there) = (Path::new("/media/anna/STICK/Wusel Engine"), Path::new("/mnt/e/Wusel Engine"));
        for (path, text) in [
            ("/media/anna/STICK/Wusel Engine/games/Die Siedler III", Some("./games/Die Siedler III")),
            ("/media/anna/STICK/Wusel Engine", Some(".")),
            ("/media/anna/STICK/Spiele/Größe", Some("../Spiele/Größe")),
            ("/media/anna/OTHER/S4", None),
            ("/media/anna/STICK/Wusel Engine 2/S4", Some("../Wusel Engine 2/S4")),
        ] {
            let seen = seen_from(here, Path::new(path), true);
            assert_eq!(seen.as_deref().and_then(Path::to_str), text, "{path}");
            if let Some(seen) = seen {
                assert_eq!(joined(here, &seen), Path::new(path));
                let moved = path.replace("/media/anna/STICK", "/mnt/e");
                assert_eq!(joined(there, &seen), Path::new(&moved));
            }
        }
        // an installed program: what lies beside it stays where it is when the program moves
        assert_eq!(seen_from(here, Path::new("/media/anna/STICK/Spiele/S4"), false), None);
        assert!(seen_from(here, Path::new("/media/anna/STICK/Wusel Engine/data"), false).is_some());
    }

    #[test]
    fn two_with_the_same_folder() {
        let top = std::env::temp_dir().join(format!("wusel-two-{}", std::process::id()));
        let (first, second) = (take_turn(&top.join("running")), take_turn(&top.join("running")));
        assert_eq!((first.0, second.0), (1, 2));
        drop(first);
        assert_eq!(take_turn(&top.join("running")).0, 1, "the place is free again");
        std::fs::remove_dir_all(top).unwrap();
    }

    #[test]
    fn games_beside_the_program() {
        let top = std::env::temp_dir().join(format!("wusel-near-{}", std::process::id()));
        let program = top.join("engine");
        for f in ["engine/data", "engine/other", "games", "data"] {
            std::fs::create_dir_all(top.join(f)).unwrap();
        }
        assert_eq!(near_to(&program), [program.join("data"), top.join("games"), top.join("data")]);
        can_write(&program).unwrap();
        assert!(can_write(&top.join("nothing")).is_err());
        assert_eq!(std::fs::read_dir(&program).unwrap().count(), 2, "nothing is left");
        std::fs::remove_dir_all(top).unwrap();
    }
}
