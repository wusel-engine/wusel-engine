// SPDX-License-Identifier: GPL-3.0-or-later

//! Minds against each other, everybody against everybody, on the small maps of the preview:
//!
//!     cargo run --release -p wusel-mind --example tournament -- <s4 or s2> [minutes] [maps] [threads] [level] [name …]
//!
//! With names only those play. `own` is the computer player of the game itself. Each pair plays
//! every map twice, with changed places. Whoever is not beaten at the end counts by land,
//! soldiers and buildings.

use std::collections::BTreeMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};
use wusel_match::{GameId, Rulebook, files};
use wusel_mind::preview::{End, Opponent, Preview, Settings};
use wusel_mind::recipe::{Recipe, game_named};
use wusel_mind::{play, styles};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let number = |i: usize, usual: u32| args.get(i).and_then(|a| a.parse().ok()).unwrap_or(usual);
    let (minutes, maps, threads, level) = (number(1, 40), number(2, 2), number(3, 3), number(4, 2) as u8);
    let names = args.get(5..).unwrap_or_default();
    let game = args.first().and_then(|a| game_named(a)).unwrap_or(GameId::S4);
    let Some(folder) = files::folder(game) else {
        eprintln!("needs the files of {}", game.title());
        return;
    };
    let book: Rulebook = match game {
        GameId::S4 => std::sync::Arc::new(wusel_game::rules::Rules::load(&folder, false).unwrap()).into(),
        _ => Rulebook::default(),
    };
    play::install();
    // (a style as a recipe of somebody: it needs such an id)
    let recipe = |r: Recipe| Recipe { id: r.id.replace("style-", "mind-"), ..r };
    let mut all: Vec<Option<Recipe>> = styles::of(game).into_iter().map(|s| Some(recipe(s.recipe()))).collect();
    all.push(None);
    let name = |r: &Option<Recipe>| r.as_ref().map_or("own".to_owned(), |r| r.id.replace("mind-", ""));
    all.retain(|r| names.is_empty() || names.contains(&name(r)));
    let mut games = Vec::new();
    for a in 0..all.len() {
        for b in 0..all.len() {
            // the one of the game itself has no preview of its own: it is always the opponent
            if a != b && all[a].is_some() {
                games.extend((1..=maps).map(|seed| (a, b, seed)));
            }
        }
    }
    let (next, points, begun) = (AtomicUsize::new(0), Mutex::new(BTreeMap::<(String, String), Vec<f64>>::new()), Instant::now());
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| {
                while let Some(&(a, b, seed)) = games.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let opponent = match &all[b] {
                        Some(r) => Opponent::Mind(Box::new(r.clone()), level),
                        None => Opponent::Computer(play::usual(game, level)),
                    };
                    let settings = Settings { game, level, opponent, minutes, seed, limit: Duration::from_secs(300), ..Settings::default() };
                    let r = Preview::start(all[a].clone().unwrap(), settings, book.clone()).wait();
                    let last = r.points.last().map(|p| p.players.clone()).unwrap_or_default();
                    let share = |f: &dyn Fn(usize) -> u32| f64::from(f(0)) / f64::from((f(0) + f(1)).max(1));
                    let score = match &r.end {
                        Some(End::Won) => 1.0,
                        Some(End::Lost) => 0.0,
                        Some(End::Played | End::Limit) => (share(&|i| last[i].land) + 2.0 * share(&|i| last[i].soldiers) + share(&|i| last[i].buildings)) / 4.0,
                        e => panic!("{e:?}"),
                    };
                    let line = format!(
                        "{:>10} – {:<10} map {seed}: {score:.2} {:?} after {} min, {:.1} s; {:?}",
                        name(&all[a]),
                        name(&all[b]),
                        r.end.unwrap(),
                        r.seconds / 60,
                        r.took.as_secs_f32(),
                        last.iter().map(|n| (n.land, n.buildings, n.soldiers)).collect::<Vec<_>>()
                    );
                    println!("{line}");
                    let mut points = points.lock().unwrap();
                    points.entry((name(&all[a]), name(&all[b]))).or_default().push(score);
                    points.entry((name(&all[b]), name(&all[a]))).or_default().push(1.0 - score);
                }
            });
        }
    });
    let points = points.into_inner().unwrap();
    let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len().max(1) as f64;
    let mut table: Vec<(f64, String, String)> = all
        .iter()
        .map(|r| {
            let me = name(r);
            let of = |other: &Option<Recipe>| points.get(&(me.clone(), name(other))).map(|v| mean(v));
            let row: Vec<String> = all.iter().map(|o| of(o).map_or("   –".into(), |v| format!("{v:.2}"))).collect();
            let every: Vec<f64> = all.iter().filter_map(of).collect();
            (mean(&every), me, row.join("  "))
        })
        .collect();
    table.sort_by(|a, b| b.0.total_cmp(&a.0));
    println!("\n{} matches in {:.0} s; columns: {}", games.len(), begun.elapsed().as_secs_f32(), all.iter().map(name).collect::<Vec<_>>().join(", "));
    for (mean, name, row) in table {
        println!("{name:>12}  {mean:.2}  | {row}");
    }
}
