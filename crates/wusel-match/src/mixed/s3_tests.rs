//! Settlers III and IV on one map. They need the files of Settlers IV, else they do nothing.

use super::*;
use crate::setup::{Device, MapData, Setup, Tribe, Wish};
use crate::{GameId, Match, Order, Rulebook, files};
use std::path::PathBuf;
use std::sync::Arc;
use wusel_game::grid::Pos;
use wusel_s3::command::Command as S3Command;
use wusel_s3::kinds::{BuildingKind, MovableKind};
use wusel_s3::{ground::Ground as _, land::Shared};

const EGYPTIANS: Tribe = Tribe { game: GameId::S3, number: 1 };
const MAYANS: Tribe = Tribe { game: GameId::S4, number: 2 };
const VIKINGS: Tribe = Tribe { game: GameId::S2, number: 1 };

fn begin(tribes: &[Tribe]) -> Option<(Match, Rulebook)> {
    begin_on(GameId::S4, "Map/Multiplayer/Rush Me.map", tribes)
}

fn begin_on(game: GameId, map: &str, tribes: &[Tribe]) -> Option<(Match, Rulebook)> {
    begin_with(game, map, tribes, &[])
}

fn begin_with(game: GameId, map: &str, tribes: &[Tribe], more: &[(&str, i32)]) -> Option<(Match, Rulebook)> {
    let (Some(folder), Some(of_map)) = (files::folder(GameId::S4), files::folder(game)) else {
        eprintln!("skipped: no Settlers IV or no {}", game.title());
        return None;
    };
    let path: PathBuf = of_map.join(map);
    let map = MapData::open(game, &path).unwrap();
    let book = Rulebook { s4: Some(Arc::new(wusel_game::rules::Rules::load(&folder, true).unwrap())), wl: None };
    let games = vec![GameId::S2, GameId::S3, GameId::S4];
    let mut setup = Setup::for_map(&map, "Test", "Host", games.clone()).unwrap();
    let more = more.iter().map(|&(key, value)| (key.to_string(), value));
    setup.set_options([("more_tribes".to_string(), 1)].into_iter().chain(more).collect());
    for (machine, &tribe) in (0u32..).zip(tribes) {
        let n = machine as u8 + 1;
        if machine > 0 {
            setup.add_machine(machine, "Guest");
            setup.apply(machine, Wish::Files { games: games.clone() });
        }
        assert!(setup.tribes(n).contains(&tribe));
        setup.apply(machine, Wish::Join { local: 0, name: format!("P{n}"), device: Device::Mouse });
        setup.apply(machine, Wish::Tribe { local: 0, tribe: Some(tribe) });
        setup.apply(machine, Wish::Ready { local: 0, on: true });
        setup.places[usize::from(n) - 1].team = n;
    }
    assert_eq!(setup.problems(), vec![]);
    Some((setup.begin(&map, Some(&path), &book, 3).unwrap(), book))
}

fn run(m: &mut Match, ticks: u32) {
    for _ in 0..ticks {
        m.step(&[]);
        if m.tick() % 10 == 0 {
            assert_eq!(m.mixed().unwrap().check(), Vec::<String>::new(), "tick {}", m.tick());
        }
    }
}

fn parts(m: &mut Match) -> (&mut S3, &mut Game) {
    let crate::Part::Mixed(mixed) = &mut m.part else { panic!("no mixed match") };
    (&mut mixed.s3.as_mut().unwrap().0, &mut mixed.s4)
}

