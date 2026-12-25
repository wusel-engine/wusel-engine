// SPDX-License-Identifier: GPL-3.0-or-later

//! Two players trade.

use crate::common;
use common::{begin, build, headquarters, stock};
use wusel_formats_wl::model::{Item, WareId};
use wusel_wl::market::{Deal, Told};
use wusel_wl::player::News;
use wusel_wl::{Id, Order, State};

fn until(s: &mut State, seconds: u32, what: &str, mut so: impl FnMut(&State) -> bool) -> u32 {
    let from = s.time;
    while !so(s) {
        assert!(s.time - from < seconds * 1000, "{what}: not within {seconds} s");
        s.step();
    }
    println!("{what}: after {} s", (s.time - from) / 1000);
    (s.time - from) / 1000
}

/// A finished market for each of the first two players, with its carrier.
fn markets() -> Option<(State, [Id; 2])> {
    let mut s = begin("Crater.wmf", &["barbarians", "empire"], 3)?;
    let at = [(1, "barbarians_market"), (2, "empire_market")].map(|(p, name)| build(&mut s, p, name).expect("a place for a market"));
    until(&mut s, 2400, "both markets stand", |s| {
        at.iter().all(|p| s.ground[*p].standing.is_some_and(|x| s.as_market(x.id).is_some_and(|m| m.carrier.is_some())))
    });
    let ids = at.map(|p| s.ground[p].standing.unwrap().id);
    assert!(s.can_trade(ids[0], ids[1]), "somebody can walk from one to the other");
    Some((s, ids))
}

fn ware(s: &State, name: &str) -> WareId {
    s.data.ware(name).unwrap()
}

fn offer(s: &mut State, from: Id, batches: Option<u32>) -> u32 {
    let (gives, wants) = (vec![(ware(s, "log"), 3)], vec![(ware(s, "granite"), 2)]);
    assert!(s.obey(1, &Order::Offer { market: from, to: 2, gives, wants, batches }));
    s.trades().last().unwrap().id
}

fn deal(s: &mut State, player: u8, trade: u32, deal: Deal) -> bool {
    s.obey(player, &Order::Deal { trade, deal })
}

fn told(s: &State, player: usize, what: Told) -> usize {
    s.players[player].messages.iter().filter(|m| matches!(&m.news, News::Trade { told, .. } if *told == what)).count()
}

fn people(s: &State, player: u8, name: &str) -> u32 {
    let kind = s.data.worker(name).unwrap();
    s.as_building(headquarters(s, player)).unwrap().warehouse().unwrap().stock(Item::Worker(kind))
}

#[test]
fn two_batches() {
    let Some((mut s, [a, b])) = markets() else { return };
    let oxen = people(&s, 1, "barbarians_ox");
    let before = [stock(&s, 1, "log"), stock(&s, 1, "granite"), stock(&s, 2, "log"), stock(&s, 2, "granite")];
    let t = offer(&mut s, a, Some(2));
    assert_eq!(told(&s, 2, Told::Offered), 1);
    // nobody else can answer it, and it needs a market
    assert!(!deal(&mut s, 1, t, Deal::Accept(a)) && !deal(&mut s, 2, t, Deal::Accept(a)) && !deal(&mut s, 1, t, Deal::Reject));
    assert!(deal(&mut s, 2, t, Deal::Accept(b)));
    until(&mut s, 1200, "the first ones are on their way", |s| s.as_building(a).unwrap().queues.iter().any(|q| q.workers.iter().any(|w| s.as_bob(*w).unwrap().at != s.as_building(a).unwrap().at)));
    // a saved match goes on in the same way
    let mut twin = State::load(&s.save(), s.data.clone()).unwrap();
    for _ in 0..60 * 20 {
        s.step();
        twin.step();
    }
    assert_eq!(s.hash(), twin.hash());
    until(&mut s, 3600, "both batches are there", |s| s.trades().is_empty());
    assert_eq!([told(&s, 1, Told::Complete), told(&s, 2, Told::Complete)], [1, 1]);
    // everything comes home
    until(&mut s, 600, "the wares are in the stores", |s| {
        [stock(s, 1, "log"), stock(s, 1, "granite"), stock(s, 2, "log"), stock(s, 2, "granite")] == [before[0] - 6, before[1] + 4, before[2] + 6, before[3] - 4]
    });
    until(&mut s, 600, "the oxen as well", |s| people(s, 1, "barbarians_ox") == oxen);
    assert!(s.as_building(a).unwrap().queues.is_empty() && s.as_building(b).unwrap().queues.is_empty());
}

