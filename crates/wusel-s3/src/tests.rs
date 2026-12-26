// SPDX-License-Identifier: GPL-3.0-or-later

//! Small worlds built in code.

use crate::arena::{BuildingId, Key, MovableId, PartitionId};
use crate::building::trade::Amount;
use crate::building::{Part, Phase, stock, tower};
use crate::command::{Command, CommandError};
use crate::economy::NOBODY;
use crate::fog::View;
use crate::geo::{Dir, Pos, at};
use crate::ground::{Crop, Standing};
use crate::kinds::{Action, Arm, BuildingKind, Good, Landscape, MovableKind, Passage, People, Priority, Resource};
use crate::land::{S3Ground, Tile};
use crate::movable::Job;
use crate::notify::Notice;
use crate::player::Player;
use crate::state::{LoadError, Options, State, World};
use wusel_stats::Changes;

mod agreed;
mod crowd;
mod goals;
mod haul;
mod adopted;
mod looks;
mod magic;
mod mono;
mod numbers;
mod reader;
mod sandbox;
mod sea;
mod siege;
mod specialists;
mod trades;
mod war;

const SIZE: i32 = 160;

fn meadow(tile: impl Fn(Pos) -> Tile) -> State {
    let land = S3Ground::new(SIZE, SIZE, 1, tile);
    let players = vec![Player::new(People::Roman, 0), Player::new(People::Asian, 1)];
    State::new(land, players, Options { players_lose: false, ..Default::default() }, 7)
}

/// Grass everywhere, with a tower of player 0 at (50, 50).
fn village() -> State {
    let mut s = meadow(|_| Tile::default());
    s.with(|w| settle(w, 0, at(50, 50)));
    s
}

fn settle(w: &mut World<'_>, player: u8, p: Pos) -> BuildingId {
    let id = w.add_building(player, BuildingKind::Tower, p, true).expect("room for a tower");
    tower::station(w, id, MovableKind::Swordsman1).expect("a place for a soldier");
    id
}

fn run(s: &mut State, seconds: u32) {
    for _ in 0..seconds * 40 {
        s.step();
    }
}

/// Runs until `done`, at most `seconds`; returns whether it was done.
fn run_until(s: &mut State, seconds: u32, done: impl Fn(&State) -> bool) -> bool {
    for _ in 0..seconds * 40 {
        if done(s) {
            return true;
        }
        s.step();
    }
    done(s)
}

fn goods(w: &mut World<'_>, p: Pos, good: Good, amount: u8) {
    for _ in 0..amount {
        assert!(w.drop_good(p, good));
    }
}

fn people(w: &mut World<'_>, player: u8, kind: MovableKind, count: i32, p: Pos) -> Vec<MovableId> {
    (0..count).map(|i| w.add_movable(kind, player, p.plus((i % 10, i / 10)))).collect()
}

/// Looks for things that must never happen.
fn check(s: &mut State) {
    s.with(|w| {
        for m in w.s.movables.iter() {
            let standing = w.g.standing(m.pos);
            if m.visible {
                assert_eq!(standing, Standing::Own(m.id), "{:?} at {:?}", m.kind, m.pos);
            } else {
                assert_ne!(standing, Standing::Own(m.id));
            }
        }
        let (width, height) = w.g.size();
        let mut tiles = 0;
        for t in 0..(width * height) as usize {
            let home = w.s.economy.partition_of(t);
            let p = w.place(t);
            assert_eq!(w.partition(home).expect("a partition for every tile").player, w.g.owner(p), "{p:?}");
            tiles += usize::from(home == NOBODY);
            if w.g.is_marked(p) {
                assert!(w.s.movables.iter().any(|m| m.marked == Some(p)), "nobody goes to {p:?}");
            }
        }
        assert_eq!(w.partition(NOBODY).unwrap().tiles as usize, tiles);
        for (_, o) in w.s.economy.offers.iter() {
            assert!(o.promised <= o.amount, "{o:?}");
            assert!(w.stack_size(o.at, o.good) as u16 >= 1, "{o:?} without goods");
        }
        // whoever was told to come is on the way, and nobody else
        let mut promised: Vec<(Key, i32)> = w.s.economy.offers.iter().map(|(k, o)| (k, o.promised as i32)).collect();
        let mut coming: Vec<(Key, i32)> = w.s.economy.requests.iter().map(|(k, r)| (k, r.coming as i32)).collect();
        for m in w.s.movables.iter() {
            let Job::Bearer(b) = &m.job else { continue };
            for (key, list) in [(b.errand.offer(), &mut promised), (b.errand.request(), &mut coming)] {
                if let Some(entry) = list.iter_mut().find(|e| Some(e.0) == key) {
                    entry.1 -= 1;
                }
            }
        }
        check_transport(w);
        for (key, left) in promised {
            assert_eq!(left, 0, "{:?}", w.s.economy.offers.get(key));
        }
        for (key, left) in coming {
            assert_eq!(left, 0, "{:?}", w.s.economy.requests.get(key));
        }
    });
}

/// Trade, docks and ships: whatever is counted twice must be the same.
fn check_transport(w: &World<'_>) {
    for b in w.s.buildings.iter() {
        if let Some(dock) = b.dock() {
            for p in dock.pier() {
                assert_eq!(w.g.passage(p), Passage::Land, "{:?} {p:?}", b.kind);
            }
        }
        let Some(trade) = b.trade() else { continue };
        for &good in Good::droppable() {
            let requests = b.requests().filter_map(|k| w.s.economy.requests.get(k)).filter(|r| r.good == good);
            let coming: u32 = requests.map(|r| r.coming as u32).sum();
            assert_eq!(if b.is_finished() { trade.coming(good) } else { coming }, coming, "{good:?} for {:?}", b.kind);
        }
        for &id in &trade.traders {
            let trip = w.s.movables.get(id).and_then(|m| m.transport()?.trip.as_ref());
            assert!(trip.is_some_and(|t| t.building == b.id && !t.loaded), "{id:?} is not on the way");
        }
    }
    for m in w.s.movables.iter() {
        if let Some(ship) = m.aboard {
            let ship = w.s.movables.get(ship).and_then(|m| m.transport()).expect("the ship is there");
            assert!(!m.visible && ship.passengers.contains(&m.id));
        }
        if m.kind.is_ship() {
            assert_eq!(w.g.passage(m.pos), Passage::Sea, "{:?} at {:?}", m.kind, m.pos);
        }
        let Some(t) = m.transport() else { continue };
        for &p in &t.passengers {
            assert_eq!(w.s.movables.get(p).expect("the passenger is there").aboard, Some(m.id));
        }
        if let Some(trip) = t.trip.as_ref().filter(|t| !t.loaded)
            && let Some(b) = w.s.buildings.get(trip.building)
        {
            assert!(b.trade().unwrap().traders.contains(&m.id), "nobody waits for {:?}", m.id);
        }
        assert!(t.cargo.is_empty() || t.trip.as_ref().is_some_and(|t| t.loaded));
    }
}

