// SPDX-License-Identifier: GPL-3.0-or-later

//! One mind, minute by minute: what it has, what it did, what did not work.
//!
//!     cargo run --release -p wusel-mind --example watch -- <style or file.json> [minutes] [opponent] [seed] [level] [map]
//!
//! The opponent is a style, `own` (the computer player of the game itself) or `nobody`; as the
//! first name `own` works too. The match is in the first game of the mind.

use std::time::Duration;
use wusel_match::{GameId, Rulebook, files};
use wusel_mind::mind::Event;
use wusel_mind::preview::{Opponent, Preview, Settings};
use wusel_mind::recipe::Recipe;
use wusel_mind::{mind, play, styles};

fn named(name: &str) -> Recipe {
    let id = format!("style-{name}");
    match styles::all().into_iter().find(|r| r.id == id) {
        Some(r) => Recipe { id: format!("mind-{name}"), ..r },
        None => {
            let text = std::fs::read_to_string(name).unwrap_or_else(|e| panic!("{name}: {e}"));
            let (recipe, problems) = Recipe::read(&text).unwrap_or_else(|e| panic!("{name}: {e}"));
            problems.iter().for_each(|p| println!("{}", p.text("en")));
            recipe
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let arg = |i: usize, usual: &str| args.get(i).cloned().unwrap_or(usual.into());
    play::install();
    let recipe = named(&arg(0, "allrounder"));
    let game = recipe.game_ids().first().copied().unwrap_or(GameId::S4);
    let Some(folder) = files::folder(game) else {
        eprintln!("needs the files of {}", game.title());
        return;
    };
    let book: Rulebook = match game {
        GameId::S4 => std::sync::Arc::new(wusel_game::rules::Rules::load(&folder, false).unwrap()).into(),
        _ => Rulebook::default(),
    };
    let level = arg(4, "2").parse().unwrap_or(2);
    let settings = Settings {
        game,
        level,
        minutes: arg(1, "10").parse().unwrap_or(10),
        seed: arg(3, "1").parse().unwrap_or(1),
        limit: Duration::from_secs(300),
        opponent: match arg(2, "nobody").as_str() {
            "nobody" => Opponent::Nobody,
            "own" => Opponent::Computer(play::usual(game, level)),
            name => Opponent::Mind(Box::new(named(name)), level),
        },
        map: args.get(5).map(Into::into),
        ..Settings::default()
    };
    let r = Preview::start(recipe.clone(), settings, book).wait();
    println!("land, buildings, soldiers, goods");
    for p in r.points.iter().filter(|p| p.second % 60 < 10) {
        let all: Vec<String> = p.players.iter().map(|n| format!("{:>6} {:>4} {:>4} {:>5}", n.land, n.buildings, n.soldiers, n.goods)).collect();
        println!("{:>4} min  {}", p.second / 60, all.join("  |"));
    }
    for (t, e) in &r.events {
        let what = match e {
            Event::Stage(i) => format!("stage {}", mind::stage_text(&recipe, *i, "en")),
            Event::Rule(i) => format!("rule {} {}", i + 1, recipe.rules[*i].name),
            Event::Not(i, act, why) => format!("rule {} {}: {act:?}: {}", i + 1, recipe.rules[*i].name, why.text("en")),
            Event::NoPlace(b) => format!("no place for {b}"),
        };
        println!("{:>3}:{:02}  {what}", t / 60, t % 60);
    }
    for (t, s) in r.refused.iter().take(20) {
        println!("{:>3}:{:02}  refused: {s}", t / 60, t % 60);
    }
    println!("{:?} after {} min, {:.2} s", r.end, r.seconds / 60, r.took.as_secs_f32());
}
