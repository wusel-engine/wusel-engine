// SPDX-License-Identifier: GPL-3.0-or-later

//! Replays that several machines watch together. (No files of any game are needed: the matches are
//! those of made-up maps of Settlers II.)

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};
use wusel_match::ai::{self, About, Ai, Brain, Seat};
use wusel_match::setup::{Device, Keeper, Map, Setup, Tribe, Wish};
use wusel_match::signals::Signal;
use wusel_match::{GameId, Match, Order, Rulebook};
use wusel_net::again::COUNTDOWN;
use wusel_net::lobby::HostLobby;
use wusel_net::lockstep::{GuestSession, Host};
use wusel_net::msg::compress;
use wusel_net::release::{Release, Why};
use wusel_net::show::{Ask, Clock, Did, Eye, Film, Point, ROW, Screen, Shelf, USUAL, Who, times};
use wusel_net::transport::{Link, Transport};
use wusel_net::transport::loopback::{Endpoint, Hub};
use wusel_net::udp::{UdpGuest, UdpHost, UdpTransport};

/// A computer player who does nothing: the real ones are in crates that this one does not know.
struct Idle(About);
struct IdleBrain;

impl Idle {
    fn new() -> Self {
        let text = |s: &str| s.to_string();
        let tribes = ai::tribes_of(&[GameId::S2]);
        let levels = vec![text("normal")];
        Self(About { id: text("idle"), name: text("Idle"), author: text("Test"), text: text(""), tribes, levels, cheats: vec![], choices: vec![], original: false })
    }
}

impl Ai for Idle {
    fn about(&self) -> &About {
        &self.0
    }
    fn begin(&self, _: Seat, _: &Match, _: Option<&[u8]>) -> Box<dyn Brain> {
        Box::new(IdleBrain)
    }
}

impl Brain for IdleBrain {
    fn think(&mut self, _: &Match) -> Vec<Order> {
        Vec::new()
    }
}

/// A match of four on a green map in which somebody does something now and then.
fn film(ticks: u32) -> (Arc<Film>, Shelf, Vec<u64>) {
    use wusel_s2::{State as S2, data::Nation, geometry::Size, ground::{Land, S2Ground, Surface}, settings::{PlayerSetup, Settings}};
    let land = S2Ground::flat(Size::new(64, 64), Surface::MEADOW);
    let players = [Nation::Romans, Nation::Japanese, Nation::Vikings, Nation::Africans].map(PlayerSetup::human);
    let mut game: Match = S2::new(Land::S2(land), &players, Settings::default()).unwrap().into();
    let mut film = Film { head: b"{}".to_vec(), start: game.tick(), first: compress(&game.to_bytes()), ..Film::default() };
    let mut states = BTreeMap::new();
    let mut hashes = vec![game.state_hash()];
    for t in 1..=ticks {
        let flag = wusel_s2::commands::Command::SetFlag { at: wusel_s2::geometry::Pt::new((t % 61) as u16, (t % 59) as u16) };
        let orders: Vec<(u8, Order)> = if t % 40 == 3 { vec![((t % 4) as u8 + 1, Order::S2(flag))] } else { Vec::new() };
        game.step(&orders);
        if !orders.is_empty() {
            film.orders.insert(t, bincode::serialize(&orders).unwrap());
        }
        if t % 20 == 0 {
            film.checksums.insert(t, game.quick_hash());
        }
        if t % 2000 == 0 {
            film.states.push(t);
            states.insert(t, compress(&game.to_bytes()));
        }
        hashes.push(game.state_hash());
    }
    film.end = ticks;
    let shelf = Shelf::of(8 << 20, &film.states, move |t| states.get(&t).cloned());
    (Arc::new(film), shelf, hashes)
}

/// The room of a replay on its host's machine.
fn room<T: Transport>(link: T, film: &Arc<Film>, shelf: &Shelf) -> HostLobby<T> {
    ai::register(Idle::new());
    let map = Map { game: GameId::S2, name: "green".into(), checksum: 0 };
    let tribes = (0..4).map(|number| Some(Tribe { game: GameId::S2, number })).collect();
    let mut lobby = HostLobby::new(link, Setup::new(map, tribes, "Host", GameId::ALL.to_vec()));
    let beat = film.begin(&Rulebook::default()).unwrap().beat();
    lobby.show(film.clone(), shelf.clone(), beat, vec![GameId::S2]);
    lobby
}

/// One of the machines, with its picture.
struct Machine<T: Transport> {
    side: Side<T>,
    screen: Option<Screen>,
    /// It calculates for so long in every frame, one tick at least.
    most: Duration,
    /// Of the match: what has passed of the next tick, and how it was at some of them.
    acc: f32,
    log: BTreeMap<u32, u64>,
    /// It has a processor core to calculate ahead with.
    ahead: bool,
    /// Ticks that its picture went through one after the other.
    played: u32,
}

const FAST: Duration = Duration::from_millis(20);

/// Only against waiting for ever: on a busy computer everything takes its time.
const LONG: Duration = Duration::from_secs(600);

enum Side<T: Transport> {
    Host(HostLobby<T>),
    /// They play on from the replay.
    Match(Host<T>),
    Guest(GuestSession<T>),
    /// Only for a moment.
    Nobody,
}

