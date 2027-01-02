//! Savegames: a compressed snapshot of the whole game state (the same data
//! multiplayer uses for resyncs), with the rules hash and texture set.

pub mod older;

use anyhow::{Context, Result, bail};
use std::io::{Read, Seek, SeekFrom};
use wusel_game::rules::Rules;
use std::path::Path;
use wusel_match::{GameId, Match, Rulebook};
use wusel_match::ai::Crew;
use wusel_match::setup::RulesName;
use wusel_options::balances;
use crate::replay::{file, matches};
use std::sync::Arc;

/// Files written up to 0.2.22: no format version; their layout is found
/// by trying the stored ones (`wusel_game::save_layout`).
const MAGIC_V1: &[u8; 8] = b"S4SAVE01";
/// Since 0.2.23: rules hash, texture set, [`wusel_game::SAVE_FORMAT`] and the
/// version of the game that wrote it.
const MAGIC: &[u8; 8] = b"S4SAVE02";

/// File extension of all savegames. What one of them is stands at its beginning ([`kind_of`]).
pub const EXT: &str = "wuselsave";
/// What they had up to 0.5.4854: of Settlers IV, of the other games, of matches with others. Such files
/// can still be loaded from anywhere; those in the player's folder get the new one ([`rename_earlier`]).
pub const EARLIER: [(&str, Kind); 3] = [("s4save", Kind::S4), ("wsave", Kind::Other), ("s4mp", Kind::Network)];

/// What a savegame is of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A match of Settlers IV.
    S4,
    /// One of the other games, or of several.
    Other,
    /// A match with others, with its seats: any of them can host it again.
    Network,
}

fn ending(path: &Path) -> &str {
    path.extension().and_then(|e| e.to_str()).unwrap_or_default()
}

/// Whether a file calls itself a savegame of ours.
pub fn is_named(path: &Path) -> bool {
    let end = ending(path);
    end.eq_ignore_ascii_case(EXT) || EARLIER.iter().any(|e| end.eq_ignore_ascii_case(e.0))
}

/// What is in a savegame, by its first bytes; where they say nothing (a damaged one, or none at all) by
/// its earlier ending.
pub fn kind_of(path: &Path) -> Option<Kind> {
    let mut first = [0; 8];
    if std::fs::File::open(path).and_then(|mut f| f.read_exact(&mut first)).is_ok() {
        match &first {
            MAGIC | MAGIC_V1 => return Some(Kind::S4),
            MATCH_MAGIC => return Some(Kind::Other),
            NET_MAGIC => return Some(Kind::Network),
            file::MAGIC => return Some(if matches::is_network(path) { Kind::Network } else { Kind::Other }),
            _ => {}
        }
    }
    EARLIER.iter().find(|e| ending(path).eq_ignore_ascii_case(e.0)).map(|e| e.1)
}

/// The savegames in the player's folder with an ending of 0.5.4854 or older get that of today. Nothing is
/// written over: where two have the same name, the newer one keeps it and the other gets its game or a
/// number behind it. (At every look into the folder: an older release may have been played with, or
/// somebody has copied files there.)
pub fn rename_earlier(folder: &Path) {
    for folder in [folder.to_path_buf(), folder.join("network")] {
        let files = std::fs::read_dir(&folder).into_iter().flatten().flatten().map(|f| f.path());
        let mut old: Vec<_> = files.filter(|p| EARLIER.iter().any(|e| ending(p) == e.0)).collect();
        if old.is_empty() {
            continue;
        }
        old.sort_by_key(|p| std::cmp::Reverse(std::fs::metadata(p).and_then(|m| m.modified()).ok()));
        for path in old {
            let stem = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
            let of_game = head_at(&path).and_then(|h| h.game).map(|g| with_game(&stem, g));
            let numbers = (2..1000).map(|n| format!("{stem} {n}"));
            let names = std::iter::once(stem.clone()).chain(of_game).chain(numbers);
            let Some(new) = names.map(|n| folder.join(format!("{n}.{EXT}"))).find(|p| !p.exists()) else { continue };
            match std::fs::rename(&path, &new) {
                Ok(()) => log::info!("{} is called {} now", path.display(), new.file_name().unwrap_or_default().to_string_lossy()),
                Err(e) => log::warn!("{} keeps its name: {e}", path.display()),
            }
        }
    }
}

/// Where a savegame is that was noted under this name: it may have got today's ending since.
pub fn now_at(path: &Path) -> Option<std::path::PathBuf> {
    if path.is_file() {
        return Some(path.into());
    }
    let (_, kind) = EARLIER.iter().find(|e| ending(path) == e.0)?;
    let stem = path.file_stem()?.to_str()?;
    let names = std::iter::once(stem.to_owned()).chain(GameId::ALL.map(|g| with_game(stem, g)));
    names.map(|n| path.with_file_name(format!("{n}.{EXT}"))).find(|p| p.is_file() && kind_of(p) == Some(*kind))
}

/// The name of a savegame whose plain name another game has already.
fn with_game(name: &str, game: GameId) -> String {
    let of = match game {
        GameId::S1 => "I",
        GameId::S2 => "II",
        GameId::S3 => "III",
        GameId::S4 => "IV",
        GameId::Wl => "Widelands",
    };
    format!("{name} ({of})")
}

/// Save slot path for a player-chosen name (characters that are not safe
/// in file names on Linux and Windows become `_`).
pub fn path_for(name: &str) -> std::path::PathBuf {
    crate::paths::saves_dir().join(format!("{}.{EXT}", clean(name).unwrap_or_else(|| "savegame".into())))
}

/// A name as it can be in a file's; none if nothing is left of it.
pub(crate) fn clean(name: &str) -> Option<String> {
    let clean: String = name
        .trim()
        .chars()
        .map(|c| {
            if c.is_control() || "/\\:*?\"<>|".contains(c) {
                '_'
            } else {
                c
            }
        })
        .take(60)
        .collect();
    Some(clean.trim_matches('.').trim().to_owned()).filter(|c| !c.is_empty())
}

/// The name of a savegame that is written over again and again: two running programs with the
/// same folder keep theirs apart.
pub fn slot(name: &str) -> String {
    slot_of(name, wusel_formats::home::instance())
}

fn slot_of(name: &str, instance: usize) -> String {
    if instance == 1 { name.into() } else { format!("{name} {instance}") }
}

/// Before the savegame at `path` is written over by itself: the one that is there stays under the
/// name with its time, "autosave 2026-12-26 18.40", and of those the oldest go. The
/// newest one is counted, too; with a single one all is as it was.
pub fn keep_older(path: &Path) {
    keep_of(path, crate::options::autosave_copies(), &jiff::tz::TimeZone::system());
}

fn keep_of(path: &Path, copies: usize, zone: &jiff::tz::TimeZone) {
    let (Some(folder), Some(name)) = (path.parent(), path.file_stem().map(|s| s.to_string_lossy().into_owned())) else { return };
    if copies < 2 {
        return;
    }
    let files = || std::fs::read_dir(folder).into_iter().flatten().flatten().map(|f| f.path());
    for p in files().filter(|p| is_named(p) && p.file_stem().is_some_and(|s| s == name.as_str())) {
        let Some(at) = std::fs::metadata(&p).and_then(|m| m.modified()).ok().and_then(|t| jiff::Timestamp::try_from(t).ok()) else { continue };
        let ending = p.extension().map(|e| e.to_string_lossy().into_owned()).unwrap_or_default();
        let older = folder.join(format!("{name} {}.{ending}", at.to_zoned_datetime(zone.clone()).strftime(COPY_TIME)));
        if let Err(e) = std::fs::rename(&p, &older) {
            log::warn!("{} is not kept: {e}", p.display());
        }
    }
    let time = |p: &Path| copy_time(&p.file_stem()?.to_string_lossy(), &name);
    let mut older: Vec<_> = files().filter(|p| is_named(p)).filter_map(|p| Some((time(&p)?, p))).collect();
    older.sort();
    let many = older.len().saturating_sub(copies - 1);
    for (_, p) in &older[..many] {
        _ = std::fs::remove_file(p);
    }
}

/// The time in the name of such a copy (text that sorts like the times).
const COPY_TIME: &str = "%Y-%m-%d %H.%M";

/// When this copy of the savegame `name` was made. Nothing: it is none, or of another program
/// that runs with the same folder.
fn copy_time(stem: &str, name: &str) -> Option<jiff::civil::DateTime> {
    let time = stem.strip_prefix(name)?.strip_prefix(' ')?;
    // (as long as it is written, so that no name of a player's own passes for one)
    (time.len() == "2026-12-26 18.40".len()).then(|| jiff::civil::DateTime::strptime(COPY_TIME, time).ok())?
}

/// The savegame of whoever left a match of this game without one: the next takes its place.
const UNSAVED: &str = "unsaved-";

pub fn unsaved_slot(m: &Match) -> String {
    slot(&format!("{UNSAVED}{}", m.games().first().map_or("", |g| wusel_menu::world::tag(*g))))
}

pub fn is_unsaved(path: &Path) -> bool {
    path.file_stem().is_some_and(|s| s.to_string_lossy().starts_with(UNSAVED))
}

