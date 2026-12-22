// SPDX-License-Identifier: GPL-3.0-or-later

//! Many small maps of all kinds: they have to be playable, fair, symmetric
//! where that is asked for, and the same every time.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use wusel_map::check::{Severity, check};
use wusel_map::doc::{Document, Game, Layer};
use wusel_map::land::Lands;
use wusel_map::terrain::layer_of;
use wusel_map::{formats, heights, rings};
use wusel_mapgen::settings::{GAMES, Kind, SYMMETRIES, Value, about};
use wusel_mapgen::{Good, Map, Recipe, generate, sum};

fn small(game: Game, seed: &str, players: i32) -> Recipe {
    let mut r = Recipe::new(game, seed);
    // it grows by itself for more players
    r.set("size", if game == Game::S2 { 64 } else { 128 }).unwrap();
    r.set("players", players).unwrap();
    if game != Game::S2 {
        r.set("edge", 10).unwrap();
    }
    r
}

/// Makes a map and looks for everything that must not be.
fn make(r: &Recipe) -> Map {
    let what = || r.to_json().to_string();
    let map = generate(r).unwrap_or_else(|e| panic!("{e}: {}", what()));
    let bad: Vec<String> =
        check(&map.doc).into_iter().filter(|p| p.severity == Severity::Error).map(|p| p.to_string()).collect();
    assert!(bad.is_empty(), "{bad:?}: {}", what());
    assert!(heights::too_steep(&map.doc).is_empty(), "too steep: {}", what());
    if let Some(table) = wusel_map::terrain::Table::of(map.doc.ground()) {
        assert!(rings::misfits(&map.doc.grid(), table, map.doc.layer(Layer::Ground)).is_empty(), "{}", what());
    }
    if r.game() != Game::S3 {
        formats::for_playing(&map.doc).unwrap_or_else(|e| panic!("{e}: {}", what()));
    }
    map
}

/// Runs a test on many things with a few threads, and shows all that went
/// wrong.
fn many<T: Sync>(list: &[T], test: impl Fn(&T) + Sync) {
    let next = AtomicUsize::new(0);
    let bad = Mutex::new(Vec::new());
    std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| {
                while let Some(t) = list.get(next.fetch_add(1, Ordering::Relaxed)) {
                    if let Err(e) = catch_unwind(AssertUnwindSafe(|| test(t))) {
                        let text = e.downcast_ref::<String>().cloned();
                        bad.lock().unwrap().push(text.unwrap_or_else(|| "it panicked, see above".into()));
                    }
                }
            });
        }
    });
    let bad = bad.into_inner().unwrap();
    assert!(bad.is_empty(), "{} of {}:\n{}", bad.len(), list.len(), bad.join("\n"));
}

/// By player the number of the land they begin on.
fn lands(doc: &Document) -> Vec<u32> {
    let lands = Lands::of(doc);
    let at = |p: &wusel_map::doc::Player| p.start.and_then(|(x, y)| doc.grid().index(x, y)).unwrap();
    doc.info().players.iter().map(|p| lands.number[at(p)]).collect()
}

fn all_styles(game: Game) {
    let Some(Kind::Choice { options, .. }) = about(game).into_iter().find(|s| s.id == "style").map(|s| s.kind) else {
        panic!()
    };
    let list: Vec<(&str, usize)> = options.iter().flat_map(|o| (0..24).map(|n| (o.0, n))).collect();
    let unfair = AtomicUsize::new(0);
    many(&list, |&(style, n)| {
        let mut r = small(game, &format!("{style} {n}"), 2 + n as i32 % 3);
        r.set("style", style).unwrap();
        let map = make(&r);
        let lands = lands(&map.doc);
        assert!(lands.iter().all(|&l| l != 0));
        match style {
            "islands" => assert!((1..lands.len()).all(|p| !lands[..p].contains(&lands[p])), "{style} {n}: {lands:?}"),
            "shared_islands" | "archipelago" | "original" => {}
            _ => assert!(lands.iter().all(|&l| l == lands[0]), "{style} {n}: {lands:?}"),
        }
        assert_eq!(lands.len(), map.report.goods.len());
        for good in [Good::Trees, Good::Stones, Good::Fish, Good::Coal, Good::Iron, Good::Gold] {
            assert!(map.report.goods.iter().all(|g| g[good as usize] > 0), "{style} {n}: no {}", good.name());
        }
        if map.report.difference > 12 {
            unfair.fetch_add(1, Ordering::Relaxed);
            let list: Vec<_> = Good::ALL.iter().filter(|g| g.is_repaired()).map(|&g| (g.name(), map.report.difference_of(g))).collect();
            eprintln!("{style} {n}: {list:?}");
        }
        if n < 3 {
            assert_eq!(sum(&map.doc), sum(&generate(&r).unwrap().doc), "not the same twice");
        }
    });
    let unfair = unfair.into_inner();
    // room is counted before rivers and harbours, so a few are a little off
    assert!(unfair * 100 <= list.len() * 3, "{unfair} of {} maps are not fair", list.len());
}