impl<T: Transport> Machine<T> {
    fn new(side: Side<T>, screen: Option<Screen>) -> Self {
        Machine { side, screen, most: FAST, ahead: true, played: 0, acc: 0.0, log: BTreeMap::new() }
    }

    fn host(lobby: HostLobby<T>) -> Self {
        Self::new(Side::Host(lobby), None)
    }

    fn guest(link: T, host: u32) -> Self {
        Self::new(Side::Guest(GuestSession::with_release(link, host, Release::own(), Rulebook::default())), None)
    }

    /// A frame of `ms`, as the client does it.
    fn frame(&mut self, ms: f32) {
        let mine = self.screen.as_ref().and_then(Screen::at);
        match &mut self.side {
            Side::Host(h) => {
                h.poll(|_, p| Some(format!("Guest {p}")));
                h.run_show(ms, mine);
                let show = h.show.as_mut().unwrap();
                let screen = self.screen.get_or_insert_with(|| Screen::new(show.film().clone(), show.shelf.clone(), Rulebook::default(), self.ahead).unwrap());
                self.played += screen.keep_up(&show.clock, self.most, |_| {}).ticks;
            }
            Side::Nobody => {}
            Side::Match(h) => {
                h.poll();
                self.acc += ms;
                let tick_ms = h.game.beat().length();
                while self.acc >= tick_ms && h.can_tick() {
                    self.acc -= tick_ms;
                    h.tick();
                    note(&mut self.log, &h.game);
                }
                self.acc = self.acc.min(tick_ms);
            }
            Side::Guest(g) => {
                g.poll();
                if g.over {
                    g.back_to_replay();
                    assert_eq!((g.member, g.match_comes()), (0, None));
                }
                if g.game.is_some() {
                    while g.try_tick() {
                        note(&mut self.log, g.game.as_ref().unwrap());
                    }
                    return;
                }
                g.run_show(ms, mine);
                let Some(show) = &mut g.show else { return };
                let Some(film) = show.film.clone() else { return };
                let screen = self.screen.get_or_insert_with(|| Screen::new(film, show.shelf.clone(), Rulebook::default(), self.ahead).unwrap());
                show.set_beat(screen.game.beat());
                let clock = show.clock.clone().unwrap();
                self.played += screen.keep_up(&clock, self.most, |_| {}).ticks;
                if let Some(t) = screen.lacks(&clock) {
                    show.want(t);
                }
            }
        }
    }

    fn lobby(&mut self) -> &mut HostLobby<T> {
        match &mut self.side {
            Side::Host(h) => h,
            _ => panic!("no room here"),
        }
    }

    fn session(&mut self) -> &mut GuestSession<T> {
        match &mut self.side {
            Side::Guest(g) => g,
            _ => panic!("the host"),
        }
    }

    fn playing(&mut self) -> &mut Host<T> {
        match &mut self.side {
            Side::Match(h) => h,
            _ => panic!("no match here"),
        }
    }

    /// The match as it is here.
    fn game(&self) -> Option<&Match> {
        match &self.side {
            Side::Match(h) => Some(&h.game),
            Side::Guest(g) => g.game.as_ref().map(|g| &**g),
            _ => None,
        }
    }

    fn change(&mut self, f: impl FnOnce(Side<T>) -> Side<T>) {
        self.side = f(std::mem::replace(&mut self.side, Side::Nobody));
    }

    /// The people here take a settlement and are ready.
    fn sit(&mut self, local: u8, place: u8) {
        for wish in [Wish::Sit { local, place: Some(place) }, Wish::Ready { local, on: true }] {
            match &mut self.side {
                Side::Host(h) => h.wish(wish),
                Side::Guest(g) => g.wish(wish),
                _ => panic!("no room here"),
            }
        }
    }

    /// The host: everybody chooses a settlement of this moment.
    fn take_over(&mut self) {
        let screen = self.screen.as_ref().unwrap();
        let Side::Host(h) = &mut self.side else { panic!("no room here") };
        assert_eq!(h.show.as_mut().unwrap().takes.take(), Some(true));
        assert_eq!(screen.at(), Some(h.show.as_ref().unwrap().clock.tick()));
        h.take_over(&screen.game);
    }

    /// The host: the match begins.
    fn play_on(&mut self) -> u32 {
        let mut m = self.screen.as_ref().unwrap().game.clone();
        let open = self.lobby().setup.go_on(&mut m, &Rulebook::default()).unwrap();
        self.log.clear();
        self.change(|side| match side {
            Side::Host(h) => Side::Match(h.start(m, 0)),
            _ => panic!("no room here"),
        });
        open.len() as u32
    }

    fn back_to_replay(&mut self) {
        self.change(|side| match side {
            Side::Match(h) => Side::Host(h.back_to_replay().expect("it began in one")),
            _ => panic!("no match here"),
        });
    }

    fn ask(&mut self, ask: Ask) {
        match &mut self.side {
            Side::Host(h) => {
                h.show.as_mut().unwrap().ask(Who::default(), ask);
            }
            Side::Guest(g) => g.show.as_mut().unwrap().ask(0, ask),
            _ => panic!("nothing is watched here"),
        }
    }

