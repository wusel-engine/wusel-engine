//! Replays: every game (single player, host and guest of a network game) is
//! recorded as its lockstep command stream; the viewer plays one back with
//! speed control and jumps, and a game can be played on from any moment.
//!
//! What a replay holds: keyframes (the whole simulation state, the same
//! state network resyncs send; it refers to the player's data only by
//! ids), per tick the commands of that tick in their exact order (the
//! order across players matters to the simulation), and a checksum every
//! second. Player names only go into the header.
//!
//! Where replays live and how their files look is the `Store`'s business:
//! the engine's own format (`FileStore`, below) unless the platform brings
//! its own (`Platform::replays`, which may also stream a game to
//! spectators: `Source`).
//!
//! A [`Recording`] is what a store gives to the [`Viewer`]. How it is played, alone or by several
//! people in a room, is in `wusel_net::show`.

use wusel_game::beat::Beat;
use crate::rooms::Room;
use crate::secret::{self, Still};
use crate::session::Session;
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io::{Read, Seek, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use wusel_game::game::BEAT;
use wusel_game::rules::Rules as Rules4;
use std::time::Duration;
use wusel_input::action::Action;
use wusel_match::live::Live;
use wusel_match::setup::{Map, Setup};
use wusel_match::{GameId, Match, Order, Rulebook};
use wusel_net::keys::Secret;
use wusel_net::release::Rules;
use crate::again::Choice;
use crate::along::Along;
use crate::moments::Moments;
use wusel_net::show::{Ask, Clock, Film, ROW, Screen, Shelf, USUAL, Who, times};

pub mod behind;
pub(crate) mod file;
pub mod matches;
pub(crate) mod onward;
pub mod space;

use behind::{Behind, Pack, Tick};
use matches::Whole;

/// Ticks per second of Settlers IV.
pub const TICK_RATE: u32 = BEAT.per_second();
/// Keyframes every two minutes of game time (whole game states: megabytes
/// on large maps, seconds to pack with very many players, see [`behind`]).
pub const KEYFRAME_TICKS: u64 = TICK_RATE as u64 * 120;

static RECORDING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);
static TRIAL: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// The replay the next recording plays on from (`Viewer::resumed`).
static NEXT_PARENT: std::sync::Mutex<Option<Parent>> = std::sync::Mutex::new(None);

pub(crate) fn set_parent(parent: Option<Parent>) {
    *NEXT_PARENT.lock().unwrap_or_else(|e| e.into_inner()) = parent;
}

/// Record games from now on (off for test runs: `--shot`, `--headless`).
pub fn set_recording(on: bool) {
    RECORDING.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// The match that begins only tries a map: nothing of it is kept.
pub fn set_trial(on: bool) {
    TRIAL.store(on, std::sync::atomic::Ordering::Relaxed);
}

pub fn is_trial() -> bool {
    TRIAL.load(std::sync::atomic::Ordering::Relaxed)
}

pub fn recording() -> bool {
    !is_trial()
        && (RECORDING.load(std::sync::atomic::Ordering::Relaxed) || std::env::var_os("WUSEL_RECORD").is_some())
        && std::env::var_os("WUSEL_NO_REPLAY").is_none()
}

/// The simulation a viewer runs.
pub struct Sim {
    pub game: Live,
    pub rules: Rulebook,
}

impl Sim {
    /// A simulation from a keyframe's state.
    pub fn from_state(state: &[u8], rules: Rulebook) -> Result<Sim> {
        Ok(Sim { game: read_state(state, &rules)?.into(), rules })
    }

    /// Replace the state with a keyframe's.
    pub fn restore(&mut self, state: &[u8]) -> Result<()> {
        self.game = read_state(state, &self.rules)?.into();
        Ok(())
    }

    pub fn snapshot(&self) -> Vec<u8> {
        self.game.to_bytes()
    }

    /// One tick with a tick's recorded commands.
    pub fn step(&mut self, cmds: &[u8]) {
        let cmds: Vec<(u8, Order)> = if cmds.is_empty() { Vec::new() } else { bincode::deserialize(cmds).unwrap_or_default() };
        self.game.step(&cmds);
    }

    pub fn checksum(&self) -> u64 {
        self.game.quick_hash()
    }
}

fn read_state(state: &[u8], rules: &Rulebook) -> Result<Match> {
    Match::from_bytes(state, rules).map_err(|e| anyhow::anyhow!("replay state: {e}"))
}

/// A tick's commands as recorded.
pub fn tick_bytes(cmds: &[(u8, Order)]) -> Vec<u8> {
    bincode::serialize(cmds).expect("serialize commands")
}

/// Letters of a name, and of what may stand before it.
const NAME: usize = 32 + wusel_match::cheats::MARK.len();

/// Who sat where, for the header: (player number, name if a human, computer).
pub type SeatInfo = (u8, Option<String>, bool);

/// The replay a game was played on from, and the tick.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Parent {
    pub id: String,
    pub tick: u64,
}

/// What a recording knows before its first keyframe.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Header {
    pub version: String,
    /// Unix seconds.
    pub started: i64,
    pub multiplayer: bool,
    pub texture_set: u32,
    pub map: String,
    pub seats: Vec<SeatInfo>,
    pub parent: Option<Parent>,
    /// The games of the match, the map's first. Empty: an older release made it, which did not
    /// say it.
    #[serde(default)]
    pub games: Vec<GameId>,
    /// See [`Match::map_of`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub map_of: Option<GameId>,
    /// The rules it was played by (`wusel_net::release::Rules::word`); as `games`.
    #[serde(default)]
    pub rules: String,
    /// Settlers IV has other values for some units in network games. A free play has them, too, so
    /// `multiplayer` does not tell; `None`: an older release, where it does.
    #[serde(default)]
    pub network_values: Option<bool>,
}

impl Header {
    /// The names of the people in it, player 1 first; empty where there is none.
    pub(crate) fn names(&self) -> Vec<String> {
        let most = self.seats.iter().map(|s| usize::from(s.0)).max().unwrap_or(0);
        let mut names = vec![String::new(); most];
        for (p, name, _) in &self.seats {
            if let (Some(at), Some(name)) = (usize::from(*p).checked_sub(1).and_then(|n| names.get_mut(n)), name) {
                at.clone_from(name);
            }
        }
        names
    }

    /// Those people for the lists. `debug`: who had the debug view.
    pub(crate) fn people(&self, debug: &[u8]) -> Vec<String> {
        let known = |p: u8, name: &str| if debug.contains(&p) { wusel_match::cheats::marked(name) } else { name.to_owned() };
        self.seats.iter().filter_map(|s| Some(known(s.0, s.1.as_ref()?))).collect()
    }

    /// See [`Entry::parent`].
    fn came_from(&self) -> Option<(i64, u64)> {
        let p = self.parent.as_ref()?;
        let began = matches::began(&p.id).or_else(|| Some(parse_name(Path::new(&format!("{}.{EXTENSION}", p.id)))?.0));
        Some((began.unwrap_or(0), seconds(p.tick, &self.rules)))
    }

    /// Of `game` as it is now, for a recording that begins with it.
    pub fn of(game: &Match, multiplayer: bool, texture_set: u32, map: &str, seats: &[SeatInfo]) -> Header {
        Header {
            version: env!("CARGO_PKG_VERSION").into(),
            started: unix_now(),
            multiplayer,
            texture_set,
            map: map.to_string(),
            seats: seats
                .iter()
                .map(|(p, n, bot)| (*p, n.as_ref().map(|n| n.chars().filter(|c| !c.is_control()).take(NAME).collect()), *bot))
                .collect(),
            parent: None,
            games: game.games(),
            map_of: game.map_of(),
            rules: Rules::own().word_for(game).unwrap_or_default(),
            network_values: game.s4().map(|g| g.rules().multiplayer),
        }
    }

    /// Which of the two tables of Settlers IV it is played with.
    pub fn network_values(&self) -> bool {
        self.network_values.unwrap_or(self.multiplayer)
    }

    /// Whether this release plays it the way it went: with the same rules; older recordings only
    /// with the same release.
    pub fn is_ours(&self) -> bool {
        is_ours(&self.version, &self.rules)
    }

    /// The humans' player numbers.
    pub fn humans(&self) -> Vec<u8> {
        self.seats.iter().filter(|s| !s.2 && s.0 > 0).map(|s| s.0).collect()
    }
}

/// How long so many ticks of a match with these rules (as in [`Header::rules`]) take at normal
/// speed. Only Settlers IV alone has its own tick; an older release does not say what it played.
pub fn seconds(ticks: u64, rules: &str) -> u64 {
    let of_s4 = rules.rsplit_once('-').is_none_or(|(games, _)| games == "s4");
    if of_s4 { BEAT } else { Beat::new(20) }.seconds(ticks)
}

/// A file next to a replay says that it is never deleted to make room.
fn keeper(replay: &Path) -> PathBuf {
    replay.with_extension("keep")
}

pub fn is_kept(replay: &Path) -> bool {
    keeper(replay).is_file()
}

/// A favourite, or no longer one. Those among the matches have only so much room ([`space`]).
pub fn keep(replay: &Path, on: bool) -> Result<()> {
    if matches::is_one(replay) { space::favourite(replay, on) } else { mark(replay, on) }
}

fn mark(replay: &Path, on: bool) -> Result<()> {
    let file = keeper(replay);
    match on {
        true => std::fs::write(&file, "")?,
        false if file.exists() => std::fs::remove_file(&file)?,
        false => {}
    }
    Ok(())
}

pub fn delete(replay: &Path) -> Result<()> {
    if matches::is_one(replay) {
        return matches::delete(replay);
    }
    std::fs::remove_file(replay).with_context(|| replay.display().to_string())?;
    mark(replay, false)
}

/// Replays are named after the map; the beginning of the file's name (when,
/// which kind) stays.
pub fn rename(replay: &Path, name: &str) -> Result<()> {
    if matches::is_one(replay) {
        return matches::rename(replay, name);
    }
    let old = replay.file_stem().and_then(|s| s.to_str()).context("a replay without a name")?;
    let head = old.splitn(3, '-').take(2).collect::<Vec<_>>().join("-");
    let extension = replay.extension().and_then(|e| e.to_str()).unwrap_or(EXTENSION);
    let new = replay.with_file_name(format!("{head}-{}.{extension}", slug(name)));
    if new == replay {
        return Ok(());
    }
    anyhow::ensure!(!new.exists(), "{} is there already", new.display());
    let kept = is_kept(replay);
    std::fs::rename(replay, &new)?;
    mark(replay, false)?;
    mark(&new, kept)
}

/// The same for a recording of which only these are known; `rules` may be empty.
pub fn is_ours(version: &str, rules: &str) -> bool {
    if rules.is_empty() { version == env!("CARGO_PKG_VERSION") } else { Rules::own().has(rules) }
}

/// A replay on this machine, for the list.
#[derive(Clone, Debug, Default)]
pub struct Entry {
    pub path: PathBuf,
    /// Empty: as its map.
    pub name: String,
    pub map: String,
    pub multiplayer: bool,
    /// Of a match with a file of its own: when it was played last.
    pub started: i64,
    /// Humans by name.
    pub players: Vec<String>,
    pub seconds: u64,
    /// Empty if the recording does not say it.
    pub games: Vec<GameId>,
    /// The release that made it, if this one cannot play it.
    pub needs: Option<String>,
    /// When the match began that this one was played on from (0: nobody knows), and the seconds
    /// into it.
    pub parent: Option<(i64, u64)>,
    /// Somebody cheated in it.
    pub cheated: bool,
    /// A favourite. (Of those of a platform [`is_kept`] says so.)
    pub kept: bool,
    /// Of a secret match, and nobody here can open it.
    pub secret: bool,
}

