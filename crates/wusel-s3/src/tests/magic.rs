// SPDX-License-Identifier: GPL-3.0-or-later

//! Temples, priests and what their spells do.

use super::war::check_garrisons;
use super::*;
use crate::ground::Ground;
use crate::kinds::MAX_RESOURCE;
use crate::land::{NatureKind, Stage};
use crate::magic::{Influence, Spell};
use crate::movable::soldier::Duty;
use crate::objects::{Effect, Object};
use MovableKind::{Bearer, Bowman1, Forester, Geologist, Mage, Pikeman1, Pioneer, Swordsman1, Thief};

/// Player 0 has a priest at `p` and a lot of mana.
fn priest(s: &mut State, p: Pos) -> MovableId {
    s.players[0].mana.add(1000);
    s.with(|w| w.add_movable(Mage, 0, p)).unwrap()
}

fn order(s: &mut State, mage: MovableId, spell: Spell, at: Pos) -> Result<(), CommandError> {
    let people = People::ALL.iter().copied().find(|&p| spell.is_known_to(p)).unwrap();
    s.players[0].people = people;
    s.apply(0, &Command::Cast { mage, spell, at })
}

fn was_cast(s: &State, spell: Spell) -> bool {
    s.notices.iter().any(|n| matches!(n, Notice::SpellCast { player: 0, spell: x, .. } if *x == spell))
}

/// Casts the spell and stops at that moment.
fn cast(s: &mut State, mage: MovableId, spell: Spell, at: Pos) {
    s.take_notices();
    let mana = s.players[0].mana.clone();
    order(s, mage, spell, at).unwrap();
    assert!(run_until(s, 60, |s| was_cast(s, spell)), "{spell:?}");
    assert_eq!(s.players[0].mana.amount, mana.amount - mana.price(spell, s.numbers()));
    assert!(s.players[0].mana.price(spell, s.numbers()) > mana.price(spell, s.numbers()));
    check(s);
}

fn landscape(s: &State, p: Pos) -> Landscape {
    s.land().unwrap().landscape(p)
}

fn nature(s: &State, kind: NatureKind) -> Vec<Pos> {
    s.land().unwrap().all_nature().filter(|(_, n)| n.kind == kind).map(|(p, _)| p).collect()
}

fn kind_of(s: &State, id: MovableId) -> (u8, MovableKind) {
    let m = s.movables.get(id).unwrap();
    (m.player, m.kind)
}

fn stacks(s: &mut State, good: Good) -> Vec<(Pos, u8)> {
    s.with(|w| {
        let (width, height) = w.g.size();
        let places = (0..height).flat_map(|y| (0..width).map(move |x| at(x, y)));
        places.map(|p| (p, w.stack_size(p, good))).filter(|x| x.1 > 0).collect()
    })
    .unwrap()
}

fn amount(s: &mut State, good: Good) -> u32 {
    stacks(s, good).iter().map(|x| x.1 as u32).sum()
}

// --- temples ---

#[test]
fn gifts_become_mana() {
    let mut s = village();
    let temple = s
        .with(|w| {
            goods(w, at(60, 60), Good::Wine, 3);
            people(w, 0, Bearer, 5, at(55, 62));
            w.add_building(0, BuildingKind::Temple, at(45, 66), true).unwrap()
        })
        .unwrap();
    run(&mut s, 5);
    assert_eq!(s.players[0].mana.amount, 0);
    assert!(run_until(&mut s, 60, |s| s.players[0].mana.amount == 1));
    let first = s.now;
    assert!(run_until(&mut s, 60, |s| s.players[0].mana.amount == 2));
    assert_eq!(s.now - first, 35_700);
    run(&mut s, 60);
    assert_eq!((s.players[0].mana.amount, s.players[0].mana.made), (3, 3));
    assert_eq!(amount(&mut s, Good::Wine), 0);
    assert!(matches!(&s.buildings.get(temple).unwrap().part, Part::Temple(_)));
    // a barrel of liquor counts twice
    let two: Vec<_> = People::ALL.iter().filter(|&&p| s.numbers().offering_mana(p) == 2).collect();
    assert_eq!(two, [&People::Asian]);
    check(&mut s);
}