#[test]
fn a_carrier_brings_a_good() {
    let mut s = village();
    let house = s
        .with(|w| {
            goods(w, at(60, 60), Good::Plank, 2);
            people(w, 0, MovableKind::Bearer, 1, at(55, 60));
            w.add_building(0, BuildingKind::Lumberjack, at(45, 65), false).unwrap()
        })
        .unwrap();
    let wants_planks = |s: &State| {
        let stacks = s.buildings.get(house).unwrap().requests();
        stacks.map(|k| s.economy.requests[k]).find(|r| r.good == Good::Plank).unwrap()
    };
    let stack = wants_planks(&s);
    assert_eq!(stack.coming, 0);
    run(&mut s, 1);
    assert_eq!(wants_planks(&s).coming, 1);
    assert!(run_until(&mut s, 60, |s| s.movables.iter().any(|m| m.carries == Some(Good::Plank))));
    check(&mut s);
    // the site takes one after the other
    assert!(run_until(&mut s, 120, |s| wants_planks(s).missing == stack.missing.map(|m| m - 2)));
    let left = s.with(|w| (w.stack_size(stack.at, Good::Plank), w.stack_size(at(60, 60), Good::Plank)));
    assert_eq!(left, Some((2, 0)));
    assert!(s.economy.offers.is_empty());
    check(&mut s);
}

/// A good that lay where something is in the way does not open the place when it is fetched.
#[test]
fn nothing_can_be_built_where_something_is_in_the_way() {
    let mut s = village();
    let (site, kind) = (at(60, 60), BuildingKind::Lumberjack);
    s.with(|w| {
        assert!(w.read().can_build(0, kind, site));
        goods(w, site, Good::Trunk, 1);
        w.g.set_blocked(site, true, true);
        assert!(w.take_good(site, Good::Trunk));
        assert!(w.g.is_protected(site) && !w.read().can_build(0, kind, site));
        // as in matches saved before that was so
        w.g.set_protected(site, false);
        assert!(!w.read().can_build(0, kind, site), "a site is shown where none can be");
        w.g.set_blocked(site, false, false);
        assert!(w.read().can_build(0, kind, site));
    });
}

/// Houses stand right at a river or a beach, but not on it.
#[test]
fn a_house_beside_a_river() {
    for beside in [Landscape::River1, Landscape::River4, Landscape::Sand] {
        let mut s = meadow(|p| Tile { landscape: if p.x == 75 { beside } else { Landscape::Grass }, ..Tile::default() });
        s.with(|w| settle(w, 0, at(50, 50)));
        let kind = BuildingKind::Stonecutter;
        let area = crate::data::building(People::Roman, kind).unwrap().area.clone();
        for y in 45..55 {
            let last = (60..75).rev().map(|x| at(x, y)).find(|&p| s.read().unwrap().can_build(0, kind, p)).expect("room at the river");
            let right = area.iter().map(|&o| last.plus(o).x).max();
            assert_eq!(right, Some(74), "{beside:?} at {last:?}");
        }
    }
}

/// A village with everything a house needs.
fn building_site(kind: BuildingKind) -> (State, BuildingId) {
    let mut s = meadow(|p| Tile { height: 10 + (p.x as i32 / 7 % 3) as u8, ..Default::default() });
    let house = s
        .with(|w| {
            settle(w, 0, at(50, 50));
            for i in 0..4 {
                goods(w, at(60 + 2 * i, 60), Good::Plank, 8);
                goods(w, at(60 + 2 * i, 62), Good::Stone, 8);
            }
            goods(w, at(60, 64), Good::Blade, 4);
            goods(w, at(62, 64), Good::Hammer, 4);
            goods(w, at(64, 64), Good::Axe, 2);
            goods(w, at(66, 64), Good::Saw, 2);
            goods(w, at(68, 64), Good::Pick, 2);
            people(w, 0, MovableKind::Bearer, 20, at(55, 70));
            let p = w.nearest_site(0, kind, at(45, 65)).expect("room for the house");
            w.apply(0, &Command::Build { kind, at: p }).unwrap();
            w.building_at(p).unwrap()
        })
        .unwrap();
    (s, house)
}

#[test]
fn a_house_is_built_and_settlers_come_out() {
    let (mut s, house) = building_site(BuildingKind::SmallResidence);
    let mut phases = vec![];
    let done = |s: &State| s.buildings.get(house).is_some_and(|b| b.is_finished());
    while !done(&s) {
        let b = s.buildings.get(house).unwrap();
        if phases.last() != Some(&b.phase) {
            phases.push(b.phase);
        }
        assert!(s.now < 600_000, "not finished after ten minutes: {b:?}");
        s.step();
    }
    assert_eq!(phases[..2], [Phase::Placed, Phase::Levelling]);
    assert!(phases.contains(&Phase::Bricklaying));
    check(&mut s);
    let b = s.buildings.get(house).unwrap().clone();
    s.with(|w| {
        for p in b.data().area_at(b.pos) {
            assert_eq!(w.g.height(p), b.height);
        }
        // (nobody digs where the ground was even)
        let dug = b.data().area_at(b.pos).filter(|&p| w.g.landscape(p) == Landscape::Flattened).count();
        assert!((1..b.data().area.len()).contains(&dug), "{dug}");
        assert!(b.data().blocked_at(b.pos).all(|p| w.g.is_blocked(p)));
    });
    let before = s.movables.len();
    run(&mut s, 60);
    assert_eq!(s.movables.len(), before + 10);
    assert_eq!(s.players[0].beds(), (30, 30 - professions(&s)));
    check(&mut s);

    // torn down, half of the goods are back and ten settlers have no bed
    s.apply(1, &Command::DestroyBuilding { building: house }).unwrap_err();
    s.apply(0, &Command::DestroyBuilding { building: house }).unwrap();
    run(&mut s, 10);
    assert_eq!(s.players[0].beds().0, 20);
    let sad = s.movables.iter().filter(|m| m.action as u8 >= Action::Homeless1 as u8).count();
    assert!(sad > 0);
    check(&mut s);
}

/// People who gave their beds back when they took up a profession.
fn professions(s: &State) -> u32 {
    s.movables.iter().filter(|m| m.kind != MovableKind::Bearer && !m.kind.is_soldier()).count() as u32
}

