//! Automatic updates from the project's releases: at start (unless the
//! player switched it off, the build leaves it out with
//! `WUSEL_UPDATES=off`, or a platform installs updates itself) the newest
//! release is looked up in the background; its package for this platform
//! is downloaded, checked against the release's `SHA256SUMS` and kept until
//! the next start, which installs it before the window opens (or now, when
//! the player chooses "restart now" in the menu). Never during a game.
//!
//! - Windows: the running program is renamed aside, the new one takes its
//!   place (the old one is deleted on the next start).
//! - macOS: the application bundle is replaced.
//! - Linux, Steam Deck, handhelds: the files are replaced in place when
//!   their folder is writable.
//! - Android: the system installer gets the package (the player confirms).
//!
//! The release notes are cached on the way (`whatsnew.rs` shows them).

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;
use wusel_formats::home::{self, Lock};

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
    /// Downloaded and verified: installed at the next start.
    Ready(String),
    Failed(String),
}

static STATUS: Mutex<Status> = Mutex::new(Status::Idle);

pub fn status() -> Status {
    STATUS.lock().unwrap().clone()
}

fn set_status(s: Status) {
    *STATUS.lock().unwrap() = s;
}

/// Whether updates run here at all.
pub fn enabled() -> bool {
    on_our_own() && crate::settings::updates_on()
}

/// Whether this program gets its releases itself: no launcher does, and it is not one that
/// another release has fetched (`releases.rs`).
pub fn on_our_own() -> bool {
    !BUILT_WITHOUT && !crate::platform::get().manages_updates() && crate::releases::beside().is_none()
}

/// A downloaded update waiting for the next start.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
struct Pending {
    version: String,
    /// The package's file name in `dir()`.
    file: String,
}

fn dir() -> PathBuf {
    crate::paths::user_dir().join("updates")
}

fn pending_file() -> PathBuf {
    dir().join("pending.json")
}

/// `a` is newer than `b` (dotted numbers; a leading `v` is ignored).
pub fn newer(a: &str, b: &str) -> bool {
    let parse = |s: &str| -> Vec<u64> { s.trim_start_matches('v').split(['.', '-', '+']).map_while(|p| p.parse().ok()).collect() };
    parse(a) > parse(b)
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

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(600))).build().into()
}

/// A release of the project, as the releases API describes it; `None`: the newest.
pub(crate) fn release(version: Option<&str>) -> Result<serde_json::Value> {
    let which = version.map_or("latest".to_string(), |v| format!("tags/v{v}"));
    get_json(&format!("{API}/{REPO}/releases/{which}"))
}

fn get_json(url: &str) -> Result<serde_json::Value> {
    let mut r = agent()
        .get(url)
        .header("User-Agent", &format!("wusel-engine/{VERSION}"))
        .header("Accept", "application/vnd.github+json")
        .call()?;
    Ok(serde_json::from_reader(r.body_mut().as_reader())?)
}

/// `watch` hears which part of it is here, and stops it with `false`.
fn download(url: &str, to: &Path, watch: &mut dyn FnMut(f32) -> bool) -> Result<()> {
    let mut r = agent().get(url).header("User-Agent", &format!("wusel-engine/{VERSION}")).call()?;
    let all = r.body().content_length().unwrap_or(0).max(1);
    let tmp = to.with_extension("part");
    let mut f = std::fs::File::create(&tmp)?;
    let (mut from, mut done, mut block) = (r.body_mut().as_reader(), 0, vec![0; 1 << 16]);
    loop {
        let n = std::io::Read::read(&mut from, &mut block)?;
        if n == 0 {
            break;
        }
        std::io::Write::write_all(&mut f, &block[..n])?;
        done += n as u64;
        if !watch((done as f32 / all as f32).min(1.0)) {
            drop(f);
            let _ = std::fs::remove_file(&tmp);
            bail!("stopped");
        }
    }
    drop(f);
    std::fs::rename(&tmp, to)?;
    Ok(())
}

/// The package of a release for this platform.
pub(crate) struct Package {
    pub name: String,
    url: String,
    sums: String,
}

