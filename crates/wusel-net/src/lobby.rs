//! Before the match: the host arranges a [`Setup`] with everybody who comes
//! in, then starts, and all machines begin at tick 0.
//!
//! In between people may choose where they begin (`wusel_match::starts`):
//!
//! 1. The host sets [`HostLobby::spots`] and calls [`HostLobby::choose`]. Computer players have
//!    their places at once, and all machines get the land (`GuestSession::land` and `spots`).
//! 2. Everybody sends `Wish::Start`, as often as they like, and `Wish::Ready`, the host's own
//!    people too. `Setup::starts.now` counts down on every machine.
//! 3. When [`HostLobby::chosen`] says so, the host calls [`HostLobby::settle`], makes the match
//!    with `Setup::begin` and starts it as usual.

use wusel_game::beat::Beat;
use crate::keys::Secret;
use crate::lockstep::{GuestSession, Host, Line};
use crate::msg::{Joiner, Msg, Stand, compress, decompress, frames, pack};
use crate::release::{Other, Release, Why};
use crate::secret::{self, Closed, Exchange};
use crate::show::{self, Film, Shelf, To};
use crate::transport::{NetEvent, PeerId, Transport};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::{Duration, Instant};
use wusel_match::cheats::{is_marked, marked};
use wusel_match::setup::{Device, Setup, Show, Wish};
use wusel_match::starts::{No, Spots};
use wusel_match::{GameId, Match, Rulebook};

/// Number of the host's own machine in the setup.
pub const HOST: u32 = 0;

/// What guests need to choose where they begin.
#[derive(Serialize, Deserialize)]
struct Land {
    spots: Spots,
    /// `Match::to_bytes` of `Setup::empty_land`.
    land: Vec<u8>,
    /// How Settlers IV draws its ground there.
    texture_set: u8,
}

/// Reads [`Msg::Land`]: the land, its places and its `texture_set`.
pub(crate) fn land(data: &[u8], rules: &Rulebook) -> Result<(Match, Spots, u8), String> {
    let whole = decompress(data).ok_or("damaged data")?;
    let Land { spots, land, texture_set } = bincode::deserialize(&whole).map_err(|e| e.to_string())?;
    Ok((Match::from_bytes(&land, rules)?, spots, texture_set))
}

/// Counts the seconds down that are left to choose.
#[derive(Clone, Copy)]
pub(crate) struct Countdown {
    /// `None`: until all are ready.
    until: Option<Instant>,
}

impl Countdown {
    pub fn new(seconds: Option<u16>) -> Countdown {
        Countdown { until: seconds.map(|s| Instant::now() + Duration::from_secs(s.into())) }
    }

    /// Whole seconds, the one that has begun included.
    pub fn left(&self) -> u16 {
        let left = self.until.map_or(Duration::ZERO, |u| u.saturating_duration_since(Instant::now()));
        left.as_millis().div_ceil(1000).min(u16::MAX.into()) as u16
    }

    fn over(&self) -> bool {
        self.until.is_some_and(|u| u <= Instant::now())
    }
}

/// People are choosing where they begin.
struct Choosing {
    /// The message for whoever comes later.
    land: Msg,
    countdown: Countdown,
    seed: u64,
}

/// A guest tells this often how it is doing …
pub(crate) const BEAT: Duration = Duration::from_secs(2);
/// … and after this time without a word its connection is broken.
const SILENCE: Duration = Duration::from_secs(7);

/// How the machines of a room are doing.
#[derive(Default)]
struct Watch {
    /// What each guest said last, and when.
    heard: BTreeMap<u32, (Stand, Option<Instant>)>,
    host: Stand,
    chooses: bool,
    /// What the guests know.
    told: Option<(bool, Vec<(u32, Stand)>)>,
}

impl Watch {
    fn hear(&mut self, machine: u32, stand: Stand, now: Instant) {
        self.heard.insert(machine, (stand, Some(now)));
    }

    fn stands(&self, now: Instant) -> Vec<(u32, Stand)> {
        let of = |(stand, at): (Stand, Option<Instant>)| if at.is_some_and(|t| now.duration_since(t) > SILENCE) { Stand::Lost } else { stand };
        [(HOST, self.host)].into_iter().chain(self.heard.iter().map(|(n, s)| (*n, of(*s)))).collect()
    }

