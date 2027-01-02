// SPDX-License-Identifier: GPL-3.0-or-later

//! The program ended by itself: what the next start needs to ask about it, in `crashed.json` beside
//! the settings. Whoever ends it the usual way takes the file away again.

use super::{notes, parts};
use crate::{replay, savegame};
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};

/// After so many seconds nobody knows any more what they did.
const OLD: i64 = 7 * 86_400;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Crash {
    pub version: String,
    /// Unix seconds.
    pub at: i64,
    /// What went wrong and where, as it is reported.
    pub what: String,
    pub notes: String,
    /// The match of then: its recording, and the last savegame.
    pub replay: Option<PathBuf>,
    pub save: Option<PathBuf>,
    /// Nobody had been told yet that a crash is reported: its signature, for when they agree.
    pub untold: Option<String>,
    /// The graphics card, as far as it was known.
    pub graphics: String,
}

/// The files of the match that runs.
static NOW: Mutex<(Option<PathBuf>, Option<PathBuf>)> = Mutex::new((None, None));
/// What was there when the program began.
static LAST: Mutex<Option<Crash>> = Mutex::new(None);

fn file() -> PathBuf {
    crate::paths::user_dir().join("crashed.json")
}

/// A recording begins, or (`None`) is finished.
pub fn records(path: Option<PathBuf>) {
    NOW.lock().unwrap_or_else(PoisonError::into_inner).0 = path;
}

/// A savegame is written.
pub fn saved(path: PathBuf) {
    NOW.lock().unwrap_or_else(PoisonError::into_inner).1 = Some(path);
}

/// The program falls over: `what` is clean already. `untold`: see [`Crash`].
pub fn write(what: &str, untold: Option<String>) {
    // (not a test or a tool, and only the first: what comes after it is its consequence)
    if !notes::begun() || file().exists() {
        return;
    }
    // (whoever holds it may be what is falling over)
    let (replay, save) = NOW.try_lock().map(|n| n.clone()).unwrap_or_default();
    let c = Crash { version: env!("CARGO_PKG_VERSION").into(), at: replay::unix_now(), what: what.into(), notes: notes::tail(), replay, save, untold, graphics: crate::crash::adapter() };
    if let Ok(text) = serde_json::to_vec(&c) {
        // (at the first start of all there may be no folder yet)
        _ = file().parent().map(std::fs::create_dir_all);
        _ = std::fs::write(file(), text);
    }
}

/// The program ends as it should.
pub fn all_well() {
    if notes::begun() {
        _ = std::fs::remove_file(file());
    }
}

/// A crash that is not reported yet, with its signature. Taken away: it is asked about once.
pub fn untold() -> Option<(Crash, String)> {
    let c = serde_json::from_slice::<Crash>(&std::fs::read(file()).ok()?).ok()?;
    let signature = c.untold.clone().filter(|_| is_worth_asking(&c, replay::unix_now()))?;
    _ = std::fs::remove_file(file());
    Some((c, signature))
}

/// At the start: what the last one has left.
pub fn begin() {
    let Ok(data) = std::fs::read(file()) else { return };
    _ = std::fs::remove_file(file());
    let crash = serde_json::from_slice::<Crash>(&data).ok().filter(|c| is_worth_asking(c, replay::unix_now()));
    *LAST.lock().unwrap_or_else(PoisonError::into_inner) = crash;
}

fn is_worth_asking(c: &Crash, now: i64) -> bool {
    !c.version.is_empty() && (0..OLD).contains(&(now - c.at))
}

/// The last time ended by itself, and nobody has said anything about it.
pub fn last() -> Option<Crash> {
    LAST.lock().unwrap_or_else(PoisonError::into_inner).clone()
}

/// Somebody has: it is not asked again.
pub fn told() {
    *LAST.lock().unwrap_or_else(PoisonError::into_inner) = None;
}

impl Crash {
    /// Who played then, as far as that is known.
    pub(super) fn names(&self) -> Vec<String> {
        // (the file of a secret match says that, too)
        let header = |p: &PathBuf| replay::open(p).map(|r| r.header).ok().or_else(|| Some(replay::matches::glance(p)?.chapter.header));
        self.replay.as_ref().filter(|p| p.is_file()).and_then(header).map(|h| h.names()).unwrap_or_default()
    }

    /// The match of then, if there was one.
    pub(super) fn playing(&self) -> Option<Result<parts::Part>> {
        let recorded = self.replay.as_ref().filter(|p| p.is_file()).map(|p| self.recorded(p));
        match (recorded, self.save.as_ref().filter(|p| p.is_file())) {
            (Some(Ok(p)), _) => Some(Ok(p)),
            (_, Some(save)) => Some(self.saved(save)),
            (failed, None) => failed,
        }
    }

    fn recorded(&self, path: &std::path::Path) -> Result<parts::Part> {
        let r = replay::open(path)?;
        let names = r.header.names();
        let last = r.film.states.last().and_then(|t| r.shelf.get(*t)).unwrap_or_else(|| r.film.first.clone().into());
        // (the state is only for the facts: a match of another release may not be read any more)
        let state = wusel_net::msg::decompress(&last).unwrap_or_default();
        let game = wusel_match::Match::from_bytes(&state, &replay::rulebook(&r.header)?);
        let facts = game.map_or(String::new(), |m| parts::facts(&r.header, &m, None));
        let text = format!("{facts}last tick: {}\n", r.film.end);
        Ok(parts::Part { name: "match", file: Some(("match.replay", parts::packed(&r, &names)?.into())), text: text.into() })
    }

    /// Of a match that was not recorded: as it was when it was saved.
    fn saved(&self, path: &std::path::Path) -> Result<parts::Part> {
        let saved = savegame::load(path, crate::online::rulebook(false)?)?;
        let names: Vec<String> = saved.desk.people.iter().map(|p| p.1.clone()).collect();
        let header = replay::Header::of(&saved.game, false, saved.texture_set, &saved.desk.map, &[]);
        let text = parts::facts(&header, &saved.game, None);
        let data = parts::packed(&parts::only_now(&header, &saved.game), &names)?;
        Ok(parts::Part { name: "match", file: Some(("match.replay", data.into())), text: text.into() })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nobody_is_asked_about_long_ago() {
        let c = Crash { version: "0.5.1".into(), at: 1_000_000, ..Crash::default() };
        assert!(is_worth_asking(&c, 1_000_060));
        assert!(!is_worth_asking(&c, 1_000_000 + OLD) && !is_worth_asking(&c, 999_999));
        assert!(!is_worth_asking(&Crash::default(), 10));
        // a file of another release has what it has
        let old: Crash = serde_json::from_str(r#"{"version":"0.5.1","at":5,"more":true}"#).unwrap();
        assert_eq!((old.version.as_str(), old.at, old.replay), ("0.5.1", 5, None));
    }
}
