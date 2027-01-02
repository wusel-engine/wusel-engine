//! The UDP transport over real sockets on 127.0.0.1, all in one process.

use std::net::{Ipv4Addr, SocketAddr, UdpSocket};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use wusel_formats::{install, map::MapFile};
use wusel_game::game::{Command, Game, BEAT};
use wusel_net::lockstep::{GuestSession, Host};
use wusel_net::release::{Release, Why};
use wusel_net::transport::{Link, NetEvent, Transport};
use wusel_net::udp::discovery::LanBrowser;
use wusel_net::udp::{Advert, ConnectError, UdpGuest, UdpHost, UdpTransport};

fn rules() -> std::sync::Arc<wusel_game::rules::Rules> {
    static R: std::sync::OnceLock<std::sync::Arc<wusel_game::rules::Rules>> =
        std::sync::OnceLock::new();
    R.get_or_init(|| {
        std::sync::Arc::new(wusel_game::rules::Rules::load(&install::find().unwrap(), true).unwrap())
    })
    .clone()
}

pub(crate) fn local(port: u16) -> SocketAddr {
    SocketAddr::from((Ipv4Addr::LOCALHOST, port))
}

/// Connect in a thread (the host must keep polling meanwhile).
pub(crate) fn connect_bg(addr: SocketAddr, name: &str, identity: &str) -> JoinHandle<UdpTransport> {
    let (name, identity) = (name.to_string(), identity.to_string());
    std::thread::spawn(move || {
        UdpGuest::connect(addr, &name, &identity, Duration::from_secs(10)).expect("connect")
    })
}

pub(crate) fn sleep_ms(ms: u64) {
    std::thread::sleep(Duration::from_millis(ms));
}

/// A UDP relay between a guest and the host that can lose packets, keep them for
/// a while or cut the link altogether.
pub(crate) struct Proxy {
    front: UdpSocket,
    back: UdpSocket,
    host: SocketAddr,
    client: Option<SocketAddr>,
    pub(crate) cut: bool,
    loss: u64,
    /// A packet takes so many milliseconds, and up to so many more: then some overtake others.
    pub(crate) takes: (u64, u64),
    /// When it is due, whether it goes to the host, and what is in it.
    held: Vec<(Instant, bool, Vec<u8>)>,
    rng: u64,
}

impl Proxy {
    pub(crate) fn new(host: SocketAddr, loss: u64) -> Proxy {
        let front = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let back = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        front.set_nonblocking(true).unwrap();
        back.set_nonblocking(true).unwrap();
        Proxy {
            front,
            back,
            host,
            client: None,
            cut: false,
            loss,
            takes: (0, 0),
            held: Vec::new(),
            rng: 0x9e37_79b9_7f4a_7c15,
        }
    }

    pub(crate) fn addr(&self) -> SocketAddr {
        self.front.local_addr().unwrap()
    }

    fn lose(&mut self) -> bool {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 7;
        self.rng ^= self.rng << 17;
        self.cut || self.rng % 100 < self.loss
    }

    fn hold(&mut self, to_host: bool, packet: &[u8]) {
        if !self.lose() {
            let ms = self.takes.0 + self.rng % (self.takes.1 + 1);
            self.held.push((Instant::now() + Duration::from_millis(ms), to_host, packet.to_vec()));
        }
    }

    pub(crate) fn pump(&mut self) {
        let mut buf = [0u8; 2048];
        while let Ok((n, from)) = self.front.recv_from(&mut buf) {
            self.client = Some(from);
            self.hold(true, &buf[..n]);
        }
        while let Ok((n, _)) = self.back.recv_from(&mut buf) {
            self.hold(false, &buf[..n]);
        }
        let now = Instant::now();
        while let Some(i) = self.held.iter().position(|(due, ..)| *due <= now) {
            let (_, to_host, packet) = self.held.remove(i);
            if to_host {
                let _ = self.back.send_to(&packet, self.host);
            } else if let Some(c) = self.client {
                let _ = self.front.send_to(&packet, c);
            }
        }
    }
}

