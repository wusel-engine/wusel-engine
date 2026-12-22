//! Host and guest lockstep sessions.

use crate::msg::{Joiner, Msg, PART, PROTOCOL, Roster, compress, decompress, encode, frames};
use crate::transport::{NetEvent, PeerId, Transport};
use wusel_game::game::{Command, Game, MS_PER_TICK};
use wusel_game::rules::Rules;
use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Ticks between state-hash reports.
pub const HASH_INTERVAL: u32 = 32;
/// The host never runs more than this many ticks ahead of the slowest guest.
pub const MAX_LEAD: u32 = 42;
/// Minimum/maximum scheduling delay in ticks.
pub const MIN_DELAY: u32 = 2;
pub const MAX_DELAY: u32 = 28;
/// A guest holding everybody up this long is detached: the game goes on
/// without waiting for it, and it rejoins the pace once it has caught up.
pub const STALL_DETACH: Duration = Duration::from_secs(20);

type Bundle = Vec<(u8, Command)>;

/// Parts of the game state hashed separately for desync reports.
pub const HASH_PARTS: [&str; 8] = [
    "rng",
    "world",
    "entities",
    "scheduler",
    "players",
    "requests",
    "script",
    "military",
];

fn fnv(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

/// Hashes of the parts of `g` named in [`HASH_PARTS`].
pub fn hash_parts(g: &Game) -> Vec<u64> {
    let h = |v: Result<Vec<u8>, bincode::Error>| fnv(&v.unwrap_or_default());
    vec![
        h(bincode::serialize(&g.rng)),
        h(bincode::serialize(&g.world)),
        h(bincode::serialize(&g.entities)),
        h(bincode::serialize(&g.sched)),
        h(bincode::serialize(&g.players)),
        h(bincode::serialize(&g.requests)),
        h(bincode::serialize(&g.script)),
        h(bincode::serialize(&g.mil)),
    ]
}

pub fn game_bytes(g: &Game) -> Vec<u8> {
    compress(&bincode::serialize(g).expect("serialize game"))
}

pub fn game_from_bytes(b: &[u8], rules: Arc<Rules>) -> Option<Game> {
    let mut g: Game = bincode::deserialize(&decompress(b)?).ok()?;
    g.rebuild_derived(rules);
    Some(g)
}

/// A savegame's state written in layout `format` (0 = by a version that did
/// not record it): read directly when current, else converted from its
/// stored layout (`wusel_game::save_layout`). Also returns the layout it was
/// converted from.
pub fn game_from_save(
    b: &[u8],
    format: u32,
    rules: Arc<Rules>,
) -> Result<(Game, Option<&'static wusel_game::save_layout::Layout>), String> {
    let raw = decompress(b).ok_or("the savegame is damaged (not compressed data)")?;
    let (body, from) = if format == wusel_game::SAVE_FORMAT {
        (raw, None)
    } else {
        let (l, body) = wusel_game::save_layout::migrate(&raw, format)?;
        (body, Some(l))
    };
    let mut g: Game = bincode::deserialize(&body).map_err(|e| format!("reading the state: {e}"))?;
    if let Some(l) = from {
        wusel_game::save_layout::upgrade(&mut g, l.format);
    }
    let from = from.filter(|l| l.format != wusel_game::SAVE_FORMAT);
    g.rebuild_derived(rules);
    Ok((g, from))
}

struct Guest {
    player: u8,
    /// Connection number (the roster's `members`).
    member: u32,
    identity: Option<String>,
    /// Last tick the guest reported as executed.
    progress: u32,
    /// Snapshots sent (desync recoveries / joins), for statistics.
    resyncs: u32,
    /// When `progress` last moved.
    last_advance: Instant,
    /// Not waited for (it stalled); re-attached when it has caught up.
    detached: bool,
}

impl Guest {
    fn new(player: u8, member: u32, identity: Option<String>, tick: u32) -> Self {
        Guest {
            player,
            member,
            identity,
            progress: tick,
            resyncs: 0,
            last_advance: Instant::now(),
            detached: false,
        }
    }

    fn advanced(&mut self, tick: u32) {
        if tick > self.progress {
            self.progress = tick;
            self.last_advance = Instant::now();
        }
    }
}

pub struct Host<T: Transport> {
    pub transport: T,
    pub game: Game,
    pub player: u8,
    guests: BTreeMap<PeerId, Guest>,
    free_slots: Vec<u8>,
    /// Player number of every identity that has played, so a player who
    /// reconnects gets their own settlement back.
    seats: BTreeMap<String, u8>,
    pending: Bundle,
    bundles: BTreeMap<u32, Bundle>,
    /// Next tick a bundle will be created for.
    next_bundle: u32,
    pub delay: u32,
    hashes: BTreeMap<u32, (u64, Vec<u64>)>,
    snapshot_id: u32,
    pub resyncs: u32,
    /// Guest hashes for ticks the host has not reached yet.
    pending_hashes: Vec<(PeerId, u32, u64, Vec<u64>)>,
    pub desyncs: u32,
    /// Landscape texture set of the map (2 or 41), told to joining guests.
    pub texture_set: u8,
    /// Join code of the room (set by the client from lobby events).
    pub room_code: Option<String>,
    /// How long a stalled guest may hold the game up (see [`STALL_DETACH`]).
    pub stall_detach: Duration,
    /// Identifies the game across host migrations.
    pub token: u64,
    /// In-game chat (sender name, text).
    pub chat: Vec<(String, String)>,
    /// Paused by this player (0 = running).
    pub paused: u8,
    /// Our own display name for chat.
    pub name: String,
    /// What the last desync was about (player, tick, differing parts).
    pub last_desync: Option<String>,
    /// Our own identity (account), so a saved roster knows the host's seat.
    pub identity: Option<String>,
    /// A resumed game waits (paused) until every seat is back.
    pub waiting_for_seats: bool,
    /// The commands of the tick that ran last (replays record them).
    pub last_step: Vec<(u8, Command)>,
    /// Open seats a game played on from a replay waits for (paused) before
    /// it runs; 0 otherwise.
    open_seats: usize,
    /// Archon mode: a player joining a full game shares the seat with the
    /// fewest players (one tribe, each with their own view and selection).
    pub archon: bool,
    /// The options every player must share (`Msg::Options`); `None` until
    /// the client sets them (`set_options`).
    pub options: Option<Vec<(String, i32)>>,
    next_member: u32,
    /// Messages from guests that came in parts.
    joiner: Joiner,
}

/// A random game token (not part of the simulation).
fn new_token() -> u64 {
    use std::hash::{BuildHasher, Hasher};
    let mut h = std::collections::hash_map::RandomState::new().build_hasher();
    h.write_u128(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos()),
    );
    h.finish() | 1
}

