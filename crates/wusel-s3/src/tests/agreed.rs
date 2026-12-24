// SPDX-License-Identifier: GPL-3.0-or-later

//! What people agree on before a match ([`crate::agreed`]).

use super::siege::{go, machine_at};
use super::trades::workshop;
use super::war::check_garrisons;
use super::*;
use crate::agreed::Agreed;
use crate::building::mine;
use crate::goals::MINUTE;
use crate::ground::Ground;
use crate::magic::Spell;
use MovableKind::{Bearer, Catapult, Ferry, Mage, Swordsman1, Swordsman3, Thief};

fn with(agreed: Agreed) -> State {
    let mut s = meadow(|_| Tile::default());
    s.options.agreed = agreed;
    s
}

fn until(s: &mut State, now: u32) {
    while s.now < now {
        s.step();
    }
}

fn count(s: &State, player: u8) -> usize {
    s.movables.iter().filter(|m| m.player == player).count()
}

fn owner(s: &State, p: Pos) -> Option<u8> {
    s.land().unwrap().owner(p)
}

#[test]
fn the_peace_ends_on_its_tick() {
    let mut s = with(Agreed { peace: 2, ..Default::default() });
    let (tower, _) = s
        .with(|w| {
            people(w, 0, Swordsman3, 10, at(60, 60));
            people(w, 1, Swordsman1, 10, at(64, 64));
            (settle(w, 1, at(90, 60)), people(w, 0, Swordsman3, 5, at(90, 72)))
        })
        .unwrap();
    let door = s.buildings.get(tower).unwrap().door();
    let soldiers: Vec<MovableId> = s.movables.iter().filter(|m| m.player == 0).map(|m| m.id).collect();
    s.apply(0, &Command::Move { movables: soldiers, to: door }).unwrap();
    let told = |s: &mut State, what: Notice| s.take_notices().contains(&what);
    until(&mut s, MINUTE - 25);
    assert!(!told(&mut s, Notice::PeaceEnds));
    s.step();
    assert!(told(&mut s, Notice::PeaceEnds));
    until(&mut s, 2 * MINUTE - 25);
    // (they stand at the enemy's door, and nobody has a scratch)
    let is_whole = |s: &State| s.movables.iter().all(|m| m.health == s.full_health(m.player, m.kind));
    assert!(is_whole(&s) && s.buildings.get(tower).unwrap().player == 1);
    assert!(s.movables.iter().any(|m| m.player == 0 && m.pos.distance(door) < 8));
    assert!(!s.take_notices().iter().any(|n| matches!(n, Notice::Attacked { .. } | Notice::PeaceOver)));
    s.with(|w| assert!(w.read().peace() && !w.at_war(0, 1)));
    s.step();
    assert!(told(&mut s, Notice::PeaceOver));
    s.with(|w| assert!(!w.read().peace() && w.at_war(0, 1)));
    assert!(run_until(&mut s, 60, |s| s.buildings.get(tower).unwrap().player == 0), "who stands there notices");
    check(&mut s);
    check_garrisons(&s);
}

#[test]
fn a_save_in_the_middle_changes_nothing() {
    let mut s = with(Agreed { peace: 1, axis: true, mines: 3, given_up: 2, ..Default::default() });
    s.with(|w| {
        people(w, 0, Swordsman3, 5, at(60, 60));
        people(w, 1, Swordsman1, 5, at(64, 64));
    });
    until(&mut s, MINUTE / 2);
    let mut loaded = State::load(&s.save()).unwrap();
    assert_eq!(loaded.options, s.options);
    for _ in 0..40 * 60 {
        s.step();
        loaded.step();
    }
    assert_eq!(loaded.hash(), s.hash());
    assert!(s.movables.len() < 10, "there was a fight after the peace");
}

#[test]
fn machines_do_not_shoot_in_peace() {
    let mut s = with(Agreed { peace: 1, ..Default::default() });
    let house = s
        .with(|w| {
            settle(w, 0, at(40, 60));
            settle(w, 1, at(100, 60));
            // (near enough to be seen)
            w.add_building(1, BuildingKind::Lumberjack, at(96, 75), true).unwrap()
        })
        .unwrap();
    let id = machine_at(&mut s, 0, Catapult, at(84, 75));
    go(&mut s, id, at(86, 75));
    let ammo = |s: &State| s.movables.get(id).unwrap().ammo();
    let before = ammo(&s);
    until(&mut s, MINUTE - 25);
    assert_eq!((ammo(&s), s.buildings.get(house).map(|b| b.damage)), (before, Some(0)));
    assert!(run_until(&mut s, 60, |s| ammo(s) < before));
}

