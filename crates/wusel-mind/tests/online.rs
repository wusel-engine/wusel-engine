// SPDX-License-Identifier: GPL-3.0-or-later

//! A mind in a network match: only the host has it, everybody sees who it is and how it cheats,
//! and it goes on when the host has left. Needs the files of Settlers IV.

use wusel_match::ai::{self, Cheat, Computer};
use wusel_match::{GameId, Match, Order, Rulebook, files};
use wusel_mind::preview::{Settings, a_match, numbers};
use wusel_mind::recipe::Recipe;
use wusel_net::lockstep::{GuestSession, Host};
use wusel_net::transport::loopback::{Endpoint, Hub};

fn book() -> Option<Rulebook> {
    let Some(folder) = files::folder(GameId::S4) else {
        eprintln!("skipped: no files of Settlers IV");
        return None;
    };
    Some(std::sync::Arc::new(wusel_game::rules::Rules::load(&folder, false).unwrap()).into())
}

fn otter() -> Recipe {
    Recipe::read(
        r#"{ "id": "mind-otter", "name": "Otter", "author": "Anna", "games": ["s4"],
             "character": { "expansion": 80 },
             "plan": [ { "key": 1, "minutes": 1, "want": [{ "what": "woodcutter", "count": 6 }] },
                       { "key": 2, "want": [{ "what": "lookout", "count": 1 }] } ],
             "rules": [ { "when": [{ "ask": "time", "is": "min", "than": 2 }], "then": [{ "do": "first", "of": "stone" }], "times": 1 } ],
             "cheats": { "goods": { "amount": 20, "every": 30 }, "soldiers": { "amount": 1, "every": 60 } } }"#,
    )
    .unwrap()
    .0
}

struct Net {
    hub: std::rc::Rc<std::cell::RefCell<Hub>>,
    acc: u32,
}

impl Net {
    /// So many seconds of the network's time.
    fn run(&mut self, host: &mut Host<Endpoint>, guests: &mut [&mut GuestSession<Endpoint>], seconds: u32) {
        for _ in 0..seconds * 100 {
            self.hub.borrow_mut().advance(10);
            host.poll();
            guests.iter_mut().for_each(|g| g.poll());
            // four times as fast as people play
            self.acc += 40;
            while self.acc >= 71 && host.can_tick() {
                self.acc -= 71;
                host.tick();
            }
            for g in guests.iter_mut() {
                while g.try_tick() {}
            }
        }
    }
}

fn same(host: &mut Host<Endpoint>, guest: &GuestSession<Endpoint>) {
    let theirs = guest.game.as_ref().unwrap();
    while host.game.tick() < theirs.tick() {
        host.tick();
    }
    assert_eq!((host.game.tick(), host.game.state_hash()), (theirs.tick(), theirs.state_hash()));
    assert_eq!(host.desyncs, 0);
}

