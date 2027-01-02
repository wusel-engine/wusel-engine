use wusel_formats::{install, map::MapFile};

fn rules() -> std::sync::Arc<wusel_game::rules::Rules> {
    static R: std::sync::OnceLock<std::sync::Arc<wusel_game::rules::Rules>> =
        std::sync::OnceLock::new();
    R.get_or_init(|| {
        std::sync::Arc::new(wusel_game::rules::Rules::load(&install::find().unwrap(), true).unwrap())
    })
    .clone()
}
use wusel_game::game::{Command, Game};
use wusel_match::setup::MapData;
use wusel_match::signals::Signal;
use wusel_match::Match;
use wusel_net::lockstep::{GuestSession, Host, Line, is_same_match};
use wusel_net::transport::loopback::{Endpoint, Hub};

/// The guests are behind by as long as the line takes, less what orders wait at the host. What is still on its way comes now,
/// while the host stands still, and then the host runs what it has sent already: all are on the same tick.
fn come_together(hub: &std::cell::RefCell<Hub>, host: &mut Host<Endpoint>, guests: &mut [GuestSession<Endpoint>], mut on_tick: impl FnMut(Option<usize>, &Match)) {
    for _ in 0..50 {
        hub.borrow_mut().advance(10);
        host.poll();
        for (i, g) in guests.iter_mut().enumerate() {
            g.poll();
            while g.try_tick() {
                on_tick(Some(i), g.game.as_ref().unwrap());
            }
        }
    }
    let most = guests.iter().map(|g| g.game.as_ref().unwrap().tick()).max().unwrap();
    while host.game.tick() < most {
        host.tick();
        on_tick(None, &host.game);
    }
    for g in guests {
        assert_eq!(g.game.as_ref().unwrap().tick(), host.game.tick(), "player {}", g.player);
    }
}

#[test]
fn three_players_stay_in_sync_and_recover_from_desync() {
    let Some(d) = install::find() else { return };
    let map = MapFile::open(&d.join("Map/Multiplayer/SixPack.map")).unwrap();
    let game = Game::from_map(&map, rules()).unwrap();
    let hub = Hub::new(60);
    let mut host = Host::new(
        Endpoint {
            id: 1,
            hub: hub.clone(),
        },
        game,
        1,
        vec![2, 3, 4],
    );
    hub.borrow_mut().join(1, 2);
    hub.borrow_mut().join(1, 3);
    let mut guests = vec![
        GuestSession::new(
            Endpoint {
                id: 2,
                hub: hub.clone(),
            },
            1,
            "test",
            rules(),
        ),
        GuestSession::new(
            Endpoint {
                id: 3,
                hub: hub.clone(),
            },
            1,
            "test",
            rules(),
        ),
    ];
    let mut host_acc = 0;
    let mut corrupted = false;
    for ms in (0..60_000).step_by(10) {
        hub.borrow_mut().advance(10);
        host.poll();
        for g in &mut guests {
            g.poll();
        }
        host_acc += 10;
        while host_acc >= 71 && host.can_tick() {
            host_acc -= 71;
            host.tick();
        }
        for g in &mut guests {
            while g.try_tick() {}
        }
        if ms == 2000 {
            host.command(Command::Wander {
                player: 1,
                on: true,
            });
            guests[0].command(Command::Wander {
                player: 2,
                on: true,
            });
            guests[1].command(Command::Wander {
                player: 3,
                on: true,
            });
            // a guest trying to control someone else's settlers is ignored
            guests[1].command(Command::Wander {
                player: 1,
                on: false,
            });
        }
        if ms == 20_000 && !corrupted {
            if let Some(g) = guests[0].game.as_mut().and_then(|g| g.get_mut().s4_mut()) {
                g.rng.state ^= 0xdead_beef; // simulate a desync
                corrupted = true;
            }
        }
    }
    // let everybody finish the outstanding ticks
    for _ in 0..200 {
        hub.borrow_mut().advance(10);
        host.poll();
        for g in &mut guests {
            g.poll();
            while g.try_tick() {}
        }
    }
    // bring the host up to the guests (they may run up to `delay` ticks ahead)
    let gmax = guests
        .iter()
        .map(|g| g.game.as_ref().unwrap().tick())
        .max()
        .unwrap();
    while host.game.tick() < gmax {
        host.tick();
    }
    let ht = host.game.tick();
    eprintln!(
        "host tick {ht}, delay {}, resyncs {}, desyncs {}",
        host.delay, host.resyncs, host.desyncs
    );
    assert_eq!(host.desyncs, 1);
    let what = host.last_desync.clone().unwrap();
    eprintln!("desync report: {what}");
    assert!(what.contains("rng"), "{what}");
    assert!(ht > 700, "host stalled at {ht}");
    for (i, g) in guests.iter().enumerate() {
        let gg = g.game.as_ref().expect("guest has a game");
        eprintln!(
            "guest {i}: player {}, tick {}, resyncs {}",
            g.player, gg.tick(), g.resyncs
        );
        assert_eq!(gg.tick(), ht);
        assert_eq!(gg.state_hash(), host.game.state_hash(), "guest {i} differs");
    }
    // join snapshot + the desync recovery
    assert_eq!(guests[0].resyncs, 2);
    assert_eq!(guests[1].resyncs, 1);
    // player 1's settlers wander although guest 3 tried to switch them off
    let wandering = host
        .game
        .s4()
        .unwrap()
        .entities
        .iter()
        .filter(|e| {
            e.owner == 1 && matches!(&e.kind, wusel_game::entity::Kind::Settler(s) if s.wander)
        })
        .count();
    assert!(wandering > 0);
}

