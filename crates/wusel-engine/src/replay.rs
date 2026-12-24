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
//! spectators: `Source` covers a live game as well as a file).

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use wusel_game::game::MS_PER_TICK;
use wusel_game::rules::Rules as Rules4;
use winit::keyboard::KeyCode;
use wusel_match::live::Live;
use wusel_match::{GameId, Match, Order, Rulebook};
use wusel_net::release::Rules;

pub mod behind;

use crate::session::Pace;
use behind::{Behind, Pack, Tick};

/// Replays kept on this machine; older ones are deleted when a game starts.
pub const KEEP: usize = 40;
/// Ticks per second, rounded.
pub const TICK_RATE: u32 = 1000 / MS_PER_TICK;
/// Keyframes every two minutes of game time (whole game states: megabytes
/// on large maps, seconds to pack with very many players, see [`behind`]).
pub const KEYFRAME_TICKS: u64 = TICK_RATE as u64 * 120;

static RECORDING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);
static TRIAL: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// The replay the next recording plays on from (`Viewer::resumed`).
static NEXT_PARENT: std::sync::Mutex<Option<Parent>> = std::sync::Mutex::new(None);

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
        self.game.step(&orders_of(cmds));
    }

    /// If ticks take long, the next one is begun already, with a tick's recorded commands.
    pub fn look_ahead(&mut self, cmds: Option<&[u8]>) {
        if let Some(cmds) = cmds.filter(|_| self.game.is_slow()) {
            self.game.begin(&orders_of(cmds));
        }
    }

    pub fn checksum(&self) -> u64 {
        self.game.quick_hash()
    }
}

fn orders_of(cmds: &[u8]) -> Vec<(u8, Order)> {
    if cmds.is_empty() { Vec::new() } else { bincode::deserialize(cmds).unwrap_or_default() }
}

fn read_state(state: &[u8], rules: &Rulebook) -> Result<Match> {
    Match::from_bytes(state, rules).map_err(|e| anyhow::anyhow!("replay state: {e}"))
}

/// A tick's commands as recorded.
pub fn tick_bytes(cmds: &[(u8, Order)]) -> Vec<u8> {
    bincode::serialize(cmds).expect("serialize commands")
}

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
    /// The rules it was played by (`wusel_net::release::Rules::word`); as `games`.
    #[serde(default)]
    pub rules: String,
}

impl Header {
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
    ticks * if of_s4 { u64::from(MS_PER_TICK) } else { 50 } / 1000
}

/// A file next to a replay says that it is never deleted to make room.
fn keeper(replay: &Path) -> PathBuf {
    replay.with_extension("keep")
}

pub fn is_kept(replay: &Path) -> bool {
    keeper(replay).is_file()
}

pub fn keep(replay: &Path, on: bool) -> Result<()> {
    let file = keeper(replay);
    match on {
        true => std::fs::write(&file, "")?,
        false if file.exists() => std::fs::remove_file(&file)?,
        false => {}
    }
    Ok(())
}

pub fn delete(replay: &Path) -> Result<()> {
    std::fs::remove_file(replay).with_context(|| replay.display().to_string())?;
    keep(replay, false)
}

/// Replays are named after the map; the beginning of the file's name (when,
/// which kind) stays.
pub fn rename(replay: &Path, name: &str) -> Result<()> {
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
    keep(replay, false)?;
    keep(&new, kept)
}

/// The same for a recording of which only these are known; `rules` may be empty.
pub fn is_ours(version: &str, rules: &str) -> bool {
    if rules.is_empty() { version == env!("CARGO_PKG_VERSION") } else { Rules::own().has(rules) }
}

/// A replay on this machine, for the list.
#[derive(Clone, Debug, Default)]
pub struct Entry {
    pub path: PathBuf,
    pub map: String,
    pub multiplayer: bool,
    pub started: i64,
    /// Humans by name.
    pub players: Vec<String>,
    pub seconds: u64,
    /// Empty if the recording does not say it.
    pub games: Vec<GameId>,
    /// The release that made it, if this one cannot play it.
    pub needs: Option<String>,
}

/// Writes a recording.
pub trait Writer: Send {
    /// One tick ran with `cmds`; `game` is the state after it.
    fn tick(&mut self, cmds: &[(u8, Order)], game: &Match) -> Result<()>;
    /// Close the file; the recording's length in ticks.
    fn finish(&mut self) -> Result<u64>;
    fn path(&self) -> &Path;
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any;
}

