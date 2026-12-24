// SPDX-License-Identifier: GPL-3.0-or-later

//! Maps made from sketches: playable like all others, the same every time,
//! and still what somebody has drawn.

#[path = "../examples/sketches/sheets.rs"]
mod sheets;

use sheets::{FLAGS, Pen, SHEETS};
use wusel_map::{
    check::{Fault, Severity, check},
    doc::{Game, Layer},
    grid::{Grid, Images},
    heights, rings,
};
use wusel_mapgen::{
    Good, Map, Recipe, Sketch, generate,
    settings::{GAMES, Kind, about},
    sketch::{Close, Paint, Wrong, symmetry},
    sum,
};

fn recipe(game: Game, name: &str, seed: &str, close: Close) -> Recipe {
    let (_, players, draw) = SHEETS.iter().find(|s| s.0 == name).unwrap();
    let mut r = Recipe::new(game, seed);
    r.set("players", *players).unwrap();
    r.set("size", if game.has_triangles() { 96 } else { 256 }).unwrap();
    let mut sketch = Sketch::for_recipe(&r);
    sketch.close = close;
    draw(&mut Pen { sketch: &mut sketch, game });
    r.sketch = Some(sketch);
    r
}

/// Makes a map, and everything that must not be is reported.
fn make(r: &Recipe, what: &str) -> Map {
    let map = generate(r).unwrap_or_else(|e| panic!("{what}: {e}"));
    let bad: Vec<String> = check(&map.doc).into_iter().filter(|p| p.severity == Severity::Error).map(|p| p.to_string()).collect();
    assert!(bad.is_empty(), "{what}: {bad:?}");
    assert!(heights::too_steep(&map.doc).is_empty(), "{what}: too steep");
    if let Some(table) = wusel_map::terrain::Table::of(map.doc.ground()) {
        assert!(rings::misfits(&map.doc.grid(), table, map.doc.layer(Layer::Ground)).is_empty(), "{what}: borders");
    }
    map
}

/// Percent of the cells that became what was painted.
fn kept(map: &Map, paint: Paint) -> Option<u32> {
    map.kept.iter().find(|k| k.0 == paint && k.1 > 0).map(|k| k.2 * 100 / k.1)
}

fn all_sheets(game: Game) {
    std::thread::scope(|s| {
        for part in 0..4 {
            s.spawn(move || {
                for (n, (name, players, _)) in SHEETS.iter().enumerate().filter(|(n, _)| n % 4 == part) {
                    for seed in ["amber", "birch"] {
                        let what = format!("{game:?} {name} {seed}");
                        let r = recipe(game, name, seed, Close::Roughly);
                        let map = make(&r, &what);
                        assert!(map.troubles.iter().all(|t| !t.what.is_fatal()), "{what}: {:?}", map.troubles);
                        assert_eq!(map.report.goods.len(), *players as usize, "{what}");
                        // small islands have no room for a mountain as large as it was drawn, even
                        // less where headquarters need more of it
                        let rock = if game == Game::Widelands { 40 } else { 45 };
                        for (paint, least) in [(Paint::Land, 75), (Paint::Water, 75), (Paint::Mountain, rock), (Paint::River, 80)] {
                            let share = kept(&map, paint).unwrap_or(100);
                            assert!(share >= least, "{what}: {share} % of {}", paint.key());
                        }
                        assert!(r.code("0.5.0").len() < 2000, "{what}: too long for a chat");
                        if n < 3 {
                            let (again, notes) = Recipe::from_text(&r.code("0.5.0")).unwrap();
                            assert!(notes.is_empty() && again == r, "{what}");
                            assert_eq!(sum(&map.doc), sum(&generate(&again).unwrap().doc), "{what}: not the same twice");
                        }
                    }
                }
            });
        }
    });
}

#[test]
fn sketches_for_settlers_1() {
    all_sheets(Game::S1);
}

#[test]
fn sketches_for_settlers_2() {
    all_sheets(Game::S2);
}

#[test]
fn sketches_for_widelands() {
    all_sheets(Game::Widelands);
}

#[test]
fn sketches_for_settlers_3() {
    all_sheets(Game::S3);
}

#[test]
fn sketches_for_settlers_4() {
    all_sheets(Game::S4);
}