#[test]
fn no_spell_breaks_the_peace() {
    use Spell::*;
    let mut s = with(Agreed { peace: 1, ..Default::default() });
    s.players[0].mana.add(1000);
    let mage = s
        .with(|w| {
            settle(w, 0, at(40, 60));
            settle(w, 1, at(110, 60));
            people(w, 1, Swordsman1, 5, at(75, 60));
            w.add_movable(Mage, 0, at(72, 60))
        })
        .unwrap();
    let mana = s.players[0].mana.amount;
    let order = |s: &mut State, spell: Spell, at: Pos| {
        s.players[0].people = People::ALL.iter().copied().find(|&p| spell.is_known_to(p)).unwrap();
        s.apply(0, &Command::Cast { mage, spell, at })
    };
    let against = [Defeatism, FreezeFoes, SendFoes, CurseBowman, Defect, CurseMountain, Fear, Pacify, PunishBowmen, Lightning, WrathOfThor];
    for spell in against {
        assert_eq!(order(&mut s, spell, at(75, 60)), Err(CommandError::Peace), "{spell:?}");
    }
    for spell in [BurnForest, Desertification, RemoveGold, SummonStone] {
        assert_eq!(order(&mut s, spell, at(110, 70)), Err(CommandError::Peace), "{spell:?} on their land");
        s.with(|w| assert!(!w.breaks_peace(0, spell, at(40, 60)), "{spell:?} at home"));
    }
    // (one that was on the way when the order came is refused, too)
    s.with(|w| assert!(!w.cast(mage, FreezeFoes, at(75, 60))));
    assert_eq!(s.players[0].mana.amount, mana);
    until(&mut s, MINUTE);
    assert_eq!(order(&mut s, FreezeFoes, at(75, 60)), Ok(()));
}

#[test]
fn nobody_loses_land_or_goods_in_peace() {
    let mut s = with(Agreed { peace: 1, ..Default::default() });
    let old = s.with(|w| settle(w, 0, at(50, 60))).unwrap();
    let mine = at(70, 60);
    s.with(|w| {
        goods(w, mine, Good::Plank, 3);
        w.destroy_building(old, None);
        assert_eq!(w.g.owner(mine), Some(0), "the land stays when the tower is gone");
        assert!(!w.claim(mine, 1), "no sign of a pioneer takes it");
        settle(w, 1, at(95, 60));
        assert_eq!(w.g.owner(mine), Some(0), "no new tower either");
        assert_eq!(w.g.owner(at(95, 85)), Some(1), "but free land");
        w.add_movable(Thief, 1, at(74, 62));
        assert!(!w.can_steal(mine, 1) && !w.fits(crate::search::Goal::ForeignLand, mine, walker(1)));
    });
    check(&mut s);
    until(&mut s, MINUTE);
    s.with(|w| {
        assert!(w.can_steal(mine, 1) && w.fits(crate::search::Goal::ForeignLand, mine, walker(1)));
        assert!(w.claim(mine, 1));
    });
    check(&mut s);
}

fn walker(player: u8) -> crate::path::Walker {
    crate::path::Walker { pos: at(74, 60), player, own_ground: false, ship: false, large: false }
}

#[test]
fn everybody_stays_on_their_side_of_the_axis() {
    let mut s = with(Agreed { peace: 1, axis: true, ..Default::default() });
    (s.players[0].start, s.players[1].start) = (at(30, 60), at(130, 60));
    let unit = s
        .with(|w| {
            // (what the map gives is not taken away)
            settle(w, 0, at(120, 60));
            settle(w, 0, at(40, 60));
            assert_eq!(w.g.owner(at(120, 62)), Some(0));
            people(w, 0, Swordsman1, 1, at(60, 60))[0]
        })
        .unwrap();
    s.step();
    let order = |to: Pos| Command::Move { movables: vec![unit], to };
    assert_eq!(s.apply(0, &order(at(100, 60))), Err(CommandError::Peace));
    assert_eq!(s.apply(0, &order(at(76, 60))), Ok(()));
    // (in this row the middle between the two is at 95)
    s.with(|w| assert!(!w.claim(at(97, 90), 0) && w.claim(at(93, 90), 0)));
    until(&mut s, MINUTE);
    assert_eq!(s.apply(0, &order(at(100, 60))), Ok(()));
    s.with(|w| assert!(w.claim(at(97, 90), 0)));
}

