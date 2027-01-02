//! Locating the user's game installation.

use std::path::{Path, PathBuf};

/// Does this folder hold Settlers IV? `Gfx` and `Map` alone are not enough: on
/// Windows, Settlers III's folders have the same names. Its rules lie in
/// `GameData`, or in the archive of the Gold Edition.
fn looks_like_install(p: &Path) -> bool {
    p.join("Gfx").is_dir() && p.join("Map").is_dir() && ["GameData", "game.lib"].iter().any(|rules| crate::text::find_ci(p, rules).is_some())
}

static CHOSEN: std::sync::Mutex<Option<PathBuf>> = std::sync::Mutex::new(None);

/// The player has chosen this folder; `None`: look for the game.
pub fn choose(folder: Option<PathBuf>) {
    *CHOSEN.lock().unwrap_or_else(|e| e.into_inner()) = folder;
}

/// Find the game data directory: the one the player has chosen,
/// `$WUSEL_DATA`, then common install paths
/// (Ubisoft Connect / GOG, native Windows or inside Wine/Proton prefixes).
pub fn find() -> Option<PathBuf> {
    let root = find_root()?;
    prepare_archives(&root);
    Some(root)
}

/// All copies in the usual places, without unpacking anything.
pub fn copies() -> Vec<PathBuf> {
    places().filter(|p| looks_like_install(p)).collect()
}

fn find_root() -> Option<PathBuf> {
    let chosen = CHOSEN.lock().unwrap_or_else(|e| e.into_inner()).clone();
    if let Some(p) = chosen.filter(|p| looks_like_install(p)) {
        return Some(p);
    }
    if let Some(p) = std::env::var_os("WUSEL_DATA").map(PathBuf::from) {
        if looks_like_install(&p) {
            return Some(p);
        }
        log::warn!("WUSEL_DATA={} does not look like a game directory", p.display());
    }
    places().find(|p| looks_like_install(p))
}

/// Where it may lie, the likeliest place first: what somebody has put beside
/// the program is meant before all others.
fn places() -> impl Iterator<Item = PathBuf> {
    beside().into_iter().chain(ubisoft_folder(UBISOFT_ID)).chain(usual_places())
}

/// Settlers IV History Edition in Ubisoft Connect.
const UBISOFT_ID: u32 = 11785;

/// The folder Ubisoft Connect records in the registry for a product.
#[cfg(windows)]
pub fn ubisoft_folder(product: u32) -> Option<PathBuf> {
    use winreg::enums::HKEY_LOCAL_MACHINE;
    let hklm = winreg::RegKey::predef(HKEY_LOCAL_MACHINE);
    ["SOFTWARE\\WOW6432Node", "SOFTWARE"].iter().find_map(|base| {
        let k = hklm.open_subkey(format!("{base}\\Ubisoft\\Launcher\\Installs\\{product}")).ok()?;
        k.get_value::<String, _>("InstallDir").ok().map(PathBuf::from)
    })
}

#[cfg(not(windows))]
pub fn ubisoft_folder(_product: u32) -> Option<PathBuf> {
    None
}

/// Whether Ubisoft Connect or GOG have put a game into this very folder: then it is an original, wherever it lies.
pub fn is_installed(folder: &Path) -> bool {
    let real = |p: &Path| p.canonicalize().unwrap_or_else(|_| p.into());
    let folder = real(folder);
    recorded().iter().any(|p| real(p) == folder)
}

/// The folders of all games that the two have written down in the registry.
#[cfg(windows)]
fn recorded() -> Vec<PathBuf> {
    use winreg::enums::HKEY_LOCAL_MACHINE;
    let hklm = winreg::RegKey::predef(HKEY_LOCAL_MACHINE);
    let mut all = Vec::new();
    for base in ["SOFTWARE\\WOW6432Node", "SOFTWARE"] {
        for (place, value) in [("Ubisoft\\Launcher\\Installs", "InstallDir"), ("GOG.com\\Games", "path")] {
            let Ok(list) = hklm.open_subkey(format!("{base}\\{place}")) else { continue };
            for id in list.enum_keys().flatten() {
                let folder = list.open_subkey(id).and_then(|k| k.get_value::<String, _>(value));
                all.extend(folder.ok().filter(|f| !f.is_empty()).map(PathBuf::from));
            }
        }
    }
    all
}

#[cfg(not(windows))]
fn recorded() -> Vec<PathBuf> {
    Vec::new()
}

/// The folders for games beside the program and what lies directly in them.
fn beside() -> Vec<PathBuf> {
    let with_content = |p: PathBuf| {
        let mut all: Vec<PathBuf> = std::fs::read_dir(&p).into_iter().flatten().flatten().map(|e| e.path()).collect();
        all.sort();
        std::iter::once(p).chain(all)
    };
    crate::home::near().into_iter().flat_map(with_content).collect()
}

fn usual_places() -> Vec<PathBuf> {
    const REL: [&str; 4] = [
        "Program Files (x86)/Ubisoft/Ubisoft Game Launcher/games/thesettlers4",
        "Program Files/Ubisoft/Ubisoft Game Launcher/games/thesettlers4",
        "GOG Games/Settlers 4 Gold",
        "GOG/Settlers4Gold",
    ];
    drives()
        .iter()
        .flat_map(|r| REL.iter().map(move |rel| r.join(rel)))
        .collect()
}

