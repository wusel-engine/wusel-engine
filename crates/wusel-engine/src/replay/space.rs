// SPDX-License-Identifier: GPL-3.0-or-later

//! How long matches stay, and how much room those of one game may take. Nothing goes before the player has said
//! from when on (`home/limits.rs` asks), and a favourite never goes.

use super::matches::{self, Listed};
use super::{is_kept, mark};
use crate::savegame;
use crate::settings::{self, Settings};
use anyhow::{Context, Result, ensure};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use wusel_match::GameId;

/// The option `match_days`: older ones go; 0: none does for that reason.
pub const DAYS: [u32; 4] = [7, 30, 90, 0];
/// The option `match_room`, for the matches of each game, in thousands of megabytes.
pub const ROOM: [u32; 4] = [5, 10, 20, 50];
/// Favourites may take the room divided by this.
const FAVOURITES: u64 = 10;
const DAY: i64 = 86_400_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    pub days: u32,
    pub bytes: u64,
}

impl Limits {
    /// Those that are set, also while nobody has said so yet.
    pub fn of(s: &Settings) -> Limits {
        Limits { days: s.match_days.unwrap_or(30), bytes: u64::from(s.match_room) * 1_000_000_000 }
    }
}

/// A match with all its files.
#[derive(Clone, Debug, Default, PartialEq)]
struct One {
    files: Vec<PathBuf>,
    /// Whose room it takes: that of the game its map is from.
    game: Option<GameId>,
    bytes: u64,
    /// When it was played last, in milliseconds since 1970.
    written: i64,
    favourite: bool,
    /// Somebody plays it now.
    open: bool,
    /// Nobody has played a second of it.
    empty: bool,
}

/// All matches in this folder.
fn matches_in(folder: &Path) -> Vec<One> {
    let mut all: BTreeMap<String, One> = BTreeMap::new();
    for Listed { path, about, .. } in matches::all_in(folder) {
        let key = Some(&about.chapter.id).filter(|id| !id.is_empty()).cloned();
        let one = all.entry(key.unwrap_or_else(|| path.display().to_string())).or_insert_with(|| One { empty: true, ..One::default() });
        let header = &about.chapter.header;
        one.game = one.game.or(header.map_of).or(header.games.first().copied());
        one.bytes += std::fs::metadata(&path).map_or(0, |m| m.len());
        one.written = one.written.max(about.note.written);
        one.favourite |= is_kept(&path);
        one.open |= matches::is_open(&path);
        one.empty &= about.note.head.seconds == 0;
        one.files.push(path);
    }
    all.into_values().collect()
}

/// Those that go at this time. Without limits only what nobody has played.
fn going(all: &[One], limits: Option<Limits>, now: i64) -> Vec<&One> {
    let may = |o: &One| !o.favourite && !o.open;
    let days = |o: &One| (now - o.written) / DAY;
    let old = |o: &One| o.empty && days(o) >= 1 || limits.is_some_and(|l| l.days > 0 && days(o) >= i64::from(l.days));
    let (mut gone, mut left): (Vec<&One>, Vec<&One>) = all.iter().partition(|o| may(o) && old(o));
    let Some(limits) = limits else { return gone };
    left.sort_by_key(|o| o.written);
    for game in left.iter().map(|o| o.game).collect::<BTreeSet<_>>() {
        let of_it = || left.iter().copied().filter(move |o| o.game == game);
        let mut bytes: u64 = of_it().map(|o| o.bytes).sum();
        for o in of_it().filter(|o| may(o)) {
            if bytes <= limits.bytes {
                break;
            }
            bytes -= o.bytes;
            gone.push(o);
        }
    }
    gone
}

/// Deletes what may go, as far as the player has said so. Nobody waits for it.
pub fn tidy() {
    let s = settings::now();
    let limits = s.match_days.map(|_| Limits::of(&s));
    savegame::in_background(move || tidy_in(&matches::folder(), limits, matches::now()));
}

