//! Replays of the Warpzone build: the kit's recordings under
//! `<wz home>/replays/<game id>/` (the launcher lists and opens them), and the
//! host's recording streamed to the room's spectators.
//!
//! The file name carries what the viewer needs before the first keyframe:
//! `<start>-<kind><texture set>-<map>.wuselreplay` (`.wzreplay` before; Warpzone's launcher
//! lists both, see `[replays]` in the descriptor). The kind tells whether people at
//! several machines played (`mp`, `np`) or not (`sp`, `ap`), and which of the two tables of
//! values Settlers IV was played with: that of network games (`mp`, `ap`) or the other
//! one. The header's `seed` holds the texture set and the table, too, for spectators,
//! who get the stream without a file name. Each tick's
//! commands are one input on seat 0 (bincode `Vec<(player, Command)>`).

use anyhow::{Context, Result};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use warpzone_kit::replay::{
    ReplayGame, ReplayHeader, ReplayOptions, ReplayParent, ReplayParticipant, ReplayPlayer, ReplayReader, ReplaySeat,
    ReplayWriter, SeatInput, StreamChunk,
};
use warpzone_kit::spectate::{DEFAULT_BYTES_PER_SECOND, SPECTATOR_CHANNEL, SpectatorFeed, SpectatorReceiver};
use wusel_engine::replay::behind::{Behind, Pack, Tick};
use wusel_engine::replay::{EXTENSION, Entry, FileStore, Header, KEYFRAME_TICKS, LATER, Parent, Recording, SHELF, Sim, Source, Store, TICK_RATE, Viewer, Writer, tick_bytes};
use wusel_engine::session::Session;
use wusel_match::{Match, Order, Rulebook};
use wusel_net::msg;
use wusel_net::show::{Film, Shelf};

pub const GAME_ID: &str = crate::wz::GAME_ID;

fn dir() -> PathBuf {
    warpzone_kit::replay::local_dir(GAME_ID)
}

/// A game being recorded, as the kit's writer sees it: what [`Behind`] has handed over about a
/// tick. (Both count the ticks alike, so what the kit asks for is there.)
struct Recorded<'a> {
    state: Option<&'a Match>,
    checksum: Option<u64>,
}

impl ReplayGame for Recorded<'_> {
    fn snapshot(&self) -> Vec<u8> {
        self.state.expect("a state where one is due").to_bytes()
    }
    fn restore(&mut self, _: &[u8]) -> warpzone_kit::Result<()> {
        Err(warpzone_kit::Error::Other("a recording does not restore".into()))
    }
    fn step(&mut self, _: u64, _: &[SeatInput<'_>]) {}
    fn checksum(&self) -> u64 {
        self.checksum.expect("a checksum where one is due")
    }
}

/// The engine's simulation as the kit's receiver drives it.
struct Kit<'a>(&'a mut Sim);

impl ReplayGame for Kit<'_> {
    fn snapshot(&self) -> Vec<u8> {
        self.0.snapshot()
    }
    fn restore(&mut self, state: &[u8]) -> warpzone_kit::Result<()> {
        self.0.restore(state).map_err(|e| warpzone_kit::Error::Other(format!("{e:#}")))
    }
    fn step(&mut self, _: u64, inputs: &[SeatInput<'_>]) {
        self.0.game.step(&orders_in(inputs));
    }
    fn checksum(&self) -> u64 {
        self.0.checksum()
    }
}

fn slug(s: &str) -> String {
    let s: String = s.chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' { c } else { '-' }).take(40).collect();
    if s.is_empty() { "game".into() } else { s }
}

/// What the file name says.
struct Name {
    started: i64,
    multiplayer: bool,
    network_values: bool,
    texture_set: u32,
    map: String,
}