/// People who were to dig for a house that is gone can dig elsewhere.
#[test]
fn lost_sites_do_not_use_up_the_diggers() {
    let (mut s, mut site) = building_site(BuildingKind::Sawmill);
    let (kind, at) = (BuildingKind::Sawmill, s.buildings.get(site).unwrap().pos);
    let learns = |s: &State| s.movables.iter().any(|m| crate::movable::bearer::learns(m).is_some());
    for i in 0..8 {
        assert!(run_until(&mut s, 60, learns), "{i}: nobody learns any more");
        s.apply(0, &Command::DestroyBuilding { building: site }).unwrap();
        run(&mut s, 5);
        s.apply(0, &Command::Build { kind, at }).unwrap();
        site = s.with(|w| w.building_at(at)).flatten().unwrap();
    }
    assert!(run_until(&mut s, 600, |s| s.buildings.get(site).unwrap().is_finished()));
    check(&mut s);
}

#[test]
fn a_sawmill_works() {
    let (mut s, mill) = building_site(BuildingKind::Sawmill);
    assert!(run_until(&mut s, 900, |s| s.buildings.get(mill).unwrap().is_finished()));
    assert!(run_until(&mut s, 120, |s| s.buildings.get(mill).unwrap().worker.is_some()));
    s.with(|w| goods(w, at(70, 70), Good::Trunk, 6));
    assert!(run_until(&mut s, 300, |s| s.players[0].statistics.produced[Good::Plank.index()] >= 3));
    check(&mut s);
    // stopped, it makes nothing more after the one in work
    s.apply(0, &Command::SetPriority { building: mill, priority: Priority::Stopped }).unwrap();
    run(&mut s, 30);
    let made = s.players[0].statistics.produced[Good::Plank.index()];
    run(&mut s, 60);
    assert_eq!(s.players[0].statistics.produced[Good::Plank.index()], made);
}

#[test]
fn a_lumberjack_cuts_and_a_forester_plants() {
    let mut s = village();
    let ids = s
        .with(|w| {
            let cutter = w.add_building(0, BuildingKind::Lumberjack, at(45, 65), true).unwrap();
            let forester = w.add_building(0, BuildingKind::Forester, at(60, 70), true).unwrap();
            goods(w, at(60, 60), Good::Axe, 1);
            people(w, 0, MovableKind::Bearer, 5, at(55, 60));
            // carriers stay carriers unless there are enough of them
            w.apply(0, &Command::SetProfessionLimit { at: at(50, 60), kind: MovableKind::Bearer, relative: false, target: 1 })
                .unwrap();
            [cutter, forester]
        })
        .unwrap();
    assert!(run_until(&mut s, 60, |s| ids.iter().all(|&b| s.buildings.get(b).unwrap().worker.is_some())));
    // nothing to cut yet
    assert!(run_until(&mut s, 120, |s| s.notices.iter().any(|n| matches!(n, Notice::NoWork { .. }))));
    assert!(s.buildings.get(ids[0]).unwrap().cannot_work);
    let made = Good::Trunk.index();
    assert!(run_until(&mut s, 1200, |s| s.players[0].statistics.produced[made] >= 2), "no trees were cut");
    check(&mut s);
    assert!(!s.buildings.get(ids[0]).unwrap().cannot_work);
}

#[test]
fn a_worker_sent_elsewhere_finds_out_again_that_there_is_no_work() {
    let mut s = village();
    let cutter = s
        .with(|w| {
            people(w, 0, MovableKind::Lumberjack, 1, at(55, 60));
            w.add_building(0, BuildingKind::Lumberjack, at(45, 65), true).unwrap()
        })
        .unwrap();
    let reports = |s: &State| {
        s.notices.iter().filter(|n| matches!(n, Notice::NoWork { building, .. } if *building == cutter)).count()
    };
    let is_out_of_work = |s: &State| s.buildings.get(cutter).unwrap().cannot_work;
    assert!(run_until(&mut s, 60, is_out_of_work), "there are no trees at all");
    assert_eq!(reports(&s), 0, "it goes on searching before it tells");
    run(&mut s, 30);
    assert_eq!(reports(&s), 0);
    assert!(run_until(&mut s, 30, |s| reports(s) == 1));

    for center in [at(50, 70), at(40, 60)] {
        s.apply(0, &Command::SetWorkCenter { building: cutter, center }).unwrap();
        assert!(!is_out_of_work(&s), "it has not looked there yet");
        assert!(run_until(&mut s, 20, is_out_of_work), "there are no trees there either");
        let before = reports(&s);
        assert!(run_until(&mut s, 60, |s| reports(s) > before));
    }
    // as long as that is so
    let before = reports(&s);
    assert!(run_until(&mut s, 60, |s| reports(s) > before) && is_out_of_work(&s));
    check(&mut s);
}

#[test]
fn land_changes_hands() {
    let mut s = village();
    let (home, count) = s.with(|w| (w.partition_at(at(50, 50)), w.partition(w.partition_at(at(50, 50))).unwrap().tiles)).unwrap();
    assert_eq!(count, 3500);
    s.with(|w| {
        people(w, 0, MovableKind::Bearer, 1, at(80, 60));
        people(w, 1, MovableKind::Bearer, 3, at(100, 60));
        // player 1 takes only what the tower of player 0 does not hold
        let other = settle(w, 1, at(110, 60));
        assert_eq!((w.owner(at(80, 60)), w.owner(at(100, 60))), (Some(0), Some(1)));
        let tiles = |w: &World<'_>, p| w.partition(w.partition_at(p)).unwrap().tiles;
        assert_eq!(tiles(w, at(50, 50)), count);
        // without its tower the land stays, but can be claimed
        assert!(!w.claim(at(80, 60), 1));
        w.destroy_building(other, None);
        assert_eq!(w.owner(at(100, 60)), Some(1));
        assert!(w.claim(at(100, 60), 0));
        assert_eq!(w.owner(at(100, 60)), Some(0));
        assert_ne!(w.partition_at(at(100, 60)), home, "a claim far away is a partition of its own");
    });
    check(&mut s);
    // whoever stands on foreign land dies or goes home
    let before = s.movables.len();
    s.with(|w| {
        let first = w.s.buildings.ids::<BuildingId>()[0];
        w.destroy_building(first, None);
        settle(w, 1, at(72, 62));
        assert_eq!(w.owner(at(80, 60)), Some(1));
    });
    run(&mut s, 60);
    assert!(s.movables.len() <= before);
    s.with(|w| {
        let homeless = w.s.movables.iter().any(|m| m.kind == MovableKind::Bearer && w.owner(m.pos) != Some(m.player));
        assert!(!homeless);
    });
    check(&mut s);
}