#[test]
fn a_big_temple_brings_priests() {
    let mut s = village();
    let big = |s: &mut State, p| s.with(|w| w.add_building(0, BuildingKind::BigTemple, p, true).unwrap()).unwrap();
    let priests = |s: &State| s.movables.iter().filter(|m| m.kind == Mage).count();
    let temple = big(&mut s, at(45, 66));
    assert_eq!(s.players[0].mana.amount, 8);
    run(&mut s, 3);
    assert_eq!(priests(&s), 1);
    assert!(s.notices.iter().any(|n| matches!(n, Notice::NewPriest { player: 0, .. })));
    let Part::Temple(t) = &s.buildings.get(temple).unwrap().part else { panic!() };
    assert_eq!(t.time_left(s.now, s.numbers()), Some(299_000));
    run(&mut s, 298);
    assert_eq!(priests(&s), 1);
    let mut s = State::load(&s.save()).unwrap();
    run(&mut s, 2);
    assert_eq!(priests(&s), 2);
    // no mana for the same stones again
    s.apply(0, &Command::DestroyBuilding { building: temple }).unwrap();
    big(&mut s, at(65, 66));
    assert_eq!(s.players[0].mana.amount, 8);
    check(&mut s);
}

// --- priests ---

#[test]
fn a_priest_must_be_close() {
    let mut s = village();
    let mage = priest(&mut s, at(60, 60));
    let there = at(95, 60);
    // others cannot do this, and not everybody knows everything
    let own = Command::Cast { mage, spell: Spell::Gifts, at: there };
    assert_eq!(s.apply(1, &own), Err(CommandError::NoMovable));
    let foreign = Command::Cast { mage, spell: Spell::SummonFish, at: there };
    assert_eq!(s.apply(0, &foreign), Err(CommandError::BadValue));
    assert_eq!(order(&mut s, mage, Spell::Gifts, at(-3, 5)), Err(CommandError::BadPlace));
    let soldier = s.with(|w| w.add_movable(Swordsman1, 0, at(66, 60))).unwrap();
    assert_eq!(order(&mut s, soldier, Spell::Gifts, there), Err(CommandError::NoMovable));

    cast(&mut s, mage, Spell::Gifts, there);
    let m = s.movables.get(mage).unwrap();
    assert_eq!((m.pos.distance(there), m.action), (s.numbers.mage_range, Action::Action1));
    // then on to the next place
    s.apply(0, &Command::MoveFurther { movables: vec![mage], to: at(100, 70) }).unwrap();
    assert!(run_until(&mut s, 60, |s| s.movables.get(mage).unwrap().pos == at(100, 70)));

    // a new order makes them forget the spell
    order(&mut s, mage, Spell::Gifts, at(60, 60)).unwrap();
    run(&mut s, 3);
    s.take_notices();
    s.apply(0, &Command::Move { movables: vec![mage], to: at(60, 60) }).unwrap();
    assert!(run_until(&mut s, 60, |s| s.movables.get(mage).unwrap().pos == at(60, 60)));
    run(&mut s, 5);
    assert!(!was_cast(&s, Spell::Gifts));

    // the mana goes to somebody else meanwhile
    order(&mut s, mage, Spell::Gifts, at(100, 60)).unwrap();
    run(&mut s, 3);
    s.players[0].mana.amount = 5;
    let failed = |s: &State| s.notices.iter().any(|n| matches!(n, Notice::CastFailed { spell: Spell::Gifts, .. }));
    assert!(run_until(&mut s, 3, failed) && s.players[0].mana.amount == 5);
    assert_eq!(order(&mut s, mage, Spell::Gifts, at(100, 60)), Err(CommandError::NoMana));
    check(&mut s);
}

#[test]
fn a_priest_casts_over_water() {
    let mut s = lakes();
    let mage = priest(&mut s, at(20, 60));
    cast(&mut s, mage, Spell::SummonFish, at(60, 60));
    assert!(s.movables.get(mage).unwrap().pos.distance(at(60, 60)) <= s.numbers.mage_range);
    // nobody gets to the other side
    order(&mut s, mage, Spell::SummonStone, at(110, 60)).unwrap();
    let failed = |s: &State| s.notices.iter().any(|n| matches!(n, Notice::CastFailed { .. }));
    assert!(run_until(&mut s, 5, failed));
    check(&mut s);
}

