// SPDX-License-Identifier: GPL-3.0-or-later

//! Trade, docks and ships.

use super::*;
use crate::building::dock::Dock;
use crate::building::trade::{Amount, DONKEY_LOAD, UNLIMITED, WAYPOINTS, ship_load};
use crate::building::{Part, dockyard};
use crate::command::CommandError as E;
use crate::geo::rings;
use crate::movable::{Movable, cargo, ferry};
use crate::war::Target;

const DESTINATION: u8 = WAYPOINTS as u8 - 1;

/// Land on both sides of a strait that is 40 tiles wide. Player 0 has a tower
/// on the left side, at (50, 50).
fn strait() -> State {
    let mut s = meadow(|p| {
        let landscape = match p.x {
            80..120 => Landscape::Water1,
            78..122 => Landscape::Sand,
            _ => Landscape::Grass,
        };
        Tile { landscape, ..Default::default() }
    });
    s.with(|w| settle(w, 0, at(50, 50)));
    s
}

/// A finished building of player 0 near `p`.
fn build(s: &mut State, kind: BuildingKind, p: Pos) -> BuildingId {
    s.with(|w| {
        let p = rings(p, 0, 10).find(|&q| w.can_build(0, kind, q)).expect("room for the building");
        w.add_building(0, kind, p, true).unwrap()
    })
    .unwrap()
}

fn give(s: &mut State, p: Pos, good: Good, amount: u8) {
    s.with(|w| goods(w, p, good, amount));
}

fn add(s: &mut State, kind: MovableKind, count: i32, p: Pos) -> Vec<MovableId> {
    s.with(|w| people(w, 0, kind, count, p)).unwrap()
}

fn act(s: &mut State, command: Command) {
    s.apply(0, &command).unwrap_or_else(|e| panic!("{command:?}: {e}"));
    check(s);
}

fn send(s: &mut State, building: BuildingId, good: Good, amount: u32, to: Pos) {
    act(s, Command::SetWaypoint { building, number: DESTINATION, at: Some(to) });
    act(s, Command::OrderTrade { building, good, amount: Amount::Set(amount) });
}

/// Goods that lie within `radius` of a place.
fn near(s: &mut State, p: Pos, radius: i32, good: Good) -> u32 {
    s.with(|w| rings(p, 0, radius).map(|q| w.stack_size(q, good) as u32).sum()).unwrap()
}

/// All goods of a kind, wherever they are.
fn all(s: &State, good: Good) -> u32 {
    let lying = s.objects.things.iter().map(|(_, o)| match o {
        crate::objects::Object::Stack { good: g, amount } if *g == good => *amount as u32,
        _ => 0,
    });
    let carried = s.movables.iter().map(|m| {
        let on_board = m.transport().map_or(0, |t| t.cargo.iter().filter(|c| c.0 == good).map(|c| c.1 as u32).sum());
        u32::from(m.carries == Some(good)) + on_board
    });
    lying.sum::<u32>() + carried.sum::<u32>()
}

/// Saving and loading in the middle makes no difference.
fn check_saving(s: &mut State) {
    let mut loaded = State::load(&s.save()).unwrap();
    assert_eq!(loaded.hash(), s.hash());
    run(&mut loaded, 5);
    run(s, 5);
    assert_eq!(loaded.hash(), s.hash());
}

/// A village with a market place, planks, carriers and donkeys.
fn market(donkeys: i32) -> (State, BuildingId) {
    let mut s = village();
    let market = build(&mut s, BuildingKind::MarketPlace, at(60, 40));
    give(&mut s, at(40, 60), Good::Plank, 8);
    give(&mut s, at(42, 60), Good::Plank, 8);
    give(&mut s, at(44, 60), Good::Coal, 8);
    add(&mut s, MovableKind::Bearer, 8, at(50, 64));
    add(&mut s, MovableKind::Donkey, donkeys, at(60, 60));
    (s, market)
}

