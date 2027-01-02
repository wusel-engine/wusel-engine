// SPDX-License-Identifier: GPL-3.0-or-later

//! Other releases beside this one, for matches and replays that go another way with the rules of
//! this one (`wusel_net::release`).
//!
//! They come from where updates come from and are checked the same way (`updater.rs`). Each has a
//! folder of its own, `releases/<version>` with
//!
//! - `program`: what was in its package;
//! - `home`: what it takes for the player's folder. It gets copies of the settings, so nothing it
//!   writes can damage what a newer release has written. What people make there (replays,
//!   savegames) comes to ours afterwards;
//! - `release.json`: when it was used last, and what its program has to look like.
//!
//! It runs instead of this program: the window closes, and when people leave the other release,
//! this one starts again. The newest [`KEEP`] stay for the next time.
//!
//! Not on phones, and not where a launcher installs the game: there it is said in words what
//! to do, unless the platform knows a way (`Platform::release_way`).

use crate::{keyring, paths, platform, updater};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError};
use std::sync::{Arc, Mutex};
use wusel_match::GameId;
use wusel_menu::world::{Needs, Way};

/// So many other releases stay on this machine.
const KEEP: usize = 3;
/// The oldest that is fetched. (Whoever hosts a match names the release it needs: if one turns
/// out to be dangerous, this number goes up.)
const OLDEST: &str = "0.3.3";
/// Releases that speak at least this protocol know `--invite`.
pub const INVITES: u32 = 19;
/// Tells a program that another release has started it, and which one.
const BESIDE: &str = "WUSEL_BESIDE";
/// Tells our own program, when it comes back, which release did not work.
const FAILED: &str = "WUSEL_RELEASE_FAILED";
/// Tells it that it is back.
const BACK: &str = "WUSEL_BACK";

/// What the other release is started for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Errand {
    /// Join the match at this address (or with this code).
    Join(String),
    /// Only its menu: it does not know how to be invited.
    Menu,
    Replay(PathBuf),
}

/// The release that has started this one, if one has.
pub fn beside() -> Option<String> {
    std::env::var(BESIDE).ok().filter(|v| !v.is_empty())
}

/// The release that was to run and did not; said once.
pub fn failed() -> Option<String> {
    static TOLD: AtomicBool = AtomicBool::new(false);
    if TOLD.swap(true, Ordering::Relaxed) {
        return None;
    }
    std::env::var(FAILED).ok().filter(|v| is_version(v))
}

/// The name comes from others and becomes part of addresses and paths. (0.5.2814-3: a test version.)
fn is_version(v: &str) -> bool {
    let part = |p: &str| (1..=6).contains(&p.len()) && p.bytes().all(|b| b.is_ascii_digit());
    let (v, test) = v.split_once('-').map_or((v, None), |(v, n)| (v, Some(n)));
    v.split('.').count() == 3 && v.split('.').all(part) && test.is_none_or(part)
}

fn dir() -> PathBuf {
    paths::user_dir().join("releases")
}

/// How this machine gets to that release. `replay`: to watch something, not to join a match.
pub fn way(version: &str, replay: bool) -> Way {
    if let Some(way) = platform::get().release_way(version) {
        return way;
    }
    if beside().is_some() {
        return Way::Instead(tr!("release-beside"));
    }
    if cfg!(target_os = "android") || !updater::on_our_own() || updater::asset_suffix().is_none() {
        // whoever has the older one brings it up to date
        let ours_is_old = updater::newer(version, updater::VERSION);
        return Way::Instead(match replay {
            true => String::new(),
            false => platform::get().release_advice(version).unwrap_or_else(|| if ours_is_old { tr!("release-update") } else { tr!("release-ask-host") }),
        });
    }
    // (the same, but to stay)
    if updater::status().version() == Some(version) && updater::enabled() {
        return Way::Update;
    }
    way_in(&dir(), version, platform::get().older_packages().is_some())
}

