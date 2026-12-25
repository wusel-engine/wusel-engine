// SPDX-License-Identifier: GPL-3.0-or-later

//! Files of a program that may be running while they are replaced: the old one gets another name,
//! which every system allows, and goes when nobody has it open any more.

use std::path::{Path, PathBuf};
use std::time::Duration;
use wusel_formats::home::{self, Lock};

/// Moves the old file out of the way; `None`: there is none.
pub fn aside(file: &Path) -> std::io::Result<Option<PathBuf>> {
    if !file.exists() {
        return Ok(None);
    }
    let old = old_name(file);
    wusel_files::rename(file, &old).map(|()| Some(old))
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

/// Deletes a file; that it is not there is as good. Windows refuses for a moment while somebody
/// looks at it.
pub fn delete(file: &Path) -> std::io::Result<()> {
    let mut tries = 0;
    loop {
        match std::fs::remove_file(file) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(e) if cfg!(windows) && e.kind() == std::io::ErrorKind::PermissionDenied && tries < 10 => tries += 1,
            done => return done,
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// All old ones of our files in this folder.
pub(crate) fn sweep(folder: &Path) {
    let old = |name: &str| crate::ours().any(|o| name.strip_prefix(o).is_some_and(|rest| rest.starts_with('.') && rest.ends_with(".old")));
    for e in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        if e.file_name().to_str().is_some_and(old) {
            _ = delete(&e.path());
        }
    }
}

/// Old files that are still open, in a list in the folder with the player's data: the next start
/// deletes them.
#[derive(Default)]
pub struct Later(pub Vec<PathBuf>, PathBuf);

impl Later {
    pub fn read(data: &Path) -> Later {
        let list = data.join("updates").join("old-files.json");
        let olds: Vec<PathBuf> = std::fs::read(&list).ok().and_then(|d| serde_json::from_slice(&d).ok()).unwrap_or_default();
        Later(olds.into_iter().filter(|f| f.extension().is_some_and(|e| e == "old")).collect(), list)
    }

    pub fn write(&self) {
        if self.0.is_empty() {
            _ = std::fs::remove_file(&self.1);
        } else if let Err(e) = wusel_files::replace(&self.1, &serde_json::to_vec(&self.0).unwrap_or_default()) {
            log::warn!("{}: {e}", self.1.display());
        }
    }

    /// At start.
    pub fn delete(mut self) {
        if !self.0.is_empty() {
            self.0.retain(|f| std::fs::remove_file(f).is_err() && f.exists());
            self.write();
        }
    }
}

/// Only one program at a time changes the files in a folder, whatever folder it has for its data.
pub struct Alone(PathBuf, Option<Lock>);

impl Alone {
    /// `file` is made for it, and taken away afterwards. `None`: another one is at it.
    pub fn with(file: PathBuf) -> Option<Alone> {
        match home::lock(&file) {
            Lock::Taken => None,
            lock => Some(Alone(file, Some(lock))),
        }
    }

    pub fn in_folder(folder: &Path) -> Option<Alone> {
        Alone::with(folder.join("update.lock"))
    }
}

impl Drop for Alone {
    fn drop(&mut self) {
        self.1 = None;
        _ = std::fs::remove_file(&self.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_old_program_gets_a_free_name() {
        let tmp = std::env::temp_dir().join(format!("wusel-old-{}", std::process::id()));
        std::fs::create_dir_all(&tmp).unwrap();
        let exe = tmp.join("wusel-engine.exe");
        assert_eq!(aside(&exe).unwrap(), None);
        assert_eq!(old_name(&exe), tmp.join("wusel-engine.exe.old"));
        std::fs::write(tmp.join("wusel-engine.exe.old"), b"").unwrap();
        assert_eq!(old_name(&exe), tmp.join("wusel-engine.exe.old"), "a leftover goes");
        // (a folder stands for what cannot be deleted)
        std::fs::create_dir(tmp.join("wusel-engine.exe.old")).unwrap();
        assert_eq!(old_name(&exe), tmp.join("wusel-engine.exe.1.old"));
        std::fs::remove_dir_all(&tmp).unwrap();
    }

    #[test]
    fn what_is_still_open_goes_later() {
        let tmp = std::env::temp_dir().join(format!("wusel-later-{}", std::process::id()));
        let (gone, open) = (tmp.join("a.old"), tmp.join("b.old"));
        std::fs::create_dir_all(&open).unwrap();
        std::fs::write(&gone, b"").unwrap();
        let mut later = Later::read(&tmp);
        // (a folder stands for a file that is still open; what does not end so is not ours)
        later.0.extend([gone.clone(), open.clone(), tmp.join("c.txt")]);
        later.write();
        std::fs::write(tmp.join("c.txt"), b"").unwrap();
        Later::read(&tmp).delete();
        assert!(!gone.exists() && tmp.join("c.txt").exists());
        assert_eq!(Later::read(&tmp).0, [open.clone()]);
        std::fs::remove_dir(&open).unwrap();
        Later::read(&tmp).delete();
        assert!(!tmp.join("updates/old-files.json").exists());
        std::fs::remove_dir_all(&tmp).unwrap();
    }
}
