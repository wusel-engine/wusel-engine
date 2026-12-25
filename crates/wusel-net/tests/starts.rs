// SPDX-License-Identifier: GPL-3.0-or-later

//! People choose in the lobby where they begin. No game files needed.

use std::cell::RefCell;
use std::rc::Rc;
use wusel_match::ai::{self, Computer};
use wusel_match::setup::{Map, Setup, Tribe, Wish};
use wusel_match::starts::{Area, Kind, No, Node, Rect, SQUARE, Spots};
use wusel_match::{GameId, Match, Rulebook};
use wusel_net::lobby::{HOST, HostLobby};
use wusel_net::lockstep::GuestSession;
use wusel_net::transport::loopback::{Endpoint, Hub};
use wusel_s2::State;
use wusel_s2::data::Nation;
use wusel_s2::geometry::{Pt, Size};
use wusel_s2::ground::{Land, S2Ground, Surface};
use wusel_s2::settings::{PlayerSetup, Settings};

const SIZE: (u16, u16) = (96, 64);

struct Room {
    hub: Rc<RefCell<Hub>>,
    lobby: HostLobby<Endpoint>,
    guests: Vec<GuestSession<Endpoint>>,
}

fn meadow() -> State {
    let ground = S2Ground::flat(Size::new(SIZE.0, SIZE.1), Surface::MEADOW);
    State::new(Land::S2(ground), &vec![PlayerSetup::human(Nation::Romans); 4], Settings::default()).unwrap()
}

/// Four places on a meadow with a lake on the left: the host, two guests and a
/// computer player.
fn room(change: impl FnOnce(&mut Setup)) -> Room {
    let map = Map { game: GameId::S2, name: "Meadow".into(), checksum: 0 };
    let mut setup = Setup::new(map, vec![None; 4], "Host", vec![GameId::S2]);
    setup.starts.kind = Kind::Free;
    setup.starts.choose = true;
    setup.starts.time = 60;
    for p in &mut setup.places {
        p.tribe = Some(Tribe { game: GameId::S2, number: 0 });
    }
    setup.places[3].computer = Some(Computer::new(ai::S4_OWN, 1));
    change(&mut setup);
    let hub = Hub::new(0);
    let end = |id| Endpoint { id, hub: hub.clone() };
    let mut lobby = HostLobby::new(end(1), setup);
    let nodes = (0..SIZE.1).flat_map(|y| (0..SIZE.0).map(move |x| (x, y)));
    lobby.spots = Some(Spots {
        game: GameId::S2,
        width: SIZE.0,
        height: SIZE.1,
        wraps: true,
        room: nodes.map(|(x, _)| x >= 10).collect(),
        worth: vec![50; usize::from(SIZE.0 / SQUARE) * usize::from(SIZE.1 / SQUARE)],
        own: vec![None; 4],
    });
    let mut room = Room { hub: hub.clone(), lobby, guests: Vec::new() };
    room.join(2);
    room.join(3);
    room
}

impl Room {
    fn join(&mut self, id: u32) {
        let end = Endpoint { id, hub: self.hub.clone() };
        self.hub.borrow_mut().join(1, id);
        self.guests.push(GuestSession::new(end, 1, "test", Rulebook::default()));
        self.run();
    }

    fn run(&mut self) {
        for _ in 0..3 {
            self.hub.borrow_mut().advance(1);
            self.lobby.poll(|_, id| Some(format!("G{id}")));
            self.hub.borrow_mut().advance(1);
            self.guests.iter_mut().for_each(|g| g.poll());
        }
    }

    fn choose(&mut self) {
        self.lobby.choose(&meadow().into(), 5).unwrap();
        self.run();
    }

    /// The person at this guest points somewhere.
    fn point(&mut self, guest: usize, at: Node) {
        self.guests[guest].wish(Wish::Start { local: 0, at: Some(at) });
        self.run();
    }

    fn ready(&mut self, guest: usize) {
        self.guests[guest].wish(Wish::Ready { local: 0, on: true });
        self.run();
    }

    /// Where the host knows them to be.
    fn places(&self) -> Vec<Option<Node>> {
        self.lobby.setup.places.iter().map(|p| p.at).collect()
    }