/// The longest name the games' own windows take.
const NAME_LENGTH: usize = 40;

/// A name for a new savegame that none has yet: the map or mission and when it was, as
/// "The Bay - 23 Dec 21.40".
pub fn suggest(title: &str) -> String {
    let taken = |name: &str| {
        let own = path_for(name);
        let online = own.file_name().map(|f| network_dir().join(f));
        own.exists() || online.is_some_and(|f| f.exists())
    };
    suggest_at(title, &jiff::ZonedDateTime::now(), taken)
}

fn suggest_at(title: &str, now: &jiff::ZonedDateTime, taken: impl Fn(&str) -> bool) -> String {
    let months = tr!("save-months");
    let month = usize::try_from(now.month()).unwrap_or(1);
    let date = tr!(
        "save-date",
        day = now.day().to_string().as_str(),
        month = months.split_whitespace().nth(month - 1).unwrap_or_default(),
        time = format!("{:02}.{:02}", now.hour(), now.minute()).as_str()
    );
    // (what no file name may have would come back as `_`)
    let clean = title.replace(|c: char| c.is_control() || "/\\:*?\"<>|".contains(c), " ");
    let clean = clean.split_whitespace().collect::<Vec<_>>().join(" ");
    let name = |n: u32| {
        let end = if n > 1 { format!("{date} ({n})") } else { date.clone() };
        let room = NAME_LENGTH.saturating_sub(end.chars().count() + 3);
        let title: String = clean.chars().take(room).collect();
        match title.trim_end_matches([' ', '-', '.', ',', '·']) {
            "" => end,
            title => format!("{title} - {end}"),
        }
    };
    (1..100).map(name).find(|n| !taken(n)).unwrap_or(date)
}

/// Savegames of the other games' matches.
const MATCH_MAGIC: &[u8; 8] = b"WMATCH01";

/// What a savegame has.
pub struct Loaded {
    pub game: Match,
    /// The computer players, with what they remember.
    pub crew: Crew,
    /// Of the ground of Settlers IV (else 0).
    pub texture_set: u32,
    /// What the screen of the match remembered.
    pub desk: Desk,
    /// What the players have to know of it, said once: [`say`].
    pub notice: Option<String>,
    /// The file of the match, which goes on with it ([`matches::goes_on`]); none for a plain savegame.
    pub file: Option<std::path::PathBuf>,
}

impl Loaded {
    /// It is played from now on: what is written of it goes into its own file, and what the players have to
    /// know of it is said.
    pub fn begins(&self) {
        say(self.notice.clone());
        matches::goes_on(self.file.clone(), self.game.tick());
    }

    /// Who goes on at the screen, by player: the people who saved the match,
    /// or where that is not known the first place somebody has to play.
    pub fn people(&self) -> Vec<(u8, String)> {
        let free = |p: &u8| self.game.plays(*p) && self.game.computer(*p).is_none();
        let known: Vec<_> = self.desk.people.iter().filter(|p| free(&p.0)).cloned().collect();
        if !known.is_empty() {
            return known;
        }
        let first = (1..=self.game.players()).filter(free).min_by_key(|p| self.game.defeated(*p));
        vec![(first.unwrap_or(1), String::new())]
    }

    /// What its window is called: as the file at `path`, where a player has chosen that name.
    pub fn title(&self, path: &Path) -> String {
        let of_file = kind_of(path).is_some() || self.desk.map.is_empty();
        if of_file { display_name(path) } else { self.desk.map.clone() }
    }
}

/// What a savegame has besides the match and its computer players; those of
/// Settlers IV have the map and the mission of it.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Desk {
    /// Name of the map, for the lists.
    pub map: String,
    /// What it says of itself ([`crate::map_words::kept`]).
    pub words: String,
    /// The people at the screen, by player.
    pub people: Vec<(u8, String)>,
    /// What the screen remembers of the people at it, by player
    /// ([`crate::table::Table::memory`]).
    pub memory: Vec<(u8, String)>,
    /// Campaign and mission, if the match is one.
    pub mission: Option<(String, String)>,
    /// It goes on from a replay ([`crate::session::Session::is_again`]).
    pub again: bool,
    /// The curves of Settlers IV's statistics (`ui::history`); empty: not known.
    #[serde(skip)]
    pub curves: Vec<u8>,
}

/// The beginning of a match's savegame, for lists: read without the rest, and
/// as JSON, so that every version can read those of all others.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Head {
    pub game: Option<GameId>,
    pub map: String,
    /// What the map says of itself, for the help; nothing in those of older versions.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub words: String,
    /// Played time.
    pub seconds: u32,
    /// The other games on the same map, and the ground of Settlers IV if that is one of them.
    pub with: Vec<GameId>,
    /// See [`Match::map_of`]; nothing in those of older versions.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub map_of: Option<GameId>,
    pub texture_set: u32,
    /// The people who played at the screen, by player.
    pub people: Vec<(u8, String)>,
    /// Campaign and mission, if the match is one.
    pub mission: Option<(String, String)>,
    /// Somebody cheated in the match.
    pub cheated: bool,
    /// It goes on from a replay.
    pub again: bool,
    /// So many play, people and computers; 0: an earlier version did not say.
    pub players: u8,
    /// What the rules of the match are called; nothing in those of older versions.
    pub rules: Option<RulesName>,
}

/// The match goes on by the table of soldiers that belongs to it (`wusel_match::options::values_alone`), whichever the
/// rules it was read with have. (What is saved says all that is needed for it, also in those of older versions.)
pub(crate) fn right_table(m: &mut Match, mission: bool) -> Result<()> {
    let values = wusel_match::options::of(m);
    let Some(g) = m.s4_mut() else { return Ok(()) };
    let network = !wusel_match::options::values_alone(&values, mission || g.script.setup.campaign || g.script.setup.tutorial);
    let now = g.rules();
    if now.multiplayer != network {
        g.rebuild_derived(wusel_match::changed_rules(&Arc::new(Rules::load(&now.game_dir, network)?), &now.changes));
    }
    Ok(())
}

/// The built-in preset whose rules a match has, or is most like. The savegame itself has the rules.
fn rules_of(m: &Match) -> Option<RulesName> {
    let (all, games) = (wusel_match::options::of(m), m.games());
    if all.is_empty() {
        return None;
    }
    let (base, others) = wusel_options::most_like(&all, games[0].into());
    // (a balance that others made is a preset of its own)
    let balance = games.iter().find_map(|g| balances::find(wusel_options::Game::from(*g).name(), *m.changes(*g).0.get(balances::KEY)?));
    let balance = balance.filter(|_| base == wusel_options::RECOMMENDED);
    let numbers = |g: &GameId| if balance.is_some() { balances::own_changes(m.changes(*g)) } else { m.changes(*g).0.len() };
    let changed = others > 0 || games.iter().any(|g| numbers(g) > 0);
    Some(RulesName { id: balance.map_or_else(|| wusel_options::BUILTIN[base].into(), |b| b.id()), name: String::new(), changed })
}

impl Head {
    /// In the order of their numbers.
    pub fn games(&self) -> Vec<GameId> {
        GameId::ALL.into_iter().filter(|g| self.has(*g)).collect()
    }

    pub fn has(&self, game: GameId) -> bool {
        self.game == Some(game) || self.with.contains(&game)
    }

    /// The same, and the game whose map it is: where somebody looks for it.
    pub fn listed_under(&self) -> Vec<GameId> {
        GameId::ALL.into_iter().filter(|g| self.has(*g) || self.map_of == Some(*g)).collect()
    }
}

/// Counts the savegames this program has written: lists of them are read again
/// when it changes.
static WRITTEN: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// One more: in a thread, too.
pub(crate) fn has_written() {
    WRITTEN.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
}

pub fn written() -> u32 {
    WRITTEN.load(std::sync::atomic::Ordering::Relaxed)
}

/// Those that write a savegame of a match that is gone already.
static WRITING: std::sync::Mutex<Vec<std::thread::JoinHandle<()>>> = std::sync::Mutex::new(Vec::new());

/// Does `write` in a thread: nobody waits for it but the end of the program ([`finish`]).
pub fn in_background(write: impl FnOnce() + Send + 'static) {
    let write = std::sync::Arc::new(std::sync::Mutex::new(Some(write)));
    let once = |w: &std::sync::Mutex<Option<_>>| w.lock().unwrap_or_else(|e| e.into_inner()).take();
    let there = write.clone();
    let work = move || {
        if let Some(write) = there.lock().unwrap_or_else(|e| e.into_inner()).take() {
            write();
        }
    };
    let mut all = WRITING.lock().unwrap_or_else(|e| e.into_inner());
    all.retain(|w| !w.is_finished());
    match std::thread::Builder::new().name("savegame".into()).spawn(work) {
        Ok(w) => all.push(w),
        // (then here)
        Err(_) => once(&write).into_iter().for_each(|write| write()),
    }
}

/// Waits until everything is written.
pub fn finish() {
    let all = std::mem::take(&mut *WRITING.lock().unwrap_or_else(|e| e.into_inner()));
    all.into_iter().for_each(|w| _ = w.join());
}

