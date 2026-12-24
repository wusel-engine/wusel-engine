// SPDX-License-Identifier: GPL-3.0-or-later

//! Codes people have shared have to go on working, and to give the map they
//! gave when they were made.
//!
//! `tests/codes.txt` only grows: one line for each code, with the sum of its
//! map in front. If this test fails after a change to a step, the step needs
//! a new version (see `steps.rs`), not a new sum. To add lines for a new
//! version of the generator:
//! `cargo test --test codes -- --ignored --nocapture more_codes`.

#[path = "../examples/sketches/sheets.rs"]
mod sheets;

use serde_json::{Value, json};
use wusel_map::doc::Game;
use wusel_mapgen::settings::GAMES;
use wusel_mapgen::sketch::{Close, symmetry};
use wusel_mapgen::{Error, GENERATOR, Note, Recipe, Sketch, generate, presets, sum};
use wusel_share::{Kind, encode};

const CODES: &str = include_str!("codes.txt");

fn lines() -> impl Iterator<Item = (u64, &'static str)> {
    CODES.lines().filter(|l| !l.starts_with('#') && !l.is_empty()).map(|l| {
        let (sum, code) = l.split_once(' ').unwrap();
        (u64::from_str_radix(sum, 16).unwrap(), code)
    })
}

#[test]
fn old_codes_give_the_same_maps() {
    let list: Vec<(u64, &str)> = lines().collect();
    assert!(list.len() >= 12);
    std::thread::scope(|s| {
        for chunk in list.chunks(list.len().div_ceil(4)) {
            s.spawn(move || {
                for (wanted, code) in chunk {
                    let (recipe, notes) = Recipe::from_text(code).unwrap();
                    assert!(notes.is_empty(), "{notes:?}");
                    let map = generate(&recipe).unwrap();
                    assert_eq!(format!("{:016x}", sum(&map.doc)), format!("{wanted:016x}"), "{}", recipe.to_text());
                }
            });
        }
    });
}

/// Prints new lines for `codes.txt`.
#[test]
#[ignore = "only to make new lines"]
fn more_codes() {
    println!("# generator {GENERATOR}");
    for (n, game) in GAMES.into_iter().cycle().take(15).enumerate() {
        let mut r = if n < 6 {
            presets::presets()[n * 2 + 1].recipe(game, &format!("old code {n}"))
        } else {
            let mut r = Recipe::new(game, "");
            r.set("players", 2 + n as i32 % 5).unwrap();
            r.surprise(n as u64);
            r
        };
        r.set("size", if game.has_triangles() { 80 } else { 224 }).unwrap();
        println!("{:016x} {}", sum(&generate(&r).unwrap().doc), r.code("0.3.0"));
    }
    println!("# with a sketch");
    for (n, (name, players, draw)) in sheets::SHEETS.into_iter().enumerate() {
        let game = GAMES[n % GAMES.len()];
        let mut r = Recipe::new(game, &format!("old {name}"));
        r.set("players", players).unwrap();
        r.set("size", if game.has_triangles() { 80 } else { 224 }).unwrap();
        let mut sketch = Sketch::for_recipe(&r);
        sketch.close = Close::ALL[n / GAMES.len() % 3];
        draw(&mut sheets::Pen { sketch: &mut sketch, game });
        r.sketch = Some(sketch);
        println!("{:016x} {}", sum(&generate(&r).unwrap().doc), r.code("0.4.0"));
    }
    println!("# flags on mirrored sheets, as the first generator and as this one place them");
    for (game, word) in [(Game::S4, "antidiagonal"), (Game::S2, "third_turns"), (Game::S3, "half_turn"), (Game::Widelands, "third_turns"), (Game::S1, "antidiagonal")] {
        let mut r = Recipe::new(game, &format!("old {word}"));
        r.set("symmetry", word).unwrap();
        r.set("size", if game.has_triangles() { 80 } else { 224 }).unwrap();
        let mut sketch = Sketch::for_recipe(&r);
        let grid = sketch.grid(game);
        let (x, y) = sheets::FLAGS[0];
        sheets::Pen { sketch: &mut sketch, game }.start(0, x, y);
        let all = symmetry(&grid, word).unwrap().of(&grid, sketch.start(0).unwrap());
        all.iter().enumerate().for_each(|(n, j)| sketch.set_start(n, Some(j.0)));
        r.set("players", all.len() as i32).unwrap();
        r.sketch = Some(sketch);
        for generator in [1, GENERATOR] {
            r.generator = generator;
            println!("{:016x} {}", sum(&generate(&r).unwrap().doc), r.code("0.5.0"));
        }
    }
}

