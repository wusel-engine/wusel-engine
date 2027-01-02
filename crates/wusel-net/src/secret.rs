// SPDX-License-Identifier: GPL-3.0-or-later

//! A secret match between the machines. What the keys are and what they close: [`crate::keys`].
//!
//! 1. **Before the match** the host sets the option `secret_match` (`Setup::is_secret`). Guests whose release
//!    cannot do it are in the way of the start.
//! 2. **When it begins** the host makes the keys ([`HostLobby::start`]), and every machine gets them with the match
//!    ([`Word::Match`]). Nobody without a seat is let in until everything is open.
//! 3. **While it runs** all teams together can end it without a winner ([`Common::end`]), and whoever is
//!    the host can hand that over ([`Common::host`]). The machine that carries the connections stays the same until it
//!    leaves; then the one who is the host by then goes on with them ([`GuestSession::migration_turn`]).
//! 4. **To go on with a closed savegame** anybody who has a key of it opens a room ([`HostLobby::reopen`]). The guests
//!    send theirs ([`Word::Keys`]); they count as long as their owner is there. With one of each team
//!    ([`HostLobby::opened`]) it becomes a match ([`HostLobby::go_on`]), in which everybody has the seat they had.
//! 5. **Who was not there at the end** gets the key of a match that is over from anybody who was ([`Word::Ask`]),
//!    in any room where they meet.
//!
//! There is no server in any of this: all of it goes between the machines of a room, over whatever link they have.

use crate::keys::{Bunch, Key, Lock, Secret};
use crate::again::Start;
use crate::lobby::HostLobby;
use crate::lockstep::{GuestSession, Host};
use crate::msg::{Msg, Roster, compress, inflate};
use crate::release::{Other, Why};
use crate::transport::{PeerId, Transport};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::Arc;
use wusel_match::{GameId, Match};

/// The oldest protocol that can take part: an older release would write everything down in the open.
pub const PROTOCOL: u32 = 31;
/// Why somebody without a seat is turned away.
pub const NO_SEAT: &str = "nobody can join a secret match";
/// For so many matches somebody can ask for the key at once, …
const MOST: usize = 100;
/// … each by its number, which is not longer than this.
const LONG: usize = 64;

/// What host and guests tell each other ([`Msg::Secret`]). It travels as JSON: whoever does not know a kind skips it, and new
/// fields need a default.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Word {
    /// Host → guest, before the state: the match they take part in is this one.
    Match(Box<Secret>),
    /// Host → guests, when it changes: what has been agreed in it.
    State(Common),
    /// Host → guests: here a closed savegame waits for its keys.
    Room(Box<Waiting>),
    /// Guest → host: those this machine has for it.
    Keys(Vec<Key>),
    /// Guest → host: this player wants to end the match without a winner, or does not any more.
    End { by: u8, yes: bool },
    /// Guest → host: this player, who is the host, asks another one to be it. `to` = `by`: no longer.
    Offer { by: u8, to: u8 },
    /// Guest → host: the answer.
    Answer { by: u8, yes: bool },
    /// Guest → host: something only the host may want.
    Want { by: u8, want: Want },
    /// Either way: who knows the key of one of these matches? An honest program answers only for those that are over.
    Ask(Vec<String>),
    /// Either way: the match with this number is over, and this is its key.
    Released(Vec<(String, Key)>),
}

impl Word {
    pub(crate) fn message(&self) -> Msg {
        Msg::Secret(compress(&serde_json::to_vec(self).expect("encode a word")))
    }

    /// `None`: damaged, or a kind that this release does not know.
    pub(crate) fn read(data: &[u8]) -> Option<Word> {
        serde_json::from_slice(&inflate(data)?).ok()
    }
}

/// What a host may do that the machine with the connections has to do for them.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum Want {
    /// The match runs at so many percent of its usual speed.
    Speed(i32),
    /// Nobody waits any longer for those who are still loading.
    GoOn,
}

/// What the people of a secret match have agreed.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Common {
    /// The teams that want to end the match without a winner, by their place in the lock.
    pub end: Vec<usize>,
    /// All of them did: everything is open.
    pub ended: bool,
    /// The player who is the host; 0: whoever has the connections.
    pub host: u8,
    /// This player was asked to be it, and has not answered yet; 0: nobody.
    pub asked: u8,
}

