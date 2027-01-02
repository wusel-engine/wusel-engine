// SPDX-License-Identifier: GPL-3.0-or-later

//! How soon an order counts for whoever gives it, with the lines that people have; and that it is the
//! same match on all machines and in a recording, however long orders had to wait at any time. (No files
//! of any game are needed: it is played on a made-up map of Settlers II.)

use crate::udp::{Proxy, connect_bg, local, sleep_ms};
use std::collections::VecDeque;
use std::time::{Duration, Instant};
use wusel_match::{Match, Order, Rulebook};
use wusel_net::lockstep::{GuestSession, Host};
use wusel_net::transport::Transport;
use wusel_net::transport::loopback::{Endpoint, Hub};
use wusel_net::udp::{UdpHost, UdpTransport};
use wusel_s2::commands::Command;
use wusel_s2::data::Nation;
use wusel_s2::geometry::{Pt, Size};
use wusel_s2::ground::{Land, S2Ground, Surface};
use wusel_s2::settings::{PlayerSetup, Settings};

/// Milliseconds.
const TICK: f32 = 50.0;
const PICTURE: u32 = 16;

pub(crate) fn meadow() -> Match {
    let land = S2Ground::flat(Size::new(64, 64), Surface::MEADOW);
    let players = [Nation::Romans, Nation::Vikings].map(PlayerSetup::human);
    let mut state = wusel_s2::State::new(Land::S2(land), &players, Settings::default()).unwrap();
    state.start(&[(16, 16), (48, 48)].map(|(x, y)| Some(Pt::new(x, y)))).unwrap();
    let mut m: Match = state.into();
    m.play_alone(false);
    assert_eq!(m.beat().length(), TICK);
    m
}

/// (one that nobody ever refuses)
fn order(n: u32) -> Command {
    Command::Military { values: [(n % 11) as u8, (n % 5) as u8, 1, 2, 3, 4, 5, 6] }
}

/// What a machine has run in every tick.
type Log = Vec<(u32, Vec<(u8, Order)>)>;

/// Both stand on the same tick, have run the same, and so does a recording of it.
fn is_one_match<T: Transport>(start: &Match, host: &mut Host<T>, guest: &mut GuestSession<T>, [hosts, guests]: &mut [Log; 2]) {
    while guest.try_tick() {
        guests.push((guest.game.as_ref().unwrap().tick(), guest.last_step.clone()));
    }
    let own = guest.game.as_ref().unwrap();
    while host.game.tick() < own.tick() {
        host.tick();
        hosts.push((host.game.tick(), host.last_step.clone()));
    }
    // (the state that it gets in the beginning counts, too)
    assert_eq!((host.game.tick(), host.desyncs, guest.resyncs), (own.tick(), 0, 1));
    assert_eq!(host.game.state_hash(), own.state_hash());
    // (a guest begins with the state that it gets)
    let from = guests[0].0 as usize - 1;
    assert!(hosts[from..] == guests[..], "not the same orders in the same ticks");
    let mut again = start.clone();
    for (tick, orders) in hosts.iter() {
        again.step(orders);
        assert_eq!(again.tick(), *tick);
    }
    assert_eq!(again.state_hash(), host.game.state_hash());
}

/// What became of a match.
#[derive(Default)]
struct Course {
    /// When something that the host or the guest has ordered happened on their own screen, and how long after
    /// the order.
    waits: [Vec<(u32, u32)>; 2],
    /// How many ticks orders waited at the host, every picture.
    delay: Vec<(u32, u32)>,
    /// When the guest stood still.
    stood: Vec<u32>,
}

impl Course {
    /// The longest wait of the host and the guest between these seconds.
    fn longest(&self, seconds: std::ops::Range<u32>) -> [u32; 2] {
        let within = |ms: u32| seconds.contains(&(ms / 1000));
        [0, 1].map(|i| self.waits[i].iter().filter(|w| within(w.0)).map(|w| w.1).max().expect("nobody has ordered anything"))
    }

    fn delays(&self, seconds: std::ops::Range<u32>) -> (u32, u32) {
        let of: Vec<u32> = self.delay.iter().filter(|d| seconds.contains(&(d.0 / 1000))).map(|d| d.1).collect();
        (*of.iter().min().unwrap(), *of.iter().max().unwrap())
    }

    /// For so many milliseconds the guest stood still between these seconds.
    fn stood(&self, seconds: std::ops::Range<u32>) -> usize {
        self.stood.iter().filter(|ms| seconds.contains(&(*ms / 1000))).count() * PICTURE as usize
    }
}