impl<T: Transport> Host<T> {
    /// `slots`: player numbers available to joining guests, in order.
    pub fn new(transport: T, game: Game, player: u8, slots: Vec<u8>) -> Self {
        let next = game.tick + 1;
        Host {
            transport,
            game,
            player,
            guests: BTreeMap::new(),
            free_slots: slots.into_iter().rev().collect(),
            seats: BTreeMap::new(),
            pending: Vec::new(),
            bundles: BTreeMap::new(),
            next_bundle: next,
            delay: MIN_DELAY,
            hashes: BTreeMap::new(),
            snapshot_id: 0,
            resyncs: 0,
            pending_hashes: Vec::new(),
            desyncs: 0,
            texture_set: 2,
            room_code: None,
            stall_detach: STALL_DETACH,
            token: new_token(),
            chat: Vec::new(),
            paused: 0,
            name: "host".into(),
            identity: None,
            last_desync: None,
            waiting_for_seats: false,
            last_step: Vec::new(),
            open_seats: 0,
            archon: false,
            options: None,
            next_member: 1,
            joiner: Joiner::default(),
        }
    }

    /// A game played on from a replay: `open` are the seats for players who
    /// join with the room code; it starts paused and runs once they are all
    /// in (or when the host resumes it).
    pub fn from_replay(transport: T, game: Game, player: u8, open: Vec<u8>, texture_set: u8) -> Self {
        let mut h = Host::new(transport, game, player, open.clone());
        h.texture_set = texture_set;
        h.open_seats = open.len();
        h.paused = player;
        h.waiting_for_seats = !open.is_empty();
        h
    }