#[test]
fn closely_is_closer_than_loosely() {
    for game in GAMES {
        let share = |close| {
            let all = ["bay", "ring", "letter"].map(|name| {
                let map = make(&recipe(game, name, "cedar", close), name);
                kept(&map, Paint::Land).unwrap() + kept(&map, Paint::Water).unwrap()
            });
            all.iter().sum::<u32>()
        };
        let (loose, closely) = (share(Close::Loose), share(Close::Closely));
        assert!(closely > loose, "{game:?}: {closely} and {loose}");
        assert!(closely >= 540, "{game:?}: {closely} of 600");
    }
}

/// Steps from the points of `from` over those that are good.
fn steps(grid: &Grid, from: &[bool], good: impl Fn(usize) -> bool) -> Vec<u32> {
    let mut out: Vec<u32> = from.iter().map(|f| if *f { 0 } else { u32::MAX }).collect();
    let mut list: Vec<usize> = (0..grid.len()).filter(|&i| from[i]).collect();
    let mut at = 0;
    while let Some(&i) = list.get(at) {
        at += 1;
        for j in grid.neighbours(i) {
            if out[j] == u32::MAX && good(j) {
                out[j] = out[i] + 1;
                list.push(j);
            }
        }
    }
    out
}

/// Making homes equal moves coasts. It must not build banks along them, with canals behind.
#[test]
fn no_canals_along_the_coast() {
    let arm = |seed: &str, balance: &str| {
        let mut r = Recipe::new(Game::S4, seed);
        for (id, value) in [("players", "4"), ("size", "512"), ("rivers", "0"), ("lakes", "0"), ("balance", balance)] {
            r.set_text(id, value).unwrap();
        }
        let mut sketch = Sketch::for_recipe(&r);
        let mut pen = Pen { sketch: &mut sketch, game: Game::S4 };
        // two arms of land, one much smaller than the other
        pen.line(Paint::Land, 16, &[(25, 20), (50, 16), (74, 22), (82, 40), (80, 62), (70, 80)]);
        pen.line(Paint::Land, 16, &[(20, 30), (45, 28), (70, 34), (72, 60)]);
        pen.line(Paint::Land, 16, &[(18, 42), (60, 40), (62, 52)]);
        pen.line(Paint::Land, 16, &[(20, 55), (24, 72), (40, 80), (36, 62), (30, 52)]);
        pen.line(Paint::Mountain, 11, &[(36, 24), (52, 27), (64, 38)]);
        for (n, (x, y)) in [(25, 28), (76, 42), (29, 70)].into_iter().enumerate() {
            pen.start(n, x, y);
        }
        r.sketch = Some(sketch);
        make(&r, seed)
    };
    std::thread::scope(|s| {
        for seed in ["calm barley 917", "rainy brook 131", "birch", "dune"] {
            s.spawn(move || {
                let (before, after) = (arm(seed, "off").doc, arm(seed, "repair").doc);
                let grid = after.grid();
                let old: Vec<bool> = (0..grid.len()).map(|i| !before.is_water(i)).collect();
                let new: Vec<usize> = (0..grid.len()).filter(|&i| !old[i] && !after.is_water(i)).collect();
                // from new land to the old coast: straight, and with dry feet
                let straight = steps(&grid, &old, |_| true);
                let walk = steps(&grid, &old, |i| !after.is_water(i));
                let behind = new.iter().filter(|&&i| walk[i] > 2 * straight[i] + 4).count();
                println!("{seed}: {} points of new land, {behind} of them behind water", new.len());
                assert!(new.len() > 1000 && behind * 30 <= new.len(), "{seed}: {behind} of {} points are behind water", new.len());
            });
        }
    });
}

/// The same sheet and another seed is another map; without the sheet the map is as it always was.
#[test]
fn seeds_and_sheets_matter() {
    let a = recipe(Game::S2, "bay", "oak", Close::Roughly);
    let (mut b, mut c, mut blank) = (a.clone(), a.clone(), a.clone());
    b.seed = "elm".into();
    c.sketch = None;
    blank.sketch = Some(Sketch::for_recipe(&a));
    let all = [&a, &b, &c].map(|r| sum(&generate(r).unwrap().doc));
    assert!(all[0] != all[1] && all[0] != all[2]);
    // an empty sheet says nothing, but it works
    make(&blank, "blank");
}

