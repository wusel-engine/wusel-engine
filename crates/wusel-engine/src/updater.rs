//! Automatic updates from the project's releases: at start (unless the
//! player switched it off, the build leaves it out with
//! `WUSEL_UPDATES=off`, or a platform installs updates itself) the newest
//! release is looked up beside everything else; its package for this platform
//! is downloaded, checked against the release's `SHA256SUMS` and installed. When that
//! happens is up to the player (`settings::Updates`): before the menu opens, on a page that says so
//! (`home/newest.rs`), with the next start, or when somebody has said yes. Never during a game, and
//! never between something that was opened by a double click and what it is to show.
//!
//! A test version is a pre-release there, for whoever wants such ones, too (`test_versions`). Its
//! number is that of the finished version before it, with one more behind it: 0.5.2814-3 comes after
//! 0.5.2814 and before 0.5.2815 ([`newer`]). Whoever does not want them any more keeps the one they
//! have until the next finished one: a program never goes back by itself.
//!
//! The package for one system may come later than the release (macOS): until
//! then the newest release that has one is taken, and the menu asks again.
//!
//! - Windows: the running program is renamed aside, the new one takes its
//!   place (the old one is deleted on the next start).
//! - macOS: the application bundle is replaced.
//! - Linux, Steam Deck, handhelds: the files are replaced in place when
//!   their folder is writable.
//! - An AppImage: that one file is replaced, wherever it is and whatever its name is.
//! - Android: the system installer gets the package (the player confirms).
//!
//! Where nothing can be written to the program's folder nothing is loaded: the menu says so and
//! leads to the page of the releases.
//!
//! Nor is anything loaded where there is too little room for the package, what it unpacks to and a
//! reserve (`Need`): the menu says once how much is missing, and it is loaded as soon as there is room.
//! What was cut off on its way leaves nothing behind.
//!
//! Most of a new version is what was there before. So beside its packages a release has patches from
//! the one before it, `wusel-engine-<new>-from-<old>-<system>.patch` ([`wusel_patch`]), which are in
//! `SHA256SUMS` like the packages. Where the program is exactly the one a patch was made from, the
//! new package is built out of it and the patch, unpacked into one `.tar`, and waits like a loaded
//! one; its own sum is in the patch. Up to [`ROW`] of them are taken one after the other. Whenever
//! anything about that does not fit, the whole package is loaded, and nobody hears about it. An
//! AppImage and the app for Android are always loaded as a whole: one is a packed disk, the other
//! is signed as it is, byte for byte, with its files packed.
//!
//! The release notes are cached on the way (`whatsnew.rs` shows them).

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::{
    Mutex,
    atomic::{AtomicBool, Ordering},
};
use std::time::{Duration, Instant};
use crate::settings::Updates;
use wusel_formats::home::{self, Lock};
use wusel_setup::{Alone, Later};

/// Where releases are published.
pub const REPO: &str = "wusel-engine/wusel-engine";
const API: &str = "https://api.github.com/repos";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The build leaves the updater out (`WUSEL_UPDATES=off` at compile time).
const BUILT_WITHOUT: bool = match option_env!("WUSEL_UPDATES") {
    Some(v) => v.len() == 3 && v.as_bytes()[0] == b'o' && v.as_bytes()[1] == b'f' && v.as_bytes()[2] == b'f',
    None => false,
};

/// What the background check found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Status {
    Idle,
    Checking,
    UpToDate,
    /// A newer release is there, but nothing for this system yet.
    NotYet,
    /// There is a newer one, and nobody has said yet that it is to be loaded.
    There(String),
    /// It is being loaded: how many percent of it are here.
    Loading(String, u8),
    /// Downloaded and verified: installed at the next start.
    Ready(String),
    /// A newer release is there, but nothing can be written where this program lies.
    Closed(String),
    /// A newer release is there, but no room for it: so many bytes are missing.
    Full(String, u64),
    Failed(String),
}

impl Status {
    /// The newer version that can be had here.
    pub fn version(&self) -> Option<&str> {
        match self {
            Status::There(v) | Status::Loading(v, _) | Status::Ready(v) => Some(v),
            _ => None,
        }
    }
}

static STATUS: Mutex<Status> = Mutex::new(Status::Idle);

pub fn status() -> Status {
    STATUS.lock().unwrap().clone()
}

fn set_status(s: Status) {
    *STATUS.lock().unwrap() = s;
}

/// For pictures of the pages about it: a version of which so many percent are here.
pub(crate) fn pretend(version: &str, percent: u8) {
    PRETENDED.store(true, Ordering::Relaxed);
    set_status(if percent < 100 { Status::Loading(version.into(), percent) } else { Status::Ready(version.into()) });
}

static PRETENDED: AtomicBool = AtomicBool::new(false);

/// How long until a release is asked again for its package for this system.
const AGAIN: Duration = Duration::from_secs(30 * 60);

/// How long until the newest release is looked up again where this one was the newest: somebody may
/// be here all evening, and waits for it. (One small question; GitHub answers sixty in an hour.)
const WHILE: Duration = Duration::from_secs(10 * 60);

/// The same where a newer one is known already, or nobody answered.
const HOUR: Duration = Duration::from_secs(60 * 60);

/// When it was looked up last.
static ASKED: Mutex<Option<Instant>> = Mutex::new(None);

/// The version that is ready was found by a later look than the first.
static CAME_LATER: AtomicBool = AtomicBool::new(false);

/// The version that is ready came while the program was running. (What was there at the start is
/// installed the next time, and nobody needs to hear about it.)
pub fn came_later() -> bool {
    CAME_LATER.load(Ordering::Relaxed)
}

/// Started with `--noupdate`: this time nothing is looked up, loaded or installed.
static LEFT_OUT: AtomicBool = AtomicBool::new(false);

pub fn leave_out() {
    LEFT_OUT.store(true, Ordering::Relaxed);
}

pub fn is_left_out() -> bool {
    LEFT_OUT.load(Ordering::Relaxed)
}

/// Whether updates run here at all.
pub fn enabled() -> bool {
    on_our_own() && crate::settings::updates() != Updates::Off
}

/// Whether a newer version that is ready is to be told aloud. (Whoever wants them with the next
/// start does not have to hear about one that was there at this one. That there is no room for it is
/// told once for each version.)
pub fn is_told() -> bool {
    if let Status::Full(version, _) = status() {
        return crate::remembered::get(NO_ROOM).as_str() != Some(&*version);
    }
    came_later() || crate::settings::updates() != Updates::Beside
}

/// Somebody has read what there is to say about new versions.
pub fn was_read() {
    if let Status::Full(version, _) = status() {
        crate::remembered::set(NO_ROOM, version.into());
    }
}

/// What [`crate::remembered`] calls the version of which somebody has read that there is no room for it.
const NO_ROOM: &str = "no_room_for";

/// The program is about to open its menu: a newer version comes first, on a page of its own.
pub fn comes_first() -> bool {
    let status = status();
    let (Some(version), Status::Loading(..) | Status::Ready(_)) = (status.version(), &status) else { return false };
    if PRETENDED.load(Ordering::Relaxed) {
        return true;
    }
    // (on a phone the system asks, and that once for each version)
    let refused = cfg!(target_os = "android") && std::fs::read_to_string(dir().join("asked")).is_ok_and(|v| v == version);
    enabled() && !refused && crate::settings::updates() == Updates::Before
}

/// So long the program waits for an answer before it goes on without one.
const PATIENCE: Duration = Duration::from_secs(3);

/// Before the menu opens: waits for the answer whether there is a newer version, but not for long.
pub fn wait() {
    let Some(asked) = *ASKED.lock().unwrap() else { return };
    while crate::settings::updates() == Updates::Before && status() == Status::Checking && asked.elapsed() < PATIENCE {
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Whether the build has an updater at all.
pub fn is_built_in() -> bool {
    !BUILT_WITHOUT
}

/// Whether this program gets its releases itself: no launcher does, and it is not one that
/// another release has fetched (`releases.rs`), nor the setup among the downloads.
pub fn on_our_own() -> bool {
    !BUILT_WITHOUT && !crate::setup::wanted() && !crate::setup::is_setup_file() && !crate::platform::get().manages_updates() && crate::releases::beside().is_none()
}

/// A downloaded update waiting for the next start.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
struct Pending {
    version: String,
    /// The package's file name in `dir()`.
    file: String,
    /// The SHA-256 of one that patches have made. (A `.tar` has no sums of its own like the others: what a
    /// failing disk or a power cut did to it would be installed.)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    sum: Option<String>,
}

fn dir() -> PathBuf {
    crate::paths::user_dir().join("updates")
}

/// (whoever has an AppImage and an installed program has one folder for the data of both)
fn pending_file() -> PathBuf {
    dir().join(if home::image().is_some() { "pending-appimage.json" } else { "pending.json" })
}

/// `a` is newer than `b` (dotted numbers; a leading `v` is ignored).
pub fn newer(a: &str, b: &str) -> bool {
    let parse = |s: &str| -> Vec<u64> { s.trim_start_matches('v').split(['.', '-', '+']).map_while(|p| p.parse().ok()).collect() };
    parse(a) > parse(b)
}

/// Whether a version was made to be tried: 0.5.2814-3.
pub fn is_test(version: &str) -> bool {
    version.contains('-')
}

/// The release package of this platform: its name ends with this.
pub fn asset_suffix() -> Option<&'static str> {
    if std::env::var_os("WUSEL_PORTMASTER").is_some() {
        return Some("-portmaster.zip");
    }
    Some(match (std::env::consts::OS, std::env::consts::ARCH) {
        ("windows", "x86_64") => "-windows-x86_64.zip",
        ("linux", "x86_64") => "-linux-x86_64.tar.gz",
        ("macos", _) => "-macos-universal.zip",
        ("android", "aarch64") => "-android.apk",
        _ => return None,
    })
}

const IMAGE: &str = "-x86_64.AppImage";

/// The package that takes the place of this program: for an AppImage another one.
fn own_suffix() -> Option<&'static str> {
    if home::image().is_some() { Some(IMAGE) } else { asset_suffix() }
}

