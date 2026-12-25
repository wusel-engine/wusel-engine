//! Network games with changed numbers of buildings and units: everybody sees
//! them in the lobby and plays with them, also those who come later, get the
//! state again, take over from the host or load the savegame.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use wusel_formats::{install, map::MapFile};
use wusel_game::game::Command;
use wusel_game::randmap;
use wusel_game::rules::Rules;
use wusel_match::setup::{MapData, Setup, Wish};
use wusel_match::{Changes, GameId, Match};
use wusel_net::lobby::HostLobby;
use wusel_net::lockstep::{GuestSession, Host, game_bytes, game_from_save};
use wusel_net::transport::loopback::{Endpoint, Hub};

type Net = Rc<RefCell<Hub>>;

fn rules() -> Option<Arc<Rules>> {
    static R: std::sync::OnceLock<Option<Arc<Rules>>> = std::sync::OnceLock::new();
    R.get_or_init(|| {
        let found = install::find().map(|d| Arc::new(Rules::load(&d, true).unwrap()));
        if found.is_none() {
            eprintln!("skipped: no files of Settlers IV");
        }
        found
    })
    .clone()
}

fn changed(list: &[(&str, i32)]) -> Changes {
    Changes(list.iter().map(|&(n, v)| (n.to_owned(), v)).collect())
}

fn changes() -> Changes {
    changed(&[("woodcutter.cost.boards", 7), ("1/woodcutter.cost.boards", 3), ("workers.step", 8 * 71), ("settlers.pause", 10 * 71)])
}

fn guest(hub: &Net, id: u32, host: u32, rules: &Arc<Rules>) -> GuestSession<Endpoint> {
    GuestSession::new(Endpoint { id, hub: hub.clone() }, host, "test", rules.clone())
}

fn run(hub: &Net, host: &mut Host<Endpoint>, guests: &mut [&mut GuestSession<Endpoint>], ms: u32) {
    for i in 0..ms / 10 {
        hub.borrow_mut().advance(10);
        host.poll();
        if i % 7 == 0 && host.can_tick() {
            host.tick();
        }
        for g in guests.iter_mut() {
            g.poll();
            while g.try_tick() {}
        }
    }
}

/// Everybody at the same tick with the same state.
fn same(hub: &Net, host: &mut Host<Endpoint>, guests: &mut [&mut GuestSession<Endpoint>]) {
    for _ in 0..100 {
        hub.borrow_mut().advance(10);
        host.poll();
        for g in guests.iter_mut() {
            g.poll();
            while g.try_tick() {}
        }
    }
    let most = guests.iter().map(|g| g.game.as_ref().unwrap().tick()).max().unwrap();
    while host.game.tick() < most {
        host.tick();
    }
    for g in guests.iter() {
        let m = g.game.as_ref().unwrap();
        assert_eq!((m.tick(), m.state_hash()), (host.game.tick(), host.game.state_hash()), "player {}", g.player);
        check(m);
    }
}

/// The match is played with the changes.
fn check(m: &Match) {
    assert_eq!(m.changes(GameId::S4), &changes());
    let g = m.s4().unwrap();
    assert_eq!([0, 1, 2].map(|tribe| g.building_info(tribe, 1).unwrap().boards), [7, 3, 7]);
}

fn lobby(hub: &Net, rules: &Arc<Rules>) -> (HostLobby<Endpoint>, MapData) {
    let p = randmap::Params { seed: 3, size: 256, land: 60, players: 3, ..Default::default() };
    let map = MapFile::parse(randmap::generate(&p)).unwrap();
    let mut setup = Setup::for_s4(&map, "Test", "host", vec![GameId::S4]).unwrap();
    // the host's preset
    let stats = wusel_game::numbers::stats(rules);
    assert_eq!(changes().report(&stats), Default::default());
    setup.set_changes(GameId::S4, changes());
    (HostLobby::new(Endpoint { id: 1, hub: hub.clone() }, setup), MapData::S4(Box::new(map)))
}

