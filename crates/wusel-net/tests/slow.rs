// SPDX-License-Identifier: GPL-3.0-or-later

//! Everybody in a match reads whose computer or line is too slow for it, and nobody is named who only had
//! a hiccup. (No files of any game are needed: it is played on a made-up map of Settlers II.)

use crate::reaction::meadow;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use wusel_match::Rulebook;
use wusel_net::lockstep::{GuestSession, Host};
use wusel_net::release::Release;
use wusel_net::slow::{Slow, Why};
use wusel_net::transport::loopback::{Endpoint, Hub};

/// Milliseconds.
const PICTURE: u32 = 16;
const LONG: u32 = 125;

/// Alma hosts, and machine 1, 2, … are those of her guests, of whom only the first plays.
struct Room {
    hub: Rc<RefCell<Hub>>,
    host: Host<Endpoint>,
    guests: Vec<GuestSession<Endpoint>>,
    /// What of the next tick is over at each machine, and until when it is busy with the last one.
    acc: Vec<f32>,
    busy: Vec<Cell<u32>>,
    /// How long each needs for a picture.
    pictures: Vec<u32>,
    now: u32,
    speed: f32,
    /// What each of them was told, whenever that changed.
    told: Vec<Vec<(u32, Slow)>>,
}

impl Room {
    fn new(line: u64, guests: &[&str]) -> Room {
        let hub = Hub::new(line);
        let mut host = Host::new(Endpoint { id: 1, hub: hub.clone() }, meadow(), 1, vec![2]);
        host.name = "Alma".into();
        let mut room = Room { hub, host, guests: Vec::new(), acc: vec![0.0], busy: vec![Cell::new(0)], pictures: vec![PICTURE], now: 0, speed: 1.0, told: vec![Vec::new()] };
        guests.iter().for_each(|name| room.join(name, Release::own()));
        room
    }

    fn join(&mut self, name: &str, release: Release) {
        let id = self.guests.len() as u32 + 2;
        self.hub.borrow_mut().names.insert(id, name.into());
        self.host.add_guest(id, vec![if id == 2 { 2 } else { 0 }]);
        self.guests.push(GuestSession::with_release(Endpoint { id, hub: self.hub.clone() }, 1, release, Rulebook::default()));
        self.acc.push(0.0);
        self.busy.push(Cell::new(0));
        self.pictures.push(PICTURE);
        self.told.push(Vec::new());
    }

    /// They play until that second. `work`: how long a machine takes for a tick, in milliseconds, at that time.
    fn play(&mut self, until: u32, work: impl Fn(usize, u32) -> u32) {
        let (speed, pictures) = (self.speed, self.pictures.clone());
        // (as in the game: no more than a second of the match with one picture)
        let passed = |n: usize| (pictures[n] as f32 * speed).min(1000.0);
        while self.now < until * 1000 {
            let now = self.now;
            self.now += 1;
            self.hub.borrow_mut().advance(1);
            // (their pictures are not at the same time)
            let has_picture = |n: usize| now % pictures[n] == 5 * n as u32 % pictures[n];
            if has_picture(0) {
                let busy = &self.busy[0];
                self.host.poll();
                self.acc[0] += passed(0);
                self.host.run(&mut self.acc[0], passed(0), speed, |_, _| busy.get() <= now, |_, _| busy.set(now + work(0, now)));
            }
            for (n, guest) in self.guests.iter_mut().enumerate().map(|(i, guest)| (i + 1, guest)).filter(|g| has_picture(g.0)) {
                let busy = &self.busy[n];
                guest.store.pass(passed(n) / speed);
                guest.poll();
                if guest.game.is_some() {
                    self.acc[n] += passed(n);
                }
                guest.run(&mut self.acc[n], passed(n), speed, |_, _| busy.get() <= now, |_, _| busy.set(now + work(n, now)));
            }
            let slow = std::iter::once(&self.host.slow).chain(self.guests.iter().map(|g| &g.slow));
            for (told, slow) in self.told.iter_mut().zip(slow) {
                if told.last().map_or(!slow.is_empty(), |last| last.1 != *slow) {
                    told.push((now, slow.clone()));
                }
            }
        }
    }

    /// Everybody was told the same in turn, and nothing else, …
    fn all_read(&self, what: &[Slow]) {
        for (n, told) in self.told.iter().enumerate() {
            assert!(told.iter().map(|t| &t.1).eq(what), "machine {n}: {told:?}");
        }
        assert_eq!(self.host.desyncs, 0);
    }

    /// … the last of it between these seconds.
    fn since(&self, seconds: std::ops::Range<u32>) {
        for (n, told) in self.told.iter().enumerate() {
            assert!(told.last().is_some_and(|t| seconds.contains(&(t.0 / 1000))), "machine {n}: {told:?}");
        }
    }
}

fn computer(machine: u32, name: &str) -> Slow {
    Slow { computers: vec![(machine, name.into())], lines: Vec::new() }
}

fn line(machine: u32, name: &str) -> Slow {
    Slow { computers: Vec::new(), lines: vec![(machine, name.into())] }
}

/// (on one thread, so that a busy machine does not take a tick for a long one that has to be begun early)
fn on_one_thread(test: impl FnOnce()) {
    wusel_threads::pool::with(1, test);
}