#[test]
fn partitions_split_and_join() {
    let mut s = meadow(|_| Tile::default());
    s.with(|w| {
        // two pieces of land joined by a bridge of one tile
        let rows = |x0: i32, x1: i32| (20..30).flat_map(move |y| (x0..x1).map(move |x| at(x, y)));
        w.take_tiles(0, &rows(20, 30).collect::<Vec<_>>());
        w.take_tiles(0, &rows(31, 40).collect::<Vec<_>>());
        let (left, right) = (w.partition_at(at(22, 22)), w.partition_at(at(35, 25)));
        assert_ne!(left, right);
        goods(w, at(22, 22), Good::Plank, 3);
        goods(w, at(35, 25), Good::Plank, 2);
        w.partition_mut(at(22, 22)).unwrap().settings.set_share(Good::Coal, BuildingKind::IronMelt, 7);
        w.take_tiles(0, &[at(30, 25)]);
        let home = w.partition_at(at(22, 22));
        assert_eq!((home, w.partition_at(at(35, 25))), (left, left));
        assert_eq!(w.goods_offered(home, Good::Plank), 5);
        assert_eq!(w.partition(home).unwrap().tiles, 191);
        // the bridge goes to somebody else
        w.take_tiles(1, &[at(30, 25)]);
        let (left, right) = (w.partition_at(at(22, 22)), w.partition_at(at(35, 25)));
        assert_ne!(left, right);
        assert_eq!((w.goods_offered(left, Good::Plank), w.goods_offered(right, Good::Plank)), (3, 2));
        let share = |id| w.partition(id).unwrap().settings.distribution(Good::Coal).unwrap().get(BuildingKind::IronMelt);
        assert_eq!((share(left), share(right)), (7, 7));
    });
    check(&mut s);
}

#[test]
fn whoever_pushes_gets_through() {
    // a corridor one tile wide
    let mut s = meadow(|p| {
        let landscape = if p.y == 20 && (10..60).contains(&p.x) { Landscape::Grass } else { Landscape::Snow };
        Tile { landscape, ..Default::default() }
    });
    // the one in the middle just stands there, and is the oldest
    let ids = s
        .with(|w| {
            let waits = w.add_movable(MovableKind::Swordsman1, 0, at(30, 20));
            let a = w.add_movable(MovableKind::Swordsman1, 0, at(12, 20));
            let b = w.add_movable(MovableKind::Swordsman1, 0, at(50, 20));
            [a, waits, b]
        })
        .unwrap();
    for (id, x) in [(ids[0], 48), (ids[2], 14)] {
        s.apply(0, &Command::Move { movables: vec![id], to: at(x, 20) }).unwrap();
    }
    let place = |s: &State, i: usize| s.movables.get(ids[i]).unwrap().pos;
    let done = run_until(&mut s, 90, |s| place(s, 0).x >= 46 && place(s, 2).x <= 16);
    assert!(done, "{:?} {:?} {:?}", place(&s, 0), place(&s, 1), place(&s, 2));
    check(&mut s);
}

#[test]
fn a_stock_keeps_what_it_may() {
    let mut s = village();
    let id = s
        .with(|w| {
            goods(w, at(60, 60), Good::Gold, 3);
            goods(w, at(62, 60), Good::Stone, 3);
            people(w, 0, MovableKind::Bearer, 8, at(55, 60));
            w.add_building(0, BuildingKind::Stock, at(45, 68), true).unwrap()
        })
        .unwrap();
    let inside = |s: &mut State, good| {
        s.with(|w| {
            let b = w.s.buildings.get(id).unwrap();
            let places = b.data().wants.iter().map(|x| b.pos.plus(x.at));
            places.map(|p| w.stack_size(p, good)).collect::<Vec<_>>()
        })
        .unwrap()
    };
    run(&mut s, 60);
    let gold = inside(&mut s, Good::Gold);
    assert_eq!((gold.iter().sum::<u8>(), gold.iter().max()), (3, Some(&3)), "one stack is filled first: {gold:?}");
    assert_eq!(inside(&mut s, Good::Stone).iter().sum::<u8>(), 0);
    check(&mut s);
    s.apply(0, &Command::SetStock { at: at(45, 68), building: Some(id), good: Good::Stone, accept: true }).unwrap();
    s.apply(0, &Command::SetStock { at: at(45, 68), building: None, good: Good::Gold, accept: false }).unwrap();
    run(&mut s, 60);
    assert_eq!(inside(&mut s, Good::Stone).iter().sum::<u8>(), 3);
    s.with(|w| assert!(stock::accepts(w.read(), id, Good::Stone) && !stock::accepts(w.read(), id, Good::Gold)));
    // goods go on to those who need them
    s.with(|w| w.add_building(0, BuildingKind::Lumberjack, at(60, 72), false).unwrap());
    run(&mut s, 60);
    assert!(inside(&mut s, Good::Stone).iter().sum::<u8>() < 3);
    check(&mut s);
}

#[test]
fn saving_in_the_middle_changes_nothing() {
    let (mut s, _) = building_site(BuildingKind::Sawmill);
    s.with(|w| goods(w, at(70, 70), Good::Trunk, 6));
    for part in 0..12 {
        run(&mut s, 20);
        let mut loaded = State::load(&s.save()).unwrap();
        assert_eq!((loaded.hash(), loaded.quick_hash()), (s.hash(), s.quick_hash()), "part {part}");
        run(&mut s, 5);
        run(&mut loaded, 5);
        assert_eq!(loaded.hash(), s.hash(), "part {part}");
        s = loaded;
    }
}

#[test]
fn damaged_games_are_refused() {
    let s = village();
    let file = s.save();
    assert!(matches!(State::load(b"something"), Err(LoadError::Unknown)));
    let mut newer = file.clone();
    newer[4] = 99;
    assert!(matches!(State::load(&newer), Err(LoadError::Version(99))));
    for at in [20, file.len() / 2, file.len() - 1] {
        let mut broken = file.clone();
        broken[at] ^= 1;
        assert!(matches!(State::load(&broken), Err(LoadError::Damaged(_))));
        assert!(matches!(State::load(&file[..at]), Err(LoadError::Damaged(_))));
    }
}

