// SPDX-License-Identifier: GPL-3.0-or-later

//! What the host gives a player as an advantage or a burden reaches the rules of Settlers III and
//! IV, also with tribes of both on one map, for people and computer players; it is part of the
//! savegame. Skipped without the games' files.

use wusel_match::setup::{Device, MapData, Setup, Tribe, Wish};
use wusel_match::{GameId, Handicap, Match, Rulebook, ai, files};

const OWN: Handicap = Handicap { strength: -20, health: 50, settlers: -30 };

fn join(s: &mut Setup, machine: u32) {
    if machine > 0 {
        s.add_machine(machine, "Guest");
        s.apply(machine, Wish::Files { games: files::installed() });
    }
    assert!(s.apply(machine, Wish::Join { local: 0, name: format!("P{machine}"), device: Device::Mouse }));
}

/// Health of all soldiers of a player in the rules of both games.
fn health(m: &Match, player: u8) -> [i64; 2] {
    let s3 = m.s3().map_or(0, |g| {
        g.movables.iter().filter(|m| m.player + 1 == player && m.kind.is_soldier()).map(|m| i64::from(m.health)).sum()
    });
    let s4 = m.s4().map_or(0, |g| {
        let own = g.mil.units.keys().filter_map(|id| g.entities.get(*id)).filter(|e| e.alive && e.owner == player);
        own.map(|e| i64::from(e.health)).sum()
    });
    [s3, s4]
}

#[test]
fn everybody_begins_with_theirs() {
    let s4 = files::folder(GameId::S4).map(|f| std::sync::Arc::new(wusel_game::rules::Rules::load(&f, true).unwrap()));
    if s4.is_none() || files::folder(GameId::S3).is_none() {
        eprintln!("skipped: no Settlers III or IV");
        return;
    }
    wusel_ai_s3::register();
    let book = Rulebook { s4, wl: None };
    for game in [GameId::S3, GameId::S4] {
        let place = if game == GameId::S3 { "Map/MULTI" } else { "Map/Multiplayer" };
        let mut maps: Vec<_> = std::fs::read_dir(files::folder(game).unwrap().join(place)).unwrap().flatten().map(|e| e.path()).collect();
        maps.sort();
        let (path, map) = maps
            .into_iter()
            .filter_map(|p| MapData::open(game, &p).ok().map(|m| (p, m)))
            .find(|(_, m)| Setup::for_map(m, "Test", "Host", files::installed()).is_ok_and(|s| s.places.len() > 2))
            .unwrap();
        let other = if game == GameId::S3 { GameId::S4 } else { GameId::S3 };
        for neighbour in [game, other] {
            let name = format!("{game:?} with somebody of {neighbour:?}");
            let mut s = Setup::for_map(&map, "Test", "Host", files::installed()).unwrap();
            s.set_options(vec![("handicap".into(), 1), ("more_tribes".into(), 1)]);
            join(&mut s, 0);
            join(&mut s, 1);
            assert!(s.apply(0, Wish::Tribe { local: 0, tribe: Some(Tribe { game, number: 0 }) }), "{name}");
            assert!(s.apply(1, Wish::Tribe { local: 0, tribe: Some(Tribe { game: neighbour, number: 1 }) }), "{name}");
            let computer = ai::for_tribe(Tribe { game, number: 1 }).first().map(|a| ai::Computer::new(&a.about().id, 1)).expect("a computer player");
            assert!(s.set_computer(3, Some(computer)), "{name}");
            let usual = s.begin(&map, Some(&path), &book, 5).unwrap();
            assert!(s.set_handicap(2, OWN) && s.set_handicap(3, Handicap::HARDCORE), "{name}");
            let m = s.begin(&map, Some(&path), &book, 5).unwrap();
            assert_eq!([1, 2, 3].map(|n| m.handicap(n)), [Handicap::NONE, OWN, Handicap::HARDCORE], "{name}");
            assert_ne!(m.state_hash(), usual.state_hash(), "{name}");
            // both games of a mixed match know the health of all soldiers
            for (n, percent) in [(1, 100), (2, 150), (3, 120)] {
                for (rules, (now, before)) in health(&m, n).into_iter().zip(health(&usual, n)).enumerate() {
                    let expected = before * percent / 100;
                    assert!((now - expected).abs() * 50 <= expected, "{name}: player {n}, rules {rules}: {before} → {now}");
                }
            }
            // everybody computes the same, also after loading
            let mut again = Match::from_bytes(&m.to_bytes(), &book).unwrap();
            let mut elsewhere = s.begin(&map, Some(&path), &book, 5).unwrap();
            let mut m = m;
            for _ in 0..300 {
                [&mut m, &mut again, &mut elsewhere].into_iter().for_each(|m| m.step(&[]));
            }
            assert_eq!((again.state_hash(), elsewhere.state_hash()), (m.state_hash(), m.state_hash()), "{name}");
            assert_eq!(again.handicap(2), OWN, "{name}");
            // without the option nobody has one
            s.set_options(vec![("more_tribes".into(), 1)]);
            assert_eq!(s.handicap(2), Handicap::NONE);
            assert_eq!(s.begin(&map, Some(&path), &book, 5).unwrap().state_hash(), usual.state_hash(), "{name}");
        }
    }
}

/// Whoever sits down elsewhere takes theirs along, and whoever comes to a place where a computer
/// player was removed has none.
#[test]
fn it_belongs_to_whoever_plays() {
    let map = wusel_match::setup::Map { game: GameId::S3, name: "Somewhere".into(), checksum: 1 };
    let mut s = Setup::new(map, vec![None; 4], "Host", vec![GameId::S3]);
    s.set_options(vec![("handicap".into(), 1)]);
    join(&mut s, 0);
    assert!(!s.set_handicap(2, OWN), "nobody is there");
    assert!(s.set_handicap(1, OWN));
    assert!(s.apply(0, Wish::Sit { local: 0, place: Some(3) }));
    assert_eq!([1, 3].map(|n| s.place(n).unwrap().handicap), [Handicap::NONE, OWN]);
    // more than allowed
    assert!(s.set_handicap(3, Handicap { strength: 127, health: -128, settlers: 0 }));
    assert_eq!(s.handicap(3), Handicap { strength: 100, health: -50, settlers: 0 });
    // only where the rules know it
    s.map.game = GameId::S2;
    assert_eq!((s.handicap(3), s.set_handicap(3, OWN)), (Handicap::NONE, false));
}
