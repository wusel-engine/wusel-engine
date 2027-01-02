//! Serverless transport over plain UDP, for LAN and direct-IP games.
//!
//! A star around the host, like every [`Transport`]: guests connect to the
//! host's address with a handshake and only ever talk to the host.
//!
//! * Packets start with a 4-byte magic and a wire version; anything else on
//!   the port is ignored. A handshake (`CONNECT`) carries what the guest's
//!   program is ([`Release`]), its identity and name, and a random session
//!   number that tags every later packet of the connection. The host answers
//!   `ACCEPT` or `REFUSE` (with a reason). Like messages, these packets grow
//!   only at the end ([`crate::msg`]).
//! * Reliable messages are numbered per connection and delivered in order;
//!   every packet carries a cumulative ack plus a 128-bit selective ack, at
//!   most [`WINDOW`] messages are in flight, unacked ones are resent after a
//!   timeout derived from the round-trip time (measured by pings every
//!   500 ms, which also keep the link alive). Unreliable datagrams go out
//!   right away. Messages are never fragmented: at most [`MAX_DATAGRAM`]
//!   bytes each, as the trait demands.
//! * A peer silent for [`UdpTransport::set_timeout`] (10 s) is dropped
//!   (`PeerLeft`). A guest that lost its host keeps knocking at the host's
//!   address with a fresh session; the host sees a new peer with the same
//!   identity, so the lockstep host gives the seat back. A handshake from an
//!   identity that is already connected replaces the old connection.
//! * Peer ids are local and never reused: the host numbers its guests from
//!   1, a guest numbers each connection to a host from 1.
//! * Host migration ([`Link::migrate`]): the host tells its guests every two
//!   seconds who is connected (identity and address as the host sees it).
//!   When the host is gone for good (it said goodbye, or no answer for
//!   [`UdpTransport::set_gone_after`]), the successor whose turn it is keeps
//!   its socket and starts accepting handshakes; the others knock at all
//!   known addresses with the game's token until one accepts.
//! * LAN discovery ([`discovery`]): std has no `SO_REUSEADDR`, so several
//!   hosts on one machine cannot share one discovery port. Instead every
//!   host answers queries on its own game socket, and hosts with port 0
//!   take the first free port of [`DEFAULT_PORT`]`..+`[`PORT_RANGE`]. The
//!   browser sends its query to that whole range and to [`DISCOVERY_PORT`],
//!   which the first host on a machine also binds (so a host on a custom
//!   port is still found if it is the only one).

use crate::msg::tolerant;
use crate::release::{Other, Release, Rules, Why};
use crate::transport::{Link, LinkEvent, MAX_DATAGRAM, NetEvent, PeerId, Transport};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};
use std::time::{Duration, Instant};

/// Port LAN browsers also query (bound by the first host on a machine).
pub const DISCOVERY_PORT: u16 = 47624;
/// Default game port for direct-IP games; hosts with port 0 take the first
/// free one of `DEFAULT_PORT..DEFAULT_PORT + PORT_RANGE`.
pub const DEFAULT_PORT: u16 = 47625;
/// Number of game ports LAN browsers query.
pub const PORT_RANGE: u16 = 8;
/// This program's version. It need not be the other side's: see [`Release::apart`].
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
/// Reliable messages in flight per connection.
pub const WINDOW: u32 = 128;

const MAGIC: [u8; 4] = *b"LSUD";
const WIRE: u8 = 1;

const K_CONNECT: u8 = 1;
const K_ACCEPT: u8 = 2;
const K_REFUSE: u8 = 3;
const K_FRAME: u8 = 4;
/// The sender closed the connection.
const K_BYE: u8 = 5;
/// The sender does not know the session (it restarted or dropped us).
const K_RESET: u8 = 6;
/// Host → guest: connected guests (for a host migration).
const K_MEMBERS: u8 = 7;
const K_QUERY: u8 = 8;
const K_INFO: u8 = 9;

const DEFAULT_TIMEOUT: Duration = Duration::from_secs(10);
const DEFAULT_GONE_AFTER: Duration = Duration::from_secs(15);
const RETRY: Duration = Duration::from_millis(500);
const MEMBERS_EVERY: Duration = Duration::from_secs(2);
/// Each successor in line gets this long to open the continuation.
const MIGRATE_TURN: Duration = Duration::from_secs(5);
/// Not a limit for players or spectators: a flood of false handshakes shall not fill the memory.
const MAX_PEERS: usize = 4096;
const MAX_TEXT: usize = 128;

/// A random number (seeded per process by the std hasher, plus the time).
fn random_u64() -> u64 {
    use std::hash::{BuildHasher, Hasher};
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let mut h = std::collections::hash_map::RandomState::new().build_hasher();
    h.write_u128(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos()),
    );
    h.write_u64(COUNTER.fetch_add(1, Ordering::Relaxed));
    h.finish() | 1
}

fn packet(kind: u8, body: &[u8]) -> Vec<u8> {
    let mut p = Vec::with_capacity(6 + body.len());
    p.extend_from_slice(&MAGIC);
    p.push(WIRE);
    p.push(kind);
    p.extend_from_slice(body);
    p
}

fn session_packet(kind: u8, session: u64, body: &[u8]) -> Vec<u8> {
    let mut b = Vec::with_capacity(8 + body.len());
    b.extend_from_slice(&session.to_le_bytes());
    b.extend_from_slice(body);
    packet(kind, &b)
}

fn read_u32(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?))
}

fn read_u64(b: &[u8], at: usize) -> Option<u64> {
    Some(u64::from_le_bytes(b.get(at..at + 8)?.try_into().ok()?))
}

fn clip(s: &str) -> String {
    s.chars().take(MAX_TEXT).collect()
}

/// The address of the interface that routes outward (no packet is sent).
fn lan_ip() -> Option<Ipv4Addr> {
    let s = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    s.connect((Ipv4Addr::new(192, 0, 2, 1), 9)).ok()?;
    match s.local_addr().ok()?.ip() {
        IpAddr::V4(ip) if !ip.is_unspecified() => Some(ip),
        _ => None,
    }
}

#[derive(Serialize, Deserialize)]
struct Connect {
    session: u64,
    protocol: u32,
    version: String,
    identity: String,
    name: String,
    /// Knocking at the continuation of this game (host migration).
    token: Option<u64>,
    /// (these two since protocol 19)
    oldest: u32,
    rules: Rules,
}

#[derive(Serialize, Deserialize)]
struct Accept {
    session: u64,
    identity: String,
    name: String,
}