#[test]
fn handshake_data_and_discovery() {
    let mut host = UdpHost::bind(0, "Hosty", "host-id").unwrap();
    let port = host.local_port();
    let name = format!("udp-test-{}", std::process::id());
    host.set_advert(Some(Advert {
        name: name.clone(),
        map: "Marathon".into(),
        game: wusel_match::GameId::S4,
        players: 1,
        max_players: 4,
    }));
    host.allows_cheats(true);
    // the browser finds the game (with its game port)
    let mut browser = LanBrowser::new().unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    let found = loop {
        host.poll();
        if let Some(g) = browser.poll().into_iter().find(|g| g.advert.name == name) {
            break g;
        }
        assert!(Instant::now() < deadline, "discovery found nothing");
        sleep_ms(10);
    };
    eprintln!("found {:?}", found);
    assert_eq!(found.addr.port(), port);
    assert_eq!((found.apart(), found.release.clone()), (None, Release::own()));
    assert_eq!(found.advert.max_players, 4);
    assert!(found.cheats && !found.replay);

    // a foreign wire version is refused with a reason
    let raw = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    raw.set_read_timeout(Some(Duration::from_millis(50))).unwrap();
    let mut p = b"LSUD".to_vec();
    p.extend_from_slice(&[99, 1]);
    p.extend_from_slice(&42u64.to_le_bytes());
    raw.send_to(&p, local(port)).unwrap();
    // garbage is ignored
    raw.send_to(b"hello there", local(port)).unwrap();
    let mut reason = None;
    for _ in 0..40 {
        host.poll();
        let mut buf = [0u8; 2048];
        if let Ok((n, _)) = raw.recv_from(&mut buf) {
            assert_eq!(&buf[..6], b"LSUD\x01\x03");
            assert_eq!(&buf[6..14], &42u64.to_le_bytes());
            reason = Some(String::from_utf8_lossy(&buf[14..n]).into_owned());
            break;
        }
    }
    eprintln!("refused: {reason:?}");
    assert!(reason.unwrap().contains("incompatible"));

    // nobody listening: time out
    let dead = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    match UdpGuest::connect(dead.local_addr().unwrap(), "x", "y", Duration::from_millis(300)) {
        Err(ConnectError::TimedOut) => {}
        other => panic!("expected a timeout, got {:?}", other.map(|_| ())),
    }

    // a guest connects; both see each other with identity and name
    let h = connect_bg(local(port), "Gus", "guest-id");
    let mut joined = None;
    while joined.is_none() {
        for e in host.poll() {
            if let NetEvent::PeerJoined(p) = e {
                joined = Some(p);
            }
        }
        sleep_ms(2);
    }
    let mut guest = h.join().unwrap();
    let gp = joined.unwrap();
    assert_eq!(host.peer_identity(gp).as_deref(), Some("guest-id"));
    assert_eq!(host.peer_name(gp).as_deref(), Some("Gus"));
    assert!(host.chat_allowed());
    let hp = guest.host_peer().unwrap();
    assert_eq!(guest.poll(), vec![NetEvent::PeerJoined(hp)]);
    assert_eq!(guest.peer_identity(hp).as_deref(), Some("host-id"));
    assert_eq!(guest.host_addr(), Some(local(port)));

    // lots of reliable messages both ways, in order
    let n = 2000u32;
    for i in 0..n {
        let mut m = i.to_le_bytes().to_vec();
        m.resize(4 + (i as usize * 37) % 1097, 7);
        host.send(gp, true, &m);
        guest.send(hp, true, &m);
    }
    let (mut at_guest, mut at_host) = (Vec::new(), Vec::new());
    let deadline = Instant::now() + Duration::from_secs(20);
    while (at_guest.len() < n as usize || at_host.len() < n as usize) && Instant::now() < deadline {
        for e in host.poll() {
            if let NetEvent::Data { data, .. } = e {
                at_host.push(data);
            }
        }
        for e in guest.poll() {
            if let NetEvent::Data { data, .. } = e {
                at_guest.push(data);
            }
        }
        sleep_ms(1);
    }
    for got in [&at_guest, &at_host] {
        assert_eq!(got.len(), n as usize);
        for (i, m) in got.iter().enumerate() {
            assert_eq!(u32::from_le_bytes(m[..4].try_into().unwrap()), i as u32);
        }
    }
    assert!(host.rtt_ms(gp).is_some() && guest.rtt_ms(hp).is_some());

    // the guest closes: the host sees it leave right away
    drop(guest);
    let mut left = false;
    for _ in 0..50 {
        left |= host.poll().contains(&NetEvent::PeerLeft(gp));
        sleep_ms(2);
    }
    assert!(left);
    assert_eq!(host.peer_count(), 0);
}

fn tick_host(host: &mut Host<UdpTransport>, last: &mut Instant, acc: &mut f32) {
    *acc += last.elapsed().as_secs_f32() * 1000.0;
    *last = Instant::now();
    while *acc >= BEAT.length() && host.can_tick() {
        *acc -= BEAT.length();
        host.tick();
    }
    *acc = (*acc).min(10.0 * BEAT.length());
}

