// SPDX-License-Identifier: GPL-3.0-or-later

//! Matches over the network on random maps, of which there is only a name: the
//! guest gets the land from the host and never needs the key.

use std::path::Path;
use std::sync::Arc;
use wusel_game::randmap::Params;
use wusel_match::ai::{Computer, S4_OWN};
use wusel_match::setup::{Device, MapData, Setup, Wish, random};
use wusel_match::{GameId, Match, Rulebook, files};
use wusel_net::lockstep::{GuestSession, Host};
use wusel_net::transport::loopback::{Endpoint, Hub};

/// Two people on the map of this name, computer players on the other places.
fn begin(game: GameId, path: &Path, book: &Rulebook) -> Match {
    let map = MapData::open(game, path).unwrap();
    let mut s = Setup::for_map(&map, "RD_", "Host", vec![game]).unwrap();
    for (local, who) in [(0, "Ann"), (1, "Ben")] {
        s.apply(0, Wish::Join { local, name: who.into(), device: Device::Mouse });
    }
    for n in 3..=s.places.len() as u8 {
        assert!(s.set_computer(n, Some(Computer::new(S4_OWN, 2))));
    }
    assert_eq!(s.problems(), vec![]);
    s.begin(&map, Some(path), book, 7).unwrap()
}

/// So many seconds of a match of two machines.
fn play(m: Match, book: &Rulebook, seconds: u32) {
    let tick_ms = m.tick_ms();
    let hub = Hub::new(60);
    let mut host = Host::new(Endpoint { id: 1, hub: hub.clone() }, m, 1, vec![2]);
    hub.borrow_mut().join(1, 2);
    let mut guest = GuestSession::new(Endpoint { id: 2, hub: hub.clone() }, 1, "test", book.clone());
    let mut acc = 0;
    for _ in 0..seconds * 100 {
        hub.borrow_mut().advance(10);
        host.poll();
        guest.poll();
        acc += 10;
        while acc >= tick_ms && host.can_tick() {
            acc -= tick_ms;
            host.tick();
        }
        while guest.try_tick() {}
    }
    // the guest may be some ticks ahead
    let theirs = guest.game.as_ref().unwrap();
    while host.game.tick() < theirs.tick() {
        host.tick();
    }
    assert!(theirs.tick() > 300, "stuck at {}", theirs.tick());
    assert_eq!((theirs.tick(), theirs.state_hash()), (host.game.tick(), host.game.state_hash()));
    assert_eq!((host.desyncs, guest.resyncs), (0, 1), "one snapshot to join");
}

#[test]
fn in_the_manner_of_settlers_iii() {
    let book = Rulebook::default();
    play(begin(GameId::S3, "RD_1G4000.s3world".as_ref(), &book), &book, 60);
}

#[test]
fn of_a_key_of_settlers_iv() {
    let Some(folder) = files::folder(GameId::S4) else { return eprintln!("skipped: no Settlers IV") };
    let book = Rulebook { s4: Some(Arc::new(wusel_game::rules::Rules::load(&folder, true).unwrap())), wl: None };
    let path = random::path_of(&Params { seed: 4711, size: 320, land: 70, minerals: 10, mirror: 3, players: 4 });
    assert!(!path.exists() && path.extension().is_some_and(|e| e == "s4world"));
    let m = begin(GameId::S4, &path, &book);
    assert_eq!(m.players(), 4);
    play(m, &book, 120);
}