    fn goal(&self) -> Option<u32> {
        match &self.side {
            Side::Host(h) => h.show.as_ref().map(|s| s.clock.tick()),
            Side::Guest(g) => g.show.as_ref()?.clock.as_ref().map(|c| c.tick()),
            _ => None,
        }
    }

    fn tick(&self) -> Option<u32> {
        self.screen.as_ref()?.at()
    }
}

fn note(log: &mut BTreeMap<u32, u64>, m: &Match) {
    if m.tick() % 10 == 0 {
        log.insert(m.tick(), m.state_hash());
    }
}

/// How many times all were at the same tick, always with the same match.
fn agree<T: Transport>(all: &[&mut Machine<T>]) -> usize {
    let (first, others) = all.split_first().unwrap();
    let both = first.log.iter().filter(|(t, _)| others.iter().all(|m| m.log.contains_key(t)));
    both.inspect(|(t, h)| assert!(others.iter().all(|m| m.log[t] == **h), "they differ at tick {t}")).count()
}

/// So many frames of 20 ms; the background calculates in real time meanwhile.
fn play(hub: &Rc<RefCell<Hub>>, all: &mut [&mut Machine<Endpoint>], frames: usize) {
    for _ in 0..frames {
        hub.borrow_mut().advance(20);
        all.iter_mut().for_each(|m| m.frame(20.0));
        std::thread::sleep(Duration::from_micros(300));
    }
}

/// Until all show exactly the tick where the clock stands.
fn settle(all: &mut [&mut Machine<Endpoint>], hub: &Rc<RefCell<Hub>>, hashes: &[u64]) -> u32 {
    let begin = Instant::now();
    loop {
        play(hub, all, 5);
        let goal = all[0].goal().unwrap();
        if all.iter().all(|m| m.goal() == Some(goal) && m.tick() == Some(goal)) {
            for m in all.iter() {
                let s = m.screen.as_ref().unwrap();
                assert_eq!((s.game.tick(), s.game.state_hash(), s.differs), (goal, hashes[goal as usize], 0));
            }
            return goal;
        }
        assert!(begin.elapsed() < LONG, "{:?}", all.iter().map(|m| (m.goal(), m.tick())).collect::<Vec<_>>());
    }
}

fn end(hub: &Rc<RefCell<Hub>>, id: u32) -> Endpoint {
    Endpoint { id, hub: hub.clone() }
}

#[test]
fn three_watch_and_everybody_steers() {
    let (film, shelf, hashes) = film(9000);
    let hub = Hub::new(30);
    let mut host = Machine::host(room(end(&hub, 1), &film, &shelf));
    hub.borrow_mut().join(1, 2);
    let mut a = Machine::guest(end(&hub, 2), 1);
    play(&hub, &mut [&mut host, &mut a], 150);
    assert!(host.goal().unwrap() > 20 && a.goal().unwrap() > 0);
    assert_eq!(host.lobby().setup.people.iter().filter(|p| p.place.is_some()).count(), 0, "nobody plays");
    // a guest pauses: everybody stands at the same tick
    a.ask(Ask::Pause(true));
    play(&hub, &mut [&mut host, &mut a], 10);
    assert_eq!(settle(&mut [&mut host, &mut a], &hub, &hashes), a.goal().unwrap());
    let now = host.lobby().show.as_ref().unwrap().now();
    assert_eq!((now.did, now.by, now.paused), (Did::Pause, Who { machine: 1, local: 0 }, true));
    assert_eq!(a.session().show.as_ref().unwrap().now.by, now.by, "the guests know who it was");
    // forward and back, paused and running
    for to in [7100, 300, 8999, 4321, 0] {
        host.ask(Ask::Go(to));
        play(&hub, &mut [&mut host, &mut a], 10);
        assert_eq!(settle(&mut [&mut host, &mut a], &hub, &hashes), to);
        // (longer than the rest after a jump)
        play(&hub, &mut [&mut host, &mut a], 90);
    }
    a.ask(Ask::Pause(false));
    a.ask(Ask::Speed(4));
    play(&hub, &mut [&mut host, &mut a], 60);
    assert!(host.goal().unwrap() > 100);
    // somebody comes in the middle of it and is soon where the others are
    a.ask(Ask::Go(6500));
    play(&hub, &mut [&mut host, &mut a], 30);
    hub.borrow_mut().join(1, 3);
    let mut b = Machine::guest(end(&hub, 3), 1);
    play(&hub, &mut [&mut host, &mut a, &mut b], 60);
    host.ask(Ask::Pause(true));
    play(&hub, &mut [&mut host, &mut a, &mut b], 10);
    assert!(settle(&mut [&mut host, &mut a, &mut b], &hub, &hashes) >= 6500);
}

/// Whoever comes late to a machine that would need long for the whole way gets a state of the
/// recording from the host and begins there. (One that is fast enough may be there before it.)
#[test]
fn a_slow_machine_that_comes_late_does_not_play_the_whole_way() {
    let (film, shelf, hashes) = film(7000);
    let hub = Hub::new(30);
    let mut host = Machine::host(room(end(&hub, 1), &film, &shelf));
    play(&hub, &mut [&mut host], 5);
    host.ask(Ask::Go(6500));
    host.ask(Ask::Pause(true));
    hub.borrow_mut().join(1, 2);
    let mut slow = Machine::guest(end(&hub, 2), 1);
    (slow.most, slow.ahead) = (Duration::ZERO, false);
    assert_eq!(settle(&mut [&mut host, &mut slow], &hub, &hashes), 6500);
    assert!(slow.played < 100, "it played {} ticks", slow.played);
    let shelf = &slow.session().show.as_ref().unwrap().shelf;
    assert!(shelf.has(6000) && shelf.tick_before(5999).is_none(), "nothing before it was calculated beside it");
}