fn tidy_in(folder: &Path, limits: Option<Limits>, now: i64) {
    for one in going(&matches_in(folder), limits, now) {
        for path in &one.files {
            match matches::remove(path) {
                Ok(()) => log::info!("{} is gone: its time or its room was over", path.display()),
                Err(e) => log::warn!("{}: {e:#}", path.display()),
            }
        }
    }
}

/// What there is when the player is asked from when on old matches may go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Asked {
    pub limits: Limits,
    /// Of all matches.
    pub bytes: u64,
    /// When the oldest of them was played last, in seconds since 1970.
    pub oldest: i64,
}

/// Nobody has said so yet, and for the first time there is something that would go.
pub fn asks() -> Option<Asked> {
    let s = settings::now();
    if s.match_days.is_some() {
        return None;
    }
    asks_in(&matches::folder(), Limits::of(&s), matches::now())
}

fn asks_in(folder: &Path, limits: Limits, now: i64) -> Option<Asked> {
    let all: Vec<One> = matches_in(folder).into_iter().filter(|o| !o.empty).collect();
    let due = !going(&all, Some(limits), now).is_empty();
    let oldest = all.iter().map(|o| o.written).min().filter(|_| due)?;
    Some(Asked { limits, bytes: all.iter().map(|o| o.bytes).sum(), oldest: oldest / 1000 })
}

/// In megabytes, rounded up.
fn megabytes(bytes: u64) -> u64 {
    bytes.div_ceil(1_000_000)
}

/// Makes a match a favourite, if there is room for it, or takes that back.
pub(super) fn favourite(path: &Path, on: bool) -> Result<()> {
    favourite_in(path, on, Limits::of(&settings::now()))
}

fn favourite_in(path: &Path, on: bool, limits: Limits) -> Result<()> {
    let all = matches_in(path.parent().unwrap_or(Path::new("")));
    let one = all.iter().find(|o| o.files.iter().any(|f| f == path)).with_context(|| path.display().to_string())?;
    if !on {
        return one.files.iter().filter(|f| is_kept(f)).try_for_each(|f| mark(f, false));
    }
    if one.favourite {
        return Ok(());
    }
    let taken: u64 = all.iter().filter(|o| o.favourite && o.game == one.game).map(|o| o.bytes).sum();
    let most = limits.bytes / FAVOURITES;
    ensure!(
        taken + one.bytes <= most,
        "{}",
        tr!("match-favourites-full", most = megabytes(most), taken = megabytes(taken), needs = megabytes(one.bytes))
    );
    mark(path, true)
}

/// Deletes a match with everything that was ever played of it.
pub(crate) fn delete_match(path: &Path) -> Result<()> {
    let all = matches_in(path.parent().unwrap_or(Path::new("")));
    let files = all.into_iter().map(|o| o.files).find(|f| f.iter().any(|f| f == path));
    files.unwrap_or_else(|| vec![path.into()]).iter().try_for_each(|f| matches::delete(f))
}

#[cfg(test)]
mod tests {
    use super::*;
    use GameId::{S2, S4};

    const NOW: i64 = 1_800_000_000_000;
    const LIMITS: Limits = Limits { days: 30, bytes: 1000 };

    fn one(name: &str, game: GameId, days: i64, bytes: u64) -> One {
        One { files: vec![name.into()], game: Some(game), bytes, written: NOW - days * DAY - 1, ..One::default() }
    }

    fn names(gone: Vec<&One>) -> Vec<String> {
        let mut names: Vec<String> = gone.iter().map(|o| o.files[0].display().to_string()).collect();
        names.sort();
        names
    }

    #[test]
    fn what_is_old_goes() {
        let all = [one("new", S4, 29, 1), one("old", S4, 30, 1), one("older", S2, 300, 1)];
        assert_eq!(names(going(&all, Some(LIMITS), NOW)), ["old", "older"]);
        assert_eq!(names(going(&all, Some(Limits { days: 90, ..LIMITS }), NOW)), ["older"]);
        // never, and before anybody has said anything
        assert!(going(&all, Some(Limits { days: 0, ..LIMITS }), NOW).is_empty() && going(&all, None, NOW).is_empty());
        // (a clock that was wrong)
        assert!(going(&[one("later", S4, -400, 1)], Some(LIMITS), NOW).is_empty());
    }

