// SPDX-License-Identifier: GPL-3.0-or-later

//! A machine that opens the match does nothing else for longer than a link may be silent
//! (`wusel_net::loading`). Over real sockets, with a link that is dead soon. No game files needed.

use crate::udp::{Proxy, connect_bg, local, sleep_ms};
use std::time::{Duration, Instant};
use wusel_match::setup::{Map, Setup, Tribe};
use wusel_match::{GameId, Match, Rulebook};
use wusel_net::lobby::{HOST, HostLobby};
use wusel_net::lockstep::{GuestSession, Host, MAX_LEAD};
use wusel_net::msg::Stand;
use wusel_net::transport::DynLink;
use wusel_net::udp::{UdpHost, UdpTransport};
use wusel_s2::State;
use wusel_s2::data::Nation;
use wusel_s2::geometry::{Pt, Size};
use wusel_s2::ground::{Land, S2Ground, Surface};
use wusel_s2::settings::{PlayerSetup, Settings};

/// So long a link may be silent here, …
const SILENCE: Duration = Duration::from_millis(1500);
/// … and so long somebody loads.
const LONG: Duration = Duration::from_millis(4500);
/// Something that happens soon has happened by then, on a busy machine, too.
const SOON: Duration = Duration::from_secs(60);

fn meadow() -> Match {
    let land = Land::S2(S2Ground::flat(Size::new(64, 64), Surface::MEADOW));
    let mut state = State::new(land, &[Nation::Romans, Nation::Vikings].map(PlayerSetup::human), Settings::default()).unwrap();
    state.start(&[Some(Pt::new(16, 16)), Some(Pt::new(48, 48))]).unwrap();
    state.into()
}

fn link(mut t: UdpTransport) -> DynLink {
    t.set_timeout(SILENCE);
    Box::new(t)
}

struct Two {
    host: Host<DynLink>,
    guest: GuestSession<DynLink>,
    proxy: Proxy,
    last: Instant,
}

/// Which of the two machines have time.
#[derive(Clone, Copy, PartialEq)]
enum Awake {
    Both,
    Host,
    Guest,
}

impl Two {
    /// The guest joins a match that runs.
    fn new() -> Two {
        let t = UdpHost::bind(0, "host", "host-id").unwrap();
        let mut proxy = Proxy::new(local(t.local_port()), 0);
        let mut host = Host::new(link(t), meadow(), 1, vec![2]);
        for _ in 0..100 {
            host.tick();
        }
        let guest = connect_bg(proxy.addr(), "guest", "guest-id");
        while !guest.is_finished() {
            proxy.pump();
            host.poll();
            sleep_ms(2);
        }
        let t = guest.join().unwrap();
        let peer = t.host_peer().unwrap();
        let guest = GuestSession::new(link(t), peer, "test", Rulebook::default());
        let mut two = Two { host, guest, proxy, last: Instant::now() };
        two.until("the match gets there", Awake::Both, |t| t.guest.game.is_some());
        two
    }

    fn frame(&mut self, awake: Awake) {
        self.proxy.pump();
        if awake != Awake::Guest {
            self.host.poll();
            let tick = Duration::from_millis(self.host.game.tick_ms().into());
            if self.last.elapsed() >= tick {
                self.last = Instant::now();
                if self.host.can_tick() {
                    self.host.tick();
                }
            }
        }
        if awake != Awake::Host {
            self.guest.poll();
            if self.guest.host_lost {
                self.guest.transport.reconnect();
            }
            while self.guest.try_tick() {}
        }
        sleep_ms(2);
    }

    fn run(&mut self, awake: Awake, time: Duration, mut each: impl FnMut(&Two)) {
        let begin = Instant::now();
        while begin.elapsed() < time {
            self.frame(awake);
            each(self);
        }
    }

    fn until(&mut self, what: &str, awake: Awake, is: impl Fn(&Two) -> bool) {
        let begin = Instant::now();
        while !is(self) {
            assert!(begin.elapsed() < SOON, "it takes too long until {what}");
            self.frame(awake);
        }
    }