#[test]
fn it_plays_on_when_the_host_leaves() {
    let Some(book) = book() else { return };
    wusel_mind::play::install();
    let made = wusel_mind::play::make(&otter().to_text()).unwrap();
    let computer = Computer::of(&*made, 2);
    assert!(computer.is_possible());
    // everybody has a seat for themselves, the mind has the last
    let people = vec![Computer::new(ai::S4_OWN, 1); 2];
    let mut game = a_match(&Settings { seed: 4, ..Settings::default() }, &people, &book).unwrap();
    game.set_computer(1, None);
    game.set_computer(2, Some(computer.clone()));
    // (two seats, three machines: the people share the first)
    let hub = Hub::new(30);
    let endpoint = |id| Endpoint { id, hub: hub.clone() };
    let mut host = Host::with_players(endpoint(1), game, vec![1], Vec::new());
    host.archon = true;
    hub.borrow_mut().join_as(1, 2, "berta");
    hub.borrow_mut().join_as(1, 3, "carla");
    let guest = |id| GuestSession::new(endpoint(id), 1, "test", book.clone());
    let (mut b, mut c) = (guest(2), guest(3));
    let mut net = Net { hub: hub.clone(), acc: 0 };
    net.run(&mut host, &mut [&mut b, &mut c], 40);

    let seen = b.game.as_ref().unwrap().computer(2).unwrap();
    assert_eq!((seen.name.as_str(), seen.cheats.as_slice()), ("Otter", &[Cheat::Goods, Cheat::Soldiers][..]));
    assert_eq!((seen.gifts[0].amount, seen.gifts[0].seconds, seen.gifts[1].amount), (20, 30, 1), "how much it gets, too");
    assert_eq!(ai::find(&seen).unwrap().about().author, "Anna");
    let first = |m: &Match| m.s4().unwrap().players[1].transport[0];
    let steered = |m: &Match| m.s4().unwrap().ai.players[1].steer.clone().unwrap();
    let theirs = b.game.as_ref().unwrap();
    assert!(steered(theirs).wants.contains(&(45, 1)), "the second stage of its plan");
    assert_eq!(first(theirs), 32, "its rule for stones");
    assert_eq!((host.desyncs, b.resyncs, c.resyncs), (0, 1, 1), "one snapshot each, to join");
    let before = numbers(theirs, 2);

    drop(host);
    hub.borrow_mut().drop_link(1, 2);
    hub.borrow_mut().drop_link(1, 3);
    b.poll();
    c.poll();
    assert!(b.host_lost && c.host_lost);
    let mut host = Host::from_guest(b).unwrap();
    hub.borrow_mut().join_as(2, 3, "carla");
    let tick = host.game.tick();
    // whoever changes the order now changes it for good: the rule had its one time, but a new
    // host knows the recipe only, not what the old one remembered
    net.run(&mut host, &mut [&mut c], 60);
    assert!(host.game.tick() > tick + 2000);
    same(&mut host, &c);
    assert_eq!(host.game.computer(2), Some(computer));
    assert!(steered(&host.game).wants.contains(&(45, 1)));
    let after = numbers(&host.game, 2);
    assert!(after.buildings > before.buildings && after.land > before.land && after.soldiers > before.soldiers, "{before:?} {after:?}");

    // somebody takes the seat: no more gifts, no more orders
    host.system_command(Match::people_take(2));
    net.run(&mut host, &mut [&mut c], 5);
    assert_eq!((host.game.computer(2), host.game.ai_level(2)), (None, 0));
    host.system_command(Order::Computer { player: 2, computer: Some(Computer::new("style-turtle", 1)) });
    net.run(&mut host, &mut [&mut c], 5);
    same(&mut host, &c);
    assert_eq!(c.game.as_ref().unwrap().computer(2).map(|c| c.name), Some("Turtle".into()));
}

/// Two savegames of the same moment go on alike: what a mind remembers is in there.
#[test]
fn a_saved_mind_goes_on() {
    let Some(book) = book() else { return };
    wusel_mind::play::install();
    let made = wusel_mind::play::make(&otter().to_text()).unwrap();
    let mut m = a_match(&Settings::default(), &[Computer::new(ai::S4_OWN, 1), Computer::new(ai::S4_OWN, 1)], &book).unwrap();
    m.set_computer(1, Some(Computer::of(&*made, 3)));
    let (mut crew, mut orders) = (ai::Crew::default(), Vec::new());
    let run = |m: &mut Match, crew: &mut ai::Crew, orders: &mut Vec<(u8, Order)>, ticks: u32| {
        for _ in 0..ticks {
            m.step(orders);
            *orders = crew.think(m);
        }
    };
    run(&mut m, &mut crew, &mut orders, 2500);
    let mut again = Match::from_bytes(&m.to_bytes(), &book).unwrap();
    let mut its_crew = ai::Crew::from_bytes(&crew.to_bytes());
    run(&mut m, &mut crew, &mut orders, 2500);
    run(&mut again, &mut its_crew, &mut Vec::new(), 2500);
    let memory = |c: &ai::Crew| c.to_bytes();
    let steer = |m: &Match| m.s4().unwrap().ai.players[0].steer.clone();
    assert_eq!(steer(&m), steer(&again));
    // (the order of the last tick is given twice after loading, once by the crew that slept)
    let a = numbers(&m, 1);
    let b = numbers(&again, 1);
    assert!(a.land.abs_diff(b.land) * 5 < a.land && !memory(&crew).is_empty(), "{a:?} {b:?}");
}
