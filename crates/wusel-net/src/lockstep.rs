//! Host and guest lockstep sessions.

use crate::again::{Room, Start};
use crate::loading;
use crate::lobby::{BEAT, Countdown, HOST};
use crate::msg::{Joiner, Msg, PART, Roster, Stand, TALK, compress, decompress, encode, frames, unpack};
use crate::reaction::{self, Store, Wait};
use crate::release::{Other, Release, Why};
use crate::secret::{self, Common, Secrecy, Waiting, Word};
use crate::show;
use crate::slow::{self, Slow};
use crate::transport::{NetEvent, PeerId, Transport};
use wusel_game::game::Game;
use wusel_game::rules::Rules;
use wusel_match::cheats::Trick;
use wusel_match::live::Live;
use wusel_match::setup::{Setup, Wish};
use wusel_match::starts::{No, Spots};
use wusel_match::{Match, Order, Rulebook};
use wusel_threads::pool::{self, Later};
use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Ticks between state-hash reports.
pub const HASH_INTERVAL: u32 = 32;
/// After so many ticks a hash is waited for: until then it is worked out in the background.
const HASH_WAIT: u32 = 8;
/// If all threads have so much to do that none begins to pack a state for a guest, it is done
/// without them after this time.
const PACK_WAIT: Duration = Duration::from_secs(5);
/// The host never runs more than this many ticks ahead of the slowest guest.
pub const MAX_LEAD: u32 = 42;
/// A guest tells after so many ticks how far it is.
const TELLS: u32 = 8;
/// More bytes than any compressed game state has: tens of thousands of settlers take some 10 MB.
const MAX_STATE: usize = 1 << 30;
/// A guest holding everybody up this long is detached: the game goes on
/// without waiting for it, and it rejoins the pace once it has caught up.
pub const STALL_DETACH: Duration = Duration::from_secs(20);

/// Among the options of a match (`Msg::Options`): Settlers IV is played with the values it has for
/// one player, as in a campaign that several people play, or in a match that goes on from a replay.
pub const VALUES_ALONE: &str = "values-alone";

/// Among them, too: [`Host::least_delay`], so that the guests keep as much in store. (Not there: 0.)
const LEAST_DELAY: &str = "least-delay";

type Bundle = Vec<(u8, Order)>;

/// A Settlers IV state as savegames store it.
pub fn game_bytes(g: &Game) -> Vec<u8> {
    compress(&bincode::serialize(g).expect("serialize game"))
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
        let (l, body) = wusel_game::save_layout::HISTORY.migrate(&raw, format)?;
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

/// A line of the chat, in the lobby or in a match.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Line {
    /// Whose it is, by name and, if it was not for everybody, by player.
    pub from: String,
    pub by: u8,
    pub text: String,
    /// The players who got it, too; empty: everybody.
    pub to: Vec<u8>,
}

impl Line {
    pub(crate) fn for_all(from: String, text: String) -> Line {
        Line { from, text, ..Line::default() }
    }

    /// Whether a machine with these people is to read it.
    fn is_for(&self, players: &[u8]) -> bool {
        self.to.is_empty() || players.iter().any(|p| *p > 0 && (*p == self.by || self.to.contains(p)))
    }
}

pub(crate) struct Guest {
    /// Player number of each person there (0: watches).
    players: Vec<u8>,
    /// The protocol it speaks; 0: it has not said so yet.
    pub(crate) protocol: u32,
    /// Connection number (the roster's `members`).
    member: u32,
    identity: Option<String>,
    /// Last tick the guest reported as executed.
    progress: u32,
    /// Snapshots sent (desync recoveries / joins), for statistics.
    resyncs: u32,
    /// When `progress` last moved.
    last_advance: Instant,
    /// The match has stood still for it since then, in milliseconds.
    held: f32,
    /// It had more ticks then than it could run.
    behind: bool,
    /// Not waited for (it stalled); re-attached when it has caught up.
    detached: bool,
    /// It has the match.
    pub(crate) there: bool,
    /// … and is still opening it, since then ([`crate::loading`]).
    pub(crate) loading: Option<Instant>,
    /// Nobody waits any longer until it has done so (and it is `detached`).
    skipped: bool,
    /// The state it was sent last gives a hash at this tick first. All that come before that one
    /// are of the state it had until then.
    first_hash: Option<u32>,
}

impl Guest {
    fn new(players: Vec<u8>, member: u32, identity: Option<String>, tick: u32) -> Self {
        Guest {
            players,
            protocol: 0,
            member,
            identity,
            progress: tick,
            resyncs: 0,
            last_advance: Instant::now(),
            held: 0.0,
            behind: false,
            detached: false,
            there: false,
            loading: None,
            skipped: false,
            first_hash: None,
        }
    }

    /// Whether a hash of this tick, which has just come, is of the state that the guest should have.
    fn counts(&mut self, tick: u32) -> bool {
        if self.first_hash == Some(tick) {
            self.first_hash = None;
        }
        self.first_hash.is_none()
    }

    /// The first player (0: everybody there watches).
    pub(crate) fn player(&self) -> u8 {
        first(&self.players)
    }

    fn advanced(&mut self, tick: u32) {
        if tick > self.progress {
            self.progress = tick;
            self.last_advance = Instant::now();
            self.held = 0.0;
            // (whoever plays has loaded)
            self.has_loaded();
        }
    }

    fn has_loaded(&mut self) {
        if self.loading.take().is_some() {
            // (it has not stalled: its time for the first tick begins only now)
            self.last_advance = Instant::now();
        }
        self.skipped = false;
    }

    /// It has read the state that was sent to it.
    fn has_fetched(&mut self) {
        if !std::mem::replace(&mut self.there, true) {
            self.last_advance = Instant::now();
        }
    }

    /// The match cannot go on with this guest because it is still loading: for so long. (The state
    /// may take a while to get there and to be read; until then the match runs ahead
    /// as far as with any other guest.)
    fn loads(&self, now: Now) -> Option<Duration> {
        let fetches = !self.there && (now.stands || now.tick >= self.progress + MAX_LEAD);
        self.loading.or(fetches.then_some(self.last_advance)).map(|t| t.elapsed())
    }

    /// The match cannot go on because this guest has not kept up with it.
    fn stalls(&self, now: Now) -> bool {
        !self.detached && self.loads(now).is_none() && now.tick >= self.progress + MAX_LEAD
    }

    /// It has the match in front of it, or nobody waits for that any more.
    pub(crate) fn can_begin(&self) -> bool {
        self.detached || self.there && self.loading.is_none()
    }

    /// The match goes on without it until it has loaded.
    fn skip(&mut self) {
        (self.detached, self.skipped) = (true, true);
    }
}

/// Where the match is.
#[derive(Clone, Copy)]
struct Now {
    tick: u32,
    /// It waits for everybody before it begins ([`crate::again`]).
    stands: bool,
}

/// The first player among a machine's people, of whom some may watch (0).
fn first(players: &[u8]) -> u8 {
    players.iter().copied().find(|&p| p > 0).unwrap_or(0)
}

/// Every player among a machine's people once.
fn distinct(players: &[u8]) -> Vec<u8> {
    let mut v: Vec<u8> = players.iter().copied().filter(|&p| p > 0).collect();
    v.sort_unstable();
    v.dedup();
    v
}

/// A name of one line, and no longer than a name is, whatever was sent.
pub(crate) fn line(name: &str) -> String {
    name.chars().filter(|c| !c.is_control()).take(64).collect::<String>().trim().to_string()
}

/// The names of a [`Msg::Names`].
fn called(names: &[(u8, String)]) -> BTreeMap<u8, String> {
    names.iter().map(|(p, n)| (*p, line(n))).filter(|(p, n)| *p > 0 && !n.is_empty()).collect()
}

pub struct Host<T: Transport> {
    pub transport: T,
    /// What this program is.
    pub release: Release,
    /// The match, and the computer players, which run here only.
    pub game: Live,
    /// The first player at this machine.
    pub player: u8,
    /// Player number of each person at this machine (split screen; 0:
    /// watches).
    pub players: Vec<u8>,
    pub(crate) guests: BTreeMap<PeerId, Guest>,
    /// Who has come into a secret match, and has not said yet whether their release can do it ([`crate::secret`]).
    pub(crate) knocking: Vec<PeerId>,
    pub(crate) free_slots: Vec<u8>,
    /// Player numbers of every identity that has played, so that whoever
    /// reconnects gets their own settlements back.
    seats: BTreeMap<String, Vec<u8>>,
    /// What everybody who has played is called, by player, also while they are away.
    pub(crate) names: BTreeMap<u8, String>,
    pending: Bundle,
    /// Where in `pending` the orders belong that the computer players are thinking about.
    thinking: usize,
    bundles: BTreeMap<u32, Bundle>,
    /// Next tick a bundle will be created for.
    next_bundle: u32,
    /// So many ticks after the next one an order counts, for everybody ([`reaction`]).
    pub delay: u32,
    wait: Wait,
    least_delay: u32,
    /// How fast the match runs, of its usual speed: a tick is that much shorter.
    pub percent: u32,
    hashes: BTreeMap<u32, Hashes>,
    /// Those of this tick, in the making.
    hashing: Option<(u32, Later<Hashes>)>,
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
    /// … and one that is still loading it ([`loading::PATIENCE`]).
    pub load_wait: Duration,
    /// Who is still loading, and until when they are waited for, as the guests know it. `None`: they
    /// have to be told.
    waits: Option<(Vec<u8>, Instant)>,
    /// What came in while this machine was loading.
    pub(crate) early: Vec<NetEvent>,
    /// Identifies the game across host migrations.
    pub token: u64,
    /// What was said in the match, as far as it is for this machine.
    pub chat: Vec<Line>,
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
    pub last_step: Vec<(u8, Order)>,
    /// Open seats a game played on from a replay waits for (paused) before
    /// it runs; 0 otherwise.
    pub(crate) open_seats: usize,
    /// The match went on from a replay that people watched together, and they can go back to it.
    pub room: Option<Box<Room>>,
    /// … and it has not begun yet.
    pub(crate) starts: Option<Start>,
    /// Archon mode: a player joining a full game shares the seat with the
    /// fewest players (one tribe, each with their own view and selection).
    pub archon: bool,
    /// The options every player must share (`Msg::Options`); `None` until
    /// the client sets them (`set_options`).
    pub options: Option<Vec<(String, i32)>>,
    next_member: u32,
    /// Messages from guests that came in parts.
    joiner: Joiner,
    /// States on their way to guests.
    packing: Vec<Packing>,
    /// Somebody came or went since everybody was told, and when that was.
    news: bool,
    told: Option<Instant>,
    /// What the match loses because of whom, …
    losses: slow::Watch,
    /// … and who is too slow for it, as everybody was told.
    pub slow: Slow,
    /// What nobody may see before the end, and what the people have agreed about it.
    pub secrecy: Secrecy,
}