/// A host and a guest play for so many seconds, each by an own clock, and order something about twice a second.
/// At every millisecond a message takes `line` milliseconds to the other one.
fn play(seconds: u32, line: impl Fn(u32) -> u64) -> Course {
    let start = meadow();
    let hub = Hub::new(line(0));
    let mut host = Host::new(Endpoint { id: 1, hub: hub.clone() }, start.clone(), 1, vec![2]);
    hub.borrow_mut().join_as(1, 2, "guest-id");
    let mut guest = GuestSession::new(Endpoint { id: 2, hub: hub.clone() }, 1, "test", Rulebook::default());
    let mut acc = [0.0; 2];
    let mut given: [VecDeque<u32>; 2] = Default::default();
    let mut logs: [Log; 2] = Default::default();
    let mut course = Course::default();
    for ms in 0..seconds * 1000 {
        {
            let mut hub = hub.borrow_mut();
            // (nothing overtakes what was sent before it)
            hub.latency_ms = line(ms).max(hub.latency_ms.saturating_sub(1));
            hub.advance(1);
        }
        // what people order
        match ms % 487 {
            11 if ms > 3000 => {
                host.command(order(ms));
                given[0].push_back(ms);
            }
            200 if ms > 3000 => {
                guest.command(order(ms));
                given[1].push_back(ms);
            }
            _ => {}
        }
        let mut seen = |who: usize, orders: &[(u8, Order)], waits: &mut Vec<(u32, u32)>| {
            for _ in orders.iter().filter(|o| usize::from(o.0) == who + 1) {
                waits.push((ms, ms - given[who].pop_front().expect("nobody has ordered that")));
            }
        };
        // the pictures of the two are not at the same time
        match ms % PICTURE {
            0 => {
                host.poll();
                acc[0] += PICTURE as f32;
                while acc[0] >= TICK && host.can_tick() {
                    acc[0] -= TICK;
                    host.tick();
                    seen(0, &host.last_step, &mut course.waits[0]);
                    logs[0].push((host.game.tick(), host.last_step.clone()));
                }
                acc[0] = acc[0].min(TICK);
                course.delay.push((ms, host.delay));
            }
            5 => {
                guest.store.pass(PICTURE as f32);
                guest.poll();
                if guest.game.is_some() {
                    acc[1] += PICTURE as f32;
                }
                guest.run(&mut acc[1], PICTURE as f32, 1.0, |_, _| true, |m, orders| {
                    seen(1, orders, &mut course.waits[1]);
                    logs[1].push((m.tick(), orders.to_vec()));
                });
                if guest.store.is_dry() {
                    course.stood.push(ms);
                }
            }
            _ => {}
        }
    }
    for _ in 0..200 {
        hub.borrow_mut().advance(10);
        host.poll();
        guest.poll();
    }
    is_one_match(&start, &mut host, &mut guest, &mut logs);
    course
}

/// (on one thread, so that a busy machine does not take a tick for a long one that has to be begun early)
fn on_one_thread(seconds: u32, line: impl Fn(u32) -> u64) -> Course {
    wusel_threads::pool::with(1, || play(seconds, line))
}

/// The wait that a good line needs, and no fixed part on top of it: that was a fifth of a second in one house.
#[test]
fn an_order_counts_as_soon_as_the_line_allows() {
    // (most of it is the time until the next tick, and until the next picture)
    for (line, host, guest) in [(1, 125, 100), (25, 125, 170), (50, 175, 235)] {
        // now and then some milliseconds more
        let course = on_one_thread(45, |ms| line + u64::from(ms / 23 * 7919 % 11) * line / 50);
        let longest = course.longest(20..45);
        assert!(longest[0] <= host && longest[1] <= guest, "a line of {line} ms: {longest:?}");
        assert_eq!(course.stood(5..45), 0, "a line of {line} ms");
    }
}

/// Somebody's line falters: orders wait longer at once, and do not stay as slow as that for the rest of the
/// match. What changes in the meantime is the same for everybody.
#[test]
fn a_line_that_falters_is_forgiven() {
    let falters = |ms: u32| (20_000..20_050).contains(&ms) || (40_000..40_050).contains(&ms);
    let course = on_one_thread(60, |ms| if falters(ms) { 350 } else { 50 });
    assert_eq!(course.delays(10..20), (2, 2));
    for second in [20, 40] {
        assert!(course.delays(second..second + 2).1 >= 8);
        assert_eq!(course.delays(second + 14..second + 20), (2, 2), "it has to come down again");
        assert!(course.stood(second..second + 20) <= 500, "{:?}", course.stood);
    }
    let longest = course.longest(54..60);
    assert!(longest[0] <= 175 && longest[1] <= 235, "{longest:?}");
}