#[test]
fn styles_of_settlers_2() {
    all_styles(Game::S2);
}

#[test]
fn styles_of_settlers_3() {
    all_styles(Game::S3);
}

#[test]
fn styles_of_settlers_4() {
    all_styles(Game::S4);
}

#[test]
fn symmetry_is_exact() {
    let mut list = Vec::new();
    for game in GAMES {
        let words = about(game).into_iter().find(|s| s.id == "symmetry").unwrap().kind;
        let Kind::Choice { options, .. } = words else { panic!() };
        for (word, _) in options.into_iter().filter(|o| !["none", "copies"].contains(&o.0)) {
            for (n, style) in ["continent", "islands", "valleys", "shared_islands"].into_iter().enumerate() {
                list.push((game, word, style, n));
            }
        }
    }
    many(&list, |&(game, word, style, n)| {
        let players = if word == "eight" { 8 } else { [2, 4, 3, 6][n] };
        let mut r = small(game, word, players);
        r.set("symmetry", word).unwrap();
        r.set("style", style).unwrap();
        r.set("frontier", ["open", "mountains", "open", "water"][n]).unwrap();
        r.set("lakes", 40).unwrap();
        r.set("islands", 2).unwrap();
        let map = make(&r);
        let doc = &map.doc;
        let grid = doc.grid();
        // By symmetry the points that differ, by layer: one of them has none.
        let differ = grid
            .symmetries()
            .into_iter()
            .filter_map(|(s, i)| Some((s, i.ok()?)))
            .filter(|(s, _)| *s != wusel_map::grid::Symmetry::None)
            .map(|(s, images)| {
                let layers = [Layer::Height, Layer::Object, Layer::Resource, Layer::Animal, Layer::Harbour];
                let mut n: Vec<usize> = layers
                    .iter()
                    .map(|&l| {
                        let odd = |&i: &usize| images.of(&grid, i).iter().any(|&(j, _)| doc.get(l, i) != doc.get(l, j));
                        (0..grid.len()).filter(odd).count()
                    })
                    .collect();
                let odd = |&i: &usize| {
                    if doc.ground().has_triangles() {
                        [false, true].iter().any(|&second| {
                            let all = images.of_triangle(&grid, i, second);
                            all.iter().any(|&(j, s)| doc.get(layer_of(s), j) != doc.get(layer_of(second), i))
                        })
                    } else {
                        images.of(&grid, i).iter().any(|&(j, _)| doc.get(Layer::Ground, i) != doc.get(Layer::Ground, j))
                    }
                };
                n.push((0..grid.len()).filter(odd).count());
                (n.iter().sum::<usize>(), n, s)
            })
            .min_by_key(|d| d.0);
        let (n, by_layer, s) = differ.unwrap();
        if n > 0 {
            let images = grid.symmetry(s).unwrap();
            let odd = |l: Layer| {
                let is = |&i: &usize| images.of(&grid, i).iter().any(|&(j, _)| doc.get(l, i) != doc.get(l, j));
                let list: Vec<_> = (0..grid.len()).filter(is).take(4).map(|i| (grid.xy(i), doc.get(l, i))).collect();
                format!("{l:?} {list:?}")
            };
            let list = [Layer::Ground, Layer::Object, Layer::Resource].map(odd);
            panic!("{game:?} {word} {style} is not symmetric: {by_layer:?} {s:?} {list:?}");
        }
        // whole groups of images have exactly the same
        if word == "half_turn" && players == 2 {
            assert_eq!(map.report.difference, 0, "{game:?} {word} {style}");
        }
    });
    assert_eq!(SYMMETRIES.len(), 15);
}

/// The value at one end of a setting.
fn end(kind: &Kind, high: bool) -> Value {
    match kind {
        Kind::Choice { options, .. } => options[if high { options.len() - 1 } else { 0 }].0.into(),
        Kind::Amount { min, max, .. } => (if high { *max } else { *min }).into(),
        Kind::Switch => high.into(),
    }
}