/// The end of the name of a package that patches have made: all its files in one, not packed.
const TAR: &str = ".tar";

/// The system in the name of a package: `-linux-x86_64`. `None`: there are no patches for such ones.
fn system_of(suffix: &str) -> Option<&str> {
    suffix.strip_suffix(".tar.gz").or_else(|| suffix.strip_suffix(".zip"))
}

/// So long a package may take, also where the net is slow.
const LOADING: Duration = Duration::from_secs(60 * 60);
/// And so long an answer.
const ASKING: Duration = Duration::from_secs(15);

fn agent(limit: Duration) -> ureq::Agent {
    ureq::Agent::config_builder().timeout_connect(Some(ASKING)).timeout_global(Some(limit)).build().into()
}

/// Where the releases are described. `WUSEL_RELEASES=http://127.0.0.1:<port>`: on this computer, for tests.
fn api() -> String {
    std::env::var("WUSEL_RELEASES").ok().filter(|a| a.starts_with("http://127.0.0.1:")).unwrap_or_else(|| API.into())
}

/// A release of the project, as the releases API describes it; `None`: the newest.
pub(crate) fn release(version: Option<&str>) -> Result<serde_json::Value> {
    let which = version.map_or("latest".to_string(), |v| format!("tags/v{v}"));
    get_json(&format!("{}/{REPO}/releases/{which}", api()))
}

/// The newest finished release and its package for this system, if it is newer than this program.
pub(crate) fn newest() -> Result<Option<(String, Package)>> {
    let newest = release(None)?;
    let version = newest["tag_name"].as_str().context("no tag")?.trim_start_matches('v').to_string();
    if !newer(&version, VERSION) {
        return Ok(None);
    }
    Ok(Some((version, Package::of(&newest, asset_suffix().context("no package for this system")?)?)))
}

fn get_json(url: &str) -> Result<serde_json::Value> {
    let mut r = agent(ASKING)
        .get(url)
        .header("User-Agent", &format!("wusel-engine/{VERSION}"))
        .header("Accept", "application/vnd.github+json")
        .call()?;
    Ok(serde_json::from_reader(r.body_mut().as_reader())?)
}

/// `watch` hears which part of it is here, and stops it with `false`.
fn download(url: &str, to: &Path, watch: &mut dyn FnMut(f32) -> bool) -> Result<()> {
    let mut r = agent(LOADING).get(url).header("User-Agent", &format!("wusel-engine/{VERSION}")).call()?;
    let all = r.body().content_length().unwrap_or(0).max(1);
    let mut done = 0;
    write_whole(to, r.body_mut().as_reader(), &mut |n| {
        done += n as u64;
        watch((done as f32 / all as f32).min(1.0))
    })
}

/// All of `from` into the file `to`, or nothing: what was cut off (a full disk, no net any more) does
/// not stay. `watch` hears how many bytes came, and stops it with `false`.
fn write_whole(to: &Path, mut from: impl std::io::Read, watch: &mut dyn FnMut(usize) -> bool) -> Result<()> {
    let tmp = to.with_extension(PART);
    let mut write = || -> Result<()> {
        let (mut f, mut block) = (std::fs::File::create(&tmp)?, vec![0; 1 << 16]);
        loop {
            let n = from.read(&mut block)?;
            if n == 0 {
                break;
            }
            std::io::Write::write_all(&mut f, &block[..n])?;
            if !watch(n) {
                bail!("stopped");
            }
        }
        drop(f);
        Ok(wusel_setup::swap(&tmp, to)?)
    };
    write().inspect_err(|_| _ = std::fs::remove_file(&tmp))
}

/// The end of the name of a file that is still on its way.
const PART: &str = "part";

/// Whether something did not work out because the disk is full.
fn is_full(e: &anyhow::Error) -> bool {
    use std::io::ErrorKind::{QuotaExceeded, StorageFull};
    e.chain().filter_map(|c| c.downcast_ref::<std::io::Error>()).any(|e| matches!(e.kind(), StorageFull | QuotaExceeded))
}

/// The room a package needs, in bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Need {
    package: u64,
    /// What it unpacks to.
    unpacked: u64,
    /// Stays free for everything else.
    reserve: u64,
}

impl Need {
    /// Of a package with this name and size. The packages unpack to one and a half times to one and
    /// two thirds of their size.
    fn of(name: &str, package: u64) -> Need {
        const MB: u64 = 1 << 20;
        let more = package / 4 * 7;
        let (unpacked, reserve) = match () {
            // (a phone keeps the package, too, beside what it takes out of it, and installs nothing if
            // less than this stays free)
            _ if name.ends_with(".apk") => (package + more, 500 * MB),
            _ if name.ends_with(IMAGE) => (package, 200 * MB),
            _ => (more, 200 * MB),
        };
        Need { package, unpacked, reserve }
    }

    /// So much is missing where the package is loaded to (`here`) and where the program lies
    /// (`there`), if anything is. `None`: nobody can tell how much is free.
    fn missing(&self, here: Option<u64>, there: Option<u64>) -> Option<u64> {
        let lack = |free: Option<u64>, need: u64| need.saturating_sub(free.unwrap_or(u64::MAX));
        let most = lack(here, self.package + self.unpacked + self.reserve).max(lack(there, self.unpacked + self.reserve));
        (most > 0).then_some(most)
    }
}

/// Bytes that are free there. `WUSEL_ROOM` says it for tests.
fn room(folder: &Path) -> Option<u64> {
    match std::env::var("WUSEL_ROOM") {
        Ok(given) => given.parse().ok(),
        Err(_) => wusel_files::carry::room(folder),
    }
}

/// The package of a release for this system.
pub(crate) struct Package {
    pub name: String,
    /// In bytes, as far as somebody says so.
    pub size: u64,
    url: String,
    sums: String,
}

/// How the names of our packages begin.
const OURS: &str = "wusel-engine-";

impl Package {
    /// The one whose name ends with `suffix`; `release`: the releases API's answer.
    pub fn of(release: &serde_json::Value, suffix: &str) -> Result<Package> {
        Package::named(release, OURS, suffix)
    }

    /// The one whose name begins and ends like this.
    pub fn named(release: &serde_json::Value, start: &str, suffix: &str) -> Result<Package> {
        let assets = release["assets"].as_array().context("no assets")?;
        let url_of = |pred: &dyn Fn(&str) -> bool| {
            assets
                .iter()
                .find(|a| a["name"].as_str().is_some_and(pred))
                .and_then(|a| Some((a["name"].as_str()?.to_string(), a["browser_download_url"].as_str()?.to_string())))
        };
        // (behind the name comes the version: those for Warpzone's launcher have a word in between, and
        // some are there under a second name)
        let version = |n: &str| n.strip_prefix(start).is_some_and(|v| v.starts_with(|c: char| c.is_ascii_digit()));
        let ours = |n: &str| n.ends_with(suffix) && version(n) && !n.contains(['/', '\\']);
        let (name, url) = url_of(&ours).context("the release has no package for this platform")?;
        let (_, sums) = url_of(&|n: &str| n == "SHA256SUMS").context("the release has no SHA256SUMS")?;
        let size = assets.iter().find(|a| a["name"].as_str() == Some(&*name)).and_then(|a| a["size"].as_u64()).unwrap_or(0);
        Ok(Package { name, size, url, sums })
    }

    /// How much room is missing to load it into this folder and to put it in place of the program in
    /// `program`, in bytes; `None`: there is enough.
    pub fn missing(&self, to: &Path, program: Option<&Path>) -> Option<u64> {
        Need::of(&self.name, self.size).missing(room(to), program.and_then(room))
    }

    /// Into the folder `to`, checked against the release's `SHA256SUMS`. If it does not work out,
    /// nothing of it stays there.
    pub fn fetch(&self, to: &Path, watch: &mut dyn FnMut(f32) -> bool) -> Result<PathBuf> {
        self.load(to, watch).inspect_err(|_| {
            for left in [&self.name, "SHA256SUMS"] {
                let _ = std::fs::remove_file(to.join(left));
            }
        })
    }

    fn load(&self, to: &Path, watch: &mut dyn FnMut(f32) -> bool) -> Result<PathBuf> {
        let (name, file) = (&self.name, to.join(&self.name));
        log::info!("downloading {name}");
        download(&self.url, &file, watch)?;
        let sums_file = to.join("SHA256SUMS");
        download(&self.sums, &sums_file, &mut |_| true)?;
        let sums = std::fs::read_to_string(&sums_file)?;
        let want = sums
            .lines()
            .filter_map(|l| l.split_once(char::is_whitespace))
            .find(|(_, n)| n.trim().trim_start_matches('*') == name)
            .map(|(h, _)| h.trim().to_ascii_lowercase())
            .context("the package is not in SHA256SUMS")?;
        if sha256_hex(&file)? != want {
            bail!("the download of {name} is damaged (checksum)");
        }
        Ok(file)
    }
}

pub fn sha256_hex(path: &Path) -> Result<String> {
    let mut h = Sha256::new();
    let mut f = std::fs::File::open(path)?;
    std::io::copy(&mut f, &mut h)?;
    Ok(hex::encode(h.finalize()))
}

/// The same of what is in memory.
pub fn sha256_of(data: &[u8]) -> String {
    hex::encode(Sha256::digest(data))
}

/// Start the check in the background (once per run). At the first start this waits until somebody
/// has said whether there are to be updates.
pub fn start() {
    if !enabled() || own_suffix().is_none() || !crate::settings::first_launch_done() {
        return;
    }
    set_status(Status::Checking);
    *ASKED.lock().unwrap() = Some(Instant::now());
    look(crate::settings::updates() != Updates::Ask);
}

/// Somebody wants the version that is there.
pub fn load_now() {
    if let Status::There(version) = status() {
        set_status(Status::Loading(version, 0));
        look(true);
    }
}

