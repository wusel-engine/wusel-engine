// SPDX-License-Identifier: GPL-3.0-or-later

//! Getting together with others, without any picture of it: open a room, join
//! one, watch, look for a ranked match, host a savegame or the last match
//! again. The menus show what is here and say what people want.

use wusel_game::beat::Beat;
use crate::online::{self, HostMap, HostVis, RankedStatus, Target};
use crate::replay::{self, Viewer, matches};
use crate::session::Session;
use crate::{keyring, owned, savegame, secret};
use anyhow::{Context, Result};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError};
use std::sync::{Arc, mpsc};
use wusel_match::ai::Computer;
use wusel_match::files;
use wusel_match::setup::{self, Machine, Problem, Setup, Tribe, Wish};
use wusel_match::starts::No;
use wusel_match::{GameId, Match};
use wusel_net::loading::Loading;
use wusel_net::lobby::{HOST, HostLobby};
use wusel_net::lockstep::{GuestSession, Line};
use wusel_net::msg::Stand;
use wusel_net::release::Other;
use wusel_net::secret::{NO_SEAT, Waiting};
use wusel_net::show::{self, Ask, Clock, Eye, Film, Now, Point, Shelf, Who};
use wusel_net::transport::{DynLink, LinkEvent, Transport};

/// A match that people are arranging, or a replay that they watch together.
pub enum Room {
    /// `map`: a replay has none.
    Host { lobby: Box<HostLobby<DynLink>>, map: Option<HostMap>, code: Option<String> },
    Guest(Box<GuestSession<DynLink>>),
}

/// Why this machine is not in the room any more.
pub struct Gone {
    /// Ready to read.
    pub why: String,
    /// Another release could.
    pub other: Option<Box<Other>>,
}

impl Room {
    /// Empty until the host has sent it.
    pub fn setup(&self) -> Option<&Setup> {
        match self {
            Room::Host { lobby, .. } => Some(&lobby.setup),
            Room::Guest(g) => g.lobby.as_ref(),
        }
    }

    /// This machine's number in the set-up; the host's is 0.
    pub fn machine(&self) -> u32 {
        match self {
            Room::Host { .. } => 0,
            Room::Guest(g) => g.machine,
        }
    }

    pub fn is_host(&self) -> bool {
        matches!(self, Room::Host { .. })
    }

    /// The closed savegame that waits here for the keys of its teams. There are no places then.
    pub fn closed(&self) -> Option<&Waiting> {
        match self {
            Room::Host { lobby, .. } => lobby.closed.as_ref().map(|c| &c.waiting),
            Room::Guest(g) => g.closed.as_deref(),
        }
    }

    pub fn chat(&self) -> &[Line] {
        match self {
            Room::Host { lobby, .. } => &lobby.chat,
            Room::Guest(g) => &g.chat,
        }
    }

    /// Who and what, the newest last.
    pub fn said(&self) -> Vec<(String, String)> {
        self.chat().iter().map(|l| (l.from.clone(), l.text.clone())).collect()
    }

    /// Free text is allowed only where the service says so.
    pub fn may_chat(&self) -> bool {
        match self {
            Room::Host { lobby, .. } => lobby.transport.chat_allowed(),
            Room::Guest(g) => g.transport.chat_allowed(),
        }
    }

    pub fn say(&mut self, text: &str) {
        match self {
            Room::Host { lobby, .. } => lobby.say(text),
            Room::Guest(g) => g.say(text),
        }
    }

    /// How every machine is doing, by its number, and whether the host is
    /// looking for something else to play.
    /// When the account of a machine's first person was made; 0: not known. What the service says
    /// here of the host counts more than what the host says of itself.
    pub fn since(&self, m: &Machine) -> i64 {
        let known = match self {
            Room::Guest(g) if m.number == HOST => g.transport.since(Some(g.host)),
            _ => 0,
        };
        if known > 0 { known } else { m.since }
    }

    pub fn stands(&self) -> (Vec<(u32, Stand)>, bool) {
        match self {
            Room::Host { lobby, .. } => (lobby.stands(), lobby.chooses()),
            Room::Guest(g) => (g.stands.clone(), g.host_chooses),
        }
    }

