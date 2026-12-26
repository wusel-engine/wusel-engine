// SPDX-License-Identifier: GPL-3.0-or-later

//! Many small maps of all kinds: they have to be playable, fair, symmetric
//! where that is asked for, and the same every time.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use wusel_map::check::{Severity, check, start_fits};
use wusel_map::doc::{Document, Game, Layer};
use wusel_map::land::Lands;
use wusel_map::terrain::layer_of;
use wusel_map::{formats, heights, rings};
use wusel_mapgen::settings::{GAMES, Kind, SYMMETRIES, Value, WORLD, about};
use wusel_mapgen::{Good, Map, Recipe, generate, sum};

fn small(game: Game, seed: &str, players: i32) -> Recipe {
    let mut r = Recipe::new(game, seed);
    // it grows by itself for more players
    r.set("size", if game.has_triangles() { 64 } else { 128 }).unwrap();
    r.set("players", players).unwrap();
    if game.has_rings() {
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
    // (in Widelands that is only a warning)
    let grid = map.doc.grid();
    for (x, y) in map.doc.info().players.iter().filter_map(|p| p.start) {
        let fits = grid.index(x, y).and_then(|i| start_fits(&map.doc, i));
        assert!(fits != Some(false), "no headquarters at {x}, {y}: {}", what());
    }
    assert!(heights::too_steep(&map.doc).is_empty(), "too steep: {}", what());
    if let Some(table) = wusel_map::terrain::Table::of(map.doc.ground()) {
        assert!(rings::misfits(&map.doc.grid(), table, map.doc.layer(Layer::Ground)).is_empty(), "{}", what());
    }
    if let Some(&Value::Number(asked)) = r.get("players") {
        let mut starts: Vec<_> = map.doc.info().players.iter().filter_map(|p| p.start).collect();
        starts.sort_unstable();
        starts.dedup();
        assert_eq!(starts.len(), asked as usize, "places to begin: {}", what());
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
    let list: Vec<(&str, usize)> = options.iter().filter(|o| o.0 != WORLD).flat_map(|o| (0..24).map(|n| (o.0, n))).collect();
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
fn styles_of_settlers_1() {
    all_styles(Game::S1);
}

#[test]
fn styles_of_widelands() {
    all_styles(Game::Widelands);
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

/// The largest side the original knew: larger ones take as long as they are large (`far_beyond_the_originals`).
fn usual(game: Game) -> i32 {
    wusel_map::memory::usual_side(game).into()
}

/// Whether to do all of it (`WUSEL_DEEP=1`): see AGENTS.md, "The deep set".
fn deep() -> bool {
    std::env::var_os("WUSEL_DEEP").is_some()
}

fn limits(game: Game) {
    // (land several times: `limits_of_several_times`)
    let mut table = about(game);
    table.retain(|s| !s.id.starts_with("tiles_"));
    // (a world of Settlers I is nothing to make here)
    for s in &mut table {
        if let Kind::Choice { options, .. } = &mut s.kind {
            options.retain(|o| o.0 != WORLD);
        }
    }
    let mut list = Vec::new();
    for s in table.iter().filter(|s| s.id != "size" && s.id != "height") {
        for high in [false, true] {
            let mut r = small(game, s.id, 3);
            r.set(s.id, end(&s.kind, high)).unwrap();
            // As many players as there can be take longer than all the rest together: one game is
            // enough for them, the others are tried with many.
            if s.id == "players" && high && game != Game::S2 && !deep() {
                r.set("players", 64).unwrap();
            }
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
fn limits_of_settlers_1() {
    limits(Game::S1);
}

#[test]
fn limits_of_widelands() {
    limits(Game::Widelands);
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

/// The land as often as the settings allow: only sums, because nobody has the memory for it. A
/// real one of moderate size is made in `land_several_times`.
#[test]
fn limits_of_several_times() {
    for game in GAMES {
        let mut r = small(game, "many times", 2);
        let times = about(game).into_iter().filter(|s| ["tiles_across", "tiles_down"].contains(&s.id));
        for s in times {
            r.set(s.id, end(&s.kind, true)).unwrap();
        }
        let (repeat, side) = (r.repeat(), if game.has_triangles() { 64 } else { 128 });
        assert_eq!(repeat.copies(), wusel_map::doc::MAX_PLAYERS * wusel_map::doc::MAX_PLAYERS);
        // more than there are coordinates, or a land in which every copy has a place
        match wusel_map::repeat::Layout::new(game, side, side, repeat, [0; 4]) {
            Ok(l) => assert_eq!(l.grid().len(), repeat.copies() * usize::from(side) * usize::from(side)),
            Err(e) => assert!(e.to_string().contains("have no number"), "{e}"),
        }
        let repeat = wusel_map::repeat::Repeat { across: 40, down: 1, ..repeat };
        assert!(wusel_map::repeat::Layout::new(game, 1024, 1024, repeat, [0; 4]).is_ok() == (40 * 1024 <= u32::from(u16::MAX)));
        assert!(wusel_map::repeat::Layout::new(game, 2048, 1024, repeat, [0; 4]).is_err());
    }
}

#[test]
fn smallest_and_largest() {
    let mut list = Vec::new();
    for game in GAMES {
        for s in about(game).into_iter().filter(|s| s.id == "size") {
            for (high, players) in [(false, 1), (false, 8), (true, if game.has_triangles() { 8 } else { 20 })] {
                // one of the very largest is enough: Settlers III and IV are alike, and it takes long
                if !high || !matches!(game, Game::S2 | Game::S3) || deep() {
                    let mut r = Recipe::new(game, "size");
                    r.set("size", if high { usual(game).into() } else { end(&s.kind, false) }).unwrap();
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

/// Larger than any map of the originals; in the deep set the largest there is.
#[test]
fn far_beyond_the_originals() {
    many(&[Game::S2, Game::S4], |&game| {
        let mut r = Recipe::new(game, "far");
        let side = if deep() { wusel_map::memory::longest_side(game).into() } else { usual(game) * 3 / 2 };
        r.set("size", side).unwrap();
        r.set("players", 6).unwrap();
        if game == Game::S2 && !deep() {
            r.set("height", usual(game) / 2).unwrap();
        }
        let begun = std::time::Instant::now();
        let map = make(&r);
        println!("{game:?} {:?}: {:.1?}", map.doc.size(), begun.elapsed());
        assert_eq!(i32::from(map.doc.size().0), side);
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
        for s in &map.doc.info().setups {
            assert_eq!(s.places.iter().map(|p| p.0).min(), Some(game.first_team()), "{game:?}: {s:?}");
        }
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
        .filter(|(g, id)| g.has_triangles() || *id != "twelve")
        .collect();
    many(&list, |&(game, id)| {
        let p = wusel_mapgen::presets::presets().iter().find(|p| p.id == id).unwrap();
        let mut r = p.recipe(game, "test");
        if game.has_rings() {
            // smaller, or it would take too long
            r.set("size", 256).unwrap();
        }
        make(&r);
    });
}

/// The land several times: every copy is what the map would be alone, with
/// players of its own.
#[test]
fn land_several_times() {
    for game in GAMES {
        let mut r = Recipe::new(game, "again and again");
        r.set("size", if game.has_triangles() { 64 } else { 192 }).unwrap();
        r.set("players", 3).unwrap();
        r.set("teams", 2).unwrap();
        let one = generate(&r).unwrap();
        r.set("tiles_across", 3).unwrap();
        r.set("tiles_down", 2).unwrap();
        let many = generate(&r).unwrap();
        assert_eq!(many.report.goods.len(), 18);
        assert_eq!(many.report.difference, one.report.difference);
        assert_eq!(many.doc.info().players.iter().filter(|p| p.start.is_some()).count(), 18);
        let teams: std::collections::BTreeSet<u8> = many.teams.iter().copied().collect();
        assert_eq!(teams.len(), 12, "{:?}", many.teams);
        assert_eq!(many.teams.len(), 18);
        let ((w, h), (part_w, part_h)) = (many.doc.size(), one.doc.size());
        assert!(w <= part_w * 3 && w > part_w * 2 && h <= part_h * 2 && h > part_h, "{w} × {h}");
        // everybody begins on what the map alone has there
        for (n, p) in many.doc.info().players.iter().enumerate() {
            let (big, small) = (many.doc.grid(), one.doc.grid());
            let (at, own) = (p.start.unwrap(), one.doc.info().players[n % 3].start.unwrap());
            let (at, own) = (big.index(at.0, at.1).unwrap(), small.index(own.0, own.1).unwrap());
            for (i, j) in big.around(at, 6).into_iter().zip(small.around(own, 6)) {
                assert_eq!(many.doc.get(Layer::Ground, i), one.doc.get(Layer::Ground, j), "{game:?}, player {n}");
            }
        }
        // a code keeps it, and one without it means one copy
        let (back, notes) = Recipe::from_text(&r.code("test")).unwrap();
        assert!(back == r && notes.is_empty());
        r.set("tiles_across", 1).unwrap();
        r.set("tiles_down", 1).unwrap();
        assert!(!r.to_text().contains("tiles"));
        assert_eq!(Recipe::from_text(&r.to_text()).unwrap().0, r);
        let p = {
            r.set("tiles_across", 5).unwrap();
            wusel_mapgen::preview(&r, 200, true, false).unwrap()
        };
        assert_eq!(p.starts.len(), 15);
    }
}

#[test]
fn every_symmetry_has_a_picture() {
    for game in GAMES {
        let words = about(game).into_iter().find(|s| s.id == "symmetry").unwrap().kind;
        let Kind::Choice { options, .. } = words else { panic!() };
        for (word, _) in options {
            assert_eq!(wusel_mapgen::pattern(game, word, 84, 60).is_some(), word != "auto", "{game:?}: {word}");
        }
    }
}
