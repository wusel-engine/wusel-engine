// SPDX-License-Identifier: GPL-3.0-or-later

//! Soldiers, towers and barracks.

use super::*;
use crate::building::tower::{Garrison, Place, Tower};
use crate::kinds::{HEALTH_UNIT, SoldierClass};
use crate::magic::{Influence, Spell};
use crate::movable::soldier::Duty;
use crate::movable::units::Mode;
use crate::objects::{Effect, Object};
use crate::war::Hit;
use MovableKind::{Bearer, Bowman1, Pikeman1, Swordsman1, Swordsman3};

fn count(s: &State, player: u8, kind: MovableKind) -> usize {
    s.movables.iter().filter(|m| m.player == player && m.kind == kind).count()
}

fn tower_of(s: &State, id: BuildingId) -> &Tower {
    match &s.buildings.get(id).unwrap().part {
        Part::Tower(t) => t,
        part => panic!("{part:?}"),
    }
}

fn duty(s: &State, id: MovableId) -> Duty {
    match &s.movables.get(id).unwrap().job {
        Job::Unit(u) => u.soldier.duty,
        job => panic!("{job:?}"),
    }
}

fn is_alert(s: &State, id: MovableId) -> bool {
    matches!(&s.movables.get(id).unwrap().job, Job::Unit(u) if u.soldier.alert)
}

/// Every soldier inside is where the tower says, and nowhere else.
pub(super) fn check_garrisons(s: &State) {
    let mut inside = 0;
    for b in s.buildings.iter() {
        let Part::Tower(t) = &b.part else { continue };
        let garrison = s.numbers.garrison(b.people, b.kind);
        assert!(t.places.is_empty() || t.places.len() == garrison.len());
        for (place, data) in t.places.iter().zip(garrison) {
            let Some(id) = place.soldier() else { continue };
            let m = s.movables.get(id).unwrap_or_else(|| panic!("{place:?} is dead"));
            assert_eq!((m.player, m.kind.soldier_class()), (b.player, Some(data.class)), "{place:?}");
            let expected = match place {
                Place::Coming(..) => Duty::Called(b.id),
                Place::Inside(_) => Duty::Inside(b.id),
                _ => Duty::AtDoor(b.id),
            };
            assert_eq!(duty(s, id), expected);
            assert_eq!(m.visible, matches!(place, Place::Coming(..)));
            inside += 1;
        }
        let bowmen = t.places.iter().zip(garrison);
        for (place, _) in bowmen.filter(|(_, g)| g.class == SoldierClass::Bowman) {
            if let Place::Inside(id) = place {
                assert_eq!(s.war.lookouts.iter().filter(|l| l.1 == *id).count(), 1);
            }
        }
    }
    let bound = |m: &&crate::movable::Movable| matches!(&m.job, Job::Unit(u) if u.soldier.duty != Duty::Free);
    assert_eq!(s.movables.iter().filter(bound).count(), inside);
    let bowmen = s.movables.iter().filter(|m| m.kind.shoots());
    assert_eq!(s.war.lookouts.len(), bowmen.filter(|m| matches!(duty(s, m.id), Duty::Inside(_))).count());
    let towers = s.buildings.iter().filter(|b| b.is_finished() && b.kind.is_military()).count();
    assert_eq!(s.war.towers.len(), towers);
    let dead: Vec<_> = s.movables.iter().filter(|m| m.health <= 0).map(|m| (m.kind, m.health, m.serial)).collect();
    assert!(dead.is_empty(), "{dead:?}");
}

#[test]
fn the_better_soldiers_win() {
    let mut s = meadow(|_| Tile::default());
    s.with(|w| {
        people(w, 0, Swordsman3, 10, at(60, 60));
        people(w, 1, Swordsman1, 10, at(80, 64));
    });
    assert!(run_until(&mut s, 180, |s| count(s, 1, Swordsman1) == 0), "{}", count(&s, 1, Swordsman1));
    let left = count(&s, 0, Swordsman3);
    assert!(left >= 7, "{left} of 10 are left");
    assert_eq!((s.players[0].statistics.kills, s.players[1].statistics.kills as usize), (10, 10 - left));
    check(&mut s);
    assert!(s.take_notices().iter().any(|n| matches!(n, Notice::Attacked { player: 1, by: 0, .. })));
    // peace again
    run(&mut s, 10);
    assert!(s.movables.iter().all(|m| !is_alert(&s, m.id)));
}

#[test]
fn enemies_see_each_other_at_a_distance() {
    let mut s = meadow(|_| Tile::default());
    let [a, b] = s
        .with(|w| [w.add_movable(Swordsman1, 0, at(40, 60)), w.add_movable(Swordsman1, 1, at(110, 60))])
        .unwrap();
    run(&mut s, 2);
    assert!(!is_alert(&s, a) && !is_alert(&s, b));
    s.apply(0, &Command::Move { movables: vec![a], to: at(90, 60) }).unwrap();
    assert!(run_until(&mut s, 60, |s| is_alert(s, b)));
    let distance = s.movables.get(a).unwrap().pos.distance(s.movables.get(b).unwrap().pos);
    assert_eq!(distance, 29);
    // the other one does not wait for them
    assert!(run_until(&mut s, 5, |s| s.movables.get(b).unwrap().pos != at(110, 60)));
    assert!(run_until(&mut s, 120, |s| s.movables.len() == 1));
    // friends do nothing
    s.players[1].team = 0;
    s.with(|w| people(w, 1, Swordsman1, 1, at(60, 60)));
    s.with(|w| people(w, 0, Swordsman1, 1, at(63, 60)));
    run(&mut s, 30);
    assert_eq!(s.movables.len(), 3);
}