    /// Every frame: how this machine is doing. `chooses` counts for a host.
    pub fn stand(&mut self, own: Stand, chooses: bool) {
        match self {
            Room::Host { lobby, .. } => lobby.stand(own, chooses),
            Room::Guest(g) => g.stand(own),
        }
    }

    /// What people at this machine want for themselves.
    pub fn wish(&mut self, wish: Wish) {
        match self {
            Room::Host { lobby, .. } => lobby.wish(wish),
            Room::Guest(g) => g.wish(wish),
        }
    }

    /// People at this machine who could not begin where they wanted, and why
    /// not, since the last look.
    pub fn refused(&mut self) -> Vec<(u8, No)> {
        std::mem::take(match self {
            Room::Host { lobby, .. } => &mut lobby.refused,
            Room::Guest(g) => &mut g.refused,
        })
    }

    /// The release of somebody else's room.
    pub fn host_release(&self) -> Option<&str> {
        match self {
            Room::Host { .. } => None,
            Room::Guest(g) => g.host_release.as_ref().map(|r| r.version.as_str()),
        }
    }

    pub fn code(&self) -> Option<&str> {
        match self {
            Room::Host { code, .. } => code.as_deref(),
            Room::Guest(_) => None,
        }
    }

    pub fn link(&mut self) -> &mut DynLink {
        match self {
            Room::Host { lobby, .. } => &mut lobby.transport,
            Room::Guest(g) => &mut g.transport,
        }
    }

    /// This machine has time for nothing else until [`Room::loaded`].
    pub(crate) fn load(&mut self) -> Loading {
        match self {
            Room::Host { lobby, .. } => lobby.load(),
            Room::Guest(g) => g.load(),
        }
    }

    pub(crate) fn loaded(&mut self, loading: Loading) {
        match self {
            Room::Host { lobby, .. } => lobby.loaded(loading),
            Room::Guest(g) => g.loaded(loading),
        }
    }

    /// Every frame: hear the others and answer them.
    pub fn tend(mut self) -> Result<Room, Gone> {
        match &mut self {
            Room::Host { lobby, code, .. } => {
                lobby.poll(|t, p| t.peer_name(p));
                // (the map may be another one, or repeated, since the room was opened)
                let (title, watches) = (lobby.setup.title(), lobby.setup.show.is_some());
                let closed = lobby.closed.as_ref().map(|c| &c.waiting);
                let places = match closed {
                    Some(c) => c.lock.teams.iter().map(|t| t.people.len()).sum(),
                    None if watches => online::WATCHERS,
                    None => lobby.setup.places.len(),
                };
                let games = closed.map_or_else(|| lobby.setup.games(), |c| c.games.clone());
                let cheats = !watches && wusel_options::value_in(&lobby.setup.options, "cheats") != 0;
                lobby.transport.shows_replay(watches);
                lobby.transport.allows_cheats(cheats);
                lobby.transport.announce(&title, lobby.setup.rules(), places);
                lobby.transport.plays(&games);
                for e in lobby.transport.take_events() {
                    match e {
                        LinkEvent::Code(c) => {
                            log::info!("lobby: code {}", c.as_deref().unwrap_or("-"));
                            *code = c;
                        }
                        // (they come back to a room that has got another host)
                        LinkEvent::Knock { knock, name, .. } => {
                            log::info!("{name} knocks: admitted");
                            lobby.transport.answer_knock(&knock, true);
                        }
                    }
                }
            }
            Room::Guest(g) => {
                g.poll();
                if let Some(why) = g.kicked.clone() {
                    let why = if why == NO_SEAT { tr!("secret-no-seat") } else { why };
                    return Err(Gone { why, other: g.other.take().map(Box::new) });
                }
                if let Some(token) = g.lobby.as_ref().and_then(|s| s.show.as_ref()).map(|s| s.token) {
                    if !g.host_lost {
                        g.transport.host_back();
                    } else if !g.transport.host_gone() {
                        g.transport.reconnect();
                    } else if g.transport.migrate(token, g.show_turn()) {
                        return self.take_over(token);
                    }
                }
            }
        }
        Ok(self)
    }