#[test]
fn donkeys_bring_goods_to_the_destination() {
    let (mut s, market) = market(2);
    let there = at(120, 50);
    let trade = |s: &State| s.buildings.get(market).unwrap().trade().unwrap().clone();
    // nothing moves without a destination, but the goods are collected
    act(&mut s, Command::OrderTrade { building: market, good: Good::Plank, amount: Amount::Add(8) });
    act(&mut s, Command::OrderTrade { building: market, good: Good::Plank, amount: Amount::Add(-3) });
    assert_eq!(trade(&s).ordered(Good::Plank), 5);
    run(&mut s, 60);
    check(&mut s);
    assert_eq!((trade(&s).ordered(Good::Plank), trade(&s).traders.len()), (0, 0));
    act(&mut s, Command::SetWaypoint { building: market, number: DESTINATION, at: Some(there) });
    act(&mut s, Command::SetWaypoint { building: market, number: 0, at: Some(at(90, 90)) });
    assert_eq!(trade(&s).route(), [at(90, 90), there]);
    run(&mut s, 1);
    check(&mut s);
    assert_eq!(trade(&s).traders.len(), 2, "both donkeys are called");
    let loaded = |s: &State| s.movables.iter().filter(|m| m.kind.is_trader() && m.is_attackable()).count();
    assert!(run_until(&mut s, 60, |s| loaded(s) == 2));
    check(&mut s);
    check_saving(&mut s);
    let passes = |s: &State| s.movables.iter().any(|m| m.kind.is_trader() && m.pos.distance(at(90, 90)) < 2);
    assert!(run_until(&mut s, 120, passes), "nobody goes to the waypoint");
    let free = |s: &State| s.movables.iter().filter(|m| m.kind.is_trader()).all(cargo::is_free);
    assert!(run_until(&mut s, 600, |s| free(s) && trade(s).traders.is_empty()));
    run(&mut s, 5);
    check(&mut s);
    assert_eq!(near(&mut s, there, 6, Good::Plank), 5);
    assert_eq!(all(&s, Good::Plank), 16);
}

#[test]
fn orders_without_end_and_stopped_markets() {
    let (mut s, market) = market(1);
    let order = |amount| Command::OrderTrade { building: market, good: Good::Coal, amount };
    act(&mut s, order(Amount::Unlimited));
    act(&mut s, order(Amount::Add(-8)));
    let ordered = |s: &State| s.buildings.get(market).unwrap().trade().unwrap().ordered(Good::Coal);
    assert_eq!(ordered(&s), UNLIMITED);
    act(&mut s, Command::SetWaypoint { building: market, number: 1, at: Some(at(100, 60)) });
    let is_loaded = |s: &State| s.movables.iter().any(|m| m.kind.is_trader() && m.is_attackable());
    assert!(run_until(&mut s, 60, |s| ordered(s) == UNLIMITED && is_loaded(s)));
    act(&mut s, Command::SetPriority { building: market, priority: Priority::Stopped });
    run(&mut s, 120);
    let brought = near(&mut s, at(100, 60), 6, Good::Coal);
    assert!((1..=DONKEY_LOAD.0 as u32).contains(&brought), "{brought}");
    act(&mut s, Command::SetPriority { building: market, priority: Priority::High });
    assert!(run_until(&mut s, 900, |s| all(s, Good::Coal) == 8
        && !is_loaded(s)
        && s.buildings.get(market).unwrap().trade().unwrap().traders.is_empty()
        && s.economy.offers.iter().map(|o| o.1).filter(|o| o.good == Good::Coal).map(|o| o.amount).sum::<u16>() == 8));
    assert_eq!(near(&mut s, at(100, 60), 6, Good::Coal), 8);
    check(&mut s);
}