#[test]
fn orders_again_and_again_make_nobody_faster_or_slower() {
    use crate::movable::Movable;
    // where somebody is drawn, in thousandths of a field
    let drawn = |m: &Movable, now: u32| {
        let (from, part) = (m.comes_from(), m.progress(now) as i32);
        let between = |a: i16, b: i16| i32::from(a) * 1000 + i32::from(b - a) * part;
        [between(from.x, m.pos.x), between(from.y, m.pos.y)]
    };
    let left = |every: u32| {
        let mut s = meadow(|_| Tile::default());
        let ids = s.with(|w| {
            let mut ids = people(w, 0, Swordsman1, 8, at(30, 60));
            ids.extend([Bowman1, MovableKind::Geologist, MovableKind::Pioneer].iter().zip(0..).map(|(&k, i)| w.add_movable(k, 0, at(30, 64 + 2 * i))));
            ids
        });
        let ids = ids.unwrap();
        run(&mut s, 2);
        let place = |s: &State, id| drawn(s.movables.get(id).unwrap(), s.now);
        let mut was: Vec<[i32; 2]> = ids.iter().map(|&id| place(&s, id)).collect();
        let mut left = 0.0;
        for t in 0..2600u32 {
            if t == 0 || every > 0 && t.is_multiple_of(every) {
                let to = at(120 + (t / every.max(1) % 2) as i32, 60);
                s.apply(0, &Command::Move { movables: ids.clone(), to }).unwrap();
            }
            s.step();
            for (was, &id) in was.iter_mut().zip(&ids) {
                let now = place(&s, id);
                let way = (now[0] - was[0]).abs().max((now[1] - was[1]).abs());
                let step = s.numbers.person(s.movables.get(id).unwrap().kind).step as i32;
                assert!(way <= 1000 * crate::timer::SLICE as i32 / step + 2, "jumps {way} at {t} (order every {every})");
                *was = now;
            }
            if t == 400 {
                left = ids.iter().map(|&id| s.movables.get(id).unwrap().pos.distance(at(120, 60))).sum::<i32>() as f64 / ids.len() as f64;
            }
        }
        // (until all of them are there and make room for each other; the last two go to work)
        assert!(ids[..9].iter().all(|&id| s.movables.get(id).unwrap().pos.distance(at(120, 60)) < 12), "somebody is not there (order every {every})");
        left
    };
    let once = left(0);
    assert!(once < 80.0, "{once}");
    for every in [1, 2, 3, 7, 19] {
        let again = left(every);
        assert!((again - once).abs() <= 1.5, "every {every}: {again} instead of {once}");
    }
}

#[test]
fn orders_say_how_to_go() {
    let mut s = meadow(|_| Tile::default());
    let ids = s
        .with(|w| {
            // an enemy who does not move
            let guards = people(w, 1, Pikeman1, 1, at(60, 75));
            for id in guards {
                units::send_as(w, id, w.s.movables.get(id).unwrap().pos, Mode::Stand);
            }
            [at(30, 60), at(30, 90)].map(|p| w.add_movable(Swordsman3, 0, p))
        })
        .unwrap();
    let order = |i: usize, to, mode| Command::MoveAs { movables: vec![ids[i]], to, mode };
    s.apply(0, &order(0, at(100, 60), Mode::Walk)).unwrap();
    s.apply(0, &order(1, at(100, 90), Mode::Attack)).unwrap();
    run(&mut s, 34);
    // the first did not look at it, the second did
    assert_eq!(s.movables.get(ids[0]).unwrap().pos, at(100, 60));
    assert!(s.movables.get(ids[1]).unwrap().pos.distance(at(60, 75)) < 6);
    assert!(run_until(&mut s, 240, |s| count(s, 1, Pikeman1) == 0));
    // then it goes on
    assert!(run_until(&mut s, 60, |s| s.movables.get(ids[1]).unwrap().pos == at(100, 90)));
    // back and forth
    let a = ids[0];
    let is_at = |p: Pos| move |s: &State| s.movables.get(a).unwrap().pos == p;
    s.apply(0, &order(0, at(110, 60), Mode::Patrol)).unwrap();
    for p in [at(110, 60), at(100, 60), at(110, 60)] {
        assert!(run_until(&mut s, 20, is_at(p)), "{p:?}");
    }
    // one place after the other
    s.apply(0, &Command::Move { movables: vec![a], to: at(120, 60) }).unwrap();
    let further = |x, y| Command::MoveFurther { movables: vec![a], to: at(x, y) };
    s.apply(0, &further(120, 70)).unwrap();
    s.apply(0, &further(110, 70)).unwrap();
    for p in [at(120, 60), at(120, 70), at(110, 70)] {
        assert!(run_until(&mut s, 20, is_at(p)), "{p:?}");
    }
    run(&mut s, 10);
    assert!(is_at(at(110, 70))(&s));
    s.apply(0, &Command::Move { movables: vec![a], to: at(20, 70) }).unwrap();
    run(&mut s, 5);
    s.apply(0, &Command::Halt { movables: vec![a] }).unwrap();
    run(&mut s, 2);
    let place = s.movables.get(a).unwrap().pos;
    run(&mut s, 5);
    assert!(s.movables.get(a).unwrap().pos == place && place.x > 60);
}

use crate::movable::units;

#[test]
fn who_stands_does_not_follow() {
    let mut s = meadow(|_| Tile::default());
    let guard = s.with(|w| w.add_movable(Swordsman3, 0, at(60, 60))).unwrap();
    s.apply(0, &Command::MoveAs { movables: vec![guard], to: at(62, 60), mode: Mode::Stand }).unwrap();
    run(&mut s, 3);
    s.with(|w| w.add_movable(MovableKind::Geologist, 1, at(70, 60)));
    run(&mut s, 10);
    assert_eq!(s.movables.get(guard).unwrap().pos, at(62, 60));
    let bait = s.with(|w| w.add_movable(Swordsman1, 1, at(80, 60))).unwrap();
    assert!(run_until(&mut s, 30, |s| s.movables.get(bait).is_none()));
    assert_eq!(s.movables.get(guard).unwrap().pos, at(62, 60));
}