#[test]
fn commands_are_checked() {
    let mut s = village();
    let tower = s.buildings.ids::<BuildingId>()[0];
    let build = |x, y| Command::Build { kind: BuildingKind::Lumberjack, at: at(x, y) };
    assert_eq!(s.apply(0, &build(150, 150)), Err(CommandError::CannotBuild));
    assert_eq!(s.apply(0, &build(-5, 30000)), Err(CommandError::CannotBuild));
    assert_eq!(s.apply(1, &build(60, 60)), Err(CommandError::CannotBuild));
    assert_eq!(s.apply(9, &build(60, 60)), Err(CommandError::NoPlayer));
    assert_eq!(s.apply(0, &build(60, 60)), Ok(()));
    assert_eq!(s.apply(0, &build(60, 60)), Err(CommandError::CannotBuild));
    assert_eq!(s.apply(1, &Command::DestroyBuilding { building: tower }), Err(CommandError::NoBuilding));
    let ghosts = vec![MovableId(5), MovableId(u32::MAX)];
    assert_eq!(s.apply(0, &Command::Move { movables: ghosts, to: at(5, 5) }), Err(CommandError::NoMovable));
    assert_eq!(
        s.apply(0, &Command::SetGoodPriorities { at: at(50, 60), order: vec![Good::Coal] }),
        Err(CommandError::BadValue)
    );
    let order = Command::OrderGoods { at: at(150, 150), good: Good::Axe, amount: 3 };
    assert_eq!(s.apply(0, &order), Err(CommandError::NotYourLand));
    // whoever may be ordered about goes there, everybody to another place
    let ids = s.with(|w| people(w, 0, MovableKind::Pikeman1, 12, at(60, 45))).unwrap();
    s.apply(0, &Command::Move { movables: ids.clone(), to: at(100, 45) }).unwrap();
    run(&mut s, 60);
    for &id in &ids {
        let p = s.movables.get(id).unwrap().pos;
        assert!(p.distance(at(100, 45)) <= 12, "{p:?}");
    }
    check(&mut s);
    // carriers become pioneers and back
    s.with(|w| people(w, 0, MovableKind::Bearer, 3, at(60, 45)));
    let convert = |from, to| Command::Convert { from, to, count: 2, at: at(60, 45) };
    s.apply(0, &convert(MovableKind::Bearer, MovableKind::Pioneer)).unwrap();
    assert_eq!(s.with(|w| w.count_movables(0, MovableKind::Pioneer)), Some(2));
    s.apply(0, &convert(MovableKind::Pioneer, MovableKind::Bearer)).unwrap();
    assert!(s.apply(0, &convert(MovableKind::Bearer, MovableKind::Swordsman1)).is_err());
    assert_eq!(s.players[0].beds(), (3, 1));
    run(&mut s, 1);
    assert_eq!(s.players[0].beds(), (3, 3));
}

#[test]
fn fog_lifts_around_the_own_people() {
    let mut s = village();
    run(&mut s, 2);
    let look = |s: &mut State, player, x, y| s.with(|w| w.view(player, at(x, y))).unwrap();
    assert_eq!(look(&mut s, 0, 52, 52), View::Visible);
    assert_eq!(look(&mut s, 0, 150, 150), View::Unknown);
    assert_eq!(look(&mut s, 1, 52, 52), View::Unknown);
    let id = s.with(|w| people(w, 0, MovableKind::Swordsman1, 1, at(150, 20))[0]).unwrap();
    run(&mut s, 2);
    assert_eq!(look(&mut s, 0, 150, 22), View::Visible);
    let mut loaded = State::load(&s.save()).unwrap();
    assert_eq!(look(&mut loaded, 0, 150, 22), View::Visible);
    s.apply(0, &Command::DestroyMovables { movables: vec![id] }).unwrap();
    run(&mut s, 2);
    assert_eq!(look(&mut s, 0, 150, 22), View::Explored);
}

#[test]
fn paths_appear_where_many_walk() {
    let mut s = village();
    s.with(|w| {
        let p = at(60, 60);
        for _ in 0..10 {
            w.g.tread(p);
        }
        assert_eq!(w.g.landscape(p), Landscape::Flattened);
    });
    run(&mut s, 1800);
    assert_eq!(s.with(|w| w.g.landscape(at(60, 60))), Some(Landscape::Grass));
}

#[test]
fn mines_eat_and_dig() {
    let mut s = meadow(|p| {
        let mountain = p.x >= 50 && p.y >= 50;
        let landscape = if mountain { Landscape::Mountain } else { Landscape::Snow };
        Tile { landscape, resource: Resource::Coal, amount: 2, height: 0 }
    });
    s.with(|w| {
        w.take_tiles(0, &(50..90).flat_map(|y| (50..90).map(move |x| at(x, y))).collect::<Vec<_>>());
        let id = w.add_building(0, BuildingKind::CoalMine, at(70, 70), true).unwrap();
        let before = crate::building::mine::left(w.read(), id);
        assert!(before > 10);
        let mut found = 0;
        for i in 0..10 {
            assert!(crate::building::mine::eat(w, id), "{i}");
            found += u32::from(crate::building::mine::dig(w, id));
        }
        assert!(!crate::building::mine::eat(w, id), "hungry after ten pieces of work");
        assert!(found > 0);
        assert_eq!(crate::building::mine::left(w.read(), id), before - found);
        match &w.s.buildings.get(id).unwrap().part {
            Part::Mine(m) => assert!(m.productivity() > 0),
            part => panic!("{part:?}"),
        }
    });
}

#[test]
fn farmers_plant_and_harvest() {
    let mut s = village();
    let farm = s
        .with(|w| {
            goods(w, at(60, 60), Good::Scythe, 1);
            people(w, 0, MovableKind::Bearer, 12, at(55, 60));
            w.add_building(0, BuildingKind::Farm, at(60, 70), true).unwrap()
        })
        .unwrap();
    assert!(run_until(&mut s, 60, |s| s.buildings.get(farm).unwrap().worker.is_some()));
    assert!(run_until(&mut s, 1200, |s| s.players[0].statistics.produced[Good::Crop.index()] > 0));
    let worker = s.buildings.get(farm).unwrap().worker.unwrap();
    assert!(matches!(&s.movables.get(worker).unwrap().job, Job::Worker(j) if j.building == Some(farm)));
    s.with(|w| assert!(w.g.can_harvest(at(0, 0), Crop::Corn) || w.owner(at(60, 70)) == Some(0)));
    check(&mut s);
    // the farm is gone, and so is the farmer's work
    s.apply(0, &Command::DestroyBuilding { building: farm }).unwrap();
    run(&mut s, 5);
    let m = s.movables.get(worker).unwrap();
    assert!(m.visible && m.workplace().is_none());
    check(&mut s);
}

#[test]
fn the_searches_spread_evenly() {
    let mut s = village();
    let places = s.with(|w| w.random_places(30, 4000)).unwrap();
    let near = places.iter().filter(|p| p.distance(Pos::default()) <= 10).count();
    assert!(places.iter().all(|p| p.distance(Pos::default()) <= 60));
    // u⁴ < 1/3 for three quarters of all
    assert!((2600..3500).contains(&near), "{near}");
    for d in Dir::ALL {
        let there = places.iter().filter(|p| **p != Pos::default() && Dir::towards(Pos::default(), **p) == d).count();
        assert!(there > 200, "{d:?} {there}");
    }
}