/// Writes a recording.
pub trait Writer: Send {
    /// One tick ran with `cmds`; `game` is the state after it.
    fn tick(&mut self, cmds: &[(u8, Order)], game: &Match) -> Result<()>;
    /// Close the file; the recording's length in ticks.
    fn finish(&mut self) -> Result<u64>;
    /// The match has gone back to `tick` and from there on as in `film`, whose end it has reached:
    /// what is written after that tick is taken back. False: this one cannot do that.
    fn turn(&mut self, _tick: u32, _film: &Arc<Film>) -> Result<bool> {
        Ok(false)
    }
    /// All that belongs to the match now, after the tick before. Only the file of a match needs it.
    fn whole(&mut self, _whole: Whole) -> Result<()> {
        Ok(())
    }
    /// More is known of the keys of a secret match. Only the file of a match is closed.
    fn keys(&mut self, _secret: &Secret) -> Result<()> {
        Ok(())
    }
    /// Waits until the last of them is written.
    fn settle(&mut self) {}
    /// It would have to wait for that now.
    fn is_busy(&self) -> bool {
        false
    }
    fn path(&self) -> &Path;
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any;
}

/// A whole recording, to be watched.
pub struct Recording {
    pub header: Header,
    /// For the [`Parent`] of a match that is played on from it.
    pub id: Option<String>,
    pub film: Arc<Film>,
    pub shelf: Shelf,
}

/// What a [`Film`] says about itself, for those who get it from somebody else.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Head {
    header: Header,
    id: Option<String>,
}

/// Bytes for the states between the beginning and the end of a replay that is watched.
#[cfg(not(target_os = "android"))]
pub const SHELF: usize = 160 << 20;
#[cfg(target_os = "android")]
pub const SHELF: usize = 64 << 20;

impl Recording {
    /// From a file. (The film's own head is made here.)
    pub fn new(header: Header, id: Option<String>, mut film: Film, shelf: Shelf) -> Result<Recording> {
        film.head = serde_json::to_vec(&Head { header: header.clone(), id: id.clone() })?;
        Ok(Recording { header, id, film: Arc::new(film), shelf })
    }

    /// From somebody else in the room.
    pub fn received(film: Arc<Film>, shelf: Shelf) -> Result<Recording> {
        let Head { header, id } = serde_json::from_slice(&film.head).context("the replay's header")?;
        Ok(Recording { header, id, film, shelf })
    }

    /// What a room for it begins with: the settlements of its match, nobody's yet, and the person
    /// `host`. Also how long a tick is, and the games the match touches: whoever watches needs them.
    pub(crate) fn set_up(&self, host: &str) -> Result<(Setup, Beat, Vec<GameId>)> {
        let m = self.film.begin(&rulebook(&self.header)?).map_err(|e| anyhow::anyhow!("replay: {e}"))?;
        Ok((room_for(&m, &self.header.map, host), m.beat(), m.touched()))
    }

    fn at_the_beginning(&self) -> Result<Screen> {
        // (what comes next is calculated beside it where there is a core for that)
        let ahead = std::thread::available_parallelism().is_ok_and(|n| n.get() > 2);
        let book = rulebook(&self.header)?;
        Screen::new(self.film.clone(), self.shelf.clone(), book, ahead).map_err(|e| anyhow::anyhow!("replay: {e}"))
    }
}

/// The settlements of a match, nobody's yet, and the person `host`.
pub(crate) fn room_for(m: &Match, title: &str, host: &str) -> Setup {
    let map = Map { game: m.games().first().copied().unwrap_or_default(), name: title.into(), checksum: 0 };
    let tribes = (1..=m.players()).map(|p| Some(m.tribe(p))).collect();
    let mut setup = Setup::new(map, tribes, host, wusel_match::files::installed());
    for (p, place) in (1..).zip(&mut setup.places) {
        let first_ally = (1..p).find(|q| m.are_allies(p, *q));
        (place.team, place.color) = (first_ally.unwrap_or(p), m.color(p));
        (place.computer, place.closed) = (m.computer(p), !m.plays(p));
    }
    setup
}

/// The rules a recording was played with. (Matches of other games do without Settlers IV.)
pub fn rulebook(header: &Header) -> Result<Rulebook> {
    Ok(match wusel_formats::install::find() {
        Some(data) => Arc::new(Rules4::load(&data, header.network_values())?).into(),
        None => Rulebook::default(),
    })
}

/// A match that is being played elsewhere, as its stream comes in.
pub trait Source: Send {
    /// The first state (waits for it).
    fn first(&mut self, rules: Rulebook) -> Result<Sim>;
    /// Run the next tick; false if there is none yet.
    fn step(&mut self, sim: &mut Sim) -> Result<bool>;
    /// Ticks where the game here differed from the stream's checksums.
    fn desyncs(&self) -> usize;
    /// Take what arrived; why it ended, once it did.
    fn pump(&mut self) -> Option<String>;
    /// Ticks the stream is ahead of what is shown.
    fn behind(&self) -> u64;
    /// Times normal.
    fn speed(&self) -> f32 {
        1.0
    }
    /// The people here still belong to that match, and it goes on in the network behind what they see ([`crate::later`]).
    fn taking_part(&self) -> Option<&Session> {
        None
    }
}

/// Where replays are kept and how they are written and read.
pub trait Store: Send + Sync {
    /// Start a recording of `game` (at its current state). `stream`: it is for the
    /// platform's spectators alone, and nothing of it is to lie on the disk.
    fn create(&self, header: Header, game: &Match, stream: bool) -> Result<Box<dyn Writer>>;
    /// All replays, newest first; those of other rules, too (`Entry::needs`).
    fn list(&self) -> Vec<Entry>;
    /// Any replay files at all (cheap: the main menu's button).
    fn any(&self) -> bool;
    fn open(&self, path: &Path) -> Result<Recording>;
}

/// The store in use: the platform's, else the engine's own files.
pub fn store() -> Arc<dyn Store> {
    static OWN: std::sync::OnceLock<Arc<dyn Store>> = std::sync::OnceLock::new();
    crate::platform::get()
        .replays()
        .unwrap_or_else(|| OWN.get_or_init(|| Arc::new(FileStore { dir: crate::paths::user_dir().join("replays") })).clone())
}

/// Any recording, wherever it lies and whatever it is called.
pub fn open(path: &Path) -> Result<Recording> {
    if matches::is_one(path) {
        return matches::open(path).with_context(|| format!("opening {}", path.display()));
    }
    crate::platform::get().replay_reader(path).unwrap_or_else(store).open(path)
}

/// All there is on this machine, the newest first: the files of matches, with what was played of them before
/// somebody went back, and the recordings of older versions.
pub fn list() -> Vec<Entry> {
    let mut all = store().list();
    all.extend(matches::list().iter().map(matches::Listed::entry));
    all.sort_by_key(|e| std::cmp::Reverse(e.started));
    all
}

/// A recording that somebody here is to watch now, alone or with others. Also the number of its
/// match if that may still go on elsewhere; this machine cannot go back into it from now on.
pub(crate) fn read(path: &Path) -> Result<(Recording, Option<u64>)> {
    let still = secret::own().still(path);
    anyhow::ensure!(still != Still::Here, "{}", tr!("replay-still-here"));
    let recording = open(path)?;
    let version = recording.header.version.as_str();
    anyhow::ensure!(recording.header.is_ours(), "{}", tr!("replay-other-release", version = version));
    let Still::Left(token) = still else { return Ok((recording, None)) };
    secret::own().remember(token);
    Ok((recording, Some(token)))
}

/// Writes a running match down.
pub struct Recorder {
    writer: Option<Box<dyn Writer>>,
    pub path: PathBuf,
    /// For the file of a match ([`matches`]). None: a recording without the rest.
    own: Option<Own>,
    /// Others take part, and nobody is to see what it shows before the match is over.
    secret: Option<secret::Guard>,
    over: bool,
    /// Whoever falls over from now on is not asked about this match.
    well: bool,
}

/// How long after everybody else spectators see a secret match that is not over, in seconds of the match.
pub const LATER: u32 = 15 * 60;

/// What the file of a match needs besides.
struct Own {
    folder: PathBuf,
    header: Header,
    /// From this tick on it wants the whole match again.
    due: u32,
    /// Spectators get the match from here (`Platform::serve_spectators`), and nobody needs it afterwards.
    stream: Option<Box<dyn Writer>>,
    /// There is to be such a stream.
    streams: bool,
    /// What the file says of the keys of a secret match: see [`known_of`].
    told: Option<(bool, usize)>,
}

/// Whether the match is over, and how many teams have given their share away.
fn known_of(secret: &Secret) -> (bool, usize) {
    (secret.open, secret.lock.teams.iter().filter(|t| t.given.is_some()).count())
}

impl Recorder {
    /// The file of a match as it is now and goes on from now on: the one it was loaded from, else a new one.
    /// `stream`: also for spectators (where the platform has them).
    pub fn of_match(header: Header, whole: Whole, stream: bool) -> Result<Recorder> {
        let parent = NEXT_PARENT.lock().unwrap_or_else(|e| e.into_inner()).take();
        let game = whole.kept.game.clone();
        let from = matches::next(game.tick());
        let mut rec = Self::in_folder(&matches::folder(), from, Header { parent, ..header }, whole)?;
        rec.own.iter_mut().for_each(|o| o.streams = stream);
        rec.give_stream(&game);
        crate::report::crashed::records(Some(rec.path.clone()));
        space::tidy();
        Ok(rec)
    }

    /// The same in this folder.
    fn in_folder(folder: &Path, from: Option<PathBuf>, header: Header, whole: Whole) -> Result<Recorder> {
        let (due, told) = (next_state(&whole), whole.kept.secret.as_ref().map(known_of));
        let writer = matches::begin(folder, from, header.clone(), whole)?;
        let path = writer.path().to_path_buf();
        log::info!("the match is written to {}", path.display());
        let own = Own { folder: folder.into(), header, due, stream: None, streams: false, told };
        Ok(Recorder { writer: Some(Box::new(writer)), path, own: Some(own), secret: None, over: false, well: false })
    }

    /// A recording alone, into `store`.
    pub fn start_with(store: &dyn Store, game: &Match, multiplayer: bool, texture_set: u32, map: &str, seats: &[SeatInfo], stream: bool) -> Result<Recorder> {
        let parent = NEXT_PARENT.lock().unwrap_or_else(|e| e.into_inner()).take();
        let header = Header { parent, ..Header::of(game, multiplayer, texture_set, map, seats) };
        let writer = store.create(header, game, stream)?;
        let path = writer.path().to_path_buf();
        log::info!("recording the game to {}", path.display());
        crate::report::crashed::records(Some(path.clone()));
        Ok(Recorder { writer: Some(writer), path, own: None, secret: None, over: false, well: false })
    }

    /// It is of a network match with this number.
    pub fn of(mut self, token: Option<u64>) -> Recorder {
        self.secret = token.and_then(|t| secret::own().begin(&self.path, t));
        self
    }