/// The computer of a guest needs 80 milliseconds for ticks of 50. The host runs ahead of it at first, then it has to wait.
#[test]
fn everybody_reads_whose_computer_is_too_slow() {
    on_one_thread(|| {
        let mut room = Room::new(25, &["Bernd", "Clara"]);
        room.play(5, |_, _| 0);
        room.play(40, |n, _| if n == 1 { 80 } else { 0 });
        room.all_read(&[computer(1, "Bernd")]);
        room.since(8..20);
        assert_eq!(room.guests[0].slow.why(room.guests[0].member), Some(Why::Computer), "he knows that it is his");
        assert_eq!(room.guests[1].slow.why(room.guests[1].member), None);
        // it stays for some seconds, and goes without having flickered
        room.play(80, |_, _| 0);
        room.all_read(&[computer(1, "Bernd"), Slow::default()]);
        room.since(48..65);
    });
}

#[test]
fn the_host_may_be_the_one() {
    on_one_thread(|| {
        let mut room = Room::new(25, &["Bernd", "Clara"]);
        room.play(5, |_, _| 0);
        room.play(30, |n, _| if n == 0 { 80 } else { 0 });
        room.all_read(&[computer(0, "Alma")]);
        room.since(7..18);
        room.play(60, |_, _| 0);
        room.all_read(&[computer(0, "Alma"), Slow::default()]);
    });
}

/// Ticks take two and a half seconds to get there. They come many at a time, and a fast computer runs them at once.
#[test]
fn a_slow_line_is_no_slow_computer() {
    on_one_thread(|| {
        let mut room = Room::new(2500, &["Bernd"]);
        room.play(60, |_, _| 0);
        room.all_read(&[line(1, "Bernd")]);
        // if nobody hears in time of what the host sends, it is the host's line
        let mut room = Room::new(2500, &["Bernd", "Clara"]);
        room.play(60, |_, _| 0);
        room.all_read(&[line(0, "Alma")]);
    });
}

#[test]
fn a_match_that_runs_names_nobody() {
    on_one_thread(|| {
        // four times as fast, and orders are to wait for a second: as many ticks as possible are kept on purpose
        let mut room = Room::new(25, &["Bernd", "Clara"]);
        (room.speed, room.host.percent) = (4.0, 400);
        room.host.set_options(Vec::new());
        room.host.set_least_delay(1000);
        room.play(40, |_, _| 0);
        room.all_read(&[]);
        // one of them stands still for some seconds, and the host another time
        let mut room = Room::new(25, &["Bernd", "Clara"]);
        let stands = |n: usize, now: u32| n == 1 && (15_000..15_060).contains(&now) || n == 0 && (40_000..40_060).contains(&now);
        room.play(70, |n, now| if stands(n, now) { 4000 } else { 0 });
        room.all_read(&[]);
    });
}

/// Eight pictures a second are the computer, also in a match so fast that only a part of their time counts.
#[test]
fn long_pictures_are_no_slow_line() {
    on_one_thread(|| {
        let mut room = Room::new(120, &["Bernd", "Clara"]);
        (room.speed, room.host.percent, room.pictures[1]) = (10.0, 1000, LONG);
        room.play(30, |_, _| 0);
        room.all_read(&[computer(1, "Bernd")]);
    });
}

/// A guest may be a tenth of a second behind the others: that is the speed, and nobody's line.
#[test]
fn a_match_too_fast_for_any_line_names_nobody() {
    on_one_thread(|| {
        let mut room = Room::new(120, &["Bernd", "Clara"]);
        (room.speed, room.host.percent) = (20.0, 2000);
        room.play(30, |_, _| 0);
        room.all_read(&[]);
    });
}

/// If nobody hears of the host in time it is not the one that could say so.
#[test]
fn beside_an_older_release_nobody_has_the_line_of_the_host() {
    on_one_thread(|| {
        let mut room = Room::new(2500, &["Bernd"]);
        room.join("Clara", Release { protocol: 29, ..Release::own() });
        room.play(50, |_, _| 0);
        room.all_read(&[]);
    });
}

/// It does not say whether it is the computer.
#[test]
fn nobody_with_an_older_release_is_named() {
    on_one_thread(|| {
        let mut room = Room::new(25, &[]);
        room.join("Bernd", Release { protocol: 29, ..Release::own() });
        room.play(40, |n, _| if n == 1 { 80 } else { 0 });
        room.all_read(&[]);
    });
}

#[test]
fn whoever_comes_later_reads_it_and_whoever_leaves_is_not_named_any_more() {
    on_one_thread(|| {
        let slow = |n: usize, _: u32| if n == 2 { 80 } else { 0 };
        let mut room = Room::new(25, &["Bernd", "Clara"]);
        room.play(30, slow);
        // a pause says nothing about anybody
        room.host.set_paused(true, 1);
        room.play(60, |_, _| 0);
        room.host.set_paused(false, 1);
        room.join("Doris", Release::own());
        room.play(62, slow);
        room.all_read(&[computer(2, "Clara")]);
        room.hub.borrow_mut().drop_link(1, 3);
        room.play(63, |_, _| 0);
        room.all_read(&[computer(2, "Clara"), Slow::default()]);
    });
}