#[test]
fn a_network_game_with_changes() {
    let Some(rules) = rules() else { return };
    let hub = Hub::new(30);
    let (mut lobby, map) = lobby(&hub, &rules);
    hub.borrow_mut().join_as(1, 2, "alice");
    hub.borrow_mut().join_as(1, 3, "bob");
    let (mut a, mut b) = (guest(&hub, 2, 1, &rules), guest(&hub, 3, 1, &rules));
    let pump = |lobby: &mut HostLobby<Endpoint>, a: &mut GuestSession<Endpoint>, b: &mut GuestSession<Endpoint>| {
        for _ in 0..30 {
            hub.borrow_mut().advance(10);
            lobby.poll(|_, p| Some(format!("guest{p}")));
            a.poll();
            b.poll();
        }
    };
    pump(&mut lobby, &mut a, &mut b);
    assert_eq!(b.lobby.as_ref().unwrap().changes[&GameId::S4], changes(), "guests see them");
    // the host changes its mind, also about all numbers at once
    let mut all = Changes::default();
    for s in &wusel_game::numbers::stats(&rules) {
        all.set(s, s.max);
    }
    lobby.change(|s| s.set_changes(GameId::S4, all.clone()));
    pump(&mut lobby, &mut a, &mut b);
    assert_eq!(a.lobby.as_ref().unwrap().changes[&GameId::S4], all);
    lobby.change(|s| s.set_changes(GameId::S4, changes()));
    a.wish(Wish::Ready { local: 0, on: true });
    pump(&mut lobby, &mut a, &mut b);
    assert_eq!(a.lobby.as_ref().unwrap().changes[&GameId::S4], changes());

    let game = lobby.setup.begin(&map, None, &rules.clone().into(), 0).unwrap();
    let mut host = lobby.start(game, 2);
    run(&hub, &mut host, &mut [&mut a, &mut b], 1000);
    for player in 1..=3 {
        host.command(Command::Wander { player, on: true });
    }
    a.command(Command::Wander { player: a.player, on: true });
    run(&hub, &mut host, &mut [&mut a, &mut b], 9000);
    // one gets the state again
    a.game.as_mut().unwrap().get_mut().s4_mut().unwrap().rng.state ^= 0xdead_beef;
    run(&hub, &mut host, &mut [&mut a, &mut b], 9000);
    assert_eq!((host.desyncs, a.resyncs, b.resyncs), (1, 2, 1));
    same(&hub, &mut host, &mut [&mut a, &mut b]);
    check(&host.game);

    // a savegame: the state in its own format, and the rest
    let saved = (game_bytes(host.game.s4().unwrap()), host.game.extras());
    let (g, from) = game_from_save(&saved.0, wusel_game::SAVE_FORMAT, rules.clone()).unwrap();
    assert!(from.is_none());
    let mut loaded = Match::from(g);
    loaded.set_extras(&saved.1).unwrap();
    check(&loaded);
    assert_eq!(loaded.to_bytes(), host.game.to_bytes());

    // the host goes away, a guest takes over
    drop(host);
    hub.borrow_mut().drop_link(1, 2);
    hub.borrow_mut().drop_link(1, 3);
    a.poll();
    b.poll();
    let mut host = Host::from_guest(a).expect("roster and game");
    hub.borrow_mut().join_as(2, 3, "bob");
    run(&hub, &mut host, &mut [&mut b], 6000);
    same(&hub, &mut host, &mut [&mut b]);
    check(&host.game);
    assert_eq!(host.desyncs, 0);
    let roster = host.roster();

    // somebody hosts the savegame again
    let hub = Hub::new(20);
    let mut host = Host::resume(Endpoint { id: 10, hub: hub.clone() }, loaded, &roster, Some("alice"));
    host.paused = 0;
    hub.borrow_mut().join_as(10, 11, "bob");
    let mut b = guest(&hub, 11, 10, &rules);
    run(&hub, &mut host, &mut [&mut b], 5000);
    same(&hub, &mut host, &mut [&mut b]);
    check(&host.game);
}

/// A machine whose files have other numbers is told apart as without changes:
/// by its state.
#[test]
fn other_files_are_noticed() {
    let Some(rules) = rules() else { return };
    for changes in [Changes::default(), changes()] {
        let hub = Hub::new(30);
        let (mut lobby, map) = lobby(&hub, &rules);
        lobby.setup.set_changes(GameId::S4, changes);
        let mut other = rules.with_changes(&changed(&[("carrier.step", 11 * 71), ("carrier.step.path", 11 * 71), ("carrier.step.road", 11 * 71)]));
        other.forget_original();
        let other = Arc::new(other);
        hub.borrow_mut().join(1, 2);
        let mut a = guest(&hub, 2, 1, &other);
        for _ in 0..30 {
            hub.borrow_mut().advance(10);
            lobby.poll(|_, p| Some(format!("guest{p}")));
            a.poll();
        }
        let game = lobby.setup.begin(&map, None, &rules.clone().into(), 0).unwrap();
        let mut host = lobby.start(game, 2);
        host.command(Command::Wander { player: 1, on: true });
        run(&hub, &mut host, &mut [&mut a], 10_000);
        assert!(host.desyncs > 0);
        assert_ne!(a.game.as_ref().unwrap().s4().unwrap().rules().hash, host.game.s4().unwrap().rules().hash);
    }
}