/// Where a viewer's ticks come from: a file, or a game being played
/// elsewhere (a spectator's stream).
pub trait Source: Send {
    /// The first state (waits for it on a live game).
    fn first(&mut self, rules: Rulebook) -> Result<Sim>;
    /// Run the next tick; false at the end (or when a live game has no
    /// tick yet).
    fn step(&mut self, sim: &mut Sim) -> Result<bool>;
    /// The commands of the next tick, if there is one and they are known.
    fn coming(&self) -> Option<&[u8]> {
        None
    }
    /// Go to `tick` (files).
    fn seek(&mut self, _sim: &mut Sim, _tick: u64) -> Result<()> {
        Ok(())
    }
    /// The tick shown.
    fn tick(&self) -> u64;
    fn start_tick(&self) -> u64;
    fn end_tick(&self) -> u64;
    /// Ticks where the game here differed from the recording's checksums.
    fn desyncs(&self) -> usize;
    /// Its id, for the `Parent` of a game played on from here.
    fn id(&self) -> Option<String>;
    /// A game being played right now.
    fn live(&self) -> bool {
        false
    }
    /// Live: take what arrived; why it ended, once it did.
    fn pump(&mut self) -> Option<String> {
        None
    }
    /// Live: ticks the stream is ahead of what is shown.
    fn behind(&self) -> u64 {
        0
    }
}

/// Where replays are kept and how they are written and read.
pub trait Store: Send + Sync {
    /// Start a recording of `game` (at its current state). `stream`: the
    /// platform may also serve it to spectators.
    fn create(&self, header: Header, game: &Match, stream: bool) -> Result<Box<dyn Writer>>;
    /// All replays, newest first; those of other rules, too (`Entry::needs`).
    fn list(&self) -> Vec<Entry>;
    /// Any replay files at all (cheap: the main menu's button).
    fn any(&self) -> bool;
    fn open(&self, path: &Path) -> Result<(Header, Box<dyn Source>)>;
}

/// The store in use: the platform's, else the engine's own files.
pub fn store() -> Arc<dyn Store> {
    static OWN: std::sync::OnceLock<Arc<dyn Store>> = std::sync::OnceLock::new();
    crate::platform::get()
        .replays()
        .unwrap_or_else(|| OWN.get_or_init(|| Arc::new(FileStore { dir: crate::paths::user_dir().join("replays") })).clone())
}

pub fn list() -> Vec<Entry> {
    store().list()
}

pub fn any() -> bool {
    store().any()
}

/// Records a running game.
pub struct Recorder {
    writer: Option<Box<dyn Writer>>,
    pub path: PathBuf,
}

impl Recorder {
    /// Start recording `game` (at its current state). `stream`: also for
    /// spectators (where the platform has them).
    pub fn start(game: &Match, multiplayer: bool, texture_set: u32, map: &str, seats: &[SeatInfo], stream: bool) -> Result<Recorder> {
        Self::start_with(&*store(), game, multiplayer, texture_set, map, seats, stream)
    }

    /// [`Recorder::start`] into `store`.
    pub fn start_with(store: &dyn Store, game: &Match, multiplayer: bool, texture_set: u32, map: &str, seats: &[SeatInfo], stream: bool) -> Result<Recorder> {
        let header = Header {
            version: env!("CARGO_PKG_VERSION").into(),
            started: unix_now(),
            multiplayer,
            texture_set,
            map: map.to_string(),
            seats: seats
                .iter()
                .map(|(p, n, bot)| (*p, n.as_ref().map(|n| n.chars().filter(|c| !c.is_control()).take(32).collect()), *bot))
                .collect(),
            parent: NEXT_PARENT.lock().unwrap().take(),
            games: game.games(),
            rules: Rules::own().word(&game.games()).unwrap_or_default(),
        };
        let writer = store.create(header, game, stream)?;
        let path = writer.path().to_path_buf();
        log::info!("recording the game to {}", path.display());
        Ok(Recorder { writer: Some(writer), path })
    }

    /// One tick ran with `cmds`; `game` is the state after it.
    pub fn tick(&mut self, cmds: &[(u8, Order)], game: &Match) {
        let Some(w) = self.writer.as_mut() else { return };
        if let Err(e) = w.tick(cmds, game) {
            log::warn!("replay {}: {e:#}; recording stops", self.path.display());
            self.writer = None;
        }
    }

    /// The store's writer (a platform serving spectators from it).
    pub fn writer_mut(&mut self) -> Option<&mut dyn std::any::Any> {
        self.writer.as_mut().map(|w| w.as_any_mut())
    }

