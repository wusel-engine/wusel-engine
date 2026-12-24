//! They need the files of Settlers IV, else they do nothing.

use super::*;
use crate::setup::{Device, MapData, Setup, Tribe, Wish};
use crate::{GameId, Match, Order, Rulebook, files};
use std::path::PathBuf;
use std::sync::Arc;
use wusel_game::nature;
use wusel_s2::commands::Command as S2Command;
use wusel_s2::data::BuildingType;
use wusel_s2::guests::Nature;

/// Player 1 with Vikings of Settlers II, player 2 with Mayans of Settlers IV.
fn begin() -> Option<(Match, Rulebook)> {
    let Some(folder) = files::folder(GameId::S4) else {
        eprintln!("skipped: no Settlers IV");
        return None;
    };
    let path: PathBuf = folder.join("Map/Multiplayer/Rush Me.map");
    let map = MapData::open(GameId::S4, &path).unwrap();
    let book = Rulebook { s4: Some(Arc::new(wusel_game::rules::Rules::load(&folder, true).unwrap())), wl: None };
    let mut setup = Setup::for_map(&map, "Test", "Host", vec![GameId::S2, GameId::S4]).unwrap();
    setup.add_machine(1, "Guest");
    setup.apply(1, Wish::Files { games: vec![GameId::S2, GameId::S4] });
    for (machine, tribe) in [Tribe { game: GameId::S2, number: 1 }, Tribe { game: GameId::S4, number: 2 }].into_iter().enumerate() {
        let n = machine as u8 + 1;
        assert!(setup.tribes(n).contains(&tribe));
        setup.apply(machine as u32, Wish::Join { local: 0, name: format!("P{n}"), device: Device::Mouse });
        setup.apply(machine as u32, Wish::Tribe { local: 0, tribe: Some(tribe) });
        setup.apply(machine as u32, Wish::Ready { local: 0, on: true });
        setup.places[usize::from(n) - 1].team = n;
    }
    assert_eq!((setup.games(), setup.problems()), (vec![GameId::S4, GameId::S2], vec![]));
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

fn parts(m: &mut Match) -> &mut Mixed {
    let crate::Part::Mixed(mixed) = &mut m.part else { panic!("no mixed match") };
    mixed
}

#[test]
fn both_start_and_go_on_after_loading() {
    let Some((mut m, book)) = begin() else { return };
    assert_eq!(m.games(), [GameId::S4, GameId::S2]);
    let mixed = m.mixed().unwrap();
    assert!(mixed.plays_s2(1) && !mixed.plays_s2(2) && !mixed.plays_s2(3));
    assert_eq!(mixed.s2.as_ref().unwrap().players[0].warehouses.len(), 1);
    assert!(mixed.s2.as_ref().unwrap().players[1].warehouses.is_empty() && !mixed.s2.as_ref().unwrap().players[1].military.is_empty());
    assert!(mixed.s4.count_settlers(1, wusel_game::ids::settler::CARRIER) == 0);
    assert!(mixed.s4.count_settlers(2, wusel_game::ids::settler::CARRIER) > 0);

    // An order for each game, and one from somebody who does not play it.
    let mut probe = mixed.s2.as_ref().unwrap().clone();
    let at = wusel_s2::opening::build_near_headquarters(&mut probe, 0, BuildingType::Woodcutter).unwrap();
    let order = || Order::from(S2Command::Build { building: BuildingType::Woodcutter, at });
    m.step(&[(1, order()), (2, order())]);
    assert_eq!(m.s2().unwrap().players[0].sites.len(), 1);
    assert!(m.s2().unwrap().players[1].sites.is_empty());

    run(&mut m, 300);
    let mut again = Match::from_bytes(&m.to_bytes(), &book).unwrap();
    assert_eq!(again.state_hash(), m.state_hash());
    for _ in 0..300 {
        m.step(&[]);
        again.step(&[]);
    }
    assert_eq!((again.state_hash(), again.tick()), (m.state_hash(), m.tick()));
    assert!(!m.defeated(1) && !m.defeated(2));
}

#[test]
fn trees_and_stones_stand_in_both() {
    let Some((mut m, _)) = begin() else { return };
    let mixed = parts(&mut m);
    let grid = mixed.rest.grid.clone();
    let trees = |s4: &Game, p: Pt| {
        grid.cells(p).filter(|&c| nature::is_tree(s4.world.deco[s4.world.idx(c)]) && s4.world.deco_stage[s4.world.idx(c)] <= 3).count()
    };
    let stones = |s4: &Game, p: Pt| -> u32 {
        let of = |r: u8| if r >> 4 == nature::RES_STONE >> 4 { u32::from(r & 15) } else { 0 };
        grid.cells(p).map(|c| of(s4.world.resource[s4.world.idx(c)])).sum()
    };
    let size = mixed.s2.as_ref().unwrap().world.size();
    let tree = size.points().find(|&p| mixed.s2.as_ref().unwrap().nature_at(p) == Nature::Tree && trees(&mixed.s4, p) == 1).unwrap();
    let stone = size.points().find(|&p| matches!(mixed.s2.as_ref().unwrap().nature_at(p), Nature::Granite(2..))).unwrap();
    let there = stones(&mixed.s4, stone);
    let Nature::Granite(blocks) = mixed.s2.as_ref().unwrap().nature_at(stone) else { unreachable!() };
    assert_eq!(u32::from(blocks), there.min(u32::from(Nature::MOST_BLOCKS)));

    // Felled and hewn in Settlers II.
    mixed.s2.as_mut().unwrap().set_nature(tree, Nature::Nothing);
    mixed.s2.as_mut().unwrap().set_nature(stone, Nature::Granite(blocks - 1));
    run(&mut m, 40);
    let mixed = parts(&mut m);
    assert_eq!((trees(&mixed.s4, tree), mixed.s2.as_ref().unwrap().nature_at(tree)), (0, Nature::Nothing));
    assert_eq!(stones(&mixed.s4, stone), there - 1);

    // Planted in Settlers II.
    let free = size.points().find(|&p| {
        mixed.s2.as_ref().unwrap().nature_at(p) == Nature::Nothing
            && mixed.s2.as_ref().unwrap().world.reachable(p)
            && grid.has_land(p)
            && trees(&mixed.s4, p) == 0
            && grid.cells(p).all(|c| mixed.s4.world.free(c) && mixed.s4.world.owner[mixed.s4.world.idx(c)] == 0)
    });
    let free = free.unwrap();
    mixed.s2.as_mut().unwrap().set_nature(free, Nature::Tree);
    run(&mut m, 20);
    assert_eq!(trees(&parts(&mut m).s4, free), 1);
}

#[test]
fn soldiers_fall_in_both() {
    let Some((mut m, _)) = begin() else { return };
    run(&mut m, 20);
    let mixed = parts(&mut m);
    // The headquarters stands in Settlers IV as a tower full of soldiers.
    let pair = *mixed.pairs().iter().find(|p| p.real_in_s2).unwrap();
    let before = mixed.s2.as_ref().unwrap().troops_by_rank(pair.s2).iter().sum::<u32>();
    let shown: u32 = mixed.s4.tower_troops(pair.s4).iter().sum();
    assert!(before > 0 && shown > 0 && shown <= before);
    assert!(mixed.s4.defender_falls(pair.s4, 0..3));
    m.step(&[]);
    let mixed = parts(&mut m);
    assert_eq!(mixed.s2.as_ref().unwrap().troops_by_rank(pair.s2).iter().sum::<u32>(), before - 1);
    assert_eq!(mixed.s4.tower_troops(pair.s4).iter().sum::<u32>(), shown.min(before - 1));
    run(&mut m, 20);
}

/// Whoever has no tower left is out of the match in both games.
#[test]
fn without_towers_a_player_is_out_in_both() {
    let Some((mut m, _)) = begin() else { return };
    run(&mut m, 20);
    let own: Vec<_> = m.mixed().unwrap().pairs().iter().filter(|p| p.owner == 2).map(|p| p.s4).collect();
    assert!(!own.is_empty() && !m.defeated(2));
    let orders: Vec<_> = own.into_iter().map(|id| (2, Order::from(wusel_game::game::Command::Demolish { id }))).collect();
    m.step(&orders);
    run(&mut m, 200);
    assert!(m.defeated(2) && !m.defeated(1));
    let mixed = m.mixed().unwrap();
    let s2 = mixed.s2().unwrap();
    assert!(s2.players[1].defeated && mixed.s4.defeated(2) && !s2.players[0].defeated && !mixed.s4.defeated(1));
}

/// Soldiers of Settlers IV at a headquarters of Settlers II, in peace and after it.
#[test]
fn peace_holds_between_the_games() {
    let Some((mut m, _)) = begin() else { return };
    let mixed = parts(&mut m);
    mixed.s4.tweaks.agreed.peace = 1;
    mixed.s2.as_mut().unwrap().settings.options.peace = 1;
    run(&mut m, 20);
    let mixed = parts(&mut m);
    let pair = *mixed.pairs().iter().find(|p| p.real_in_s2).unwrap();
    let door = mixed.s4.entities.get(pair.s4).unwrap().pos;
    let mut army = Vec::new();
    for _ in 0..20 {
        let at = mixed.s4.free_cell_near(door.offset(6, 12)).unwrap();
        let id = mixed.s4.spawn_settler(2, 31, at).unwrap();
        mixed.s4.make_unit(id);
        army.push(id);
    }
    let march = [(2, Order::from(wusel_game::game::Command::MoveUnits { player: 2, ids: army, to: door.offset(1, 4), flags: 0 }))];
    let troops = |m: &mut Match| parts(m).s2.as_ref().unwrap().troops_by_rank(pair.s2).iter().sum::<u32>();
    // (they get recruits, so there may be more of them, but nobody falls)
    let mut last = troops(&mut m);
    assert!(last > 0);
    m.step(&march);
    while parts(&mut m).s4.peace_left() > 1 {
        run(&mut m, 1);
        let now = troops(&mut m);
        assert!(now >= last, "somebody falls in tick {}: {last} → {now}", m.tick());
        last = now;
    }
    run(&mut m, 2);
    m.step(&march);
    for _ in 0..4000 {
        run(&mut m, 1);
        let is_taken = !parts(&mut m).pairs().iter().any(|p| p.s2 == pair.s2 && p.owner == 1);
        let now = troops(&mut m);
        if is_taken || now < last {
            return;
        }
        last = now;
    }
    panic!("they still do not fight");
}
