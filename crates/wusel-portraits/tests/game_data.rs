// SPDX-License-Identifier: GPL-3.0-or-later

//! Checks with the installed games, whose folders come from `WUSEL_DATA`, `WUSEL_DATA_S1` and so
//! on. The tests of a game that is missing only say so.

use std::collections::BTreeMap;
use wusel_match::setup::{DARK_TRIBE, Tribe};
use wusel_match::stats::{Subject, stats};
use wusel_match::{GameId, Rulebook, files};
use wusel_portraits::{Guise, Portraits, Style, Thing, Worn};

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
    let four = Worn { styles: [Style::SettlersFour; 3], guises: Vec::new() };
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
            assert_eq!(portraits.dressed(tribe, &thing, &four), None, "{tribe:?} is dressed already");
            continue;
        }
        let Some(own) = portraits.get(tribe, &thing) else { continue };
        all += 1;
        assert_eq!(portraits.dressed(tribe, &thing, &Worn::default()), None, "nobody wants that");
        match portraits.dressed(tribe, &thing, &four) {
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

/// Widelands in the pictures of Settlers II: the houses, people and wares that a match shows, and
/// other ones for a tribe that shall look like somebody else.
#[test]
fn widelands_in_the_graphics_of_ii() {
    use wusel_formats_s2::content::Nation;
    let Some(data) = files::widelands().ok().filter(|_| files::folder(GameId::S2).is_some()) else {
        eprintln!("skipped: Widelands and Settlers II are needed");
        return;
    };
    let mut portraits = Portraits::default();
    let two = Worn { styles: [Style::SettlersTwo; 3], guises: Vec::new() };
    let mut without = Vec::new();
    let mut all = [0; 3];
    for (number, name) in (0u8..).zip(wusel_match::setup::WL_TRIBES) {
        let tribe = Tribe { game: GameId::Wl, number };
        let theirs = |n: &&String| n.starts_with(&format!("{name}_"));
        let buildings = data.data.buildings.iter().map(|b| &b.object.name).filter(theirs).map(|n| Thing::Building(n.clone()));
        let workers = data.data.workers.iter().map(|w| &w.object.name).filter(theirs).map(|n| Thing::Unit(n.clone()));
        let wares = data.data.wares.iter().map(|w| Thing::Good(w.object.name.clone()));
        for thing in buildings.chain(workers).chain(wares) {
            let kind = match thing {
                Thing::Building(_) => 0,
                Thing::Unit(_) => 1,
                _ => 2,
            };
            all[kind] += 1;
            match portraits.dressed(tribe, &thing, &two) {
                Some(p) => assert!(portraits.get(tribe, &thing).is_none_or(|own| own != p), "{thing:?} looks as always"),
                None => without.push((name, thing)),
            }
        }
    }
    println!("{} of {all:?} without: {without:?}", without.len());
    assert!(all.iter().all(|n| *n > 100), "{all:?}");
    assert!(without.len() * 20 < all.iter().sum::<usize>(), "{} of {all:?}: {without:?}", without.len());

    let well = Thing::Building("barbarians_well".into());
    let mut of = |number, guises: Vec<(u8, Guise)>| {
        portraits.dressed(Tribe { game: GameId::Wl, number }, &well, &Worn { styles: Default::default(), guises })
    };
    let romans = of(0, vec![(0, Guise::Two(Nation::Romans))]);
    let vikings = of(0, vec![(0, Guise::Two(Nation::Vikings))]);
    assert!(romans.is_some() && vikings.is_some() && romans != vikings, "each as whoever was chosen");
    assert_eq!(of(0, vec![(1, Guise::Two(Nation::Romans))]), None, "somebody else was meant");
    assert_eq!(of(1, vec![(1, Guise::Two(Nation::Romans))]), None, "that is not a house of the Empire");
}

/// Its houses have the numbers of others' houses, but not their pictures.
#[test]
fn houses_of_the_dark_tribe() {
    if files::folder(GameId::S4).is_none() {
        eprintln!("skipped: no {}", GameId::S4.title());
        return;
    }
    let mut portraits = Portraits::default();
    let mut house = |tribe: Tribe, name: &str| portraits.get(tribe, &Thing::Building(name.into())).unwrap_or_else(|| panic!("no {name} of {tribe:?}"));
    assert_eq!(house(DARK_TRIBE, "BUILDING_CASTLE"), house(DARK_TRIBE, "BUILDING_DARKTEMPLE"));
    for number in [0, 2] {
        let other = Tribe { game: GameId::S4, number };
        for name in ["BUILDING_CASTLE", "BUILDING_RESIDENCEMEDIUM"] {
            assert_ne!(house(DARK_TRIBE, name), house(other, name), "{name} of {number}");
        }
    }
}