    /// Close the file (also on drop).
    pub fn finish(&mut self) {
        if let Some(mut w) = self.writer.take() {
            match w.finish() {
                Ok(t) => log::info!("replay saved: {} ({t} ticks)", self.path.display()),
                Err(e) => log::warn!("replay {}: {e:#}", self.path.display()),
            }
        }
    }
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
const EXTENSION: &str = "replay";
/// Records: a keyframe (tick, compressed state), the commands of a tick
/// (tick, commands), a checksum (tick, checksum).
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

impl FileStore {
    /// The replay files, newest first (names start with the time).
    fn files(&self) -> Vec<PathBuf> {
        let mut v: Vec<PathBuf> = std::fs::read_dir(&self.dir)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|e| e == EXTENSION))
            .collect();
        v.sort_by_key(|p| std::cmp::Reverse(parse_name(p).map_or(0, |n| n.0)));
        v
    }

    /// Keep the newest `KEEP - 1` replays (one is about to be written).
    fn prune(&self) {
        for old in self.files().into_iter().filter(|p| !is_kept(p)).skip(KEEP - 1) {
            let _ = std::fs::remove_file(old);
        }
    }
}

impl Store for FileStore {
    fn create(&self, header: Header, game: &Match, _stream: bool) -> Result<Box<dyn Writer>> {
        std::fs::create_dir_all(&self.dir).with_context(|| format!("creating {}", self.dir.display()))?;
        self.prune();
        let kind = if header.multiplayer { "mp" } else { "sp" };
        let name = |n: u32| {
            let n = if n == 0 { String::new() } else { n.to_string() };
            self.dir.join(format!("{}{n}-{kind}{}-{}.{EXTENSION}", header.started, header.texture_set, slug(&header.map)))
        };
        let mut n = 0;
        let mut path = name(0);
        while path.exists() {
            n += 1;
            path = name(n);
        }
        let file = std::fs::File::create(&path).with_context(|| format!("recording {}", path.display()))?;
        let mut out = std::io::BufWriter::new(file);
        out.write_all(MAGIC)?;
        let h = serde_json::to_vec(&header)?;
        out.write_all(&(h.len() as u32).to_le_bytes())?;
        out.write_all(&h)?;
        let start = u64::from(game.tick());
        let behind = Behind::new(game, move |game| {
            let mut pack = FilePack { out, start, last: start };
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
                let players = r.header.seats.iter().filter_map(|s| s.1.clone()).collect();
                let seconds = seconds(r.end.saturating_sub(r.start), &r.header.rules);
                let needs = (!r.header.is_ours()).then(|| r.header.version.clone());
                (seconds > 0).then_some(Entry { path, map, multiplayer, started, players, seconds, games: r.header.games, needs })
            })
            .collect()
    }

    fn any(&self) -> bool {
        !self.files().is_empty()
    }

    fn open(&self, path: &Path) -> Result<(Header, Box<dyn Source>)> {
        let r = FileReader::open(path).with_context(|| format!("opening {}", path.display()))?;
        Ok((r.header.clone(), Box::new(r)))
    }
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

    fn path(&self) -> &Path {
        &self.path
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

struct FilePack {
    out: std::io::BufWriter<std::fs::File>,
    start: u64,
    last: u64,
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
        }
        if let Some(game) = &t.state {
            self.keyframe(t.tick, game)?;
        }
        Ok(())
    }

    fn finish(&mut self) -> Result<u64> {
        // the last tick, so the length is known without commands at the end
        self.at(0, self.last, &0u64.to_le_bytes())?;
        self.out.flush()?;
        Ok(self.last - self.start)
    }
}

/// A replay file, read whole.
pub struct FileReader {
    pub header: Header,
    id: String,
    /// Keyframes: tick → compressed state.
    keyframes: std::collections::BTreeMap<u64, Vec<u8>>,
    commands: std::collections::BTreeMap<u64, Vec<u8>>,
    checksums: std::collections::BTreeMap<u64, u64>,
    start: u64,
    end: u64,
    tick: u64,
    desyncs: usize,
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
            id: path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default(),
            keyframes: Default::default(),
            commands: Default::default(),
            checksums: Default::default(),
            start: 0,
            end: 0,
            tick: 0,
            desyncs: 0,
        };
        let mut i = 12 + hl;
        while i + 5 <= data.len() {
            let kind = data[i];
            let len = u32::from_le_bytes(data[i + 1..i + 5].try_into()?) as usize;
            let Some(p) = data.get(i + 5..i + 5 + len) else { break };
            i += 5 + len;
            if p.len() < 8 {
                continue;
            }
            let t = u64::from_le_bytes(p[..8].try_into()?);
            if kind > CHECKSUM || t > u64::from(u32::MAX) {
                // damaged from here on
                break;
            }
            r.end = r.end.max(t);
            match kind {
                KEYFRAME => {
                    r.keyframes.insert(t, p[8..].to_vec());
                }
                COMMANDS => {
                    r.commands.insert(t, p[8..].to_vec());
                }
                CHECKSUM if p.len() >= 16 => {
                    r.checksums.insert(t, u64::from_le_bytes(p[8..16].try_into()?));
                }
                _ => {}
            }
        }
        r.start = *r.keyframes.keys().next().context("the replay is empty")?;
        r.tick = r.start;
        Ok(r)
    }

    fn state(&self, tick: u64) -> Result<Vec<u8>> {
        let c = self.keyframes.get(&tick).context("no keyframe")?;
        wusel_net::msg::decompress(c).context("the replay is damaged")
    }
}

