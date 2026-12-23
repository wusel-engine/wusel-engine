// SPDX-License-Identifier: GPL-3.0-or-later

//! A match of Settlers III and IV over the network: the host plays one, the guest the other.
//! Without the files of Settlers IV the test does nothing.

use std::sync::Arc;
use wusel_game::game::Command as S4Command;
use wusel_match::setup::{MapData, Setup, Tribe};
use wusel_match::{GameId, Rulebook, files};
use wusel_net::lockstep::{GuestSession, Host};
use wusel_net::transport::loopback::{Endpoint, Hub};
use wusel_s3::command::Command as S3Command;
use wusel_s3::kinds::BuildingKind;

#[test]
fn settlers_3_and_4_over_the_network() {
    let Some(folder) = files::folder(GameId::S4) else {
        eprintln!("skipped: no Settlers IV");
        return;
    };
    let path = folder.join("Map/Multiplayer/Rush Me.map");
    let map = MapData::open(GameId::S4, &path).unwrap();
    let book = || Rulebook { s4: Some(Arc::new(wusel_game::rules::Rules::load(&folder, true).unwrap())), wl: None };
    let mut setup = Setup::for_map(&map, "Test", "Host", vec![GameId::S3, GameId::S4]).unwrap();
    for (i, game) in [(0, GameId::S3), (1, GameId::S4)] {
        (setup.places[i].tribe, setup.places[i].team) = (Some(Tribe { game, number: 1 }), i as u8 + 1);
        setup.places[i].computer = wusel_match::ai::stand_in(Tribe { game: GameId::S4, number: 0 });
    }
    // (only so that the places count as taken; the orders come from here)
    let mut m = setup.begin(&map, Some(&path), &book(), 5).unwrap();
    m.set_computer(1, None);
    m.set_computer(2, None);
    assert_eq!((m.game_of(1), m.game_of(2)), (GameId::S3, GameId::S4));
    let at = wusel_s3::opening::best_site(m.s3().unwrap().read().unwrap(), 0, BuildingKind::Lumberjack).unwrap();

    let tick_ms = m.tick_ms();
    let hub = Hub::new(60);
    let mut host = Host::new(Endpoint { id: 1, hub: hub.clone() }, m, 1, vec![2]);
    hub.borrow_mut().join(1, 2);
    let mut guest = GuestSession::new(Endpoint { id: 2, hub: hub.clone() }, 1, "test", book());
    let mut acc = 0;
    for ms in (0..30_000).step_by(10) {
        hub.borrow_mut().advance(10);
        host.poll();
        guest.poll();
        acc += 10;
        while acc >= tick_ms && host.can_tick() {
            acc -= tick_ms;
            host.tick();
        }
        while guest.try_tick() {}
        if ms == 3000 {
            host.command(S3Command::Build { kind: BuildingKind::Lumberjack, at });
            guest.command(S4Command::Wander { player: 2, on: true });
        }
    }
    // the guest may be some ticks ahead
    let to = guest.game.as_ref().unwrap().tick();
    while host.game.tick() < to {
        host.tick();
    }
    let theirs = guest.game.as_ref().unwrap();
    assert!(to > 400, "stuck at {to}");
    assert_eq!((theirs.tick(), theirs.state_hash()), (host.game.tick(), host.game.state_hash()));
    assert_eq!((host.desyncs, guest.resyncs), (0, 1), "one snapshot to join");
    let huts = theirs.s3().unwrap().buildings.iter().filter(|b| b.kind == BuildingKind::Lumberjack).count();
    assert_eq!(huts, 1, "the host's order");
}