/// Somebody wants other versions than before: what there is of them is looked up at once.
pub fn look_anew() {
    if !matches!(status(), Status::Checking | Status::Loading(..)) {
        CAME_LATER.store(true, Ordering::Relaxed);
        start();
    }
}

/// In a thread; the answer is the status.
fn look(load: bool) {
    let _ = std::thread::Builder::new().name("update-check".into()).spawn(move || match alone(|| check(load)) {
        Ok(s) => set_status(s),
        Err(e) => {
            log::info!("update check: {e:#}");
            set_status(Status::Failed(format!("{e:#}")));
        }
    });
}

/// Two running programs with the same folder would load into the same files: the other one does it.
fn alone(work: impl FnOnce() -> Result<Status>) -> Result<Status> {
    let _lock = match home::lock(&dir().join("lock")) {
        Lock::Taken => return Ok(Status::Idle),
        ours => ours,
    };
    work()
}

/// A match is over, and nobody has looked since.
static AFTER_MATCH: AtomicBool = AtomicBool::new(false);

/// Back from a match: the menu looks at once whether there is a newer version, however long the match
/// was. Whoever plays all evening gets it between two matches.
pub fn after_match() {
    AFTER_MATCH.store(true, Ordering::Relaxed);
}

/// In the menu, never in a match: asks again for what was not there yet. Until there is an answer
/// everything stays as it is. `reading`: the page about the versions is open, whoever is there wants
/// to know it now.
pub fn look_again(reading: bool) {
    let asked = ASKED.lock().unwrap().map(|t| t.elapsed());
    let after = AFTER_MATCH.load(Ordering::Relaxed) && is_due_after_match(&status(), asked);
    if !(is_due(&status(), asked, reading) || after || has_room_now()) || !enabled() || own_suffix().is_none() {
        return;
    }
    AFTER_MATCH.store(false, Ordering::Relaxed);
    *ASKED.lock().unwrap() = Some(Instant::now());
    let before = status();
    let load = crate::settings::updates() != Updates::Ask;
    let _ = std::thread::Builder::new().name("update-check".into()).spawn(move || match alone(|| check(load)) {
        // (another program that is running looks after it)
        Ok(Status::Idle) => {}
        Ok(s) => {
            if matches!(s, Status::Ready(_) | Status::There(_)) && s != before {
                CAME_LATER.store(true, Ordering::Relaxed);
            }
            set_status(s);
        }
        Err(e) => {
            log::info!("update check: {e:#}");
            set_status(before);
        }
    });
}

/// There was no room for the new version, and now there is. (Asked in every frame, looked up from
/// time to time.)
fn has_room_now() -> bool {
    static LOOKED: Mutex<Option<Instant>> = Mutex::new(None);
    let lately = |at: &Mutex<Option<Instant>>, time: Duration| at.lock().unwrap().is_some_and(|t| t.elapsed() < time);
    if !matches!(status(), Status::Full(..)) || lately(&LOOKED, ROOM_AGAIN) || lately(&ASKED, SOON) {
        return false;
    }
    *LOOKED.lock().unwrap() = Some(Instant::now());
    let need = *NEEDED.lock().unwrap();
    need.is_some_and(|n| n.missing(room(&dir()), home::program_folder().as_deref().and_then(room)).is_none())
}

/// How long until the free room is looked up again.
const ROOM_AGAIN: Duration = Duration::from_secs(5);
/// And so long after the last question at least (there may be room, but no net).
const SOON: Duration = Duration::from_secs(60);

/// What the version needs that there was no room for. `None`: the disk was full although there
/// seemed to be room, so nobody can tell when there is.
static NEEDED: Mutex<Option<Need>> = Mutex::new(None);

/// It is time for another look, `asked` after the last one.
fn is_due(now: &Status, asked: Option<Duration>, reading: bool) -> bool {
    match now {
        Status::UpToDate | Status::NotYet | Status::Failed(_) if reading => asked.is_some_and(|t| t >= SOON),
        Status::UpToDate => asked.is_some_and(|t| t >= WHILE),
        Status::NotYet => asked.is_none_or(|t| t >= AGAIN),
        Status::There(_) | Status::Ready(_) | Status::Closed(_) | Status::Full(..) | Status::Failed(_) => asked.is_some_and(|t| t >= HOUR),
        Status::Idle | Status::Checking | Status::Loading(..) => false,
    }
}

/// The same after a match: whatever is known, there may be a newer one by now. (Only not twice in a
/// minute, for matches that end at once.)
fn is_due_after_match(now: &Status, asked: Option<Duration>) -> bool {
    !matches!(now, Status::Idle | Status::Checking | Status::Loading(..)) && asked.is_none_or(|t| t >= SOON)
}

/// The newest release with a package for this system, of those after `ours` and up to the
/// newest one; `all` may name them in any order. `tests`: also those that are made to be tried.
fn newest_with_package<'a>(newest: &'a serde_json::Value, all: &'a serde_json::Value, suffix: &str, ours: &str, tests: bool) -> Option<(&'a serde_json::Value, String, Package)> {
    let end = version_of(newest)?;
    let mut found: Option<(&serde_json::Value, String, Package)> = None;
    for r in [newest].into_iter().chain(all.as_array().into_iter().flatten()) {
        let Some(v) = version_of(r) else { continue };
        if is_out(r, tests) && newer(&v, found.as_ref().map_or(ours, |f| f.1.as_str())) && !newer(&v, &end) && let Ok(p) = Package::of(r, suffix) {
            found = Some((r, v, p));
        }
    }
    found
}

fn version_of(release: &serde_json::Value) -> Option<String> {
    // (the project has other tags, too: those of files that are kept)
    let tag = release["tag_name"].as_str()?.strip_prefix('v')?;
    tag.starts_with(|c: char| c.is_ascii_digit()).then(|| tag.into())
}

fn is_out(release: &serde_json::Value, tests: bool) -> bool {
    let is = |k: &str| release[k].as_bool() == Some(true);
    !is("draft") && (tests || !is("prerelease"))
}

/// Of all that are out the one with the highest number.
fn highest(all: &serde_json::Value) -> Option<&serde_json::Value> {
    let known = all.as_array()?.iter().filter(|r| is_out(r, true)).filter_map(|r| Some((version_of(r)?, r)));
    known.reduce(|a, b| if newer(&b.0, &a.0) { b } else { a }).map(|a| a.1)
}

/// Keep what is new in a release, in all languages, if it says so.
fn history_of(release: &serde_json::Value) -> Result<()> {
    let assets = release["assets"].as_array().context("no assets")?;
    let file = assets.iter().find(|a| a["name"].as_str() == Some(crate::whatsnew::NEXT)).context("only in English")?;
    let mut r = agent(ASKING).get(file["browser_download_url"].as_str().context("no address")?).header("User-Agent", &format!("wusel-engine/{VERSION}")).call()?;
    crate::whatsnew::cache_history(&r.body_mut().read_to_vec()?)
}

/// At most so many patches are taken one after the other.
const ROW: usize = 4;

/// The patches that lead from `ours` to `version`, the first one first, each with the version it
/// makes. `None`: one of them is not there, or together they are not much smaller than the package,
/// which has `whole` bytes.
fn patches_to(version: &str, ours: &str, known: &[&serde_json::Value], system: &str, whole: u64) -> Option<Vec<(String, Package)>> {
    let (mut all, mut to, mut size) = (Vec::new(), version.to_string(), 0);
    while to != ours {
        let release = known.iter().find(|r| version_of(r).as_ref() == Some(&to))?;
        let (start, end) = (format!("{OURS}{to}-from-"), format!("{system}.patch"));
        let patch = Package::named(release, &start, &end).ok()?;
        let from = patch.name.strip_prefix(&start)?.strip_suffix(&end)?.to_string();
        size += patch.size;
        if all.len() == ROW || patch.size == 0 || size > whole / 2 {
            return None;
        }
        all.push((std::mem::replace(&mut to, from), patch));
    }
    all.reverse();
    Some(all)
}

/// The new version out of this one and what has changed since: the name of its package in `dir()` and its
/// SHA-256. `None`: it has to be loaded as a whole.
fn from_patches(version: &str, known: &[&serde_json::Value], suffix: &str, whole: Need, tell: &mut dyn FnMut(f32)) -> Option<(String, String)> {
    // (it was installed already, and that did not work out: another time in the other way)
    if tried(version) {
        return None;
    }
    let system = system_of(suffix)?;
    let patches = patches_to(version, VERSION, known, system, whole.package)?;
    let (program, _) = install_target().ok()?;
    // (the new files in one, and on the way those of a version in between)
    let package = patches.iter().map(|p| p.1.size).sum::<u64>() + whole.unpacked * patches.len().min(2) as u64;
    if (Need { package, ..whole }).missing(room(&dir()), room(&program)).is_some() {
        return None;
    }
    patch_up(&patches, system, &program, &dir(), tell).inspect_err(|e| log::info!("update: no patches, the whole package: {e:#}")).ok()
}

/// Load the patches and make the new package in `to` out of the program in the folder `program`.
/// Its name and SHA-256; or an error, and nothing is left of it.
fn patch_up(patches: &[(String, Package)], system: &str, program: &Path, to: &Path, tell: &mut dyn FnMut(f32)) -> Result<(String, String)> {
    let work = to.join(PATCHES);
    let _ = std::fs::remove_dir_all(&work);
    let made = (|| -> Result<(String, String)> {
        std::fs::create_dir_all(&work)?;
        let all = patches.iter().map(|p| p.1.size).sum::<u64>().max(1) as f32;
        let (mut here, mut old, mut name, mut sum) = (0.0, program.to_path_buf(), String::new(), String::new());
        for (n, (version, patch)) in patches.iter().enumerate() {
            let size = patch.size as f32;
            let file = patch.fetch(&work, &mut |part| {
                tell((here + part * size) / all);
                true
            })?;
            here += size;
            name = format!("{OURS}{version}{system}{TAR}");
            let tar = work.join(&name);
            // (a handheld's package has the program's folder beside a script)
            let in_old = |path: &str| old.join(path.strip_prefix(HANDHELD).and_then(|p| p.strip_prefix('/')).unwrap_or(path));
            sum = wusel_patch::apply(&file, &mut |path| Ok(Box::new(std::fs::File::open(in_old(path))?)), &tar)?;
            std::fs::remove_file(&file)?;
            if n + 1 < patches.len() {
                let between = work.join("between");
                let _ = std::fs::remove_dir_all(&between);
                unpack(&tar, &between)?;
                std::fs::remove_file(&tar)?;
                old = top_of(&between)?;
            }
        }
        wusel_setup::swap(&work.join(&name), &to.join(&name))?;
        Ok((name, sum))
    })();
    let _ = std::fs::remove_dir_all(&work);
    made
}