#[derive(Serialize, Deserialize)]
struct Info {
    instance: u64,
    port: u16,
    protocol: u32,
    version: String,
    advert: Advert,
    /// (these two since protocol 19)
    oldest: u32,
    rules: Rules,
    /// They watch a replay. (Since protocol 20.)
    replay: bool,
    /// The rules allow cheats. (Since protocol 21.)
    cheats: bool,
}

// ---------------------------------------------------------------------------
// Reliability layer

const F_ACK: u8 = 0;
const F_RELIABLE: u8 = 1;
const F_UNRELIABLE: u8 = 2;
const F_PING: u8 = 3;
const F_PONG: u8 = 4;
/// Frame header: kind, cumulative ack, selective ack bits.
const FRAME_HEAD: usize = 1 + 4 + 16;

const PING_EVERY: Duration = Duration::from_millis(500);
const INITIAL_RTO: Duration = Duration::from_millis(300);
const MIN_RTO: Duration = Duration::from_millis(40);
const MAX_RTO: Duration = Duration::from_secs(3);

struct Pending {
    data: Vec<u8>,
    sent: Option<Instant>,
    tries: u32,
}

/// One connection's reliability state, independent of sockets and clocks
/// (`now` is passed in). Frames are what goes after the session number.
/// Sequence numbers are `u32` and do not wrap within a game.
pub(crate) struct Channel {
    epoch: Instant,
    next_seq: u32,
    out: BTreeMap<u32, Pending>,
    /// Every reliable message below this one has been received.
    recv_next: u32,
    recv_buf: BTreeMap<u32, Vec<u8>>,
    ack_due: bool,
    pongs: Vec<u64>,
    last_ping: Option<Instant>,
    srtt: Option<Duration>,
    rttvar: Duration,
    rto: Duration,
    pub last_heard: Instant,
}

impl Channel {
    pub fn new(now: Instant) -> Self {
        Channel {
            epoch: now,
            next_seq: 0,
            out: BTreeMap::new(),
            recv_next: 0,
            recv_buf: BTreeMap::new(),
            ack_due: false,
            pongs: Vec::new(),
            last_ping: None,
            srtt: None,
            rttvar: Duration::ZERO,
            rto: INITIAL_RTO,
            last_heard: now,
        }
    }

    pub fn rtt(&self) -> Option<Duration> {
        self.srtt
    }

    /// How much the round-trip time varies.
    pub fn spread(&self) -> Option<Duration> {
        self.srtt.map(|_| self.rttvar)
    }

    /// Reliable messages not acknowledged yet.
    #[cfg(test)]
    pub fn backlog(&self) -> usize {
        self.out.len()
    }

    pub fn queue_reliable(&mut self, data: &[u8]) {
        self.out.insert(
            self.next_seq,
            Pending {
                data: data.to_vec(),
                sent: None,
                tries: 0,
            },
        );
        self.next_seq += 1;
    }

    fn head(&mut self, kind: u8) -> Vec<u8> {
        let mut bits = 0u128;
        for &s in self
            .recv_buf
            .range(self.recv_next + 1..self.recv_next.saturating_add(129))
            .map(|(s, _)| s)
        {
            bits |= 1 << (s - self.recv_next - 1);
        }
        self.ack_due = false;
        let mut f = Vec::with_capacity(FRAME_HEAD + 12);
        f.push(kind);
        f.extend_from_slice(&self.recv_next.to_le_bytes());
        f.extend_from_slice(&bits.to_le_bytes());
        f
    }

    pub fn unreliable(&mut self, data: &[u8]) -> Vec<u8> {
        let mut f = self.head(F_UNRELIABLE);
        f.extend_from_slice(data);
        f
    }

    fn micros(&self, now: Instant) -> u64 {
        now.saturating_duration_since(self.epoch).as_micros() as u64
    }

    fn rtt_sample(&mut self, r: Duration) {
        match self.srtt {
            None => {
                self.srtt = Some(r);
                self.rttvar = r / 2;
            }
            Some(s) => {
                let diff = if s > r { s - r } else { r - s };
                self.rttvar = self.rttvar * 3 / 4 + diff / 4;
                self.srtt = Some(s * 7 / 8 + r / 8);
            }
        }
        let s = self.srtt.unwrap_or(r);
        self.rto = (s + (self.rttvar * 4).max(Duration::from_millis(10))).clamp(MIN_RTO, MAX_RTO);
    }

    /// Handle a received frame; returns the payloads now deliverable, in order.
    pub fn receive(&mut self, now: Instant, f: &[u8]) -> Vec<Vec<u8>> {
        let mut out = Vec::new();
        if f.len() < FRAME_HEAD {
            return out;
        }
        let kind = f[0];
        let ack = read_u32(f, 1).unwrap_or(0);
        let bits = u128::from_le_bytes(f[5..21].try_into().unwrap());
        let body = &f[FRAME_HEAD..];
        self.last_heard = now;
        // acknowledgements
        if ack > 0 {
            self.out = self.out.split_off(&ack);
        }
        if bits != 0 {
            for i in 0..128u32 {
                if bits & (1 << i) != 0 {
                    self.out.remove(&ack.wrapping_add(1 + i));
                }
            }
        }
        match kind {
            F_RELIABLE => {
                let Some(seq) = read_u32(body, 0) else { return out };
                self.ack_due = true;
                if seq >= self.recv_next && seq - self.recv_next < WINDOW {
                    self.recv_buf
                        .entry(seq)
                        .or_insert_with(|| body[4..].to_vec());
                    while let Some(d) = self.recv_buf.remove(&self.recv_next) {
                        out.push(d);
                        self.recv_next += 1;
                    }
                }
            }
            F_UNRELIABLE => out.push(body.to_vec()),
            F_PING => {
                if let Some(t) = read_u64(body, 0) {
                    self.pongs.push(t);
                }
            }
            F_PONG => {
                if let Some(t) = read_u64(body, 0) {
                    let n = self.micros(now);
                    if t <= n {
                        self.rtt_sample(Duration::from_micros(n - t));
                    }
                }
            }
            _ => {}
        }
        out
    }