    /// Where a guest sees them.
    fn seen(&self, guest: usize) -> Vec<Option<Node>> {
        self.guests[guest].lobby.as_ref().unwrap().places.iter().map(|p| p.at).collect()
    }
}

/// A node that is far enough from `others`.
fn free(room: &Room, player: u8, near: Node) -> Node {
    room.lobby.setup.nearest_start(room.lobby.spots.as_ref().unwrap(), player, near).unwrap()
}

#[test]
fn everybody_chooses() {
    let mut r = room(|_| ());
    assert_eq!(r.lobby.setup.players(), [1, 2, 3, 4]);
    r.lobby.wish(Wish::Ready { local: 0, on: true });
    r.lobby.texture_set = 7;
    r.choose();
    // the computer player has come first, and everybody has the land
    let first = r.places();
    assert!(first[..3] == [None; 3] && first[3].is_some(), "{first:?}");
    assert!(r.lobby.setup.people.iter().all(|p| !p.ready), "the word from before does not count");
    for (i, g) in r.guests.iter().enumerate() {
        assert_eq!(r.seen(i), first);
        assert_eq!(g.lobby.as_ref().unwrap().starts.now, Some(60));
        assert_eq!((&g.spots, g.texture_set), (&r.lobby.spots, 7));
        assert_eq!(g.land.as_ref().unwrap().state_hash(), Match::from(meadow()).state_hash());
    }
    let at = free(&r, 2, (40, 20));
    r.point(0, at);
    assert_eq!((r.places()[1], r.seen(1)[1]), (Some(at), Some(at)));
    // not on somebody else's land and not into the lake
    r.point(1, (at.0 + 3, at.1));
    r.point(1, (4, 4));
    assert_eq!(r.places()[2], None);
    assert_eq!(r.guests[1].refused, [(0, No::Near(2)), (0, No::Room)]);
    // another place after all
    let other = free(&r, 2, (70, 50));
    r.point(0, other);
    r.ready(0);
    let at = free(&r, 3, (40, 20));
    r.point(1, at);
    r.ready(1);
    assert!(!r.lobby.chosen(), "the host has to be ready as well");
    r.lobby.wish(Wish::Start { local: 0, at: Some(other) });
    assert_eq!(r.lobby.refused, [(0, No::Near(2))]);
    r.lobby.wish(Wish::Ready { local: 0, on: true });
    assert!(r.lobby.chosen());
    // the host has not chosen
    r.lobby.settle().unwrap();
    r.run();
    let all = r.places();
    assert!(all.iter().all(|p| p.is_some()) && !r.lobby.choosing(), "{all:?}");
    assert_eq!((all[1], all[2], all[3]), (Some(other), Some(at), first[3]));
    for (i, g) in r.guests.iter().enumerate() {
        assert_eq!(r.seen(i), all);
        assert!(g.lobby.as_ref().unwrap().starts.now.is_none() && g.land.is_none());
    }
    // and the match begins
    let mut m = meadow();
    m.start(&all.iter().map(|p| p.map(|(x, y)| Pt::new(x, y))).collect::<Vec<_>>()).unwrap();
    let mut host = r.lobby.start(m, 0);
    // (it is packed, and goes to everybody with the next picture)
    host.poll();
    r.hub.borrow_mut().advance(1);
    for g in &mut r.guests {
        g.poll();
        assert_eq!(g.game.as_ref().unwrap().state_hash(), host.game.state_hash());
    }
}

#[test]
fn time_runs_out() {
    let mut r = room(|s| s.starts.time = 1);
    r.choose();
    assert_eq!(r.guests[0].lobby.as_ref().unwrap().starts.now, Some(1));
    assert!(!r.lobby.chosen());
    std::thread::sleep(std::time::Duration::from_millis(1100));
    r.run();
    assert!(r.lobby.chosen());
    assert_eq!(r.guests[0].lobby.as_ref().unwrap().starts.now, Some(0));
    r.lobby.settle().unwrap();
    assert!(r.places().iter().all(|p| p.is_some()));
    // without a limit it does not end by itself
    let mut r = room(|s| s.starts.time = 0);
    r.choose();
    r.run();
    assert_eq!((r.lobby.chosen(), r.guests[0].lobby.as_ref().unwrap().starts.now), (false, Some(0)));
}

