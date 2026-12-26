// SPDX-License-Identifier: GPL-3.0-or-later

//! What computer players and interfaces ask, and the notices they wait for.

use super::*;
use crate::geo::rings;
use crate::kinds::Arm;
use crate::movable::units::Mode;
use crate::search::Goal;

/// Reads a game that nobody may change.
fn look<T>(s: &State, f: impl FnOnce(crate::read::Reader<'_>) -> T) -> T {
    f(s.read().expect("its own land"))
}

#[test]
fn looking_and_ruling_say_the_same() {
    let mut s = varied_land(3, &Changes::default());
    let start = s.players[0].start;
    let ask = |s: &State| -> Vec<Option<u8>> {
        look(s, |r| rings(start, 0, 20).map(|p| r.site_effort(0, BuildingKind::Farm, p)).collect())
    };
    let answers = ask(&s);
    let ruled = s.with(|w| rings(start, 0, 20).map(|p| w.site_effort(0, BuildingKind::Farm, p)).collect::<Vec<_>>());
    assert_eq!(Some(&answers), ruled.as_ref());
    assert!(answers.iter().any(Option::is_some) && answers.iter().any(Option::is_none));
    // and an order succeeds exactly where the answer was yes
    let hash = s.hash();
    assert_eq!(answers, ask(&s));
    assert_eq!(s.hash(), hash);
    let no = rings(start, 0, 20).zip(&answers).find(|(_, a)| a.is_none()).unwrap().0;
    let yes = rings(start, 0, 20).zip(&answers).find(|(_, a)| a.is_some()).unwrap().0;
    let order = |at| Command::Build { kind: BuildingKind::Farm, at };
    assert!(s.apply(0, &order(no)).is_err());
    assert!(s.apply(0, &order(yes)).is_ok());
}

#[test]
fn sites_are_rated() {
    let mut s = village();
    let start = at(50, 50);
    let lumberjack = |s: &State| look(s, |r| r.sites(0, BuildingKind::Lumberjack, start, 25).next()).unwrap();
    let site = lumberjack(&s);
    assert_eq!((site.effort, site.work_places, site.resources), (0, 0, 0));
    let trees = s.with(|w| {
        let around = rings(site.at, 10, 14).step_by(7).filter(|&p| w.g.plant(p, Crop::Tree, 0));
        around.count()
    });
    run(&mut s, 60);
    let grown = look(&s, |r| r.site(0, BuildingKind::Lumberjack, site.at)).expect("still free");
    assert!(trees.unwrap() > 0 && grown.work_places > 0, "{trees:?} {grown:?}");
    // the nearest come first
    let distances: Vec<i32> =
        look(&s, |r| r.sites(0, BuildingKind::Sawmill, start, 25).map(|s| s.at.distance(start)).collect());
    assert!(distances.len() > 10 && distances.is_sorted(), "{distances:?}");
    assert_eq!(Goal::of(BuildingKind::Sawmill), None);
}

#[test]
fn soldiers_and_enemies_are_found() {
    let mut s = village();
    let (start, other) = (at(50, 50), at(110, 110));
    s.with(|w| settle(w, 1, other));
    s.with(|w| people(w, 0, MovableKind::Bearer, 2, at(40, 60)));
    let ids = s.with(|w| people(w, 0, MovableKind::soldier(Arm::Swordsman, 0), 3, start.plus((0, 9)))).unwrap();
    run(&mut s, 5);
    let idle = |s: &State| look(s, |r| r.idle_soldiers(0).map(|m| m.id).collect::<Vec<_>>());
    assert_eq!(idle(&s), ids);
    let far = start.plus((0, 25));
    s.apply(0, &Command::MoveAs { movables: vec![ids[1]], to: far, mode: Mode::Walk }).unwrap();
    assert_eq!(idle(&s), [ids[0], ids[2]]);

    look(&s, |r| {
        assert_eq!(r.enemy_soldiers(1).count(), 3);
        assert_eq!((r.enemy_soldiers(0).count(), r.invaders(0).count(), r.invaders(1).count()), (0, 0, 0));
        assert_eq!((r.enemies_near(1, start, 20).count(), r.enemies_near(1, other, 5).count()), (3, 0));
        let towers = r.enemy_towers(0, start);
        assert!(!towers.is_empty() && towers.iter().all(|b| b.player == 1));
        assert!(r.idle_bearers(0) == 2 && r.partitions_of(0).count() == 1);
    });
    s.with(|w| people(w, 0, MovableKind::soldier(Arm::Pikeman, 0), 1, other.plus((0, 9))));
    assert_eq!(look(&s, |r| r.invaders(1).count()), 1);
    s.players[1].team = s.players[0].team;
    assert_eq!(look(&s, |r| (r.enemy_soldiers(1).count(), r.enemy_towers(0, start).len())), (0, 0));
}

/// For whoever draws the ways of the units that are selected.
#[test]
fn units_say_where_they_go() {
    let mut s = village();
    let start = at(50, 50);
    let ids = s.with(|w| people(w, 0, MovableKind::soldier(Arm::Swordsman, 0), 3, start.plus((0, 9)))).unwrap();
    run(&mut s, 5);
    let (far, near) = (start.plus((0, 25)), start.plus((6, 14)));
    assert!(ids.iter().all(|&id| s.movables.get(id).unwrap().way().is_none()));
    s.apply(0, &Command::MoveAs { movables: vec![ids[1]], to: far, mode: Mode::Walk }).unwrap();
    s.apply(0, &Command::MoveAs { movables: vec![ids[0]], to: far, mode: Mode::Patrol }).unwrap();
    s.apply(0, &Command::Move { movables: vec![ids[2]], to: far }).unwrap();
    s.apply(0, &Command::MoveFurther { movables: vec![ids[2]], to: near }).unwrap();
    for _ in 0..2 {
        let way = |id| s.movables.get(id).unwrap().way().expect("it goes somewhere");
        assert!(way(ids[1]).blind && !way(ids[1]).patrols && way(ids[1]).places == [far]);
        assert!(way(ids[0]).patrols && way(ids[0]).places[1].distance(far) <= 2);
        let places = way(ids[2]).places;
        assert!(places.len() == 2 && places[0].distance(far) <= 2 && places[1].distance(near) <= 2, "{places:?}");
        run(&mut s, 2);
    }
    s.apply(0, &Command::Halt { movables: ids.clone() }).unwrap();
    run(&mut s, 5);
    assert!(ids.iter().all(|&id| s.movables.get(id).unwrap().way().is_none()));
}

#[test]
fn an_empty_mine_says_so_once() {
    let mut s = meadow(|_| Tile { landscape: Landscape::Mountain, resource: Resource::Coal, amount: 1, height: 0 });
    let mine = s.with(|w| {
        w.take_tiles(0, &rings(at(70, 70), 0, 15).collect::<Vec<_>>());
        let site = w.read().site(0, BuildingKind::CoalMine, at(70, 70)).expect("a mountain");
        let mine = w.add_building(0, BuildingKind::CoalMine, site.at, true).unwrap();
        assert_eq!(site.resources, crate::building::mine::left(w.read(), mine));
        mine
    });
    let mine = mine.unwrap();
    let mut finds = 0;
    let left = |s: &State| look(s, |r| crate::building::mine::left(r, mine));
    let notices = |s: &State| s.notices.iter().filter(|n| matches!(n, Notice::NoWork { player: 0, .. })).count();
    while left(&s) > 0 {
        assert_eq!(notices(&s), 0);
        finds += u32::from(s.with(|w| crate::building::mine::dig(w, mine)).unwrap());
    }
    for _ in 0..3 {
        assert_eq!(s.with(|w| crate::building::mine::dig(w, mine)), Some(false));
    }
    assert!(finds > 5 && notices(&s) == 1);
}

#[test]
fn deaths_are_told() {
    let mut s = village();
    let ids = s.with(|w| people(w, 0, MovableKind::soldier(Arm::Bowman, 0), 2, at(50, 62))).unwrap();
    s.apply(0, &Command::DestroyMovables { movables: vec![ids[0]] }).unwrap();
    s.with(|w| {
        let hit = crate::war::Hit { player: 1, from: at(60, 62), strength: i32::MAX, magic: 100, by: None };
        w.hit(crate::war::Target::Movable(ids[1]), hit);
    });
    let died = |n: Notice| match n {
        Notice::MovableDied { player: 0, movable, kind: MovableKind::Bowman1, by, .. } => Some((movable, by)),
        _ => None,
    };
    let dead: Vec<_> = s.take_notices().into_iter().filter_map(died).collect();
    assert_eq!(dead, [(ids[0], None), (ids[1], Some(1))]);
}