fn parse_name(path: &Path) -> Option<Name> {
    let stem = path.file_stem()?.to_str()?;
    let mut it = stem.splitn(3, '-');
    let started = it.next()?.parse().ok()?;
    let (kind, texture_set) = it.next()?.split_at_checked(2)?;
    Some(Name {
        started,
        multiplayer: matches!(kind, "mp" | "np"),
        network_values: matches!(kind, "mp" | "ap"),
        texture_set: texture_set.parse().ok()?,
        map: it.next().unwrap_or("").to_string(),
    })
}

fn kind(multiplayer: bool, network_values: bool) -> &'static str {
    match (multiplayer, network_values) {
        (true, true) => "mp",
        (true, false) => "np",
        (false, true) => "ap",
        (false, false) => "sp",
    }
}

/// In the header's `seed` beside the texture set: played without the values of network games.
const OWN_VALUES: u64 = 1 << 32;

/// There, too, and only for spectators: the match is a secret one, and they see it [`LATER`].
const SECRET: u64 = 1 << 33;

fn files() -> Vec<PathBuf> {
    files_in(&dir())
}

/// The kit's recordings in a folder, newest first. Those of an older release get today's ending;
/// where that name is taken they stay as they are.
fn files_in(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == EXTENSION || e == warpzone_kit::replay::EXTENSION) && is_kits(p))
        .map(|p| {
            let new = p.with_extension(EXTENSION);
            let moved = p != new && !new.exists() && std::fs::rename(&p, &new).is_ok();
            if moved { new } else { p }
        })
        .collect();
    v.sort_by_key(|p| std::cmp::Reverse(parse_name(p).map_or(0, |n| n.started)));
    v
}

/// What a recording is called by those that were played on from it: made of the whole file, so it
/// is only looked for when there is one, and kept.
fn id_of(path: &Path) -> Option<String> {
    // (by its length, too: one may still be written)
    static KNOWN: Mutex<BTreeMap<(PathBuf, u64), Option<String>>> = Mutex::new(BTreeMap::new());
    let mut known = KNOWN.lock().unwrap_or_else(|e| e.into_inner());
    known.entry((path.to_path_buf(), path.metadata().ok()?.len())).or_insert_with(|| ReplayReader::open(path).ok()?.id().ok()).clone()
}

/// The kit's files and spectator streams. What the engine has recorded before anybody here played
/// over Warpzone is in its own folder, and stays there; the list has both.
pub struct KitStore;

fn earlier() -> FileStore {
    FileStore { dir: wusel_engine::paths::user_dir().join("replays") }
}

/// (by what is in it: people call their files what they like)
pub fn is_kits(path: &Path) -> bool {
    warpzone_protocol::replay::is_replay_file(path)
}

/// For a file that somebody has given another name: what its header says.
fn named_by(h: &ReplayHeader, path: &Path) -> Name {
    let people = h.participants.iter().filter(|p| h.seats.iter().any(|s| s.seat == p.seat && !s.bot)).count();
    Name {
        started: h.started,
        multiplayer: people > 1,
        network_values: h.seed & OWN_VALUES == 0,
        texture_set: h.seed as u32,
        map: path.file_stem().unwrap_or_default().to_string_lossy().into_owned(),
    }
}

/// A recording into a kit file (and the spectators' stream).
pub struct KitWriter {
    behind: Behind,
    path: PathBuf,
    feed: Option<SpectatorFeed>,
    /// With spectators.
    stream: Option<Arc<Mutex<Stream>>>,
    delay_s: u32,
    /// A secret match is over, and since then the feed may send as much again.
    filled: Option<Instant>,
}

/// What is written and not yet with the spectators' feed.
#[derive(Default)]
struct Stream {
    /// As soon as the file has begun.
    header: Option<ReplayHeader>,
    chunks: Vec<StreamChunk>,
    tick: u64,
}

/// Writes the kit's file, on the recording's thread.
struct KitPack {
    writer: Option<ReplayWriter<Box<dyn std::io::Write + Send>>>,
    stream: Option<Arc<Mutex<Stream>>>,
}