/// Bring everybody to the same tick and compare the states.
fn settle_and_compare(host: &mut Host<UdpTransport>, guests: &mut [GuestSession<UdpTransport>], pump: &mut dyn FnMut()) {
    // the host stops ticking; the guests run every bundle it sent (they may
    // be up to the scheduling delay ahead of it) until they all stand on the
    // same tick for a while (slow machines: up to 30 s), then the host
    // catches up to it
    let deadline = Instant::now() + Duration::from_secs(30);
    let (mut stable, mut last) = (0, None);
    while stable < 300 && Instant::now() < deadline {
        pump();
        host.poll();
        for g in guests.iter_mut() {
            g.poll();
            while g.try_tick() {}
        }
        let ticks: Vec<Option<u32>> = guests.iter().map(|g| g.game.as_ref().map(|gg| gg.tick())).collect();
        let same = ticks.iter().all(|t| t.is_some() && *t == ticks[0]) && ticks[0] >= Some(host.game.tick());
        if same && last == Some(ticks.clone()) {
            stable += 1;
        } else {
            stable = 0;
        }
        last = Some(ticks);
        sleep_ms(2);
    }
    let gmax = guests
        .iter()
        .map(|g| g.game.as_ref().unwrap().tick())
        .max()
        .unwrap();
    while host.game.tick() < gmax {
        host.tick();
    }
    for (i, g) in guests.iter().enumerate() {
        let gg = g.game.as_ref().expect("guest has a game");
        eprintln!(
            "guest {i}: player {}, tick {}, resyncs {}, hash {:016x}",
            g.player,
            gg.tick(),
            g.resyncs,
            gg.state_hash()
        );
        assert_eq!(gg.tick(), host.game.tick());
        assert_eq!(gg.state_hash(), host.game.state_hash(), "guest {i} differs");
    }
    eprintln!("host: tick {}, hash {:016x}", host.game.tick(), host.game.state_hash());
}

/// Host + two guests play a lockstep game; one guest sits behind a lossy
/// link that is then cut, and comes back to its own seat.
#[test]
fn lockstep_game_with_loss_and_reconnect() {
    let Some(d) = install::find() else { return };
    let map = MapFile::open(&d.join("Map/Multiplayer/SixPack.map")).unwrap();
    let game = Game::from_map(&map, rules()).unwrap();
    let mut t = UdpHost::bind(0, "host", "host-id").unwrap();
    t.set_timeout(Duration::from_millis(1500));
    let port = t.local_port();
    let mut host = Host::new(t, game, 1, vec![2, 3, 4]);
    host.stall_detach = Duration::ZERO;
    let mut proxy = Proxy::new(local(port), 10);
    let ha = connect_bg(local(port), "alice", "alice-id");
    let hb = connect_bg(proxy.addr(), "bob", "bob-id");
    while !ha.is_finished() || !hb.is_finished() {
        host.poll();
        proxy.pump();
        sleep_ms(2);
    }
    let mut guests = Vec::new();
    for h in [ha, hb] {
        let mut t = h.join().unwrap();
        t.set_timeout(Duration::from_millis(1500));
        let hp = t.host_peer().unwrap();
        guests.push(GuestSession::new(t, hp, "test", rules()));
    }
    let (mut last, mut acc) = (Instant::now(), 0.0);
    // run for `ms`, or until `done` (then at most `ms`): slow machines get time
    type Done<'a> = &'a dyn Fn(&Host<UdpTransport>, &[GuestSession<UdpTransport>]) -> bool;
    let mut run = |host: &mut Host<UdpTransport>,
                   guests: &mut Vec<GuestSession<UdpTransport>>,
                   proxy: &mut Proxy,
                   ms: u64,
                   done: Done<'_>| {
        let end = Instant::now() + Duration::from_millis(ms);
        while Instant::now() < end && !done(host, guests) {
            proxy.pump();
            host.poll();
            for g in guests.iter_mut() {
                g.poll();
                if g.host_lost && !g.transport.host_gone() {
                    g.transport.reconnect();
                }
            }
            proxy.pump();
            tick_host(host, &mut last, &mut acc);
            for g in guests.iter_mut() {
                while g.try_tick() {}
            }
            sleep_ms(2);
        }
    };
    run(&mut host, &mut guests, &mut proxy, 60_000, &|_, g| g.iter().all(|g| g.game.is_some()));
    assert!(guests.iter().all(|g| g.game.is_some()), "guests got their snapshots");
    for g in guests.iter_mut() {
        let p = g.player;
        g.command(Command::Wander { player: p, on: true });
    }
    host.command(Command::Wander { player: 1, on: true });
    run(&mut host, &mut guests, &mut proxy, 4000, &|_, _| false);
    let bob = guests[1].player;
    let t_cut = host.game.tick();
    eprintln!("cutting bob (player {bob}) at tick {t_cut}");
    proxy.cut = true;
    run(&mut host, &mut guests, &mut proxy, 60_000, &|h, g| {
        g[1].host_lost && h.game.ai_level(bob) == 2 && h.game.tick() > t_cut + 20
    });
    assert!(guests[1].host_lost, "bob noticed");
    assert_eq!(host.game.ai_level(bob), 2, "the computer plays for bob");
    assert!(host.game.tick() > t_cut + 20, "host stalled at {}", host.game.tick());
    proxy.cut = false;
    run(&mut host, &mut guests, &mut proxy, 60_000, &|h, g| !g[1].host_lost && h.game.ai_level(bob) == 0);
    let t_back = host.game.tick();
    run(&mut host, &mut guests, &mut proxy, 1000, &|_, _| false);
    // every wait detaches here (`stall_detach`): on a busy machine catching up takes a while
    run(&mut host, &mut guests, &mut proxy, 60_000, &|h, _| h.lagging().is_empty());
    assert!(!guests[1].host_lost, "bob is back");
    assert_eq!(guests[1].player, bob, "bob got his seat back");
    assert_eq!(host.game.ai_level(bob), 0, "bob plays again");
    assert!(host.lagging().is_empty(), "bob caught up");
    settle_and_compare(&mut host, &mut guests, &mut || proxy.pump());
    assert_eq!(host.desyncs, 0);
    assert!(host.game.tick() > t_back, "nothing went on after bob was back");
}