// --- goods ---

#[test]
fn goods_travel_by_magic() {
    let mut s = village();
    let mage = priest(&mut s, at(100, 60));
    s.with(|w| {
        for x in 0..6 {
            goods(w, at(100 + 2 * (x % 3), 62 + 2 * (x / 3)), Good::Coal, 8);
        }
    });
    cast(&mut s, mage, Spell::SendGoods, at(130, 100));
    let coal = stacks(&mut s, Good::Coal);
    let there: u32 = coal.iter().filter(|x| x.0.distance(at(130, 100)) < 5).map(|x| x.1 as u32).sum();
    assert_eq!((there, amount(&mut s, Good::Coal)), (48, 48));
    // only from the own land
    s.with(|w| goods(w, at(52, 62), Good::Iron, 4));
    cast(&mut s, mage, Spell::CallGoods, at(130, 100));
    assert_eq!(stacks(&mut s, Good::Coal), coal);
    cast(&mut s, mage, Spell::CallGoods, at(52, 62));
    let iron = stacks(&mut s, Good::Iron);
    assert_eq!((iron.len(), iron[0].1), (1, 4));
    assert!(iron[0].0.distance(s.movables.get(mage).unwrap().pos) < 5, "{iron:?}");
}

#[test]
fn goods_become_others() {
    for (spell, from, to) in [
        (Spell::RemoveGold, Good::Gold, Good::Stone),
        (Spell::Gilding, Good::Iron, Good::Gold),
        (Spell::ConvertFood, Good::Fish, Good::Meat),
        (Spell::MeltStone, Good::Stone, Good::Iron),
    ] {
        let mut s = village();
        let mage = priest(&mut s, at(60, 60));
        s.with(|w| {
            (0..6).for_each(|x| goods(w, at(58 + 2 * x, 64), from, 8));
            goods(w, at(90, 64), from, 2);
        });
        cast(&mut s, mage, spell, at(60, 60));
        assert_eq!((amount(&mut s, from), amount(&mut s, to)), (10, 40), "{spell:?}");
        assert_eq!(stacks(&mut s, to).len(), 5);
        let sparks = s.with(|w| w.objects_at(at(58, 64)).any(|o| matches!(o, Object::Effect { effect: Effect::Spell(x), .. } if *x == spell)));
        assert_eq!(sparks, Some(true));
        run(&mut s, 3);
        assert_eq!(s.with(|w| w.objects_at(at(58, 64)).count()), Some(1));
    }
}

#[test]
fn carriers_notice_that_goods_are_gone() {
    let mut s = village();
    let mage = priest(&mut s, at(60, 62));
    let house = s
        .with(|w| {
            for x in 0..8 {
                goods(w, at(56 + 2 * x, 64), Good::Stone, 4);
                goods(w, at(56 + 2 * x, 66), Good::Plank, 4);
            }
            people(w, 0, Bearer, 20, at(40, 40));
            goods(w, at(50, 64), Good::Hammer, 2);
            goods(w, at(48, 64), Good::Blade, 2);
            w.add_building(0, BuildingKind::MediumResidence, at(38, 58), false).unwrap()
        })
        .unwrap();
    // some are on the way now
    assert!(run_until(&mut s, 20, |s| s.economy.offers.iter().map(|o| o.1.promised).sum::<u16>() > 4));
    cast(&mut s, mage, Spell::MeltStone, at(60, 62));
    for _ in 0..20 {
        run(&mut s, 1);
        check(&mut s);
    }
    s.with(|w| {
        for x in 0..4 {
            goods(w, at(30 + 2 * x, 70), Good::Stone, 8);
        }
    });
    assert!(run_until(&mut s, 900, |s| s.buildings.get(house).unwrap().is_finished()));
}