/// A closed savegame that waits for its keys.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Waiting {
    pub lock: Lock,
    /// The teams whose key is there, by their place in the lock.
    pub has: Vec<usize>,
    pub map: String,
    /// Whose files everybody needs for it.
    pub games: Vec<GameId>,
    /// So long it was played, in seconds.
    pub seconds: u32,
}

impl Waiting {
    pub fn missing(&self) -> Vec<usize> {
        (0..self.lock.teams.len()).filter(|t| !self.has.contains(t)).collect()
    }
}

/// Where the keys of this player are. Whoever has the window keeps them; here nobody knows of files.
pub trait Ring: Send + Sync {
    /// What this player has for the match with this number.
    fn keys(&self, id: &str) -> Vec<Key>;
    /// The matches whose end this player has not seen.
    fn waiting(&self) -> Vec<String>;
    /// The keys of these matches, as far as they are over.
    fn released(&self, ids: &[String]) -> Vec<(String, Key)>;
    /// Somebody says that this match is over and that this is its key. Whether that is so has to be checked.
    fn found(&self, id: &str, key: &Key);
}

/// The keys of matches that are over go to everybody in the room who has not got them.
#[derive(Default)]
pub(crate) struct Exchange {
    ring: Option<Arc<dyn Ring>>,
    /// What the guests ask for that nobody had yet.
    wants: BTreeMap<PeerId, Vec<String>>,
}

impl Exchange {
    fn all(ids: impl Iterator<Item = String>) -> Vec<String> {
        let mut ids: Vec<String> = ids.filter(|id| id.len() <= LONG).take(MOST).collect();
        ids.sort_unstable();
        ids.dedup();
        ids
    }

    /// What this machine asks for.
    fn ask(&self) -> Option<Word> {
        Some(Word::Ask(Self::all(self.ring.as_ref()?.waiting().into_iter())))
    }

    /// What is known here about what somebody asks for.
    fn answer(&self, ids: &[String]) -> Vec<(String, Key)> {
        self.ring.as_ref().map(|r| r.released(ids)).unwrap_or_default()
    }

    fn keep(&self, keys: &[(String, Key)]) {
        if let Some(ring) = &self.ring {
            keys.iter().take(MOST).for_each(|(id, key)| ring.found(id, key));
        }
    }

    /// Host: a guest asks. What others in the room may know they are asked, and the guest for what the others want.
    fn asked(&mut self, by: PeerId, ids: Vec<String>, others: Vec<PeerId>) -> Vec<(PeerId, Word)> {
        let mut ids = Self::all(ids.into_iter());
        let here = self.answer(&ids);
        ids.retain(|id| !here.iter().any(|(known, _)| known == id));
        self.wants.remove(&by);
        let own = self.ring.as_ref().map(|r| r.waiting()).unwrap_or_default();
        let open = Self::all(own.into_iter().chain(self.wants.values().flatten().cloned()));
        let mut words = Vec::new();
        if !here.is_empty() {
            words.push((by, Word::Released(here)));
        }
        if !open.is_empty() {
            words.push((by, Word::Ask(open)));
        }
        if !ids.is_empty() {
            words.extend(others.into_iter().filter(|p| *p != by).map(|p| (p, Word::Ask(ids.clone()))));
            self.wants.insert(by, ids);
        }
        words
    }

    /// Host: a guest knows these. Whoever wants one gets it. (It is theirs to check it, so they may get another one later.)
    fn came(&mut self, keys: Vec<(String, Key)>) -> Vec<(PeerId, Word)> {
        self.keep(&keys);
        let of = |wants: &[String]| keys.iter().filter(|k| wants.contains(&k.0)).take(MOST).cloned().collect::<Vec<_>>();
        let all = self.wants.iter().map(|(peer, wants)| (*peer, of(wants)));
        all.filter(|(_, keys)| !keys.is_empty()).map(|(peer, keys)| (peer, Word::Released(keys))).collect()
    }
}

/// What a machine knows of the secret match that it takes part in.
#[derive(Default)]
pub struct Secrecy {
    /// Its keys. Nothing: it is an ordinary match.
    pub secret: Option<Secret>,
    pub common: Common,
    /// What the host wants, if that is somebody at another machine.
    pub wants: Vec<Want>,
    pub(crate) exchange: Exchange,
}