/// `platform`: only one with the platform in it will do.
fn way_in(dir: &Path, version: &str, platform: bool) -> Way {
    if !is_version(version) || updater::newer(OLDEST, version) {
        return Way::Instead(tr!("release-too-old"));
    }
    if Kept::read(&dir.join(version)).is_some_and(|k| k.platform || !platform) { Way::Here } else { Way::Fetch }
}

pub fn needs(version: &str, replay: bool) -> Needs {
    // (as others wrote it: not longer than a version is)
    let shown = version.chars().filter(|c| !c.is_control()).take(20).collect();
    Needs { version: shown, way: way(version, replay) }
}

/// `release.json`.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct Kept {
    /// The program, from the release's folder.
    program: PathBuf,
    sha256: String,
    /// Unix seconds.
    used: i64,
    /// Our platform is in it, too (`Platform::older_packages`), or there is none with it.
    #[serde(default)]
    platform: bool,
}

impl Kept {
    /// What is kept in a release's folder; `None` if it is not whole.
    fn read(folder: &Path) -> Option<Kept> {
        let kept: Kept = serde_json::from_slice(&std::fs::read(folder.join("release.json")).ok()?).ok()?;
        folder.join(&kept.program).is_file().then_some(kept)
    }

    fn write(&self, folder: &Path) -> Result<()> {
        Ok(wusel_files::replace(&folder.join("release.json"), serde_json::to_string(self)?.as_bytes())?)
    }
}

/// The program in an unpacked package.
fn program_in(root: &Path) -> Result<PathBuf> {
    let name = format!("wusel-engine{}", std::env::consts::EXE_SUFFIX);
    let mut all = updater::walk(root);
    all.sort_by_key(|p| p.components().count());
    all.into_iter().find(|p| p.file_name().is_some_and(|n| *n == *name)).context("there is no program in the package")
}

/// Fetches a release in the background.
pub struct Fetching {
    pub version: String,
    done: Receiver<Result<()>>,
    part: Arc<AtomicU32>,
    stop: Arc<AtomicBool>,
}

impl Fetching {
    pub fn start(version: &str) -> Result<Fetching> {
        ensure!(is_version(version), "{version:?} is no release");
        let (tx, done) = std::sync::mpsc::channel();
        let (part, stop) = (Arc::new(AtomicU32::new(0)), Arc::new(AtomicBool::new(false)));
        let (v, p, s) = (version.to_string(), part.clone(), stop.clone());
        std::thread::Builder::new().name("release".into()).spawn(move || {
            let mut watch = |part: f32| {
                p.store((part * 1000.0) as u32, Ordering::Relaxed);
                !s.load(Ordering::Relaxed)
            };
            let _ = tx.send(fetch(&dir(), &v, &mut watch));
        })?;
        Ok(Fetching { version: version.into(), done, part, stop })
    }

    /// Which part of it is here.
    pub fn part(&self) -> f32 {
        self.part.load(Ordering::Relaxed) as f32 / 1000.0
    }

    pub fn done(&self) -> Option<Result<()>> {
        match self.done.try_recv() {
            Ok(r) => Some(r),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Err(anyhow::anyhow!("interrupted"))),
        }
    }
}

