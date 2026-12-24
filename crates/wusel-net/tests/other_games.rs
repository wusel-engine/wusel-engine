//! Settlers II and III over the network, on small lands that need no files.

use wusel_match::ai::{self, About, Ai, Brain, Cheat, Computer, Seat};
use wusel_match::{GameId, Match, Order, Rulebook};
use wusel_net::lockstep::{GuestSession, Host};
use wusel_net::transport::loopback::{Endpoint, Hub};

/// Two players of Settlers II on a meadow.
fn s2() -> Match {
    use wusel_s2::{State, data::Nation, geometry::{Pt, Size}, ground::{Land, S2Ground, Surface}, settings::{PlayerSetup, Settings}};
    let land = S2Ground::flat(Size::new(64, 64), Surface::MEADOW);
    let players = [Nation::Romans, Nation::Vikings].map(PlayerSetup::human);
    let mut state = State::new(Land::S2(land), &players, Settings::default()).unwrap();
    state.start(&[Some(Pt::new(16, 16)), Some(Pt::new(48, 48))]).unwrap();
    state.into()
}

/// Flags of both players, and one on foreign land.
fn s2_orders() -> [Order; 3] {
    use wusel_s2::{commands::Command, geometry::Pt};
    [Pt::new(14, 16), Pt::new(46, 48), Pt::new(12, 16)].map(|at| Command::SetFlag { at }.into())
}

/// Two players of Settlers III. They own nothing, so whatever they order is
/// refused, on both machines.
fn s3() -> Match {
    use wusel_s3::{kinds::People, land::{S3Ground, Tile}, player::Player, state::{Options, State}};
    let land = S3Ground::new(96, 96, 1, |_| Tile::default());
    let players = vec![Player::new(People::Roman, 0), Player::new(People::Asian, 1)];
    let state = State::new(land, players, Options { players_lose: false, ..Default::default() }, 1);
    state.into()
}

fn s3_orders() -> [Order; 3] {
    use wusel_s3::{command::Command, geo::at, kinds::BuildingKind};
    [(20, 40), (70, 40), (45, 45)].map(|(x, y)| Command::Build { kind: BuildingKind::Sawmill, at: at(x, y) }.into())
}

#[test]
fn saved_and_loaded() {
    for (game, mut a) in [(GameId::S2, s2()), (GameId::S3, s3())] {
        assert_eq!((a.games(), a.tick(), a.players()), (vec![game], 0, 2));
        for _ in 0..100 {
            a.step(&[]);
        }
        let bytes = a.to_bytes();
        let mut b = Match::from_bytes(&bytes, &Rulebook::default()).unwrap();
        for _ in 0..200 {
            a.step(&[]);
            b.step(&[]);
        }
        assert_eq!((a.tick(), a.state_hash(), a.quick_hash()), (300, b.state_hash(), b.quick_hash()), "{game:?}");
        assert_eq!(a.part_hashes(), b.part_hashes());
        // from the network: damage is an error, never a panic
        for cut in [0, 1, 8, 9, bytes.len() / 2, bytes.len() - 1] {
            assert!(Match::from_bytes(&bytes[..cut], &Rulebook::default()).is_err());
        }
        for at in (0..bytes.len()).step_by(bytes.len() / 50) {
            let mut bad = bytes.clone();
            bad[at] ^= 0x55;
            assert!(Match::from_bytes(&bad, &Rulebook::default()).is_err(), "{game:?}: byte {at}");
        }
    }
}

/// A host and a guest, orders of both, and orders for another game, which
/// nobody follows.
#[test]
fn over_the_network() {
    for (game, m, [first, second, foreign], other) in
        [(GameId::S2, s2(), s2_orders(), s3_orders()), (GameId::S3, s3(), s3_orders(), s2_orders())]
    {
        let mut quiet = m.clone();
        let tick_ms = m.tick_ms();
        let hub = Hub::new(60);
        let mut host = Host::new(Endpoint { id: 1, hub: hub.clone() }, m, 1, vec![2]);
        hub.borrow_mut().join(1, 2);
        let mut guest = GuestSession::new(Endpoint { id: 2, hub: hub.clone() }, 1, "test", Rulebook::default());
        let mut acc = 0;
        for ms in (0..20_000).step_by(10) {
            hub.borrow_mut().advance(10);
            host.poll();
            guest.poll();
            acc += 10;
            while acc >= tick_ms && host.can_tick() {
                acc -= tick_ms;
                host.tick();
            }
            while guest.try_tick() {}
            match ms {
                2000 => {
                    host.command(first.clone());
                    guest.command(second.clone());
                }
                3000 => {
                    guest.command(foreign.clone());
                    host.command(other[0].clone());
                }
                _ => {}
            }
        }
        // the guest may be some ticks ahead
        let to = guest.game.as_ref().unwrap().tick();
        while host.game.tick() < to {
            host.tick();
        }
        let theirs = guest.game.as_ref().unwrap();
        assert!(to > 300, "{game:?}: stuck at {to}");
        assert_eq!((theirs.tick(), theirs.state_hash()), (host.game.tick(), host.game.state_hash()), "{game:?}");
        assert_eq!((host.desyncs, guest.resyncs), (0, 1), "{game:?}: one snapshot to join");
        while quiet.tick() < to {
            quiet.step(&[]);
        }
        let ordered = quiet.state_hash() != host.game.state_hash();
        assert!(ordered || game == GameId::S3, "{game:?}: nobody followed the orders");
    }
}

