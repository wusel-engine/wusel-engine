// SPDX-License-Identifier: GPL-3.0-or-later

//! Matches for the best lists of Settlers IV, as this machine keeps them: how far each of them has come,
//! so that none goes on from an earlier moment, and what was reached. `wusel_match::season` has the rules of
//! such a match and what counts. The lists of everybody are elsewhere: a service brings them
//! ([`Lists`], `Platform::best_lists`), and without one there are those of this machine alone.
//!
//! A result says nothing by itself, its recording does: [`check`] plays it again, from the very beginning
//! and with the same orders, and finds the same army or an error (`--check <recording>`).

use crate::online::HostMap;
use crate::savegame::Loaded;
use crate::{platform, replay};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard};
use wusel_match::season::{self, Army, Contest, Entry, List, forbids, result};

/// A service with the best lists of everybody. All of it may take a while: nobody calls it on the thread that
/// draws.
pub trait Lists: Send + Sync {
    /// Whoever plays here wants to have to do with it. Before that nothing else is asked, and nothing may
    /// be sent.
    fn opened(&self) -> bool;
    /// The best first. `tribe` `None`: whatever they played, everybody once.
    fn best(&self, season: &str, map: &str, list: List, tribe: Option<u8>) -> Result<Vec<Entry>>;
    /// Enters a match that was played to the end, with its recording.
    fn enter(&self, contest: &Contest, armies: &[Army; 2], recording: &Path) -> Result<()>;
    /// The recording of an entry ([`Entry::recording`]), as a file on this machine.
    fn recording(&self, entry: &Entry) -> Result<PathBuf>;
}

/// The file with all of this, beside the savegames.
const FILE: &str = "seasons.json";

/// A match that was played to the end.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Played {
    pub contest: Contest,
    pub name: String,
    pub armies: [Army; 2],
    /// Seconds since 1970.
    pub at: i64,
    /// Its file. It may be gone by now.
    pub recording: Option<PathBuf>,
    /// The service has it.
    pub sent: bool,
}

impl Played {
    fn result(&self) -> u32 {
        result(self.armies[0].might, self.armies[1].might)
    }

    fn entry(&self) -> Entry {
        let there = self.recording.as_ref().filter(|f| f.is_file());
        Entry {
            name: self.name.clone(),
            tribe: self.contest.tribe,
            result: self.result(),
            armies: Some(self.armies),
            at: self.at,
            checked: false,
            own: true,
            recording: there.map(|f| f.to_string_lossy().into_owned()).unwrap_or_default(),
        }
    }
}

/// How far a match has come that is not over yet.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
struct Going {
    tick: u32,
    file: PathBuf,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Book {
    pub played: Vec<Played>,
    /// By the match's own number.
    going: BTreeMap<u64, Going>,
    /// Whether results go to the service; `None`: nobody was asked yet.
    pub enter: Option<bool>,
}

impl Book {
    /// The best of everybody who plays on this machine.
    pub fn best(&self, season: &str, map: &str, list: List, tribe: Option<u8>) -> Vec<Entry> {
        let mut all = self.tries(season, map, list);
        all.retain(|e| tribe.is_none_or(|t| t == e.tribe));
        all.sort_by(season::order);
        let mut names = std::collections::BTreeSet::new();
        all.retain(|e| names.insert(e.name.clone()));
        all
    }

    /// Every match that was played to the end, the last one first.
    pub fn tries(&self, season: &str, map: &str, list: List) -> Vec<Entry> {
        let of = |c: &Contest| c.season == season && c.map == map && c.list == list;
        let mut all: Vec<Entry> = self.played.iter().filter(|p| of(&p.contest)).map(Played::entry).collect();
        all.sort_by_key(|e| std::cmp::Reverse(e.at));
        all
    }