#[test]
fn a_robbed_donkey_drops_its_goods() {
    let (mut s, market) = market(1);
    send(&mut s, market, Good::Plank, 2, at(120, 50));
    let donkey = s.movables.iter().find(|m| m.kind == MovableKind::Donkey).unwrap().id;
    assert!(!s.with(|w| cargo::rob(w, donkey)).unwrap(), "it carries nothing yet");
    assert!(run_until(&mut s, 300, |s| s.movables.get(donkey).unwrap().pos.x > 100));
    assert!(s.with(|w| cargo::rob(w, donkey)).unwrap());
    run(&mut s, 1);
    assert!(s.take_notices().iter().any(|n| matches!(n, Notice::TradeAttacked { movable, .. } if *movable == donkey)));
    let m = s.movables.get(donkey).unwrap();
    assert!(cargo::is_free(m));
    let place = m.pos;
    assert_eq!(near(&mut s, place, 4, Good::Plank), 2);
    check(&mut s);
    // it goes again when there is something new
    act(&mut s, Command::OrderTrade { building: market, good: Good::Plank, amount: Amount::Set(2) });
    assert!(run_until(&mut s, 300, |s| s.movables.get(donkey).unwrap().is_attackable()));
    // a dead one leaves its goods behind
    s.with(|w| w.kill(donkey));
    check(&mut s);
    assert_eq!(all(&s, Good::Plank), 16);
}

#[test]
fn soldiers_rob_donkeys_on_their_way() {
    let (mut s, market) = market(1);
    send(&mut s, market, Good::Plank, 2, at(130, 50));
    let donkey = s.movables.iter().find(|m| m.kind == MovableKind::Donkey).unwrap().id;
    let robbers = s.with(|w| people(w, 1, MovableKind::Swordsman1, 3, at(110, 60))).unwrap();
    assert!(run_until(&mut s, 60, |s| s.movables.get(donkey).unwrap().is_attackable()));
    let is_robbed = |s: &State| s.notices.iter().any(|n| matches!(n, Notice::TradeAttacked { player: 0, .. }));
    assert!(run_until(&mut s, 120, is_robbed));
    run(&mut s, 5);
    check(&mut s);
    // it lives and carries nothing, and nobody goes after it any more
    let m = s.movables.get(donkey).unwrap();
    assert!(cargo::is_free(m) && !m.is_attackable() && m.health == m.kind.health());
    assert_eq!(all(&s, Good::Plank), 16);
    assert_eq!(s.players[1].statistics.kills, 0);
    let is_after_it = |m: &Movable| matches!(&m.job, Job::Unit(u) if u.soldier.enemy == Some(Target::Movable(donkey)));
    assert!(robbers.iter().all(|&id| !is_after_it(s.movables.get(id).unwrap())));
}

#[test]
fn a_market_that_falls_gives_everything_back() {
    let (mut s, market) = market(1);
    act(&mut s, Command::OrderTrade { building: market, good: Good::Plank, amount: Amount::Unlimited });
    act(&mut s, Command::OrderTrade { building: market, good: Good::Coal, amount: Amount::Set(3) });
    run(&mut s, 25);
    act(&mut s, Command::SetWaypoint { building: market, number: DESTINATION, at: Some(at(130, 50)) });
    run(&mut s, 2);
    act(&mut s, Command::DestroyBuilding { building: market });
    // planks and stones of the house come back, too
    run(&mut s, 60);
    check(&mut s);
    assert!(s.movables.iter().filter(|m| m.kind.is_trader()).all(cargo::is_free));
    assert!(s.economy.requests.is_empty());
    let offered: u32 = s.economy.offers.iter().filter(|o| o.1.good == Good::Coal).map(|o| o.1.amount as u32).sum();
    assert_eq!((offered, all(&s, Good::Coal)), (8, 8));
}

