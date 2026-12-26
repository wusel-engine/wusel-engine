// SPDX-License-Identifier: GPL-3.0-or-later

//! The other balancing ([`crate::mono`]) and the rules behind its numbers.

use super::trades::{supply, workshop_with};
use super::*;
use crate::agreed::Agreed;
use crate::building::mine;
use crate::kinds::HEALTH_UNIT;
use crate::mono;
use crate::movable::machine;
use crate::numbers::{Numbers, stats, stats_on};
use crate::war::Hit;
use wusel_stats::{Changes, Report};

const ECONOMY: Options = Options { mono_economy: true, ..OFF };
const MILITARY: Options = Options { mono_military: true, ..OFF };
const BOTH: Options = Options { mono_military: true, ..ECONOMY };
const OFF: Options = Options {
    fog: true,
    players_lose: false,
    last_team_wins: true,
    treaties: false,
    mono_economy: false,
    mono_military: false,
    fast_trails: false,
    quick_steps: false,
    stock_targets: false,
    stone_mine: false,
    signs_stay: false,
    agreed: Agreed { peace: 0, axis: false, mines: 0, endless_fish: false, allied_ferries: false, statistics: 0, given_up: 0 },
    transport_order: 0,
};

fn with(list: &[(&str, i32)]) -> Changes {
    let known = stats();
    let mut changes = Changes::default();
    for &(name, value) in list {
        changes.set(known.iter().find(|s| s.name == name).unwrap_or_else(|| panic!("no number {name}")), value);
    }
    changes
}

fn meadow_with(list: &[(&str, i32)]) -> State {
    let mut s = meadow(|_| Tile::default());
    s.set_numbers(&with(list));
    s
}

/// A match on grass that begins with these options.
fn begin(options: Options) -> State {
    let players = vec![Player::new(People::Roman, 0), Player::new(People::Asian, 1)];
    State::new(S3Ground::new(SIZE, SIZE, 1, |_| Tile::default()), players, options, 7)
}

#[test]
fn a_base_is_allowed_and_arrives() {
    let usual = stats();
    assert!(mono::base(&OFF).is_empty());
    for options in [ECONOMY, MILITARY, BOTH, Options { fast_trails: true, ..BOTH }] {
        let base = mono::base(&options);
        assert_eq!(base.report(&usual), Report::default(), "{options:?}");
        // the same list with other usual values, and each of them is in use
        let on_it = stats_on(&base);
        assert_eq!(on_it.len(), usual.len());
        for (a, b) in usual.iter().zip(&on_it) {
            assert_eq!((&a.name, a.tribe, a.min, a.max), (&b.name, b.tribe, b.min, b.max));
            assert_eq!(b.original, base.value(a), "{} {:?}", a.name, a.tribe);
        }
    }
    let [economy, military, both] = [ECONOMY, MILITARY, BOTH].map(|o| mono::base(&o));
    assert_eq!(both.0.len(), economy.0.len() + military.0.len(), "a number is in both");
}

/// The old pace is one more base; who has a pace of his own in the other balancing keeps it.
#[test]
fn quick_steps_are_a_base() {
    let quick = Options { quick_steps: true, ..OFF };
    let step = |options: Options, kind| Numbers::new(&mono::base(&options), Changes::default()).person(kind).step;
    use MovableKind::*;
    let steps = |options| [Swordsman1, Pikeman3, Bowman2, Bearer, Mage, Ballista].map(|kind| step(options, kind));
    assert_eq!(steps(OFF), [450, 525, 575, 575, 700, 775]);
    assert_eq!(steps(quick), [337, 375, 450, 450, 525, 600]);
    assert_eq!(steps(Options { mono_economy: true, ..quick }), [337, 375, 450, 400, 525, 600]);
    assert_eq!(steps(Options { mono_military: true, ..quick }), [364, 381, 400, 450, 400, 667]);
    // missions keep the original's numbers, but whoever wants the old pace has it there, too
    let mut mission = Options { quick_steps: true, ..BOTH };
    mission.without_bases();
    assert_eq!(steps(mission), steps(quick));
}

/// What people change lies on top, and a value that is usual without the base can be
/// chosen, too.
#[test]
fn changes_lie_on_top_of_the_base() {
    let base = mono::base(&BOTH);
    let sawmill = |changes: Changes| Numbers::new(&base, changes).house(BuildingKind::Sawmill).time;
    let usual = Numbers::default().house(BuildingKind::Sawmill).time;
    assert_eq!((usual, sawmill(Changes::default())), (4500, 6000));
    let list = stats_on(&base);
    let stat = list.iter().find(|s| s.name == "sawmill.time").unwrap();
    for value in [usual as i32, 7000] {
        let mut changes = Changes::default();
        changes.set(stat, value);
        assert_eq!(sawmill(changes), value as u32);
    }
}