/// An enemy behind a wall is out of reach; when there is a gate, they meet.
#[test]
fn a_wall_between_enemies() {
    let mut s = meadow(|_| Tile::default());
    let height = s.size().1;
    let wall = |s: &mut State, on: bool, rows: std::ops::Range<i32>| {
        s.with(|w| rows.for_each(|y| w.g.set_blocked(at(75, y), on, on))).unwrap();
    };
    wall(&mut s, true, 0..height);
    let (a, b) = s.with(|w| (w.add_movable(Swordsman1, 0, at(65, 60)), w.add_movable(Swordsman1, 1, at(85, 60)))).unwrap();
    run(&mut s, 20);
    let place = |s: &State, id| s.movables.get(id).unwrap().pos;
    assert!(place(&s, a).x < 75 && place(&s, b).x > 75);
    assert!(is_alert(&s, a) && is_alert(&s, b));
    wall(&mut s, false, 55..65);
    assert!(run_until(&mut s, 60, |s| s.movables.get(a).is_none() || s.movables.get(b).is_none()));
}

#[test]
fn arrows_fly_and_hit_a_place() {
    let mut s = meadow(|_| Tile::default());
    let (bow, target) = s
        .with(|w| (w.add_movable(Bowman1, 0, at(60, 60)), w.add_movable(MovableKind::Geologist, 1, at(74, 60))))
        .unwrap();
    assert!(run_until(&mut s, 2, |s| !s.war.arrows.is_empty()));
    let arrow = *s.war.arrows.iter().next().unwrap().1;
    assert_eq!((arrow.from, arrow.to, arrow.lands - arrow.since), (at(60, 60), at(74, 60), 154));
    let health = s.movables.get(target).unwrap().health;
    run(&mut s, 1);
    let hurt = health - s.movables.get(target).unwrap().health;
    // half of 5 points abroad without gold, for two players
    assert_eq!(hurt, 3 * HEALTH_UNIT);
    assert!(run_until(&mut s, 60, |s| s.movables.get(target).is_none()));
    // an arrow at an empty place sticks in the ground for a while
    s.with(|w| w.shoot(at(66, 66), Hit { strength: 1, magic: 100, player: 0, from: at(60, 60), by: None }, Bowman1));
    run(&mut s, 1);
    let sticks = |s: &mut State| {
        let is_arrow = |o: &Object| matches!(o, Object::Effect { effect: Effect::Arrow(_), .. });
        s.with(|w| w.objects_at(at(66, 66)).any(is_arrow)).unwrap()
    };
    assert!(sticks(&mut s));
    run(&mut s, 121);
    assert!(!sticks(&mut s));
    // six tiles are far enough for a shot, five are not
    for (x, stays) in [(65, false), (66, true)] {
        let mut s = meadow(|_| Tile::default());
        s.with(|w| (w.add_movable(Bowman1, 0, at(60, 60)), w.add_movable(MovableKind::Geologist, 1, at(x, 60))));
        assert!(run_until(&mut s, 5, |s| !s.war.arrows.is_empty()));
        let arrow = *s.war.arrows.iter().next().unwrap().1;
        assert_eq!((arrow.from == at(60, 60), arrow.from.distance(arrow.to) >= 6), (stays, true), "{x}");
    }
    // too close: the bowman goes away from the enemy
    s.with(|w| w.add_movable(MovableKind::Geologist, 1, at(62, 60)));
    let from = s.movables.get(bow).unwrap().pos;
    run(&mut s, 4);
    assert!(s.movables.get(bow).unwrap().pos.distance(from) >= 3);
    // thieves are not known at first
    let mut s = meadow(|_| Tile::default());
    let thief = s
        .with(|w| {
            w.add_movable(Bowman1, 0, at(60, 60));
            w.add_movable(MovableKind::Thief, 1, at(70, 60))
        })
        .unwrap();
    run(&mut s, 5);
    assert!(!s.movables.get(thief).unwrap().is_wounded(&s));
    s.with(|w| {
        w.hit_movable(thief, Hit { strength: 1, magic: 100, player: 0, from: at(70, 61), by: None });
        w.seen(thief, true);
    });
    run(&mut s, 5);
    assert!(s.movables.get(thief).unwrap().health < 20 * HEALTH_UNIT);
    // healed, it is a stranger again
    s.with(|w| w.heal(thief));
    run(&mut s, 1);
    let health = s.movables.get(thief).unwrap().health;
    s.with(|w| w.seen(thief, true));
    run(&mut s, 5);
    assert_eq!(s.movables.get(thief).unwrap().health, health);
}

#[test]
fn gold_makes_strong() {
    let mut s = village();
    let strength = |s: &mut State, player, home| s.with(|w| w.combat_strength(player, home)).unwrap();
    // as if there were 48 bars
    assert_eq!((strength(&mut s, 0, false), strength(&mut s, 0, true)), (500, 1000));
    s.with(|w| (0..4).for_each(|i| goods(w, at(60 + i, 60), Good::Gold, 8)));
    assert_eq!((strength(&mut s, 0, false), strength(&mut s, 0, true)), (625, 1000));
    s.with(|w| (4..12).for_each(|i| goods(w, at(60 + i, 60), Good::Gold, 8)));
    assert_eq!((strength(&mut s, 0, false), strength(&mut s, 1, false)), (750, 500));
    s.with(|w| {
        for y in 0..20 {
            (0..10).for_each(|i| goods(w, at(60 + i, 62 + y), Good::Gold, 8));
        }
    });
    let home = strength(&mut s, 0, true);
    assert!(home > 1000 && home == strength(&mut s, 0, false), "{home}");
    // gems for the Egyptians, to whom gold is worth half
    let mut s = village();
    s.players[0].people = People::Egyptian;
    s.with(|w| goods(w, at(60, 60), Good::Gold, 8));
    s.with(|w| goods(w, at(61, 60), Good::Gems, 6));
    assert_eq!(strength(&mut s, 0, false), 562);
    // the more players, the weaker everybody is at first
    assert_eq!([2, 5, 9].map(|n| s.numbers().first_gold(n)), [48, 27, 14]);
    // what one hit does: at home and with spells
    s.with(|w| {
        let id = w.add_movable(Swordsman1, 0, at(65, 60));
        let mut m = w.s.movables.get(id).unwrap().clone();
        assert_eq!(w.hit_strength(&m), 10_000);
        m.influences.begin(Influence::Morale, 0, 9000);
        m.influences.begin(Influence::Defeatism, 0, 9000);
        assert_eq!(w.hit_strength(&m), 10_000, "neither works at home");
        m.influences.begin(Influence::Motivated, 0, 9000);
        assert_eq!(w.hit_strength(&m), 13_000, "whole points");
    });
}

