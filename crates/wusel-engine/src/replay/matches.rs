// SPDX-License-Identifier: GPL-3.0-or-later

//! Every match in one file, which is its savegame and its recording: the whole match every few
//! minutes, and in between what was ordered. Here is what is written when, and what is read of it
//! again. The form of the file is in [`super::file`].
//!
//! * A match **goes on** from the last whole state, whichever release wrote it. (Orders would lead elsewhere
//!   under other rules, and after a crash into the same one again.) What was ordered after it is
//!   written over then, and the file goes on with another chapter.
//! * It is **watched** from the beginning of the last run of chapters that go on from each other exactly.
//! * Whoever goes back in a match and then on from there keeps what was played before in a file beside it
//!   ([`MatchPack::set_aside`]). All files of a match have its [`Chapter::id`].
//!
//! What is there stays when the file is written to, but for the orders since the last state: once a second they are
//! put behind it as they are, and with the next state all of them take less room. So a crash, or a machine
//! that goes out in the middle, costs what came after the last state at most.
//!
//! A **secret match** is written in the same way, but until it is over its states and orders are closed: all teams together
//! have the key ([`wusel_net::keys`]), and up to then the file shows only the map, how long it was played and who plays. Then
//! the key is put into the file, and it is one like all others.

use super::behind::{Behind, Pack, Tick};
use super::file::{self, CHAPTER, CHECKSUM, CLOSED, CREW, CURVES, DESK, KEY, MATCH, NOTE, ORDERS, Opener, Parts, Place, ROSTER, STATE, TURNS, Turns};
use super::{Entry, Header, Recording, SHELF, SeatInfo, Writer, marks, onward, rulebook, seconds};
use crate::keyring;
use crate::savegame::{self, Desk, Head, Loaded, SHORT};
use crate::session::Kept;
use anyhow::{Context, Result, ensure};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use wusel_match::ai::Crew;
use wusel_match::chronicle::Number;
use wusel_match::setup::Tribe;
use wusel_match::{Match, Order};
use wusel_net::keys::{Key, Lock, Secret};
use wusel_net::lockstep::is_same_match;
use wusel_net::msg::{Roster, compress};
use wusel_net::show::{Film, Shelf};

pub const EXTENSION: &str = "wuselmatch";

/// So many states need the one before them, one after the other: whoever looks for one of them unpacks
/// those before it, too.
const CHAIN: usize = 8;
/// A state up to this size stays in memory for the next one.
const KEPT: usize = if cfg!(target_os = "android") { 32 << 20 } else { 256 << 20 };
/// More than what was ordered since the last state.
const MUCH: u64 = 4 << 20;

/// What somebody plays from here on. JSON in the file: new fields need a default, and those that are gone
/// are left out by whoever reads it.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Chapter {
    pub header: Header,
    /// Of the match, and the same in all files of it.
    #[serde(default)]
    pub id: String,
    /// The match goes on from the state before this chapter as if nothing had been in between.
    #[serde(default)]
    pub joined: bool,
}

/// What the lists show of a match, as it was with its last state.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Note {
    /// (Without the words of the map.)
    pub head: Head,
    pub tick: u32,
    /// Milliseconds since 1970.
    pub written: i64,
    /// Who had the debug view.
    pub debug: Vec<u8>,
    /// As whom the service of a match with others knew its host.
    pub host: Option<String>,
    /// The number that a match with others has for all who play in it. When it is hosted again it has another one, see
    /// [`is_same_match`].
    pub token: Option<u64>,
    /// How the match began, see [`beginning`]. Empty: an earlier version did not say.
    pub beginning: Vec<u64>,
}

impl Note {
    /// What everybody may see of a secret match.
    fn outside(&self) -> Note {
        let head = Head { cheated: false, ..self.head.clone() };
        Note { head, debug: Vec::new(), beginning: Vec::new(), ..self.clone() }
    }
}

/// A match at one moment, with all that belongs to it.
pub struct Whole {
    pub kept: Kept,
    /// Of the ground of Settlers IV (else 0).
    pub texture_set: u32,
    pub desk: Desk,
    /// Who sits where, if others take part.
    pub roster: Option<Roster>,
}

impl Whole {
    /// Of a match that nobody sees.
    pub fn bare(game: Arc<Match>, texture_set: u32, map: &str) -> Whole {
        Whole { kept: Kept::alone(game), texture_set, desk: Desk { map: map.into(), ..Desk::default() }, roster: None }
    }

    fn sections(&self) -> Result<Vec<u8>> {
        let crew = self.kept.crew().unwrap_or_else(|e| {
            // (they begin to think anew then, and the match itself is there)
            log::warn!("what the computer players remember is missing: {e:#}");
            Crew::default().to_bytes()
        });
        let roster = self.roster.as_ref().map(bincode::serialize).transpose()?;
        let (game, desk) = (self.kept.game.to_bytes(), serde_json::to_vec(&self.desk)?);
        let mut all = vec![(MATCH, &game[..]), (CREW, &crew), (DESK, &desk)];
        all.extend(roster.as_deref().map(|r| (ROSTER, r)));
        all.extend(Some(&self.desk.curves[..]).filter(|c| !c.is_empty()).map(|c| (CURVES, c)));
        file::sections(&all)
    }

    /// (Zero is none.)
    fn token(&self) -> Option<u64> {
        self.roster.as_ref().map(|r| r.token).filter(|t| *t != 0)
    }

    fn note(&self) -> Note {
        let m = &self.kept.game;
        Note {
            head: savegame::head_for(m, self.texture_set, &self.desk),
            tick: m.tick(),
            written: now(),
            debug: marks(m).split_off(1),
            host: self.roster.as_ref().and_then(|r| r.host_identity.clone()),
            token: self.token(),
            beginning: beginning(m),
        }
    }
}

/// So many minutes belong to how a match began.
const BEGINNING: u32 = 5;

/// What stays the same in a match however long it is played, out of the match itself: first a number for the size of its land
/// and who plays which tribe, then one for each of its first minutes, for how everybody was doing.
fn beginning(m: &Match) -> Vec<u64> {
    // (whole numbers that are counted, and known in all savegames)
    const COUNTED: [Number; 6] = [Number::Land, Number::Buildings, Number::Settlers, Number::Soldiers, Number::Goods, Number::Gold];
    let size = match (m.s4(), m.s3(), m.s2(), m.wl()) {
        // (that of a match of several games is the land of Settlers IV)
        (Some(g), ..) => (g.world.w, g.world.h),
        (_, Some(g), ..) => g.size(),
        (_, _, Some(g), _) => (g.world.size().w.into(), g.world.size().h.into()),
        (.., Some(g)) => (g.ground.size.w.into(), g.ground.size.h.into()),
        _ => (0, 0),
    };
    let tribes: Vec<Tribe> = (1..=m.players()).map(|p| m.tribe(p)).collect();
    let chronicle = m.chronicle();
    let curve = |p: u8, n: Number| chronicle.curve(p, n).take_while(|v| v.0 < BEGINNING).collect::<BTreeMap<u32, u32>>();
    let curves: Vec<BTreeMap<u32, u32>> = (1..=m.players()).flat_map(|p| COUNTED.map(|n| curve(p, n))).collect();
    let minutes = chronicle.until().map_or(0, |last| last.saturating_add(1).min(BEGINNING));
    let minute = |at: u32| curves.iter().map(|c| c.get(&at).copied()).collect::<Vec<Option<u32>>>();
    let sum = |d: bincode::Result<Vec<u8>>| savegame::sum(&d.unwrap_or_default());
    std::iter::once(sum(bincode::serialize(&(size, tribes)))).chain((0..minutes).map(|at| sum(bincode::serialize(&minute(at))))).collect()
}

/// Whether two matches began in the same way, as far as both have come.
fn began_alike(a: &[u64], b: &[u64]) -> bool {
    !a.is_empty() && !b.is_empty() && a.iter().zip(b).all(|(a, b)| a == b)
}

pub(super) fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

/// The folder of the player's matches.
pub fn folder() -> PathBuf {
    crate::paths::saves_dir().join("matches")
}

/// A number for a match that begins. No recording of an older release has one like it.
fn new_id(started: i64) -> String {
    format!("m{started}-{:08x}", rand::random::<u32>())
}

/// When the match with this number began. None: it is the name of a recording.
pub(super) fn began(id: &str) -> Option<i64> {
    id.strip_prefix('m')?.split_once('-')?.0.parse().ok()
}

/// Whether a recording of this name is the file of a match.
fn is_id(id: &str) -> bool {
    began(id).is_some()
}

pub fn is_one(path: &Path) -> bool {
    begins_with(path, file::MAGIC)
}

fn begins_with(path: &Path, mark: &[u8; 8]) -> bool {
    let mut first = [0; 8];
    File::open(path).and_then(|mut f| f.read_exact(&mut first)).is_ok() && first == *mark
}

// ---------------------------------------------------------------- secret matches

/// Why such a file cannot be read: it waits for its teams.
#[derive(Clone, Debug)]
pub struct Closed(pub Lock);

impl std::fmt::Display for Closed {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(&tr!("secret-closed"))
    }
}

impl std::error::Error for Closed {}

/// The key for this lock, if there is one in the file, or if the player has got it otherwise.
fn key_for(parts: &mut Parts<File>, lock: &Lock, inside: &[Place]) -> Option<Key> {
    let ring = keyring::own();
    if let Some(key) = last_of::<Key>(parts, inside).filter(|k| lock.fits(k)) {
        // (then it opens the other files of the match as well)
        ring.release(lock, &key);
        return Some(key);
    }
    ring.of(&lock.id).key.filter(|k| lock.fits(k))
}

/// What opens the file, if it has a lock. `given`: a key from its teams.
fn opener_for(parts: &mut Parts<File>, given: Option<&Key>) -> Result<Option<Opener>> {
    let (mut locks, mut keys) = (Vec::new(), Vec::new());
    while let Some(place) = parts.next_one()? {
        match place.kind {
            _ if place.closed => {}
            file::LOCK => locks.push(place),
            KEY => keys.push(place),
            _ => {}
        }
    }
    parts.go_to(file::MAGIC.len() as u64);
    let Some(lock) = last_of::<Lock>(parts, &locks) else { return Ok(None) };
    let given = given.filter(|k| lock.fits(k)).cloned();
    let Some(key) = given.or_else(|| key_for(parts, &lock, &keys)) else { return Err(Closed(lock).into()) };
    Ok(Opener::with(lock, key))
}

