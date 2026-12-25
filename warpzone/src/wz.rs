//! Transport over warpzone (https://github.com/warpzone-gg/warpzone): rooms,
//! NAT traversal with relay fallback, reliable/unreliable datagrams.

use wusel_net::transport::{Link, LinkEvent, NetEvent, PeerId, Transport};
use std::time::{Duration, Instant};
use warpzone_core::client::{Client, Config, Event, HostOptions};
use warpzone_protocol::api::{Entry, Visibility};

/// Game id in the warpzone descriptor.
pub const GAME_ID: &str = "wusel-engine";
/// Our datagram channel (0–249 are the game's).
const CHANNEL: u8 = 1;
/// Warpzone's warp channel (warp mode: switching games together).
pub const WARP_CHANNEL: u8 = 255;
/// Room metadata key that marks a room continuing a game (value: token).
const MIGRATE_KEY: &str = "s4-continue";
/// Each successor in line gets this long to open the new room before the
/// next one tries.
const MIGRATE_TURN: Duration = Duration::from_secs(15);

struct Migration {
    since: Instant,
    last_list: Option<Instant>,
    /// Room we knocked at, and when.
    knocked: Option<(String, Instant)>,
}

pub struct WzTransport {
    pub client: Client,
    /// Non-peer events (login, rooms, knocks, errors) for the lobby UI.
    pub lobby_events: Vec<Event>,
    /// Join code of the room we are a guest in (for reconnecting).
    pub room_code: Option<String>,
    /// Room id (and invite secret) we are a guest in: rejoins a public room
    /// without a code.
    pub room_id: Option<(String, Option<String>)>,
    last_rejoin: Option<Instant>,
    /// The server confirmed that our room is gone (the host left for good).
    pub room_gone: bool,
    migration: Option<Migration>,
    /// Peers we have seen join (a closed room drops them without PeerLeft), and when their
    /// accounts were made.
    peers: std::collections::BTreeMap<PeerId, i64>,
    /// Our room is private (unlisted), so chat is allowed; see
    /// `Transport::chat_allowed`.
    private: bool,
    /// A ranked match in progress (reported once at its end).
    pub ranked: Option<Ranked>,
    /// Warp-channel messages received (peer, JSON), for warp mode.
    pub warp_inbox: Vec<(PeerId, Vec<u8>)>,
    /// Peers that left since warp mode last looked.
    pub warp_left: Vec<PeerId>,
    /// The room we host: id, join code, invite link (`RoomHosted`).
    pub hosted: Option<(String, Option<String>, String)>,
    /// What the list of rooms says about ours: the map and whose it is.
    announced: Option<(String, wusel_match::GameId, bool, bool)>,
    /// People watch a replay in the room we host.
    pub replay: bool,
    /// The rules of the match there allow cheats.
    cheats: bool,
    /// Host: spectators who came or went (`SpectatorJoined`/`SpectatorLeft`)
    /// since the game's stream last looked.
    pub spectator_events: Vec<Event>,
    /// Host: how far the spectators' stream lags behind, seconds.
    pub spectator_delay_s: u32,
}

/// A ranked match: who played it, so the result can be reported even after
/// the opponent left.
#[derive(Clone, Debug)]
pub struct Ranked {
    pub match_id: String,
    pub queue: String,
    /// Our account id.
    pub me: i64,
    /// The other players' account ids (from their joins).
    pub others: Vec<i64>,
}

static ACCOUNT: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

/// The local Warpzone account to play online with (warpzone-core
/// `accounts`: `primary` or 8 hex digits); `None` = the primary one.
pub fn set_account(id: Option<String>) {
    *ACCOUNT.lock().unwrap() = id;
}

fn client_config(game_version: &str) -> anyhow::Result<Config> {
    let id = ACCOUNT.lock().unwrap().clone();
    Ok(match id.filter(|i| i != warpzone_core::accounts::PRIMARY) {
        Some(id) => warpzone_core::accounts::Accounts::open().client_config(&id, GAME_ID, game_version)?,
        None => Config::new(GAME_ID, game_version),
    })
}

