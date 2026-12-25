//! Copies of folders that are not ours, in one of our own: only what is needed of them, so that it
//! can be stopped and goes on later, and so that half a copy is never taken for a whole one. What
//! is copied is only read.
//!
//! In the folder for copies lies one folder for each ([`Plan::carry`]), with a note that says where
//! it is from ([`origin`]); [`remove`] takes away only what has such a note. What is not complete
//! yet lies in [`UNFINISHED`] there.

use std::fs::File;
use std::io::{Error, ErrorKind, Read, Result, copy};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, SystemTime};

pub const UNFINISHED: &str = "unfinished";
/// In a copy: a few words for people who find it, and where it is from.
const NOTE: &str = "wusel-copy.txt";
/// Between two looks at whether somebody has stopped it.
const BLOCK: u64 = 8 << 20;
/// Folders in folders; more of them are a link to itself.
const DEEP: usize = 16;

struct Part {
    /// As seen from the folder.
    path: PathBuf,
    bytes: u64,
    when: Option<SystemTime>,
}

/// Files of a folder.
#[derive(Default)]
pub struct Plan {
    from: PathBuf,
    parts: Vec<Part>,
    /// Folders with nothing in them: that they are there may be how a game is recognised.
    empty: Vec<PathBuf>,
}

/// How far it is, for others to see, and whether it is to stop.
#[derive(Default)]
pub struct Watch {
    pub done: AtomicU64,
    pub stop: AtomicBool,
}

impl Watch {
    /// [`ErrorKind::Interrupted`]: somebody has stopped it.
    fn go_on(&self) -> Result<()> {
        if self.stop.load(Ordering::Relaxed) { Err(ErrorKind::Interrupted.into()) } else { Ok(()) }
    }
}

impl Plan {
    /// These files and folders of `from`, with everything in them.
    pub fn new(from: &Path, places: &[PathBuf]) -> Plan {
        let mut plan = Plan { from: from.into(), ..Plan::default() };
        places.iter().for_each(|p| plan.gather(p, 0));
        plan.parts.sort_by(|a, b| a.path.cmp(&b.path));
        plan.parts.dedup_by(|a, b| a.path == b.path);
        plan
    }

    fn gather(&mut self, path: &Path, deep: usize) {
        let Ok(about) = std::fs::metadata(self.from.join(path)) else { return };
        if about.is_dir() {
            let Some(inside) = std::fs::read_dir(self.from.join(path)).ok().filter(|_| deep < DEEP) else { return };
            let inside: Vec<_> = inside.flatten().collect();
            if inside.is_empty() {
                self.empty.push(path.into());
            }
            inside.iter().for_each(|e| self.gather(&path.join(e.file_name()), deep + 1));
        } else if about.is_file() && path.file_name().is_some_and(|n| n != NOTE) {
            self.parts.push(Part { path: path.into(), bytes: about.len(), when: about.modified().ok() });
        }
    }

    pub fn is_empty(&self) -> bool {
        self.parts.is_empty()
    }

    pub fn bytes(&self) -> u64 {
        self.parts.iter().map(|p| p.bytes).sum()
    }

    /// Bytes of it that were copied before somebody stopped it.
    pub fn begun(&self, copies: &Path, name: &str) -> u64 {
        let to = copies.join(UNFINISHED).join(name);
        if !to.is_dir() {
            return 0;
        }
        self.parts.iter().filter(|p| p.is_at(&to)).map(|p| p.bytes).sum()
    }

    /// Copies everything that is not there yet, and gives it its place when it is complete:
    /// `place`, a folder that is not there yet. `copies`: the folder for all copies.
    pub fn carry(&self, copies: &Path, name: &str, place: &Path, watch: &Watch) -> Result<()> {
        let to = copies.join(UNFINISHED).join(name);
        std::fs::create_dir_all(&to)?;
        self.empty.iter().try_for_each(|e| std::fs::create_dir_all(to.join(e)))?;
        for p in &self.parts {
            watch.go_on()?;
            if p.is_at(&to) {
                watch.done.fetch_add(p.bytes, Ordering::Relaxed);
            } else {
                self.one(p, &to.join(&p.path), watch)?;
            }
        }
        let note = format!(
            "Wusel Engine has made this copy, only for itself. It can be deleted: the program does it, or you.\r\n\r\nfrom = {}\r\nbytes = {}\r\n",
            self.from.display(),
            self.bytes()
        );
        crate::replace(&to.join(NOTE), note.as_bytes())?;
        place.parent().map_or(Ok(()), std::fs::create_dir_all)?;
        if place.exists() {
            return Err(ErrorKind::AlreadyExists.into());
        }
        crate::rename(&to, place)?;
        _ = std::fs::remove_dir(copies.join(UNFINISHED));
        Ok(())
    }