/// Whoever is told to go somewhere stops fighting at once.
#[test]
fn an_order_ends_a_fight() {
    let mut s = meadow(|_| Tile::default());
    let own = s.with(|w| people(w, 0, Swordsman3, 5, at(60, 60))).unwrap();
    s.with(|w| people(w, 1, Swordsman3, 5, at(62, 64)));
    let fights = |s: &State, id: &MovableId| matches!(s.movables.get(*id).unwrap().action, Action::Action1 | Action::Action2);
    assert!(run_until(&mut s, 20, |s| own.iter().filter(|id| fights(s, id)).count() >= 3));
    run(&mut s, 3);
    s.apply(0, &Command::MoveAs { movables: own.clone(), to: at(100, 30), mode: Mode::Walk }).unwrap();
    run(&mut s, 2);
    assert!(!own.iter().any(|id| s.movables.get(*id).is_some_and(|_| fights(&s, id))));
    // and at the goal they look around again
    assert!(run_until(&mut s, 60, |s| own.iter().filter_map(|&id| s.movables.get(id)).all(|m| m.pos.distance(at(100, 30)) < 6)));
}

/// Two towers: of player 0 at (50, 50), of player 1 at (110, 60).
fn two_towers() -> (State, [BuildingId; 2]) {
    let mut s = meadow(|_| Tile::default());
    let ids = s.with(|w| [settle(w, 0, at(50, 50)), settle(w, 1, at(110, 60))]).unwrap();
    (s, ids)
}

#[test]
fn a_tower_is_conquered() {
    let (mut s, [_, tower]) = two_towers();
    let mill = s.with(|w| w.add_building(1, BuildingKind::Sawmill, at(118, 80), true).unwrap()).unwrap();
    let (attackers, workers) =
        s.with(|w| (people(w, 0, Swordsman3, 8, at(95, 75)), people(w, 1, Bearer, 3, at(120, 70)))).unwrap();
    s.apply(0, &Command::Move { movables: attackers.clone(), to: at(112, 66) }).unwrap();
    assert!(run_until(&mut s, 60, |s| tower_of(s, tower).door < 40 * HEALTH_UNIT));
    assert!(run_until(&mut s, 120, |s| tower_of(s, tower).defender().is_some()));
    assert!(run_until(&mut s, 60, |s| s.buildings.get(tower).unwrap().player == 0));
    check_garrisons(&s);
    let conquered = |n: &Notice| matches!(n, Notice::TowerConquered { player: 1, by: 0, .. });
    let lost_land = |n: &Notice| matches!(n, Notice::LandLost { player: 1, by: 0, tiles: 1000.., .. });
    let lost_mill = |n: &Notice| matches!(n, Notice::BuildingGone { building, by: Some(0), .. } if *building == mill);
    let notices = s.take_notices();
    assert!(notices.iter().any(conquered) && notices.iter().any(lost_land) && notices.iter().any(lost_mill));
    // with the land everything on it is lost
    s.with(|w| assert_eq!((w.owner(at(118, 80)), w.owner(at(125, 60))), (Some(0), Some(0))));
    assert!(s.buildings.get(mill).is_none() && count(&s, 1, Swordsman1) == 0);
    assert!(run_until(&mut s, 20, |s| tower_of(s, tower).is_manned()));
    assert_eq!(attackers.iter().filter(|&&id| duty(&s, id) == Duty::Inside(tower)).count(), 1);
    assert!(run_until(&mut s, 60, |s| tower_of(s, tower).door == HEALTH_UNIT));
    run(&mut s, 60);
    assert!(workers.iter().all(|&id| s.movables.get(id).is_none()), "nowhere to go");
    check(&mut s);
    check_garrisons(&s);
}

#[test]
fn a_tower_is_defended() {
    let (mut s, [_, tower]) = two_towers();
    s.with(|w| {
        for kind in [Bowman1, Bowman1] {
            tower::station(w, tower, kind).unwrap();
        }
        assert!(tower::station(w, tower, Pikeman1).is_none(), "one place for foot soldiers");
    });
    check_garrisons(&s);
    // a strong man at the door
    let guard = tower_of(&s, tower).places[0].soldier().unwrap();
    s.movables.get_mut(guard).unwrap().kind = Swordsman3;
    s.movables.get_mut(guard).unwrap().health = 151 * HEALTH_UNIT;
    let attackers = s.with(|w| people(w, 0, Swordsman1, 3, at(100, 85))).unwrap();
    let door = s.buildings.get(tower).unwrap().door();
    s.apply(0, &Command::Move { movables: attackers, to: door }).unwrap();
    // the bowmen on the tower shoot at them
    assert!(run_until(&mut s, 30, |s| s.war.arrows.iter().any(|(_, a)| a.player == 1)));
    assert!(run_until(&mut s, 60, |s| tower_of(s, tower).defender() == Some(guard)));
    check_garrisons(&s);
    assert!(run_until(&mut s, 200, |s| count(s, 0, Swordsman1) == 1), "only the one in the other tower");
    assert_eq!(s.buildings.get(tower).unwrap().player, 1);
    run(&mut s, 30);
    let t = tower_of(&s, tower);
    assert!(t.is_manned() && t.defender().is_none() && t.door > 0, "{t:?}");
    check_garrisons(&s);
    check(&mut s);
}