#[test]
fn gifts_fall_from_the_sky() {
    let mut s = village();
    let mage = priest(&mut s, at(60, 60));
    let all = |s: &mut State| Good::droppable().iter().map(|&g| amount(s, g)).collect::<Vec<_>>();
    s.players[0].mana.add(10_000);
    let mut with_gold = 0;
    let mut kinds = std::collections::BTreeSet::new();
    for i in 0..20 {
        let before = all(&mut s);
        let p = at(60 + 8 * (i % 5), 60 + 8 * (i / 5));
        cast(&mut s, mage, Spell::Gifts, p);
        let after = all(&mut s);
        let new: Vec<(Good, u32)> =
            Good::droppable().iter().zip(after.iter().zip(&before)).filter(|x| x.1.0 > x.1.1).map(|(g, (a, b))| (*g, a - b)).collect();
        assert!((1..=4).contains(&new.len()) && (4..=32).contains(&new.iter().map(|n| n.1).sum::<u32>()), "{new:?}");
        with_gold += new.iter().filter(|n| n.0 == Good::Gold).count();
        kinds.extend(new.iter().map(|n| n.0));
    }
    // what the Romans get
    use Good::*;
    assert_eq!(kinds.into_iter().collect::<Vec<_>>(), {
        let mut all = vec![Gold, Iron, Coal, Sword, Bow, FishingRod, Scythe];
        all.sort();
        all
    });
    assert!((9..=19).contains(&with_gold), "{with_gold}");
}

// --- people ---

/// Four of player 0 and four of player 1, close to each other.
fn two_teams(s: &mut State) -> Vec<MovableId> {
    s.with(|w| {
        let kinds = [Swordsman1, Bowman1, Pikeman1, Geologist];
        let places = (0..8).map(|i| (i / 4, at(96 + 2 * (i % 4), 84 + 4 * (i / 4))));
        places.enumerate().map(|(i, (player, p))| w.add_movable(kinds[i % 4], player as u8, p)).collect()
    })
    .unwrap()
}

#[test]
fn influences_reach_the_right_ones() {
    for (spell, influence, expected) in [
        (Spell::Defeatism, Influence::Defeatism, "....xxx."),
        (Spell::IncreaseMorale, Influence::Morale, "xxx....."),
        (Spell::MotivateSwordsman, Influence::Motivated, "x......."),
        (Spell::Shield, Influence::Shielded, "xxx....."),
        (Spell::DestroyArrows, Influence::NoArrows, "xxx....."),
        (Spell::FreezeFoes, Influence::Frozen, "....xxxx"),
    ] {
        let mut s = village();
        let team = two_teams(&mut s);
        let mage = priest(&mut s, at(100, 80));
        cast(&mut s, mage, spell, at(100, 86));
        let has = |s: &State, id: &MovableId| s.movables.get(*id).is_some_and(|m| m.influences.has(influence, s.now));
        let who: String = team.iter().map(|id| if has(&s, id) { 'x' } else { '.' }).collect();
        assert_eq!(who, expected, "{spell:?}");
        // it is over after some time
        run(&mut s, 31);
        assert!(!team.iter().any(|id| has(&s, id)), "{spell:?}");
    }
}

#[test]
fn influences_change_strength() {
    let mut s = village();
    let team = two_teams(&mut s);
    s.with(|w| {
        let strength = |w: &World<'_>, i: usize| w.hit_strength(w.s.movables.get(team[i]).unwrap());
        let begin = |w: &mut World<'_>, i: usize, influence| {
            w.s.movables.get_mut(team[i]).unwrap().influences.begin(influence, 0, influence.time());
        };
        begin(w, 4, Influence::Defeatism);
        begin(w, 0, Influence::Morale);
        begin(w, 0, Influence::Motivated);
        begin(w, 1, Influence::Morale);
        // half of 10 and 5 points abroad, rounded to 5 and 3
        assert_eq!(strength(w, 4), 5000, "nobody is afraid on land without an owner");
        assert_eq!(strength(w, 0), 13_000, "twice, and a third more, rounded down");
        assert_eq!(strength(w, 1), 6000);
        // at home nobody needs more courage; there the enemy is afraid
        w.take_tiles(0, &(80..95).flat_map(|y| (90..110).map(move |x| at(x, y))).collect::<Vec<_>>());
        assert_eq!(strength(w, 1), 5000);
        assert_eq!(strength(w, 4), 2000);
    });
    // a shield keeps a third away, and pikemen feel only half of a hit
    let hurt = |s: &mut State, i: usize| {
        let before = s.movables.get(team[i]).unwrap().health;
        let hit = crate::war::Hit { strength: 31_000, magic: 100, player: 1, from: at(0, 0), by: None };
        s.with(|w| w.hit_movable(team[i], hit));
        before - s.movables.get(team[i]).unwrap().health
    };
    assert_eq!((hurt(&mut s, 0), hurt(&mut s, 2)), (31_000, 15_000));
    for i in [0, 2] {
        s.with(|w| w.s.movables.get_mut(team[i]).unwrap().influences.begin(Influence::Shielded, 0, 9000));
    }
    assert_eq!((hurt(&mut s, 0), hurt(&mut s, 2)), (20_000, 10_000));
}