#[test]
fn both_start_and_go_on_after_loading() {
    let Some((mut m, book)) = begin(&[EGYPTIANS, MAYANS]) else { return };
    assert_eq!(m.games(), [GameId::S4, GameId::S3]);
    assert_eq!((m.tribe(1), m.tribe(2), m.game_of(1), m.game_of(2)), (EGYPTIANS, MAYANS, GameId::S3, GameId::S4));
    let mixed = m.mixed().unwrap();
    let (s3, s4) = (mixed.s3().unwrap(), &mixed.s4);
    assert_eq!(mixed.s3_pairs().len(), 2, "each has a tower");
    let bearers = |player| s3.movables.iter().filter(|m| m.player == player && m.kind == MovableKind::Bearer).count();
    assert!(bearers(0) > 10 && bearers(1) == 0);
    assert!(s4.count_settlers(1, wusel_game::ids::settler::CARRIER) == 0);
    assert!(s4.count_settlers(2, wusel_game::ids::settler::CARRIER) > 0);

    // An order for each game, and one from somebody who does not play it.
    let at = wusel_s3::opening::best_site(s3.read().unwrap(), 0, BuildingKind::Lumberjack).unwrap();
    let order = || Order::from(S3Command::Build { kind: BuildingKind::Lumberjack, at });
    m.step(&[(1, order()), (2, order())]);
    let huts = m.s3().unwrap().buildings.iter().filter(|b| b.kind == BuildingKind::Lumberjack).map(|b| b.player).collect::<Vec<_>>();
    assert_eq!(huts, [0]);

    run(&mut m, 300);
    let mut again = Match::from_bytes(&m.to_bytes(), &book).unwrap();
    assert_eq!(again.state_hash(), m.state_hash());
    for _ in 0..300 {
        m.step(&[]);
        again.step(&[]);
    }
    assert_eq!((again.state_hash(), again.quick_hash(), again.tick()), (m.state_hash(), m.quick_hash(), m.tick()));
    assert!(!m.defeated(1) && !m.defeated(2));
    assert!(m.samples()[0][0] > 1000, "land of the Egyptians");
}

#[test]
fn trees_and_stones_stand_in_both() {
    let Some((mut m, _)) = begin(&[EGYPTIANS, MAYANS]) else { return };
    let (s3, s4) = parts(&mut m);
    let land = s3.land().unwrap();
    let find = |f: &dyn Fn(Shared) -> bool| land.places().find(|&p| f(land.shared(p))).unwrap();
    let tree = find(&|n| n == Shared::Tree { grown: true });
    let stone = find(&|n| matches!(n, Shared::Stone(2..)));
    let ore = land.places().find(|&p| land.resource(p).0 == wusel_s3::kinds::Resource::Coal).unwrap();
    let [at_tree, at_stone, at_ore] = [tree, stone, ore].map(s3_ground::to_s4);
    let stones = |s4: &Game, p: Pos| s4.world.resource[s4.world.idx(p)] & 15;
    let (pieces, coal) = (stones(s4, at_stone), stones(s4, at_ore));
    assert!(coal > 0);

    // Felled, hewn and dug in Settlers III.
    use wusel_s3::ground::{Crop, Ground};
    let land = s3.land_mut().unwrap();
    assert!(land.harvest(tree, Crop::Tree) && land.harvest(stone, Crop::Stone));
    land.set_resource(ore, wusel_s3::kinds::Resource::Coal, 1);
    run(&mut m, 20);
    let (s3, s4) = parts(&mut m);
    assert!(s4.world.deco_stage[s4.world.idx(at_tree)] > 3);
    assert_eq!((stones(s4, at_stone), stones(s4, at_ore)), (pieces - 1, 1));

    // Felled in Settlers IV.
    let land = s3.land().unwrap();
    let tree = land.places().find(|&p| land.shared(p) == Shared::Tree { grown: true }).unwrap();
    s4.guest_fells(s3_ground::to_s4(tree));
    run(&mut m, 20);
    assert_eq!(parts(&mut m).0.land().unwrap().shared(tree), Shared::Nothing);
}

/// With the option, tribes of Settlers III dig for the stones in the mountains of Settlers IV, and
/// a map that has none gets some. What one digs out is gone in the other game, too.
#[test]
fn stone_mines_in_the_mountains_of_settlers_four() {
    use wusel_s3::kinds::Good;
    // (nothing is in its rock)
    const MAP: &str = "Map/Multiplayer/Treasure Island.map";
    let stones = |m: &Match| m.mixed().unwrap().s4.stones();
    let tribes = [EGYPTIANS, MAYANS];
    let Some((usual, _)) = begin_with(GameId::S4, MAP, &tribes, &[]) else { return };
    let Some((m, _)) = begin_with(GameId::S4, MAP, &tribes, &[("stone_mine", 1)]) else { return };
    assert!(stones(&m) > stones(&usual), "{} {}", stones(&m), stones(&usual));
    assert!(!usual.s3().unwrap().options.stone_mine && m.s3().unwrap().options.stone_mine);

    // Dug on maps with rock in the land everybody begins with. (What is in it differs: here stone.)
    for map in ["Eris", "Barretar", "Tomb", "Borderline"] {
        let path = format!("Map/Multiplayer/{map}.map");
        let (mut m, book) = begin_with(GameId::S4, &path, &tribes, &[("stone_mine", 1)]).unwrap();
        let w = &mut parts(&mut m).1.world;
        for i in 0..w.cells() {
            if w.ground[i] == 0x20 {
                w.resource[i] = 0x58;
            }
        }
        run(&mut m, 40);
        let (s3, _) = parts(&mut m);
        let Some(mine) = s3.build_for_test(0, BuildingKind::StoneMine) else { continue };
        s3.spawn_for_test(0, MovableKind::Miner, 1, s3.buildings.get(mine).unwrap().door());
        s3.gift_goods(0, 24); // (food is among them)
        let before = stones(&m);
        let produced = |m: &Match| m.s3().unwrap().players[0].statistics.produced[Good::Stone.index()];
        let ticks = (0..60).find(|_| {
            run(&mut m, 100);
            produced(&m) > 0
        });
        assert!(ticks.is_some(), "{map}: {:?}", m.s3().unwrap().buildings.get(mine));
        run(&mut m, 20);
        assert!(stones(&m) < before, "{map}");
        let again = Match::from_bytes(&m.to_bytes(), &book).unwrap();
        assert_eq!(again.state_hash(), m.state_hash());
        println!("{map}: a stone after {} ticks", m.tick());
        return;
    }
    panic!("no map with rock at the beginning");
}