/// The folder in `dir()` where that is done.
const PATCHES: &str = "patches";

/// Look for a newer release, and if there is one, cache the notes, download (`load`) and verify it.
fn check(load: bool) -> Result<Status> {
    let tests = crate::settings::test_versions();
    let last = |n: u32| get_json(&format!("{}/{REPO}/releases?per_page={n}", api()));
    // (what is made to be tried is never the "latest" one there. A short list: somebody waits for it)
    let latest = if tests { highest(&last(10)?).context("no releases")?.clone() } else { release(None)? };
    let tag = latest["tag_name"].as_str().context("no tag")?;
    if !newer(tag, VERSION) {
        return Ok(Status::UpToDate);
    }
    // the notes of recent releases (for "what's new", also offline later)
    let all = last(30).unwrap_or_else(|_| serde_json::json!([latest]));
    crate::whatsnew::cache_notes(&all);
    let suffix = own_suffix().context("no package for this platform")?;
    let Some((from, version, package)) = newest_with_package(&latest, &all, suffix, VERSION, tests) else {
        log::info!("update: {tag} has nothing for this system yet");
        return Ok(Status::NotYet);
    };
    if was_tried(&version) {
        log::warn!("update: {version} was installed a moment ago, and this is still {VERSION}");
        return Ok(Status::NotYet);
    }
    if let Err(e) = history_of(from) {
        log::info!("what is new in {version}: {e:#}");
    }
    if let Some((folder, e)) = home::program_folder().and_then(|f| home::can_write(&f).err().map(|e| (f, e))) {
        log::warn!("update: {version} is there, but nothing can be written to {}: {e}", folder.display());
        return Ok(Status::Closed(version));
    }
    std::fs::create_dir_all(dir())?;
    if read_pending().is_some_and(|p| p.version == version && dir().join(&p.file).is_file()) {
        return Ok(Status::Ready(version));
    }
    // (of one that was stopped with the program)
    for e in std::fs::read_dir(dir())?.flatten() {
        if e.path().extension().is_some_and(|x| x == PART) {
            let _ = std::fs::remove_file(e.path());
        }
    }
    let _ = std::fs::remove_dir_all(dir().join(PATCHES));
    let full = |missing: u64, need: Option<Need>| {
        log::warn!("update: {version} is there, but there is no room for it: {} MB are missing", missing.div_ceil(1 << 20));
        *NEEDED.lock().unwrap() = need;
        Ok(Status::Full(version.clone(), missing))
    };
    let need = Need::of(&package.name, package.size);
    let missing = || package.missing(&dir(), home::program_folder().as_deref());
    if let Some(missing) = missing() {
        return full(missing, Some(need));
    }
    if !load {
        return Ok(Status::There(version));
    }
    set_status(Status::Loading(version.clone(), 0));
    let mut told = 0;
    let mut tell = |part: f32| {
        // (the last percent is there when it is checked)
        let now = (part * 99.0) as u8;
        if now != std::mem::replace(&mut told, now) {
            set_status(Status::Loading(version.clone(), now));
        }
    };
    let known: Vec<_> = [&latest].into_iter().chain(all.as_array().into_iter().flatten()).collect();
    let (name, sum) = match from_patches(&version, &known, suffix, need, &mut tell) {
        Some((name, sum)) => (name, Some(sum)),
        None => {
            let loaded = package.fetch(&dir(), &mut |part| {
                tell(part);
                true
            });
            match loaded {
                // (somebody else has filled the disk meanwhile)
                Err(e) if is_full(&e) => {
                    let missing = missing();
                    return full(missing.unwrap_or(package.size), missing.map(|_| need));
                }
                other => other?,
            };
            (package.name.clone(), None)
        }
    };
    std::fs::write(pending_file(), serde_json::to_vec(&Pending { version: version.clone(), file: name.clone(), sum })?)?;
    // an older package that was put off
    let made = system_of(suffix).map(|s| format!("{s}{TAR}"));
    let is_ours = |n: &str| n.ends_with(suffix) || made.as_ref().is_some_and(|m| n.ends_with(m));
    for e in std::fs::read_dir(dir())?.flatten() {
        if e.file_name().to_str().is_some_and(|n| n != name && is_ours(n)) {
            let _ = std::fs::remove_file(e.path());
        }
    }
    log::info!("update: {version} is ready");
    Ok(Status::Ready(version))
}

fn read_pending() -> Option<Pending> {
    serde_json::from_slice(&std::fs::read(pending_file()).ok()?).ok()
}

/// The version that was installed last: if the program is not that one although it was started
/// again, the package is wrong, and nobody is to load it over and over.
fn tried_file() -> PathBuf {
    dir().join("tried")
}

/// However long ago that was.
fn tried(version: &str) -> bool {
    std::fs::read_to_string(tried_file()).is_ok_and(|v| v == version)
}

fn was_tried(version: &str) -> bool {
    let now = |f: &Path| std::fs::metadata(f).and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().is_ok_and(|e| e < AGAIN));
    tried(version) && now(&tried_file())
}

/// At start, before the window: install a waiting update and start the new
/// version in place of this one. Returns only when there was nothing to do
/// (or it failed: this version runs on). `opens`: somebody has opened something with it, which
/// comes first.
pub fn install_pending(opens: bool) {
    cleanup_old();
    // (one that was loaded before somebody switched them off waits, too)
    if enabled() && !opens && let Err(e) = install_waiting(|| std::env::args_os().skip(1).collect()) {
        log::warn!("update: {e:#}");
    }
}

/// What was loaded and is still wanted: newer than this version, and no test version for somebody
/// who does not want them any more. Anything else goes.
fn waiting() -> Option<(Pending, PathBuf)> {
    let p = read_pending()?;
    let file = dir().join(&p.file);
    let wanted = !is_test(&p.version) || crate::settings::test_versions();
    if newer(&p.version, VERSION) && wanted && file.is_file() {
        return Some((p, file));
    }
    let _ = std::fs::remove_file(pending_file());
    let _ = std::fs::remove_file(&file);
    None
}

/// Ends the program if it worked.
fn install_waiting(arguments: impl Fn() -> Vec<OsString>) -> Result<()> {
    if !on_our_own() {
        return Ok(());
    }
    let Some((p, file)) = waiting() else { return Ok(()) };
    if cfg!(target_os = "android") {
        // the system installer runs once the activity is up (`android_install`)
        return Ok(());
    }
    // (another one that is loading or installing right now: then the next start does it)
    let _lock = match home::lock(&dir().join("lock")) {
        Lock::Taken => bail!("another one installs it right now"),
        ours => ours,
    };
    if let Some(sum) = &p.sum && !sha256_hex(&file).is_ok_and(|s| s == *sum) {
        let _ = std::fs::remove_file(pending_file());
        let _ = std::fs::remove_file(&file);
        bail!("{} is damaged (checksum), it is loaded anew", p.file);
    }
    let _ = std::fs::write(tried_file(), &p.version);
    match install(&file) {
        Ok(exe) => {
            log::info!("update: installed {}", p.version);
            let _ = std::fs::remove_file(pending_file());
            let _ = std::fs::remove_file(&file);
            // (the old version's: the new one is unpacked beside it)
            if let Some(folder) = home::unpacked() {
                let _ = std::fs::remove_dir_all(folder);
            }
            restart(&exe, arguments())
        }
        Err(e) => {
            let _ = std::fs::remove_file(pending_file());
            // (it would only take room: it is loaded anew)
            let _ = std::fs::remove_file(&file);
            let _ = std::fs::remove_dir_all(dir().join("stage"));
            Err(e).with_context(|| format!("installing {} failed", p.version))
        }
    }
}

/// This version once more, from the beginning.
pub(crate) fn start_again() {
    match home::program() {
        Ok(exe) => _ = restart(&exe, std::env::args_os().skip(1).collect()).inspect_err(|e| log::warn!("{e:#}")),
        Err(e) => log::warn!("starting again: {e}"),
    }
}

/// Start `exe` and end this process.
fn restart(exe: &Path, arguments: Vec<OsString>) -> Result<()> {
    home::leave();
    // (the next one shows every savegame)
    crate::savegame::finish();
    crate::home::own::goes_on(home::command(exe).args(arguments)).spawn().with_context(|| format!("starting {}", exe.display()))?;
    std::process::exit(0)
}

/// "Restart now" in the menu: install the waiting update and restart. On a
/// phone the system's installer comes up in front of this version, which stays
/// if the player says no there. Elsewhere this ends the program, or it says why it does not.
/// `next`: what the new version does first, as arguments.
pub fn restart_now(next: &[String]) -> Option<String> {
    #[cfg(target_os = "android")]
    {
        let _ = next;
        android_install(true);
    }
    #[cfg(not(target_os = "android"))]
    if let Err(e) = install_waiting(|| {
        let mut all = crate::releases::own_arguments(std::env::args_os().skip(1));
        all.extend(next.iter().map(OsString::from));
        all
    }) {
        log::warn!("update: {e:#}");
        let why = format!("{e:#}");
        set_status(Status::Failed(why.clone()));
        return Some(why);
    }
    None
}

