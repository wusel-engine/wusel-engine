// SPDX-License-Identifier: GPL-3.0-or-later

//! Every trade of every people: the building stands, gets what it needs, and
//! its product comes to where it is wanted.

use super::*;
use crate::building::status::Idle;
use crate::data::building;

/// A place for the building under test, and one for a storage area that wants
/// what it makes.
const WORK: Pos = Pos { x: 68, y: 72 };
const STORE: Pos = Pos { x: 45, y: 68 };

/// Land that has what the building needs around [`WORK`].
fn land_for(kind: BuildingKind, p: Pos) -> Tile {
    let (x, y) = p.xy();
    let near = p.distance(WORK) < 14;
    let grass = Tile::default();
    if let Some((resource, _)) = kind.mined() {
        let landscape = if near { Landscape::Mountain } else { Landscape::Grass };
        return Tile { landscape, resource, amount: 40, ..grass };
    }
    match kind {
        BuildingKind::Waterworks if (78..80).contains(&x) => Tile { landscape: Landscape::River1, ..grass },
        BuildingKind::Fisher if x >= 82 => {
            Tile { landscape: Landscape::Water1, resource: Resource::Fish, amount: 40, ..grass }
        }
        BuildingKind::Fisher if x >= 80 => Tile { landscape: Landscape::Sand, ..grass },
        BuildingKind::RiceFarm if (8..14).contains(&p.distance(WORK)) => {
            Tile { landscape: Landscape::MoorBorderOuter, ..grass }
        }
        BuildingKind::Winegrower => Tile { height: (2 * y).min(200) as u8, ..grass },
        _ => grass,
    }
}

/// A village of one people with the building, a store for its products, all
/// tools and carriers. Returns the building and the store.
pub(super) fn workshop(people_: People, kind: BuildingKind) -> (State, BuildingId, BuildingId) {
    workshop_with(people_, kind, Options { players_lose: false, ..Default::default() }, &Changes::default())
}

pub(super) fn workshop_with(
    people_: People,
    kind: BuildingKind,
    options: Options,
    numbers: &Changes,
) -> (State, BuildingId, BuildingId) {
    let options = Options { stone_mine: kind == BuildingKind::StoneMine, ..options };
    let mut land = S3Ground::new(SIZE, SIZE, 1, |p| land_for(kind, p));
    for i in 0..12 {
        let p = at(58 + 3 * i, 82);
        match kind {
            BuildingKind::Lumberjack | BuildingKind::Beekeeping => assert!(land.put_tree(p)),
            BuildingKind::Stonecutter => assert!(land.put_stone(p, 5)),
            _ => {}
        }
    }
    let players = vec![Player::new(people_, 0), Player::new(People::Asian, 1)];
    let mut s = State::new(land, players, options, 3);
    s.set_numbers(numbers);
    let (work, store) = s
        .with(|w| {
            settle(w, 0, at(50, 50));
            let work = w.nearest_site(0, kind, WORK).unwrap_or(WORK);
            let work = w.add_building(0, kind, work, true).unwrap_or_else(|| panic!("{kind:?}: no room"));
            let store = w.add_building(0, BuildingKind::Stock, STORE, true).expect("room for a store");
            let data = w.s.buildings.get(work).unwrap().data();
            if let Some(tool) = data.worker.unwrap().tool() {
                goods(w, at(56, 58), tool, 1);
            }
            people(w, 0, MovableKind::Bearer, 12, at(52, 60));
            for good in products(people_, kind) {
                w.apply(0, &Command::SetStock { at: STORE, building: Some(store), good, accept: true }).unwrap();
            }
            (work, store)
        })
        .unwrap();
    (s, work, store)
}

pub(super) fn supply(s: &mut State, people: People, kind: BuildingKind) {
    supply_at(s, people, kind, 62);
}

fn supply_at(s: &mut State, people: People, kind: BuildingKind, y: i32) {
    s.with(|w| {
        for (i, stack) in building(people, kind).unwrap().wants.iter().enumerate() {
            // enough for two pieces of charcoal
            for row in 0..2 {
                goods(w, at(50 + 2 * i as i32, y + 2 * row), stack.good.unwrap(), 8);
            }
        }
    });
}

fn products(people: People, kind: BuildingKind) -> Vec<Good> {
    match kind {
        BuildingKind::Toolsmith => Good::TOOLS.to_vec(),
        BuildingKind::Weaponsmith => people.weapons().to_vec(),
        _ => building(people, kind).unwrap().gives.iter().filter_map(|s| s.good).collect(),
    }
}