impl WzTransport {
    pub fn new(game_version: &str) -> anyhow::Result<Self> {
        let client = Client::new(client_config(game_version)?)?;
        Ok(Self {
            client,
            lobby_events: Vec::new(),
            room_code: None,
            room_id: None,
            last_rejoin: None,
            room_gone: false,
            migration: None,
            peers: Default::default(),
            private: false,
            ranked: None,
            warp_inbox: Vec::new(),
            warp_left: Vec::new(),
            hosted: None,
            announced: None,
            replay: false,
            cheats: false,
            spectator_events: Vec::new(),
            spectator_delay_s: 0,
        })
    }

    /// Guest lost the host: join the room again (right away, then every
    /// 12 s: code joins are rate limited per IP). The host then reappears as
    /// a joining peer.
    pub fn rejoin(&mut self) {
        if self.room_code.is_none() && self.room_id.is_none() {
            return;
        }
        if self
            .last_rejoin
            .is_some_and(|t| t.elapsed() < Duration::from_secs(12))
        {
            return;
        }
        self.last_rejoin = Some(Instant::now());
        if let Some(code) = self.room_code.clone() {
            log::info!("rejoining room {code}");
            self.client.join_code(&code);
        } else if let Some((id, secret)) = self.room_id.clone() {
            log::info!("rejoining room {id}");
            self.client.join(&id, None, secret.as_deref());
        }
    }

    /// The room is gone: look for the room a successor opened for the game
    /// `token` and knock there, or return true when it is our `turn` (our
    /// place in the line of successors) to open it.
    pub fn migrate(&mut self, token: u64, turn: usize) -> bool {
        let tag = format!("{token:016x}");
        let m = self.migration.get_or_insert_with(|| Migration {
            since: Instant::now(),
            last_list: None,
            knocked: None,
        });
        for e in self.lobby_events.drain(..) {
            match e {
                Event::RoomList(rooms) if m.knocked.is_none() => {
                    if let Some(r) = rooms
                        .iter()
                        .find(|r| r.metadata.get(MIGRATE_KEY) == Some(&tag))
                    {
                        log::info!("found the new host's room ({})", r.host);
                        self.client.join(&r.id, None, None);
                        m.knocked = Some((r.id.clone(), Instant::now()));
                    }
                }
                Event::KnockDenied { .. } => m.knocked = None,
                Event::Error { op, message, .. } if op == "join" => {
                    log::warn!("joining the new host: {message}");
                    m.knocked = None;
                }
                _ => {}
            }
        }
        if m.knocked
            .as_ref()
            .is_some_and(|k| k.1.elapsed() > Duration::from_secs(20))
        {
            m.knocked = None;
        }
        if m.knocked.is_some() {
            return false;
        }
        if m.since.elapsed() >= MIGRATE_TURN * turn.min(100) as u32 {
            return true;
        }
        if m.last_list
            .is_none_or(|t| t.elapsed() > Duration::from_secs(2))
        {
            m.last_list = Some(Instant::now());
            self.client.list_rooms(true);
        }
        false
    }

    /// Open the room that continues game `token` (players are admitted by
    /// their seat, see `Host::has_seat`).
    pub fn host_continuation(&mut self, token: u64, max_players: u32) {
        log::warn!("the host left: continuing the game as its new host");
        let mut metadata = std::collections::BTreeMap::new();
        metadata.insert(MIGRATE_KEY.to_string(), format!("{token:016x}"));
        crate::release::tell(&mut metadata, None);
        self.client.host(HostOptions {
            max_players: max_players.clamp(2, 64),
            visibility: Visibility::Public,
            entry: Entry::Approve,
            metadata,
            ..Default::default()
        });
        self.migration = None;
        self.room_gone = false;
    }

