// SPDX-License-Identifier: GPL-3.0-or-later

//! Won missions of all campaigns, in one JSON file:
//!
//! ```json
//! {
//!   "version": 1,
//!   "last": "s4:roman",
//!   "campaigns": {
//!     "s4:roman": {
//!       "last": "2",
//!       "difficulty": "normal",
//!       "played": 1766400000,
//!       "opened": ["5"],
//!       "won": { "1": { "difficulty": "normal", "at": 1766400000, "seconds": 2710 } }
//!     }
//!   }
//! }
//! ```
//!
//! Whatever this version does not know or cannot read (campaigns of a game to
//! come, new fields, a damaged entry) is written back as it was.

use crate::campaigns::{Campaign, Difficulty, s4};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

pub const FILE: &str = "campaigns.json";
const VERSION: u64 = 1;

/// Where this engine kept the won missions of Settlers IV before.
const OLD_FILE: &str = "progress.cfg";

/// The file in which the original Settlers IV keeps the missions won there, in a folder `Config`.
pub const ORIGINAL_FILE: &str = "MiscData2.cfg";

/// A won mission.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Win {
    /// The hardest it was won with; `None` if there was no choice or nobody
    /// wrote it down.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub difficulty: Option<Difficulty>,
    /// When it was won last, in seconds since 1970.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<u64>,
    /// The shortest game that won it with this difficulty.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seconds: Option<u32>,
    #[serde(flatten)]
    other: Map<String, Value>,
}

impl Win {
    pub fn new(difficulty: Option<Difficulty>, at: Option<u64>, seconds: Option<u32>) -> Self {
        Win { difficulty, at, seconds, other: Map::new() }
    }