/// The savegame of a secret match: a file like that of the match, with nothing but this moment of it. (Its chapter has no
/// number.)
pub(crate) fn closed_save(whole: &Whole) -> Result<Vec<u8>> {
    let secret = whole.kept.secret.as_ref().context("this match is no secret")?;
    let m = &whole.kept.game;
    let name = |p: u8| secret.lock.teams.iter().flat_map(|t| &t.people).find(|q| q.0 == p).map(|q| q.1.clone());
    let seats: Vec<SeatInfo> = (1..=m.players()).map(|p| (p, name(p), name(p).is_none())).collect();
    let chapter = Chapter { header: Header::of(m, true, whole.texture_set, &whole.desk.map, &seats), ..Chapter::default() };
    let state = file::pack_state(m.tick(), &whole.sections()?, None)?;
    let parts = [
        (CHAPTER, serde_json::to_vec(&chapter)?),
        (file::LOCK, serde_json::to_vec(&secret.lock)?),
        (CLOSED, Opener::of(secret).close(STATE, &state)),
        (NOTE, serde_json::to_vec(&whole.note().outside())?),
    ];
    let mut out = file::MAGIC.to_vec();
    for (kind, content) in &parts {
        out.extend(file::part(*kind, content)?);
    }
    Ok(out)
}

// ---------------------------------------------------------------- whose turn it is

/// The files that this program writes to now.
static HERE: Mutex<BTreeSet<PathBuf>> = Mutex::new(BTreeSet::new());

fn here() -> MutexGuard<'static, BTreeSet<PathBuf>> {
    HERE.lock().unwrap_or_else(|e| e.into_inner())
}

/// As long as it is there, nobody else writes to the file of a match or deletes it. (That one itself is
/// not locked: on some systems nobody could read it then.)
struct Open {
    path: PathBuf,
    lock: Option<File>,
}

/// The ending of the empty file beside a match that somebody plays. (It is locked, and not to be copied.)
const LOCK: &str = "open";

fn lock_of(path: &Path) -> PathBuf {
    path.with_extension(LOCK)
}

pub fn is_lock(path: &Path) -> bool {
    path.extension().is_some_and(|e| e == LOCK)
}

impl Open {
    /// Nothing: somebody plays this match, here or in another program.
    fn of(path: &Path) -> Option<Open> {
        if !here().insert(path.into()) {
            return None;
        }
        const TRIES: u32 = 10;
        let file = lock_of(path);
        for n in 1..=TRIES {
            match File::options().write(true).create(true).truncate(false).open(&file) {
                Ok(lock) => {
                    let free = !matches!(lock.try_lock(), Err(std::fs::TryLockError::WouldBlock));
                    // (the one that somebody has just taken away with their match says nothing to others)
                    if free && file.exists() {
                        return Some(Open { path: path.into(), lock: Some(lock) });
                    }
                }
                Err(e) if n == TRIES => {
                    log::warn!("{}: {e}", file.display());
                    return Some(Open { path: path.into(), lock: None });
                }
                Err(_) => {}
            }
            // (whoever looks whether it is open has it for a moment, too)
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        here().remove(path);
        None
    }
}

impl Drop for Open {
    fn drop(&mut self) {
        // (as long as it is locked nobody else takes one that is about to go)
        _ = std::fs::remove_file(lock_of(&self.path));
        self.lock = None;
        here().remove(&self.path);
    }
}

/// Whether the match of this file is being played now, here or in another program.
pub fn is_open(path: &Path) -> bool {
    let locked = |f: File| matches!(f.try_lock_shared(), Err(std::fs::TryLockError::WouldBlock));
    here().contains(path) || File::open(lock_of(path)).is_ok_and(locked)
}

/// Whoever goes on with the match they have just left waits for what is still being written of it.
fn settled(path: &Path) {
    let left = here().contains(path);
    if left {
        savegame::finish();
    }
}

// ------------------------------------------------------------------------ writing

thread_local! {
    /// The file that the next match goes on with, and the tick it was loaded at. (Other threads have matches, too:
    /// the one behind the menu.)
    static NEXT: RefCell<Option<(PathBuf, u32)>> = const { RefCell::new(None) };
}

/// The match that is played from now on, at this tick, comes from this file, or from none.
pub(crate) fn goes_on(path: Option<PathBuf>, tick: u32) {
    NEXT.set(path.map(|p| (p, tick)));
}

/// The file that this thread has said, for the one that plays the match ([`goes_on`]).
pub(crate) fn take_next() -> Option<(PathBuf, u32)> {
    NEXT.take()
}

/// The file for a match that is at this tick, once.
pub(super) fn next(tick: u32) -> Option<PathBuf> {
    take_next().filter(|n| n.1 == tick).map(|n| n.0)
}

/// Begins to write a match down: in the file it was loaded from, else in a new one in `folder`.
pub(super) fn begin(folder: &Path, from: Option<PathBuf>, header: Header, whole: Whole) -> Result<MatchWriter> {
    std::fs::create_dir_all(folder).with_context(|| format!("creating {}", folder.display()))?;
    let loaded = from.inspect(|p| settled(p)).filter(|p| glance(p).is_some());
    // (whoever is a guest has loaded nothing: the host has sent it)
    let known = if loaded.is_some() { None } else { known(folder, &whole) };
    if let Some(theirs) = loaded.as_ref().filter(|p| !is_among(folder, p)) {
        match place_for(folder, theirs) {
            Ok(place) => return copied(place, theirs.clone(), header, whole),
            Err(e) => log::warn!("{}: {e:#}; the match goes on in a new file", theirs.display()),
        }
    }
    let sent = loaded.is_none();
    let fits = |k: &&Listed| k.about.note.tick == whole.kept.game.tick() && !header.rules.is_empty() && k.about.chapter.header.rules == header.rules;
    let again = loaded.filter(|p| is_among(folder, p)).or_else(|| known.as_ref().filter(fits).map(|k| k.path.clone()));
    if let Some((open, path)) = again.and_then(|p| Some((Open::of(&p)?, p))) {
        // (whether anybody may write there is found out here)
        match File::options().read(true).write(true).open(&path) {
            Ok(file) => {
                let own = path.clone();
                let behind = Behind::by_hand(move || MatchPack::go_on(own, file, header, whole, sent))?;
                return Ok(MatchWriter { behind, path, _open: open });
            }
            Err(e) => log::warn!("{}: {e}; the match goes on in another file", path.display()),
        }
    }
    let kind = if header.multiplayer { "mp" } else { "sp" };
    let name = known.as_ref().map_or(&header.map, |k| &k.name);
    let name = savegame::clean(name).unwrap_or_else(|| "game".into());
    let (file, path) = new_file(&folder.join(format!("{}-{kind}{}-{name}.{EXTENSION}", header.started, header.texture_set)))?;
    let open = Open::of(&path).context("somebody else writes this match")?;
    let (own, id) = (path.clone(), known.map(|k| k.of()));
    let behind = Behind::by_hand(move || MatchPack::begin(own, file, header, whole, id))?;
    Ok(MatchWriter { behind, path, _open: open })
}

/// The match that the host has sent, if it was played here before: by its number, which everybody in it has, and because it
/// began like that one. (The number is only what the host says: it may be that of another match.) Its last file, unless
/// somebody plays that now. (Whoever has just left it and comes again waits until it is written.)
fn known(folder: &Path, whole: &Whole) -> Option<Listed> {
    // (nobody has played one that has just begun)
    let token = whole.token().filter(|_| whole.kept.game.seconds() > 0)?;
    let secret = whole.kept.secret.as_ref().map(|s| s.lock.id.as_str());
    let writes = !here().is_empty();
    if writes {
        savegame::finish();
    }
    let began = beginning(&whole.kept.game);
    let alike = |n: &Note| n.token.is_some_and(|t| is_same_match(t, token)) && began_alike(&n.beginning, &began);
    let same = |g: &Glance| match (secret, &g.lock) {
        (Some(id), lock) => lock.as_ref().is_some_and(|l| l.id == id),
        (None, _) => !g.closed && alike(&g.note),
    };
    all_in(folder).into_iter().find(|l| same(&l.about) && !is_open(&l.path))
}

/// Whether the file is one of ours. Nobody writes to those of others (another build's, one that a friend has sent).
fn is_among(folder: &Path, path: &Path) -> bool {
    let real = |p: &Path| p.canonicalize().unwrap_or_else(|_| p.into());
    path.parent().is_some_and(|p| real(p) == real(folder))
}

/// An empty file among ours that is called like this one.
fn place_for(folder: &Path, theirs: &Path) -> Result<(File, PathBuf, Open)> {
    let stem = theirs.file_stem().context("it has no name")?.to_string_lossy();
    let (file, path) = new_file(&folder.join(format!("{stem}.{EXTENSION}")))?;
    let open = Open::of(&path).context("somebody else writes this match")?;
    Ok((file, path, open))
}

/// The match goes on in a copy of such a file. That may be a large one: nobody waits for it.
fn copied((mut file, path, open): (File, PathBuf, Open), theirs: PathBuf, header: Header, whole: Whole) -> Result<MatchWriter> {
    let own = path.clone();
    // (opened at once: it may be deleted meanwhile)
    let from = File::open(&theirs);
    let begin = move || match from.and_then(|mut from| fill(&mut file, &mut from)) {
        Ok(()) => MatchPack::go_on(own, file, header, whole, false),
        Err(e) => {
            log::warn!("{}: {e}; what was played before stays there", theirs.display());
            file.set_len(0)?;
            file.seek(SeekFrom::Start(0))?;
            MatchPack::begin(own, file, header, whole, None)
        }
    };
    Ok(MatchWriter { behind: Behind::by_hand(begin)?, path, _open: open })
}

/// So begins a copy until all of it is there. What there is of it up to then would pass for a match that ended earlier, and
/// the program may end at any time.
const HALF: &[u8; 8] = b"WUSELMT-";

/// Into an empty file.
fn fill(to: &mut File, from: &mut File) -> std::io::Result<()> {
    let mut first = [0; HALF.len()];
    from.read_exact(&mut first)?;
    to.write_all(HALF)?;
    std::io::copy(from, to)?;
    to.sync_data()?;
    to.seek(SeekFrom::Start(0))?;
    to.write_all(&first)?;
    to.sync_data()
}

/// Deletes what is left of such copies from before this moment, in milliseconds since 1970. They are in no list.
pub(super) fn drop_halves(folder: &Path, before: i64) {
    let written = |p: &Path| Some(p.metadata().ok()?.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_millis() as i64);
    for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        let path = entry.path();
        let is_half = path.extension().is_some_and(|e| e.eq_ignore_ascii_case(EXTENSION)) && begins_with(&path, HALF);
        if is_half && written(&path).is_some_and(|t| t < before) && let Err(e) = remove(&path) {
            log::warn!("{}: {e:#}", path.display());
        }
    }
}

/// Copies the file of a match. The new one is called like this, or has a number behind its name.
fn copy(from: &Path, to: &Path) -> Result<PathBuf> {
    let (mut copy, path) = new_file(to)?;
    if let Err(e) = File::open(from).and_then(|mut from| fill(&mut copy, &mut from)) {
        _ = std::fs::remove_file(&path);
        return Err(e).with_context(|| path.display().to_string());
    }
    Ok(path)
}