#[test]
fn the_frozen_stand_still() {
    let mut s = village();
    let mage = priest(&mut s, at(60, 60));
    let thief = s.with(|w| w.add_movable(Thief, 1, at(66, 60))).unwrap();
    s.apply(1, &Command::Move { movables: vec![thief], to: at(120, 60) }).unwrap();
    run(&mut s, 1);
    cast(&mut s, mage, Spell::FreezeFoes, at(66, 60));
    run(&mut s, 1);
    let p = s.movables.get(thief).unwrap().pos;
    run(&mut s, 8);
    assert_eq!(s.movables.get(thief).unwrap().pos, p);
    assert!(run_until(&mut s, 60, |s| s.movables.get(thief).unwrap().pos == at(120, 60)));
}

#[test]
fn arrows_do_no_harm_to_the_protected() {
    let mut s = village();
    let mage = priest(&mut s, at(110, 118));
    let (_, victims) = s
        .with(|w| (people(w, 1, Bowman1, 6, at(110, 100)), people(w, 0, Swordsman1, 1, at(110, 114))))
        .unwrap();
    s.with(|w| w.s.movables.get_mut(victims[0]).unwrap().influences.begin(Influence::Frozen, 0, 30_000));
    cast(&mut s, mage, Spell::DestroyArrows, at(110, 114));
    // what was in the air does no harm any more either
    let health = |s: &State| s.movables.get(victims[0]).unwrap().health;
    let before = health(&s);
    let mut arrows = 0;
    for _ in 0..20 {
        run(&mut s, 1);
        arrows += s.war.arrows.len();
        assert_eq!(health(&s), before);
    }
    assert!(arrows > 3, "they shoot all the same: {arrows}");
    run(&mut s, 10);
    assert!(s.movables.get(victims[0]).is_none_or(|m| m.health < before));
}

#[test]
fn units_travel_by_magic() {
    let mut s = village();
    let mage = priest(&mut s, at(60, 60));
    let (foes, friends) = s
        .with(|w| (people(w, 1, Thief, 25, at(56, 62)), people(w, 0, Pikeman1, 5, at(120, 120))))
        .unwrap();
    let near = |s: &State, ids: &[MovableId], p: Pos| {
        ids.iter().filter(|&&id| s.movables.get(id).unwrap().pos.distance(p) <= 26).count()
    };
    // one of them was going somewhere and forgets it
    s.apply(1, &Command::Move { movables: foes[..1].to_vec(), to: at(20, 20) }).unwrap();
    run(&mut s, 1);
    cast(&mut s, mage, Spell::SendFoes, at(130, 40));
    assert_eq!((near(&s, &foes, at(130, 40)), near(&s, &foes, at(60, 60))), (20, 5));
    run(&mut s, 10);
    assert_eq!(near(&s, &foes, at(130, 40)), 20);
    cast(&mut s, mage, Spell::CallHelp, at(121, 120));
    assert_eq!(near(&s, &friends, at(60, 60)), 5);
    run(&mut s, 5);
    check(&mut s);
}