    /// Report the ranked match (once): `won` for us, or a loss. Players
    /// that never joined do not count.
    pub fn report_ranked(&mut self, won: bool) {
        let Some(r) = self.ranked.take() else {
            return;
        };
        let (mut win, mut lose) = (vec![r.me], r.others.clone());
        if !won {
            std::mem::swap(&mut win, &mut lose);
        }
        let mut placements = vec![win];
        if !lose.is_empty() {
            placements.push(lose);
        }
        log::info!("ranked match {}: reporting {placements:?}", r.match_id);
        self.client.report_match(
            &r.match_id,
            warpzone_protocol::api::MatchReport {
                placements,
                state_hash: None,
            },
        );
    }

    /// Peers currently in the room.
    pub fn peer_count(&self) -> usize {
        self.peers.len()
    }

    /// Connected to a host again.
    pub fn end_migration(&mut self) {
        self.migration = None;
        self.room_gone = false;
        self.lobby_events.clear();
    }
}

impl WzTransport {
    /// A warp-channel message (reliable) to everybody in the room.
    pub fn send_warp_all(&mut self, data: &[u8]) {
        self.client.broadcast(WARP_CHANNEL, data, true);
    }

    /// A warp-channel message (reliable) to one peer.
    pub fn send_warp(&mut self, peer: PeerId, data: &[u8]) {
        self.client.send(peer, WARP_CHANNEL, data, true);
    }
}

impl Transport for WzTransport {
    fn send(&mut self, peer: PeerId, reliable: bool, data: &[u8]) {
        if !self.client.send(peer, CHANNEL, data, reliable) {
            log::debug!("warpzone: send to {peer} failed (not connected yet?)");
        }
    }

    fn poll(&mut self) -> Vec<NetEvent> {
        self.client.poll();
        let mut out = Vec::new();
        while let Some(e) = self.client.next_event() {
            match e {
                Event::PeerJoined { peer, account, since, .. } => {
                    if let Some(r) = &mut self.ranked
                        && !r.others.contains(&account)
                        && account != r.me
                    {
                        r.others.push(account);
                    }
                    self.peers.insert(peer, since);
                    out.push(NetEvent::PeerJoined(peer))
                }
                Event::PeerLeft { peer, .. } => {
                    self.peers.remove(&peer);
                    if self.warp_left.len() < 64 {
                        self.warp_left.push(peer);
                    }
                    out.push(NetEvent::PeerLeft(peer))
                }
                Event::PeerData {
                    peer,
                    channel: CHANNEL,
                    data,
                    ..
                } => out.push(NetEvent::Data { peer, data }),
                Event::PeerData {
                    peer,
                    channel: WARP_CHANNEL,
                    data,
                    ..
                } => {
                    if self.warp_inbox.len() < 256 {
                        self.warp_inbox.push((peer, data));
                    }
                }
                Event::SpectatorJoined { .. } | Event::SpectatorLeft { .. } => {
                    if self.spectator_events.len() < 256 {
                        self.spectator_events.push(e);
                    }
                }
                other => {
                    if let Event::RoomUpdated(r) = &other {
                        self.spectator_delay_s = r.spectator_delay_s;
                    }
                    if let Event::RoomJoined { room: r, .. } | Event::RoomUpdated(r) = &other {
                        crate::release::follow(&mut self.client, r);
                    }
                    if let Event::RoomHosted { room, code, invite } = &other {
                        self.spectator_delay_s = room.spectator_delay_s;
                        self.hosted = Some((room.id.clone(), code.clone(), invite.clone()));
                    }
                    match &other {
                        // The room that continues a game after the host left
                        // is listed so the others find it, and admits only
                        // their seats: it keeps the game's own privacy.
                        Event::RoomJoined { room, host }
                            if !room.metadata.contains_key(MIGRATE_KEY) =>
                        {
                            self.private = room.visibility == Visibility::Unlisted;
                            if !host {
                                let secret = self
                                    .room_id
                                    .as_ref()
                                    .filter(|r| r.0 == room.id)
                                    .and_then(|r| r.1.clone());
                                self.room_id = Some((room.id.clone(), secret));
                            }
                        }
                        Event::RoomClosed { .. } | Event::Kicked { .. } => {
                            self.room_gone = true;
                            out.extend(
                                std::mem::take(&mut self.peers)
                                    .into_keys()
                                    .map(NetEvent::PeerLeft),
                            );
                        }
                        Event::Error { op, code, .. } if op == "join" && code == "not_found" => {
                            self.room_gone = true
                        }
                        _ => {}
                    }
                    self.lobby_events.push(other)
                }
            }
        }
        out
    }