impl Secrecy {
    /// Nobody may see yet what the others do.
    pub fn is_closed(&self) -> bool {
        self.secret.as_ref().is_some_and(|s| !s.open)
    }

    /// The team of this player, if the match is a secret one.
    pub fn team_of(&self, player: u8) -> Option<usize> {
        self.secret.as_ref()?.lock.team_of(player)
    }

    /// The teams that have to agree if the match is to end without a winner: those that are not beaten.
    pub fn has_a_say(&self) -> Vec<usize> {
        let teams = self.secret.iter().filter(|s| !s.open).flat_map(|s| &s.lock.teams);
        (0..).zip(teams).filter(|(_, t)| t.given.is_none()).map(|(n, _)| n).collect()
    }

    fn set_end(&mut self, by: u8, yes: bool) {
        let Some(team) = self.team_of(by).filter(|t| self.has_a_say().contains(t)) else { return };
        self.common.end.retain(|t| *t != team);
        if yes {
            self.common.end.push(team);
            self.common.end.sort_unstable();
        }
    }

    /// Every team that has a say wants the end: now it is there.
    fn end_if_agreed(&mut self) -> bool {
        let asked = self.has_a_say();
        let Some(secret) = self.secret.as_mut().filter(|_| !asked.is_empty() && asked.iter().all(|t| self.common.end.contains(t))) else { return false };
        (secret.open, self.common.ended) = (true, true);
        true
    }

    /// For the machine that goes on with the connections: its player is the host now.
    pub(crate) fn inherited(self) -> Secrecy {
        let common = Common { host: 0, asked: 0, ..self.common };
        let exchange = Exchange { ring: self.exchange.ring, wants: BTreeMap::new() };
        Secrecy { secret: self.secret, common, wants: Vec::new(), exchange }
    }
}

/// A room in which a closed savegame waits for its keys.
pub struct Closed {
    /// As everybody in the room knows it.
    pub waiting: Waiting,
    /// Those of the host, …
    own: Vec<Key>,
    /// … and of each machine that is there.
    keys: BTreeMap<u32, Vec<Key>>,
}

impl Closed {
    fn bunch(&self) -> Bunch {
        let mut bunch = Bunch::new(self.waiting.lock.clone());
        for key in self.own.iter().chain(self.keys.values().flatten()) {
            bunch.add(key);
        }
        bunch
    }

    /// The seat that the host had: the one of `me`, else (whoever has a key has played, but may be called
    /// something else by now) that of somebody of the same team.
    fn seat(&self, roster: &Roster, me: Option<&str>) -> Option<String> {
        let lock = &self.waiting.lock;
        let seats = || roster.host_identity.iter().map(|id| (roster.host, id)).chain(roster.seats.iter().map(|(p, id)| (*p, id)));
        let own = || self.own.iter().find_map(|key| lock.team_of_key(key));
        let same = me.filter(|me| seats().any(|s| s.1 == me)).map(str::to_owned);
        same.or_else(|| own().and_then(|team| seats().find(|s| lock.teams[team].has(s.0)).map(|s| s.1.clone())))
    }
}

impl<T: Transport> HostLobby<T> {
    /// Before anybody joins: the keys that this player has kept.
    pub fn set_ring(&mut self, ring: Arc<dyn Ring>) {
        self.exchange.ring = Some(ring);
    }

    /// The people here go on with a closed savegame as soon as all its teams have sent their keys. The set-up has no
    /// places then, and everybody gets the seat they had.
    pub fn reopen(&mut self, waiting: Waiting) {
        let own = self.exchange.ring.as_ref().map(|r| r.keys(&waiting.lock.id)).unwrap_or_default();
        self.closed = Some(Box::new(Closed { waiting, own, keys: BTreeMap::new() }));
        self.tell_closed();
    }

    /// Whose keys are there has changed.
    fn tell_closed(&mut self) {
        let Some(closed) = &mut self.closed else { return };
        let bunch = closed.bunch();
        closed.waiting.has = (0..closed.waiting.lock.teams.len()).filter(|t| bunch.has(*t)).collect();
        let word = Word::Room(Box::new(closed.waiting.clone())).message();
        self.broadcast(&word);
    }