#[test]
fn soldiers_fall_in_both() {
    let Some((mut m, _)) = begin(&[EGYPTIANS, MAYANS]) else { return };
    run(&mut m, 20);
    let pairs = m.mixed().unwrap().s3_pairs().to_vec();
    let real = |in_s3: bool| *pairs.iter().find(|p| p.real_in_s3 == in_s3).unwrap();
    let (own, other) = (real(true), real(false));
    // (one alone would leave the tower empty)
    for bowman_too in [30, 33] {
        parts(&mut m).1.add_soldier_to_start_tower(other.s4, bowman_too);
    }
    run(&mut m, 20);
    let (s3, s4) = parts(&mut m);
    let count = |t: [u32; 3]| t.iter().sum::<u32>();
    assert_eq!(s3.tower_troops(own.s3), s4.tower_troops(own.s4));
    let there = count(s4.tower_troops(other.s4));
    assert!(there > 1 && count(s3.tower_troops(other.s3)) > 0, "{there}, {:?}", s3.tower_troops(other.s3));
    assert!(s3.defender_falls(other.s3, 0..3, None));
    m.step(&[]);
    let (_, s4) = parts(&mut m);
    assert_eq!(count(s4.tower_troops(other.s4)), there - 1);
    run(&mut m, 20);
}

/// Runs until the tower belongs to `player`, and a little longer.
fn until_taken(m: &mut Match, pair: TowerPair, player: u8) {
    for _ in 0..6000 {
        run(m, 1);
        let owner = m.mixed().unwrap().s3_pairs().iter().find(|p| p.s4 == pair.s4).map(|p| p.owner);
        if owner == Some(player) {
            // (at once in both, though nobody is inside yet)
            assert_eq!(m.mixed().unwrap().check(), Vec::<String>::new(), "taken in tick {}", m.tick());
            run(m, 100);
            let still = m.mixed().unwrap().s3_pairs().iter().any(|p| (p.s4, p.uid, p.owner) == (pair.s4, pair.uid, player));
            return assert!(still, "another tower stands there now");
        }
    }
    panic!("nobody has taken the tower: {:?}", m.mixed().unwrap().s3_pairs());
}

/// Soldiers of Settlers IV take a tower of Settlers III, and the land goes with it.
#[test]
fn mayans_take_the_tower_of_the_egyptians() {
    let Some((mut m, _)) = begin(&[EGYPTIANS, MAYANS]) else { return };
    run(&mut m, 20);
    let own = *m.mixed().unwrap().s3_pairs().iter().find(|p| p.real_in_s3).unwrap();
    let (s3, s4) = parts(&mut m);
    let door = s3_ground::to_s4(s3.buildings.get(own.s3).unwrap().door());
    let mut army = Vec::new();
    for _ in 0..12 {
        let at = s4.free_cell_near(door.offset(6, 10)).unwrap();
        let id = s4.spawn_settler(2, 31, at).unwrap();
        s4.make_unit(id);
        army.push(id);
    }
    m.step(&[(2, S4Command::MoveUnits { player: 2, ids: army, to: door.offset(1, 3), flags: 0 }.into())]);
    until_taken(&mut m, own, 2);
    let (s3, s4) = parts(&mut m);
    assert_eq!(s4.world.owner_at(door), 2);
    assert_eq!(s3.land_of(s4.world.idx(door)).owner, Some(1));
    assert!(m.defeated(1) && !m.defeated(2), "it was the only tower");
}

