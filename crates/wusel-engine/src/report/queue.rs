// SPDX-License-Identifier: GPL-3.0-or-later

//! Reports on their way: each is a folder in `reports/` beside the savegames, `report.json` with
//! the words and its files beside it, until it has arrived. A thread sends them, tries again when
//! there was no connection, also after the next start, and gives up after a week.

use super::{Letter, Receipt, Refused};
use crate::replay::unix_now;
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

/// So many wait at most; the oldest goes.
const MOST: usize = 5;
/// Seconds that one waits.
const OLD: i64 = 7 * 86_400;
const WORDS: &str = "report.json";
/// Beside the folders: what has arrived, the newest last, and so many of them.
const ARRIVED: &str = "sent.json";
const MOST_ARRIVED: usize = 50;

/// What became of one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum News {
    Sent { number: String, later: bool },
    /// No connection: it waits.
    Kept,
    Refused(String),
}

/// One that waits, for the list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Waiting {
    pub id: String,
    /// The words have arrived with this number, files of it have not.
    pub number: Option<String>,
    pub idea: bool,
    pub version: String,
    pub title: String,
    pub bytes: u64,
}

/// One that has arrived. It is remembered here, so that people can see what became of it without an account.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Arrived {
    pub number: String,
    pub title: String,
    pub idea: bool,
    /// Of the program that wrote it.
    pub version: String,
    /// When it was written, in seconds since 1970.
    pub at: i64,
}

/// What the thread has to say, by the id of the report.
static NEWS: Mutex<Vec<(String, News)>> = Mutex::new(Vec::new());
/// Wakes the thread, while there is one.
static AWAKE: Mutex<Option<Sender<()>>> = Mutex::new(None);

fn lock<T>(m: &'static Mutex<T>) -> MutexGuard<'static, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

fn folder() -> PathBuf {
    crate::platform::get().save_dir().join("reports")
}

/// Reports in `dir`, the oldest first.
fn all(dir: &Path) -> Vec<PathBuf> {
    let folders = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path());
    let mut all: Vec<_> = folders.filter(|p| p.join(WORDS).is_file() && when(p).is_some()).collect();
    all.sort_by_key(|p| when(p));
    all
}

/// They are named after the second they were written in, and a number if there are several.
fn when(folder: &Path) -> Option<(i64, u32)> {
    let (at, n) = folder.file_name()?.to_str()?.split_once('-')?;
    Some((at.parse().ok()?, n.parse().ok()?))
}

fn id(folder: &Path) -> String {
    folder.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

/// Write it down; the name of its folder.
fn keep(dir: &Path, letter: &Letter, now: i64) -> Result<String> {
    std::fs::create_dir_all(dir)?;
    let place = (0..100).map(|n| dir.join(format!("{now}-{n}"))).find(|p| std::fs::create_dir(p).is_ok()).context("no place for the report")?;
    let write = || -> Result<()> {
        for (name, data) in &letter.files {
            std::fs::write(place.join(name), data)?;
        }
        // (last: without it the folder counts for nothing)
        Ok(wusel_files::replace(&place.join(WORDS), &serde_json::to_vec_pretty(letter)?)?)
    };
    if let Err(e) = write() {
        _ = std::fs::remove_dir_all(&place);
        return Err(e);
    }
    tidy(dir, now);
    Ok(id(&place))
}

fn read(place: &Path) -> Result<Letter> {
    let mut letter: Letter = serde_json::from_slice(&std::fs::read(place.join(WORDS))?)?;
    for e in std::fs::read_dir(place)?.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if name != WORDS && !name.ends_with(".tmp") {
            letter.files.push((name, std::fs::read(e.path())?));
        }
    }
    // the smallest first: those arrive in any case
    letter.files.sort_by_key(|f| f.1.len());
    Ok(letter)
}

/// Whatever is too old or too much goes.
fn tidy(dir: &Path, now: i64) {
    let all = all(dir);
    let much = all.len().saturating_sub(MOST);
    for (n, p) in all.iter().enumerate() {
        let old = when(p).is_some_and(|w| now - w.0 >= OLD);
        if old || n < much {
            _ = std::fs::remove_dir_all(p);
        }
    }
}