    /// What the guests do not know yet.
    fn news(&mut self, now: Instant) -> Option<Msg> {
        let (chooses, stands) = (self.chooses, self.stands(now));
        if self.told.as_ref().is_some_and(|t| t.0 == chooses && t.1 == stands) {
            return None;
        }
        self.told = Some((chooses, stands.clone()));
        Some(Msg::Stands { chooses, stands })
    }
}

pub struct HostLobby<T: Transport> {
    pub transport: T,
    /// What this program is, …
    pub release: Release,
    /// … and what the guests' machines have, by their number.
    pub(crate) releases: BTreeMap<u32, Release>,
    /// A match of a season or a tournament names its rules ([`Rules::word`](crate::release::Rules::word)):
    /// it starts with no others ([`HostLobby::fits`]).
    pub wants: Option<String>,
    /// Change it through the methods here, or call [`HostLobby::publish`]
    /// afterwards.
    pub setup: Setup,
    /// The setup's machine number of every peer.
    pub(crate) guests: BTreeMap<PeerId, u32>,
    next_machine: u32,
    joiner: Joiner,
    pub chat: Vec<Line>,
    /// Guests may stay without a place and watch.
    pub watching: bool,
    /// Where people can begin on the map of the setup. Every `Wish::Start` is
    /// checked with it, and refused without it. Another map: set it anew.
    pub spots: Option<Spots>,
    /// How Settlers IV draws the ground of the map, for guests who choose on it.
    pub texture_set: u8,
    choosing: Option<Choosing>,
    /// The setup has changed since everybody was told, and when that was.
    news: bool,
    told: Option<Instant>,
    /// People at the host's machine who could not begin where they wanted,
    /// and why not.
    pub refused: Vec<(u8, No)>,
    watch: Watch,
    /// The replay that is watched here ([`HostLobby::show`]).
    pub show: Option<Box<show::Host>>,
    /// Who had what when they last played on from it.
    pub(crate) last: Option<Box<Setup>>,
    /// What came in while this machine was loading ([`crate::loading`]).
    pub(crate) early: Vec<NetEvent>,
    /// Here a closed savegame waits for the keys of its teams ([`HostLobby::reopen`]).
    pub closed: Option<Box<Closed>>,
    /// The keys of matches that are over, for those who were not there ([`crate::secret`]).
    pub(crate) exchange: Exchange,
}

impl<T: Transport> HostLobby<T> {
    /// `setup` has the host's machine; its first person sits down here unless
    /// they already have.
    pub fn new(transport: T, mut setup: Setup) -> Self {
        if setup.person(HOST, 0).is_none() {
            let name = setup.machines.first().map(|m| m.name.clone()).unwrap_or_default();
            setup.apply(HOST, Wish::Join { local: 0, name, device: Device::default() });
        }
        HostLobby {
            transport,
            release: Release::own(),
            releases: BTreeMap::new(),
            wants: None,
            setup,
            guests: BTreeMap::new(),
            next_machine: HOST + 1,
            joiner: Joiner::default(),
            chat: Vec::new(),
            watching: false,
            spots: None,
            texture_set: 2,
            choosing: None,
            news: false,
            told: None,
            refused: Vec::new(),
            watch: Watch::default(),
            show: None,
            last: None,
            early: Vec::new(),
            closed: None,
            exchange: Exchange::default(),
        }
    }

    /// These guests are here already.
    pub(crate) fn come_back(&mut self, guests: BTreeMap<PeerId, u32>, next_machine: u32, releases: BTreeMap<u32, Release>) {
        let now = Instant::now();
        guests.values().for_each(|m| self.watch.hear(*m, Stand::There, now));
        (self.guests, self.next_machine, self.releases) = (guests, next_machine, releases);
        self.tell();
        self.tell_show();
    }

    /// From now on the people here watch this replay together. The set-up is that of its match,
    /// as it is known; nobody has a place in it until they play on.
    pub fn show(&mut self, film: Arc<Film>, shelf: Shelf, beat: Beat, games: Vec<GameId>) {
        let host = show::Host::new(film, shelf, beat);
        let (size, checksum) = host.file();
        let length = beat.seconds(host.clock.end() - host.clock.start()) as u32;
        let token = crate::lockstep::new_token();
        self.setup.show = Some(Show { games, length, size, checksum, token, ..Show::default() });
        self.show = Some(Box::new(host));
        self.setup.nobody_sits();
        let machines: Vec<u32> = self.guests.values().copied().collect();
        self.publish();
        if let Some(show) = &mut self.show {
            machines.into_iter().for_each(|m| show.came(m));
        }
    }