/// An empty file with this name, or with a number behind it.
fn new_file(path: &Path) -> Result<(File, PathBuf)> {
    let stem = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    let names = (1..1000).map(|n| if n == 1 { path.to_path_buf() } else { path.with_file_name(format!("{stem} ({n}).{EXTENSION}")) });
    for path in names {
        match File::options().read(true).write(true).create_new(true).open(&path) {
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            file => return Ok((file.with_context(|| path.display().to_string())?, path)),
        }
    }
    anyhow::bail!("too many files are called {stem}")
}

pub(super) struct MatchWriter {
    behind: Behind,
    path: PathBuf,
    /// Goes when everything is written.
    _open: Open,
}

impl Writer for MatchWriter {
    fn tick(&mut self, cmds: &[(u8, Order)], game: &Match) -> Result<()> {
        self.behind.tick(cmds, game)
    }

    fn whole(&mut self, whole: Whole) -> Result<()> {
        self.behind.whole(whole)
    }

    fn settle(&mut self) {
        self.behind.settle();
    }

    fn is_busy(&self) -> bool {
        self.behind.is_busy()
    }

    fn finish(&mut self) -> Result<u64> {
        self.behind.finish()
    }

    fn turn(&mut self, tick: u32, film: &Arc<Film>) -> Result<bool> {
        self.behind.turn(tick, film.clone()).map(|()| true)
    }

    fn keys(&mut self, secret: &Secret) -> Result<()> {
        self.behind.keys(secret)
    }

    fn path(&self) -> &Path {
        &self.path
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

/// Where a state is in a file.
#[derive(Clone, Copy, Debug)]
struct StateAt {
    tick: u32,
    /// The one before it is needed to unpack it.
    needs: bool,
    place: Place,
    /// Behind it, and behind the note that belongs to it. The file may be cut off here.
    after: u64,
}

/// The file that is being written. Its end is where the next part goes.
struct MatchPack {
    path: PathBuf,
    file: File,
    /// See [`Header::rules`].
    rules: String,
    /// Of this run of chapters.
    states: Vec<StateAt>,
    /// What happened since the last one: it is in the file already, in small parts.
    since: Vec<u8>,
    /// And what is not, which began after this tick.
    small: Vec<u8>,
    small_from: u32,
    /// The first and the last tick.
    begun: u32,
    last: u32,
    /// The last state, and how many need each other up to there.
    before: Option<Vec<u8>>,
    chain: usize,
    note: Note,
    /// Of a secret match, also when that is over.
    opener: Option<Opener>,
}

impl MatchPack {
    fn new(path: PathBuf, file: File, header: &Header, whole: &Whole) -> MatchPack {
        let tick = whole.kept.game.tick();
        let (since, small, states) = (Vec::new(), Vec::new(), Vec::new());
        MatchPack { path, file, rules: header.rules.clone(), states, since, small, small_from: tick, begun: tick, last: tick, before: None, chain: 0, note: whole.note(), opener: whole.kept.secret.as_ref().map(Opener::of) }
    }

    /// `id`: of the match, if there is a file of it already.
    fn begin(path: PathBuf, file: File, header: Header, whole: Whole, id: Option<String>) -> Result<MatchPack> {
        let mut pack = Self::new(path, file, &header, &whole);
        pack.file.write_all(file::MAGIC)?;
        // (what is played on from a moment of a match still is that match)
        let of = header.parent.as_ref().map(|p| p.id.clone()).filter(|id| is_id(id));
        let id = id.or(of).unwrap_or_else(|| new_id(header.started));
        pack.chapter(&Chapter { header, id, joined: false })?;
        pack.state(&whole, whole.sections()?)?;
        Ok(pack)
    }

    /// Another chapter of a match that was loaded from this file, or that the host has sent (`sent`).
    fn go_on(path: PathBuf, file: File, header: Header, whole: Whole, sent: bool) -> Result<MatchPack> {
        let key = whole.kept.secret.as_ref().map(Secret::key);
        let Found { chapter, mut states, first, damaged, .. } = Found::read(&path, false, key.as_ref())?;
        let mut pack = Self::new(path, file, &header, &whole);
        // (what was a secret once still has its closed parts)
        pack.opener = pack.opener.take().or_else(|| states.opener.clone());
        let end = states.last_readable()?;
        let raw = whole.sections()?;
        let same = file::section(&end.raw, MATCH).is_some() && file::section(&end.raw, MATCH) == file::section(&raw, MATCH);
        let joined = same && damaged.is_none() && chapter.header.rules == header.rules && !header.rules.is_empty() && end.number >= first;
        // A crash leaves less than another state behind the last good one. Everything else stays in another file: this
        // machine may have too little memory for a state, or the file is damaged.
        let (until, behind) = states.all.split_at(end.number + 1);
        let longest = until.iter().map(|s| u64::from(s.place.length)).max().unwrap_or_default();
        if behind.iter().any(|s| s.tick > 0) || pack.file.metadata()?.len() > end.at.after + longest + MUCH {
            let all = pack.set_aside()?;
            log::warn!("{}: what came after tick {} cannot be read; it stays in {}", pack.path.display(), end.at.tick, all.display());
        } else if sent && !joined {
            // (the others have gone back meanwhile, and came to this tick another way)
            _ = pack.set_aside()?;
        }
        pack.cut(end.at.after)?;
        // (when the match began, and where it came from, is still so)
        let Header { started, parent, .. } = chapter.header;
        let header = Header { started, parent, ..header };
        pack.chapter(&Chapter { header, id: chapter.id, joined })?;
        if joined {
            pack.states = states.all[first..=end.number].to_vec();
            pack.begun = pack.states[0].tick;
        }
        (pack.chain, pack.before) = (end.chain, Some(end.raw).filter(|r| r.len() <= KEPT));
        pack.state(&whole, raw)?;
        Ok(pack)
    }

    /// Puts a part at the end of the file, and says where it is.
    fn put(&mut self, kind: u8, content: &[u8]) -> Result<Place> {
        let at = self.file.stream_position()?;
        self.file.write_all(&file::part(kind, content)?)?;
        Ok(Place { kind, at, length: content.len() as u32, closed: false })
    }

    /// Nobody may look into the file.
    fn is_closed(&self) -> bool {
        self.opener.as_ref().is_some_and(|o| !o.open)
    }

    /// The same for what only those in the match may know.
    fn hide(&mut self, kind: u8, content: &[u8]) -> Result<Place> {
        let Some(opener) = self.opener.as_ref().filter(|o| !o.open) else { return self.put(kind, content) };
        let closed = opener.close(kind, content);
        Ok(Place { kind, closed: true, ..self.put(CLOSED, &closed)? })
    }

    /// The shares that were given away, and the key if it is for everybody. (What comes after the last state is written anew
    /// again and again.)
    fn write_keys(&mut self) -> Result<()> {
        let Some(Opener { lock, open, .. }) = &self.opener else { return Ok(()) };
        let lock = lock.teams.iter().any(|t| t.given.is_some()).then(|| serde_json::to_vec(lock)).transpose()?;
        let key = self.opener.as_ref().filter(|_| *open).map(|o| serde_json::to_vec(o.key())).transpose()?;
        for (kind, content) in lock.map(|l| (file::LOCK, l)).into_iter().chain(key.map(|k| (KEY, k))) {
            self.put(kind, &content)?;
        }
        Ok(())
    }

    fn cut(&mut self, at: u64) -> Result<()> {
        self.file.set_len(at)?;
        self.file.seek(SeekFrom::Start(at))?;
        Ok(())
    }

    fn chapter(&mut self, chapter: &Chapter) -> Result<()> {
        self.put(CHAPTER, &serde_json::to_vec(chapter)?)?;
        let lock = self.opener.as_ref().map(|o| serde_json::to_vec(&o.lock)).transpose()?;
        lock.map_or(Ok(()), |l| self.put(file::LOCK, &l).map(drop))
    }

    fn write_note(&mut self) -> Result<Place> {
        let note = if self.is_closed() { serde_json::to_vec(&self.note.outside())? } else { serde_json::to_vec(&self.note)? };
        self.put(NOTE, &note)
    }

    /// All of the match, behind everything that happened before.
    fn state(&mut self, whole: &Whole, raw: Vec<u8>) -> Result<()> {
        let tick = whole.kept.game.tick();
        let before = self.before.take().filter(|_| self.chain < CHAIN);
        let packed = file::pack_state(tick, &raw, before.as_deref())?;
        self.chain = if before.is_some() { self.chain + 1 } else { 1 };
        let place = self.hide(STATE, &packed)?;
        self.note = whole.note();
        let after = self.write_note()?.end();
        self.write_keys()?;
        // (the system may keep it in its memory until then)
        self.file.sync_data()?;
        self.states.push(StateAt { tick, needs: before.is_some(), place, after });
        self.before = Some(raw).filter(|r| r.len() <= KEPT);
        (self.last, self.small_from) = (tick, tick);
        savegame::has_written();
        Ok(())
    }

    /// What is not in the file yet.
    fn flush(&mut self) -> Result<()> {
        if self.last > self.small_from {
            let turns = Turns { first: self.small_from + 1, last: self.last, records: std::mem::take(&mut self.small) };
            self.hide(TURNS, &turns.pack(false)?)?;
            self.since.extend(turns.records);
            self.small_from = self.last;
        }
        Ok(())
    }

    /// What has been played stays in a file of its own, as the match goes another way from now on.
    fn set_aside(&mut self) -> Result<PathBuf> {
        copy(&self.path, &self.path)
    }
}

impl Pack for MatchPack {
    fn tick(&mut self, t: Tick) -> Result<()> {
        let tick = u32::try_from(t.tick)?;
        self.last = tick;
        if !t.orders.is_empty() {
            file::record(&mut self.small, tick, ORDERS, &t.orders);
        }
        if let Some(c) = t.checksum {
            file::record(&mut self.small, tick, CHECKSUM, &c.to_le_bytes());
            self.flush()?;
        }
        if let Some(marks) = t.marks {
            self.flush()?;
            let (cheated, debug) = marks.split_first().context("no marks")?;
            (self.note.head.cheated, self.note.debug) = (*cheated != 0, debug.to_vec());
            if !self.is_closed() {
                self.write_note()?;
            }
        }
        Ok(())
    }

    fn whole(&mut self, whole: Whole) -> Result<()> {
        let tick = whole.kept.game.tick();
        let last = self.states.last().context("no state")?;
        if tick == last.tick {
            return Ok(());
        }
        ensure!(tick == self.last, "the match is at tick {tick}, and its file at {}", self.last);
        // (packing takes a while: what is there meanwhile is better than nothing)
        let raw = whole.sections()?;
        let (from, after) = (last.tick, last.after);
        self.since.append(&mut self.small);
        let turns = Turns { first: from + 1, last: tick, records: std::mem::take(&mut self.since) }.pack(true)?;
        self.cut(after)?;
        self.hide(TURNS, &turns)?;
        self.state(&whole, raw)
    }

    fn turn(&mut self, tick: u32, film: &Film) -> Result<()> {
        self.flush()?;
        if seconds(self.last.saturating_sub(tick).into(), &self.rules) > SHORT {
            // (without room for that nothing is cut off: the player hears that nothing is written)
            let path = self.set_aside().context("what was played has to stay")?;
            log::info!("what was played stays in {}", path.display());
        }
        let n = self.states.iter().rposition(|s| s.tick <= tick).context("it begins later")?;
        let at = self.states[n];
        let mut records = Vec::new();
        let mut parts = Parts::new(File::open(&self.path)?)?;
        parts.opens_with(self.opener.clone());
        parts.go_to(at.after);
        'all: while let Some(place) = parts.next_one()? {
            if place.kind != TURNS {
                continue;
            }
            let turns = Turns::unpack(&parts.read(&place)?.context("damaged")?)?;
            for (t, kind, content) in turns.each() {
                if t > tick {
                    break 'all;
                }
                file::record(&mut records, t, kind, content);
            }
        }
        for (t, orders) in film.orders.range(tick.saturating_add(1)..=film.end.max(tick.saturating_add(1))) {
            file::record(&mut records, *t, ORDERS, orders);
        }
        self.states.truncate(n + 1);
        self.cut(at.after)?;
        (self.before, self.since) = (None, Vec::new());
        (self.small, self.small_from, self.last) = (records, at.tick, film.end.max(tick));
        self.flush()?;
        self.write_keys()
    }

    fn keys(&mut self, secret: &Secret) -> Result<()> {
        self.flush()?;
        let closed = self.is_closed();
        // (what has been open stays open)
        let open = secret.open || self.opener.as_ref().is_some_and(|o| o.open);
        let mut opener = Opener::of(secret);
        opener.open = open;
        self.opener = Some(opener);
        self.write_keys()?;
        if closed && open {
            self.write_note()?;
            self.file.sync_data()?;
            savegame::has_written();
        }
        Ok(())
    }

    fn finish(&mut self) -> Result<u64> {
        self.flush()?;
        self.file.sync_data()?;
        savegame::has_written();
        Ok((self.last - self.begun).into())
    }
}

// ------------------------------------------------------------------------ reading

/// The states of a file, unpacked one after the other.
struct States {
    path: PathBuf,
    all: Vec<StateAt>,
    /// The one that was unpacked last, by its number.
    at_hand: Option<(usize, Vec<u8>)>,
    /// If they are those of a secret match.
    opener: Option<Opener>,
}

/// The last state of a file.
struct End {
    number: usize,
    at: StateAt,
    raw: Vec<u8>,
    /// So many need each other up to this one.
    chain: usize,
}

impl States {
    /// The first of those that this one needs. (Nobody has written more of them.)
    fn alone(&self, n: usize) -> Option<usize> {
        (n.saturating_sub(8 * CHAIN)..=n).rev().find(|k| self.all.get(*k).is_some_and(|s| !s.needs))
    }