impl KitPack {
    /// What was written goes to the spectators.
    fn hand_over(&mut self) {
        let (Some(w), Some(stream)) = (&mut self.writer, &self.stream) else { return };
        let mut s = stream.lock().unwrap();
        s.chunks.extend(w.take_stream());
        s.tick = w.tick();
    }
}

impl Pack for KitPack {
    fn tick(&mut self, t: Tick) -> Result<()> {
        let w = self.writer.as_mut().context("closed")?;
        if !t.orders.is_empty() {
            w.input(0, &t.orders)?;
        }
        if let Some(marks) = t.marks {
            w.record_event(CHEATS, &serde_json::json!({ "debug": &marks[1..] }))?;
        }
        w.end_tick(&Recorded { state: t.state.as_deref(), checksum: t.checksum }, None)?;
        self.hand_over();
        Ok(())
    }

    fn finish(&mut self) -> Result<u64> {
        Ok(self.writer.take().context("closed")?.finish()?.duration_ticks)
    }
}

impl Store for KitStore {
    fn create(&self, h: Header, game: &Match, stream: bool) -> Result<Box<dyn Writer>> {
        let dir = dir();
        let header = ReplayHeader {
            game: GAME_ID.into(),
            game_version: env!("CARGO_PKG_VERSION").into(),
            rules: crate::release::number(&h.rules),
            build: crate::release::build(&h.rules),
            data_hash: None,
            lockfile: None,
            // what a spectator needs before the first keyframe
            seed: h.texture_set as u64 | if h.network_values() { 0 } else { OWN_VALUES },
            tick_rate: TICK_RATE,
            started: h.started,
            seats: h
                .seats
                .iter()
                .map(|(p, _, bot)| ReplaySeat { seat: *p as u32, team: None, bot: *bot })
                .chain(std::iter::once(ReplaySeat { seat: 0, team: None, bot: true }))
                .collect(),
            participants: h
                .seats
                .iter()
                .filter_map(|(p, n, _)| n.as_ref().map(|n| ReplayParticipant { seat: *p as u32, account: None, name: Some(n.clone()) }))
                .collect(),
            parent: h.parent.as_ref().map(|p| ReplayParent { replay: p.id.clone(), tick: p.tick }),
            ..Default::default()
        };
        let kind = kind(h.multiplayer, h.network_values());
        let mut path = dir.join(format!("{}-{kind}{}-{}.{EXTENSION}", h.started, h.texture_set, slug(&h.map)));
        let mut n = 1;
        while path.exists() {
            path = dir.join(format!("{}{n}-{kind}{}-{}.{EXTENSION}", h.started, h.texture_set, slug(&h.map)));
            n += 1;
        }
        let options = ReplayOptions { keyframe_ticks: KEYFRAME_TICKS, stream, ..Default::default() };
        let file: Box<dyn std::io::Write + Send> = match stream {
            // (the match has its own file)
            true => Box::new(std::io::sink()),
            // (the name is taken from now on, and a folder nobody may write to is noticed here)
            false => {
                let file = std::fs::create_dir_all(&dir).and_then(|()| std::fs::File::create(&path));
                Box::new(file.with_context(|| format!("recording {}", path.display()))?)
            }
        };
        let stream = stream.then(Arc::<Mutex<Stream>>::default);
        let to = stream.clone();
        let behind = Behind::new(game, move |game| {
            let first = Recorded { state: Some(game), checksum: Some(game.quick_hash()) };
            let writer = ReplayWriter::start(file, header, options, &first, None)?;
            if let Some(s) = &to {
                s.lock().unwrap().header = Some(writer.header().clone());
            }
            let mut pack = KitPack { writer: Some(writer), stream: to };
            pack.hand_over();
            Ok(pack)
        })?;
        Ok(Box::new(KitWriter { behind, path, feed: None, stream, delay_s: 0, filled: None }))
    }