    /// The host of a room where a replay is watched has gone, and it is on this guest to go on
    /// as the host. (The link is told by whoever calls this.) The others come again as new guests.
    pub fn from_guest(mut g: GuestSession<T>) -> Option<Self> {
        let setup = crate::again::alone(g.lobby.take()?, g.machine);
        let show = show::Host::from_guest(*g.show.take()?)?;
        let mut lobby = HostLobby::new(g.transport, setup);
        (lobby.release, lobby.chat, lobby.show) = (g.release, g.chat, Some(Box::new(show)));
        Some(lobby)
    }

    /// So many milliseconds later, and the replay on this screen is at tick `mine` (`None`: it is
    /// being calculated). Every frame, while one is watched.
    pub fn run_show(&mut self, ms: f32, mine: Option<u32>) {
        if let Some(show) = &mut self.show {
            show.alone = self.setup.show.as_ref().is_some_and(|s| s.host_steers);
            show.run(ms, mine);
        }
        self.tell_show();
    }

    fn tell_show(&mut self) {
        let Some(show) = &mut self.show else { return };
        for (to, word) in show.take() {
            let m = Msg::Show(word);
            match to {
                To::All => self.broadcast(&m),
                To::One(machine) => {
                    let peer = self.guests.iter().find(|g| *g.1 == machine).map(|g| *g.0);
                    peer.into_iter().for_each(|p| self.send(p, &m));
                }
            }
        }
    }

    /// How this machine is doing, and whether its people are looking for
    /// something else to play. Every frame.
    pub fn stand(&mut self, own: Stand, chooses: bool) {
        (self.watch.host, self.watch.chooses) = (own, chooses);
    }

    /// How every machine is doing.
    pub fn stands(&self) -> Vec<(u32, Stand)> {
        self.watch.stands(Instant::now())
    }

    pub fn chooses(&self) -> bool {
        self.watch.chooses
    }

    /// The name of the host's first person.
    pub fn name(&self) -> String {
        self.setup.person(HOST, 0).map(|p| p.name.clone()).unwrap_or_default()
    }

    /// Something the people at the host's machine want.
    pub fn wish(&mut self, wish: Wish) {
        self.wished(HOST, wish);
    }

    fn wished(&mut self, machine: u32, wish: Wish) {
        if let Err((local, why)) = self.may(machine, &wish) {
            match self.guests.iter().find(|g| *g.1 == machine).map(|g| *g.0) {
                Some(peer) => self.send(peer, &Msg::NoStart { local, why }),
                None => self.refused.push((local, why)),
            }
        } else if self.setup.apply(machine, wish) {
            self.publish();
        }
    }

    /// May somebody begin where he wants to?
    fn may(&self, machine: u32, wish: &Wish) -> Result<(), (u8, No)> {
        let Wish::Start { local, at: Some(at) } = *wish else { return Ok(()) };
        let Some(player) = self.setup.person(machine, local).and_then(|p| p.place) else { return Ok(()) };
        let spots = self.spots.as_ref().ok_or((local, No::Room))?;
        self.setup.may_start(spots, player, at).map_err(|no| match no {
            // nobody learns whose place it is if that is a secret
            No::Near(n) if self.setup.seen_by(machine).place(n).is_some_and(|p| p.at.is_none()) && self.setup.chooses_start(n) => (local, No::Near(0)),
            no => (local, no),
        })
    }

    /// Now everybody chooses where he begins, on `land` (`Setup::empty_land`).
    /// [`HostLobby::spots`] must be there. Computer players get their places
    /// first, so that people can see them. Fails if there is no room for them;
    /// then nothing has changed.
    pub fn choose(&mut self, land: &Match, seed: u64) -> Result<(), String> {
        let spots = self.spots.as_ref().ok_or("nobody has looked at the land")?;
        self.setup.settle_computers(spots, seed)?;
        let land = bincode::serialize(&Land { spots: spots.clone(), land: land.to_bytes(), texture_set: self.texture_set }).map_err(|e| e.to_string())?;
        for p in &mut self.setup.people {
            p.ready = false;
        }
        let countdown = Countdown::new(Some(self.setup.starts.time).filter(|t| *t > 0));
        self.setup.starts.now = Some(countdown.left());
        self.refused.clear();
        let land = Msg::Land(compress(&land));
        // (first the setup, which tells that this is going on)
        self.tell();
        self.broadcast(&land);
        self.choosing = Some(Choosing { land, countdown, seed });
        Ok(())
    }