#[test]
fn goods_change_hands_with_the_land() {
    // the destination belongs to player 1, and so do the goods there
    let (mut s, market) = market(2);
    s.with(|w| settle(w, 1, at(130, 50)));
    send(&mut s, market, Good::Plank, 4, at(118, 50));
    s.with(|w| people(w, 1, MovableKind::Bearer, 3, at(135, 60)));
    let stock = s.with(|w| {
        let p = rings(at(130, 65), 0, 9).find(|&p| w.can_build(1, BuildingKind::Stock, p)).unwrap();
        let stock = w.add_building(1, BuildingKind::Stock, p, true).unwrap();
        w.apply(1, &Command::SetStock { at: p, building: None, good: Good::Plank, accept: true }).unwrap();
        stock
    });
    let stored = |s: &mut State| s.with(|w| w.goods_stored(1, Good::Plank)).unwrap();
    for _ in 0..60 {
        run(&mut s, 5);
        check(&mut s);
    }
    assert_eq!(stored(&mut s), 4);
    let place = s.buildings.get(stock.unwrap()).unwrap().pos;
    assert_eq!(near(&mut s, place, 6, Good::Plank), 4, "carriers of player 1 fetch them");
    // the land around the market is lost while goods are on their way to it
    act(&mut s, Command::OrderTrade { building: market, good: Good::Plank, amount: Amount::Set(9) });
    run(&mut s, 6);
    assert!(s.buildings.get(market).unwrap().trade().unwrap().coming(Good::Plank) > 0);
    s.with(|w| {
        w.remove_tower(at(50, 50));
        settle(w, 1, at(75, 30));
    });
    check(&mut s);
    assert!(s.buildings.get(market).is_none());
    run(&mut s, 60);
    check(&mut s);
    // half of the planks of the house are there as well
    assert!(all(&s, Good::Plank) >= 16);
}

// --- docks and ships ---

/// The strait with a building of player 0 on the shore, and its dock.
fn with_dock(kind: BuildingKind) -> (State, BuildingId) {
    let mut s = strait();
    let building = build(&mut s, kind, at(66, 50));
    let nothing = s.with(|w| w.dock_site(building, at(60, 50))).unwrap();
    assert_eq!(nothing, None, "that is land");
    assert_eq!(s.apply(0, &Command::SetDock { building, at: at(110, 50) }), Err(E::BadPlace), "too far away");
    act(&mut s, Command::SetDock { building, at: at(83, 52) });
    let dock = s.buildings.get(building).unwrap().dock().unwrap();
    s.with(|w| {
        assert_eq!(w.g.passage(dock.at), Passage::Land);
        assert_eq!(w.partition_at(dock.at), w.partition_at(at(50, 60)));
        for p in dock.pier() {
            assert!(w.g.passage(p) == Passage::Land && !w.g.is_blocked(p) && w.g.is_protected(p));
            assert_eq!(w.partition_at(p), w.partition_at(dock.at));
        }
    });
    (s, building)
}

fn dock_of(s: &State, building: BuildingId) -> Dock {
    s.buildings.get(building).unwrap().dock().unwrap()
}

#[test]
fn ships_bring_goods_to_the_other_side() {
    let (mut s, harbor) = with_dock(BuildingKind::Harbor);
    let place = s.buildings.get(harbor).unwrap().loading_place().unwrap();
    assert_eq!(place, dock_of(&s, harbor).ship_place(3));
    for (i, good) in [Good::Plank, Good::Stone, Good::Iron, Good::Coal].into_iter().enumerate() {
        give(&mut s, at(40 + 2 * i as i32, 60), good, 8);
    }
    add(&mut s, MovableKind::Bearer, 10, at(50, 64));
    let ship = add(&mut s, MovableKind::CargoShip, 1, at(95, 90))[0];
    // the shore must be close to the destination
    let far = Command::SetWaypoint { building: harbor, number: DESTINATION, at: Some(at(100, 80)) };
    act(&mut s, far);
    let shore = s.buildings.get(harbor).unwrap().trade().unwrap().destination().unwrap();
    assert!((78..=82).contains(&shore.x) || (117..=121).contains(&shore.x), "{shore:?}");
    act(&mut s, Command::SetWaypoint { building: harbor, number: DESTINATION, at: Some(at(121, 40)) });
    act(&mut s, Command::SetWaypoint { building: harbor, number: 0, at: Some(at(100, 100)) });
    // collect first, so that the ship is full
    act(&mut s, Command::SetPriority { building: harbor, priority: Priority::High });
    for good in [Good::Plank, Good::Stone, Good::Iron, Good::Coal] {
        act(&mut s, Command::OrderTrade { building: harbor, good, amount: Amount::Set(8) });
    }
    let mut most = 0;
    for _ in 0..600 {
        run(&mut s, 1);
        let on_board = s.movables.get(ship).unwrap().transport().unwrap().cargo.len();
        most = most.max(on_board);
        if s.now % 10_000 == 0 {
            check(&mut s);
        }
        if s.now == 100_000 {
            check_saving(&mut s);
        }
    }
    assert!((1..=ship_load(People::Roman).0).contains(&most), "{most}");
    let there = at(122, 40);
    let landed: Vec<u32> = [Good::Plank, Good::Stone, Good::Iron, Good::Coal].map(|g| near(&mut s, there, 9, g)).into();
    assert_eq!(landed, [8; 4]);
    assert!(cargo::is_free(s.movables.get(ship).unwrap()));
    check(&mut s);
}