    /// All keys of the closed savegame are there: now it is read, and [`HostLobby::go_on`].
    pub fn opened(&self) -> Option<Bunch> {
        Some(self.closed.as_ref()?.bunch()).filter(|b| b.key().is_some())
    }

    /// Somebody who can take part has come.
    pub(crate) fn greet(&mut self, peer: PeerId) {
        if let Some(closed) = &self.closed {
            let word = Word::Room(Box::new(closed.waiting.clone())).message();
            self.send(peer, &word);
        }
    }

    pub(crate) fn lost_keys(&mut self, peer: PeerId, machine: u32) {
        self.exchange.wants.remove(&peer);
        if self.closed.as_mut().is_some_and(|c| c.keys.remove(&machine).is_some()) {
            self.tell_closed();
        }
    }

    pub(crate) fn hear_secret(&mut self, peer: PeerId, machine: u32, word: Word) {
        let words = match word {
            Word::Keys(keys) => {
                if let Some(closed) = &mut self.closed {
                    closed.keys.insert(machine, keys.into_iter().take(MOST).collect());
                    self.tell_closed();
                }
                return;
            }
            Word::Ask(ids) => {
                let knows = |machine: &u32| self.releases.get(machine).is_some_and(|r| r.protocol >= PROTOCOL);
                let others = self.guests.iter().filter(|(_, m)| knows(m)).map(|(p, _)| *p).collect();
                self.exchange.asked(peer, ids, others)
            }
            Word::Released(keys) => self.exchange.came(keys),
            _ => return,
        };
        words.into_iter().for_each(|(to, word)| self.send(to, &word.message()));
    }

    /// The match of the savegame goes on with all who are here, each in the seat they had
    /// ([`Host::resume`]; `me` is the account of this machine). One of each team is enough: the computer plays for those who
    /// are missing until they come. `secret`: it was not over when it was saved.
    pub fn go_on(mut self, game: impl Into<Match>, roster: &Roster, me: Option<&str>, secret: Option<Secret>) -> Host<T> {
        let seat = self.closed.take().and_then(|c| c.seat(roster, me));
        let mut host = Host::resume(self.transport, game, roster, seat.as_deref().or(me));
        host.identity = me.map(str::to_owned).or(host.identity);
        (host.release, host.early) = (self.release, self.early);
        host.secrecy = Secrecy { secret, exchange: self.exchange, ..Secrecy::default() };
        for (peer, machine) in self.guests {
            host.arrives(peer);
            host.speaks(peer, self.releases.get(&machine).map_or(0, |r| r.protocol));
        }
        host.begins_with_these();
        host
    }
}

impl<T: Transport> Host<T> {
    /// The keys that this player has kept.
    pub fn set_ring(&mut self, ring: Arc<dyn Ring>) {
        self.secrecy.exchange.ring = Some(ring);
    }

    /// Who is the host: the one who has the connections, unless they have handed it over.
    pub fn host_player(&self) -> u8 {
        if self.secrecy.common.host > 0 { self.secrecy.common.host } else { self.player }
    }

    /// The match goes on in a moment, with the computer in the seats whose people are not there.
    fn begins_with_these(&mut self) {
        for player in 1..=self.game.players() {
            let missing = self.occupants(player) == 0 && self.game.plays(player) && !self.game.defeated(player);
            if missing && self.game.computer(player).is_none() {
                let order = self.game.computer_takes(player);
                self.system_command(order);
            }
        }
        let me = self.player;
        self.set_paused(true, me);
        self.waiting_for_seats = false;
        self.starts = Some(Start::new());
    }

    fn is_host(&self, player: u8) -> bool {
        match self.secrecy.common.host {
            0 => self.players.contains(&player),
            host => player == host,
        }
    }

    /// Somebody has come into a match that is closed. They get nothing of it before they have said something that only a release
    /// says which can do it: an older one would write the state down in the open.
    pub(crate) fn knocks(&mut self, peer: PeerId) {
        self.knocking.push(peer);
        // (they answer this with [`Word::Ask`], also when they have greeted another host before)
        let release = Msg::Release(self.release.clone());
        self.send(peer, &release);
    }