impl Source for FileReader {
    fn first(&mut self, rules: Rulebook) -> Result<Sim> {
        self.tick = self.start;
        Sim::from_state(&self.state(self.start)?, rules)
    }

    fn step(&mut self, sim: &mut Sim) -> Result<bool> {
        if self.tick >= self.end {
            return Ok(false);
        }
        let t = self.tick + 1;
        sim.step(self.commands.get(&t).map_or(&[][..], |c| &c[..]));
        self.tick = t;
        if let Some(&c) = self.checksums.get(&t) {
            if c != sim.checksum() {
                if self.desyncs == 0 {
                    log::debug!("replay differs from the recording at tick {t}");
                }
                self.desyncs += 1;
            }
        }
        Ok(true)
    }

    fn coming(&self) -> Option<&[u8]> {
        (self.tick < self.end).then(|| self.commands.get(&(self.tick + 1)).map_or(&[][..], |c| &c[..]))
    }

    fn seek(&mut self, sim: &mut Sim, tick: u64) -> Result<()> {
        let tick = tick.clamp(self.start, self.end);
        // from the keyframe at or before `tick`, unless we are already
        // between it and the target
        let kf = *self.keyframes.range(..=tick).next_back().map(|(t, _)| t).context("no keyframe")?;
        if !(self.tick >= kf && self.tick <= tick) {
            sim.restore(&self.state(kf)?)?;
            self.tick = kf;
        }
        while self.tick < tick {
            if !self.step(sim)? {
                break;
            }
        }
        Ok(())
    }

    fn tick(&self) -> u64 {
        self.tick
    }

    fn start_tick(&self) -> u64 {
        self.start
    }

    fn end_tick(&self) -> u64 {
        self.end
    }

    fn desyncs(&self) -> usize {
        self.desyncs.min(1)
    }

    fn id(&self) -> Option<String> {
        Some(self.id.clone())
    }
}

// --------------------------------------------------------------- viewer

/// Speeds the viewer steps through.
pub const SPEEDS: [f32; 7] = [0.5, 1.0, 2.0, 4.0, 8.0, 16.0, 32.0];

/// Who plays a seat when a game goes on from a replay.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SeatChoice {
    /// This machine's player.
    Me,
    /// A computer player.
    Ai,
    /// A player who joins over the network.
    Open,
    /// Nobody: the settlement goes on by itself.
    Idle,
}

impl SeatChoice {
    pub fn next(self) -> SeatChoice {
        match self {
            SeatChoice::Me => SeatChoice::Ai,
            SeatChoice::Ai => SeatChoice::Open,
            SeatChoice::Open => SeatChoice::Idle,
            SeatChoice::Idle => SeatChoice::Me,
        }
    }
}

/// What somebody who watches can press.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Control {
    Back,
    Slower,
    Pause,
    Faster,
    Forward,
    /// Whose view: the whole map or a player's.
    View,
    /// Play on from here (opens the seat choice).
    PlayOn,
    /// Seat choice: who plays this one next.
    Seat(u8),
    /// Seat choice: start.
    Start,
    /// Seat choice: back to watching.
    Cancel,
}

/// A game to play on from a replay.
pub struct Resumed {
    pub game: Match,
    pub texture_set: u32,
    /// This machine's player.
    pub me: u8,
    /// Seats for players who join over the network (none: a single-player game).
    pub open: Vec<u8>,
}

/// A replay being watched, or a live game as a spectator.
pub struct Viewer {
    src: Box<dyn Source>,
    pub sim: Sim,
    /// Index into `SPEEDS`.
    pub speed: usize,
    pub paused: bool,
    pub ended: bool,
    /// Whose fog to show (0: the whole map).
    pub view: u8,
    /// Without fog, with the panels of `view` ([`crate::look`]).
    pub open: bool,
    pub texture_set: u32,
    pub map: String,
    /// Seats being chosen to play on from here (`resumed`).
    pub seats: Option<Vec<SeatChoice>>,
    /// Humans of the recording (player numbers), for the default seats.
    humans: Vec<u8>,
}

