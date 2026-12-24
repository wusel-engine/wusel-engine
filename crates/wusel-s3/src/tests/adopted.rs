// SPDX-License-Identifier: GPL-3.0-or-later

//! What the peoples of The Settlers IV have of their own: fighters, machines and miracles. Their
//! trades are in `trades`, their halls in `siege`.

use super::*;
use crate::ground::Ground;
use crate::kinds::{HEALTH_UNIT, MAX_RESOURCE};
use crate::magic::{Influence, Spell};
use crate::movable::machine;
use crate::movable::units::{self, Mode};
use crate::war::Hit;
use MovableKind::*;

fn health(s: &State, id: MovableId) -> i32 {
    s.movables.get(id).map_or(0, |m| m.health / HEALTH_UNIT)
}

fn has(s: &State, id: MovableId, influence: Influence) -> bool {
    s.movables.get(id).is_some_and(|m| m.influences.has(influence, s.now))
}

fn add(s: &mut State, player: u8, kind: MovableKind, p: Pos) -> MovableId {
    s.with(|w| w.add_movable(kind, player, p)).unwrap()
}

/// Somebody who only stands there.
fn guard(s: &mut State, player: u8, kind: MovableKind, p: Pos) -> MovableId {
    let id = add(s, player, kind, p);
    s.with(|w| units::send_as(w, id, p, Mode::Stand));
    id
}

fn door(s: &State, id: BuildingId) -> i32 {
    match &s.buildings.get(id).unwrap().part {
        Part::Tower(t) => t.door,
        part => panic!("{part:?}"),
    }
}

/// A priest of player 0, who has a lot of mana, does it at once.
fn cast(s: &mut State, people: People, spell: Spell, to: Pos) {
    s.players[0].people = people;
    s.players[0].mana.add(1000);
    let mage = add(s, 0, Mage, to.plus((-6, -6)));
    s.take_notices();
    s.apply(0, &Command::Cast { mage, spell, at: to }).unwrap();
    let done = |n: &Notice| matches!(n, Notice::SpellCast { player: 0, spell: x, .. } if *x == spell);
    assert!(run_until(s, 60, |s| s.notices.iter().any(done)), "{spell:?}");
    check(s);
}

// --- fighters ---

#[test]
fn axes_are_strong_against_doors() {
    let hurt = |kind: MovableKind| {
        let mut s = meadow(|_| Tile::default());
        let tower = s.with(|w| settle(w, 1, at(60, 60))).unwrap();
        let by = add(&mut s, 0, kind, at(80, 60));
        let before = door(&s, tower);
        s.with(|w| tower::hit(w, tower, Hit { strength: 8 * HEALTH_UNIT, magic: 100, player: 0, from: at(80, 60), by: Some(by) }));
        before - door(&s, tower)
    };
    assert_eq!(hurt(AxeWarrior1), 2 * hurt(Swordsman1));
}

#[test]
fn darts_stun() {
    let mut s = meadow(|_| Tile::default());
    s.with(|w| people(w, 0, Blowgunner3, 4, at(60, 60)));
    let enemy = guard(&mut s, 1, Swordsman3, at(70, 60));
    assert!(run_until(&mut s, 20, |s| has(s, enemy, Influence::Frozen)));
    let time = s.numbers.person(Blowgunner3).stun_time;
    assert!(s.movables.get(enemy).unwrap().influences.left(Influence::Frozen, s.now) <= time);
    assert!(run_until(&mut s, 60, |s| s.movables.get(enemy).is_none()));
    check(&mut s);
}

#[test]
fn stones_hurt_those_beside() {
    let mut s = meadow(|_| Tile::default());
    let them = [(1, 80), (1, 81), (1, 83), (0, 40), (0, 41)].map(|(p, x)| guard(&mut s, p, Swordsman1, at(x, 60)));
    let usual = health(&s, them[0]);
    let strength = 20 * HEALTH_UNIT;
    for x in [80, 40] {
        let hit = Hit { strength, magic: 100, player: 0, from: at(x - 10, 60), by: None };
        s.with(|w| w.shoot(at(x, 60), hit, BackpackCatapultist1));
    }
    run(&mut s, 3);
    let splash = s.numbers.person(BackpackCatapultist1).splash;
    let left = them.map(|id| health(&s, id));
    assert_eq!(left, [usual - 20, usual - 20 * splash / 100, usual, usual, usual]);
}