    /// Carry on a game whose host went away: `g` becomes the host, with the
    /// seats from the last roster reserved for the other players. Commands
    /// already scheduled by the old host are kept.
    pub fn from_guest(g: GuestSession<T>) -> Option<Self> {
        let roster = g.roster?;
        let game = g.game?;
        let next = g
            .bundles
            .keys()
            .next_back()
            .map_or(game.tick, |&t| t.max(game.tick))
            + 1;
        let mut free = roster.free.clone();
        free.sort_unstable_by(|a, b| b.cmp(a));
        // our own identity: by member number (players may share a seat)
        let mine = roster
            .members
            .iter()
            .find(|m| m.0 == g.member)
            .map(|m| m.2.clone());
        let mut h = Host::new(g.transport, game, g.player, Vec::new());
        h.free_slots = free;
        h.seats = roster
            .seats
            .iter()
            .filter(|s| match &mine {
                Some(id) => &s.1 != id,
                None => s.0 != g.player,
            })
            .map(|(p, i)| (i.clone(), *p))
            .collect();
        h.archon = roster.archon;
        // the game goes on with the options it started with
        h.options = g.options;
        h.bundles = g.bundles;
        h.next_bundle = next;
        h.token = roster.token;
        h.texture_set = roster.texture_set;
        h.chat = g.chat;
        h.identity = mine.or_else(|| {
            roster
                .seats
                .iter()
                .find(|s| s.0 == g.player)
                .map(|s| s.1.clone())
        });
        Some(h)
    }

    /// Resume a saved network game as its host: every seat of `roster` is
    /// reserved for its player (by identity), we take our own seat (found by
    /// `me`, else the old host's), and the game starts paused until the
    /// players are back.
    pub fn resume(transport: T, game: Game, roster: &Roster, me: Option<&str>) -> Self {
        let mut seats: Vec<(u8, String)> = roster.seats.clone();
        if let Some(id) = &roster.host_identity {
            seats.push((roster.host, id.clone()));
        }
        let player = me
            .and_then(|m| seats.iter().find(|s| s.1 == m).map(|s| s.0))
            .unwrap_or(roster.host);
        let mut h = Host::new(transport, game, player, Vec::new());
        h.seats = seats
            .into_iter()
            .filter(|s| match me {
                Some(m) if s.1 == m => false,
                Some(_) => true,
                None => s.0 != player,
            })
            .map(|(p, i)| (i, p))
            .collect();
        h.archon = roster.archon;
        h.identity = me.map(str::to_string);
        h.texture_set = roster.texture_set;
        h.paused = player;
        h.waiting_for_seats = !h.seats.is_empty();
        h
    }

    /// Seats of a resumed game: (players back, players expected).
    pub fn seats_back(&self) -> (usize, usize) {
        let back = self
            .seats
            .iter()
            .filter(|(id, p)| {
                self.guests.values().any(|g| match &g.identity {
                    Some(i) => i == *id,
                    None => g.player == **p,
                })
            })
            .count();
        (back, self.seats.len().max(self.open_seats))
    }

    pub fn roster(&self) -> Roster {
        let mut seats: Vec<(u8, String)> =
            self.seats.iter().map(|(i, p)| (*p, i.clone())).collect();
        seats.sort();
        let mut connected: Vec<u8> = self.guests.values().map(|g| g.player).collect();
        connected.sort_unstable();
        connected.dedup();
        let mut members: Vec<(u32, u8, String)> = self
            .guests
            .values()
            .map(|g| (g.member, g.player, g.identity.clone().unwrap_or_default()))
            .collect();
        members.sort_by_key(|m| m.0);
        Roster {
            token: self.token,
            host: self.player,
            host_identity: self.identity.clone(),
            seats,
            connected,
            free: self.free_slots.clone(),
            room_code: self.room_code.clone(),
            texture_set: self.texture_set,
            members,
            archon: self.archon,
        }
    }

    /// Players (host and connected guests) on seat `player`.
    pub fn occupants(&self, player: u8) -> usize {
        (player == self.player) as usize
            + self.guests.values().filter(|g| g.player == player).count()
    }

    fn broadcast_roster(&mut self) {
        let r = Msg::Roster(self.roster());
        self.broadcast(&r);
    }

    /// The options every player must share: told to every guest now and
    /// to every guest who joins later.
    pub fn set_options(&mut self, values: Vec<(String, i32)>) {
        if self.options.as_ref() != Some(&values) {
            self.broadcast(&Msg::Options { values: values.clone() });
            self.options = Some(values);
        }
    }

    /// The room's join code (from the transport's lobby events).
    pub fn set_room_code(&mut self, code: Option<String>) {
        if code.is_some() && code != self.room_code {
            self.room_code = code;
            self.broadcast_roster();
        }
    }