/// The others do not wait for a machine that cannot keep up; it is told to be behind and comes
/// after them as soon as it can.
#[test]
fn a_slow_machine_holds_nobody_up() {
    let (film, shelf, hashes) = film(4000);
    let hub = Hub::new(10);
    let mut host = Machine::host(room(end(&hub, 1), &film, &shelf));
    hub.borrow_mut().join(1, 2);
    hub.borrow_mut().join(1, 3);
    let (mut a, mut slow) = (Machine::guest(end(&hub, 2), 1), Machine::guest(end(&hub, 3), 1));
    slow.most = Duration::ZERO;
    play(&hub, &mut [&mut host, &mut a, &mut slow], 100);
    let begin = host.goal().unwrap();
    host.ask(Ask::Speed(ROW[USUAL - 1]));
    play(&hub, &mut [&mut host, &mut a, &mut slow], 150);
    let (goal, late) = (host.goal().unwrap(), slow.tick().unwrap());
    let tick_ms = host.screen.as_ref().unwrap().game.beat().length();
    let all = 150.0 * 20.0 * times(ROW[USUAL - 1]) / tick_ms;
    assert!((goal - begin) as f32 > all * 0.8, "{begin} to {goal} instead of {all}");
    assert!(late + 200 < goal && a.tick().unwrap() + 100 > goal, "{late}, {goal}");
    let seen = &a.session().show.as_ref().unwrap().others;
    let behind = |machine| seen.iter().find(|o| o.who.machine == machine).unwrap().behind.unwrap();
    assert!(behind(2) > 100 && behind(0) == 0 && behind(1) == 0, "{seen:?}");
    a.ask(Ask::Pause(true));
    play(&hub, &mut [&mut host, &mut a, &mut slow], 10);
    settle(&mut [&mut host, &mut a, &mut slow], &hub, &hashes);
}

#[test]
fn nobody_fights_over_the_clock() {
    let (film, shelf, _) = film(5000);
    let hub = Hub::new(10);
    let mut host = Machine::host(room(end(&hub, 1), &film, &shelf));
    hub.borrow_mut().join(1, 2);
    let mut a = Machine::guest(end(&hub, 2), 1);
    let m = |host: &mut Machine<Endpoint>, a: &mut Machine<Endpoint>, n| play(&hub, &mut [host, a], n);
    m(&mut host, &mut a, 100);
    a.ask(Ask::Pause(true));
    host.ask(Ask::Pause(true));
    m(&mut host, &mut a, 10);
    assert!(host.lobby().show.as_ref().unwrap().clock.paused, "both wanted the same");
    host.ask(Ask::Go(1000));
    a.ask(Ask::Go(3000));
    m(&mut host, &mut a, 10);
    assert_eq!((host.goal(), a.goal()), (Some(1000), Some(1000)), "the second jump comes too soon");
    host.ask(Ask::Go(1200));
    m(&mut host, &mut a, 10);
    assert_eq!(a.goal(), Some(1200), "but the same person may go on");
    m(&mut host, &mut a, 100);
    a.ask(Ask::Go(3000));
    m(&mut host, &mut a, 10);
    assert_eq!(host.goal(), Some(3000));
    // the host keeps it
    host.lobby().change(|s| s.show.as_mut().unwrap().host_steers = true);
    m(&mut host, &mut a, 100);
    a.ask(Ask::Go(100));
    a.ask(Ask::Pause(false));
    m(&mut host, &mut a, 10);
    assert_eq!(host.goal(), Some(3000));
    assert!(a.session().lobby.as_ref().unwrap().show.as_ref().unwrap().host_steers);
}

