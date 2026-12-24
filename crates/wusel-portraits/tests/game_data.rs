// SPDX-License-Identifier: GPL-3.0-or-later

//! Checks with the installed games, whose folders come from `WUSEL_DATA`, `WUSEL_DATA_S1` and so
//! on. The tests of a game that is missing only say so.

use std::collections::BTreeMap;
use wusel_match::setup::{DARK_TRIBE, Tribe};
use wusel_match::stats::{Subject, stats};
use wusel_match::{GameId, Rulebook, files};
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

/// Everything whose numbers people can change has a picture, whoever is chosen.
fn every_subject(game: GameId) {
    let Some(folder) = files::folder(game) else {
        eprintln!("skipped: no {}", game.title());
        return;
    };
    let mut book = Rulebook::default();
    if game == GameId::S4 {
        book.s4 = Some(wusel_game::rules::Rules::load(&folder, false).expect("the rules").into());
    }
    // each with the tribes that have numbers of their own for it
    let mut all: BTreeMap<(&str, String), (Thing, Vec<u8>)> = BTreeMap::new();
    for s in stats(game, &book) {
        let (kind, thing) = match s.subject {
            Subject::Building => ("building", Thing::Building(s.of.clone())),
            Subject::Unit => ("unit", Thing::Unit(s.of.clone())),
            Subject::Good => ("good", Thing::Good(s.of.clone())),
            Subject::Spell | Subject::General => continue,
        };
        all.entry((kind, s.of)).or_insert((thing, Vec::new())).1.extend(s.tribe);
    }
    assert!(all.len() > 40, "{}", all.len());
    let (mut portraits, mut none) = (Portraits::default(), Vec::new());
    for (name, (thing, tribes)) in &mut all {
        tribes.sort_unstable();
        tribes.dedup();
        // (those of another game need its files)
        tribes.retain(|n| files::folder(Tribe { game, number: *n }.home().game).is_some());
        for tribe in std::iter::once(None).chain(tribes.iter().copied().map(Some)) {
            match portraits.find(game, tribe, thing) {
                Some(p) => {
                    // (a spear is thin)
                    let seen = p.framed(240, 160).rgba.chunks_exact(4).filter(|p| p[3] > 127).count();
                    assert!(p.width >= 5 && p.height >= 5 && seen >= 200, "{name:?}: {}x{}, {seen} pixels", p.width, p.height);
                }
                None => none.push((name.clone(), tribe)),
            }
        }
    }
    assert!(none.is_empty(), "{} without a picture: {none:?}", none.len());
}

#[test]
fn subjects_of_settlers_i() {
    every_subject(GameId::S1);
}

#[test]
fn subjects_of_settlers_ii() {
    every_subject(GameId::S2);
}

#[test]
fn subjects_of_settlers_iii() {
    every_subject(GameId::S3);
}

#[test]
fn subjects_of_settlers_iv() {
    every_subject(GameId::S4);
}

/// What only some have is theirs, and others get none of it by mistake.
#[test]
fn nobody_gets_what_is_not_theirs() {
    let mut portraits = Portraits::default();
    let mut has = |game, number, name: &str| portraits.get(Tribe { game, number }, &Thing::Building(name.into())).is_some();
    if files::folder(GameId::S3).is_some() {
        let who = |has: &mut dyn FnMut(GameId, u8, &str) -> bool, name: &str| [0, 1, 2, 3].map(|n| has(GameId::S3, n, name));
        assert_eq!(who(&mut has, "FARM"), [true; 4]);
        assert_eq!(who(&mut has, "BREWERY"), [false, true, false, false]);
        assert_eq!(who(&mut has, "AGAVE_FARM"), [false; 4]);
        assert_eq!(who(&mut has, "STONEMINE"), [true; 4], "on maps of Settlers IV everybody may have one");
        assert!(has(GameId::S4, 5, "BUILDING_BREWERY") && !has(GameId::S4, 6, "BUILDING_BREWERY"));
    }
    if files::folder(GameId::S4).is_some() {
        assert!(has(GameId::S4, 1, "BUILDING_MEADMAKERHUT") && !has(GameId::S4, 0, "BUILDING_MEADMAKERHUT"));
        assert!(has(GameId::S3, 5, "AGAVE_FARM") && !has(GameId::S3, 4, "AGAVE_FARM"));
        assert!([4, 5, 6, 7].iter().all(|n| has(GameId::S3, *n, "STONEMINE")));
        assert!(has(GameId::S3, 4, "MEAD_BREWERY") && !has(GameId::S3, 4, "BREWERY"));
    }
}

#[test]
fn things_of_widelands() {
    if files::folder(GameId::Wl).is_none() {
        eprintln!("skipped: no Widelands");
        return;
    }
    let mut portraits = Portraits::default();
    let things = ["barbarians_well", "empire_colosseum", "frisians_port"].map(|n| Thing::Building(n.into()));
    let people = ["barbarians_builder", "amazons_carrier", "atlanteans_soldier"].map(|n| Thing::Unit(n.into()));
    let wares = ["log", "granite", "fish"].map(|n| Thing::Good(n.into()));
    for thing in things.iter().chain(&people).chain(&wares) {
        let p = portraits.find(GameId::Wl, None, thing);
        assert!(p.is_some_and(|p| p.width >= 5 && p.height >= 5), "{thing:?}");
    }
    assert!(portraits.find(GameId::Wl, None, &Thing::Good("nothing of the kind".into())).is_none());
}

/// Settlers II and III in the graphics of IV: nearly everything has a picture there, and another
/// one than at home.
fn dressed_as_four(game: GameId) {
    if files::folder(game).is_none() || files::folder(GameId::S4).is_none() {
        eprintln!("skipped: {} and Settlers IV are needed", game.title());
        return;
    }
    let mut portraits = Portraits::default();
    let (mut all, mut without) = (0, Vec::new());
    for s in stats(game, &Rulebook::default()) {
        let tribe = Tribe { game, number: s.tribe.unwrap_or(0) };
        let thing = match s.subject {
            Subject::Building => Thing::Building(s.of),
            Subject::Unit => Thing::Unit(s.of),
            Subject::Good => Thing::Good(s.of),
            Subject::Spell | Subject::General => continue,
        };
        if tribe.is_adopted() {
            assert_eq!(portraits.dressed(tribe, &thing), None, "{tribe:?} is dressed already");
            continue;
        }
        let Some(own) = portraits.get(tribe, &thing) else { continue };
        all += 1;
        match portraits.dressed(tribe, &thing) {
            Some(p) => assert!(p != own, "{tribe:?} {thing:?} looks as always"),
            None => without.push((tribe.number, thing)),
        }
    }
    without.sort_by_key(|w| format!("{w:?}"));
    without.dedup();
    println!("{} of {all} without: {without:?}", without.len());
    assert!(all > 100 && without.len() * 5 < all, "{} of {all}: {without:?}", without.len());
    portraits.close();
    assert!(!portraits.is_open());
}

#[test]
fn settlers_ii_in_the_graphics_of_iv() {
    dressed_as_four(GameId::S2);
}

#[test]
fn settlers_iii_in_the_graphics_of_iv() {
    dressed_as_four(GameId::S3);
}
