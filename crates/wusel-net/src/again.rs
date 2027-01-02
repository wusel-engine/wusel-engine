// SPDX-License-Identifier: GPL-3.0-or-later

//! From a replay that people watch together ([`crate::show`]) into a match, and back to the replay.
//!
//! 1. Everybody chooses one of the settlements as they are at this moment
//!    ([`HostLobby::take_over`], `Setup::take_over`).
//! 2. When all are ready ([`HostLobby::all_ready`]), or sooner if the host wants to
//!    (`Setup::seat_everybody`), the host makes the match with `Setup::go_on` and starts it as usual. It stands still until all have it, and
//!    until somebody has come for every open settlement; then it counts down ([`COUNTDOWN`]).
//! 3. The match keeps the room ([`Room`]), and the guests their part of it, so that the host can go
//!    back to the replay with all who are there then ([`Host::back_to_replay`]). A guest who goes
//!    on as the host can do it, too.

use crate::loading::PATIENCE;
use crate::lobby::{HOST, HostLobby};
use crate::lockstep::{Guest, GuestSession, Host};
use crate::msg::Msg;
use crate::release::Release;
use crate::show;
use crate::transport::{PeerId, Transport};
use std::collections::BTreeMap;
use std::time::{Duration, Instant};
use wusel_match::Match;
use wusel_match::setup::{Device, Keeper, Setup, Wish};

/// Everybody has a moment to look around before the match goes on.
pub const COUNTDOWN: Duration = Duration::from_secs(3);

/// What a match that has begun in a replay keeps of the room.
pub struct Room {
    pub show: Box<show::Host>,
    /// As everybody chose; `Setup::show` tells from which moment on it is played.
    pub setup: Setup,
    guests: BTreeMap<PeerId, u32>,
    next_machine: u32,
    releases: BTreeMap<u32, Release>,
}

impl Room {
    /// The host is gone, and this machine goes on as the host of the match.
    pub(crate) fn of_guest(show: Option<Box<show::Guest>>, setup: Option<Setup>, own: u32) -> Option<Room> {
        let show = show::Host::from_guest(*show?)?;
        let setup = alone(setup?, own);
        Some(Room { show: Box::new(show), setup, guests: BTreeMap::new(), next_machine: HOST + 1, releases: BTreeMap::new() })
    }

    /// The moment of the replay.
    pub fn from(&self) -> u32 {
        self.setup.show.as_ref().and_then(|s| s.from).unwrap_or(0)
    }
}

/// The machine `own` becomes the host; the others come again as new guests.
pub(crate) fn alone(mut setup: Setup, own: u32) -> Setup {
    setup.people.retain(|p| p.machine == own);
    setup.machines.retain(|m| m.number == own);
    setup.people.iter_mut().for_each(|p| p.machine = HOST);
    setup.machines.iter_mut().for_each(|m| m.number = HOST);
    setup
}

/// A match that stands still until everybody can begin.
#[derive(Debug)]
pub(crate) struct Start {
    /// Nobody waits longer for those who have not got it.
    deadline: Instant,
    /// It counts down.
    at: Option<Instant>,
}

impl Start {
    pub fn new() -> Start {
        Start { deadline: Instant::now() + PATIENCE, at: None }
    }
}

impl<T: Transport> HostLobby<T> {
    /// Everybody chooses a settlement to play on with; `m` is the replay at the moment where it
    /// stands (and stays until this is over).
    pub fn take_over(&mut self, m: &Match) {
        self.setup.take_over(m, self.last.as_deref());
        if let Some(show) = &mut self.show {
            show.hold(true);
        }
        self.publish();
    }

    /// Back to watching.
    pub fn take_nothing(&mut self) {
        self.setup.take_nothing();
        if let Some(show) = &mut self.show {
            show.hold(false);
        }
        self.publish();
    }

    /// Everybody can begin.
    pub fn all_ready(&self) -> bool {
        self.setup.show.as_ref().is_some_and(|s| s.from.is_some()) && self.setup.all_ready()
    }

