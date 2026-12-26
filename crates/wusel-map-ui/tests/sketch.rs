// SPDX-License-Identifier: GPL-3.0-or-later

//! Somebody draws a sketch with a mouse, with fingers and with a controller, and makes a map of it.

use crate::person;
use person::{Person, island, screens};
use std::path::PathBuf;
use wusel_input::{
    device::{MouseButton, PadAxis, PadButton, TouchPhase},
    key::Key,
};
use wusel_map::doc::Game;
use wusel_map_ui::Out;
use wusel_mapgen::{Recipe, sketch::{Close, Paint}};
use wusel_ui::node::id;

fn folder(name: &str) -> PathBuf {
    let f = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("sketch-{name}"));
    _ = std::fs::remove_dir_all(&f);
    std::fs::create_dir_all(&f).unwrap();
    f
}

fn small(game: Game) -> Recipe {
    let mut r = Recipe::new(game, "first");
    r.set("size", if game.has_rings() { 192 } else { 64 }).unwrap();
    r.set("players", 2).unwrap();
    r
}

fn at_the_sheet(name: &str, look: &str, screen: usize, game: Game, gives_recipe: bool) -> Person {
    let mut p = Person::new(look, "en", screens()[screen].1, island(game, 64), &folder(name));
    p.desk.begin_sketch(small(game), gives_recipe);
    p.wait(0.5);
    p
}

/// Cells of the sheet with this colour.
fn cells(p: &Person, paint: Paint) -> usize {
    p.desk.recipe().and_then(|r| r.sketch.as_ref()).map_or(0, |s| s.cells().iter().filter(|c| **c == paint).count())
}

#[test]
fn from_the_file_page_to_a_map_and_back() {
    for game in [Game::S1, Game::S2, Game::S4, Game::Widelands] {
        let mut p = Person::new("living", "en", screens()[1].1, island(game, 64), &folder(&format!("map-{game:?}")));
        p.click(id("menu"));
        p.choose(id("sketch"), 0);
        assert!(p.has("paint-land") && p.has("pen-line"), "{:?}", p.texts());
        assert!(p.desk.recipe().unwrap().sketch.is_none(), "an empty sheet is no sketch");
        // broad strokes
        for _ in 0..4 {
            p.key(Key::NumpadAdd);
        }
        for y in [-0.15, 0.0, 0.15] {
            let (a, b) = (p.land(0.1, y), p.land(0.45, y));
            p.drag(MouseButton::Left, a, b);
        }
        let land = cells(&p, Paint::Land);
        assert!(land > 100, "{game:?}: {land}");
        p.click(id("paint-mountain"));
        let (a, b) = (p.land(0.15, 0.0), p.land(0.3, 0.0));
        p.drag(MouseButton::Left, a, b);
        let high = cells(&p, Paint::Mountain);
        assert!(high > 10 && cells(&p, Paint::Land) < land);
        // back and forward
        p.ctrl(Key::KeyZ);
        assert_eq!((cells(&p, Paint::Mountain), cells(&p, Paint::Land)), (0, land));
        p.click(id("redo"));
        assert_eq!(cells(&p, Paint::Mountain), high);
        // the other button moves the sheet and changes nothing
        p.drag(MouseButton::Right, a, b);
        assert_eq!(cells(&p, Paint::Mountain), high);
        p.drag(MouseButton::Right, b, a);
        // with Ctrl it is left to chance again
        p.hold(Key::ControlLeft, true);
        p.drag(MouseButton::Left, a, b);
        p.hold(Key::ControlLeft, false);
        assert!(cells(&p, Paint::Mountain) < high);
        p.ctrl(Key::KeyZ);
        assert_eq!(cells(&p, Paint::Mountain), high);

        // four maps, and one of them
        let before = p.desk.doc().clone();
        p.click(id("sketch-make").at(1));
        assert!(p.has("to-sketch"), "{:?}", p.texts());
        p.until(|p| !p.reads("The land is being made"));
        p.choose(id("four maps"), 2);
        p.click(id("take-map"));
        p.until(|p| p.desk.doc().size() != (64, 64));
        p.wait(0.3);
        assert!(p.has("tool-ground"), "back over the land: {:?}", p.texts());
        assert!(p.desk.doc().info().players.iter().all(|p| p.start.is_some()));
        // one step
        p.ctrl(Key::KeyZ);
        assert_eq!(p.desk.doc().size(), before.size());
        // and the sheet is as it was
        p.click(id("menu"));
        p.choose(id("sketch"), 0);
        assert_eq!(cells(&p, Paint::Mountain), high);
        p.ctrl(Key::KeyZ);
        p.ctrl(Key::KeyZ);
        assert_eq!(cells(&p, Paint::Mountain), 0, "its steps are still there as well");
    }
}