/// Our copy of the numbers may change, a match that has begun does not.
#[test]
fn a_saved_match_keeps_its_base() {
    let mut s = begin(BOTH);
    s.set_numbers(&with(&[("mill.time", 1234)]));
    assert_eq!(s.base(), &mono::base(&BOTH));
    // as if it had been saved by a version with another copy
    s.base.0.insert("sawmill.time".into(), 6500);
    s.numbers = Numbers::new(&s.base, s.numbers.changes().clone());
    s.with(|w| settle(w, 0, at(50, 50)));
    let mut loaded = State::load(&s.save()).unwrap();
    assert_eq!((loaded.base(), loaded.numbers(), loaded.hash()), (s.base(), s.numbers(), s.hash()));
    let time = |kind| loaded.numbers().house(kind).time;
    assert_eq!((time(BuildingKind::Sawmill), time(BuildingKind::Mill)), (6500, 1234));
    assert!(loaded.options.mono_economy && loaded.options.mono_military);
    run(&mut s, 3);
    run(&mut loaded, 3);
    assert_eq!(loaded.hash(), s.hash());
}

#[test]
fn whoever_begins_gets_the_settings_of_the_base() {
    let settings = |options| {
        let mut s = begin(options);
        s.with(|w| settle(w, 0, at(50, 50)));
        s.with(|w| w.partition(w.partition_at(at(50, 50))).unwrap().settings.clone()).unwrap()
    };
    let (usual, mono) = (settings(OFF), settings(ECONOMY));
    assert_eq!(settings(MILITARY), usual);
    assert_eq!((usual.priorities[0], mono.priorities[0]), (Good::DEFAULT_PRIORITIES[0], Good::Plank));
    let mut all = mono.priorities.clone();
    all.sort();
    all.dedup();
    assert_eq!(all.len(), Good::DROPPABLE);
    assert_ne!(usual.stock, mono.stock);
    assert_ne!(format!("{:?}", usual.professions), format!("{:?}", mono.professions));
}

// --- how long things take ---

/// Seconds a workshop needs for a piece when it has everything beside it.
fn cycle(people_: People, kind: BuildingKind, made: Good, options: Options) -> f32 {
    let (mut s, work, _) = workshop_with(people_, kind, options, &Changes::default());
    let wants: Vec<_> = {
        let b = s.buildings.get(work).unwrap();
        b.data().wants.iter().map(|x| (b.pos.plus(x.at), x.good.unwrap())).collect()
    };
    let mut times = Vec::new();
    let count = |s: &State| s.players[0].statistics.produced[made.index()];
    for _ in 0..900 * 40 {
        let before = count(&s);
        s.step();
        if count(&s) > before {
            times.push(s.now);
        }
        if s.now % 1000 == 0 {
            s.with(|w| {
                for &(p, good) in &wants {
                    if w.stack_size(p, good) < 4 {
                        w.put_good(p, good);
                    }
                }
            });
        }
        if times.len() == 12 {
            break;
        }
    }
    assert!(times.len() == 12, "{kind:?} {}: {times:?}", options.mono_economy);
    (times[11] - times[2]) as f32 / 9000.0
}

/// There a sawmill needs 6 s and an iron melt 8 s, and what the worker carries
/// comes on top. Everybody walks and lifts faster, so even an iron melt, whose work
/// takes 3 s more than the original's, is done sooner.
#[test]
fn workshops_take_as_long_as_there() {
    use BuildingKind::*;
    for (kind, made, work) in [
        (Sawmill, Good::Plank, 6.0),
        (Mill, Good::Flour, 6.0),
        (Baker, Good::Bread, 8.0),
        (IronMelt, Good::Iron, 8.0),
    ] {
        let [usual, mono] = [OFF, ECONOMY].map(|o| cycle(People::Roman, kind, made, o));
        println!("{kind:?}: {usual:.1} s a piece, {mono:.1} s with the other balancing (there {work} s and the ways)");
        assert!(mono > work && mono < work + 15.0 && mono < usual, "{kind:?}: {usual} {mono}");
    }
}