impl Viewer {
    pub fn open(path: &Path) -> Result<Viewer> {
        let (header, src) = store().open(path)?;
        anyhow::ensure!(header.is_ours(), "{}", tr!("replay-other-release", version = header.version.as_str()));
        Self::with_source(src, &header)
    }

    /// Watch `src` (a file or a live game) described by `header`.
    pub fn with_source(mut src: Box<dyn Source>, header: &Header) -> Result<Viewer> {
        // matches of other games do without Settlers IV
        let book = match wusel_formats::install::find() {
            Some(data) => Arc::new(Rules4::load(&data, header.multiplayer)?).into(),
            None => Rulebook::default(),
        };
        let sim = src.first(book)?;
        Ok(Viewer {
            src,
            sim,
            speed: 1,
            paused: false,
            ended: false,
            view: 0,
            open: false,
            texture_set: if header.texture_set == 0 { 2 } else { header.texture_set },
            map: header.map.clone(),
            seats: None,
            humans: header.humans(),
        })
    }

    pub fn is_live(&self) -> bool {
        self.src.live()
    }

    /// Ticks where the game here differed from the recording's checksums.
    pub fn desyncs(&self) -> usize {
        self.src.desyncs()
    }

    /// The tick shown.
    pub fn tick(&self) -> u64 {
        if self.src.live() { self.sim.game.tick() as u64 } else { self.src.tick() }
    }

    /// Run as many ticks as `ms` of wall-clock time at the chosen speed
    /// cover; `on_tick` after each.
    pub fn advance(&mut self, ms: f32, acc: &mut f32, mut on_tick: impl FnMut(&Match, &[(u8, Order)])) {
        let tick_ms = self.sim.game.tick_ms() as f32;
        if self.src.live() {
            if self.src.pump().is_some() {
                self.ended = true;
            }
            // one tick per tick; catch up when far behind (after joining)
            *acc += ms.min(250.0);
            let mut n = (*acc / tick_ms) as u64;
            let behind = self.src.behind();
            if behind > 2 * TICK_RATE as u64 {
                n = n.max(behind - TICK_RATE as u64);
            }
            let budget = std::time::Instant::now();
            let mut ran = 0;
            while ran < n {
                match self.src.step(&mut self.sim) {
                    Ok(true) => on_tick(&self.sim.game, &[]),
                    Ok(false) => break,
                    Err(e) => {
                        log::warn!("spectating: {e:#}");
                        self.ended = true;
                        break;
                    }
                }
                ran += 1;
                if budget.elapsed().as_millis() > 40 {
                    break;
                }
            }
            *acc = (*acc - ran as f32 * tick_ms).clamp(0.0, tick_ms);
            return;
        }
        if self.paused || self.ended {
            *acc = 0.0;
            return;
        }
        *acc += ms.min(250.0) * SPEEDS[self.speed];
        if *acc >= tick_ms && !Pace::new(ms * SPEEDS[self.speed], tick_ms).allows(&self.sim.game, 0) {
            *acc = tick_ms;
            return;
        }
        // keep a frame short even at high speed
        let budget = std::time::Instant::now();
        while *acc >= tick_ms {
            *acc -= tick_ms;
            match self.src.step(&mut self.sim) {
                Ok(true) => on_tick(&self.sim.game, &[]),
                Ok(false) => {
                    self.ended = true;
                    break;
                }
                Err(e) => {
                    log::warn!("replay: {e:#}");
                    self.ended = true;
                    break;
                }
            }
            if budget.elapsed().as_millis() > 40 {
                *acc = 0.0;
                break;
            }
        }
        self.sim.look_ahead(self.src.coming());
    }

    /// Jump by `seconds` of game time (backwards too).
    pub fn jump(&mut self, seconds: i64) {
        if self.src.live() {
            return;
        }
        let per_s = 1000 / self.sim.game.tick_ms() as i64;
        let to = (self.src.tick() as i64 + seconds * per_s).clamp(self.src.start_tick() as i64, self.src.end_tick() as i64);
        self.seek(to as u64);
    }

    /// To so many seconds after its beginning.
    pub fn go_to(&mut self, second: u64) {
        self.seek(self.src.start_tick() + second * 1000 / u64::from(self.sim.game.tick_ms()));
    }