    /// Chat line from the host's player.
    pub fn say(&mut self, text: &str) {
        if !self.transport.chat_allowed() {
            return;
        }
        let from = self.name.clone();
        self.chat.push((from.clone(), text.to_string()));
        self.broadcast(&Msg::Chat {
            from,
            text: text.to_string(),
        });
    }

    /// Pause or resume the game for everybody (`by`: who asked).
    pub fn set_paused(&mut self, on: bool, by: u8) {
        if !on {
            self.waiting_for_seats = false;
        }
        let by = if on { by.max(1) } else { 0 };
        if by != self.paused {
            self.paused = by;
            self.broadcast(&Msg::Pause { on, by });
        }
    }

    /// Whether `identity` holds a seat (for admitting players to a migrated room).
    pub fn has_seat(&self, identity: &str) -> bool {
        self.seats.contains_key(identity)
    }

    pub fn command(&mut self, cmd: Command) {
        self.pending.push((self.player, cmd));
    }

    /// A command of the game itself (issuer 0), e.g. a computer player's
    /// level from a menu of the host's.
    pub fn system_command(&mut self, cmd: Command) {
        self.pending.push((0, cmd));
    }

    pub fn guest_players(&self) -> Vec<(PeerId, u8)> {
        self.guests.iter().map(|(p, g)| (*p, g.player)).collect()
    }

    fn send(&mut self, peer: PeerId, m: &Msg) {
        for f in frames(m) {
            self.transport.send(peer, true, &f);
        }
    }

    fn broadcast(&mut self, m: &Msg) {
        let frames = frames(m);
        let peers: Vec<PeerId> = self.guests.keys().copied().collect();
        for p in peers {
            for f in &frames {
                self.transport.send(p, true, f);
            }
        }
    }

    fn send_snapshot(&mut self, peer: PeerId) {
        let data = game_bytes(&self.game);
        self.snapshot_id += 1;
        let id = self.snapshot_id;
        let parts = data.len().div_ceil(PART) as u32;
        self.send(
            peer,
            &Msg::SnapshotBegin {
                tick: self.game.tick,
                id,
                parts,
                size: data.len() as u32,
            },
        );
        for (i, chunk) in data.chunks(PART).enumerate() {
            self.send(
                peer,
                &Msg::SnapshotPart {
                    id,
                    index: i as u32,
                    data: chunk.to_vec(),
                },
            );
        }
        // bundles already created after the snapshot tick must reach the guest again
        let resend: Vec<(u32, Bundle)> = self
            .bundles
            .range(self.game.tick + 1..)
            .map(|(t, b)| (*t, b.clone()))
            .collect();
        for (tick, cmds) in resend {
            self.send(peer, &Msg::Bundle { tick, cmds });
        }
        if let Some(g) = self.guests.get_mut(&peer) {
            g.resyncs += 1;
            g.progress = self.game.tick;
            g.last_advance = Instant::now();
        }
        self.resyncs += 1;
    }

    /// Register a guest that joined in the lobby (sends its player number
    /// and the initial state).
    pub fn add_guest(&mut self, peer: PeerId, player: u8) {
        if let Some(id) = self.transport.peer_identity(peer) {
            self.seats.insert(id, player);
        }
        self.free_slots.retain(|&p| p != player);
        self.seat_guest(peer, player);
    }

    fn seat_guest(&mut self, peer: PeerId, player: u8) {
        let member = self.next_member;
        self.next_member += 1;
        let identity = self.transport.peer_identity(peer);
        self.guests
            .insert(peer, Guest::new(player, member, identity, self.game.tick));
        let texture_set = self.texture_set;
        self.send(
            peer,
            &Msg::Welcome {
                player,
                texture_set,
                member,
            },
        );
        if let Some(values) = self.options.clone() {
            self.send(peer, &Msg::Options { values });
        }
        self.send_snapshot(peer);
        self.broadcast_roster();
        if self.waiting_for_seats {
            let (back, all) = self.seats_back();
            if back == all {
                log::info!("all players are back: resuming");
                self.waiting_for_seats = false;
                let me = self.player;
                self.set_paused(false, me);
            }
        }
        if self.paused != 0 {
            let by = self.paused;
            self.send(peer, &Msg::Pause { on: true, by });
        }
    }