#[test]
fn several_ships_share_a_harbour() {
    let (mut s, harbor) = with_dock(BuildingKind::Harbor);
    for i in 0..8 {
        give(&mut s, at(40 + 2 * i, 60), [Good::Plank, Good::Stone][i as usize % 2], 8);
    }
    add(&mut s, MovableKind::Bearer, 20, at(50, 64));
    // one of them lies where the others want to load
    let place = s.buildings.get(harbor).unwrap().loading_place().unwrap();
    add(&mut s, MovableKind::Ferry, 1, place);
    let ships = add(&mut s, MovableKind::CargoShip, 3, at(90, 80));
    send(&mut s, harbor, Good::Plank, 32, at(121, 40));
    act(&mut s, Command::OrderTrade { building: harbor, good: Good::Stone, amount: Amount::Unlimited });
    let mut used: std::collections::BTreeSet<MovableId> = std::collections::BTreeSet::new();
    for _ in 0..900 {
        run(&mut s, 1);
        used.extend(ships.iter().filter(|&&id| !s.movables.get(id).unwrap().transport().unwrap().cargo.is_empty()));
    }
    check(&mut s);
    assert!(used.len() > 1, "only {used:?} worked");
    let there = at(122, 40);
    assert_eq!((near(&mut s, there, 9, Good::Plank), near(&mut s, there, 9, Good::Stone)), (32, 32));
}

#[test]
fn a_dockyard_builds_ships() {
    let (mut s, yard) = with_dock(BuildingKind::Dockyard);
    let order = |ship| Command::OrderShip { building: yard, ship };
    assert_eq!(s.apply(0, &order(MovableKind::Donkey)), Err(E::BadValue));
    give(&mut s, at(40, 60), Good::Plank, 8);
    give(&mut s, at(42, 60), Good::Plank, 8);
    give(&mut s, at(44, 60), Good::Iron, 4);
    give(&mut s, at(46, 60), Good::Hammer, 1);
    add(&mut s, MovableKind::Bearer, 12, at(50, 64));
    assert!(run_until(&mut s, 60, |s| s.buildings.get(yard).unwrap().worker.is_some()));
    run(&mut s, 60);
    // nothing is fetched without an order
    assert!(s.economy.requests.is_empty());
    act(&mut s, order(MovableKind::CargoShip));
    assert_eq!(s.apply(0, &order(MovableKind::Ferry)), Err(E::BadValue), "one after the other");
    assert_eq!(s.apply(0, &Command::SetDock { building: yard, at: at(83, 60) }), Err(E::BadValue));
    let site = |s: &State| s.buildings.get(yard).unwrap().ship_site(&s.numbers);
    assert!(run_until(&mut s, 300, |s| site(s).is_some_and(|s| (300..700).contains(&s.progress))));
    check(&mut s);
    check_saving(&mut s);
    let place = site(&s).unwrap();
    assert_eq!(place.at, dock_of(&s, yard).ship_place(dockyard::BUILDING_DISTANCE));
    assert!(run_until(&mut s, 600, |s| site(s).is_none()));
    let ship = s.movables.iter().find(|m| m.kind == MovableKind::CargoShip).unwrap();
    assert_eq!((ship.pos, ship.dir), (place.at, place.dir));
    assert!(s.take_notices().iter().any(|n| matches!(n, Notice::ShipFinished { .. })));
    check(&mut s);
    assert_eq!((all(&s, Good::Plank), all(&s, Good::Iron)), (10, 3), "6 planks and 1 iron for the Romans");
    // the next one is built at the same place; the finished one makes room
    act(&mut s, order(MovableKind::Ferry));
    assert!(run_until(&mut s, 900, |s| s.movables.iter().any(|m| m.kind == MovableKind::Ferry)));
    run(&mut s, 10);
    check(&mut s);
    assert_eq!((all(&s, Good::Plank), all(&s, Good::Iron)), (6, 2));
    assert!(s.economy.requests.is_empty());
}