    pub fn choosing(&self) -> bool {
        self.choosing.is_some()
    }

    /// Everybody who plays is ready, or the time is over: now
    /// [`HostLobby::settle`], and the match can begin.
    pub fn chosen(&self) -> bool {
        let Some(c) = &self.choosing else { return false };
        let mut people = self.setup.people.iter().filter(|p| p.place.is_some()).peekable();
        c.countdown.over() || people.peek().is_some() && people.all(|p| p.ready)
    }

    /// The choice is over. Whoever has no place gets one.
    pub fn settle(&mut self) -> Result<(), String> {
        let Some(c) = self.choosing.take() else { return Ok(()) };
        self.setup.starts.now = None;
        let spots = self.spots.as_ref().ok_or("nobody has looked at the land")?;
        let settled = self.setup.settle(spots, c.seed);
        self.tell();
        settled
    }

    /// Back to arranging the match; all choices are forgotten.
    pub fn stop_choosing(&mut self) {
        if self.choosing.take().is_some() {
            self.setup.starts.now = None;
            self.setup.places.iter_mut().for_each(|p| p.at = None);
            self.setup.people.iter_mut().for_each(|p| p.ready = false);
            self.publish();
        }
    }

    /// Change the setup as the host may, and tell everybody.
    pub fn change(&mut self, f: impl FnOnce(&mut Setup)) {
        f(&mut self.setup);
        self.publish();
    }

    pub(crate) fn send(&mut self, peer: PeerId, m: &Msg) {
        for f in frames(m) {
            self.transport.send(peer, true, &f);
        }
    }

    pub(crate) fn broadcast(&mut self, m: &Msg) {
        for peer in self.guests.keys().copied().collect::<Vec<_>>() {
            self.send(peer, m);
        }
    }

    /// Everybody has to know the setup as it is now. In a crowd that happens a few times a second
    /// at most ([`HostLobby::poll`]): a hundred who come, sit down and choose at the same time
    /// would else be told ten thousand times.
    pub fn publish(&mut self) {
        self.news = true;
        self.tell_if_due();
    }

    fn tell_if_due(&mut self) {
        let wait = match self.guests.len() {
            0..=8 => Duration::ZERO,
            n => Duration::from_millis(10 * n.min(100) as u64),
        };
        if self.news && self.told.is_none_or(|t| t.elapsed() >= wait) {
            self.tell();
        }
    }

    /// Tell everybody the setup now, except what is a secret.
    fn tell(&mut self) {
        (self.news, self.told) = (false, Some(Instant::now()));
        if let Some(m) = self.setup.machines.iter_mut().find(|m| m.number == HOST) {
            m.since = self.transport.since(None);
        }
        // (nearly always all may see the same)
        let mut last: Option<(Setup, Vec<u8>)> = None;
        for (peer, machine) in self.guests.clone() {
            let seen = self.setup.seen_by(machine);
            if last.as_ref().is_none_or(|l| l.0 != seen) {
                let packed = pack(&seen);
                last = Some((seen, packed));
            }
            if let Some((_, setup)) = &last {
                self.send(peer, &Msg::Lobby { machine, setup: setup.clone() });
            }
        }
    }

    pub fn say(&mut self, text: &str) {
        if !self.transport.chat_allowed() {
            return;
        }
        let from = self.name();
        self.chat.push(Line::for_all(from.clone(), text.to_string()));
        self.broadcast(&Msg::Chat { from, text: text.to_string() });
    }