    fn give_stream(&mut self, game: &Match) {
        let Some(own) = self.own.as_mut().filter(|o| o.streams && o.stream.is_none()) else { return };
        let Some(store) = crate::platform::get().replays() else { return };
        match store.create(own.header.clone(), game, true) {
            Ok(w) => own.stream = Some(w),
            Err(e) => log::warn!("nobody can watch: {e:#}"),
        }
    }

    /// One tick ran with `cmds`; `game` is the state after it.
    pub fn tick(&mut self, cmds: &[(u8, Order)], game: &Match) {
        if let Some(own) = &mut self.own
            && let Some(Err(e)) = own.stream.as_mut().map(|s| s.tick(cmds, game))
        {
            log::warn!("nobody can watch any more: {e:#}");
            own.stream = None;
        }
        if let Some(Err(e)) = self.writer.as_mut().map(|w| w.tick(cmds, game)) {
            self.stops(e);
        }
        if self.secret.is_some() && game.tick() % TICK_RATE == 0 {
            self.over |= wusel_net::keys::is_over(game);
        }
    }

    /// The file of a secret match gets what is known of its keys after the ticks up to now: with its end it opens.
    pub fn keys(&mut self, secret: &Secret) {
        let Some(own) = self.own.as_mut().filter(|o| o.told != Some(known_of(secret))) else { return };
        own.told = Some(known_of(secret));
        if let Some(Err(e)) = self.writer.as_mut().map(|w| w.keys(secret)) {
            self.stops(e);
        }
    }

    /// Whether a secret match is over, and everybody may see all of it. `None`: it is an ordinary one.
    pub fn is_opened(&self) -> Option<bool> {
        self.own.as_ref().and_then(|o| o.told).map(|(open, _)| open)
    }

    /// How many seconds spectators are behind: `usual` ones, but [`LATER`] in a secret match, and none once that is over.
    pub fn delay_s(&self, usual: u32) -> u32 {
        match self.is_opened() {
            None => usual,
            Some(false) => usual.max(LATER),
            Some(true) => 0,
        }
    }

    /// The disk is full, or something like it.
    fn stops(&mut self, e: anyhow::Error) {
        log::warn!("{}: {e:#}; nothing of the match is written for now", self.path.display());
        self.writer = None;
        if self.own.is_some() {
            crate::savegame::autosaved(&self.path, &Err(e));
        }
    }

    /// The file that has the match up to now.
    pub fn file(&self) -> Option<&Path> {
        (self.own.is_some() && self.writer.is_some()).then_some(&*self.path)
    }

    /// Whether it is time for [`Recorder::whole`]. (A large match that runs fast is there before the last state is
    /// packed: the next one comes a little later then, and no picture waits for it.)
    pub fn wants(&self, tick: u32) -> bool {
        self.own.as_ref().is_some_and(|o| tick >= o.due) && !self.writer.as_ref().is_some_and(|w| w.is_busy())
    }

    /// Everything there is of the match now, after all of its ticks: from here it can go on another time.
    pub fn whole(&mut self, whole: Whole) {
        let Some(own) = &mut self.own else { return };
        own.due = next_state(&whole);
        self.give_stream(&whole.kept.game);
        let done = match self.writer.as_mut() {
            Some(w) => w.whole(whole),
            None => self.again(whole),
        };
        if let Err(e) = done {
            self.stops(e);
        }
    }

    /// The match is another one now, as its host has sent it anew: the file goes on from there.
    pub fn replaced(&mut self, whole: Whole) {
        let Some(own) = &mut self.own else { return };
        own.due = next_state(&whole);
        if let Some(Err(e)) = self.writer.take().map(|mut w| w.finish()) {
            log::warn!("{}: {e:#}", self.path.display());
        }
        if let Err(e) = self.again(whole) {
            self.stops(e);
        }
    }

    /// It could not be written, and perhaps it can now.
    fn again(&mut self, whole: Whole) -> Result<()> {
        let Some(own) = &self.own else { return Ok(()) };
        if matches::is_bare(&self.path) {
            // (nothing has come as far as that)
            _ = std::fs::remove_file(&self.path);
        }
        let writer = matches::begin(&own.folder, Some(self.path.clone()), own.header.clone(), whole)?;
        self.path = writer.path().to_path_buf();
        self.writer = Some(Box::new(writer));
        Ok(())
    }

    /// Waits until the last whole state is written.
    pub fn settle(&mut self) {
        self.writer.iter_mut().for_each(|w| w.settle());
    }

    /// The match has gone back to `tick` and from there on as in `film` ([`crate::rewind`]): the
    /// recording has what was played in the end. False: there has to be another one from now on.
    pub fn turn(&mut self, tick: u32, film: &Arc<Film>) -> bool {
        if let Some(own) = &mut self.own {
            own.due = 0;
            // (spectators begin anew with the next state)
            own.stream.take().into_iter().for_each(end_stream);
        }
        let Some(w) = self.writer.as_mut() else { return true };
        match w.turn(tick, film) {
            Ok(true) => return true,
            Ok(false) => {}
            Err(e) if self.own.is_some() => {
                self.stops(e);
                return true;
            }
            Err(e) => log::warn!("replay {}: {e:#}; another one begins", self.path.display()),
        }
        self.finish();
        let id = self.path.file_stem().map(|s| s.to_string_lossy().into_owned());
        *NEXT_PARENT.lock().unwrap() = id.map(|id| Parent { id, tick: tick.into() });
        false
    }

    /// The store's writer (a platform serving spectators from it).
    pub fn writer_mut(&mut self) -> Option<&mut dyn std::any::Any> {
        let writer = match &mut self.own {
            Some(own) => own.stream.as_mut(),
            None => self.writer.as_mut(),
        };
        writer.map(|w| w.as_any_mut())
    }

    /// The match is left. What is still to be written of it takes a while, and nobody waits for that.
    pub fn let_go(mut self) {
        self.is_well();
        crate::savegame::in_background(move || self.finish());
    }

    fn is_well(&mut self) {
        // (whoever falls over is asked about the match: it is still the last one then)
        if !std::thread::panicking() && !std::mem::replace(&mut self.well, true) {
            crate::report::crashed::records(None);
        }
    }

    /// Close the file (also on drop).
    pub fn finish(&mut self) {
        self.is_well();
        if let Some(s) = self.secret.take().filter(|_| self.over) {
            s.over();
        }
        let own = self.own.take();
        let is_match = own.is_some();
        own.and_then(|o| o.stream).into_iter().for_each(end_stream);
        if let Some(mut w) = self.writer.take() {
            match w.finish() {
                Ok(t) => log::info!("replay saved: {} ({t} ticks)", self.path.display()),
                Err(e) => log::warn!("replay {}: {e:#}", self.path.display()),
            }
            drop(w);
            if is_match {
                // (nobody plays it any more, and the lists show that)
                crate::savegame::has_written();
            }
        }
    }
}

/// When the next one is due after this.
fn next_state(whole: &Whole) -> u32 {
    whole.kept.game.tick().saturating_add(KEYFRAME_TICKS as u32)
}

/// The match is in its own file.
fn end_stream(mut stream: Box<dyn Writer>) {
    if let Err(e) = stream.finish() {
        log::warn!("the spectators' recording: {e:#}");
    }
    let path = stream.path().to_path_buf();
    drop(stream);
    _ = std::fs::remove_file(path);
}

impl Drop for Recorder {
    fn drop(&mut self) {
        self.finish();
    }
}

pub fn unix_now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

// ------------------------------------------------------------ own files

/// The engine's own replay files: `<started>-<sp|mp><texture set>-<map>.replay`
/// in `dir`. A file is `MAGIC`, the header (length + JSON), then records
/// (kind byte, payload length, payload) until the end; a recording cut
/// short (a crash) still plays up to its last whole record.
pub struct FileStore {
    pub dir: PathBuf,
}

const MAGIC: &[u8; 8] = b"WUSELRP1";
pub const EXTENSION: &str = "wuselreplay";
/// Up to 0.5.4854.
pub const EARLIER: &str = "replay";
/// Records: a keyframe (tick, compressed state), the commands of a tick
/// (tick, commands), a checksum (tick, checksum), and at the end and whenever that changes
/// what the lists say of the match (tick, 1 if somebody cheated, who had the debug view).
const END: u8 = 0;
const KEYFRAME: u8 = 1;
const COMMANDS: u8 = 2;
const CHECKSUM: u8 = 3;

fn slug(s: &str) -> String {
    // ("Name 2 × 2")
    let s = s.replace(" × ", "x");
    let s: String = s.chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' { c } else { '-' }).take(40).collect();
    if s.is_empty() { "game".into() } else { s }
}

/// What the file name says: (started, multiplayer, texture set, map).
fn parse_name(path: &Path) -> Option<(i64, bool, u32, String)> {
    let stem = path.file_stem()?.to_str()?;
    let mut it = stem.splitn(3, '-');
    let started = it.next()?.parse().ok()?;
    let kind = it.next()?;
    let mp = kind.starts_with("mp");
    let ts = kind.get(2..)?.parse().ok()?;
    Some((started, mp, ts, it.next().unwrap_or("").to_string()))
}

/// Whether a file is a recording as this crate writes it. (A platform may have files of its own.)
pub fn is_plain(path: &Path) -> bool {
    let mut first = [0; MAGIC.len()];
    std::fs::File::open(path).and_then(|mut f| f.read_exact(&mut first)).is_ok() && first == *MAGIC
}

/// Whether a file is a recording, whoever's format it has.
pub(crate) fn is_one(path: &Path) -> bool {
    is_plain(path) || matches::is_one(path) || crate::platform::get().replay_reader(path).is_some()
}

impl FileStore {
    /// The replay files, newest first (names start with the time).
    /// Those of an older release get today's ending; where that name is taken they stay as they are.
    fn files(&self) -> Vec<PathBuf> {
        let mut v: Vec<PathBuf> = std::fs::read_dir(&self.dir)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|e| e == EXTENSION || e == EARLIER) && is_plain(p))
            .map(|p| {
                let new = p.with_extension(EXTENSION);
                let moved = p != new && !new.exists() && std::fs::rename(&p, &new).is_ok();
                if moved { new } else { p }
            })
            .collect();
        v.sort_by_key(|p| std::cmp::Reverse(parse_name(p).map_or(0, |n| n.0)));
        v
    }

}

impl Store for FileStore {
    fn create(&self, header: Header, game: &Match, _stream: bool) -> Result<Box<dyn Writer>> {
        std::fs::create_dir_all(&self.dir).with_context(|| format!("creating {}", self.dir.display()))?;
        let kind = if header.multiplayer { "mp" } else { "sp" };
        let name = |n: u32| {
            let n = if n == 0 { String::new() } else { n.to_string() };
            self.dir.join(format!("{}{n}-{kind}{}-{}.{EXTENSION}", header.started, header.texture_set, slug(&header.map)))
        };
        let mut n = 0;
        let (file, path) = loop {
            let path = name(n);
            match std::fs::File::create_new(&path) {
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => n += 1,
                file => break (file.with_context(|| format!("recording {}", path.display()))?, path),
            }
        };
        let mut out = std::io::BufWriter::new(file);
        out.write_all(MAGIC)?;
        let h = serde_json::to_vec(&header)?;
        out.write_all(&(h.len() as u32).to_le_bytes())?;
        out.write_all(&h)?;
        let start = u64::from(game.tick());
        let own = path.clone();
        let behind = Behind::new(game, move |game| {
            let mut pack = FilePack { path: own, out, start, last: start, marks: vec![0] };
            pack.keyframe(start, game)?;
            Ok(pack)
        })?;
        Ok(Box::new(FileWriter { behind, path }))
    }