#[test]
fn every_people_pays_its_price() {
    use dockyard::ship_cost;
    for people in [People::Roman, People::Egyptian, People::Asian, People::Amazon] {
        for ship in [MovableKind::Ferry, MovableKind::CargoShip] {
            let cost = ship_cost(people, ship);
            assert!(cost.iter().all(|c| c.1 <= crate::kinds::STACK_SIZE) && cost[0].1 >= 4);
            let data = crate::data::building(people, BuildingKind::Dockyard).unwrap();
            for (good, _) in cost.iter().filter(|c| c.1 > 0) {
                assert!(data.wants.iter().any(|w| w.good == Some(*good)), "{people:?} {good:?}");
            }
        }
        assert!(ferry::seats(people) >= 6 && ship_load(people).0 >= 2);
    }
}

#[test]
fn a_ferry_carries_soldiers_across() {
    let mut s = strait();
    let soldiers = add(&mut s, MovableKind::Swordsman1, 9, at(60, 60));
    let ferry = add(&mut s, MovableKind::Ferry, 1, at(95, 60))[0];
    let bearer = add(&mut s, MovableKind::Bearer, 1, at(60, 66))[0];
    assert_eq!(s.apply(0, &Command::Board { movables: soldiers.clone(), ferry }), Err(E::BadPlace), "too far out");
    act(&mut s, Command::Move { movables: vec![ferry], to: at(79, 60) });
    let ship = |s: &State| s.movables.get(ferry).unwrap().clone();
    run(&mut s, 30);
    let pos = ship(&s).pos;
    assert!(pos.distance(at(80, 60)) <= 2, "{pos:?}");
    assert_eq!(s.with(|w| w.ferry_near(0, at(84, 62))), Some(Some(ferry)));
    assert_eq!(s.apply(0, &Command::Board { movables: vec![bearer], ferry }), Err(E::NoMovable));
    act(&mut s, Command::Board { movables: soldiers.clone(), ferry });
    // one of them has something else to do
    act(&mut s, Command::Move { movables: vec![soldiers[0]], to: at(30, 60) });
    let on_board = |s: &State| ship(s).transport().unwrap().passengers.len();
    assert!(run_until(&mut s, 60, |s| ship(s).transport().unwrap().expects.is_empty()));
    assert_eq!(on_board(&s), 7, "a Roman ferry has seven seats");
    check(&mut s);
    check_saving(&mut s);
    assert!(s.movables.get(soldiers[0]).unwrap().aboard.is_none());
    // people cannot be ordered about while they are on board
    let aboard = ship(&s).transport().unwrap().passengers.clone();
    assert_eq!(s.apply(0, &Command::Move { movables: aboard.clone(), to: at(50, 50) }), Err(E::NoMovable));
    act(&mut s, Command::Move { movables: vec![ferry], to: at(119, 70) });
    assert!(run_until(&mut s, 60, |s| ship(s).pos == at(119, 70)));
    act(&mut s, Command::Unload { ferries: vec![ferry] });
    assert_eq!(on_board(&s), 0);
    assert_eq!(s.apply(0, &Command::Unload { ferries: vec![ferry] }), Err(E::BadPlace));
    for id in &aboard {
        let m = s.movables.get(*id).unwrap();
        assert!(m.visible && m.pos.x >= 120, "{:?}", m.pos);
    }
    act(&mut s, Command::Move { movables: aboard.clone(), to: at(145, 70) });
    run(&mut s, 60);
    assert!(aboard.iter().all(|&id| s.movables.get(id).unwrap().pos.distance(at(145, 70)) < 10));
    check(&mut s);
}

