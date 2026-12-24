// SPDX-License-Identifier: GPL-3.0-or-later

//! A match of Widelands on a map of Settlers II over the network. Without the files of both
//! games the test does nothing.

use wusel_match::setup::{Device, MapData, Setup, Tribe, Wish};
use wusel_match::{GameId, Match, Order, Rulebook, files};
use wusel_net::lockstep::{GuestSession, Host};
use wusel_net::transport::loopback::{Endpoint, Hub};

/// The first hut that a player can build near the place to begin.
fn hut(m: &Match, player: u8, name: &str) -> Order {
    let s = m.wl().unwrap();
    let home = s.things().find_map(|(id, t)| s.as_building(id).filter(|_| t.owner == player)).unwrap().at;
    let kind = s.data.building(name).unwrap();
    let mut trial = s.clone();
    let at = s.ground.region(home, 12).find(|at| trial.obey(player, &wusel_wl::Order::Build { at: *at, kind }));
    Order::Wl(wusel_wl::Order::Build { at: at.expect("room for a hut"), kind })
}

#[test]
fn widelands_on_a_map_of_settlers_2_over_the_network() {
    let (Some(folder), Some(_)) = (files::folder(GameId::S2), files::folder(GameId::Wl)) else {
        eprintln!("skipped: no files of both games");
        return;
    };
    let path = wusel_formats_s2::resolve(&folder, "DATA/MAPS3/KARTE10.WLD");
    let map = MapData::open(GameId::S2, &path).unwrap();
    let mut setup = Setup::for_map(&map, "Test", "Host", files::installed()).unwrap();
    assert!(setup.set_rules(GameId::Wl));
    for (local, number) in [(0, 0), (1, 4)] {
        setup.apply(0, Wish::Join { local, name: format!("P{local}"), device: Device::Mouse });
        setup.apply(0, Wish::Tribe { local, tribe: Some(Tribe { game: GameId::Wl, number }) });
    }
    let m = setup.begin(&map, Some(&path), &Rulebook::default(), 5).unwrap();
    let orders = [hut(&m, 1, "barbarians_lumberjacks_hut"), hut(&m, 2, "amazons_woodcutters_hut")];

    let tick_ms = m.tick_ms();
    let hub = Hub::new(60);
    let mut host = Host::new(Endpoint { id: 1, hub: hub.clone() }, m, 1, vec![2]);
    hub.borrow_mut().join(1, 2);
    let mut guest = GuestSession::new(Endpoint { id: 2, hub: hub.clone() }, 1, "test", Rulebook::default());
    let mut acc = 0;
    for ms in (0..60_000).step_by(10) {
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
            host.command(orders[0].clone());
            guest.command(orders[1].clone());
        }
    }
    // the guest may be some ticks ahead
    let to = guest.game.as_ref().unwrap().tick();
    while host.game.tick() < to {
        host.tick();
    }
    let theirs = guest.game.as_ref().unwrap();
    assert!(u64::from(to) * u64::from(tick_ms) > 50_000, "stuck at {to}");
    assert_eq!((theirs.tick(), theirs.state_hash()), (host.game.tick(), host.game.state_hash()));
    assert_eq!((host.desyncs, guest.resyncs), (0, 1), "one snapshot to join");
    let state = theirs.wl().unwrap();
    let houses = |player: u8| state.things().filter(|(id, t)| t.owner == player && state.as_building(*id).is_some()).count();
    assert_eq!([houses(1), houses(2)], [2, 2], "everybody's order");
    // the guest knows the looks of the map without its file
    let nodes = state.ground.size.count();
    let look = |m: &Match| (m.scenery().landscape(), m.scenery().triangles(nodes).map(<[_]>::to_vec), m.scenery().objects().collect::<Vec<_>>());
    assert!(look(theirs) == look(&host.game) && look(theirs).1.is_some() && !look(theirs).2.is_empty());
}
