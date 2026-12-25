// SPDX-License-Identifier: GPL-3.0-or-later

//! Houses, people, goods and land by hand, as orders of a running match, in every game. A game
//! without files is skipped.

use crate::common;
use common::{crowd, first_house};
use wusel_match::cheats::Trick;
use wusel_match::chronicle::Number;
use wusel_match::sandbox::Change;
use wusel_match::until::{Event, Happened, Wait};
use wusel_match::{GameId, Match, Order};
use wusel_stats::Subject;

/// What the numbers of a house, a tower, somebody and a good are in a game.
struct Kinds {
    house: u16,
    tower: u16,
    soldier: u16,
    good: u16,
}

fn kinds(m: &Match, game: GameId) -> Kinds {
    use wusel_s2::data::{BuildingType, Good, Job};
    use wusel_s3::kinds as s3;
    match game {
        GameId::S4 => Kinds { house: wusel_game::ids::building::WOODCUTTERHUT, tower: 46, soldier: 29, good: wusel_game::ids::good::BOARD.into() },
        GameId::S1 | GameId::S2 => Kinds {
            house: BuildingType::ALL.iter().position(|b| *b == BuildingType::Woodcutter).unwrap() as u16,
            tower: BuildingType::ALL.iter().position(|b| *b == BuildingType::Guardhouse).unwrap() as u16,
            soldier: Job::ALL.iter().position(|j| *j == Job::Private).unwrap() as u16,
            good: Good::ALL.iter().position(|g| *g == Good::Boards).unwrap() as u16,
        },
        GameId::S3 => Kinds {
            house: s3::BuildingKind::ALL.iter().position(|b| *b == s3::BuildingKind::Lumberjack).unwrap() as u16,
            tower: s3::BuildingKind::ALL.iter().position(|b| *b == s3::BuildingKind::Tower).unwrap() as u16,
            soldier: s3::MovableKind::ALL.iter().position(|b| *b == s3::MovableKind::Swordsman1).unwrap() as u16,
            good: s3::Good::ALL.iter().position(|b| *b == s3::Good::Plank).unwrap() as u16,
        },
        GameId::Wl => {
            let g = m.wl().unwrap();
            let tribe = g.tribe(1).name.clone();
            let house = |names: &[&str]| names.iter().find_map(|name| g.data.building(&format!("{tribe}_{name}"))).unwrap().0;
            Kinds {
                house: house(&["woodcutters_house", "woodcutters_hut", "lumberjacks_house", "lumberjacks_hut"]),
                tower: house(&["sentry", "guardhouse", "patrol_post", "sentinel"]),
                soldier: g.tribe(1).soldier.0,
                good: g.data.ware("log").unwrap().0,
            }
        }
    }
}

fn number(m: &Match, player: u8, of: Number) -> u32 {
    m.samples()[usize::from(player) - 1][of as usize]
}

/// The first place around where the change does something, and the match after it.
fn near(m: &mut Match, at: (u16, u16), change: Change, count: impl Fn(&Match) -> u32) -> [u16; 2] {
    let before = count(m);
    for r in 3i32..30 {
        for (dx, dy) in (-r..=r).flat_map(|d| [(d, -r), (d, r), (-r, d), (r, d)]) {
            let (x, y) = (i32::from(at.0) + dx, i32::from(at.1) + dy);
            let (Ok(x), Ok(y)) = (u16::try_from(x), u16::try_from(y)) else { continue };
            m.step(&[(1, Order::Cheat(Trick::Change { player: 1, at: [x, y], change }))]);
            if count(m) > before {
                return [x, y];
            }
        }
    }
    panic!("nowhere: {change:?}");
}