#[test]
fn settings_of_the_sheet() {
    let mut p = at_the_sheet("settings", "living", 1, Game::S4, true);
    p.click(id("sketch-close"));
    let word = p.words.say("map-sketch-close-closely");
    if p.reads(&word) && p.desk.recipe().unwrap().sketch.is_none() {
        // a list opens, or the next one is chosen at once
        p.click_word(&word);
    }
    let (a, b) = (p.land(0.1, 0.0), p.land(0.3, 0.0));
    p.drag(MouseButton::Left, a, b);
    assert_ne!(p.desk.recipe().unwrap().sketch.as_ref().unwrap().close, Close::Roughly);
    // a code for others
    p.click(id("sketch-code"));
    let code = p.out.iter().find_map(|o| if let Out::Code(r) = o { Some(r.code("0.5.0")) } else { None }).expect("a code");
    assert!(code.len() < 2000);
    assert_eq!(&Recipe::from_text(&code).unwrap().0, p.desk.recipe().unwrap());
    // everything rubbed out, and back
    let land = cells(&p, Paint::Land);
    p.click(id("sketch-clear"));
    assert_eq!(cells(&p, Paint::Land), 0);
    p.click(id("undo"));
    assert_eq!(cells(&p, Paint::Land), land);
    // the page of the generator gets the recipe
    p.key(Key::Escape);
    let recipe = p.out.iter().find_map(|o| if let Out::Recipe(r) = o { Some(r.clone()) } else { None }).expect("the recipe");
    assert_eq!(recipe.sketch.unwrap().cells().iter().filter(|c| **c == Paint::Land).count(), land);
}

#[test]
fn both_halves_of_the_sheet_and_the_land_twice() {
    for game in [Game::S1, Game::S2, Game::S4, Game::Widelands] {
        let mut p = at_the_sheet(&format!("mirror-{game:?}"), "storybook", 1, game, true);
        p.click(id("sketch-mirror"));
        p.pick("symmetries", "Half a turn");
        assert!(!p.has("symmetries"), "the sheet again: {:?}", p.texts());
        let (a, b) = (p.land(0.2, 0.1), p.land(0.3, 0.1));
        p.drag(MouseButton::Left, a, b);
        let land = cells(&p, Paint::Land);
        let sheet = p.desk.recipe().and_then(|r| r.sketch.clone()).expect("a sheet");
        let grid = sheet.grid(game);
        let images = wusel_mapgen::sketch::symmetry(&grid, "half_turn").expect("every game has it");
        assert!(land > 2 && sheet.evenness(&grid, &images) == 100, "{game:?}: {land}");
        // the finished land lies there twice
        p.click(id("sketch-mirror"));
        p.choose(id("tiles-across"), 0);
        p.key(Key::Escape);
        assert!(p.reads("2 × 1"), "{:?}", p.texts());
        p.key(Key::Escape);
        let r = p.out.iter().find_map(|o| if let Out::Recipe(r) = o { Some(r.clone()) } else { None }).expect("the recipe");
        assert_eq!((r.repeat().across, r.repeat().down), (2, 1));
        assert_eq!(r.get("symmetry"), Some(&wusel_mapgen::settings::Value::Word("half_turn".into())));
    }
}

