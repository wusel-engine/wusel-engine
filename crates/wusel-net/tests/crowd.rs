// SPDX-License-Identifier: GPL-3.0-or-later

//! A hundred machines in one game, on a small land that needs no files: what the host has to send.

use std::cell::RefCell;
use std::rc::Rc;
use wusel_match::ai::Computer;
use wusel_match::setup::{Device, Map, Setup, Wish};
use wusel_match::{GameId, Match, Rulebook};
use wusel_net::lobby::HostLobby;
use wusel_net::lockstep::{GuestSession, Host};
use wusel_net::transport::loopback::{Endpoint, Hub};
use wusel_net::transport::{NetEvent, PeerId, Transport};
use wusel_s2::commands::Command;
use wusel_s2::data::Nation;
use wusel_s2::geometry::{Pt, Size};

const GUESTS: u32 = 100;

/// What goes out with every datagram: the headers of the transport, UDP and IP.
const AROUND: usize = 67;

/// Counts datagrams and bytes that are sent.
struct Counted {
    end: Endpoint,
    sent: Rc<RefCell<(usize, usize)>>,
}

impl Transport for Counted {
    fn send(&mut self, peer: PeerId, reliable: bool, data: &[u8]) {
        let mut s = self.sent.borrow_mut();
        *s = (s.0 + 1, s.1 + data.len() + AROUND);
        self.end.send(peer, reliable, data);
    }
    fn poll(&mut self) -> Vec<NetEvent> {
        self.end.poll()
    }
    fn rtt_ms(&self, peer: PeerId) -> Option<u32> {
        self.end.rtt_ms(peer)
    }
    fn peer_identity(&self, peer: PeerId) -> Option<String> {
        self.end.peer_identity(peer)
    }
    fn real_time(&self) -> bool {
        self.end.real_time()
    }
}

fn identity(n: u32) -> String {
    format!("{:016x}{:016x}", u64::from(n).wrapping_mul(0x9e37_79b9_7f4a_7c15), u64::from(n).wrapping_mul(0xbf58_476d_1ce4_e5b9))
}

