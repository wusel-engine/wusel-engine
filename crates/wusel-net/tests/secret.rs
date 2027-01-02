// SPDX-License-Identifier: GPL-3.0-or-later

//! A secret match between machines: who gets the keys, how its savegame is opened by any of its teams, who is the
//! host and how it ends. On a meadow that needs no files.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use wusel_match::setup::{Map, Setup, Tribe};
use wusel_match::{GameId, Match, Order, Rulebook};
use wusel_net::keys::{Key, Secret};
use wusel_net::lobby::HostLobby;
use wusel_net::lockstep::{GuestSession, Host};
use wusel_net::msg::Roster;
use wusel_net::release::Release;
use wusel_net::secret::{NO_SEAT, PROTOCOL, Ring, Waiting, Want};
use wusel_net::transport::loopback::{Endpoint, Hub};
use wusel_s2::State;
use wusel_s2::data::Nation;
use wusel_s2::geometry::{Pt, Size};
use wusel_s2::ground::{Land, S2Ground, Surface};
use wusel_s2::settings::{PlayerSetup, Settings};

type Guest = GuestSession<Endpoint>;

/// Ann and Bob (players 1 and 2) against Cora (3) and Dan (4).
fn two_teams() -> Match {
    let player = |team: u8| PlayerSetup { team: Some(team), ..PlayerSetup::human(Nation::Romans) };
    let land = Land::S2(S2Ground::flat(Size::new(96, 96), Surface::MEADOW));
    let mut state = State::new(land, &[player(1), player(1), player(2), player(2)], Settings::default()).unwrap();
    state.start(&[(20, 20), (68, 20), (20, 68), (68, 68)].map(|(x, y)| Some(Pt::new(x, y)))).unwrap();
    state.into()
}

/// What somebody has kept: shares and keys by the number of their match, and those they still wait for.
#[derive(Default)]
struct Pocket {
    keys: Mutex<Vec<(String, Key)>>,
    over: Mutex<Vec<(String, Key)>>,
    waits: Mutex<Vec<String>>,
}

impl Ring for Pocket {
    fn keys(&self, id: &str) -> Vec<Key> {
        self.keys.lock().unwrap().iter().filter(|k| k.0 == id).map(|k| k.1.clone()).collect()
    }

    fn waiting(&self) -> Vec<String> {
        self.waits.lock().unwrap().clone()
    }

    fn released(&self, ids: &[String]) -> Vec<(String, Key)> {
        self.over.lock().unwrap().iter().filter(|k| ids.contains(&k.0)).cloned().collect()
    }

    fn found(&self, id: &str, key: &Key) {
        self.over.lock().unwrap().push((id.into(), key.clone()));
    }
}

fn pocket(secret: &Secret, team: usize) -> Arc<Pocket> {
    let p = Pocket::default();
    p.keys.lock().unwrap().push((secret.lock.id.clone(), secret.share(team).unwrap().clone()));
    Arc::new(p)
}

fn end(hub: &Rc<RefCell<Hub>>, id: u32) -> Endpoint {
    Endpoint { id, hub: hub.clone() }
}

/// The machine `id`, which comes into the room of `host` as `name`.
fn comes(hub: &Rc<RefCell<Hub>>, host: u32, id: u32, name: &str) -> Guest {
    hub.borrow_mut().join_as(host, id, name);
    hub.borrow_mut().names.insert(id, name.into());
    GuestSession::new(end(hub, id), host, "test", Rulebook::default())
}

fn in_room(hub: &Rc<RefCell<Hub>>, lobby: &mut HostLobby<Endpoint>, guests: &mut [&mut Guest]) {
    for _ in 0..20 {
        hub.borrow_mut().advance(10);
        lobby.poll(|t, peer| t.hub.borrow().names.get(&peer).cloned());
        guests.iter_mut().for_each(|g| g.poll());
    }
}

/// So many looks at the network, and a tick whenever one is allowed.
fn plays(hub: &Rc<RefCell<Hub>>, host: &mut Host<Endpoint>, guests: &mut [&mut Guest], times: u32) {
    for _ in 0..times {
        hub.borrow_mut().advance(10);
        host.poll();
        guests.iter_mut().for_each(|g| g.poll());
        if host.can_tick() {
            host.tick();
        }
        for g in guests.iter_mut() {
            while g.try_tick() {}
        }
    }
}