/// Goods that lie in the store.
fn stored(s: &mut State, store: BuildingId, goods: &[Good]) -> u32 {
    s.with(|w| {
        let b = w.s.buildings.get(store).unwrap();
        let places = b.data().wants.iter().map(|x| b.pos.plus(x.at));
        places.flat_map(|p| goods.iter().map(move |&g| (p, g))).map(|(p, g)| w.stack_size(p, g) as u32).sum()
    })
    .unwrap()
}

/// Saves, loads and goes on with the loaded game; both must have the same
/// future.
pub(super) fn save_and_load(s: &mut State, name: &str) {
    let mut loaded = State::load(&s.save()).unwrap();
    run(s, 3);
    run(&mut loaded, 3);
    assert_eq!(loaded.hash(), s.hash(), "{name}: differs after loading");
    *s = loaded;
}

/// The buildings whose worker gives goods.
fn workshops(people: People) -> impl Iterator<Item = BuildingKind> {
    let all = BuildingKind::ALL.iter().copied();
    all.filter(move |&kind| {
        building(people, kind).is_some_and(|b| {
            let smith = matches!(kind, BuildingKind::Toolsmith | BuildingKind::Weaponsmith);
            b.worker.is_some() && (smith || !b.gives.is_empty())
        })
    })
}

fn try_workshop(people: People, kind: BuildingKind) {
    let name = format!("{} {}", people.name(), kind.name());
    let (mut s, work, store) = workshop(people, kind);
    let has_worker = |s: &State| s.buildings.get(work).unwrap().worker.is_some();
    let why = |s: &mut State| s.with(|w| w.why_idle(work)).unwrap();
    assert!(matches!(why(&mut s), Some(Idle::NoWorker { tool: None, .. })), "{name}");
    assert!(run_until(&mut s, 60, has_worker), "{name}: nobody takes up the work");
    if kind == BuildingKind::Toolsmith {
        s.apply(0, &Command::OrderGoods { at: STORE, good: Good::Scythe, amount: 1 }).unwrap();
        s.apply(0, &Command::OrderGoods { at: STORE, good: Good::Axe, amount: 1 }).unwrap();
    }
    if !building(people, kind).unwrap().wants.is_empty() && !kind.is_mine() {
        run(&mut s, 30);
        assert!(matches!(why(&mut s), Some(Idle::NoGoods(_))), "{name}: {:?}", why(&mut s));
    }
    supply(&mut s, people, kind);
    let made = products(people, kind);
    let limit = 1200;
    let mut second = 0;
    while stored(&mut s, store, &made) < 2 {
        run(&mut s, 1);
        second += 1;
        if second % 7 == 0 && second < 200 {
            save_and_load(&mut s, &name);
        }
        if second % 10 == 0 {
            check(&mut s);
        }
        if second == limit {
            let b = s.buildings.get(work).unwrap().clone();
            let worker = b.worker.and_then(|w| s.movables.get(w)).cloned();
            panic!("{name}: nothing after {limit} s: {:?} {b:?} {worker:?}", why(&mut s));
        }
    }
    let produced: Vec<_> = made.iter().map(|g| (g.name(), s.players[0].statistics.produced[g.index()])).collect();
    println!("{name:<28} 2 delivered after {second:>4} s, {produced:?}");
    let runs = s.buildings.get(work).unwrap().last_runs();
    if kind.is_mine() || kind == BuildingKind::Fisher {
        assert!(runs.contains(&true), "{name}: {runs:?}");
    } else {
        assert!(runs.is_empty(), "{name}: {runs:?}");
    }
    if kind == BuildingKind::Toolsmith {
        assert_eq!(s.players[0].statistics.produced[Good::Axe.index()], 1, "{name}");
        assert_eq!(s.players[0].statistics.produced[Good::Scythe.index()], 1, "{name}");
        run(&mut s, 30);
        assert_eq!(why(&mut s), Some(Idle::NoOrders), "{name}");
    }
    // stopped, everybody finishes what they do and then rests
    s.apply(0, &Command::SetPriority { building: work, priority: Priority::Stopped }).unwrap();
    assert_eq!(why(&mut s), Some(Idle::Stopped), "{name}");
    run(&mut s, 60);
    let before = s.players[0].statistics.produced.clone();
    run(&mut s, 60);
    assert_eq!(s.players[0].statistics.produced, before, "{name} works although it is stopped");
    // nothing goes wrong when the house is torn down in the middle of work
    s.apply(0, &Command::SetPriority { building: work, priority: Priority::Low }).unwrap();
    run(&mut s, 11);
    s.apply(0, &Command::DestroyBuilding { building: work }).unwrap();
    // whoever rests notices it only after the rest
    run(&mut s, 10);
    check(&mut s);
    assert!(s.movables.iter().all(|m| m.workplace() != Some(work)), "{name}");
}

