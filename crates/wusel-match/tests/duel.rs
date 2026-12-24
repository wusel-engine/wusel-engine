// SPDX-License-Identifier: GPL-3.0-or-later

//! Who wins? In every game: equal armies win equally often, more and better soldiers win. A game
//! without files is skipped.

#[allow(dead_code)]
mod common;

use std::sync::Arc;
use wusel_match::duel::{Army, Duel, Field, Outcome, Place, Runs, Tally, has_strength, soldiers};
use wusel_match::setup::{DARK_TRIBE, Tribe};
use wusel_match::{GameId, Rulebook, files};

fn book(game: GameId) -> Option<Rulebook> {
    common::computers();
    let folder = files::folder(game);
    if game != GameId::S1 && folder.is_none() {
        eprintln!("skipped: no {}", game.title());
        return None;
    }
    let s4 = (game == GameId::S4).then(|| Arc::new(wusel_game::rules::Rules::load(&folder.unwrap(), true).unwrap()));
    Some(Rulebook { s4, wl: None })
}

fn army(game: GameId, number: u8, men: &[(u16, u16)]) -> Army {
    Army { tribe: Tribe { game, number }, men: men.to_vec(), strength: 100 }
}

fn tally(book: &Rulebook, armies: [Army; 2], place: Place, runs: u32) -> Tally {
    let title = format!("{armies:?} {place:?}");
    let book = book.clone();
    let runs = Runs::start(Duel { armies, place, options: Vec::new(), changes: Default::default() }, move || Ok(book), runs);
    let since = std::time::Instant::now();
    while !runs.is_over() {
        std::thread::sleep(std::time::Duration::from_millis(20));
        assert!(since.elapsed().as_secs() < 900, "it takes too long: {title}");
    }
    let t = runs.tally();
    assert_eq!(t.error, None, "{title}");
    println!("{:?} %, left {:?} {:?}, {} s of the game each, {} ms in all: {title}",
        t.percent(), t.usually_left(0), t.usually_left(1), t.seconds / u64::from(t.runs), since.elapsed().as_millis());
    t
}

fn all_of_it(game: GameId, runs: u32) {
    let Some(book) = book(game) else { return };
    let all = soldiers(Tribe { game, number: 0 });
    let (weak, strong) = (all[0].kind, all[2].kind);
    // whoever is first, or on which side, does not matter
    let t = tally(&book, [army(game, 0, &[(weak, 12)]), army(game, 0, &[(weak, 12)])], Place::Between, runs);
    let [first, second, nobody] = t.percent();
    assert!(first >= 20 && second >= 20 && nobody <= 5, "{game:?}: {t:?}");
    // twice as many, and better ones
    let t = tally(&book, [army(game, 0, &[(weak, 24)]), army(game, 0, &[(weak, 12)])], Place::Between, runs);
    assert!(t.percent()[0] >= 90, "{game:?}: {t:?}");
    let t = tally(&book, [army(game, 0, &[(weak, 12)]), army(game, 0, &[(strong, 12)])], Place::Between, runs);
    assert!(t.percent()[1] >= 80, "{game:?}: {t:?}");
    if has_strength(game) {
        // whoever is weak abroad is not so at home
        let weak = |n| Army { strength: 50, ..army(game, n, &[(all[1].kind, 12)]) };
        let t = tally(&book, [weak(0), weak(0)], Place::Home(1), runs);
        assert!(t.percent()[1] >= 80, "{game:?}: {t:?}");
    }
    // the same number always is the same fight
    let duel = Duel { armies: [army(game, 0, &[(weak, 5)]), army(game, 0, &[(weak, 5)])], place: Place::Between, options: Vec::new(), changes: Default::default() };
    let field = Field::new(duel, &book).unwrap();
    let one = |seed| field.fight(seed).unwrap();
    assert_eq!(one(7), one(7));
    assert!((0..12).map(one).collect::<Vec<Outcome>>().windows(2).any(|w| w[0] != w[1]));
}

#[test]
fn settlers_i() {
    all_of_it(GameId::S1, 200);
}

#[test]
fn settlers_ii() {
    all_of_it(GameId::S2, 200);
}

#[test]
fn settlers_iii() {
    all_of_it(GameId::S3, 24);
}

#[test]
fn settlers_iv() {
    all_of_it(GameId::S4, 24);
}

/// They have no leaders and nobody of a higher level, but they fight.
#[test]
fn the_dark_tribe() {
    let Some(book) = book(GameId::S4) else { return };
    let dark = |n| army(GameId::S4, DARK_TRIBE.number, &[(soldiers(DARK_TRIBE)[0].kind, n)]);
    let t = tally(&book, [dark(24), army(GameId::S4, 0, &[(soldiers(Tribe { game: GameId::S4, number: 0 })[0].kind, 8)])], Place::Between, 8);
    assert!(t.percent()[0] >= 75, "{t:?}");
}

#[test]
fn widelands() {
    all_of_it(GameId::Wl, 200);
}

/// Soldiers of Settlers III and IV on one field.
#[test]
fn two_games() {
    let (Some(book), Some(_)) = (book(GameId::S4), book(GameId::S3)) else { return };
    let of = |game: GameId| soldiers(Tribe { game, number: 0 })[1].kind;
    let t = tally(&book, [army(GameId::S3, 0, &[(of(GameId::S3), 10)]), army(GameId::S4, 0, &[(of(GameId::S4), 10)])], Place::Between, 8);
    assert!(t.percent()[2] <= 25, "{t:?}");
}