/// One try with everything in `dir`. True: some of it waits for another time.
fn send_all(dir: &Path, send: &dyn Fn(&Letter) -> Result<Receipt, Refused>, mut say: impl FnMut(String, News)) -> bool {
    let mut waits = false;
    for place in all(dir) {
        let mut letter = match read(&place) {
            Ok(l) => l,
            Err(e) => {
                log::warn!("a report cannot be read any more: {e:#}");
                _ = std::fs::remove_dir_all(&place);
                continue;
            }
        };
        // (whoever has read "4711" is not told again about its files)
        let known = letter.number.is_some();
        match send(&letter) {
            Ok(Receipt { number, missing }) => {
                match missing.is_empty() {
                    true => log::info!("report {number} has arrived"),
                    false => log::info!("report {number} has arrived, its files wait"),
                }
                let later = !missing.is_empty();
                for f in letter.files.iter().filter(|f| !missing.contains(&f.0)) {
                    _ = std::fs::remove_file(place.join(&f.0));
                }
                letter.number = Some(number.clone());
                if !known {
                    let at = when(&place).map_or(0, |w| w.0);
                    note_down(dir, Arrived { number: number.clone(), title: letter.title.clone(), idea: letter.idea, version: letter.version.clone(), at });
                }
                let kept = later && serde_json::to_vec_pretty(&letter).is_ok_and(|t| wusel_files::replace(&place.join(WORDS), &t).is_ok());
                if !kept {
                    _ = std::fs::remove_dir_all(&place);
                }
                waits |= kept;
                if !known {
                    say(id(&place), News::Sent { number, later });
                }
            }
            Err(Refused::Later(why)) => {
                log::info!("a report waits: {why}");
                waits = true;
                if !known {
                    say(id(&place), News::Kept);
                }
            }
            Err(Refused::Never(why)) => {
                log::warn!("a report was not taken: {why}");
                _ = std::fs::remove_dir_all(&place);
                if !known {
                    say(id(&place), News::Refused(why));
                }
            }
        }
    }
    waits
}

/// (no report is worth less because this could not be written)
fn note_down(dir: &Path, new: Arrived) {
    let mut all = arrived_in(dir);
    all.retain(|a| a.number != new.number);
    all.push(new);
    all.drain(..all.len().saturating_sub(MOST_ARRIVED));
    let written = serde_json::to_vec_pretty(&all).map_err(anyhow::Error::from).and_then(|t| Ok(wusel_files::replace(&dir.join(ARRIVED), &t)?));
    if let Err(e) = written {
        log::warn!("the list of reports is not written: {e:#}");
    }
}

fn arrived_in(dir: &Path) -> Vec<Arrived> {
    std::fs::read(dir.join(ARRIVED)).ok().and_then(|t| serde_json::from_slice(&t).ok()).unwrap_or_default()
}

/// What was sent from here and has arrived, the newest last.
pub fn arrived() -> Vec<Arrived> {
    arrived_in(&folder())
}

/// The way of this build and platform.
fn send(letter: &Letter) -> Result<Receipt, Refused> {
    crate::platform::get().send_report(letter).unwrap_or_else(|| match super::URL {
        "" => Err(Refused::Never("this build does not send".into())),
        url => super::post::post(url, None, letter),
    })
}

/// At the start: what was left over, if there is something.
pub fn begin() {
    // (a second program with the same folder leaves it to the first)
    if !super::can_send() || wusel_formats::home::instance() != 1 {
        return;
    }
    let dir = folder();
    tidy(&dir, unix_now());
    if !all(&dir).is_empty() {
        wake();
    }
}

/// Send it as soon as possible. The id it has until then.
pub fn hand_in(letter: &Letter) -> Result<String> {
    let id = keep(&folder(), letter, unix_now())?;
    wake();
    Ok(id)
}