    /// What somebody says who has knocked. True: they are in, and it can be heard like that of everybody else.
    pub(crate) fn comes_in(&mut self, peer: PeerId, said: &Msg) -> bool {
        let knows = match said {
            Msg::Secret(_) => true,
            Msg::Hello { protocol, .. } => *protocol >= PROTOCOL,
            _ => return false,
        };
        self.knocking.retain(|p| *p != peer);
        if knows {
            self.arrives(peer);
        } else {
            log::info!("a guest whose release knows no secret matches cannot play here");
            // (their seat stays theirs: they come back with the right release)
            let other = Other { release: self.release.clone(), why: Why::Messages, games: self.game.games() };
            self.send(peer, &Msg::Kicked { reason: other.to_string(), other: Some(other) });
        }
        knows
    }

    /// The match is over: nobody has to knock any more.
    pub(crate) fn let_all_in(&mut self) {
        if !self.secrecy.is_closed() {
            std::mem::take(&mut self.knocking).into_iter().for_each(|peer| self.arrives(peer));
        }
    }

    /// Before the state: what somebody who comes has to know of a secret match.
    pub(crate) fn tell_secret(&mut self, peer: PeerId) {
        let Some(secret) = self.secrecy.secret.clone() else { return };
        self.send(peer, &Word::Match(Box::new(secret)).message());
        let state = Word::State(self.secrecy.common.clone()).message();
        self.send(peer, &state);
    }

    fn tell_common(&mut self, before: &Common) {
        if self.secrecy.common != *before {
            let state = Word::State(self.secrecy.common.clone()).message();
            self.broadcast(&state);
        }
    }

    /// Player `by` wants to end the match without a winner, or does not any more. When somebody of every team
    /// that is not beaten wants it, it is over: everything is open, and it stands still. (Whoever wants to can play on.)
    pub fn agree_to_end(&mut self, by: u8, yes: bool) {
        let before = self.secrecy.common.clone();
        self.secrecy.set_end(by, yes);
        self.end_if_agreed();
        self.tell_common(&before);
    }

    fn end_if_agreed(&mut self) {
        if self.secrecy.end_if_agreed() {
            log::info!("all teams have ended the match together");
            let me = self.player;
            self.set_paused(true, me);
        }
    }

    /// Player `by`, who is the host, asks `to` to be it from now on. (`to` = `by`: no longer.)
    pub fn offer_host(&mut self, by: u8, to: u8) {
        if self.secrecy.secret.is_none() || !self.is_host(by) || to == 0 {
            return;
        }
        let before = self.secrecy.common.clone();
        self.secrecy.common.asked = if self.is_host(to) || self.occupants(to) == 0 { 0 } else { to };
        self.tell_common(&before);
    }

    /// Player `by`, who was asked, wants to be the host or not.
    pub fn answer_offer(&mut self, by: u8, yes: bool) {
        if by == 0 || self.secrecy.common.asked != by {
            return;
        }
        let before = self.secrecy.common.clone();
        self.secrecy.common.asked = 0;
        if yes {
            self.secrecy.common.host = if self.players.contains(&by) { 0 } else { by };
            log::info!("player {by} is the host now");
        }
        self.tell_common(&before);
    }

    pub(crate) fn hear_secret(&mut self, peer: PeerId, players: &[u8], word: Word) {
        let own = |by: u8| by > 0 && players.contains(&by);
        let words = match word {
            Word::End { by, yes } if own(by) => return self.agree_to_end(by, yes),
            Word::Offer { by, to } if own(by) => return self.offer_host(by, to),
            Word::Answer { by, yes } if own(by) => return self.answer_offer(by, yes),
            Word::Want { by, want } if own(by) && self.secrecy.common.host == by => {
                match want {
                    Want::GoOn => _ = self.go_on_without(),
                    Want::Speed(_) if self.secrecy.wants.len() < MOST => self.secrecy.wants.push(want),
                    Want::Speed(_) => {}
                }
                return;
            }
            Word::Ask(ids) => {
                let others = self.guests.iter().filter(|(_, g)| g.protocol >= PROTOCOL).map(|(p, _)| *p).collect();
                self.secrecy.exchange.asked(peer, ids, others)
            }
            Word::Released(keys) => self.secrecy.exchange.came(keys),
            _ => return,
        };
        words.into_iter().for_each(|(to, word)| self.send(to, &word.message()));
    }