/// The program's folder (macOS: the .app bundle) and the program.
fn install_target() -> Result<(PathBuf, PathBuf)> {
    let exe = home::plain(std::env::current_exe()?.canonicalize()?);
    if cfg!(target_os = "macos") {
        // …/Wusel Engine.app/Contents/MacOS/wusel-engine
        let app = exe.ancestors().nth(3).context("not inside an .app")?.to_path_buf();
        anyhow::ensure!(app.extension().is_some_and(|e| e == "app"), "not inside an .app");
        return Ok((app, exe));
    }
    Ok((exe.parent().context("no folder")?.to_path_buf(), exe))
}

/// The program's folder in a handheld's package, which has the launcher script beside it.
const HANDHELD: &str = "wuselengine";

/// What is the program's folder in a package that was unpacked to `stage`: it holds one top folder
/// (or the .app on macOS).
fn top_of(stage: &Path) -> Result<PathBuf> {
    let mut top: Vec<PathBuf> = std::fs::read_dir(stage)?.flatten().map(|e| e.path()).collect();
    Ok(if stage.join(HANDHELD).is_dir() && std::env::var_os("WUSEL_PORTMASTER").is_some() {
        stage.join(HANDHELD)
    } else if top.len() == 1 && top[0].is_dir() {
        top.remove(0)
    } else {
        stage.to_path_buf()
    })
}

/// Unpack `package` and put it in place of the running version; the
/// program to start.
fn install(package: &Path) -> Result<PathBuf> {
    if let Some(image) = home::image() {
        replace_image(package, &image)?;
        return Ok(image);
    }
    let (target, exe) = install_target()?;
    // two of us may have folders of their own for their data, but lie in the same one
    // (macOS: that is the .app, which is moved away)
    let alone = if cfg!(target_os = "macos") { Alone::with(target.with_extension("update")) } else { Alone::in_folder(&target) };
    let _alone = alone.context("another one installs it right now")?;
    let stage = dir().join("stage");
    let _ = std::fs::remove_dir_all(&stage);
    std::fs::create_dir_all(&stage)?;
    unpack(package, &stage)?;
    let root = top_of(&stage)?;
    if cfg!(target_os = "macos") {
        let old = target.with_extension("app.old");
        let _ = std::fs::remove_dir_all(&old);
        std::fs::rename(&target, &old).context("moving the old version aside")?;
        if let Err(e) = std::fs::rename(&root, &target) {
            let _ = std::fs::rename(&old, &target);
            return Err(e).context("putting the new version in place");
        }
        let _ = std::fs::remove_dir_all(&stage);
        return Ok(exe);
    }
    // every file: the old one aside (a running program can be renamed on
    // every system), the new one in its place
    let (mut moved, mut placed) = (Vec::new(), Vec::new());
    let result = (|| -> Result<()> {
        for f in walk(&root) {
            let rel = f.strip_prefix(&root)?;
            let dest = target.join(rel);
            if let Some(d) = dest.parent() {
                std::fs::create_dir_all(d)?;
            }
            moved.extend(wusel_setup::aside(&dest)?.map(|old| (dest.clone(), old)));
            wusel_setup::swap(&f, &dest).or_else(|_| std::fs::copy(&f, &dest).map(|_| ()))?;
            placed.push(rel.to_path_buf());
        }
        Ok(())
    })();
    if let Err(e) = result {
        // put the old files back
        for (dest, old) in moved.into_iter().rev() {
            let _ = std::fs::remove_file(&dest);
            let _ = wusel_setup::swap(&old, &dest);
        }
        return Err(e).context("the program folder is not writable");
    }
    let _ = std::fs::remove_dir_all(&stage);
    // the old files go on the next start (a running program cannot be deleted everywhere)
    let mut later = Later::read(&crate::paths::user_dir());
    later.0.extend(moved.into_iter().map(|(_, old)| old));
    later.write();
    // (for the day the program is removed)
    wusel_setup::note_files(&target, &placed);
    Ok(exe)
}

/// The new AppImage under the name of the old one, which may still run: it stays whole until then.
fn replace_image(new: &Path, image: &Path) -> Result<()> {
    use std::io::{Seek, Write};
    let mut name = image.file_name().context("no name")?.to_os_string();
    name.push(".part");
    let part = image.with_file_name(name);
    // (what is left of one that was stopped is written again, by one of us)
    let mut file = match home::lock(&part) {
        Lock::Ours(file) => file,
        Lock::Taken => bail!("another one installs it right now"),
        Lock::Impossible => std::fs::File::create(&part).with_context(|| part.display().to_string())?,
    };
    let mut work = || -> Result<()> {
        file.set_len(0)?;
        file.rewind()?;
        std::io::copy(&mut std::fs::File::open(new)?, &mut file)?;
        file.flush()?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(image)?.permissions().mode();
            file.set_permissions(std::fs::Permissions::from_mode(mode | 0o500))?;
        }
        file.sync_all()?;
        std::fs::rename(&part, image)?;
        Ok(())
    };
    work().inspect_err(|_| _ = std::fs::remove_file(&part)).with_context(|| image.display().to_string())
}

/// Leftovers of the last update (the old program files it moved aside).
fn cleanup_old() {
    if cfg!(target_os = "macos") {
        if let Ok((target, _)) = install_target() {
            let _ = std::fs::remove_dir_all(target.with_extension("app.old"));
        }
        return;
    }
    Later::read(&crate::paths::user_dir()).delete();
}

pub(crate) fn walk(root: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else {
                out.push(p);
            }
        }
    }
    out
}

/// Unpack a `.zip`, a `.tar.gz` or a `.tar` into `to` (no path may leave it).
pub(crate) fn unpack(package: &Path, to: &Path) -> Result<()> {
    let name = package.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    std::fs::create_dir_all(to)?;
    let plain = name.ends_with(TAR);
    if plain || name.ends_with(".tar.gz") {
        let f = std::io::BufReader::new(std::fs::File::open(package)?);
        let files: Box<dyn std::io::Read> = if plain { Box::new(f) } else { Box::new(flate2::read::GzDecoder::new(f)) };
        let mut a = tar::Archive::new(files);
        a.set_preserve_permissions(true);
        // (one that was made out of a `.zip` has no times)
        a.set_preserve_mtime(!plain);
        // `unpack_in` refuses entries outside `to`
        for e in a.entries()? {
            e?.unpack_in(to)?;
        }
        return Ok(());
    }
    let f = std::fs::File::open(package)?;
    let mut z = zip::ZipArchive::new(f)?;
    for i in 0..z.len() {
        let mut e = z.by_index(i)?;
        let Some(rel) = e.enclosed_name() else { bail!("a bad path in the package") };
        let dest = to.join(rel);
        if e.is_dir() {
            std::fs::create_dir_all(&dest)?;
            continue;
        }
        if let Some(d) = dest.parent() {
            std::fs::create_dir_all(d)?;
        }
        let mut out = std::fs::File::create(&dest)?;
        std::io::copy(&mut e, &mut out)?;
        #[cfg(unix)]
        if let Some(mode) = e.unix_mode() {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&dest, std::fs::Permissions::from_mode(mode));
        }
    }
    Ok(())
}