    /// The match has begun in a replay: it keeps the room.
    pub(crate) fn keep(room: Room, host: &mut Host<T>) {
        let players = 1..=room.setup.places.len() as u8;
        let open: Vec<u8> = players.filter(|p| room.setup.keeper(*p) == Keeper::Open).collect();
        host.open_seats = open.len();
        host.waiting_for_seats = !open.is_empty();
        host.free_slots = open.into_iter().rev().collect();
        // (everybody who came with it is told so with the next message)
        host.set_paused(true, host.player);
        host.starts = Some(Start::new());
        host.room = Some(Box::new(room));
    }

    pub(crate) fn room(show: Box<show::Host>, lobby: Setup, guests: BTreeMap<PeerId, u32>, next_machine: u32, releases: BTreeMap<u32, Release>) -> Room {
        Room { show, setup: lobby, guests, next_machine, releases }
    }
}

impl<T: Transport> Host<T> {
    /// How long it still takes until the match goes on; `None`: it does, or it waits for somebody.
    pub fn begins_in(&self) -> Option<Duration> {
        self.starts.as_ref()?.at.map(|at| at.saturating_duration_since(Instant::now()))
    }

    /// With every look at the network.
    pub(crate) fn tend_start(&mut self) {
        let Some(start) = &mut self.starts else { return };
        let now = Instant::now();
        let all = now >= start.deadline || self.guests.values().all(Guest::can_begin);
        match start.at {
            _ if self.waiting_for_seats => {}
            // (somebody has got it, and is opening it only now)
            _ if !all => start.at = None,
            Some(at) if now >= at => {
                let me = self.player;
                self.set_paused(false, me);
            }
            Some(_) => {}
            None => {
                start.at = Some(now + COUNTDOWN);
                self.broadcast(&Msg::Begins { ms: COUNTDOWN.as_millis() as u16 });
            }
        }
    }

    /// Everybody who is here now watches the replay again, at the moment from which this match went
    /// on. `None`: it did not begin in one.
    pub fn back_to_replay(self) -> Option<HostLobby<T>> {
        let Room { mut show, mut setup, guests, mut next_machine, mut releases } = *self.room?;
        let last = setup.clone();
        let from = setup.show.as_ref().and_then(|s| s.from).unwrap_or(0);
        let mut here = BTreeMap::new();
        for (peer, machine) in guests {
            if self.guests.contains_key(&peer) {
                here.insert(peer, machine);
            } else {
                setup.remove_machine(machine);
                show.left(machine);
                releases.remove(&machine);
            }
        }
        for peer in self.guests.keys() {
            if !here.contains_key(peer) {
                let known = self.guests.get(peer).and_then(|g| self.names.get(&g.player())).cloned();
                let name = self.transport.peer_name(*peer).filter(|n| !n.trim().is_empty()).or(known).unwrap_or_else(|| format!("player {peer}"));
                setup.add_machine(next_machine, &name);
                setup.apply(next_machine, Wish::Join { local: 0, name, device: Device::default() });
                here.insert(*peer, next_machine);
                next_machine += 1;
            }
        }
        setup.take_nothing();
        show.back_to(from, &here.values().copied().collect());
        let mut lobby = HostLobby::new(self.transport, setup);
        (lobby.release, lobby.show, lobby.last) = (self.release, Some(show), Some(Box::new(last)));
        (lobby.early, lobby.exchange) = (self.early, self.secrecy.exchange);
        lobby.come_back(here, next_machine, releases);
        Some(lobby)
    }
}

impl<T: Transport> GuestSession<T> {
    /// See [`Host::begins_in`].
    pub fn begins_in(&self) -> Option<Duration> {
        self.begins.map(|at| at.saturating_duration_since(Instant::now()))
    }

    /// The host has gone back to the replay ([`GuestSession::over`]), and so does this machine: the
    /// match is gone.
    pub fn back_to_replay(&mut self) {
        (self.over, self.game, self.roster, self.options) = (false, None, None, None);
        (self.member, self.paused, self.begins) = (0, 0, None);
        self.names.clear();
        self.nobody_loads();
        self.forget_ticks();
        if let Some(show) = &mut self.show {
            show.reconnected();
        }
    }
}