    /// Seat for a connecting peer: its old one if it played before.
    fn seat_for(&mut self, peer: PeerId) -> Option<u8> {
        let id = self.transport.peer_identity(peer);
        if let Some(&p) = id.as_ref().and_then(|i| self.seats.get(i)) {
            if self.archon && self.occupants(p) > 0 {
                // a partner plays the seat on: no computer to switch off
                log::info!("player {p} reconnected (shared seat)");
                return Some(p);
            }
            if !self.guests.values().any(|g| g.player == p) {
                log::info!("player {p} reconnected");
                // the computer played for them meanwhile
                self.pending.push((
                    0,
                    Command::SetAi {
                        player: p,
                        level: 0,
                    },
                ));
                return Some(p);
            }
        }
        let Some(p) = self.free_slots.pop() else {
            // archon mode: join the seat with the fewest players
            if !self.archon {
                return None;
            }
            let mut humans: Vec<u8> = self.guests.values().map(|g| g.player).collect();
            humans.push(self.player);
            humans.sort_unstable();
            humans.dedup();
            let p = humans.into_iter().min_by_key(|&p| (self.occupants(p), p))?;
            log::info!("the game is full: sharing seat {p}");
            if let Some(i) = id {
                self.seats.insert(i, p);
            }
            return Some(p);
        };
        if let Some(i) = id {
            self.seats.insert(i, p);
        }
        // a free seat the computer may have played until now
        self.pending.push((0, Command::SetAi { player: p, level: 0 }));
        Some(p)
    }

    /// Guests the game is waiting for, with how long they have stalled.
    pub fn waiting_for(&self) -> Vec<(u8, Duration)> {
        if self.can_tick() {
            return Vec::new();
        }
        self.guests
            .values()
            .filter(|g| !g.detached && self.game.tick >= g.progress + MAX_LEAD)
            .map(|g| (g.player, g.last_advance.elapsed()))
            .collect()
    }

    /// Players currently detached for lagging behind.
    pub fn lagging(&self) -> Vec<u8> {
        self.guests
            .values()
            .filter(|g| g.detached)
            .map(|g| g.player)
            .collect()
    }

    /// Handle network traffic; call every frame.
    pub fn poll(&mut self) {
        for ev in self.transport.poll() {
            match ev {
                NetEvent::PeerJoined(peer) => {
                    let Some(player) = self.seat_for(peer) else {
                        self.send(
                            peer,
                            &Msg::Kicked {
                                reason: "game is full".into(),
                            },
                        );
                        continue;
                    };
                    self.seat_guest(peer, player);
                }
                NetEvent::PeerLeft(peer) => {
                    self.joiner.forget(peer);
                    if let Some(g) = self.guests.remove(&peer) {
                        if self.occupants(g.player) > 0 {
                            // archon: the seat's other players play on
                            log::info!("a player of seat {} left; the others play on", g.player);
                            self.broadcast_roster();
                            continue;
                        }
                        // a seat with an identity stays reserved for a reconnect
                        if !self.seats.values().any(|&p| p == g.player) {
                            self.free_slots.push(g.player);
                        }
                        log::info!("player {} left; the computer plays for them", g.player);
                        self.pending.push((
                            0,
                            Command::SetAi {
                                player: g.player,
                                level: 2,
                            },
                        ));
                        self.broadcast_roster();
                    }
                }
                NetEvent::Data { peer, data } => {
                    let Some(m) = self.joiner.push(peer, &data) else { continue };
                    let Some(player) = self.guests.get(&peer).map(|g| g.player) else {
                        continue;
                    };
                    match m {
                        Msg::Hello { protocol, .. } if protocol != PROTOCOL => {
                            self.send(
                                peer,
                                &Msg::Kicked {
                                    reason: format!("protocol {protocol} != {PROTOCOL}"),
                                },
                            );
                        }
                        Msg::Commands { cmds } => {
                            self.pending.extend(cmds.into_iter().map(|c| (player, c)))
                        }
                        Msg::Chat { text, .. } if self.transport.chat_allowed() => {
                            let from = self
                                .transport
                                .peer_name(peer)
                                .unwrap_or_else(|| format!("player {player}"));
                            self.chat.push((from.clone(), text.clone()));
                            self.broadcast(&Msg::Chat { from, text });
                        }
                        Msg::Pause { on, .. } => self.set_paused(on, player),
                        Msg::Progress { tick } => {
                            if let Some(g) = self.guests.get_mut(&peer) {
                                g.advanced(tick);
                            }
                        }
                        Msg::Hash { tick, hash, parts } => {
                            if let Some(g) = self.guests.get_mut(&peer) {
                                g.advanced(tick);
                            }
                            self.pending_hashes.push((peer, tick, hash, parts));
                            self.check_hashes();
                        }
                        _ => {}
                    }
                }
            }
        }
        self.update_detached();
    }