#[test]
fn passengers_drown_with_their_ferry() {
    let mut s = strait();
    let units = add(&mut s, MovableKind::Pioneer, 3, at(74, 60));
    let ferry = add(&mut s, MovableKind::Ferry, 1, at(82, 60))[0];
    act(&mut s, Command::Board { movables: units.clone(), ferry });
    assert!(run_until(&mut s, 60, |s| units.iter().all(|&u| s.movables.get(u).unwrap().aboard == Some(ferry))));
    // nobody on board becomes a carrier
    let convert = Command::Convert { from: MovableKind::Pioneer, to: MovableKind::Bearer, count: 3, at: at(60, 60) };
    assert_eq!(s.apply(0, &convert), Err(E::NoMovable));
    s.with(|w| w.kill(units[1]));
    assert_eq!(s.movables.get(ferry).unwrap().transport().unwrap().passengers.len(), 2);
    act(&mut s, Command::DestroyMovables { movables: vec![ferry] });
    assert!(s.movables.iter().all(|m| m.kind.is_soldier()), "only the garrison is left");
}

#[test]
fn a_lost_dock_leaves_nothing_reserved() {
    for kind in [BuildingKind::Harbor, BuildingKind::Dockyard] {
        let (mut s, building) = with_dock(kind);
        give(&mut s, at(40, 60), Good::Plank, 8);
        give(&mut s, at(44, 60), Good::Iron, 4);
        give(&mut s, at(46, 60), Good::Hammer, 1);
        add(&mut s, MovableKind::Bearer, 12, at(50, 64));
        run(&mut s, 60);
        if kind == BuildingKind::Harbor {
            send(&mut s, building, Good::Plank, 6, at(121, 40));
            add(&mut s, MovableKind::CargoShip, 1, at(90, 90));
        } else {
            act(&mut s, Command::OrderShip { building, ship: MovableKind::Ferry });
        }
        run(&mut s, 30);
        check(&mut s);
        // somebody stands on the pier, and the shore gets another owner
        let dock = dock_of(&s, building);
        let pier: Vec<Pos> = dock.pier().collect();
        let soldier = s.with(|w| {
            let soldier = w.add_movable(MovableKind::Swordsman1, 0, pier[1]);
            w.remove_tower(at(50, 50));
            assert!(w.claim(dock.at, 1));
            soldier
        });
        run(&mut s, 2);
        check(&mut s);
        let b = s.buildings.get(building).unwrap();
        assert!(b.dock().is_none() && b.ship_site(&s.numbers).is_none() && b.loading_place().is_none());
        assert!(s.take_notices().iter().any(|n| matches!(n, Notice::DockLost { .. })));
        s.with(|w| {
            for &p in &pier {
                assert!(w.g.passage(p) == Passage::Sea && w.g.is_blocked(p), "{p:?}");
            }
            let m = w.s.movables.get(soldier.unwrap()).expect("the soldier swims ashore");
            assert_eq!(w.g.passage(m.pos), Passage::Land);
        });
        if let Part::Dockyard(d) = &s.buildings.get(building).unwrap().part {
            assert_eq!(d.order, None);
            assert!(s.economy.requests.is_empty());
        }
        run(&mut s, 60);
        check(&mut s);
        // torn down, everything can be used again
        act(&mut s, Command::DestroyBuilding { building });
        run(&mut s, 60);
        check(&mut s);
        assert!(s.economy.requests.is_empty());
        for good in [Good::Plank, Good::Iron] {
            let offers = s.economy.offers.iter().map(|o| o.1).filter(|o| o.good == good);
            assert_eq!(offers.map(|o| o.amount as u32).sum::<u32>(), all(&s, good), "{kind:?} {good:?}");
        }
    }
}