    /// Frames to send now: pongs, a ping when due, reliable messages due
    /// for (re)transmission within the window, and an ack if one is owed.
    pub fn flush(&mut self, now: Instant) -> Vec<Vec<u8>> {
        let mut frames = Vec::new();
        for t in std::mem::take(&mut self.pongs) {
            let mut f = self.head(F_PONG);
            f.extend_from_slice(&t.to_le_bytes());
            frames.push(f);
        }
        if self.last_ping.is_none_or(|t| now.saturating_duration_since(t) >= PING_EVERY) {
            self.last_ping = Some(now);
            let mut f = self.head(F_PING);
            f.extend_from_slice(&self.micros(now).to_le_bytes());
            frames.push(f);
        }
        let base = self.out.keys().next().copied().unwrap_or(self.next_seq);
        let head = self.head(F_RELIABLE);
        let rto = self.rto;
        for (&seq, p) in self.out.range_mut(..base.saturating_add(WINDOW)) {
            let due = match p.sent {
                None => true,
                Some(t) => {
                    let wait = (rto * (1 << p.tries.saturating_sub(1).min(4))).min(MAX_RTO);
                    now.saturating_duration_since(t) >= wait
                }
            };
            if due {
                let mut f = head.clone();
                f.extend_from_slice(&seq.to_le_bytes());
                f.extend_from_slice(&p.data);
                frames.push(f);
                p.sent = Some(now);
                p.tries += 1;
            }
        }
        if frames.is_empty() && self.ack_due {
            frames.push(self.head(F_ACK));
        }
        self.ack_due = false;
        frames
    }

    /// A frame from [`Channel::flush`] did not get out: with the next one it is as if new.
    pub fn stuck(&mut self, frame: &[u8]) {
        if frame.first() == Some(&F_RELIABLE)
            && let Some(p) = read_u32(frame, FRAME_HEAD).and_then(|seq| self.out.get_mut(&seq))
        {
            p.tries -= 1;
            if p.tries == 0 {
                p.sent = None;
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Transport

/// What a host tells LAN browsers about its game.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Advert {
    /// Game (or host player) name.
    pub name: String,
    pub map: String,
    /// Whose map it is.
    pub game: wusel_match::GameId,
    pub players: u8,
    pub max_players: u8,
}

/// Why connecting to a host failed.
#[derive(Debug)]
pub enum ConnectError {
    /// The host answered no (game full, …); the reason is meant for the
    /// player.
    Refused(String),
    /// The host's release and ours cannot play together.
    Other(Other),
    /// No answer within the timeout.
    TimedOut,
    Io(io::Error),
}

impl std::fmt::Display for ConnectError {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            ConnectError::Refused(r) => write!(f, "the host refused: {r}"),
            ConnectError::Other(o) => o.fmt(f),
            ConnectError::TimedOut => write!(f, "the host did not answer"),
            ConnectError::Io(e) => write!(f, "network error: {e}"),
        }
    }
}

impl std::error::Error for ConnectError {}

impl From<io::Error> for ConnectError {
    fn from(e: io::Error) -> Self {
        ConnectError::Io(e)
    }
}

/// What a host before protocol 19 answers to every other release: only a text.
fn other_of(reason: &str) -> Option<Other> {
    let (version, rest) = reason.strip_prefix("the host runs version ")?.split_once(" (protocol ")?;
    let protocol = rest.split_once(')')?.0.parse().ok()?;
    let release = Release { protocol, ..Release::named(version) };
    Some(Other { release, why: Why::Messages, games: Vec::new() })
}

struct Peer {
    addr: SocketAddr,
    session: u64,
    identity: String,
    name: String,
    chan: Channel,
}

struct HostSide {
    /// Tells this host apart in LAN answers.
    instance: u64,
    discovery: Option<UdpSocket>,
    advert: Option<Advert>,
    replay: bool,
    cheats: bool,
    /// Continuation of this game (host migration): admits its knocks.
    token: Option<u64>,
    max_peers: usize,
    last_members: Option<Instant>,
}

struct Migration {
    since: Instant,
    targets: Vec<SocketAddr>,
}

struct GuestSide {
    host: SocketAddr,
    host_peer: Option<PeerId>,
    /// Session of the current (or attempted) connection.
    session: u64,
    /// When the link to the host dropped.
    lost: Option<Instant>,
    /// The host said goodbye.
    bye: bool,
    last_try: Option<Instant>,
    refused: Option<String>,
    /// … if that is because of our release.
    other: Option<Other>,
    /// Game token we knock with after a migration.
    token: Option<u64>,
    /// Guests of the host as it last told us: (identity, address).
    members: Vec<(String, SocketAddr)>,
    migration: Option<Migration>,
}

enum Role {
    Host(HostSide),
    Guest(GuestSide),
}

/// A UDP endpoint: host ([`UdpHost::bind`]) or guest ([`UdpGuest::connect`]).
/// All work happens in [`Transport::poll`] and [`Transport::send`]; call
/// `poll` every frame.
pub struct UdpTransport {
    socket: UdpSocket,
    release: Release,
    identity: String,
    name: String,
    peers: BTreeMap<PeerId, Peer>,
    next_id: PeerId,
    events: Vec<NetEvent>,
    link_events: Vec<LinkEvent>,
    timeout: Duration,
    gone_after: Duration,
    role: Role,
}

/// Host side constructor.
pub struct UdpHost;

impl UdpHost {
    /// Host on UDP `port` (all IPv4 interfaces). Port 0: the first free
    /// port of `DEFAULT_PORT..DEFAULT_PORT + PORT_RANGE` (found by LAN
    /// browsers), else any free port. `name`/`identity`: ours, as guests
    /// see them. The host is not listed on the LAN until
    /// [`UdpTransport::set_advert`].
    pub fn bind(port: u16, name: &str, identity: &str) -> io::Result<UdpTransport> {
        let socket = if port != 0 {
            UdpSocket::bind((Ipv4Addr::UNSPECIFIED, port))?
        } else {
            (DEFAULT_PORT..DEFAULT_PORT + PORT_RANGE)
                .find_map(|p| UdpSocket::bind((Ipv4Addr::UNSPECIFIED, p)).ok())
                .map_or_else(|| UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)), Ok)?
        };
        socket.set_nonblocking(true)?;
        let discovery = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, DISCOVERY_PORT))
            .and_then(|s| s.set_nonblocking(true).map(|_| s))
            .ok();
        let mut t = UdpTransport::new(socket, name, identity, Role::Host(HostSide {
            instance: random_u64(),
            discovery,
            advert: None,
            replay: false,
            cheats: false,
            token: None,
            max_peers: MAX_PEERS,
            last_members: None,
        }));
        t.link_events.push(LinkEvent::Code(Some(t.code())));
        Ok(t)
    }
}

/// Guest side constructor.
pub struct UdpGuest;

impl UdpGuest {
    /// Connect to the host at `addr`, waiting up to `timeout` for its
    /// answer. `identity`: a stable id of this player (the same after a
    /// restart, so a reconnect gets the seat back); `name`: display name.
    /// The host appears as `PeerJoined` on the first poll
    /// ([`UdpTransport::host_peer`]).
    pub fn connect(
        addr: SocketAddr,
        name: &str,
        identity: &str,
        timeout: Duration,
    ) -> Result<UdpTransport, ConnectError> {
        UdpGuest::connect_as(Release::own(), addr, name, identity, timeout)
    }