    /// Everything in a state ([`file::section`]).
    fn raw(&mut self, n: usize) -> Result<&[u8]> {
        let alone = self.alone(n).context("the state before it is missing")?;
        let mut next = match &self.at_hand {
            Some((k, _)) if (alone..=n).contains(k) => k + 1,
            _ => alone,
        };
        let mut parts = Parts::new(File::open(&self.path)?)?;
        parts.opens_with(self.opener.clone());
        while next <= n {
            let place = Some(self.all[next].place).filter(|p| *p != LOST);
            let packed = place.map(|p| parts.read(&p)).transpose()?.flatten().context("a state is damaged")?;
            let before = self.at_hand.take().filter(|(k, _)| k + 1 == next);
            let raw = file::unpack_state(&packed, before.as_ref().map(|b| &b.1[..]))?;
            self.at_hand = Some((next, raw));
            next += 1;
        }
        self.at_hand.as_ref().map(|s| &s.1[..]).context("no state")
    }

    /// The last one, or if that cannot be unpacked the last one that can.
    fn last_readable(&mut self) -> Result<End> {
        let mut why = anyhow::anyhow!("there is no state in it");
        for number in (0..self.all.len()).rev() {
            match self.raw(number).map(<[u8]>::to_vec) {
                Ok(raw) => {
                    let chain = number + 1 - self.alone(number).unwrap_or(number);
                    return Ok(End { number, at: self.all[number], raw, chain });
                }
                Err(e) => why = e,
            }
        }
        Err(why)
    }
}

/// Here is no state.
const LOST: Place = Place { kind: 0, at: 0, length: 0, closed: false };

/// What is in a file.
struct Found {
    /// The last one with a state.
    chapter: Chapter,
    states: States,
    /// The first state of the last run of chapters, and what happened in that.
    first: usize,
    orders: BTreeMap<u32, Vec<u8>>,
    checksums: BTreeMap<u32, u64>,
    /// All orders, unpacked.
    bytes: usize,
    /// A film of it ends here,
    end: u32,
    /// and if a part of it is damaged, before the state with this number. (The states behind that one are as good as
    /// all others.)
    damaged: Option<usize>,
    /// What was played in the end.
    last: u32,
}

impl Found {
    /// `film`: also what was ordered. (Whoever goes on does not need that.) `key`: what the teams of a secret match have put
    /// together; without it only one that is over can be read, else the error is [`Closed`].
    fn read(path: &Path, film: bool, key: Option<&Key>) -> Result<Found> {
        let mut parts = Parts::new(File::open(path)?)?;
        let opener = opener_for(&mut parts, key)?;
        parts.opens_with(opener.clone());
        let states = States { path: path.into(), all: Vec::new(), at_hand: None, opener };
        let (orders, checksums) = (BTreeMap::new(), BTreeMap::new());
        let mut found = Found { chapter: Chapter::default(), states, first: 0, orders, checksums, bytes: 0, end: 0, damaged: None, last: 0 };
        // (a chapter has begun with its first state: before that, a crash may have come in between)
        let (mut next, mut begun) = (None::<Chapter>, false);
        // (so many damaged parts may have been states since the last one: a state has its note behind it, so none is
        // right beside another)
        let (mut kind_before, mut good, mut lost) = (0, true, 0);
        while let Some(place) = parts.next_one()? {
            let good_before = good;
            let content = parts.read(&place)?;
            good = match (place.kind, &content) {
                (_, None) => false,
                (CHAPTER, Some(c)) => {
                    next = Some(serde_json::from_slice(c).context("who plays is not readable")?);
                    true
                }
                (STATE, Some(c)) => match file::about_state(c) {
                    Some((tick, needs)) => {
                        if std::mem::take(&mut lost) > u32::from(!good_before) {
                            // (or this one would take another one for the one before it)
                            found.states.all.push(StateAt { tick: 0, needs: false, place: LOST, after: place.at });
                        }
                        begun |= next.is_some();
                        next.take().into_iter().for_each(|c| found.begin(c));
                        found.states.all.push(StateAt { tick, needs, place, after: place.end() });
                        found.comes_to(tick);
                        true
                    }
                    None => false,
                },
                (TURNS, Some(c)) => found.turns(c, film),
                (NOTE, Some(_)) => {
                    if let Some(state) = found.states.all.last_mut().filter(|_| kind_before == STATE) {
                        state.after = place.end();
                    }
                    true
                }
                _ => true,
            };
            if !good {
                found.damaged.get_or_insert(found.states.all.len());
                lost += u32::from(kind_before != STATE);
            }
            kind_before = if good { place.kind } else { 0 };
        }
        ensure!(begun, "there is no match in it");
        Ok(found)
    }

    fn begin(&mut self, chapter: Chapter) {
        if !chapter.joined {
            (self.first, self.bytes, self.end, self.damaged, self.last) = (self.states.all.len(), 0, 0, None, 0);
            self.orders.clear();
            self.checksums.clear();
        }
        self.chapter = chapter;
    }

    fn comes_to(&mut self, tick: u32) {
        self.last = self.last.max(tick);
        if self.damaged.is_none() {
            self.end = self.end.max(tick);
        }
    }