/// Seconds until a house stands when everything lies there.
#[test]
fn building_a_house_takes_time() {
    let time = |options: Options| {
        let mut s = begin(options);
        let house = s
            .with(|w| {
                settle(w, 0, at(50, 50));
                for i in 0..3 {
                    goods(w, at(56 + 2 * i, 60), Good::Plank, 8);
                    goods(w, at(56 + 2 * i, 62), Good::Stone, 8);
                }
                people(w, 0, MovableKind::Bearer, 20, at(50, 64));
                people(w, 0, MovableKind::Bricklayer, 3, at(50, 68));
                people(w, 0, MovableKind::Digger, 3, at(54, 68));
                w.add_building(0, BuildingKind::MediumResidence, at(66, 70), false).unwrap()
            })
            .unwrap();
        assert!(run_until(&mut s, 900, |s| s.buildings.get(house).unwrap().is_finished()), "{options:?}");
        s.now / 1000
    };
    let (usual, mono) = (time(OFF), time(ECONOMY));
    println!("a medium residence stands after {usual} s, {mono} s with the other balancing");
    // a builder needs 1.5 s for a board there, not 32, and nobody digs on even ground
    assert!(mono > 15 && mono < usual, "{usual} {mono}");
}

// --- mines ---

#[test]
fn mines_reach_around_and_find_less_and_less() {
    let left = |list: &[(&str, i32)], amount: u8| {
        let rock = Tile { landscape: Landscape::Mountain, resource: Resource::Coal, amount, height: 0 };
        let mut s = meadow(|_| rock);
        s.set_numbers(&with(list));
        s.with(|w| {
            w.take_tiles(0, &(40..110).flat_map(|y| (40..110).map(move |x| at(x, y))).collect::<Vec<_>>());
            let id = w.add_building(0, BuildingKind::CoalMine, at(70, 70), true).unwrap();
            let meals = (0..99).take_while(|_| mine::eat(w, id)).count();
            let before = mine::left(w.read(), id);
            let found = (0..400).filter(|_| mine::dig(w, id)).count() as u32;
            assert_eq!(mine::left(w.read(), id), before - found);
            (meals, before, found)
        })
        .unwrap()
    };
    let (meals, under, found) = left(&[], 50);
    assert_eq!((meals, found), (10, 400));
    // 37 fields are up to three steps away
    assert_eq!(left(&[("mines.radius", 3), ("mines.free", 8)], 50), (8, 1850, 400));
    assert_ne!(under, 1850);
    // half of what makes a field rich, and less and less of it
    let (_, before, found) = left(&[("mines.radius", 3), ("mines.full", 100)], 50);
    assert!(before == 1850 && (120..230).contains(&found), "{found}");
}

#[test]
fn a_mine_keeps_so_much_food() {
    let most = |list: &[(&str, i32)]| {
        let (mut s, mine, _) = workshop_with(People::Roman, BuildingKind::CoalMine, OFF, &with(list));
        supply(&mut s, People::Roman, BuildingKind::CoalMine);
        let b = s.buildings.get(mine).unwrap();
        let stack = b.data().wants.iter().find(|x| x.good == Some(Good::Bread)).unwrap();
        let p = b.pos.plus(stack.at);
        let after = |s: &mut State| {
            run(s, 2);
            s.with(|w| w.stack_size(p, Good::Bread)).unwrap()
        };
        (0..120).map(|_| after(&mut s)).max().unwrap()
    };
    assert_eq!((most(&[]), most(&[("mines.stack", 4)])), (8, 4));
}

// --- smiths, donkeys, ways and sites ---

#[test]
fn smiths_stop_when_there_are_enough_weapons() {
    let numbers = with(&[("weapons.stock", 2), ("weaponsmith.time", 500), ("weaponsmith.pause", 100)]);
    let (mut s, work, _) = workshop_with(People::Roman, BuildingKind::Weaponsmith, OFF, &numbers);
    let wants: Vec<_> = {
        let b = s.buildings.get(work).unwrap();
        b.data().wants.iter().map(|x| (b.pos.plus(x.at), x.good.unwrap())).collect()
    };
    let made = |s: &State| Good::WEAPONS.map(|g| s.players[0].statistics.produced[g.index()]);
    for _ in 0..600 {
        s.with(|w| wants.iter().for_each(|&(p, good)| {
            w.put_good(p, good);
        }));
        run(&mut s, 1);
    }
    assert_eq!(made(&s), [2; 3]);
    // an order is made all the same
    s.apply(0, &Command::OrderGoods { at: at(50, 50), good: Good::Bow, amount: 1 }).unwrap();
    assert!(run_until(&mut s, 120, |s| made(s).iter().sum::<u32>() == 7));
}