#[test]
fn lobby_then_synchronized_start() {
    use wusel_match::GameId;
    use wusel_match::setup::{Problem, Setup, Tribe, Wish};
    use wusel_net::lobby::HostLobby;
    let Some(d) = install::find() else { return };
    let map = MapFile::open(&d.join("Map/Multiplayer/Alien.map")).unwrap();
    let hub = Hub::new(30);
    let setup = Setup::for_s4(&map, "Marathon", "host", vec![GameId::S4]).unwrap();
    let mut lobby = HostLobby::new(
        Endpoint {
            id: 1,
            hub: hub.clone(),
        },
        setup,
    );
    hub.borrow_mut().join(1, 2);
    hub.borrow_mut().join(1, 3);
    let mut guests = vec![
        GuestSession::new(
            Endpoint {
                id: 2,
                hub: hub.clone(),
            },
            1,
            "test",
            rules(),
        ),
        GuestSession::new(
            Endpoint {
                id: 3,
                hub: hub.clone(),
            },
            1,
            "test",
            rules(),
        ),
    ];
    let pump = |lobby: &mut HostLobby<Endpoint>, guests: &mut Vec<GuestSession<Endpoint>>| {
        for _ in 0..20 {
            hub.borrow_mut().advance(10);
            lobby.poll(|_, p| Some(format!("guest{p}")));
            for g in guests.iter_mut() {
                g.poll();
            }
        }
    };
    pump(&mut lobby, &mut guests);
    // guest 2 picks Vikings (if its slot's tribe is open), says hello
    let vikings = Tribe { game: GameId::S4, number: 1 };
    guests[0].wish(Wish::Tribe { local: 0, tribe: Some(vikings) });
    guests[0].say("hi");
    pump(&mut lobby, &mut guests);
    let st = guests[1].lobby.clone().expect("lobby state");
    eprintln!("lobby: {:?}", st);
    assert_eq!(st.players(), [1, 2, 3]);
    assert_eq!(guests[1].chat.last().map(|c| c.text.as_str()), Some("hi"));
    let viking = guests[0].player;
    assert_eq!(st.at(viking).next().unwrap().name, "guest2");
    // everybody told the host which games they have
    assert!(!st.problems().iter().any(|p| matches!(p, Problem::Files { .. })), "{:?}", st.problems());
    // start
    let game = lobby.setup.begin(&MapData::S4(Box::new(map)), None, &rules().into(), 0).unwrap();
    let mut host = lobby.start(game, 2);
    for _ in 0..400 {
        hub.borrow_mut().advance(10);
        host.poll();
        if host.can_tick() {
            host.tick();
        }
        for g in guests.iter_mut() {
            g.poll();
            while g.try_tick() {}
        }
    }
    assert!(host.game.tick() > 300);
    come_together(&hub, &mut host, &mut guests, |_, _| {});
    for g in &guests {
        assert_eq!(g.game.as_ref().unwrap().state_hash(), host.game.state_hash());
    }
    assert_eq!(host.desyncs, 0);
    if !st.place(viking).unwrap().fixed {
        assert_eq!(host.game.s4().unwrap().tribe_of(viking), 1);
    }
    // the empty seat is closed: no start settlement for it
    let settlers = |p: u8| {
        host.game
            .s4()
            .unwrap()
            .entities
            .iter()
            .filter(|e| e.owner == p && matches!(e.kind, wusel_game::entity::Kind::Settler(_)))
            .count()
    };
    eprintln!(
        "settlers per player: {:?}",
        (1..=4).map(settlers).collect::<Vec<_>>()
    );
    for p in 1..=4u8 {
        assert_eq!(settlers(p) > 0, st.taken(p), "player {p}");
    }
    eprintln!("started together, tick {}", host.game.tick());
}

/// A guest whose link dies is not waited for forever; when it reconnects
/// (under a new peer id, same account) it gets its own seat back and is
/// brought up to date with a snapshot.
#[test]
fn stalled_guest_detaches_and_reconnects_to_its_seat() {
    let Some(d) = install::find() else { return };
    let map = MapFile::open(&d.join("Map/Multiplayer/SixPack.map")).unwrap();
    let game = Game::from_map(&map, rules()).unwrap();
    let hub = Hub::new(40);
    let mut host = Host::new(
        Endpoint {
            id: 1,
            hub: hub.clone(),
        },
        game,
        1,
        vec![2, 3, 4],
    );
    host.stall_detach = std::time::Duration::ZERO;
    hub.borrow_mut().join_as(1, 2, "alice");
    hub.borrow_mut().join_as(1, 3, "bob");
    hub.borrow_mut().names = [(2, "Alice".to_string()), (3, "Bob".to_string())].into();
    host.name = "Hanna".into();
    let mk = |id| {
        GuestSession::new(
            Endpoint {
                id,
                hub: hub.clone(),
            },
            1,
            "test",
            rules(),
        )
    };
    let mut guests = vec![mk(2), mk(3)];
    let mut acc = 0;
    let mut step =
        |host: &mut Host<Endpoint>, guests: &mut Vec<GuestSession<Endpoint>>, ms: u32| {
            for _ in 0..ms / 10 {
                hub.borrow_mut().advance(10);
                host.poll();
                for g in guests.iter_mut() {
                    g.poll();
                }
                acc += 10;
                while acc >= 71 && host.can_tick() {
                    acc -= 71;
                    host.tick();
                }
                for g in guests.iter_mut() {
                    while g.try_tick() {}
                }
            }
        };
    step(&mut host, &mut guests, 5_000);
    let bob = guests[1].player;
    let t_cut = host.game.tick();
    // bob's network goes dark: the host must not stall
    hub.borrow_mut().cut.insert(3);
    step(&mut host, &mut guests, 10_000);
    assert_eq!(host.lagging(), vec![bob]);
    assert!(
        host.game.tick() > t_cut + 100,
        "host stalled at {}",
        host.game.tick()
    );
    // the transport times the link out; bob rejoins under a new peer id
    hub.borrow_mut().drop_link(1, 3);
    step(&mut host, &mut guests, 500);
    assert!(guests[1].host_lost);
    assert_eq!(host.game.ai_level(bob), 2, "the computer plays for bob");
    hub.borrow_mut().cut.clear();
    // (his program was started again, and the new connection does not say what he is called)
    guests[1] = mk(7);
    hub.borrow_mut().join_as(1, 7, "bob");
    // a newcomer gets a fresh seat, not bob's
    hub.borrow_mut().names.insert(8, "Carol".into());
    hub.borrow_mut().join_as(1, 8, "carol");
    guests.push(mk(8));
    step(&mut host, &mut guests, 5_000);
    assert!(!guests[1].host_lost);
    assert_eq!(guests[1].player, bob, "bob got his seat back");
    assert_eq!(host.game.ai_level(bob), 0, "bob plays again");
    assert_ne!(guests[2].player, bob);
    assert!(host.lagging().is_empty());
    // everybody knows everybody's name, also who has just come back
    assert_eq!(host.name_of(7, bob).as_deref(), Some("Bob"));
    for g in &guests {
        let names = g.names();
        let of = |p: u8| names.get(&p).map(String::as_str);
        assert_eq!((of(1), of(guests[0].player)), (Some("Hanna"), Some("Alice")));
        assert_eq!((of(bob), of(guests[2].player)), (Some("Bob"), Some("Carol")));
    }
    // settle and compare
    for _ in 0..200 {
        hub.borrow_mut().advance(10);
        host.poll();
        for g in &mut guests {
            g.poll();
            while g.try_tick() {}
        }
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
        let gg = g.game.as_ref().unwrap();
        eprintln!(
            "guest {i}: player {} tick {} resyncs {}",
            g.player, gg.tick(), g.resyncs
        );
        assert_eq!(gg.tick(), host.game.tick());
        assert_eq!(gg.state_hash(), host.game.state_hash(), "guest {i} differs");
    }
    assert_eq!(host.desyncs, 0);
}