#[test]
fn people_see_where_others_look_and_point() {
    let (film, shelf, _) = film(3000);
    let hub = Hub::new(10);
    let mut host = Machine::host(room(end(&hub, 1), &film, &shelf));
    hub.borrow_mut().join(1, 2);
    hub.borrow_mut().join(1, 3);
    let (mut a, mut b) = (Machine::guest(end(&hub, 2), 1), Machine::guest(end(&hub, 3), 1));
    a.session().wish(Wish::Join { local: 1, name: "Second".into(), device: Device::Controller });
    play(&hub, &mut [&mut host, &mut a, &mut b], 100);
    let eye = |n: u16| Eye { view: 1, at: [n, n + 1], wide: 900 };
    host.lobby().show.as_mut().unwrap().look(0, eye(5));
    a.session().show.as_mut().unwrap().look(1, eye(9));
    let point = Point { who: Who { machine: 77, local: 1 }, signal: Signal::Attack, at: [3, 4] };
    a.session().show.as_mut().unwrap().point(point);
    play(&hub, &mut [&mut host, &mut a, &mut b], 40);
    let seen = &b.session().show.as_ref().unwrap().others;
    let of = |machine, local| seen.iter().find(|o| o.who == Who { machine, local }).and_then(|o| o.eye);
    assert_eq!((of(0, 0), of(1, 1), of(2, 0)), (Some(eye(5)), Some(eye(9)), None));
    assert!(seen.iter().all(|o| o.behind == Some(0)), "{seen:?}");
    // everybody sees it once, as from whom it was
    let shown = Point { who: Who { machine: 1, local: 1 }, ..point };
    assert_eq!(host.lobby().show.as_ref().unwrap().points, [shown]);
    assert_eq!(a.session().show.as_ref().unwrap().points, [shown]);
    assert_eq!(b.session().show.as_ref().unwrap().points, [shown]);
    // the newer signals cannot be written: the others see the plain one
    a.session().show.as_mut().unwrap().point(Point { signal: Signal::Careful, ..point });
    host.lobby().show.as_mut().unwrap().point(Point { who: Who::default(), signal: Signal::Back, at: [5, 6] });
    play(&hub, &mut [&mut host, &mut a, &mut b], 40);
    let mut last: Vec<_> = b.session().show.as_ref().unwrap().points[1..].iter().map(|p| (p.who.machine, p.signal)).collect();
    last.sort_unstable_by_key(|p| p.0);
    assert_eq!(last, [(0, Signal::Look), (1, Signal::Look)]);
    // who leaves is not to be seen any more
    hub.borrow_mut().drop_link(1, 2);
    play(&hub, &mut [&mut host, &mut b], 40);
    assert_eq!(b.session().show.as_ref().unwrap().others.len(), 2);
}

#[test]
fn whoever_does_not_know_of_it_is_told() {
    let (film, shelf, _) = film(100);
    let hub = Hub::new(10);
    let mut host = Machine::host(room(end(&hub, 1), &film, &shelf));
    hub.borrow_mut().join(1, 2);
    let old = Release { protocol: 19, oldest: 19, version: "0.5.9".into(), ..Release::own() };
    let mut g = GuestSession::with_release(end(&hub, 2), 1, old, Rulebook::default());
    for _ in 0..20 {
        play(&hub, &mut [&mut host], 1);
        g.poll();
    }
    assert_eq!(g.other.map(|o| o.why), Some(Why::Messages));
    assert_eq!(host.lobby().setup.machines.len(), 1);
}

/// The link breaks while the film is on its way, and later again.
#[test]
fn a_broken_link_is_mended() {
    let (film, shelf, hashes) = film(4000);
    let hub = Hub::new(40);
    let mut host = Machine::host(room(end(&hub, 1), &film, &shelf));
    hub.borrow_mut().join_as(1, 2, "a");
    let mut a = Machine::guest(end(&hub, 2), 1);
    for frames in [5, 200] {
        play(&hub, &mut [&mut host, &mut a], frames);
        hub.borrow_mut().drop_link(1, 2);
        play(&hub, &mut [&mut host, &mut a], 50);
        assert!(a.session().host_lost);
        hub.borrow_mut().join_as(1, 2, "a");
    }
    play(&hub, &mut [&mut host, &mut a], 100);
    host.ask(Ask::Pause(true));
    play(&hub, &mut [&mut host, &mut a], 10);
    settle(&mut [&mut host, &mut a], &hub, &hashes);
}

/// The host goes away: the first guest goes on as the host, the second one finds it.
#[test]
fn the_host_leaves_and_they_watch_on() {
    let (film, shelf, hashes) = film(6000);
    let hub = Hub::new(20);
    let mut host = Machine::host(room(end(&hub, 1), &film, &shelf));
    hub.borrow_mut().join_as(1, 2, "a");
    hub.borrow_mut().join_as(1, 3, "b");
    let (mut a, mut b) = (Machine::guest(end(&hub, 2), 1), Machine::guest(end(&hub, 3), 1));
    b.session().wish(Wish::Join { local: 1, name: "Second".into(), device: Device::Controller });
    play(&hub, &mut [&mut host, &mut a, &mut b], 100);
    host.ask(Ask::Go(3000));
    play(&hub, &mut [&mut host, &mut a, &mut b], 100);
    assert_eq!((a.session().show_turn(), b.session().show_turn()), (0, 1));
    hub.borrow_mut().drop_link(1, 2);
    hub.borrow_mut().drop_link(1, 3);
    play(&hub, &mut [&mut a, &mut b], 10);
    let Side::Guest(g) = a.side else { unreachable!() };
    let mut a = Machine::new(Side::Host(HostLobby::from_guest(g).expect("it has everything")), a.screen);
    hub.borrow_mut().join_as(2, 3, "b");
    play(&hub, &mut [&mut a, &mut b], 100);
    assert!(a.goal().unwrap() > 3000 && !b.session().host_lost);
    let people = &a.lobby().setup.people;
    assert_eq!(people.iter().map(|p| (p.machine, p.local)).collect::<Vec<_>>(), [(0, 0), (1, 0), (1, 1)]);
    b.ask(Ask::Go(5000));
    b.ask(Ask::Pause(true));
    play(&hub, &mut [&mut a, &mut b], 10);
    assert_eq!(settle(&mut [&mut a, &mut b], &hub, &hashes), 5000);
}