    fn list(&self) -> Vec<Entry> {
        let files = files();
        let began = |id: &str| files.iter().find(|p| id_of(p).as_deref() == Some(id)).and_then(|p| parse_name(p)).map_or(0, |n| n.started);
        let mut all: Vec<Entry> = files
            .iter()
            .cloned()
            .filter_map(|path| {
                let Name { started, multiplayer, map, .. } = parse_name(&path)?;
                let mut r = ReplayReader::open(&path).ok()?;
                let (cheated, debug) = marks_of(&mut r);
                let h = r.header();
                let known = |seat: u32, name: &str| if debug.contains(&seat) { wusel_match::cheats::marked(name) } else { name.to_owned() };
                let players = h.participants.iter().filter_map(|p| Some(known(p.seat, p.name.as_ref()?))).collect();
                let rules = crate::release::rules_of(&h.game_version, &h.build);
                let seconds = wusel_engine::replay::seconds(r.duration_ticks(), &rules);
                let needs = (!wusel_engine::replay::is_ours(&h.game_version, &rules)).then(|| h.game_version.clone());
                let parent = h.parent.as_ref().map(|p| (began(&p.replay), wusel_engine::replay::seconds(p.tick, &rules)));
                (seconds > 0).then_some(Entry { path, map, multiplayer, started, players, seconds, needs, parent, cheated, ..Entry::default() })
            })
            .collect();
        all.extend(earlier().list());
        all.sort_by_key(|e| std::cmp::Reverse(e.started));
        all
    }

    fn any(&self) -> bool {
        !files().is_empty() || earlier().any()
    }

    fn open(&self, path: &Path) -> Result<Recording> {
        if !is_kits(path) {
            return earlier().open(path);
        }
        let mut reader = ReplayReader::open(path).with_context(|| format!("opening {}", path.display()))?;
        let id = reader.id().ok();
        anyhow::ensure!(reader.header().game == GAME_ID, "not a replay of this game");
        let h = reader.header();
        let Name { started, multiplayer, network_values, texture_set, map } = parse_name(path).unwrap_or_else(|| named_by(h, path));
        let names: BTreeMap<u32, String> =
            h.participants.iter().filter_map(|p| p.name.clone().map(|n| (p.seat, n))).collect();
        let header = Header {
            version: h.game_version.clone(),
            started,
            multiplayer,
            texture_set,
            map,
            seats: h.seats.iter().filter(|s| s.seat > 0).map(|s| (s.seat as u8, names.get(&s.seat).cloned(), s.bot)).collect(),
            parent: h.parent.as_ref().map(|p| Parent { id: p.replay.clone(), tick: p.tick }),
            games: Vec::new(),
            map_of: None,
            rules: crate::release::rules_of(&h.game_version, &h.build),
            network_values: Some(network_values),
        };
        let mut player = ReplayPlayer::new(reader)?;
        let film = film(&mut player, &header).with_context(|| format!("reading {}", path.display()))?;
        // (the kit counts from the beginning of the file, the film as the match does)
        let (first, start) = (player.start_tick(), film.start);
        let (player, path) = (Mutex::new(player), path.to_path_buf());
        let shelf = Shelf::of(SHELF, &film.states, move |tick| {
            let mut player = player.lock().unwrap_or_else(|e| e.into_inner());
            match player.reader().keyframe(first + u64::from(tick - start)) {
                Ok(k) => Some(msg::compress(&k.state)),
                Err(e) => {
                    log::warn!("{}: {e}", path.display());
                    None
                }
            }
        });
        Recording::new(header, id, film, shelf)
    }
}

/// Takes the orders out of a file, without playing them.
struct Orders {
    first: u64,
    of: BTreeMap<u32, Vec<u8>>,
}

