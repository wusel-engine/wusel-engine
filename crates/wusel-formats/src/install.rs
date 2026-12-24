//! Locating the user's game installation.

use std::path::{Path, PathBuf};

/// Directories that mark a usable installation.
fn looks_like_install(p: &Path) -> bool {
    p.join("Gfx").is_dir() && p.join("Map").is_dir()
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
    ubisoft_folder(UBISOFT_ID).into_iter().chain(candidates()).filter(|p| looks_like_install(p)).collect()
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
    if let Some(p) = ubisoft_folder(UBISOFT_ID) {
        if looks_like_install(&p) {
            return Some(p);
        }
    }
    candidates().into_iter().find(|p| looks_like_install(p))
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

fn candidates() -> Vec<PathBuf> {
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

/// Per-user cache base: `WUSEL_HOME`, else the platform's data dir (as the game
/// client's own `paths::user_dir`), plus `lib-cache`.
fn cache_base() -> PathBuf {
    let base = if let Some(h) = std::env::var_os("WUSEL_HOME").filter(|v| !v.is_empty()) {
        PathBuf::from(h)
    } else if let Some(a) = std::env::var_os("APPDATA").filter(|_| cfg!(windows)) {
        PathBuf::from(a).join("wusel-engine")
    } else if let Some(x) = std::env::var_os("XDG_DATA_HOME").filter(|v| !v.is_empty()) {
        PathBuf::from(x).join("wusel-engine")
    } else if let Some(h) = std::env::var_os("HOME") {
        PathBuf::from(h).join(".local/share/wusel-engine")
    } else {
        PathBuf::from("wusel-engine-data")
    };
    base.join("lib-cache")
}

/// The Gold Edition keeps Config, GameData, Menu, Script, Txt and part of Gfx
/// in `game.lib`/`gfx.lib`. Extract them once (lower-case paths) into a cache
/// keyed by the archives' sizes and dates, and register it as an overlay of
/// `root`. Loose files in the install win over archive contents.
pub fn prepare_archives(root: &Path) {
    if OVERLAYS.lock().unwrap().iter().any(|(r, _)| r == root) {
        return;
    }
    let libs: Vec<PathBuf> = ["game.lib", "gfx.lib"]
        .iter()
        .filter_map(|n| crate::text::find_ci(root, n))
        .collect();
    if libs.is_empty() {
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
    if !dir.join(".complete").exists() {
        if let Err(e) = extract(&libs, &dir) {
            log::error!("extracting {}: {e}", libs[0].display());
            return;
        }
    }
    OVERLAYS.lock().unwrap().push((root.to_path_buf(), dir));
}

fn extract(libs: &[PathBuf], dir: &Path) -> std::io::Result<()> {
    let tmp = dir.with_extension(format!("tmp{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    for l in libs {
        let a = crate::libarchive::LibArchive::open(l).map_err(std::io::Error::other)?;
        log::info!("unpacking {} ({} files)", l.display(), a.entries.len());
        for e in &a.entries {
            let out = tmp.join(e.name.to_ascii_lowercase());
            std::fs::create_dir_all(out.parent().unwrap())?;
            std::fs::write(&out, a.read(e).map_err(std::io::Error::other)?)?;
        }
    }
    std::fs::write(tmp.join(".complete"), b"")?;
    let _ = std::fs::remove_dir_all(dir);
    std::fs::rename(&tmp, dir)
}

/// A data file path below an install root: the path itself when it exists,
/// else the same file from the root's extracted `.lib` archives (Gold).
pub fn resolve(path: &Path) -> PathBuf {
    if path.exists() {
        return path.to_path_buf();
    }
    for (root, ov) in OVERLAYS.lock().unwrap().iter() {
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