    fn list(&self) -> Vec<Entry> {
        self.files()
            .into_iter()
            .filter_map(|path| {
                let (started, multiplayer, _, map) = parse_name(&path)?;
                let r = FileReader::open(&path).ok()?;
                let (players, parent) = (r.header.people(&r.debug), r.header.came_from());
                let needs = (!r.header.is_ours()).then(|| r.header.version.clone());
                let seconds = seconds(u64::from(r.end.saturating_sub(r.start)), &r.header.rules);
                let games = r.header.map_of.into_iter().chain(r.header.games).collect();
                let kept = is_kept(&path);
                (seconds > 0).then_some(Entry { path, name: String::new(), map, multiplayer, started, players, seconds, games, needs, parent, cheated: r.cheated, kept, secret: false })
            })
            .collect()
    }

    fn any(&self) -> bool {
        !self.files().is_empty()
    }

    fn open(&self, path: &Path) -> Result<Recording> {
        FileReader::open(path).and_then(FileReader::recording).with_context(|| format!("opening {}", path.display()))
    }
}

/// What the lists say of a match without playing it: 1 if somebody cheated, then who had the
/// debug view.
pub fn marks(m: &Match) -> Vec<u8> {
    let c = m.cheats();
    let debug = (1..=m.players()).filter(|p| c.has_debug_view(*p));
    std::iter::once(u8::from(c.used())).chain(debug).collect()
}

struct FileWriter {
    behind: Behind,
    path: PathBuf,
}

impl Writer for FileWriter {
    fn tick(&mut self, cmds: &[(u8, Order)], game: &Match) -> Result<()> {
        self.behind.tick(cmds, game)
    }

    fn finish(&mut self) -> Result<u64> {
        self.behind.finish()
    }

    fn turn(&mut self, tick: u32, film: &Arc<Film>) -> Result<bool> {
        self.behind.turn(tick, film.clone()).map(|()| true)
    }

    fn path(&self) -> &Path {
        &self.path
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

/// The file of a recording for somebody else's eyes: without the names of the people in it, and
/// without the states on the way, which can be calculated. `last`: that of the end is in it, for
/// who wants to be there at once.
pub(crate) fn nameless(r: &Recording, names: &[String], last: bool) -> Result<Vec<u8>> {
    use crate::report::without_names;
    let film = &r.film;
    let seats = r.header.seats.iter().map(|(p, n, bot)| (*p, n.as_ref().map(|_| format!("Player {p}")), *bot)).collect();
    let header = serde_json::to_vec(&Header { seats, parent: None, ..r.header.clone() })?;
    let mut out = MAGIC.to_vec();
    out.extend((header.len() as u32).to_le_bytes());
    out.extend(&header);
    let mut record = |kind: u8, tick: u32, what: &[u8]| {
        out.push(kind);
        out.extend((what.len() as u32 + 8).to_le_bytes());
        out.extend(u64::from(tick).to_le_bytes());
        out.extend(what);
    };
    let state = |packed: &[u8]| -> Result<Vec<u8>> {
        let mut state = wusel_net::msg::decompress(packed).context("a state of the replay cannot be read")?;
        // (packing takes far longer than looking)
        Ok(if without_names(&mut state, names) { wusel_net::msg::compress(&state) } else { packed.to_vec() })
    };
    record(KEYFRAME, film.start, &state(&film.first)?);
    let at_end = film.states.iter().copied().filter(|t| last && *t > film.start).max();
    let at_end = at_end.and_then(|t| Some((t, r.shelf.get(t)?)));
    let ticks: std::collections::BTreeSet<u32> = film.orders.keys().chain(film.checksums.keys()).chain(at_end.iter().map(|s| &s.0)).copied().collect();
    for t in ticks {
        if let Some(o) = film.orders.get(&t) {
            let mut o = o.clone();
            without_names(&mut o, names);
            record(COMMANDS, t, &o);
        }
        if let Some(c) = film.checksums.get(&t) {
            record(CHECKSUM, t, &c.to_le_bytes());
        }
        if let Some((_, packed)) = at_end.as_ref().filter(|s| s.0 == t) {
            record(KEYFRAME, t, &state(packed)?);
        }
    }
    record(END, film.end, &[]);
    Ok(out)
}

struct FilePack {
    path: PathBuf,
    out: std::io::BufWriter<std::fs::File>,
    start: u64,
    last: u64,
    marks: Vec<u8>,
}

impl FilePack {
    fn record(&mut self, kind: u8, payload: &[u8]) -> Result<()> {
        self.out.write_all(&[kind])?;
        self.out.write_all(&(payload.len() as u32).to_le_bytes())?;
        self.out.write_all(payload)?;
        Ok(())
    }

    /// Something about a tick.
    fn at(&mut self, kind: u8, tick: u64, what: &[u8]) -> Result<()> {
        self.record(kind, &[&tick.to_le_bytes()[..], what].concat())
    }

    /// The match lasted at least until the last tick, with these [`marks`].
    fn end(&mut self) -> Result<()> {
        let marks = std::mem::take(&mut self.marks);
        let done = self.at(END, self.last, &marks);
        self.marks = marks;
        done
    }

    fn keyframe(&mut self, tick: u64, game: &Match) -> Result<()> {
        self.at(KEYFRAME, tick, &miniz_oxide::deflate::compress_to_vec(&game.to_bytes(), 6))?;
        self.out.flush()?;
        Ok(())
    }
}

impl Pack for FilePack {
    fn tick(&mut self, t: Tick) -> Result<()> {
        self.last = t.tick;
        if !t.orders.is_empty() {
            self.at(COMMANDS, t.tick, &t.orders)?;
        }
        if let Some(c) = t.checksum {
            self.at(CHECKSUM, t.tick, &c.to_le_bytes())?;
            // (once a second: a crash costs no more than that, and a report has the match until now)
            self.out.flush()?;
        }
        // (when they change, so that they are also there after a crash)
        if let Some(marks) = t.marks {
            self.marks = marks;
            self.end()?;
            self.out.flush()?;
        }
        if let Some(game) = &t.state {
            self.keyframe(t.tick, game)?;
        }
        Ok(())
    }

    fn turn(&mut self, tick: u32, film: &Film) -> Result<()> {
        self.out.flush()?;
        let mut file = std::io::BufReader::new(std::fs::File::open(&self.path)?);
        let mut word = [0; 4];
        file.seek(std::io::SeekFrom::Start(MAGIC.len() as u64))?;
        file.read_exact(&mut word)?;
        let mut at = (MAGIC.len() + 4) as u64 + u64::from(u32::from_le_bytes(word));
        // (what is written is in the order of the ticks)
        let end = file.get_ref().metadata()?.len();
        while at < end {
            file.seek(std::io::SeekFrom::Start(at))?;
            let mut head = [0; 13];
            file.read_exact(&mut head)?;
            if u64::from_le_bytes(head[5..].try_into()?) > tick.into() {
                break;
            }
            at += 5 + u64::from(u32::from_le_bytes(head[1..5].try_into()?));
        }
        let out = self.out.get_mut();
        out.set_len(at)?;
        out.seek(std::io::SeekFrom::Start(at))?;
        for (t, orders) in film.orders.range(tick.saturating_add(1)..=film.end.max(tick.saturating_add(1))) {
            self.at(COMMANDS, (*t).into(), orders)?;
        }
        self.last = film.end.max(tick).into();
        // (what comes next says it anew: such a match counts for nothing)
        self.marks = vec![0];
        Ok(())
    }

    fn finish(&mut self) -> Result<u64> {
        // the last tick, so the length is known without commands at the end
        self.end()?;
        self.out.flush()?;
        Ok(self.last - self.start)
    }
}

/// A replay file, read whole.
pub struct FileReader {
    pub header: Header,
    path: PathBuf,
    /// Where the packed states are in the file (from, bytes), by their tick.
    keyframes: BTreeMap<u32, (u64, usize)>,
    commands: BTreeMap<u32, Vec<u8>>,
    checksums: BTreeMap<u32, u64>,
    start: u32,
    end: u32,
    /// Somebody cheated, and these had the debug view.
    cheated: bool,
    debug: Vec<u8>,
}

impl FileReader {
    pub fn open(path: &Path) -> Result<FileReader> {
        let mut data = Vec::new();
        std::fs::File::open(path)?.read_to_end(&mut data)?;
        anyhow::ensure!(data.len() >= 12 && &data[..8] == MAGIC, "not a replay of this engine");
        let hl = u32::from_le_bytes(data[8..12].try_into()?) as usize;
        let header: Header = serde_json::from_slice(data.get(12..12 + hl).context("replay header cut short")?)?;
        let mut r = FileReader {
            header,
            path: path.to_path_buf(),
            keyframes: Default::default(),
            commands: Default::default(),
            checksums: Default::default(),
            start: 0,
            end: 0,
            cheated: false,
            debug: Vec::new(),
        };
        let mut i = 12 + hl;
        while i + 5 <= data.len() {
            let kind = data[i];
            let len = u32::from_le_bytes(data[i + 1..i + 5].try_into()?) as usize;
            let from = i + 5;
            let Some(p) = data.get(from..from + len) else { break };
            i = from + len;
            if p.len() < 8 {
                continue;
            }
            let t = u32::try_from(u64::from_le_bytes(p[..8].try_into()?));
            let (END..=CHECKSUM, Ok(t)) = (kind, t) else {
                // damaged from here on
                break;
            };
            r.end = r.end.max(t);
            match kind {
                KEYFRAME => {
                    r.keyframes.insert(t, (from as u64 + 8, len - 8));
                }
                COMMANDS => {
                    r.commands.insert(t, p[8..].to_vec());
                }
                CHECKSUM if p.len() >= 16 => {
                    r.checksums.insert(t, u64::from_le_bytes(p[8..16].try_into()?));
                }
                // (zeros in the recordings up to 0.5.1719)
                END => {
                    let marks = p[8..].split_first();
                    r.cheated |= marks.is_some_and(|m| *m.0 != 0);
                    r.debug.extend(marks.into_iter().flat_map(|m| m.1).filter(|p| **p != 0));
                }
                _ => {}
            }
        }
        r.start = *r.keyframes.keys().next().context("the replay is empty")?;
        Ok(r)
    }

    fn recording(self) -> Result<Recording> {
        let FileReader { header, path, mut keyframes, commands, checksums, start, end, .. } = self;
        let first = keyframes.remove(&start).context("the replay is empty")?;
        let first = part_of(&path, first)?;
        let states: Vec<u32> = keyframes.keys().copied().collect();
        let id = path.file_stem().map(|s| s.to_string_lossy().into_owned());
        let shelf = Shelf::of(SHELF, &states, move |tick| {
            let state = part_of(&path, *keyframes.get(&tick)?);
            state.map_err(|e| log::warn!("{}: {e:#}", path.display())).ok()
        });
        Recording::new(header, id, Film { head: Vec::new(), start, end, first, orders: commands, checksums, states }, shelf)
    }
}

fn part_of(path: &Path, (from, bytes): (u64, usize)) -> Result<Vec<u8>> {
    let mut file = std::fs::File::open(path)?;
    file.seek(std::io::SeekFrom::Start(from))?;
    let mut data = vec![0; bytes];
    file.read_exact(&mut data)?;
    Ok(data)
}

// --------------------------------------------------------------- viewer

/// The numbers of the speeds one can choose from: the last ones only alone and with the debug view.
fn speeds(alone: bool) -> &'static [u8] {
    if alone && crate::pace::beyond() { &ROW } else { &ROW[..USUAL] }
}

/// What somebody who watches can press.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Control {
    Pause,
    Slower,
    /// How fast it goes; pressed: as fast as usual.
    Pace,
    Faster,
    /// Whose view one of the people here has: the whole map or a player's.
    View(u8),
    /// This one: the whole map (0) or a player's.
    Look(u8),
    /// Play on from here: everybody chooses a settlement ([`crate::again`]).
    PlayOn,
    /// This one is for whoever has the choice in hand.
    Seat(u8),
    /// Ready; whoever is alone begins.
    Start,
    /// Back to watching.
    Cancel,
    /// Who else watches, and all that has to do with them: opens the list, and closes it.
    People,
    /// Look where somebody else looks (the first person here).
    With(Who),
    /// Look around alone again.
    Own,
    /// Whether everybody may pause and jump, or only this machine.
    Steer,
    /// The room's code, into the clipboard.
    Code,
    /// A film of what is seen here begins, or ends ([`crate::filming`]).
    Film,
    /// Everybody compared, on a page over it ([`Viewer::compares`]).
    Statistics,
    /// So much further, or back.
    By(Step, bool),
    /// So many seconds, or to this one of the match: somebody has typed it.
    Seconds(i32),
    ToSecond(u32),
    /// To the end of what was played.
    Present,
    /// The ways a match has gone that was turned back ([`crate::rewind`]): opens the list, and
    /// closes it.
    Ways,
    /// This one of them.
    Way(usize),
    /// What whoever cheats in a match of their own can do: opens the list, and closes it.
    Cheats,
    Win,
    Lose,
    /// The whole map, or again only what is known.
    Sight,
    /// The panel for whoever tries things in such a match ([`crate::lab`]).
    Lab,
}