    /// Whether a match counts that goes on from this moment: neither from before what is known of it, nor once more
    /// after its end. Every match that goes on is known, from its first moment.
    fn counts(&self, number: u64, tick: u32) -> bool {
        !self.played.iter().any(|p| p.contest.number == number) && self.going.get(&number).is_some_and(|g| tick >= g.tick)
    }

    fn reached(&mut self, contest: &Contest, tick: u32, file: &Path) {
        if contest.done {
            self.going.remove(&contest.number);
            return;
        }
        let g = self.going.entry(contest.number).or_default();
        if tick >= g.tick {
            *g = Going { tick, file: file.into() };
        }
    }
}

/// What is kept, and the folder it is from: with another account it is another one.
static BOOK: Mutex<Option<(PathBuf, Book)>> = Mutex::new(None);

fn kept() -> MutexGuard<'static, Option<(PathBuf, Book)>> {
    let mut all = BOOK.lock().unwrap_or_else(|e| e.into_inner());
    let folder = platform::get().save_dir();
    if all.as_ref().is_none_or(|(f, _)| *f != folder) {
        let file = folder.join(FILE);
        // (from before whoever plays here had an account; it is theirs, and nobody else's)
        let before = crate::paths::user_dir().join(FILE);
        if !file.exists() && before.exists() && let Err(e) = std::fs::create_dir_all(&folder).and_then(|()| wusel_files::rename(&before, &file)) {
            log::warn!("{}: {e}", before.display());
        }
        let book = std::fs::read(&file).ok().and_then(|d| serde_json::from_slice(&d).map_err(|e| log::warn!("{}: {e}", file.display())).ok());
        *all = Some((folder, book.unwrap_or_default()));
    }
    all
}

pub fn book() -> Book {
    kept().as_ref().map(|(_, b)| b.clone()).unwrap_or_default()
}

fn change<T>(how: impl FnOnce(&mut Book) -> T) -> Option<T> {
    let mut all = kept();
    let (folder, book) = all.as_mut()?;
    let before = book.clone();
    let done = how(book);
    if *book != before {
        let file = folder.join(FILE);
        let written = serde_json::to_vec(book).map_err(anyhow::Error::from).and_then(|d| Ok(wusel_files::replace(&file, &d)?));
        if let Err(e) = written {
            log::warn!("{}: {e:#}", file.display());
        }
    }
    Some(done)
}

/// Whether results go to the service from now on.
pub fn set_enter(on: bool) {
    change(|b| b.enter = Some(on));
    send();
}

/// All of a match was written down. It cannot go on from before that any more.
pub(crate) fn reached(contest: &Contest, tick: u32, file: &Path) {
    change(|b| b.reached(contest, tick, file));
}

/// A savegame was loaded: a match for a list goes on where it was left. From an earlier moment it
/// does not count any more, and whoever plays hears of it.
pub(crate) fn goes_on(mut loaded: Loaded) -> Loaded {
    let Some(contest) = loaded.desk.contest.clone().filter(|c| !c.done) else { return loaded };
    let mut book = book();
    let counts = book.counts(contest.number, loaded.game.tick());
    match book.going.remove(&contest.number).filter(|_| counts && loaded.file.is_none()) {
        _ if counts && loaded.file.is_some() => return loaded,
        // (a savegame by hand, and nothing has happened since: the recording goes on in the match's own file)
        Some(g) => match replay::matches::load(&g.file) {
            Ok((own, _)) if own.desk.contest.as_ref().is_some_and(|c| c.number == contest.number) => return own,
            Ok(_) => {}
            Err(e) => log::warn!("{}: {e:#}", g.file.display()),
        },
        None => {}
    }
    loaded.desk.contest = None;
    let earlier = tr!("season-earlier");
    loaded.notice = Some(loaded.notice.map_or(earlier.clone(), |n| format!("{n} {earlier}")));
    loaded
}