/// The match as guests get it. To pack a big one takes a good part of a second, and more on a slow
/// machine: that happens on another thread, and the match goes on meanwhile.
struct Packing {
    state: Arc<Match>,
    since: Instant,
    /// The messages.
    made: Later<Vec<Vec<u8>>>,
    /// All who wait for it. (With many who come at the same time, making it once for each would
    /// take longer than sending it.)
    peers: Vec<PeerId>,
}

/// Who has which seats, the old host included.
fn seats_of(r: &Roster) -> BTreeMap<String, Vec<u8>> {
    let mut seats: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    let host = r.host_identity.iter().map(|id| (r.host, id.clone()));
    for (p, id) in host.chain(r.seats.iter().cloned()) {
        seats.entry(id).or_default().push(p);
    }
    seats
}

/// A random game token (not part of the simulation).
pub(crate) fn new_token() -> u64 {
    use std::hash::{BuildHasher, Hasher};
    let mut h = std::collections::hash_map::RandomState::new().build_hasher();
    h.write_u128(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos()),
    );
    h.finish() | 1
}

/// The token of a match that goes on from its savegame. It is another one (whoever has watched meanwhile what was recorded
/// of it may play on), but its first half stays, by which [`is_same_match`] knows it.
fn next_token(before: u64) -> u64 {
    match before >> 32 {
        0 => new_token(),
        half => half << 32 | new_token() & u64::from(u32::MAX),
    }
}

/// Whether two tokens are of the same match, which was hosted again from its savegame meanwhile.
pub fn is_same_match(a: u64, b: u64) -> bool {
    a >> 32 != 0 && a >> 32 == b >> 32
}

impl<T: Transport> Host<T> {
    /// `slots`: player numbers available to joining guests, in order.
    pub fn new(transport: T, game: impl Into<Match>, player: u8, slots: Vec<u8>) -> Self {
        Host::with_players(transport, game, vec![player], slots)
    }

    /// Like [`Host::new`] with several people at this machine: the player
    /// number of each (0: watches).
    pub fn with_players(transport: T, game: impl Into<Match>, players: Vec<u8>, slots: Vec<u8>) -> Self {
        let mut game = game.into();
        // (a match that somebody has played alone may go on here)
        game.play_alone(false);
        let game = Live::from(game);
        let next = game.tick() + 1;
        Host {
            transport,
            release: Release::own(),
            game,
            player: first(&players),
            players,
            guests: BTreeMap::new(),
            knocking: Vec::new(),
            free_slots: slots.into_iter().rev().collect(),
            seats: BTreeMap::new(),
            names: BTreeMap::new(),
            pending: Vec::new(),
            thinking: 0,
            bundles: BTreeMap::new(),
            next_bundle: next,
            delay: reaction::MIN_DELAY,
            wait: Wait::default(),
            least_delay: 0,
            percent: 100,
            hashes: BTreeMap::new(),
            hashing: None,
            snapshot_id: 0,
            resyncs: 0,
            pending_hashes: Vec::new(),
            desyncs: 0,
            texture_set: 2,
            room_code: None,
            stall_detach: STALL_DETACH,
            load_wait: loading::PATIENCE,
            waits: Some((Vec::new(), Instant::now())),
            early: Vec::new(),
            token: new_token(),
            chat: Vec::new(),
            paused: 0,
            name: "host".into(),
            identity: None,
            last_desync: None,
            waiting_for_seats: false,
            last_step: Vec::new(),
            open_seats: 0,
            room: None,
            starts: None,
            archon: false,
            options: None,
            next_member: 1,
            joiner: Joiner::default(),
            packing: Vec::new(),
            news: false,
            told: None,
            losses: slow::Watch::default(),
            slow: Slow::default(),
            secrecy: Secrecy::default(),
        }
    }

    /// Carry on a game whose host went away: `g` becomes the host, with the
    /// seats from the last roster reserved for the other players. Commands
    /// already scheduled by the old host are kept.
    pub fn from_guest(g: GuestSession<T>) -> Option<Self> {
        let names = g.names();
        let roster = g.roster?;
        let game = g.game?.into_match();
        let room = Room::of_guest(g.show, g.lobby, g.machine);
        let next = g
            .bundles
            .keys()
            .next_back()
            .map_or(game.tick(), |&t| t.max(game.tick()))
            + 1;
        let mut free = roster.free.clone();
        free.sort_unstable_by(|a, b| b.cmp(a));
        // our own identity: by member number (players may share a seat)
        let mine = roster
            .members
            .iter()
            .find(|m| m.0 == g.member)
            .map(|m| m.2.clone())
            .filter(|id| !id.is_empty())
            .or_else(|| roster.seats.iter().find(|s| s.0 == g.player).map(|s| s.1.clone()));
        let mut h = Host::with_players(g.transport, game, g.players, Vec::new());
        h.player = g.player;
        h.free_slots = free;
        h.names = names;
        h.seats = seats_of(&roster);
        match &mine {
            Some(id) => {
                h.seats.remove(id);
            }
            None => h.seats.retain(|_, p| !p.contains(&g.player)),
        }
        // the computer plays for the old host, unless somebody shares the seat
        let old = roster.host_identity.as_ref().and_then(|id| h.seats.get(id)).cloned();
        for p in distinct(&old.unwrap_or_else(|| vec![roster.host])) {
            if !h.players.contains(&p) && !roster.members.iter().any(|m| m.1 == p) {
                h.pending.push((0, h.game.computer_takes(p)));
                if roster.host_identity.is_none() {
                    h.free_slots.push(p);
                }
            }
        }
        h.archon = roster.archon;
        // the game goes on with the options it started with
        h.options = g.options;
        h.bundles = g.bundles;
        h.next_bundle = next;
        h.token = roster.token;
        h.texture_set = roster.texture_set;
        h.chat = g.chat;
        h.identity = mine;
        h.room = room.map(Box::new);
        h.secrecy = g.secrecy.inherited();
        Some(h)
    }

    /// Resume a saved network game as its host: every seat of `roster` is
    /// reserved for its player (by identity), we take our own seat (found by
    /// `me`, else the old host's), and the game starts paused until the
    /// players are back.
    pub fn resume(transport: T, game: impl Into<Match>, roster: &Roster, me: Option<&str>) -> Self {
        let mut seats = seats_of(roster);
        let mine = me.and_then(|m| seats.remove(m));
        if mine.is_none() {
            // somebody else takes the old host's place
            seats.retain(|_, p| !p.contains(&roster.host));
        }
        let players = mine.unwrap_or_else(|| vec![roster.host]);
        let mut h = Host::with_players(transport, game, players, Vec::new());
        h.seats = seats;
        h.archon = roster.archon;
        h.token = next_token(roster.token);
        h.identity = me.map(str::to_string);
        h.texture_set = roster.texture_set;
        h.paused = h.player.max(1);
        h.waiting_for_seats = !h.seats.is_empty();
        h
    }

    /// Seats of a resumed game: (players back, players expected).
    pub fn seats_back(&self) -> (usize, usize) {
        if self.room.is_some() {
            return (self.open_seats.saturating_sub(self.free_slots.len()), self.open_seats);
        }
        let playing = |v: &[u8]| v.iter().filter(|&&p| p > 0).count();
        let back = self
            .seats
            .iter()
            .filter(|(id, players)| {
                self.guests.values().any(|g| match &g.identity {
                    Some(i) => i == *id,
                    None => players.contains(&g.player()),
                })
            })
            .map(|(_, players)| playing(players))
            .sum();
        let all: usize = self.seats.values().map(|p| playing(p)).sum();
        (back, all.max(self.open_seats))
    }