/// A step in time.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Step {
    Tick,
    Second,
    Ten,
    Minute,
    /// Ten of them.
    Minutes,
}

impl Step {
    /// In ticks of so many milliseconds.
    pub fn ticks(self, beat: Beat) -> u32 {
        let ms = match self {
            Step::Tick => return 1,
            Step::Second => 1000u32,
            Step::Ten => 10_000,
            Step::Minute => 60_000,
            Step::Minutes => 600_000,
        };
        beat.nearest(ms)
    }
}

impl Control {
    /// What a key or button stands for ([`wusel_input::action::Context::Past`]), in a replay as
    /// in a match that is played.
    pub fn of_step(action: Action) -> Option<Control> {
        Some(match action {
            Action::StepBack => Control::By(Step::Tick, false),
            Action::StepForward => Control::By(Step::Tick, true),
            Action::SecondBack => Control::By(Step::Second, false),
            Action::SecondForward => Control::By(Step::Second, true),
            Action::TenBack => Control::By(Step::Ten, false),
            Action::TenForward => Control::By(Step::Ten, true),
            Action::MinuteBack => Control::By(Step::Minute, false),
            Action::MinuteForward => Control::By(Step::Minute, true),
            Action::JumpBack => Control::By(Step::Minutes, false),
            Action::JumpForward => Control::By(Step::Minutes, true),
            Action::Present => Control::Present,
            _ => return None,
        })
    }

    /// What is written on a step.
    pub fn step_name(self) -> String {
        match self {
            Control::By(Step::Tick, false) => tr!("action-past-step-back"),
            Control::By(Step::Tick, true) => tr!("action-past-step-forward"),
            Control::By(Step::Second, false) => tr!("past-second-back"),
            Control::By(Step::Second, true) => tr!("past-second-forth"),
            Control::By(Step::Ten, false) => tr!("past-ten-back"),
            Control::By(Step::Ten, true) => tr!("past-ten-forth"),
            Control::By(Step::Minute, false) => tr!("bar-minute-back"),
            Control::By(Step::Minute, true) => tr!("bar-minute-forth"),
            Control::By(Step::Minutes, false) => tr!("bar-minutes-back"),
            Control::By(Step::Minutes, true) => tr!("bar-minutes-forth"),
            Control::Slower => tr!("replay-slower"),
            Control::Faster => tr!("replay-faster"),
            Control::Statistics => tr!("ui-standing"),
            _ => String::new(),
        }
    }
}

/// The buttons for the time, in a replay as in a match that is played.
pub(crate) const STEERING: [Control; 8] = [
    Control::By(Step::Minutes, false),
    Control::By(Step::Minute, false),
    Control::Pause,
    Control::By(Step::Minute, true),
    Control::By(Step::Minutes, true),
    Control::Slower,
    Control::Pace,
    Control::Faster,
];

/// Where the match on the screen comes from.
pub(crate) enum Way {
    /// A replay.
    Film { screen: Screen, clock: Clock },
    /// A match that others play right now.
    Live { src: Box<dyn Source>, sim: Sim, ended: bool },
}

/// A replay being watched, or a live game as a spectator.
pub struct Viewer {
    pub(crate) way: Way,
    /// The people who watch the same replay at other machines.
    pub room: Option<Room>,
    pub along: Along,
    /// Where it is worth a look.
    pub(crate) moments: Moments,
    /// What everybody at this screen sees: what a player saw, or (0) the whole map.
    pub views: Vec<u8>,
    /// They see all without fog, with the panels of that player ([`crate::look`]): as it begins, and until
    /// somebody wants to know what that player saw.
    pub open: bool,
    pub texture_set: u32,
    pub map: String,
    /// The people at this screen.
    pub(crate) names: Vec<String>,
    pub(crate) choice: Choice,
    pub(crate) header: Header,
    pub(crate) id: Option<String>,
    pub(crate) jumped: bool,
    /// Somebody wants to see how everybody does.
    pub compares: bool,
    /// So many milliseconds it has been on its way.
    waited: f32,
    /// The others are gone: why, and for how many more milliseconds that is said.
    left: Option<(String, f32)>,
    /// The speed that somebody chooses is there again the next time.
    keeps: bool,
}

/// What [`crate::remembered`] calls it.
const SPEED: &str = "replay_speed";

/// So long a frame may calculate.
const FRAME: Duration = Duration::from_millis(40);

impl Viewer {
    pub fn open(path: &Path) -> Result<Viewer> {
        Self::of(read(path)?.0)
    }

    /// Watch a recording, alone at first.
    pub fn of(recording: Recording) -> Result<Viewer> {
        let screen = recording.at_the_beginning()?;
        let film = screen.film();
        let clock = Clock::new(film.start, film.end, screen.game.beat());
        let moments = Moments::of(film, screen.shelf(), rulebook(&recording.header)?);
        Ok(Viewer { moments, ..Self::make(Way::Film { screen, clock }, &recording.header, recording.id) })
    }

    /// Watch with the others in the room, whose replay is here.
    pub fn together(mut room: Room) -> Result<Viewer> {
        let (film, shelf) = room.film().context("the room has no replay")?;
        // (a long one takes a while)
        let loading = room.load();
        let v = Recording::received(film, shelf).and_then(Self::of);
        room.loaded(loading);
        let mut v = v?;
        // (what goes on from here has the rules of then)
        if let Room::Guest(g) = &mut room {
            g.set_rules(rulebook(&v.header)?);
        }
        room.set_beat(v.game().beat());
        let own = room.machine();
        let here = room.setup().map_or(1, |s| s.people.iter().filter(|p| p.machine == own).count());
        v.views = vec![0; here.max(1)];
        // (somebody who has just opened a room wants to tell the others where it is)
        v.along.open = room.is_host();
        v.room = Some(room);
        Ok(v)
    }

    /// Watch `src`, a match that is being played, described by `header`.
    pub fn live(mut src: Box<dyn Source>, header: &Header) -> Result<Viewer> {
        let sim = src.first(rulebook(header)?)?;
        Ok(Self::make(Way::Live { src, sim, ended: false }, header, None))
    }

    fn make(way: Way, header: &Header, id: Option<String>) -> Viewer {
        Viewer {
            way,
            room: None,
            along: Along::default(),
            moments: Moments::default(),
            views: vec![0],
            open: true,
            texture_set: if header.texture_set == 0 { 2 } else { header.texture_set },
            map: header.map.clone(),
            names: Vec::new(),
            choice: Choice::default(),
            header: header.clone(),
            id,
            jumped: false,
            compares: false,
            waited: 0.0,
            left: None,
            keeps: false,
        }
    }

    /// At the speed that was chosen last. (Whoever watches with others begins at the usual one.)
    pub fn as_last_time(&mut self) {
        if let Some(speed) = crate::remembered::get(SPEED).as_f64().filter(|s| *s > 0.0) {
            self.set_speed(speed as f32);
        }
        self.keeps = true;
    }

    pub fn is_live(&self) -> bool {
        matches!(self.way, Way::Live { .. })
    }

    /// See [`Source::taking_part`].
    pub(crate) fn taking_part(&self) -> Option<&Session> {
        if let Way::Live { src, .. } = &self.way { src.taking_part() } else { None }
    }

    /// The people at this screen; each has a view.
    pub fn sit(&mut self, names: Vec<String>) {
        self.views.resize(names.len().max(1), 0);
        self.names = names;
    }

    /// Why everybody watches now, for a moment.
    pub(crate) fn say(&mut self, why: String) {
        self.left = Some((why, 8000.0));
    }

    /// What is watched, if all of it is here.
    pub(crate) fn film(&self) -> Option<(Arc<Film>, Shelf)> {
        match &self.way {
            Way::Film { screen, .. } => Some((screen.film().clone(), screen.shelf().clone())),
            Way::Live { .. } => None,
        }
    }

    /// The match as it is shown.
    pub fn game(&self) -> &Live {
        match &self.way {
            Way::Film { screen, .. } => &screen.game,
            Way::Live { sim, .. } => &sim.game,
        }
    }

    pub fn game_mut(&mut self) -> &mut Live {
        match &mut self.way {
            Way::Film { screen, .. } => &mut screen.game,
            Way::Live { sim, .. } => &mut sim.game,
        }
    }

    /// Ticks where the game here differed from the recording's checksums.
    pub fn desyncs(&self) -> usize {
        match &self.way {
            Way::Film { screen, .. } => screen.differs,
            Way::Live { src, .. } => src.desyncs(),
        }
    }

    /// The tick shown.
    pub fn tick(&self) -> u32 {
        self.game().tick()
    }

    /// What the first of the people here sees.
    pub fn view(&self) -> u8 {
        self.views.first().copied().unwrap_or(0)
    }

    pub fn paused(&self) -> bool {
        matches!(&self.way, Way::Film { clock, .. } if clock.paused)
    }

    pub fn ended(&self) -> bool {
        match &self.way {
            Way::Film { screen, clock } => clock.is_over() && screen.at() == Some(clock.end()),
            Way::Live { ended, .. } => *ended,
        }
    }

    /// How far a jump is that takes a while, in percent.
    pub fn progress(&self) -> Option<u8> {
        if let Way::Film { screen, .. } = &self.way { screen.progress() } else { None }
    }

    /// Times normal.
    pub fn speed(&self) -> f32 {
        if let Way::Film { clock, .. } = &self.way { times(clock.speed) } else { 1.0 }
    }

    /// The match was at another time before: what follows it tick by tick begins anew. Once.
    pub fn take_jumped(&mut self) -> bool {
        std::mem::take(&mut self.jumped)
    }