#[test]
fn foes_change_sides() {
    let mut s = village();
    // out of the reach of their bows
    let mage = priest(&mut s, at(110, 66));
    let tower = s.with(|w| settle(w, 1, at(130, 80))).unwrap();
    let foes = s.with(|w| people(w, 1, Bowman1, 15, at(108, 86))).unwrap();
    s.apply(1, &Command::FillTower { building: tower }).unwrap();
    run(&mut s, 1);
    check_garrisons(&s);
    assert!(foes.iter().any(|&id| duty_of(&s, id) == Duty::Called(tower)));
    let among_them = s.movables.get(foes[7]).unwrap().pos;
    cast(&mut s, mage, Spell::Defect, among_them);
    let own = foes.iter().filter(|&&id| kind_of(&s, id) == (0, Bowman1)).count();
    assert_eq!(own, 10);
    assert!(foes.iter().all(|&id| kind_of(&s, id).0 == 1 || duty_of(&s, id) == Duty::Free));
    check_garrisons(&s);

    let mut s = village();
    let mage = priest(&mut s, at(110, 80));
    let foes = s
        .with(|w| [w.add_movable(Bowman1, 1, at(110, 84)), w.add_movable(Swordsman1, 1, at(114, 84)), w.add_movable(Bowman1, 0, at(106, 84))])
        .unwrap();
    cast(&mut s, mage, Spell::CurseBowman, at(110, 84));
    assert_eq!(foes.map(|id| kind_of(&s, id)), [(1, Pioneer), (1, Swordsman1), (0, Bowman1)]);
}

fn duty_of(s: &State, id: MovableId) -> Duty {
    match &s.movables.get(id).unwrap().job {
        Job::Unit(u) => u.soldier.duty,
        job => panic!("{job:?}"),
    }
}

#[test]
fn green_thumbs_make_trees_grow() {
    let mut s = village();
    let mage = priest(&mut s, at(60, 64));
    let house = s
        .with(|w| {
            people(w, 0, Bearer, 5, at(55, 60));
            let settings = &mut w.partition_mut(at(50, 60)).unwrap().settings;
            settings.professions.set(Bearer, 1, false);
            w.add_building(0, BuildingKind::Forester, at(60, 70), true).unwrap()
        })
        .unwrap();
    let worker = |s: &State| s.buildings.get(house).unwrap().worker;
    assert!(run_until(&mut s, 60, |s| worker(s).is_some_and(|id| s.movables.get(id).unwrap().visible && s.movables.get(id).unwrap().path.is_some())));
    let id = worker(&s).unwrap();
    assert_eq!(kind_of(&s, id), (0, Forester));
    let p = s.movables.get(id).unwrap().pos;
    cast(&mut s, mage, Spell::GreenThumb, p);
    assert!(s.movables.get(id).unwrap().influences.has(Influence::GreenThumb, s.now));
    let slow = nature(&s, NatureKind::Tree);
    let growing = |s: &State| {
        let trees = s.land().unwrap().all_nature();
        trees.filter(|(p, n)| n.kind == NatureKind::Tree && !slow.contains(p)).map(|(_, n)| n.duration).collect::<Vec<_>>()
    };
    assert!(run_until(&mut s, 120, |s| growing(s).len() >= 2));
    assert!(growing(&s).iter().all(|&d| d == 210_000), "{:?}", growing(&s));
}

// --- the land ---

#[test]
fn landscapes_change() {
    use Landscape::*;
    for (spell, from, to) in [
        (Spell::Irrigate, Desert, Grass),
        (Spell::Desertification, Grass, Desert),
        (Spell::DrainMoor, Moor, Grass),
        (Spell::MeltSnow, Snow, Mountain),
    ] {
        // somebody has to stand somewhere
        let border = |x: i16| match (from, x) {
            (Moor, 40) => MoorBorderOuter,
            (Moor, 41) => MoorBorder,
            (Snow, 40) => SnowBorderOuter,
            (Snow, 41) => SnowBorder,
            (Moor, ..40) => Grass,
            (Snow, ..40) => Mountain,
            _ => from,
        };
        let mut s = meadow(|p| Tile { landscape: border(p.x), ..Default::default() });
        let mage = priest(&mut s, at(20, 60));
        let there = at(48, 60);
        cast(&mut s, mage, spell, there);
        assert_eq!(landscape(&s, there), to, "{spell:?}");
        assert_eq!(landscape(&s, at(48, 90)), from);
        s.with(|w| {
            let blocked = crate::geo::rings(there, 0, 8).filter(|&p| w.g.is_blocked(p) != w.g.landscape(p).is_blocking());
            assert_eq!(blocked.count(), 0);
        });
    }
    // what was levelled stays level
    let mut s = village();
    let mage = priest(&mut s, at(52, 62));
    let house = s.with(|w| w.add_building(0, BuildingKind::Lumberjack, at(60, 62), true).unwrap()).unwrap();
    cast(&mut s, mage, Spell::Desertification, at(60, 62));
    assert_eq!(landscape(&s, s.buildings.get(house).unwrap().pos), FlattenedDesert);
    cast(&mut s, mage, Spell::Irrigate, at(60, 62));
    assert_eq!(landscape(&s, s.buildings.get(house).unwrap().pos), Flattened);
}