    /// The host has gone, and everybody goes on watching with this machine as the host.
    fn take_over(self, token: u64) -> Result<Room, Gone> {
        let Room::Guest(mut g) = self else { return Ok(self) };
        let machines = g.lobby.as_ref().map_or(1, |s| s.machines.len());
        g.transport.host_continuation(token, machines as u32);
        log::info!("the host has gone: this machine goes on as the host");
        let lobby = HostLobby::from_guest(*g).ok_or(Gone { why: tr!("net-host-lost"), other: None })?;
        Ok(Room::Host { lobby: Box::new(lobby), map: None, code: None })
    }

    // ---- a replay that is watched together ----

    /// The replay, once all of it is here.
    pub fn film(&self) -> Option<(Arc<Film>, Shelf)> {
        match self {
            Room::Host { lobby, .. } => lobby.show.as_ref().map(|s| (s.film().clone(), s.shelf.clone())),
            Room::Guest(g) => g.show.as_ref().and_then(|s| Some((s.film.clone()?, s.shelf.clone()))),
        }
    }

    /// The match has begun at the host's and is on its way: how much of it is here, from 0 to 1, and
    /// who is still opening it there (`None`: nobody any more).
    pub fn match_comes(&self) -> Option<(f32, Option<String>)> {
        let Room::Guest(g) = self else { return None };
        let part = g.match_comes()?;
        let host = || {
            let s = g.lobby.as_ref()?;
            let machine = || s.machines.iter().find(|m| m.number == HOST).map(|m| &m.name);
            s.person(HOST, 0).map(|p| &p.name).or_else(machine).cloned()
        };
        Some((part, g.host_loads().then(|| host().unwrap_or_default())))
    }

    /// How much of the replay is here, in percent; `None`: all of it, or there is none.
    pub fn loading(&self) -> Option<u8> {
        if let Room::Guest(g) = self { g.show.as_ref().and_then(|s| s.loading()) } else { None }
    }

    /// The length of a tick is known now, and the clock can run.
    pub fn set_beat(&mut self, beat: Beat) {
        if let Room::Guest(g) = self
            && let Some(show) = &mut g.show
        {
            show.set_beat(beat);
        }
    }

    pub fn clock(&self) -> Option<&Clock> {
        match self {
            Room::Host { lobby, .. } => lobby.show.as_ref().map(|s| &s.clock),
            Room::Guest(g) => g.show.as_ref().and_then(|s| s.clock.as_ref()),
        }
    }

    /// Where it is, and who did the last thing.
    pub fn now(&self) -> Option<Now> {
        match self {
            Room::Host { lobby, .. } => lobby.show.as_ref().map(|s| s.now()),
            Room::Guest(g) => g.show.as_ref().map(|s| s.now),
        }
    }

    /// See `HostLobby::run_show`.
    pub fn run_show(&mut self, ms: f32, mine: Option<u32>) {
        match self {
            Room::Host { lobby, .. } => lobby.run_show(ms, mine),
            Room::Guest(g) => g.run_show(ms, mine),
        }
    }

    /// This machine is allowed to steer.
    pub fn may_steer(&self) -> bool {
        self.is_host() || self.setup().and_then(|s| s.show.as_ref()).is_some_and(|s| !s.host_steers)
    }

    /// A match can go on from the replay. (A host of an older release does not know how.)
    pub fn plays_on(&self) -> bool {
        match self {
            Room::Host { .. } => true,
            Room::Guest(g) => g.host_release.as_ref().is_none_or(|r| r.protocol >= wusel_net::show::PROTOCOL),
        }
    }

    /// One of the people here wants something. False if they may not.
    pub fn ask(&mut self, local: u8, ask: Ask) -> bool {
        let may = self.may_steer();
        match self {
            Room::Host { lobby, .. } => lobby.show.as_mut().is_some_and(|s| s.ask(Who { machine: HOST, local }, ask)),
            Room::Guest(g) => {
                if let Some(show) = g.show.as_mut().filter(|_| may) {
                    show.ask(local, ask);
                }
                may
            }
        }
    }