    /// The same as if this program were another release.
    pub fn connect_as(release: Release, addr: SocketAddr, name: &str, identity: &str, timeout: Duration) -> Result<UdpTransport, ConnectError> {
        let socket = match addr {
            SocketAddr::V4(_) => UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0))?,
            SocketAddr::V6(_) => UdpSocket::bind((std::net::Ipv6Addr::UNSPECIFIED, 0))?,
        };
        socket.set_nonblocking(true)?;
        let mut t = UdpTransport::new(socket, name, identity, Role::Guest(GuestSide {
            host: addr,
            host_peer: None,
            session: random_u64(),
            lost: None,
            bye: false,
            last_try: None,
            refused: None,
            other: None,
            token: None,
            members: Vec::new(),
            migration: None,
        }));
        t.release = release;
        let deadline = Instant::now() + timeout;
        loop {
            t.try_connect(None);
            t.pump();
            let Role::Guest(g) = &t.role else { unreachable!() };
            if g.host_peer.is_some() {
                return Ok(t);
            }
            if let Some(o) = &g.other {
                return Err(ConnectError::Other(o.clone()));
            }
            if let Some(r) = &g.refused {
                return Err(ConnectError::Refused(r.clone()));
            }
            if Instant::now() >= deadline {
                return Err(ConnectError::TimedOut);
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

impl UdpTransport {
    fn new(socket: UdpSocket, name: &str, identity: &str, role: Role) -> Self {
        UdpTransport {
            socket,
            release: Release::own(),
            identity: clip(identity),
            name: clip(name),
            peers: BTreeMap::new(),
            next_id: 1,
            events: Vec::new(),
            link_events: Vec::new(),
            timeout: DEFAULT_TIMEOUT,
            gone_after: DEFAULT_GONE_AFTER,
            role,
        }
    }

    /// The local UDP port.
    pub fn local_port(&self) -> u16 {
        self.socket.local_addr().map_or(0, |a| a.port())
    }

    /// Guest: the host's address (after a migration: the new host's).
    pub fn host_addr(&self) -> Option<SocketAddr> {
        match &self.role {
            Role::Guest(g) => Some(g.host),
            Role::Host(_) => None,
        }
    }

    /// Guest: the host's peer id while connected.
    pub fn host_peer(&self) -> Option<PeerId> {
        match &self.role {
            Role::Guest(g) => g.host_peer,
            Role::Host(_) => None,
        }
    }

    pub fn is_host(&self) -> bool {
        matches!(self.role, Role::Host(_))
    }

    /// Guest: why the host refused our last handshake.
    pub fn refused(&self) -> Option<&str> {
        match &self.role {
            Role::Guest(g) => g.refused.as_deref(),
            Role::Host(_) => None,
        }
    }

    /// Speak as if this program were another release.
    pub fn set_release(&mut self, release: Release) {
        self.release = release;
    }

    /// Host: what LAN browsers see (`None`: not listed).
    pub fn set_advert(&mut self, advert: Option<Advert>) {
        if let Role::Host(h) = &mut self.role {
            h.advert = advert;
        }
    }

    /// Silence after which a peer counts as gone (default 10 s).
    pub fn set_timeout(&mut self, d: Duration) {
        self.timeout = d;
    }

    /// Guest: how long a lost host may stay silent before it counts as
    /// gone for good and a successor takes over (default 15 s).
    pub fn set_gone_after(&mut self, d: Duration) {
        self.gone_after = d;
    }

    /// "address:port" others join us with (our LAN address if known).
    pub fn code(&self) -> String {
        let ip = lan_ip().unwrap_or(Ipv4Addr::LOCALHOST);
        format!("{ip}:{}", self.local_port())
    }

    /// False: there is no room for it at the moment.
    fn send_to(&self, addr: SocketAddr, p: &[u8]) -> bool {
        match self.socket.send_to(p, addr) {
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => false,
            Err(e) => {
                log::debug!("udp: send to {addr}: {e}");
                true
            }
            Ok(_) => true,
        }
    }

    fn try_connect(&mut self, token: Option<u64>) {
        let Role::Guest(g) = &mut self.role else { return };
        if g.last_try.is_some_and(|t| t.elapsed() < RETRY) {
            return;
        }
        g.last_try = Some(Instant::now());
        let c = Connect {
            session: g.session,
            protocol: self.release.protocol,
            version: self.release.version.clone(),
            identity: self.identity.clone(),
            name: self.name.clone(),
            token: token.or(g.token),
            oldest: self.release.oldest,
            rules: self.release.rules.clone(),
        };
        let p = packet(K_CONNECT, &bincode::serialize(&c).unwrap_or_default());
        let targets: Vec<SocketAddr> = match &g.migration {
            Some(m) => m.targets.clone(),
            None => vec![g.host],
        };
        for a in targets {
            self.send_to(a, &p);
        }
    }

    fn peer_at(&self, addr: SocketAddr, session: u64) -> Option<PeerId> {
        self.peers
            .iter()
            .find(|(_, p)| p.addr == addr && p.session == session)
            .map(|(&id, _)| id)
    }

    fn remove_peer(&mut self, id: PeerId, bye: bool) {
        if self.peers.remove(&id).is_none() {
            return;
        }
        self.events.push(NetEvent::PeerLeft(id));
        match &mut self.role {
            Role::Guest(g) if g.host_peer == Some(id) => {
                g.host_peer = None;
                g.lost = Some(Instant::now());
                g.bye = bye;
                g.session = random_u64();
                g.last_try = None;
            }
            Role::Host(h) => h.last_members = None,
            _ => {}
        }
    }

    fn send_frames(&mut self, id: PeerId, now: Instant) {
        let Some(p) = self.peers.get_mut(&id) else { return };
        let frames = p.chan.flush(now);
        let (addr, session) = (p.addr, p.session);
        let mut full = false;
        for f in frames {
            // (the system takes no more now: what is left waits for the next time)
            full = full || !self.send_to(addr, &session_packet(K_FRAME, session, &f));
            if full && let Some(p) = self.peers.get_mut(&id) {
                p.chan.stuck(&f);
            }
        }
    }

    /// Receive everything waiting on the socket(s) and run the timers.
    fn pump(&mut self) {
        let mut buf = [0u8; 2048];
        loop {
            match self.socket.recv_from(&mut buf) {
                Ok((n, from)) => self.handle(&buf[..n], from, false),
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => break,
                // Windows reports ICMP port unreachable on the next receive
                Err(e) if e.kind() == io::ErrorKind::ConnectionReset => continue,
                Err(e) => {
                    log::debug!("udp: receive: {e}");
                    break;
                }
            }
        }
        loop {
            let r = match &self.role {
                Role::Host(HostSide {
                    discovery: Some(d), ..
                }) => d.recv_from(&mut buf),
                _ => break,
            };
            match r {
                Ok((n, from)) => self.handle(&buf[..n], from, true),
                Err(e) if e.kind() == io::ErrorKind::ConnectionReset => continue,
                Err(_) => break,
            }
        }
        let now = Instant::now();
        let dead: Vec<PeerId> = self
            .peers
            .iter()
            .filter(|(_, p)| now.saturating_duration_since(p.chan.last_heard) > self.timeout)
            .map(|(&id, _)| id)
            .collect();
        for id in dead {
            log::info!("udp: peer {id} timed out");
            self.remove_peer(id, false);
        }
        let ids: Vec<PeerId> = self.peers.keys().copied().collect();
        for id in ids {
            self.send_frames(id, now);
        }
        let gone = self.host_gone();
        match &mut self.role {
            Role::Host(h) => {
                if h.last_members.is_none_or(|t| t.elapsed() >= MEMBERS_EVERY) {
                    h.last_members = Some(now);
                    self.send_members();
                }
            }
            Role::Guest(g) => {
                // keep knocking at a lost host until it counts as gone
                if g.host_peer.is_none() && g.lost.is_some() && g.migration.is_none() && !gone {
                    self.try_connect(None);
                }
            }
        }
    }

    fn send_members(&mut self) {
        let mut list: Vec<(String, SocketAddr)> = self
            .peers
            .values()
            .map(|p| (p.identity.clone(), p.addr))
            .collect();
        list.truncate(8);
        let body = bincode::serialize(&list).unwrap_or_default();
        for p in self.peers.values() {
            self.send_to(p.addr, &session_packet(K_MEMBERS, p.session, &body));
        }
    }

    fn handle(&mut self, b: &[u8], from: SocketAddr, discovery: bool) {
        if b.len() < 6 || b[..4] != MAGIC {
            return;
        }
        let kind = b[5];
        let body = &b[6..];
        if b[4] != WIRE {
            if kind == K_CONNECT
                && self.is_host()
                && let Some(session) = read_u64(body, 0)
            {
                self.refuse(from, session, "incompatible network protocol (different game version)", None);
            }
            return;
        }
        if discovery && kind != K_QUERY {
            return;
        }
        match kind {
            K_QUERY => self.answer_query(from, discovery),
            K_CONNECT => {
                if let Some(c) = tolerant::<Connect>(body) {
                    self.on_connect(c, from);
                }
            }
            K_ACCEPT => {
                if let Some(a) = tolerant::<Accept>(body) {
                    self.on_accept(a, from);
                }
            }
            K_REFUSE => {
                let Some(session) = read_u64(body, 0) else { return };
                // the text, and behind a zero what a program can use
                let mut both = body[8..].splitn(2, |b| *b == 0);
                let reason = String::from_utf8_lossy(both.next().unwrap_or_default()).into_owned();
                let other = both.next().and_then(tolerant::<Other>).or_else(|| other_of(&reason));
                if let Role::Guest(g) = &mut self.role
                    && g.session == session
                    && g.host_peer.is_none()
                    && g.migration.is_none()
                    && from == g.host
                {
                    log::warn!("udp: host refused: {reason}");
                    (g.refused, g.other) = (Some(reason), other);
                }
            }
            K_FRAME => {
                let Some(session) = read_u64(body, 0) else { return };
                match self.peer_at(from, session) {
                    Some(id) => {
                        let p = self.peers.get_mut(&id).unwrap();
                        for data in p.chan.receive(Instant::now(), &body[8..]) {
                            self.events.push(NetEvent::Data { peer: id, data });
                        }
                    }
                    None => {
                        self.send_to(from, &session_packet(K_RESET, session, &[]));
                    }
                }
            }
            K_BYE | K_RESET => {
                let Some(session) = read_u64(body, 0) else { return };
                if let Some(id) = self.peer_at(from, session) {
                    log::info!("udp: peer {id} {}", if kind == K_BYE { "left" } else { "reset the link" });
                    self.remove_peer(id, kind == K_BYE);
                }
            }
            K_MEMBERS => {
                let Some(session) = read_u64(body, 0) else { return };
                let Ok(list) = bincode::deserialize::<Vec<(String, SocketAddr)>>(&body[8..]) else {
                    return;
                };
                if let Role::Guest(g) = &mut self.role
                    && g.host_peer.is_some()
                    && g.host == from
                    && self.peers.values().any(|p| p.addr == from && p.session == session)
                {
                    // a guest on the host's own machine is reachable at the host's address
                    g.members = list
                        .into_iter()
                        .map(|(id, mut a)| {
                            if a.ip().is_loopback() || a.ip().is_unspecified() {
                                a.set_ip(from.ip());
                            }
                            (id, a)
                        })
                        .collect();
                }
            }
            _ => {}
        }
    }

    fn refuse(&self, to: SocketAddr, session: u64, reason: &str, other: Option<&Other>) {
        let mut body = session.to_le_bytes().to_vec();
        body.extend_from_slice(reason.as_bytes());
        if let Some(o) = other {
            body.push(0);
            body.extend(bincode::serialize(o).unwrap_or_default());
        }
        self.send_to(to, &packet(K_REFUSE, &body));
    }

    fn answer_query(&self, from: SocketAddr, discovery: bool) {
        let Role::Host(h) = &self.role else { return };
        let Some(advert) = &h.advert else { return };
        // the players now: the host and its connected guests
        let mut advert = advert.clone();
        advert.players = advert.players.max(1 + self.peers.len().min(254) as u8);
        let info = Info {
            instance: h.instance,
            port: self.local_port(),
            protocol: self.release.protocol,
            version: self.release.version.clone(),
            advert,
            oldest: self.release.oldest,
            rules: self.release.rules.clone(),
            replay: h.replay,
            cheats: h.cheats,
        };
        let p = packet(K_INFO, &bincode::serialize(&info).unwrap_or_default());
        let socket = match (&h.discovery, discovery) {
            (Some(d), true) => d,
            _ => &self.socket,
        };
        let _ = socket.send_to(&p, from);
    }

    fn on_connect(&mut self, c: Connect, from: SocketAddr) {
        let Role::Host(h) = &self.role else { return };
        // (whether the rules are the same depends on what is played: the lockstep host asks that)
        let guest = Release { version: c.version.clone(), protocol: c.protocol, oldest: c.oldest, rules: c.rules.clone() };
        if !self.release.speaks_with(&guest) {
            // Releases before protocol 19 show this text as it is, and newer ones read the version
            // in it (`other_of`): keep its form.
            let Release { version, protocol, .. } = &self.release;
            let reason = format!("the host runs version {version} (protocol {protocol}), you have {} (protocol {})", guest.version, guest.protocol);
            let other = Other { release: self.release.clone(), why: Why::Messages, games: Vec::new() };
            self.refuse(from, c.session, &reason, Some(&other).filter(|_| guest.oldest > 0));
            return;
        }
        if c.token.is_some() && c.token != h.token {
            self.refuse(from, c.session, "no such game here", None);
            return;
        }
        let max = h.max_peers;
        if let Some(id) = self.peer_at(from, c.session) {
            // our accept got lost
            self.send_accept(id);
            return;
        }
        let identity = clip(&c.identity);
        let stale: Vec<PeerId> = self
            .peers
            .iter()
            .filter(|(_, p)| p.addr == from || (!identity.is_empty() && p.identity == identity))
            .map(|(&id, _)| id)
            .collect();
        for id in stale {
            log::info!("udp: peer {id} replaced by a new connection");
            self.remove_peer(id, false);
        }
        if self.peers.len() >= max {
            self.refuse(from, c.session, "the game is full", None);
            return;
        }
        let id = self.next_id;
        self.next_id += 1;
        log::info!("udp: peer {id} ({}) connected from {from}", c.name);
        self.peers.insert(id, Peer {
            addr: from,
            session: c.session,
            identity,
            name: clip(&c.name),
            chan: Channel::new(Instant::now()),
        });
        self.events.push(NetEvent::PeerJoined(id));
        self.send_accept(id);
        if let Role::Host(h) = &mut self.role {
            h.last_members = None;
        }
    }

    fn send_accept(&self, id: PeerId) {
        let Some(p) = self.peers.get(&id) else { return };
        let a = Accept {
            session: p.session,
            identity: self.identity.clone(),
            name: self.name.clone(),
        };
        self.send_to(p.addr, &packet(K_ACCEPT, &bincode::serialize(&a).unwrap_or_default()));
    }

    fn on_accept(&mut self, a: Accept, from: SocketAddr) {
        let Role::Guest(g) = &mut self.role else { return };
        let known = from == g.host
            || g.migration.as_ref().is_some_and(|m| m.targets.contains(&from));
        if g.host_peer.is_some() || a.session != g.session || !known {
            return;
        }
        let id = self.next_id;
        self.next_id += 1;
        if from != g.host {
            log::info!("udp: continuing with the new host at {from}");
        }
        g.host = from;
        g.host_peer = Some(id);
        g.lost = None;
        g.bye = false;
        (g.refused, g.other) = (None, None);
        g.migration = None;
        g.members.clear();
        self.peers.insert(id, Peer {
            addr: from,
            session: a.session,
            identity: clip(&a.identity),
            name: clip(&a.name),
            chan: Channel::new(Instant::now()),
        });
        self.events.push(NetEvent::PeerJoined(id));
    }
}

impl Drop for UdpTransport {
    fn drop(&mut self) {
        for p in self.peers.values() {
            let _ = self
                .socket
                .send_to(&session_packet(K_BYE, p.session, &[]), p.addr);
        }
    }
}

impl Transport for UdpTransport {
    /// Panics if `data` is larger than [`MAX_DATAGRAM`]. Sends to unknown
    /// (or disconnected) peers are dropped.
    fn send(&mut self, peer: PeerId, reliable: bool, data: &[u8]) {
        assert!(data.len() <= MAX_DATAGRAM, "datagram too large: {}", data.len());
        let Some(p) = self.peers.get_mut(&peer) else {
            log::debug!("udp: send to unknown peer {peer}");
            return;
        };
        if reliable {
            p.chan.queue_reliable(data);
            self.send_frames(peer, Instant::now());
        } else {
            let f = p.chan.unreliable(data);
            let (addr, session) = (p.addr, p.session);
            self.send_to(addr, &session_packet(K_FRAME, session, &f));
        }
    }

    fn poll(&mut self) -> Vec<NetEvent> {
        self.pump();
        std::mem::take(&mut self.events)
    }

    fn rtt_ms(&self, peer: PeerId) -> Option<u32> {
        self.peers
            .get(&peer)?
            .chan
            .rtt()
            .map(|d| d.as_millis() as u32)
    }

    fn rtt_spread_ms(&self, peer: PeerId) -> Option<u32> {
        self.peers.get(&peer)?.chan.spread().map(|d| d.as_millis() as u32)
    }

    fn peer_identity(&self, peer: PeerId) -> Option<String> {
        self.peers
            .get(&peer)
            .map(|p| p.identity.clone())
            .filter(|i| !i.is_empty())
    }

    fn peer_name(&self, peer: PeerId) -> Option<String> {
        self.peers.get(&peer).map(|p| p.name.clone())
    }

    /// Games on the LAN or by address are among people who know each other.
    fn chat_allowed(&self) -> bool {
        true
    }
}

impl Link for UdpTransport {
    fn take_events(&mut self) -> Vec<LinkEvent> {
        std::mem::take(&mut self.link_events)
    }

    fn shows_replay(&mut self, on: bool) {
        if let Role::Host(h) = &mut self.role {
            h.replay = on;
        }
    }

    fn allows_cheats(&mut self, on: bool) {
        if let Role::Host(h) = &mut self.role {
            h.cheats = on;
        }
    }

    fn announce(&mut self, map: &str, game: wusel_match::GameId, places: usize) {
        if let Role::Host(h) = &mut self.role
            && let Some(a) = &mut h.advert
        {
            (a.game, a.max_players) = (game, places.min(u8::MAX.into()) as u8);
            if a.map != map {
                a.map = map.into();
            }
        }
    }

    fn host_back(&mut self) {
        if let Role::Guest(g) = &mut self.role
            && g.host_peer.is_some()
        {
            g.migration = None;
        }
    }

    fn host_gone(&self) -> bool {
        match &self.role {
            Role::Guest(g) => {
                g.host_peer.is_none()
                    && g.lost.is_some_and(|t| g.bye || t.elapsed() >= self.gone_after)
            }
            Role::Host(_) => false,
        }
    }

    fn reconnect(&mut self) {
        if !self.host_gone() {
            self.try_connect(None);
        }
    }

    fn migrate(&mut self, token: u64, turn: usize) -> bool {
        let identity = self.identity.clone();
        let Role::Guest(g) = &mut self.role else { return false };
        if g.host_peer.is_some() {
            return false;
        }
        if g.migration.is_none() {
            let mut targets: Vec<SocketAddr> = g
                .members
                .iter()
                .filter(|m| identity.is_empty() || m.0 != identity)
                .map(|m| m.1)
                .collect();
            targets.dedup();
            log::info!("udp: the host is gone; looking for its successor at {targets:?}");
            g.migration = Some(Migration {
                since: Instant::now(),
                targets,
            });
            g.token = Some(token);
            g.session = random_u64();
            g.last_try = None;
        }
        let m = g.migration.as_ref().unwrap();
        if m.since.elapsed() >= MIGRATE_TURN * turn.min(100) as u32 {
            return true;
        }
        self.try_connect(Some(token));
        false
    }

    fn host_continuation(&mut self, token: u64, max_players: u32) {
        log::info!("udp: continuing the game as its host on port {}", self.local_port());
        for id in self.peers.keys().copied().collect::<Vec<_>>() {
            self.remove_peer(id, false);
        }
        self.role = Role::Host(HostSide {
            instance: random_u64(),
            discovery: None,
            advert: None,
            replay: false,
            cheats: false,
            token: Some(token),
            max_peers: (max_players as usize).clamp(1, MAX_PEERS),
            last_members: None,
        });
        self.link_events.push(LinkEvent::Code(Some(self.code())));
    }

    fn peer_count(&self) -> usize {
        self.peers.len()
    }

    fn identity(&self) -> Option<String> {
        Some(self.identity.clone()).filter(|i| !i.is_empty())
    }

    fn name(&self) -> Option<String> {
        Some(self.name.clone())
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

// ---------------------------------------------------------------------------

/// Finding games on the local network.
pub mod discovery {
    use super::*;

    /// A game a host announced on the LAN.
    #[derive(Debug, Clone)]
    pub struct LanGame {
        /// Address to connect to (game port).
        pub addr: SocketAddr,
        pub advert: Advert,
        /// People watch a replay there.
        pub replay: bool,
        /// The rules of the match allow cheats.
        pub cheats: bool,
        pub release: Release,
        /// When the host last answered.
        pub seen: Instant,
        instance: u64,
    }

    impl LanGame {
        /// Why we cannot join it.
        pub fn apart(&self) -> Option<Why> {
            // (whether its map has a script turns out when we come in)
            Release::own().apart(&self.release, &[self.advert.game], false)
        }
    }

    /// Games not heard of for this long are dropped from the list.
    pub const EXPIRE: Duration = Duration::from_secs(5);
    const QUERY_EVERY: Duration = Duration::from_secs(1);

    /// Asks the LAN for games every second and lists the answers. Queries
    /// go to the IPv4 broadcast address, the local /24 broadcast address
    /// and the loopback address, each on [`DISCOVERY_PORT`] and the game
    /// port range.
    pub struct LanBrowser {
        socket: UdpSocket,
        games: BTreeMap<u64, LanGame>,
        last_query: Option<Instant>,
    }

    impl LanBrowser {
        pub fn new() -> io::Result<Self> {
            let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0))?;
            socket.set_broadcast(true)?;
            socket.set_nonblocking(true)?;
            Ok(LanBrowser {
                socket,
                games: BTreeMap::new(),
                last_query: None,
            })
        }

        fn query(&self) {
            let mut ips = vec![Ipv4Addr::BROADCAST, Ipv4Addr::LOCALHOST];
            if let Some(ip) = lan_ip() {
                let o = ip.octets();
                ips.push(Ipv4Addr::new(o[0], o[1], o[2], 255));
            }
            let p = packet(K_QUERY, &[]);
            for ip in ips {
                for port in std::iter::once(DISCOVERY_PORT).chain(DEFAULT_PORT..DEFAULT_PORT + PORT_RANGE) {
                    // errors (no network, no broadcast route) only cost an answer
                    let _ = self.socket.send_to(&p, (ip, port));
                }
            }
        }

        /// Send a query when due, collect answers; returns the games heard
        /// of within [`EXPIRE`], ordered by name.
        pub fn poll(&mut self) -> Vec<LanGame> {
            if self.last_query.is_none_or(|t| t.elapsed() >= QUERY_EVERY) {
                self.last_query = Some(Instant::now());
                self.query();
            }
            let mut buf = [0u8; 2048];
            loop {
                match self.socket.recv_from(&mut buf) {
                    Ok((n, from)) => {
                        let b = &buf[..n];
                        if n < 6 || b[..4] != MAGIC || b[4] != WIRE || b[5] != K_INFO {
                            continue;
                        }
                        let Some(info) = tolerant::<Info>(&b[6..]) else { continue };
                        let release = Release { version: info.version, protocol: info.protocol, oldest: info.oldest, rules: info.rules };
                        let addr = SocketAddr::new(from.ip(), info.port);
                        let g = self.games.entry(info.instance).or_insert_with(|| LanGame {
                            addr,
                            advert: info.advert.clone(),
                            replay: info.replay,
                            cheats: info.cheats,
                            release: release.clone(),
                            seen: Instant::now(),
                            instance: info.instance,
                        });
                        // the same host via loopback and via the LAN: keep the LAN address
                        if !addr.ip().is_loopback() || g.addr.ip().is_loopback() {
                            g.addr = addr;
                        }
                        (g.advert, g.replay, g.cheats) = (info.advert, info.replay, info.cheats);
                        g.release = release;
                        g.seen = Instant::now();
                    }
                    Err(e) if e.kind() == io::ErrorKind::ConnectionReset => continue,
                    Err(_) => break,
                }
            }
            self.games.retain(|_, g| g.seen.elapsed() < EXPIRE);
            let mut v: Vec<LanGame> = self.games.values().cloned().collect();
            v.sort_by(|a, b| a.advert.name.cmp(&b.advert.name).then(a.instance.cmp(&b.instance)));
            v
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// xorshift, deterministic.
    struct Rng(u64);
    impl Rng {
        fn next(&mut self) -> u64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            self.0
        }
        fn chance(&mut self, percent: u64) -> bool {
            self.next() % 100 < percent
        }
    }

    /// Two channels over a simulated network that loses, duplicates and
    /// reorders frames; returns what each side received.
    fn simulate(seed: u64, loss: u64, dup: u64, n: u32, ms: u64) -> (Vec<Vec<u8>>, Vec<Vec<u8>>, Vec<Duration>) {
        let t0 = Instant::now();
        let mut rng = Rng(seed);
        let mut chans = [Channel::new(t0), Channel::new(t0)];
        let mut wire: Vec<(u64, usize, Vec<u8>)> = Vec::new();
        let mut got: [Vec<Vec<u8>>; 2] = [Vec::new(), Vec::new()];
        let mut sent = [0u32; 2];
        let mut rtts = Vec::new();
        for now_ms in (0..ms).step_by(5) {
            let now = t0 + Duration::from_millis(now_ms);
            for side in 0..2 {
                // bursts of messages of varying size
                if sent[side] < n && rng.chance(40) {
                    for _ in 0..rng.next() % 20 {
                        if sent[side] < n {
                            let len = (rng.next() % MAX_DATAGRAM as u64) as usize;
                            let mut m = sent[side].to_le_bytes().to_vec();
                            m.resize(len.max(4), side as u8);
                            chans[side].queue_reliable(&m);
                            sent[side] += 1;
                        }
                    }
                }
                for f in chans[side].flush(now) {
                    if rng.chance(loss) {
                        continue;
                    }
                    let copies = if rng.chance(dup) { 2 } else { 1 };
                    for _ in 0..copies {
                        let delay = 10 + rng.next() % 50;
                        wire.push((now_ms + delay, 1 - side, f.clone()));
                    }
                }
            }
            let (due, rest): (Vec<_>, Vec<_>) = wire.into_iter().partition(|w| w.0 <= now_ms);
            wire = rest;
            for (_, to, f) in due {
                got[to].extend(chans[to].receive(now, &f));
            }
            if let Some(r) = chans[0].rtt() {
                rtts.push(r);
            }
        }
        assert_eq!(chans[0].backlog(), 0, "side 0 still has unacked messages");
        assert_eq!(chans[1].backlog(), 0, "side 1 still has unacked messages");
        let [a, b] = got;
        (a, b, rtts)
    }

    fn check(got: &[Vec<u8>], n: u32) {
        assert_eq!(got.len(), n as usize);
        for (i, m) in got.iter().enumerate() {
            assert_eq!(read_u32(m, 0), Some(i as u32), "message {i} out of order");
        }
    }

    #[test]
    fn reliable_in_order_on_a_clean_link() {
        let (a, b, rtts) = simulate(7, 0, 0, 2000, 20_000);
        check(&a, 2000);
        check(&b, 2000);
        let r = *rtts.last().unwrap();
        assert!(r >= Duration::from_millis(20) && r <= Duration::from_millis(120), "rtt {r:?}");
    }

    #[test]
    fn reliable_in_order_despite_loss_duplicates_and_reordering() {
        for seed in [1, 2, 3, 0x1234_5678] {
            let (a, b, _) = simulate(seed, 25, 10, 3000, 60_000);
            check(&a, 3000);
            check(&b, 3000);
        }
    }

    #[test]
    fn heavy_loss_still_delivers() {
        let (a, b, _) = simulate(99, 60, 20, 300, 120_000);
        check(&a, 300);
        check(&b, 300);
    }

    /// A host sends `size` bytes to each of its guests over one line of `rate` bytes per second,
    /// whose router keeps `keeps` milliseconds of it: when the last one has everything, and
    /// how many bytes went out for each that arrived.
    fn share(guests: usize, size: usize, rate: usize, keeps: usize) -> (Duration, f32) {
        let t0 = Instant::now();
        let mut hosts: Vec<Channel> = (0..guests).map(|_| Channel::new(t0)).collect();
        let mut theirs: Vec<Channel> = (0..guests).map(|_| Channel::new(t0)).collect();
        let parts = size.div_ceil(MAX_DATAGRAM);
        for h in &mut hosts {
            (0..parts).for_each(|_| h.queue_reliable(&[7; MAX_DATAGRAM]));
        }
        let (mut line, mut waits, mut room) = (std::collections::VecDeque::new(), 0, 0);
        let mut wire: std::collections::VecDeque<(u64, usize, bool, Vec<u8>)> = Default::default();
        let (mut got, mut out) = (vec![0; guests], 0);
        for ms in (0..600_000).step_by(5) {
            let now = t0 + Duration::from_millis(ms);
            for (n, h) in hosts.iter_mut().enumerate() {
                for f in h.flush(now) {
                    out += f.len();
                    if waits + f.len() <= rate * keeps / 1000 {
                        waits += f.len();
                        line.push_back((n, f));
                    }
                }
            }
            room += rate / 200;
            while let Some((n, f)) = line.pop_front_if(|(_, f): &mut (usize, Vec<u8>)| f.len() <= room) {
                (room, waits) = (room - f.len(), waits - f.len());
                wire.push_back((ms + 20, n, true, f));
            }
            room = room.min(4 * MAX_DATAGRAM);
            while let Some((_, n, there, f)) = wire.pop_front_if(|w| w.0 <= ms) {
                if there { got[n] += theirs[n].receive(now, &f).len() } else { _ = hosts[n].receive(now, &f) }
            }
            for (n, g) in theirs.iter_mut().enumerate() {
                wire.extend(g.flush(now).into_iter().map(|f| (ms + 20, n, false, f)));
            }
            wire.make_contiguous().sort_by_key(|w| w.0);
            if got.iter().all(|g| *g == parts) {
                return (Duration::from_millis(ms), out as f32 / (guests * parts * MAX_DATAGRAM) as f32);
            }
        }
        panic!("the game did not get through: {got:?} of {parts}");
    }

    /// Many guests get their game over one line of 40 Mbit/s: not as fast as the line alone would
    /// allow, but nobody is left behind.
    #[test]
    fn a_narrow_line_is_shared() {
        for (guests, size, keeps) in [(20, 2_000_000, 250), (20, 2_000_000, 50), (100, 500_000, 250), (250, 100_000, 250)] {
            let rate = 5_000_000;
            let (time, times) = share(guests, size, rate, keeps);
            let least = (guests * size) as f32 / rate as f32;
            println!("{guests} guests, {size} bytes each: {:.1} s (the line alone: {least:.1} s), sent {times:.2} times", time.as_secs_f32());
            assert!(time.as_secs_f32() < 8.0 * least, "{guests}: {time:?}, the line alone needs {least} s");
        }
    }

    #[test]
    fn unreliable_and_garbage() {
        let t0 = Instant::now();
        let mut a = Channel::new(t0);
        let mut b = Channel::new(t0);
        let f = a.unreliable(b"hello");
        assert_eq!(b.receive(t0, &f), vec![b"hello".to_vec()]);
        // short or random frames never panic nor deliver reliable data
        let mut rng = Rng(5);
        for len in 0..200 {
            let junk: Vec<u8> = (0..len).map(|_| rng.next() as u8).collect();
            let _ = b.receive(t0, &junk);
        }
        // a reliable message far beyond the window is ignored
        let mut f = b.head(F_RELIABLE);
        f.extend_from_slice(&(WINDOW + 5).to_le_bytes());
        f.extend_from_slice(b"x");
        assert!(a.receive(t0, &f).is_empty());
    }
}
