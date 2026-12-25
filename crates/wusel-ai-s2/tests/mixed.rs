// SPDX-License-Identifier: GPL-3.0-or-later

//! A computer player of Settlers II against the one of Settlers IV, on a map of Settlers IV.
//! Without its files the test does nothing.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;
use wusel_match::ai::{Computer, Crew};
use wusel_match::setup::{MapData, Setup, Tribe};
use wusel_match::{GameId, Match, Rulebook, files};

/// Built without optimization: it is slow then, and the tests make allowances for it.
const SLOW: bool = cfg!(debug_assertions) && option_env!("WUSEL_OPTIMISED").is_none();

#[test]
fn towers_change_hands_in_both_games() {
    let Some(folder) = &files::folder(GameId::S4) else {
        eprintln!("skipped: no Settlers IV");
        return;
    };
    wusel_ai_s2::register();
    let both = |ends: &[End]| (0..2).all(|side| ends.iter().any(|end| end.taken[side] > 0));
    // One match alone may end before the weaker side has taken anything: then there is another.
    // (`WUSEL_DEEP=1`: all of them.)
    let seeds: &[u32] = if SLOW { &[1] } else { &[3, 2, 4] };
    let deep = std::env::var_os("WUSEL_DEEP").is_some();
    let mut ends = Vec::new();
    for &seed in seeds {
        if deep || !both(&ends) {
            ends.push(one_match(folder, seed));
        }
    }
    println!("{ends:?}");
    assert!(SLOW || both(&ends), "{ends:?}");
}

#[derive(Debug)]
struct End {
    /// Towers taken by the player of Settlers II and the one of Settlers IV.
    taken: [u32; 2],
}

fn one_match(folder: &Path, seed: u32) -> End {
    let path = folder.join("Map/Multiplayer/Rush Puppy.map");
    let map = MapData::open(GameId::S4, &path).unwrap();
    let book = Rulebook { s4: Some(Arc::new(wusel_game::rules::Rules::load(folder, true).unwrap())), wl: None };
    let mut setup = Setup::for_map(&map, "Test", "Host", vec![GameId::S2, GameId::S4]).unwrap();
    let players = [(Tribe { game: GameId::S2, number: 2 }, Some(Computer::new("aijh", 3))), (Tribe { game: GameId::S4, number: 1 }, None)];
    for (i, (tribe, computer)) in players.into_iter().enumerate() {
        let place = &mut setup.places[i];
        (place.tribe, place.team) = (Some(tribe), i as u8 + 1);
        place.computer = computer.or_else(|| wusel_match::ai::stand_in(tribe));
    }
    // (the original's computer player of this level stays at home: on this map it has no soldiers
    // but those it begins with, and its economy comes to a stop after half an hour)
    setup.options = ["make_way", "sturdy_computers"].map(|key| (key.to_owned(), 1)).to_vec();
    let mut m = setup.begin(&map, Some(&path), &book, seed.into()).unwrap();
    let mut crew = Crew::default();
    // (without optimization the fights would take minutes)
    let end = if SLOW { 3_000 } else { 72_000 };
    let deep = std::env::var_os("WUSEL_DEEP").is_some();

    let (mut owners, mut changed) = (BTreeMap::new(), BTreeMap::new());
    let (mut taken, mut first) = ([0; 2], [None::<u32>; 2]);
    while m.tick() < end - 1000 {
        // once both have taken something, and gone on with it for a while, all has been seen
        if !deep && first.iter().all(|t| t.is_some_and(|t| t + 3000 < m.tick())) {
            break;
        }
        let orders = crew.think(&m);
        m.step(&orders);
        let mixed = m.mixed().unwrap();
        for pair in mixed.pairs() {
            if owners.insert(pair.s2, pair.owner).is_some_and(|before| before != pair.owner) {
                // (one that goes back at once was taken in one of the games only)
                let before = changed.insert(pair.s2, m.tick());
                assert!(before.is_none_or(|t| t + 20 < m.tick()), "tick {}: {pair:?} goes back and forth", m.tick());
                let side = usize::from(pair.owner) - 1;
                taken[side] += 1;
                first[side] = first[side].or(Some(m.tick()));
            }
        }
        if m.tick() % 50 == 0 {
            assert_eq!(mixed.check(), Vec::<String>::new(), "tick {}", m.tick());
        }
    }
    let mixed = m.mixed().unwrap();
    for player in [1, 2] {
        let out = m.defeated(player);
        assert_eq!((mixed.s2().unwrap().players[usize::from(player) - 1].defeated, mixed.s4.defeated(player)), (out, out));
    }

    // A match that is loaded goes on the same with the same orders.
    let mut again = Match::from_bytes(&m.to_bytes(), &book).unwrap();
    assert_eq!(again.state_hash(), m.state_hash());
    let ticks = m.tick() + 1000;
    while m.tick() < ticks {
        let orders = crew.think(&m);
        m.step(&orders);
        again.step(&orders);
        assert_eq!(again.state_hash(), m.state_hash(), "tick {}", m.tick());
    }
    println!("{seed}: taken {taken:?}, the first after {first:?}, {ticks} ticks");
    End { taken }
}