    /// Each game has its own room, and the oldest go until the others fit into it.
    #[test]
    fn what_has_no_room_goes() {
        let all = [one("b", S4, 2, 400), one("a", S4, 3, 400), one("c", S4, 1, 400), one("two", S2, 9, 900)];
        assert_eq!(names(going(&all, Some(LIMITS), NOW)), ["a"]);
        assert_eq!(names(going(&all, Some(Limits { bytes: 500, ..LIMITS }), NOW)), ["a", "b", "two"]);
        // what goes for its age makes room, too
        let all = [one("a", S4, 31, 400), one("b", S4, 3, 400), one("c", S4, 1, 400)];
        assert_eq!(names(going(&all, Some(LIMITS), NOW)), ["a"]);
    }

    #[test]
    fn favourites_and_what_is_played_stay() {
        let all = [
            One { favourite: true, ..one("star", S4, 300, 900) },
            One { open: true, ..one("open", S4, 200, 900) },
            one("young", S4, 1, 10),
        ];
        assert_eq!(names(going(&all, Some(LIMITS), NOW)), ["young"]);
        assert!(going(&all, Some(Limits { bytes: 5000, ..LIMITS }), NOW).is_empty());
    }

    /// What nobody has played goes without a question.
    #[test]
    fn nothing_was_played() {
        let all = [One { empty: true, ..one("today", S4, 0, 1) }, One { empty: true, ..one("before", S4, 1, 1) }];
        assert_eq!(names(going(&all, None, NOW)), ["before"]);
    }

    #[test]
    fn a_match_and_its_files() {
        use super::super::matches::tests::{Folder, played, whole};
        let folder = Folder::new("space");
        let (_, _, first) = played(&folder.0);
        let (_, _, second) = played(&folder.0);
        // (how it went before somebody went back)
        let before = first.with_file_name(format!("{}.{}", first.file_stem().unwrap().to_string_lossy() + " (9)", matches::EXTENSION));
        std::fs::copy(&first, &before).unwrap();
        let all = matches_in(&folder.0);
        assert_eq!(all.len(), 2);
        let bytes = all[0].bytes.max(all[1].bytes);
        assert!(all.iter().all(|o| o.game == all[0].game && o.game.is_some() && !o.favourite && !o.open && !o.empty));
        // one of them is a favourite, and there is no room for the other
        let limits = Limits { days: 30, bytes: bytes * FAVOURITES };
        favourite_in(&before, true, limits).unwrap();
        favourite_in(&first, true, limits).unwrap();
        assert!(is_kept(&before) && !is_kept(&first));
        let why = favourite_in(&second, true, limits).unwrap_err().to_string();
        assert!(!is_kept(&second) && !why.is_empty());
        // (that one goes when its time is over, and the favourite stays with all its files)
        let later = matches::now() + 31 * DAY;
        assert!(asks_in(&folder.0, limits, matches::now()).is_none());
        assert_eq!(asks_in(&folder.0, limits, later).map(|a| a.bytes), Some(all.iter().map(|o| o.bytes).sum()));
        tidy_in(&folder.0, Some(limits), later);
        assert!(!second.exists() && first.exists() && before.exists());
        // no favourite any more, whichever of its files is meant
        favourite_in(&first, false, limits).unwrap();
        assert!(!is_kept(&before));
        // a match that is played now stays, and nobody deletes it
        let game = super::super::onward::tests::meadow();
        let header = super::super::Header::of(&game, false, 0, "Meadow", &[]);
        let writer = matches::begin(&folder.0, Some(first.clone()), header, whole(&game)).unwrap();
        tidy_in(&folder.0, Some(limits), later);
        assert!(first.exists() && matches::remove(&first).is_err());
        drop(writer);
        delete_match(&first).unwrap();
        assert_eq!(std::fs::read_dir(&folder.0).unwrap().count(), 0);
    }
}