/// The host goes away; the first guest in line continues the game as its
/// host on its own socket and the other guest finds it.
#[test]
fn host_migration() {
    let Some(d) = install::find() else { return };
    let map = MapFile::open(&d.join("Map/Multiplayer/SixPack.map")).unwrap();
    let game = Game::from_map(&map, rules()).unwrap();
    let t = UdpHost::bind(0, "host", "host-id").unwrap();
    let port = t.local_port();
    let mut host = Host::new(t, game, 1, vec![2, 3, 4]);
    let ha = connect_bg(local(port), "alice", "alice-id");
    while !ha.is_finished() {
        host.poll();
        sleep_ms(2);
    }
    // bob second, so the line is alice, bob
    let hb = connect_bg(local(port), "bob", "bob-id");
    while !hb.is_finished() {
        host.poll();
        sleep_ms(2);
    }
    let mut guests: Vec<GuestSession<UdpTransport>> = [ha, hb]
        .into_iter()
        .map(|h| {
            let t = h.join().unwrap();
            let hp = t.host_peer().unwrap();
            GuestSession::new(t, hp, "test", rules())
        })
        .collect();
    let (mut last, mut acc) = (Instant::now(), 0.0);
    // until both are in the game and know the line, and a little longer: slow
    // machines get time
    let end = Instant::now() + Duration::from_secs(60);
    let mut asked = None;
    while Instant::now() < end && !asked.is_some_and(|t: Instant| t.elapsed() > Duration::from_secs(2)) {
        host.poll();
        for g in guests.iter_mut() {
            g.poll();
        }
        tick_host(&mut host, &mut last, &mut acc);
        for g in guests.iter_mut() {
            while g.try_tick() {}
        }
        if asked.is_none() && guests.iter().enumerate().all(|(i, g)| g.game.is_some() && g.migration_turn() == i) {
            let p = guests[1].player;
            guests[1].command(Command::Wander { player: p, on: true });
            asked = Some(Instant::now());
        }
        sleep_ms(2);
    }
    let (a, b) = (&guests[0], &guests[1]);
    assert_eq!(a.migration_turn(), 0);
    assert_eq!(b.migration_turn(), 1);
    let (pa, pb) = (a.player, b.player);
    let token = a.roster.as_ref().unwrap().token;
    // the host quits
    drop(host);
    let mut b = guests.pop().unwrap();
    let a = guests.pop().unwrap();
    let mut new_host: Option<Host<UdpTransport>> = None;
    let mut a = Some(a);
    let (mut last, mut acc) = (Instant::now(), 0.0);
    let end = Instant::now() + Duration::from_secs(60);
    let mut wander_off = None;
    while Instant::now() < end && !wander_off.is_some_and(|t: Instant| t.elapsed() > Duration::from_secs(2)) {
        if let Some(g) = a.as_mut() {
            g.poll();
            while g.try_tick() {}
            if g.host_lost && g.transport.host_gone() && g.transport.migrate(token, g.migration_turn()) {
                g.transport.host_continuation(token, 4);
                let h = Host::from_guest(a.take().unwrap()).expect("roster and game");
                assert_eq!(h.player, pa);
                new_host = Some(h);
                last = Instant::now();
            }
        }
        b.poll();
        while b.try_tick() {}
        if !b.host_lost {
            b.transport.host_back();
        } else if !b.transport.host_gone() {
            b.transport.reconnect();
        } else {
            let turn = b.migration_turn();
            assert!(!b.transport.migrate(token, turn), "bob must find alice first");
        }
        if let Some(h) = new_host.as_mut() {
            h.poll();
            tick_host(h, &mut last, &mut acc);
            if wander_off.is_none() && !b.host_lost && h.guest_players().len() == 1 {
                b.command(Command::Wander { player: pb, on: false });
                wander_off = Some(Instant::now());
            }
        }
        sleep_ms(2);
    }
    let mut h2 = new_host.expect("alice took over");
    assert!(!b.host_lost, "bob reached the new host");
    assert_eq!(b.player, pb, "bob kept his seat");
    assert!(!b.transport.is_host());
    assert_eq!(b.transport.host_addr().unwrap().port(), h2.transport.local_port());
    let mut guests = vec![b];
    settle_and_compare(&mut h2, &mut guests, &mut || {});
    assert_eq!(h2.desyncs, 0);
}

