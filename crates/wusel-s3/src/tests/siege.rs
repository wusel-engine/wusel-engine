// SPDX-License-Identifier: GPL-3.0-or-later

//! Machines of war: the halls that build them, how they move, and what their
//! shots do.

use super::trades::{save_and_load, workshop};
use super::*;
use crate::building::status::Idle;
use crate::data::building;
use crate::kinds::HEALTH_UNIT;
use crate::movable::machine;
use crate::movable::units::{self, Mode};
use crate::notify::Sound;
use MovableKind::{Ballista, Cannon, Catapult, Gong, Swordsman1};

fn ammo(s: &State, id: MovableId) -> u8 {
    s.movables.get(id).unwrap().ammo().unwrap()
}

pub(super) fn machine_at(s: &mut State, player: u8, kind: MovableKind, p: Pos) -> MovableId {
    s.with(|w| {
        let id = w.add_movable(kind, player, p);
        machine::fill(w, id);
        id
    })
    .unwrap()
}

pub(super) fn go(s: &mut State, id: MovableId, to: Pos) {
    s.apply(0, &Command::Move { movables: vec![id], to }).unwrap();
}

/// A tower with one soldier.
fn tower_at(s: &mut State, player: u8, p: Pos) -> BuildingId {
    s.with(|w| settle(w, player, p)).unwrap()
}

/// Every people's hall: a machine and its ammunition for the goods in the list.
#[test]
fn halls_build_what_is_ordered() {
    for &people in People::ALL {
        let (mut s, hall, _) = workshop(people, BuildingKind::MachineHall);
        let kind = MovableKind::machine_of(people);
        let numbers = *s.numbers.machine(people);
        let order = |machine, ammunition| Command::SetHall { building: hall, machine, ammunition };
        let why = |s: &mut State| s.with(|w| w.why_idle(hall)).unwrap();
        assert!(run_until(&mut s, 60, |s| s.buildings.get(hall).unwrap().worker.is_some()), "{people:?}");
        run(&mut s, 30);
        assert_eq!(why(&mut s), Some(Idle::NoOrders));
        assert_eq!(s.buildings.get(hall).unwrap().requests().count(), 0, "nothing is ordered, nothing is wanted");
        s.with(|w| {
            for (i, stack) in building(people, BuildingKind::MachineHall).unwrap().wants.iter().enumerate() {
                // (enough for the machine and one time ammunition)
                goods(w, at(50 + 2 * i as i32, 62), stack.good.unwrap(), 8);
                goods(w, at(50 + 2 * i as i32, 60), stack.good.unwrap(), 8);
            }
        });
        s.apply(0, &order(true, false)).unwrap();
        run(&mut s, 4);
        let Some(Idle::NoGoods(missing)) = why(&mut s) else { panic!("{people:?}: {:?}", why(&mut s)) };
        assert!(numbers.cost.iter().filter(|c| c.1 > 0).all(|c| missing.contains(&c.0)));
        let machines = |s: &State| s.movables.iter().filter(|m| m.kind == kind).map(|m| m.id).collect::<Vec<_>>();
        let mut second = 0;
        while machines(&s).is_empty() {
            if second % 9 == 8 {
                save_and_load(&mut s, people.name());
                check(&mut s);
            }
            run(&mut s, 1);
            second += 1;
            assert!(second < 400, "{people:?}: {:?}", s.buildings.get(hall).unwrap());
        }
        let id = machines(&s)[0];
        println!("{people:?}: a {} after {second} s", kind.name());
        assert!(s.notices.iter().any(|n| matches!(n, Notice::MachineFinished { player: 0, movable, .. } if *movable == id)));
        // the first load is part of the price
        assert_eq!(s.movables.get(id).unwrap().ammo(), (!kind.takes_mana()).then_some(numbers.load));
        // only one for each order
        run(&mut s, 100);
        assert_eq!((machines(&s).len(), why(&mut s)), (1, Some(Idle::NoOrders)));
        let all = |s: &mut State, good: Good| {
            let (w, h) = s.size();
            s.with(|w_| (0..w * h).map(|t| w_.stack_size(w_.place(t as usize), good) as u32).sum::<u32>()).unwrap()
        };
        let used = |c: &(Good, u8)| c.1 as u32;
        for c in numbers.cost.iter().filter(|c| c.1 > 0) {
            assert_eq!(all(&mut s, c.0), 16 - used(c), "{people:?} {:?}", c.0);
        }
        assert_eq!(numbers.needs_ammo(), numbers.ammo_cost.iter().any(|c| c.1 > 0), "{people:?}");
        if !numbers.needs_ammo() {
            // it strikes with the strength of its god, or a gong
            assert!(numbers.mana > 0 || kind == Gong, "{people:?}");
            check(&mut s);
            continue;
        }
        // a machine that stands at the hall gets all of it
        s.with(|w| machine::empty(w, id));
        s.apply(0, &order(false, true)).unwrap();
        assert!(run_until(&mut s, 200, |s| ammo(s, id) > 0), "{people:?}: {:?}", s.buildings.get(hall));
        assert_eq!(ammo(&s, id), numbers.ammo_output);
        assert_eq!(s.buildings.get(hall).unwrap().machine_hall().unwrap().ammo, 0);
        check(&mut s);
        // others have halls of their own
        assert!(s.apply(1, &order(true, true)).is_err());
    }
}