/// A match was played to the end. True: that is the best one of whoever played it, with this tribe.
pub(crate) fn finished(contest: Contest, name: String, armies: [Army; 2], recording: Option<PathBuf>) -> bool {
    let done = Played { contest, name, armies, at: now(), recording, sent: false };
    let (own, c, file) = (done.result(), done.contest.clone(), done.recording.clone());
    let best = change(|b| {
        let before = b.best(&c.season, &c.map, c.list, Some(c.tribe)).into_iter().find(|e| e.name == done.name);
        b.going.remove(&c.number);
        b.played.push(done);
        before.is_none_or(|e| own > e.result)
    });
    let best = best.unwrap_or(false);
    // (the best one stays, however little room there is for recordings)
    if let Some(file) = file.filter(|_| best)
        && let Err(e) = replay::keep(&file, true)
    {
        log::warn!("{}: {e:#}", file.display());
    }
    send();
    best
}

fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

/// The service, if there is one and whoever plays here has to do with it.
pub fn service() -> Option<std::sync::Arc<dyn Lists>> {
    platform::get().best_lists().filter(|l| l.opened())
}

/// What the service does not have yet goes there, if whoever plays here wants that: after a match, and
/// whenever somebody looks at the lists.
pub fn send() {
    static BUSY: AtomicBool = AtomicBool::new(false);
    let Some(lists) = service() else { return };
    let b = book();
    let waiting: Vec<Played> = b.played.into_iter().filter(|p| !p.sent && p.contest.season == season::SEASON).collect();
    if b.enter != Some(true) || waiting.is_empty() || BUSY.swap(true, Ordering::AcqRel) {
        return;
    }
    let folder = platform::get().save_dir();
    let work = move || {
        for p in waiting {
            // (meanwhile they may not want it any more, or somebody else plays here)
            if platform::get().save_dir() != folder || book().enter != Some(true) {
                break;
            }
            let Some(file) = p.recording.as_ref().filter(|f| f.is_file()) else { continue };
            // (one that begins later, or went on with other rules, proves nothing)
            let done = complete(file).and_then(|_| lists.enter(&p.contest, &p.armies, file));
            match done {
                Ok(()) => _ = change(|b| b.played.iter_mut().filter(|o| o.contest.number == p.contest.number).for_each(|o| o.sent = true)),
                Err(e) => log::warn!("{} is not entered: {e:#}", file.display()),
            }
        }
        BUSY.store(false, Ordering::Release);
    };
    if let Err(e) = std::thread::Builder::new().name("season".into()).spawn(work) {
        log::warn!("no thread for the best lists: {e}");
        BUSY.store(false, Ordering::Release);
    }
}

/// The recording of a match for a list, whole and by the rules of this version.
fn complete(file: &Path) -> Result<(replay::Recording, Contest)> {
    let r = replay::open(file)?;
    let contest = r.header.contest.clone().context("it is no match for a best list")?;
    ensure!(r.header.is_ours(), "version {} played it with other rules", r.header.version);
    ensure!(r.film.start == 0, "its beginning is missing");
    let [_, last] = contest.list.minutes();
    ensure!(replay::seconds(r.film.end.into(), &r.header.rules) >= u64::from(last) * 60, "it ends too early");
    Ok((r, contest))
}

/// Plays a recording again: that it began as every match of this list, that nobody did what nobody may do, and that
/// it goes here as it went there. What the army was worth then.
pub fn check(file: &Path) -> Result<(Contest, [Army; 2])> {
    let (r, contest) = complete(file)?;
    let map = HostMap::open(&contest.file())?;
    let setup = contest.setup(&map.data, &map.title, "").context("this version does not know this list")?;
    let own = setup.players_of(0).first().copied().context("nobody plays")?;
    let mut anew = map.begin_with(&setup, contest.number)?;
    anew.play_alone(true);
    let mut m = r.film.begin(&replay::rulebook(&r.header)?).map_err(anyhow::Error::msg)?;
    ensure!(anew.state_hash() == m.state_hash(), "it did not begin as all others");
    loop {
        if let Some(armies) = contest.score(&m, own) {
            return Ok((contest, armies));
        }
        let orders = r.film.next_orders(&m).context("it ends too early")?;
        if let Some((by, o)) = orders.iter().find(|(by, o)| forbids(own, *by, o)) {
            anyhow::bail!("{o:?} of player {by} at tick {}", m.tick());
        }
        m.step(&orders);
        ensure!(r.film.agrees(&m), "at tick {} it goes another way", m.tick());
    }
}