/// A mine on a mountain with little coal, after so many pieces of work: how many were in vain,
/// and how much is left.
fn dug(mines: u8, times: usize) -> (usize, u32) {
    let mut s = meadow(|p| {
        let is_rich = p.x % 4 == 0;
        Tile { landscape: Landscape::Mountain, resource: Resource::Coal, amount: if is_rich { 3 } else { 0 }, ..Default::default() }
    });
    s.options.agreed.mines = mines;
    s.with(|w| {
        w.take_tiles(0, &(50..90).flat_map(|y| (50..90).map(move |x| at(x, y))).collect::<Vec<_>>());
        let id = w.add_building(0, BuildingKind::CoalMine, at(70, 70), true).unwrap();
        let vain = (0..times).filter(|_| !mine::dig(w, id)).count();
        (vain, mine::left(w.read(), id))
    })
    .unwrap()
}

#[test]
fn mines_never_fail_or_never_end() {
    let (_, all) = dug(0, 0);
    let few = all as usize / 2;
    let (vain, left) = dug(0, few);
    assert!(vain > 0 && left as usize == all as usize - few + vain);
    assert_eq!(dug(1, few), (0, all - few as u32));
    assert_eq!(dug(1, all as usize + 5), (5, 0), "until there is nothing any more");
    let (vain, left) = dug(2, 1000);
    assert!((100..900).contains(&vain) && left == all, "{vain}, {left} of {all}");
    assert_eq!(dug(3, 1000), (0, all));
}

#[test]
fn fishers_do_not_empty_the_waters() {
    let fish = |s: &State| {
        let land = s.land().unwrap();
        let places = (0..SIZE).flat_map(|y| (0..SIZE).map(move |x| at(x, y)));
        places.map(|p| land.resource(p)).filter(|r| r.0 == Resource::Fish).map(|r| u32::from(r.1)).sum::<u32>()
    };
    let caught = |s: &State| s.players[0].statistics.produced[Good::Fish.index()];
    for endless in [false, true] {
        let (mut s, _, _) = workshop(People::Roman, BuildingKind::Fisher);
        s.options.agreed.endless_fish = endless;
        let before = fish(&s);
        assert!(run_until(&mut s, 300, |s| caught(s) >= 2));
        assert_eq!(fish(&s) == before, endless, "{} of {before}", fish(&s));
    }
}

#[test]
fn allies_share_ferries_if_they_want_to() {
    let coast = |p: Pos| {
        let landscape = match p.x {
            80..120 => Landscape::Water1,
            78..122 => Landscape::Sand,
            _ => Landscape::Grass,
        };
        Tile { landscape, ..Default::default() }
    };
    for (shared, allied, works) in [(false, true, false), (true, false, false), (true, true, true)] {
        let mut s = meadow(coast);
        s.options.agreed.allied_ferries = shared;
        s.players[1].team = u8::from(!allied);
        let (ferry, soldiers) = s
            .with(|w| {
                settle(w, 0, at(50, 50));
                (w.add_movable(Ferry, 0, at(82, 60)), people(w, 1, Swordsman1, 3, at(70, 60)))
            })
            .unwrap();
        s.with(|w| assert_eq!(w.ferry_near(1, at(82, 60)), works.then_some(ferry)));
        let board = Command::Board { movables: soldiers.clone(), ferry };
        assert_eq!(s.apply(1, &board), if works { Ok(()) } else { Err(CommandError::NoMovable) });
        if !works {
            continue;
        }
        let aboard = |s: &State| soldiers.iter().all(|&id| s.movables.get(id).unwrap().aboard == Some(ferry));
        assert!(run_until(&mut s, 60, aboard));
        check(&mut s);
        assert_eq!(s.apply(1, &Command::Unload { ferries: vec![ferry] }), Err(CommandError::NoMovable));
        s.apply(0, &Command::Move { movables: vec![ferry], to: at(119, 60) }).unwrap();
        assert!(run_until(&mut s, 90, |s| s.movables.get(ferry).unwrap().pos.x > 114));
        run(&mut s, 5);
        s.apply(0, &Command::Unload { ferries: vec![ferry] }).unwrap();
        assert!(soldiers.iter().all(|&id| s.movables.get(id).is_some_and(|m| m.visible && m.player == 1 && m.pos.x >= 118)));
        check(&mut s);
    }
}

