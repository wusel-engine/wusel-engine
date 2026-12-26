// SPDX-License-Identifier: GPL-3.0-or-later

//! The preview, with the files of Settlers IV (`WUSEL_DATA`); skipped without them.

use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};
use wusel_match::ai::{self, Computer};
use wusel_match::{GameId, Rulebook, files};
use wusel_mind::mind::Event;
use wusel_mind::preview::{End, Opponent, Preview, Report, Settings};
use wusel_mind::recipe::Recipe;
use wusel_mind::styles;

fn book() -> Option<Rulebook> {
    static BOOK: OnceLock<Option<Rulebook>> = OnceLock::new();
    BOOK.get_or_init(|| {
        let folder = files::folder(GameId::S4)?;
        Some(Arc::new(wusel_game::rules::Rules::load(&folder, false).ok()?).into())
    })
    .clone()
    .or_else(|| {
        eprintln!("skipped: needs the files of Settlers IV (WUSEL_DATA)");
        None
    })
}

fn style(name: &str) -> Recipe {
    styles::all().into_iter().find(|s| s.id == format!("style-{name}")).unwrap()
}

fn numbers(r: &Report) -> (Vec<Vec<wusel_mind::preview::Numbers>>, Vec<(u32, Event)>) {
    (r.points.iter().map(|p| p.players.clone()).collect(), r.events.clone())
}

/// It tells as it goes, and the same again is the same.
#[test]
fn it_plays_and_tells() {
    let Some(book) = book() else { return };
    let settings = Settings { minutes: 12, ..Settings::default() };
    let begin = || Preview::start(style("builder"), settings.clone(), book.clone());
    let (a, b) = (begin(), begin());
    let (a, b) = (a.wait(), b.wait());
    assert_eq!(a.end, Some(End::Played), "{:?}", a.refused);
    assert_eq!(numbers(&a), numbers(&b));
    assert_eq!(a.points.len(), 12 * 6 + 1);
    assert!(a.pictures.len() >= 24 && a.pictures.iter().all(|p| p.pixels.len() == p.width * p.height * 4));
    assert!(!a.stages().is_empty());
    let (first, last) = (a.points[0].players[0], a.points.last().unwrap().players[0]);
    assert!(last.buildings > first.buildings + 5 && last.goods > first.goods, "{first:?} {last:?}");
    // another land
    let c = Preview::start(style("builder"), Settings { seed: 5, minutes: 1, ..settings }, book.clone()).wait();
    assert_ne!(c.pictures[0].pixels, a.pictures[0].pixels);
    eprintln!("12 minutes alone in {:.2} s", a.took.as_secs_f32());
}

#[test]
fn it_plays_against_somebody_and_stops_at_once() {
    let Some(book) = book() else { return };
    for opponent in [Opponent::Computer(Computer::new(ai::S4_OWN, 2)), Opponent::Mind(Box::new(style("rusher")), 3)] {
        let settings = Settings { minutes: 300, opponent, ..Settings::default() };
        let mut p = Preview::start(style("turtle"), settings, book.clone());
        while p.look().points.len() < 20 {
            assert_eq!(p.look().end, None);
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(p.report().points.iter().all(|x| x.players.len() == 2 && x.players[1].land > 0));
        let asked = Instant::now();
        p.cancel();
        let r = p.wait();
        assert_eq!(r.end, Some(End::Cancelled));
        assert!(asked.elapsed() < Duration::from_secs(2), "{:?}", asked.elapsed());
    }
}

/// The time of the machine is limited, whatever is asked for.
#[test]
fn it_ends_in_time() {
    let Some(book) = book() else { return };
    let settings = Settings { minutes: 100_000, limit: Duration::from_millis(300), ..Settings::default() };
    let r = Preview::start(style("allrounder"), settings, book).wait();
    assert_eq!(r.end, Some(End::Limit));
}

/// Whatever cannot be played says why.
#[test]
fn it_says_what_is_wrong() {
    let one = |settings: Settings, book: Rulebook| Preview::start(style("builder"), settings, book).wait().end;
    assert!(matches!(one(Settings::default(), Rulebook::default()), Some(End::Failed(_))));
    let Some(book) = book() else { return };
    let map = Some("no such map".into());
    assert!(matches!(one(Settings { map, ..Settings::default() }, book), Some(End::Failed(_))));
}

/// A program beside a plan that is empty: what it says can be read, and what it wants is built.
#[test]
fn a_program_plays() {
    const SCRIPT: &str = r#"
        me:want("woodcutter", 5)
        me:want("sawmill", 2)
        print(me:build("stonecutter", 1))
        rule{ when = { { "time", ">", 2 } }, does = { { "mood", me, "expansion", 30, 5 }, { "expand", me, 1 } }, times = 1 }
        every(minute, function()
          print(me.soldiers, me.land, me:count("woodcutter"), me:count("sawmill"), enemies[1].alive, enemies[1].soldiers)
        end)
        after(5 * minute, function() print(me:attack(enemies[1])) end)
    "#;
    let play = |game: GameId, book: Rulebook| {
        let recipe = Recipe { id: "mind-beaver".into(), name: "Beaver".into(), games: vec!["s2".into(), "s4".into()], script: SCRIPT.into(), ..Recipe::default() };
        let opponent = Opponent::Computer(wusel_mind::play::usual(game, 1));
        let r = Preview::start(recipe, Settings { game, minutes: 12, level: 3, opponent, ..Settings::default() }, book).wait();
        assert_eq!(r.end, Some(End::Played), "{:?}", r.refused);
        let said: Vec<&str> = r.said.iter().map(|s| s.text.as_str()).collect();
        assert!(r.said.iter().all(|s| !s.is_error) && said.len() >= 12, "{said:#?}");
        assert_eq!(said[0], "true");
        let last: Vec<&str> = said.last().unwrap().split('\t').collect();
        assert!(last[0] != "0" && last[1] != "0" && last[4] == "true", "{last:?}");
        assert!(last[2].parse::<u32>().unwrap() >= 3 && last[3].parse::<u32>().unwrap() >= 1, "{last:?}");
        eprintln!("{game:?}: {said:#?} in {:.2} s", r.took.as_secs_f32());
    };
    if files::folder(GameId::S2).is_some() {
        play(GameId::S2, Rulebook::default());
    }
    if let Some(book) = book() {
        play(GameId::S4, book);
    }
}

/// Settlers II, with its files.
#[test]
fn settlers_ii_too() {
    if files::folder(GameId::S2).is_none() {
        eprintln!("skipped: needs the files of Settlers II");
        return;
    }
    let opponent = Opponent::Computer(wusel_mind::play::usual(GameId::S2, 2));
    let settings = Settings { game: GameId::S2, minutes: 10, opponent, ..Settings::default() };
    let r = Preview::start(style("s2-builder"), settings, Rulebook::default()).wait();
    assert_eq!(r.end, Some(End::Played), "{:?}", r.refused);
    let (first, last) = (&r.points[0].players, &r.points.last().unwrap().players);
    assert!((0..2).all(|p| last[p].buildings > first[p].buildings + 4), "{first:?} {last:?}");
    assert!(r.pictures.len() >= 20 && r.pictures[0].pixels != r.pictures.last().unwrap().pixels);
    eprintln!("10 minutes of Settlers II against somebody in {:.2} s, {} orders refused", r.took.as_secs_f32(), r.refused.len());
}
