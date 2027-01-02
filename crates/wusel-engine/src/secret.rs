// SPDX-License-Identifier: GPL-3.0-or-later

//! A recording shows everything that a match hides from its players. So nobody can watch the one of
//! a match that is still being played at this machine, and whoever has watched the one of a match
//! they left before its end cannot go back into it.
//!
//! While others take part, there is a small file in `running/` for every recording: the beginning
//! of the recording's name (which stays when it is renamed) and the match's number
//! (`wusel_net::lockstep::Host::token`). It is locked while the match is being recorded, and
//! deleted when the match is over.

use std::collections::BTreeSet;
use std::fs::{File, TryLockError};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;
use wusel_match::Match;

/// Nobody plays a match for longer without a break. (One that is loaded has another number.)
const LONGEST: Duration = Duration::from_secs(48 * 3600);
/// So many matches it remembers whose recording was watched here.
const SEEN: usize = 200;

/// Those that this program records. (Not every system locks files.)
static HERE: Mutex<BTreeSet<PathBuf>> = Mutex::new(BTreeSet::new());

fn here() -> MutexGuard<'static, BTreeSet<PathBuf>> {
    HERE.lock().unwrap_or_else(|e| e.into_inner())
}

/// What is known of the match of a recording.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Still {
    /// It is over, or nobody else took part.
    Over,
    /// It is being played at this machine.
    Here,
    /// It was left before its end, and the others may still play it. Its number.
    Left(u64),
}

/// The part of a recording's name that never changes.
fn head(recording: &Path) -> Option<String> {
    let stem = recording.file_stem()?.to_str()?;
    Some(stem.splitn(3, '-').take(2).collect::<Vec<_>>().join("-"))
}

/// One of the files in `running/`.
struct Note {
    path: PathBuf,
    /// The [`head`] of the recording.
    head: String,
    token: u64,
}

impl Note {
    fn of(path: PathBuf) -> Option<Note> {
        let (head, token) = path.file_name()?.to_str()?.rsplit_once('.')?;
        let (head, token) = (head.to_owned(), u64::from_str_radix(token, 16).ok()?);
        Some(Note { path, head, token })
    }

    fn is_locked(&self) -> bool {
        let locked = |f: File| matches!(f.try_lock_shared(), Err(TryLockError::WouldBlock));
        here().contains(&self.path) || File::open(&self.path).is_ok_and(locked)
    }