/// Where the players begin: found by its name, set, moved, taken away, and more of them.
#[test]
fn starting_places() {
    for (screen, look, game) in [(1, "village", Game::S4), (0, "storybook", Game::Widelands), (1, "living", Game::S1), (1, "toybox", Game::S2)] {
        let mut p = at_the_sheet(&format!("starts-{game:?}"), look, screen, game, true);
        let starts = |p: &Person| p.desk.recipe().and_then(|r| r.sketch.as_ref()).map_or(0, |s| s.starts().count());
        assert!(p.reads("Starting places") && p.reads("0 / 2"), "{:?}", p.texts());
        p.click(id("pen-start").at(1));
        assert!(p.has("kind:1") && p.reads("Press where player 1 begins"), "{:?}", p.texts());
        let all = [(0.1, -0.12), (0.4, 0.12), (0.12, 0.2)].map(|(x, y)| p.land(x, y));
        p.press(MouseButton::Left, all[0]);
        assert!(starts(&p) == 1 && p.reads("1 of 2 set") && p.reads("Press where player 2 begins"), "{:?}", p.texts());
        p.press(MouseButton::Left, all[1]);
        assert!(starts(&p) == 2 && p.reads("2 of 2 set"), "{:?}", p.texts());
        // one more, right here
        p.click(id("sketch-more"));
        assert!(p.reads("2 of 3 set") && p.reads("Press where player 3 begins"), "{:?}", p.texts());
        assert_eq!(p.desk.recipe().unwrap().get("players"), Some(&wusel_mapgen::settings::Value::Number(3)));
        p.press(MouseButton::Left, all[2]);
        assert_eq!(starts(&p), 3);
        // moved
        let old = p.desk.recipe().unwrap().sketch.clone().unwrap();
        let to = p.land(0.42, -0.15);
        p.drag(MouseButton::Left, all[1], to);
        let new = p.desk.recipe().unwrap().sketch.clone().unwrap();
        assert!(new.start(0) == old.start(0) && new.start(1) != old.start(1) && new.start(2) == old.start(2), "{game:?}");
        // taken away with Ctrl, and with the sign beside the flags
        p.hold(Key::ControlLeft, true);
        p.press(MouseButton::Left, to);
        p.hold(Key::ControlLeft, false);
        assert!(starts(&p) == 2 && p.reads("Press where player 2 begins"), "{:?}", p.texts());
        p.click(id("kind:0"));
        p.click(id("sketch-take"));
        assert_eq!((starts(&p), p.desk.recipe().unwrap().sketch.as_ref().unwrap().start(0)), (1, None));
        p.ctrl(Key::KeyZ);
        assert_eq!(starts(&p), 2);
        // a flag in the sea is no place, and it is said why
        p.click(id("pen-brush"));
        p.click(id("paint-water"));
        for _ in 0..8 {
            p.key(Key::NumpadAdd);
        }
        p.press(MouseButton::Left, all[0]);
        let word = p.words.fill("gen-sketch-in-water", &[("n", "1")]);
        p.until(|p| p.reads(&word));
    }
}

/// The same with a finger on a small screen.
#[test]
fn starting_places_on_a_phone() {
    let mut p = at_the_sheet("starts-phone", "village", 2, Game::S4, false);
    let starts = |p: &Person| p.desk.recipe().and_then(|r| r.sketch.as_ref()).map_or(0, |s| s.starts().count());
    p.tap_on(id("tools"));
    assert!(p.reads("Starting places"), "{:?}", p.texts());
    p.tap_on(id("pen-start"));
    assert!(p.reads("0 of 2 set") && p.reads("Press where player 1 begins") && p.has("sketch-players"), "{:?}", p.texts());
    p.tap(p.land(-0.1, 0.0));
    p.tap(p.land(0.15, 0.05));
    assert!(starts(&p) == 2 && p.reads("2 of 2 set"), "{:?}", p.texts());
    // the flags, one more player, and a colour again
    p.tap_on(id("tools"));
    assert!(p.has("kind:1") && !p.has("paint-land"), "{:?}", p.texts());
    p.tap_on(id("sketch-more"));
    p.tap_on(id("pen-brush"));
    assert!(p.has("paint-land"), "the colours are for the brush: {:?}", p.texts());
    p.tap_on(id("paint-land"));
    p.tap_on(id("eraser"));
    p.tap(p.land(0.15, 0.05));
    assert_eq!(starts(&p), 1);
}