/// Windows drives that games may be installed on: the real one, or those of
/// Wine and Proton in the usual places.
pub fn drives() -> Vec<PathBuf> {
    let mut roots: Vec<PathBuf> = Vec::new();
    if cfg!(windows) {
        roots.push(PathBuf::from("C:/"));
    }
    if let Some(home) = std::env::var_os("HOME").map(PathBuf::from) {
        roots.push(home.join(".wine/drive_c"));
        // Wine/Proton prefixes up to a few levels below ~/Games and ~/Gaming
        for base in ["Games", "Gaming", ".local/share/Steam/steamapps/compatdata"] {
            collect_drive_c(&home.join(base), 5, &mut roots);
        }
    }
    roots
}

fn collect_drive_c(dir: &Path, depth: u32, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for e in rd.flatten() {
        let p = e.path();
        if !e.file_type().map(|t| t.is_dir()).unwrap_or(false) {
            continue;
        }
        if p.file_name().is_some_and(|n| n == "drive_c") {
            out.push(p);
        } else if depth > 0 {
            collect_drive_c(&p, depth - 1, out);
        }
    }
}

// ---- GOG Gold Edition: files inside game.lib / gfx.lib ----------------------

/// (install root, extracted archive contents) pairs; see [`resolve`].
static OVERLAYS: std::sync::Mutex<Vec<(PathBuf, PathBuf)>> = std::sync::Mutex::new(Vec::new());

fn overlays() -> std::sync::MutexGuard<'static, Vec<(PathBuf, PathBuf)>> {
    OVERLAYS.lock().unwrap_or_else(|e| e.into_inner())
}

/// A lock for every install root: one thread unpacks, the others wait for it.
fn turn(root: &Path) -> std::sync::Arc<std::sync::Mutex<()>> {
    type Locks = Vec<(PathBuf, std::sync::Arc<std::sync::Mutex<()>>)>;
    static LOCKS: std::sync::Mutex<Locks> = std::sync::Mutex::new(Vec::new());
    let mut locks = LOCKS.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, lock)) = locks.iter().find(|(r, _)| r == root) {
        return lock.clone();
    }
    locks.push((root.to_path_buf(), Default::default()));
    locks[locks.len() - 1].1.clone()
}

/// Where unpacked archives lie: never in the folder of the game.
fn cache_base() -> PathBuf {
    crate::home::cache().join("archives")
}

/// The Gold Edition keeps Config, GameData, Menu, Script, Txt and part of Gfx
/// in `game.lib`/`gfx.lib`. Extract them once (lower-case paths) into a cache
/// keyed by the archives' sizes and dates, and register it as an overlay of
/// `root`. Loose files in the install win over archive contents.
///
/// The first start asks for the files from many threads at once, and a second
/// program may do the same: whoever comes later waits or takes what is there.
pub fn prepare_archives(root: &Path) {
    let ready = || overlays().iter().any(|(r, _)| r == root);
    if ready() {
        return;
    }
    let libs: Vec<PathBuf> = ["game.lib", "gfx.lib"]
        .iter()
        .filter_map(|n| crate::text::find_ci(root, n))
        .collect();
    if libs.is_empty() {
        return;
    }
    let turn = turn(root);
    let _turn = turn.lock().unwrap_or_else(|e| e.into_inner());
    if ready() {
        return;
    }
    let mut key = String::from("v1");
    for l in &libs {
        let m = std::fs::metadata(l).ok();
        let len = m.as_ref().map(|m| m.len()).unwrap_or(0);
        let t = m
            .and_then(|m| m.modified().ok())
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_secs())
            .unwrap_or(0);
        key.push_str(&format!("-{len:x}.{t:x}"));
    }
    let dir = cache_base().join(key);
    match unpacked(&libs, &dir) {
        Ok(dir) => overlays().push((root.to_path_buf(), dir)),
        Err(e) => log::error!("extracting {}: {e}", libs[0].display()),
    }
}

/// Written last: a folder with it has everything.
const COMPLETE: &str = ".complete";

/// The folder with what is in `libs`: `dir`, unpacked now if it is not there yet.
fn unpacked(libs: &[PathBuf], dir: &Path) -> std::io::Result<PathBuf> {
    let there = || dir.join(COMPLETE).exists();
    if there() {
        return Ok(dir.to_path_buf());
    }
    tidy(dir);
    let new = new_folder(dir)?;
    if let Err(e) = extract(libs, &new) {
        let _ = std::fs::remove_dir_all(&new);
        return if there() { Ok(dir.to_path_buf()) } else { Err(e) };
    }
    // Windows refuses to move a folder while a virus scanner still reads the new files in it
    for wait in [0, 50, 100, 200, 400, 800, 1600] {
        std::thread::sleep(std::time::Duration::from_millis(wait));
        if there() {
            // another program was faster
            let _ = std::fs::remove_dir_all(&new);
            return Ok(dir.to_path_buf());
        }
        match std::fs::rename(&new, dir) {
            Ok(()) => return Ok(dir.to_path_buf()),
            Err(e) => log::debug!("moving {}: {e}", new.display()),
        }
        // something incomplete in its place goes, but never what others may read from
        if dir.exists() && !there() {
            let old = new.with_extension(format!("{}-old", new.extension().unwrap_or_default().to_string_lossy()));
            if std::fs::rename(dir, &old).is_ok() {
                if old.join(COMPLETE).exists() {
                    // it has become complete at this very moment
                    let _ = std::fs::rename(&old, dir);
                } else {
                    let _ = std::fs::remove_dir_all(&old);
                }
            }
        }
    }
    // everything is unpacked, only the name is not the right one: good enough for this time
    log::warn!("{} could not be moved to its place", new.display());
    Ok(new)
}