    fn one(&self, part: &Part, to: &Path, watch: &Watch) -> Result<()> {
        let mut name = to.file_name().ok_or(ErrorKind::InvalidInput)?.to_owned();
        name.push(".part");
        let new = to.with_file_name(name);
        let work = || {
            to.parent().map_or(Ok(()), std::fs::create_dir_all)?;
            // (not as a copy of the system's: one from a disc could not be deleted again)
            let (mut from, mut file) = (File::open(self.from.join(&part.path))?, File::create(&new)?);
            loop {
                let n = copy(&mut Read::by_ref(&mut from).take(BLOCK), &mut file)?;
                if n == 0 {
                    break;
                }
                watch.done.fetch_add(n, Ordering::Relaxed);
                watch.go_on()?;
            }
            if let Some(when) = part.when {
                _ = file.set_modified(when);
            }
            drop(file);
            crate::rename(&new, to)
        };
        work().inspect_err(|_| _ = std::fs::remove_file(&new))
    }
}

impl Part {
    fn is_at(&self, folder: &Path) -> bool {
        let Ok(there) = std::fs::metadata(folder.join(&self.path)) else { return false };
        // (some sticks know the time only to two seconds)
        let near = |a: SystemTime, b: SystemTime| a.duration_since(b).unwrap_or_else(|e| e.duration()) <= Duration::from_secs(2);
        there.is_file() && there.len() == self.bytes && self.when.zip(there.modified().ok()).is_none_or(|(a, b)| near(a, b))
    }
}

/// Where a copy is from, and how large it is.
#[derive(Clone, Debug, PartialEq)]
pub struct Origin {
    pub from: PathBuf,
    pub bytes: u64,
}

/// `None`: this folder is no copy of ours.
pub fn origin(copy: &Path) -> Option<Origin> {
    let text = String::from_utf8_lossy(&std::fs::read(copy.join(NOTE)).ok()?).into_owned();
    let value = |key: &str| text.lines().find_map(|l| l.strip_prefix(key)?.trim_start().strip_prefix('=').map(|v| v.trim().to_owned()));
    Some(Origin { from: value("from")?.into(), bytes: value("bytes").and_then(|b| b.parse().ok()).unwrap_or(0) })
}

/// All copies in this folder.
pub fn all(copies: &Path) -> Vec<(PathBuf, Origin)> {
    let folders = std::fs::read_dir(copies).into_iter().flatten().flatten().map(|e| e.path());
    let mut all: Vec<_> = folders.filter_map(|f| Some((f.clone(), origin(&f)?))).collect();
    all.sort_by(|a, b| a.0.cmp(&b.0));
    all
}

/// Deletes a copy of ours, and nothing that is not one. At once out of sight: nobody reads half
/// of it.
pub fn remove(copies: &Path, copy: &Path) -> Result<()> {
    if origin(copy).is_none() {
        return Err(Error::new(ErrorKind::PermissionDenied, format!("{} is not ours", copy.display())));
    }
    let away = copies.join(UNFINISHED).join(format!("gone-{}", std::process::id()));
    std::fs::create_dir_all(copies.join(UNFINISHED))?;
    crate::rename(copy, &away)?;
    let done = std::fs::remove_dir_all(away);
    _ = std::fs::remove_dir(copies.join(UNFINISHED));
    _ = std::fs::remove_dir(copies);
    done
}

/// Deletes what is not complete.
pub fn clear(copies: &Path) -> Result<()> {
    let done = match std::fs::remove_dir_all(copies.join(UNFINISHED)) {
        Err(e) if e.kind() != ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    };
    _ = std::fs::remove_dir(copies);
    done
}