#[test]
fn medics_heal_friends_beside_them() {
    let mut s = meadow(|_| Tile::default());
    let [near, far, enemy] = [(0, 62), (0, 90), (1, 120)].map(|(p, x)| guard(&mut s, p, Swordsman1, at(x, 60)));
    let whole = health(&s, near);
    for id in [near, far, enemy] {
        let player = u8::from(id != enemy);
        s.with(|w| w.hit_movable(id, Hit { strength: 50 * HEALTH_UNIT, magic: 100, player, from: at(0, 0), by: None }));
    }
    guard(&mut s, 0, Medic1, at(60, 60));
    run(&mut s, 3);
    let some = health(&s, near);
    assert!((whole - 50 + 1..whole).contains(&some), "{some} of {whole}");
    assert!(run_until(&mut s, 30, |s| health(s, near) == whole));
    assert_eq!((health(&s, far), health(&s, enemy)), (whole - 50, whole - 50));
    run(&mut s, 10);
    assert_eq!(health(&s, near), whole, "nobody gets more than they had");
}

/// Eight of each with eight swordsmen against as many pikemen with theirs: nobody is hopeless, not
/// even those who shoot, though they have more use in a whole army. (The balance itself is measured
/// with the example `duel`, in the mix that computer players make.)
#[test]
fn special_fighters_can_fight() {
    for kind in [AxeWarrior1, Blowgunner1, BackpackCatapultist1, Medic1] {
        let mut s = meadow(|_| Tile::default());
        s.with(|w| {
            for (player, x) in [(0, 50), (1, 78)] {
                people(w, player, if player == 0 { kind } else { Pikeman1 }, 8, at(x, 60));
                people(w, player, Swordsman1, 8, at(x, 72));
            }
        });
        run(&mut s, 180);
        let count = |player| s.movables.iter().filter(|m| m.player == player).count();
        println!("{kind:?}: {} left, {} of those with pikemen", count(0), count(1));
        assert!(s.players[0].statistics.kills >= 4, "{kind:?}: {}", s.players[0].statistics.kills);
        check(&mut s);
    }
}

// --- machines ---

#[test]
fn their_machines_break_towers() {
    for people in [People::Viking, People::Mayan, People::Trojan, People::RomanFour] {
        let kind = MovableKind::machine_of(people);
        let (mut broken, mut used) = (0, 0);
        for seed in 0..12 {
            let mut s = meadow(|_| Tile::default());
            s.rng = crate::rng::Rng::new(seed);
            s.players[0].people = people;
            s.players[0].mana.add(100);
            let mana = s.players[0].mana.amount;
            let id = add(&mut s, 0, kind, at(40, 60));
            s.with(|w| machine::fill(w, id));
            let tower = s.with(|w| settle(w, 1, at(100, 60))).unwrap();
            let load = s.movables.get(id).unwrap().ammo();
            s.apply(0, &Command::Move { movables: vec![id], to: at(100, 60) }).unwrap();
            let is_empty = |s: &State| s.movables.get(id).unwrap().ammo() == Some(0) && s.war.shots.is_empty();
            run_until(&mut s, 150, |s| s.buildings.get(tower).is_none() || is_empty(s));
            broken += u32::from(s.buildings.get(tower).is_none());
            used += match (load, s.movables.get(id).unwrap().ammo()) {
                (Some(load), Some(left)) if kind != ThorsHammer => u32::from(load - left),
                _ => (mana - s.players[0].mana.amount) / s.numbers.machine(people).mana.max(1),
            };
            check(&mut s);
        }
        println!("{kind:?}: {broken} of 12 towers with {used} shots");
        assert!(broken >= 3, "{kind:?}: {broken}");
    }
}