/// 0 and 1 against 2, a tower each, with people, a house and goods; 1 has a catapult, too.
fn three(given_up: u8) -> (State, [BuildingId; 3]) {
    let land = S3Ground::new(SIZE, SIZE, 1, |_| Tile::default());
    let players = [0, 0, 1].map(|team| Player::new(People::Roman, team)).to_vec();
    let mut s = State::new(land, players, Options::default(), 7);
    s.options.agreed.given_up = given_up;
    let towers = s.with(|w| {
        [(0, at(40, 40)), (1, at(90, 40)), (2, at(75, 120))].map(|(p, at)| {
            w.s.players[usize::from(p)].start = at;
            let tower = settle(w, p, at);
            people(w, p, Swordsman1, 4, at.plus((10, 14)));
            people(w, p, Bearer, 8, at.plus((-8, 14)));
            goods(w, at.plus((0, 18)), Good::Plank, 5);
            w.add_building(p, BuildingKind::Lumberjack, w.nearest_site(p, BuildingKind::Lumberjack, at.plus((0, 24))).unwrap(), true);
            tower
        })
    });
    machine_at(&mut s, 1, Catapult, at(92, 62));
    run(&mut s, 6);
    (s, towers.unwrap())
}

#[test]
fn whoever_gives_up_has_lost_and_the_others_play_on() {
    for given_up in [0, 1, 2] {
        let (mut s, towers) = three(given_up);
        let (own, ally) = (count(&s, 1), count(&s, 0));
        s.take_notices();
        assert_eq!(s.apply(1, &Command::GiveUp), Ok(()));
        check(&mut s);
        check_garrisons(&s);
        let notices = s.take_notices();
        assert!(notices.contains(&Notice::GaveUp { player: 1 }));
        assert!(!notices.iter().any(|n| matches!(n, Notice::PlayerLost { .. })), "told once");
        assert_eq!(s.apply(1, &Command::GiveUp), Err(CommandError::NoPlayer));
        let tower = s.buildings.get(towers[1]).map(|b| b.player);
        let houses = s.buildings.iter().filter(|b| b.player == 1).count();
        let land = owner(&s, at(90, 62));
        match given_up {
            0 => assert_eq!((count(&s, 1), tower, houses, land), (own, Some(1), 2, Some(1))),
            1 => assert_eq!((count(&s, 1), tower, houses, land), (0, None, 0, None)),
            _ => {
                assert_eq!((count(&s, 1), tower, houses, land), (0, Some(0), 0, Some(0)));
                assert_eq!(count(&s, 0), ally + 6, "four soldiers, one in the tower and a catapult");
            }
        }
        run(&mut s, 30);
        check(&mut s);
        assert_eq!(s.players.iter().map(|p| (p.won, p.lost)).collect::<Vec<_>>(), [(false, false), (false, true), (false, false)]);
        // the last one of the other team: that is the end
        s.apply(2, &Command::GiveUp).unwrap();
        run(&mut s, 6);
        assert!(s.players[0].won && s.players[2].lost, "{given_up}");
        check(&mut s);
    }
}

#[test]
fn without_an_ally_all_of_it_is_gone() {
    let (mut s, _) = three(2);
    s.apply(2, &Command::GiveUp).unwrap();
    assert_eq!((count(&s, 2), s.buildings.iter().filter(|b| b.player == 2).count(), owner(&s, at(75, 120))), (0, 0, None));
    check(&mut s);
}

#[test]
fn statistics_are_hidden_until_the_end() {
    let (mut s, _) = three(0);
    let sees = |s: &State, a, b| s.read().unwrap().shows_statistics(a, b);
    for (statistics, ally, enemy) in [(0, true, true), (1, true, false), (2, false, false)] {
        s.options.agreed.statistics = statistics;
        assert_eq!((sees(&s, 0, 0), sees(&s, 0, 1), sees(&s, 0, 2)), (true, ally, enemy));
    }
    s.apply(2, &Command::GiveUp).unwrap();
    run(&mut s, 6);
    assert!(sees(&s, 0, 1) && sees(&s, 0, 2) && sees(&s, 2, 0));
}

/// Random orders with all of it, and in the end somebody has had enough.
#[test]
fn random_commands_with_everything_agreed() {
    for seed in 0..3 {
        let agreed = Agreed {
            peace: 2,
            axis: seed == 1,
            mines: 3,
            endless_fish: true,
            allied_ferries: true,
            statistics: 2,
            given_up: 1 + seed as u8 % 2,
        };
        let options = Options { players_lose: false, treaties: true, agreed, ..Default::default() };
        let mut s = varied_land_with(seed, &Changes::default(), options);
        turmoil(&mut s, seed, 200);
        if seed == 2 {
            s.players[1].team = 0;
        }
        s.apply(1, &Command::GiveUp).unwrap();
        check(&mut s);
        check_garrisons(&s);
        assert!(s.buildings.iter().all(|b| b.player == 0) && count(&s, 1) == 0, "{seed}");
        run(&mut s, 60);
        check(&mut s);
    }
}