/// Why the last autosave failed, and when.
static TROUBLE: std::sync::Mutex<Option<(std::time::Instant, String)>> = std::sync::Mutex::new(None);

/// Up to which second a match has been saved by itself (0: never). The thread that writes the
/// savegame says so when it is done.
#[derive(Clone, Debug, Default)]
pub struct ByItself(Arc<std::sync::atomic::AtomicU64>);

impl ByItself {
    pub fn done(&self, second: u64) {
        self.0.fetch_max(second, std::sync::atomic::Ordering::Relaxed);
    }

    pub fn at(&self) -> u64 {
        self.0.load(std::sync::atomic::Ordering::Relaxed)
    }

    /// The match goes another way from this second on. (What is still being written is of the old one.)
    pub fn back_to(&mut self, second: u64) {
        *self = Self(Arc::new(self.at().min(second).into()));
    }
}

/// An autosave was written, or why not: whoever plays has to know that nothing is kept.
pub fn autosaved(path: &Path, done: &Result<()>) {
    let mut trouble = TROUBLE.lock().unwrap_or_else(|e| e.into_inner());
    *trouble = match done {
        Ok(()) => {
            log::info!("autosaved {}", path.display());
            None
        }
        Err(e) => {
            log::warn!("autosave failed: {e:#}");
            Some((std::time::Instant::now(), tr!("game-save-failed", error = format!("{e:#}").as_str())))
        }
    };
}

/// What there is to say about the match that has just been loaded, and since when it is shown.
static NOTICE: std::sync::Mutex<Option<(Option<std::time::Instant>, String)>> = std::sync::Mutex::new(None);

/// A match was loaded: this is said about it for a while, and nothing any more about the one before.
pub(crate) fn say(notice: Option<String>) {
    *NOTICE.lock().unwrap_or_else(|e| e.into_inner()) = notice.map(|n| (None, n));
}

/// What to say about it for a while, or about the match that was loaded.
pub fn trouble() -> Option<String> {
    let recent = |t: &std::time::Instant, seconds: u64| t.elapsed().as_secs() < seconds;
    let t = TROUBLE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(t) = t.as_ref().filter(|t| recent(&t.0, 12)) {
        return Some(t.1.clone());
    }
    let mut n = NOTICE.lock().unwrap_or_else(|e| e.into_inner());
    // (its time begins when somebody can see it: what comes before the first picture may take long)
    n.take_if(|n| !recent(n.0.get_or_insert_with(std::time::Instant::now), 6));
    n.as_ref().map(|n| n.1.clone())
}

/// At the end of a savegame: this, and the checksum of all before it. Saves without it are
/// older; earlier versions do not look here.
const SEAL: &[u8; 4] = b"SUM1";

pub(crate) fn sum(d: &[u8]) -> u64 {
    // FNV-1a, eight bytes at a time
    let mut words = d.chunks_exact(8);
    let step = |h: u64, v: u64| (h ^ v).wrapping_mul(0x0100_0000_01b3).rotate_left(29);
    let h = words.by_ref().fold(0xcbf2_9ce4_8422_2325, |h, w| step(h, u64::from_le_bytes(w.try_into().unwrap())));
    words.remainder().iter().fold(h ^ d.len() as u64, |h, b| step(h, u64::from(*b)))
}

fn seal(out: &mut Vec<u8>) {
    let sum = sum(out);
    out.extend_from_slice(SEAL);
    out.extend_from_slice(&sum.to_le_bytes());
}

/// The savegame without its seal, if that is right.
fn unseal(d: &[u8]) -> Result<&[u8]> {
    let Some((all, last)) = d.split_last_chunk::<12>() else { return Ok(d) };
    if &last[..4] != SEAL {
        return Ok(d);
    }
    anyhow::ensure!(last[4..] == sum(all).to_le_bytes(), "savegame is damaged");
    Ok(all)
}

/// A match of any game. `crew`: what its computer players remember
/// ([`Crew::to_bytes`]).
pub fn save(path: &Path, m: &Match, crew: &[u8], texture_set: u32) -> Result<()> {
    save_with(path, m, crew, texture_set, &Desk::default())
}

pub fn save_with(path: &Path, m: &Match, crew: &[u8], texture_set: u32, desk: &Desk) -> Result<()> {
    wusel_files::replace(path, &bytes_of(m, crew, texture_set, desk)?)?;
    has_written();
    crate::report::crashed::saved(path.to_path_buf());
    Ok(())
}

fn bytes_of(m: &Match, crew: &[u8], texture_set: u32, desk: &Desk) -> Result<Vec<u8>> {
    match m.only_s4() {
        Some(_) => save_s4(m, crew, texture_set, desk),
        None => save_match(m, crew, texture_set, desk),
    }
}

/// The savegame of any game. Those of Settlers IV need its rules. The file of a match and a recording go
/// on, too, from their last whole state ([`matches::load`], [`crate::replay::onward`]).
pub fn load(path: &Path, book: impl Into<Rulebook>) -> Result<Loaded> {
    if matches::is_one(path) {
        return matches::load(path).map(|l| l.0).with_context(|| path.display().to_string());
    }
    if kind_of(path).is_none() && crate::replay::is_one(path) {
        return crate::replay::onward::load(path).with_context(|| path.display().to_string());
    }
    let d = std::fs::read(path).with_context(|| format!("reading {}", path.display()))?;
    load_bytes(&d, path, &book.into())
}

/// `path`: whose bytes these are, for messages.
fn load_bytes(d: &[u8], path: &Path, book: &Rulebook) -> Result<Loaded> {
    match d.starts_with(MATCH_MAGIC) {
        true => load_match(d, book),
        false => load_s4(d, path, book.s4.clone().context("the files of Settlers IV are missing")?),
    }
}

/// Save slot path for a match. What has that name and is of another game stays: this one says its own game
/// then, as "quicksave (III)".
pub fn path_of(name: &str, m: &Match) -> std::path::PathBuf {
    path_beside(path_for(name), m.games().first().copied())
}

/// The same for a match with others, with its seats.
pub fn network_path_of(name: &str, m: &Match) -> std::path::PathBuf {
    let file = path_for(name);
    path_beside(network_dir().join(file.file_name().unwrap_or_default()), m.games().first().copied())
}

fn path_beside(path: std::path::PathBuf, game: Option<GameId>) -> std::path::PathBuf {
    // (one that says nothing about itself is an old one of Settlers IV)
    let there = path.exists().then(|| head_at(&path).and_then(|h| h.game).unwrap_or(GameId::S4));
    match (there, game) {
        (Some(there), Some(game)) if there != game => {
            let name = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
            path.with_file_name(format!("{}.{EXT}", with_game(&name, game)))
        }
        _ => path,
    }
}

/// The newest savegame of a name, whatever game it is of.
pub fn latest(name: &str) -> std::path::PathBuf {
    rename_earlier(&crate::paths::saves_dir());
    latest_of(path_for(name))
}

fn latest_of(own: std::path::PathBuf) -> std::path::PathBuf {
    let name = own.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    let others = GameId::ALL.map(|g| own.with_file_name(format!("{}.{EXT}", with_game(&name, g))));
    let written = |p: &std::path::PathBuf| std::fs::metadata(p).and_then(|m| m.modified()).ok();
    // (without any it is the plain one, which is then missed under the name people know)
    others.into_iter().chain([own]).max_by_key(written).unwrap_or_default()
}

/// How many play in a match.
fn playing(m: &Match) -> u8 {
    (1..=m.players()).filter(|p| m.plays(*p)).count() as u8
}

/// What lists show of a match, but for the words of its map.
pub(crate) fn head_for(m: &Match, texture_set: u32, desk: &Desk) -> Head {
    let games = m.games();
    Head {
        game: games.first().copied(),
        map: desk.map.clone(),
        words: String::new(),
        seconds: m.seconds() as u32,
        with: games.get(1..).unwrap_or_default().to_vec(),
        map_of: m.map_of(),
        texture_set,
        people: desk.people.clone(),
        mission: desk.mission.clone(),
        cheated: m.cheats().used(),
        again: desk.again,
        players: playing(m),
        rules: rules_of(m),
    }
}

/// (Settlers IV keeps its own format.)
fn save_match(m: &Match, crew: &[u8], texture_set: u32, desk: &Desk) -> Result<Vec<u8>> {
    let mut out = MATCH_MAGIC.to_vec();
    let version = env!("CARGO_PKG_VERSION").as_bytes();
    out.push(version.len() as u8);
    out.extend_from_slice(version);
    let head = serde_json::to_vec(&Head { words: desk.words.clone(), ..head_for(m, texture_set, desk) })?;
    out.extend_from_slice(&(head.len() as u32).to_le_bytes());
    out.extend_from_slice(&head);
    out.extend_from_slice(&wusel_net::msg::compress(&bincode::serialize(&(m.to_bytes(), crew, &desk.memory, &desk.curves))?));
    seal(&mut out);
    Ok(out)
}

/// Whether a file is a savegame of a match of Settlers II or III.
pub fn is_match(path: &Path) -> bool {
    kind_of(path) == Some(Kind::Other)
}