/// Who arrives side by side steps apart until nobody stands right beside another, and stays there.
#[test]
fn the_idle_step_apart_and_stay() {
    let mut s = village();
    let all = s.with(|w| people(w, 0, MovableKind::Bearer, 30, at(60, 60))).unwrap();
    let places = |s: &State| all.iter().map(|&id| s.movables.get(id).unwrap().pos).collect::<Vec<_>>();
    let nearest = |places: &[Pos]| {
        let to_others = |p: &Pos| places.iter().filter(|q| *q != p).map(|q| q.distance(*p)).min().unwrap();
        places.iter().map(to_others).collect::<Vec<_>>()
    };
    run(&mut s, 60);
    let first = places(&s);
    assert!(nearest(&first).iter().all(|&d| d >= 2), "{:?}", nearest(&first));
    assert!(first.iter().all(|p| p.distance(at(65, 61)) <= 12), "{first:?}");
    run(&mut s, 60);
    assert_eq!(places(&s), first);
}

#[test]
fn buildings_fall_on_lost_land() {
    let mut s = meadow(|_| Tile::default());
    let (tower, near, far) = s
        .with(|w| {
            let tower = settle(w, 0, at(50, 50));
            settle(w, 1, at(104, 50));
            let near = w.add_building(0, BuildingKind::Lumberjack, at(40, 50), true).unwrap();
            let far = w.add_building(0, BuildingKind::Sawmill, at(74, 50), false).unwrap();
            (tower, near, far)
        })
        .unwrap();
    run(&mut s, 5);
    s.with(|w| w.destroy_building(tower, None));
    assert!(s.buildings.get(near).is_some());
    assert!(s.buildings.get(far).is_none(), "the other tower holds this land now");
    check(&mut s);
    run(&mut s, 30);
    check(&mut s);
}

// --- random commands ---

/// Meadows with a lake, a river, a mountain, trees and stones.
fn varied_land(seed: u64, numbers: &Changes) -> State {
    varied_land_with(seed, numbers, Options { players_lose: false, ..Default::default() })
}

fn varied_land_with(seed: u64, numbers: &Changes, options: Options) -> State {
    let landscape = |p: Pos| {
        let (x, y) = p.xy();
        match () {
            _ if (110..140).contains(&x) && (20..50).contains(&y) => Landscape::Water1,
            _ if (108..142).contains(&x) && (18..52).contains(&y) => Landscape::Sand,
            _ if (70..73).contains(&x) && y < 120 => Landscape::River1,
            _ if x > 90 && y > 100 => Landscape::Mountain,
            _ => Landscape::Grass,
        }
    };
    let tile = |p: Pos| {
        let resource = match landscape(p) {
            Landscape::Water1 => Resource::Fish,
            Landscape::Mountain => Resource::Coal,
            _ => Resource::Nothing,
        };
        Tile { landscape: landscape(p), height: (p.x / 9 % 4 + p.y / 7 % 3) as u8, resource, amount: 20 }
    };
    let mut land = S3Ground::new(SIZE, SIZE, seed, tile);
    let mut rng = crate::rng::Rng::new(seed);
    for i in 0..300 {
        let p = at(rng.below(SIZE as u32) as i32, rng.below(SIZE as u32) as i32);
        if i % 5 == 0 { land.put_stone(p, 6) } else { land.put_tree(p) };
    }
    // all pairs of peoples come up
    let peoples = People::COUNT as u64;
    let people = |n: u64| People::ALL[(n % peoples) as usize];
    let players = vec![Player::new(people(seed), 0), Player::new(people(seed + 1 + seed / peoples), 1)];
    let mut s = State::new(land, players, options, seed);
    s.set_numbers(numbers);
    s.with(|w| {
        for (player, p) in [(0, at(45, 60)), (1, at(100, 80))] {
            let near = |w: &World<'_>| {
                crate::geo::rings(p, 0, 30).find(|&q| {
                    let data = crate::data::building(People::Roman, BuildingKind::Castle).unwrap();
                    data.area_at(q).all(|t| w.g.inside(t) && !w.g.is_protected(t))
                })
            };
            let place = near(w).expect("room for a tower");
            w.s.players[player as usize].start = place;
            settle(w, player, place);
            for good in [Good::Plank, Good::Stone, Good::Hammer, Good::Blade, Good::Axe, Good::Pick, Good::Scythe]
                .into_iter()
                .flat_map(|g| std::iter::repeat_n(g, 16))
            {
                w.drop_good_near(place.plus((0, 14)), good);
            }
            // something for every workshop to begin with
            for good in Good::droppable().iter().flat_map(|&g| std::iter::repeat_n(g, 4)) {
                w.drop_good_near(place.plus((0, 18)), good);
            }
            for kind in [MovableKind::Bearer; 25].into_iter().chain([MovableKind::Swordsman1; 5]) {
                let free = |q: &Pos| w.g.standing(*q) == Standing::Nobody && !w.g.is_blocked(*q);
                let q = crate::geo::rings(place.plus((3, 12)), 0, 20).find(free).unwrap();
                w.add_movable(kind, player, q);
            }
            for _ in 0..3 {
                let free = |q: &Pos| w.g.standing(*q) == Standing::Nobody && !w.g.is_blocked(*q);
                let q = crate::geo::rings(place, 5, 30).find(free).unwrap();
                w.add_movable(MovableKind::Donkey, player, q);
            }
            for kind in [MovableKind::Ferry, MovableKind::CargoShip, MovableKind::CargoShip] {
                let q = at(112 + w.s.rng.below(26) as i32, 22 + w.s.rng.below(26) as i32);
                if w.g.standing(q) == Standing::Nobody {
                    w.add_movable(kind, player, q);
                }
            }
            let market = w.nearest_site(player, BuildingKind::MarketPlace, place.plus((-12, 0)));
            market.map(|p| w.add_building(player, BuildingKind::MarketPlace, p, true));
        }
        // only one of them has land at the lake
        let site = w.nearest_site(1, BuildingKind::Tower, at(118, 66)).or(w.nearest_site(1, BuildingKind::Tower, at(112, 70)));
        // on some lands there is no room
        let Some(site) = site else { return };
        settle(w, 1, site);
        for (kind, p) in [(BuildingKind::Harbor, at(112, 60)), (BuildingKind::Dockyard, at(128, 62))] {
            let site = crate::geo::rings(p, 0, 12).find(|&q| w.can_build(1, kind, q));
            let id = site.and_then(|p| w.add_building(1, kind, p, true));
            // with other numbers there may be too little land
            assert!(id.is_some() || !numbers.is_empty(), "room at the lake");
            let Some(id) = id else { continue };
            w.apply(1, &Command::SetDock { building: id, at: at(p.x as i32, 48) }).map_or_else(|e| assert!(!numbers.is_empty(), "{e:?}"), |_| ());
        }
    });
    s
}

/// A place in the lake.
fn in_the_lake(rng: &mut crate::rng::Rng) -> Pos {
    at(rng.range(110, 139), rng.range(20, 49))
}