/// What is ordered while the hall is built neither disturbs the site nor is it
/// forgotten.
#[test]
fn a_site_keeps_the_order() {
    let (mut s, hall) = building_site(BuildingKind::MachineHall);
    s.with(|w| goods(w, at(70, 64), Good::Hammer, 8));
    let wanted = |s: &State| s.buildings.get(hall).unwrap().requests().count();
    let before = wanted(&s);
    s.apply(0, &Command::SetHall { building: hall, machine: true, ammunition: true }).unwrap();
    assert_eq!((wanted(&s), before), (2, 2));
    assert!(run_until(&mut s, 600, |s| s.buildings.get(hall).unwrap().is_finished()));
    assert!(run_until(&mut s, 60, |s| s.buildings.get(hall).unwrap().worker.is_some()));
    // iron, planks and stones
    assert_eq!(wanted(&s), 3);
    check(&mut s);
}

#[test]
fn ammunition_waits_for_the_machines() {
    let (mut s, hall, _) = workshop(People::Roman, BuildingKind::MachineHall);
    s.with(|w| {
        for x in 0..4 {
            goods(w, at(50 + 2 * x, 62), Good::Stone, 8);
        }
    });
    let id = machine_at(&mut s, 0, Catapult, at(20, 20));
    let load = s.numbers.machine(People::Roman).load;
    s.with(|w| machine::empty(w, id));
    let load_it = Command::LoadMachines { movables: vec![id] };
    s.apply(0, &Command::SetHall { building: hall, machine: false, ammunition: true }).unwrap();
    let store = s.numbers.machine(People::Roman).ammo_store;
    let stored = |s: &State| s.buildings.get(hall).unwrap().machine_hall().unwrap().ammo;
    assert!(run_until(&mut s, 900, |s| stored(s) == store), "{}", stored(&s));
    run(&mut s, 60);
    assert_eq!((stored(&s), ammo(&s, id)), (store, 0));
    // the machine fetches it
    s.apply(0, &load_it).unwrap();
    assert!(run_until(&mut s, 120, |s| ammo(s, id) == load));
    assert!(stored(&s) >= store - load);
    let door = s.buildings.get(hall).unwrap().door();
    assert!(s.movables.get(id).unwrap().pos.distance(door) <= machine::SUPPLY_RADIUS);
    // no other machine can use it, and without a hall there is nothing to get
    let cannon = machine_at(&mut s, 0, Cannon, at(30, 30));
    assert!(s.apply(0, &Command::LoadMachines { movables: vec![cannon] }).is_err());
    s.apply(0, &Command::DestroyBuilding { building: hall }).unwrap();
    assert!(s.apply(0, &load_it).is_err());
    check(&mut s);
}