/// Bytes that still fit where this folder is (or will be), if the system can tell.
pub fn room(folder: &Path) -> Option<u64> {
    free(folder.ancestors().find(|f| f.is_dir())?)
}

#[cfg(unix)]
fn free(folder: &Path) -> Option<u64> {
    let all = rustix::fs::statvfs(folder).ok()?;
    Some(all.f_bavail.saturating_mul(all.f_frsize))
}

#[cfg(windows)]
fn free(folder: &Path) -> Option<u64> {
    use std::os::windows::ffi::OsStrExt;
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetDiskFreeSpaceExW(folder: *const u16, ours: *mut u64, all: *mut u64, free: *mut u64) -> i32;
    }
    // (a network drive wants a `\` at the end)
    let name: Vec<u16> = folder.join("").as_os_str().encode_wide().chain([0]).collect();
    let mut ours = 0;
    // SAFETY: the name ends with 0, `ours` is one number, the others are not asked for
    let known = unsafe { GetDiskFreeSpaceExW(name.as_ptr(), &mut ours, std::ptr::null_mut(), std::ptr::null_mut()) } != 0;
    known.then_some(ours)
}

#[cfg(not(any(unix, windows)))]
fn free(_folder: &Path) -> Option<u64> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(folder: &Path, files: &[(&str, usize)]) {
        for (name, bytes) in files {
            let path = folder.join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, vec![7; *bytes]).unwrap();
        }
    }

    #[test]
    fn stops_goes_on_and_goes_away() {
        let top = std::env::temp_dir().join(format!("wusel-carry-{}", std::process::id()));
        _ = std::fs::remove_dir_all(&top);
        let (from, copies) = (top.join("Spiele").join("Größe"), top.join("games"));
        write(&from, &[("Gfx/1.gfx", 1000), ("Gfx/2.gfx", 2000), ("Map/User/a.map", 30), ("setup.exe", 5000)]);
        std::fs::create_dir_all(from.join("Map/Empty")).unwrap();
        let plan = Plan::new(&from, &["Gfx".into(), "Map".into(), "not there".into(), "Gfx/1.gfx".into()]);
        assert_eq!((plan.parts.len(), plan.bytes(), plan.begun(&copies, "IV")), (3, 3030, 0));

        // stopped at once, and after the first file
        let watch = Watch { stop: true.into(), ..Watch::default() };
        let place = copies.join("IV");
        assert_eq!(plan.carry(&copies, "IV", &place, &watch).unwrap_err().kind(), ErrorKind::Interrupted);
        plan.one(&plan.parts[0], &copies.join(UNFINISHED).join("IV").join("Gfx/1.gfx"), &Watch::default()).unwrap();
        assert_eq!(plan.begun(&copies, "IV"), 1000);
        assert!(all(&copies).is_empty() && !place.exists(), "half a copy is none");

        let watch = Watch::default();
        plan.carry(&copies, "IV", &place, &watch).unwrap();
        assert_eq!(watch.done.into_inner(), 3030);
        assert!(place.join("Map/User/a.map").is_file() && place.join("Map/Empty").is_dir() && !place.join("setup.exe").exists() && !copies.join(UNFINISHED).exists());
        assert_eq!(all(&copies), [(place.clone(), Origin { from: from.clone(), bytes: 3030 })]);
        assert_eq!(std::fs::metadata(place.join("Gfx/2.gfx")).unwrap().modified().unwrap(), std::fs::metadata(from.join("Gfx/2.gfx")).unwrap().modified().unwrap());
        // what is there is not written over
        assert_eq!(plan.carry(&copies, "IV", &place, &Watch::default()).unwrap_err().kind(), ErrorKind::AlreadyExists);

        // never what is not ours
        assert!(remove(&copies, &from).is_err() && from.join("setup.exe").is_file());
        clear(&copies).unwrap();
        remove(&copies, &place).unwrap();
        assert!(!copies.exists() && from.join("Gfx/2.gfx").is_file());
        clear(&copies).unwrap();
        assert!(room(&copies).is_some_and(|b| b > 0));
        std::fs::remove_dir_all(&top).unwrap();
    }
}