/// One host for every guest that knocks: how did it go?
fn knock(host: Release, guest: Release) -> Result<(), ConnectError> {
    let mut h = UdpHost::bind(0, "Host", "id-host").unwrap();
    h.set_release(host);
    let addr = local(h.local_port());
    let t = std::thread::spawn(move || UdpGuest::connect_as(guest, addr, "Guest", "id-guest", Duration::from_secs(10)));
    while !t.is_finished() {
        h.poll();
        sleep_ms(2);
    }
    t.join().unwrap().map(|_| ())
}

#[test]
fn releases_that_understand_each_other_or_not() {
    let own = Release::own();
    let next = Release { version: "9.9.1".into(), protocol: own.protocol + 3, ..own.clone() };
    assert!(knock(own.clone(), next.clone()).is_ok() && knock(next.clone(), own.clone()).is_ok(), "both understand each other");

    // one that does not understand ours any more
    let far = Release { version: "9.9.2".into(), protocol: own.protocol + 9, oldest: own.protocol + 5, ..own.clone() };
    for (host, guest) in [(far.clone(), own.clone()), (own.clone(), far.clone())] {
        let Err(ConnectError::Other(o)) = knock(host.clone(), guest) else { panic!("it should say which release is needed") };
        assert_eq!((o.release, o.why), (host, Why::Messages));
    }

    // those before protocol 19 send and read less
    let old = Release { protocol: 16, ..Release::named("0.5.1083") };
    match knock(own.clone(), old.clone()) {
        // (this is what they show)
        Err(ConnectError::Other(o)) => assert_eq!(o.release.version, own.version),
        other => panic!("{other:?}"),
    }
    let Err(ConnectError::Other(o)) = knock(old, own) else { panic!("it only answers with a text, but one that can be read") };
    assert_eq!((o.release.version.as_str(), o.release.protocol, o.why), ("0.5.1083", 16, Why::Messages));
}

/// The packets of 0.5.1083 as they were on the wire.
#[test]
fn the_last_release_of_protocol_16() {
    let mut host = UdpHost::bind(0, "Host", "id-host").unwrap();
    let to = local(host.local_port());
    let guest = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    guest.set_read_timeout(Some(Duration::from_millis(20))).unwrap();
    let text = |s: &str, to: &mut Vec<u8>| {
        to.extend((s.len() as u64).to_le_bytes());
        to.extend(s.as_bytes());
    };
    let mut p = b"LSUD\x01\x01".to_vec();
    p.extend(77u64.to_le_bytes());
    p.extend(16u32.to_le_bytes());
    for s in ["0.5.1083", "id", "name"] {
        text(s, &mut p);
    }
    p.push(0);
    guest.send_to(&p, to).unwrap();
    let mut buf = [0; 2048];
    let n = (0..200).find_map(|_| {
        host.poll();
        guest.recv(&mut buf).ok()
    });
    let answer = &buf[..n.expect("an answer")];
    assert_eq!(answer[..14], [b"LSUD\x01\x03", &77u64.to_le_bytes()[..]].concat());
    // it shows everything behind that as it is
    let own = Release::own();
    let shown = format!("the host runs version {} (protocol {}), you have 0.5.1083 (protocol 16)", own.version, own.protocol);
    assert_eq!(std::str::from_utf8(&answer[14..]), Ok(shown.as_str()));
}