/// One of those that the people of the player has.
fn any_house(s: &State, player: u8, rng: &mut crate::rng::Rng) -> BuildingKind {
    let people = s.players[player as usize].people;
    let own: Vec<_> = BuildingKind::ALL.iter().filter(|&&k| crate::data::building(people, k).is_some()).collect();
    *own[rng.below(own.len() as u32) as usize]
}

fn random_command(s: &State, rng: &mut crate::rng::Rng) -> (u8, Command) {
    fn any<T: Copy>(rng: &mut crate::rng::Rng, list: &[T]) -> T {
        list[rng.below(list.len() as u32) as usize]
    }
    let player = rng.below(2) as u8;
    let around = s.players[player as usize].start;
    let place = |rng: &mut crate::rng::Rng, r: i32| around.plus((rng.range(-r, r), rng.range(-r, r)));
    let at = place(rng, 45);
    // now and then a building that is not there
    let mut buildings = s.buildings.ids::<BuildingId>();
    buildings.push(BuildingId(1000));
    let building = any(rng, &buildings);
    let good = any(rng, Good::ALL);
    let units: Vec<MovableId> = s.movables.ids::<MovableId>().into_iter().filter(|_| rng.chance(1, 10)).collect();
    let traders = s.buildings.iter().filter(|b| b.player == player && (b.trade().is_some() || b.ship_site(&s.numbers).is_some()));
    let trader = traders.map(|b| b.id).nth(rng.below(4) as usize).unwrap_or(building);
    let command = match rng.below(66) {
        62..64 => {
            let halls: Vec<_> = s.buildings.iter().filter(|b| b.machine_hall().is_some()).map(|b| b.id).collect();
            let building = any(rng, &[&halls[..], &[building]].concat());
            Command::SetHall { building, machine: rng.chance(2, 3), ammunition: rng.chance(2, 3) }
        }
        64 => Command::LoadMachines { movables: units },
        65 => {
            // at what the other one has
            let targets: Vec<Pos> = s.buildings.iter().filter(|b| b.player != player).map(|b| b.pos).collect();
            let machines = s.movables.iter().filter(|m| m.kind.is_machine() && m.player == player).map(|m| m.id);
            Command::Move { movables: machines.collect(), to: any(rng, &[&targets[..], &[at]].concat()) }
        }
        48..52 => {
            let amounts = [Amount::Set(5), Amount::Set(0), Amount::Add(8), Amount::Add(-1), Amount::Unlimited];
            let good = any(rng, &[good, Good::Plank, Good::Stone, Good::Trunk]);
            Command::OrderTrade { building: trader, good, amount: any(rng, &amounts) }
        }
        52..54 => {
            let to = rng.chance(9, 10).then(|| place(rng, 70));
            Command::SetWaypoint { building: trader, number: rng.below(5) as u8, at: to }
        }
        54 => Command::SetDock { building: trader, at: in_the_lake(rng) },
        55 => {
            let yards = s.buildings.iter().filter(|b| b.kind == BuildingKind::Dockyard);
            let ship = any(rng, &[MovableKind::Ferry, MovableKind::CargoShip]);
            Command::OrderShip { building: yards.map(|b| b.id).last().unwrap_or(building), ship }
        }
        56 => Command::Move { movables: units, to: in_the_lake(rng) },
        57..59 => {
            let ferries: Vec<_> = s.movables.iter().filter(|m| m.kind == MovableKind::Ferry).map(|m| m.id).collect();
            Command::Board { movables: units, ferry: any(rng, &[&ferries[..], &[MovableId(0)]].concat()) }
        }
        59 => Command::Unload { ferries: s.movables.ids() },
        60 => Command::SetRecruiting { automatic: rng.chance(2, 3) },
        61 => Command::OrderSoldiers { arm: any(rng, &[Arm::Swordsman, Arm::Pikeman, Arm::Bowman]), count: rng.below(12) as u8 },
        0..12 => Command::Build { kind: any_house(s, player, rng), at },
        12 => Command::DestroyBuilding { building },
        13..16 => {
            Command::SetPriority { building, priority: any(rng, &[Priority::Stopped, Priority::Low, Priority::High]) }
        }
        16..19 => Command::SetWorkCenter { building, center: at },
        19..23 => Command::Move { movables: units, to: place(rng, 80) },
        23 => Command::Halt { movables: units },
        24 => Command::DestroyMovables { movables: units.into_iter().take(2).collect() },
        25..28 => Command::Convert {
            from: any(rng, &[MovableKind::Bearer, MovableKind::Pioneer]),
            to: any(
                rng,
                &[MovableKind::Pioneer, MovableKind::Geologist, MovableKind::Thief, MovableKind::Bearer],
            ),
            count: 2,
            at,
        },
        28 => Command::SetShare { at, good, building: any(rng, BuildingKind::ALL), share: rng.below(2000) },
        29 => {
            let mut order = Good::droppable().to_vec();
            order.swap(rng.below(34) as usize, rng.below(34) as usize);
            Command::SetGoodPriorities { at, order }
        }
        30..34 => Command::SetStock { at, building: rng.chance(1, 2).then_some(building), good, accept: rng.chance(1, 2) },
        34 => Command::OrderGoods { at, good, amount: rng.below(200) },
        35 => Command::SetProductionShare { at, good, share: rng.below(2000) },
        36..42 => Command::Work { movables: units, at: rng.chance(3, 4).then(|| place(rng, 80)) },
        _ => Command::SetProfessionLimit {
            at,
            kind: any(rng, MovableKind::ALL),
            relative: rng.chance(1, 2),
            target: rng.range(-5, 60),
        },
    };
    (player, command)
}