/// Whether a file is one of a match with others.
pub fn is_network(path: &Path) -> bool {
    kind_of(path) == Some(Kind::Network)
}

/// The beginning of a match's savegame, the version that wrote it, and where
/// the rest starts.
fn head_of(d: &[u8]) -> Option<(Head, String, usize)> {
    let rest = d.strip_prefix(MATCH_MAGIC)?;
    let (&n, rest) = rest.split_first()?;
    let (version, rest) = rest.split_at_checked(n as usize)?;
    let (n, rest) = rest.split_first_chunk::<4>()?;
    let (head, body) = rest.split_at_checked(u32::from_le_bytes(*n) as usize)?;
    Some((serde_json::from_slice(head).ok()?, String::from_utf8_lossy(version).into_owned(), d.len() - body.len()))
}

/// Longer than any [`Head`].
const HEAD: u64 = 8 << 10;

/// A savegame of a match of Settlers IV.
#[derive(Clone, Debug)]
pub struct SaveEntry {
    pub path: std::path::PathBuf,
    pub name: String,
    pub date: String,
    pub modified: std::time::SystemTime,
}

/// Those in the player's folder, the newest first.
pub fn list_s4() -> Vec<SaveEntry> {
    list_s4_in(&own_folder())
}

/// The player's folder, with savegames as they are called today.
fn own_folder() -> std::path::PathBuf {
    let folder = crate::paths::saves_dir();
    rename_earlier(&folder);
    folder
}

pub fn list_s4_in(folder: &Path) -> Vec<SaveEntry> {
    let files = std::fs::read_dir(folder).into_iter().flatten().flatten().map(|e| e.path());
    let entry = |path: std::path::PathBuf| {
        let modified = std::fs::metadata(&path).and_then(|m| m.modified()).unwrap_or(std::time::UNIX_EPOCH);
        SaveEntry { name: display_name(&path), date: format_time(modified), path, modified }
    };
    // (one that cannot be read is among them, so that somebody sees it)
    let is_ours = |p: &std::path::PathBuf| is_named(p) && p.is_file() && matches!(kind_of(p), Some(Kind::S4) | None);
    let mut all: Vec<SaveEntry> = files.filter(is_ours).map(entry).collect();
    all.sort_by_key(|s| std::cmp::Reverse(s.modified));
    all
}

/// "YYYY-MM-DD HH:MM", as the clock of the player shows it.
fn format_time(t: std::time::SystemTime) -> String {
    crate::dates::moment(t.duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()) as i64)
}

/// The savegames of Settlers II and III matches: file, what it says about
/// itself, date. The newest first.
pub fn list_matches() -> Vec<(std::path::PathBuf, Head, String)> {
    list_matches_in(&own_folder())
}

pub fn list_matches_in(folder: &Path) -> Vec<(std::path::PathBuf, Head, String)> {
    let files = std::fs::read_dir(folder).into_iter().flatten().flatten().map(|e| e.path());
    let mut found: Vec<_> = files
        .filter(|p| is_named(p))
        .filter_map(|p| {
            let mut first = Vec::new();
            std::fs::File::open(&p).ok()?.take(HEAD).read_to_end(&mut first).ok()?;
            let when = std::fs::metadata(&p).and_then(|m| m.modified()).unwrap_or(std::time::UNIX_EPOCH);
            Some((when, p, head_of(&first)?.0))
        })
        .collect();
    found.sort_by(|a, b| b.0.cmp(&a.0));
    found.into_iter().map(|(when, p, head)| (p, head, format_time(when))).collect()
}

fn load_match(d: &[u8], book: &Rulebook) -> Result<Loaded> {
    let d = unseal(d)?;
    let (head, version, at) = head_of(d).context("savegame is cut short (an incomplete copy?)")?;
    let state = wusel_net::msg::decompress(&d[at..]).context("savegame is damaged")?;
    let mut state = &state[..];
    let (body, crew, memory): (Vec<u8>, Vec<u8>, Vec<(u8, String)>) =
        bincode::deserialize_from(&mut state).context("savegame is damaged")?;
    // (up to 0.5.2534 it ended here)
    let curves = bincode::deserialize_from(&mut state).unwrap_or_default();
    let mut game = Match::from_bytes(&body, book)
        .map_err(|e| anyhow::anyhow!("{e} (written by version {version})"))?;
    right_table(&mut game, head.mission.is_some())?;
    let desk = Desk { map: head.map, words: head.words, people: head.people, memory, mission: head.mission, again: head.again, curves };
    Ok(Loaded { game, crew: Crew::from_bytes(&crew), texture_set: head.texture_set, desk, notice: None, file: None })
}

/// What a savegame of any kind says about itself, without reading the rest.
pub fn head_at(path: &Path) -> Option<Head> {
    if let Some(about) = matches::glance(path) {
        return Some(about.note.head);
    }
    let mut f = std::fs::File::open(path).ok()?;
    let from = inner(&mut f).unwrap_or(0);
    let mut first = Vec::new();
    f.seek(SeekFrom::Start(from)).ok()?;
    (&mut f).take(HEAD).read_to_end(&mut first).ok()?;
    head_of(&first).map(|h| h.0).or_else(|| head_of_s4(&mut f, from))
}

/// Where in the file of a network game the savegame itself begins: after those who play in it.
/// `None`: it is none.
fn inner(f: &mut std::fs::File) -> Option<u64> {
    let mut first = [0; NET_MAGIC.len() + 4];
    f.read_exact(&mut first).ok()?;
    let n = first.strip_prefix(NET_MAGIC)?.first_chunk()?;
    Some(first.len() as u64 + u64::from(u32::from_le_bytes(*n)))
}

/// So many seconds of a match are lost without a question.
pub const SHORT: u64 = 60;

/// Before a key puts a savegame in place of a match: the question, what is loaded and lost, and
/// which keys answer. `None`: nothing worth asking for is lost. (Whoever has pressed it by mistake is
/// asked as well where the match has its own file.)
pub(crate) fn question(path: &Path, m: &Match, saved: crate::home::saving::Saved) -> Option<[String; 3]> {
    let lost = m.seconds().saturating_sub(saved.by_hand);
    let written = std::fs::metadata(path).and_then(|m| m.modified()).ok()?;
    if lost <= SHORT {
        return None;
    }
    let date = crate::dates::moment(written.duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64));
    let name = head_at(path).map(|h| h.map).filter(|n| !n.is_empty()).unwrap_or_else(|| display_name(path));
    let about = match saved.written {
        true => tr!("game-load-about-kept", name = name.as_str(), date = date.as_str()),
        false => tr!("game-load-about", name = name.as_str(), date = date.as_str(), minutes = lost.div_ceil(60) as i64),
    };
    Some([tr!("game-load-ask"), about, tr!("game-load-keys")])
}

/// Another name for a savegame; it stays in its folder.
pub fn rename(path: &Path, name: &str) -> Result<()> {
    let mut new = path.with_file_name(path_for(name).file_name().unwrap_or_default());
    if let Some(e) = path.extension() {
        new.set_extension(e);
    }
    if new == path {
        return Ok(());
    }
    anyhow::ensure!(!new.exists(), tr!("save-exists", name = display_name(&new).as_str()));
    std::fs::rename(path, &new).with_context(|| path.display().to_string())
}

/// Name shown in the save lists: the file name without extension.
pub fn display_name(path: &Path) -> String {
    if let Some(name) = matches::name_of(path).filter(|_| ending(path).eq_ignore_ascii_case(matches::EXTENSION)) {
        return name;
    }
    if is_unsaved(path) {
        return tr!("save-unsaved");
    }
    path.file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn save_s4(m: &Match, crew: &[u8], texture_set: u32, desk: &Desk) -> Result<Vec<u8>> {
    let game = m.only_s4().context("not a match of Settlers IV")?;
    let body = wusel_net::lockstep::game_bytes(game);
    let mut out = Vec::with_capacity(body.len() + 24);
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&game.rules().hash.to_le_bytes());
    out.extend_from_slice(&texture_set.to_le_bytes());
    out.extend_from_slice(&wusel_game::SAVE_FORMAT.to_le_bytes());
    let version = env!("CARGO_PKG_VERSION").as_bytes();
    out.push(version.len() as u8);
    out.extend_from_slice(version);
    // since format 5: colours, computer players and changed numbers; since 0.5 also what lists
    // show, at the end, where earlier versions do not look
    let seconds = m.seconds() as u32;
    let (map, words, mission) = (desk.map.clone(), desk.words.clone(), desk.mission.clone());
    let (cheated, players) = (m.cheats().used(), playing(m));
    let head = Head { game: Some(GameId::S4), map, words, seconds, texture_set, mission, again: desk.again, cheated, players, rules: rules_of(m), ..Head::default() };
    let players = bincode::serialize(&(m.extras(), crew, serde_json::to_vec(&head)?, &desk.curves))?;
    out.extend_from_slice(&(players.len() as u32).to_le_bytes());
    out.extend_from_slice(&players);
    out.extend_from_slice(&body);
    seal(&mut out);
    Ok(out)
}

