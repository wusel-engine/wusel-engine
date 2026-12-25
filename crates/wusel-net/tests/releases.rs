// SPDX-License-Identifier: GPL-3.0-or-later

//! Guests whose release is not the host's. (No files of any game are needed: the matches are
//! those of made-up maps of Settlers II.)

use std::cell::RefCell;
use std::rc::Rc;
use wusel_match::modes::Mode;
use wusel_match::script::state::{Kind, Setting};
use wusel_match::setup::{Map, Problem, Setup, Tribe};
use wusel_match::{GameId, Match, Rulebook};
use wusel_net::lobby::HostLobby;
use wusel_net::lockstep::{GuestSession, Host};
use wusel_net::msg::{Msg, Stand, encode};
use wusel_net::release::{Release, Rules, Why};
use wusel_net::transport::Transport;
use wusel_net::transport::loopback::{Endpoint, Hub};

type Net = Rc<RefCell<Hub>>;

fn end(hub: &Net, id: u32) -> Endpoint {
    Endpoint { id, hub: hub.clone() }
}

/// Another release, whose rules of the parts `other` are not ours.
fn release(version: &str, other: &[&str]) -> Release {
    let mut r = Release { version: version.into(), ..Release::own() };
    for part in other {
        *r.rules.0.get_mut(*part).expect(part) ^= 1;
    }
    r
}

/// A guest that greets as `r`.
fn guest(hub: &Net, id: u32, r: Release) -> GuestSession<Endpoint> {
    GuestSession::with_release(end(hub, id), 1, r, Rulebook::default())
}

fn setup() -> Setup {
    Setup::new(Map { game: GameId::S2, name: "map".into(), checksum: 1 }, vec![None; 4], "Host", GameId::ALL.to_vec())
}

fn run(hub: &Net, lobby: &mut HostLobby<Endpoint>, guests: &mut [&mut GuestSession<Endpoint>]) {
    for _ in 0..12 {
        hub.borrow_mut().advance(50);
        lobby.poll(|_, p| Some(format!("Guest {p}")));
        guests.iter_mut().for_each(|g| g.poll());
    }
}

#[test]
fn the_same_rules_let_everybody_in() {
    let hub = Hub::new(20);
    let mut lobby = HostLobby::new(end(&hub, 1), setup());
    hub.borrow_mut().since = [(1, 1_700_000_000), (2, 1_800_000_000)].into();
    hub.borrow_mut().join(1, 2);
    // the rules of Settlers III are others there, but nobody plays that
    let mut g = guest(&hub, 2, release("9.9.1", &["s3"]));
    run(&hub, &mut lobby, &mut [&mut g]);
    assert_eq!((&g.kicked, &g.other), (&None, &None));
    // (everybody hears how old the others' accounts are)
    assert_eq!(g.lobby.as_ref().map(|s| s.machines.iter().map(|m| m.since).collect()), Some(vec![1_700_000_000, 1_800_000_000]));
    assert_eq!(g.host_release, Some(Release::own()));
}

#[test]
fn others_hear_which_release_they_need() {
    let hub = Hub::new(20);
    let mut lobby = HostLobby::new(end(&hub, 1), setup());
    hub.borrow_mut().join(1, 2);
    hub.borrow_mut().join(1, 3);
    let mut rules = guest(&hub, 2, release("9.9.1", &["s2"]));
    let mut words = guest(&hub, 3, Release { protocol: 99, oldest: 98, ..release("9.9.2", &[]) });
    run(&hub, &mut lobby, &mut [&mut rules, &mut words]);
    let other = rules.other.clone().expect("a way out");
    assert_eq!((other.release.clone(), other.why, other.games.clone()), (Release::own(), Why::Rules, vec![GameId::S2]));
    assert!(rules.kicked.unwrap().contains(&Release::own().version));
    assert_eq!(words.other.unwrap().why, Why::Messages);
    assert_eq!((lobby.setup.machines.len(), lobby.setup.people.len()), (1, 1), "their places are free again");
}

/// The host turns to a game that the guest's release plays by other rules.
#[test]
fn another_map_shows_who_cannot_follow() {
    let hub = Hub::new(20);
    let mut lobby = HostLobby::new(end(&hub, 1), setup());
    hub.borrow_mut().join(1, 2);
    let mut g = guest(&hub, 2, release("9.9.1", &["s3", "mixed"]));
    run(&hub, &mut lobby, &mut [&mut g]);
    // as if the files of all games were there
    g.wish(wusel_match::setup::Wish::Files { games: GameId::ALL.to_vec() });
    run(&hub, &mut lobby, &mut [&mut g]);
    let m = lobby.setup.machines[1].clone();
    assert_eq!((m.apart, m.release.as_str(), m.unmixed), (vec![GameId::S3], "9.9.1", true));
    assert!(!m.games.contains(&GameId::S3) && m.games.contains(&GameId::S4));
    let release_problems = |s: &Setup| s.problems().into_iter().filter(|p| matches!(p, Problem::Release { .. })).collect::<Vec<_>>();
    assert_eq!(release_problems(&lobby.setup), []);
    lobby.change(|s| s.set_map(Map { game: GameId::S3, name: "other".into(), checksum: 2 }, vec![None; 4]));
    run(&hub, &mut lobby, &mut [&mut g]);
    let seen = g.lobby.clone().expect("it stays in the room");
    assert_eq!(release_problems(&seen), [Problem::Release { machine: 1, game: Some(GameId::S3) }]);
    assert!(!seen.common_games().contains(&GameId::S3));
    // two games on one map
    lobby.change(|s| {
        s.set_map(Map { game: GameId::S4, name: "third".into(), checksum: 3 }, vec![None; 4]);
        s.places[0].tribe = Some(Tribe { game: GameId::S2, number: 0 });
    });
    assert_eq!(release_problems(&lobby.setup), [Problem::Release { machine: 1, game: None }]);
}