/// Water in the middle, mountains with coal in the south.
fn lakes() -> State {
    meadow(|p| {
        let (landscape, resource) = match (p.x, p.y) {
            (55..80, _) => (Landscape::Water1, Resource::Fish),
            (50..85, _) => (Landscape::Sand, Resource::Nothing),
            (_, 100..) => (Landscape::Mountain, Resource::Coal),
            _ => (Landscape::Grass, Resource::Nothing),
        };
        Tile { landscape, resource, amount: 11, height: 0 }
    })
}

#[test]
fn resources_come_and_go() {
    let mut s = lakes();
    let mage = priest(&mut s, at(40, 70));
    let resource = |s: &State, p| s.land().unwrap().resource(p);
    cast(&mut s, mage, Spell::SummonFish, at(56, 70));
    // one to four parts more, here or there
    let mut fish: Vec<u8> = (65..75).map(|y| resource(&s, at(57, y)).1 - 11).collect();
    fish.sort();
    fish.dedup();
    let part = MAX_RESOURCE as u32 * 68 / 100;
    assert!(fish.len() > 1 && fish.iter().all(|&f| (1..=4).any(|n| f as u32 == part * n / 4)), "{fish:?}");
    assert_eq!((resource(&s, at(54, 70)).0, resource(&s, at(57, 90))), (Resource::Nothing, (Resource::Fish, 11)));
    for _ in 0..6 {
        cast(&mut s, mage, Spell::SummonFish, at(56, 70));
    }
    assert_eq!(resource(&s, at(57, 70)).1, MAX_RESOURCE);

    s.with(|w| w.take_tiles(0, &(100..130).flat_map(|y| (30..40).map(move |x| at(x, y))).collect::<Vec<_>>()));
    cast(&mut s, mage, Spell::CurseMountain, at(40, 110));
    assert_eq!(resource(&s, at(41, 110)), (Resource::Coal, 5));
    assert_eq!(resource(&s, at(39, 110)), (Resource::Coal, 11), "not the own land");
}

#[test]
fn stones_and_trees_appear() {
    let mut s = village();
    let mage = priest(&mut s, at(100, 60));
    let crowd = s.with(|w| people(w, 0, Swordsman1, 20, at(100, 66))).unwrap();
    cast(&mut s, mage, Spell::SummonStone, at(104, 66));
    let stones = nature(&s, NatureKind::Stone);
    assert!((40..=90).contains(&stones.len()), "{}", stones.len());
    let on_stone = |s: &mut State| {
        s.with(|w| crowd.iter().any(|&id| w.g.is_blocked(w.s.movables.get(id).unwrap().pos))).unwrap()
    };
    assert!(!on_stone(&mut s));

    // even where the land belongs to nobody
    cast(&mut s, mage, Spell::SummonForest, at(100, 100));
    let trees = nature(&s, NatureKind::Tree);
    assert!(trees.len() > 15, "{}", trees.len());
    assert!(trees.iter().all(|p| p.distance(at(100, 100)) <= 21));
    run(&mut s, 421);
    let ripe = s.land().unwrap().all_nature().filter(|(_, n)| n.kind == NatureKind::Tree && n.stage == Stage::Ripe);
    assert_eq!(ripe.count(), trees.len());

    // and burn
    cast(&mut s, mage, Spell::BurnForest, at(100, 100));
    let first = nature(&s, NatureKind::BurningTree).len();
    let near = trees.iter().filter(|p| p.distance(at(100, 100)) <= 5).count();
    assert!(first >= near && near > 3, "all of them: {first}");
    run(&mut s, 5);
    assert!(nature(&s, NatureKind::BurningTree).len() > first, "the fire spreads");
    assert!(run_until(&mut s, 300, |s| nature(s, NatureKind::BurningTree).is_empty()));
    let left = nature(&s, NatureKind::Tree).len();
    assert!(left < trees.len() / 2, "{left} of {}", trees.len());
    let burned = trees.iter().find(|&&p| s.land().unwrap().nature(p).next().is_none()).unwrap();
    assert!(!s.land().unwrap().is_blocked(*burned));
    assert!(s.land().unwrap().places().any(|p| landscape(&s, p) == Landscape::Mud));
    check(&mut s);
}