    fn rtt_ms(&self, peer: PeerId) -> Option<u32> {
        self.client.peer_rtt(peer).map(|d| d.as_millis() as u32)
    }

    fn peer_identity(&self, peer: PeerId) -> Option<String> {
        self.client.peer_account(peer).map(|a| a.to_string())
    }

    fn peer_name(&self, peer: PeerId) -> Option<String> {
        self.client.peer_name(peer)
    }

    fn since(&self, peer: Option<PeerId>) -> i64 {
        match peer {
            Some(peer) => self.peers.get(&peer).copied().unwrap_or(0),
            None => self.client.account().map_or(0, |a| a.created),
        }
    }

    fn chat_allowed(&self) -> bool {
        self.private
    }
}

impl Link for WzTransport {
    fn take_events(&mut self) -> Vec<LinkEvent> {
        let mut out = Vec::new();
        for e in std::mem::take(&mut self.lobby_events) {
            match e {
                Event::RoomHosted { code, .. } => out.push(LinkEvent::Code(code)),
                // a continued game's room: only its players get in
                Event::Knock { knock, account, username, .. } => out.push(LinkEvent::Knock {
                    knock,
                    identity: account.to_string(),
                    name: username,
                }),
                _ => {}
            }
        }
        out
    }
    fn answer_knock(&mut self, knock: &str, admit: bool) {
        self.client.answer_knock(knock, admit);
    }
    fn shows_replay(&mut self, on: bool) {
        self.replay = on;
    }
    fn allows_cheats(&mut self, on: bool) {
        self.cheats = on;
    }
    fn announce(&mut self, map: &str, game: wusel_match::GameId, _places: usize) {
        if self.hosted.is_some() && self.announced.as_ref().is_none_or(|a| (a.0.as_str(), a.1, a.2, a.3) != (map, game, self.replay, self.cheats)) {
            let mut about = crate::net::about(map, game);
            if self.replay {
                about.insert(crate::net::REPLAY.into(), "1".into());
            }
            if self.cheats {
                about.insert(crate::net::CHEATS.into(), "1".into());
            }
            self.client.set_metadata(about);
            self.announced = Some((map.into(), game, self.replay, self.cheats));
        }
    }
    fn plays(&mut self, games: &[wusel_match::GameId]) {
        if self.hosted.is_some() && self.ranked.is_none() {
            crate::release::play(&mut self.client, games);
        }
    }
    fn set_code(&mut self, code: Option<String>) {
        if code.is_some() {
            self.room_code = code;
        }
    }
    fn host_back(&mut self) {
        self.end_migration();
    }
    fn host_gone(&self) -> bool {
        self.room_gone
    }
    fn reconnect(&mut self) {
        self.rejoin();
    }
    fn migrate(&mut self, token: u64, turn: usize) -> bool {
        WzTransport::migrate(self, token, turn)
    }
    fn host_continuation(&mut self, token: u64, max_players: u32) {
        WzTransport::host_continuation(self, token, max_players)
    }
    fn peer_count(&self) -> usize {
        self.peers.len()
    }
    fn rated(&self) -> bool {
        self.ranked.is_some()
    }
    fn report_result(&mut self, won: bool) {
        self.report_ranked(won);
    }
    fn identity(&self) -> Option<String> {
        self.client.account().map(|a| a.id.to_string())
    }
    fn name(&self) -> Option<String> {
        self.client.account().map(|a| a.username)
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}