#[test]
fn a_market_burns() {
    let Some((mut s, [a, b])) = markets() else { return };
    let donkeys = people(&s, 2, "empire_donkey");
    let t = offer(&mut s, a, None);
    assert!(deal(&mut s, 2, t, Deal::Accept(b)));
    let away = |s: &State, m: Id| s.as_building(m).unwrap().queues.iter().any(|q| q.workers.iter().any(|w| s.as_bob(*w).unwrap().at != s.as_building(m).unwrap().at));
    until(&mut s, 1200, "on their way", |s| away(s, a) && away(s, b));
    for _ in 0..200 {
        s.step();
    }
    assert!(s.obey(1, &Order::Remove { id: a, all: false }));
    for _ in 0..100 {
        s.step();
    }
    assert!(s.trades().is_empty(), "nobody is left to trade with");
    assert_eq!(told(&s, 2, Told::Cancelled), 1);
    until(&mut s, 1500, "the donkeys are at home", |s| people(s, 2, "empire_donkey") == donkeys);
}

#[test]
fn pause_and_more() {
    let Some((mut s, [a, b])) = markets() else { return };
    let t = offer(&mut s, a, Some(1));
    assert!(deal(&mut s, 2, t, Deal::Accept(b)));
    assert!(deal(&mut s, 1, t, Deal::Pause(true)));
    let log = Item::Ware(ware(&s, "log"));
    let share = |wanted| Order::Share { market: a, trade: t, item: log, wanted };
    common::minutes(&mut s, 6);
    assert_eq!(s.trade(t).unwrap().sides[0].done, 0, "it rests");
    // less than a batch: it cannot go on, and what is too much goes back
    let logs = stock(&s, 1, "log");
    assert!(s.obey(1, &share(1)) && !deal(&mut s, 1, t, Deal::Pause(false)));
    until(&mut s, 400, "two logs go back", |s| stock(s, 1, "log") == logs + 2);
    assert!(s.obey(1, &share(3)) && deal(&mut s, 1, t, Deal::Pause(false)));
    assert!(!s.obey(1, &share(2)), "not while it runs");
    // a longer trade
    assert!(deal(&mut s, 1, t, Deal::Extend(Some(4))) && deal(&mut s, 1, t, Deal::Extend(None)));
    assert!(!deal(&mut s, 1, t, Deal::AcceptMore(Some(4))), "not one's own");
    assert!(deal(&mut s, 2, t, Deal::RejectMore(None)) && deal(&mut s, 2, t, Deal::AcceptMore(Some(4))));
    assert_eq!(s.trade(t).unwrap().batches, Some(5));
    until(&mut s, 1800, "one batch", |s| s.trade(t).unwrap().sides[0].done == 1);
    assert!(deal(&mut s, 2, t, Deal::Cancel) && s.trades().is_empty());
    common::minutes(&mut s, 10);
}

#[test]
fn nonsense_is_refused() {
    let Some((mut s, [a, _])) = markets() else { return };
    let (log, granite) = (ware(&s, "log"), ware(&s, "granite"));
    let mut bad = |player: u8, to: u8, gives: Vec<(WareId, u32)>, wants: Vec<(WareId, u32)>, batches: Option<u32>| {
        s.obey(player, &Order::Offer { market: a, to, gives, wants, batches })
    };
    assert!(!bad(2, 1, vec![(log, 1)], vec![(granite, 1)], Some(1)), "somebody else's market");
    assert!(!bad(1, 1, vec![(log, 1)], vec![(granite, 1)], Some(1)));
    assert!(!bad(1, 9, vec![(log, 1)], vec![(granite, 1)], Some(1)));
    assert!(!bad(1, 2, vec![], vec![(granite, 1)], Some(1)));
    assert!(!bad(1, 2, vec![(log, 0)], vec![(granite, 1)], Some(1)));
    assert!(!bad(1, 2, vec![(log, 60), (granite, 41)], vec![(granite, 1)], Some(1)));
    assert!(!bad(1, 2, vec![(log, 1), (log, 1)], vec![(granite, 1)], Some(1)));
    assert!(!bad(1, 2, vec![(WareId(9999), 1)], vec![(granite, 1)], Some(1)));
    assert!(!bad(1, 2, vec![(log, 1)], vec![(granite, 1)], Some(0)));
    assert!(!bad(1, 2, vec![(log, 1)], vec![(granite, 1)], Some(101)));
    assert!(s.trades().is_empty());
}