    /// The state of this tick would help.
    pub fn want(&mut self, tick: u32) {
        if let Room::Guest(g) = self
            && let Some(show) = &mut g.show
        {
            show.want(tick);
        }
    }

    /// Where one of the people here looks.
    pub fn look(&mut self, local: u8, eye: Eye) {
        match self {
            Room::Host { lobby, .. } => lobby.show.iter_mut().for_each(|s| s.look(local, eye)),
            Room::Guest(g) => g.show.iter_mut().for_each(|s| s.look(local, eye)),
        }
    }

    /// Everybody in the room as they watch, this machine's people included.
    pub fn others(&self) -> &[show::Other] {
        match self {
            Room::Host { lobby, .. } => lobby.show.as_ref().map_or(&[], |s| s.others()),
            Room::Guest(g) => g.show.as_ref().map_or(&[], |s| &s.others),
        }
    }

    /// One of the people here points at a place.
    pub fn point(&mut self, point: Point) {
        let point = Point { who: Who { machine: self.machine(), ..point.who }, ..point };
        match self {
            Room::Host { lobby, .. } => lobby.show.iter_mut().for_each(|s| s.point(point)),
            Room::Guest(g) => g.show.iter_mut().for_each(|s| s.point(point)),
        }
    }

    /// What people pointed at since the last look.
    pub fn points(&mut self) -> Vec<Point> {
        match self {
            Room::Host { lobby, .. } => lobby.show.as_mut().map(|s| std::mem::take(&mut s.points)),
            Room::Guest(g) => g.show.as_mut().map(|s| std::mem::take(&mut s.points)),
        }
        .unwrap_or_default()
    }

    pub fn name_of(&self, who: Who) -> Option<&str> {
        let person = self.setup()?.person(who.machine, who.local)?;
        Some(person.name.as_str())
    }
}

/// The match of this room begins, with everybody who has a place in it.
pub(crate) fn begin(lobby: HostLobby<DynLink>, code: Option<String>, game: Match, texture_set: u8) -> Session {
    let (name, identity, again) = (lobby.name(), lobby.transport.identity(), lobby.show.is_some());
    let agreed = lobby.setup.options.clone();
    let mut host = lobby.start(game, texture_set);
    host.set_options(match again {
        true => crate::options::session_rules_again(&host.game),
        false => crate::options::session_rules_as(&host.game, &agreed),
    });
    (host.name, host.identity) = (name, identity);
    host.set_room_code(code);
    Session::Host(Box::new(host))
}

/// Open a room for a replay.
fn show_room(path: &Path, vis: HostVis, people: Vec<Wish>) -> Result<Room> {
    let (recording, of) = replay::read(path)?;
    let (setup, beat, games) = recording.set_up(&crate::platform::own_name())?;
    let mut lobby = online::provider().host_show(setup, vis)?;
    lobby.set_ring(keyring::ring());
    lobby.show(recording.film, recording.shelf, beat, games);
    lobby.change(|s| s.show.iter_mut().for_each(|s| s.of = of.unwrap_or(0)));
    people.into_iter().for_each(|p| lobby.wish(p));
    Ok(Room::Host { lobby: Box::new(lobby), map: None, code: None })
}

/// Open a room where a closed savegame waits for the keys of its teams. Whoever has none of them cannot do that.
fn waiting_room(save: &Path, about: matches::Glance) -> Result<Room> {
    let lock = about.lock.context("it has no lock")?;
    anyhow::ensure!(!keyring::own().of(&lock.id).all().is_empty(), "{}", tr!("secret-not-yours"));
    let header = about.chapter.header;
    owned::check_games(header.games.iter().copied())?;
    let map = setup::Map { game: header.games.first().copied().unwrap_or_default(), name: header.map.clone(), checksum: 0 };
    let setup = Setup::new(map, Vec::new(), &crate::platform::own_name(), files::installed());
    let mut lobby = online::provider().host_closed(save, setup, &header.games)?;
    lobby.set_ring(keyring::ring());
    lobby.reopen(Waiting { lock, map: header.map, games: header.games, seconds: about.note.head.seconds, ..Waiting::default() });
    Ok(Room::Host { lobby: Box::new(lobby), map: None, code: None })
}