/// An empty folder beside `dir` that nobody else has.
fn new_folder(dir: &Path) -> std::io::Result<PathBuf> {
    static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    std::fs::create_dir_all(dir.parent().unwrap_or(Path::new(".")))?;
    loop {
        let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let mut name = dir.file_name().unwrap_or_default().to_owned();
        name.push(format!(".tmp{}-{n}", std::process::id()));
        let new = dir.with_file_name(name);
        match std::fs::create_dir(&new) {
            Ok(()) => return Ok(new),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e),
        }
    }
}

/// Half unpacked folders of programs that ended in the middle, a day old at least.
fn tidy(dir: &Path) {
    let old = |e: &std::fs::DirEntry| {
        let date = e.metadata().and_then(|m| m.modified()).ok();
        date.and_then(|d| d.elapsed().ok()).is_some_and(|age| age.as_secs() > 24 * 3600)
    };
    for e in dir.parent().and_then(|d| std::fs::read_dir(d).ok()).into_iter().flatten().flatten() {
        if e.file_name().to_string_lossy().contains(".tmp") && old(&e) {
            let _ = std::fs::remove_dir_all(e.path());
        }
    }
}

fn extract(libs: &[PathBuf], to: &Path) -> std::io::Result<()> {
    for l in libs {
        let a = crate::libarchive::LibArchive::open(l).map_err(std::io::Error::other)?;
        log::info!("unpacking {} ({} files)", l.display(), a.entries.len());
        for e in &a.entries {
            let name = PathBuf::from(e.name.to_ascii_lowercase());
            if !name.components().all(|c| matches!(c, std::path::Component::Normal(_))) {
                log::warn!("{}: {} is left out", l.display(), e.name);
                continue;
            }
            let out = to.join(name);
            std::fs::create_dir_all(out.parent().unwrap_or(to))?;
            std::fs::write(&out, a.read(e).map_err(std::io::Error::other)?)?;
        }
    }
    std::fs::write(to.join(COMPLETE), b"")
}

/// A data file path below an install root: the path itself when it exists,
/// else the same file from the root's extracted `.lib` archives (Gold).
pub fn resolve(path: &Path) -> PathBuf {
    if path.exists() {
        return path.to_path_buf();
    }
    for (root, ov) in overlays().iter() {
        if let Ok(rel) = path.strip_prefix(root) {
            let p = ov.join(rel.to_string_lossy().to_ascii_lowercase());
            if p.exists() {
                return p;
            }
        } else if path.starts_with(ov) {
            let rel = path.strip_prefix(ov).unwrap();
            let p = ov.join(rel.to_string_lossy().to_ascii_lowercase());
            if p.exists() {
                return p;
            }
        }
    }
    path.to_path_buf()
}

/// The game's executable: `S4_Main.exe` in the folder (History Edition) or in
/// `Exe/` (GOG Gold Edition).
pub fn exe_path(root: &Path) -> Option<PathBuf> {
    crate::text::find_ci(root, "S4_Main.exe")
        .or_else(|| crate::text::find_ci(&crate::text::find_ci(root, "Exe")?, "S4_Main.exe"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder with these files, empty ones.
    fn folder(name: &str, files: &[&str]) -> PathBuf {
        let d = std::env::temp_dir().join(format!("wusel-install-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        for f in files {
            let f = d.join(f);
            std::fs::create_dir_all(f.parent().unwrap()).unwrap();
            std::fs::write(f, b"").unwrap();
        }
        d
    }

    /// All games in one folder, `S3` before `S4`: the rules of IV were looked for in III.
    #[test]
    fn another_settlers_is_not_the_fourth() {
        // (`Gfx`, so that a system that tells upper from lower case sees it, too)
        let three = folder("a3", &["Gfx/Siedler3_00.f8007e01f.dat", "Map/a.map"]);
        let four = folder("b4", &["Gfx/2.gfx", "Map/a.map", "GameData/buildingInfo.xml"]);
        let gold = folder("c4", &["Gfx/2.gfx", "Map/a.map", "game.lib"]);
        let all = [three, four.clone(), gold.clone()];
        let found: Vec<_> = all.iter().filter(|p| looks_like_install(p)).collect();
        assert_eq!(found, [&four, &gold]);
        for d in all {
            let _ = std::fs::remove_dir_all(d);
        }
    }
}