#[test]
fn thors_hammer_needs_mana() {
    let mut s = meadow(|_| Tile::default());
    s.players[0].people = People::Viking;
    let id = add(&mut s, 0, ThorsHammer, at(80, 60));
    let tower = s.with(|w| settle(w, 1, at(100, 60))).unwrap();
    let sound = |s: &State| s.buildings.get(tower).map_or(0, |b| b.soundness(&s.numbers));
    let blow = |s: &mut State| s.apply(0, &Command::Move { movables: vec![id], to: at(100, 60) }).unwrap();
    blow(&mut s);
    // (not so long that it stands too near)
    run(&mut s, 3);
    assert_eq!(sound(&s), 1000);
    s.players[0].mana.add(s.numbers.machine(People::Viking).mana);
    blow(&mut s);
    assert!(run_until(&mut s, 60, |s| sound(s) < 1000));
    assert_eq!(s.players[0].mana.amount, 0);
}

// --- miracles ---

#[test]
fn bloodlust_and_fear() {
    let mut s = meadow(|_| Tile::default());
    let [axe, bow] = [AxeWarrior1, Bowman1].map(|k| guard(&mut s, 0, k, at(if k == Bowman1 { 62 } else { 60 }, 60)));
    let enemy = guard(&mut s, 1, Swordsman3, at(110, 100));
    let strength = |s: &mut State| s.with(|w| w.hit_strength(&w.s.movables.get(axe).unwrap().clone())).unwrap();
    let before = strength(&mut s);
    cast(&mut s, People::Viking, Spell::Bloodlust, at(60, 62));
    assert!(has(&s, axe, Influence::Bloodlust) && !has(&s, bow, Influence::Bloodlust));
    assert!(strength(&mut s) > before);
    cast(&mut s, People::Viking, Spell::Fear, at(110, 98));
    assert!(has(&s, enemy, Influence::Afraid) && !has(&s, axe, Influence::Afraid));
    // whoever is afraid does not fight
    let victim = guard(&mut s, 0, Bearer, at(111, 101));
    let whole = health(&s, victim);
    run(&mut s, 5);
    assert_eq!(health(&s, victim), whole);
}

#[test]
fn thor_strikes_a_building() {
    let mut s = meadow(|_| Tile::default());
    let [own, foreign] = s.with(|w| [settle(w, 0, at(40, 60)), settle(w, 1, at(100, 60))]).unwrap();
    let sound = |s: &State, id| s.buildings.get(id).map_or(0, |b| b.soundness(&s.numbers));
    cast(&mut s, People::Viking, Spell::WrathOfThor, at(98, 62));
    assert!(sound(&s, foreign) < 1000);
    assert_eq!(sound(&s, own), 1000);
}

#[test]
fn heaven_punishes() {
    for (people, spell, archers) in [(People::Mayan, Spell::PunishBowmen, true), (People::RomanFour, Spell::Lightning, false)] {
        let mut s = meadow(|_| Tile::default());
        let kinds = [(1, Bowman3), (1, Swordsman3), (1, Bearer), (0, Bowman3)];
        let them: Vec<_> = (0..).zip(kinds).map(|(i, (p, k))| guard(&mut s, p, k, at(80 + 2 * i, 60))).collect();
        let before: Vec<_> = them.iter().map(|&id| health(&s, id)).collect();
        cast(&mut s, people, spell, at(83, 60));
        // (at that moment, before somebody shoots back)
        let hurt: Vec<_> = them.iter().zip(before).map(|(&id, b)| health(&s, id) < b).collect();
        assert_eq!(hurt[..3], [true, !archers, false], "{spell:?}");
    }
}

#[test]
fn soldiers_become_better_ones() {
    let mut s = meadow(|_| Tile::default());
    let kinds = [(0, Swordsman1), (0, Blowgunner2), (0, Bowman3), (0, Bearer), (1, Swordsman1)];
    let them: Vec<_> = (0..).zip(kinds).map(|(i, (p, k))| guard(&mut s, p, k, at(if p == 1 { 120 } else { 60 + 2 * i }, 60))).collect();
    cast(&mut s, People::Mayan, Spell::RaiseRank, at(63, 60));
    let now: Vec<_> = them.iter().map(|&id| s.movables.get(id).unwrap().kind).collect();
    assert_eq!(now, [Swordsman2, Blowgunner3, Bowman3, Bearer, Swordsman1]);
    assert_eq!(health(&s, them[0]), Swordsman2.health() / HEALTH_UNIT);
}