    fn is_old(&self) -> bool {
        let age = std::fs::metadata(&self.path).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok());
        age.is_some_and(|a| a > LONGEST)
    }

    fn delete(&self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

/// What is remembered in this folder.
#[derive(Clone)]
pub struct Secrets {
    home: PathBuf,
}

/// This machine's.
pub fn own() -> Secrets {
    Secrets { home: crate::paths::user_dir() }
}

impl Secrets {
    fn folder(&self) -> PathBuf {
        self.home.join("running")
    }

    fn notes(&self) -> Vec<Note> {
        std::fs::read_dir(self.folder()).into_iter().flatten().flatten().filter_map(|e| Note::of(e.path())).collect()
    }

    pub fn still(&self, recording: &Path) -> Still {
        let head = head(recording);
        // (there are several if the match went on from its savegame: each time with another number)
        let all: Vec<Note> = self.notes().into_iter().filter(|n| Some(&n.head) == head.as_ref()).collect();
        if all.iter().any(Note::is_locked) {
            return Still::Here;
        }
        all.iter().find(|n| !n.is_old()).map_or(Still::Over, |n| Still::Left(n.token))
    }

    /// Whether somebody at this machine plays this match now (as far as it is recorded).
    pub fn is_played(&self, token: u64) -> bool {
        self.notes().iter().any(|n| n.token == token && n.is_locked())
    }

    /// The recording of the match `token` has begun.
    pub fn begin(&self, recording: &Path, token: u64) -> Option<Guard> {
        self.notes().iter().filter(|n| n.is_old() && !n.is_locked()).for_each(Note::delete);
        let path = self.folder().join(format!("{}.{token:016x}", head(recording)?));
        let file = std::fs::create_dir_all(self.folder()).and_then(|()| File::create(&path));
        let file = file.map_err(|e| log::warn!("{}: {e}", path.display())).ok()?;
        if let Err(e) = file.try_lock() {
            log::debug!("{}: {e}", path.display());
        }
        here().insert(path.clone());
        Some(Guard { secrets: self.clone(), path, token, _file: file })
    }

    fn list(&self) -> PathBuf {
        self.home.join("watched-matches")
    }

    /// Whoever is at this machine sees everything of this match from now on.
    pub fn remember(&self, token: u64) {
        if token == 0 || self.has_seen(token) {
            return;
        }
        let (old, new) = (crate::paths::text_of(&self.list()), format!("{token:016x}"));
        let lines: Vec<&str> = old.lines().chain([new.as_str()]).collect();
        let text = lines[lines.len().saturating_sub(SEEN)..].join("\n") + "\n";
        if let Err(e) = std::fs::create_dir_all(&self.home).and_then(|()| wusel_files::replace(&self.list(), text.as_bytes())) {
            log::warn!("{}: {e}", self.list().display());
        }
    }

    pub fn has_seen(&self, token: u64) -> bool {
        let line = format!("{token:016x}");
        token != 0 && crate::paths::text_of(&self.list()).lines().any(|l| l == line)
    }
}

/// As long as a match is recorded in which others take part.
pub struct Guard {
    secrets: Secrets,
    path: PathBuf,
    token: u64,
    /// Locked until it is closed.
    _file: File,
}

impl Guard {
    /// The match is over, and everybody may see everything.
    pub fn over(&self) {
        // (it has several recordings if the host had to send it anew)
        self.secrets.notes().iter().filter(|n| n.token == self.token).for_each(Note::delete);
    }
}

impl Drop for Guard {
    fn drop(&mut self) {
        here().remove(&self.path);
    }
}

/// Somebody has won, or all who are left are on the same side.
pub fn is_over(m: &Match) -> bool {
    let all = || (1..=m.players()).filter(|p| m.plays(*p));
    let left: Vec<u8> = all().filter(|p| !m.defeated(*p)).collect();
    all().any(|p| m.won(p)) || left.iter().all(|a| left.iter().all(|b| a == b || m.are_allies(*a, *b)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_running_match_stays_a_secret() {
        let home = std::env::temp_dir().join(format!("wusel-secret-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        let s = Secrets { home: home.clone() };
        let recording = Path::new("/r/1700000000-mp2-Some-map.replay");
        assert_eq!(s.still(recording), Still::Over, "nothing is known about it");

        let guard = s.begin(recording, 0xabc).unwrap();
        assert_eq!(s.still(recording), Still::Here);
        assert!(s.is_played(0xabc) && !s.is_played(0xabd));
        // (the lock alone, as another program sees it)
        here().remove(&guard.path);
        if cfg!(target_os = "linux") {
            assert_eq!(s.still(recording), Still::Here);
        }
        drop(guard);
        assert_eq!(s.still(recording), Still::Left(0xabc));
        assert!(!s.is_played(0xabc));
        // another name does not help
        assert_eq!(s.still(Path::new("/r/1700000000-mp2-Other.replay")), Still::Left(0xabc));
        assert_eq!(s.still(Path::new("/r/1700000001-mp2-Some-map.replay")), Still::Over);

        // the host sent it anew: a second recording of the same match, which then ends
        let second = Path::new("/r/1700000100-mp2-Some-map.replay");
        let guard = s.begin(second, 0xabc).unwrap();
        assert_eq!((s.still(recording), s.still(second)), (Still::Left(0xabc), Still::Here));
        guard.over();
        drop(guard);
        assert_eq!((s.still(recording), s.still(second)), (Still::Over, Still::Over));

        // it goes on from its savegame another day, in the same file
        drop(s.begin(recording, 0xabc).unwrap());
        let guard = s.begin(recording, 0xdef).unwrap();
        assert_eq!(s.still(recording), Still::Here);
        drop(guard);
        assert!(matches!(s.still(recording), Still::Left(0xabc | 0xdef)));

        assert!(!s.has_seen(5));
        (1..=300).for_each(|t| s.remember(t));
        s.remember(0);
        assert!(s.has_seen(300) && s.has_seen(101) && !s.has_seen(100) && !s.has_seen(0));
        std::fs::remove_dir_all(&home).unwrap();
    }
}