/// The same of a savegame of Settlers IV that begins there. `None`: it is of an earlier version.
fn head_of_s4(f: &mut std::fs::File, from: u64) -> Option<Head> {
    f.seek(SeekFrom::Start(from)).ok()?;
    let mut first = [0; 25];
    f.read_exact(&mut first).ok()?;
    if first[..8] != *MAGIC || u32::from_le_bytes(*first[20..].first_chunk()?) < 5 {
        return None;
    }
    f.seek(SeekFrom::Current(first[24].into())).ok()?;
    let mut all = [0; 4];
    f.read_exact(&mut all).ok()?;
    let mut left = u64::from(u32::from_le_bytes(all));
    // the additions to the match, the memory of its computer players, and this
    for is_head in [false, false, true] {
        let mut n = [0; 8];
        left = left.checked_sub(8)?;
        f.read_exact(&mut n).ok()?;
        let n = u64::from_le_bytes(n);
        left = left.checked_sub(n)?;
        if is_head {
            let mut head = Vec::new();
            f.by_ref().take(n.min(HEAD)).read_to_end(&mut head).ok()?;
            return serde_json::from_slice(&head).ok();
        }
        f.seek(SeekFrom::Current(i64::try_from(n).ok()?)).ok()?;
    }
    None
}

/// The additions to the match, the memory of its computer players, what the lists show, and the
/// curves of the statistics (since 0.5.2535).
fn players_of(mut block: &[u8]) -> bincode::Result<(Vec<u8>, Vec<u8>, Head, Vec<u8>)> {
    let (extras, crew) = bincode::deserialize_from(&mut block)?;
    let head = bincode::deserialize_from::<_, Vec<u8>>(&mut block).ok();
    let curves = bincode::deserialize_from(&mut block).unwrap_or_default();
    Ok((extras, crew, head.and_then(|h| serde_json::from_slice(&h).ok()).unwrap_or_default(), curves))
}

fn load_s4(d: &[u8], path: &Path, rules: Arc<Rules>) -> Result<Loaded> {
    if d.len() < 20 || (&d[..8] != MAGIC && &d[..8] != MAGIC_V1) {
        bail!("not a savegame: {}", path.display());
    }
    let d = unseal(d)?;
    let hash = u64::from_le_bytes(d[8..16].try_into().unwrap());
    let texture_set = u32::from_le_bytes(d[16..20].try_into().unwrap());
    let (format, mut body) = if &d[..8] == MAGIC {
        let format = d.get(20..24).map(|b| u32::from_le_bytes(b.try_into().unwrap()));
        let n = d.get(24).map_or(0, |&n| n as usize);
        let (Some(format), Some(version)) = (format, d.get(25..25 + n)) else {
            bail!("savegame is cut short (an incomplete copy?)");
        };
        if format > wusel_game::SAVE_FORMAT {
            bail!(
                "this savegame was made with a newer version ({}); this is {}: update the game to load it",
                String::from_utf8_lossy(version),
                env!("CARGO_PKG_VERSION")
            );
        }
        (format, &d[25 + n..])
    } else {
        // written up to 0.2.22: any of the old layouts
        (0, &d[20..])
    };
    let mut players = None;
    if format >= 5 {
        let cut = || body.split_first_chunk::<4>().and_then(|(n, r)| r.split_at_checked(u32::from_le_bytes(*n) as usize));
        let (block, rest) = cut().context("savegame is cut short (an incomplete copy?)")?;
        players = Some(players_of(block).context("savegame is damaged")?);
        body = rest;
    }
    // the rules may be those of a running match; this one has its own changes
    let rules = wusel_match::changed_rules(&rules, &Default::default());
    let mut game = match wusel_net::lockstep::game_from_save(body, format, rules) {
        Ok((game, None)) => game,
        Ok((game, Some(from))) => {
            log::info!("savegame converted from the layout of {}", from.versions);
            game
        }
        Err(e) => {
            log::warn!("savegame {}: {e}", path.display());
            bail!("this savegame cannot be read (damaged, or made with a version this one does not know)");
        }
    };
    // FIRST_TICK_OF_NEW_OR_LOADED_GAME on the next tick.
    game.script_loaded_from_save();
    let mut game = Match::from(game);
    let (mut crew, mut desk) = (Crew::default(), Desk::default());
    if let Some((extras, remembered, head, curves)) = players {
        game.set_extras(&extras).map_err(anyhow::Error::msg)?;
        crew = Crew::from_bytes(&remembered);
        (desk.map, desk.words, desk.mission, desk.again, desk.curves) = (head.map, head.words, head.mission, head.again, curves);
    }
    // (only now it has the numbers that were changed for this match)
    right_table(&mut game, desk.mission.is_some())?;
    if game.s4().is_some_and(|g| g.rules().hash != hash) {
        log::warn!("savegame was made with different game data (rules hash differs)");
    }
    Ok(Loaded { game, crew, texture_set, desk, notice: None, file: None })
}

const NET_MAGIC: &[u8; 8] = b"S4MPSV01";

/// Network game save: the roster (who sits where, by account) followed by
/// a normal savegame, so any of its players can host it again.
pub fn save_network(
    path: &Path,
    m: &Match,
    crew: &[u8],
    texture_set: u32,
    roster: &wusel_net::msg::Roster,
) -> Result<()> {
    save_network_with(path, m, crew, texture_set, &Desk::default(), roster)
}

pub fn save_network_with(
    path: &Path,
    m: &Match,
    crew: &[u8],
    texture_set: u32,
    desk: &Desk,
    roster: &wusel_net::msg::Roster,
) -> Result<()> {
    let inner = bytes_of(m, crew, texture_set, desk)?;
    let r = bincode::serialize(roster)?;
    let mut out = Vec::with_capacity(inner.len() + r.len() + 12);
    out.extend_from_slice(NET_MAGIC);
    out.extend_from_slice(&(r.len() as u32).to_le_bytes());
    out.extend_from_slice(&r);
    out.extend_from_slice(&inner);
    wusel_files::replace(path, &out)?;
    has_written();
    Ok(())
}

/// What a match is saved as by whoever does not know which kind it is: with its seats if others take part, and closed
/// as long as it is a secret ([`matches::Closed`]).
pub fn save_whole(path: &Path, whole: &matches::Whole) -> Result<()> {
    if whole.kept.secret.as_ref().is_some_and(|s| !s.open) {
        wusel_files::replace(path, &matches::closed_save(whole)?)?;
        has_written();
        return Ok(());
    }
    let matches::Whole { kept, texture_set, desk, roster } = whole;
    let crew = kept.crew()?;
    match roster {
        Some(roster) => save_network_with(path, &kept.game, &crew, *texture_set, desk, roster),
        None => save_with(path, &kept.game, &crew, *texture_set, desk),
    }
}

pub fn load_network(path: &Path, book: impl Into<Rulebook>) -> Result<(Loaded, wusel_net::msg::Roster)> {
    load_network_with(path, book, None)
}

/// `key`: what the teams of a secret match have put together to open it. Without it the error is [`matches::Closed`].
pub fn load_network_with(path: &Path, book: impl Into<Rulebook>, key: Option<&wusel_net::keys::Key>) -> Result<(Loaded, wusel_net::msg::Roster)> {
    if matches::is_one(path) {
        let (loaded, roster) = matches::load_with(path, key).with_context(|| path.display().to_string())?;
        return Ok((loaded, roster.context("nobody else took part in this match")?));
    }
    let d = std::fs::read(path).with_context(|| format!("reading {}", path.display()))?;
    let (roster, save) = with_roster(&d, path)?;
    Ok((load_bytes(save, path, &book.into())?, roster))
}

/// As whom the service of that match knew its host.
pub fn network_host(path: &Path) -> Result<Option<String>> {
    if let Some(about) = matches::glance(path) {
        return Ok(about.note.host);
    }
    let d = std::fs::read(path).with_context(|| format!("reading {}", path.display()))?;
    Ok(with_roster(&d, path)?.0.host_identity)
}

/// Who played, and the savegame itself.
fn with_roster<'a>(d: &'a [u8], path: &Path) -> Result<(wusel_net::msg::Roster, &'a [u8])> {
    let Some(rest) = d.strip_prefix(NET_MAGIC) else {
        bail!("not a network savegame: {}", path.display());
    };
    let parts = rest.split_first_chunk::<4>().and_then(|(n, r)| r.split_at_checked(u32::from_le_bytes(*n) as usize));
    let (raw, save) = parts.context("savegame is cut short (an incomplete copy?)")?;
    Ok((roster_of(raw)?, save))
}

/// Who played, as any release wrote it down.
pub(crate) fn roster_of(raw: &[u8]) -> Result<wusel_net::msg::Roster> {
    // 0.2.41 and older saved the roster without members/archon
    Ok(match bincode::deserialize(raw) {
        Ok(r) => r,
        Err(_) => bincode::deserialize::<wusel_net::msg::RosterV1>(raw).context("savegame is damaged")?.into(),
    })
}

/// Folder of network game saves.
pub fn network_dir() -> std::path::PathBuf {
    crate::paths::saves_dir().join("network")
}

