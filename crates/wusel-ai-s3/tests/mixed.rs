// SPDX-License-Identifier: GPL-3.0-or-later

//! A computer player of Settlers III against the one of Settlers IV, on a map of Settlers III.
//! Without the files of both games the test does nothing.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;
use wusel_match::ai::{Computer, Crew};
use wusel_match::setup::{MapData, Setup, Tribe};
use wusel_match::{GameId, Match, Rulebook, files};

/// Built without optimization: it is slow then, and the tests make allowances for it.
const SLOW: bool = cfg!(debug_assertions) && option_env!("WUSEL_OPTIMISED").is_none();

/// Towers taken by the player of Settlers III and the one of Settlers IV, and after how many ticks
/// the first one was.
type End = ([u32; 2], Option<u32>);

#[test]
fn towers_change_hands_in_both_games() {
    let (Some(of_s3), Some(of_s4)) = (&files::folder(GameId::S3), &files::folder(GameId::S4)) else {
        eprintln!("skipped: no Settlers III or IV");
        return;
    };
    wusel_ai_s3::register();
    // One match alone may end before anybody has taken anything: then there is another.
    // (`WUSEL_DEEP=1`: both.)
    let seeds: &[u32] = if SLOW { &[1] } else { &[1, 2] };
    let deep = std::env::var_os("WUSEL_DEEP").is_some();
    // Without optimization the fights would take minutes. Otherwise an hour of the game: both train
    // soldiers before the first attack, which comes after some fifty minutes.
    let end = if SLOW { 2_000 } else { 72_000 };
    // (at the usual pace the first attack comes much later)
    let taken = |ends: &[End]| ends.iter().any(|end| end.1.is_some());
    let mut ends = Vec::new();
    for &seed in seeds {
        if deep || !taken(&ends) {
            ends.push(one_match(of_s3, of_s4, seed, true, end));
        }
    }
    println!("{ends:?}");
    assert!(SLOW || taken(&ends), "{ends:?}");
}

/// At the usual pace.
#[test]
#[ignore = "a measurement"]
fn when_towers_change_hands() {
    let (Some(of_s3), Some(of_s4)) = (&files::folder(GameId::S3), &files::folder(GameId::S4)) else { return };
    wusel_ai_s3::register();
    std::thread::scope(|scope| {
        for seed in [1, 2] {
            scope.spawn(move || println!("{:?}", one_match(of_s3, of_s4, seed, false, 90_000)));
        }
    });
}

fn one_match(of_s3: &Path, of_s4: &Path, seed: u32, quick_steps: bool, end: u32) -> End {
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
    setup.set_options(vec![("quick_steps".to_string(), i32::from(quick_steps))]);
    let mut m = setup.begin(&map, Some(&path), &book, seed.into()).unwrap();
    let mut crew = Crew::default();

    let (mut owners, mut changed) = (BTreeMap::new(), BTreeMap::new());
    let (mut taken, mut first) = ([0; 2], None);
    let deep = std::env::var_os("WUSEL_DEEP").is_some();
    while m.tick() < end - 1000 {
        // a while after the first tower has changed hands all has been seen
        if !deep && first.is_some_and(|t| t + 3000 < m.tick()) {
            break;
        }
        let orders = crew.think(&m);
        m.step(&orders);
        let mixed = m.mixed().unwrap();
        for pair in mixed.s3_pairs() {
            if owners.insert(pair.s3, pair.owner).is_some_and(|before| before != pair.owner) {
                // (one that goes back at once was taken in one of the games only)
                let before = changed.insert(pair.s3, m.tick());
                assert!(before.is_none_or(|t| t + 20 < m.tick()), "tick {}: {pair:?} goes back and forth", m.tick());
                taken[usize::from(pair.owner) - 1] += 1;
                first = first.or(Some(m.tick()));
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
    let end = m.tick() + 1000;
    while m.tick() < end {
        let orders = crew.think(&m);
        m.step(&orders);
        again.step(&orders);
        assert_eq!(again.state_hash(), m.state_hash(), "tick {}", m.tick());
    }
    (taken, first)
}