/// All teams have put their keys together: the match goes on with everybody who is there.
fn reopened(save: &Path, mut lobby: HostLobby<DynLink>, code: Option<String>) -> Result<(Session, u32)> {
    let bunch = lobby.opened().context("a key is missing")?;
    let loading = lobby.load();
    let read = savegame::load_network_with(save, online::rulebook(true)?, bunch.key().as_ref());
    lobby.loaded(loading);
    let (saved, roster) = read?;
    saved.begins();
    let (name, me, texture_set) = (lobby.name(), lobby.transport.identity(), saved.texture_set);
    let secret = bunch.secret();
    if let (None, Some(key), Some(closed)) = (&secret, bunch.key(), &lobby.closed) {
        // (somebody has seen its end, and had the key itself: it is over, and nothing is secret any more)
        keyring::own().release(&closed.waiting.lock, &key);
    }
    let mut host = lobby.go_on(saved.game, &roster, me.as_deref(), secret);
    host.game.set_crew(saved.crew);
    if saved.desk.again {
        host.set_options(crate::options::session_rules_again(&host.game));
    }
    host.name = name;
    host.set_room_code(code);
    log::info!("{} is open again, for player {}", save.display(), host.player);
    Ok((Session::Host(Box::new(host)), texture_set))
}

/// What a connection in the background ends in.
enum Connected {
    Room(Room),
    /// A room for this closed savegame.
    Waits(Room, PathBuf),
    /// It starts right away: a savegame, a ranked match, watching.
    Started(Session, u32),
    /// A match goes on in this file, from this tick.
    Resumed(Session, u32, Option<(PathBuf, u32)>),
}

/// A network game to host again with its last settings.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HostAgain {
    /// The map (absolute, or a random map's name).
    pub map: Option<PathBuf>,
    /// Per seat: team, computer player.
    pub seats: Vec<(u8, Option<Computer>)>,
    /// Start resources 1..3.
    pub resources: u8,
    /// The host's tribe.
    pub tribe: Option<u8>,
    /// Humans in the last match (the lobby starts by itself once they are in).
    pub humans: usize,
    /// The running match saved when it was left.
    pub save: Option<PathBuf>,
}

/// What has happened since the last look.
pub enum News {
    /// The room is open, or this machine is in it.
    Opened,
    /// The match begins; the texture set is that of Settlers IV.
    Started(Session, u32),
    Seeking(RankedStatus),
    /// Ready to read.
    Failed(String),
    /// The host does not want this machine.
    Kicked(String),
    /// The match needs another release than this one.
    Other(Box<Other>),
}

#[derive(Default)]
pub struct Rooms {
    pub room: Option<Room>,
    /// Hosting or joining on a background thread: signing in to a service and
    /// opening a room can take many seconds, and the window must not wait for
    /// it (Android ends an app that does).
    connecting: Option<Receiver<Result<Connected>>>,
    /// Ranked search in progress: how to stop it, and how it goes.
    ranked: Option<(Arc<AtomicBool>, Receiver<RankedStatus>)>,
    /// Hosting again with the last settings, applied once the room is open;
    /// then it starts by itself when everybody is in, unless `auto_wait` (the
    /// platform starts it).
    again: Option<(HostAgain, bool)>,
    pub auto_wait: bool,
    /// The closed savegame that this machine has opened the room for.
    waits: Option<PathBuf>,
}

impl Rooms {
    pub fn busy(&self) -> bool {
        self.connecting.is_some()
    }

    /// The link of the room this machine hosts.
    pub fn hosted_link(&self) -> Option<&DynLink> {
        match self.room.as_ref()? {
            Room::Host { lobby, .. } => Some(&lobby.transport),
            Room::Guest(_) => None,
        }
    }

    pub fn seeking(&self) -> bool {
        self.ranked.is_some()
    }