#[test]
fn every_roman_trade_works() {
    workshops(People::Roman).for_each(|kind| try_workshop(People::Roman, kind));
}

#[test]
fn every_egyptian_trade_works() {
    workshops(People::Egyptian).for_each(|kind| try_workshop(People::Egyptian, kind));
}

#[test]
fn every_asian_trade_works() {
    workshops(People::Asian).for_each(|kind| try_workshop(People::Asian, kind));
}

#[test]
fn every_amazon_trade_works() {
    workshops(People::Amazon).for_each(|kind| try_workshop(People::Amazon, kind));
}

#[test]
fn every_viking_trade_works() {
    workshops(People::Viking).for_each(|kind| try_workshop(People::Viking, kind));
}

#[test]
fn every_mayan_trade_works() {
    workshops(People::Mayan).for_each(|kind| try_workshop(People::Mayan, kind));
}

#[test]
fn every_trojan_trade_works() {
    workshops(People::Trojan).for_each(|kind| try_workshop(People::Trojan, kind));
}

#[test]
fn every_trade_of_the_fourth_games_romans_works() {
    workshops(People::RomanFour).for_each(|kind| try_workshop(People::RomanFour, kind));
}

/// The mine for stones needs its option: without it there is no such house, and nobody gets less
/// food because of it.
#[test]
fn stone_mines_need_the_option() {
    for &people in People::ALL {
        let new = |stone_mine| {
            let options = Options { stone_mine, ..Default::default() };
            let land = S3Ground::new(SIZE, SIZE, 1, |p| land_for(BuildingKind::StoneMine, p));
            let mut s = State::new(land, vec![Player::new(people, 0)], options, 3);
            s.with(|w| settle(w, 0, at(50, 50))).unwrap();
            s
        };
        let site = |s: &mut State| s.with(|w| w.nearest_site(0, BuildingKind::StoneMine, WORK)).unwrap();
        let share = |s: &State, mine| {
            let settings = &s.read().unwrap().partition(s.read().unwrap().partition_at(at(50, 50))).unwrap().settings;
            settings.distribution(Good::Bread).unwrap().iter().find(|x| x.0 == mine).map(|x| x.1)
        };
        let (mut without, mut with) = (new(false), new(true));
        assert_eq!((site(&mut without), share(&without, BuildingKind::StoneMine)), (None, None), "{people:?}");
        let at = site(&mut with).unwrap_or_else(|| panic!("{people:?}: no place"));
        assert!(share(&with, BuildingKind::StoneMine) > Some(0), "{people:?}");
        let coal = [&without, &with].map(|s| share(s, BuildingKind::CoalMine));
        assert_eq!(coal[0], coal[1], "{people:?}");
        let order = Command::Build { kind: BuildingKind::StoneMine, at };
        assert!(without.apply(0, &order).is_err() && with.apply(0, &order).is_ok(), "{people:?}");
    }
}

/// With a target stock, a workshop stops when there is enough, says why, and goes on when the
/// player wants more or somebody took some of it away.
fn try_target(people: People, kind: BuildingKind) {
    let name = format!("{} {}", people.name(), kind.name());
    let options = Options { players_lose: false, stock_targets: true, ..Default::default() };
    let (mut s, work, _) = workshop_with(people, kind, options, &Changes::default());
    let set = |s: &mut State, good, amount| s.apply(0, &Command::SetTarget { at: STORE, good, amount }).unwrap();
    let mut made = products(people, kind);
    if kind == BuildingKind::Toolsmith {
        made = vec![Good::Axe, Good::Saw];
        for &good in &made {
            s.apply(0, &Command::SetProductionShare { at: STORE, good, share: 100 }).unwrap();
        }
    }
    made.iter().for_each(|&good| set(&mut s, good, 2));
    supply(&mut s, people, kind);
    let why = |s: &mut State| s.with(|w| w.why_idle(work)).unwrap();
    let enough = |s: &mut State| matches!(why(s), Some(Idle::Enough(good)) if made.contains(&good));
    let offered = |s: &mut State, good| s.with(|w| w.goods_offered(w.partition_at(STORE), good)).unwrap();
    let mut second = 0;
    while !enough(&mut s) {
        run(&mut s, 1);
        second += 1;
        assert!(second < 1500, "{name}: never enough: {:?}", why(&mut s));
    }
    // (carriers may be bringing some of it to the store)
    run(&mut s, 40);
    save_and_load(&mut s, &name);
    let pieces = s.numbers.house(kind).output.max(1) as u32;
    for &good in &made {
        let there = offered(&mut s, good);
        // (what is on its way to the store does not count until it lies there)
        assert!((2..=5 + 2 * pieces).contains(&there), "{name}: {there} {}", good.name());
    }
    let count = |s: &State| made.iter().map(|g| s.players[0].statistics.produced[g.index()]).sum::<u32>();
    let before = count(&s);
    run(&mut s, 120);
    assert_eq!(count(&s), before, "{name} goes on although there is enough");
    assert!(enough(&mut s), "{name}: {:?}", why(&mut s));
    // more is wanted of the last one
    supply_at(&mut s, people, kind, 66);
    let (last, there) = (made[made.len() - 1], offered(&mut s, made[made.len() - 1]));
    set(&mut s, last, there as u8 + 1);
    assert!(run_until(&mut s, 900, |s| count(s) > before), "{name}: does not go on: {:?}", why(&mut s));
}

