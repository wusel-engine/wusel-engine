// SPDX-License-Identifier: GPL-3.0-or-later

//! Getting together with others, without any picture of it: open a room, join
//! one, watch, look for a ranked match, host a savegame or the last match
//! again. The menus show what is here and say what people want.

use crate::online::{self, HostMap, HostVis, RankedStatus, Target};
use crate::session::Session;
use anyhow::Result;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError};
use std::sync::{Arc, mpsc};
use wusel_match::ai::Computer;
use wusel_match::setup::{Problem, Setup, Tribe, Wish};
use wusel_match::starts::No;
use wusel_match::{GameId, Match};
use wusel_net::lobby::HostLobby;
use wusel_net::lockstep::{GuestSession, Line};
use wusel_net::msg::Stand;
use wusel_net::release::Other;
use wusel_net::transport::{DynLink, LinkEvent, Transport};

/// A match that people are arranging.
pub enum Room {
    Host { lobby: Box<HostLobby<DynLink>>, map: HostMap, code: Option<String> },
    Guest(Box<GuestSession<DynLink>>),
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
}

/// What a connection in the background ends in.
enum Connected {
    Room(Room),
    /// It starts right away: a savegame, a ranked match, watching.
    Started(Session, u32),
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
            lobby.change(begin);
            Ok(Connected::Room(Room::Host { lobby: Box::new(lobby), map, code: None }))
        })
    }

    pub fn join(&mut self, target: Target) -> Result<()> {
        self.connect(move || {
            let g = online::provider().join_lobby(&target, online::rulebook(true)?)?;
            Ok(Connected::Room(Room::Guest(Box::new(g))))
        })
    }

    pub fn watch(&mut self, target: Target) -> Result<()> {
        self.connect(move || {
            let (session, ts) = online::provider().spectate(&target)?;
            Ok(Connected::Started(session, ts))
        })
    }

    /// A saved network game.
    pub fn host_save(&mut self, save: &Path) -> Result<()> {
        let save = save.to_path_buf();
        self.connect(move || {
            let (session, ts) = online::provider().host_resume(&save, online::rulebook(true)?)?;
            Ok(Connected::Started(session, ts))
        })
    }

    /// Play on from a replay with players who join online: the game starts
    /// paused until they are in.
    pub fn host_replay(&mut self, r: crate::replay::Resumed) -> Result<()> {
        self.connect(move || {
            let (session, ts) = online::provider().host_replay(r)?;
            Ok(Connected::Started(session, ts))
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
        let Some(Room::Host { lobby, map, code }) = self.room.take() else { unreachable!() };
        let s = &lobby.setup;
        let teams: Vec<(u8, Option<Computer>)> = s.places.iter().map(|p| (p.team, p.computer.clone())).collect();
        let humans = s.players().iter().filter(|&&p| s.at(p).next().is_some()).count();
        let tribe = s.places.first().and_then(|p| p.tribe).map_or(0, |t| t.number);
        crate::platform::get().network_game(&map.path, &teams, s.goods, tribe, humans);
        let game: Match = map.begin(s)?;
        let texture_set = map.texture_set();
        let name = lobby.name();
        let identity = lobby.transport.identity();
        let mut host = lobby.start(game, texture_set);
        host.set_options(crate::options::session_rules(&host.game));
        host.name = name;
        host.identity = identity;
        host.set_room_code(code);
        Ok((Session::Host(Box::new(host)), texture_set as u32))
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
            Ok(Connected::Room(room)) => {
                self.room = Some(room);
                News::Opened
            }
            Ok(Connected::Started(session, ts)) => News::Started(session, ts),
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
        match self.room.as_mut()? {
            Room::Host { lobby, code, .. } => {
                lobby.poll(|t, p| t.peer_name(p));
                // (the map may be another one, or repeated, since the room was opened)
                let (title, places) = (lobby.setup.title(), lobby.setup.places.len());
                lobby.transport.announce(&title, lobby.setup.rules(), places);
                lobby.transport.plays(&lobby.setup.games());
                for e in lobby.transport.take_events() {
                    if let LinkEvent::Code(c) = e {
                        log::info!("lobby: code {}", c.as_deref().unwrap_or("-"));
                        *code = c;
                    }
                }
                self.again(false)
            }
            Room::Guest(g) => {
                g.poll();
                // a campaign mission is played with the original rules
                let campaign = g.lobby.as_ref().is_some_and(|l| l.campaign);
                if campaign != g.single_player_rules
                    && let Some(data) = wusel_formats::install::find()
                {
                    match wusel_game::rules::Rules::load(&data, !campaign) {
                        Ok(r) => g.set_rules(Arc::new(r)),
                        Err(e) => log::warn!("rules: {e:#}"),
                    }
                }
                if let Some(why) = g.kicked.clone() {
                    let other = g.other.take();
                    self.room = None;
                    return Some(other.map_or(News::Kicked(why), |o| News::Other(Box::new(o))));
                }
                g.game.as_ref()?;
                let ts = g.texture_set as u32;
                let Some(Room::Guest(g)) = self.room.take() else { return None };
                Some(News::Started(Session::Guest(g), ts))
            }
        }
    }
}

/// Whose files are missing for this match, ready to read.
pub fn missing_files(s: &Setup) -> Vec<String> {
    let line = |p: Problem| match p {
        Problem::Files { machine, game } => {
            let m = s.machines.iter().find(|m| m.number == machine)?;
            Some(tr!("lobby-missing-files", name = m.name.as_str(), game = game.title()))
        }
        Problem::Release { machine, .. } => {
            let m = s.machines.iter().find(|m| m.number == machine)?;
            Some(tr!("lobby-other-release", name = m.name.as_str(), version = m.release.as_str()))
        }
        _ => None,
    };
    s.problems().into_iter().filter_map(line).collect()
}