    /// Somebody is gone: whatever was theirs to decide is not any more.
    pub(crate) fn secret_without(&mut self, peer: PeerId, player: u8) {
        self.secrecy.exchange.wants.remove(&peer);
        if player == 0 || self.occupants(player) > 0 {
            return;
        }
        let before = self.secrecy.common.clone();
        let common = &mut self.secrecy.common;
        if common.host == player {
            common.host = 0;
        }
        if common.asked == player {
            common.asked = 0;
        }
        self.tell_common(&before);
    }

    /// After a tick: what has become known by it.
    pub(crate) fn look_at_secret(&mut self) {
        let Some(secret) = &mut self.secrecy.secret else { return };
        if secret.look(&self.game) {
            // (a beaten team has no say any more, and it may have been the last one that did not want to)
            let before = self.secrecy.common.clone();
            self.end_if_agreed();
            self.tell_common(&before);
        }
    }
}

impl<T: Transport> GuestSession<T> {
    /// Before the first [`GuestSession::poll`]: the keys that this player has kept.
    pub fn set_ring(&mut self, ring: Arc<dyn Ring>) {
        self.secrecy.exchange.ring = Some(ring);
    }

    /// A host is there: it is asked for the keys that are missing here (and asks for its own then).
    pub(crate) fn ask_for_keys(&mut self) {
        // (and it has to get those for a closed savegame again)
        self.closed = None;
        let knows = self.host_release.as_ref().is_some_and(|r| r.protocol >= PROTOCOL);
        if let Some(ask) = self.secrecy.exchange.ask().filter(|_| knows) {
            self.send(&ask.message());
        }
    }

    /// See [`Host::host_player`]. `None`: nobody has said yet who takes part.
    pub fn host_player(&self) -> Option<u8> {
        let of_all = self.roster.as_ref().map(|r| r.host);
        Some(self.secrecy.common.host).filter(|p| *p > 0).or(of_all)
    }

    /// See [`Host::agree_to_end`].
    pub fn agree_to_end(&mut self, by: u8, yes: bool) {
        self.send(&Word::End { by, yes }.message());
    }

    /// See [`Host::offer_host`].
    pub fn offer_host(&mut self, by: u8, to: u8) {
        self.send(&Word::Offer { by, to }.message());
    }

    /// See [`Host::answer_offer`].
    pub fn answer_offer(&mut self, by: u8, yes: bool) {
        self.send(&Word::Answer { by, yes }.message());
    }

    /// Whoever is the host here wants something of the machine that has the connections.
    pub fn want(&mut self, by: u8, want: Want) {
        self.send(&Word::Want { by, want }.message());
    }

    pub(crate) fn hear_secret(&mut self, word: Word) {
        match word {
            Word::Match(secret) if secret.is_whole() => {
                self.closed = None;
                self.secrecy.secret = Some(*secret);
                self.open_if_ended();
            }
            Word::Match(_) => log::warn!("the keys of the match do not belong together"),
            Word::State(common) => {
                self.secrecy.common = common;
                self.open_if_ended();
            }
            Word::Room(waiting) => {
                let new = self.closed.as_ref().is_none_or(|c| c.lock.id != waiting.lock.id);
                let own = self.secrecy.exchange.ring.as_ref().filter(|_| new).map(|r| r.keys(&waiting.lock.id));
                if let Some(keys) = own.filter(|k| !k.is_empty()) {
                    self.send(&Word::Keys(keys).message());
                }
                self.closed = Some(waiting);
            }
            Word::Ask(ids) => {
                let keys = self.secrecy.exchange.answer(&Exchange::all(ids.into_iter()));
                if !keys.is_empty() {
                    self.send(&Word::Released(keys).message());
                }
            }
            Word::Released(keys) => self.secrecy.exchange.keep(&keys),
            _ => {}
        }
    }

    fn open_if_ended(&mut self) {
        if let Some(secret) = self.secrecy.secret.as_mut().filter(|_| self.secrecy.common.ended) {
            secret.open = true;
        }
    }

    /// After a tick: what has become known by it.
    pub(crate) fn look_at_secret(&mut self) {
        if let (Some(secret), Some(game)) = (&mut self.secrecy.secret, &self.game) {
            secret.look(game);
        }
    }
}