    /// Handle traffic; `name_of` gives a peer's display name.
    pub fn poll(&mut self, name_of: impl Fn(&T, PeerId) -> Option<String>) {
        if let Some(c) = &self.choosing {
            // (the guests count for themselves)
            self.setup.starts.now = Some(c.countdown.left());
        }
        let mut events = std::mem::take(&mut self.early);
        events.extend(self.transport.poll());
        for ev in events {
            match ev {
                NetEvent::PeerJoined(peer) => {
                    self.send(peer, &Msg::Release(self.release.clone()));
                    let name = name_of(&self.transport, peer).unwrap_or_else(|| format!("player {peer}"));
                    let machine = self.next_machine;
                    self.setup.add_machine(machine, &name);
                    if let Some(m) = self.setup.machines.iter_mut().find(|m| m.number == machine) {
                        m.since = self.transport.since(Some(peer));
                    }
                    self.setup.apply(machine, Wish::Join { local: 0, name, device: Device::default() });
                    if !self.watching && self.setup.show.is_none() && self.closed.is_none() && self.setup.players_of(machine) == [0] {
                        self.setup.remove_machine(machine);
                        self.send(peer, &Msg::Kicked { reason: "the game is full".into(), other: None });
                        continue;
                    }
                    self.next_machine += 1;
                    self.guests.insert(peer, machine);
                    self.watch.hear(machine, Stand::There, Instant::now());
                    self.watch.told = None;
                    self.publish();
                    // (whoever chooses at once has to know first that it is going on)
                    if self.choosing.is_some() && self.news {
                        self.tell();
                    }
                    if let Some(land) = self.choosing.as_ref().map(|c| c.land.clone()) {
                        self.send(peer, &land);
                    }
                    if let Some(show) = &mut self.show {
                        show.came(machine);
                    }
                }
                NetEvent::PeerLeft(peer) => {
                    self.joiner.forget(peer);
                    if let Some(machine) = self.guests.remove(&peer) {
                        self.gone(machine);
                        self.lost_keys(peer, machine);
                    }
                }
                NetEvent::Data { peer, data } => {
                    let Some(&machine) = self.guests.get(&peer) else { continue };
                    match self.joiner.push(peer, &data) {
                        Some(Msg::Hello { protocol, game_version, oldest, rules }) => {
                            let guest = Release { version: game_version, protocol, oldest, rules };
                            let games = self.closed.as_ref().map_or_else(|| self.setup.games(), |c| c.waiting.games.clone());
                            let old = |of: u32| guest.protocol < of;
                            let too_old = self.setup.show.is_some() && old(show::PROTOCOL) || self.closed.is_some() && old(secret::PROTOCOL);
                            let why = self.release.apart(&guest, &games, self.setup.scripted()).or(too_old.then_some(Why::Messages));
                            if let Some(why) = why {
                                log::info!("a guest with release {} cannot play this: {why:?}", guest.version);
                                let other = Other { release: self.release.clone(), why, games };
                                self.send(peer, &Msg::Kicked { reason: other.to_string(), other: Some(other) });
                                self.guests.remove(&peer);
                                self.gone(machine);
                            } else {
                                self.releases.insert(machine, guest);
                                self.greet(peer);
                            }
                        }
                        Some(Msg::Wish(Wish::Files { games })) => self.files(machine, games),
                        Some(Msg::Wish(w)) => {
                            let w = self.checked(machine, w);
                            self.wished(machine, w);
                        }
                        Some(Msg::Stand(s)) => self.watch.hear(machine, s, Instant::now()),
                        Some(Msg::Show(word)) => {
                            if let Some(show) = &mut self.show {
                                show.hear(machine, word);
                            }
                        }
                        Some(Msg::Secret(word)) => {
                            if let Some(word) = secret::Word::read(&word) {
                                self.hear_secret(peer, machine, word);
                            }
                        }
                        Some(Msg::Chat { text, .. }) if self.transport.chat_allowed() => {
                            let from = self.setup.person(machine, 0).map(|p| p.name.clone()).unwrap_or_default();
                            self.chat.push(Line::for_all(from.clone(), text.clone()));
                            self.broadcast(&Msg::Chat { from, text });
                        }
                        _ => {}
                    }
                }
            }
        }
        self.tell_stands();
        self.tell_if_due();
        self.tell_show();
    }

    pub(crate) fn tell_stands(&mut self) {
        if let Some(m) = self.watch.news(Instant::now()) {
            self.broadcast(&m);
        }
    }

    pub(crate) fn peers(&self) -> Vec<PeerId> {
        self.guests.keys().copied().collect()
    }

    /// Whether the match, as it is arranged, is played by the rules that are wanted. (Guests with
    /// other rules than ours are not let in anyway.)
    pub fn fits(&self) -> bool {
        self.wants.as_ref().is_none_or(|w| self.release.rules.word(&self.setup.games()).as_ref() == Some(w))
    }

    fn gone(&mut self, machine: u32) {
        self.watch.heard.remove(&machine);
        self.releases.remove(&machine);
        if let Some(show) = &mut self.show {
            show.left(machine);
        }
        self.setup.remove_machine(machine);
        self.publish();
    }