/// So long in real time, frame by frame. Machines without a host look for one, as the client does.
fn live(all: &mut [&mut Machine<UdpTransport>], time: Duration) {
    let (begin, mut last) = (Instant::now(), Instant::now());
    while begin.elapsed() < time {
        std::thread::sleep(Duration::from_millis(10));
        let ms = last.elapsed().as_secs_f32() * 1000.0;
        last = Instant::now();
        for m in all.iter_mut() {
            m.frame(ms);
            let Side::Guest(g) = &mut m.side else { continue };
            if !g.host_lost {
                g.transport.host_back();
                continue;
            }
            if !g.transport.host_gone() {
                g.transport.reconnect();
                continue;
            }
            // (from a match, or from a replay)
            let plays = g.game.is_some();
            let (turn, token) = match (&g.roster, &g.lobby) {
                (Some(r), _) if plays => (g.migration_turn(), r.token),
                (_, lobby) => (g.show_turn(), lobby.as_ref().unwrap().show.as_ref().unwrap().token),
            };
            if g.transport.migrate(token, turn) {
                g.transport.host_continuation(token, 8);
                m.change(|side| match side {
                    Side::Guest(g) if plays => Side::Match(Host::from_guest(g).expect("it has everything")),
                    Side::Guest(g) => Side::Host(HostLobby::from_guest(g).expect("it has everything")),
                    side => side,
                });
            }
        }
    }
}

/// The same over real sockets: two guests, one of them comes later, and the host leaves.
#[test]
fn over_udp() {
    let (film, shelf, hashes) = film(9000);
    let link = UdpHost::bind(0, "Host", "h").unwrap();
    let port = link.local_port();
    let mut host = Machine::host(room(link, &film, &shelf));
    let join = |name: &'static str, all: &mut [&mut Machine<UdpTransport>]| {
        let addr = std::net::SocketAddr::from(([127, 0, 0, 1], port));
        let t = std::thread::spawn(move || UdpGuest::connect(addr, name, name, LONG).expect("connect"));
        while !t.is_finished() {
            live(all, Duration::from_millis(20));
        }
        let t = t.join().unwrap();
        let peer = t.host_peer().expect("connected");
        Machine::guest(t, peer)
    };
    let ready = |all: &mut [&mut Machine<UdpTransport>]| {
        let begin = Instant::now();
        loop {
            live(all, Duration::from_millis(50));
            let goal = all[0].goal().unwrap();
            if all.iter().all(|m| m.goal() == Some(goal) && m.tick() == Some(goal)) {
                for m in all.iter() {
                    let s = m.screen.as_ref().unwrap();
                    assert_eq!((s.game.state_hash(), s.differs), (hashes[goal as usize], 0));
                }
                return goal;
            }
            assert!(begin.elapsed() < LONG, "{:?}", all.iter().map(|m| (m.goal(), m.tick())).collect::<Vec<_>>());
        }
    };
    let second = Duration::from_secs(1);
    let mut a = join("a", &mut [&mut host]);
    live(&mut [&mut host, &mut a], second);
    a.ask(Ask::Go(6100));
    live(&mut [&mut host, &mut a], second);
    let mut b = join("b", &mut [&mut host, &mut a]);
    live(&mut [&mut host, &mut a, &mut b], 2 * second);
    b.ask(Ask::Pause(true));
    live(&mut [&mut host, &mut a, &mut b], second / 5);
    assert!(ready(&mut [&mut host, &mut a, &mut b]) > 6100);
    // the host says goodbye
    drop(host);
    let begin = Instant::now();
    while !matches!(a.side, Side::Host(_)) || b.session().host_lost || b.tick().is_none() {
        live(&mut [&mut a, &mut b], second / 10);
        assert!(begin.elapsed() < LONG, "nobody goes on as the host");
    }
    live(&mut [&mut a, &mut b], second);
    b.ask(Ask::Go(2500));
    live(&mut [&mut a, &mut b], second / 5);
    b.ask(Ask::Pause(true));
    live(&mut [&mut a, &mut b], second / 5);
    assert!((2500..2600).contains(&ready(&mut [&mut a, &mut b])));
}