    /// So many milliseconds of wall-clock time later. `acc`: what has passed of the next tick, in
    /// milliseconds of the match; `on_tick` after each one.
    pub fn advance(&mut self, ms: f32, acc: &mut f32, mut on_tick: impl FnMut(&Match, &[(u8, Order)])) {
        let ms = ms.min(250.0);
        match self.room.take().map(Room::tend) {
            Some(Ok(room)) => self.room = Some(room),
            // (everybody has the whole replay: whoever is left alone just goes on)
            Some(Err(gone)) => self.left = Some((tr!("show-alone", reason = gone.why.as_str()), 8000.0)),
            None => {}
        }
        self.hear(ms);
        self.tend_moments();
        self.tend_choice();
        self.left = self.left.take().map(|(why, left)| (why, left - ms)).filter(|l| l.1 > 0.0);
        if let Some(text) = crate::filming::news() {
            self.say(text);
        }
        match &mut self.way {
            Way::Live { src, sim, ended } => {
                let tick_ms = sim.game.beat().length();
                if src.pump().is_some() {
                    *ended = true;
                }
                // one tick per tick; catch up when far behind (after joining)
                *acc += ms * src.speed();
                let mut n = (*acc / tick_ms) as u64;
                let behind = src.behind();
                if behind > 2 * TICK_RATE as u64 {
                    n = n.max(behind - TICK_RATE as u64);
                }
                let budget = std::time::Instant::now();
                let mut ran = 0;
                while ran < n {
                    let before = sim.game.tick();
                    match src.step(sim) {
                        Ok(true) => {
                            // (the match may have been sent anew)
                            self.jumped |= sim.game.tick() != before + 1;
                            on_tick(&sim.game, &[]);
                        }
                        Ok(false) => break,
                        Err(e) => {
                            log::warn!("spectating: {e:#}");
                            *ended = true;
                            break;
                        }
                    }
                    ran += 1;
                    if budget.elapsed() > FRAME {
                        break;
                    }
                }
                *acc = (*acc - ran as f32 * tick_ms).clamp(0.0, tick_ms);
            }
            Way::Film { screen, clock } => {
                let mine = screen.at();
                if let Some(room) = &mut self.room {
                    room.run_show(ms, mine);
                    if let Some(shared) = room.clock() {
                        *clock = shared.clone();
                    }
                    if let Some(tick) = screen.lacks(clock) {
                        room.want(tick);
                    }
                } else {
                    // (as fast as this machine can)
                    clock.waits = mine.is_none();
                    let mut lead = clock.close();
                    if times(clock.speed) > 32.0 {
                        // (no further ahead than it can calculate: every tick is to be played, not
                        // jumped over)
                        lead = lead.min(screen.half_a_second() + 4);
                    }
                    let most = mine.unwrap_or(clock.tick()) + lead;
                    clock.run(ms, most);
                }
                screen.is_watched = crate::session::is_watched();
                self.jumped |= screen.keep_up(clock, FRAME, |m| on_tick(m, &[])).jumped;
                self.waited = if screen.at().is_none() || clock.waits && self.room.is_some() { self.waited + ms } else { 0.0 };
                let there = screen.at() == Some(clock.tick()) && !clock.is_over();
                *acc = if there { clock.part() * screen.game.beat().length() } else { 0.0 };
            }
        }
    }

    fn tend_moments(&mut self) {
        if !self.is_live() {
            let mut moments = std::mem::take(&mut self.moments);
            moments.tend(self.game());
            self.moments = moments;
        }
    }

    /// Whether the picture is where the clock is.
    pub fn is_there(&self) -> bool {
        match &self.way {
            Way::Film { screen, clock } => screen.at() == Some(clock.tick()),
            Way::Live { .. } => true,
        }
    }

    /// Something worth a line on the screen: what it is waiting for.
    pub fn banner(&self) -> Option<String> {
        if let Some((why, _)) = &self.left {
            return Some(why.clone());
        }
        let (screen, clock) = match &self.way {
            Way::Film { screen, clock } => (screen, clock),
            Way::Live { src, .. } => return src.taking_part().and_then(Session::banner),
        };
        if matches!(&self.room, Some(Room::Guest(g)) if g.host_lost) {
            return Some(tr!("net-host-lost"));
        }
        if let Some(percent) = screen.progress() {
            // (most jumps are there before anybody could read it)
            return (percent < 100 && self.waited > 400.0).then(|| tr!("show-jumping", percent = u32::from(percent)));
        }
        if let Some(waits) = self.choice_banner() {
            return Some(waits);
        }
        let behind = clock.tick().saturating_sub(screen.game.tick());
        let seconds = screen.game.beat().seconds(behind);
        if self.room.is_some() && seconds >= 20 {
            return Some(tr!("show-behind", time = self::clock(seconds).as_str()));
        }
        (clock.waits && self.waited > 400.0).then(|| tr!("show-waits"))
    }

    /// The first person here wants something. False if they may not.
    pub fn ask(&mut self, ask: Ask) -> bool {
        let Way::Film { clock, .. } = &mut self.way else { return false };
        if let Some(room) = &mut self.room {
            let may = room.ask(0, ask);
            if let Some(shared) = room.clock() {
                *clock = shared.clone();
            }
            return may;
        }
        match ask {
            Ask::Pause(on) => clock.paused = on,
            Ask::Speed(speed) => clock.set_speed(speed),
            Ask::Go(tick) => clock.go(tick),
            Ask::Take(_) => return false,
        }
        if self.keeps && matches!(ask, Ask::Speed(_)) {
            crate::remembered::set(SPEED, self.speed().into());
        }
        true
    }

    /// Jump by `seconds` of game time (backwards too).
    pub fn jump(&mut self, seconds: i64) {
        let Way::Film { clock, .. } = &self.way else { return };
        let ticks = seconds * i64::from(self.game().beat().per_second());
        let to = (i64::from(clock.tick()) + ticks).clamp(clock.start().into(), clock.end().into());
        self.ask(Ask::Go(to as u32));
    }

    /// A step back or forth; for a single tick the match has to stand still.
    fn step(&mut self, step: Step, forth: bool) {
        let Way::Film { clock, .. } = &self.way else { return };
        let ticks = step.ticks(self.game().beat());
        let to = if forth { clock.tick().saturating_add(ticks) } else { clock.tick().saturating_sub(ticks) };
        let to = to.clamp(clock.start(), clock.end());
        if step == Step::Tick && !self.paused() {
            self.set_paused(true);
        }
        self.ask(Ask::Go(to));
    }

    /// To so many seconds after its beginning.
    pub fn go_to(&mut self, second: u64) {
        let Way::Film { clock, .. } = &self.way else { return };
        let ticks = second.saturating_mul(self.game().beat().per_second().into());
        let to = u64::from(clock.start()).saturating_add(ticks).min(clock.end().into());
        self.ask(Ask::Go(to as u32));
    }

    /// To this second of the match (not of the recording), and it runs from there.
    pub fn show_second(&mut self, second: u32) {
        self.go_to(u64::from(second).saturating_sub(self.begins_at()));
        self.ask(Ask::Pause(false));
    }

    /// Show `tick` at once, however long it takes: for pictures and tests, not while others watch.
    pub fn seek(&mut self, tick: u32) {
        let Way::Film { screen, clock } = &mut self.way else { return };
        clock.go(tick);
        if let Err(e) = screen.set(clock.tick()) {
            log::warn!("replay: {e}");
        }
        self.jumped = true;
    }

    /// Back to the start.
    pub fn restart(&mut self) {
        let Way::Film { clock, .. } = &self.way else { return };
        let start = clock.start();
        self.ask(Ask::Go(start));
        self.ask(Ask::Pause(false));
    }

    /// (position, length) in seconds of game time.
    pub fn time(&self) -> (u64, u64) {
        let s = |t: u32| self.game().beat().seconds(t);
        match &self.way {
            Way::Film { clock, .. } => (s(clock.tick() - clock.start()), s(clock.end() - clock.start())),
            Way::Live { .. } => (s(self.tick()), s(self.tick())),
        }
    }

    /// The second of the match its beginning is at.
    pub fn begins_at(&self) -> u64 {
        match &self.way {
            Way::Film { clock, .. } => self.game().beat().seconds(clock.start()),
            Way::Live { .. } => 0,
        }
    }

    /// Of a player, on the map.
    pub fn color(&self, p: u8) -> [u8; 4] {
        let [r, g, b] = wusel_formats::gfx::player_color(self.game().color(p).into());
        [r, g, b, 255]
    }

    fn speed_by(&mut self, steps: i8) {
        let Way::Film { clock, .. } = &self.way else { return };
        let (now, row) = (times(clock.speed), speeds(self.room.is_none()));
        let next = if steps > 0 { row.iter().find(|n| times(**n) > now) } else { row.iter().rev().find(|n| times(**n) < now) };
        if let Some(to) = next {
            self.ask(Ask::Speed(*to));
        }
    }

    pub fn faster(&mut self) {
        self.speed_by(1);
    }

    pub fn slower(&mut self) {
        self.speed_by(-1);
    }

    /// The nearest of the speeds there are.
    pub fn set_speed(&mut self, speed: f32) {
        let far = |s: f32| (s.log2() - speed.max(0.01).log2()).abs();
        let speeds = speeds(self.room.is_none());
        let nearest = speeds.iter().min_by(|a, b| far(times(**a)).total_cmp(&far(times(**b))));
        self.ask(Ask::Speed(nearest.copied().unwrap_or(1)));
    }

    pub fn set_paused(&mut self, on: bool) {
        self.ask(Ask::Pause(on));
    }

    /// The players of the game.
    pub fn players(&self) -> u8 {
        self.game().players()
    }

    /// Next view of one of the people here: the whole map, each player's, then together with each
    /// of the others who watch. (If several games are played on the map the screen is that of
    /// Settlers IV, with what the player sees by the rules of his own.)
    pub fn next_view(&mut self, i: usize) {
        let (players, others) = (self.players(), self.company());
        let next = match self.with(i) {
            Some(who) => others.iter().skip_while(|w| **w != who).nth(1).copied(),
            None if self.views.get(i).is_some_and(|v| *v >= players) => others.first().copied(),
            None => None,
        };
        let was_along = self.with(i).is_some();
        self.look_along(i, next);
        if let Some(view) = self.views.get_mut(i).filter(|_| next.is_none()) {
            *view = if *view < players && !was_along { *view + 1 } else { 0 };
        }
    }

    /// One of the people here sees the whole map (0), or what this player saw.
    pub fn choose_view(&mut self, i: usize, player: u8) {
        self.look_along(i, None);
        if let Some(view) = self.views.get_mut(i) {
            *view = player;
        }
    }

    /// All of what a player has, without fog; `None`: the whole map again.
    pub fn look_at(&mut self, player: Option<u8>) {
        if let Some(view) = self.views.first_mut() {
            *view = player.unwrap_or(0);
        }
        self.look_along(0, None);
        self.open = true;
    }

    /// Whether the people here may pause and jump.
    pub fn may_steer(&self) -> bool {
        self.room.as_ref().is_none_or(Room::may_steer)
    }