/// `--check <recording>`: what came of it, as one line of JSON.
pub(crate) fn print_check(file: &Path) -> Result<()> {
    let (contest, armies) = check(file)?;
    println!("{}", serde_json::json!({ "contest": contest, "armies": armies, "result": result(armies[0].might, armies[1].might) }));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn played(name: &str, tribe: u8, might: [u32; 2], at: i64) -> Played {
        let armies = might.map(|might| Army { might, ..Army::default() });
        Played { contest: Contest::new(List::Hghg, season::MAPS[0], tribe, at as u64), name: name.into(), armies, at, ..Played::default() }
    }

    fn of(all: Vec<Entry>) -> Vec<(String, u32)> {
        all.into_iter().map(|e| (e.name, e.result)).collect()
    }

    #[test]
    fn everybody_stands_in_a_list_once() {
        let other = Played { contest: Contest::new(List::Hglg, season::MAPS[0], 0, 9), ..played("Ann", 0, [9999, 9999], 9) };
        let b = Book { played: vec![played("Ann", 0, [10, 5], 1), played("Ann", 1, [20, 5], 2), played("Ben", 0, [10, 5], 3), other], ..Book::default() };
        let best = |tribe| of(b.best(season::SEASON, season::MAPS[0], List::Hghg, tribe));
        assert_eq!(best(None), [("Ann".into(), 45), ("Ben".into(), 25)]);
        assert_eq!(best(Some(0)), [("Ann".into(), 25), ("Ben".into(), 25)], "whoever was earlier is first");
        assert!(best(Some(4)).is_empty());
        assert_eq!(b.tries(season::SEASON, season::MAPS[0], List::Hghg).len(), 3);
        assert!(b.best("another", season::MAPS[0], List::Hghg, None).is_empty());
    }

    #[test]
    fn a_match_is_as_far_as_it_was_written_down() {
        let mut b = Book::default();
        let c = Contest::new(List::Hghg, season::MAPS[0], 0, 7);
        b.reached(&c, 500, Path::new("a"));
        b.reached(&c, 300, Path::new("b"));
        assert_eq!(b.going[&7], Going { tick: 500, file: "a".into() });
        b.reached(&Contest { done: true, ..c }, 900, Path::new("a"));
        assert!(b.going.is_empty());
    }

    #[test]
    fn nobody_goes_back() {
        let mut b = Book::default();
        let c = Contest::new(List::Hghg, season::MAPS[0], 0, 7);
        assert!(!b.counts(7, 500), "nobody knows how far it was");
        b.reached(&c, 500, Path::new("a"));
        assert!(b.counts(7, 500) && b.counts(7, 600) && !b.counts(7, 499) && !b.counts(8, 500));
        // (a copy of the file from before its end, whatever else is known)
        b.played.push(Played { contest: c, ..Played::default() });
        assert!(!b.counts(7, 600));
    }

    /// (A version that knows more must not lose what this one has written.)
    #[test]
    fn the_file() {
        let mut b = Book { played: vec![played("Ann", 2, [3, 4], 5)], enter: Some(true), ..Book::default() };
        b.reached(&Contest::new(List::Hglg, season::MAPS[0], 0, u64::MAX), 5, Path::new("x"));
        assert_eq!(serde_json::from_slice::<Book>(&serde_json::to_vec(&b).unwrap()).unwrap(), b);
        assert_eq!(serde_json::from_str::<Book>("{}").unwrap(), Book::default());
    }
}