/// The other way round.
#[test]
fn egyptians_take_the_tower_of_the_mayans() {
    let Some((mut m, _)) = begin(&[EGYPTIANS, MAYANS]) else { return };
    run(&mut m, 20);
    let other = *m.mixed().unwrap().s3_pairs().iter().find(|p| !p.real_in_s3).unwrap();
    let (s3, s4) = parts(&mut m);
    let door = s3.buildings.get(other.s3).unwrap().door();
    let army = s3.spawn_for_test(0, MovableKind::Swordsman3, 30, door.plus((6, 10)));
    assert_eq!(army.len(), 30);
    let at_door = s4.world.idx(s3_ground::to_s4(door));
    m.step(&[(1, S3Command::Move { movables: army, to: door }.into())]);
    until_taken(&mut m, other, 1);
    let (s3, s4) = parts(&mut m);
    assert_eq!((s4.world.owner[at_door], s3.land_of(at_door).owner), (1, Some(0)));
    assert!(m.defeated(2) && !m.defeated(1), "it was the only tower");
    run(&mut m, 40);
    assert!(m.won(1), "nobody else is left");
}

/// Tribes of Settlers IV who live by the rules of Settlers III, beside one that lives by its own:
/// their fighters stand in both games, too.
#[test]
fn adopted_tribes_take_the_tower_of_the_mayans() {
    for (number, fighter) in [
        (4, MovableKind::AxeWarrior3),
        (5, MovableKind::Blowgunner3),
        (6, MovableKind::BackpackCatapultist3),
        (7, MovableKind::Medic3),
    ] {
        let tribe = Tribe { game: GameId::S3, number };
        let Some((mut m, book)) = begin(&[tribe, MAYANS]) else { return };
        assert_eq!((m.tribe(1), m.game_of(1)), (tribe, GameId::S3));
        run(&mut m, 20);
        let other = *m.mixed().unwrap().s3_pairs().iter().find(|p| !p.real_in_s3).unwrap();
        let (s3, _) = parts(&mut m);
        let door = s3.buildings.get(other.s3).unwrap().door();
        let mut army = s3.spawn_for_test(0, fighter, 15, door.plus((6, 10)));
        army.extend(s3.spawn_for_test(0, MovableKind::Swordsman3, 15, door.plus((-6, 10))));
        m.step(&[(1, S3Command::Move { movables: army, to: door }.into())]);
        until_taken(&mut m, other, 1);
        assert!(m.defeated(2) && !m.defeated(1), "{fighter:?}");
        let again = Match::from_bytes(&m.to_bytes(), &book).unwrap();
        assert_eq!(again.state_hash(), m.state_hash());
    }
}

/// The open field nearest to the middle between the two.
fn open_field(s4: &Game) -> Pos {
    let (a, b) = (s4.players[0].start, s4.players[1].start);
    let middle = Pos::new((a.x + b.x) / 2, (a.y + b.y) / 2);
    let is_open = |c: Pos| s4.world.inside(c) && !s4.world.blocked(c) && s4.world.map_obj[s4.world.idx(c)] == 0;
    let is_field = |c: &Pos| (-14..=14).all(|dy| (-14..=14).all(|dx| is_open(c.offset(dx, dy))));
    let all = (0..s4.world.h).flat_map(|y| (0..s4.world.w).map(move |x| Pos::new(x, y)));
    all.filter(is_field).min_by_key(|c| (c.dist(middle), c.y, c.x)).expect("no open field")
}