/// After all the orders: with the usual settings, people and goods, every site
/// that can be reached is finished.
fn recover(s: &mut State, seed: u64) {
    // they would make soldiers of all the carriers
    s.with(|w| {
        let barracks = w.s.buildings.iter().filter(|b| b.kind == BuildingKind::Barrack).map(|b| b.id);
        barracks.collect::<Vec<_>>().into_iter().for_each(|id| w.destroy_building(id, None));
    });
    let sites: Vec<BuildingId> = s.buildings.iter().filter(|b| !b.is_finished()).map(|b| b.id).collect();
    s.with(|w| {
        for id in w.s.buildings.ids::<BuildingId>() {
            w.set_building_priority(id, Priority::Low);
            // markets would send away what is needed for the sites
            if let Some(trade) = w.s.buildings.get_mut(id).and_then(|b| b.part.trade_mut()) {
                trade.orders.clear();
            }
        }
        for home in w.s.economy.partitions.ids::<PartitionId>() {
            let settings = &mut w.s.economy.partitions.get_mut(home).unwrap().settings;
            for (kind, target) in [(MovableKind::Bearer, 10), (MovableKind::Digger, 25), (MovableKind::Bricklayer, 25)] {
                settings.professions.set_relative(kind, true);
                settings.professions.set(kind, target, false);
            }
            settings.stock.fill(false);
        }
        // everywhere: the land may be divided
        for p in sites.iter().map(|&id| w.s.buildings.get(id).unwrap()).map(|b| b.door()).collect::<Vec<_>>() {
            let home = w.partition_at(p);
            let owner = w.g.owner(p).expect("buildings stand on somebody's land");
            let is_free = |q: &Pos| {
                w.g.inside(*q)
                    && w.partition_at(*q) == home
                    && !w.g.is_blocked(*q)
                    && w.g.passage(*q) == Passage::Land
            };
            let free: Vec<Pos> = crate::geo::rings(p, 0, 25).filter(is_free).collect();
            for good in [Good::Plank, Good::Plank, Good::Stone, Good::Stone, Good::Stone, Good::Hammer, Good::Blade] {
                let place = free.iter().find(|&&q| w.stacks_at(q).next().is_none() && !w.g.is_protected(q));
                (0..8).for_each(|_| assert!(place.is_some_and(|&q| w.drop_good(q, good))));
            }
            let room = free.into_iter().filter(|&q| w.g.standing(q) == Standing::Nobody);
            for q in room.take(8).collect::<Vec<_>>() {
                w.add_movable(MovableKind::Bearer, owner, q);
            }
        }
        for player in &mut w.s.players {
            for _ in 0..200 {
                player.beds.add_with_owner();
                player.beds.leave();
            }
        }
    });
    let left = |s: &State| s.buildings.iter().filter(|b| !b.is_finished()).count();
    if !run_until(s, 1200, |s| left(s) == 0) {
        for b in s.buildings.iter().filter(|b| !b.is_finished()) {
            println!("{:?} at {:?} of {}: {:?}", b.kind, b.pos, b.player, b.phase);
            let r = s.read().unwrap();
            let home = r.partition(r.partition_at(b.door())).unwrap();
            let idle = [&home.bearers, &home.diggers, &home.bricklayers].map(|l| l.len());
            println!("  {idle:?} without work, {:?}, {} openings", home.settings.professions, home.openings().len());
            for r in b.requests().filter_map(|k| s.economy.requests.get(k)) {
                println!("  {r:?}");
            }
        }
        panic!("{seed}: {} of {} sites are left", left(s), sites.len());
    }
    check(s);
}

/// Ten minutes with random commands; then everything has to go on as usual.
fn chaos(seed: u64) {
    chaos_with(seed, Options { players_lose: false, ..Default::default() });
}

fn chaos_with(seed: u64, options: Options) {
    let mut s = varied_land_with(seed, &Changes::default(), options);
    if let Some(war) = turmoil(&mut s, seed, 600) {
        war.end(&mut s);
    }
    recover(&mut s, seed);
}

/// About two random commands a second. From seed 10000 on there is war.
fn turmoil(s: &mut State, seed: u64, seconds: u32) -> Option<war::Report> {
    let mut war = (seed >= 10000).then(|| war::arm(s));
    let mut rng = crate::rng::Rng::new(seed + 100);
    let (mut done, mut journeys, mut aboard) = (0, 0, 0);
    // some workshops are there from the beginning
    for i in 0..60 {
        let player = i % 2;
        let around = s.players[player as usize].start;
        let p = around.plus((rng.range(-30, 30), rng.range(-30, 30)));
        let kind = any_house(s, player, &mut rng);
        s.with(|w| {
            if !kind.is_military() && w.can_build(player, kind, p) {
                w.add_building(player, kind, p, true);
            }
        });
    }
    for second in 0..seconds {
        for _ in 0..2 {
            let (player, command) = random_command(s, &mut rng);
            done += usize::from(s.apply(player, &command).is_ok());
        }
        if let Some(war) = &mut war {
            war.turn(s, &mut rng);
        }
        // somebody is hurt
        let units: Vec<_> = s.movables.iter().filter(|m| m.kind.is_attackable()).map(|m| m.id).collect();
        let hurt = units.get(rng.below(1 + units.len() as u32) as usize);
        if let Some(m) = hurt.and_then(|&id| s.movables.get_mut(id)) {
            m.health = m.health / 2 + 1;
        }
        // towers of others come and go
        if second % 100 == 99 {
            s.with(|w| {
                let towers = w.s.buildings.iter().filter(|b| b.kind.is_military() && b.is_finished());
                for id in towers.map(|b| b.id).collect::<Vec<_>>() {
                    tower::take_land(w, id);
                }
                let p = at(rng.below(SIZE as u32) as i32, rng.below(SIZE as u32) as i32);
                w.claim(p, rng.below(2) as u8);
            });
        }
        run(s, 1);
        journeys += s.movables.iter().filter(|m| m.transport().is_some_and(|t| !t.cargo.is_empty())).count();
        aboard = aboard.max(s.movables.iter().filter(|m| m.aboard.is_some()).count());
        if second % 10 == 0 {
            check(s);
            war::check_garrisons(s);
        }
        if second % 150 == 60 {
            let mut loaded = State::load(&s.save()).unwrap();
            run(&mut loaded, 1);
            run(s, 1);
            assert_eq!(loaded.hash(), s.hash(), "second {second}");
        }
    }
    let finished = s.notices.iter().filter(|n| matches!(n, Notice::BuildingFinished { .. })).count();
    let made = |good: &Good| s.players.iter().map(|p| p.statistics.produced[good.index()]).sum::<u32>();
    let goods = Good::ALL.iter().filter(|g| made(g) > 0);
    let made: Vec<_> = goods.map(|g| format!("{} {}", made(g), g.name())).collect();
    let ships = s.notices.iter().filter(|n| matches!(n, Notice::ShipFinished { .. })).count();
    println!(
        "{seed}: {done} commands, {finished} buildings and {ships} ships finished, {journeys} journeys, {aboard} on board, {} movables, {made:?}",
        s.movables.len()
    );
    war
}

#[test]
fn random_commands_1() {
    (0..3).for_each(chaos);
}

#[test]
fn random_commands_2() {
    (3..6).for_each(chaos);
}

#[test]
fn random_commands_3() {
    (6..9).for_each(chaos);
}

/// Many more of them, for changes in the rules.
#[test]
#[ignore = "takes long"]
fn random_commands_many() {
    if let Some(seed) = std::env::var("SEED").ok().and_then(|s| s.parse().ok()) {
        return chaos(seed);
    }
    std::thread::scope(|s| {
        for part in 0..8 {
            s.spawn(move || (0..25).for_each(|i| chaos(1000 + 8 * i + part)));
        }
    });
}