/// What the manual says about them: two balls of a cannon break a small tower,
/// one bang of a gong any building, and a whole load of a catapult is not enough:
/// in the original six hits set a tower on fire, and it went on standing.
#[test]
fn machines_break_towers() {
    let mut shots = Vec::new();
    for kind in [Catapult, Ballista, Cannon, Gong] {
        let (mut broken, mut used) = (0, 0);
        for seed in 0..12 {
            let mut s = meadow(|_| Tile::default());
            s.rng = crate::rng::Rng::new(seed);
            let id = machine_at(&mut s, 0, kind, at(40, 60));
            let tower = tower_at(&mut s, 1, at(100, 60));
            let load = ammo(&s, id);
            go(&mut s, id, at(100, 60));
            let out_of = |s: &State| load > 0 && ammo(s, id) == 0 && s.war.shots.is_empty();
            let is_over = |s: &State| s.buildings.get(tower).is_none() || out_of(s);
            assert!(run_until(&mut s, 200, is_over), "{kind:?}: {:?}", s.movables.get(id));
            used += (load - ammo(&s, id)) as u32;
            if s.buildings.get(tower).is_none() {
                broken += 1;
                assert!(s.notices.iter().any(|n| matches!(n, Notice::BuildingGone { player: 1, by: Some(0), .. })));
                // the soldier stands outside
                assert!(s.movables.iter().any(|m| m.kind == Swordsman1 && m.visible));
            }
            assert!(s.notices.iter().any(|n| matches!(n, Notice::Attacked { player: 1, by: 0, .. })));
            assert!(s.notices.iter().any(|n| matches!(n, Notice::Sound { sound: Sound::Fires(k), .. } if *k == kind)));
            check(&mut s);
        }
        println!("{kind:?}: {broken} of 12 towers with {used} shots");
        shots.push((broken, used));
    }
    let [catapult, ballista, cannon, gong] = shots[..] else { unreachable!() };
    assert_eq!(catapult, (0, 72));
    assert!(ballista.0 >= 10 && ballista.1 > cannon.1, "{ballista:?}");
    // (a gong needs no ammunition)
    assert_eq!((cannon, gong), ((12, 24), (12, 0)));
}

#[test]
fn a_broken_building_stays_broken() {
    let mut s = meadow(|_| Tile::default());
    let id = machine_at(&mut s, 0, Cannon, at(75, 60));
    let castle = s.with(|w| w.add_building(1, BuildingKind::Castle, at(100, 60), true)).unwrap().unwrap();
    let sound = |s: &State| s.buildings.get(castle).unwrap().soundness(&s.numbers);
    // nobody shoots at what they have not seen
    run(&mut s, 20);
    assert_eq!((sound(&s), ammo(&s, id)), (1000, 6));
    s.players[0].sees_all = true;
    assert!(run_until(&mut s, 60, |s| ammo(s, id) == 0 && s.war.shots.is_empty()));
    assert_eq!(sound(&s), 250);
    save_and_load(&mut s, "broken");
    // without ammunition it does nothing
    run(&mut s, 30);
    assert_eq!(sound(&s), 250);
    // it goes on when there is some, and rests with the friends of its player
    s.with(|w| machine::fill(w, id));
    s.players[1].team = 0;
    run(&mut s, 30);
    assert_eq!((sound(&s), ammo(&s, id)), (250, 6));
    s.players[1].team = 1;
    assert!(run_until(&mut s, 30, |s| s.buildings.get(castle).is_none()));
    assert_eq!(ammo(&s, id), 4);
}