    /// Something was begun in the background.
    fn connect(&mut self, f: impl FnOnce() -> Result<Connected> + Send + 'static) -> Result<()> {
        if self.connecting.is_some() {
            return Ok(());
        }
        let (tx, rx) = mpsc::channel();
        std::thread::Builder::new().name("net-connect".into()).spawn(move || {
            let _ = tx.send(f());
        })?;
        self.connecting = Some(rx);
        Ok(())
    }

    /// Open a room for `map`. `begin`: what to change in the set-up the map
    /// gives, such as the match somebody has arranged already.
    pub fn host(&mut self, map: &Path, vis: HostVis, begin: impl FnOnce(&mut Setup) + Send + 'static) -> Result<()> {
        let map = map.to_path_buf();
        self.connect(move || {
            let (mut lobby, map) = online::provider().host_lobby(&map, vis)?;
            lobby.set_ring(keyring::ring());
            lobby.change(begin);
            Ok(Connected::Room(Room::Host { lobby: Box::new(lobby), map: Some(map), code: None }))
        })
    }

    /// Watch a replay with these people at this screen, and others can come and watch, too.
    pub fn host_show(&mut self, replay: &Path, vis: HostVis, people: Vec<Wish>) -> Result<()> {
        let replay = replay.to_path_buf();
        self.connect(move || Ok(Connected::Room(show_room(&replay, vis, people)?)))
    }

    pub fn join(&mut self, target: Target) -> Result<()> {
        self.connect(move || {
            let mut g = online::provider().join_lobby(&target, online::rulebook(true)?)?;
            g.set_ring(keyring::ring());
            Ok(Connected::Room(Room::Guest(Box::new(g))))
        })
    }

    pub fn watch(&mut self, target: Target) -> Result<()> {
        self.connect(move || {
            let (session, ts) = online::provider().spectate(&target)?;
            Ok(Connected::Started(session, ts))
        })
    }

    /// A saved network game. That of a secret match waits first until somebody of each team is there.
    pub fn host_save(&mut self, save: &Path) -> Result<()> {
        let save = save.to_path_buf();
        self.connect(move || {
            if let Some(about) = matches::glance(&save).filter(|a| a.closed) {
                return Ok(Connected::Waits(waiting_room(&save, about)?, save));
            }
            let (session, ts) = online::provider().host_resume(&save, online::rulebook(true)?)?;
            Ok(Connected::Resumed(session, ts, matches::take_next()))
        })
    }

    /// Look for a ranked match.
    pub fn seek(&mut self) -> Result<()> {
        if self.connecting.is_some() {
            return Ok(());
        }
        let cancel = Arc::new(AtomicBool::new(false));
        let (tx, rx) = mpsc::channel();
        let c = cancel.clone();
        self.connect(move || {
            let (session, ts) = online::provider().ranked(online::rulebook(true)?, c, tx)?;
            Ok(Connected::Started(session, ts))
        })?;
        self.ranked = Some((cancel, rx));
        Ok(())
    }

    /// Stop looking; the end of it comes as news.
    pub fn stop_seeking(&mut self) {
        if let Some((cancel, _)) = &self.ranked {
            cancel.store(true, Ordering::Relaxed);
        }
    }

    /// Leave the room, or close it. A connection that is still being made
    /// comes to nothing.
    pub fn leave(&mut self) {
        self.stop_seeking();
        *self = Self { auto_wait: self.auto_wait, ..Default::default() };
    }

    /// Host the platform's last network game again (`Platform::host_again`):
    /// the one left running (its save), else a room with its settings
    /// (computer players included) that starts once the players are in.
    /// False when there is none.
    pub fn host_again(&mut self, vis: HostVis) -> Result<bool> {
        let Some(o) = crate::platform::get().host_again() else { return Ok(false) };
        if let Some(save) = &o.save {
            log::info!("hosting {} again", save.display());
            self.host_save(save)?;
            return Ok(true);
        }
        let Some(map) = o.map.clone() else { return Ok(false) };
        log::info!("hosting {} with the last settings", map.display());
        self.host(&map, vis, |_| {})?;
        self.again = Some((o, false));
        Ok(true)
    }