#[test]
fn a_garrison_follows_orders() {
    let mut s = meadow(|_| Tile::default());
    let (tower, outside) = s
        .with(|w| {
            let id = w.add_building(0, BuildingKind::Castle, at(60, 60), true).unwrap();
            let mut all = people(w, 0, Swordsman1, 6, at(60, 100));
            all.extend(people(w, 0, Bowman1, 6, at(60, 101)));
            all.extend(people(w, 0, Pikeman1, 3, at(60, 102)));
            (id, all)
        })
        .unwrap();
    // finished towers call one; the first inside takes the land
    assert_eq!(s.with(|w| w.owner(at(60, 80))), Some(None));
    assert!(run_until(&mut s, 60, |s| tower_of(s, tower).is_manned()));
    assert_eq!(s.with(|w| w.owner(at(60, 80))), Some(Some(0)));
    run(&mut s, 5);
    let view = |s: &mut State, class| s.with(|w| w.garrison(tower, class)).unwrap();
    let (foot, bow) = (SoldierClass::Infantry, SoldierClass::Bowman);
    assert_eq!(view(&mut s, foot), Garrison { inside: 1, places: 6, ..Default::default() });
    assert_eq!(s.with(|w| w.soldiers_near(tower, Arm::Swordsman)), Some(5));
    // one more pikeman, and one bowman
    s.apply(1, &Command::FillTower { building: tower }).unwrap_err();
    s.apply(0, &Command::CallSoldier { building: tower, arm: Arm::Pikeman }).unwrap();
    s.apply(0, &Command::CallSoldier { building: tower, arm: Arm::Bowman }).unwrap();
    run(&mut s, 2);
    assert_eq!((view(&mut s, foot).coming, view(&mut s, bow).coming), (1, 1));
    // those who are called do not listen
    let called: Vec<_> = outside.iter().copied().filter(|&id| matches!(duty(&s, id), Duty::Called(_))).collect();
    assert_eq!(called.len(), 2);
    assert!(s.apply(0, &Command::Move { movables: called, to: at(20, 20) }).is_err());
    run(&mut s, 40);
    let inside: Vec<_> = tower_of(&s, tower).places.iter().filter_map(|p| p.soldier()).collect();
    assert_eq!(inside.iter().filter(|&&i| s.movables.get(i).unwrap().kind == Pikeman1).count(), 1);
    check_garrisons(&s);
    s.apply(0, &Command::FillTower { building: tower }).unwrap();
    run(&mut s, 60);
    assert_eq!((view(&mut s, foot).inside, view(&mut s, bow).inside), (6, view(&mut s, bow).places));
    check_garrisons(&s);
    s.apply(0, &Command::DismissSoldier { building: tower, arm: Arm::Bowman }).unwrap();
    run(&mut s, 3);
    let v = view(&mut s, bow);
    assert_eq!((v.inside, v.wanted), (v.places - 1, 0));
    s.apply(0, &Command::EmptyTower { building: tower }).unwrap();
    run(&mut s, 30);
    assert_eq!((view(&mut s, foot).inside, view(&mut s, bow).inside), (1, 0));
    assert!(s.apply(0, &Command::DismissSoldier { building: tower, arm: Arm::Swordsman }).is_err(), "the last one");
    check_garrisons(&s);
    // a dead one is replaced, and all come out of the ruins
    s.apply(0, &Command::FillTower { building: tower }).unwrap();
    run(&mut s, 60);
    let soldiers = s.movables.len();
    s.apply(0, &Command::DestroyBuilding { building: tower }).unwrap();
    assert!(s.movables.iter().all(|m| m.visible && duty(&s, m.id) == Duty::Free));
    assert_eq!(s.movables.len(), soldiers);
    check(&mut s);
    run(&mut s, 5);
    check(&mut s);
}

#[test]
fn weapons_make_soldiers() {
    let mut s = village();
    let barrack = s
        .with(|w| {
            people(w, 0, Bearer, 8, at(55, 65));
            let id = w.add_building(0, BuildingKind::Barrack, at(40, 65), true).unwrap();
            goods(w, at(60, 62), Good::Sword, 2);
            goods(w, at(61, 62), Good::Bow, 1);
            goods(w, at(62, 62), Good::Spear, 1);
            id
        })
        .unwrap();
    let kinds = |s: &State| [Swordsman1, Bowman1, Pikeman1].map(|k| count(s, 0, k));
    assert!(run_until(&mut s, 120, |s| kinds(s) == [3, 1, 1]), "{:?}", kinds(&s));
    check(&mut s);
    assert_eq!((count(&s, 0, Bearer), s.players[0].statistics.soldiers), (4, 4));
    // they meet where the player says, and are as good as the priests made them
    s.apply(0, &Command::SetWorkCenter { building: barrack, center: at(40, 80) }).unwrap();
    assert!(s.apply(0, &Command::Promote { arm: Arm::Swordsman }).is_err());
    s.players[0].mana.add(10);
    s.apply(0, &Command::Promote { arm: Arm::Swordsman }).unwrap();
    assert_eq!(s.players[0].mana.amount, 10, "it costs nothing");
    s.with(|w| goods(w, at(60, 62), Good::Sword, 1));
    assert!(run_until(&mut s, 120, |s| count(s, 0, MovableKind::Swordsman2) == 1));
    run(&mut s, 20);
    let new = s.movables.iter().find(|m| m.kind == MovableKind::Swordsman2).unwrap();
    assert!(new.pos.distance(at(40, 80)) <= 3, "{:?}", new.pos);
    assert_eq!(count(&s, 0, Swordsman1), 3, "those who are there stay as they are");
    check(&mut s);
}