#[test]
fn what_cannot_work_is_said() {
    let mut p = at_the_sheet("trouble", "living", 1, Game::S4, false);
    p.click(id("paint-water"));
    p.click(id("pen-fill"));
    let at = p.land(0.2, 0.0);
    p.press(MouseButton::Left, at);
    let word = p.words.say("gen-sketch-no-land");
    p.until(|p| p.reads(&word));
    // no four maps of nothing
    p.click(id("sketch-make").at(1));
    p.wait(0.5);
    assert!(!p.has("four:0"), "{:?}", p.texts());
    // a drawing nobody has used is not thrown away without a word
    p.click(id("menu"));
    p.choose(id("leave"), 0);
    let word = p.words.say("map-ask-sketch");
    assert!(p.reads(&word) && !p.out.iter().any(|o| matches!(o, Out::Leave)), "{:?}", p.texts());
}

#[test]
fn fingers() {
    for look in ["living", "storybook", "toybox", "village", "oak", "stone"] {
        let mut p = at_the_sheet(&format!("fingers-{look}"), look, 2, Game::S4, false);
        p.tap_on(id("tools"));
        assert!(p.has("pen-line") && p.has("paint-forest"), "{look}: {:?}", p.texts());
        p.tap_on(id("paint-forest"));
        p.finger(1, TouchPhase::Down, p.land(-0.1, 0.0));
        for n in 1..=10 {
            p.finger(1, TouchPhase::Move, p.land(-0.1 + 0.02 * n as f32, 0.02));
        }
        p.finger(1, TouchPhase::Up, p.land(0.1, 0.02));
        p.wait(0.3);
        let forest = cells(&p, Paint::Forest);
        assert!(forest > 10, "{look}: {forest}");
        // the rubber
        p.tap_on(id("eraser"));
        p.tap(p.land(0.0, 0.01));
        assert!(cells(&p, Paint::Forest) < forest, "{look}");
        // two fingers for a moment undo
        for phase in [TouchPhase::Down, TouchPhase::Up] {
            for n in 1..=2 {
                p.finger(n, phase, p.land(0.1 * n as f32, 0.0));
            }
        }
        p.wait(0.2);
        assert_eq!(cells(&p, Paint::Forest), forest, "{look}");
    }
}

/// Another map in the same window, however slow the pictures come.
#[test]
fn again_with_another_map() {
    for step in [1.0 / 60.0, 0.05] {
        let mut p = Person::new("living", "en", screens()[0].1, island(Game::S4, 64), &folder("again"));
        p.step = step;
        for n in 0..3 {
            p.desk.open(island([Game::S4, Game::S2][n % 2], 64), None);
            p.wait(0.3);
            assert!(!p.has("paint-land") && p.has("tool-ground"), "{step} {n}: {:?}", p.texts());
            p.click(id("menu"));
            p.wait(0.3);
            p.choose(id("sketch"), 0);
            assert!(p.has("paint-land"), "{step} {n}: {:?}", p.texts());
        }
    }
}

#[test]
fn a_controller_alone() {
    let mut p = at_the_sheet("pad", "toybox", 1, Game::S2, false);
    p.plug_pad();
    p.push(PadButton::Right);
    p.wait(0.3);
    assert!(p.reads("Tools") && p.reads("Colours"), "{:?}", p.texts());
    // the wheel of the colours: the first one is at the top, the next to the right
    p.stick(PadAxis::LeftTrigger, 1.0);
    p.stick(PadAxis::RightTrigger, 1.0);
    p.wait(0.2);
    p.stick(PadAxis::LeftX, 0.6);
    p.stick(PadAxis::LeftY, -0.75);
    p.wait(0.3);
    p.stick(PadAxis::RightTrigger, 0.0);
    p.stick(PadAxis::LeftTrigger, 0.0);
    p.stick(PadAxis::LeftX, 0.0);
    p.stick(PadAxis::LeftY, 0.0);
    p.wait(0.3);
    p.pad(PadButton::South, true);
    p.stick(PadAxis::LeftX, 0.7);
    p.wait(0.3);
    p.stick(PadAxis::LeftX, 0.0);
    p.pad(PadButton::South, false);
    p.wait(0.2);
    assert!(cells(&p, Paint::Water) > 5, "{:?}", p.texts());
}