/// The host goes away; the first guest in the roster takes over and the
/// other guest continues with it in its own seat.
#[test]
fn host_migration() {
    let Some(d) = install::find() else { return };
    let map = MapFile::open(&d.join("Map/Multiplayer/SixPack.map")).unwrap();
    let game = Game::from_map(&map, rules()).unwrap();
    let hub = Hub::new(30);
    let mut host = Host::new(
        Endpoint {
            id: 1,
            hub: hub.clone(),
        },
        game,
        1,
        vec![2, 3, 4],
    );
    hub.borrow_mut().join_as(1, 2, "alice");
    hub.borrow_mut().join_as(1, 3, "bob");
    let mk = |id| {
        GuestSession::new(
            Endpoint {
                id,
                hub: hub.clone(),
            },
            1,
            "test",
            rules(),
        )
    };
    let (mut a, mut b) = (mk(2), mk(3));
    let mut acc = 0;
    for ms in (0..6000).step_by(10) {
        hub.borrow_mut().advance(10);
        host.poll();
        a.poll();
        b.poll();
        acc += 10;
        while acc >= 71 && host.can_tick() {
            acc -= 71;
            host.tick();
        }
        while a.try_tick() {}
        while b.try_tick() {}
        if ms == 1000 {
            b.command(Command::Wander {
                player: 3,
                on: true,
            });
        }
    }
    assert_eq!(a.successors(), vec![2, 3]);
    let (pa, pb) = (a.player, b.player);
    // the host vanishes
    drop(host);
    hub.borrow_mut().drop_link(1, 2);
    hub.borrow_mut().drop_link(1, 3);
    a.poll();
    b.poll();
    assert!(a.host_lost && b.host_lost);
    // alice (first in line) hosts; bob joins her room
    let mut h2 = Host::from_guest(a).expect("roster and game");
    assert_eq!(h2.player, pa);
    hub.borrow_mut().join_as(2, 3, "bob");
    for ms in (0..6000).step_by(10) {
        hub.borrow_mut().advance(10);
        h2.poll();
        b.poll();
        acc += 10;
        while acc >= 71 && h2.can_tick() {
            acc -= 71;
            h2.tick();
        }
        while b.try_tick() {}
        if ms == 1000 {
            b.command(Command::Wander {
                player: 3,
                on: false,
            });
        }
    }
    assert!(!b.host_lost);
    assert_eq!(b.player, pb, "bob kept his seat");
    for _ in 0..100 {
        hub.borrow_mut().advance(10);
        h2.poll();
        b.poll();
        while b.try_tick() {}
    }
    let bt = b.game.as_ref().unwrap().tick();
    while h2.game.tick() < bt {
        h2.tick();
    }
    eprintln!(
        "new host tick {}, bob tick {bt}, bob resyncs {}",
        h2.game.tick(), b.resyncs
    );
    assert_eq!(b.game.as_ref().unwrap().state_hash(), h2.game.state_hash());
    assert_eq!(h2.desyncs, 0);
    assert!(h2.game.tick() > 120);
}

/// In-game chat is relayed by the host; a pause stops everybody and resumes.
#[test]
fn chat_and_pause() {
    let Some(d) = install::find() else { return };
    let map = MapFile::open(&d.join("Map/Multiplayer/SixPack.map")).unwrap();
    let game = Game::from_map(&map, rules()).unwrap();
    let hub = Hub::new(20);
    let mut host = Host::new(
        Endpoint {
            id: 1,
            hub: hub.clone(),
        },
        game,
        1,
        vec![2, 3],
    );
    hub.borrow_mut().join_as(1, 2, "alice");
    hub.borrow_mut().join_as(1, 3, "bob");
    let mk = |id| {
        GuestSession::new(
            Endpoint {
                id,
                hub: hub.clone(),
            },
            1,
            "test",
            rules(),
        )
    };
    let mut gs = vec![mk(2), mk(3)];
    let mut acc = 0;
    let mut run = |host: &mut Host<Endpoint>, gs: &mut Vec<GuestSession<Endpoint>>, ms: u32| {
        for _ in 0..ms / 10 {
            hub.borrow_mut().advance(10);
            host.poll();
            for g in gs.iter_mut() {
                g.poll();
                while g.try_tick() {}
            }
            acc += 10;
            while acc >= 71 && host.can_tick() {
                acc -= 71;
                host.tick();
            }
        }
    };
    run(&mut host, &mut gs, 1000);
    gs[0].say("hello");
    host.say("hi all");
    run(&mut host, &mut gs, 500);
    for g in &gs {
        let texts: Vec<&str> = g.chat.iter().map(|c| c.text.as_str()).collect();
        assert!(
            texts.contains(&"hello") && texts.contains(&"hi all"),
            "{texts:?}"
        );
    }
    // to some only: whoever is not meant does not even get it
    let last = |chat: &[Line]| chat.last().map(|l| (l.by, l.text.clone(), l.to.clone()));
    host.say_to(1, &[2], "to alice");
    run(&mut host, &mut gs, 500);
    assert_eq!(last(&gs[0].chat), Some((1, "to alice".into(), vec![2])));
    assert_eq!(last(&host.chat), last(&gs[0].chat));
    assert_eq!(last(&gs[1].chat).unwrap().0, 0);
    assert!(gs[0].say_to(2, &[3], "to bob"));
    assert!(gs[0].say_to(3, &[1], "in the name of somebody else"));
    run(&mut host, &mut gs, 500);
    let whispered = Some((2, "to bob".to_string(), vec![3]));
    assert!(last(&gs[0].chat) == whispered && last(&gs[1].chat) == whispered);
    assert_eq!(gs[1].chat.last().unwrap().from, "player 2");
    assert_eq!(last(&host.chat).unwrap().1, "to alice");
    // one of the newer signals: the note which one it is comes along with it, to everybody
    gs[0].commands_as(2, Signal::Careful.orders([30, 40]));
    run(&mut host, &mut gs, 500);
    let shown = |m: &Match| m.signals(0).map(|s| (s.player, s.signal)).collect::<Vec<_>>();
    assert_eq!(shown(&host.game), [(2, Signal::Careful)]);
    assert!(gs.iter().all(|g| shown(g.game.as_ref().unwrap()) == [(2, Signal::Careful)]));
    // bob pauses
    gs[1].request_pause(true);
    run(&mut host, &mut gs, 500);
    assert_eq!(host.paused, 3);
    assert!(gs.iter().all(|g| g.paused == 3));
    let t = host.game.tick();
    run(&mut host, &mut gs, 3000);
    assert_eq!(host.game.tick(), t, "paused");
    gs[0].request_pause(false);
    run(&mut host, &mut gs, 1000);
    assert_eq!(host.paused, 0);
    assert!(host.game.tick() > t + 5);
    // a public room carries no free-text chat
    hub.borrow_mut().public = true;
    gs[0].say("spam");
    host.say("spam");
    run(&mut host, &mut gs, 500);
    assert!(
        host.chat
            .iter()
            .chain(gs.iter().flat_map(|g| &g.chat))
            .all(|c| c.text != "spam"),
        "chat in a public room"
    );
}