    /// Stop waiting for a guest that stalls; wait for it again once it is
    /// close behind.
    fn update_detached(&mut self) {
        let now = self.game.tick;
        for g in self.guests.values_mut() {
            if !g.detached
                && now >= g.progress + MAX_LEAD
                && g.last_advance.elapsed() >= self.stall_detach
            {
                log::warn!(
                    "player {} is not responding; continuing without waiting",
                    g.player
                );
                g.detached = true;
            } else if g.detached && g.progress + MAX_LEAD / 2 >= now {
                log::info!("player {} caught up", g.player);
                g.detached = false;
            }
        }
    }

    /// Compare guest hashes with ours once we have reached their tick.
    fn check_hashes(&mut self) {
        let now = self.game.tick;
        let (due, later): (Vec<_>, Vec<_>) =
            self.pending_hashes.drain(..).partition(|h| h.1 <= now);
        self.pending_hashes = later;
        let mut resync = Vec::new();
        for (peer, tick, hash, parts) in due {
            let Some((mine, my_parts)) = self.hashes.get(&tick) else {
                continue;
            };
            if *mine != hash && !resync.contains(&peer) {
                let player = self.guests.get(&peer).map_or(0, |g| g.player);
                let differ: Vec<&str> = HASH_PARTS
                    .iter()
                    .zip(my_parts.iter().zip(&parts))
                    .filter(|(_, (a, b))| a != b)
                    .map(|(n, _)| *n)
                    .collect();
                let what = if differ.is_empty() {
                    "other state".to_string()
                } else {
                    differ.join(", ")
                };
                log::warn!("desync with player {player} at tick {tick} ({what}): resyncing");
                self.last_desync = Some(format!("player {player}, tick {tick}: {what}"));
                self.desyncs += 1;
                resync.push(peer);
            }
        }
        for peer in resync {
            // drop hashes the guest sent from its broken state
            self.pending_hashes.retain(|h| h.0 != peer);
            self.send_snapshot(peer);
        }
    }

    /// Adapt the scheduling delay to the slowest connection.
    fn update_delay(&mut self) {
        let worst = self
            .guests
            .keys()
            .filter_map(|p| self.transport.rtt_ms(*p))
            .max()
            .unwrap_or(0);
        // a bundle must reach the guest (half RTT) before its tick comes up, plus margin
        let need =
            ((worst / 2 + MS_PER_TICK).div_ceil(MS_PER_TICK) + 1).clamp(MIN_DELAY, MAX_DELAY);
        // up at once (or guests stall); down one tick every 2 s, so jitter
        // does not make it swing
        if need > self.delay {
            self.delay = need;
        } else if need < self.delay && self.game.tick % 28 == 0 {
            self.delay -= 1;
        }
    }

    /// True if the host may run its next tick now.
    pub fn can_tick(&self) -> bool {
        let slowest = self
            .guests
            .values()
            .filter(|g| !g.detached)
            .map(|g| g.progress)
            .min()
            .unwrap_or(self.game.tick);
        self.paused == 0 && self.game.tick < slowest + MAX_LEAD
    }

    /// Run one tick (call every 71 ms when `can_tick`).
    pub fn tick(&mut self) {
        self.update_delay();
        let target = self.game.tick + 1 + self.delay;
        while self.next_bundle <= target {
            let t = self.next_bundle;
            let cmds = if t == target {
                std::mem::take(&mut self.pending)
            } else {
                Vec::new()
            };
            self.broadcast(&Msg::Bundle {
                tick: t,
                cmds: cmds.clone(),
            });
            self.bundles.insert(t, cmds);
            self.next_bundle += 1;
        }
        let t = self.game.tick + 1;
        let cmds = self.bundles.get(&t).cloned().unwrap_or_default();
        self.game.step(&cmds);
        self.last_step = cmds;
        if t % HASH_INTERVAL == 0 {
            self.hashes
                .insert(t, (self.game.state_hash(), hash_parts(&self.game)));
            // keep a few seconds of history
            let old = t.saturating_sub(HASH_INTERVAL * 32);
            self.hashes.retain(|&k, _| k >= old);
            self.check_hashes();
        }
        let keep_from = t.saturating_sub(MAX_LEAD * 4);
        self.bundles.retain(|&k, _| k >= keep_from);
    }
}