#[test]
fn saving_in_a_battle_changes_nothing() {
    let (mut s, [_, tower]) = two_towers();
    s.with(|w| {
        tower::station(w, tower, Bowman1);
        for (kind, y) in [(Swordsman1, 74), (Pikeman1, 76), (Bowman1, 78)] {
            people(w, 0, kind, 10, at(85, y));
            people(w, 1, kind, 8, at(110, y));
        }
        let ids = w.s.movables.ids();
        w.apply(0, &Command::Move { movables: ids, to: at(112, 66) }).unwrap();
    });
    for part in 0..40 {
        let mut loaded = State::load(&s.save()).unwrap();
        assert_eq!(loaded.hash(), s.hash(), "part {part}");
        run(&mut s, 3);
        run(&mut loaded, 3);
        assert_eq!(loaded.hash(), s.hash(), "part {part}");
        s = loaded;
        check(&mut s);
        check_garrisons(&s);
    }
    let kills: u32 = s.players.iter().map(|p| p.statistics.kills).sum();
    assert!(kills > 10, "{kills}");
}

#[test]
fn an_army_finds_its_way_together() {
    // a wall of snow with a gap in the south
    let mut s = meadow(|p| {
        let landscape = match (p.x, p.y) {
            (80, ..130) => Landscape::Snow,
            (79 | 81, ..131) => Landscape::SnowBorder,
            _ => Landscape::Mountain,
        };
        Tile { landscape, ..Default::default() }
    });
    let ids = s.with(|w| people(w, 0, Swordsman1, 100, at(20, 40))).unwrap();
    let to = at(140, 40);
    s.apply(0, &Command::Move { movables: ids.clone(), to }).unwrap();
    run(&mut s, 5);
    assert_eq!(s.war.routes.len(), 1);
    let there = |s: &State| ids.iter().all(|&id| s.movables.get(id).unwrap().pos.distance(to) <= 20);
    let mut copy = State::load(&s.save()).unwrap();
    run(&mut s, 60);
    run(&mut copy, 60);
    assert_eq!(copy.hash(), s.hash());
    // about 230 steps of almost half a second
    assert!(run_until(&mut s, 80, there));
    check(&mut s);
    // where there is no way, nobody looks for long
    s.with(|w| (0..160).for_each(|y| w.g.set_blocked(at(100, y), true, true)));
    let alone = vec![ids[0]];
    s.apply(0, &Command::Move { movables: alone, to: at(20, 20) }).unwrap();
    run(&mut s, 5);
    assert!(there(&s));
}

// --- for the random games ---

/// What a war brought so far.
#[derive(Debug, Default)]
pub(super) struct Report {
    orders: usize,
    conquered: usize,
    spells: usize,
    failed: usize,
    finished: usize,
}

/// Everybody gets a barrack with weapons, more carriers, some soldiers,
/// priests and mana.
pub(super) fn arm(s: &mut State) -> Report {
    s.options.treaties = true;
    s.with(|w| {
        for player in 0..w.s.players.len() as u8 {
            let start = w.s.players[player as usize].start;
            w.s.players[player as usize].mana.add(500);
            let place = crate::geo::rings(start, 0, 40).find(|&p| w.can_build(player, BuildingKind::Barrack, p));
            // with other numbers there may be too little land
            assert!(place.is_some() || !w.s.numbers.changes().is_empty(), "room for a barrack");
            place.map(|p| w.add_building(player, BuildingKind::Barrack, p, true).unwrap());
            let people = w.s.players[player as usize].people;
            for good in people.weapons().into_iter().flat_map(|g| [g; 8]) {
                w.drop_good_near(start.plus((0, 14)), good);
            }
            let kinds = [MovableKind::Mage, Bowman1, Pikeman1, MovableKind::Bowman3, Swordsman3, MovableKind::Thief];
            for kind in [Bearer; 30].into_iter().chain(kinds.into_iter().cycle().take(18)) {
                let free = |q: &Pos| w.g.standing(*q) == Standing::Nobody && !w.g.is_blocked(*q);
                let p = crate::geo::rings(start.plus((3, 12)), 0, 30).find(free).unwrap();
                w.add_movable(people.own(kind), player, p);
            }
        }
    });
    Report::default()
}

impl Report {
    /// One random order of each player, once a second.
    pub fn turn(&mut self, s: &mut State, rng: &mut crate::rng::Rng) {
        for player in 0..2 {
            let command = random_command(s, player, rng);
            self.orders += usize::from(s.apply(player, &command).is_ok());
        }
        self.read(s);
    }

    fn read(&mut self, s: &mut State) {
        for notice in s.take_notices() {
            match notice {
                Notice::TowerConquered { .. } => self.conquered += 1,
                Notice::SpellCast { .. } => self.spells += 1,
                Notice::CastFailed { .. } => self.failed += 1,
                Notice::BuildingFinished { .. } => self.finished += 1,
                _ => {}
            }
        }
        check_garrisons(s);
    }

    /// Everybody who could fight is gone, except for those in the towers.
    pub fn end(mut self, s: &mut State) {
        self.read(s);
        let players = [0, 1].map(|p| &s.players[p].statistics);
        println!("  {self:?}, killed {:?}, recruited {:?}", players.map(|p| p.kills), players.map(|p| p.soldiers));
        assert!(self.orders > 100 && self.spells > 0 && players.iter().any(|p| p.kills > 0));
        s.with(|w| {
            for id in w.s.movables.ids::<MovableId>() {
                if w.s.movables.get(id).is_some_and(|m| m.kind.is_soldier() && m.visible) {
                    w.kill(id);
                }
            }
        });
        check_garrisons(s);
    }
}