/// Two troops meet in the open: each fights by its own rules, and every wound counts.
#[test]
fn soldiers_fight_in_the_open() {
    let Some((mut m, book)) = begin(&[EGYPTIANS, MAYANS]) else { return };
    run(&mut m, 20);
    let (s3, s4) = parts(&mut m);
    let middle = open_field(s4);
    let egyptians = s3.spawn_for_test(0, MovableKind::Swordsman2, 8, s3_ground::to_s3(middle));
    assert_eq!(egyptians.len(), 8);
    let mut mayans = Vec::new();
    for _ in 0..8 {
        let at = s4.free_cell_near(middle.offset(5, 9)).unwrap();
        let id = s4.spawn_settler(2, 30, at).unwrap();
        s4.make_unit(id);
        mayans.push(id);
    }
    run(&mut m, 5);
    let pairs = &m.mixed().unwrap().s3.as_ref().unwrap().1.soldiers;
    assert_eq!((pairs.iter().filter(|p| p.real_in_s3).count(), pairs.iter().filter(|p| !p.real_in_s3).count()), (8, 8));
    let left = |m: &mut Match| {
        let (s3, s4) = parts(m);
        (egyptians.iter().filter(|e| s3.movables.get(**e).is_some()).count(), mayans.iter().filter(|e| s4.entities.get(**e).is_some_and(|e| e.alive && e.owner == 2)).count())
    };
    let mut lowest = (8, 8);
    for _ in 0..4000 {
        run(&mut m, 1);
        lowest = left(&mut m);
        if lowest.0 == 0 || lowest.1 == 0 {
            break;
        }
    }
    println!("left {lowest:?} after {} ticks", m.tick());
    let pairs = m.mixed().unwrap().s3.as_ref().unwrap().1.soldiers.clone();
    let (s3, s4) = parts(&mut m);
    for id in &egyptians {
        println!("egyptian {:?} {:?}", s3.movables.get(*id).map(|m| (m.pos.xy(), &m.job)), pairs.iter().find(|p| p.s3 == *id));
    }
    for id in &mayans {
        println!("mayan {:?} {:?}", s4.entities.get(*id).map(|e| (e.owner, e.pos, e.health)), pairs.iter().find(|p| p.s4 == *id));
    }
    assert!(lowest.0 == 0 || lowest.1 == 0, "{lowest:?}");
    run(&mut m, 100);
    assert!(m.mixed().unwrap().s3.as_ref().unwrap().1.soldiers.is_empty());
    let again = Match::from_bytes(&m.to_bytes(), &book).unwrap();
    assert_eq!(again.state_hash(), m.state_hash());
}

/// In the peace at the beginning troops of both games stand beside each other, and one of them
/// at a tower of the other game. Nobody is hurt and nothing is taken before it is over.
#[test]
fn peace_holds_between_the_games() {
    let Some((mut m, book)) = begin(&[EGYPTIANS, MAYANS]) else { return };
    let (s3, s4) = parts(&mut m);
    (s3.options.agreed.peace, s4.tweaks.agreed.peace) = (1, 1);
    run(&mut m, 20);
    let tower = *m.mixed().unwrap().s3_pairs().iter().find(|p| p.real_in_s3).unwrap();
    let (s3, s4) = parts(&mut m);
    let middle = open_field(s4);
    let egyptians = s3.spawn_for_test(0, MovableKind::Swordsman2, 8, s3_ground::to_s3(middle));
    let door = s3_ground::to_s4(s3.buildings.get(tower.s3).unwrap().door());
    let mut mayans = Vec::new();
    for n in 0..20 {
        let at = s4.free_cell_near(if n < 8 { middle.offset(5, 9) } else { door.offset(6, 10) }).unwrap();
        let id = s4.spawn_settler(2, 31, at).unwrap();
        s4.make_unit(id);
        mayans.push(id);
    }
    m.step(&[(2, S4Command::MoveUnits { player: 2, ids: mayans[8..].to_vec(), to: door.offset(1, 3), flags: 0 }.into())]);
    let health = |m: &mut Match| -> Vec<i32> {
        let (s3, s4) = parts(m);
        let there = egyptians.iter().map(|e| s3.movables.get(*e).map_or(0, |e| e.health));
        let here = mayans.iter().map(|id| s4.entities.get(*id).filter(|e| e.alive).map_or(0, |e| e.health));
        there.chain(here).collect()
    };
    let whole = health(&mut m);
    assert!(whole.iter().all(|h| *h > 0));
    while parts(&mut m).1.peace_left() > 1 {
        run(&mut m, 1);
        assert_eq!(health(&mut m), whole, "somebody is hurt in tick {}", m.tick());
        assert!(m.mixed().unwrap().s3_pairs().iter().any(|p| (p.s3, p.owner) == (tower.s3, 1)), "the tower is taken in tick {}", m.tick());
        if m.tick() == 400 {
            let again = Match::from_bytes(&m.to_bytes(), &book).unwrap();
            assert_eq!(again.state_hash(), m.state_hash());
            assert_eq!(again.s4().unwrap().clock(), m.s4().unwrap().clock());
        }
    }
    // (a tick of Settlers IV lasts longer than one of the match)
    let (s3, s4) = parts(&mut m);
    assert!(s3.now.abs_diff(60_000) <= 150 && (s4.clock() * MS_PER_TICK).abs_diff(60_000) <= 150, "the peace ends at {} and {} ms", s3.now, s4.clock() * MS_PER_TICK);
    for _ in 0..2000 {
        run(&mut m, 1);
        if health(&mut m) != whole {
            return;
        }
    }
    panic!("they still do not fight");
}

