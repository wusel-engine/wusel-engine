//! Settlers II and III over the network, on small lands that need no files.

use wusel_match::{GameId, Match, Order, Rulebook};
use wusel_net::lockstep::{GuestSession, Host};
use wusel_net::transport::loopback::{Endpoint, Hub};

/// Two players of Settlers II on a meadow.
fn s2() -> Match {
    use wusel_s2::{State, data::Nation, geometry::{Pt, Size}, ground::{Land, S2Ground, Surface}, settings::{PlayerSetup, Settings}};
    let land = S2Ground::flat(Size { w: 64, h: 64 }, Surface::MEADOW);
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