pub struct GuestSession<T: Transport> {
    pub transport: T,
    rules: Arc<Rules>,
    pub host: PeerId,
    pub game: Option<Game>,
    pub player: u8,
    /// Our connection number in the host's roster.
    pub member: u32,
    /// Rules loaded with the single-player settler values (a co-op
    /// campaign lobby, see `set_rules`).
    pub single_player_rules: bool,
    bundles: BTreeMap<u32, Bundle>,
    snapshot: Option<(u32, u32, u32, Vec<Option<Vec<u8>>>)>,
    pub kicked: Option<String>,
    pub resyncs: u32,
    pub texture_set: u8,
    /// Lobby state and chat before (and during) the game.
    pub lobby: Option<crate::msg::LobbyState>,
    pub chat: Vec<(String, String)>,
    /// The link to the host is down; the next peer to join is taken as the
    /// host again (after the client rejoined the room), and the link counts
    /// as restored when that peer sends something.
    pub host_lost: bool,
    game_version: String,
    /// Seats as last told by the host (for a host migration).
    pub roster: Option<Roster>,
    /// Paused by this player (0 = running).
    pub paused: u8,
    /// The commands of the tick that ran last (replays record them).
    pub last_step: Vec<(u8, Command)>,
    /// The host's values of the options every player must share
    /// (`Msg::Options`; `None` until they arrive).
    pub options: Option<Vec<(String, i32)>>,
    /// Messages from the host that came in parts.
    joiner: Joiner,
}

impl<T: Transport> GuestSession<T> {
    pub fn new(mut transport: T, host: PeerId, game_version: &str, rules: Arc<Rules>) -> Self {
        transport.send(
            host,
            true,
            &encode(&Msg::Hello {
                protocol: PROTOCOL,
                game_version: game_version.into(),
            }),
        );
        GuestSession {
            transport,
            rules,
            host,
            game: None,
            player: 0,
            member: 0,
            single_player_rules: false,
            bundles: BTreeMap::new(),
            snapshot: None,
            kicked: None,
            resyncs: 0,
            texture_set: 2,
            lobby: None,
            chat: Vec::new(),
            host_lost: false,
            game_version: game_version.into(),
            roster: None,
            paused: 0,
            last_step: Vec::new(),
            options: None,
            joiner: Joiner::default(),
        }
    }

    /// Ask the host to pause or resume the game.
    pub fn request_pause(&mut self, on: bool) {
        let by = self.player;
        self.transport
            .send(self.host, true, &encode(&Msg::Pause { on, by }));
    }

    /// Who takes over if the host goes away, in order of preference.
    pub fn successors(&self) -> Vec<u8> {
        self.roster
            .as_ref()
            .map_or_else(Vec::new, |r| r.connected.clone())
    }

    /// Our place in the line of successors if the host goes away
    /// (`usize::MAX`: not in it). Goes by connection, since players may
    /// share a seat (archon mode).
    pub fn migration_turn(&self) -> usize {
        let Some(r) = &self.roster else { return usize::MAX };
        if !r.members.is_empty() {
            return r
                .members
                .iter()
                .position(|m| m.0 == self.member)
                .unwrap_or(usize::MAX);
        }
        r.connected
            .iter()
            .position(|&p| p == self.player)
            .unwrap_or(usize::MAX)
    }

    /// The rules the game state is read with (before the game starts: a
    /// co-op campaign plays with the single-player ones).
    pub fn set_rules(&mut self, rules: Arc<Rules>) {
        self.single_player_rules = !rules.multiplayer;
        self.rules = rules;
    }

    /// Lobby: move to seat `player` (archon: share it).
    pub fn set_seat(&mut self, player: u8) {
        self.transport
            .send(self.host, true, &encode(&Msg::SetSeat { player }));
    }

    fn hello(&mut self) {
        let m = encode(&Msg::Hello {
            protocol: PROTOCOL,
            game_version: self.game_version.clone(),
        });
        self.transport.send(self.host, true, &m);
    }