/// Everybody comes at the same time, sits down, takes a team and is ready; the host fills the
/// other places.
#[test]
fn a_hundred_arrange_a_match() {
    let places = 2 * GUESTS as usize;
    let map = Map { game: GameId::S2, name: "Meadow".into(), checksum: 0 };
    let mut setup = Setup::new(map, vec![None; places], "Host", vec![GameId::S2]);
    setup.starts.kind = wusel_match::starts::Kind::Free;
    let hub = Hub::new(20);
    let sent = Rc::new(RefCell::new((0, 0)));
    let mut host = HostLobby::new(Counted { end: Endpoint { id: 1, hub: hub.clone() }, sent: sent.clone() }, setup);
    let mut guests = Vec::new();
    for n in 0..GUESTS {
        hub.borrow_mut().join_as(1, 2 + n, &identity(n));
        guests.push(GuestSession::new(Endpoint { id: 2 + n, hub: hub.clone() }, 1, "test", Rulebook::default()));
    }
    let began = std::time::Instant::now();
    let mut ms = 0;
    let done = |h: &HostLobby<Counted>| h.setup.people.len() == GUESTS as usize + 1 && h.setup.people.iter().filter(|p| p.ready).count() == GUESTS as usize;
    while !(done(&host) && guests.iter().all(|g| g.lobby.as_ref() == Some(&host.setup))) {
        assert!(began.elapsed().as_secs() < 60, "{} people, {} ready", host.setup.people.len(), host.setup.people.iter().filter(|p| p.ready).count());
        hub.borrow_mut().advance(20);
        host.poll(|_, peer| Some(format!("Guest {peer}")));
        for (n, g) in guests.iter_mut().enumerate() {
            g.poll();
            match ms / 20 {
                5 => g.wish(Wish::Team { local: 0, team: 1 + n as u8 % 4 }),
                10 => g.wish(Wish::Join { local: 0, name: "again".into(), device: Device::Mouse }),
                15 => g.wish(Wish::Ready { local: 0, on: true }),
                _ => {}
            }
        }
        if ms == 200 {
            host.change(|s| _ = s.set_computer(places as u8, Some(Computer::new("aijh", 2))));
        }
        ms += 20;
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let (datagrams, bytes) = *sent.borrow();
    println!("lobby: {GUESTS} guests, {places} places: {datagrams} datagrams, {:.0} KB for each guest", bytes as f32 / 1000.0 / GUESTS as f32);
    // told once for everything each of them did, that would be more than 1000 KB for each
    assert!(bytes < 200_000 * GUESTS as usize, "{bytes} bytes");
}

/// Four settlements that a hundred machines play together: all stay equal, and what each costs
/// the host is known.
#[test]
fn a_hundred_machines_stay_equal() {
    use wusel_s2::{State, ground::{Land, S2Ground, Surface}, settings::{PlayerSetup, Settings}};
    let land = S2Ground::flat(Size::new(64, 64), Surface::MEADOW);
    let players = [Nation::Romans, Nation::Vikings, Nation::Africans, Nation::Japanese].map(PlayerSetup::human);
    let mut state = State::new(Land::S2(land), &players, Settings::default()).unwrap();
    let homes = [(16, 16), (48, 16), (16, 48), (48, 48)].map(|(x, y)| Pt::new(x, y));
    state.start(&homes.map(Some)).unwrap();
    let m: Match = state.into();
    let hub = Hub::new(30);
    let sent = Rc::new(RefCell::new((0, 0)));
    let tick_ms = m.tick_ms();
    let mut host = Host::with_players(Counted { end: Endpoint { id: 1, hub: hub.clone() }, sent: sent.clone() }, m, vec![1], vec![2, 3, 4]);
    host.archon = true;
    let mut guests = Vec::new();
    for n in 0..GUESTS {
        hub.borrow_mut().join_as(1, 2 + n, &identity(n));
        guests.push(GuestSession::new(Endpoint { id: 2 + n, hub: hub.clone() }, 1, "test", Rulebook::default()));
    }
    let (mut acc, mut begun) = (0, (0, 0));
    for ms in (0..30_000u32).step_by(10) {
        hub.borrow_mut().advance(10);
        host.poll();
        acc += 10;
        while acc >= tick_ms && host.can_tick() {
            acc -= tick_ms;
            host.tick();
        }
        for (n, g) in guests.iter_mut().enumerate() {
            g.poll();
            while g.try_tick() {}
            // one order every two seconds from each
            if ms > 5000 && (ms / 10 + n as u32 * 2) % 200 == 0 {
                let (home, i) = (homes[usize::from(g.player.max(1)) - 1], (ms / 1000) as u16);
                g.command(Command::SetFlag { at: Pt::new(home.x - 8 + i % 16, home.y - 6 + n as u16 % 12) });
            }
        }
        if ms == 5000 {
            begun = *sent.borrow();
        }
    }
    let end = *sent.borrow();
    let to = guests.iter().map(|g| g.game.as_ref().expect("the state has come").tick()).max().unwrap();
    while host.game.tick() < to {
        host.tick();
    }
    for _ in 0..20 {
        hub.borrow_mut().advance(100);
        for g in &mut guests {
            g.poll();
            while g.game.as_ref().is_some_and(|m| m.tick() < host.game.tick()) && g.try_tick() {}
        }
    }
    assert!(to > 300, "stuck at {to}");
    for g in &guests {
        let m = g.game.as_ref().unwrap();
        assert_eq!((m.tick(), m.state_hash()), (host.game.tick(), host.game.state_hash()));
        assert_eq!(g.roster.as_ref().unwrap().members.len(), GUESTS as usize, "all know who is there");
    }
    assert_eq!(host.desyncs, 0);
    let each = |b: usize| b as f32 / 1000.0 / GUESTS as f32;
    println!("joining: {:.0} KB for each guest; then {:.2} KB a second for each, {:.1} datagrams", each(begun.1), each(end.1 - begun.1) / 25.0, (end.0 - begun.0) as f32 / GUESTS as f32 / 25.0);
    assert!(end.1 - begun.1 < 25 * 5000 * GUESTS as usize);
}