#[test]
fn a_mirrored_sheet_gives_equal_sides() {
    for game in GAMES {
        let mut r = Recipe::new(game, "mirror");
        r.set("players", 2).unwrap();
        r.set("size", if game.has_triangles() { 96 } else { 256 }).unwrap();
        r.set("symmetry", "half_turn").unwrap();
        let mut sketch = Sketch::for_recipe(&r);
        // on one side only: the generator completes the other
        let mut pen = Pen { sketch: &mut sketch, game };
        pen.line(Paint::Land, 40, &[(30, 30), (50, 50)]);
        pen.line(Paint::Mountain, 10, &[(24, 40), (34, 20)]);
        pen.start(0, 30, 34);
        r.sketch = Some(sketch);
        let map = make(&r, "half turn");
        assert!(map.report.difference <= 1, "{game:?}: {}", map.report.difference);
    }
}

#[test]
fn starts_are_where_they_were_drawn() {
    for game in GAMES {
        let r = recipe(game, "valley", "fir", Close::Closely);
        let sketch = r.sketch.clone().unwrap();
        let (sheet, map) = (sketch.grid(game), make(&r, "starts"));
        let grid = map.doc.grid();
        let step = i32::from(map.doc.size().0) / i32::from(sketch.size().0);
        for (player, cell) in sketch.starts() {
            let (x, y) = sheet.xy(cell);
            let drawn = grid.index((i32::from(x) * step + step / 2) as u16, (i32::from(y) * step + step / 2) as u16).unwrap();
            let (x, y) = map.doc.info().players[player].start.unwrap();
            let far = grid.distance(drawn, grid.index(x, y).unwrap());
            assert!(far <= step * 4, "{game:?} player {player}: {far} away, a cell is {step}");
        }
    }
}

/// Whoever sets flags gets the places they are set at, with room to build around them: on a sheet
/// with hardly anything else, on one that is mirrored in every way its game has, and on land that
/// lies there several times.
#[test]
fn every_flag_is_a_place() {
    std::thread::scope(|s| {
        for game in GAMES {
            s.spawn(move || {
                let mut r = Recipe::new(game, "flags");
                r.set("size", if game.has_triangles() { 128 } else { 320 }).unwrap();
                let grid = Sketch::for_recipe(&r).grid(game);
                let words = about(game).into_iter().find(|s| s.id == "symmetry").map(|s| s.kind);
                let Some(Kind::Choice { options, .. }) = words else { panic!("no symmetries") };
                // (six and eight parts have no room for flags that are not in the middle of them)
                let few = |w: &&str| !["auto", "copies"].contains(w) && symmetry(&grid, w).is_some_and(|i| i.parts() <= 4);
                for word in options.into_iter().map(|o| o.0).filter(few) {
                    flags(&r, word, 1);
                }
                flags(&r, "none", 2);
                flags(&r, "half_turn", 2);
            });
        }
    });
}