#[test]
fn people_are_hit_where_the_shot_lands() {
    let mut s = meadow(|_| Tile::default());
    let id = machine_at(&mut s, 0, Cannon, at(60, 60));
    let [enemy, friend] = s.with(|w| [(1, 75), (0, 76)].map(|(p, x)| w.add_movable(Catapult, p, at(x, 60)))).unwrap();
    s.with(|w| [enemy, friend].map(|id| machine::empty(w, id)));
    let health = |s: &State, id| s.movables.get(id).unwrap().health / HEALTH_UNIT;
    assert!(run_until(&mut s, 30, |s| ammo(s, id) == 5 && s.war.shots.is_empty()));
    assert_eq!((health(&s, enemy), health(&s, friend)), (421, 421));
    assert_eq!(health(&s, id), 501);
    // soldiers break machines
    s.with(|w| machine::empty(w, id));
    s.with(|w| people(w, 1, MovableKind::Swordsman3, 4, at(66, 64)));
    assert!(run_until(&mut s, 60, |s| s.movables.get(id).is_none()));
    check(&mut s);
}

/// Machines go where there is room, and shoot only when they are told to go
/// with open eyes.
#[test]
fn machines_need_room() {
    // mountains on the right, and a wall of trees with a gap of one tile, and
    // one of five further down
    let mut s = meadow(|p| {
        let landscape = if p.x > 130 { Landscape::Mountain } else { Landscape::Grass };
        Tile { landscape, ..Tile::default() }
    });
    s.with(|w| {
        for y in (0..SIZE).filter(|&y| y != 60 && !(100..105).contains(&y)) {
            assert!(w.g.plant(at(80, y), Crop::Tree, 1000));
            w.g.set_blocked(at(80, y), true, true);
        }
    });
    let id = machine_at(&mut s, 0, Catapult, at(70, 60));
    let place = |s: &State| s.movables.get(id).unwrap().pos;
    go(&mut s, id, at(95, 60));
    // through the large gap
    assert!(run_until(&mut s, 200, |s| (100..105).contains(&place(s).y) && place(s).x == 80));
    assert!(run_until(&mut s, 200, |s| place(s) == at(95, 60)));
    // not onto the mountain
    go(&mut s, id, at(150, 60));
    run(&mut s, 60);
    assert!(place(&s).x <= 130, "{:?}", place(&s));
    // past a tower
    let tower = tower_at(&mut s, 1, at(100, 60));
    s.apply(0, &Command::MoveAs { movables: vec![id], to: at(95, 140), mode: Mode::Walk }).unwrap();
    assert!(run_until(&mut s, 120, |s| place(s) == at(95, 140)));
    assert_eq!(ammo(&s, id), 6);
    assert!(s.buildings.get(tower).is_some());
}

#[test]
fn magic_and_healers_leave_machines_alone() {
    let mut s = village();
    let id = machine_at(&mut s, 0, Ballista, at(60, 60));
    let m = s.movables.get(id).unwrap();
    assert!(!units::is_person(m) && m.is_attackable() && m.kind.is_controllable());
    assert!(s.movables.iter().filter(|m| m.kind == Swordsman1).all(units::is_person));
    // it stays where it was put
    run(&mut s, 60);
    assert_eq!(s.movables.get(id).unwrap().pos, at(60, 60));
}

/// Bowmen in a tower do not make it safe from machines: those aim at the house, whoever is in it.
#[test]
fn bowmen_do_not_save_a_tower() {
    // (a gong needs no ammunition)
    for (kind, shots) in [(Cannon, 2), (Gong, 0)] {
        for bowmen in [0, 2] {
            let mut s = meadow(|_| Tile::default());
            let id = machine_at(&mut s, 0, kind, at(40, 60));
            let tower = tower_at(&mut s, 1, at(100, 60));
            s.with(|w| {
                for _ in 0..bowmen {
                    tower::station(w, tower, MovableKind::Bowman1).expect("a place for a bowman");
                }
            });
            let load = ammo(&s, id);
            go(&mut s, id, at(100, 60));
            let gone = |s: &State| s.buildings.get(tower).is_none();
            assert!(run_until(&mut s, 200, gone), "{kind:?}, {bowmen} bowmen: {:?}", s.movables.get(id));
            assert_eq!(load - ammo(&s, id), shots, "{kind:?}, {bowmen} bowmen");
            check(&mut s);
        }
    }
}