#[cfg(test)]
mod tests {
    use super::*;
    use wusel_game::game::Game;
    use wusel_match::ai::Computer;

    #[test]
    fn suggested_names() {
        let now = jiff::civil::date(2026, 12, 23).at(9, 5, 0, 0).to_zoned_datetime(jiff::tz::TimeZone::UTC).unwrap();
        let none = |_: &str| false;
        let name = suggest_at("The Bay", &now, none);
        assert!(name.starts_with("The Bay - ") && name.contains("23") && name.ends_with("09.05"), "{name}");
        // a second one in the same minute
        let next = suggest_at("The Bay", &now, |n| n == name);
        assert_eq!(next, format!("{name} (2)"));
        for title in ["", "a/b: c?", "A map with a name that is really much too long for a window", "Über den Fluß ..."] {
            let name = suggest_at(title, &now, none);
            assert!(name.chars().count() <= NAME_LENGTH && name.ends_with("09.05"), "{name}");
            assert_eq!(display_name(&path_for(&name)), name);
        }
    }

    /// Saves of another layout say which version made them, not "corrupt".
    #[test]
    fn other_versions_are_named() {
        let Some(d) = wusel_formats::install::find() else {
            return;
        };
        let rules = Arc::new(Rules::load(&d, false).unwrap());
        let map = wusel_formats::map::MapFile::open(&d.join("Map/Campaign/roman01.map")).unwrap();
        let g = Game::from_map(&map, rules.clone()).unwrap();
        let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../out/test-saves");
        let path = dir.join("versions.s4save");
        save(&path, &g.clone().into(), &[], 2).unwrap();
        // (made by hand below: without the seal, as older versions wrote them)
        let cur = unseal(&std::fs::read(&path).unwrap()).unwrap().to_vec();
        let err = |b: &[u8]| {
            std::fs::write(&path, b).unwrap();
            format!("{:#}", load(&path, rules.clone()).err().expect("must not load"))
        };
        // a newer layout
        let mut newer = cur.clone();
        newer[20..24].copy_from_slice(&(wusel_game::SAVE_FORMAT + 1).to_le_bytes());
        newer.splice(24..25 + cur[24] as usize, [5u8].into_iter().chain(*b"9.9.9"));
        assert!(err(&newer).contains("newer version (9.9.9)"), "{}", err(&newer));
        // an unversioned (0.2.22 or older) file whose body does not fit
        let mut old = MAGIC_V1.to_vec();
        old.extend_from_slice(&cur[8..20]);
        old.extend_from_slice(&wusel_net::lockstep::game_bytes(&g)[..100]);
        assert!(err(&old).contains("cannot be read"), "{}", err(&old));
        // an unversioned file of the current layout still loads
        let mut v1 = MAGIC_V1.to_vec();
        v1.extend_from_slice(&cur[8..20]);
        let body = &cur[25 + cur[24] as usize..];
        let players = u32::from_le_bytes(body[..4].try_into().unwrap()) as usize;
        v1.extend_from_slice(&body[4 + players..]);
        std::fs::write(&path, &v1).unwrap();
        assert!(load(&path, rules).is_ok());
    }

    /// The changed numbers of a match are in its savegame, whatever the rules
    /// it is loaded with had changed.
    #[test]
    fn changed_numbers_are_saved() {
        let Some(d) = wusel_formats::install::find() else {
            return;
        };
        let rules = Arc::new(Rules::load(&d, false).unwrap());
        let map = wusel_formats::map::MapFile::open(&d.join("Map/Campaign/roman01.map")).unwrap();
        let some = |boards| wusel_match::Changes([("woodcutter.cost.boards".to_owned(), boards)].into());
        let changed = wusel_match::changed_rules(&rules, &some(9));
        let other = wusel_match::changed_rules(&rules, &some(3));
        let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../out/test-saves");
        let path = dir.join("numbers.s4save");
        for (begun, boards) in [(&changed, 9), (&rules, 2)] {
            let g = Match::from(Game::from_map(&map, begun.clone()).unwrap());
            save(&path, &g, &[], 2).unwrap();
            for with in [&rules, &other] {
                let mut h = load(&path, with.clone()).unwrap().game;
                let r = h.s4().unwrap().rules();
                assert_eq!((r.hash, r.data.buildings[0][&1].boards), (begun.hash, boards));
                assert_eq!(h.changes(wusel_match::GameId::S4), g.changes(wusel_match::GameId::S4));
                h.step(&[]);
            }
        }
    }

    /// One table of soldiers for all matches, also after they were loaded, whatever the rules they are read with; only the
    /// missions that are played like Classic have their own. What earlier versions have saved with the other table loads,
    /// has the right one from then on, and goes on: missions in Wusel, and free matches that were loaded once before.
    #[test]
    fn one_table_of_soldiers() {
        let Some(d) = wusel_formats::install::find() else {
            return;
        };
        let tables = [false, true].map(|network| Arc::new(Rules::load(&d, network).unwrap()));
        let map = wusel_formats::map::MapFile::open(&d.join("Map/Campaign/roman01.map")).unwrap();
        let of = |m: &Match| {
            let r = m.s4().unwrap().rules();
            (r.multiplayer, r.hash, r.data.settlers[4][&32].health)
        };
        let path = std::env::temp_dir().join(format!("wusel-{}-table.wuselsave", std::process::id()));
        let ubo = wusel_match::Changes([("balance".to_owned(), 124)].into());
        let some = wusel_match::Changes([("woodcutter.cost.boards".to_owned(), 9)].into());
        for changes in [Default::default(), some, ubo] {
            for (base, mission) in [(0, false), (1, false), (2, false), (0, true), (1, true), (2, true)] {
                let right = usize::from(!mission || base == 2);
                let begun = |table: usize| {
                    let mut g = Game::from_map(&map, wusel_match::changed_rules(&tables[table], &changes)).unwrap();
                    g.script.setup.campaign = mission;
                    g.tweaks = wusel_match::options::s4(&wusel_options::Preset::builtin(base).rules(&[wusel_options::Game::S4]));
                    g.tweaks.agreed = Default::default();
                    (0..20).for_each(|_| g.step(&[]));
                    Match::from(g)
                };
                let wanted = of(&begun(right));
                for (table, with) in [(0, 0), (0, 1), (1, 0), (1, 1)] {
                    save(&path, &begun(table), &[], 2).unwrap();
                    let mut m = load(&path, tables[with].clone()).unwrap().game;
                    assert_eq!(of(&m), wanted, "preset {base}, mission {mission}, saved with table {table}, read with {with}");
                    (0..20).for_each(|_| m.step(&[]));
                    assert_eq!(m.tick(), 40);
                }
            }
        }
        _ = std::fs::remove_file(&path);
    }

    /// States written by older releases (`<version>[-f<format>]-<map>.bin` in
    /// `WUSEL_SAVE_FIXTURES`, default `.state/save-fixtures`: uncompressed
    /// bincode made by that release's own code), and the rules.
    pub(super) fn states_of_releases() -> Option<(Arc<Rules>, Vec<std::path::PathBuf>)> {
        let d = wusel_formats::install::find()?;
        let dir = std::env::var_os("WUSEL_SAVE_FIXTURES").map(std::path::PathBuf::from).unwrap_or_else(|| {
            std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../.state/save-fixtures")
        });
        let mut files: Vec<_> = std::fs::read_dir(&dir).ok()?.flatten().map(|e| e.path()).collect();
        files.sort();
        Some((Arc::new(Rules::load(&d, false).unwrap()), files))
    }

    /// The files 0.5.0 wrote do not say what map they are of. They load as before, and the
    /// lists show them without it.
    #[test]
    fn savegames_that_do_not_name_their_map_load() {
        let Some((rules, files)) = states_of_releases() else { return };
        let of_it = |f: &&std::path::PathBuf| f.file_name().is_some_and(|n| n.to_string_lossy().starts_with("0.5.0-f7-"));
        let path = std::env::temp_dir().join(format!("wusel-{}-unnamed.s4save", std::process::id()));
        for f in files.iter().filter(of_it) {
            let body = wusel_net::msg::compress(&std::fs::read(f).unwrap());
            let mut state = wusel_net::lockstep::game_from_save(&body, 7, rules.clone()).unwrap().0;
            state.script_loaded_from_save();
            let mut g = Match::from(state);
            // (every map has a first player; the state in the file does not know of the computer)
            let guest = Some(Computer::new("somebody's", 3));
            let mut seated = g.clone();
            seated.set_computer(1, guest.clone());
            assert_eq!(seated.computer(1), guest, "{}", f.display());
            let extras = seated.extras();
            g.set_extras(&extras).unwrap();
            let mut file = MAGIC.to_vec();
            file.extend_from_slice(&rules.hash.to_le_bytes());
            file.extend_from_slice(&2u32.to_le_bytes());
            file.extend_from_slice(&7u32.to_le_bytes());
            file.extend_from_slice(b"\x050.5.0");
            let players = bincode::serialize(&(extras, Crew::default().to_bytes())).unwrap();
            file.extend_from_slice(&(players.len() as u32).to_le_bytes());
            file.extend_from_slice(&players);
            file.extend_from_slice(&body);
            seal(&mut file);
            std::fs::write(&path, &file).unwrap();
            assert_eq!(head_at(&path), None, "{}", f.display());
            let mut h = load(&path, rules.clone()).unwrap_or_else(|e| panic!("{}: {e:#}", f.display()));
            assert_eq!((h.texture_set, h.game.computer(1), &h.desk), (2, guest, &Desk::default()), "{}", f.display());
            for _ in 0..100 {
                g.step(&[]);
                h.game.step(&[]);
            }
            assert_eq!(h.game.state_hash(), g.state_hash(), "{}", f.display());
            eprintln!("{}: ok", f.display());
        }
        _ = std::fs::remove_file(&path);
    }