/// Until nothing is under way any more.
fn settles(hub: &Rc<RefCell<Hub>>, host: &mut Host<Endpoint>, guests: &mut [&mut Guest]) {
    for _ in 0..20 {
        hub.borrow_mut().advance(10);
        host.poll();
        for g in guests.iter_mut() {
            g.poll();
            while g.try_tick() {}
        }
    }
}

/// The match goes on by itself a few seconds after all are there.
fn goes_on(hub: &Rc<RefCell<Hub>>, host: &mut Host<Endpoint>, guests: &mut [&mut Guest]) {
    let began = std::time::Instant::now();
    while host.paused != 0 {
        assert!(began.elapsed().as_secs() < 60, "it does not go on");
        settles(hub, host, guests);
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}

fn room(hub: &Rc<RefCell<Hub>>) -> HostLobby<Endpoint> {
    let map = Map { game: GameId::S2, name: "Meadow".into(), checksum: 0 };
    let mut setup = Setup::new(map, vec![None; 4], "ann", vec![GameId::S2]);
    for (n, p) in setup.places.iter_mut().enumerate() {
        (p.tribe, p.team) = (Some(Tribe { game: GameId::S2, number: 0 }), 1 + n as u8 / 2);
    }
    setup.options = vec![("secret_match".into(), 1)];
    HostLobby::new(end(hub, 1), setup)
}

/// Ann is the host at machine 1, and the others are at 2 to 4, in this order.
fn begun(hub: &Rc<RefCell<Hub>>) -> (Host<Endpoint>, [Guest; 3]) {
    let mut lobby = room(hub);
    let mut all = ["bob", "cora", "dan"].map(|name| {
        let id = 2 + ["bob", "cora", "dan"].iter().position(|n| *n == name).unwrap() as u32;
        let mut guest = comes(hub, 1, id, name);
        in_room(hub, &mut lobby, &mut [&mut guest]);
        guest
    });
    {
        let [b, c, d] = &mut all;
        in_room(hub, &mut lobby, &mut [b, c, d]);
    }
    assert!(lobby.setup.is_secret() && lobby.setup.no_secret().is_empty(), "{:?}", lobby.setup.no_secret());
    let mut host = lobby.start(two_teams(), 2);
    host.identity = Some("ann".into());
    let [b, c, d] = &mut all;
    plays(hub, &mut host, &mut [b, c, d], 60);
    assert!(host.game.tick() > 10);
    (host, all)
}

/// What is written down of it, as the file has it without its lock.
fn saved(host: &Host<Endpoint>) -> (Match, Roster, Secret) {
    let game = Match::from_bytes(&host.game.to_bytes(), &Rulebook::default()).unwrap();
    (game, host.roster(), host.secrecy.secret.clone().unwrap())
}

fn waiting(secret: &Secret) -> Waiting {
    Waiting { lock: secret.lock.clone(), map: "Meadow".into(), seconds: 4320, ..Waiting::default() }
}

/// The room in which `name` at machine `id` opens the savegame again.
fn reopened(hub: &Rc<RefCell<Hub>>, id: u32, name: &str, keys: Arc<Pocket>, secret: &Secret) -> HostLobby<Endpoint> {
    let map = Map { game: GameId::S2, name: "Meadow".into(), checksum: 0 };
    let mut lobby = HostLobby::new(end(hub, id), Setup::new(map, Vec::new(), name, vec![GameId::S2]));
    lobby.set_ring(keys);
    lobby.reopen(waiting(secret));
    lobby
}

/// Without the keys a machine would write its savegame in the open, and with other ones nobody could read it.
#[test]
fn everybody_who_plays_gets_the_keys() {
    let hub = Hub::new(20);
    let (host, guests) = begun(&hub);
    let secret = host.secrecy.secret.clone().unwrap();
    let people = |team: usize| secret.lock.teams[team].people.iter().map(|p| (p.0, p.1.as_str())).collect::<Vec<_>>();
    assert_eq!((secret.lock.teams.len(), people(0), people(1)), (2, vec![(1, "ann"), (2, "bob")], vec![(3, "cora"), (4, "dan")]));
    assert!(host.secrecy.is_closed());
    for g in &guests {
        assert_eq!(g.secrecy.secret.as_ref(), Some(&secret));
        assert_eq!(g.host_player(), Some(1));
    }
}

/// Ordinary matches are as they were: nobody hears of keys.
#[test]
fn an_ordinary_match_has_none() {
    let hub = Hub::new(20);
    let mut lobby = room(&hub);
    lobby.setup.options.clear();
    let mut guest = comes(&hub, 1, 2, "bob");
    in_room(&hub, &mut lobby, &mut [&mut guest]);
    let mut host = lobby.start(two_teams(), 2);
    plays(&hub, &mut host, &mut [&mut guest], 40);
    assert!(guest.game.is_some() && host.secrecy.secret.is_none() && guest.secrecy.secret.is_none());
    // and nothing that belongs to secret matches does anything in it
    host.offer_host(1, 2);
    host.agree_to_end(1, true);
    guest.agree_to_end(2, true);
    plays(&hub, &mut host, &mut [&mut guest], 20);
    assert!(host.paused == 0 && host.host_player() == 1 && guest.secrecy.common == Default::default());
}

/// A release that knows nothing of it would write the match down in the open, or not go on with it.
#[test]
fn an_older_release_is_in_the_way() {
    let hub = Hub::new(20);
    let mut lobby = room(&hub);
    hub.borrow_mut().join_as(1, 2, "bob");
    let old = Release { protocol: PROTOCOL - 1, ..Release::own() };
    let mut guest = GuestSession::with_release(end(&hub, 2), 1, old, Rulebook::default());
    in_room(&hub, &mut lobby, &mut [&mut guest]);
    assert!(guest.kicked.is_none());
    assert!(lobby.setup.no_secret().contains(&wusel_match::setup::NoSecret::Release { machine: 1 }));
    // and where a savegame waits for its keys it has nothing to say
    let secret = Secret::new(vec![(1, vec![(1, "ann".into())]), (2, vec![(2, "bob".into())])]).unwrap();
    let hub = Hub::new(20);
    let mut lobby = reopened(&hub, 1, "ann", pocket(&secret, 0), &secret);
    hub.borrow_mut().join_as(1, 2, "bob");
    let old = Release { protocol: PROTOCOL - 1, ..Release::own() };
    let mut guest = GuestSession::with_release(end(&hub, 2), 1, old, Rulebook::default());
    in_room(&hub, &mut lobby, &mut [&mut guest]);
    assert!(guest.kicked.is_some());
}

/// The file stays closed until somebody of every team is there, whoever the others are, and a key goes with its owner.
#[test]
fn one_missing_team() {
    let hub = Hub::new(20);
    let (host, _) = begun(&hub);
    let (_, _, secret) = saved(&host);
    let hub = Hub::new(20);
    let mut lobby = reopened(&hub, 11, "ann", pocket(&secret, 0), &secret);
    let mut bob = comes(&hub, 11, 12, "bob");
    bob.set_ring(pocket(&secret, 0));
    let mut stranger = comes(&hub, 11, 13, "eve");
    in_room(&hub, &mut lobby, &mut [&mut bob, &mut stranger]);
    assert!(lobby.opened().is_none(), "two of the same team are not enough");
    for g in [&bob, &stranger] {
        let room = g.closed.as_ref().expect("everybody sees what is missing");
        assert_eq!((room.has.clone(), room.missing(), room.seconds), (vec![0], vec![1], 4320));
    }
    // one of the other team is
    let mut dan = comes(&hub, 11, 14, "dan");
    dan.set_ring(pocket(&secret, 1));
    in_room(&hub, &mut lobby, &mut [&mut bob, &mut stranger, &mut dan]);
    assert_eq!(bob.closed.as_ref().unwrap().has, [0, 1]);
    let bunch = lobby.opened().expect("one of each team");
    assert!(bunch.key() == Some(secret.key()) && bunch.secret().is_some());
    // who goes away takes the key along
    hub.borrow_mut().drop_link(11, 14);
    in_room(&hub, &mut lobby, &mut [&mut bob, &mut stranger]);
    assert!(lobby.opened().is_none());
    assert_eq!(bob.closed.as_ref().unwrap().missing(), [1]);
}

/// If only the old host could open it again, he could keep the match from all others.
#[test]
fn another_team_opens_it_again() {
    let hub = Hub::new(20);
    let (host, _) = begun(&hub);
    let (game, roster, secret) = saved(&host);
    let (tick, hash) = (game.tick(), game.state_hash());
    let hub = Hub::new(20);
    let mut lobby = reopened(&hub, 13, "cora", pocket(&secret, 1), &secret);
    let mut stranger = comes(&hub, 13, 14, "eve");
    let mut ann = comes(&hub, 13, 11, "ann");
    ann.set_ring(pocket(&secret, 0));
    in_room(&hub, &mut lobby, &mut [&mut stranger, &mut ann]);
    let again = lobby.opened().and_then(|b| b.secret()).expect("one of each team");
    let mut host = lobby.go_on(game, &roster, Some("cora"), Some(again));
    settles(&hub, &mut host, &mut [&mut stranger, &mut ann]);
    assert_eq!((host.player, ann.player), (3, 1), "everybody has the seat they had");
    assert_eq!((host.game.tick(), host.game.state_hash()), (tick, hash));
    assert_eq!(stranger.kicked.as_deref(), Some(NO_SEAT));
    assert!(ann.game.is_some() && ann.secrecy.secret.as_ref() == Some(&secret) && ann.closed.is_none());
    // one of each team is enough: the computer plays for Bob and Dan …
    goes_on(&hub, &mut host, &mut [&mut ann]);
    plays(&hub, &mut host, &mut [&mut ann], 60);
    assert!(host.game.tick() > tick + 10);
    assert!([2, 4].iter().all(|p| host.game.computer(*p).is_some()) && [1, 3].iter().all(|p| host.game.computer(*p).is_none()));
    // … until they are there
    let mut bob = comes(&hub, 13, 12, "bob");
    plays(&hub, &mut host, &mut [&mut ann, &mut bob], 60);
    assert_eq!((bob.player, bob.secrecy.secret.as_ref()), (2, Some(&secret)));
    assert!(host.game.computer(2).is_none());
    assert_eq!(host.desyncs, 0);
}

/// Somebody who has a key, but another account by now, plays for their own team and never for the other one.
#[test]
fn whoever_opens_it_sits_with_their_own_team() {
    let hub = Hub::new(20);
    let (host, _) = begun(&hub);
    let (game, roster, secret) = saved(&host);
    let hub = Hub::new(20);
    let mut lobby = reopened(&hub, 13, "cora-again", pocket(&secret, 1), &secret);
    let mut ann = comes(&hub, 13, 11, "ann");
    ann.set_ring(pocket(&secret, 0));
    in_room(&hub, &mut lobby, &mut [&mut ann]);
    let again = lobby.opened().and_then(|b| b.secret());
    let mut host = lobby.go_on(game, &roster, Some("cora-again"), again);
    settles(&hub, &mut host, &mut [&mut ann]);
    assert!([3, 4].contains(&host.player), "{}", host.player);
    assert_eq!((ann.player, host.identity.as_deref()), (1, Some("cora-again")));
}

/// Nobody comes in who has not played: they would see everything that their new team sees.
#[test]
fn nobody_joins_a_secret_match() {
    let hub = Hub::new(20);
    let (mut host, [mut bob, mut cora, mut dan]) = begun(&hub);
    hub.borrow_mut().drop_link(1, 2);
    settles(&hub, &mut host, &mut [&mut bob, &mut cora, &mut dan]);
    let mut eve = comes(&hub, 1, 5, "eve");
    settles(&hub, &mut host, &mut [&mut cora, &mut dan, &mut eve]);
    assert_eq!(eve.kicked.as_deref(), Some(NO_SEAT));
    assert!(eve.game.is_none() && eve.secrecy.secret.is_none());
    // but Bob has his place
    let mut bob = comes(&hub, 1, 6, "bob");
    plays(&hub, &mut host, &mut [&mut bob, &mut cora, &mut dan], 40);
    assert!(bob.player == 2 && bob.game.is_some() && bob.secrecy.is_closed());
}

/// A release that knows no keys would write the match down in the open as soon as it had it, also that of somebody who has
/// a seat in it (and plays at another machine now).
#[test]
fn an_older_release_gets_nothing_of_it() {
    let hub = Hub::new(20);
    let (mut host, [_, mut cora, mut dan]) = begun(&hub);
    hub.borrow_mut().drop_link(1, 2);
    settles(&hub, &mut host, &mut [&mut cora, &mut dan]);
    hub.borrow_mut().join_as(1, 5, "bob");
    let old = Release { protocol: PROTOCOL - 1, ..Release::own() };
    let mut bob = GuestSession::with_release(end(&hub, 5), 1, old, Rulebook::default());
    settles(&hub, &mut host, &mut [&mut cora, &mut dan, &mut bob]);
    assert!(bob.kicked.is_some() && bob.game.is_none() && bob.secrecy.secret.is_none());
    // the seat is still Bob's
    let mut bob = comes(&hub, 1, 6, "bob");
    plays(&hub, &mut host, &mut [&mut bob, &mut cora, &mut dan], 40);
    assert!(bob.player == 2 && bob.game.is_some());
}

/// The host picks somebody of the other team, who has to agree; when his machine goes away that one goes on first.
#[test]
fn any_team_can_be_the_host() {
    let hub = Hub::new(20);
    let (mut host, [mut bob, mut cora, mut dan]) = begun(&hub);
    // only the host can offer it, and only who was asked can take it
    bob.offer_host(2, 2);
    dan.answer_offer(4, true);
    plays(&hub, &mut host, &mut [&mut bob, &mut cora, &mut dan], 20);
    assert_eq!((host.host_player(), host.secrecy.common.asked), (1, 0));
    host.offer_host(1, 4);
    plays(&hub, &mut host, &mut [&mut bob, &mut cora, &mut dan], 20);
    assert!([&bob, &cora, &dan].iter().all(|g| g.secrecy.common.asked == 4 && g.host_player() == Some(1)));
    bob.answer_offer(2, true);
    plays(&hub, &mut host, &mut [&mut bob, &mut cora, &mut dan], 20);
    assert_eq!(host.host_player(), 1);
    dan.answer_offer(4, false);
    plays(&hub, &mut host, &mut [&mut bob, &mut cora, &mut dan], 20);
    assert_eq!((host.host_player(), host.secrecy.common.asked), (1, 0));
    host.offer_host(1, 4);
    settles(&hub, &mut host, &mut [&mut bob, &mut cora, &mut dan]);
    dan.answer_offer(4, true);
    settles(&hub, &mut host, &mut [&mut bob, &mut cora, &mut dan]);
    assert!([&bob, &cora, &dan].iter().all(|g| g.host_player() == Some(4)));
    // now Ann has nothing to hand over any more, and Dan may set the speed
    host.offer_host(1, 2);
    assert_eq!(host.secrecy.common.asked, 0);
    dan.want(4, Want::Speed(150));
    bob.want(2, Want::Speed(300));
    settles(&hub, &mut host, &mut [&mut bob, &mut cora, &mut dan]);
    assert_eq!(std::mem::take(&mut host.secrecy.wants), [Want::Speed(150)]);

    // Ann's machine goes away: Dan is the first in the line, not Bob who came first
    assert!(dan.migration_turn() == 0 && bob.migration_turn() == 1 && cora.migration_turn() == 2);
    let secret = host.secrecy.secret.clone().unwrap();
    drop(host);
    (2..=4).for_each(|id| hub.borrow_mut().drop_link(1, id));
    [&mut bob, &mut cora, &mut dan].into_iter().for_each(|g| g.poll());
    let mut host = Host::from_guest(dan).expect("roster and match");
    assert_eq!((host.player, host.host_player(), host.secrecy.secret.as_ref()), (4, 4, Some(&secret)));
    hub.borrow_mut().join_as(4, 2, "bob");
    hub.borrow_mut().join_as(4, 3, "cora");
    plays(&hub, &mut host, &mut [&mut bob, &mut cora], 60);
    for g in [&bob, &cora] {
        assert!(!g.host_lost && g.host_player() == Some(4) && g.secrecy.secret.as_ref() == Some(&secret));
    }
    // it goes on as often as somebody wants, also back to the other team
    host.offer_host(4, 2);
    settles(&hub, &mut host, &mut [&mut bob, &mut cora]);
    bob.answer_offer(2, true);
    settles(&hub, &mut host, &mut [&mut bob, &mut cora]);
    assert_eq!((host.host_player(), cora.host_player()), (2, Some(2)));
    // (and who is gone is not the host any longer)
    hub.borrow_mut().drop_link(4, 2);
    settles(&hub, &mut host, &mut [&mut cora]);
    assert_eq!((host.host_player(), cora.host_player()), (4, Some(4)));
}

/// It opens when one of each team wants the end, not before, and not for a team that has changed its mind.
#[test]
fn all_teams_end_it_together() {
    let hub = Hub::new(20);
    let (mut host, [mut bob, mut cora, mut dan]) = begun(&hub);
    bob.agree_to_end(2, true);
    // (nobody speaks for others)
    bob.agree_to_end(3, true);
    settles(&hub, &mut host, &mut [&mut bob, &mut cora, &mut dan]);
    assert_eq!(cora.secrecy.common.end, [0]);
    host.agree_to_end(1, false);
    cora.agree_to_end(3, true);
    settles(&hub, &mut host, &mut [&mut bob, &mut cora, &mut dan]);
    assert!(host.secrecy.is_closed() && dan.secrecy.common.end == [1]);
    host.agree_to_end(1, true);
    settles(&hub, &mut host, &mut [&mut bob, &mut cora, &mut dan]);
    for s in [&host.secrecy, &bob.secrecy, &cora.secrecy, &dan.secrecy] {
        assert!(!s.is_closed() && s.common.ended);
    }
    assert!(host.paused == 1 && dan.paused == 1, "it is over");
}

/// Nobody waits for a team that is beaten, and with the last one everything is open.
#[test]
fn who_gives_up_gives_the_key() {
    let hub = Hub::new(20);
    let (mut host, [mut bob, mut cora, mut dan]) = begun(&hub);
    let gives_up = |p: u8, m: &Match| m.giving_up(p).expect("somebody who plays can give up");
    cora.command(gives_up(3, &host.game));
    plays(&hub, &mut host, &mut [&mut bob, &mut cora, &mut dan], 60);
    assert!(host.game.defeated(3) && host.secrecy.is_closed(), "Dan still plays");
    assert!(host.secrecy.secret.as_ref().unwrap().lock.teams.iter().all(|t| t.given.is_none()));
    let order: Order = gives_up(4, &host.game);
    dan.command(order);
    plays(&hub, &mut host, &mut [&mut bob, &mut cora, &mut dan], 60);
    settles(&hub, &mut host, &mut [&mut bob, &mut cora, &mut dan]);
    for s in [&host.secrecy, &bob.secrecy, &cora.secrecy, &dan.secrecy] {
        let secret = s.secret.as_ref().unwrap();
        assert!(secret.open && secret.lock.teams[1].given.is_some() && secret.lock.teams[0].given.is_none());
    }
}

/// Who was not there at the end could never look at the match without this.
#[test]
fn the_key_of_a_match_that_is_over_goes_round() {
    let of = |name: &str| Secret::new(vec![(1, vec![(1, name.into())]), (2, vec![(2, "x".into())])]).unwrap();
    let (first, second, third) = (of("a"), of("b"), of("c"));
    let has = |s: &Secret| (s.lock.id.clone(), s.key());
    let who = |waits: &[&Secret], over: &[&Secret]| {
        let p = Pocket::default();
        p.waits.lock().unwrap().extend(waits.iter().map(|s| s.lock.id.clone()));
        p.over.lock().unwrap().extend(over.iter().map(|s| has(s)));
        Arc::new(p)
    };
    let knows = |p: &Arc<Pocket>, s: &Secret| p.over.lock().unwrap().contains(&has(s));
    let (host, one, two) = (who(&[&second], &[&first]), who(&[&first, &third], &[&second]), who(&[], &[&third]));
    let hub = Hub::new(20);
    let mut lobby = room(&hub);
    lobby.set_ring(host.clone());
    let mut a = comes(&hub, 1, 2, "bob");
    a.set_ring(one.clone());
    in_room(&hub, &mut lobby, &mut [&mut a]);
    assert!(knows(&one, &first), "the host knew it");
    assert!(knows(&host, &second), "the guest knew it");
    assert!(!knows(&one, &third));
    // somebody comes later who knows the last one
    let mut b = comes(&hub, 1, 3, "cora");
    b.set_ring(two.clone());
    in_room(&hub, &mut lobby, &mut [&mut a, &mut b]);
    assert!(knows(&one, &third) && !knows(&two, &first), "and nobody gets what they did not ask for");
}
