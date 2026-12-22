//! Before the match: the host arranges a [`Setup`] with everybody who comes
//! in, then starts, and all machines begin at tick 0.

use crate::lockstep::Host;
use crate::msg::{Joiner, Msg, PROTOCOL, frames};
use crate::transport::{NetEvent, PeerId, Transport};
use std::collections::BTreeMap;
use wusel_match::Match;
use wusel_match::setup::{Device, Setup, Wish};

/// Number of the host's own machine in the setup.
pub const HOST: u32 = 0;

pub struct HostLobby<T: Transport> {
    pub transport: T,
    /// Change it through the methods here, or call [`HostLobby::publish`]
    /// afterwards.
    pub setup: Setup,
    /// The setup's machine number of every peer.
    guests: BTreeMap<PeerId, u32>,
    next_machine: u32,
    joiner: Joiner,
    pub chat: Vec<(String, String)>,
    /// Guests may stay without a place and watch.
    pub watching: bool,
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
            setup,
            guests: BTreeMap::new(),
            next_machine: HOST + 1,
            joiner: Joiner::default(),
            chat: Vec::new(),
            watching: false,
        }
    }

    /// The name of the host's first person.
    pub fn name(&self) -> String {
        self.setup.person(HOST, 0).map(|p| p.name.clone()).unwrap_or_default()
    }

    /// Something the people at the host's machine want.
    pub fn wish(&mut self, wish: Wish) {
        if self.setup.apply(HOST, wish) {
            self.publish();
        }
    }

    /// Change the setup as the host may, and tell everybody.
    pub fn change(&mut self, f: impl FnOnce(&mut Setup)) {
        f(&mut self.setup);
        self.publish();
    }

    fn send(&mut self, peer: PeerId, m: &Msg) {
        for f in frames(m) {
            self.transport.send(peer, true, &f);
        }
    }

    fn broadcast(&mut self, m: &Msg) {
        for peer in self.guests.keys().copied().collect::<Vec<_>>() {
            self.send(peer, m);
        }
    }

    /// Tell everybody the setup as it is now.
    pub fn publish(&mut self) {
        for (peer, machine) in self.guests.clone() {
            self.send(peer, &Msg::Lobby { machine, setup: self.setup.clone() });
        }
    }

    pub fn say(&mut self, text: &str) {
        if !self.transport.chat_allowed() {
            return;
        }
        let from = self.name();
        self.chat.push((from.clone(), text.to_string()));
        self.broadcast(&Msg::Chat { from, text: text.to_string() });
    }

    /// Handle traffic; `name_of` gives a peer's display name.
    pub fn poll(&mut self, name_of: impl Fn(&T, PeerId) -> Option<String>) {
        for ev in self.transport.poll() {
            match ev {
                NetEvent::PeerJoined(peer) => {
                    let name = name_of(&self.transport, peer).unwrap_or_else(|| format!("player {peer}"));
                    let machine = self.next_machine;
                    self.setup.add_machine(machine, &name);
                    self.setup.apply(machine, Wish::Join { local: 0, name, device: Device::default() });
                    if !self.watching && self.setup.players_of(machine) == [0] {
                        self.setup.remove_machine(machine);
                        self.send(peer, &Msg::Kicked { reason: "the game is full".into() });
                        continue;
                    }
                    self.next_machine += 1;
                    self.guests.insert(peer, machine);
                    self.publish();
                }
                NetEvent::PeerLeft(peer) => {
                    self.joiner.forget(peer);
                    if let Some(machine) = self.guests.remove(&peer) {
                        self.setup.remove_machine(machine);
                        self.publish();
                    }
                }
                NetEvent::Data { peer, data } => {
                    let Some(&machine) = self.guests.get(&peer) else { continue };
                    match self.joiner.push(peer, &data) {
                        Some(Msg::Hello { protocol, .. }) if protocol != PROTOCOL => {
                            let reason = format!("protocol {protocol} != {PROTOCOL}");
                            self.send(peer, &Msg::Kicked { reason });
                        }
                        Some(Msg::Wish(w)) => {
                            let w = self.checked(machine, w);
                            if self.setup.apply(machine, w) {
                                self.publish();
                            }
                        }
                        Some(Msg::Chat { text, .. }) if self.transport.chat_allowed() => {
                            let from = self.setup.person(machine, 0).map(|p| p.name.clone()).unwrap_or_default();
                            self.chat.push((from.clone(), text.clone()));
                            self.broadcast(&Msg::Chat { from, text });
                        }
                        _ => {}
                    }
                }
            }
        }
    }

    /// The first person of a machine has the name its connection gave it.
    /// Where free text is not allowed, the others are numbered.
    fn checked(&self, machine: u32, wish: Wish) -> Wish {
        match wish {
            Wish::Join { local, name, device } => {
                let own = || self.setup.machines.iter().find(|m| m.number == machine).map(|m| m.name.clone()).unwrap_or_default();
                let name = match local {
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
    /// numbers and the initial state.
    pub fn start(self, game: impl Into<Match>, texture_set: u8) -> Host<T> {
        let players = self.setup.players_of(HOST);
        let mut host = Host::with_players(self.transport, game, players, Vec::new());
        host.texture_set = texture_set;
        host.archon = self.setup.shared;
        for (peer, machine) in self.guests {
            let players = self.setup.players_of(machine);
            if players.iter().any(|&p| p > 0) {
                host.add_guest(peer, players);
            } else {
                host.refuse(peer, "no place in the match");
            }
        }
        host
    }
}