impl ReplayGame for Orders {
    fn snapshot(&self) -> Vec<u8> {
        Vec::new()
    }
    fn restore(&mut self, _: &[u8]) -> warpzone_kit::Result<()> {
        Ok(())
    }
    fn step(&mut self, tick: u64, inputs: &[SeatInput<'_>]) {
        let orders = orders_in(inputs);
        if !orders.is_empty() {
            // (the film names a tick by what is there after it)
            self.of.insert((tick - self.first) as u32 + 1, tick_bytes(&orders));
        }
    }
    fn checksum(&self) -> u64 {
        0
    }
}

fn orders_in(inputs: &[SeatInput<'_>]) -> Vec<(u8, Order)> {
    inputs.iter().filter_map(|i| bincode::deserialize::<Vec<(u8, Order)>>(i.data).ok()).flatten().collect()
}

/// Everything of a kit file but the states in between.
fn film(player: &mut ReplayPlayer<std::fs::File>, header: &Header) -> Result<Film> {
    let (from, to) = (player.start_tick(), player.end_tick());
    anyhow::ensure!(to - from < u64::from(u32::MAX / 2), "it is too long");
    let tick = |t: u64| (t - from) as u32;
    let mut orders = Orders { first: from, of: BTreeMap::new() };
    while player.step(&mut orders)? {}
    let reader = player.reader();
    let state = reader.keyframe(from)?.state;
    let mut film = Film {
        head: Vec::new(),
        start: 0,
        end: tick(to),
        first: msg::compress(&state),
        orders: orders.of,
        checksums: reader.checksums()?.into_iter().filter(|c| c.0 > from).map(|(t, c)| (tick(t), c)).collect(),
        states: reader.keyframe_ticks().into_iter().filter(|t| *t > from).map(tick).collect(),
    };
    // (a match that comes from a savegame does not begin at 0)
    let begin = Match::from_bytes(&state, &wusel_engine::replay::rulebook(header)?).map_err(|e| anyhow::anyhow!("{e}"))?;
    film.begin_at(begin.tick());
    Ok(film)
}

/// The event when somebody has cheated: from then on the match counts for nothing. It holds who
/// had the debug view until then.
const CHEATS: &str = "cheats";

/// Whether somebody cheated in it, and who had the debug view.
fn marks_of<R: std::io::Read + std::io::Seek>(r: &mut ReplayReader<R>) -> (bool, Vec<u32>) {
    let events = r.events().unwrap_or_default();
    let of = |e: &warpzone_kit::replay::TimelineEvent| serde_json::from_value::<Vec<u32>>(e.data["debug"].clone()).unwrap_or_default();
    let all: Vec<_> = events.iter().filter(|e| e.kind == CHEATS).collect();
    (!all.is_empty(), all.into_iter().flat_map(of).collect())
}

impl Writer for KitWriter {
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

impl KitWriter {
    /// Host: serve the room's spectators (every frame). `events`: their
    /// comings and goings since the last call; `delay_s`: how far behind they are;
    /// `opened`: whether a secret match is over ([`Recorder::is_opened`](wusel_engine::replay::Recorder::is_opened)),
    /// and they get what they have not seen at once.
    /// `false`: nothing of it was taken yet, the recording has not begun.
    pub fn serve(&mut self, link: &mut dyn warpzone_kit::spectate::SpectatorLink, events: &[warpzone_core::client::Event], delay_s: u32, opened: Option<bool>) -> bool {
        let Some(stream) = &self.stream else { return true };
        let (header, chunks, tick) = {
            let mut s = stream.lock().unwrap();
            (s.header.take(), std::mem::take(&mut s.chunks), s.tick)
        };
        if let Some(mut h) = header {
            h.seed |= if opened == Some(false) { SECRET } else { 0 };
            self.feed = Some(SpectatorFeed::new(&h, delay_s));
        }
        let Some(feed) = &mut self.feed else { return false };
        for e in events {
            feed.on_event(e);
        }
        if self.delay_s != delay_s {
            self.delay_s = delay_s;
            feed.set_delay_s(delay_s);
        }
        feed.push(chunks);
        if opened == Some(true) && self.filled.is_none_or(|t| t.elapsed() >= Duration::from_secs(1)) {
            // (the feed counts in ticks what it may send, and the match may stand still now)
            self.filled = Some(Instant::now());
            feed.set_bytes_per_second(DEFAULT_BYTES_PER_SECOND);
        }
        feed.pump(tick, link);
        true
    }
}

/// Host: give the room's spectators the game, as `rec` records it.
pub fn serve(link: &mut wusel_net::transport::DynLink, rec: &mut wusel_engine::replay::Recorder) {
    let Some(t) = link.as_any_mut().downcast_mut::<crate::wz::WzTransport>() else { return };
    let (delay_s, opened) = (rec.delay_s(t.spectator_delay_s), rec.is_opened());
    let Some(w) = rec.writer_mut().and_then(|w| w.downcast_mut::<KitWriter>()) else { return };
    let events = std::mem::take(&mut t.spectator_events);
    if !w.serve(&mut t.client, &events, delay_s, opened) {
        t.spectator_events = events;
    }
}

/// A live game watched as a spectator: the host's stream.
pub struct Live {
    pub transport: crate::wz::WzTransport,
    rx: SpectatorReceiver,
    /// Why the stream ended (the host left, the room closed).
    pub gone: Option<String>,
    rules: Option<Rulebook>,
    timeout: Duration,
    /// It is a secret match, and its beginning may not be there before [`LATER`].
    secret: bool,
    /// When something of the stream arrived last.
    heard: Instant,
}

/// So long a stream with something in it is never silent.
const SILENT: Duration = Duration::from_secs(10);

impl Live {
    fn pump_events(&mut self) {
        use warpzone_core::client::Event;
        let c = &mut self.transport.client;
        c.poll();
        while let Some(e) = c.next_event() {
            match e {
                Event::PeerData { channel: SPECTATOR_CHANNEL, data, .. } => {
                    self.heard = Instant::now();
                    if let Err(e) = self.rx.receive(&data) {
                        self.gone = Some(e.to_string());
                    }
                }
                Event::RoomClosed { .. } | Event::Kicked { .. } => self.gone = Some(tr!("watch-ended")),
                // the host left: the game goes on elsewhere, if at all
                Event::PeerLeft { .. } if c.peers().is_empty() => self.gone = Some(tr!("watch-ended")),
                Event::Error { message, .. } => log::warn!("warpzone: {message}"),
                _ => {}
            }
        }
    }
}

/// Loads the first keyframe of a stream (the simulation needs a game to
/// exist before it steps).
struct Loader<'a> {
    rules: Rulebook,
    sim: &'a mut Option<Sim>,
}

impl ReplayGame for Loader<'_> {
    fn snapshot(&self) -> Vec<u8> {
        self.sim.as_ref().map(|s| s.snapshot()).unwrap_or_default()
    }
    fn restore(&mut self, state: &[u8]) -> warpzone_kit::Result<()> {
        let s = Sim::from_state(state, self.rules.clone()).map_err(|e| warpzone_kit::Error::Other(format!("stream state: {e:#}")))?;
        *self.sim = Some(s);
        Ok(())
    }
    fn step(&mut self, tick: u64, inputs: &[SeatInput<'_>]) {
        if let Some(s) = self.sim.as_mut() {
            Kit(s).step(tick, inputs);
        }
    }
    fn checksum(&self) -> u64 {
        self.sim.as_ref().map_or(0, |s| s.checksum())
    }
}

impl Source for Live {
    fn first(&mut self, rules: Rulebook) -> Result<Sim> {
        self.rules = Some(rules.clone());
        let deadline = std::time::Instant::now() + self.timeout;
        let mut sim = None;
        while sim.is_none() {
            anyhow::ensure!(std::time::Instant::now() < deadline, "the game's stream did not arrive");
            self.pump_events();
            if let Some(g) = &self.gone {
                anyhow::bail!("the stream ended: {g}");
            }
            anyhow::ensure!(!self.secret || self.heard.elapsed() < SILENT, "{}", tr!("watch-secret-later", minutes = LATER / 60));
            self.rx
                .advance(&mut Loader { rules: rules.clone(), sim: &mut sim }, 1)
                .map_err(|e| anyhow::anyhow!("stream: {e}"))?;
            std::thread::sleep(Duration::from_millis(10));
        }
        Ok(sim.expect("loaded"))
    }
    fn step(&mut self, sim: &mut Sim) -> Result<bool> {
        match self.rx.advance(&mut Kit(sim), 1) {
            Ok(n) => Ok(n == 1),
            Err(e) => {
                self.gone = Some(e.to_string());
                Err(anyhow::anyhow!("{e}"))
            }
        }
    }
    fn desyncs(&self) -> usize {
        self.rx.desyncs().len()
    }
    fn pump(&mut self) -> Option<String> {
        self.pump_events();
        self.gone.clone()
    }
    fn behind(&self) -> u64 {
        match (self.rx.tick(), self.rx.available_tick()) {
            (Some(t), Some(a)) => a.saturating_sub(t),
            _ => 0,
        }
    }
}

/// Watch the room `transport` joined as a spectator: wait for the stream's
/// header, then (up to `timeout`) its first keyframe. `map`: the room's map.
pub fn live_viewer(transport: crate::wz::WzTransport, map: String, timeout: Duration) -> Result<(Session, u32)> {
    let mut live = Live { transport, rx: SpectatorReceiver::new(), gone: None, rules: None, timeout, secret: false, heard: Instant::now() };
    let deadline = std::time::Instant::now() + timeout;
    let seed = loop {
        anyhow::ensure!(std::time::Instant::now() < deadline, "the game's stream did not arrive");
        live.pump_events();
        if let Some(g) = &live.gone {
            anyhow::bail!("the stream ended: {g}");
        }
        if let Some(h) = live.rx.header() {
            let ours = wusel_engine::replay::is_ours(&h.game_version, &crate::release::rules_of(&h.game_version, &h.build));
            anyhow::ensure!(h.game == GAME_ID && ours, "{}", tr!("mp-other-version", version = h.game_version.as_str(), mine = env!("CARGO_PKG_VERSION")));
            break h.seed;
        }
        std::thread::sleep(Duration::from_millis(10));
    };
    live.secret = seed & SECRET != 0;
    let header = Header {
        version: env!("CARGO_PKG_VERSION").into(),
        started: 0,
        multiplayer: true,
        // (0: the viewer takes the usual one)
        texture_set: seed as u32,
        map,
        seats: Vec::new(),
        parent: None,
        games: Vec::new(),
        map_of: None,
        rules: String::new(),
        network_values: Some(seed & OWN_VALUES == 0),
    };
    let v = Viewer::live(Box::new(live), &header)?;
    let ts = v.texture_set;
    Ok((Session::Replay(Box::new(v)), ts))
}

#[cfg(test)]
mod tests {
    use super::*;
    use warpzone_kit::replay::ChunkKind;

    #[test]
    fn older_recordings_get_our_ending() {
        let f = std::env::temp_dir().join(format!("wusel-kit-endings-{}", std::process::id()));
        _ = std::fs::remove_dir_all(&f);
        std::fs::create_dir_all(&f).unwrap();
        let magic = warpzone_protocol::replay::MAGIC;
        let write = |name: &str, begins: &[u8], rest: &str| std::fs::write(f.join(name), [begins, rest.as_bytes()].concat()).unwrap();
        write("100-sp0-Tal.wzreplay", magic, "a");
        write("200-mp1-Berg.wzreplay", magic, "b");
        write("200-mp1-Berg.wuselreplay", magic, "c");
        write("300-sp0-See.wuselreplay", magic, "d");
        // not the kit's: neither listed nor touched
        write("400-sp0-Plain.wuselreplay", b"WUSELRP1", "");
        write("500-sp0-Notes.wzreplay", b"", "only words");
        let names = || files_in(&f).iter().map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect::<Vec<_>>();
        let first = names();
        assert_eq!((first[0].as_str(), first[3].as_str(), first.len()), ("300-sp0-See.wuselreplay", "100-sp0-Tal.wuselreplay", 4));
        // a name that was taken: both are still there
        let text = |name: &str| std::fs::read(f.join(name)).unwrap().last().copied();
        assert_eq!((text("200-mp1-Berg.wzreplay"), text("200-mp1-Berg.wuselreplay"), text("100-sp0-Tal.wuselreplay")), (Some(b'b'), Some(b'c'), Some(b'a')));
        assert!(f.join("500-sp0-Notes.wzreplay").exists() && !f.join("100-sp0-Tal.wzreplay").exists());
        assert_eq!(names().len(), 4);
        std::fs::remove_dir_all(&f).unwrap();
    }

    /// Whoever watches: how many bytes they got.
    struct Crowd(usize);

    impl warpzone_kit::spectate::SpectatorLink for Crowd {
        fn backlog(&self, _: u32) -> Option<usize> {
            Some(0)
        }
        fn send(&mut self, _: u32, data: &[u8]) -> bool {
            self.0 += data.len();
            true
        }
    }

    /// A player's friend who watches could tell them what the others do. And when the match is over it may stand still:
    /// the rest would never come if only its ticks counted.
    #[test]
    fn a_secret_match_is_seen_later_and_its_end_at_once() {
        let second = u64::from(TICK_RATE);
        let chunk = |kind, tick, bytes: usize| StreamChunk { kind, tick, span: 0, bytes: Arc::new(vec![1; bytes]) };
        let chunks = vec![chunk(ChunkKind::Keyframe, 0, 1000), chunk(ChunkKind::Inputs, 60 * second, 3 * DEFAULT_BYTES_PER_SECOND as usize)];
        let stream = Arc::new(Mutex::new(Stream { header: Some(ReplayHeader { tick_rate: TICK_RATE, ..Default::default() }), chunks, tick: 60 * second }));
        let behind = Behind::by_hand(|| Ok(KitPack { writer: None, stream: None })).unwrap();
        let mut w = KitWriter { behind, path: PathBuf::new(), feed: None, stream: Some(stream.clone()), delay_s: 0, filled: None };
        let mut crowd = Crowd(0);
        let came = [warpzone_core::client::Event::SpectatorJoined { peer: 7, account: 7, username: "Vera".into() }];
        assert!(w.serve(&mut crowd, &came, LATER, Some(false)));
        let begun = crowd.0;
        assert!(begun > 0, "they hear that it is a secret match");
        stream.lock().unwrap().tick = u64::from(LATER) * second - 1;
        w.serve(&mut crowd, &[], LATER, Some(false));
        assert_eq!(crowd.0, begun);
        stream.lock().unwrap().tick += 1;
        w.serve(&mut crowd, &[], LATER, Some(false));
        assert_eq!(crowd.0, begun + 1000, "the beginning, and no more");
        // it is over and stands still
        for _ in 0..8 {
            w.filled = None;
            w.serve(&mut crowd, &[], 0, Some(true));
        }
        assert_eq!(crowd.0, begun + 1000 + 3 * DEFAULT_BYTES_PER_SECOND as usize);
    }

    /// The launcher lists what the descriptor names.
    #[test]
    fn the_descriptor_names_our_ending() {
        let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../packaging/warpzone/wusel-engine.toml");
        let d: toml::Value = toml::from_str(&std::fs::read_to_string(file).unwrap()).unwrap();
        assert_eq!(d["replays"]["extension"].as_str(), Some(EXTENSION));
        assert!(warpzone_protocol::descriptor::valid_extension(EXTENSION));
    }
}
