//! Writes a file so that everybody finds either the old or the new one: when
//! the program ends in the middle, when the disk is full, and when several
//! threads or programs write the same file at the same moment. Use it for
//! everything that is written more than once: settings, progress, savegames,
//! caches.

pub mod carry;

use std::fs::{File, OpenOptions};
use std::io::{Error, ErrorKind, Result, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// What is written beside the file until it is complete.
const ENDING: &str = "new";

/// Puts `data` in the place of what is there. Makes the folder if it is missing.
pub fn replace(path: &Path, data: &[u8]) -> Result<()> {
    if let Some(folder) = path.parent().filter(|f| !f.as_os_str().is_empty()) {
        std::fs::create_dir_all(folder)?;
    }
    let (mut file, new) = beside(path)?;
    let written = file.write_all(data).and_then(|()| file.sync_all());
    drop(file);
    written.and_then(|()| rename(&new, path)).inspect_err(|_| _ = std::fs::remove_file(&new))
}

/// Moves a file or folder. Windows refuses that for a moment while a virus
/// scanner or somebody else reads one of the two.
pub fn rename(from: &Path, to: &Path) -> Result<()> {
    let mut wait = 10;
    loop {
        match std::fs::rename(from, to) {
            Err(e) if cfg!(windows) && e.kind() == ErrorKind::PermissionDenied && wait < 1000 => {
                std::thread::sleep(Duration::from_millis(wait));
                wait *= 2;
            }
            done => return done,
        }
    }
}

/// Whether this is a file that somebody is still writing (or has left behind: [`left_behind`]).
pub fn unfinished(path: &Path) -> bool {
    path.extension().and_then(|e| e.to_str()).and_then(|e| e.strip_prefix(ENDING)).is_some_and(|n| n.bytes().all(|b| b.is_ascii_digit()))
}

/// A new file beside this one that nobody else writes.
fn beside(path: &Path) -> Result<(File, PathBuf)> {
    let mut last = Error::from(ErrorKind::AlreadyExists);
    for n in 0..200 {
        let mut name = path.file_name().ok_or(ErrorKind::InvalidInput)?.to_owned();
        name.push(if n == 0 { format!(".{ENDING}") } else { format!(".{ENDING}{n}") });
        let new = path.with_file_name(name);
        if old(&new) {
            _ = std::fs::remove_file(&new);
        }
        match OpenOptions::new().write(true).create_new(true).open(&new) {
            Ok(file) => return Ok((file, new)),
            // (on Windows also: somebody has just deleted it)
            Err(e) if matches!(e.kind(), ErrorKind::AlreadyExists | ErrorKind::PermissionDenied) => last = e,
            Err(e) => return Err(e),
        }
    }
    Err(last)
}

/// Whether this is an unfinished file of a program that ended in the middle, which can go.
pub fn left_behind(path: &Path) -> bool {
    unfinished(path) && old(path)
}

fn old(new: &Path) -> bool {
    let date = new.metadata().and_then(|m| m.modified()).ok();
    date.and_then(|d| d.elapsed().ok()).is_some_and(|age| age > Duration::from_secs(3600))
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Folder {
            let folder = std::env::temp_dir().join(format!("wusel-files-{}-{name}", std::process::id()));
            _ = std::fs::remove_dir_all(&folder);
            Folder(folder)
        }

        fn names(&self) -> Vec<String> {
            let mut all: Vec<_> = std::fs::read_dir(&self.0).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
            all.sort();
            all
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn many_write_the_same_file() {
        let folder = Folder::new("many");
        let file = folder.0.join("deep").join("settings.json");
        let text = |n: usize| n.to_string().repeat(20_000 + n);
        let all: Vec<String> = (0..16).map(text).collect();
        replace(&file, all[0].as_bytes()).unwrap();
        std::thread::scope(|s| {
            for mine in &all {
                s.spawn(|| {
                    for _ in 0..20 {
                        replace(&file, mine.as_bytes()).unwrap();
                        let read = std::fs::read_to_string(&file).unwrap();
                        assert!(all.contains(&read), "{} letters", read.len());
                    }
                });
            }
        });
        assert_eq!(Folder(folder.0.join("deep")).names(), ["settings.json"]);
    }

    #[test]
    fn what_cannot_be_written_leaves_nothing() {
        let folder = Folder::new("nothing");
        // a folder is where the file should be
        let file = folder.0.join("a.json");
        std::fs::create_dir_all(file.join("full")).unwrap();
        assert!(replace(&file, b"text").is_err());
        assert_eq!(folder.names(), ["a.json"]);
    }

    #[test]
    fn unfinished_files_go_when_they_are_old() {
        let folder = Folder::new("old");
        let file = folder.0.join("a.json");
        replace(&file, b"1").unwrap();
        for (name, hours) in [("a.json.new", 2), ("a.json.new1", 0), ("b.json", 2)] {
            let f = File::create(folder.0.join(name)).unwrap();
            f.set_modified(std::time::SystemTime::now() - Duration::from_secs(3600 * hours)).unwrap();
        }
        let gone: Vec<_> = folder.names().into_iter().filter(|n| left_behind(&folder.0.join(n))).collect();
        assert_eq!(gone, ["a.json.new"]);
        // the old one is in nobody's way, the new one is somebody else's
        replace(&file, b"2").unwrap();
        assert_eq!(folder.names(), ["a.json", "a.json.new1", "b.json"]);
    }

    #[test]
    fn names_of_unfinished_files() {
        for (name, is) in [("a.json.new", true), ("a.new17", true), ("a.json", false), ("a.news", false), ("new", false)] {
            assert_eq!(unfinished(Path::new(name)), is, "{name}");
        }
    }
}