/// A fast match in which orders are to wait for a second has all the ticks in store that there can be: nobody lags
/// behind there. Only whoever does not get on is named as the one that the others wait for.
#[test]
fn a_fast_match_names_nobody_wrongly() {
    const SPEED: f32 = 4.0;
    let lagged = |stops: std::ops::Range<u32>| {
        let hub = Hub::new(25);
        let mut host = Host::new(Endpoint { id: 1, hub: hub.clone() }, meadow(), 1, vec![2]);
        host.set_options(Vec::new());
        host.set_least_delay(1000);
        hub.borrow_mut().join_as(1, 2, "guest-id");
        let mut guest = GuestSession::new(Endpoint { id: 2, hub: hub.clone() }, 1, "test", Rulebook::default());
        let (mut acc, mut times, mut most) = ([0.0; 2], Vec::new(), 0);
        for ms in 0..14_000 {
            hub.borrow_mut().advance(1);
            match ms % PICTURE {
                0 => {
                    host.poll();
                    acc[0] += PICTURE as f32 * SPEED;
                    while acc[0] >= TICK && host.can_tick() {
                        acc[0] -= TICK;
                        host.tick();
                    }
                    acc[0] = acc[0].min(TICK);
                }
                5 => {
                    guest.store.pass(PICTURE as f32);
                    guest.poll();
                    if guest.game.is_some() {
                        acc[1] += PICTURE as f32 * SPEED;
                    }
                    (guest.lagged, most) = (None, guest.ready_ticks().max(most));
                    guest.run(&mut acc[1], PICTURE as f32 * SPEED, SPEED, |_, _| !stops.contains(&ms), |_, _| {});
                    times.extend(guest.lagged.map(|_| ms));
                }
                _ => {}
            }
        }
        (times, most)
    };
    let (times, most) = lagged(0..0);
    assert!(times.iter().all(|ms| *ms < 1000) && most >= 20, "{times:?}, {most} ticks at most");
    let (times, _) = lagged(6_000..9_000);
    assert!(times.iter().any(|ms| (7_000..9_000).contains(ms)), "{times:?}");
    assert!(times.iter().all(|ms| *ms < 1000 || (6_000..9_500).contains(ms)), "{times:?}");
}

/// A host and a guest over real sockets.
struct Table {
    host: Host<UdpTransport>,
    guest: GuestSession<UdpTransport>,
    proxy: Proxy,
    last: Instant,
    acc: [f32; 2],
    rounds: u32,
    logs: [Log; 2],
}

impl Table {
    /// Until `done`, or for so many seconds. Whether it is done.
    fn play(&mut self, seconds: u64, done: impl Fn(&Table) -> bool) -> bool {
        let end = Instant::now() + Duration::from_secs(seconds);
        while Instant::now() < end && !done(self) {
            self.proxy.pump();
            let ms = self.last.elapsed().as_secs_f32() * 1000.0;
            self.last = Instant::now();
            self.rounds += 1;
            self.host.poll();
            self.acc[0] += ms;
            while self.acc[0] >= TICK && self.host.can_tick() {
                self.acc[0] -= TICK;
                self.host.tick();
                self.logs[0].push((self.host.game.tick(), self.host.last_step.clone()));
            }
            self.acc[0] = self.acc[0].min(4.0 * TICK);
            self.proxy.pump();
            self.guest.store.pass(ms);
            self.guest.poll();
            if self.guest.game.is_some() {
                self.acc[1] += ms;
                if self.rounds % 50 == 0 {
                    self.guest.command(order(self.rounds));
                }
                if self.rounds % 50 == 25 {
                    self.host.command(order(self.rounds));
                }
            }
            let log = &mut self.logs[1];
            self.guest.run(&mut self.acc[1], ms, 1.0, |_, _| true, |m, orders| log.push((m.tick(), orders.to_vec())));
            sleep_ms(4);
        }
        done(self)
    }
}

/// The time that the transport has measured reaches the host's wait, both up and down, also while
/// packets get lost and overtake each other.
#[test]
fn the_wait_follows_a_real_line() {
    let start = meadow();
    let t = UdpHost::bind(0, "host", "host-id").unwrap();
    let mut proxy = Proxy::new(local(t.local_port()), 3);
    let mut host = Host::new(t, start.clone(), 1, vec![2]);
    let joins = connect_bg(proxy.addr(), "bob", "bob-id");
    while !joins.is_finished() {
        host.poll();
        proxy.pump();
        sleep_ms(2);
    }
    let t = joins.join().unwrap();
    let hp = t.host_peer().unwrap();
    let guest = GuestSession::new(t, hp, "test", Rulebook::default());
    let mut table = Table { host, guest, proxy, last: Instant::now(), acc: [0.0; 2], rounds: 0, logs: Default::default() };
    let ticks = |t: &Table| t.guest.game.as_ref().map_or(0, |g| g.tick());
    assert!(table.play(60, |t| ticks(t) > 40), "the guest is in the match");
    table.proxy.takes = (120, 30);
    assert!(table.play(60, |t| t.host.delay >= 3), "the way takes that long: {} ticks", table.host.delay);
    table.play(3, |_| false);
    table.proxy.takes = (0, 0);
    // (slow machines get time)
    assert!(table.play(90, |t| t.host.delay <= 2), "it is short again: {} ticks", table.host.delay);
    table.play(2, |_| false);
    // the host stops, and the guest gets all there is
    let end = Instant::now() + Duration::from_secs(30);
    let mut calm = 0;
    while calm < 300 && Instant::now() < end {
        table.proxy.pump();
        table.host.poll();
        table.guest.poll();
        calm = if table.guest.try_tick() { 0 } else { calm + 1 };
        if calm == 0 {
            table.logs[1].push((ticks(&table), table.guest.last_step.clone()));
        }
        sleep_ms(2);
    }
    is_one_match(&start, &mut table.host, &mut table.guest, &mut table.logs);
}