// --- the fog ---

#[test]
fn eyes_see_through_the_fog() {
    let mut s = village();
    let mage = priest(&mut s, at(60, 60));
    run(&mut s, 2);
    let look = |s: &mut State, player, p| s.with(|w| w.view(player, p)).unwrap();
    let (near, far) = (at(140, 140), at(150, 10));
    assert_eq!(look(&mut s, 0, near), View::Unknown);
    cast(&mut s, mage, Spell::RomanEye, near);
    run(&mut s, 2);
    assert_eq!((look(&mut s, 0, near), look(&mut s, 0, far)), (View::Visible, View::Unknown));
    assert_eq!(look(&mut s, 1, near), View::Unknown);
    let mut copy = State::load(&s.save()).unwrap();
    assert_eq!(look(&mut copy, 0, near), View::Visible);
    run(&mut s, 20);
    assert_eq!(look(&mut s, 0, near), View::Explored);
    cast(&mut s, mage, Spell::AmazonEye, near);
    run(&mut s, 2);
    assert_eq!((look(&mut s, 0, far), look(&mut s, 0, at(0, 159))), (View::Visible, View::Visible));
    run(&mut s, 20);
    assert_eq!((look(&mut s, 0, far), look(&mut s, 1, far)), (View::Explored, View::Unknown));
}

// --- all of them ---

/// A crowded world in which every spell is cast now and then.
#[test]
fn saving_in_the_middle_of_magic_changes_nothing() {
    let mut s = varied_land(5, &Changes::default());
    let start = [0, 1].map(|p| s.players[p].start);
    s.with(|w| {
        for (player, &p) in start.iter().enumerate() {
            let free = |q: &Pos| w.g.standing(*q) == Standing::Nobody && !w.g.is_blocked(*q);
            let places: Vec<Pos> = crate::geo::rings(p.plus((10, 15)), 0, 20).filter(free).take(60).collect();
            for (i, q) in places.into_iter().enumerate() {
                let kinds = [Mage, Mage, Bowman1, Swordsman1, Pikeman1, Thief];
                w.add_movable(kinds[i % 6], player as u8, q);
            }
            w.s.players[player].mana.add(100_000);
        }
    });
    let mut rng = crate::rng::Rng::new(3);
    let mut casts = 0;
    for i in 0..240 {
        let spell = Spell::ALL[i % Spell::ALL.len()];
        let player = (i / 7 % 2) as u8;
        let people = People::ALL.iter().copied().find(|&p| spell.is_known_to(p)).unwrap();
        s.players[player as usize].people = people;
        let mages: Vec<MovableId> = s.movables.iter().filter(|m| m.player == player && m.kind == Mage).map(|m| m.id).collect();
        if mages.is_empty() {
            continue;
        }
        let mage = mages[rng.below(mages.len() as u32) as usize];
        let near = start[rng.below(2) as usize];
        let at = near.plus((rng.range(-20, 20), rng.range(-20, 20)));
        s.apply(player, &Command::Cast { mage, spell, at }).unwrap();
        if i % 60 == 30 {
            let mut copy = State::load(&s.save()).unwrap();
            run(&mut copy, 5);
            run(&mut s, 5);
            assert_eq!(copy.hash(), s.hash(), "{i}");
        }
        run(&mut s, 1);
        check(&mut s);
        check_garrisons(&s);
        casts += s.take_notices().iter().filter(|n| matches!(n, Notice::SpellCast { .. })).count();
    }
    assert!(casts > 100, "{casts}");
}