#[test]
fn a_dock_can_be_moved() {
    let (mut s, harbor) = with_dock(BuildingKind::Harbor);
    let old = dock_of(&s, harbor);
    act(&mut s, Command::SetWaypoint { building: harbor, number: DESTINATION, at: Some(at(121, 40)) });
    act(&mut s, Command::SetDock { building: harbor, at: at(83, 62) });
    let new = dock_of(&s, harbor);
    assert_ne!(old, new);
    s.with(|w| {
        assert!(old.pier().all(|p| w.g.passage(p) == Passage::Sea));
        assert!(!w.g.is_blocked(old.at) && !w.g.is_protected(old.at), "the shore can be used again");
        assert!(new.pier().all(|p| w.g.passage(p) == Passage::Land));
    });
    assert!(s.buildings.get(harbor).unwrap().trade().unwrap().destination().is_some());
    act(&mut s, Command::DestroyBuilding { building: harbor });
    s.with(|w| assert!(new.pier().all(|p| w.g.passage(p) == Passage::Sea && w.g.is_blocked(p))));
}

#[test]
fn ships_meet_in_a_narrow_place() {
    // two waters joined by a channel, two tiles wide
    let mut s = meadow(|p| {
        let water =
            (20..60).contains(&p.x) || (80..120).contains(&p.x) || (60..80).contains(&p.x) && (50..52).contains(&p.y);
        Tile { landscape: if water { Landscape::Water1 } else { Landscape::Grass }, ..Default::default() }
    });
    let left = add(&mut s, MovableKind::Ferry, 6, at(30, 50));
    let right = add(&mut s, MovableKind::Ferry, 6, at(100, 50));
    act(&mut s, Command::Move { movables: left.clone(), to: at(110, 50) });
    act(&mut s, Command::Move { movables: right.clone(), to: at(25, 50) });
    run(&mut s, 180);
    check(&mut s);
    let x = |id: &MovableId| s.movables.get(*id).unwrap().pos.x;
    assert!(left.iter().all(|id| x(id) >= 80) && right.iter().all(|id| x(id) < 60), "some are stuck");
}

#[test]
fn ships_go_from_place_to_place() {
    let mut s = strait();
    let ship = add(&mut s, MovableKind::CargoShip, 1, at(100, 30))[0];
    act(&mut s, Command::Move { movables: vec![ship], to: at(90, 60) });
    act(&mut s, Command::MoveFurther { movables: vec![ship], to: at(110, 100) });
    act(&mut s, Command::MoveFurther { movables: vec![ship], to: at(90, 130) });
    let is_near = |p: Pos| move |s: &State| s.movables.get(ship).unwrap().pos.distance(p) <= 2;
    assert!(run_until(&mut s, 120, is_near(at(90, 60))));
    check_saving(&mut s);
    assert!(run_until(&mut s, 120, is_near(at(110, 100))));
    assert!(run_until(&mut s, 120, is_near(at(90, 130))));
    run(&mut s, 5);
    assert!(is_near(at(90, 130))(&s));
    check(&mut s);
    // soldiers and ships in one order: each goes where it can
    let soldier = add(&mut s, MovableKind::Swordsman1, 1, at(60, 100))[0];
    act(&mut s, Command::Move { movables: vec![soldier, ship], to: at(79, 100) });
    run(&mut s, 60);
    let x = |id| s.movables.get(id).unwrap().pos;
    assert!(x(soldier).x < 80 && x(ship).x >= 80, "{:?} {:?}", x(soldier), x(ship));
    assert!(x(soldier).distance(at(79, 100)) < 6 && x(ship).distance(at(79, 100)) < 6);
}