    /// What can be pressed now, side by side.
    pub fn buttons(&self) -> Vec<Control> {
        use Control::*;
        if self.choice().is_some() {
            return self.choice_buttons();
        }
        let may = !self.is_live() && self.may_steer();
        let steer = if may { &STEERING[..] } else { &[] };
        let view = (self.views.len() == 1).then_some(View(0));
        let players = (1..=self.players()).filter(|p| self.views.contains(p) || self.game().plays(*p));
        let plays_on = may && self.room.as_ref().is_none_or(Room::plays_on);
        let films = crate::filming::offered() || crate::filming::is_on();
        let last = [
            crate::options::may_compare().then_some(Statistics),
            films.then_some(Film),
            plays_on.then_some(PlayOn),
            self.is_shared().then_some(People),
            Some(Sight),
            may.then_some(Present),
        ];
        let whose = std::iter::once(0).chain(players).map(Look);
        steer.iter().copied().chain(view).chain(whose).chain(last.into_iter().flatten()).collect()
    }

    /// And below each other, while a list is open.
    pub fn list(&self) -> Vec<Control> {
        use Control::*;
        if self.choice().is_some() {
            return (1..=self.players()).filter(|p| self.game().plays(*p)).map(Seat).collect();
        }
        let Some(room) = self.room.as_ref().filter(|_| self.along.open) else { return Vec::new() };
        // (each of several people here has a view)
        let views = (0..self.views.len() as u8).filter(|_| self.views.len() > 1).map(View);
        let own = self.with(self.along.at).map(|_| Own);
        let steer = room.is_host().then_some(Steer);
        let code = room.code().map(|_| Code);
        self.company().into_iter().map(With).chain(own).chain(views).chain(steer).chain(code).collect()
    }

    /// What the list is for.
    pub fn title(&self) -> String {
        match () {
            _ if self.company().is_empty() => tr!("show-nobody"),
            _ => tr!("show-list"),
        }
    }

    /// The one of the list that counts now.
    pub fn is_chosen(&self, control: Control) -> bool {
        match control {
            Control::With(who) => self.with(self.along.at) == Some(who),
            Control::Look(p) => self.with(self.along.at).is_none() && self.views.get(self.along.at) == Some(&p),
            Control::Sight => self.open || self.shows_whole_map(),
            control => self.is_taken(control),
        }
    }

    /// Whoever has the bar in hand looks at nobody: there is no fog in that.
    pub fn shows_whole_map(&self) -> bool {
        self.views.get(self.along.at) == Some(&0)
    }

    pub fn press(&mut self, control: Control) {
        match control {
            Control::Slower => self.slower(),
            Control::Faster => self.faster(),
            Control::Pace => self.set_speed(1.0),
            Control::Pause if self.ended() => self.restart(),
            Control::Pause => self.set_paused(!self.paused()),
            Control::View(i) => self.next_view(i.into()),
            Control::Look(p) => self.choose_view(self.along.at, p),
            Control::PlayOn | Control::Seat(_) | Control::Start | Control::Cancel => self.press_choice(control),
            Control::People => self.along.open ^= true,
            Control::With(who) => self.look_along(self.along.at, Some(who).filter(|w| self.with(self.along.at) != Some(*w))),
            Control::Own => self.look_along(self.along.at, None),
            Control::Statistics => self.compares = true,
            Control::Steer => {
                if let Some(Room::Host { lobby, .. }) = &mut self.room {
                    lobby.change(|s| s.show.iter_mut().for_each(|s| s.host_steers ^= true));
                }
            }
            Control::Code => {
                if let Some(code) = self.room.as_ref().and_then(Room::code) {
                    crate::outside::copy(code);
                }
            }
            Control::By(step, forth) => self.step(step, forth),
            Control::Film => crate::filming::press(),
            Control::Sight => self.open ^= true,
            Control::Present => {
                if let Way::Film { clock, .. } = &self.way {
                    let end = clock.end();
                    self.ask(Ask::Go(end));
                }
            }
            Control::Seconds(_) | Control::ToSecond(_) | Control::Ways | Control::Way(_) | Control::Cheats | Control::Win | Control::Lose | Control::Lab => {}
        }
    }

    /// What a key or button stands for ([`wusel_input::action::Context::Replay`]) that somebody
    /// here has pressed.
    pub fn of_action(&self, i: usize, action: Action) -> Option<Control> {
        Some(match action {
            Action::Pause => Control::Pause,
            Action::Faster => Control::Faster,
            Action::Slower => Control::Slower,
            Action::OtherView => Control::View(i as u8),
            Action::Film if crate::filming::offered() || crate::filming::is_on() => Control::Film,
            other => return Control::of_step(other),
        })
    }

    /// What is written on it.
    pub fn label(&self, control: Control) -> String {
        match control {
            Control::Pace => crate::pace::said(self.speed(), None),
            Control::Pause if self.ended() => tr!("replay-again"),
            Control::Pause if self.paused() => tr!("replay-play"),
            Control::Pause => tr!("replay-pause"),
            // (each of several people here has one)
            Control::View(i) if self.views.len() > 1 => format!("{} {}: {}", tr!("replay-view"), i + 1, self.view_name(i.into())),
            Control::View(_) => tr!("replay-view"),
            Control::Look(0) => tr!("replay-whole-map"),
            Control::Sight => tr!("cheats-sight"),
            Control::Look(p) if self.is_nameless(p) && self.game().computer(p).is_some() => tr!("bar-computer", n = u32::from(p)),
            Control::Look(p) => self.settler(p),
            Control::PlayOn => tr!("replay-play-on"),
            Control::Present => tr!("bar-end"),
            Control::Seat(_) | Control::Start | Control::Cancel => self.choice_label(control),
            Control::People if self.along.open => tr!("show-people-done"),
            Control::People => tr!("show-people", n = self.along.names().max(1) as u32),
            Control::With(who) => self.name_of(who).to_owned(),
            Control::Own => tr!("show-look-own"),
            Control::Steer if self.host_steers() => tr!("show-host-steers"),
            Control::Steer => tr!("show-all-steer"),
            Control::Film => match crate::filming::runs() {
                Some(seconds) => tr!("film-end", time = clock(seconds).as_str()),
                None => tr!("film-begin"),
            },
            Control::Code => tr!("show-code", code = self.room.as_ref().and_then(Room::code).unwrap_or("")),
            other => other.step_name(),
        }
    }

    /// What there is to say beside it.
    pub fn note(&self, control: Control) -> String {
        match control {
            Control::With(who) => self.about(who),
            Control::Look(p @ 1..) => self.tribe_of(p),
            Control::People => self.along.names().max(1).to_string(),
            _ => String::new(),
        }
    }

    fn host_steers(&self) -> bool {
        self.room.as_ref().and_then(Room::setup).and_then(|s| s.show.as_ref()).is_some_and(|s| s.host_steers)
    }

    /// What somebody here sees.
    fn view_name(&self, i: usize) -> String {
        match (self.with(i), self.views.get(i)) {
            (Some(who), _) => tr!("show-look", name = self.name_of(who)),
            (_, Some(&p)) if p > 0 => tr!("net-player", player = u32::from(p)),
            _ => tr!("replay-view-all"),
        }
    }

    /// What is going on, for the bar: how fast it goes stands on a button there.
    pub fn state(&self) -> String {
        match () {
            _ if self.is_live() => self.pace(),
            // (whoever cannot change how fast it goes has no button that says it)
            _ if self.may_steer() => tr!("bar-recording"),
            _ => format!("{} · {}", tr!("bar-recording"), self.pace()),
        }
    }

    /// How fast it goes, or why it stands.
    pub fn pace(&self) -> String {
        let speed = self.speed();
        match () {
            _ if self.ended() && self.is_live() => tr!("watch-ended"),
            _ if self.ended() => tr!("replay-ended"),
            _ if self.paused() => tr!("replay-paused"),
            _ if speed >= crate::pace::MOST => crate::pace::label(speed),
            _ => crate::pace::said(speed, None),
        }
    }

    /// Map, time, speed and view in one line.
    pub fn status(&self) -> String {
        let (pos, len) = self.time();
        let state = self.pace();
        let view = self.view_name(0);
        if self.is_live() {
            let line = tr!("watch-status", map = self.map.as_str(), time = clock(pos).as_str(), view = view.as_str());
            return if self.ended() { format!("{line} — {}", tr!("watch-ended")) } else { line };
        }
        let line = tr!(
            "replay-status",
            map = self.map.as_str(),
            time = clock(pos).as_str(),
            length = clock(len).as_str(),
            state = state.as_str()
        );
        if self.views.len() > 1 { line } else { format!("{line} — {view}") }
    }
}