impl Drop for Fetching {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

fn fetch(dir: &Path, version: &str, watch: &mut dyn FnMut(f32) -> bool) -> Result<()> {
    let suffix = updater::asset_suffix().unwrap_or_default();
    let release = updater::release(Some(version)).map_err(|e| match e.downcast_ref::<ureq::Error>() {
        Some(ureq::Error::StatusCode(404)) => anyhow::anyhow!("{}", tr!("release-not-there", version = version)),
        _ => e,
    })?;
    let start = platform::get().older_packages();
    let package = start.and_then(|s| updater::Package::named(&release, s, suffix).ok()).map_or_else(|| updater::Package::of(&release, suffix), Ok);
    let package = package.map_err(|_| anyhow::anyhow!("{}", tr!("release-not-there", version = version)))?;
    let folder = dir.join(version);
    std::fs::create_dir_all(&folder)?;
    if package.missing(&folder, None).is_some() {
        anyhow::bail!("{}", tr!("lib-disk-full"));
    }
    let file = package.fetch(&folder, watch)?;
    let done = take_in(&folder, &file, start.is_some());
    let _ = std::fs::remove_file(&file);
    let _ = std::fs::remove_file(folder.join("SHA256SUMS"));
    done?;
    log::info!("release {version} is here");
    make_room(dir, version);
    Ok(())
}

/// Unpacks a package that has been checked.
fn take_in(folder: &Path, package: &Path, platform: bool) -> Result<()> {
    let (new, program) = (folder.join("new"), folder.join("program"));
    let _ = std::fs::remove_dir_all(&new);
    updater::unpack(package, &new)?;
    let inside = program_in(&new)?.strip_prefix(&new)?.to_path_buf();
    let sha256 = updater::sha256_hex(&new.join(&inside))?;
    if program.exists() {
        std::fs::remove_dir_all(&program)?;
    }
    std::fs::rename(&new, &program)?;
    Kept { program: Path::new("program").join(inside), sha256, used: now(), platform }.write(folder)
}

fn now() -> i64 {
    crate::replay::unix_now()
}

/// The releases that are here, those used last first.
fn all(dir: &Path) -> Vec<(String, Option<Kept>)> {
    let folders = std::fs::read_dir(dir).into_iter().flatten().flatten().filter(|e| e.path().is_dir());
    let mut all: Vec<_> = folders.filter_map(|e| Some((e.file_name().into_string().ok().filter(|v| is_version(v))?, Kept::read(&e.path())))).collect();
    all.sort_by_key(|(_, k)| std::cmp::Reverse(k.as_ref().map_or(0, |k| k.used)));
    all
}

/// Deletes the releases that have not been used for the longest time. What people made with them
/// and we could not take over stays.
fn make_room(dir: &Path, but: &str) {
    for (version, _) in all(dir).into_iter().filter(|r| r.0 != but).skip(KEEP - 1) {
        let folder = dir.join(&version);
        bring_back(&folder, &version);
        log::info!("release {version} makes room");
        let _ = std::fs::remove_dir_all(folder.join("program"));
        let _ = std::fs::remove_file(folder.join("release.json"));
        if !crate::whereabouts::something_made(&folder.join("home")) {
            let _ = std::fs::remove_dir_all(&folder);
        }
    }
}

// ---------------------------------------------------------- its own home

/// Settings the other release starts with instead of ours: it stays what it is, and does not ask
/// or tell what ours has asked and told already.
const FIXED: [(&str, &str); 5] = [("auto_updates", "0"), ("show_changelog", "0"), ("first_launch_done", "1"), ("told_one", "1"), ("intro_seen", "1")];

/// Our settings for the other release, each time as they are now.
fn furnish(home: &Path) -> Result<()> {
    std::fs::create_dir_all(home)?;
    let (own, player) = (paths::user_dir(), platform::get().save_dir());
    let settings = paths::text_of(&own.join("settings.cfg"));
    let kept = settings.lines().filter(|l| !FIXED.iter().any(|(k, _)| l.split_once('=').is_some_and(|(key, _)| key.trim() == *k)));
    let fixed = FIXED.iter().map(|(k, v)| format!("{k} = {v}"));
    let text: String = kept.map(str::to_owned).chain(fixed).map(|l| l + "\n").collect();
    std::fs::write(home.join("settings.cfg"), text)?;
    // the same player: a place in a match is kept for the one who has left it
    crate::lan::identity();
    let mut files = vec![(own.join("player-id"), "player-id".into()), (own.join("controls.txt"), "controls.txt".into()), (player.join("options.cfg"), "options.cfg".into())];
    files.extend(platform::get().note().map(|n| (own.join(n), n.into())));
    let presets = std::fs::read_dir(own.join("presets")).into_iter().flatten().flatten();
    files.extend(presets.map(|e| (e.path(), Path::new("presets").join(e.file_name()))).filter(|f| f.0.is_file()));
    std::fs::create_dir_all(home.join("presets"))?;
    // (the savegame of a secret match is no use without them)
    keyring::Keyring::in_folder(&home.join(keyring::FOLDER)).take(&keyring::own());
    for (from, to) in files {
        if from.is_file() {
            std::fs::copy(&from, home.join(&to)).with_context(|| format!("copying {}", from.display()))?;
        }
    }
    Ok(())
}

/// Takes over what people have made with another release: its replays, and its savegames if we can
/// load them (a newer release writes some that we do not know yet; they wait).
fn bring_back(folder: &Path, version: &str) {
    let home = folder.join("home");
    move_all(&home.join("replays"), &paths::user_dir().join("replays"), version);
    keyring::own().take(&keyring::Keyring::in_folder(&home.join(keyring::FOLDER)));
    if !updater::newer(version, updater::VERSION) {
        move_all(&home.join("saves"), &paths::saves_dir(), version);
    }
}

/// Moves files. Nothing that is there is overwritten: the newcomer gets the version into its name.
fn move_all(from: &Path, to: &Path, version: &str) {
    for file in updater::walk(from) {
        let Ok(inside) = file.strip_prefix(from) else { continue };
        let mut target = to.join(inside);
        if target.exists() {
            let (stem, ending) = (target.file_stem().unwrap_or_default().to_string_lossy(), target.extension().unwrap_or_default().to_string_lossy());
            let name = |n: u32| format!("{stem} {version}{}.{ending}", if n > 1 { format!(" {n}") } else { String::new() });
            let free = (1..).map(|n| target.with_file_name(name(n))).find(|p| !p.exists());
            target = free.unwrap_or(target);
        }
        let folder = target.parent().unwrap_or(to);
        let done = std::fs::create_dir_all(folder).and_then(|_| std::fs::rename(&file, &target).or_else(|_| std::fs::copy(&file, &target).and_then(|_| std::fs::remove_file(&file))));
        if let Err(e) = done {
            log::warn!("{} stays where it is: {e}", file.display());
        }
    }
}

/// At start: a release that was fetched may have been closed after this one was.
pub fn collect() {
    if beside().is_some() || platform::get().manages_updates() {
        return;
    }
    let dir = dir();
    for (version, _) in all(&dir) {
        bring_back(&dir.join(&version), &version);
    }
}

// ------------------------------------------------------------ starting it

struct Next {
    version: String,
    folder: PathBuf,
    program: PathBuf,
    errand: Errand,
}

static NEXT: Mutex<Option<Next>> = Mutex::new(None);

/// The release runs as soon as this program's window has closed. Fails while people can still
/// read why.
pub fn start_next(version: &str, errand: Errand) -> Result<()> {
    // (the other release may look at it from another folder)
    let folder = std::path::absolute(dir().join(version))?;
    let mut kept = Kept::read(&folder).context("it is not here")?;
    let program = folder.join(&kept.program);
    if updater::sha256_hex(&program)? != kept.sha256 {
        // (fetched anew the next time)
        let _ = std::fs::remove_file(folder.join("release.json"));
        anyhow::bail!("its program is damaged");
    }
    furnish(&folder.join("home"))?;
    kept.used = now();
    kept.write(&folder)?;
    *NEXT.lock().unwrap_or_else(|e| e.into_inner()) = Some(Next { version: version.into(), folder, program, errand });
    Ok(())
}

/// The last release that knows recordings by their earlier ending only.
const EARLIER_ENDING: &str = "0.5.4854";

/// The same recording under a name that such a release looks into, beside its program.
fn named_for(version: &str, folder: &Path, errand: Errand) -> Errand {
    let Errand::Replay(file) = &errand else { return errand };
    if updater::newer(version, EARLIER_ENDING) || !crate::replay::is_plain(file) {
        return errand;
    }
    let link = || -> std::io::Result<PathBuf> {
        let there = folder.join(HANDED);
        std::fs::create_dir_all(&there)?;
        let to = there.join(file.file_name().unwrap_or_default()).with_extension(crate::replay::EARLIER);
        _ = std::fs::remove_file(&to);
        std::fs::hard_link(file, &to).or_else(|_| std::fs::copy(file, &to).map(|_| ()))?;
        Ok(to)
    };
    match link() {
        Ok(to) => Errand::Replay(to),
        Err(e) => {
            log::warn!("{}: {e}", file.display());
            errand
        }
    }
}

const HANDED: &str = "handed";

pub(crate) fn arguments(errand: &Errand) -> Vec<String> {
    match errand {
        Errand::Join(at) => vec!["--invite".into(), at.clone()],
        Errand::Menu => Vec::new(),
        Errand::Replay(file) => vec!["--replay".into(), file.to_string_lossy().into_owned()],
    }
}

/// What this program was started with, without what is done by now: a room, a file.
pub(crate) fn own_arguments(mut all: impl Iterator<Item = OsString>) -> Vec<OsString> {
    let mut out = Vec::new();
    while let Some(a) = all.next() {
        // (how many words belong to it)
        let more = match a.to_str().unwrap_or_default() {
            "--invite" | "--join" | "--watch" | "--replay" | "--load" | "--resume-tick" => {
                all.next();
                continue;
            }
            "--shot" | "--size" | "--center" | "--zoom" | "--ticks" | "--home" | "--repeat" | "--select" | "--headless" | "--build" => 1,
            "--host" => continue,
            own if own.starts_with("--") => crate::setup::own_arg(own).map_or(0, |n| n - 1),
            _ => continue,
        };
        out.push(a);
        out.extend(all.by_ref().take(more));
    }
    out
}

/// After the window has closed: run the release somebody wants, wait for its end, take over what
/// people have made there, and start this program again. Returns if there is nothing to run.
pub fn run_next() {
    let Some(next) = NEXT.lock().unwrap_or_else(|e| e.into_inner()).take() else { return };
    log::info!("release {} runs now", next.version);
    let mut c = std::process::Command::new(&next.program);
    c.args(arguments(&named_for(&next.version, &next.folder, next.errand.clone()))).env("WUSEL_HOME", next.folder.join("home")).env(BESIDE, updater::VERSION).env_remove(FAILED);
    for game in GameId::ALL {
        // (it may look for the games in other places)
        if let Some(folder) = wusel_match::files::folder(game) {
            c.env(game.variable(), folder);
        }
    }
    let begun = std::time::Instant::now();
    let ended = c.status();
    // (whoever plays a while and then crashes does not need to be told that it did not start)
    let worked = matches!(&ended, Ok(s) if s.success()) || (ended.is_ok() && begun.elapsed().as_secs() > 30);
    match &ended {
        Ok(s) => log::info!("release {} has ended: {s}", next.version),
        Err(e) => log::warn!("starting {}: {e}", next.program.display()),
    }
    _ = std::fs::remove_dir_all(next.folder.join(HANDED));
    bring_back(&next.folder, &next.version);
    let own = wusel_formats::home::program().map(|exe| {
        let mut c = wusel_formats::home::command(&exe);
        c.args(own_arguments(std::env::args_os().skip(1))).env(BACK, "1");
        crate::home::own::goes_on(&mut c);
        match worked {
            true => c.env_remove(FAILED),
            false => c.env(FAILED, &next.version),
        };
        wusel_formats::home::leave();
        c.spawn()
    });
    if let Err(e) = own.and_then(|c| c) {
        log::warn!("starting this release again: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temporary(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("wusel-releases-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn versions_are_no_paths() {
        for good in ["0.5.1083", "0.3.3", "10.0.0", "0.5.1083-17"] {
            assert!(is_version(good), "{good}");
        }
        for bad in ["", "..", "0.5", "../0.5.1", "0.5.1/..", "v0.5.1", "0.5.1-x", "0.5.1234567", "0.5.", "0.5.1.2", "٠.٥.١", "0.5.1-", "0.5.1-2-3", "0.5-1.2", "0.5.1-1/.."] {
            assert!(!is_version(bad), "{bad}");
        }
    }

    #[test]
    fn a_release_is_fetched_once() {
        let d = temporary("once");
        assert_eq!(way_in(&d, "0.5.1083", false), Way::Fetch);
        assert!(matches!(way_in(&d, "0.2.9", false), Way::Instead(_)));
        assert!(matches!(way_in(&d, "../0.5.1", false), Way::Instead(_)));
        let make = |version: &str, used: i64| {
            let folder = d.join(version);
            std::fs::create_dir_all(folder.join("program/top")).unwrap();
            std::fs::create_dir_all(folder.join("home/saves")).unwrap();
            std::fs::write(folder.join("program/top/wusel-engine"), "x").unwrap();
            Kept { program: "program/top/wusel-engine".into(), sha256: String::new(), used, platform: false }.write(&folder).unwrap();
        };
        make("0.5.1083", 5);
        assert_eq!(way_in(&d, "0.5.1083", false), Way::Here);
        // it came before anybody wanted to play on the platform's service: it cannot join there
        assert_eq!(way_in(&d, "0.5.1083", true), Way::Fetch);
        // the three used last stay, and one with savegames we cannot load leaves those here
        for (n, v) in ["0.5.1100", "0.5.1200", "0.5.1300", "99.0.1", "99.0.2"].iter().enumerate() {
            make(v, n as i64);
        }
        std::fs::write(d.join("99.0.1/home/saves/castle.wsave"), "newer").unwrap();
        make("99.0.1", 1);
        make("0.5.1400", 9);
        make_room(&d, "0.5.1400");
        let mut here: Vec<_> = all(&d).into_iter().map(|r| (r.0, r.1.is_some())).collect();
        here.sort();
        let of = |v: &str, whole: bool| (v.to_string(), whole);
        assert_eq!(here, [of("0.5.1083", true), of("0.5.1400", true), of("99.0.1", false), of("99.0.2", true)]);
        assert!(d.join("99.0.1/home/saves/castle.wsave").is_file());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn nothing_is_overwritten() {
        let d = temporary("move");
        let (from, to) = (d.join("from"), d.join("to"));
        std::fs::create_dir_all(from.join("network")).unwrap();
        std::fs::create_dir_all(&to).unwrap();
        std::fs::write(from.join("autosave.wsave"), "theirs").unwrap();
        std::fs::write(from.join("network/a.s4mp"), "match").unwrap();
        std::fs::write(to.join("autosave.wsave"), "ours").unwrap();
        move_all(&from, &to, "0.5.1083");
        let read = |p: &str| std::fs::read_to_string(to.join(p)).unwrap();
        assert_eq!((read("autosave.wsave"), read("autosave 0.5.1083.wsave"), read("network/a.s4mp")), ("ours".into(), "theirs".into(), "match".into()));
        assert!(updater::walk(&from).is_empty());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn what_each_program_is_started_with() {
        let own = ["--windowed", "--join", "10.0.0.1", "--host", "--size", "800x600", "--replay", "x.replay", "castle.wsave", "--home", "here"];
        assert_eq!(own_arguments(own.iter().map(OsString::from)), ["--windowed", "--size", "800x600", "--home", "here"]);
        assert_eq!(arguments(&Errand::Join("10.0.0.1:47625".into())), ["--invite", "10.0.0.1:47625"]);
        assert!(arguments(&Errand::Menu).is_empty());
    }
}