#[test]
fn soldiers_have_the_usual_health() {
    let Some((mut m, _)) = begin(&[EGYPTIANS, MAYANS]) else { return };
    let (_, s4) = parts(&mut m);
    for (first, kinds) in [(29, [MovableKind::Swordsman1, MovableKind::Swordsman2, MovableKind::Swordsman3]), (32, [MovableKind::Bowman1, MovableKind::Bowman2, MovableKind::Bowman3])] {
        for (stype, kind) in (first..).zip(kinds) {
            assert_eq!(i64::from(s4.max_hp(2, stype)), super::s3_link::usual_points(kind)[1], "{kind:?}");
        }
    }
}

/// Whom one kind of soldier of Settlers III meets, how often each side wins and how many are
/// left: 8 against 8 in the open, on nobody's land and without gold. `S3_FIGHTS=12` fights more.
#[test]
#[ignore = "a measurement"]
fn how_even_fights_are() {
    use MovableKind::*;
    let fights: u64 = std::env::var("S3_FIGHTS").ok().and_then(|n| n.parse().ok()).unwrap_or(4);
    let kinds = [
        ("swordsmen 1", Swordsman1, 29),
        ("swordsmen 2", Swordsman2, 30),
        ("swordsmen 3", Swordsman3, 31),
        ("bowmen 1", Bowman1, 32),
        ("bowmen 3", Bowman3, 34),
        ("pikemen and swordsmen 1", Pikeman1, 29),
        ("pikemen and swordsmen 3", Pikeman3, 31),
    ];
    std::thread::scope(|scope| {
        for part in kinds.chunks(2) {
            scope.spawn(move || {
                for &(name, kind, stype) in part {
                    let ends: Vec<_> = (0..fights).filter_map(|i| fight(kind, stype, i)).collect();
                    let sum = |f: &dyn Fn(&(usize, usize, u32)) -> usize| ends.iter().map(f).sum::<usize>();
                    let (won, lost) = (sum(&|e| usize::from(e.0 > e.1)), sum(&|e| usize::from(e.0 < e.1)));
                    let ticks = sum(&|e| e.2 as usize) / ends.len().max(1);
                    println!("{name}: III wins {won}, IV wins {lost}; left {} to {}, {} s: {ends:?}", sum(&|e| e.0), sum(&|e| e.1), ticks / 20);
                }
            });
        }
    });
}

/// Who is left of each side and after how many ticks. Every other fight the sides change places.
fn fight(kind: MovableKind, stype: u16, number: u64) -> Option<(usize, usize, u32)> {
    let (mut m, _) = begin(&[EGYPTIANS, MAYANS])?;
    for _ in 0..20 + number {
        m.step(&[]);
    }
    let (s3, s4) = parts(&mut m);
    let (a, b) = (s4.players[0].start, s4.players[1].start);
    let middle = Pos::new((a.x + b.x) / 2, (a.y + b.y) / 2);
    let is_open = |c: Pos| s4.world.inside(c) && !s4.world.blocked(c) && s4.world.map_obj[s4.world.idx(c)] == 0;
    let is_field = |c: &Pos| (-14..=14).all(|dy| (-14..=14).all(|dx| is_open(c.offset(dx, dy)))) && s4.world.owner_at(*c) == 0;
    let all = (0..s4.world.h).flat_map(|y| (0..s4.world.w).map(move |x| Pos::new(x, y)));
    let middle = all.filter(is_field).min_by_key(|c| (c.dist(middle), c.y, c.x)).expect("no open field");
    let places = [middle.offset(-2, -5), middle.offset(3, 5)];
    let (at3, at4) = if number.is_multiple_of(2) { (places[0], places[1]) } else { (places[1], places[0]) };
    let ours = s3.spawn_for_test(0, kind, 8, s3_ground::to_s3(at3));
    let theirs: Vec<_> = (0..8)
        .map(|_| {
            let at = s4.free_cell_near(at4).unwrap();
            let id = s4.spawn_settler(2, stype, at).unwrap();
            s4.make_unit(id);
            id
        })
        .collect();
    assert_eq!(ours.len(), 8);
    let begun = m.tick();
    loop {
        m.step(&[]);
        let (s3, s4) = parts(&mut m);
        let left3 = ours.iter().filter(|id| s3.movables.get(**id).is_some()).count();
        let left4 = theirs.iter().filter(|id| s4.entities.get(**id).is_some_and(|e| e.alive && e.owner == 2)).count();
        if left3 == 0 || left4 == 0 || m.tick() - begun > 6000 {
            return Some((left3, left4, m.tick() - begun));
        }
    }
}

