// SPDX-License-Identifier: GPL-3.0-or-later

//! A computer player of Settlers III against the one of Settlers IV, on a map of Settlers III.
//! Without the files of both games the test does nothing.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;
use wusel_match::ai::{Computer, Crew};
use wusel_match::setup::{MapData, Setup, Tribe};
use wusel_match::{GameId, Match, Rulebook, files};

#[derive(Debug)]
struct End {
    /// Towers taken by the player of Settlers III and the one of Settlers IV.
    taken: [u32; 2],
}

#[test]
fn towers_change_hands_in_both_games() {
    let (Some(of_s3), Some(of_s4)) = (&files::folder(GameId::S3), &files::folder(GameId::S4)) else {
        eprintln!("skipped: no Settlers III or IV");
        return;
    };
    wusel_ai_s3::register();
    // One match alone may end before the weaker side has taken anything.
    let seeds: &[u32] = if cfg!(debug_assertions) { &[1] } else { &[1, 2] };
    let ends: Vec<End> = std::thread::scope(|scope| {
        let runs: Vec<_> = seeds.iter().map(|&seed| scope.spawn(move || one_match(of_s3, of_s4, seed))).collect();
        runs.into_iter().map(|run| run.join().unwrap()).collect()
    });
    println!("{ends:?}");
    if !cfg!(debug_assertions) {
        assert!(ends.iter().any(|end| end.taken != [0, 0]), "{ends:?}");
    }
}

fn one_match(of_s3: &Path, of_s4: &Path, seed: u32) -> End {
    // (with enough stones for both: on some maps of Settlers IV they come from mines, which
    // Settlers III does not have)
    let path = of_s3.join("Map/MULTI/A256-2-Quick3.map");
    let map = MapData::open(GameId::S3, &path).unwrap();
    let book = Rulebook { s4: Some(Arc::new(wusel_game::rules::Rules::load(of_s4, true).unwrap())), wl: None };
    let mut setup = Setup::for_map(&map, "Test", "Host", vec![GameId::S3, GameId::S4]).unwrap();
    let players = [(Tribe { game: GameId::S3, number: 0 }, Some(Computer::new("jsettlers", 4))), (Tribe { game: GameId::S4, number: 1 }, None)];
    for (i, (tribe, computer)) in players.into_iter().enumerate() {
        let place = &mut setup.places[i];
        (place.tribe, place.team) = (Some(tribe), i as u8 + 1);
        place.computer = computer.or_else(|| wusel_match::ai::stand_in(tribe));
    }
    let mut m = setup.begin(&map, Some(&path), &book, seed.into()).unwrap();
    let mut crew = Crew::default();
    // (without optimization the fights would take minutes)
    let end = if cfg!(debug_assertions) { 2_000 } else { 48_000 };

    let mut owners = BTreeMap::new();
    let mut taken = [0; 2];
    while m.tick() < end - 1000 {
        let orders = crew.think(&m);
        m.step(&orders);
        let mixed = m.mixed().unwrap();
        for pair in mixed.s3_pairs() {
            if owners.insert(pair.s3, pair.owner).is_some_and(|before| before != pair.owner) {
                taken[usize::from(pair.owner) - 1] += 1;
            }
        }
        if m.tick() % 50 == 0 {
            assert_eq!(mixed.check(), Vec::<String>::new(), "tick {}", m.tick());
        }
    }
    let mixed = m.mixed().unwrap();
    for player in [1, 2] {
        let out = m.defeated(player);
        assert_eq!((mixed.s3().unwrap().players[usize::from(player) - 1].lost, mixed.s4.defeated(player)), (out, out));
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
    End { taken }
}