fn some_json() -> Value {
    let (_, code) = lines().next().unwrap();
    Recipe::from_text(code).unwrap().0.to_json()
}

fn read(json: &Value) -> (Recipe, Vec<Note>) {
    Recipe::from_text(&encode(Kind::Map, "9.9.9", json)).unwrap()
}

#[test]
fn a_code_with_unknown_settings() {
    let mut json = some_json();
    json["settings"]["volcanoes"] = json!(12);
    json["settings"]["style"] = json!("donut");
    json["weather"] = json!("rain");
    let (recipe, notes) = read(&json);
    assert_eq!(notes.len(), 3, "{notes:?}");
    assert!(notes.contains(&Note::UnknownSetting("volcanoes".into())));
    assert!(notes.contains(&Note::UnknownChoice { id: "style", value: "donut".into() }));
    assert!(generate(&recipe).is_ok());
    // passed on, nothing is lost
    assert_eq!(recipe.to_json(), json);
}

#[test]
fn a_code_from_before_a_setting_existed() {
    let mut json = some_json();
    let game = Game::from_prefix(json["game"].as_str().unwrap()).unwrap();
    let all = json["settings"].as_object_mut().unwrap();
    for id in ["fish", "middle", "vein_size"] {
        assert!(all.remove(id).is_some());
    }
    let (recipe, notes) = read(&json);
    assert!(notes.is_empty(), "{notes:?}");
    for s in wusel_mapgen::settings::about(game) {
        if ["fish", "middle", "vein_size"].contains(&s.id) {
            assert_eq!(recipe.get(s.id), Some(&s.before));
        }
    }
    assert!(generate(&recipe).is_ok());
}

#[test]
fn a_code_from_the_future() {
    let mut json = some_json();
    json["generator"] = json!(GENERATOR + 7);
    json["settings"]["water"] = json!(100_000);
    json["settings"]["comets"] = json!({ "size": [1, 2], "tail": true });
    let (recipe, notes) = read(&json);
    assert!(notes.contains(&Note::Newer { generator: GENERATOR + 7 }));
    assert!(notes.iter().any(|n| matches!(n, Note::Limited { id: "water", .. })));
    let map = generate(&recipe).unwrap();
    assert!(map.notes.contains(&Note::Newer { generator: GENERATOR + 7 }), "said with the map as well");
    assert_eq!(recipe.to_json()["generator"], json!(GENERATOR + 7), "it is still a code of that version");
}

#[test]
fn a_cut_code() {
    let (_, code) = lines().next().unwrap();
    for part in [20, code.len() / 2, code.len() - 1] {
        assert!(matches!(Recipe::from_text(&code[..part]), Err(Error::Share(wusel_share::Error::Cut))));
    }
}

#[test]
fn a_code_in_a_message() {
    let (_, code) = lines().nth(1).unwrap();
    let broken: Vec<&str> = (0..code.len()).step_by(70).map(|i| &code[i..code.len().min(i + 70)]).collect();
    let message = format!("look at this one:\n```\n{}\n```\n> best map ever :island:", broken.join("\n"));
    let (found, notes) = Recipe::from_text(&message).unwrap();
    assert!(notes.is_empty());
    assert!(found == Recipe::from_text(code).unwrap().0);
}