    /// The games whose files a machine has. Those that its release plays by other rules are no use
    /// here, and everybody is told so.
    fn files(&mut self, machine: u32, games: Vec<GameId>) {
        let guest = self.releases.get(&machine).cloned().unwrap_or_else(|| self.release.clone());
        let same = |games: &[GameId]| self.release.apart(&guest, games, false).is_none();
        let (games, apart): (Vec<GameId>, Vec<GameId>) = games.into_iter().partition(|g| same(&[*g]));
        let unmixed = !guest.rules.same_mix(&self.release.rules);
        let unscripted = !guest.rules.same_scripts(&self.release.rules);
        let keyless = guest.protocol < secret::PROTOCOL;
        if let Some(m) = self.setup.machines.iter_mut().find(|m| m.number == machine) {
            m.release = if apart.is_empty() && !unmixed && !unscripted { String::new() } else { guest.version };
            (m.apart, m.unmixed, m.unscripted, m.keyless) = (apart, unmixed, unscripted, keyless);
        }
        self.setup.apply(machine, Wish::Files { games });
        self.publish();
    }

    /// The first person of a machine has the name its connection gave it; only that they have the
    /// debug view they say themselves.
    /// Where free text is not allowed, the others are numbered.
    fn checked(&self, machine: u32, wish: Wish) -> Wish {
        match wish {
            Wish::Join { local, name, device } => {
                let own = || self.setup.machines.iter().find(|m| m.number == machine).map(|m| m.name.clone()).unwrap_or_default();
                let name = match local {
                    0 if is_marked(&name) => marked(&own()),
                    0 => own(),
                    _ if !self.transport.chat_allowed() || name.trim().is_empty() => format!("{} ({})", own(), local + 1),
                    _ => name,
                };
                Wish::Join { local, name, device }
            }
            w => w,
        }
    }

    /// Start the match made from the setup: every machine gets its players'
    /// numbers and the initial state. (One that goes on from a replay: [`crate::again`].)
    pub fn start(mut self, game: impl Into<Match>, texture_set: u8) -> Host<T> {
        if self.news {
            self.tell();
        }
        let players = self.setup.players_of(HOST);
        let room = self.show.take().map(|show| Self::room(show, self.setup.clone(), self.guests.clone(), self.next_machine, self.releases.clone()));
        let mut host = Host::with_players(self.transport, game, players, Vec::new());
        host.release = self.release;
        host.texture_set = texture_set;
        host.archon = self.setup.shared;
        for p in self.setup.people.iter().filter(|p| !p.name.trim().is_empty()) {
            if let Some(at) = p.place {
                host.names.entry(at).or_insert_with(|| p.name.clone());
            }
        }
        host.early = self.early;
        host.secrecy.exchange = self.exchange;
        if self.setup.is_secret() {
            // (everybody gets the keys with the match)
            host.secrecy.secret = Secret::new(self.setup.sides());
        }
        for (peer, machine) in self.guests {
            let players = self.setup.players_of(machine);
            if players.iter().any(|&p| p > 0) {
                host.add_guest(peer, players);
                host.speaks(peer, self.releases.get(&machine).map_or(0, |r| r.protocol));
            } else {
                host.refuse(peer, "no place in the match");
            }
        }
        if let Some(room) = room {
            Self::keep(room, &mut host);
        }
        host
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whoever says nothing is lost, and there again with the next word.
    #[test]
    fn silence_is_a_broken_connection() {
        let begin = Instant::now();
        let at = |s: u64| begin + Duration::from_secs(s);
        let mut w = Watch::default();
        w.hear(1, Stand::There, at(0));
        w.hear(2, Stand::Loading, at(0));
        assert!(matches!(w.news(at(1)), Some(Msg::Stands { chooses: false, stands }) if stands == [(0, Stand::There), (1, Stand::There), (2, Stand::Loading)]));
        assert!(w.news(at(2)).is_none(), "nothing is new");
        w.hear(1, Stand::Away, at(8));
        assert_eq!(w.stands(at(9)), [(0, Stand::There), (1, Stand::Away), (2, Stand::Lost)]);
        w.hear(2, Stand::There, at(10));
        w.chooses = true;
        assert!(matches!(w.news(at(10)), Some(Msg::Stands { chooses: true, stands }) if stands == [(0, Stand::There), (1, Stand::Away), (2, Stand::There)]));
    }
}