impl Package {
    /// `release`: the releases API's answer.
    pub fn of(release: &serde_json::Value) -> Result<Package> {
        let suffix = asset_suffix().context("no package for this platform")?;
        let assets = release["assets"].as_array().context("no assets")?;
        let url_of = |pred: &dyn Fn(&str) -> bool| {
            assets
                .iter()
                .find(|a| a["name"].as_str().is_some_and(pred))
                .and_then(|a| Some((a["name"].as_str()?.to_string(), a["browser_download_url"].as_str()?.to_string())))
        };
        // (the Warpzone build is no package of ours for this)
        let ours = |n: &str| n.ends_with(suffix) && !n.starts_with("wusel-engine-wz-") && !n.contains(['/', '\\']);
        let (name, url) = url_of(&ours).context("the release has no package for this platform")?;
        let (_, sums) = url_of(&|n: &str| n == "SHA256SUMS").context("the release has no SHA256SUMS")?;
        Ok(Package { name, url, sums })
    }

    /// Into the folder `to`, checked against the release's `SHA256SUMS`.
    pub fn fetch(&self, to: &Path, watch: &mut dyn FnMut(f32) -> bool) -> Result<PathBuf> {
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
            let _ = std::fs::remove_file(&file);
            bail!("the download of {name} is damaged (checksum)");
        }
        Ok(file)
    }
}

pub(crate) fn sha256_hex(path: &Path) -> Result<String> {
    let mut h = Sha256::new();
    let mut f = std::fs::File::open(path)?;
    std::io::copy(&mut f, &mut h)?;
    Ok(hex::encode(h.finalize()))
}