/// Two people, a computer and a settlement that waits for somebody: the match begins with the
/// fourth, goes on for five minutes, and then all of them watch again.
#[test]
fn they_play_on_and_go_back() {
    let (film, shelf, hashes) = film(5000);
    let hub = Hub::new(20);
    let mut host = Machine::host(room(end(&hub, 1), &film, &shelf));
    hub.borrow_mut().join_as(1, 2, "a");
    let mut a = Machine::guest(end(&hub, 2), 1);
    play(&hub, &mut [&mut host, &mut a], 100);
    host.ask(Ask::Go(3000));
    play(&hub, &mut [&mut host, &mut a], 100);
    // a guest wants to
    a.ask(Ask::Take(true));
    play(&hub, &mut [&mut host, &mut a], 10);
    let from = settle(&mut [&mut host, &mut a], &hub, &hashes);
    host.take_over();
    play(&hub, &mut [&mut host, &mut a], 10);
    let show = |m: &mut Machine<Endpoint>| m.session().lobby.clone().unwrap().show.unwrap();
    assert_eq!(show(&mut a).from, Some(from));
    a.ask(Ask::Go(100));
    a.sit(0, 2);
    host.sit(0, 1);
    host.lobby().change(|s| assert!(s.set_keeper(4, Keeper::Open) && s.keeper(3) == Keeper::Computer));
    play(&hub, &mut [&mut host, &mut a], 10);
    assert_eq!(host.goal(), Some(from), "it stands still while they choose");
    assert!(host.lobby().all_ready());
    assert_eq!(host.play_on(), 1);
    play(&hub, &mut [&mut host, &mut a], 100);
    assert_eq!(a.session().players, [2]);
    assert!(a.game().is_some_and(|m| m.tick() == from && m.computer(3).is_some() && m.computer(2).is_none()));
    std::thread::sleep(COUNTDOWN);
    play(&hub, &mut [&mut host, &mut a], 100);
    assert_eq!((host.game().unwrap().tick(), host.playing().seats_back()), (from, (0, 1)), "it waits for somebody");
    // who comes needs no replay, and is told when it begins
    let came = Instant::now();
    hub.borrow_mut().join_as(1, 3, "c");
    let mut c = Machine::guest(end(&hub, 3), 1);
    play(&hub, &mut [&mut host, &mut a, &mut c], 60);
    assert_eq!(c.session().players, [4]);
    let count = [a.session().begins_in(), c.session().begins_in(), host.playing().begins_in()];
    assert!(count.iter().all(Option::is_some) || came.elapsed() >= COUNTDOWN, "{count:?}");
    std::thread::sleep(COUNTDOWN);
    let flag = |x: u16| Order::S2(wusel_s2::commands::Command::SetFlag { at: wusel_s2::geometry::Pt::new(x, 9) });
    let five_minutes = 5 * 60 * 1000 / 20;
    for part in 0..10 {
        host.playing().command(flag(part));
        a.session().command(flag(20 + part));
        c.session().command(flag(40 + part));
        play(&hub, &mut [&mut host, &mut a, &mut c], five_minutes / 10);
    }
    let ticks = host.game().unwrap().tick() - from;
    assert!(host.game().unwrap().beat().ms(ticks) > 290_000, "{ticks} ticks");
    assert!(agree(&[&mut host, &mut a, &mut c]) > ticks as usize / 10 - 10);
    assert_eq!((host.playing().desyncs, a.session().begins_in()), (0, None));
    // back, with the one who came later
    host.back_to_replay();
    play(&hub, &mut [&mut host, &mut a, &mut c], 100);
    assert!(a.game().is_none() && c.game().is_none());
    assert_eq!(settle(&mut [&mut host, &mut a, &mut c], &hub, &hashes), from);
    assert_eq!(host.lobby().setup.people.len(), 3);
    assert!(show(&mut c).from.is_none(), "everybody watches");
    // from another moment, with the settlements of before
    host.ask(Ask::Go(4000));
    play(&hub, &mut [&mut host, &mut a, &mut c], 100);
    host.ask(Ask::Take(true));
    settle(&mut [&mut host, &mut a, &mut c], &hub, &hashes);
    host.take_over();
    let of = |s: &Setup| (1..=4).map(|p| (s.keeper(p), s.at(p).map(|p| p.machine).collect::<Vec<_>>())).collect::<Vec<_>>();
    let people = |machine| (Keeper::People, vec![machine]);
    let now = of(&host.lobby().setup);
    assert_eq!(now[..3], [people(0), people(1), (Keeper::Computer, Vec::new())]);
    // and nobody wants to
    host.ask(Ask::Take(false));
    assert_eq!(host.lobby().show.as_mut().unwrap().takes.take(), Some(false));
    host.lobby().take_nothing();
    a.ask(Ask::Go(50));
    play(&hub, &mut [&mut host, &mut a, &mut c], 100);
    assert_eq!(settle(&mut [&mut host, &mut a, &mut c], &hub, &hashes), 50);
}

/// Whoever does not get the match in time does not hold up the others, and people can share a
/// settlement.
#[test]
fn it_begins_without_those_who_sleep() {
    let (film, shelf, hashes) = film(1500);
    let hub = Hub::new(20);
    let mut host = Machine::host(room(end(&hub, 1), &film, &shelf));
    hub.borrow_mut().join_as(1, 2, "a");
    let mut a = Machine::guest(end(&hub, 2), 1);
    play(&hub, &mut [&mut host, &mut a], 100);
    host.ask(Ask::Go(1000));
    play(&hub, &mut [&mut host, &mut a], 50);
    host.ask(Ask::Take(true));
    settle(&mut [&mut host, &mut a], &hub, &hashes);
    host.take_over();
    host.sit(0, 3);
    host.lobby().change(|s| {
        (1..=4).filter(|p| *p != 3).for_each(|p| assert!(s.set_keeper(p, Keeper::Computer)));
        s.seat_everybody();
    });
    assert_eq!(host.lobby().setup.at(3).count(), 2, "nothing waits for somebody: they share one");
    assert_eq!(host.play_on(), 0);
    // (the guest is silent; on a busy computer these frames may take longer than anybody waits)
    let silent = Instant::now();
    play(&hub, &mut [&mut host], 50);
    assert!(host.playing().begins_in().is_none() || silent.elapsed() > 4 * COUNTDOWN);
    let came = Instant::now();
    play(&hub, &mut [&mut host, &mut a], 50);
    assert_eq!(a.session().players, [3]);
    assert!(host.playing().begins_in().is_some() || came.elapsed() >= COUNTDOWN);
}