    pub fn command(&mut self, cmd: Command) {
        for f in frames(&Msg::Commands { cmds: vec![cmd] }) {
            self.transport.send(self.host, true, &f);
        }
    }

    /// Lobby: choose my tribe.
    pub fn set_tribe(&mut self, tribe: u8) {
        self.transport
            .send(self.host, true, &encode(&Msg::SetTribe { tribe }));
    }

    /// Lobby/game chat.
    pub fn say(&mut self, text: &str) {
        if !self.transport.chat_allowed() {
            return;
        }
        let m = Msg::Chat {
            from: String::new(),
            text: text.to_string(),
        };
        self.transport.send(self.host, true, &encode(&m));
    }

    pub fn poll(&mut self) {
        for ev in self.transport.poll() {
            let data = match ev {
                NetEvent::Data { peer, data } if peer == self.host => {
                    if self.host_lost {
                        log::info!("reconnected to the host");
                        self.host_lost = false;
                    }
                    data
                }
                NetEvent::PeerLeft(p) if p == self.host => {
                    log::warn!("lost the connection to the host");
                    self.host_lost = true;
                    continue;
                }
                // (re)connected only once the host actually talks to us: a
                // crashed host's room still lists it for a while
                NetEvent::PeerJoined(p) if self.host_lost => {
                    log::info!("connecting to the host…");
                    self.host = p;
                    self.hello();
                    continue;
                }
                _ => continue,
            };
            let Some(m) = self.joiner.push(self.host, &data) else { continue };
            match m {
                Msg::Welcome {
                    player,
                    texture_set,
                    member,
                } => {
                    self.player = player;
                    self.member = member;
                    self.texture_set = texture_set;
                    // a (new) host: only its own bundles count from here on
                    self.bundles.clear();
                }
                Msg::Bundle { tick, cmds } => {
                    self.bundles.insert(tick, cmds);
                }
                Msg::SnapshotBegin {
                    tick, id, parts, ..
                } => {
                    self.snapshot = Some((id, tick, parts, vec![None; parts as usize]));
                }
                Msg::SnapshotPart { id, index, data } => {
                    if let Some((sid, tick, _, parts)) = &mut self.snapshot {
                        if *sid == id && (index as usize) < parts.len() {
                            parts[index as usize] = Some(data);
                            if parts.iter().all(Option::is_some) {
                                let bytes: Vec<u8> =
                                    parts.iter().flatten().flatten().copied().collect();
                                let tick = *tick;
                                self.snapshot = None;
                                if let Some(g) = game_from_bytes(&bytes, self.rules.clone()) {
                                    debug_assert_eq!(g.tick, tick);
                                    self.bundles.retain(|&k, _| k > tick);
                                    self.game = Some(g);
                                    self.resyncs += 1;
                                }
                            }
                        }
                    }
                }
                Msg::Kicked { reason } => self.kicked = Some(reason),
                Msg::Lobby(l) => self.lobby = Some(l),
                Msg::Roster(r) => self.roster = Some(r),
                Msg::Pause { by, .. } => self.paused = by,
                Msg::Options { values } => self.options = Some(values),
                Msg::Chat { from, text } if self.transport.chat_allowed() => {
                    self.chat.push((from, text))
                }
                _ => {}
            }
        }
    }

    /// Ticks that could run right now (bundles available).
    pub fn ready_ticks(&self) -> u32 {
        let Some(g) = &self.game else { return 0 };
        let mut n = 0;
        while self.bundles.contains_key(&(g.tick + 1 + n)) {
            n += 1;
        }
        n
    }

    /// Run the next tick if its bundle is here. Returns whether it ran.
    pub fn try_tick(&mut self) -> bool {
        let Some(g) = &mut self.game else {
            return false;
        };
        let t = g.tick + 1;
        let Some(cmds) = self.bundles.remove(&t) else {
            return false;
        };
        g.step(&cmds);
        self.last_step = cmds;
        if t % HASH_INTERVAL == 0 {
            let hash = g.state_hash();
            self.transport.send(
                self.host,
                true,
                &encode(&Msg::Hash {
                    tick: t,
                    hash,
                    parts: hash_parts(g),
                }),
            );
        } else if t % 8 == 0 {
            self.transport
                .send(self.host, false, &encode(&Msg::Progress { tick: t }));
        }
        true
    }
}