fn all_of_it(game: GameId) {
    let Some(crowd) = crowd(game, 2, 128) else { return };
    let mut m = crowd.begin(5);
    m.play_alone(true);
    let home = first_house(&m, 1).unwrap();
    let k = kinds(&m, game);

    // not without the word for it
    let quiet = {
        let mut other = crowd.begin(5);
        other.play_alone(true);
        other.step(&[]);
        other.state_hash()
    };
    let there = [home.0 + 6, home.1 + 6];
    m.step(&[(1, Order::Cheat(Trick::Change { player: 1, at: there, change: Change::Clear }))]);
    assert_eq!(m.state_hash(), quiet, "{game:?}");
    m.step(&[(1, Order::Cheat(Trick::Switch(true)))]);

    // every kind has a word, and the word is that kind's
    for (subject, kind) in [(Subject::Building, k.house), (Subject::Building, k.tower), (Subject::Unit, k.soldier), (Subject::Good, k.good)] {
        let word = m.word_of(1, subject, kind).unwrap();
        assert_eq!(m.number_of(1, subject, &word), Some(kind), "{game:?}: {word}");
    }

    let houses = |m: &Match| number(m, 1, Number::Buildings);
    let mut waits = Event::ALL.map(|event| Wait::new(&m, 1, event));
    assert_eq!(waits.each_mut().map(|w| w.look(&m)), [None, None, None, None], "{game:?}");
    let house = near(&mut m, home, Change::House { kind: k.house, site: false }, houses);
    let tower = near(&mut m, home, Change::House { kind: k.tower, site: false }, houses);
    assert_ne!(house, tower);
    let [fight, finished, empty, beaten] = waits.each_mut().map(|w| w.look(&m));
    let new = [k.house, k.tower].map(|kind| Some(Happened::Finished(m.word_of(1, Subject::Building, kind).unwrap())));
    assert!(new.contains(&finished), "{game:?}: {finished:?}");
    assert_eq!((fight, empty, beaten), (None, None, None), "{game:?}");
    let soldiers = number(&m, 1, Number::Soldiers);
    let might = m.might();
    assert_eq!(might.len(), usize::from(m.players()), "{game:?}");
    m.step(&[(1, Order::Cheat(Trick::Change { player: 1, at: tower, change: Change::People { kind: k.soldier, count: 12 } }))]);
    assert_eq!(number(&m, 1, Number::Soldiers), soldiers + 12, "{game:?}");
    let some = |m: &Match| m.goods(1).get(&k.good).copied().unwrap_or(0);
    let had_some = some(&m);
    let boards = |m: &Match| m.s4().map_or(0, |g| g.stock(1)[usize::from(wusel_game::ids::good::BOARD)]);
    let had = boards(&m);
    m.step(&[(1, Order::Cheat(Trick::Change { player: 1, at: there, change: Change::Goods { kind: k.good, count: 20 } }))]);
    assert!(game != GameId::S4 || boards(&m) >= had + 15, "{had} boards, then {}", boards(&m));
    assert!(some(&m) > had_some, "{game:?}: {had_some}, then {}", some(&m));

    let before = houses(&m);
    m.step(&[(1, Order::Cheat(Trick::Change { player: 1, at: house, change: Change::Clear }))]);
    m.step(&[]);
    assert_eq!(houses(&m), before - 1, "{game:?}");
    // for somebody else, too, and land where nobody's houses hold it
    if matches!(game, GameId::S3 | GameId::S4 | GameId::Wl) {
        let land = |m: &Match| number(m, 2, Number::Land);
        let at = first_house(&m, 2).unwrap();
        let had = land(&m);
        // (wherever around there is some that is nobody's)
        for (dx, dy) in [(40i32, 0i32), (-40, 0), (0, 40), (0, -40), (30, 30), (-30, -30)] {
            let (Ok(x), Ok(y)) = (u16::try_from(i32::from(at.0) + dx), u16::try_from(i32::from(at.1) + dy)) else { continue };
            m.step(&[(1, Order::Cheat(Trick::Change { player: 2, at: [x, y], change: Change::Land { radius: 9 } }))]);
        }
        assert!(land(&m) > had, "{game:?}");
    }

    // a match that is loaded goes on in the same way
    for _ in 0..400 {
        m.step(&[]);
    }
    let mut again = m.clone();
    for _ in 0..200 {
        m.step(&[]);
        again.step(&[]);
    }
    assert_eq!(m.state_hash(), again.state_hash());
    assert!(m.cheats().used());
}

#[test]
fn settlers_i() {
    all_of_it(GameId::S1);
}

#[test]
fn settlers_ii() {
    all_of_it(GameId::S2);
}

#[test]
fn settlers_iii() {
    all_of_it(GameId::S3);
}

#[test]
fn settlers_iv() {
    all_of_it(GameId::S4);
}

#[test]
fn widelands() {
    all_of_it(GameId::Wl);
}