/// Workshops with one product, and the smiths. (Alchemists make two metals by chance.)
fn try_targets(people: People) {
    let smith = |kind| matches!(kind, BuildingKind::Toolsmith | BuildingKind::Weaponsmith);
    workshops(people).filter(|&k| smith(k) || products(people, k).len() == 1).for_each(|kind| try_target(people, kind));
}

#[test]
fn roman_workshops_pause_at_a_target() {
    try_targets(People::Roman);
}

#[test]
fn asian_workshops_pause_at_a_target() {
    try_targets(People::Asian);
}

#[test]
fn viking_workshops_pause_at_a_target() {
    try_targets(People::Viking);
}

#[test]
fn targets_need_the_option() {
    let (mut s, ..) = workshop(People::Roman, BuildingKind::Sawmill);
    let target = Command::SetTarget { at: STORE, good: Good::Plank, amount: 5 };
    assert!(s.apply(0, &target).is_err());
    s.options.stock_targets = true;
    s.apply(0, &target).unwrap();
    assert!(s.apply(1, &target).is_err(), "the land of somebody else");
    assert_eq!(s.with(|w| w.read().target(STORE, Good::Plank)), Some(5));
    // without a number it is the same game with and without the option
    let play = |stock_targets| {
        let options = Options { players_lose: false, stock_targets, ..Default::default() };
        let (mut s, ..) = workshop_with(People::Roman, BuildingKind::Weaponsmith, options, &Changes::default());
        supply(&mut s, People::Roman, BuildingKind::Weaponsmith);
        run(&mut s, 400);
        s.options.stock_targets = false;
        s.hash()
    };
    assert_eq!(play(false), play(true));
}

/// People who stand about on his field and all around him do not keep a farmer there: they make
/// room, and he goes on with his work. (Friends of another player do too.)
#[test]
fn a_farmer_in_a_crowd() {
    let kind = BuildingKind::Farm;
    for player in [0, 1] {
        let (mut s, farm, store) = workshop(People::Roman, kind);
        s.players[1].team = 0;
        assert!(run_until(&mut s, 60, |s| s.buildings.get(farm).unwrap().worker.is_some()));
        let farmer = s.buildings.get(farm).unwrap().worker.unwrap();
        let sows = |s: &State| s.movables.get(farmer).is_some_and(|m| m.action == crate::kinds::Action::Action2);
        for round in 0..3 {
            assert!(run_until(&mut s, 200, sows), "{round}: he sows");
            let field = s.movables.get(farmer).unwrap().pos;
            let crowd = s
                .with(|w| {
                    let free = |w: &World<'_>, p: Pos| !w.g.is_blocked(p) && w.g.standing(p) == Standing::Nobody;
                    let places: Vec<Pos> = crate::geo::rings(field, 1, 3).filter(|&p| free(w, p)).collect();
                    places.into_iter().map(|p| w.add_movable(MovableKind::Swordsman1, player, p)).collect::<Vec<_>>()
                })
                .unwrap();
            assert!(crowd.len() >= 20, "{}", crowd.len());
            let home = |s: &State| !s.movables.get(farmer).unwrap().visible;
            assert!(run_until(&mut s, 60, home), "{round}: he cannot leave {field:?}: {:?}", s.movables.get(farmer));
            check(&mut s);
            s.with(|w| crowd.into_iter().for_each(|id| w.vanish(id)));
        }
        assert!((0..1200).any(|_| {
            run(&mut s, 1);
            stored(&mut s, store, &[Good::Crop]) > 0
        }));
    }
}