/// How often a tower falls, and how many of the attackers are left: soldiers of one game against
/// the tower the other one begins with, with some bowmen more inside. `S3_FIGHTS=12` tries more.
#[test]
#[ignore = "a measurement"]
fn how_even_sieges_are() {
    let fights: u64 = std::env::var("S3_FIGHTS").ok().and_then(|n| n.parse().ok()).unwrap_or(4);
    let sieges: Vec<_> = [1, 3].into_iter().flat_map(|level| [(4, 1), (8, 1), (8, 3), (16, 3)].map(|(army, inside)| (level, army, inside))).collect();
    std::thread::scope(|scope| {
        for part in sieges.chunks(4) {
            scope.spawn(move || {
                for &(level, army, inside) in part {
                    for of_s3 in [true, false] {
                        let ends: Vec<_> = (0..fights).filter_map(|i| siege(of_s3, level, army, inside, i)).collect();
                        let taken = ends.iter().filter(|e| e.0).count();
                        let left: usize = ends.iter().map(|e| e.1).sum();
                        let name = if of_s3 { "III attacks IV" } else { "IV attacks III" };
                        println!("{name}, {army} of level {level} against {inside} inside: taken {taken} of {}, left {left}: {ends:?}", ends.len());
                    }
                }
            });
        }
    });
}

/// Whether the tower falls, how many attackers are left and after how many ticks.
fn siege(of_s3: bool, level: u8, army: usize, inside: usize, number: u64) -> Option<(bool, usize, u32)> {
    use wusel_s3::kinds::Arm;
    let (mut m, _) = begin(&[EGYPTIANS, MAYANS])?;
    run(&mut m, 20 + number as u32);
    let pair = *m.mixed().unwrap().s3_pairs().iter().find(|p| p.real_in_s3 != of_s3).unwrap();
    let (s3, s4) = parts(&mut m);
    // Those everybody begins with would help.
    for id in s3.field_soldiers().map(|m| m.id).collect::<Vec<_>>() {
        s3.set_health_share(id, 0, None);
    }
    for id in s4.field_soldiers().map(|(e, _)| e.id).collect::<Vec<_>>() {
        s4.set_health_share(id, 0, None);
    }
    run(&mut m, 20);
    let (s3, s4) = parts(&mut m);
    let door = s3.buildings.get(pair.s3).unwrap().door();
    let at = door.plus((6, 14));
    let swordsmen = MovableKind::soldier(Arm::Swordsman, level - 1);
    let stype = 28 + u16::from(level);
    let there = |m: &mut Match| -> usize {
        let (s3, s4) = parts(m);
        let troops = if of_s3 { s4.tower_troops(pair.s4) } else { s3.tower_troops(pair.s3) };
        troops.iter().sum::<u32>() as usize
    };
    if of_s3 {
        for _ in 1..inside {
            s4.add_soldier_to_start_tower(pair.s4, stype + 3);
        }
    } else if inside > 1 {
        s3.spawn_for_test(0, MovableKind::soldier(Arm::Bowman, level - 1), inside - 1, door);
        for _ in 1..inside {
            m.step(&[(1, S3Command::CallSoldier { building: pair.s3, arm: Arm::Bowman }.into())]);
        }
        run(&mut m, 200);
    }
    let begun = m.tick();
    let real = there(&mut m);
    let (s3, s4) = parts(&mut m);
    let mut ours = Vec::new();
    let mut theirs = Vec::new();
    if of_s3 {
        ours = s3.spawn_for_test(0, swordsmen, army, at);
        m.step(&[(1, S3Command::Move { movables: ours.clone(), to: door }.into())]);
    } else {
        for _ in 0..army {
            let at = s4.free_cell_near(s3_ground::to_s4(at)).unwrap();
            let id = s4.spawn_settler(2, stype, at).unwrap();
            s4.make_unit(id);
            theirs.push(id);
        }
        let to = s3_ground::to_s4(door).offset(1, 3);
        m.step(&[(2, S4Command::MoveUnits { player: 2, ids: theirs.clone(), to, flags: 0 }.into())]);
    }
    let attacker = if of_s3 { 1 } else { 2 };
    loop {
        m.step(&[]);
        let is_taken = !m.mixed().unwrap().s3_pairs().iter().any(|p| p.s4 == pair.s4 && p.owner != attacker);
        let (s3, s4) = parts(&mut m);
        let left = ours.iter().filter(|id| s3.movables.get(**id).is_some()).count()
            + theirs.iter().filter(|id| s4.entities.get(**id).is_some_and(|e| e.alive && e.owner == 2)).count();
        if is_taken || left == 0 || m.tick() - begun > 6000 {
            if real != inside {
                println!("({real} inside instead of {inside})");
            }
            return Some((is_taken, left, m.tick() - begun));
        }
    }
}