fn random_command(s: &State, player: u8, rng: &mut crate::rng::Rng) -> Command {
    fn any<T: Copy>(rng: &mut crate::rng::Rng, list: &[T]) -> T {
        list[rng.below(list.len() as u32) as usize]
    }
    let start = s.players[rng.below(2) as usize].start;
    let to = start.plus((rng.range(-20, 20), rng.range(-20, 20)));
    let ids = |fits: fn(MovableKind) -> bool| -> Vec<MovableId> {
        s.movables.iter().filter(|m| m.player == player && fits(m.kind)).map(|m| m.id).collect()
    };
    let movables: Vec<MovableId> = ids(MovableKind::is_soldier).into_iter().filter(|_| rng.chance(1, 4)).collect();
    // now and then somebody or something that is not there
    let mut mages = ids(|k| k == MovableKind::Mage);
    mages.push(MovableId(100_000));
    let mut towers: Vec<BuildingId> = s.buildings.iter().filter(|b| b.kind.is_military()).map(|b| b.id).collect();
    towers.push(BuildingId(1));
    let building = any(rng, &towers);
    let arm = any(rng, &[Arm::Swordsman, Arm::Pikeman, Arm::Bowman]);
    match rng.below(21) {
        // mostly war
        20 => Command::SetAlly { player: 1 - player, on: rng.chance(1, 4) },
        0..4 => {
            Command::MoveAs { movables, to, mode: any(rng, &[Mode::Attack, Mode::Walk, Mode::Patrol, Mode::Stand]) }
        }
        4 => Command::MoveFurther { movables, to },
        5 | 6 => Command::FillTower { building },
        7 => Command::EmptyTower { building },
        8..11 => Command::CallSoldier { building, arm },
        11 | 12 => Command::DismissSoldier { building, arm },
        13 => Command::Promote { arm },
        _ => {
            let people = s.players[player as usize].people;
            let known: Vec<Spell> = Spell::ALL.iter().copied().filter(|s| s.is_known_to(people)).collect();
            Command::Cast { mage: any(rng, &mages), spell: any(rng, &known), at: to }
        }
    }
}

#[test]
fn random_wars_1() {
    (10_000..10_003).for_each(chaos);
}

#[test]
fn random_wars_2() {
    (10_003..10_006).for_each(chaos);
}

/// Many more of them, for changes in the rules.
#[test]
#[ignore = "takes long"]
fn random_wars_many() {
    std::thread::scope(|s| {
        for part in 0..8 {
            s.spawn(move || (0..25).for_each(|i| chaos(11_000 + 8 * i + part)));
        }
    });
}

#[test]
fn soldiers_come_by_order() {
    let mut s = village();
    s.with(|w| {
        people(w, 0, Bearer, 8, at(50, 62));
        w.add_building(0, BuildingKind::Barrack, at(40, 65), true).unwrap();
        goods(w, at(60, 62), Good::Sword, 3);
        goods(w, at(61, 62), Good::Bow, 2);
    });
    let arms = |s: &State| [Swordsman1, Bowman1].map(|k| count(s, 0, k));
    let before = arms(&s);
    let more = |s: &State| [0, 1].map(|i| arms(s)[i] - before[i]);
    let order = |arm, count| Command::OrderSoldiers { arm, count };
    s.apply(0, &Command::SetRecruiting { automatic: false }).unwrap();
    assert_eq!(s.apply(0, &order(Arm::Bowman, 100)), Err(CommandError::BadValue));
    run(&mut s, 90);
    assert_eq!(more(&s), [0, 0], "nobody was ordered");
    // two of three swords; the carrier who is on the way when a save is made comes, too
    s.apply(0, &order(Arm::Swordsman, 2)).unwrap();
    run(&mut s, 2);
    s = State::load(&s.save()).unwrap();
    assert!(run_until(&mut s, 60, |s| more(s) == [2, 0]), "{:?}", more(&s));
    run(&mut s, 60);
    assert_eq!((more(&s), s.players[0].recruits.ordered), ([2, 0], [0; 3]));
    // an order that is taken back in time
    s.apply(0, &order(Arm::Bowman, 2)).unwrap();
    s.apply(0, &order(Arm::Bowman, 0)).unwrap();
    run(&mut s, 60);
    assert_eq!(more(&s), [2, 0]);
    // for more than there are weapons: they come when the weapons do
    s.apply(0, &order(Arm::Swordsman, 3)).unwrap();
    assert!(run_until(&mut s, 60, |s| more(s) == [3, 0]));
    s.with(|w| goods(w, at(60, 62), Good::Sword, 1));
    assert!(run_until(&mut s, 90, |s| more(s) == [4, 0]));
    assert_eq!(s.players[0].recruits.ordered, [1, 0, 0]);
    // everybody again
    s.apply(0, &Command::SetRecruiting { automatic: true }).unwrap();
    assert!(run_until(&mut s, 60, |s| more(s) == [4, 2]), "{:?}", more(&s));
    let is_bearer = |m: &&crate::movable::Movable| crate::movable::bearer::enlists(m).is_some();
    assert_eq!(s.movables.iter().filter(is_bearer).count(), 0);
    check(&mut s);
}

/// Soldiers of allies stand next to each other in peace; when the alliance
/// ends they fight, and when it is made again they stop.
#[test]
fn alliances_are_made_and_ended() {
    let ally = |player, on| Command::SetAlly { player, on };
    let mut s = meadow(|_| Tile::default());
    assert!(s.apply(0, &ally(1, true)).is_err(), "not in this match");
    s.options.treaties = true;
    let refused = [ally(0, true), ally(1, false), ally(7, true)];
    assert!(refused.iter().all(|c| s.apply(0, c).is_err()));
    s.with(|w| {
        people(w, 0, Swordsman3, 10, at(60, 60));
        people(w, 1, Swordsman1, 10, at(80, 64));
    });
    s.apply(0, &ally(1, true)).unwrap();
    assert!(s.apply(0, &ally(1, true)).is_err(), "once is enough");
    assert!(!s.read().unwrap().same_team(0, 1));
    s.apply(1, &ally(0, true)).unwrap();
    assert!(s.read().unwrap().same_team(0, 1) && s.read().unwrap().same_team(1, 0));
    run(&mut s, 60);
    let left = |s: &State| (count(s, 0, Swordsman3), count(s, 1, Swordsman1));
    assert_eq!(left(&s), (10, 10));
    // they share what they see
    assert_eq!(s.read().unwrap().view(0, at(90, 66)), View::Visible);
    let news: Vec<_> = s.take_notices();
    let expected = [
        Notice::AllianceOffered { player: 1, by: 0 },
        Notice::AllianceMade { player: 0, with: 1 },
        Notice::AllianceMade { player: 1, with: 0 },
    ];
    assert_eq!(news, expected);
    s = State::load(&s.save()).unwrap();
    s.apply(1, &ally(0, false)).unwrap();
    assert!(run_until(&mut s, 60, |s| left(s).1 < 8), "{:?}", left(&s));
    s.apply(1, &ally(0, true)).unwrap();
    s.apply(0, &ally(1, true)).unwrap();
    let now = left(&s);
    run(&mut s, 30);
    assert_eq!(left(&s), now, "peace");
    assert!(s.movables.iter().all(|m| !is_alert(&s, m.id)));
    check(&mut s);
}

