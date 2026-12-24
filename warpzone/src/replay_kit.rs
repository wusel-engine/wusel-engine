//! Replays of the Warpzone build: the kit's `.wzreplay` files under
//! `<wz home>/replays/<game id>/` (the launcher lists and opens them), and the
//! host's recording streamed to the room's spectators.
//!
//! The file name carries what the viewer needs before the first keyframe:
//! `<start>-<sp|mp><texture set>-<map>.wzreplay` (single player and network
//! games load different rules). The header's `seed` holds the texture set
//! too, for spectators, who get the stream without a file name. Each tick's
//! commands are one input on seat 0 (bincode `Vec<(player, Command)>`).

use anyhow::{Context, Result};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use warpzone_kit::replay::{
    ReplayGame, ReplayHeader, ReplayOptions, ReplayParent, ReplayParticipant, ReplayPlayer, ReplayReader, ReplaySeat,
    ReplayWriter, SeatInput, StreamChunk,
};
use warpzone_kit::spectate::{SPECTATOR_CHANNEL, SpectatorFeed, SpectatorReceiver};
use wusel_engine::replay::behind::{Behind, Pack, Tick};
use wusel_engine::replay::{Entry, Header, KEEP, KEYFRAME_TICKS, Parent, Sim, Source, Store, TICK_RATE, Writer};
use wusel_engine::session::Session;
use wusel_match::{Match, Order, Rulebook};

pub const GAME_ID: &str = crate::wz::GAME_ID;

fn dir() -> PathBuf {
    warpzone_kit::replay::local_dir(GAME_ID)
}

/// A game being recorded, as the kit's writer sees it: what [`Behind`] has handed over about a
/// tick. (Both count the ticks alike, so what the kit asks for is there.)
struct Recording<'a> {
    state: Option<&'a Match>,
    checksum: Option<u64>,
}

impl ReplayGame for Recording<'_> {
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

/// The engine's simulation as the kit's player drives it.
struct Kit<'a>(&'a mut Sim);

impl ReplayGame for Kit<'_> {
    fn snapshot(&self) -> Vec<u8> {
        self.0.snapshot()
    }
    fn restore(&mut self, state: &[u8]) -> warpzone_kit::Result<()> {
        self.0.restore(state).map_err(|e| warpzone_kit::Error::Other(format!("{e:#}")))
    }
    fn step(&mut self, _: u64, inputs: &[SeatInput<'_>]) {
        let mut cmds: Vec<(u8, Order)> = Vec::new();
        for i in inputs {
            if let Ok(c) = bincode::deserialize::<Vec<(u8, Order)>>(i.data) {
                cmds.extend(c);
            }
        }
        self.0.game.step(&cmds);
    }
    fn checksum(&self) -> u64 {
        self.0.checksum()
    }
}

fn slug(s: &str) -> String {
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

fn files() -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir())
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == warpzone_kit::replay::EXTENSION))
        .collect();
    v.sort_by_key(|p| std::cmp::Reverse(parse_name(p).map_or(0, |n| n.0)));
    v
}

/// The kit's files and spectator streams.
pub struct KitStore;

/// A recording into a kit file (and the spectators' stream).
pub struct KitWriter {
    behind: Behind,
    path: PathBuf,
    feed: Option<SpectatorFeed>,
    /// With spectators.
    stream: Option<Arc<Mutex<Stream>>>,
    delay_s: u32,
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
    writer: Option<ReplayWriter<std::fs::File>>,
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
        w.end_tick(&Recording { state: t.state.as_deref(), checksum: t.checksum }, None)?;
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
        for old in files().into_iter().filter(|p| !wusel_engine::replay::is_kept(p)).skip(KEEP - 1) {
            let _ = std::fs::remove_file(old);
        }
        let header = ReplayHeader {
            game: GAME_ID.into(),
            game_version: env!("CARGO_PKG_VERSION").into(),
            rules: crate::release::number(&h.rules),
            build: crate::release::build(&h.rules),
            data_hash: None,
            lockfile: None,
            // what a spectator needs before the first keyframe
            seed: h.texture_set as u64,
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
            parent: h.parent.map(|p| ReplayParent { replay: p.id, tick: p.tick }),
            ..Default::default()
        };
        let kind = if h.multiplayer { "mp" } else { "sp" };
        let mut path = dir.join(format!("{}-{kind}{}-{}.wzreplay", h.started, h.texture_set, slug(&h.map)));
        let mut n = 1;
        while path.exists() {
            path = dir.join(format!("{}{n}-{kind}{}-{}.wzreplay", h.started, h.texture_set, slug(&h.map)));
            n += 1;
        }
        let options = ReplayOptions { keyframe_ticks: KEYFRAME_TICKS, stream, ..Default::default() };
        // (the name is taken from now on, and a folder nobody may write to is noticed here)
        std::fs::create_dir_all(&dir).and_then(|()| std::fs::File::create(&path)).with_context(|| format!("recording {}", path.display()))?;
        let stream = stream.then(Arc::<Mutex<Stream>>::default);
        let (file, to) = (path.clone(), stream.clone());
        let behind = Behind::new(game, move |game| {
            let first = Recording { state: Some(game), checksum: Some(game.quick_hash()) };
            let writer = ReplayWriter::create(&file, header, options, &first, None)?;
            if let Some(s) = &to {
                s.lock().unwrap().header = Some(writer.header().clone());
            }
            let mut pack = KitPack { writer: Some(writer), stream: to };
            pack.hand_over();
            Ok(pack)
        })?;
        Ok(Box::new(KitWriter { behind, path, feed: None, stream, delay_s: 0 }))
    }

    fn list(&self) -> Vec<Entry> {
        files()
            .into_iter()
            .filter_map(|path| {
                let (started, multiplayer, _, map) = parse_name(&path)?;
                let r = ReplayReader::open(&path).ok()?;
                let h = r.header();
                let players = h.participants.iter().filter_map(|p| p.name.clone()).collect();
                let rules = crate::release::rules_of(&h.game_version, &h.build);
                let seconds = wusel_engine::replay::seconds(r.duration_ticks(), &rules);
                let needs = (!wusel_engine::replay::is_ours(&h.game_version, &rules)).then(|| h.game_version.clone());
                (seconds > 0).then_some(Entry { path, map, multiplayer, started, players, seconds, games: Vec::new(), needs })
            })
            .collect()
    }

    fn any(&self) -> bool {
        !files().is_empty()
    }

    fn open(&self, path: &Path) -> Result<(Header, Box<dyn Source>)> {
        let (started, multiplayer, texture_set, map) = parse_name(path).context("not a replay of this game")?;
        let mut reader = ReplayReader::open(path).with_context(|| format!("opening {}", path.display()))?;
        let id = reader.id().ok();
        anyhow::ensure!(reader.header().game == GAME_ID, "not a replay of this game");
        let h = reader.header();
        let names: std::collections::BTreeMap<u32, String> =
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
            rules: crate::release::rules_of(&h.game_version, &h.build),
        };
        Ok((header, Box::new(KitFile { player: ReplayPlayer::new(reader)?, id })))
    }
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
    /// comings and goings since the last call; `delay_s`: the room's delay.
    /// `false`: nothing of it was taken yet, the recording has not begun.
    pub fn serve(&mut self, link: &mut dyn warpzone_kit::spectate::SpectatorLink, events: &[warpzone_core::client::Event], delay_s: u32) -> bool {
        let Some(stream) = &self.stream else { return true };
        let (header, chunks, tick) = {
            let mut s = stream.lock().unwrap();
            (s.header.take(), std::mem::take(&mut s.chunks), s.tick)
        };
        if let Some(h) = header {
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
        feed.pump(tick, link);
        true
    }
}