/// Settlers II, III and IV on one map.
#[test]
fn three_games() {
    let Some((mut m, book)) = begin(&[EGYPTIANS, MAYANS, VIKINGS]) else { return };
    assert_eq!(m.games(), [GameId::S4, GameId::S2, GameId::S3]);
    assert_eq!([1, 2, 3].map(|p| m.game_of(p)), [GameId::S3, GameId::S4, GameId::S2]);
    run(&mut m, 400);
    let mixed = m.mixed().unwrap();
    let knows = |player: u8| {
        let in_s2 = mixed.pairs().iter().any(|p| p.owner == player);
        let in_s3 = mixed.s3_pairs().iter().any(|p| p.owner == player);
        in_s2 && in_s3
    };
    assert!((1..=3).all(knows), "every game knows everybody's towers");
    let mut again = Match::from_bytes(&m.to_bytes(), &book).unwrap();
    for _ in 0..200 {
        m.step(&[]);
        again.step(&[]);
    }
    assert_eq!(again.state_hash(), m.state_hash());
    assert!((1..=3).all(|p| !m.defeated(p)));
}

/// The land of Settlers III, first with both, then only for tribes of Settlers IV.
#[test]
fn on_a_map_of_settlers_3() {
    const MAP: &str = "Map/MULTI/A256-2-Quick3.map";
    let Some((mut m, book)) = begin_on(GameId::S3, MAP, &[MAYANS, EGYPTIANS]) else { return };
    assert_eq!(m.games(), [GameId::S4, GameId::S3]);
    let map = wusel_formats_s3::map::MapFile::open(&files::folder(GameId::S3).unwrap().join(MAP)).unwrap();
    let (area, starts) = (map.area().unwrap(), map.players().unwrap());
    let (s3, s4) = parts(&mut m);
    assert_eq!((s4.world.w as u32, s4.world.h as u32), (area.size, area.size));
    for (player, start) in s4.players.iter().zip(&starts) {
        assert_eq!((player.start.x as u32, player.start.y as u32), (start.start_x, start.start_y));
    }
    let land = s3.land().unwrap();
    let (mut same, mut trees, mut all_trees) = (0, 0, 0);
    for (p, tile) in land.places().zip(&area.tiles) {
        same += usize::from(land.height(p) == tile.height);
        let is_tree = matches!(wusel_formats_s3::map::types::map_object(tile.object), Some(wusel_formats_s3::map::types::MapObject::Tree(_)));
        all_trees += usize::from(is_tree);
        trees += usize::from(is_tree && matches!(land.shared(p), Shared::Tree { .. }));
    }
    println!("heights {same} of {}, trees {trees} of {all_trees}", area.tiles.len());
    assert!(same * 100 > area.tiles.len() * 98 && trees * 100 > all_trees * 95);
    assert_eq!(m.mixed().unwrap().s3_pairs().len(), 2, "each has a tower");
    run(&mut m, 300);
    let again = Match::from_bytes(&m.to_bytes(), &book).unwrap();
    assert_eq!(again.state_hash(), m.state_hash());
    let steeper = |m: &Match| m.s4().unwrap().steeper();
    assert_eq!((steeper(&m), steeper(&again)), (STEEPER, STEEPER));

    let (mut m, book) = begin_on(GameId::S3, MAP, &[MAYANS, MAYANS]).unwrap();
    assert_eq!(m.games(), [GameId::S4]);
    m.step(&[]);
    assert_eq!((steeper(&m), steeper(&Match::from_bytes(&m.to_bytes(), &book).unwrap())), (STEEPER, STEEPER));
    let Some((m, _)) = begin(&[EGYPTIANS, MAYANS]) else { return };
    assert_eq!(steeper(&m), 0, "its own hills are as they are");
}