    /// Go to `tick`.
    pub fn seek(&mut self, tick: u64) {
        if self.src.live() {
            return;
        }
        let to = tick.clamp(self.src.start_tick(), self.src.end_tick());
        if let Err(e) = self.src.seek(&mut self.sim, to) {
            log::warn!("replay seek: {e:#}");
        }
        self.ended = self.src.tick() >= self.src.end_tick();
    }

    /// Back to the start.
    pub fn restart(&mut self) {
        let start = self.src.start_tick();
        self.seek(start);
        self.ended = false;
    }

    /// (position, length) in seconds of game time.
    pub fn time(&self) -> (u64, u64) {
        let s = |t: u64| t * self.sim.game.tick_ms() as u64 / 1000;
        if self.src.live() {
            let t = s(self.sim.game.tick() as u64);
            return (t, t);
        }
        let start = self.src.start_tick();
        (s(self.src.tick() - start), s(self.src.end_tick() - start))
    }

    pub fn faster(&mut self) {
        self.speed = (self.speed + 1).min(SPEEDS.len() - 1);
    }

    /// The nearest of the speeds there are.
    pub fn set_speed(&mut self, speed: f32) {
        let far = |s: f32| (s.log2() - speed.max(0.01).log2()).abs();
        self.speed = (0..SPEEDS.len()).min_by(|a, b| far(SPEEDS[*a]).total_cmp(&far(SPEEDS[*b]))).unwrap_or(1);
    }

    pub fn slower(&mut self) {
        self.speed = self.speed.saturating_sub(1);
    }

    /// The players of the game.
    pub fn players(&self) -> u8 {
        self.sim.game.players()
    }

    /// Next view: the whole map, then each player's. (If several games are played on the map the
    /// screen is that of Settlers IV, with what the player sees by the rules of his own.)
    pub fn next_view(&mut self) {
        self.view = if self.view < self.players() { self.view + 1 } else { 0 };
        self.open = false;
    }

    /// All of what a player has, without fog; `None`: with fog again.
    pub fn look_at(&mut self, player: Option<u8>) {
        self.view = player.unwrap_or(self.view);
        self.open = player.is_some();
    }

    /// What can be pressed now.
    pub fn controls(&self) -> Vec<Control> {
        use Control::*;
        match &self.seats {
            Some(seats) => (1..=seats.len() as u8).map(Seat).chain([Start, Cancel]).collect(),
            None if self.is_live() => vec![View],
            None => vec![Back, Slower, Pause, Faster, Forward, View, PlayOn],
        }
    }

    /// Whether the match is to go on now with the chosen seats ([`Self::resumed`]).
    pub fn press(&mut self, control: Control) -> bool {
        match control {
            Control::Back => self.jump(-30),
            Control::Forward => self.jump(30),
            Control::Slower => self.slower(),
            Control::Faster => self.faster(),
            Control::Pause => {
                if self.ended {
                    self.restart();
                    self.paused = false;
                } else {
                    self.paused = !self.paused;
                }
            }
            Control::View => self.next_view(),
            Control::PlayOn => self.choose_seats(),
            Control::Seat(p) => self.cycle_seat(p),
            Control::Start => return true,
            Control::Cancel => self.seats = None,
        }
        false
    }

    pub fn key(&self, key: KeyCode) -> Option<Control> {
        Some(match key {
            KeyCode::Space | KeyCode::KeyP | KeyCode::Pause => Control::Pause,
            KeyCode::Equal | KeyCode::NumpadAdd | KeyCode::BracketRight => Control::Faster,
            KeyCode::Minus | KeyCode::NumpadSubtract | KeyCode::BracketLeft => Control::Slower,
            KeyCode::Comma | KeyCode::PageUp => Control::Back,
            KeyCode::Period | KeyCode::PageDown => Control::Forward,
            KeyCode::KeyV | KeyCode::Tab => Control::View,
            KeyCode::Enter | KeyCode::NumpadEnter if self.seats.is_some() => Control::Start,
            KeyCode::Escape if self.seats.is_some() => Control::Cancel,
            _ => return None,
        })
    }