/// Host: give the room's spectators the game, as `rec` records it.
pub fn serve(link: &mut wusel_net::transport::DynLink, rec: &mut wusel_engine::replay::Recorder) {
    let Some(t) = link.as_any_mut().downcast_mut::<crate::wz::WzTransport>() else { return };
    let Some(w) = rec.writer_mut().and_then(|w| w.downcast_mut::<KitWriter>()) else { return };
    let events = std::mem::take(&mut t.spectator_events);
    if !w.serve(&mut t.client, &events, t.spectator_delay_s) {
        t.spectator_events = events;
    }
}

/// A kit file being watched.
struct KitFile {
    player: ReplayPlayer<std::fs::File>,
    /// The file's id (its hash), for a game played on from it.
    id: Option<String>,
}

impl Source for KitFile {
    fn first(&mut self, rules: Rulebook) -> Result<Sim> {
        let first = self.player.reader().keyframe_ticks().first().copied().context("the replay is empty")?;
        let kf = self.player.reader().keyframe(first)?;
        let mut sim = Sim::from_state(&kf.state, rules)?;
        self.player.start(&mut Kit(&mut sim))?;
        Ok(sim)
    }
    fn step(&mut self, sim: &mut Sim) -> Result<bool> {
        Ok(self.player.step(&mut Kit(sim))?)
    }
    fn seek(&mut self, sim: &mut Sim, tick: u64) -> Result<()> {
        Ok(self.player.seek(&mut Kit(sim), tick)?)
    }
    fn tick(&self) -> u64 {
        self.player.tick()
    }
    fn start_tick(&self) -> u64 {
        self.player.start_tick()
    }
    fn end_tick(&self) -> u64 {
        self.player.end_tick()
    }
    fn desyncs(&self) -> usize {
        self.player.first_desync().map_or(0, |_| 1)
    }
    fn id(&self) -> Option<String> {
        self.id.clone()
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
}

impl Live {
    fn pump_events(&mut self) {
        use warpzone_core::client::Event;
        let c = &mut self.transport.client;
        c.poll();
        while let Some(e) = c.next_event() {
            match e {
                Event::PeerData { channel: SPECTATOR_CHANNEL, data, .. } => {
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
    fn tick(&self) -> u64 {
        self.rx.tick().unwrap_or(0)
    }
    fn start_tick(&self) -> u64 {
        0
    }
    fn end_tick(&self) -> u64 {
        self.rx.available_tick().unwrap_or(0)
    }
    fn desyncs(&self) -> usize {
        self.rx.desyncs().len()
    }
    fn id(&self) -> Option<String> {
        None
    }
    fn live(&self) -> bool {
        true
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
    let mut live = Live { transport, rx: SpectatorReceiver::new(), gone: None, rules: None, timeout };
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
            break h.seed as u32;
        }
        std::thread::sleep(Duration::from_millis(10));
    };
    let header = Header {
        version: env!("CARGO_PKG_VERSION").into(),
        started: 0,
        multiplayer: true,
        texture_set: if seed == 0 { 2 } else { seed },
        map,
        seats: Vec::new(),
        parent: None,
        games: Vec::new(),
        rules: String::new(),
    };
    let v = wusel_engine::replay::Viewer::with_source(Box::new(live), &header)?;
    let ts = v.texture_set;
    Ok((Session::Replay(Box::new(v)), ts))
}