/// The host adds a mode, and scripts go another way with the guest's release.
#[test]
fn a_mode_shows_who_cannot_follow() {
    let hub = Hub::new(20);
    let mut lobby = HostLobby::new(end(&hub, 1), setup());
    hub.borrow_mut().join(1, 2);
    let mut g = guest(&hub, 2, release("9.9.1", &["script"]));
    run(&hub, &mut lobby, &mut [&mut g]);
    g.wish(wusel_match::setup::Wish::Files { games: GameId::ALL.to_vec() });
    run(&hub, &mut lobby, &mut [&mut g]);
    let m = lobby.setup.machines[1].clone();
    assert_eq!((m.apart, m.release.as_str(), m.unmixed, m.unscripted), (vec![], "9.9.1", false, true));
    let scripts = |s: &Setup| s.problems().contains(&Problem::Scripts { machine: 1 });
    assert!(!scripts(&lobby.setup));
    let mode = Mode::read(Kind::Mode, "mode", "mode{ name = \"M\", settings = { n = { default = 3, from = 1, to = 9 } } }").unwrap();
    lobby.change(|s| _ = s.add_mode(mode));
    lobby.change(|s| _ = s.choose(Some("mode"), "n", Setting::Number(20)));
    run(&hub, &mut lobby, &mut [&mut g]);
    let seen = g.lobby.clone().expect("it stays in the room");
    assert!(scripts(&seen) && scripts(&lobby.setup));
    // guests read what it says about itself and what is chosen; the script itself stays here
    assert_eq!(seen.modes[0].value("n"), Some(Setting::Number(9)));
    assert!(seen.missing_mode().is_some() && lobby.setup.missing_mode().is_none());
    // whoever comes now is not let in
    hub.borrow_mut().join(1, 3);
    let mut late = guest(&hub, 3, release("9.9.2", &["script"]));
    run(&hub, &mut lobby, &mut [&mut g, &mut late]);
    assert_eq!(late.other.map(|o| o.why), Some(Why::Rules));
}

#[test]
fn a_running_match_takes_the_same_rules_only() {
    let hub = Hub::new(20);
    let mut host = Host::new(end(&hub, 1), empty(), 1, vec![2, 3]);
    hub.borrow_mut().join(1, 2);
    hub.borrow_mut().join(1, 3);
    let mut same = guest(&hub, 2, release("9.9.1", &["s3", "s4", "wl", "mixed"]));
    let mut other = guest(&hub, 3, release("9.9.2", &["s2"]));
    for _ in 0..40 {
        hub.borrow_mut().advance(50);
        host.poll();
        same.poll();
        other.poll();
    }
    assert!(same.game.is_some() && same.kicked.is_none());
    assert_eq!(other.other.map(|o| (o.release.version, o.why)), Some((Release::own().version, Why::Rules)));
    assert_eq!(host.guest_players().len(), 1);
}

/// A match of nobody on a small green map.
fn empty() -> Match {
    use wusel_s2::{State, data::Nation, geometry::Size, ground::{Land, S2Ground, Surface}, settings::{PlayerSetup, Settings}};
    let land = S2Ground::flat(Size::new(64, 64), Surface::MEADOW);
    let players = [Nation::Romans, Nation::Japanese, Nation::Vikings].map(PlayerSetup::human);
    State::new(Land::S2(land), &players, Settings::default()).unwrap().into()
}

/// What a guest of protocol 16 says, and a word that nobody knows yet.
#[test]
fn old_greetings_and_new_words() {
    let hub = Hub::new(20);
    let mut lobby = HostLobby::new(end(&hub, 1), setup());
    hub.borrow_mut().join(1, 2);
    let mut old = end(&hub, 2);
    let mut hello = encode(&Msg::Hello { protocol: 16, game_version: "0.5.1083".into(), oldest: 0, rules: Rules::default() });
    hello.truncate(hello.len() - 12);
    old.send(1, true, &hello);
    hub.borrow_mut().join(1, 3);
    let mut new = guest(&hub, 3, release("9.9.9", &[]));
    // a message of a kind that comes later, and one with a field more
    new.transport.send(1, true, &[200, 0, 0, 0, 1, 2, 3]);
    let mut stand = encode(&Msg::Stand(Stand::Away));
    stand.extend([1, 2, 3, 4]);
    new.transport.send(1, true, &stand);
    run(&hub, &mut lobby, &mut [&mut new]);
    assert_eq!(lobby.setup.machines.len(), 2, "the old one is gone");
    assert!(new.kicked.is_none());
    assert!(lobby.stands().iter().any(|s| s.1 == Stand::Away));
}