/// The host leaves the match over real sockets: another one goes on as the host, and can go back to
/// the replay with those who are left.
#[test]
fn the_new_host_goes_back_over_udp() {
    let (film, shelf, hashes) = film(3000);
    let link = UdpHost::bind(0, "Host", "h").unwrap();
    let addr = std::net::SocketAddr::from(([127, 0, 0, 1], link.local_port()));
    let mut host = Machine::host(room(link, &film, &shelf));
    let second = Duration::from_secs(1);
    let join = |name: &'static str, all: &mut [&mut Machine<UdpTransport>]| {
        let t = std::thread::spawn(move || UdpGuest::connect(addr, name, name, LONG).expect("connect"));
        while !t.is_finished() {
            live(all, Duration::from_millis(20));
        }
        let t = t.join().unwrap();
        let peer = t.host_peer().expect("connected");
        Machine::guest(t, peer)
    };
    let mut a = join("a", &mut [&mut host]);
    let mut b = join("b", &mut [&mut host, &mut a]);
    live(&mut [&mut host, &mut a, &mut b], 2 * second);
    host.ask(Ask::Go(2000));
    live(&mut [&mut host, &mut a, &mut b], second);
    host.ask(Ask::Take(true));
    live(&mut [&mut host, &mut a, &mut b], 2 * second);
    host.take_over();
    let from = host.goal().unwrap();
    live(&mut [&mut host, &mut a, &mut b], second / 5);
    host.sit(0, 1);
    a.sit(0, 2);
    b.sit(0, 3);
    live(&mut [&mut host, &mut a, &mut b], second / 5);
    assert!(host.lobby().all_ready());
    host.play_on();
    let begin = Instant::now();
    while agree(&[&mut host, &mut a, &mut b]) <= 3 {
        live(&mut [&mut host, &mut a, &mut b], second / 5);
        assert!(begin.elapsed() < 60 * second, "the match does not begin");
    }
    drop(host);
    let begin = Instant::now();
    while !matches!(a.side, Side::Match(_)) || b.session().host_lost {
        live(&mut [&mut a, &mut b], second / 10);
        assert!(begin.elapsed() < LONG, "nobody goes on as the host");
    }
    (a.log.clear(), b.log.clear());
    a.playing().set_paused(false, 2);
    let begin = Instant::now();
    while agree(&[&mut a, &mut b]) <= 3 {
        live(&mut [&mut a, &mut b], second / 5);
        assert!(begin.elapsed() < 60 * second, "the match does not go on");
    }
    a.back_to_replay();
    let begin = Instant::now();
    while b.game().is_some() || [&a, &b].iter().any(|m| m.tick() != Some(from)) {
        live(&mut [&mut a, &mut b], second / 5);
        assert!(begin.elapsed() < 60 * second, "not everybody is back");
    }
    for m in [&a, &b] {
        assert_eq!((m.goal(), m.tick()), (Some(from), Some(from)));
        assert_eq!(m.screen.as_ref().unwrap().game.state_hash(), hashes[from as usize]);
    }
    assert_eq!(a.lobby().setup.people.len(), 2);
}

/// Long ticks are calculated beside the picture, which gets one after the other and stands for a
/// moment longer if one is late. What it shows is the same.
#[test]
fn long_ticks_do_not_hold_up_the_picture() {
    wusel_threads::pool::with(4, watch_long_ticks);
}

fn watch_long_ticks() {
    let (film, shelf, hashes) = film(1200);
    let mut screen = Screen::new(film.clone(), shelf, Rulebook::default(), true).unwrap();
    screen.is_watched = true;
    let mut clock = Clock::new(film.start, film.end, screen.game.beat());
    let (begin, mut jumps, mut in_a_row) = (Instant::now(), 0, 0);
    while !clock.is_over() || screen.at() != Some(film.end) {
        assert!(begin.elapsed().as_secs() < 60, "at {:?}, the clock at {}", screen.at(), clock.tick());
        match (jumps, screen.at()) {
            (0, Some(400..)) => clock.go(100),
            (1, Some(300..)) => clock.go(700),
            // (then the picture gets several ticks at once)
            (2, Some(900..)) => clock.set_speed(4),
            _ => {}
        }
        jumps = clock.jumps();
        screen.game.suppose_long(Duration::from_millis(10));
        // as the client does it
        let mine = screen.at();
        clock.waits = mine.is_none();
        let most = mine.unwrap_or(clock.tick()) + clock.close();
        clock.run(16.0, most);
        let one_by_one = screen.game.is_slow() && clock.speed == 1 && mine.is_some_and(|t| clock.tick() <= t + clock.close());
        let mut ticks = Vec::new();
        let moved = screen.keep_up(&clock, FAST, |m| ticks.push((m.tick(), m.state_hash())));
        assert_eq!(moved.ticks as usize, ticks.len());
        assert!(!one_by_one || ticks.len() < 2, "{} ticks for one picture", ticks.len());
        in_a_row += u32::from(one_by_one && ticks.len() == 1);
        for (tick, hash) in ticks {
            assert_eq!(hash, hashes[tick as usize], "tick {tick}");
        }
    }
    assert_eq!((jumps, screen.differs), (2, 0));
    assert!(in_a_row > 100, "only {in_a_row} ticks went that way");
}