fn flags(r: &Recipe, word: &str, across: i32) {
    let game = r.game();
    let what = format!("{game:?} {word} {across}");
    let mut r = r.clone();
    r.set("symmetry", word).unwrap();
    r.set("tiles_across", across).unwrap();
    let mut sketch = Sketch::for_recipe(&r);
    let grid = sketch.grid(game);
    let images = symmetry(&grid, word).unwrap();
    // as many of them as have room beside each other with all their images
    let mut cells: Vec<usize> = Vec::new();
    for (x, y) in FLAGS {
        Pen { sketch: &mut sketch, game }.start(0, x, y);
        let all: Vec<usize> = images.of(&grid, sketch.start(0).unwrap()).into_iter().map(|j| j.0).collect();
        let far = |a: usize, b: usize| a == b || grid.distance(a, b) >= grid.w / 3;
        if all.len() == images.parts() && all.iter().all(|a| all.iter().chain(&cells).all(|b| far(*a, *b))) {
            cells.extend(all);
        }
    }
    let players = cells.len();
    assert!(players >= 2, "{what}: {players}");
    cells.iter().enumerate().for_each(|(n, c)| sketch.set_start(n, Some(*c)));
    r.set("players", players as i32).unwrap();
    r.sketch = Some(sketch.clone());
    let map = make(&r, &what);
    assert!(map.troubles.is_empty(), "{what}: {:?}", map.troubles);
    let all: Vec<_> = map.doc.info().players.iter().map(|p| p.start.expect("everybody has a place")).collect();
    assert_eq!(all.len(), players * across as usize, "{what}");

    // the land alone; its copies are like it
    r.set("tiles_across", 1).unwrap();
    let one = if across > 1 { make(&r, &what) } else { map };
    let to = one.doc.grid();
    let step = i32::from(one.doc.size().0) / i32::from(sketch.size().0);
    let mut far = Vec::new();
    for (player, cell) in sketch.starts() {
        let (x, y) = grid.xy(cell);
        let drawn = to.index((i32::from(x) * step + step / 2) as u16, (i32::from(y) * step + step / 2) as u16).unwrap();
        let (x, y) = one.doc.info().players[player].start.unwrap();
        far.push(to.distance(drawn, to.index(x, y).unwrap()));
        let first = one.doc.info().players[0].start.unwrap();
        let way = |a: (u16, u16), b: (u16, u16)| (i32::from(b.0) - i32::from(a.0), i32::from(b.1) - i32::from(a.1));
        for copy in all.chunks(players) {
            assert_eq!(way(copy[0], copy[player]), way(first, (x, y)), "{what}: player {player}");
        }
    }
    // whoever is the image of somebody on the sheet is it on the land, to the step
    let on_land = symmetry(&to, word).unwrap();
    let places: Vec<usize> = one.doc.info().players.iter().map(|p| p.start.and_then(|(x, y)| to.index(x, y)).unwrap()).collect();
    for group in places.chunks(images.parts()) {
        let all: Vec<usize> = on_land.of(&to, group[0]).into_iter().map(|j| j.0).collect();
        assert!(group.iter().all(|i| all.contains(i)), "{what}: {group:?} are no images of each other: {all:?}");
    }
    let good = |g: Good| one.report.goods.iter().map(|p| p[g as usize]).collect::<Vec<i64>>();
    let (land, large) = (good(Good::Land), good(Good::BigSites));
    println!("{what}: a cell is {step} steps; {far:?} steps away; land {land:?}, places for large houses {large:?}");
    assert!(far.iter().all(|f| *f <= step * 3), "{what}: {far:?} away, a cell is {step}");
    let least = if game.has_triangles() { 150 } else { 400 };
    assert!(land.iter().all(|l| *l >= least) && large.iter().all(|b| *b >= 5), "{what}: land {land:?}, large houses {large:?}");
}

/// Flags where nobody can begin: what is wrong is said, with the player it is about.
#[test]
fn a_flag_where_nobody_can_begin() {
    for game in GAMES {
        let mut r = Recipe::new(game, "bad flags");
        r.set("players", 3).unwrap();
        r.set("size", if game.has_triangles() { 128 } else { 320 }).unwrap();
        let mut sketch = Sketch::for_recipe(&r);
        let mut pen = Pen { sketch: &mut sketch, game };
        pen.line(Paint::Water, 36, &[(74, 26), (80, 30)]);
        pen.line(Paint::Land, 40, &[(30, 40), (36, 70)]);
        // in the middle of the lake, and two side by side
        pen.start(0, 77, 28);
        pen.start(1, 30, 60);
        pen.start(2, 33, 60);
        r.sketch = Some(sketch);
        // (the check of the map would complain about these two as well)
        let map = generate(&r).unwrap();
        let all: Vec<Wrong> = map.troubles.iter().map(|t| t.what).collect();
        assert!(all.contains(&Wrong::InWater(0)), "{game:?}: {all:?}");
        assert!(all.iter().any(|w| matches!(w, Wrong::TooClose(1, 2) | Wrong::TooClose(2, 1))), "{game:?}: {all:?}");
        assert!(map.troubles.iter().all(|t| !t.cells.is_empty()), "{game:?}: where it is, too");
    }
}