    /// False: they are damaged.
    fn turns(&mut self, content: &[u8], film: bool) -> bool {
        let Some(last) = Turns::last_of(content) else { return false };
        if film && self.damaged.is_none() {
            let Ok(turns) = Turns::unpack(content) else { return false };
            self.bytes += turns.records.len();
            if self.bytes > file::LONGEST {
                return false;
            }
            for (tick, kind, content) in turns.each() {
                match (kind, content.first_chunk::<8>()) {
                    (ORDERS, _) => _ = self.orders.insert(tick, content.to_vec()),
                    (CHECKSUM, Some(sum)) => _ = self.checksums.insert(tick, u64::from_le_bytes(*sum)),
                    _ => {}
                }
            }
        }
        self.comes_to(last);
        true
    }
}

/// To be watched.
pub(super) fn open(path: &Path) -> Result<Recording> {
    open_with(path, None)
}

/// The same with the key of a secret match.
pub(crate) fn open_with(path: &Path, key: Option<&Key>) -> Result<Recording> {
    settled(path);
    let Found { chapter, mut states, first, orders, checksums, end, damaged, .. } = Found::read(path, true, key)?;
    let to = damaged.unwrap_or(states.all.len());
    ensure!(first < to, "the beginning of the match is damaged");
    let start = states.all[first].tick;
    let begin = file::section(states.raw(first)?, MATCH).map(compress).context("the match is missing")?;
    // (where a chapter begins there are two of the same tick)
    let at: BTreeMap<u32, usize> = states.all[..to].iter().enumerate().skip(first).map(|(n, s)| (s.tick, n)).collect();
    let ticks: Vec<u32> = at.keys().copied().filter(|t| *t > start).collect();
    let states = Mutex::new(states);
    let shelf = Shelf::of(SHELF, &ticks, move |tick| {
        let mut states = states.lock().unwrap_or_else(|e| e.into_inner());
        let state = states.raw(*at.get(&tick)?).map_err(|e| log::warn!("the state of tick {tick}: {e:#}")).ok()?;
        // (it is only for this machine and for a while)
        file::section(state, MATCH).map(|m| miniz_oxide::deflate::compress_to_vec(m, 1))
    });
    let film = Film { head: Vec::new(), start, end, first: begin, orders, checksums, states: ticks };
    Recording::new(chapter.header, Some(chapter.id), film, shelf)
}

/// The files that could not be loaded since the program was started.
static BROKEN: Mutex<BTreeSet<PathBuf>> = Mutex::new(BTreeSet::new());

/// Whether nobody could go on with this match. (What it has saved by itself is worth something then.)
pub fn is_broken(path: &Path) -> bool {
    BROKEN.lock().unwrap_or_else(|e| e.into_inner()).contains(path)
}

/// To go on with: from its last whole state, with the seats if others take part.
pub(crate) fn load(path: &Path) -> Result<(Loaded, Option<Roster>)> {
    load_with(path, None)
}

/// The same, where its teams may have put a key together.
pub(crate) fn load_with(path: &Path, key: Option<&Key>) -> Result<(Loaded, Option<Roster>)> {
    let done = last_state(path, key);
    if done.as_ref().is_err_and(|e| e.is::<Closed>()) {
        // (there is nothing wrong with it)
        return done;
    }
    let mut broken = BROKEN.lock().unwrap_or_else(|e| e.into_inner());
    let changed = if done.is_ok() { broken.remove(path) } else { broken.insert(path.into()) };
    if changed {
        // (the lists are others then)
        savegame::has_written();
    }
    done
}

fn last_state(path: &Path, key: Option<&Key>) -> Result<(Loaded, Option<Roster>)> {
    settled(path);
    let Found { chapter, mut states, last, .. } = Found::read(path, false, key)?;
    let header = &chapter.header;
    let book = rulebook(header)?;
    let mut loaded = None;
    for n in (0..states.all.len()).rev() {
        let found = states.raw(n).and_then(|raw| {
            let game = file::section(raw, MATCH).context("the match is missing")?;
            let game = Match::from_bytes(game, &book).map_err(|e| anyhow::anyhow!("{e} (written by version {})", header.version))?;
            Ok((game, raw))
        });
        match found {
            Ok((game, raw)) => {
                let section = |tag| file::section(raw, tag);
                let crew = section(CREW).map(Crew::from_bytes).unwrap_or_default();
                let mut desk: Desk = section(DESK).and_then(|d| serde_json::from_slice(d).ok()).unwrap_or_default();
                desk.curves = section(CURVES).unwrap_or_default().to_vec();
                let roster = section(ROSTER).map(savegame::roster_of).transpose()?;
                loaded = Some((game, crew, desk, roster));
                break;
            }
            // (the one before it is still better than none)
            Err(e) if n > 0 => log::warn!("{}: {e:#}", path.display()),
            Err(e) => return Err(e),
        }
    }
    let (mut game, crew, desk, roster) = loaded.context("there is no match in it")?;
    let ours = header.is_ours();
    if !ours && let Some(g) = game.s4_mut() {
        g.script_loaded_from_save();
    }
    savegame::right_table(&mut game, desk.mission.is_some())?;
    let notice = onward::notice((!ours).then_some(&header.version), seconds(last.saturating_sub(game.tick()).into(), &header.rules));
    // (the savegame of a secret match is none that goes on)
    let goes_on = states.opener.is_none() || !chapter.id.is_empty();
    let file = goes_on.then(|| path.to_path_buf());
    Ok((Loaded { game, crew, texture_set: header.texture_set, desk, notice, file }, roster))
}

/// What lists show of a file, read without the rest.
#[derive(Clone, Debug, Default)]
pub struct Glance {
    pub chapter: Chapter,
    pub note: Note,
    /// Of a secret match.
    pub lock: Option<Lock>,
    /// It opens only when all teams are there.
    pub closed: bool,
}

pub fn glance(path: &Path) -> Option<Glance> {
    let mut parts = Parts::new(File::open(path).ok()?).ok()?;
    let (mut chapters, mut notes, mut locks, mut keys) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    while let Ok(Some(place)) = parts.next_one() {
        match place.kind {
            _ if place.closed => {}
            CHAPTER => chapters.push(place),
            NOTE => notes.push(place),
            file::LOCK => locks.push(place),
            KEY => keys.push(place),
            _ => {}
        }
    }
    let lock: Option<Lock> = last_of(&mut parts, &locks);
    let closed = lock.as_ref().is_some_and(|l| key_for(&mut parts, l, &keys).is_none());
    Some(Glance { chapter: last_of(&mut parts, &chapters)?, note: last_of(&mut parts, &notes)?, lock, closed })
}

/// Whether there is not one state in a file that was begun here. (A disk that does not answer says nothing about it.)
pub(super) fn is_bare(path: &Path) -> bool {
    let look = || -> Result<bool> {
        let file = File::open(path)?;
        if file.metadata()?.len() <= file::MAGIC.len() as u64 {
            return Ok(true);
        }
        let mut parts = Parts::new(file)?;
        while let Some(place) = parts.next_one()? {
            if place.kind == STATE {
                return Ok(false);
            }
        }
        Ok(true)
    };
    look().unwrap_or_default()
}

fn last_of<T: DeserializeOwned>(parts: &mut Parts<File>, places: &[Place]) -> Option<T> {
    places.iter().rev().find_map(|p| serde_json::from_slice(&parts.read(p).ok()??).ok())
}

/// Whether others take part in the match of this file.
pub fn is_network(path: &Path) -> bool {
    let first = || -> Result<bool> {
        let mut parts = Parts::new(File::open(path)?)?;
        let place = parts.next_one()?.filter(|p| p.kind == CHAPTER).context("no chapter")?;
        let chapter: Chapter = serde_json::from_slice(&parts.read(&place)?.context("damaged")?)?;
        Ok(chapter.header.multiplayer)
    };
    first().unwrap_or_default()
}

/// What a match is called: the end of its file's name, or all of it if somebody has called the file otherwise.
pub fn name_of(path: &Path) -> Option<String> {
    let name = super::parse_name(path).map_or_else(|| path.file_stem().unwrap_or_default().to_string_lossy().into_owned(), |n| n.3);
    Some(name).filter(|n| !n.is_empty())
}

/// A file of a match, for the lists.
#[derive(Clone, Debug)]
pub struct Listed {
    pub path: PathBuf,
    pub name: String,
    pub about: Glance,
    /// There is another one of the same match, and that was played later.
    pub older: bool,
    /// The match is a favourite, whichever of its files says so.
    pub kept: bool,
}

impl Listed {
    /// Played time.
    pub fn seconds(&self) -> u64 {
        self.about.note.head.seconds.into()
    }

    /// The same for all files of a match.
    pub(crate) fn of(&self) -> String {
        let id = &self.about.chapter.id;
        if id.is_empty() { self.path.display().to_string() } else { id.clone() }
    }

    /// When the match began, and when it was played last, in seconds since 1970.
    pub fn played(&self) -> (i64, i64) {
        let Chapter { header, id, .. } = &self.about.chapter;
        (began(id).unwrap_or(header.started), self.about.note.written / 1000)
    }

    /// As recordings are listed.
    pub(super) fn entry(&self) -> Entry {
        let Glance { chapter: Chapter { header, .. }, note, closed, .. } = &self.about;
        let seconds = self.seconds();
        Entry {
            path: self.path.clone(),
            name: self.name.clone(),
            map: note.head.map.clone(),
            multiplayer: header.multiplayer,
            started: self.played().1,
            players: header.people(&note.debug),
            seconds,
            games: note.head.listed_under(),
            needs: (!header.is_ours()).then(|| header.version.clone()),
            parent: header.came_from(),
            cheated: note.head.cheated,
            kept: self.kept,
            secret: *closed,
        }
    }
}

/// The matches in this folder that somebody has played, the last ones first.
pub fn list_in(folder: &Path) -> Vec<Listed> {
    let mut all = all_in(folder);
    all.retain(|l| l.seconds() > 0);
    all
}

pub(super) fn all_in(folder: &Path) -> Vec<Listed> {
    let files = std::fs::read_dir(folder).into_iter().flatten().flatten().map(|e| e.path());
    let ours = files.filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case(EXTENSION)));
    let one = |path: PathBuf| {
        let about = glance(&path)?;
        let name = name_of(&path).unwrap_or_else(|| about.note.head.map.clone());
        Some(Listed { path, name, about, older: false, kept: false })
    };
    let mut all: Vec<Listed> = ours.filter_map(one).collect();
    all.sort_by_key(|l| std::cmp::Reverse(l.about.note.written));
    let kept: BTreeSet<String> = all.iter().filter(|l| super::is_kept(&l.path)).map(Listed::of).collect();
    let mut seen = BTreeSet::new();
    for l in &mut all {
        let of = l.of();
        (l.kept, l.older) = (kept.contains(&of), !seen.insert(of));
    }
    all
}

pub fn list() -> Vec<Listed> {
    list_in(&folder())
}

// --------------------------------------------------------------- what the player does

fn taken(path: &Path) -> Result<Open> {
    Open::of(path).with_context(|| tr!("match-is-open"))
}

/// Deletes the file of a match, unless somebody plays it.
pub fn delete(path: &Path) -> Result<()> {
    settled(path);
    remove(path)
}

/// The same at once, also where somebody waits for this thread.
pub(super) fn remove(path: &Path) -> Result<()> {
    let _open = taken(path)?;
    std::fs::remove_file(path).with_context(|| path.display().to_string())?;
    super::mark(path, false)
}