    /// They load and run on: all of them, four at a time.
    #[test]
    fn old_releases_load() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        let Some((rules, files)) = states_of_releases() else { return };
        let out = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../out/test-saves");
        std::fs::create_dir_all(&out).unwrap();
        let (next, done) = (AtomicUsize::new(0), AtomicUsize::new(0));
        let work = |worker: usize| {
            let path = out.join(format!("old-release-{worker}.s4save"));
            while let Some(f) = files.get(next.fetch_add(1, Ordering::Relaxed)) {
                let raw = std::fs::read(f).unwrap();
                let mut file = MAGIC_V1.to_vec();
                file.extend_from_slice(&rules.hash.to_le_bytes());
                file.extend_from_slice(&2u32.to_le_bytes());
                file.extend_from_slice(&wusel_net::msg::compress(&raw));
                std::fs::write(&path, &file).unwrap();
                let mut g = load(&path, rules.clone()).unwrap_or_else(|e| panic!("{}: {e:#}", f.display())).game;
                for _ in 0..500 {
                    g.step(&[]);
                }
                // and it saves and loads again in the current format
                save(&path, &g, &[], 2).unwrap();
                let h = load(&path, rules.clone()).unwrap().game;
                assert_eq!(g.state_hash(), h.state_hash(), "{}", f.display());
                eprintln!("{}: ok", f.display());
                done.fetch_add(1, Ordering::Relaxed);
            }
            _ = std::fs::remove_file(&path);
        };
        std::thread::scope(|s| (0..4).for_each(|worker| _ = s.spawn({ let work = &work; move || work(worker) })));
        assert_eq!(done.into_inner(), files.len());
    }

    #[test]
    fn save_load_roundtrip() {
        let Some(d) = wusel_formats::install::find() else {
            return;
        };
        let rules = Arc::new(Rules::load(&d, false).unwrap());
        let map = wusel_formats::map::MapFile::open(&d.join("Map/Campaign/roman01.map")).unwrap();
        let mut g = Match::from(Game::from_map(&map, rules.clone()).unwrap());
        // what the game's own state does not have
        let guest = Some(Computer::new("somebody's", 3));
        g.set_computer(2, guest.clone());
        g.set_colors(vec![5, 3]);
        for _ in 0..200 {
            g.step(&[]);
        }
        let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../out/test-saves");
        let path = dir.join("roundtrip.s4save");
        let written = Desk { map: "The Bay".into(), words: "Find gold.\nThen rest.".into(), mission: Some(("a".into(), "b".into())), curves: vec![1, 2, 3], ..Desk::default() };
        let memory = Crew::default().to_bytes();
        save_with(&path, &g, &memory, 2, &written).unwrap();
        let Loaded { game: mut h, texture_set, desk, .. } = load(&path, rules.clone()).unwrap();
        assert_eq!((texture_set, h.computer(2), h.color(1), h.color(2)), (2, guest, 5, 3));
        assert_eq!(g.state_hash(), h.state_hash());
        // the lists know the map without loading the match
        let head = head_at(&path).unwrap();
        assert_eq!((&desk, &head.map, &head.mission, head.players), (&written, &written.map, &written.mission, playing(&g)));
        assert!(head.players > 0);
        // earlier versions read what they know of it, and theirs have no such thing
        let new = unseal(&std::fs::read(&path).unwrap()).unwrap().to_vec();
        let at = 25 + new[24] as usize;
        let n = u32::from_le_bytes(new[at..at + 4].try_into().unwrap()) as usize;
        let theirs: (Vec<u8>, Vec<u8>) = bincode::deserialize(&new[at + 4..at + 4 + n]).unwrap();
        assert_eq!(theirs, (g.extras(), memory));
        let block = bincode::serialize(&theirs).unwrap();
        let old = [&new[..at], &(block.len() as u32).to_le_bytes(), &block, &new[at + 4 + n..]].concat();
        let earlier = dir.join("earlier.s4save");
        std::fs::write(&earlier, old).unwrap();
        assert_eq!(head_at(&earlier), None);
        let loaded = load(&earlier, rules).unwrap();
        assert_eq!((loaded.game.state_hash(), loaded.desk), (g.state_hash(), Desk::default()));
        for _ in 0..200 {
            g.step(&[]);
            h.step(&[]);
        }
        assert_eq!(g.state_hash(), h.state_hash());
        assert!(load(&path, Rulebook::default()).err().unwrap().to_string().contains("Settlers IV"));
        eprintln!(
            "save size {} bytes",
            std::fs::metadata(&path).unwrap().len()
        );
    }

    fn desk_of(h: &Head) -> Desk {
        Desk { map: h.map.clone(), words: h.words.clone(), people: h.people.clone(), again: h.again, ..Desk::default() }
    }

    #[test]
    fn the_match_nobody_saved_has_a_name_of_its_own() {
        for name in ["unsaved-s4.s4save", "unsaved-wl 2.wsave"] {
            assert!(is_unsaved(Path::new(name)), "{name}");
            assert_eq!(display_name(Path::new(name)), tr!("save-unsaved"));
        }
        for name in ["autosave.s4save", "The Bay - 23 Dec 21.40.s4save", "Not unsaved-s4.s4save"] {
            assert!(!is_unsaved(Path::new(name)), "{name}");
        }
    }

    #[test]
    fn older_automatic_savegames_stay_for_a_while() {
        let folder = std::env::temp_dir().join(format!("wusel-{}-copies", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let there = || {
            let mut all: Vec<_> = std::fs::read_dir(&folder).unwrap().flatten().map(|f| f.file_name().to_string_lossy().into_owned()).collect();
            all.sort();
            all
        };
        // one every ten minutes from 18:40 on; the third was written by an older release
        let write = |n: u64, copies: usize| {
            let path = folder.join(if n == 2 { "autosave.wsave".into() } else { format!("autosave.{EXT}") });
            keep_of(&path, copies, &jiff::tz::TimeZone::UTC);
            std::fs::write(&path, n.to_string()).unwrap();
            let at = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_798_310_400 + n * 600);
            std::fs::File::options().write(true).open(&path).unwrap().set_modified(at).unwrap();
        };
        let own = ["autosave 0.5.1083.s4save", "autosave 2 2026-12-20 10.00.s4save", "autosave 2.s4save", "autosave castle.s4save"];
        for name in own {
            std::fs::write(folder.join(name), "own").unwrap();
        }
        (0..2).for_each(|n| write(n, 1));
        assert_eq!(there().len(), own.len() + 1, "one, written over: {:?}", there());
        (2..5).for_each(|n| write(n, 3));
        let copies: Vec<_> = there().into_iter().filter(|n| !own.contains(&n.as_str())).collect();
        assert_eq!(copies, ["autosave 2026-12-26 19.00.wsave", "autosave 2026-12-26 19.10.wuselsave", "autosave.wuselsave"]);
        assert_eq!(there().len(), own.len() + 3, "nobody else's is gone: {:?}", there());
        assert_eq!(std::fs::read_to_string(folder.join(&copies[1])).unwrap(), "3");
        std::fs::remove_dir_all(&folder).unwrap();
    }

    fn a_folder(name: &str) -> std::path::PathBuf {
        let folder = std::env::temp_dir().join(format!("wusel-{}-{name}", std::process::id()));
        _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(folder.join("network")).unwrap();
        folder
    }

    /// The beginning of a savegame of this game, as far as lists look.
    fn begun(game: GameId) -> Vec<u8> {
        let head = serde_json::to_vec(&Head { game: Some(game), ..Head::default() }).unwrap();
        [&MATCH_MAGIC[..], &[1, b'1'], &(head.len() as u32).to_le_bytes(), &head].concat()
    }

    fn written_at(path: &Path, what: &[u8], second: u64) {
        std::fs::write(path, what).unwrap();
        let at = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_798_310_400 + second);
        std::fs::File::options().write(true).open(path).unwrap().set_modified(at).unwrap();
    }

    #[test]
    fn earlier_savegames_get_the_ending_of_today() {
        let folder = a_folder("endings");
        let four = [&MAGIC[..], b"four"].concat();
        let net = [&NET_MAGIC[..], b"us"].concat();
        // (two with one name: the later one keeps it)
        written_at(&folder.join("Winter.s4save"), &four, 1);
        written_at(&folder.join("Winter.wsave"), &begun(GameId::S3), 2);
        written_at(&folder.join("autosave.s4save"), &four, 4);
        written_at(&folder.join("autosave.wsave"), &begun(GameId::S2), 3);
        // (one of today is never touched, and what is no savegame neither)
        written_at(&folder.join("Bay.wuselsave"), b"today", 1);
        written_at(&folder.join("Bay.s4save"), &four, 5);
        written_at(&folder.join("notes.txt"), b"mine", 1);
        written_at(&folder.join("network/Us.s4mp"), &net, 1);
        let there = |of: &str| {
            let mut all: Vec<_> = std::fs::read_dir(folder.join(of)).unwrap().flatten().filter(|f| f.path().is_file()).map(|f| f.file_name().into_string().unwrap()).collect();
            all.sort();
            all
        };
        for _ in 0..2 {
            rename_earlier(&folder);
            let all = ["Bay 2.wuselsave", "Bay.wuselsave", "Winter 2.wuselsave", "Winter.wuselsave", "autosave (II).wuselsave", "autosave.wuselsave", "notes.txt"];
            assert_eq!((there(""), there("network")), (all.map(String::from).to_vec(), vec!["Us.wuselsave".to_string()]));
        }
        let what = |name: &str| std::fs::read(folder.join(name)).unwrap();
        assert_eq!((what("Bay.wuselsave"), what("Bay 2.wuselsave"), what("autosave.wuselsave")), (b"today".to_vec(), four.clone(), four));
        assert_eq!([kind_of(&folder.join("Winter.wuselsave")), kind_of(&folder.join("autosave.wuselsave")), kind_of(&folder.join("network/Us.wuselsave"))], [Some(Kind::Other), Some(Kind::S4), Some(Kind::Network)]);
        // the lists have each of them once, and whoever has noted the old name finds it
        assert_eq!((list_s4_in(&folder).len(), list_matches_in(&folder).len()), (4, 2));
        assert_eq!(now_at(&folder.join("autosave.wsave")), Some(folder.join("autosave (II).wuselsave")));
        assert_eq!(now_at(&folder.join("autosave.s4save")), Some(folder.join("autosave.wuselsave")));
        assert_eq!(now_at(&folder.join("gone.s4save")), None);
        std::fs::remove_dir_all(&folder).unwrap();
    }

    /// A quicksave of one game never takes the place of another game's.
    #[test]
    fn each_game_has_a_place_of_its_own() {
        let folder = a_folder("beside");
        let plain = folder.join("quicksave.wuselsave");
        let of = |g: GameId| path_beside(plain.clone(), Some(g));
        assert_eq!(of(GameId::S3), plain, "nobody has it yet");
        written_at(&plain, &begun(GameId::S3), 1);
        assert_eq!((of(GameId::S3), of(GameId::S4)), (plain.clone(), folder.join("quicksave (IV).wuselsave")));
        written_at(&of(GameId::S4), &[&MAGIC[..], b"four"].concat(), 2);
        assert_eq!(latest_of(plain.clone()), of(GameId::S4), "the last one, of whatever game");
        written_at(&plain, &begun(GameId::S3), 3);
        assert_eq!(latest_of(plain.clone()), plain);
        assert_eq!(latest_of(folder.join("never.wuselsave")), folder.join("never.wuselsave"));
        std::fs::remove_dir_all(&folder).unwrap();
    }

    /// A match of Settlers II comes back with its land, the letters and the
    /// name of the map, and the lists can read its head.
    #[test]
    fn a_match_of_settlers_two() {
        use wusel_match::setup::{MapData, Setup};
        let Some(d) = wusel_match::files::folder(GameId::S2) else { return };
        let map = MapData::open(GameId::S2, &wusel_formats_s2::resolve(&d, "DATA/MAPS/MISS201.WLD")).unwrap();
        let mut setup = Setup::for_map(&map, "Test", "", vec![GameId::S2]).unwrap();
        setup.apply(0, wusel_match::setup::Wish::Join { local: 0, name: "Ann".into(), device: Default::default() });
        let mut m = setup.begin(&map, None, &Rulebook::default(), 5).unwrap();
        m.play_alone(true);
        m.step(&[(1, wusel_match::Order::Cheat(wusel_match::cheats::Trick::Look))]);
        for _ in 1..200 {
            m.step(&[]);
        }
        let people = vec![(1, "Ann".to_owned())];
        let desk = Desk { map: "Test".into(), words: "Find „gold“.".into(), people: people.clone(), memory: vec![(1, "a letter\n".into())], mission: Some(("a".into(), "b".into())), again: true, curves: vec![7; 9] };
        let path = std::env::temp_dir().join(format!("wusel-{}-test.wsave", std::process::id()));
        save_with(&path, &m, &Crew::default().to_bytes(), 0, &desk).unwrap();
        let data = std::fs::read(&path).unwrap();
        let back = load(&path, Rulebook::default()).unwrap();
        std::fs::remove_file(&path).unwrap();
        let nodes = m.s2().unwrap().world.size().count();
        assert!(m.scenery().triangles(nodes).is_some());
        assert_eq!(back.game.scenery().triangles(nodes), m.scenery().triangles(nodes));
        assert_eq!(back.game.scenery().landscape(), m.scenery().landscape());
        assert_eq!(back.people(), people);
        assert_eq!((back.game.state_hash(), &back.desk), (m.state_hash(), &desk));
        let head = Head { game: Some(GameId::S2), map: "Test".into(), words: desk.words, seconds: 10, people, mission: desk.mission, cheated: true, again: desk.again, players: playing(&m), rules: rules_of(&m), ..Default::default() };
        let (found, _, start) = head_of(&data).unwrap();
        assert_eq!(found, head);
        assert!(head.players > 0);
        // that of a network game says the same, after those who play in it
        let network = path.with_file_name(format!("wusel-{}-with-others.{EXT}", std::process::id()));
        let people = wusel_net::msg::Roster::default();
        save_network_with(&network, &m, &Crew::default().to_bytes(), 0, &Desk { mission: head.mission.clone(), ..desk_of(&head) }, &people).unwrap();
        let found = head_at(&network);
        std::fs::remove_file(&network).unwrap();
        assert_eq!(found, Some(head));
        // cut short anywhere in the head: an error, no panic
        assert!((0..start).all(|n| head_of(&data[..n]).is_none()));

        // lists say what the rules are called: the preset, or what they are most like
        for (n, id) in [(wusel_options::VANILLA, "vanilla"), (wusel_options::RECOMMENDED, "recommended")] {
            let mut rules = wusel_options::Preset::builtin(n).rules(&[wusel_options::Game::S2]);
            for changed in [false, true] {
                if changed {
                    let fish = rules.iter_mut().find(|r| r.0 == "endless_fish").unwrap();
                    fish.1 = 1 - fish.1;
                }
                setup.set_options(rules.clone());
                let said = rules_of(&setup.begin(&map, None, &Rulebook::default(), 5).unwrap()).unwrap();
                assert_eq!((said.id.as_str(), said.changed), (id, changed));
            }
        }
    }

    /// Wrong bytes or a missing end are noticed before anything is made of the state.
    #[test]
    fn damaged_savegames_say_so() {
        use wusel_match::setup::{MapData, Setup};
        let of = |game: GameId, file: &str| {
            let folder = wusel_match::files::folder(game)?;
            let mut book = Rulebook::default();
            if game == GameId::S4 {
                book = Arc::new(Rules::load(&folder, false).unwrap()).into();
            }
            let map = MapData::open(game, &wusel_formats_s2::resolve(&folder, file)).unwrap();
            let mut setup = Setup::for_map(&map, "Test", "", vec![game]).unwrap();
            setup.apply(0, wusel_match::setup::Wish::Join { local: 0, name: "Ann".into(), device: Default::default() });
            Some((setup.begin(&map, None, &book, 5).unwrap(), book))
        };
        let all = [of(GameId::S2, "DATA/MAPS/MISS201.WLD"), of(GameId::S4, "Map/Campaign/roman01.map")];
        for (n, (m, book)) in all.into_iter().flatten().enumerate() {
            let path = std::env::temp_dir().join(format!("wusel-{}-damaged-{n}.wsave", std::process::id()));
            save(&path, &m, &[], 0).unwrap();
            let good = std::fs::read(&path).unwrap();
            std::fs::remove_file(&path).unwrap();
            assert_eq!(load_bytes(&good, &path, &book).unwrap().game.state_hash(), m.state_hash());
            let why = |d: &[u8]| load_bytes(d, &path, &book).err().map(|e| format!("{e:#}"));
            for i in 0..200 {
                let mut d = good.clone();
                let at = 8 + (d.len() - 20) * i / 200;
                d[at] ^= 1 << (i % 8);
                assert_eq!(why(&d).as_deref(), Some("savegame is damaged"), "byte {at}");
            }
            for i in 0..40 {
                let cut = &good[..(good.len() - 12) * i / 40];
                assert!(why(cut).is_some(), "{} bytes", cut.len());
            }
            // saves of earlier versions have no seal
            assert!(why(&good[..good.len() - 12]).is_none());
        }
    }
}