fn limits(game: Game) {
    let table = about(game);
    let mut list = Vec::new();
    for s in table.iter().filter(|s| s.id != "size" && s.id != "height") {
        for high in [false, true] {
            let mut r = small(game, s.id, 3);
            r.set(s.id, end(&s.kind, high)).unwrap();
            list.push(r);
        }
        if let Kind::Choice { options, .. } = &s.kind {
            for o in &options[1..options.len() - 1] {
                let mut r = small(game, s.id, 2);
                r.set(s.id, o.0).unwrap();
                list.push(r);
            }
        }
    }
    // everything at an end at once
    for n in 0..40u64 {
        let mut r = small(game, "ends", 2);
        for (k, s) in table.iter().enumerate() {
            let bits = (n + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15).rotate_left(k as u32 * 7 % 64);
            if s.id != "size" && s.id != "height" {
                r.set(s.id, end(&s.kind, bits & 1 == 1)).unwrap();
            }
        }
        // the largest maps are tried on their own
        if r.get("players").is_some_and(|p| p.to_string().len() > 1) {
            r.set("players", 9).unwrap();
        }
        list.push(r);
    }
    many(&list, |r| {
        make(r);
    });
}

#[test]
fn limits_of_settlers_2() {
    limits(Game::S2);
}

#[test]
fn limits_of_settlers_3() {
    limits(Game::S3);
}

#[test]
fn limits_of_settlers_4() {
    limits(Game::S4);
}

#[test]
fn smallest_and_largest() {
    let mut list = Vec::new();
    for game in GAMES {
        for s in about(game).into_iter().filter(|s| s.id == "size") {
            for (high, players) in [(false, 1), (false, 8), (true, if game == Game::S2 { 8 } else { 20 })] {
                // one of the largest is enough: Settlers III and IV are alike
                if !(high && game == Game::S3) {
                    let mut r = Recipe::new(game, "size");
                    r.set("size", end(&s.kind, high)).unwrap();
                    r.set("players", players).unwrap();
                    list.push(r);
                }
            }
        }
    }
    let mut r = Recipe::new(Game::S2, "narrow");
    r.set("size", 32).unwrap();
    r.set("height", 256).unwrap();
    list.push(r);
    many(&list, |r| {
        make(r);
    });
}

#[test]
fn surprises() {
    let list: Vec<(Game, u64)> = GAMES.into_iter().flat_map(|g| (0..60).map(move |n| (g, n))).collect();
    many(&list, |&(game, n)| {
        let mut r = small(game, "", 2 + n as i32 % 4);
        r.surprise(n);
        make(&r);
    });
}

#[test]
fn teams() {
    let list: Vec<(Game, &str, i32)> = GAMES
        .into_iter()
        .flat_map(|g| ["together", "opposite", "mixed"].into_iter().flat_map(move |l| (0..4).map(move |n| (g, l, n))))
        .collect();
    many(&list, |&(game, layout, n)| {
        let mut r = small(game, &format!("teams {n}"), 6);
        r.set("teams", 2 + n % 2).unwrap();
        r.set("team_layout", layout).unwrap();
        r.set("connected", ["auto", "yes", "teams", "no"][n as usize]).unwrap();
        let map = make(&r);
        let lands = lands(&map.doc);
        assert_eq!(map.doc.info().setups.len(), 2);
        for p in 0..6 {
            for q in 0..p {
                let together = match n {
                    0 | 1 => true,
                    2 => map.teams[p] == map.teams[q],
                    _ => false,
                };
                // a team that is not side by side cannot always be joined
                if n != 2 || layout == "together" {
                    assert_eq!(lands[p] == lands[q], together, "{game:?} {layout} {n}: {lands:?} {:?}", map.teams);
                }
            }
        }
    });
}

#[test]
fn presets_work() {
    let list: Vec<(Game, &str)> = GAMES
        .into_iter()
        .flat_map(|g| wusel_mapgen::presets::presets().iter().map(move |p| (g, p.id)))
        // the largest one is tried above
        .filter(|(g, id)| *g == Game::S2 || *id != "twelve")
        .collect();
    many(&list, |&(game, id)| {
        let p = wusel_mapgen::presets::presets().iter().find(|p| p.id == id).unwrap();
        let mut r = p.recipe(game, "test");
        if game != Game::S2 {
            // smaller, or it would take too long
            r.set("size", 256).unwrap();
        }
        make(&r);
    });
}