    /// What is written on it.
    pub fn label(&self, control: Control) -> String {
        match control {
            Control::Back => tr!("replay-back"),
            Control::Forward => tr!("replay-forward"),
            Control::Slower => tr!("replay-slower"),
            Control::Faster => tr!("replay-faster"),
            Control::Pause if self.ended => tr!("replay-again"),
            Control::Pause if self.paused => tr!("replay-play"),
            Control::Pause => tr!("replay-pause"),
            Control::View => tr!("replay-view"),
            Control::PlayOn => tr!("replay-play-on"),
            Control::Seat(p) => {
                let who = match self.seats.as_ref().and_then(|s| s.get(p as usize - 1)) {
                    Some(SeatChoice::Me) => tr!("resume-me"),
                    Some(SeatChoice::Ai) => tr!("resume-ai"),
                    Some(SeatChoice::Open) => tr!("resume-open"),
                    _ => tr!("resume-idle"),
                };
                format!("{}: {who}", tr!("net-player", player = p as u32))
            }
            Control::Start if self.seats.as_ref().is_some_and(|s| s.contains(&SeatChoice::Open)) => tr!("resume-host"),
            Control::Start => tr!("resume-start"),
            Control::Cancel => tr!("resume-cancel"),
        }
    }

    /// Map, time, speed and view in one line.
    pub fn status(&self) -> String {
        let (pos, len) = self.time();
        let speed = SPEEDS[self.speed];
        let state = if self.ended {
            tr!("replay-ended")
        } else if self.paused {
            tr!("replay-paused")
        } else if speed < 1.0 {
            "½×".to_string()
        } else {
            format!("{speed}×")
        };
        let view = match self.view {
            0 => tr!("replay-view-all"),
            p => tr!("net-player", player = p as u32),
        };
        if self.is_live() {
            let line = tr!("watch-status", map = self.map.as_str(), time = clock(pos).as_str(), view = view.as_str());
            return if self.ended { format!("{line} — {}", tr!("watch-ended")) } else { line };
        }
        let line = tr!(
            "replay-status",
            map = self.map.as_str(),
            time = clock(pos).as_str(),
            length = clock(len).as_str(),
            state = state.as_str()
        );
        format!("{line} — {view}")
    }

    /// Open the seat choice to play on from here (pauses).
    pub fn choose_seats(&mut self) {
        if self.is_live() {
            return;
        }
        self.paused = true;
        let g = &self.sim.game;
        let me = self.humans.first().copied().unwrap_or(1);
        self.seats = Some(
            (1..=self.players())
                .map(|p| {
                    if p == me {
                        SeatChoice::Me
                    } else if g.defeated(p) {
                        SeatChoice::Idle
                    } else {
                        SeatChoice::Ai
                    }
                })
                .collect(),
        );
    }

    /// Next choice for player `p`. One seat is ours, always: it moves
    /// when another one is taken.
    pub fn cycle_seat(&mut self, p: u8) {
        let Some(seats) = self.seats.as_mut() else { return };
        let i = p as usize - 1;
        let Some(c) = seats.get(i).copied() else { return };
        if c == SeatChoice::Me {
            return;
        }
        let next = c.next();
        if next == SeatChoice::Me {
            for s in seats.iter_mut().filter(|s| **s == SeatChoice::Me) {
                *s = SeatChoice::Ai;
            }
        }
        seats[i] = next;
    }

    /// The game to play on from here with the chosen seats. The next
    /// recording names this replay as its parent.
    pub fn resumed(&mut self) -> Result<Resumed> {
        anyhow::ensure!(!self.src.live(), "a live game cannot be played on");
        let seats = self.seats.clone().context("no seats chosen")?;
        let mut game = Match::clone(&self.sim.game);
        let me = seats.iter().position(|&s| s == SeatChoice::Me).context("no seat for you")? as u8 + 1;
        let mut open = Vec::new();
        for (i, &c) in seats.iter().enumerate() {
            let p = i as u8 + 1;
            let level = game.ai_level(p);
            match c {
                SeatChoice::Ai if level == 0 => {
                    let computer = wusel_match::ai::stand_in(game.tribe(p));
                    game.set_computer(p, computer);
                }
                SeatChoice::Ai => {}
                _ if level > 0 => game.set_computer(p, None),
                _ => {}
            }
            if c == SeatChoice::Open {
                open.push(p);
            }
        }
        let tick = self.src.tick();
        *NEXT_PARENT.lock().unwrap() = self.src.id().map(|id| Parent { id, tick });
        Ok(Resumed { game, texture_set: self.texture_set, me, open })
    }
}

/// `YYYY-MM-DD HH:MM` of a Unix time, where the player lives.
pub fn date(t: i64) -> String {
    date_in(t, jiff::tz::TimeZone::system())
}