/// A saved network game is resumed by one of its guests: everybody gets
/// their seat back (the old host's player included), strangers are refused,
/// and the game waits paused until all seats are back.
#[test]
fn resume_saved_game() {
    let Some(d) = install::find() else { return };
    let map = MapFile::open(&d.join("Map/Multiplayer/SixPack.map")).unwrap();
    let game = Game::from_map(&map, rules()).unwrap();
    let hub = Hub::new(20);
    let mut host = Host::new(
        Endpoint {
            id: 1,
            hub: hub.clone(),
        },
        game,
        1,
        vec![2, 3],
    );
    host.identity = Some("hostacc".into());
    hub.borrow_mut().join_as(1, 2, "alice");
    let mut a = GuestSession::new(
        Endpoint {
            id: 2,
            hub: hub.clone(),
        },
        1,
        "test",
        rules(),
    );
    for _ in 0..100 {
        hub.borrow_mut().advance(10);
        host.poll();
        a.poll();
        host.tick();
        while a.try_tick() {}
    }
    // "save": the game state and the roster
    let saved = host.game.to_bytes();
    let roster = host.roster();
    drop(host);
    drop(a);
    // alice resumes it; the old host and a stranger connect
    let hub = Hub::new(20);
    let g = Match::from_bytes(&saved, &rules().into()).unwrap();
    let t0 = g.tick();
    let mut h = Host::resume(
        Endpoint {
            id: 10,
            hub: hub.clone(),
        },
        g,
        &roster,
        Some("alice"),
    );
    assert_eq!(h.player, 2);
    assert_eq!(h.paused, 2);
    assert!(h.waiting_for_seats);
    // another number, by which everybody knows the match all the same
    assert!(h.token != roster.token && is_same_match(h.token, roster.token) && !is_same_match(h.token, !h.token));
    hub.borrow_mut().join_as(10, 11, "hostacc");
    hub.borrow_mut().join_as(10, 12, "stranger");
    let mk = |id| {
        GuestSession::new(
            Endpoint {
                id,
                hub: hub.clone(),
            },
            10,
            "test",
            rules(),
        )
    };
    let (mut old, mut stranger) = (mk(11), mk(12));
    for _ in 0..100 {
        hub.borrow_mut().advance(10);
        h.poll();
        old.poll();
        stranger.poll();
        if h.can_tick() {
            h.tick();
        }
        while old.try_tick() {}
    }
    assert_eq!(old.player, 1, "the old host gets player 1 back");
    assert!(stranger.kicked.is_some());
    // every seat is back: it resumed by itself
    assert!(!h.waiting_for_seats);
    assert_eq!(h.paused, 0);
    for _ in 0..200 {
        hub.borrow_mut().advance(10);
        h.poll();
        old.poll();
        if h.can_tick() {
            h.tick();
        }
        while old.try_tick() {}
    }
    for _ in 0..50 {
        hub.borrow_mut().advance(10);
        h.poll();
        old.poll();
        while old.try_tick() {}
    }
    let og = old.game.as_ref().unwrap();
    while h.game.tick() < og.tick() {
        h.tick();
    }
    assert!(og.tick() > t0 + 50);
    assert_eq!(og.state_hash(), h.game.state_hash());
}

/// Archon mode: players joining a full game share a seat (one tribe), each
/// one's commands count for it, and a host migration keeps the partners
/// together (members, not seats, decide the successor).
#[test]
fn archon_shared_seats_and_migration() {
    let Some(d) = install::find() else { return };
    let map = MapFile::open(&d.join("Map/Multiplayer/SixPack.map")).unwrap();
    let game = Game::from_map(&map, rules()).unwrap();
    let hub = Hub::new(30);
    let mut host = Host::new(
        Endpoint {
            id: 1,
            hub: hub.clone(),
        },
        game,
        1,
        vec![2],
    );
    host.archon = true;
    hub.borrow_mut().join_as(1, 2, "alice");
    hub.borrow_mut().join_as(1, 3, "bob");
    hub.borrow_mut().join_as(1, 4, "carol");
    let mk = |id| {
        GuestSession::new(
            Endpoint {
                id,
                hub: hub.clone(),
            },
            1,
            "test",
            rules(),
        )
    };
    let mut gs = vec![mk(2), mk(3), mk(4)];
    let mut acc = 0;
    for ms in (0..6000).step_by(10) {
        hub.borrow_mut().advance(10);
        host.poll();
        for g in gs.iter_mut() {
            g.poll();
        }
        acc += 10;
        while acc >= 71 && host.can_tick() {
            acc -= 71;
            host.tick();
        }
        for g in gs.iter_mut() {
            while g.try_tick() {}
        }
        if ms == 1000 {
            // bob shares the host's tribe and switches it to wander
            let p = gs[1].player;
            gs[1].command(Command::Wander { player: p, on: true });
        }
    }
    let seats: Vec<u8> = gs.iter().map(|g| g.player).collect();
    eprintln!("seats {seats:?}, roster {:?}", gs[0].roster);
    assert_eq!(seats, vec![2, 1, 2]);
    assert_eq!(host.occupants(1), 2);
    assert_eq!(host.occupants(2), 2);
    let wandering = |g: &Game, p: u8| {
        g.entities
            .iter()
            .filter(|e| {
                e.owner == p && matches!(&e.kind, wusel_game::entity::Kind::Settler(s) if s.wander)
            })
            .count()
    };
    assert!(wandering(host.game.s4().unwrap(), 1) > 0, "a partner's command counts");
    let turns: Vec<usize> = gs.iter().map(|g| g.migration_turn()).collect();
    assert_eq!(turns, vec![0, 1, 2]);
    // the host vanishes: alice (first member) takes over
    drop(host);
    for id in 2..=4 {
        hub.borrow_mut().drop_link(1, id);
    }
    for g in gs.iter_mut() {
        g.poll();
        assert!(g.host_lost);
    }
    let mut it = gs.into_iter();
    let mut h2 = Host::from_guest(it.next().unwrap()).expect("roster and game");
    assert_eq!(h2.player, 2);
    assert!(h2.archon);
    let mut rest: Vec<_> = it.collect();
    hub.borrow_mut().join_as(2, 3, "bob");
    hub.borrow_mut().join_as(2, 4, "carol");
    for ms in (0..6000).step_by(10) {
        hub.borrow_mut().advance(10);
        h2.poll();
        for g in rest.iter_mut() {
            g.poll();
        }
        acc += 10;
        while acc >= 71 && h2.can_tick() {
            acc -= 71;
            h2.tick();
        }
        for g in rest.iter_mut() {
            while g.try_tick() {}
        }
        if ms == 1000 {
            // carol shares the new host's tribe
            rest[1].command(Command::Wander {
                player: 2,
                on: true,
            });
        }
    }
    for _ in 0..100 {
        hub.borrow_mut().advance(10);
        h2.poll();
        for g in rest.iter_mut() {
            g.poll();
            while g.try_tick() {}
        }
    }
    assert_eq!(rest[0].player, 1, "bob kept the old host's seat");
    assert_eq!(rest[1].player, 2, "carol kept her seat with alice");
    let gmax = rest
        .iter()
        .map(|g| g.game.as_ref().unwrap().tick())
        .max()
        .unwrap();
    while h2.game.tick() < gmax {
        h2.tick();
    }
    for g in &rest {
        assert_eq!(g.game.as_ref().unwrap().state_hash(), h2.game.state_hash());
    }
    assert_eq!(h2.desyncs, 0);
    assert!(wandering(h2.game.s4().unwrap(), 2) > 0);
}