/// The cheats of the originals are for people who are alone, or have agreed on them.
#[test]
fn cheats_need_a_rule() {
    use wusel_match::cheats::Trick;
    for rule in [false, true] {
        let mut m = s2();
        // (somebody has begun it alone and cheated)
        m.play_alone(true);
        m.step(&[(1, Order::Cheat(Trick::Switch(true)))]);
        m.step(&[(1, Order::Cheat(Trick::Sight(true)))]);
        m.agree_on_cheats(rule);
        let tick_ms = m.tick_ms();
        let hub = Hub::new(60);
        let mut host = Host::new(Endpoint { id: 1, hub: hub.clone() }, m, 1, vec![2]);
        assert!(!host.game.cheats().on(1) && !host.game.cheats().sees_all(1));
        hub.borrow_mut().join(1, 2);
        let mut guest = GuestSession::new(Endpoint { id: 2, hub: hub.clone() }, 1, "test", Rulebook::default());
        let mut acc = 0;
        for ms in (0..10_000).step_by(10) {
            hub.borrow_mut().advance(10);
            host.poll();
            guest.poll();
            acc += 10;
            while acc >= tick_ms && host.can_tick() {
                acc -= tick_ms;
                host.tick();
            }
            while guest.try_tick() {}
            match ms {
                2000 => {
                    host.command(Order::Cheat(Trick::Switch(true)));
                    guest.command(Order::Cheat(Trick::Switch(true)));
                }
                4000 => {
                    guest.command(Order::Cheat(Trick::Sight(true)));
                    // (nobody can do it for somebody else)
                    guest.command_as(1, Order::Cheat(Trick::Sight(true)));
                }
                _ => {}
            }
        }
        let to = guest.game.as_ref().unwrap().tick();
        while host.game.tick() < to {
            host.tick();
        }
        let theirs = guest.game.as_ref().unwrap();
        assert_eq!((theirs.tick(), theirs.state_hash()), (host.game.tick(), host.game.state_hash()));
        assert_eq!(theirs.cheats(), host.game.cheats());
        let c = theirs.cheats();
        assert_eq!((c.on(1), c.on(2), c.sees_all(1), c.sees_all(2)), (rule, rule, false, rule), "allowed: {rule}");
        assert!(c.used(), "it goes on not counting");
        assert_eq!(host.desyncs, 0);
    }
}

/// Sets one flag, once: a computer player that needs nothing but the match.
struct Planter(About);
struct PlanterBrain(u8);

impl Ai for Planter {
    fn about(&self) -> &About {
        &self.0
    }
    fn begin(&self, seat: Seat, _m: &Match, _memory: Option<&[u8]>) -> Box<dyn Brain> {
        Box::new(PlanterBrain(seat.player))
    }
}

impl Brain for PlanterBrain {
    fn think(&mut self, m: &Match) -> Vec<Order> {
        let orders = s2_orders();
        if m.tick() % 100 == 50 { vec![orders[usize::from(self.0) - 1].clone()] } else { Vec::new() }
    }
}

/// Only the host has the computer player. It plays from the start, takes the
/// seat of somebody who leaves, and gives it back.
#[test]
fn computer_players_run_at_the_host() {
    ai::register(Planter(About {
        id: "planter".into(),
        name: "Planter".into(),
        author: "Test".into(),
        text: String::new(),
        tribes: ai::tribes_of(&[GameId::S2]),
        levels: vec!["normal".into()],
        cheats: vec![(1, Cheat::Sight)],
        choices: vec![],
        original: false,
    }));
    let has_flag = |m: &Match, player: usize| {
        let wusel_s2::commands::Command::SetFlag { at } = (match &s2_orders()[player - 1] {
            Order::S2(c) => c.clone(),
            _ => unreachable!(),
        }) else {
            unreachable!()
        };
        m.s2().unwrap().flag_at(at).is_some()
    };
    let hub = Hub::new(40);
    let mut host = Host::new(Endpoint { id: 1, hub: hub.clone() }, s2(), 1, vec![2]);
    let run = |host: &mut Host<Endpoint>, guest: &mut GuestSession<Endpoint>, ticks: u32| {
        for _ in 0..ticks {
            for _ in 0..5 {
                hub.borrow_mut().advance(10);
                host.poll();
                guest.poll();
            }
            if host.can_tick() {
                host.tick();
            }
            while guest.try_tick() {}
        }
    };
    hub.borrow_mut().join(1, 2);
    let mut guest = GuestSession::new(Endpoint { id: 2, hub: hub.clone() }, 1, "test", Rulebook::default());
    host.system_command(Order::Computer { player: 1, computer: Some(Computer::new("planter", 1)) });
    run(&mut host, &mut guest, 300);
    assert_eq!([1, 2].map(|p| has_flag(&host.game, p)), [true, false], "a person plays player 2");
    let theirs = guest.game.as_ref().unwrap();
    assert!(has_flag(theirs, 1));
    assert_eq!(theirs.computer(1), host.game.computer(1), "everybody knows who plays");
    assert_eq!((host.desyncs, guest.resyncs), (0, 1));

    hub.borrow_mut().drop_link(1, 2);
    run(&mut host, &mut guest, 300);
    assert_eq!(host.game.computer(2).map(|c| c.ai), Some("planter".into()));
    assert!(has_flag(&host.game, 2));

    hub.borrow_mut().join(1, 3);
    let mut again = GuestSession::new(Endpoint { id: 3, hub: hub.clone() }, 1, "test", Rulebook::default());
    run(&mut host, &mut again, 300);
    assert_eq!((again.player, host.game.computer(2)), (2, None));
    assert_eq!((host.desyncs, again.resyncs), (0, 1));
}
