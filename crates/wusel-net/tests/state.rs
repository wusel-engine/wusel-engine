// SPDX-License-Identifier: GPL-3.0-or-later

//! To pack the state of a big match for a guest takes long: the match goes on meanwhile. On a small
//! land that needs no files; what takes long here is that no thread has time.

use std::sync::mpsc::{Sender, channel};
use std::time::{Duration, Instant};
use wusel_match::live::Live;
use wusel_match::{Match, Rulebook};
use wusel_net::lockstep::{GuestSession, Host, MAX_LEAD};
use wusel_net::transport::loopback::{Endpoint, Hub};
use wusel_s2::commands::Command;
use wusel_s2::data::Nation;
use wusel_s2::geometry::{Pt, Size};
use wusel_s2::ground::{Land, S2Ground, Surface};
use wusel_s2::settings::{PlayerSetup, Settings};
use wusel_s2::State;
use wusel_threads::pool::{self, Later};

fn two_on_a_meadow() -> Match {
    let players = [Nation::Romans, Nation::Vikings].map(PlayerSetup::human);
    let land = Land::S2(S2Ground::flat(Size::new(64, 64), Surface::MEADOW));
    let mut state = State::new(land, &players, Settings::default()).unwrap();
    state.start(&[Some(Pt::new(16, 16)), Some(Pt::new(48, 48))]).unwrap();
    state.into()
}

/// The only other thread has something to do until it hears that it is enough.
fn no_time() -> (Sender<()>, Later<bool>) {
    let (enough, wait) = channel();
    let work = pool::later(move || wait.recv().is_ok());
    while !work.is_running() {
        std::thread::sleep(Duration::from_millis(1));
    }
    (enough, work)
}

fn time_again((enough, work): (Sender<()>, Later<bool>)) {
    enough.send(()).unwrap();
    assert!(work.get());
}

#[test]
fn the_match_goes_on_while_its_state_is_packed() {
    pool::set(2);
    let hub = Hub::new(20);
    hub.borrow_mut().real_time = true;
    let mut host = Host::new(Endpoint { id: 1, hub: hub.clone() }, two_on_a_meadow(), 1, vec![2]);
    let mut guest = GuestSession::new(Endpoint { id: 2, hub: hub.clone() }, 1, "test", Rulebook::default());
    let turn = |host: &mut Host<Endpoint>, guest: &mut GuestSession<Endpoint>| {
        hub.borrow_mut().advance(10);
        host.poll();
        guest.poll();
        if host.can_tick() {
            host.tick();
        }
        while guest.try_tick() {}
    };
    let until = |host: &mut Host<Endpoint>, guest: &mut GuestSession<Endpoint>, states: u32| {
        let began = Instant::now();
        while guest.resyncs < states {
            assert!(began.elapsed().as_secs() < 60, "the state does not come");
            turn(host, guest);
            std::thread::sleep(Duration::from_millis(1));
        }
    };

    // somebody joins
    let busy = no_time();
    hub.borrow_mut().join(1, 2);
    for _ in 0..MAX_LEAD - 2 {
        turn(&mut host, &mut guest);
    }
    assert_eq!((host.game.tick(), guest.game.is_some()), (MAX_LEAD - 2, false));
    time_again(busy);
    until(&mut host, &mut guest, 1);
    for _ in 0..100 {
        turn(&mut host, &mut guest);
    }
    assert_eq!((host.desyncs, host.resyncs, guest.resyncs), (0, 1, 1));

    // somebody has another state: until the right one comes, many ticks later, they play on, and all
    // that they say about theirs is known already
    let busy = no_time();
    let mut wrong = guest.game.as_ref().unwrap().s2().unwrap().clone();
    wrong.command(1, &Command::SetFlag { at: Pt::new(46, 48) }).unwrap(); // (the second player)
    guest.game = Some(Live::from(Match::from(wrong)));
    let from = host.game.tick();
    for _ in 0..6 * MAX_LEAD {
        turn(&mut host, &mut guest);
    }
    assert!(host.game.tick() > from + 5 * MAX_LEAD, "from {from} to {} only", host.game.tick());
    assert_eq!((host.desyncs, host.resyncs, guest.resyncs), (1, 2, 1));
    time_again(busy);
    until(&mut host, &mut guest, 2);
    for _ in 0..200 {
        turn(&mut host, &mut guest);
    }
    assert_eq!((host.desyncs, host.resyncs, guest.resyncs), (1, 2, 2));

    // (what is under way arrives, and the host plays as far as that)
    for _ in 0..20 {
        hub.borrow_mut().advance(10);
        guest.poll();
        while guest.try_tick() {}
    }
    let theirs = guest.game.as_ref().unwrap();
    while host.game.tick() < theirs.tick() {
        host.tick();
    }
    assert_eq!((theirs.tick(), theirs.state_hash()), (host.game.tick(), host.game.state_hash()));
}