/// The allies of an ally are no allies, and a team can break up.
#[test]
fn an_alliance_is_between_two() {
    let players = [0, 0, 1, 2].map(|team| Player::new(People::Roman, team)).to_vec();
    let options = Options { players_lose: false, treaties: true, ..Default::default() };
    let mut s = State::new(S3Ground::new(SIZE, SIZE, 1, |_| Tile::default()), players, options, 7);
    let friends = |s: &State| {
        let r = s.read().unwrap();
        let pairs = (0..4).flat_map(|a| (a + 1..4).map(move |b| (a, b)));
        pairs.filter(|&(a, b)| r.same_team(a, b)).collect::<Vec<_>>()
    };
    assert_eq!(friends(&s), [(0, 1)]);
    let mut ally = |a: u8, b: u8, on| s.apply(a, &Command::SetAlly { player: b, on }).unwrap();
    ally(1, 2, true);
    ally(2, 1, true);
    ally(3, 2, true);
    ally(3, 2, false);
    ally(2, 3, true);
    assert_eq!(friends(&s), [(0, 1), (1, 2)]);
    // 3 is out: 0 and 2 are still enemies, so nobody has won
    s.players[3].lost = true;
    run(&mut s, 3);
    assert!(s.players.iter().all(|p| !p.won));
    s.apply(0, &Command::SetAlly { player: 1, on: false }).unwrap();
    s.apply(0, &Command::SetAlly { player: 2, on: true }).unwrap();
    s.apply(2, &Command::SetAlly { player: 0, on: true }).unwrap();
    assert_eq!(friends(&s), [(0, 2), (1, 2)]);
    s.players[1].lost = true;
    run(&mut s, 3);
    assert_eq!(s.players.iter().map(|p| p.won).collect::<Vec<_>>(), [true, false, true, false]);
}

/// Strength, health and people of a house as the host wants them; nothing for the others.
#[test]
fn a_handicap() {
    let hardcore = wusel_players::Handicap::HARDCORE;
    let mut s = meadow(|_| Tile::default());
    let [me, other] = s.with(|w| [0, 1].map(|p| people(w, p, Swordsman1, 1, at(60, 40 + 40 * i32::from(p)))[0])).unwrap();
    let of = |s: &State| {
        let numbers = |player: u8| {
            let r = s.read().unwrap();
            let id = if player == 0 { me } else { other };
            (r.combat_strength(player, true), s.movables.get(id).unwrap().health, s.residents(player, s.players[usize::from(player)].people, BuildingKind::MediumResidence))
        };
        [0, 1].map(numbers)
    };
    let before = of(&s);
    s.set_handicap(0, hardcore);
    let after = of(&s);
    assert_eq!(after[1], before[1], "the others have none");
    assert_eq!(after[0].0, before[0].0 + 100);
    assert_eq!(after[0].1, before[0].1 / HEALTH_UNIT * 120 / 100 * HEALTH_UNIT);
    assert_eq!(after[0].2, (u32::from(before[0].2) * 130 / 100) as u8);
    // a wounded one is healed up to there, and new ones have it at once
    let new = s.with(|w| people(w, 0, Swordsman1, 1, at(30, 30))[0]).unwrap();
    assert_eq!(s.movables.get(new).unwrap().health, after[0].1);
    // it is part of the state and of the savegame
    let again = State::load(&s.save()).unwrap();
    assert_eq!((again.players[0].handicap(), of(&again)), (hardcore, after));
    s.set_handicap(0, wusel_players::Handicap::NONE);
    assert_eq!(of(&s), before);
}

/// A tower that was emptied and torn down protects its land no longer: pioneers take it.
#[test]
fn a_demolished_tower_protects_nothing() {
    for demolish in [false, true] {
        let (mut s, [_, tower]) = two_towers();
        s.with(|w| {
            tower::station(w, tower, Bowman1).unwrap();
        });
        let there = at(104, 60);
        assert_eq!(s.with(|w| w.owner(there)), Some(Some(1)));
        s.apply(1, &Command::EmptyTower { building: tower }).unwrap();
        run(&mut s, 10);
        if demolish {
            s.apply(1, &Command::DestroyBuilding { building: tower }).unwrap();
            run(&mut s, 5);
            check_garrisons(&s);
        }
        // (whoever came out of it would fight)
        let out: Vec<_> = s.movables.iter().filter(|m| m.player == 1 && m.visible).map(|m| m.id).collect();
        assert_eq!(out.len(), if demolish { 2 } else { 1 });
        let ids = s
            .with(|w| {
                out.into_iter().for_each(|id| w.vanish(id));
                people(w, 0, MovableKind::Pioneer, 2, at(90, 60))
            })
            .unwrap();
        s.apply(0, &Command::Work { movables: ids, at: Some(there) }).unwrap();
        run(&mut s, 60);
        let taken = s.with(|w| crate::geo::rings(there, 0, 2).filter(|&p| w.owner(p) == Some(0)).count()).unwrap();
        assert_eq!(taken > 0, demolish, "{taken}");
        check(&mut s);
    }
}