#[test]
fn a_farm_rests_while_donkeys_are_idle() {
    let donkeys = |idle: i32| {
        let mut s = meadow_with(&[("donkeyfarm.idle", idle), ("donkeyfarm.meals", 0), ("donkeyfarm.time", 5000)]);
        s.with(|w| {
            settle(w, 0, at(50, 50));
            for i in 0..3 {
                goods(w, at(56 + 2 * i, 62), Good::Crop, 8);
                goods(w, at(56 + 2 * i, 64), Good::Water, 8);
            }
            people(w, 0, MovableKind::Bearer, 8, at(50, 66));
            w.add_building(0, BuildingKind::DonkeyFarm, at(62, 74), true).unwrap()
        });
        run(&mut s, 600);
        check(&mut s);
        s.movables.iter().filter(|m| m.kind == MovableKind::Donkey).count()
    };
    let (all, few) = (donkeys(0), donkeys(2));
    println!("donkeys after ten minutes: {all}, {few} if two may be idle");
    // those that are growing already still come
    assert!(all > 6 && (2..=4).contains(&few), "{all} {few}");
}

#[test]
fn ground_and_loot_make_slow_or_fast() {
    let walk = |landscape: Landscape, carries: Option<Good>, list: &[(&str, i32)]| {
        let mut s = meadow(|_| Tile { landscape, ..Default::default() });
        s.set_numbers(&with(list));
        let id = s.with(|w| people(w, 0, MovableKind::Thief, 1, at(40, 60))).unwrap()[0];
        s.movables.get_mut(id).unwrap().carries = carries;
        s.apply(0, &Command::Move { movables: vec![id], to: at(80, 60) }).unwrap();
        assert!(run_until(&mut s, 120, |s| s.movables.get(id).unwrap().pos == at(80, 60)));
        s.now
    };
    let numbers = [("mountains.step", 200), ("trails.step", 50), ("thief.step.loaded", 200)];
    let near = |a: u32, b: u32| a.abs_diff(b) < 1500;
    let usual = walk(Landscape::Grass, None, &[]);
    assert_eq!(walk(Landscape::Grass, None, &numbers), usual);
    assert_eq!(walk(Landscape::Mountain, None, &[]), walk(Landscape::Mountain, Some(Good::Gold), &[]));
    let mountain = walk(Landscape::Mountain, None, &numbers);
    assert!(near(mountain, 2 * usual), "{mountain} {usual}");
    let trail = walk(Landscape::Flattened, None, &numbers);
    assert!(near(2 * trail, usual), "{trail} {usual}");
    let loot = walk(Landscape::Grass, Some(Good::Gold), &numbers);
    assert!(near(loot, 2 * usual), "{loot} {usual}");
}

#[test]
fn buildings_keep_their_distance() {
    let free = |gap: i32| {
        let mut s = meadow_with(&[("buildings.gap", gap)]);
        s.with(|w| {
            settle(w, 0, at(50, 50));
            let places = crate::geo::rings(at(50, 50), 0, 20);
            places.filter(|&p| w.read().can_build(0, BuildingKind::Lumberjack, p)).map(|p| p.distance(at(50, 50))).min()
        })
        .unwrap()
        .unwrap()
    };
    let near: Vec<i32> = (0..4).map(free).collect();
    println!("the nearest place for a house beside a tower: {near:?}");
    assert!(near.windows(2).all(|n| n[0] <= n[1]) && near[3] > near[0], "{near:?}");
}

// --- war ---

fn hit(strength: i32) -> Hit {
    Hit { strength: strength * HEALTH_UNIT, magic: 100, player: 0, from: at(60, 60), by: None }
}

#[test]
fn armour_takes_part_of_a_hit() {
    let health = |list: &[(&str, i32)]| {
        let mut s = meadow_with(list);
        s.with(|w| {
            let id = people(w, 1, MovableKind::Pikeman1, 1, at(62, 60))[0];
            let before = w.s.movables.get(id).unwrap().health;
            w.hit_movable(id, hit(21));
            (before - w.s.movables.get(id).unwrap().health) / HEALTH_UNIT
        })
        .unwrap()
    };
    // whole points, rounded down
    let with = |percent| health(&[("pikemanl1.armour", percent)]);
    assert_eq!((health(&[]), with(0), with(50), with(90)), (10, 21, 10, 2));
}