/// The beginning of the file's name (when, which kind) stays: others know it by that.
pub fn rename(path: &Path, name: &str) -> Result<()> {
    settled(path);
    let _open = taken(path)?;
    let stem = path.file_stem().unwrap_or_default().to_string_lossy();
    let head = match super::parse_name(path) {
        Some(_) => stem.splitn(3, '-').take(2).collect::<Vec<_>>().join("-"),
        // (somebody has called it otherwise)
        None => format!("{}-sp0", glance(path).map_or(0, |g| g.chapter.header.started)),
    };
    let name = savegame::clean(name).unwrap_or_else(|| "game".into());
    let new = path.with_file_name(format!("{head}-{name}.{EXTENSION}"));
    if new == path {
        return Ok(());
    }
    ensure!(!new.exists(), "{}", tr!("save-exists", name = name.as_str()));
    let kept = super::is_kept(path);
    std::fs::rename(path, &new).with_context(|| path.display().to_string())?;
    super::mark(path, false)?;
    super::mark(&new, kept)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::super::onward::tests::{meadow, meadow_of};
    use super::super::{KEYFRAME_TICKS, Recorder, SeatInfo};
    use super::*;
    use wusel_net::keys::Bunch;

    /// A folder that goes at the end.
    pub(crate) struct Folder(pub PathBuf);

    impl Folder {
        pub(crate) fn new(name: &str) -> Folder {
            let folder = std::env::temp_dir().join(format!("wusel-matches-{name}-{}", std::process::id()));
            _ = std::fs::remove_dir_all(&folder);
            Folder(folder)
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            _ = std::fs::remove_dir_all(&self.0);
        }
    }

    pub(crate) fn whole(game: &Match) -> Whole {
        let mut whole = Whole::bare(Arc::new(game.clone()), 0, "Meadow");
        whole.desk.people = vec![(1, "Ann".into())];
        whole.desk.curves = vec![1, 2, 3];
        whole
    }

    fn start(folder: &Path, from: Option<PathBuf>, game: &Match) -> Recorder {
        let seats: [SeatInfo; 2] = [(1, Some("Ann".to_owned()), false), (2, None, true)];
        Recorder::in_folder(folder, from, Header::of(game, false, 0, "Meadow", &seats), whole(game)).unwrap()
    }

    /// Goes on for so many ticks, with a state whenever one is due.
    fn play(rec: &mut Recorder, game: &mut Match, ticks: u64) {
        for _ in 0..ticks {
            game.step(&[]);
            rec.tick(&[], game);
            rec.settle();
            if rec.wants(game.tick()) {
                rec.whole(whole(game));
            }
        }
    }

    /// To the end of what a recording shows.
    fn watched(r: &Recording) -> Match {
        let mut game = r.film.begin(&Default::default()).unwrap();
        assert_eq!(game.tick(), r.film.start);
        while r.film.step(&mut game) {
            assert!(r.film.agrees(&game), "{}", game.tick());
        }
        // and from its states
        for tick in &r.film.states {
            let mut later = r.shelf.match_before(*tick, &Default::default()).unwrap();
            assert_eq!(later.tick(), *tick);
            while r.film.step(&mut later) {}
            assert_eq!(later.state_hash(), game.state_hash());
        }
        game
    }

    /// A match that was played for two states and a while, left without another word, and its file.
    pub(crate) fn played(folder: &Path) -> (Match, Match, PathBuf) {
        let mut game = meadow();
        let mut rec = start(folder, None, &game);
        play(&mut rec, &mut game, 2 * KEYFRAME_TICKS);
        let then = game.clone();
        play(&mut rec, &mut game, 100);
        let path = rec.path.clone();
        drop(rec);
        (then, game, path)
    }

    #[test]
    fn a_match_is_savegame_and_recording_in_one() {
        let folder = Folder::new("one");
        let (then, game, path) = played(&folder.0);
        // as a recording it has everything
        let r = open(&path).unwrap();
        assert!(r.header.is_ours() && r.id.as_deref().is_some_and(is_id));
        assert_eq!((r.film.states.len(), r.film.end), (2, game.tick()));
        assert_eq!(watched(&r).state_hash(), game.state_hash());
        // as a savegame it has the last state
        let (saved, roster) = load(&path).unwrap();
        assert!(roster.is_none());
        assert_eq!((saved.game.tick(), saved.game.state_hash()), (then.tick(), then.state_hash()));
        assert_eq!((saved.people(), &*saved.desk.map, &saved.desk.curves[..]), (vec![(1, "Ann".to_owned())], "Meadow", &[1, 2, 3][..]));
        assert!(saved.notice.is_some());
        // and from there on it is the same match
        let mut again = saved.game;
        (0..100).for_each(|_| again.step(&[]));
        assert_eq!(again.state_hash(), game.state_hash());
        // and in the lists
        let all = list_in(&folder.0);
        assert_eq!((all.len(), &*all[0].name, all[0].older, all[0].seconds()), (1, "Meadow", false, then.seconds()));
        assert!(!is_network(&path) && !is_open(&path) && is_one(&path));
        assert_eq!(std::fs::read_dir(&folder.0).unwrap().count(), 1);
    }

    /// Ann against Cora.
    pub(crate) fn secret() -> Secret {
        Secret::new(vec![(1, vec![(1, "Ann".into())]), (2, vec![(2, "Cora".into())])]).unwrap()
    }

    /// As [`whole`], with these keys.
    pub(crate) fn secretly(game: &Match, secret: &Secret) -> Whole {
        let mut whole = Whole { roster: Some(Roster { token: 77 << 32 | 1, ..Roster::default() }), ..whole(game) };
        whole.kept.secret = Some(secret.clone());
        whole
    }

    pub(crate) fn start_secretly(folder: &Path, from: Option<PathBuf>, game: &Match, secret: &Secret) -> Recorder {
        let seats: [SeatInfo; 2] = [(1, Some("Ann".to_owned()), false), (2, Some("Cora".to_owned()), false)];
        Recorder::in_folder(folder, from, Header::of(game, true, 0, "Meadow", &seats), secretly(game, secret)).unwrap()
    }

    pub(crate) fn play_secretly(rec: &mut Recorder, game: &mut Match, ticks: u64, secret: &Secret) {
        for _ in 0..ticks {
            game.step(&[]);
            rec.tick(&[], game);
            rec.settle();
            if rec.wants(game.tick()) {
                rec.whole(secretly(game, secret));
            }
        }
    }

    /// The kinds of all parts, and whether they are closed.
    fn kinds(path: &Path) -> Vec<(u8, bool)> {
        let mut parts = Parts::new(File::open(path).unwrap()).unwrap();
        std::iter::from_fn(|| parts.next_one().unwrap()).map(|p| (p.kind, p.closed)).collect()
    }

    fn is_closed<T>(r: Result<T>) -> bool {
        r.is_err_and(|e| e.is::<Closed>())
    }

    /// Anybody who plays has the file. If one of them could open it, all others would play against somebody who sees their
    /// towns.
    #[test]
    fn nobody_opens_a_secret_match_alone() {
        let (folder, s) = (Folder::new("secret"), secret());
        let mut game = meadow();
        let mut rec = start_secretly(&folder.0, None, &game, &s);
        play_secretly(&mut rec, &mut game, KEYFRAME_TICKS + 100, &s);
        let path = rec.path.clone();
        drop(rec);
        assert!(kinds(&path).iter().all(|(kind, closed)| *closed == matches!(*kind, STATE | TURNS)), "{:?}", kinds(&path));
        // who plays, where and how long is to be seen, and nothing that says more
        let about = glance(&path).unwrap();
        assert!(about.closed && about.lock.as_ref() == Some(&s.lock) && about.note.beginning.is_empty());
        assert_eq!((&*about.note.head.map, about.note.tick), ("Meadow", meadow().tick() + KEYFRAME_TICKS as u32));
        assert!(is_network(&path) && !is_bare(&path) && list_in(&folder.0).len() == 1);

        // alone there is no way in, neither to play nor to watch; and the file is not called damaged for that
        assert!(is_closed(load(&path)) && is_closed(open(&path)) && !is_broken(&path));
        assert!(is_closed(savegame::load(&path, wusel_match::Rulebook::default())));
        for share in [0, 1] {
            let share = s.share(share).unwrap();
            let mut bunch = Bunch::new(about.lock.clone().unwrap());
            assert!(bunch.add(share) && bunch.key().is_none());
            assert!(is_closed(load_with(&path, Some(share))));
        }
        assert!(is_closed(load_with(&path, Some(&secret().key()))), "that of another match");

        // with one of each team it goes on, in the same file and as the same secret
        let mut bunch = Bunch::new(about.lock.unwrap());
        assert!(bunch.add(s.share(1).unwrap()) && bunch.add(s.share(0).unwrap()));
        let (saved, roster) = load_with(&path, bunch.key().as_ref()).unwrap();
        assert!(roster.is_some() && saved.file.as_ref() == Some(&path));
        let (mut game, again) = (saved.game, bunch.secret().unwrap());
        let mut rec = start_secretly(&folder.0, saved.file, &game, &again);
        assert_eq!(rec.path, path);
        play_secretly(&mut rec, &mut game, KEYFRAME_TICKS + 20, &again);
        rec.whole(secretly(&game, &again));
        drop(rec);
        assert!(is_closed(open(&path)) && glance(&path).unwrap().closed);
        assert_eq!(load_with(&path, Some(&s.key())).unwrap().0.game.state_hash(), game.state_hash());
    }

    /// After the victory everything is for everybody: the whole recording, and every copy that somebody has made before.
    #[test]
    fn the_end_opens_a_secret_match() {
        let (folder, mut s) = (Folder::new("victory"), secret());
        let mut game = meadow();
        let mut rec = start_secretly(&folder.0, None, &game, &s);
        play_secretly(&mut rec, &mut game, KEYFRAME_TICKS + 40, &s);
        // spectators are far behind until then, whatever the room says, and have all of it at once afterwards
        assert_eq!((rec.delay_s(0), rec.delay_s(3600), rec.is_opened()), (crate::replay::LATER, 3600, Some(false)));
        let path = rec.path.clone();
        let save = folder.0.join(format!("autosave.{}", savegame::EXT));
        savegame::save_whole(&save, &secretly(&game, &s)).unwrap();
        let (then, copy) = (game.clone(), folder.0.join(format!("copy.{EXTENSION}")));
        std::fs::copy(&path, &copy).unwrap();
        assert!(is_closed(savegame::load_network(&save, wusel_match::Rulebook::default())) && is_closed(open(&copy)));
        assert_eq!((savegame::kind_of(&save), savegame::head_at(&save).unwrap().map), (Some(savegame::Kind::Network), "Meadow".into()));

        // a team is beaten: its share is in the file, and nobody waits for it from now on
        s.lock.teams[1].given = s.share(1).cloned();
        rec.keys(&s);
        rec.settle();
        play_secretly(&mut rec, &mut game, KEYFRAME_TICKS, &s);
        assert_eq!(Bunch::new(glance(&path).unwrap().lock.unwrap()).missing(), [0]);
        assert!(is_closed(open(&path)));

        // the match is decided, and goes on for whoever wants
        s.open = true;
        rec.keys(&s);
        assert_eq!((rec.delay_s(30), rec.is_opened()), (0, Some(true)));
        play_secretly(&mut rec, &mut game, KEYFRAME_TICKS + 30, &s);
        rec.whole(secretly(&game, &s));
        drop(rec);
        let r = open(&path).unwrap();
        assert_eq!((r.film.start, r.film.end), (meadow().tick(), game.tick()), "it is there from the beginning");
        assert_eq!(watched(&r).state_hash(), game.state_hash());
        let about = glance(&path).unwrap();
        assert!(!about.closed && !about.note.beginning.is_empty());
        assert!(kinds(&path).iter().rev().take_while(|k| k.0 != CHAPTER).any(|k| *k == (STATE, false)));

        // whoever has seen that can open what was saved before
        let (saved, _) = savegame::load_network(&save, wusel_match::Rulebook::default()).unwrap();
        assert_eq!((saved.game.state_hash(), saved.file), (then.state_hash(), None));
        assert!(open(&copy).is_ok() && !glance(&copy).unwrap().closed);

        // and the file still opens after somebody has gone on with it
        let (saved, _) = load(&path).unwrap();
        let mut game = saved.game;
        let mut rec = start(&folder.0, saved.file, &game);
        play(&mut rec, &mut game, 30);
        drop(rec);
        assert!(kinds(&path).iter().any(|k| *k == (KEY, false)));
        assert!(open(&path).is_ok());
    }

    /// A crash may come at any place of it.
    #[test]
    fn a_secret_match_that_is_cut_off_goes_on_from_its_last_state() {
        let (folder, s) = (Folder::new("secret-cut"), secret());
        let mut game = meadow();
        let mut rec = start_secretly(&folder.0, None, &game, &s);
        play_secretly(&mut rec, &mut game, KEYFRAME_TICKS + 50, &s);
        let path = rec.path.clone();
        drop(rec);
        let bytes = std::fs::read(&path).unwrap();
        let states = Found::read(&path, false, Some(&s.key())).unwrap().states.all;
        assert_eq!(states.len(), 2);
        for (at, wanted) in [(states[1].place.end(), states[1].tick), (states[1].place.end() - 1, states[0].tick), (bytes.len() as u64 - 3, states[1].tick)] {
            std::fs::write(&path, &bytes[..at as usize]).unwrap();
            assert_eq!(load_with(&path, Some(&s.key())).unwrap().0.game.tick(), wanted);
            assert!(is_closed(load(&path)));
        }
    }

    /// Nobody who does not play like that is to find anything new in the files.
    #[test]
    fn ordinary_matches_are_written_as_before() {
        let folder = Folder::new("ordinary");
        let (_, _, path) = played(&folder.0);
        assert!(kinds(&path).iter().all(|(kind, closed)| *kind <= NOTE && !closed));
        let about = glance(&path).unwrap();
        assert!(about.lock.is_none() && !about.closed);
    }

    /// Wherever a crash cuts it off: the match up to the last whole state is there, and nothing falls over.
    #[test]
    fn a_file_that_is_cut_off_goes_on_from_its_last_state() {
        let folder = Folder::new("cut");
        let (_, _, path) = played(&folder.0);
        let bytes = std::fs::read(&path).unwrap();
        let states = Found::read(&path, true, None).unwrap().states.all;
        assert_eq!(states.len(), 3);
        let near = states.iter().flat_map(|s| [s.place.at, s.place.end(), s.after]).flat_map(|at| (at - 2)..(at + 3));
        let all: BTreeSet<usize> = (0..bytes.len()).step_by(bytes.len() / 60).chain(near.map(|n| n as usize)).chain([0, 7, 8, 9, bytes.len()]).collect();
        let cut = folder.0.join("cut.wuselmatch");
        for length in all.into_iter().filter(|n| *n <= bytes.len()) {
            std::fs::write(&cut, &bytes[..length]).unwrap();
            let wanted = states.iter().rev().find(|s| s.place.end() <= length as u64).map(|s| s.tick);
            assert_eq!(load(&cut).ok().map(|l| l.0.game.tick()), wanted, "{length} of {}", bytes.len());
            assert_eq!(open(&cut).is_ok(), wanted.is_some(), "{length}");
            _ = glance(&cut);
        }
        // one byte that is another one: what comes before it is still good, and nothing falls over
        for at in (0..bytes.len()).step_by(bytes.len() / 40) {
            let mut odd = bytes.clone();
            odd[at] ^= 0xff;
            std::fs::write(&cut, &odd).unwrap();
            let least = states.iter().rev().find(|s| s.place.end() <= at as u64).map(|s| s.tick);
            assert!(load(&cut).ok().map(|l| l.0.game.tick()) >= least, "byte {at}");
            assert_eq!(open(&cut).is_ok(), least.is_some(), "byte {at}");
        }
    }

    /// A part in the middle is damaged: the match goes on from its last state all the same, and a film of it ends
    /// before that part.
    #[test]
    fn what_comes_after_a_damaged_part_is_still_good() {
        let folder = Folder::new("odd");
        let mut game = meadow();
        let mut rec = start(&folder.0, None, &game);
        // (the one after so many stands alone again)
        play(&mut rec, &mut game, (CHAIN as u64 + 2) * KEYFRAME_TICKS);
        let path = rec.path.clone();
        drop(rec);
        let bytes = std::fs::read(&path).unwrap();
        let states = Found::read(&path, true, None).unwrap().states.all;
        assert!(states[1].needs && !states[CHAIN].needs);
        let end = states.last().unwrap();
        for (at, lost) in [(states[1].place.at + 9, CHAIN - 1), (states[1].after + 9, 0)] {
            let mut odd = bytes.clone();
            odd[at as usize] ^= 0xff;
            std::fs::write(&path, &odd).unwrap();
            let (saved, _) = load(&path).unwrap();
            assert_eq!((saved.game.state_hash(), saved.notice), (game.state_hash(), None));
            // (those that need a damaged state are gone, and no others)
            let mut found = Found::read(&path, false, None).unwrap().states;
            assert_eq!((0..found.all.len()).filter(|n| found.raw(*n).is_err()).count(), lost);
            let film = open(&path).unwrap();
            assert!(film.film.end >= states[0].tick && film.film.end < states[2].tick);
            _ = watched(&film);
            // and nothing of it is lost when the match goes on
            let mut next = saved.game;
            let mut rec = start(&folder.0, saved.file, &next);
            play(&mut rec, &mut next, 50);
            rec.whole(whole(&next));
            drop(rec);
            assert_eq!(std::fs::read(&path).unwrap()[..end.after as usize], odd[..end.after as usize]);
            assert_eq!(load(&path).unwrap().0.game.state_hash(), next.state_hash());
            assert_eq!(open(&path).unwrap().film.start, end.tick);
            assert_eq!(list_in(&folder.0).len(), 1);
        }
        // the last state that can be read here is not the last one: what comes after it stays in another file
        let mut odd = bytes.clone();
        odd[states[CHAIN].place.at as usize + 9] ^= 0xff;
        std::fs::write(&path, &odd).unwrap();
        let (saved, _) = load(&path).unwrap();
        assert!(saved.game.tick() == states[CHAIN - 1].tick && saved.notice.is_some());
        drop(start(&folder.0, saved.file, &saved.game));
        let all = list_in(&folder.0);
        assert_eq!(all.len(), 2);
        assert!(all.iter().any(|l| std::fs::read(&l.path).unwrap() == odd));
    }

    /// The program goes after it has begun another chapter, and before that one has a state.
    #[test]
    fn a_chapter_counts_with_its_first_state() {
        let folder = Folder::new("chapter");
        let (then, _, path) = played(&folder.0);
        of_another_release(&path);
        let before = open(&path).unwrap();
        let (saved, _) = load(&path).unwrap();
        let at = Found::read(&path, true, None).unwrap().states.all.last().unwrap().after as usize;
        drop(start(&folder.0, saved.file, &saved.game));
        let bytes = std::fs::read(&path).unwrap();
        let first = Found::read(&path, true, None).unwrap().states.all.pop().unwrap().place;
        let cut = folder.0.join("cut.wuselmatch");
        let near = (first.at as usize - 2..first.at as usize + 3).chain([first.end() as usize - 1, first.end() as usize, bytes.len()]);
        for length in (at..bytes.len()).step_by((bytes.len() - at) / 20).chain(near) {
            std::fs::write(&cut, &bytes[..length]).unwrap();
            let (saved, _) = load(&cut).unwrap();
            let r = open(&cut).unwrap();
            assert_eq!(saved.game.state_hash(), then.state_hash(), "{length}");
            let begun = length as u64 >= first.end();
            assert_eq!((r.header.is_ours(), r.film.start), (begun, if begun { then.tick() } else { before.film.start }), "{length}");
            // and it goes on
            let id = r.id.clone();
            drop(start(&folder.0, saved.file, &saved.game));
            assert_eq!((load(&cut).unwrap().0.game.state_hash(), open(&cut).unwrap().id), (then.state_hash(), id));
        }
    }

    /// Its name, the star and the file itself, as long as nobody plays it.
    #[test]
    fn a_match_gets_another_name() {
        let folder = Folder::new("name");
        let (_, _, path) = played(&folder.0);
        super::super::mark(&path, true).unwrap();
        rename(&path, "Spring: 2 / 3").unwrap();
        let all = list_in(&folder.0);
        assert_eq!((all.len(), &*all[0].name), (1, "Spring_ 2 _ 3"));
        let new = all[0].path.clone();
        // (by this others know it)
        let head = |p: &Path| p.file_stem().unwrap().to_string_lossy().splitn(3, '-').take(2).collect::<Vec<_>>().join("-");
        assert!(!path.exists() && super::super::is_kept(&new) && head(&new) == head(&path));
        rename(&new, "Spring: 2 / 3").unwrap();
        // one that somebody has called otherwise, and a name that is taken
        let own = folder.0.join("holiday.wuselmatch");
        std::fs::copy(&new, &own).unwrap();
        assert_eq!(name_of(&own).as_deref(), Some("holiday"));
        rename(&own, "Holiday").unwrap();
        let (own, _) = list_in(&folder.0).into_iter().map(|l| (l.path, l.name)).find(|l| l.1 == "Holiday").unwrap();
        assert!(load(&own).is_ok());
        let other = new.with_file_name(format!("{}-Autumn.{EXTENSION}", head(&new)));
        std::fs::copy(&new, &other).unwrap();
        assert!(rename(&new, "Autumn").is_err() && new.exists());
        // nobody takes it away from whoever plays it
        let open = Open::of(&new).unwrap();
        assert!(rename(&new, "Winter").is_err() && delete(&new).is_err() && new.exists());
        drop(open);
        delete(&new).unwrap();
        assert!(!new.exists() && !super::super::is_kept(&new));
    }

    /// The same file as a release with other rules has written it.
    fn of_another_release(path: &Path) {
        let bytes = std::fs::read(path).unwrap();
        let mut parts = Parts::new(File::open(path).unwrap()).unwrap();
        let first = parts.next_one().unwrap().unwrap();
        let mut chapter: Chapter = serde_json::from_slice(&parts.read(&first).unwrap().unwrap()).unwrap();
        (chapter.header.version, chapter.header.rules) = ("0.4.7".into(), "s2-0000".into());
        let chapter = file::part(CHAPTER, &serde_json::to_vec(&chapter).unwrap()).unwrap();
        std::fs::write(path, [file::MAGIC, &chapter[..], &bytes[first.end() as usize..]].concat()).unwrap();
    }

    /// The file goes on with the match, as long as the rules are the same as one film.
    #[test]
    fn a_match_goes_on_in_its_file() {
        for ours in [true, false] {
            let folder = Folder::new(if ours { "on" } else { "other" });
            let (then, _, path) = played(&folder.0);
            if !ours {
                of_another_release(&path);
            }
            let before = open(&path).unwrap();
            assert_eq!(before.header.is_ours(), ours);
            let (saved, _) = load(&path).unwrap();
            assert_eq!(saved.notice.unwrap().contains("0.4.7"), !ours);
            let mut game = saved.game;
            let mut rec = start(&folder.0, saved.file, &game);
            assert_eq!(rec.path, path);
            // (while it is written nobody else takes the file)
            assert!(is_open(&path) && Open::of(&path).is_none());
            play(&mut rec, &mut game, KEYFRAME_TICKS + 50);
            rec.whole(whole(&game));
            drop(rec);
            let r = open(&path).unwrap();
            assert!(r.header.is_ours());
            let start = if ours { before.film.start } else { then.tick() };
            assert_eq!((r.film.start, r.film.end, r.id.clone()), (start, game.tick(), before.id.clone()));
            assert_eq!(watched(&r).state_hash(), game.state_hash());
            let (end, _) = load(&path).unwrap();
            assert_eq!((end.game.state_hash(), end.notice), (game.state_hash(), None));
            assert_eq!(list_in(&folder.0).len(), 1);
        }
    }

    /// Whoever goes back and then on has both: how it went first, and the match as it goes on.
    #[test]
    fn going_back_keeps_what_was_played() {
        let folder = Folder::new("back");
        let mut game = meadow();
        let mut rec = start(&folder.0, None, &game);
        play(&mut rec, &mut game, KEYFRAME_TICKS + 30);
        let then = game.clone();
        play(&mut rec, &mut game, KEYFRAME_TICKS);
        let old = game;
        // (nobody had ordered anything)
        let film = Arc::new(Film { start: then.tick(), end: then.tick(), ..Film::default() });
        assert!(rec.turn(then.tick(), &film));
        rec.settle();
        assert!(rec.wants(then.tick()));
        let mut game = then.clone();
        rec.whole(whole(&game));
        play(&mut rec, &mut game, 77);
        rec.whole(whole(&game));
        let path = rec.path.clone();
        drop(rec);
        assert_eq!(watched(&open(&path).unwrap()).state_hash(), game.state_hash());
        let all = list_in(&folder.0);
        assert_eq!(all.iter().map(|l| l.older).collect::<Vec<_>>(), [false, true]);
        assert_eq!((&all[0].path, &*all[1].name), (&path, "Meadow (2)"));
        assert_eq!(all[0].about.chapter.id, all[1].about.chapter.id);
        assert_eq!(watched(&open(&all[1].path).unwrap()).state_hash(), old.state_hash());
        // a favourite is one with all that was played of it
        super::super::mark(&all[1].path, true).unwrap();
        assert!(list_in(&folder.0).iter().all(|l| l.kept));
        // and in the list of recordings there are both
        let entries: Vec<Entry> = list_in(&folder.0).iter().map(Listed::entry).collect();
        assert_eq!(entries.iter().map(|e| (&*e.name, &*e.map, e.kept)).collect::<Vec<_>>(), [("Meadow", "Meadow", true), ("Meadow (2)", "Meadow", true)]);
        assert_eq!((&entries[0].players[..], &entries[0].needs, entries[0].multiplayer), (&["Ann".to_owned()][..], &None, false));
    }

    /// One of another build's or a friend's stays as it is, and the match goes on in a copy of it among ours.
    #[test]
    fn nobody_writes_to_the_file_of_others() {
        let (theirs, ours) = (Folder::new("theirs"), Folder::new("ours"));
        let (_, _, path) = played(&theirs.0);
        let before = std::fs::read(&path).unwrap();
        let (saved, _) = load(&path).unwrap();
        let mut game = saved.game;
        let mut rec = start(&ours.0, saved.file, &game);
        assert!(rec.path.starts_with(&ours.0) && rec.path.file_name() == path.file_name());
        play(&mut rec, &mut game, 50);
        rec.whole(whole(&game));
        let own = rec.path.clone();
        drop(rec);
        assert_eq!(std::fs::read(&path).unwrap(), before);
        assert_eq!((list_in(&theirs.0).len(), list_in(&ours.0).len()), (1, 1));
        assert_eq!(load(&own).unwrap().0.game.state_hash(), game.state_hash());
        assert_eq!(glance(&own).unwrap().chapter.id, glance(&path).unwrap().chapter.id);
    }

    /// Where the end of the program has cut a copy off there is no match, and what there is of it goes a day later.
    #[test]
    fn half_a_copy_is_no_match() {
        let folder = Folder::new("half");
        let (_, _, path) = played(&folder.0);
        let bytes = std::fs::read(&path).unwrap();
        let all = copy(&path, &path).unwrap();
        assert!(all != path && std::fs::read(&all).unwrap() == bytes);
        let half = folder.0.join(format!("half.{EXTENSION}"));
        std::fs::write(&half, [&HALF[..], &bytes[HALF.len()..]].concat()).unwrap();
        assert!(!is_one(&half) && glance(&half).is_none() && list_in(&folder.0).iter().all(|l| l.path != half));
        // (somebody may be copying it now)
        drop_halves(&folder.0, now() - 60_000);
        assert!(half.exists());
        drop_halves(&folder.0, now() + 60_000);
        assert!(!half.exists() && path.exists() && all.exists());
    }

    /// Whoever could not go on with a match finds what it has saved by itself.
    #[test]
    fn a_broken_file_is_known_from_then_on() {
        let folder = Folder::new("broken");
        let (_, _, path) = played(&folder.0);
        let whole = std::fs::read(&path).unwrap();
        let first = Found::read(&path, true, None).unwrap().states.all[0].place;
        std::fs::write(&path, &whole[..first.at as usize]).unwrap();
        assert!(!is_broken(&path) && load(&path).is_err() && is_broken(&path) && is_bare(&path));
        std::fs::write(&path, &whole).unwrap();
        assert!(load(&path).is_ok() && !is_broken(&path));
        // (only what has never had a state is thrown away)
        assert!(!is_bare(&path) && !is_bare(&folder.0) && !is_bare(&folder.0.join("gone.wuselmatch")));
    }

    /// The host has sent the match anew: the same file goes on from there, and is watched from there.
    #[test]
    fn a_match_that_was_sent_anew_stays_in_its_file() {
        let folder = Folder::new("anew");
        let mut game = meadow();
        let mut rec = start(&folder.0, None, &game);
        play(&mut rec, &mut game, 40);
        (0..500).for_each(|_| game.step(&[]));
        rec.replaced(whole(&game));
        let sent = game.tick();
        play(&mut rec, &mut game, 60);
        // (whoever goes on with a match they have just left waits until it is written)
        let path = rec.path.clone();
        rec.let_go();
        let r = open(&path).unwrap();
        assert_eq!((r.film.start, r.film.end), (sent, game.tick()));
        assert_eq!(watched(&r).state_hash(), game.state_hash());
        assert_eq!(load(&path).unwrap().0.game.tick(), sent);
        assert_eq!(list_in(&folder.0).len(), 1);
    }

    /// The seats of a match with others are in it, and somebody has to host it again.
    #[test]
    fn a_match_with_others_has_its_seats() {
        let folder = Folder::new("others");
        let game = meadow();
        let roster = Roster { token: 77, host: 1, host_identity: Some("ann".into()), ..Roster::default() };
        let seats: [SeatInfo; 1] = [(1, Some("Ann".to_owned()), false)];
        let of_it = Whole { roster: Some(roster.clone()), ..whole(&game) };
        let rec = Recorder::in_folder(&folder.0, None, Header::of(&game, true, 0, "Meadow", &seats), of_it).unwrap();
        let path = rec.path.clone();
        drop(rec);
        assert_eq!(savegame::kind_of(&path), Some(savegame::Kind::Network));
        assert_eq!(savegame::network_host(&path).unwrap().as_deref(), Some("ann"));
        assert_eq!(savegame::load_network(&path, wusel_match::Rulebook::default()).unwrap().1, roster);
        assert_eq!(savegame::head_at(&path).unwrap().map, "Meadow");
    }
    /// A guest has loaded nothing, and the host sends the match: it is the one of last time all the same.
    #[test]
    fn a_guest_goes_on_with_the_match_of_last_time() {
        let folder = Folder::new("guest");
        let of_it = |game: &Match, token: u64| Whole { roster: Some(Roster { token, ..Roster::default() }), ..whole(game) };
        let begin = |game: &Match, token: u64| Recorder::in_folder(&folder.0, None, Header::of(game, true, 0, "Meadow", &[]), of_it(game, token)).unwrap();
        let id = |path: &Path| glance(path).unwrap().chapter.id;
        // (every time it is hosted again the second half is another one)
        let [first, again, later, other]: [u64; 4] = [77 << 32 | 1, 77 << 32 | 5, 77 << 32 | 3, 78 << 32 | 1];
        let mut game = meadow();
        let started = game.tick();
        let mut rec = begin(&game, first);
        play(&mut rec, &mut game, 400);
        rec.whole(of_it(&game, first));
        let path = rec.path.clone();
        // as long as it is played, a second program here takes it for another one
        let second = begin(&game, first);
        let theirs = second.path.clone();
        drop((rec, second));
        assert_ne!(id(&theirs), id(&path));
        std::fs::remove_file(&theirs).unwrap();
        // from where it ended: one file, and one film
        let mut rec = begin(&game, again);
        assert_eq!(rec.path, path);
        play(&mut rec, &mut game, 50);
        let end = game.tick();
        rec.let_go();
        // the others have played on meanwhile: nothing of the film is lost, and the match is listed once. (Whoever comes again
        // at once waits for what is still being written.)
        (0..300).for_each(|_| game.step(&[]));
        let rec = begin(&game, later);
        let anew = rec.path.clone();
        drop(rec);
        assert!(anew != path && id(&anew) == id(&path));
        assert_eq!((open(&path).unwrap().film.start, open(&path).unwrap().film.end), (started, end));
        assert_eq!(list_in(&folder.0).iter().filter(|l| !l.older).count(), 1);
        // another match with others is another one
        let rec = begin(&game, other);
        let theirs = rec.path.clone();
        drop(rec);
        assert_ne!(id(&theirs), id(&path));
        // and so is one on another map, even if its host says the number of this one
        let mut large = meadow_of(96);
        (0..400).for_each(|_| large.step(&[]));
        let rec = begin(&large, later);
        let theirs = rec.path.clone();
        drop(rec);
        assert_ne!(id(&theirs), id(&path));
    }

    #[test]
    fn a_match_is_known_by_its_beginning() {
        let mut game = meadow();
        let mut before = beginning(&game);
        assert!(!before.is_empty());
        // it only grows, and not for ever
        for _ in 0..BEGINNING + 2 {
            (0..60 * game.beat().per_second()).for_each(|_| game.step(&[]));
            let now = beginning(&game);
            assert!(now.starts_with(&before) && began_alike(&now, &before) && began_alike(&before, &now));
            before = now;
        }
        assert_eq!(before.len(), 1 + BEGINNING as usize);
        // a savegame keeps it
        let loaded = Match::from_bytes(&game.to_bytes(), &game.book()).unwrap();
        assert_eq!(beginning(&loaded), before);
        // (another map, another course, and a file that says nothing)
        assert!(!began_alike(&beginning(&meadow_of(96)), &before));
        let mut other = before.clone();
        other[3] ^= 1;
        assert!(!began_alike(&other, &before) && began_alike(&other[..3], &before));
        assert!(!began_alike(&[], &before) && !began_alike(&before, &[]));
    }
}
