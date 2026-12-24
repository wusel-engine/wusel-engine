// SPDX-License-Identifier: GPL-3.0-or-later

//! Checks with the installed games, whose folders come from `WUSEL_DATA`, `WUSEL_DATA_S1` and so
//! on. The tests of a game that is missing only say so.

use wusel_match::setup::{DARK_TRIBE, Tribe};
use wusel_match::{GameId, files};
use wusel_portraits::{Portraits, Thing};

/// All tribes that people can choose, also those of other games.
fn tribes(game: GameId) -> Vec<Tribe> {
    let own = game.all_tribes().map(|number| Tribe { game, number });
    own.chain((game == GameId::S4).then_some(DARK_TRIBE)).collect()
}

fn every_tribe(game: GameId) {
    let mut portraits = Portraits::default();
    let mut seen: Vec<(Tribe, _)> = Vec::new();
    for tribe in tribes(game) {
        if files::folder(tribe.home().game).is_none() {
            eprintln!("skipped: {tribe:?}, its game is not here");
            assert_eq!(portraits.get(tribe, &Thing::Tribe), None);
            continue;
        }
        let p = portraits.get(tribe, &Thing::Tribe).unwrap_or_else(|| panic!("{tribe:?} has no picture"));
        assert!(p.width >= 40 && p.height >= 40 && p.filled() > 25, "{tribe:?}: {}x{}, {} %", p.width, p.height, p.filled());
        let framed = p.framed(240, 160);
        assert!(framed.filled() > 10, "{tribe:?}: {} %", framed.filled());
        let same = seen.iter().find(|s| s.1 == p);
        assert!(same.is_none(), "{tribe:?} looks like {:?}", same.map(|s| s.0));
        seen.push((tribe, p));
    }
    assert_eq!(portraits.is_open(), !seen.is_empty());
    portraits.close();
    assert!(!portraits.is_open());
}

#[test]
fn tribes_of_settlers_i() {
    every_tribe(GameId::S1);
}

#[test]
fn tribes_of_settlers_ii() {
    every_tribe(GameId::S2);
}

#[test]
fn tribes_of_settlers_iii() {
    every_tribe(GameId::S3);
}

#[test]
fn tribes_of_settlers_iv() {
    every_tribe(GameId::S4);
}

#[test]
fn tribes_of_widelands() {
    every_tribe(GameId::Wl);
}