    /// The room hosted again: the last settings once, then start when the
    /// humans of last time are in (or on `start_now`).
    fn again(&mut self, start_now: bool) -> Option<News> {
        let Some(Room::Host { lobby, .. }) = self.room.as_mut() else { return None };
        let (o, applied) = self.again.as_mut()?;
        if !*applied {
            *applied = true;
            lobby.change(|s| {
                for (player, (team, computer)) in (1..).zip(&o.seats) {
                    if let Some(p) = s.place_mut(player) {
                        p.team = (*team).max(1);
                    }
                    if s.place(player).is_some() && s.at(player).next().is_none() {
                        s.set_computer(player, computer.clone());
                    }
                }
                s.goods = o.resources;
            });
            if let Some(number) = o.tribe {
                lobby.wish(Wish::Tribe { local: 0, tribe: Some(Tribe { game: GameId::S4, number }) });
            }
        }
        let s = &lobby.setup;
        let players = || (1..).zip(&s.places).filter(|(_, p)| !p.closed);
        let humans = players().filter(|(n, _)| s.at(*n).next().is_some()).count();
        let open = players().any(|(n, _)| !s.taken(n));
        let all_in = humans >= o.humans.max(2) || (!open && humans >= 2);
        if !(start_now || (all_in && !self.auto_wait)) {
            return None;
        }
        self.again = None;
        log::info!("starting the match ({humans} players)");
        Some(match self.start() {
            Ok((session, ts)) => News::Started(session, ts),
            Err(e) => News::Failed(format!("{e:#}")),
        })
    }

    /// Start the room hosted again now (`auto_wait`).
    pub fn start_again(&mut self) -> Option<News> {
        self.auto_wait = false;
        self.again(true)
    }

    /// The host begins the match as it is arranged.
    pub fn start(&mut self) -> Result<(Session, u32)> {
        if let Some(Room::Host { lobby, .. }) = &self.room {
            let missing = missing_files(&lobby.setup);
            anyhow::ensure!(missing.is_empty(), "{}", missing.join(", "));
            anyhow::ensure!(lobby.fits(), "{}", tr!("lobby-wants-rules"));
        }
        let Some(Room::Host { .. }) = &self.room else { anyhow::bail!("not hosting") };
        let Some(Room::Host { mut lobby, map, code }) = self.room.take() else { unreachable!() };
        let s = &lobby.setup;
        let teams: Vec<(u8, Option<Computer>)> = s.places.iter().map(|p| (p.team, p.computer.clone())).collect();
        let humans = s.players().iter().filter(|&&p| s.at(p).next().is_some()).count();
        let tribe = s.places.first().and_then(|p| p.tribe).map_or(0, |t| t.number);
        let map = map.context("no map")?;
        crate::platform::get().network_game(&map.path, &teams, s.goods, tribe, humans);
        let loading = lobby.load();
        let game: Result<Match> = map.begin(&lobby.setup);
        lobby.loaded(loading);
        let (game, texture_set) = (game?, map.texture_set());
        Ok((begin(*lobby, code, game, texture_set), texture_set as u32))
    }

    /// The connection in the background, if it has come to an end.
    fn connected(&mut self) -> Option<News> {
        let r = match self.connecting.as_ref()?.try_recv() {
            Ok(r) => r,
            Err(TryRecvError::Empty) => return None,
            Err(TryRecvError::Disconnected) => Err(anyhow::anyhow!("connecting failed")),
        };
        self.connecting = None;
        self.ranked = None;
        Some(match r {
            // (whoever opens a room for a replay watches it from now on)
            Ok(Connected::Room(room)) if room.film().is_some() => watching(room),
            Ok(Connected::Room(room)) => {
                self.room = Some(room);
                News::Opened
            }
            Ok(Connected::Waits(room, save)) => {
                (self.room, self.waits) = (Some(room), Some(save));
                News::Opened
            }
            Ok(Connected::Started(session, ts)) => News::Started(session, ts),
            Ok(Connected::Resumed(session, ts, from)) => {
                // (each thread has its own, and the match is played on this one)
                let (file, tick) = from.unzip();
                matches::goes_on(file, tick.unwrap_or_default());
                News::Started(session, ts)
            }
            Err(e) => {
                log::warn!("{e:#}");
                self.again = None;
                match e.downcast::<Other>() {
                    Ok(other) => News::Other(Box::new(other)),
                    Err(e) => News::Failed(format!("{e:#}")),
                }
            }
        })
    }