/// Start the check in the background (once per run).
pub fn start() {
    if !enabled() || asset_suffix().is_none() {
        return;
    }
    set_status(Status::Checking);
    let _ = std::thread::Builder::new().name("update-check".into()).spawn(|| match alone(check) {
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

/// Look for a newer release, cache the notes, download and verify it.
fn check() -> Result<Status> {
    // the notes of recent releases (for "what's new", also offline later)
    if let Ok(list) = get_json(&format!("{API}/{REPO}/releases?per_page=30")) {
        crate::whatsnew::cache_notes(&list);
    }
    let latest = release(None)?;
    let tag = latest["tag_name"].as_str().context("no tag")?;
    let version = tag.trim_start_matches('v').to_string();
    if !newer(&version, VERSION) {
        return Ok(Status::UpToDate);
    }
    let suffix = asset_suffix().context("no package for this platform")?;
    let package = Package::of(&latest)?;
    let name = package.name.clone();
    std::fs::create_dir_all(dir())?;
    let file = dir().join(&name);
    let p = Pending { version: version.clone(), file: name.clone() };
    if read_pending().as_ref() == Some(&p) && file.is_file() {
        return Ok(Status::Ready(version));
    }
    package.fetch(&dir(), &mut |_| true)?;
    std::fs::write(pending_file(), serde_json::to_vec(&p)?)?;
    // an older package that was put off
    for e in std::fs::read_dir(dir())?.flatten() {
        if e.file_name().to_str().is_some_and(|n| n != name && n.ends_with(suffix)) {
            let _ = std::fs::remove_file(e.path());
        }
    }
    log::info!("update: {version} is ready");
    Ok(Status::Ready(version))
}

fn read_pending() -> Option<Pending> {
    serde_json::from_slice(&std::fs::read(pending_file()).ok()?).ok()
}

/// At start, before the window: install a waiting update and start the new
/// version in place of this one. Returns only when there was nothing to do
/// (or it failed: this version runs on).
pub fn install_pending() {
    cleanup_old();
    if !on_our_own() {
        return;
    }
    let Some(p) = read_pending() else { return };
    let file = dir().join(&p.file);
    if !newer(&p.version, VERSION) || !file.is_file() {
        let _ = std::fs::remove_file(pending_file());
        let _ = std::fs::remove_file(&file);
        return;
    }
    if cfg!(target_os = "android") {
        // the system installer runs once the activity is up (`android_install`)
        return;
    }
    // (another one that is loading or installing right now: then the next start does it)
    let _lock = match home::lock(&dir().join("lock")) {
        Lock::Taken => return,
        ours => ours,
    };
    match install(&file) {
        Ok(exe) => {
            log::info!("update: installed {}", p.version);
            let _ = std::fs::remove_file(pending_file());
            let _ = std::fs::remove_file(&file);
            restart(&exe);
        }
        Err(e) => {
            log::warn!("update: installing {} failed: {e:#}", p.version);
            let _ = std::fs::remove_file(pending_file());
        }
    }
}

/// This version once more, from the beginning.
pub(crate) fn start_again() {
    match std::env::current_exe() {
        Ok(exe) => restart(&exe),
        Err(e) => log::warn!("starting again: {e}"),
    }
}

/// Start `exe` with this run's arguments and end this process.
fn restart(exe: &Path) {
    let args: Vec<String> = std::env::args().skip(1).collect();
    home::leave();
    match std::process::Command::new(exe).args(&args).spawn() {
        Ok(_) => std::process::exit(0),
        Err(e) => log::warn!("update: starting {}: {e}", exe.display()),
    }
}

/// "Restart now" in the menu: install the waiting update and restart. On a
/// phone the system's installer comes up in front of this version, which stays
/// if the player says no there.
pub fn restart_now() {
    #[cfg(target_os = "android")]
    android_install(true);
    #[cfg(not(target_os = "android"))]
    install_pending();
}

/// The program's folder (macOS: the .app bundle) and the program.
fn install_target() -> Result<(PathBuf, PathBuf)> {
    let exe = std::env::current_exe()?.canonicalize()?;
    if cfg!(target_os = "macos") {
        // …/Wusel Engine.app/Contents/MacOS/wusel-engine
        let app = exe.ancestors().nth(3).context("not inside an .app")?.to_path_buf();
        anyhow::ensure!(app.extension().is_some_and(|e| e == "app"), "not inside an .app");
        return Ok((app, exe));
    }
    Ok((exe.parent().context("no folder")?.to_path_buf(), exe))
}

/// Unpack `package` and put it in place of the running version; the
/// program to start.
fn install(package: &Path) -> Result<PathBuf> {
    let (target, exe) = install_target()?;
    let _lock = in_folder(&target)?;
    let stage = dir().join("stage");
    let _ = std::fs::remove_dir_all(&stage);
    std::fs::create_dir_all(&stage)?;
    unpack(package, &stage)?;
    // the package holds one top folder (or the .app on macOS)
    let mut top: Vec<PathBuf> = std::fs::read_dir(&stage)?.flatten().map(|e| e.path()).collect();
    let root = if stage.join("wuselengine").is_dir() && std::env::var_os("WUSEL_PORTMASTER").is_some() {
        // a handheld's package: the launcher script beside the game's folder
        stage.join("wuselengine")
    } else if top.len() == 1 && top[0].is_dir() {
        top.remove(0)
    } else {
        stage.clone()
    };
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
    let mut moved = Vec::new();
    let result = (|| -> Result<()> {
        for f in walk(&root) {
            let rel = f.strip_prefix(&root)?;
            let dest = target.join(rel);
            if let Some(d) = dest.parent() {
                std::fs::create_dir_all(d)?;
            }
            if dest.exists() {
                let old = old_name(&dest);
                std::fs::rename(&dest, &old)?;
                moved.push((dest.clone(), old));
            }
            std::fs::rename(&f, &dest).or_else(|_| std::fs::copy(&f, &dest).map(|_| ()))?;
        }
        Ok(())
    })();
    if let Err(e) = result {
        // put the old files back
        for (dest, old) in moved.into_iter().rev() {
            let _ = std::fs::remove_file(&dest);
            let _ = std::fs::rename(&old, &dest);
        }
        return Err(e).context("the program folder is not writable");
    }
    let _ = std::fs::remove_dir_all(&stage);
    // the old files go on the next start (a running program cannot be deleted everywhere)
    let list = dir().join("old-files.json");
    let mut olds: Vec<PathBuf> = std::fs::read(&list).ok().and_then(|d| serde_json::from_slice(&d).ok()).unwrap_or_default();
    olds.extend(moved.into_iter().map(|(_, old)| old));
    let _ = std::fs::write(list, serde_json::to_vec(&olds).unwrap_or_default());
    Ok(exe)
}

/// Two of us with folders of their own, but in the same program folder.
struct InFolder(PathBuf, Option<Lock>);

fn in_folder(target: &Path) -> Result<InFolder> {
    // (macOS: the folder is the .app, which is moved away)
    let path = if cfg!(target_os = "macos") { target.with_extension("update") } else { target.join("update.lock") };
    match home::lock(&path) {
        Lock::Taken => bail!("another one installs it right now"),
        lock => Ok(InFolder(path, Some(lock))),
    }
}

impl Drop for InFolder {
    fn drop(&mut self) {
        self.1 = None;
        let _ = std::fs::remove_file(&self.0);
    }
}

/// A free name for the old one. (Windows cannot delete one that still runs, say in another window.)
fn old_name(p: &Path) -> PathBuf {
    let name = |n: u32| {
        let mut s = p.as_os_str().to_owned();
        s.push(if n == 0 { ".old".into() } else { format!(".{n}.old") });
        PathBuf::from(s)
    };
    let free = |old: &PathBuf| std::fs::remove_file(old).is_ok() || !old.exists();
    (0..100).map(name).find(free).unwrap_or_else(|| name(0))
}

/// Leftovers of the last update (the old program files it moved aside).
fn cleanup_old() {
    if cfg!(target_os = "macos") {
        if let Ok((target, _)) = install_target() {
            let _ = std::fs::remove_dir_all(target.with_extension("app.old"));
        }
        return;
    }
    let list = dir().join("old-files.json");
    let Ok(data) = std::fs::read(&list) else { return };
    let olds: Vec<PathBuf> = serde_json::from_slice(&data).unwrap_or_default();
    let ours = olds.into_iter().filter(|f| f.extension().is_some_and(|e| e == "old"));
    let left: Vec<PathBuf> = ours.filter(|f| std::fs::remove_file(f).is_err() && f.exists()).collect();
    if left.is_empty() {
        let _ = std::fs::remove_file(list);
    } else {
        // still running: the next start
        let _ = std::fs::write(list, serde_json::to_vec(&left).unwrap_or_default());
    }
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

/// Unpack a `.zip` or `.tar.gz` into `to` (no path may leave it).
pub(crate) fn unpack(package: &Path, to: &Path) -> Result<()> {
    let name = package.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    std::fs::create_dir_all(to)?;
    if name.ends_with(".tar.gz") {
        let f = std::fs::File::open(package)?;
        let mut a = tar::Archive::new(flate2::read::GzDecoder::new(f));
        a.set_preserve_permissions(true);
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
    let waiting = read_pending().map(|p| (dir().join(&p.file), p.version)).filter(|(file, v)| newer(v, VERSION) && file.is_file());
    let Some((file, version)) = waiting else {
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
    }

    #[test]
    fn the_old_program_gets_a_free_name() {
        let tmp = std::env::temp_dir().join(format!("wusel-old-{}", std::process::id()));
        std::fs::create_dir_all(&tmp).unwrap();
        let exe = tmp.join("wusel-engine.exe");
        assert_eq!(old_name(&exe), tmp.join("wusel-engine.exe.old"));
        std::fs::write(tmp.join("wusel-engine.exe.old"), b"").unwrap();
        assert_eq!(old_name(&exe), tmp.join("wusel-engine.exe.old"), "a leftover goes");
        // (a folder stands for what cannot be deleted)
        std::fs::create_dir(tmp.join("wusel-engine.exe.old")).unwrap();
        assert_eq!(old_name(&exe), tmp.join("wusel-engine.exe.1.old"));
        std::fs::remove_dir_all(&tmp).unwrap();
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