#[test]
fn places_are_secret() {
    let mut r = room(|s| {
        s.starts.secret = true;
        s.shared = false;
    });
    // the second guest is in the host's team
    r.lobby.wish(Wish::Team { local: 0, team: 1 });
    r.guests[1].wish(Wish::Team { local: 0, team: 1 });
    r.run();
    r.choose();
    let enemy = free(&r, 2, (30, 20));
    r.point(0, enemy);
    r.lobby.wish(Wish::Start { local: 0, at: Some(free(&r, 1, (60, 40))) });
    r.run();
    let all = r.places();
    assert_eq!(r.seen(0), [None, Some(enemy), None, None], "only the own place");
    assert_eq!(r.seen(1), [all[0], None, None, None], "the places of the team");
    assert_eq!(r.lobby.setup.seen_by(HOST).places[1].at, None);
    r.point(1, enemy);
    assert_eq!(r.guests[1].refused, [(0, No::Near(0))], "not whose place it is");
}

#[test]
fn people_come_and_go() {
    let mut r = room(|_| ());
    r.choose();
    let at = free(&r, 2, (40, 20));
    r.point(0, at);
    // whoever goes leaves his place
    r.hub.borrow_mut().drop_link(1, 2);
    r.run();
    assert_eq!(r.places()[1], None);
    assert_eq!(r.lobby.setup.players(), [1, 3, 4]);
    // somebody else comes, sees the land and may begin there
    r.guests.remove(0);
    r.join(9);
    let new = r.guests.last().unwrap();
    assert!(new.land.is_some() && new.spots.is_some() && new.players == [2]);
    r.point(1, at);
    assert_eq!(r.places()[1], Some(at));
    // (teams and seats stay as they are now)
    r.guests[1].wish(Wish::Team { local: 0, team: 3 });
    r.run();
    assert_eq!(r.lobby.setup.places[1].team, 0);
    // the host has second thoughts
    r.lobby.stop_choosing();
    r.run();
    assert!(r.places().iter().all(|p| p.is_none()) && r.guests.iter().all(|g| g.land.is_none()));
    r.choose();
    r.guests.iter_mut().for_each(|g| g.wish(Wish::Ready { local: 0, on: true }));
    r.lobby.wish(Wish::Ready { local: 0, on: true });
    r.run();
    assert!(r.lobby.chosen());
}

#[test]
fn everybody_in_the_own_area() {
    let mut r = room(|s| s.starts.kind = Kind::Areas);
    r.lobby.wish(Wish::Team { local: 0, team: 1 });
    r.guests[0].wish(Wish::Team { local: 0, team: 1 });
    r.guests[1].wish(Wish::Team { local: 0, team: 2 });
    r.run();
    let half = |left| Rect { left, top: 0, width: SIZE.0 / 2, height: SIZE.1 };
    r.lobby.change(|s| {
        s.places[3].team = 2;
        s.starts.areas = vec![Area { team: 1, rect: half(0) }, Area { team: 2, rect: half(SIZE.0 / 2) }];
    });
    r.choose();
    r.point(0, (70, 30));
    assert_eq!(r.guests[0].refused, [(0, No::Area)]);
    r.point(0, (30, 30));
    assert_eq!(r.places()[1], Some((30, 30)));
    r.lobby.settle().unwrap();
    for (i, at) in r.places().into_iter().enumerate() {
        assert_eq!(at.unwrap().0 < SIZE.0 / 2, i < 2, "player {}", i + 1);
    }
}

#[test]
fn everybody_knows_how_the_others_are_doing() {
    use wusel_net::msg::Stand;
    let mut r = room(|_| ());
    let there = [(0, Stand::There), (1, Stand::There), (2, Stand::There)];
    assert_eq!(r.lobby.stands(), there);
    assert!(r.guests.iter().all(|g| g.stands == there && !g.host_chooses));
    r.guests[1].stand(Stand::Loading);
    r.lobby.stand(Stand::There, true);
    r.run();
    assert_eq!(r.guests[0].stands, [(0, Stand::There), (1, Stand::There), (2, Stand::Loading)]);
    assert!(r.guests.iter().all(|g| g.host_chooses));
    r.lobby.stand(Stand::Away, false);
    r.run();
    assert!(r.guests.iter().all(|g| g.stands[0].1 == Stand::Away && !g.host_chooses));
}