/// A campaign mission played together: every guest joins seat 1, the
/// mission's computer players and script run as in single player.
#[test]
fn coop_campaign_lobby() {
    use wusel_match::setup::{Setup, is_campaign_map};
    use wusel_net::lobby::HostLobby;
    let Some(d) = install::find() else { return };
    let path = d.join("Map/Campaign/AO_roman1.map");
    let map = MapFile::open(&path).unwrap();
    assert!(is_campaign_map(&path));
    let sp = std::sync::Arc::new(wusel_game::rules::Rules::load(&d, false).unwrap());
    let hub = Hub::new(30);
    let mut setup = Setup::for_s4(&map, "AO_roman1", "host", Vec::new()).unwrap();
    setup.set_campaign(&map);
    let mut lobby = HostLobby::new(
        Endpoint {
            id: 1,
            hub: hub.clone(),
        },
        setup,
    );
    hub.borrow_mut().join_as(1, 2, "alice");
    hub.borrow_mut().join_as(1, 3, "bob");
    let mk = |id| {
        let mut g = GuestSession::new(
            Endpoint {
                id,
                hub: hub.clone(),
            },
            1,
            "test",
            rules(),
        );
        g.set_rules(sp.clone());
        g
    };
    let mut gs = vec![mk(2), mk(3)];
    for _ in 0..20 {
        hub.borrow_mut().advance(10);
        lobby.poll(|_, p| Some(format!("guest{p}")));
        for g in gs.iter_mut() {
            g.poll();
        }
    }
    let st = gs[1].lobby.clone().expect("lobby state");
    eprintln!("lobby: {st:?}");
    assert!(st.campaign && st.shared);
    assert_eq!(st.at(1).count(), 3);
    assert!(gs.iter().all(|g| g.player == 1));
    let game = lobby.setup.begin(&MapData::S4(Box::new(map)), Some(&path), &sp.clone().into(), 0).unwrap();
    let mut host = lobby.start(game, 2);
    // the state after every tenth tick, at the host and at the guests (after each one takes a minute)
    fn state(m: &Match) -> Option<(u32, u64)> {
        (m.tick() % 10 == 0).then(|| (m.tick(), m.state_hash()))
    }
    let (mut own, mut theirs) = (std::collections::BTreeMap::new(), Vec::new());
    for _ in 0..600 {
        hub.borrow_mut().advance(10);
        host.poll();
        if host.can_tick() {
            host.tick();
            own.extend(state(&host.game));
        }
        for (i, g) in gs.iter_mut().enumerate() {
            g.poll();
            while g.try_tick() {
                theirs.extend(state(g.game.as_ref().unwrap()).map(|s| (i, s)));
            }
        }
    }
    come_together(&hub, &mut host, &mut gs, |who, m| match who {
        Some(i) => theirs.extend(state(m).map(|s| (i, s))),
        None => own.extend(state(m)),
    });
    assert!(host.game.tick() > 100);
    for (i, (tick, hash)) in &theirs {
        assert_eq!(hash, &own[tick], "guest {i} differs after tick {tick}");
    }
    for (i, g) in gs.iter().enumerate() {
        assert_eq!(g.player, 1);
        assert!(theirs.iter().filter(|t| t.0 == i).count() > 10);
        assert_eq!(g.game.as_ref().unwrap().state_hash(), host.game.state_hash());
    }
    assert_eq!(host.desyncs, 0);
}

#[test]
fn host_options_reach_every_guest() {
    let Some(d) = install::find() else { return };
    let map = MapFile::open(&d.join("Map/Multiplayer/SixPack.map")).unwrap();
    let game = Game::from_map(&map, rules()).unwrap();
    let hub = Hub::new(60);
    let mut host = Host::new(Endpoint { id: 1, hub: hub.clone() }, game, 1, vec![2, 3]);
    let shared = vec![("shared_tribes".to_string(), 1), ("debug_build_key".to_string(), 0)];
    host.set_options(shared.clone());
    hub.borrow_mut().join(1, 2);
    let mut guests = vec![GuestSession::new(Endpoint { id: 2, hub: hub.clone() }, 1, "test", rules())];
    let mut changed = shared.clone();
    changed[0].1 = 0;
    for ms in (0..6_000).step_by(10) {
        hub.borrow_mut().advance(10);
        host.poll();
        for g in &mut guests {
            g.poll();
            while g.try_tick() {}
        }
        if host.can_tick() {
            host.tick();
        }
        if ms == 1000 {
            assert_eq!(guests[0].options.as_ref(), Some(&shared), "told on joining");
            host.set_options(changed.clone());
        }
        if ms == 2000 {
            // a guest joining the running game is told too
            hub.borrow_mut().join(1, 3);
            guests.push(GuestSession::new(Endpoint { id: 3, hub: hub.clone() }, 1, "test", rules()));
        }
    }
    for g in &guests {
        assert_eq!(g.options.as_ref(), Some(&changed));
    }
    // a guest taking over as host keeps the game's options
    let g = guests.remove(0);
    let h = Host::from_guest(g).expect("roster");
    assert_eq!(h.options, Some(changed));
}

#[test]
fn orders_larger_than_a_datagram() {
    let Some(d) = install::find() else { return };
    let map = MapFile::open(&d.join("Map/Multiplayer/SixPack.map")).unwrap();
    let mut game = Game::from_map(&map, rules()).unwrap();
    game.tweaks.big_selection = true;
    let hub = Hub::new(30);
    let mut host = Host::new(Endpoint { id: 1, hub: hub.clone() }, game, 1, vec![2]);
    hub.borrow_mut().join(1, 2);
    let mut guest = GuestSession::new(Endpoint { id: 2, hub: hub.clone() }, 1, "test", rules());
    let big = |player| Command::MoveUnits { player, ids: (1..2500).collect(), to: wusel_game::grid::Pos::new(40, 40), flags: 0 };
    let mut acc = 0;
    for ms in (0..10_000).step_by(10) {
        hub.borrow_mut().advance(10);
        host.poll();
        guest.poll();
        acc += 10;
        while acc >= 71 && host.can_tick() {
            acc -= 71;
            host.tick();
        }
        while guest.try_tick() {}
        if ms == 2000 {
            host.command(big(1));
            guest.command(big(2));
        }
    }
    for _ in 0..100 {
        hub.borrow_mut().advance(10);
        host.poll();
        guest.poll();
        while guest.try_tick() {}
    }
    let gt = guest.game.as_ref().unwrap().tick();
    while host.game.tick() < gt {
        host.tick();
    }
    assert!(gt > 100);
    assert_eq!(host.desyncs, 0);
    assert_eq!(guest.game.as_ref().unwrap().state_hash(), host.game.state_hash());
}

/// Somebody gives up, his town stands still from then on: on every machine, and in the replay.
#[test]
fn a_beaten_town_rests_everywhere() {
    use wusel_match::{Order, Rulebook};
    let Some(d) = install::find() else { return };
    let map = MapFile::open(&d.join("Map/Multiplayer/SixPack.map")).unwrap();
    let mut game = Game::from_map(&map, rules()).unwrap();
    game.tweaks.agreed.given_up = wusel_game::agreed::TOWN_RESTS;
    let start: Match = game.clone().into();
    let hub = Hub::new(60);
    let mut host = Host::new(Endpoint { id: 1, hub: hub.clone() }, game, 1, vec![2]);
    hub.borrow_mut().join(1, 2);
    let mut guest = GuestSession::new(Endpoint { id: 2, hub: hub.clone() }, 1, "test", rules());
    let mut acc = 0;
    for ms in (0..60_000).step_by(10) {
        hub.borrow_mut().advance(10);
        host.poll();
        guest.poll();
        acc += 10;
        while acc >= 71 && host.can_tick() {
            acc -= 71;
            host.tick();
        }
        while guest.try_tick() {}
        if ms == 20_000 {
            guest.command(Command::GiveUp { player: 2 });
        }
    }
    for _ in 0..100 {
        hub.borrow_mut().advance(10);
        host.poll();
        guest.poll();
        while guest.try_tick() {}
    }
    while host.game.tick() < guest.game.as_ref().unwrap().tick() {
        host.tick();
    }
    assert_eq!(host.desyncs, 0);
    assert_eq!(guest.game.as_ref().unwrap().state_hash(), host.game.state_hash());
    for m in [&mut host.game, guest.game.as_mut().unwrap()] {
        let g = m.get_mut().s4_mut().unwrap();
        assert!(g.town_rests(2) && !g.town_rests(1));
    }

    // a replay: the state at the start and the orders, both as they are kept in the file
    let book = Rulebook { s4: Some(rules()), ..Rulebook::default() };
    let kept = start.to_bytes();
    let orders: Vec<(u8, Order)> = vec![(2, Order::S4(Command::GiveUp { player: 2 }))];
    let kept_orders = bincode::serialize(&orders).unwrap();
    let play = |mut m: Match, orders: &[(u8, Order)]| {
        (0..1500).for_each(|t| m.step(if t == 300 { orders } else { &[] }));
        assert!(m.s4_mut().unwrap().town_rests(2));
        m.state_hash()
    };
    let again: Vec<(u8, Order)> = bincode::deserialize(&kept_orders).unwrap();
    assert_eq!(play(start, &orders), play(Match::from_bytes(&kept, &book).unwrap(), &again));
}