fn door(s: &State, id: BuildingId) -> i32 {
    match &s.buildings.get(id).unwrap().part {
        Part::Tower(t) => t.door,
        part => panic!("{part:?}"),
    }
}

/// Five seconds after the last hit it begins, and half a minute mends a whole door.
#[test]
fn doors_are_mended() {
    for (options, mended) in [(OFF, false), (MILITARY, true)] {
        let mut s = begin(options);
        let id = s.with(|w| settle(w, 1, at(60, 60))).unwrap();
        run(&mut s, 2);
        let whole = door(&s, id);
        s.with(|w| crate::building::tower::hit(w, id, hit(60)));
        let hurt = whole - 30 * HEALTH_UNIT;
        assert_eq!(door(&s, id), hurt);
        run(&mut s, 4);
        assert_eq!(door(&s, id), hurt, "too early");
        let mut loaded = State::load(&s.save()).unwrap();
        run(&mut s, 8);
        assert_eq!(door(&s, id) > hurt, mended);
        run(&mut s, 25);
        assert_eq!(door(&s, id), if mended { whole } else { hurt });
        run(&mut loaded, 33);
        assert_eq!(loaded.hash(), s.hash());
        assert!(s.hits.is_empty());
    }
}

#[test]
fn buildings_are_mended() {
    let mut s = begin(MILITARY);
    let castle = s.with(|w| w.add_building(1, BuildingKind::Castle, at(100, 60), true)).unwrap().unwrap();
    s.buildings.get_mut(castle).unwrap().damage = 25 * HEALTH_UNIT;
    // one point in 2.4 s, so what one shot has broken in a minute
    run(&mut s, 30);
    let left = s.buildings.get(castle).unwrap().damage / HEALTH_UNIT;
    assert!((10..15).contains(&left), "{left}");
    run(&mut s, 35);
    assert_eq!(s.buildings.get(castle).unwrap().damage, 0);
}

/// A small tower breaks with 4 hits there; every second shot of a catapult hits, three
/// of four of a ballista and nine of ten of a cannon. A gong needs no ammunition.
#[test]
fn machines_shoot_beside() {
    use MovableKind::*;
    let mut per_tower = Vec::new();
    for kind in [Catapult, Ballista, Cannon, Gong] {
        let mut shots = 0;
        for seed in 0..12 {
            let mut s = begin(Options { fog: false, ..MILITARY });
            s.rng = crate::rng::Rng::new(seed);
            let (id, tower) = s
                .with(|w| {
                    let id = w.add_movable(kind, 0, at(65, 60));
                    machine::fill(w, id);
                    (id, settle(w, 1, at(95, 60)))
                })
                .unwrap();
            s.apply(0, &Command::Move { movables: vec![id], to: at(95, 60) }).unwrap();
            let mut in_the_air = 0;
            assert!((0..300 * 40).any(|_| {
                if s.war.shots.len() > in_the_air {
                    shots += 1;
                }
                in_the_air = s.war.shots.len();
                if s.movables.get(id).unwrap().ammo() == Some(0) {
                    s.with(|w| machine::fill(w, id));
                }
                s.step();
                s.buildings.get(tower).is_none()
            }));
            check(&mut s);
        }
        println!("{kind:?}: {:.1} shots for a small tower", shots as f32 / 12.0);
        per_tower.push(shots);
    }
    // 4 / 0.5, 4 / 0.75, 4 / 0.9, 4 / 0.5, and what is mended in between
    assert!((48 * 3 / 2..48 * 3).contains(&per_tower[0]), "{per_tower:?}");
    assert!((48..48 * 2).contains(&per_tower[1]), "{per_tower:?}");
    assert!((48..48 * 3 / 2).contains(&per_tower[2]), "{per_tower:?}");
}

/// Ten minutes of economy and war with random orders and the checks of the rules.
#[test]
fn the_other_balancing_is_playable() {
    std::thread::scope(|scope| {
        for (i, options) in [ECONOMY, MILITARY, BOTH, BOTH].into_iter().enumerate() {
            scope.spawn(move || {
                let mut s = varied_land_with(40 + i as u64, &Changes::default(), options);
                let report = turmoil(&mut s, i as u64, 600);
                println!("{options:?}: {report:?}, {} movables, {} buildings", s.movables.len(), s.buildings.len());
            });
        }
    });
}