#[test]
fn doors_hold_longer_and_mines_have_food() {
    let mut s = meadow(|p| {
        let landscape = if p.x > 90 { Landscape::Mountain } else { Landscape::Grass };
        Tile { landscape, resource: if p.x > 90 { Resource::Coal } else { Resource::Nothing }, amount: 40, height: 0 }
    });
    let tower = s.with(|w| settle(w, 0, at(78, 60))).unwrap();
    let whole = door(&s, tower);
    cast(&mut s, People::Trojan, Spell::FortifyDoors, at(78, 64));
    let more = s.numbers.spell(Spell::FortifyDoors).percent as i32;
    assert_eq!(door(&s, tower), whole / 100 * (100 + more));
    // it stays so when nobody attacks
    run(&mut s, 60);
    assert!(door(&s, tower) > whole);

    let mine = s.with(|w| w.add_building(0, BuildingKind::CoalMine, at(100, 60), true)).unwrap().unwrap();
    let eats = |s: &mut State| s.with(|w| crate::building::mine::eat(w, mine)).unwrap();
    // (the miner brings something along)
    let meals = (0..100).take_while(|_| eats(&mut s)).count();
    assert!(meals < 100, "nobody works without food");
    cast(&mut s, People::Trojan, Spell::RestockMines, at(100, 64));
    assert!(eats(&mut s));
}

#[test]
fn nobody_sees_the_invisible() {
    let mut s = meadow(|_| Tile::default());
    let own = guard(&mut s, 0, Geologist, at(60, 60));
    let soldier = guard(&mut s, 0, Swordsman1, at(62, 60));
    cast(&mut s, People::Trojan, Spell::Invisibility, at(62, 60));
    assert!(has(&s, soldier, Influence::Invisible) && !has(&s, own, Influence::Invisible));
    let whole = health(&s, soldier);
    s.with(|w| people(w, 1, Bowman1, 3, at(72, 60)));
    run(&mut s, 6);
    assert_eq!(health(&s, soldier), whole);
    assert!(health(&s, own) < 100, "the others are attacked");
}

#[test]
fn the_peaceful_become_pioneers() {
    let mut s = meadow(|_| Tile::default());
    let kinds = [(1, Swordsman1), (1, Bowman2), (0, Swordsman1), (1, Bearer)];
    let them: Vec<_> = (0..).zip(kinds).map(|(i, (p, k))| guard(&mut s, p, k, at(80 + 2 * i, 60))).collect();
    cast(&mut s, People::Trojan, Spell::Pacify, at(83, 60));
    let now: Vec<_> = them.iter().map(|&id| s.movables.get(id).unwrap()).map(|m| (m.player, m.kind)).collect();
    assert_eq!(now, [(1, Pioneer), (1, Pioneer), (0, Swordsman1), (1, Bearer)]);
}

#[test]
fn mountains_hold_more() {
    let mut s = meadow(|p| {
        let landscape = if p.x > 90 { Landscape::Mountain } else { Landscape::Grass };
        Tile { landscape, resource: if p.x > 100 { Resource::IronOre } else { Resource::Nothing }, amount: 40, height: 0 }
    });
    let resource = |s: &State, x| s.land().unwrap().resource(at(x, 60));
    cast(&mut s, People::RomanFour, Spell::MoreResources, at(103, 60));
    let more = s.numbers.spell(Spell::MoreResources).percent;
    assert_eq!(resource(&s, 103), (Resource::IronOre, (40 * (100 + more) / 100 + 1).min(MAX_RESOURCE as u32) as u8));
    assert_eq!(resource(&s, 99).0, Resource::Nothing);
    assert_eq!(resource(&s, 125), (Resource::IronOre, 40), "too far");
}

/// Gifts of the own weapon, not of a spear that nobody can use.
#[test]
fn gifts_are_of_use() {
    let mut spears = 0;
    for seed in 0..40 {
        let mut s = meadow(|_| Tile::default());
        s.rng = crate::rng::Rng::new(seed);
        cast(&mut s, People::Viking, Spell::Gifts, at(80, 60));
        run(&mut s, 5);
        s.with(|w| {
            let (width, height) = w.g.size();
            for p in (0..height).flat_map(|y| (0..width).map(move |x| at(x, y))) {
                spears += u32::from(w.stack_size(p, Good::Spear));
            }
        });
    }
    assert_eq!(spears, 0);
}