/// Somebody gives up for good, and later has nothing left: the same on every machine, in the replay, and
/// in a savegame from between. Nobody can do that to somebody else.
#[test]
fn whoever_falls_is_the_same_everywhere() {
    use wusel_match::{Order, Rulebook};
    let Some(d) = install::find() else { return };
    let map = MapFile::open(&d.join("Map/Multiplayer/SixPack.map")).unwrap();
    let game = Game::from_map(&map, rules()).unwrap();
    let start: Match = game.clone().into();
    let hub = Hub::new(60);
    let mut host = Host::new(Endpoint { id: 1, hub: hub.clone() }, game, 1, vec![2]);
    hub.borrow_mut().join(1, 2);
    let mut guest = GuestSession::new(Endpoint { id: 2, hub: hub.clone() }, 1, "test", rules());
    let mut acc = 0.0;
    let tick_ms = host.game.beat().length();
    for ms in (0..60_000).step_by(10) {
        hub.borrow_mut().advance(10);
        host.poll();
        guest.poll();
        acc += 10.0;
        while acc >= tick_ms && host.can_tick() {
            acc -= tick_ms;
            host.tick();
        }
        while guest.try_tick() {}
        match ms {
            5_000 => guest.command(Command::Fall { player: 1 }),
            8_000 => guest.command(Command::Vanish { player: 1 }),
            20_000 => guest.command(Command::Fall { player: 2 }),
            40_000 => guest.command(Command::Vanish { player: 2 }),
            _ => {}
        }
        if ms == 30_000 {
            let g = host.game.s4().unwrap();
            assert!(g.stands(2) && g.defeated(2) && !g.stands(1) && !g.defeated(1));
            assert!(g.world.owner.iter().all(|o| *o != 2) && g.entities.iter().any(|e| e.alive && e.owner == 2));
        }
    }
    for _ in 0..100 {
        hub.borrow_mut().advance(10);
        host.poll();
        guest.poll();
        while guest.try_tick() {}
    }
    while host.game.tick() < guest.game.as_ref().unwrap().tick() {
        host.tick();
    }
    assert_eq!(host.desyncs, 0);
    assert_eq!(guest.game.as_ref().unwrap().state_hash(), host.game.state_hash());
    assert!(!host.game.s4().unwrap().entities.iter().any(|e| e.alive && e.owner == 2), "nothing is left");

    // the replay, with the orders as its file has them, and a savegame between the two
    let book = Rulebook { s4: Some(rules()), ..Rulebook::default() };
    let kept: Vec<(u8, Order)> = vec![(2, Order::S4(Command::Fall { player: 2 })), (2, Order::S4(Command::Vanish { player: 2 }))];
    let again: Vec<(u8, Order)> = bincode::deserialize(&bincode::serialize(&kept).unwrap()).unwrap();
    let play = |mut m: Match, orders: &[(u8, Order)], saves: bool| {
        for t in 0..1200 {
            m.step(match t {
                300 => &orders[..1],
                700 => &orders[1..],
                _ => &[],
            });
            if saves && t == 500 {
                m = Match::from_bytes(&m.to_bytes(), &book).unwrap();
                assert!(m.s4().unwrap().stands(2));
            }
        }
        m.state_hash()
    };
    let usual = play(start.clone(), &kept, false);
    assert_eq!(play(start.clone(), &again, false), usual);
    assert_eq!(play(start, &again, true), usual);
}

/// Cheats that people agree on while they play: on every machine in the same tick, and in the replay.
#[test]
fn people_agree_on_cheats_everywhere() {
    use wusel_match::{Order, Rulebook, cheats::Trick};
    let Some(d) = install::find() else { return };
    let map = MapFile::open(&d.join("Map/Multiplayer/SixPack.map")).unwrap();
    let mut start: Match = Game::from_map(&map, rules()).unwrap().into();
    start.play_alone(false);
    // (nobody but the two of them; the third place is free, and nobody asks it)
    for p in 4..=start.players() {
        let ai = wusel_match::ai::stand_in(start.tribe(p));
        start.set_computer(p, ai);
    }
    let hub = Hub::new(60);
    let mut host = Host::new(Endpoint { id: 1, hub: hub.clone() }, start.clone(), 1, vec![2, 3]);
    hub.borrow_mut().join(1, 2);
    let mut guest = GuestSession::new(Endpoint { id: 2, hub: hub.clone() }, 1, "test", rules());
    let (mut acc, tick_ms) = (0.0, host.game.beat().length());
    let cheat = Order::Cheat;
    for ms in (0..40_000).step_by(10) {
        hub.borrow_mut().advance(10);
        host.poll();
        guest.poll();
        acc += 10.0;
        while acc >= tick_ms && host.can_tick() {
            acc -= tick_ms;
            host.tick();
        }
        while guest.try_tick() {}
        match ms {
            3_000 => guest.command(cheat(Trick::Switch(true))),
            5_000 => guest.command(cheat(Trick::Ask)),
            8_000 => {
                assert!(!host.game.cheats().used());
                let asked = host.game.asked_for_cheats().unwrap();
                assert_eq!((asked.by, asked.people), (2, vec![(1, false), (2, true), (3, true)]));
            }
            10_000 => host.command(cheat(Trick::Agree(true))),
            13_000 => guest.command(cheat(Trick::Switch(true))),
            15_000 => guest.command(cheat(Trick::Sight(true))),
            _ => {}
        }
    }
    for _ in 0..100 {
        hub.borrow_mut().advance(10);
        host.poll();
        guest.poll();
        while guest.try_tick() {}
    }
    while host.game.tick() < guest.game.as_ref().unwrap().tick() {
        host.tick();
    }
    let there = guest.game.as_ref().unwrap();
    assert_eq!((host.desyncs, there.state_hash()), (0, host.game.state_hash()));
    for c in [host.game.cheats(), there.cheats()] {
        assert!(c.is_rule() && c.used() && c.sees_all(2) && !c.on(1));
    }

    let book = Rulebook { s4: Some(rules()), ..Rulebook::default() };
    let play = |mut m: Match, saves: bool| {
        for t in 0..600 {
            m.step(&match t {
                100 => vec![(2, cheat(Trick::Ask))],
                300 => vec![(3, cheat(Trick::Agree(true))), (1, cheat(Trick::Agree(true)))],
                400 => vec![(1, cheat(Trick::Switch(true)))],
                _ => Vec::new(),
            });
            if saves && (t == 200 || t == 350) {
                m = Match::from_bytes(&m.to_bytes(), &book).unwrap();
            }
        }
        assert!(m.cheats().on(1) && m.cheats_by_accord());
        m.state_hash()
    };
    assert_eq!(play(start.clone(), true), play(start, false));
}