fn wake() {
    let mut awake = lock(&AWAKE);
    if awake.as_ref().is_some_and(|a| a.send(()).is_ok()) {
        return;
    }
    let (to, from) = channel();
    let work = move || {
        // a minute, then more and more, but at least every half hour
        let mut pause = Duration::from_secs(60);
        loop {
            while from.try_recv().is_ok() {}
            let dir = folder();
            tidy(&dir, unix_now());
            let waits = send_all(&dir, &send, |id, news| lock(&NEWS).push((id, news)));
            if !waits {
                // (nobody can wake it between the look and the end)
                let mut awake = lock(&AWAKE);
                if from.try_recv().is_err() {
                    *awake = None;
                    return;
                }
                continue;
            }
            match from.recv_timeout(pause) {
                Ok(()) => pause = Duration::from_secs(60),
                Err(RecvTimeoutError::Timeout) => pause = (pause * 2).min(Duration::from_secs(1800)),
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    };
    match std::thread::Builder::new().name("reports".into()).spawn(work) {
        Ok(_) => *awake = Some(to),
        Err(e) => log::warn!("reports are not sent: {e}"),
    }
}

/// What became of this one, once.
pub fn take_news_of(id: &str) -> Option<News> {
    let mut all = lock(&NEWS);
    let n = all.iter().position(|n| n.0 == id)?;
    Some(all.remove(n).1)
}

/// The same for all others: nobody waits for them in front of a page.
pub fn take_news(but: Option<&str>) -> Vec<News> {
    let mut all = lock(&NEWS);
    let (stay, go) = std::mem::take(&mut *all).into_iter().partition(|n| Some(n.0.as_str()) == but);
    *all = stay;
    go.into_iter().map(|n: (String, News)| n.1).collect()
}

/// Those that have not arrived, or not whole.
pub fn waiting() -> Vec<Waiting> {
    waiting_in(&folder())
}

fn waiting_in(dir: &Path) -> Vec<Waiting> {
    let one = |p: PathBuf| {
        let letter: Letter = serde_json::from_slice(&std::fs::read(p.join(WORDS)).ok()?).ok()?;
        let files = std::fs::read_dir(&p).ok()?.flatten().filter(|e| e.file_name() != WORDS);
        let bytes = files.filter_map(|e| Some(e.metadata().ok()?.len())).sum::<u64>() + letter.detail.len() as u64;
        Some(Waiting { id: id(&p), number: letter.number, idea: letter.idea, version: letter.version, title: letter.title, bytes })
    };
    all(dir).into_iter().filter_map(one).collect()
}

/// Somebody has thought better of it.
pub fn drop(id: &str) {
    let dir = folder();
    if let Some(p) = all(&dir).into_iter().find(|p| self::id(p) == id) {
        _ = std::fs::remove_dir_all(p);
    }
}

/// A file with everything, for a build that does not send; where it is.
pub fn write(letter: &Letter) -> Result<PathBuf> {
    let dir = folder();
    std::fs::create_dir_all(&dir)?;
    let path = (0..100).map(|n| dir.join(format!("wusel-report-{}-{n}.zip", unix_now()))).find(|p| !p.exists()).context("no place for the report")?;
    wusel_files::replace(&path, &zipped(letter)?)?;
    Ok(path)
}

fn zipped(letter: &Letter) -> Result<Vec<u8>> {
    use std::io::Write;
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let how = zip::write::SimpleFileOptions::default();
    zip.start_file("report.txt", how)?;
    zip.write_all(format!("{}\n\n{}", letter.title, letter.detail).as_bytes())?;
    for (name, data) in &letter.files {
        zip.start_file(name.as_str(), how)?;
        zip.write_all(data)?;
    }
    Ok(zip.finish()?.into_inner())
}

#[cfg(test)]
mod tests {
    use super::super::post::tests::letter;
    use super::*;
    use std::cell::RefCell;

    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Folder {
            let f = std::env::temp_dir().join(format!("wusel-reports-{name}-{}", std::process::id()));
            _ = std::fs::remove_dir_all(&f);
            Folder(f)
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn tried(dir: &Path, answer: Result<Receipt, Refused>) -> (bool, Vec<News>, Vec<Letter>) {
        let (seen, mut news) = (RefCell::new(Vec::new()), Vec::new());
        let send = |l: &Letter| {
            seen.borrow_mut().push(l.clone());
            answer.clone()
        };
        let waits = send_all(dir, &send, |_, n| news.push(n));
        (waits, news, seen.into_inner())
    }

    #[test]
    fn a_report_waits_until_it_has_arrived() {
        let dir = Folder::new("waits");
        assert!(waiting_in(&dir.0).is_empty());
        let id = keep(&dir.0, &letter(), 1000).unwrap();
        assert_eq!(waiting_in(&dir.0), [Waiting { id: id.clone(), number: None, idea: letter().idea, version: letter().version, title: "It stopped".into(), bytes: 6010 + letter().detail.len() as u64 }]);
        // no connection
        let (waits, news, seen) = tried(&dir.0, Err(Refused::Later("away".into())));
        assert_eq!((waits, news), (true, vec![News::Kept]));
        let mut whole = letter();
        whole.files.sort_by_key(|f| f.1.len());
        assert_eq!(seen, [whole], "all of it, as it was written");
        // the words arrive, two files do not
        let some = Receipt { number: "4711".into(), missing: vec!["match.replay".into(), "picture.png".into()] };
        let (waits, news, _) = tried(&dir.0, Ok(some));
        assert_eq!((waits, news), (true, vec![News::Sent { number: "4711".into(), later: true }]));
        let noted = Arrived { number: "4711".into(), title: "It stopped".into(), idea: letter().idea, version: letter().version, at: 1000 };
        assert_eq!((arrived_in(&dir.0), waiting_in(&dir.0)[0].number.as_deref()), (vec![noted.clone()], Some("4711")));
        // then the rest, which nobody needs to hear of
        let (waits, news, seen) = tried(&dir.0, Ok(Receipt { number: "4711".into(), missing: vec![] }));
        assert_eq!((waits, news.len(), seen[0].files.len(), seen[0].number.as_deref()), (false, 0, 2, Some("4711")));
        let left: Vec<_> = std::fs::read_dir(&dir.0).unwrap().flatten().map(|e| e.file_name()).collect();
        assert!(all(&dir.0).is_empty() && left == [ARRIVED], "only the list stays behind: {left:?}");
        // one that is refused does not wait
        keep(&dir.0, &letter(), 1000).unwrap();
        let (waits, news, _) = tried(&dir.0, Err(Refused::Never("no".into())));
        assert_eq!((waits, news), (false, vec![News::Refused("no".into())]));
        assert!(all(&dir.0).is_empty());
        assert_eq!(arrived_in(&dir.0), [noted]);
    }

    #[test]
    fn the_last_ones_are_remembered() {
        let dir = Folder::new("remembered");
        std::fs::create_dir_all(&dir.0).unwrap();
        for n in 0..=MOST_ARRIVED {
            note_down(&dir.0, Arrived { number: n.to_string(), ..Arrived::default() });
        }
        note_down(&dir.0, Arrived { number: "7".into(), ..Arrived::default() });
        let all = arrived_in(&dir.0);
        assert_eq!((all.len(), &*all[0].number, &*all[MOST_ARRIVED - 1].number), (MOST_ARRIVED, "1", "7"));
        // (a list that cannot be read is begun anew)
        std::fs::write(dir.0.join(ARRIVED), "{").unwrap();
        assert!(arrived_in(&dir.0).is_empty());
    }

    #[test]
    fn a_few_wait_for_a_week() {
        let dir = Folder::new("few");
        let begin = 1_700_000_000;
        for n in 0..7 {
            keep(&dir.0, &Letter { title: n.to_string(), ..letter() }, begin + n / 2).unwrap();
        }
        let titles = |dir: &Path| waiting_in(dir).into_iter().map(|w| w.title).collect::<Vec<_>>().concat();
        assert_eq!(titles(&dir.0), "23456");
        tidy(&dir.0, begin + 2 + OLD);
        assert_eq!(titles(&dir.0), "6");
        // what is no report stays alone
        std::fs::create_dir(dir.0.join("mine")).unwrap();
        std::fs::write(dir.0.join("wusel-report-1-0.zip"), "x").unwrap();
        tidy(&dir.0, begin + 9 * OLD);
        assert_eq!(std::fs::read_dir(&dir.0).unwrap().count(), 2);
    }

    #[test]
    fn a_file_to_pass_on() {
        let data = zipped(&letter()).unwrap();
        let mut zip = zip::ZipArchive::new(std::io::Cursor::new(data)).unwrap();
        let names: Vec<String> = (0..zip.len()).map(|n| zip.by_index(n).unwrap().name().into()).collect();
        assert_eq!(names, ["report.txt", "picture.png", "match.replay", "log.txt"]);
    }
}
