// SPDX-License-Identifier: GPL-3.0-or-later

//! Every tribe that can be chosen with the option "More tribes" can really be played: on maps of its
//! own game and, as a guest, on those of the other one. Skipped without the games' files.

use std::path::PathBuf;
use wusel_match::setup::{Device, MapData, Setup, Tribe, Wish};
use wusel_match::{GameId, Match, Rulebook, files};

fn some_map(game: GameId) -> Option<PathBuf> {
    let place = if game == GameId::S3 { "Map/MULTI" } else { "Map/Multiplayer" };
    let files = std::fs::read_dir(files::folder(game)?.join(place)).ok()?;
    let mut maps: Vec<PathBuf> = files.flatten().map(|e| e.path()).filter(|p| p.is_file()).collect();
    maps.sort();
    maps.into_iter().find(|p| MapData::open(game, p).is_ok())
}

#[test]
fn every_tribe_offered_can_be_played() {
    let s4 = files::folder(GameId::S4).map(|f| std::sync::Arc::new(wusel_game::rules::Rules::load(&f, true).unwrap()));
    if s4.is_none() || files::folder(GameId::S3).is_none() {
        return;
    }
    let book = Rulebook { s4, wl: None };
    for game in [GameId::S3, GameId::S4] {
        let path = some_map(game).unwrap();
        let map = MapData::open(game, &path).unwrap();
        let mut lobby = Setup::for_map(&map, "Test", "Host", files::installed()).unwrap();
        lobby.set_options(vec![("more_tribes".into(), 1)]);
        assert!(lobby.apply(0, Wish::Join { local: 0, name: "P".into(), device: Device::Mouse }));
        let adopted: Vec<Tribe> = lobby.offered().into_iter().filter(|t| t.is_adopted()).collect();
        assert!(adopted.iter().any(|t| t.game == GameId::S4), "{game:?}");
        for tribe in adopted {
            let mut s = lobby.clone();
            assert!(s.apply(0, Wish::Tribe { local: 0, tribe: Some(tribe) }), "{tribe:?} on a map of {game:?}");
            let mut m = s.begin(&map, Some(&path), &book, 7).unwrap_or_else(|e| panic!("{tribe:?} on a map of {game:?}: {e}"));
            assert_eq!(m.tribe(1), tribe, "on a map of {game:?}");
            for _ in 0..300 {
                m.step(&[]);
            }
            let again = Match::from_bytes(&m.to_bytes(), &book).unwrap();
            assert_eq!((again.tribe(1), again.state_hash()), (tribe, m.state_hash()), "a savegame of {tribe:?} on a map of {game:?}");
        }
    }
}