fn date_in(t: i64, zone: jiff::tz::TimeZone) -> String {
    let time = jiff::Timestamp::from_second(t).unwrap_or_default().to_zoned_datetime(zone);
    time.strftime("%Y-%m-%d %H:%M").to_string()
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
    use wusel_game::game::{Command, Game};

    #[test]
    fn names() {
        let p = Path::new("/x/1763550000-mp41-Big_Map-2.replay");
        assert_eq!(parse_name(p), Some((1763550000, true, 41, "Big_Map-2".into())));
        assert_eq!(slug("Römer & Co"), "R-mer---Co");
        assert_eq!(slug("Rivers 2 × 2"), "Rivers-2x2");
        assert_eq!(clock(3725), "1:02:05");
        assert_eq!(clock(65), "1:05");
        for (games, time) in [(vec![], 171), (vec![GameId::S4], 171), (vec![GameId::Wl], 120), (vec![GameId::S1], 120), (vec![GameId::S3], 120), (vec![GameId::S4, GameId::S2], 120)] {
            assert_eq!(seconds(2415, &Rules::own().word(&games).unwrap_or_default()), time, "{games:?}");
        }
        assert_eq!(date_in(1763550000, jiff::tz::TimeZone::UTC), "2025-11-19 11:00");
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
        assert!(r.state(5).is_err());
        for n in 0..file.len() {
            std::fs::write(&path, &file[..n]).unwrap();
            let _ = FileReader::open(&path);
        }
        std::fs::remove_file(&path).unwrap();
    }

    /// Record a game with commands, play it back: the same state, tick for tick.
    #[test]
    fn record_and_play_back() {
        let Some(data) = wusel_formats::install::find() else {
            eprintln!("no game data: skipped");
            return;
        };
        let tmp = std::env::temp_dir().join(format!("wusel-replay-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let store = FileStore { dir: tmp.clone() };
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
        let mf = wusel_game::randmap::open_map(&map).unwrap();
        let mut game = Match::from(Game::from_map(&mf, rules).unwrap());
        let mut rec = Recorder::start_with(&store, &game, false, 2, "test map", &[(1, Some("Tester".into()), false)], false).unwrap();
        let mut hashes = Vec::new();
        // past a keyframe, so seeking crosses one
        let n = KEYFRAME_TICKS as u32 + 300;
        for t in 0..n {
            let cmds = if t % 50 == 7 { vec![(1u8, Command::Wander { player: 1, on: t % 100 == 7 }.into())] } else { Vec::new() };
            game.step(&cmds);
            rec.tick(&cmds, &game);
            hashes.push(game.state_hash());
        }
        let path = rec.path.clone();
        drop(rec);
        let l = store.list();
        assert_eq!(l.len(), 1, "{l:?}");
        assert_eq!(l[0].players, vec!["Tester".to_string()]);
        let (header, src) = store.open(&path).unwrap();
        let mut v = Viewer::with_source(src, &header).unwrap();
        v.speed = SPEEDS.len() - 1;
        let mut got = Vec::new();
        let mut acc = 0.0;
        while !v.ended {
            v.advance(1000.0, &mut acc, |g, _| got.push(g.state_hash()));
        }
        assert_eq!(got.len(), hashes.len());
        assert!(got == hashes, "playback differs");
        assert_eq!(v.desyncs(), 0);
        // in a window, a second at normal speed is a second of the match
        let (header, src) = store.open(&path).unwrap();
        let mut session = crate::session::Session::Replay(Box::new(Viewer::with_source(src, &header).unwrap()));
        let (mut part, mut ran) = (0.0, 0u32);
        for _ in 0..60 {
            session.advance_with(1000.0 / 60.0, &mut part, |_, _| ran += 1);
        }
        assert!(ran.abs_diff(1000 / session.running().tick_ms()) <= 1, "{ran} ticks in a second");
        // jumps land on the same states as the first run
        for back in [-10, -100, 30] {
            v.jump(back);
            let t = v.tick() as usize;
            assert_eq!(v.sim.game.state_hash(), hashes[t - 1], "after a jump to {t}");
        }
        let (pos, len) = v.time();
        assert!(pos < len);
        // play on from here: player 1 stays ours
        v.choose_seats();
        assert_eq!(v.seats.as_ref().unwrap()[0], SeatChoice::Me);
        v.cycle_seat(1);
        assert_eq!(v.seats.as_ref().unwrap()[0], SeatChoice::Me);
        let at = v.tick();
        let r = v.resumed().unwrap();
        assert_eq!((r.me, r.open.len()), (1, 0));
        assert_eq!(r.game.tick() as u64, at);
        assert!(NEXT_PARENT.lock().unwrap().take().is_some_and(|p| p.tick == at));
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
        assert_eq!(r.state(5).unwrap(), b"state");
        let _ = std::fs::remove_dir_all(&tmp);
    }
}