    /// Both play on for a while, and it is the same match.
    fn go_on(&mut self) {
        let from = self.host.game.tick();
        self.until("they play on", Awake::Both, |t| {
            let theirs = t.guest.game.as_ref().unwrap().tick();
            theirs > from + 2 * MAX_LEAD && t.host.game.tick() > from + 2 * MAX_LEAD && t.host.lagging().is_empty()
        });
        // (what is on its way gets there)
        let begin = Instant::now();
        while begin.elapsed() < Duration::from_millis(500) {
            self.proxy.pump();
            self.guest.poll();
            while self.guest.try_tick() {}
            sleep_ms(2);
        }
        let theirs = self.guest.game.as_ref().unwrap();
        while self.host.game.tick() < theirs.tick() {
            self.host.tick();
        }
        assert_eq!((theirs.tick(), theirs.state_hash()), (self.host.game.tick(), self.host.game.state_hash()));
        assert_eq!((self.host.desyncs, self.host.loads(), self.guest.waits_for()), (0, None, None));
    }

    fn is_there(&self) -> bool {
        self.host.guest_players().iter().any(|p| p.1 == 2)
    }
}

#[test]
fn everybody_waits_for_whoever_loads() {
    let mut two = Two::new();
    // (the match has run ahead as far as it may, and whoever only stalls is waited for less long)
    two.host.stall_detach = LONG / 2;
    while two.host.can_tick() {
        two.host.tick();
    }
    let loading = two.guest.load();
    two.until("the host knows", Awake::Host, |t| t.host.loads().is_some());
    let tick = two.host.game.tick();
    two.run(Awake::Host, LONG, |t| {
        assert!(t.is_there(), "they are only loading");
        let (players, left) = t.host.loads().expect("still loading");
        assert_eq!((players, t.host.waiting_for()), (vec![2], vec![]));
        assert!(left > SOON && left < wusel_net::loading::PATIENCE);
    });
    assert_eq!(two.host.game.tick(), tick, "nobody misses anything");
    two.guest.loaded(loading);
    // (the first picture takes a moment, too)
    two.guest.poll();
    two.until("the host knows", Awake::Host, |t| t.host.loads().is_none());
    two.run(Awake::Host, SILENCE / 5, |t| assert_eq!((t.host.lagging(), t.host.game.tick()), (vec![], tick)));
    two.go_on();
    assert!(!two.guest.host_lost);
    assert_eq!(two.guest.resyncs, 1, "it was never away");
}

/// The program has crashed or the phone is off while it was loading: that is seen as soon as ever.
#[test]
fn nobody_waits_for_whoever_is_gone() {
    let mut two = Two::new();
    let loading = two.guest.load();
    two.until("the host knows", Awake::Host, |t| t.host.loads().is_some());
    drop(loading);
    let (gone, tick) = (Instant::now(), two.host.game.tick());
    two.until("the host sees it", Awake::Host, |t| !t.is_there());
    assert!(gone.elapsed() < SOON / 2, "{:?}", gone.elapsed());
    assert_eq!(two.host.loads(), None);
    two.until("the match goes on", Awake::Host, |t| t.host.game.tick() > tick + 2 * MAX_LEAD);
}

#[test]
fn the_host_need_not_wait() {
    let mut two = Two::new();
    let loading = two.guest.load();
    two.until("the host knows", Awake::Host, |t| t.host.loads().is_some());
    let tick = two.host.game.tick();
    assert!(two.host.go_on_without());
    assert!(!two.host.go_on_without(), "there is nobody else");
    // (they say again and again that they are loading, but nobody waits any more)
    two.until("the match goes on", Awake::Host, |t| t.host.game.tick() > tick + 3 * MAX_LEAD);
    assert_eq!((two.host.loads(), two.host.lagging(), two.is_there()), (None, vec![2], true));
    two.guest.loaded(loading);
    two.go_on();

    // the same when it has taken too long
    two.host.load_wait = SILENCE;
    let loading = two.guest.load();
    let tick = two.host.game.tick();
    two.until("the match goes on", Awake::Host, |t| t.host.game.tick() > tick + 3 * MAX_LEAD);
    assert_eq!((two.host.loads(), two.host.lagging(), two.is_there()), (None, vec![2], true));
    two.guest.loaded(loading);
    two.go_on();
}

#[test]
fn everybody_waits_for_the_host() {
    let mut two = Two::new();
    let loading = two.host.load();
    two.until("the guest knows", Awake::Guest, |t| t.guest.host_loads());
    two.run(Awake::Guest, LONG, |t| {
        assert!(!t.guest.host_lost && t.guest.host_loads());
        assert_eq!(t.guest.waits_for(), Some((&[1][..], None)));
    });
    two.host.loaded(loading);
    assert!(two.is_there());
    two.go_on();
    assert_eq!(two.guest.resyncs, 1, "nobody was away");
}