/// What cannot work is said; there is a map all the same, or a plain error.
#[test]
fn what_cannot_work() {
    for game in GAMES {
        let mut r = Recipe::new(game, "trouble");
        r.set("players", 4).unwrap();
        r.set("size", if game.has_triangles() { 96 } else { 256 }).unwrap();
        let wrong = |r: &Recipe, draw: &dyn Fn(&mut Pen)| {
            let mut sketch = Sketch::for_recipe(r);
            draw(&mut Pen { sketch: &mut sketch, game });
            let mut r = r.clone();
            r.sketch = Some(sketch);
            let g = wusel_mapgen::Generator::new(&r).unwrap();
            let before: Vec<Wrong> = g.troubles().iter().map(|t| t.what).collect();
            if let Ok(m) = g.finish() {
                assert!(before.iter().all(|w| m.troubles.iter().any(|t| t.what == *w)));
                return m.troubles.iter().map(|t| t.what).collect::<Vec<_>>();
            }
            before
        };
        let sea = wrong(&r, &|p| p.all(Paint::Water));
        assert!(sea.contains(&Wrong::NoLand), "{game:?}: {sea:?}");
        let tiny = wrong(&r, &|p| {
            p.all(Paint::Water);
            p.line(Paint::Land, 24, &[(50, 50)]);
        });
        assert!(tiny.iter().any(|w| matches!(w, Wrong::TooFew { players: 4, room } if *room < 4)), "{game:?}: {tiny:?}");
        let wet = wrong(&r, &|p| {
            p.all(Paint::Water);
            p.line(Paint::Land, 40, &[(30, 50), (30, 60)]);
            p.start(2, 85, 20);
        });
        assert!(wet.contains(&Wrong::InWater(2)), "{game:?}: {wet:?}");
    }
}

/// Whatever somebody scribbles, there is no panic.
#[test]
fn scribbles_by_chance() {
    std::thread::scope(|s| {
        for part in 0..4u32 {
            s.spawn(move || {
                for n in (0..40).filter(|n| n % 4 == part) {
                    let game = GAMES[n as usize % GAMES.len()];
                    let mut r = Recipe::new(game, &format!("chance {n}"));
                    r.surprise(u64::from(n));
                    r.set("size", if game.has_triangles() { 64 } else { 192 }).unwrap();
                    if n % 3 == 0 {
                        r.set("symmetry", "none").unwrap();
                    }
                    let mut sketch = Sketch::for_recipe(&r);
                    sketch.close = Close::ALL[n as usize % 3];
                    let mut x = n.wrapping_mul(2_654_435_761).max(1);
                    let mut dice = |most: i32| {
                        x ^= x << 13;
                        x ^= x >> 17;
                        x ^= x << 5;
                        (x % most as u32) as i32
                    };
                    let grid = sketch.grid(game);
                    for _ in 0..=dice(14) {
                        let paint = Paint::ALL[dice(Paint::COUNT as i32) as usize];
                        let (from, to) = (dice(grid.len() as i32) as usize, dice(grid.len() as i32) as usize);
                        let (a, b) = (sketch.place(&grid, from), sketch.place(&grid, to));
                        sketch.stroke(&grid, &Images::none(), a, b, dice(1400), paint);
                    }
                    for p in 0..dice(4) as usize {
                        sketch.set_start(p, Some(dice(grid.len() as i32) as usize));
                    }
                    r.sketch = Some(sketch);
                    let Ok(map) = generate(&r) else { continue };
                    assert!(heights::too_steep(&map.doc).is_empty(), "{n}: {}", r.to_json());
                    if map.troubles.iter().all(|t| !t.what.is_fatal()) {
                        // two may be drawn side by side, but then it is said
                        let is_said = |f: Fault| match f {
                            Fault::StartsClose(a, b) => map.troubles.iter().any(|t| {
                                let (a, b) = (a.into(), b.into());
                                t.what == Wrong::TooClose(a, b) || t.what == Wrong::TooClose(b, a)
                            }),
                            _ => false,
                        };
                        let bad = check(&map.doc).into_iter().filter(|p| p.severity == Severity::Error && !is_said(p.fault));
                        let bad: Vec<_> = bad.map(|p| p.to_string()).collect();
                        assert!(bad.is_empty(), "{n}: {bad:?} {:?} {}", map.troubles, r.code("0.5.0"));
                    }
                }
            });
        }
    });
}
