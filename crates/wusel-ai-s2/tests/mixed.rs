// SPDX-License-Identifier: GPL-3.0-or-later

//! A computer player of Settlers II against the one of Settlers IV, on a map of Settlers IV.
//! Without its files the test does nothing.

use std::collections::BTreeMap;
use std::sync::Arc;
use wusel_match::ai::{Computer, Crew};
use wusel_match::setup::{MapData, Setup, Tribe};
use wusel_match::{GameId, Match, Rulebook, files};

fn play(m: &mut Match, crew: &mut Crew, until: u32, mut each: impl FnMut(&Match)) {
    while m.tick() < until {
        let orders = crew.think(m);
        m.step(&orders);
        each(m);
    }
}

#[test]
fn towers_change_hands_in_both_games() {
    let Some(folder) = files::folder(GameId::S4) else {
        eprintln!("skipped: no Settlers IV");
        return;
    };
    wusel_ai_s2::register();
    let path = folder.join("Map/Multiplayer/Rush Puppy.map");
    let map = MapData::open(GameId::S4, &path).unwrap();
    let book = Rulebook { s4: Some(Arc::new(wusel_game::rules::Rules::load(&folder, true).unwrap())), wl: None };
    let mut setup = Setup::for_map(&map, "Test", "Host", vec![GameId::S2, GameId::S4]).unwrap();
    let players = [(Tribe { game: GameId::S2, number: 2 }, Some(Computer::new("aijh", 3))), (Tribe { game: GameId::S4, number: 1 }, None)];
    for (i, (tribe, computer)) in players.into_iter().enumerate() {
        let place = &mut setup.places[i];
        (place.tribe, place.team) = (Some(tribe), i as u8 + 1);
        place.computer = computer.or_else(|| wusel_match::ai::stand_in(tribe));
    }
    let mut m = setup.begin(&map, Some(&path), &book, 1).unwrap();
    let mut crew = Crew::default();
    // (without optimization the fights would take minutes)
    let end = if cfg!(debug_assertions) { 3_000 } else { 72_000 };

    let mut owners = BTreeMap::new();
    let mut taken = [0; 2];
    play(&mut m, &mut crew, end - 1000, |m| {
        let mixed = m.mixed().unwrap();
        for pair in mixed.pairs() {
            if owners.insert(pair.s2, pair.owner).is_some_and(|before| before != pair.owner) {
                taken[usize::from(pair.owner) - 1] += 1;
            }
        }
        if m.tick() % 50 == 0 {
            assert_eq!(mixed.check(), Vec::<String>::new(), "tick {}", m.tick());
        }
    });
    println!("taken: {taken:?}, out: {} {}", m.defeated(1), m.defeated(2));
    if !cfg!(debug_assertions) {
        assert!(taken.iter().all(|&t| t > 0), "{taken:?}");
        assert!(m.defeated(2) && !m.defeated(1));
        let mixed = m.mixed().unwrap();
        assert!(mixed.s2.players[1].defeated && mixed.s4.defeated(2) && !mixed.s4.defeated(1));
    }

    // A match that is loaded goes on the same with the same orders.
    let mut again = Match::from_bytes(&m.to_bytes(), &book).unwrap();
    assert_eq!(again.state_hash(), m.state_hash());
    while m.tick() < end {
        let orders = crew.think(&m);
        m.step(&orders);
        again.step(&orders);
        assert_eq!(again.state_hash(), m.state_hash(), "tick {}", m.tick());
    }
}