    /// Two wins of the same mission as one.
    fn join(&mut self, new: Win) {
        if new.difficulty > self.difficulty {
            self.difficulty = new.difficulty;
            self.seconds = new.seconds;
        } else if new.difficulty == self.difficulty {
            self.seconds = match (self.seconds, new.seconds) {
                (Some(a), Some(b)) => Some(a.min(b)),
                (a, b) => a.or(b),
            };
        }
        self.at = self.at.max(new.at);
        for (k, v) in new.other {
            self.other.entry(k).or_insert(v);
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct CampaignProgress {
    /// By mission id.
    pub won: BTreeMap<String, Win>,
    /// The mission played last, won or not.
    pub last: Option<String>,
    /// The difficulty chosen last.
    pub difficulty: Option<Difficulty>,
    /// When it was played last, in seconds since 1970.
    pub played: Option<u64>,
    /// Missions the player wanted open before those that lead to them were won, by id.
    pub opened: BTreeSet<String>,
    /// Entries of `won` nobody could read.
    unread: Map<String, Value>,
    other: Map<String, Value>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Progress {
    /// By campaign id. Campaigns this version does not know are here, too.
    pub campaigns: BTreeMap<String, CampaignProgress>,
    /// The campaign played last, for "continue".
    pub last: Option<String>,
    /// Greater than ours if a later version wrote the file: its number stays.
    version: u64,
    unread: Map<String, Value>,
    other: Map<String, Value>,
}

impl Default for Progress {
    fn default() -> Self {
        let campaigns = BTreeMap::new();
        Progress { campaigns, last: None, version: VERSION, unread: Map::new(), other: Map::new() }
    }
}

/// What went wrong with the file. Nothing is lost: the file was renamed.
#[derive(Debug, Clone, PartialEq)]
pub struct Damage {
    /// Why the file could not be read.
    pub why: String,
    /// The copy from before the last save was used instead.
    pub from_backup: bool,
}

/// Takes a field out of an object if it has the right type.
fn take<T: DeserializeOwned>(o: &mut Map<String, Value>, key: &str) -> Option<T> {
    let v = serde_json::from_value(o.get(key)?.clone()).ok()?;
    o.remove(key);
    Some(v)
}

fn put<T: Serialize>(o: &mut Map<String, Value>, key: &str, v: &Option<T>) {
    if let Some(v) = v.as_ref().and_then(|v| serde_json::to_value(v).ok()) {
        o.insert(key.into(), v);
    }
}

impl CampaignProgress {
    fn read(mut o: Map<String, Value>) -> Self {
        let mut c = CampaignProgress {
            last: take(&mut o, "last"),
            difficulty: take(&mut o, "difficulty"),
            played: take(&mut o, "played"),
            opened: take(&mut o, "opened").unwrap_or_default(),
            ..Self::default()
        };
        for (id, v) in take::<Map<String, Value>>(&mut o, "won").unwrap_or_default() {
            match serde_json::from_value(v.clone()) {
                Ok(win) => _ = c.won.insert(id, win),
                Err(_) => _ = c.unread.insert(id, v),
            }
        }
        c.other = o;
        c
    }

    fn write(&self) -> Value {
        let mut won = self.unread.clone();
        for (id, win) in &self.won {
            put(&mut won, id, &Some(win));
        }
        let mut o = self.other.clone();
        put(&mut o, "last", &self.last);
        put(&mut o, "difficulty", &self.difficulty);
        put(&mut o, "played", &self.played);
        put(&mut o, "opened", &(!self.opened.is_empty()).then_some(&self.opened));
        put(&mut o, "won", &(!won.is_empty()).then_some(won));
        Value::Object(o)
    }
}

impl Progress {
    /// From the text of a file; only a text that is no JSON object at all is
    /// an error.
    pub fn parse(text: &str) -> Result<Self, String> {
        // some editors put a mark in front
        let v: Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|e| e.to_string())?;
        let Value::Object(mut o) = v else { return Err("not an object".into()) };
        let mut p = Progress { last: take(&mut o, "last"), ..Self::default() };
        p.version = take(&mut o, "version").unwrap_or(0).max(VERSION);
        for (id, v) in take::<Map<String, Value>>(&mut o, "campaigns").unwrap_or_default() {
            match v {
                Value::Object(c) => _ = p.campaigns.insert(id, CampaignProgress::read(c)),
                v => _ = p.unread.insert(id, v),
            }
        }
        p.other = o;
        Ok(p)
    }

    pub fn to_text(&self) -> String {
        let mut campaigns = self.unread.clone();
        campaigns.extend(self.campaigns.iter().map(|(id, c)| (id.clone(), c.write())));
        let mut o = self.other.clone();
        put(&mut o, "version", &Some(self.version));
        put(&mut o, "last", &self.last);
        put(&mut o, "campaigns", &Some(campaigns));
        let mut text = serde_json::to_string_pretty(&Value::Object(o)).unwrap_or_default();
        text.push('\n');
        text
    }

    /// Reads the file in the player's save folder and adds what earlier
    /// versions of this engine stored there. No file is an empty progress. A
    /// damaged one is renamed to `campaigns.damaged.json` and the copy from
    /// before the last save is used.
    pub fn open(folder: &Path) -> (Self, Option<Damage>) {
        let file = folder.join(FILE);
        let read = |p: &Path| std::fs::read(p).map(|b| Self::parse(&String::from_utf8_lossy(&b)));
        let (mut progress, damage) = match read(&file) {
            Ok(Ok(p)) => (p, None),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (Self::default(), None),
            Ok(Err(why)) => {
                let backup = read(&file.with_extension("old.json"));
                if let Err(e) = std::fs::rename(&file, file.with_extension("damaged.json")) {
                    log::warn!("{}: {e}", file.display());
                }
                let from_backup = matches!(backup, Ok(Ok(_)));
                (backup.ok().and_then(Result::ok).unwrap_or_default(), Some(Damage { why, from_backup }))
            }
            Err(e) => {
                log::warn!("{}: {e}", file.display());
                (Self::default(), Some(Damage { why: e.to_string(), from_backup: false }))
            }
        };
        if let Ok(old) = std::fs::read(folder.join(OLD_FILE)) {
            progress.import_old(&String::from_utf8_lossy(&old));
        }
        (progress, damage)
    }

    /// Writes the file; the one before stays as `campaigns.old.json`.
    pub fn save(&self, folder: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(folder)?;
        let file = folder.join(FILE);
        // only a file that can be read is a good copy
        if let Ok(before) = std::fs::read_to_string(&file)
            && Self::parse(&before).is_ok()
        {
            wusel_files::replace(&file.with_extension("old.json"), before.as_bytes())?;
        }
        wusel_files::replace(&file, self.to_text().as_bytes())
    }

    /// Adds the won missions of this engine's earlier file: lines
    /// `won = <map name>`. Can be done again and again, as when an older
    /// version is used in between. Returns how many were new. A map nobody
    /// knows is kept as mission of the campaign `s4:other`.
    pub fn import_old(&mut self, text: &str) -> usize {
        let mut new = 0;
        for name in text.lines().filter_map(|l| l.trim().strip_prefix("won = ")).map(str::trim) {
            if name.is_empty() {
                continue;
            }
            let (campaign, mission) =
                s4::of_stored_name(name).unwrap_or_else(|| ("s4:other".into(), name.to_lowercase()));
            let won = &mut self.campaigns.entry(campaign).or_default().won;
            if !won.contains_key(&mission) {
                won.insert(mission, Win::default());
                new += 1;
            }
        }
        new
    }

    /// What has been won in the original Settlers IV by the text of its file ([`ORIGINAL_FILE`]), which is
    /// only read. `None` if that is another file. Not everything in it can be read.
    pub fn of_original(text: &str) -> Option<Self> {
        let mut p = Self::default();
        for (campaign, mission) in s4::won_in_original(text)? {
            p.won(&campaign, &mission, Win::default());
        }
        Some(p)
    }

    /// Adds another device's progress; every won mission of either stays won.
    pub fn merge(&mut self, other: Progress) {
        let newest = |p: &Progress| p.campaigns.values().filter_map(|c| c.played).max();
        if self.last.is_none() || other.last.is_some() && newest(&other) > newest(self) {
            self.last = other.last;
        }
        self.version = self.version.max(other.version);
        for (id, c) in other.campaigns {
            let mine = self.campaigns.entry(id).or_default();
            if c.played > mine.played || mine.last.is_none() {
                mine.last = c.last.or(mine.last.take());
                mine.difficulty = c.difficulty.or(mine.difficulty);
                mine.played = c.played.max(mine.played);
            }
            mine.opened.extend(c.opened);
            for (mission, win) in c.won {
                match mine.won.get_mut(&mission) {
                    Some(w) => w.join(win),
                    None => _ = mine.won.insert(mission, win),
                }
            }
            keep(&mut mine.unread, c.unread);
            keep(&mut mine.other, c.other);
        }
        keep(&mut self.unread, other.unread);
        keep(&mut self.other, other.other);
    }

    /// The player starts a mission.
    pub fn started(&mut self, campaign: &str, mission: &str, difficulty: Option<Difficulty>, now: u64) {
        self.last = Some(campaign.into());
        let c = self.campaigns.entry(campaign.into()).or_default();
        c.last = Some(mission.into());
        if difficulty.is_some() {
            c.difficulty = difficulty;
            c.other.remove("difficulty");
        }
        c.played = Some(now);
    }

    /// The player won a mission. True if it was the first time.
    pub fn won(&mut self, campaign: &str, mission: &str, win: Win) -> bool {
        let c = self.campaigns.entry(campaign.into()).or_default();
        c.unread.remove(mission);
        match c.won.get_mut(mission) {
            Some(w) => {
                w.join(win);
                false
            }
            None => c.won.insert(mission.into(), win).is_none(),
        }
    }

    /// The player wants to play these although they are not open yet. That wins nothing.
    pub fn open_anyway(&mut self, campaign: &str, missions: impl IntoIterator<Item = String>) {
        self.campaigns.entry(campaign.into()).or_default().opened.extend(missions);
    }

    pub fn win(&self, campaign: &str, mission: &str) -> Option<&Win> {
        self.campaigns.get(campaign)?.won.get(mission)
    }

    /// Which missions can be played, in the order of the campaign: those open
    /// from the start, the won ones, the next after them, and everything that
    /// must have been open before, and those the player opened.
    pub fn open_missions(&self, campaign: &Campaign) -> Vec<bool> {
        let missions = &campaign.missions;
        let won: Vec<bool> = missions.iter().map(|m| self.win(&campaign.id, &m.id).is_some()).collect();
        let mut open: Vec<bool> = missions
            .iter()
            .zip(&won)
            .map(|(m, &w)| w || m.after.is_empty() || m.after.iter().any(|&i| won.get(i) == Some(&true)))
            .collect();
        // Back along the ways that lead to a won mission.
        let mut ways: Vec<usize> = (0..missions.len()).filter(|&i| won[i]).collect();
        while let Some(i) = ways.pop() {
            for &before in missions[i].after.iter().filter(|&&b| b < missions.len()) {
                if !open[before] {
                    open[before] = true;
                    ways.push(before);
                }
            }
        }
        if let Some(p) = self.campaigns.get(&campaign.id) {
            open.iter_mut().zip(missions).for_each(|(o, m)| *o |= p.opened.contains(&m.id));
        }
        open
    }

    /// The mission to offer: the first open one that is not won, else the
    /// last one played.
    pub fn next_mission(&self, campaign: &Campaign) -> Option<usize> {
        let open = self.open_missions(campaign);
        let mut next = (0..open.len()).filter(|&i| open[i]);
        let first = next.find(|&i| self.win(&campaign.id, &campaign.missions[i].id).is_none());
        first.or_else(|| {
            let last = self.campaigns.get(&campaign.id)?.last.as_ref()?;
            campaign.missions.iter().position(|m| m.id == *last)
        })
    }

    /// What goes on after the mission `played`: the one that follows it, else the next one behind
    /// it in the list that is open and not won yet (whoever begins with the fifth lesson goes on
    /// with the sixth), else such a one before it.
    pub fn mission_after(&self, campaign: &Campaign, played: &str) -> Option<usize> {
        let missions = &campaign.missions;
        let at = missions.iter().position(|m| m.id == played)?;
        let open = self.open_missions(campaign);
        let left = |i: &usize| open[*i] && self.win(&campaign.id, &missions[*i].id).is_none();
        missions.iter().position(|m| m.after.contains(&at)).or_else(|| (at + 1..missions.len()).chain(0..at).find(left))
    }
}

fn keep(mine: &mut Map<String, Value>, other: Map<String, Value>) {
    for (k, v) in other {
        mine.entry(k).or_insert(v);
    }
}