/// Android: hand a waiting update to the system installer (the player
/// confirms there). The package goes to the app's cache, where the app's
/// provider serves it. It waits until the new version runs, without another
/// download: a start asks once for each version (`by_player` false), and who
/// said no finds "Restart now" in the menu.
#[cfg(target_os = "android")]
pub fn android_install(by_player: bool) {
    if BUILT_WITHOUT || crate::platform::get().manages_updates() {
        return;
    }
    let Some(cache) = crate::android::cache_dir() else { return };
    let (updates, name) = (cache.join("updates"), "update.apk");
    let served = updates.join(name);
    let Some((Pending { version, .. }, file)) = waiting() else {
        // nothing to do, or this is the new version
        let _ = std::fs::remove_dir_all(&updates);
        let _ = std::fs::remove_dir_all(dir());
        return;
    };
    let asked = dir().join("asked");
    if !by_player && std::fs::read_to_string(&asked).is_ok_and(|v| v == version) {
        return;
    }
    let _ = std::fs::write(&asked, &version);
    let _ = std::fs::create_dir_all(&updates);
    // (the same file under a second name; a copy if that cannot be)
    let _ = std::fs::remove_file(&served);
    if std::fs::hard_link(&file, &served).is_err() && std::fs::copy(&file, &served).is_err() {
        return;
    }
    crate::android::install_update(name);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions() {
        assert!(newer("0.3.10", "0.3.9"));
        assert!(newer("v1.0.0", "0.9.99"));
        assert!(!newer("0.3.9", "0.3.9"));
        assert!(!newer("0.3.8", "0.3.9"));
        // a test version comes after the finished one before it and before all that follow
        let all = ["0.5.2814", "0.5.2814-3", "0.5.2814-20", "0.5.2815", "0.5.2815-21", "0.6.1"];
        assert!(all.windows(2).all(|w| newer(w[1], w[0]) && !newer(w[0], w[1])));
        assert_eq!(all.map(is_test), [false, true, true, false, true, false]);
    }

    /// Every few minutes where this is the newest one, every hour where a newer one is known; at once
    /// for whoever reads about the versions; not while one is being looked for, and not where nobody
    /// has looked yet (that is up to the start of the program).
    #[test]
    fn looks_again_after_a_while() {
        let v = || String::from("9.9.9");
        for known in [Status::Ready(v()), Status::There(v()), Status::Closed(v()), Status::Failed(String::new())] {
            assert!(!is_due(&known, None, false) && !is_due(&known, Some(HOUR / 2), false) && is_due(&known, Some(HOUR), false));
        }
        let newest = Status::UpToDate;
        assert!(!is_due(&newest, None, false) && !is_due(&newest, Some(WHILE / 2), false) && is_due(&newest, Some(WHILE), false));
        for unsure in [Status::UpToDate, Status::NotYet, Status::Failed(String::new())] {
            assert!(!is_due(&unsure, Some(SOON / 2), true) && is_due(&unsure, Some(SOON), true));
        }
        assert!(!is_due(&Status::Ready(v()), Some(SOON), true));
        assert!(is_due(&Status::NotYet, None, false) && is_due(&Status::NotYet, Some(AGAIN), false));
        for busy in [Status::Idle, Status::Checking, Status::Loading(v(), 5)] {
            assert!(!is_due(&busy, Some(HOUR * 9), false) && !is_due(&busy, Some(HOUR * 9), true));
            assert!(!is_due_after_match(&busy, Some(HOUR * 9)));
        }
        // after a match at once, also where a version is known already
        for known in [Status::UpToDate, Status::NotYet, Status::Ready(v()), Status::There(v()), Status::Closed(v()), Status::Failed(String::new())] {
            assert!(!is_due_after_match(&known, Some(SOON / 2)) && is_due_after_match(&known, Some(SOON)));
        }
    }

    /// Also the updaters of old releases go by the end of the name: nothing else may have it.
    #[test]
    fn takes_the_package_of_the_players() {
        let Some(suffix) = asset_suffix() else { return };
        let engine = format!("wusel-engine-0.6.1{suffix}");
        let names = ["SHA256SUMS", &format!("wusel-engine-wz-0.6.1{suffix}"), "wusel-tool-0.6.1-linux.tar.gz", "wusel-tool-0.6.1-windows.zip", "wusel-engine-0.6.1-setup.exe", &engine];
        assert_eq!(names.iter().filter(|n| n.ends_with(suffix)).count(), 2);
        let assets: Vec<_> = names.iter().map(|n| serde_json::json!({ "name": n, "browser_download_url": format!("https://example.org/{n}") })).collect();
        let package = Package::of(&serde_json::json!({ "assets": assets }), suffix).unwrap();
        assert_eq!((package.name, package.url), (engine.clone(), format!("https://example.org/{engine}")));
        let other = Package::named(&serde_json::json!({ "assets": assets }), "wusel-engine-wz-", suffix).unwrap();
        assert_eq!(other.name, names[1]);
        // the lasting name ends like the one with a version
        let two = ["Wusel-Engine-x86_64.AppImage", "wusel-engine-0.6.1-x86_64.AppImage.zsync", "wusel-engine-0.6.1-x86_64.AppImage", "SHA256SUMS"];
        let assets: Vec<_> = two.iter().map(|n| serde_json::json!({ "name": n, "browser_download_url": n })).collect();
        assert_eq!(Package::of(&serde_json::json!({ "assets": assets }), IMAGE).unwrap().name, two[2]);
    }

    /// One system's package may come later than the others.
    #[test]
    fn takes_the_newest_release_with_a_package() {
        let Some(suffix) = asset_suffix() else { return };
        let release = |v: &str, names: &[String]| {
            let assets: Vec<_> = names.iter().map(|n| serde_json::json!({ "name": n, "browser_download_url": format!("https://example.org/{v}/{n}") })).collect();
            serde_json::json!({ "tag_name": format!("v{v}"), "assets": assets })
        };
        let whole = |v: &str| release(v, &[format!("wusel-engine-{v}{suffix}"), "SHA256SUMS".into()]);
        // others have theirs already; the Warpzone build is not ours
        let part = |v: &str| release(v, &[format!("wusel-engine-{v}-other.zip"), format!("wusel-engine-wz-{v}{suffix}"), "SHA256SUMS".into()]);
        let found = |newest: &serde_json::Value, all: Vec<serde_json::Value>, ours: &str| newest_with_package(newest, &all.into(), suffix, ours, false).map(|f| (f.1, f.2.name));
        let is = |v: &str| Some((v.to_string(), format!("wusel-engine-{v}{suffix}")));

        assert_eq!(found(&whole("0.5.30"), vec![], "0.5.9"), is("0.5.30"));
        assert_eq!(found(&whole("0.5.30"), vec![whole("0.5.9"), whole("0.5.20"), whole("0.5.30")], "0.5.9"), is("0.5.30"));
        // the one before it, whatever the order; nothing if we have that already
        let all = || vec![whole("0.5.10"), part("0.5.30"), whole("0.5.20"), whole("0.5.8")];
        assert_eq!(found(&part("0.5.30"), all(), "0.5.9"), is("0.5.20"));
        assert_eq!(found(&part("0.5.30"), all(), "0.5.20"), None);
        // without its checksums it is not whole
        assert_eq!(found(&release("0.5.30", &[format!("wusel-engine-0.5.30{suffix}")]), vec![], "0.5.9"), None);
        // neither what is not out nor what was taken back
        let mut early = whole("0.5.25");
        early["prerelease"] = true.into();
        assert_eq!(found(&part("0.5.30"), vec![early, whole("0.5.31"), whole("0.5.20")], "0.5.9"), is("0.5.20"));

        // who wants test versions, too, gets the highest number of all, in whatever order they are
        let test = |v: &str| {
            let mut r = whole(v);
            r["prerelease"] = true.into();
            r
        };
        let tried = |all: Vec<serde_json::Value>, ours: &str| {
            let all = all.into();
            let end = highest(&all)?;
            newest_with_package(end, &all, suffix, ours, true).map(|f| f.1)
        };
        // (other tags are no versions, and a draft is not out)
        let mut draft = test("0.5.30-9");
        draft["draft"] = true.into();
        let kept = serde_json::json!({ "tag_name": "online-setup-1", "prerelease": true });
        let all = || vec![kept.clone(), whole("0.5.29"), test("0.5.30-7"), draft.clone(), whole("0.5.30"), test("0.5.30-12"), test("0.5.29-6")];
        assert_eq!(tried(all(), "0.5.29").as_deref(), Some("0.5.30-12"));
        assert_eq!(tried(all(), "0.5.30-7").as_deref(), Some("0.5.30-12"));
        assert_eq!(tried(all(), "0.5.30-12"), None);
        // the next finished one is newer than all of them
        assert_eq!(tried([all(), vec![whole("0.5.31")]].concat(), "0.5.30-12").as_deref(), Some("0.5.31"));
        assert_eq!(tried(vec![kept.clone()], "0.5.9"), None);
    }

    #[cfg(unix)]
    #[test]
    fn an_appimage_keeps_its_name() {
        use std::os::unix::fs::PermissionsExt;
        let top = std::env::temp_dir().join(format!("wusel-image-upd-{}", std::process::id()));
        std::fs::create_dir_all(&top).unwrap();
        let (new, image) = (top.join("new"), top.join("Mein Spiel.AppImage"));
        std::fs::write(&new, "the new one").unwrap();
        std::fs::write(&image, "the old one, which is longer").unwrap();
        std::fs::write(top.join("Mein Spiel.AppImage.part"), "of one that was stopped, longer than all others").unwrap();
        std::fs::set_permissions(&image, std::fs::Permissions::from_mode(0o750)).unwrap();
        let running = std::fs::File::open(&image).unwrap();
        replace_image(&new, &image).unwrap();
        assert_eq!(std::fs::read_to_string(&image).unwrap(), "the new one");
        assert_eq!(std::io::read_to_string(running).unwrap(), "the old one, which is longer");
        assert_eq!(std::fs::metadata(&image).unwrap().permissions().mode() & 0o777, 0o750);
        // another one is at it, or the new one is not there: all stays as it is
        let part = home::lock(&top.join("Mein Spiel.AppImage.part"));
        assert!(replace_image(&new, &image).is_err());
        drop(part);
        assert!(replace_image(&top.join("nothing"), &image).is_err());
        assert_eq!(std::fs::read_to_string(&image).unwrap(), "the new one");
        let mut left: Vec<_> = std::fs::read_dir(&top).unwrap().map(|e| e.unwrap().file_name()).collect();
        left.sort();
        assert_eq!(left, ["Mein Spiel.AppImage", "new"]);
        std::fs::remove_dir_all(top).unwrap();
    }

    /// The package, what it unpacks to and a reserve; what is free is counted where each of them goes.
    #[test]
    fn needs_room_for_all_of_it() {
        const MB: u64 = 1 << 20;
        let need = |name: &str| Need::of(name, 100 * MB);
        let whole = |n: Need| (n.package + n.unpacked + n.reserve) / MB;
        let names = ["wusel-engine-9-windows-x86_64.zip", "wusel-engine-9-linux-x86_64.tar.gz", "wusel-engine-9-x86_64.AppImage", "wusel-engine-9-android.apk"];
        assert_eq!(names.map(|n| whole(need(n))), [475, 475, 400, 875]);
        let zip = need(names[0]);
        assert_eq!(zip.missing(Some(475 * MB), Some(475 * MB)), None);
        assert_eq!(zip.missing(Some(475 * MB - 1), None), Some(1));
        // the program lies on another disk than what is loaded
        assert_eq!((zip.missing(Some(900 * MB), Some(375 * MB)), zip.missing(Some(900 * MB), Some(300 * MB))), (None, Some(75 * MB)));
        assert_eq!(zip.missing(Some(0), Some(0)), Some(475 * MB));
        // nobody can tell: it is tried
        assert_eq!(zip.missing(None, None), None);
    }

    /// What is cut off on its way does not stay, nor what was there under its name before.
    #[test]
    fn leaves_nothing_behind() {
        struct Cut(u8);
        impl std::io::Read for Cut {
            fn read(&mut self, to: &mut [u8]) -> std::io::Result<usize> {
                self.0 = self.0.checked_sub(1).ok_or(std::io::ErrorKind::ConnectionReset)?;
                to[..9].fill(7);
                Ok(9)
            }
        }
        let top = std::env::temp_dir().join(format!("wusel-cut-{}", std::process::id()));
        std::fs::create_dir_all(&top).unwrap();
        let left = || std::fs::read_dir(&top).unwrap().map(|e| e.unwrap().file_name()).collect::<Vec<_>>();
        let to = top.join("a.apk");
        let cut = write_whole(&to, Cut(3), &mut |_| true).unwrap_err();
        assert!(!is_full(&cut) && left().is_empty(), "{cut:?}");
        assert!(write_whole(&to, Cut(3), &mut |_| false).is_err() && left().is_empty());
        // a disk without any room
        #[cfg(target_os = "linux")]
        {
            std::os::unix::fs::symlink("/dev/full", top.join("a.part")).unwrap();
            let full = write_whole(&to, &b"new version"[..], &mut |_| true).unwrap_err();
            assert!(is_full(&full) && is_full(&full.context("around it")) && left().is_empty());
        }
        write_whole(&to, &b"new version"[..], &mut |_| true).unwrap();
        assert_eq!((left().len(), std::fs::read(&to).unwrap()), (1, b"new version".to_vec()));
        std::fs::remove_dir_all(top).unwrap();
    }

    /// Once for each version, until it is there.
    #[test]
    fn looks_for_room_now_and_then() {
        let full = Status::Full("9.9.9".into(), 5);
        assert!(!is_due(&full, Some(HOUR / 2), false) && is_due(&full, Some(HOUR), false));
        assert_eq!(full.version(), None, "it cannot take the place of this one yet");
    }

    /// From a server of our own: what is damaged on the way is not kept.
    #[test]
    fn loads_what_the_sums_say() {
        use std::io::{Read, Write};
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let at = format!("http://{}", server.local_addr().unwrap());
        std::thread::spawn(move || {
            for c in server.incoming() {
                let (mut c, mut asked) = (c.unwrap(), [0; 4096]);
                let n = c.read(&mut asked).unwrap();
                let path = String::from_utf8_lossy(&asked[..n]).split(' ').nth(1).unwrap_or_default().to_string();
                let good = "30e4af48343ed4e5b11ac1d072de79d7b02107894975ceda841cce472a63ab33";
                let body = match path.as_str() {
                    "/good/SHA256SUMS" => format!("{good}  wusel-engine-9-x86_64.AppImage\n"),
                    "/bad/SHA256SUMS" => format!("{}  wusel-engine-9-x86_64.AppImage\n", good.replace('3', "8")),
                    _ => "new version".into(),
                };
                write!(c, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).unwrap();
            }
        });
        let to = std::env::temp_dir().join(format!("wusel-fetch-{}", std::process::id()));
        std::fs::create_dir_all(&to).unwrap();
        for (what, right) in [("bad", false), ("good", true)] {
            let asset = |n: &str| serde_json::json!({ "name": n, "browser_download_url": format!("{at}/{what}/{n}") });
            let release = serde_json::json!({ "assets": [asset("wusel-engine-9-x86_64.AppImage"), asset("SHA256SUMS")] });
            let got = Package::of(&release, IMAGE).unwrap().fetch(&to, &mut |_| true);
            assert_eq!(got.is_ok(), right, "{got:?}");
            assert_eq!(std::fs::read_dir(&to).unwrap().count(), if right { 2 } else { 0 });
        }
        std::fs::remove_dir_all(&to).unwrap();
    }

    /// What [`patches_to`] needs of a release: its version and what it has, each with a size.
    fn release_with(version: &str, at: &str, files: &[(String, u64)]) -> serde_json::Value {
        let assets: Vec<_> = files.iter().map(|(n, size)| serde_json::json!({ "name": n, "size": size, "browser_download_url": format!("{at}/{n}") })).collect();
        serde_json::json!({ "tag_name": format!("v{version}"), "assets": assets })
    }

    /// From version to version, as long as that is worth it.
    #[test]
    fn finds_the_way_in_patches() {
        let sums = || ("SHA256SUMS".to_string(), 100);
        let release = |v: &str, from: &str, size: u64| {
            let patch = |system: &str, size| (format!("wusel-engine-{v}-from-{from}{system}.patch"), size);
            release_with(v, "https://example.org", &[(format!("wusel-engine-{v}-linux-x86_64.tar.gz"), 1000), patch("-linux-x86_64", size), patch("-portmaster", 7), sums()])
        };
        let all = [release("0.5.40", "0.5.30", 100), release("0.5.30", "0.5.20", 90), release("0.5.20", "0.5.19", 80), release("0.5.19", "0.5.9", 70), release("0.5.9", "0.5.8", 60)];
        let all: Vec<_> = all.iter().collect();
        let way = |ours: &str, system: &str, whole: u64| {
            let way = patches_to("0.5.40", ours, &all, system, whole)?;
            Some(way.into_iter().map(|(v, p)| (v, p.size)).collect::<Vec<_>>())
        };
        let steps = |steps: &[(&str, u64)]| Some(steps.iter().map(|s| (s.0.to_string(), s.1)).collect::<Vec<_>>());
        assert_eq!(way("0.5.30", "-linux-x86_64", 1000), steps(&[("0.5.40", 100)]));
        assert_eq!(way("0.5.20", "-linux-x86_64", 1000), steps(&[("0.5.30", 90), ("0.5.40", 100)]));
        assert_eq!(way("0.5.30", "-portmaster", 1000), steps(&[("0.5.40", 7)]));
        // not much smaller, or too many of them
        assert_eq!((way("0.5.30", "-linux-x86_64", 199), way("0.5.20", "-linux-x86_64", 379)), (None, None));
        assert!(way("0.5.9", "-linux-x86_64", 1000).is_some() && way("0.5.8", "-linux-x86_64", 1000).is_none());
        // from a version that was made to be tried, from one of somebody's own, for a system that has none
        assert_eq!([way("0.5.30-2", "-linux-x86_64", 1000), way("0.5.0", "-linux-x86_64", 1000), way("0.5.30", "-macos-universal", 1000)], [None, None, None]);
        // nobody may take a patch for a package, and packages that are always whole have none
        let suffixes = ["-windows-x86_64.zip", "-linux-x86_64.tar.gz", "-macos-universal.zip", "-portmaster.zip", IMAGE, "-android.apk"];
        assert!(suffixes.iter().all(|s| Package::of(all[1], s).is_ok_and(|p| p.name.ends_with(s)) == (*s == "-linux-x86_64.tar.gz")));
        assert_eq!(suffixes.map(system_of), [Some("-windows-x86_64"), Some("-linux-x86_64"), Some("-macos-universal"), Some("-portmaster"), None, None]);
    }

    /// Two versions on, with what has changed in each: the same files as in the whole package.
    #[test]
    fn makes_the_new_version_itself() {
        use std::io::{Read, Write};
        let top = std::env::temp_dir().join(format!("wusel-patch-up-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&top);
        let (there, to, program) = (top.join("there"), top.join("to"), top.join("program"));
        for folder in [&there, &to, &program] {
            std::fs::create_dir_all(folder).unwrap();
        }
        let engine = |version: u8| -> Vec<u8> {
            let mut all: Vec<u8> = (0..50_000_u32).flat_map(|n| n.wrapping_mul(0x9e37_79b9).rotate_left(n % 32).to_le_bytes()).collect();
            all.iter_mut().skip(version.into()).step_by(20_000).for_each(|b| *b ^= version);
            all
        };
        let package = |version: u8| {
            let file = there.join(format!("wusel-engine-{version}-linux-x86_64.tar.gz"));
            let mut b = tar::Builder::new(flate2::write::GzEncoder::new(std::fs::File::create(&file).unwrap(), flate2::Compression::fast()));
            for (name, data) in [("wusel-engine", engine(version)), ("README.txt", vec![b'0' + version])] {
                let mut h = tar::Header::new_gnu();
                h.set_size(data.len() as u64);
                h.set_mode(0o755);
                b.append_data(&mut h, format!("wusel-engine-{version}/{name}"), &data[..]).unwrap();
            }
            b.into_inner().unwrap().finish().unwrap();
            file
        };
        let packages = [1, 2, 3].map(package);
        let mut sums = String::new();
        let mut releases = Vec::new();
        for (n, two) in packages.windows(2).enumerate() {
            let name = format!("wusel-engine-{}-from-{}-linux-x86_64.patch", n + 2, n + 1);
            let patch = there.join(&name);
            wusel_patch::make(&two[0], &two[1], &patch).unwrap();
            sums += &format!("{}  {name}\n", sha256_hex(&patch).unwrap());
            releases.push((n + 2, name, std::fs::metadata(&patch).unwrap().len()));
        }
        std::fs::write(there.join("SHA256SUMS"), sums).unwrap();
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let at = format!("http://{}", server.local_addr().unwrap());
        let from = there.clone();
        std::thread::spawn(move || {
            for c in server.incoming() {
                let (mut c, mut asked) = (c.unwrap(), [0; 4096]);
                let n = c.read(&mut asked).unwrap();
                let path = String::from_utf8_lossy(&asked[..n]).split(' ').nth(1).unwrap_or_default().to_string();
                let body = std::fs::read(from.join(path.trim_start_matches('/'))).unwrap_or_default();
                write!(c, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len()).unwrap();
                c.write_all(&body).unwrap();
            }
        });
        let releases: Vec<_> = releases.iter().map(|(v, name, size)| release_with(&v.to_string(), &at, &[(name.clone(), *size), ("SHA256SUMS".into(), 1)])).collect();
        let way = patches_to("3", "1", &releases.iter().collect::<Vec<_>>(), "-linux-x86_64", 1 << 30).unwrap();
        assert_eq!(way.len(), 2);
        let mut told = Vec::new();
        let mut make = || patch_up(&way, "-linux-x86_64", &program, &to, &mut |part| told.push(part));
        // there is no such program, or another one: then nothing is left
        let left = || std::fs::read_dir(&to).unwrap().map(|e| e.unwrap().file_name()).collect::<Vec<_>>();
        assert!(make().is_err() && left().is_empty());
        std::fs::write(program.join("wusel-engine"), engine(2)).unwrap();
        assert!(make().is_err() && left().is_empty());
        std::fs::write(program.join("wusel-engine"), engine(1)).unwrap();
        let (name, sum) = make().unwrap();
        assert!(name == "wusel-engine-3-linux-x86_64.tar" && left() == [name.as_str()], "{name}");
        assert_eq!(sha256_hex(&to.join(&name)).unwrap(), sum);
        unpack(&to.join(name), &to.join("new")).unwrap();
        let new = top_of(&to.join("new")).unwrap();
        assert!(new.ends_with("wusel-engine-3") && std::fs::read(new.join("wusel-engine")).unwrap() == engine(3));
        assert_eq!(std::fs::read(new.join("README.txt")).unwrap(), b"3");
        assert!(told.iter().all(|t| (0.0..=1.01).contains(t)) && told.last().is_some_and(|t| *t > 0.99), "{told:?}");
        std::fs::remove_dir_all(&top).unwrap();
    }

    /// A project with releases of its own, on this computer; it hands on what it is asked for. After
    /// each finished version it has two that are made to be tried.
    fn made_up_project(newest: &'static str, damaged: bool) -> (String, std::sync::mpsc::Receiver<String>) {
        use std::io::{Read, Write};
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let at = format!("http://{}", server.local_addr().unwrap());
        let (tell, asked) = std::sync::mpsc::channel();
        let here = at.clone();
        std::thread::spawn(move || {
            let suffix = asset_suffix().unwrap_or_default();
            let release = |v: &str| {
                let names = [format!("wusel-engine-{v}{suffix}"), format!("wusel-engine-wz-{v}{suffix}"), "SHA256SUMS".into(), crate::whatsnew::NEXT.into()];
                let assets: Vec<_> = names.iter().map(|n| serde_json::json!({ "name": n, "size": 11, "browser_download_url": format!("{here}/{v}/{n}") })).collect();
                serde_json::json!({ "tag_name": format!("v{v}"), "body": "### New\n- a well", "assets": assets, "prerelease": is_test(v) })
            };
            for c in server.incoming() {
                let (mut c, mut said) = (c.unwrap(), [0; 4096]);
                let n = c.read(&mut said).unwrap();
                let path = String::from_utf8_lossy(&said[..n]).split(' ').nth(1).unwrap_or_default().to_string();
                let name = path.rsplit('/').next().unwrap_or_default().to_string();
                let sum = hex::encode(Sha256::digest(if damaged { "another" } else { "new version" }));
                let body = match name.as_str() {
                    "latest" => release(newest).to_string(),
                    n if n.starts_with("releases?") => {
                        let tests = [2, 10].map(|n| release(&format!("{newest}-{n}")));
                        serde_json::json!([release("9.9.8-1"), release("9.9.8"), tests[0], release(newest), tests[1], release("0.0.1")]).to_string()
                    }
                    "SHA256SUMS" => format!("{sum}  wusel-engine-{}{suffix}\n", path.split('/').nth(1).unwrap_or_default()),
                    n if n == crate::whatsnew::NEXT => "[]".into(),
                    _ => "new version".into(),
                };
                let _ = tell.send(name);
                write!(c, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).unwrap();
            }
        });
        (at, asked)
    }

    /// Nothing by itself: `looks_for_the_newest` starts it with a folder and a server of its own.
    #[test]
    fn looks_as_somebody_says() {
        let Ok(scene) = std::env::var("WUSEL_TEST_LOOK") else { return };
        let began = Instant::now();
        let said = match scene.as_str() {
            // (an answer that does not come)
            "wait" => {
                *ASKED.lock().unwrap() = Some(Instant::now());
                set_status(Status::Checking);
                look(true);
                wait();
                status()
            }
            // (what is waiting may be dropped then)
            "start" => Status::Idle,
            _ => check(scene == "load").unwrap_or_else(|e| Status::Failed(format!("{e:#}"))),
        };
        let waiting = if scene == "start" { waiting().map(|w| w.0) } else { read_pending() }.map(|p| p.version);
        let files = std::fs::read_dir(dir()).into_iter().flatten().flatten().filter(|f| f.file_name().to_string_lossy().starts_with("wusel-engine-")).count();
        println!("\nsaid {said:?}, waiting {waiting:?}, packages {files}, {} s", began.elapsed().as_secs());
    }

    #[test]
    fn looks_for_the_newest() {
        if asset_suffix().is_none() {
            return;
        }
        let home = std::env::temp_dir().join(format!("wusel-look-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(&home).unwrap();
        let room = std::cell::Cell::new(4_u64 << 30);
        let look = |scene: &str, at: &str| {
            let mut c = std::process::Command::new(std::env::current_exe().unwrap());
            c.args(["--exact", "updater::tests::looks_as_somebody_says", "--nocapture"]);
            let out = c.env("WUSEL_TEST_LOOK", scene).env("WUSEL_RELEASES", at).env("WUSEL_HOME", &home).env("WUSEL_ROOM", room.get().to_string()).output().unwrap();
            let out = String::from_utf8_lossy(&out.stdout).into_owned();
            out.lines().find_map(|l| Some(l.split_once("said ")?.1.to_string())).unwrap_or(out)
        };
        // so far nobody wants it: only the newest is asked for, not the package
        let (at, asked) = made_up_project("9.9.9", false);
        let package = |asked: &std::sync::mpsc::Receiver<String>| asked.try_iter().filter(|n| n.starts_with("wusel-engine-")).collect::<Vec<_>>();
        assert!(look("ask", &at).starts_with(r#"There("9.9.9"), waiting None, packages 0"#));
        assert_eq!(package(&asked), [""; 0]);
        // no room for it: nothing is loaded, and what one that was stopped has left goes
        let left = home.join("updates/wusel-engine-9.9.8.part");
        std::fs::write(&left, "half").unwrap();
        room.set(100 << 20);
        for scene in ["ask", "load"] {
            let said = look(scene, &at);
            assert!(said.starts_with(r#"Full("9.9.9", 1048"#) && said.contains("waiting None, packages 0"), "{said}");
        }
        assert!(package(&asked).is_empty() && !left.exists());
        room.set(4 << 30);
        // the newest one, not the one before it, nor Warpzone's build; and only once
        for loads in [1, 0] {
            let said = look("load", &at);
            assert!(said.starts_with(r#"Ready("9.9.9"), waiting Some("9.9.9"), packages 1"#), "{said}");
            let got = package(&asked);
            assert!(got.len() == loads && got.iter().all(|n| n.starts_with("wusel-engine-9.9.9")), "{got:?}");
        }
        std::fs::remove_dir_all(home.join("updates")).unwrap();
        // damaged on its way: nothing of it stays
        let (at, _asked) = made_up_project("9.9.9", true);
        let said = look("load", &at);
        assert!(said.starts_with("Failed(") && said.contains("damaged") && said.contains("waiting None, packages 0"), "{said}");
        // test versions only for who says so; the newest of them, once
        let (at, asked) = made_up_project("9.9.9", false);
        let wants = |tests: u8| std::fs::write(home.join("settings.cfg"), format!("experimental = 1\ntest_versions = {tests}\n")).unwrap();
        wants(1);
        assert!(look("ask", &at).starts_with(r#"There("9.9.9-10"), waiting None, packages 0"#));
        assert!(!asked.try_iter().any(|n| n == "latest"));
        let said = look("load", &at);
        assert!(said.starts_with(r#"Ready("9.9.9-10"), waiting Some("9.9.9-10"), packages 1"#), "{said}");
        assert!(package(&asked).iter().all(|n| n.starts_with("wusel-engine-9.9.9-10")));
        assert!(look("start", &at).starts_with(r#"Idle, waiting Some("9.9.9-10"), packages 1"#));
        // they belong to what is experimental, and go with it
        std::fs::write(home.join("settings.cfg"), "test_versions = 1\n").unwrap();
        assert!(look("ask", &at).starts_with(r#"There("9.9.9")"#));
        wants(1);
        assert!(look("load", &at).starts_with(r#"Ready("9.9.9-10")"#));
        // not any more: one that waits does not come
        wants(0);
        assert!(look("start", &at).starts_with("Idle, waiting None, packages 0"));
        assert!(look("ask", &at).starts_with(r#"There("9.9.9"), waiting None"#));
        // a build of one's own is newer than all releases: nobody looks any further
        let (at, asked) = made_up_project("0.0.2", false);
        assert!(look("load", &at).starts_with("UpToDate, waiting None"));
        assert_eq!(asked.try_iter().collect::<Vec<_>>(), ["latest"]);
        // without a net at once; with one that never answers after three seconds
        let nobody = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let at = format!("http://{}", nobody.local_addr().unwrap());
        let said = look("wait", &at);
        assert!(said.starts_with("Checking") && [" 3 s", " 4 s"].iter().any(|s| said.ends_with(s)), "{said}");
        drop(nobody);
        let said = look("load", &at);
        assert!(said.starts_with("Failed(") && [" 0 s", " 1 s", " 2 s"].iter().any(|s| said.ends_with(s)), "{said}");
        std::fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn unpacks_zip_and_tar() {
        let tmp = std::env::temp_dir().join(format!("wusel-upd-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        // zip
        let zp = tmp.join("a.zip");
        {
            let mut w = zip::ZipWriter::new(std::fs::File::create(&zp).unwrap());
            w.start_file("top/bin/x.txt", zip::write::SimpleFileOptions::default()).unwrap();
            std::io::Write::write_all(&mut w, b"hello").unwrap();
            w.finish().unwrap();
        }
        unpack(&zp, &tmp.join("z")).unwrap();
        assert_eq!(std::fs::read(tmp.join("z/top/bin/x.txt")).unwrap(), b"hello");
        // tar.gz
        let tp = tmp.join("a.tar.gz");
        {
            let gz = flate2::write::GzEncoder::new(std::fs::File::create(&tp).unwrap(), flate2::Compression::fast());
            let mut b = tar::Builder::new(gz);
            let mut h = tar::Header::new_gnu();
            h.set_size(3);
            h.set_mode(0o755);
            h.set_cksum();
            b.append_data(&mut h, "top/y", &b"abc"[..]).unwrap();
            b.into_inner().unwrap().finish().unwrap();
        }
        unpack(&tp, &tmp.join("t")).unwrap();
        assert_eq!(std::fs::read(tmp.join("t/top/y")).unwrap(), b"abc");
        assert_eq!(sha256_hex(&tmp.join("t/top/y")).unwrap(), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        let _ = std::fs::remove_dir_all(&tmp);
    }
}