/// Twelve people with a tribe each, more than the original's eight.
#[test]
fn twelve_people() {
    if install::find().is_none() {
        return;
    }
    let p = wusel_game::randmap::Params { seed: 4, size: 512, players: 12, ..Default::default() };
    assert!(p.valid());
    let map = MapFile::parse(wusel_game::randmap::generate(&p)).unwrap();
    let game = Game::from_map(&map, rules()).unwrap();
    assert_eq!(game.players.len(), 12);
    let hub = Hub::new(30);
    let end = |id| Endpoint { id, hub: hub.clone() };
    let mut host = Host::new(end(1), game, 1, (2..=12).collect());
    let mut guests: Vec<_> = (2..=12)
        .map(|id| {
            hub.borrow_mut().join(1, id);
            GuestSession::new(end(id), 1, "test", rules())
        })
        .collect();
    let mut acc = 0;
    for ms in (0..15_000).step_by(10) {
        hub.borrow_mut().advance(10);
        host.poll();
        for g in &mut guests {
            g.poll();
            while g.try_tick() {}
        }
        if ms == 6000 {
            for g in &mut guests {
                let player = g.player;
                g.command(Command::Wander { player, on: true });
            }
        }
        acc += 10;
        while acc >= 71 && host.can_tick() {
            acc -= 71;
            host.tick();
        }
    }
    let mut seats: Vec<u8> = guests.iter().map(|g| g.player).collect();
    seats.sort_unstable();
    assert_eq!(seats, (2..=12).collect::<Vec<u8>>());
    let last = guests.iter().map(|g| g.game.as_ref().unwrap().tick()).max().unwrap();
    while host.game.tick() < last {
        host.tick();
    }
    for _ in 0..200 {
        hub.borrow_mut().advance(10);
        host.poll();
        for g in &mut guests {
            g.poll();
            while g.game.as_ref().unwrap().tick() < host.game.tick() && g.try_tick() {}
        }
    }
    let s4 = host.game.s4().unwrap();
    for p in 1..=12 {
        let own = s4.entities.iter().filter(|e| e.owner == p).collect::<Vec<_>>();
        let wanders = |e: &&&wusel_game::entity::Entity| matches!(&e.kind, wusel_game::entity::Kind::Settler(s) if s.wander);
        assert!(!own.is_empty(), "player {p} has no settlement");
        assert_eq!(own.iter().filter(wanders).count() > 0, p > 1, "orders of player {p}");
    }
    for g in &guests {
        let m = g.game.as_ref().unwrap();
        assert_eq!((m.tick(), m.state_hash()), (host.game.tick(), host.game.state_hash()), "player {}", g.player);
        assert_eq!(g.resyncs, 1, "only the first state");
    }
    assert_eq!(host.desyncs, 0);
}

/// Two people at each of two machines, everybody with a tribe of their own:
/// a machine gives orders for its own players only, gets all of them back
/// after a lost connection, and can take the match over.
#[test]
fn several_people_at_each_machine() {
    use wusel_match::GameId;
    use wusel_match::setup::{Device, Setup, Wish};
    use wusel_net::lobby::HostLobby;
    use wusel_net::transport::Transport;
    let Some(d) = install::find() else { return };
    let map = MapFile::open(&d.join("Map/Multiplayer/SixPack.map")).unwrap();
    let hub = Hub::new(30);
    let end = |id| Endpoint { id, hub: hub.clone() };
    let join = |local: u8| Wish::Join { local, name: format!("Person {local}"), device: Device::Controller };
    let mut lobby = HostLobby::new(end(1), Setup::for_s4(&map, "SixPack", "host", vec![GameId::S4]).unwrap());
    lobby.wish(join(1));
    let mut guests = Vec::new();
    for (id, name) in [(2, "alice"), (3, "bob")] {
        hub.borrow_mut().join_as(1, id, name);
        guests.push(GuestSession::new(end(id), 1, "test", rules()));
        if name == "alice" {
            guests[0].wish(join(1));
        }
        for _ in 0..20 {
            hub.borrow_mut().advance(10);
            lobby.poll(|t, p| t.peer_identity(p));
            guests.iter_mut().for_each(|g| g.poll());
        }
    }
    let mut mine = guests[0].players.clone();
    let bobs = guests[1].players.clone();
    assert_eq!(lobby.setup.players(), [1, 2, 3, 4, 5]);
    assert_eq!((lobby.setup.players_of(0), mine.len(), bobs.len()), (vec![1, 2], 2, 1));
    // they swap: the order of the people counts, not that of the players
    guests[0].wish(Wish::Sit { local: 1, place: None });
    guests[0].wish(Wish::Sit { local: 0, place: Some(mine[1]) });
    guests[0].wish(Wish::Sit { local: 1, place: Some(mine[0]) });
    mine.reverse();
    for _ in 0..20 {
        hub.borrow_mut().advance(10);
        lobby.poll(|t, p| t.peer_identity(p));
        guests.iter_mut().for_each(|g| g.poll());
    }
    assert_eq!(guests[0].players, mine);
    let game = lobby.setup.begin(&MapData::S4(Box::new(map)), None, &rules().into(), 0).unwrap();
    let mut host = lobby.start(game, 2);
    host.identity = Some("host".into());
    let run = |host: &mut Host<Endpoint>, guests: &mut [GuestSession<Endpoint>], ms: u32| {
        for _ in 0..ms / 10 {
            hub.borrow_mut().advance(10);
            host.poll();
            if host.can_tick() {
                host.tick();
            }
            for g in guests.iter_mut() {
                g.poll();
                while g.try_tick() {}
            }
        }
    };
    run(&mut host, &mut guests, 300);
    assert_eq!((host.players.clone(), guests[0].players.clone()), (vec![1, 2], mine.clone()));
    assert_eq!(host.guest_players().len(), 3);
    // orders of every person; bob also tries one for alice
    let wander = |player| wusel_game::game::Command::Wander { player, on: true };
    let on = |m: &wusel_match::Match, player: u8| {
        m.s4().unwrap().entities.iter().any(|e| e.owner == player && matches!(&e.kind, wusel_game::entity::Kind::Settler(s) if s.wander))
    };
    guests[1].command_as(mine[0], wander(mine[0]));
    run(&mut host, &mut guests, 1000);
    assert!(!on(&host.game, mine[0]), "nobody orders other people's settlers about");
    host.command_as(2, wander(2));
    guests[0].command_as(mine[1], wander(mine[1]));
    run(&mut host, &mut guests, 1000);
    assert!(on(&host.game, 2) && on(&host.game, mine[1]) && !on(&host.game, mine[0]));
    // alice's machine loses the connection: the computer plays both, then
    // both are theirs again
    hub.borrow_mut().drop_link(1, 2);
    run(&mut host, &mut guests, 500);
    assert!(mine.iter().all(|&p| host.game.ai_level(p) == 2));
    hub.borrow_mut().join_as(1, 12, "alice");
    guests[0] = GuestSession::new(end(12), 1, "test", rules());
    run(&mut host, &mut guests, 1000);
    assert_eq!(guests[0].players, mine);
    assert!(mine.iter().all(|&p| host.game.ai_level(p) == 0));
    assert_eq!(host.desyncs, 0);
    // the host goes away: bob, now first in line, carries on
    let roster = guests[1].roster.clone().unwrap();
    assert_eq!((guests[1].migration_turn(), guests[0].migration_turn()), (0, 1), "{roster:?}");
    drop(host);
    let mut host = Host::from_guest(guests.remove(1)).unwrap();
    assert_eq!(host.players, bobs);
    for _ in 0..10 {
        host.tick();
    }
    assert_eq!([1, 2].map(|p| host.game.ai_level(p)), [2, 2], "the computer plays for the old host");
    assert!(host.has_seat("host") && host.has_seat("alice") && !host.has_seat("bob"));
    // a saved match gives everybody their players back
    let saved = Host::resume(end(9), host.game.clone(), &roster, Some("alice"));
    assert_eq!((saved.player, saved.players.clone()), (mine[0], mine));
    assert_eq!(saved.seats_back(), (0, 3));
}

