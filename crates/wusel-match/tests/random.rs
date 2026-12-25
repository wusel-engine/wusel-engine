// SPDX-License-Identifier: GPL-3.0-or-later

//! Matches on the random maps that Settlers IV makes of a key. There is no file of them: all that
//! is known is the name.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use wusel_game::randmap::Params;
use wusel_match::ai::{Computer, S4_OWN};
use wusel_match::chronicle::Number;
use wusel_match::setup::{Device, MapData, Setup, Wish, random};
use wusel_match::{GameId, Match, Rulebook, files};

/// One person who does nothing, the others are computer players.
fn begin(path: &Path, book: &Rulebook) -> Match {
    let map = MapData::open(GameId::S4, path).unwrap();
    let mut s = Setup::for_map(&map, "RD_", "Host", vec![GameId::S4]).unwrap();
    s.apply(0, Wish::Join { local: 0, name: "Ann".into(), device: Device::Mouse });
    let all = s.places.len() as u8;
    for n in 2..=all {
        assert!(s.set_computer(n, Some(Computer::new(S4_OWN, 2))));
    }
    assert_eq!((s.players(), s.problems()), ((1..=all).collect(), vec![]), "{path:?}");
    s.begin(&map, Some(path), book, 7).unwrap()
}

#[test]
fn everybody_can_settle_there() {
    let Some(folder) = files::folder(GameId::S4) else { return eprintln!("skipped: no Settlers IV") };
    let book = Rulebook { s4: Some(Arc::new(wusel_game::rules::Rules::load(&folder, true).unwrap())), wl: None };
    let small = Params { seed: 7, size: 256, land: 90, minerals: 15, mirror: 0, players: 2 };
    let fair = Params { seed: 4711, size: 320, land: 70, minerals: 10, mirror: 3, players: 4 };
    let paths: Vec<PathBuf> = [small, fair].iter().map(random::path_of).collect();
    std::thread::scope(|s| {
        for (path, params) in paths.iter().zip([small, fair]) {
            let book = &book;
            s.spawn(move || {
                let mut a = begin(path, book);
                assert_eq!(a.players() as u32, params.players);
                let at_start: Vec<u32> = a.samples().iter().map(|n| n[Number::Buildings as usize]).collect();
                for _ in 0..4000 {
                    a.step(&[]);
                }
                // a savegame, a replay and whoever joins get the whole state, not the name
                let mut b = Match::from_bytes(&a.to_bytes(), book).unwrap();
                for m in [&mut a, &mut b] {
                    for _ in 0..8000 {
                        m.step(&[]);
                    }
                }
                assert_eq!(a.state_hash(), b.state_hash(), "{path:?}");
                for player in 2..=a.players() as u8 {
                    let now = a.samples()[usize::from(player) - 1][Number::Buildings as usize];
                    println!("{}: player {player} has {now} buildings", path.display());
                    assert!(!a.defeated(player) && now >= at_start[usize::from(player) - 1] + 5, "{path:?}: player {player} has {now} buildings");
                }
            });
        }
    });
}

/// The names our own maps had stay what they were, also for more players than the original has.
#[test]
fn earlier_names() {
    let p = Params { seed: 3, size: 512, players: 12, ..Default::default() };
    assert_eq!(random::path_of(&p), Path::new(&wusel_game::randmap::name_of(&p)));
    assert_eq!(random::path_of(&Params { players: 8, ..p }).extension().unwrap(), "s4world");
    for name in [&random::path_of(&p), &random::path_of(&Params { players: 8, ..p })] {
        assert!(random::is_name(name), "{name:?}");
    }
    assert!(!random::is_name(Path::new("Aeneas.map")));
    let map = MapData::open(GameId::S4, Path::new(&wusel_game::randmap::name_of(&p))).unwrap();
    assert_eq!(Setup::for_map(&map, "", "", vec![GameId::S4]).unwrap().places.len(), 12);
}

/// Settlers III: the same names for everything that is arranged, and a savegame that needs none.
#[test]
fn like_those_of_settlers_iii() {
    let path = Path::new("RD_1G4000.s3world");
    assert!(random::is_name(path));
    let map = MapData::open(GameId::S3, path).unwrap();
    let mut s = Setup::for_map(&map, "RD_", "Host", vec![GameId::S3]).unwrap();
    for (local, name) in ["Ann", "Ben"].into_iter().enumerate() {
        s.apply(0, Wish::Join { local: local as u8, name: name.into(), device: Device::Mouse });
    }
    assert_eq!((s.players(), s.problems()), (vec![1, 2], vec![]));
    let book = Rulebook::default();
    let mut a = s.begin(&map, Some(path), &book, 7).unwrap();
    let sample = a.samples()[1];
    assert!(sample[Number::Buildings as usize] > 0 && sample[Number::Settlers as usize] > 10, "{sample:?}");
    for _ in 0..500 {
        a.step(&[]);
    }
    let mut b = Match::from_bytes(&a.to_bytes(), &book).unwrap();
    for m in [&mut a, &mut b] {
        for _ in 0..500 {
            m.step(&[]);
        }
    }
    assert_eq!(a.state_hash(), b.state_hash());
    assert!(!a.defeated(1) && !a.defeated(2));
}