    pub fn roster(&self) -> Roster {
        // our first player is `host`; further ones have their seats like
        // everybody else
        let own = self.players.iter().position(|&p| p == self.player).map_or(0, |i| i + 1);
        let further = self.players.get(own..).unwrap_or_default().iter();
        let mut seats: Vec<(u8, String)> =
            self.identity.iter().flat_map(|id| further.clone().map(|&p| (p, id.clone()))).collect();
        seats.extend(self.seats.iter().flat_map(|(id, players)| players.iter().map(|&p| (p, id.clone()))));
        seats.retain(|s| s.0 > 0);
        let connected = distinct(&self.guests.values().flat_map(|g| g.players.clone()).collect::<Vec<_>>());
        let mut members: Vec<(u32, u8, String)> = self
            .guests
            .values()
            .flat_map(|g| g.players.iter().map(|&p| (g.member, p, g.identity.clone().unwrap_or_default())))
            .filter(|m| m.1 > 0)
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

    /// People (at this machine and connected guests') on seat `player`.
    pub fn occupants(&self, player: u8) -> usize {
        let at = |v: &[u8]| v.iter().filter(|&&p| p == player).count();
        at(&self.players) + self.guests.values().map(|g| at(&g.players)).sum::<usize>()
    }

    /// Everybody has to know who is there: with the next [`Host::poll`], in a
    /// crowd once a second.
    fn broadcast_roster(&mut self) {
        self.news = true;
    }

    /// The same at once: a guest begins only when it knows who takes part.
    pub(crate) fn tell_roster_now(&mut self) {
        (self.news, self.told) = (true, None);
        self.tell_roster();
    }

    fn tell_roster(&mut self) {
        let wait = if self.guests.len() > 16 { Duration::from_secs(1) } else { Duration::ZERO };
        if self.news && self.told.is_none_or(|t| t.elapsed() >= wait) {
            (self.news, self.told) = (false, Some(Instant::now()));
            let r = Msg::Roster(self.roster());
            self.broadcast(&r);
            let names = self.known_names();
            self.broadcast(&names);
        }
    }

    /// The options every player must share: told to every guest now and
    /// to every guest who joins later.
    pub fn set_options(&mut self, values: Vec<(String, i32)>) {
        if self.options.as_ref() != Some(&values) {
            self.broadcast(&Msg::Options { values: values.clone() });
            self.options = Some(values);
        }
    }

    /// Orders wait at least so long (milliseconds) until they count for everybody: more than the
    /// connections need now, for those that falter. To be called after [`Host::set_options`].
    pub fn set_least_delay(&mut self, ms: u32) {
        self.least_delay = ms;
        let Some(values) = &self.options else { return };
        if least_delay(values) != ms {
            let others = values.iter().filter(|v| v.0 != LEAST_DELAY).cloned();
            let values = others.chain([(LEAST_DELAY.into(), ms as i32)]).collect();
            self.set_options(values);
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
        let from = self.game.known_as(self.player, &self.name);
        self.chat.push(Line::for_all(from.clone(), text.to_string()));
        self.broadcast(&Msg::Chat {
            from,
            text: text.to_string(),
        });
    }

    /// Chat line from player `by` at this machine for the players `to` only.
    pub fn say_to(&mut self, by: u8, to: &[u8], text: &str) {
        if self.transport.chat_allowed() && self.players.contains(&by) {
            self.hand_on(Line { from: self.game.known_as(by, &self.name), by, text: text.to_string(), to: distinct(to) });
        }
    }

    /// A line that is not for everybody goes to nobody else, not even hidden.
    fn hand_on(&mut self, line: Line) {
        if line.by == 0 || line.to.is_empty() {
            return;
        }
        let to: Vec<(PeerId, bool)> =
            self.guests.iter().filter(|(_, g)| line.is_for(&g.players)).map(|(p, g)| (*p, g.protocol >= TALK)).collect();
        for (peer, knows) in to {
            let Line { from, by, text, to } = line.clone();
            // (an older release does not see that others did not get it)
            self.send(peer, &if knows { Msg::Talk { by, from, to, text } } else { Msg::Chat { from, text } });
        }
        if line.is_for(&self.players) {
            self.chat.push(line);
        }
    }

    /// Pause or resume the game for everybody (`by`: who asked).
    pub fn set_paused(&mut self, on: bool, by: u8) {
        if !on {
            self.waiting_for_seats = false;
        }
        let by = if on { by.max(1) } else { 0 };
        if self.starts.take().is_some() || by != self.paused {
            self.paused = by;
            self.broadcast(&Msg::Pause { on, by });
        }
    }

    /// Whether `identity` holds a seat (for admitting players to a migrated room).
    pub fn has_seat(&self, identity: &str) -> bool {
        self.seats.contains_key(identity)
    }

    pub fn command(&mut self, cmd: impl Into<Order>) {
        self.command_as(self.player, cmd);
    }

    /// A command of one of the players at this machine.
    pub fn command_as(&mut self, player: u8, cmd: impl Into<Order>) {
        self.pending.push((player, cmd.into()));
    }

    /// A command of the game itself (issuer 0), e.g. a computer player's
    /// level from a menu of the host's.
    pub fn system_command(&mut self, cmd: impl Into<Order>) {
        self.pending.push((0, cmd.into()));
    }

    /// The players at other machines.
    pub fn guest_players(&self) -> Vec<(PeerId, u8)> {
        self.guests.iter().flat_map(|(&peer, g)| distinct(&g.players).into_iter().map(move |p| (peer, p))).collect()
    }

    /// Turn a peer away.
    pub fn refuse(&mut self, peer: PeerId, reason: &str) {
        self.send(peer, &Msg::Kicked { reason: reason.into(), other: None });
    }

    pub(crate) fn send(&mut self, peer: PeerId, m: &Msg) {
        for f in frames(m) {
            self.transport.send(peer, true, &f);
        }
    }

    pub(crate) fn broadcast(&mut self, m: &Msg) {
        let frames = frames(m);
        let peers: Vec<PeerId> = self.guests.keys().copied().collect();
        for p in peers {
            for f in &frames {
                self.transport.send(p, true, f);
            }
        }
    }

    /// The guest gets the state of this tick as soon as it is packed, see [`Host::send_packed`].
    fn send_snapshot(&mut self, peer: PeerId) {
        self.packing.iter_mut().for_each(|p| p.peers.retain(|p| *p != peer));
        let state = self.game.shared();
        match self.packing.iter_mut().find(|p| Arc::ptr_eq(&p.state, &state)) {
            Some(same) => same.peers.push(peer),
            None => {
                self.snapshot_id += 1;
                let (id, of) = (self.snapshot_id, state.clone());
                let made = pool::later(move || {
                    let data = compress(&of.to_bytes());
                    let (tick, parts, size) = (of.tick(), data.len().div_ceil(PART) as u32, data.len() as u32);
                    let begin = encode(&Msg::SnapshotBegin { tick, id, parts, size });
                    let part = |(chunk, index): (&[u8], u32)| encode(&Msg::SnapshotPart { id, index, data: chunk.to_vec() });
                    std::iter::once(begin).chain(data.chunks(PART).zip(0..).map(part)).collect()
                });
                self.packing.push(Packing { state, since: Instant::now(), made, peers: vec![peer] });
            }
        }
        if let Some(g) = self.guests.get_mut(&peer) {
            g.resyncs += 1;
            g.progress = self.game.tick();
            g.last_advance = Instant::now();
        }
        self.resyncs += 1;
    }

    /// Sends the states that are packed; with `now` all of them, however long that takes.
    pub(crate) fn send_packed(&mut self, now: bool) {
        let here = now || !self.transport.real_time() || pool::count() == 1;
        let due = |p: &Packing| here || p.made.is_ready() || (!p.made.is_running() && p.since.elapsed() >= PACK_WAIT);
        while let Some(i) = self.packing.iter().position(due) {
            let Packing { state, made, peers, .. } = self.packing.remove(i);
            let tick = state.tick();
            let peers: Vec<PeerId> = peers.into_iter().filter(|p| self.guests.contains_key(p)).collect();
            if peers.is_empty() {
                // (nobody waits any more: if no thread has begun, none has to)
                drop(made.if_begun());
                continue;
            }
            let made = made.get();
            for peer in peers {
                for f in &made {
                    self.transport.send(peer, true, f);
                }
                // bundles already created after the snapshot tick must reach the guest again
                let resend: Vec<(u32, Bundle)> = self.bundles.range(tick + 1..).map(|(t, b)| (*t, b.clone())).collect();
                for (tick, cmds) in resend {
                    self.send(peer, &Msg::Bundle { tick, cmds });
                }
                if let Some(g) = self.guests.get_mut(&peer) {
                    // (whatever it has played since then does not count any more)
                    g.progress = tick;
                    g.first_hash = Some((tick / HASH_INTERVAL + 1) * HASH_INTERVAL);
                    g.last_advance = Instant::now();
                }
            }
        }
    }

    /// The guest will get another state than the one it has.
    fn waits_for_state(&self, peer: PeerId) -> bool {
        self.packing.iter().any(|p| p.peers.contains(&peer))
    }

    /// Register a guest that joined in the lobby, with the player number of
    /// each person there (sends them and the initial state).
    pub fn add_guest(&mut self, peer: PeerId, players: Vec<u8>) {
        if let Some(id) = self.transport.peer_identity(peer) {
            self.seats.insert(id, players.clone());
        }
        self.free_slots.retain(|p| !players.contains(p));
        self.seat_guest(peer, players);
    }

    /// The protocol a guest told in the lobby.
    pub(crate) fn speaks(&mut self, peer: PeerId, protocol: u32) {
        if let Some(g) = self.guests.get_mut(&peer) {
            g.protocol = protocol;
        }
    }

    fn seat_guest(&mut self, peer: PeerId, players: Vec<u8>) {
        let member = self.next_member;
        self.next_member += 1;
        let identity = self.transport.peer_identity(peer);
        if let Some(name) = self.transport.peer_name(peer).filter(|n| !n.trim().is_empty()) {
            // (whoever comes back keeps the name; of several at one machine each may have their own)
            for p in distinct(&players) {
                self.names.entry(p).or_insert_with(|| name.clone());
            }
        }
        self.guests
            .insert(peer, Guest::new(players.clone(), member, identity, self.game.tick()));
        let texture_set = self.texture_set;
        self.send(peer, &Msg::Release(self.release.clone()));
        self.send(
            peer,
            &Msg::Welcome {
                players,
                texture_set,
                member,
            },
        );
        if let Some(values) = self.options.clone() {
            self.send(peer, &Msg::Options { values });
        }
        let names = self.known_names();
        self.send(peer, &names);
        if !self.slow.is_empty() {
            let slow = self.slow.message();
            self.send(peer, &slow);
        }
        self.tell_secret(peer);
        self.send_snapshot(peer);
        self.broadcast_roster();
        if self.waiting_for_seats {
            let (back, all) = self.seats_back();
            if back == all {
                log::info!("all players are back: resuming");
                self.waiting_for_seats = false;
                let me = self.player;
                // (a match that goes on from a replay counts down first)
                match self.room {
                    Some(_) => self.starts = Some(Start::new()),
                    None => self.set_paused(false, me),
                }
            }
        }
        if self.paused != 0 {
            let by = self.paused;
            self.send(peer, &Msg::Pause { on: true, by });
        }
        if self.waits.as_ref().is_some_and(|w| !w.0.is_empty()) {
            self.waits = None;
        }
    }

    /// Somebody has come: they get their seats and the match, or are turned away.
    pub(crate) fn arrives(&mut self, peer: PeerId) {
        self.replace_old(peer);
        match self.seats_for(peer) {
            Some(players) => self.seat_guest(peer, players),
            None if self.secrecy.is_closed() => self.refuse(peer, secret::NO_SEAT),
            None => self.refuse(peer, "game is full"),
        }
    }

    /// Seats for a connecting peer: its old ones if it played before.
    pub(crate) fn seats_for(&mut self, peer: PeerId) -> Option<Vec<u8>> {
        let id = self.transport.peer_identity(peer);
        if let Some(mut mine) = id.as_ref().and_then(|i| self.seats.get(i)).cloned() {
            for p in distinct(&mine) {
                if self.occupants(p) == 0 {
                    // the computer played for them meanwhile
                    self.pending.push((0, Match::people_take(p)));
                } else if !self.archon {
                    mine.iter_mut().filter(|q| **q == p).for_each(|q| *q = 0);
                }
                // else a partner plays the seat on: no computer to switch off
            }
            if first(&mine) > 0 {
                log::info!("players {mine:?} reconnected");
                return Some(mine);
            }
        }
        if self.secrecy.is_closed() {
            // (whoever takes a seat sees everything that its team sees)
            return None;
        }
        let p = match self.free_slots.pop() {
            // a free seat the computer may have played until now
            Some(p) => {
                self.pending.push((0, Match::people_take(p)));
                // (somebody else may have played there before)
                self.names.remove(&p);
                p
            }
            // archon mode: join the seat with the fewest players
            None if self.archon => {
                let mut humans = self.players.clone();
                humans.extend(self.guests.values().flat_map(|g| g.players.iter()));
                let p = distinct(&humans).into_iter().min_by_key(|&p| (self.occupants(p), p))?;
                log::info!("the game is full: sharing seat {p}");
                p
            }
            None => return None,
        };
        if let Some(i) = id {
            self.seats.insert(i, vec![p]);
        }
        Some(vec![p])
    }

    fn now(&self) -> Now {
        Now { tick: self.game.tick(), stands: self.starts.is_some() }
    }

    /// Guests the game is waiting for, with how long they have stalled. (Those who are still loading
    /// it: [`Host::loads`].)
    pub fn waiting_for(&self) -> Vec<(u8, Duration)> {
        if self.can_tick() {
            return Vec::new();
        }
        let now = self.now();
        self.guests
            .values()
            .filter(|g| g.stalls(now))
            .map(|g| (g.player(), g.last_advance.elapsed()))
            .collect()
    }

    /// The match has stood still for so many milliseconds because guests have not kept up with it. `lines`: a line
    /// can be too slow for it ([`slow::lines_count`]).
    fn has_waited(&mut self, ms: f32, lines: bool) {
        if self.paused != 0 || self.loads().is_some() {
            return;
        }
        let now = self.now();
        let knows = |g: &Guest| g.protocol >= slow::PROTOCOL;
        let others = || self.guests.values().filter(|g| !g.detached);
        // (several who have run all that they got, and nobody hears of the next: that is our line, not theirs. They
        // do not tell every tick, so one of them may be a step further)
        let ours = others().count() > 1 && others().all(|g| !g.behind && now.tick + TELLS >= g.progress + MAX_LEAD);
        // (an older release does not say what it is: then nobody knows whose it is)
        let lines = lines && (!ours || others().all(knows));
        let mut lost: f32 = 0.0;
        for g in self.guests.values_mut().filter(|g| g.stalls(now)) {
            let counts = ms.min(slow::STANDS - g.held).max(0.0);
            g.held += ms;
            lost = lost.max(counts);
            if knows(g) && g.behind {
                self.losses.lost(g.member, slow::Why::Computer, counts);
            } else if knows(g) && lines && !ours {
                self.losses.lost(g.member, slow::Why::Line, counts);
            }
        }
        if ours && lines {
            self.losses.lost(0, slow::Why::Line, lost);
        }
    }

    /// So many milliseconds have gone by: everybody is told who is too slow now, if that has changed.
    fn tell_slow(&mut self, ms: f32) {
        if self.guests.is_empty() {
            (self.losses, self.slow) = (slow::Watch::default(), Slow::default());
            return;
        }
        // (a match that stands still for another reason says nothing about anybody)
        if self.paused == 0 && self.loads().is_none() {
            self.losses.pass(ms);
        }
        let mut slow = Slow::default();
        for (machine, why) in self.losses.told() {
            let (player, name) = match self.guests.iter().find(|(_, g)| g.member == machine) {
                Some((peer, g)) => (g.player(), self.name_of(*peer, g.player()).unwrap_or_else(|| format!("player {}", g.player()))),
                None => (self.player, self.names.get(&self.player).unwrap_or(&self.name).clone()),
            };
            let all = match why {
                slow::Why::Computer => &mut slow.computers,
                slow::Why::Line => &mut slow.lines,
            };
            all.push((machine, line(&self.game.known_as(player, &name))));
        }
        if slow != self.slow {
            log::info!("too slow for the match: {slow:?}");
            self.broadcast(&slow.message());
            self.slow = slow;
        }
    }

    /// The match stands still for these guests (the first player of each) because they are still
    /// loading it, and will do so for this time at most.
    pub fn loads(&self) -> Option<(Vec<u8>, Duration)> {
        let now = self.now();
        let waits = self.guests.values().filter(|g| !g.detached);
        let (players, left): (Vec<u8>, Vec<Duration>) =
            waits.filter_map(|g| Some((g.player(), self.load_wait.saturating_sub(g.loads(now)?)))).unzip();
        Some((players, left.into_iter().max()?))
    }

    /// The host does not want to wait any longer for those who are still loading: the match goes on,
    /// and they catch up. Whether there was anybody.
    pub fn go_on_without(&mut self) -> bool {
        let now = self.now();
        let mut any = false;
        for g in self.guests.values_mut().filter(|g| !g.detached && g.loads(now).is_some()) {
            log::info!("player {} is still loading; going on without waiting", g.player());
            g.skip();
            any = true;
        }
        any
    }

    /// This machine begins to load, as all others shall know.
    pub(crate) fn loads_itself(&self) -> Msg {
        Msg::Waits { players: vec![self.player], ms: 0 }
    }

    /// … and is done with it. Nobody else has had the chance to do anything meanwhile.
    pub(crate) fn has_loaded(&mut self) {
        self.waits = None;
        self.guests.values_mut().for_each(|g| g.last_advance = Instant::now());
    }

    fn tell_waits(&mut self) {
        let (players, left) = self.loads().unwrap_or_default();
        let until = Instant::now() + left;
        // (whoever has fetched the match and begins to open it has all the time again)
        let known = |w: &(Vec<u8>, Instant)| w.0 == players && (players.is_empty() || until < w.1 + Duration::from_secs(1));
        if !self.waits.as_ref().is_some_and(known) {
            self.broadcast(&Msg::Waits { players: players.clone(), ms: (left.as_millis() as u32).max(1) });
            self.waits = Some((players, until));
        }
    }

    /// How long the way to the farthest guest and back takes, in milliseconds.
    pub fn round_trip(&self) -> Option<u32> {
        self.guests.keys().filter_map(|p| self.transport.rtt_ms(*p)).max()
    }

    /// What somebody who plays at `peer` is called: what the connection says, else as they were
    /// called when they played before.
    pub fn name_of(&self, peer: PeerId, player: u8) -> Option<String> {
        let now = self.transport.peer_name(peer).filter(|n| !n.trim().is_empty());
        now.or_else(|| self.names.get(&player).cloned())
    }

    /// [`Msg::Names`], with our own.
    fn known_names(&self) -> Msg {
        let mut names = self.names.clone();
        if self.player > 0 {
            names.entry(self.player).or_insert_with(|| self.name.clone());
        }
        Msg::Names(names.into_iter().collect())
    }

    /// Players currently detached for lagging behind.
    pub fn lagging(&self) -> Vec<u8> {
        self.guests
            .values()
            .filter(|g| g.detached)
            .map(Guest::player)
            .collect()
    }

    /// Somebody comes back before their old connection is known to be dead:
    /// that one gives the seat up.
    fn replace_old(&mut self, peer: PeerId) {
        let Some(id) = self.transport.peer_identity(peer) else { return };
        let Some(seats) = self.seats.get(&id) else { return };
        let same = |g: &Guest| {
            g.identity.as_ref() == Some(&id) && g.players.iter().any(|p| *p > 0 && seats.contains(p))
        };
        let old: Vec<PeerId> = self.guests.iter().filter(|(p, g)| **p != peer && same(g)).map(|(&p, _)| p).collect();
        for p in old {
            self.refuse(p, "you joined again from another place");
            self.guest_left(p);
        }
    }

    fn guest_left(&mut self, peer: PeerId) {
        self.joiner.forget(peer);
        let Some(g) = self.guests.remove(&peer) else { return };
        self.losses.forget(g.member);
        for p in distinct(&g.players) {
            if self.occupants(p) > 0 {
                // archon: the seat's other players play on
                log::info!("somebody of seat {p} left; the others play on");
                continue;
            }
            // a seat with an identity stays reserved for a reconnect
            if !self.seats.values().any(|v| v.contains(&p)) {
                self.free_slots.push(p);
            }
            log::info!("player {p} left; the computer plays for them");
            self.pending.push((0, self.game.computer_takes(p)));
        }
        self.secret_without(peer, g.player());
        self.broadcast_roster();
    }

    /// Handle network traffic; call every frame.
    pub fn poll(&mut self) {
        self.send_packed(false);
        self.let_all_in();
        let mut events = std::mem::take(&mut self.early);
        events.extend(self.transport.poll());
        for ev in events {
            match ev {
                NetEvent::PeerJoined(peer) if self.secrecy.is_closed() => self.knocks(peer),
                NetEvent::PeerJoined(peer) => self.arrives(peer),
                NetEvent::PeerLeft(peer) => {
                    self.knocking.retain(|p| *p != peer);
                    self.guest_left(peer);
                }
                NetEvent::Data { peer, data } => {
                    let Some(m) = self.joiner.push(peer, &data) else { continue };
                    if self.knocking.contains(&peer) && !self.comes_in(peer, &m) {
                        continue;
                    }
                    let Some(players) = self.guests.get(&peer).map(|g| g.players.clone()) else {
                        continue;
                    };
                    let player = first(&players);
                    match m {
                        Msg::Hello { protocol, game_version, oldest, rules } => {
                            let guest = Release { version: game_version, protocol, oldest, rules };
                            let games = self.game.games();
                            let old = |of: u32| guest.protocol < of;
                            let too_old = self.room.is_some() && old(show::PROTOCOL) || self.secrecy.is_closed() && old(secret::PROTOCOL);
                            if let Some(why) = self.release.apart(&guest, &games, self.game.scripts().is_some()).or(too_old.then_some(Why::Messages)) {
                                log::info!("a guest with release {} cannot play here: {why:?}", guest.version);
                                let other = Other { release: self.release.clone(), why, games };
                                self.send(peer, &Msg::Kicked { reason: other.to_string(), other: Some(other) });
                                // (their seat stays theirs: they come back with the right release)
                                self.guest_left(peer);
                            } else if let Some(g) = self.guests.get_mut(&peer) {
                                g.protocol = guest.protocol;
                            }
                        }
                        // everybody speaks for their own players only
                        Msg::Commands { cmds } => {
                            self.pending.extend(cmds.into_iter().filter(|c| c.0 > 0 && players.contains(&c.0)))
                        }
                        Msg::Chat { text, .. } if self.transport.chat_allowed() => {
                            let from = self.name_of(peer, player).unwrap_or_else(|| format!("player {player}"));
                            let from = self.game.known_as(player, &from);
                            self.chat.push(Line::for_all(from.clone(), text.clone()));
                            self.broadcast(&Msg::Chat { from, text });
                        }
                        Msg::Talk { by, to, text, .. } if self.transport.chat_allowed() && by > 0 && players.contains(&by) => {
                            let from = self.name_of(peer, by).unwrap_or_else(|| format!("player {by}"));
                            let from = self.game.known_as(by, &from);
                            self.hand_on(Line { from, by, text, to: distinct(&to) });
                        }
                        Msg::Pause { on, .. } => self.set_paused(on, player),
                        Msg::Secret(word) => {
                            if let Some(word) = Word::read(&word) {
                                self.hear_secret(peer, &players, word);
                            }
                        }
                        Msg::Stand(stand) => {
                            // (an older release only says so in the lobby, and the last word of that may
                            // come now. One that was already loading when it came back greets later)
                            if let Some(g) = self.guests.get_mut(&peer).filter(|g| g.protocol == 0 || g.protocol >= loading::PROTOCOL) {
                                match stand {
                                    Stand::Loading => _ = g.loading.get_or_insert_with(Instant::now),
                                    _ => g.has_loaded(),
                                }
                            }
                        }
                        // (nobody can have played ticks that were not sent yet)
                        Msg::Progress { tick, .. } | Msg::Hash { tick, .. } if tick >= self.next_bundle => {}
                        Msg::Progress { tick, behind } => {
                            if let Some(g) = self.guests.get_mut(&peer) {
                                g.has_fetched();
                                if tick >= g.progress {
                                    g.behind = behind;
                                }
                                g.advanced(tick);
                            }
                        }
                        Msg::Hash { tick, hash, parts } => {
                            // (whoever is about to get another state still plays on with the old one)
                            let waits = self.waits_for_state(peer);
                            let Some(g) = self.guests.get_mut(&peer) else { continue };
                            g.advanced(tick);
                            if !waits && g.counts(tick) {
                                self.pending_hashes.push((peer, tick, hash, parts));
                                self.check_hashes();
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
        self.update_detached();
        self.tend_start();
        self.tell_waits();
        self.tell_roster();
    }

    /// Stop waiting for a guest that stalls or loads for too long; wait for it
    /// again once it is close behind.
    fn update_detached(&mut self) {
        let now = self.now();
        for g in self.guests.values_mut() {
            if g.detached {
                if !g.skipped && g.progress + MAX_LEAD / 2 >= now.tick {
                    log::info!("player {} caught up", g.player());
                    g.detached = false;
                }
                continue;
            }
            match g.loads(now) {
                Some(time) if time >= self.load_wait => {
                    log::warn!("player {} is still loading after {} s; continuing without waiting", g.player(), time.as_secs());
                    g.skip();
                }
                Some(_) => {}
                None if now.tick >= g.progress + MAX_LEAD && g.last_advance.elapsed() >= self.stall_detach => {
                    log::warn!("player {} is not responding; continuing without waiting", g.player());
                    g.detached = true;
                }
                None => {}
            }
        }
    }

    /// Compare guest hashes with ours once we have reached their tick.
    fn check_hashes(&mut self) {
        // (up to the last tick whose hashes are known)
        let now = self.hashing.as_ref().map_or(self.game.tick(), |h| h.0 - 1);
        let (due, later): (Vec<_>, Vec<_>) =
            self.pending_hashes.drain(..).partition(|h| h.1 <= now);
        self.pending_hashes = later;
        let mut resync = Vec::new();
        for (peer, tick, hash, parts) in due {
            let Some((mine, my_parts)) = self.hashes.get(&tick) else {
                continue;
            };
            if *mine != hash && !resync.contains(&peer) {
                let player = self.guests.get(&peer).map_or(0, Guest::player);
                let differ: Vec<&str> = my_parts
                    .iter()
                    .zip(&parts)
                    .filter(|(a, b)| a.1 != **b)
                    .map(|(a, _)| a.0)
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

    /// Adapt the scheduling delay to the slowest connection of somebody who plays and is waited for.
    fn update_delay(&mut self) {
        if self.guests.is_empty() && !self.game.is_slow() {
            // (a long tick is begun before its time, and has to know its orders then)
            (self.delay, self.wait) = (0, Wait::default());
            return;
        }
        let ms = (100_000 / (self.game.beat().per_second() * self.percent.max(1))).max(1);
        let plays = self.guests.iter().filter(|(_, g)| !g.detached && g.player() > 0);
        let way = plays.map(|(p, _)| reaction::way(self.transport.rtt_ms(*p).unwrap_or(0), self.transport.rtt_spread_ms(*p)));
        let least = if self.guests.is_empty() { 0 } else { self.least_delay };
        self.delay = self.wait.next(self.delay, way.max().unwrap_or(0), least, ms);
    }

    /// True if the host may run its next tick now.
    pub fn can_tick(&self) -> bool {
        let now = self.game.tick();
        // (whoever is known to load is waited for at once: nobody shall miss the beginning)
        let holds = |g: &Guest| !g.detached && (g.loading.is_some() || now >= g.progress + MAX_LEAD);
        self.paused == 0 && !self.guests.values().any(holds)
    }

    /// Somebody has asked for cheats: where nobody sits nobody can say no, so that place says yes. That is an order
    /// like any other: every machine and every recording counts it, also those of older releases. Whoever
    /// sits down there later is asked anew.
    fn answer_for_nobody(&mut self, now: u32) {
        let Some(asked) = self.game.asked_for_cheats() else { return };
        for (p, yes) in asked.people {
            let answer = (p, Order::Cheat(Trick::Agree(true)));
            let sent = self.pending.contains(&answer) || self.bundles.range(now + 1..).any(|b| b.1.contains(&answer));
            if !yes && !sent && self.occupants(p) == 0 {
                self.pending.push(answer);
            }
        }
    }

    /// Runs the ticks that are due, after [`Host::poll`], as [`GuestSession::run`] does. What `allows` holds up is due
    /// to this computer; all that is lost is counted ([`slow`]).
    pub fn run(&mut self, acc: &mut f32, passed: f32, speed: f32, allows: impl Fn(&Live, u32) -> bool, mut on_tick: impl FnMut(&Match, &[(u8, Order)])) {
        let tick_ms = self.game.beat().length();
        let mut ran = 0;
        while *acc >= tick_ms {
            if !self.can_tick() {
                self.has_waited((*acc - tick_ms + 1.0) / speed, slow::lines_count(MAX_LEAD as f32 * tick_ms / speed));
                *acc = tick_ms - 1.0;
                break;
            }
            if !allows(&self.game, ran) {
                self.losses.lost(0, slow::Why::Computer, (*acc - tick_ms) / speed);
                *acc = tick_ms;
                break;
            }
            ran += 1;
            *acc -= tick_ms;
            self.tick();
            on_tick(&self.game, &self.last_step);
        }
        self.tell_slow(passed / speed);
    }

    /// Run one tick (call as often as [`Match::beat`] says when `can_tick`).
    pub fn tick(&mut self) {
        // what the computer players have thought of since the last tick; it goes to everybody
        let thought = self.game.orders();
        self.pending.splice(self.thinking..self.thinking, thought);
        self.thinking = 0;
        self.update_delay();
        let target = self.game.tick() + 1 + self.delay;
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
        let t = self.game.tick() + 1;
        let cmds = self.bundles.get(&t).cloned().unwrap_or_default();
        self.game.step(&cmds);
        self.last_step = cmds;
        if t % TELLS == 0 {
            self.look_at_secret();
        }
        self.thinking = self.pending.len();
        self.game.think();
        self.answer_for_nobody(t);
        if let Some((of, made)) = self.hashing.take_if(|(of, made)| made.is_ready() || t >= *of + HASH_WAIT) {
            self.hashes.insert(of, made.get());
            // keep a few seconds of history
            let old = of.saturating_sub(HASH_INTERVAL * 32);
            self.hashes.retain(|&k, _| k >= old);
            self.check_hashes();
        }
        if t % HASH_INTERVAL == 0 {
            self.hashing = Some((t, hashes(&self.game)));
        }
        if self.game.is_slow()
            && let Some(next) = self.bundles.get(&(t + 1))
        {
            self.game.begin(next);
        }
        // (and all that belongs to a state still being packed)
        let packed = self.packing.iter().map(|p| p.state.tick() + 1).min().unwrap_or(t);
        let keep_from = t.saturating_sub(MAX_LEAD * 4).min(packed);
        self.bundles.retain(|&k, _| k >= keep_from);
    }
}

pub struct GuestSession<T: Transport> {
    pub transport: T,
    rules: Rulebook,
    pub host: PeerId,
    pub game: Option<Live>,
    /// When this machine was last so far behind that the host may have had to wait for it.
    pub lagged: Option<Instant>,
    /// So many ticks are kept on purpose ([`reaction::keep`]), …
    stay: u32,
    /// … and the last picture took so long that there is no time for ticks.
    late: bool,
    /// Who is too slow for the match, as the host says.
    pub slow: Slow,
    /// The hashes of this tick, in the making; the host has to get them.
    hashing: Option<(u32, Later<Hashes>)>,
    /// The first player at this machine.
    pub player: u8,
    /// Player number of each person at this machine (0: watches).
    pub players: Vec<u8>,
    /// Our connection number in the host's roster (0: it has not begun a match with us yet).
    pub member: u32,
    /// Rules loaded with the single-player settler values (a co-op
    /// campaign lobby, see `set_rules`).
    pub single_player_rules: bool,
    bundles: BTreeMap<u32, Bundle>,
    /// How long they lie here before they are due; whoever lets the ticks run tells it the time.
    pub store: Store,
    /// The state is here, but it needs other rules ([`GuestSession::needs_values_alone`]).
    waiting: Option<(u32, Vec<u8>)>,
    /// Number, tick, parts that are missing, parts.
    snapshot: Option<(u32, u32, u32, Vec<Option<Vec<u8>>>)>,
    pub kicked: Option<String>,
    /// … because another release is needed.
    pub other: Option<Other>,
    /// What this program is, and what the host is as far as it told us.
    pub release: Release,
    pub host_release: Option<Release>,
    pub resyncs: u32,
    pub texture_set: u8,
    /// The match as arranged before it started, and our machine's number
    /// in it.
    pub lobby: Option<Setup>,
    pub machine: u32,
    /// People choose where they begin: the land without anybody on it, and
    /// where there is room. (`lobby.starts.now` tells that it is going on, a
    /// little before the land is here, and counts down.)
    pub land: Option<Match>,
    pub spots: Option<Spots>,
    /// People at this machine who could not begin where they wanted, and why
    /// not.
    pub refused: Vec<(u8, No)>,
    /// How every machine of the room is doing, by its number, …
    pub stands: Vec<(u32, Stand)>,
    /// … and that the host is looking for something else to play.
    pub host_chooses: bool,
    /// What the host heard from us last, and when.
    told: Option<(Stand, Instant)>,
    /// The match waits for these players, who are still loading it, until then.
    waits: Option<(Vec<u8>, Option<Instant>)>,
    /// The host itself was loading then.
    host_loads: Option<Instant>,
    /// What came in while this machine was loading, …
    pub(crate) early: Vec<NetEvent>,
    /// … and that it is done, which the host does not know yet.
    pub(crate) has_loaded: bool,
    countdown: Option<Countdown>,
    pub chat: Vec<Line>,
    /// The link to the host is down; the next peer to join is taken as the
    /// host again (after the client rejoined the room), and the link counts
    /// as restored when that peer sends something.
    pub host_lost: bool,
    /// Seats as last told by the host (for a host migration).
    pub roster: Option<Roster>,
    /// What the host says the people are called, see [`GuestSession::names`].
    pub(crate) names: BTreeMap<u8, String>,
    /// Paused by this player (0 = running).
    pub paused: u8,
    /// The commands of the tick that ran last (replays record them).
    pub last_step: Vec<(u8, Order)>,
    /// The host's values of the options every player must share
    /// (`Msg::Options`; `None` until they arrive).
    pub options: Option<Vec<(String, i32)>>,
    /// Messages from the host that came in parts.
    joiner: Joiner,
    /// The replay that everybody in the room watches (`Setup::show`), or from which this match
    /// went on.
    pub show: Option<Box<show::Guest>>,
    /// The match begins then.
    pub(crate) begins: Option<Instant>,
    /// The host has gone back to the replay: see [`GuestSession::back_to_replay`].
    pub over: bool,
    /// What nobody may see before the end, and what the people have agreed about it.
    pub secrecy: Secrecy,
    /// The room is for a closed savegame, which waits for the keys of its teams.
    pub closed: Option<Box<Waiting>>,
}

impl<T: Transport> GuestSession<T> {
    pub fn new(transport: T, host: PeerId, game_version: &str, rules: impl Into<Rulebook>) -> Self {
        GuestSession::with_release(transport, host, Release { version: game_version.into(), ..Release::own() }, rules)
    }

    /// What the people of the match are called, by player: as the host says, else as it was in the
    /// room before the match.
    pub fn names(&self) -> BTreeMap<u8, String> {
        let mut names = self.names.clone();
        for p in self.lobby.iter().flat_map(|s| &s.people) {
            if let Some(at) = p.place {
                names.entry(at).or_insert_with(|| p.name.clone());
            }
        }
        names
    }

    /// How long the way to the host and back takes, in milliseconds.
    pub fn round_trip(&self) -> Option<u32> {
        self.transport.rtt_ms(self.host)
    }

    /// How long (milliseconds) ticks are to lie in the [`Store`] with this line, and as the host wants it,
    /// if a `tick` takes so long.
    fn keeps(&self, tick: f32) -> f32 {
        let least = self.options.as_deref().map_or(0, least_delay);
        // (a long tick is worked out between coming and being due)
        let work = self.game.as_ref().filter(|g| g.is_slow()).map_or(0, |g| g.lead().as_millis() as u32);
        reaction::keep(self.round_trip().unwrap_or(0), self.transport.rtt_spread_ms(self.host), work, least, tick)
    }

    /// Like [`GuestSession::new`] as if this program were another release.
    pub fn with_release(transport: T, host: PeerId, release: Release, rules: impl Into<Rulebook>) -> Self {
        let mut g = GuestSession {
            transport,
            rules: rules.into(),
            host,
            game: None,
            lagged: None,
            stay: 0,
            late: false,
            slow: Slow::default(),
            hashing: None,
            player: 0,
            players: Vec::new(),
            member: 0,
            single_player_rules: false,
            bundles: BTreeMap::new(),
            store: Store::default(),
            waiting: None,
            snapshot: None,
            kicked: None,
            other: None,
            release,
            host_release: None,
            resyncs: 0,
            texture_set: 2,
            lobby: None,
            machine: 0,
            land: None,
            spots: None,
            refused: Vec::new(),
            stands: Vec::new(),
            host_chooses: false,
            told: None,
            waits: None,
            host_loads: None,
            early: Vec::new(),
            has_loaded: false,
            countdown: None,
            chat: Vec::new(),
            host_lost: false,
            roster: None,
            names: BTreeMap::new(),
            paused: 0,
            last_step: Vec::new(),
            options: None,
            joiner: Joiner::default(),
            show: None,
            begins: None,
            over: false,
            secrecy: Secrecy::default(),
            closed: None,
        };
        g.hello();
        g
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
            // a member with several players is in the list several times
            let mut members: Vec<u32> = r.members.iter().map(|m| m.0).collect();
            members.dedup();
            // (whoever was made the host is the first)
            let host = self.secrecy.common.host;
            members.sort_by_key(|m| host == 0 || !r.members.iter().any(|(member, p, _)| member == m && *p == host));
            return members.iter().position(|&m| m == self.member).unwrap_or(usize::MAX);
        }
        r.connected
            .iter()
            .position(|&p| p == self.player)
            .unwrap_or(usize::MAX)
    }

    /// The rules the game state is read with (before the game starts: a
    /// co-op campaign plays with the single-player ones).
    pub fn set_rules(&mut self, rules: impl Into<Rulebook>) {
        self.rules = rules.into();
        self.single_player_rules = self.rules.s4.as_ref().is_some_and(|r| !r.multiplayer);
        if let Some((tick, state)) = self.waiting.take() {
            self.read_state(tick, &state);
        }
    }

    /// Whether the match needs [`GuestSession::set_rules`] with the values of Settlers IV for one
    /// player.
    pub fn needs_values_alone(&self) -> bool {
        match &self.options {
            Some(options) => options.iter().any(|(key, on)| key == VALUES_ALONE && *on != 0),
            // (until the host has said it, which comes before the match: most likely)
            None => self.is_campaign(),
        }
    }

    fn is_campaign(&self) -> bool {
        self.lobby.as_ref().is_some_and(|l| l.campaign)
    }

    fn read_state(&mut self, tick: u32, packed: &[u8]) {
        let rules = &self.rules;
        let read = || decompress(packed).ok_or("damaged data".to_string()).and_then(|b| Match::from_bytes(&b, rules));
        // (on a slow machine that takes longer than others wait for a word)
        let state = if self.transport.real_time() { loading::meanwhile(&mut self.transport, &mut self.early, read) } else { read() };
        match state {
            Ok(g) => {
                debug_assert_eq!(g.tick(), tick);
                self.bundles.retain(|&k, _| k > tick);
                self.store.clear();
                self.game = Some(Live::from(g));
                // (nobody asks any more what was wrong)
                self.hashing = None;
                self.resyncs += 1;
                // (a match that waits for everybody waits for this)
                self.send(&Msg::Progress { tick, behind: false });
            }
            Err(e) => {
                log::warn!("the host's game state: {e}");
                self.not_understood();
            }
        }
    }

    pub(crate) fn send(&mut self, m: &Msg) {
        for f in frames(m) {
            self.transport.send(self.host, true, &f);
        }
    }

    /// Greet the host and tell it which games' files are here.
    fn hello(&mut self) {
        let Release { version, protocol, oldest, rules } = self.release.clone();
        self.send(&Msg::Hello { protocol, game_version: version, oldest, rules });
        self.wish(Wish::Files { games: wusel_match::files::installed() });
        self.wish(Wish::Memory { mb: wusel_match::repeat::memory_here() });
        // (a new host of a room has to hear of everybody here)
        let own = self.machine;
        let more = self.lobby.iter().flat_map(|s| &s.people).filter(|p| p.machine == own && p.local > 0);
        for p in more.cloned().collect::<Vec<_>>() {
            self.wish(Wish::Join { local: p.local, name: p.name, device: p.device });
        }
        if let Some(show) = &mut self.show {
            show.reconnected();
        }
    }

    /// Our place in the line of those who go on as the host of the room, if the host goes away
    /// while a replay is watched.
    pub fn show_turn(&self) -> usize {
        let guests = self.lobby.iter().flat_map(|s| &s.machines).map(|m| m.number).filter(|n| *n != HOST);
        guests.filter(|n| *n < self.machine).count()
    }

    /// So many milliseconds later, and the replay on this screen is at tick `mine` (`None`: it is
    /// being fetched or calculated). Every frame, while one is watched.
    pub fn run_show(&mut self, ms: f32, mine: Option<u32>) {
        let Some(show) = &mut self.show else { return };
        // (without the host nobody knows how it goes on)
        show.run(if self.host_lost { 0.0 } else { ms }, mine);
        let words = show.take();
        if !self.host_lost {
            words.into_iter().for_each(|w| self.send(&Msg::Show(w)));
        }
    }

    /// The match waits for these players, who are still loading it, for this time at most (`None`:
    /// nobody can say).
    pub fn waits_for(&self) -> Option<(&[u8], Option<Duration>)> {
        let (players, until) = self.waits.as_ref()?;
        Some((players, until.map(|at| at.saturating_duration_since(Instant::now()))))
    }

    /// The host is still opening the match, and says so again and again. Whoever wants to join has
    /// to wait for that, too.
    pub fn host_loads(&self) -> bool {
        self.host_loads.is_some_and(|t| t.elapsed() < 3 * BEAT)
    }

    /// The match of this room has begun at the host's, and this machine does not have all of it yet:
    /// how much of it is here, from 0 to 1. (Who takes part is a piece of it. Hosts up to version 3
    /// tell that only when they have loaded the match themselves.)
    pub fn match_comes(&self) -> Option<f32> {
        // (a number in the match comes with it; the players of this machine are known in the lobby already)
        let begun = self.member != 0 || self.host_loads();
        let all = self.game.is_some() && self.roster.is_some();
        if !begun || self.lobby.is_none() || self.show.is_some() || all || self.host_lost {
            return None;
        }
        if self.game.is_some() {
            return Some(1.0);
        }
        Some(self.snapshot.as_ref().map_or(0.0, |(_, _, missing, parts)| 1.0 - *missing as f32 / parts.len().max(1) as f32))
    }

    /// Before the match, every frame: how the people at this machine are
    /// doing. The host hears it when it changes, and now and then.
    pub fn stand(&mut self, own: Stand) {
        let now = Instant::now();
        if self.game.is_none() && self.told.is_none_or(|(s, at)| s != own || now.duration_since(at) >= BEAT) {
            self.told = Some((own, now));
            self.send(&Msg::Stand(own));
        }
    }

    /// Before the match: what a person at this machine wants.
    pub fn wish(&mut self, wish: Wish) {
        self.send(&Msg::Wish(wish));
    }

    pub fn command(&mut self, cmd: impl Into<Order>) {
        self.command_as(self.player, cmd);
    }

    /// A command of one of the players at this machine.
    pub fn command_as(&mut self, player: u8, cmd: impl Into<Order>) {
        self.commands_as(player, vec![cmd.into()]);
    }

    /// Several that belong together: they come in one message, so the host puts them into the same
    /// tick.
    pub fn commands_as(&mut self, player: u8, cmds: Vec<Order>) {
        self.send(&Msg::Commands { cmds: cmds.into_iter().map(|c| (player, c)).collect() });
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

    /// Chat line from player `by` at this machine for the players `to` only. `false`: the host's
    /// release would not know what to do with it, nothing was sent.
    pub fn say_to(&mut self, by: u8, to: &[u8], text: &str) -> bool {
        let knows = self.host_release.as_ref().is_some_and(|h| h.protocol >= TALK);
        if knows && self.transport.chat_allowed() {
            self.send(&Msg::Talk { by, from: String::new(), to: distinct(to), text: text.to_string() });
        }
        knows
    }

    pub fn poll(&mut self) {
        let mut events = std::mem::take(&mut self.early);
        events.extend(self.transport.poll());
        for ev in events {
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
                    // (what it said last does not hold any more)
                    (self.waits, self.host_loads) = (None, None);
                    self.slow = Slow::default();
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
                    players,
                    texture_set,
                    member,
                } => {
                    self.player = first(&players);
                    self.players = players;
                    self.member = member;
                    self.texture_set = texture_set;
                    // a (new) host: only its own bundles count from here on
                    self.bundles.clear();
                    self.store.clear();
                    self.slow = Slow::default();
                    self.closed = None;
                }
                Msg::Bundle { tick, cmds } => {
                    self.bundles.insert(tick, cmds);
                    self.store.has_come(tick);
                }
                Msg::SnapshotBegin { parts, .. } if parts as usize > MAX_STATE / PART => {
                    log::warn!("the host announces a game state of {parts} parts");
                    self.not_understood();
                }
                Msg::SnapshotBegin {
                    tick, id, parts, ..
                } => {
                    self.snapshot = Some((id, tick, parts, vec![None; parts as usize]));
                }
                Msg::SnapshotPart { id, index, data } => {
                    if let Some((sid, tick, missing, parts)) = &mut self.snapshot {
                        if *sid == id && (index as usize) < parts.len() {
                            if parts[index as usize].replace(data).is_none() {
                                *missing -= 1;
                            }
                            if *missing == 0 {
                                let bytes: Vec<u8> =
                                    parts.iter().flatten().flatten().copied().collect();
                                let tick = *tick;
                                self.snapshot = None;
                                // (without its files there is nothing to choose)
                                let (alone, has) = (self.needs_values_alone(), self.single_player_rules);
                                if alone != has && (alone || self.is_campaign()) && self.rules.s4.is_some() {
                                    self.waiting = Some((tick, bytes));
                                } else {
                                    self.read_state(tick, &bytes);
                                }
                            }
                        }
                    }
                }
                Msg::Kicked { reason, other } => (self.kicked, self.other) = (Some(reason), other),
                Msg::Release(r) => {
                    self.host_release = Some(r);
                    self.ask_for_keys();
                }
                Msg::Lobby { machine, setup } => {
                    let Some(setup) = unpack(&setup) else {
                        log::warn!("the setup from the host cannot be read");
                        self.not_understood();
                        continue;
                    };
                    self.machine = machine;
                    self.players = setup.players_of(machine);
                    self.player = first(&self.players);
                    self.countdown = setup.starts.now.map(|left| Countdown::new(Some(left).filter(|_| setup.starts.time > 0)));
                    if setup.starts.now.is_none() {
                        (self.land, self.spots) = (None, None);
                        self.refused.clear();
                    }
                    match &setup.show {
                        None => self.show = None,
                        Some(s) if self.show.as_ref().is_some_and(|g| g.is_of(s)) => {}
                        Some(s) => self.show = Some(Box::new(show::Guest::new(s))),
                    }
                    self.over = self.game.is_some() && setup.show.is_some();
                    if self.game.is_none() {
                        // (another match is to begin)
                        (self.secrecy.secret, self.secrecy.common) = (None, Common::default());
                    }
                    self.lobby = Some(setup);
                }
                Msg::Land(data) => match crate::lobby::land(&data, &self.rules) {
                    Ok((land, spots, set)) => (self.land, self.spots, self.texture_set) = (Some(land), Some(spots), set),
                    Err(e) => log::warn!("the land from the host: {e}"),
                },
                Msg::NoStart { local, why } => self.refused.push((local, why)),
                Msg::Stands { chooses, stands } => (self.host_chooses, self.stands) = (chooses, stands),
                Msg::Roster(r) => self.roster = Some(r),
                // (all of them each time)
                Msg::Names(names) => self.names = called(&names),
                Msg::Slow { computers, lines } => self.slow = Slow::heard(computers, lines),
                Msg::Pause { by, .. } => (self.paused, self.begins) = (by, None),
                Msg::Begins { ms } => self.begins = Some(Instant::now() + Duration::from_millis(ms.into())),
                Msg::Waits { players, ms } => {
                    let now = Instant::now();
                    let itself = !players.is_empty() && ms == 0;
                    self.host_loads = itself.then_some(now);
                    let until = (!itself).then(|| now + Duration::from_millis(ms.into()));
                    self.waits = (!players.is_empty()).then_some((players, until));
                }
                Msg::Options { values } => self.options = Some(values),
                Msg::Show(word) => {
                    if let Some(show) = &mut self.show {
                        show.hear(word);
                    }
                }
                Msg::Secret(word) => {
                    if let Some(word) = Word::read(&word) {
                        self.hear_secret(word);
                    }
                }
                Msg::Chat { from, text } if self.transport.chat_allowed() => {
                    self.chat.push(Line::for_all(from, text))
                }
                Msg::Talk { by, from, to, text } if self.transport.chat_allowed() => {
                    self.chat.push(Line { from, by, text, to })
                }
                _ => {}
            }
        }
        if std::mem::take(&mut self.has_loaded) {
            // (now that it is known who the host is)
            self.send(&Msg::Stand(Stand::There));
        }
        if let (Some(c), Some(setup)) = (&self.countdown, &mut self.lobby) {
            setup.starts.now = Some(c.left());
        }
        if let Some(now) = self.game.as_ref().map(|g| g.tick()) {
            self.tell_hashes(now);
            self.look_ahead();
        }
    }

    /// The host has sent something this release cannot read. If it is another one, that is why, and
    /// waiting would not help.
    fn not_understood(&mut self) {
        let Some(host) = self.host_release.clone().filter(|h| h.version != self.release.version) else { return };
        let games = self.lobby.as_ref().map(Setup::games).unwrap_or_default();
        let other = Other { release: host, why: Why::Messages, games };
        (self.kicked, self.other) = (Some(other.to_string()), Some(other));
    }

    /// The match is over.
    pub(crate) fn nobody_loads(&mut self) {
        (self.waits, self.host_loads) = (None, None);
        self.slow = Slow::default();
    }

    pub(crate) fn forget_ticks(&mut self) {
        self.bundles.clear();
        self.store.clear();
        (self.snapshot, self.waiting, self.hashing) = (None, None, None);
    }

    /// Ticks that could run right now (bundles available).
    pub fn ready_ticks(&self) -> u32 {
        let Some(g) = &self.game else { return 0 };
        let mut n = 0;
        while self.bundles.contains_key(&(g.tick() + 1 + n)) {
            n += 1;
        }
        n
    }

    /// Runs the ticks that are due and here, after [`GuestSession::poll`]. So much (milliseconds of the
    /// match, which goes `speed` times as fast as usual) has gone by since the last one: `acc`, of which
    /// `passed` is new. `allows` may hold up the next one, after so many of them.
    pub fn run(&mut self, acc: &mut f32, passed: f32, speed: f32, allows: impl Fn(&Live, u32) -> bool, mut on_tick: impl FnMut(&Match, &[(u8, Order)])) {
        let Some(tick_ms) = self.game.as_ref().map(|g| g.beat().length()) else { return };
        let (ready, keep) = (self.ready_ticks(), self.keeps(tick_ms / speed));
        *acc += self.store.haste(passed / speed, keep) * speed;
        if self.store.is_dry() && ready > 0 {
            // (what was late is shown at once, and the next one a whole tick after it)
            *acc = tick_ms;
        }
        let due = (*acc / tick_ms) as u32;
        // catch up quickly when far behind
        let stay = (keep * speed / tick_ms).ceil() as u32;
        (self.stay, self.late) = (stay, slow::is_late(passed, speed, tick_ms));
        let most = if reaction::is_far(ready, stay) { due.max(ready - stay - 4) } else { due };
        let mut ran = 0;
        while ran < most && self.game.as_ref().is_some_and(|g| allows(g, ran)) && self.try_tick() {
            ran += 1;
            if let Some(g) = &self.game {
                on_tick(g, &self.last_step);
            }
        }
        *acc -= ran.min(due) as f32 * tick_ms;
        if ran < most {
            *acc = acc.min(tick_ms);
            if self.ready_ticks() == 0 {
                self.store.runs_dry();
                *acc = tick_ms - 1.0;
            }
        }
        if reaction::is_behind(self.ready_ticks(), stay) {
            self.lagged = Some(Instant::now());
        }
    }

    /// Run the next tick if its bundle is here. Returns whether it ran.
    pub fn try_tick(&mut self) -> bool {
        let Some(g) = &mut self.game else {
            return false;
        };
        let t = g.tick() + 1;
        let Some(cmds) = self.bundles.remove(&t) else {
            return false;
        };
        g.step(&cmds);
        self.store.runs(t);
        self.last_step = cmds;
        self.tell_hashes(t);
        if t % HASH_INTERVAL == 0 {
            self.hashing = self.game.as_ref().map(|g| (t, hashes(g)));
        }
        if t % TELLS == 0 {
            // (of a line that is too slow all come at once, and are gone soon)
            let behind = self.late || reaction::is_far(self.ready_ticks(), self.stay);
            self.transport
                .send(self.host, false, &encode(&Msg::Progress { tick: t, behind }));
            self.look_at_secret();
        }
        self.look_ahead();
        true
    }

    /// The host gets the hashes that are ready, at tick `now` at the latest `HASH_WAIT` after theirs.
    fn tell_hashes(&mut self, now: u32) {
        let ready = self.hashing.take_if(|(of, made)| made.is_ready() || now >= *of + HASH_WAIT);
        if let Some((tick, made)) = ready {
            let (hash, parts) = made.get();
            let parts = parts.into_iter().map(|p| p.1).collect();
            self.transport.send(self.host, true, &encode(&Msg::Hash { tick, hash, parts }));
        }
    }

    /// A long tick is begun as soon as its orders are here.
    fn look_ahead(&mut self) {
        if let Some(g) = &mut self.game
            && g.is_slow()
            && let Some(next) = self.bundles.get(&(g.tick() + 1))
        {
            g.begin(next);
        }
    }
}

/// [`LEAST_DELAY`] among these options.
fn least_delay(values: &[(String, i32)]) -> u32 {
    values.iter().find(|v| v.0 == LEAST_DELAY).map_or(0, |v| v.1.max(0) as u32)
}

/// The hash of the whole state, and those of its parts with their names.
type Hashes = (u64, Vec<(&'static str, u64)>);

/// They go through the whole state, which takes longer than many a tick.
fn hashes(game: &Live) -> Later<Hashes> {
    let state = game.shared();
    pool::later(move || (state.state_hash(), state.part_hashes()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_one_line_each() {
        let all = [(0, "nobody".to_string()), (1, " first\nplayer ".into()), (2, "\u{7}".into()), (3, "x".repeat(1000))];
        let names = called(&all);
        assert_eq!(names.keys().copied().collect::<Vec<u8>>(), [1, 3]);
        assert_eq!((names[&1].as_str(), names[&3].len()), ("firstplayer", 64));
    }
}