/// A guest's network breaks and it is back before the host has noticed: it
/// gets its own seat, not "the game is full".
#[test]
fn back_before_the_old_connection_died() {
    let Some(d) = install::find() else { return };
    let map = MapFile::open(&d.join("Map/Multiplayer/SixPack.map")).unwrap();
    let game = Game::from_map(&map, rules()).unwrap();
    let hub = Hub::new(20);
    let mut host = Host::new(Endpoint { id: 1, hub: hub.clone() }, game, 1, vec![2]);
    hub.borrow_mut().join_as(1, 2, "alice");
    let mut guest = GuestSession::new(Endpoint { id: 2, hub: hub.clone() }, 1, "test", rules());
    let step = |host: &mut Host<Endpoint>, guest: &mut GuestSession<Endpoint>, ticks: u32| {
        for _ in 0..ticks {
            hub.borrow_mut().advance(71);
            host.poll();
            guest.poll();
            if host.can_tick() {
                host.tick();
            }
            while guest.try_tick() {}
        }
    };
    step(&mut host, &mut guest, 60);
    assert_eq!((guest.player, guest.kicked.clone()), (2, None));
    // the same person under a new number; the old one never said good-bye
    guest.transport.id = 7;
    hub.borrow_mut().join_as(1, 7, "alice");
    step(&mut host, &mut guest, 60);
    assert_eq!((guest.player, guest.kicked.clone()), (2, None));
    assert_eq!(host.guest_players(), [(7, 2)]);
    assert_eq!(host.game.ai_level(2), 0, "alice plays, not the computer");
    // the old connection dies at last: nothing changes
    hub.borrow_mut().drop_link(1, 2);
    step(&mut host, &mut guest, 60);
    assert_eq!(host.guest_players(), [(7, 2)]);
    assert_eq!(host.game.ai_level(2), 0);
    assert!(guest.game.as_ref().unwrap().tick() + 10 > host.game.tick());
    assert_eq!(host.desyncs, 0);
}

/// Reports no machine can make: the match goes on, and memory stays small.
#[test]
fn nonsense_reports_change_nothing() {
    use wusel_net::msg::{Msg, encode};
    use wusel_net::transport::Transport;
    let Some(d) = install::find() else { return };
    let map = MapFile::open(&d.join("Map/Multiplayer/SixPack.map")).unwrap();
    let game = Game::from_map(&map, rules()).unwrap();
    let hub = Hub::new(20);
    let mut host = Host::new(Endpoint { id: 1, hub: hub.clone() }, game, 1, vec![2]);
    host.stall_detach = std::time::Duration::ZERO;
    hub.borrow_mut().join_as(1, 2, "alice");
    let mut guest = GuestSession::new(Endpoint { id: 2, hub: hub.clone() }, 1, "test", rules());
    for i in 0..150 {
        hub.borrow_mut().advance(71);
        if i == 50 {
            let to_host = [
                Msg::Progress { tick: u32::MAX, behind: false },
                Msg::Hash { tick: u32::MAX, hash: 1, parts: vec![] },
                Msg::SnapshotPart { id: 9, index: u32::MAX, data: vec![1] },
            ];
            for m in to_host {
                guest.transport.send(1, true, &encode(&m));
            }
            let begin = Msg::SnapshotBegin { tick: 7, id: 99, parts: u32::MAX, size: u32::MAX };
            host.transport.send(2, true, &encode(&begin));
        }
        host.poll();
        guest.poll();
        if host.can_tick() {
            host.tick();
        }
        while guest.try_tick() {}
    }
    assert_eq!((host.game.tick(), host.desyncs, host.resyncs), (150, 0, 1));
    // a guest that really stops is still noticed
    hub.borrow_mut().cut.insert(2);
    for _ in 0..60 {
        hub.borrow_mut().advance(71);
        host.poll();
        if host.can_tick() {
            host.tick();
        }
    }
    assert_eq!(host.lagging(), [2]);
}

/// How long a guest stands still (milliseconds) while the way to the host takes 40 ms, and now and
/// then nearly half a second for a moment.
fn stands_still(least_delay: u32) -> Option<u32> {
    let map = MapFile::open(&install::find()?.join("Map/Multiplayer/SixPack.map")).unwrap();
    let hub = Hub::new(40);
    let end = |id| Endpoint { id, hub: hub.clone() };
    let mut host = Host::new(end(1), Game::from_map(&map, rules()).unwrap(), 1, vec![2]);
    host.set_least_delay(least_delay);
    hub.borrow_mut().join(1, 2);
    let mut guest = GuestSession::new(end(2), 1, "test", rules());
    let (mut of_host, mut of_guest, mut stood) = (0, 0, 0);
    for ms in (0..30_000).step_by(10) {
        {
            let mut h = hub.borrow_mut();
            // (what is sent later does not come before what was sent earlier)
            h.latency_ms = if [10_000, 20_000].contains(&ms) { 400 } else { h.latency_ms.saturating_sub(10).max(40) };
            h.advance(10);
        }
        host.poll();
        guest.poll();
        of_host += 10;
        if of_host >= 71 && host.can_tick() {
            of_host -= 71;
            host.tick();
        }
        // it plays by its own clock, and waits if nothing is there
        of_guest = (of_guest + 10).min(80);
        if of_guest >= 71 {
            if guest.try_tick() {
                of_guest -= 71;
            } else if ms > 5_000 {
                stood += 10;
            }
        }
    }
    assert_eq!(host.desyncs, 0);
    assert!(guest.game.as_ref().is_some_and(|g| g.tick() > 350), "it goes on");
    eprintln!("orders wait {least_delay} ms at least: stood still for {stood} ms, delay {} ticks", host.delay);
    Some(stood)
}

#[test]
fn orders_that_wait_longer_bridge_a_line_that_falters() {
    let (Some(short), Some(long)) = (stands_still(0), stands_still(600)) else { return };
    assert!(short >= 100, "{short}");
    assert_eq!(long, 0);
}