/// The network fails while a guest loads: it comes back by itself, and is waited for again.
#[test]
fn back_while_still_loading() {
    let mut two = Two::new();
    let loading = two.guest.load();
    two.until("the host knows", Awake::Host, |t| t.host.loads().is_some());
    two.proxy.cut = true;
    two.until("the host sees it", Awake::Host, |t| !t.is_there());
    // (the other side has to notice, too)
    two.run(Awake::Host, 2 * SILENCE, |_| {});
    two.proxy.cut = false;
    two.until("they are back", Awake::Host, |t| t.is_there() && t.host.loads().is_some());
    two.run(Awake::Host, LONG, |t| assert!(t.is_there() && t.host.loads().is_some_and(|l| l.0 == [2])));
    two.guest.loaded(loading);
    two.until("the match gets there again", Awake::Both, |t| t.guest.resyncs == 2);
    two.go_on();
    assert_eq!(two.guest.player, 2);
}

/// The host makes the match: the guests in the lobby see that it is loading, and stay.
#[test]
fn from_the_lobby_into_the_match() {
    let t = UdpHost::bind(0, "host", "host-id").unwrap();
    let port = t.local_port();
    let map = Map { game: GameId::S2, name: "Meadow".into(), checksum: 0 };
    let mut setup = Setup::new(map, vec![None; 2], "Host", vec![GameId::S2]);
    setup.places.iter_mut().for_each(|p| p.tribe = Some(Tribe { game: GameId::S2, number: 0 }));
    let mut lobby = HostLobby::new(link(t), setup);
    let connecting = connect_bg(local(port), "guest", "guest-id");
    while !connecting.is_finished() {
        lobby.poll(|_, _| None);
        sleep_ms(2);
    }
    let t = connecting.join().unwrap();
    let peer = t.host_peer().unwrap();
    let mut guest = GuestSession::new(link(t), peer, "test", Rulebook::default());
    let begin = Instant::now();
    while guest.lobby.as_ref().is_none_or(|s| s.players_of(guest.machine) != [2]) {
        assert!(begin.elapsed() < SOON, "no place");
        lobby.poll(|_, _| None);
        guest.poll();
        sleep_ms(2);
    }
    assert_eq!(guest.match_comes(), None);
    let loading = lobby.load();
    let begin = Instant::now();
    while guest.match_comes().is_none() {
        assert!(begin.elapsed() < SOON, "the guest does not know that the match begins");
        guest.poll();
        sleep_ms(2);
    }
    let begin = Instant::now();
    while begin.elapsed() < LONG {
        guest.poll();
        guest.stand(Stand::There);
        assert_eq!((guest.host_lost, guest.match_comes()), (false, Some(0.0)));
        sleep_ms(2);
    }
    assert!(guest.stands.contains(&(HOST, Stand::Loading)), "{:?}", guest.stands);
    guest.say("are you there?");
    // (it gets there while nobody listens)
    let begin = Instant::now();
    while begin.elapsed() < Duration::from_millis(300) {
        guest.poll();
        sleep_ms(2);
    }
    lobby.loaded(loading);
    let mut host = lobby.start(meadow(), 0);
    // now both open it, the guest a little longer
    let loading = host.load();
    let begin = Instant::now();
    while guest.game.is_none() {
        assert!(begin.elapsed() < SOON, "they do not load at the same time");
        assert!(guest.match_comes().is_some_and(|part| (0.0..1.0).contains(&part)));
        guest.poll();
        sleep_ms(2);
    }
    assert!(guest.roster.is_some(), "they would only load it when the host is done");
    assert_eq!(guest.match_comes(), None, "all of it is here");
    let theirs = guest.load();
    sleep_ms(LONG.as_millis() as u64 / 2);
    host.loaded(loading);
    let begin = Instant::now();
    while begin.elapsed() < LONG {
        host.poll();
        assert!(!host.can_tick() || host.loads().is_none());
        if host.can_tick() {
            host.tick();
        }
        sleep_ms(2);
    }
    assert_eq!((host.game.tick(), host.loads().map(|l| l.0)), (0, Some(vec![2])), "it has not begun");
    assert_eq!(host.chat.len(), 1);
    guest.loaded(theirs);
    let begin = Instant::now();
    while guest.game.as_ref().is_none_or(|m| m.tick() < 100) {
        assert!(begin.elapsed() < SOON, "the match does not begin");
        host.poll();
        guest.poll();
        if host.can_tick() {
            host.tick();
        }
        while guest.try_tick() {}
        sleep_ms(2);
    }
    assert_eq!((host.desyncs, guest.resyncs, guest.host_lost), (0, 1, false));
}