    /// Every frame. After [`News::Started`] there is no room any more.
    pub fn poll(&mut self) -> Option<News> {
        if let Some((_, rx)) = &self.ranked
            && let Some(last) = rx.try_iter().last()
        {
            return Some(News::Seeking(last));
        }
        if let Some(news) = self.connected() {
            return Some(news);
        }
        match self.room.take()?.tend() {
            Ok(room) => self.room = Some(room),
            Err(Gone { why, other }) => return Some(other.map_or(News::Kicked(why), News::Other)),
        }
        match self.room.as_mut()? {
            Room::Host { lobby, .. } if lobby.closed.is_some() => {
                lobby.opened()?;
                let (Some(Room::Host { lobby, code, .. }), Some(save)) = (self.room.take(), self.waits.take()) else { return None };
                Some(match reopened(&save, *lobby, code) {
                    Ok((session, ts)) => News::Started(session, ts),
                    Err(e) => News::Failed(format!("{e:#}")),
                })
            }
            Room::Host { .. } => self.again(false),
            Room::Guest(g) => {
                g.run_show(0.0, None);
                online::fit_rules(g);
                if let Some(Err(e)) = g.closed.as_ref().map(|c| owned::check_games(c.games.iter().copied())) {
                    self.room = None;
                    return Some(News::Failed(format!("{e:#}")));
                }
                if let Some(show) = &g.show {
                    if show.broken {
                        self.room = None;
                        return Some(News::Failed(tr!("show-broken")));
                    }
                    let games = g.lobby.as_ref().map(Setup::games).unwrap_or_default();
                    if let Some(game) = games.iter().find(|&&game| wusel_match::files::folder(game).is_none()) {
                        let why = tr!("show-missing-files", game = game.title());
                        self.room = None;
                        return Some(News::Failed(why));
                    }
                    show.film.as_ref()?;
                    // (it shows what a match that still goes on hides from its players)
                    let of = g.lobby.as_ref().and_then(|s| s.show.as_ref()).map_or(0, |s| s.of);
                    if of != 0 && secret::own().is_played(of) {
                        self.room = None;
                        return Some(News::Failed(tr!("replay-still-here")));
                    }
                    secret::own().remember(of);
                    return self.room.take().map(watching);
                }
                g.game.as_ref()?;
                // (who takes part is told right after it)
                let token = g.roster.as_ref()?.token;
                if g.players.iter().any(|p| *p > 0) && secret::own().has_seen(token) {
                    self.room = None;
                    return Some(News::Failed(tr!("replay-was-watched")));
                }
                let ts = g.texture_set as u32;
                let Some(Room::Guest(g)) = self.room.take() else { return None };
                Some(News::Started(Session::Guest(g), ts))
            }
        }
    }
}

/// All of the replay is here.
fn watching(room: Room) -> News {
    match Viewer::together(room) {
        Ok(v) => {
            let ts = v.texture_set;
            News::Started(Session::Replay(Box::new(v)), ts)
        }
        Err(e) => News::Failed(format!("{e:#}")),
    }
}

/// Whose files are missing for this match, ready to read.
pub fn missing_files(s: &Setup) -> Vec<String> {
    let line = |p: Problem| match p {
        Problem::Files { machine, game } => {
            let m = s.machines.iter().find(|m| m.number == machine)?;
            Some(tr!("lobby-missing-files", name = m.name.as_str(), game = game.title()))
        }
        Problem::Release { machine, .. } | Problem::Scripts { machine } => {
            let m = s.machines.iter().find(|m| m.number == machine)?;
            Some(tr!("lobby-other-release", name = m.name.as_str(), version = m.release.as_str()))
        }
        _ => None,
    };
    s.problems().into_iter().filter_map(line).collect()
}