/// `m:ss` or `h:mm:ss`.
pub fn clock(s: u64) -> String {
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::again::{Next, next};
    use crate::table::Seat;
    use wusel_game::game::{Command, Game};

    #[test]
    fn names() {
        let p = Path::new("/x/1763550000-mp41-Big_Map-2.replay");
        assert_eq!(parse_name(p), Some((1763550000, true, 41, "Big_Map-2".into())));
        assert_eq!(slug("Römer & Co"), "R-mer---Co");
        assert_eq!(slug("Rivers 2 × 2"), "Rivers-2x2");
        assert_eq!(clock(3725), "1:02:05");
        assert_eq!(clock(65), "1:05");
        for (games, time) in [(vec![], 172), (vec![GameId::S4], 172), (vec![GameId::Wl], 120), (vec![GameId::S1], 120), (vec![GameId::S3], 120), (vec![GameId::S4, GameId::S2], 120)] {
            assert_eq!(seconds(2415, &Rules::own().word(&games).unwrap_or_default()), time, "{games:?}");
        }
    }

    /// A damaged recording plays up to the damage; one that says it lasts for years does not.
    #[test]
    fn damaged_records() {
        let header = Header { version: "1".into(), started: 1, multiplayer: false, texture_set: 0, map: "m".into(), ..Header::default() };
        let head = serde_json::to_vec(&header).unwrap();
        let mut file = MAGIC.to_vec();
        file.extend((head.len() as u32).to_le_bytes());
        file.extend(&head);
        let mut record = |kind: u8, tick: u64, rest: &[u8]| {
            file.push(kind);
            file.extend((rest.len() as u32 + 8).to_le_bytes());
            file.extend(tick.to_le_bytes());
            file.extend(rest);
        };
        record(KEYFRAME, 5, &[1, 2, 3]);
        record(CHECKSUM, 14, &[0; 8]);
        record(CHECKSUM, u64::MAX - 3, &[0; 8]);
        record(COMMANDS, 20, &[0; 8]);
        let path = std::env::temp_dir().join(format!("wusel-{}-damaged.replay", std::process::id()));
        std::fs::write(&path, &file).unwrap();
        let r = FileReader::open(&path).unwrap();
        assert_eq!((r.start, r.end), (5, 14));
        assert!(r.recording().and_then(Viewer::of).is_err());
        for n in 0..file.len() {
            std::fs::write(&path, &file[..n]).unwrap();
            let _ = FileReader::open(&path).and_then(FileReader::recording);
        }
        std::fs::remove_file(&path).unwrap();
    }

    /// The list knows whom a match was marked for, also when the program did not come to its end.
    #[test]
    fn cheats_are_in_the_list() {
        use wusel_match::cheats::Trick;
        use wusel_s2::{State, data::Nation, geometry::{Pt, Size}, ground::{Land, S2Ground, Surface}, settings::{PlayerSetup, Settings}};
        let tmp = std::env::temp_dir().join(format!("wusel-replay-marks-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let store = FileStore { dir: tmp.clone() };
        let players = [Nation::Romans, Nation::Africans].map(PlayerSetup::human);
        let mut state = State::new(Land::S2(S2Ground::flat(Size::new(64, 64), Surface::MEADOW)), &players, Settings::default()).unwrap();
        state.start(&[Some(Pt::new(16, 16)), Some(Pt::new(48, 48))]).unwrap();
        let mut game: Match = state.into();
        game.agree_on_cheats(true);
        let seats = [(1, Some("Ann".to_owned()), false), (2, Some("Ben".to_owned()), false)];
        let mut rec = Recorder::start_with(&store, &game, true, 0, "meadow", &seats, false).unwrap();
        let path = rec.path.clone();
        let mut run = |ticks: u32, orders: &[(u8, Order)]| {
            for t in 0..ticks {
                let orders = if t == 0 { orders } else { &[] };
                game.step(orders);
                rec.tick(orders, &game);
            }
        };
        run(100, &[]);
        run(100, &[(2, Order::Cheat(Trick::DebugView))]);
        drop(rec);
        let listed = || store.list().pop().map(|e| (e.cheated, e.players)).unwrap();
        let marked = (true, vec!["Ann".to_owned(), "[DEBUG] Ben".to_owned()]);
        assert_eq!(listed(), marked);
        // without the record at the end
        let whole = std::fs::read(&path).unwrap();
        std::fs::write(&path, &whole[..whole.len() - 5]).unwrap();
        assert_eq!(listed(), marked);
        assert_eq!(FileReader::open(&path).unwrap().start, 0);
        let _ = std::fs::remove_dir_all(&tmp);
    }

    /// What goes along with a report plays like the recording, and names nobody.
    #[test]
    fn a_nameless_copy_plays_the_same() {
        use wusel_s2::{State, data::Nation, geometry::{Pt, Size}, ground::{Land, S2Ground, Surface}, settings::{PlayerSetup, Settings}};
        let tmp = std::env::temp_dir().join(format!("wusel-replay-nameless-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let store = FileStore { dir: tmp.clone() };
        let players = [Nation::Romans, Nation::Africans].map(PlayerSetup::human);
        let mut state = State::new(Land::S2(S2Ground::flat(Size::new(64, 64), Surface::MEADOW)), &players, Settings::default()).unwrap();
        state.start(&[Some(Pt::new(16, 16)), Some(Pt::new(48, 48))]).unwrap();
        let mut game: Match = state.into();
        let names = ["Annabel Nowhere".to_owned(), "Benedikt Irgendwo".to_owned()];
        let seats = [(1, Some(names[0].clone()), false), (2, Some(names[1].clone()), true)];
        let mut rec = Recorder::start_with(&store, &game, true, 0, "meadow", &seats, false).unwrap();
        let path = rec.path.clone();
        for _ in 0..KEYFRAME_TICKS as u32 + 100 {
            game.step(&[]);
            rec.tick(&[], &game);
        }
        drop(rec);
        let recording = store.open(&path).unwrap();
        for last in [false, true] {
            let file = nameless(&recording, &names, last).unwrap();
            let there = |what: &str| file.windows(what.len()).any(|w| w == what.as_bytes());
            assert!(!there("Annabel") && !there("Benedikt") && there("Player 1"));
            let copy = tmp.join("copy.replay");
            std::fs::write(&copy, &file).unwrap();
            let again = FileReader::open(&copy).unwrap().recording().unwrap();
            assert_eq!((again.film.start, again.film.end, again.film.states.len()), (0, game.tick(), usize::from(last)));
            assert_eq!(again.header.seats, [(1, Some("Player 1".to_owned()), false), (2, Some("Player 2".to_owned()), true)]);
            let mut v = Viewer::of(again).unwrap();
            v.set_speed(8.0);
            let mut acc = 0.0;
            while !v.ended() {
                v.advance(1000.0, &mut acc, |_, _| {});
            }
            assert_eq!((v.tick(), v.game().state_hash()), (game.tick(), game.state_hash()));
        }
        let _ = std::fs::remove_dir_all(&tmp);
    }

    /// Record a game with commands, play it back: the same state, tick for tick.
    #[test]
    fn record_and_play_back() {
        let Some(data) = wusel_formats::install::find() else {
            eprintln!("no game data: skipped");
            return;
        };
        let rules = Arc::new(Rules4::load(&data, false).unwrap());
        let map = wusel_formats::text::find_ci(&data.join("Map"), "Multiplayer")
            .and_then(|d| std::fs::read_dir(d).ok())
            // the smallest one: every tick is hashed several times
            .and_then(|rd| {
                rd.flatten()
                    .map(|e| e.path())
                    .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("map")))
                    .min_by_key(|p| (p.metadata().map_or(u64::MAX, |m| m.len()), p.clone()))
            })
            .expect("a multiplayer map");
        there_and_back(&map, rules.clone());
        // and of a random map there is only the name
        let random = wusel_game::randmap::Params { seed: 7, size: 256, players: 2, ..Default::default() };
        there_and_back(&wusel_match::setup::random::path_of(&random), rules);
    }

    fn there_and_back(map: &Path, rules: Arc<Rules4>) {
        let tmp = std::env::temp_dir().join(format!("wusel-replay-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let store = FileStore { dir: tmp.clone() };
        let mf = wusel_match::setup::random::settlers_iv(map).unwrap();
        let mut game = Match::from(Game::from_map(&mf, rules).unwrap());
        let mut rec = Recorder::start_with(&store, &game, false, 2, "test map", &[(1, Some("Tester".into()), false)], false).unwrap();
        // past a keyframe, so seeking crosses one
        let n = KEYFRAME_TICKS as u32 + 300;
        // to these ticks, and from the last one on by so many seconds
        let (ticks, jumps) = ([n - 150, 20, 700], [-10, -45, 100, -1000, 95]);
        let (mut at, second) = (i64::from(ticks[2]), i64::from(game.beat().per_second()));
        let goals = jumps.map(|by| {
            at = (at + by * second).clamp(0, n.into());
            at as u32
        });
        // (a difference stays, and to calculate a hash takes longer than the tick itself: only of
        // what is looked at again)
        let looked_at = |t: u32| t % 7 == 0 || t == n || ticks.contains(&t) || goals.contains(&t);
        let mut hashes = std::collections::BTreeMap::from([(0, game.state_hash())]);
        for t in 0..n {
            let cmds = if t % 50 == 7 { vec![(1u8, Command::Wander { player: 1, on: t % 100 == 7 }.into())] } else { Vec::new() };
            game.step(&cmds);
            rec.tick(&cmds, &game);
            if looked_at(game.tick()) {
                hashes.insert(game.tick(), game.state_hash());
            }
        }
        let path = rec.path.clone();
        drop(rec);
        let l = store.list();
        assert_eq!(l.len(), 1, "{l:?}");
        assert_eq!(l[0].players, vec!["Tester".to_string()]);
        let mut v = Viewer::of(store.open(&path).unwrap()).unwrap();
        v.set_speed(8.0);
        let mut acc = 0.0;
        let mut seen = 0;
        while !v.ended() {
            v.advance(1000.0, &mut acc, |g, _| {
                seen += 1;
                if g.tick() % 7 == 0 || g.tick() == n {
                    assert_eq!(g.state_hash(), hashes[&g.tick()], "playback differs at {}", g.tick());
                }
            });
        }
        assert!(v.tick() == n && seen > n / 2);
        assert_eq!(v.desyncs(), 0);
        // in a window, a second at normal speed is a second of the match
        let mut session = crate::session::Session::Replay(Box::new(Viewer::of(store.open(&path).unwrap()).unwrap()));
        let (mut part, mut ran) = (0.0, 0u32);
        for _ in 0..60 {
            session.advance_with(1000.0 / 60.0, &mut part, |_, _| ran += 1);
        }
        assert!(ran.abs_diff(session.running().beat().per_second()) <= 1, "{ran} ticks in a second");
        // jumps land on the same states as the first run, at once or in the background
        for back in ticks {
            v.seek(back);
            assert_eq!((v.tick(), v.game().state_hash()), (back, hashes[&back]));
        }
        v.set_paused(true);
        for (by, to) in jumps.into_iter().zip(goals) {
            v.jump(by);
            let goal = v.time().0;
            let begun = std::time::Instant::now();
            v.advance(10.0, &mut acc, |_, _| {});
            while !v.is_there() {
                assert!(begun.elapsed().as_secs() < 60, "a jump by {by} s never ends");
                std::thread::sleep(Duration::from_millis(5));
                v.advance(5.0, &mut acc, |_, _| {});
            }
            assert_eq!((v.time().0, v.tick()), (goal, to), "a jump by {by} s");
            assert_eq!(v.game().state_hash(), hashes[&to], "after a jump to {to}");
        }
        let (pos, len) = v.time();
        assert!(pos < len);
        // play on from here: player 1 is ours at first
        let at = v.tick();
        v.press(Control::PlayOn);
        v.advance(1.0, &mut acc, |_, _| {});
        assert_eq!(v.choice().map(|s| s.keeper(1)), Some(wusel_match::setup::Keeper::People));
        let (mut behind, begins) = (None, |v: Viewer| {
            let session = crate::session::Session::Replay(Box::new(v));
            assert!(crate::again::is_due(&session));
            session
        });
        v.press(Control::Start);
        let Next::Go(go) = next(begins(v), &mut behind).unwrap() else { panic!("it waits") };
        let seat = Seat { player: None, name: "Tester".into(), device: String::new() };
        assert_eq!(go.seats(&[seat])[0].player, Some(1));
        assert!(!go.session.is_replay() && go.session.running().tick() == at);
        assert!(NEXT_PARENT.lock().unwrap().take().is_some_and(|p| p.tick == u64::from(at)));
        // and back, to the same moment
        let Next::Go(go) = next(go.session, &mut behind).unwrap() else { panic!("it waits") };
        assert!(go.session.is_replay() && behind.is_none() && go.session.running().tick() == at);
        let _ = std::fs::remove_dir_all(&tmp);
    }

    /// A recording cut short (no end record, half a record at the end) plays
    /// up to its last whole record.
    #[test]
    fn truncated_file_plays() {
        let tmp = std::env::temp_dir().join(format!("wusel-replay-cut-{}", std::process::id()));
        std::fs::create_dir_all(&tmp).unwrap();
        let p = tmp.join("1-sp2-x.replay");
        let h = serde_json::to_vec(&Header { version: "x".into(), started: 1, multiplayer: false, texture_set: 2, map: "x".into(), ..Header::default() }).unwrap();
        let mut d = MAGIC.to_vec();
        d.extend((h.len() as u32).to_le_bytes());
        d.extend(&h);
        let mut rec = |kind: u8, p: &[u8]| {
            d.push(kind);
            d.extend((p.len() as u32).to_le_bytes());
            d.extend(p);
        };
        let kf: Vec<u8> = 5u64.to_le_bytes().into_iter().chain(miniz_oxide::deflate::compress_to_vec(b"state", 6)).collect();
        rec(KEYFRAME, &kf);
        rec(COMMANDS, &[9, 0, 0, 0, 0, 0, 0, 0, 1, 2]);
        d.extend([COMMANDS, 50, 0]);
        std::fs::write(&p, &d).unwrap();
        let r = FileReader::open(&p).unwrap();
        assert_eq!((r.start, r.end), (5, 9));
        let film = r.recording().unwrap().film;
        assert_eq!((film.start, film.end, film.orders.len()), (5, 9, 1));
        assert_eq!(wusel_net::msg::decompress(&film.first).unwrap(), b"state");
        let _ = std::fs::remove_dir_all(&tmp);
    }
}
