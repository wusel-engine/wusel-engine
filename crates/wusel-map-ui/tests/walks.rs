// SPDX-License-Identifier: GPL-3.0-or-later

//! People at work: with a mouse, with fingers and with a controller, on a small island.

use crate::person;
use person::{Person, island, screens, terrain};
use std::path::PathBuf;
use wusel_input::{
    device::{MouseButton, PadAxis, PadButton, TouchPhase},
    key::Key,
};
use wusel_map::{
    doc::{Game, Layer},
    edit::Editor,
};
use wusel_map_ui::{Drag, Out};
use wusel_ui::node::id;

/// A folder of its own for each test, empty at first.
/// An empty folder for the maps of a test. It stays until the next time, for whoever wants to look.
fn folder(name: &str) -> PathBuf {
    let f = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("map-editor-{name}"));
    _ = std::fs::remove_dir_all(&f);
    std::fs::create_dir_all(&f).unwrap();
    f
}

fn mouse(name: &str, game: Game) -> Person {
    Person::new("living", "en", screens()[1].1, island(game, 64), &folder(name))
}

/// The opposite of the tool in the hand.
fn against(p: &mut Person, from: (f32, f32), to: (f32, f32)) {
    p.hold(Key::ControlLeft, true);
    p.drag(MouseButton::Left, from, to);
    p.hold(Key::ControlLeft, false);
    p.wait(0.1);
}

fn count(p: &Person, layer: Layer, is: impl Fn(u16) -> bool) -> usize {
    p.desk.doc().layer(layer).iter().filter(|v| is(**v)).count()
}

#[test]
fn paint_and_undo() {
    let mut p = mouse("paint", Game::S4);
    let before = p.desk.doc().clone();
    let snow = terrain(Game::S4, "snow");
    assert_eq!(count(&p, Layer::Ground, |v| v == snow), 0);
    p.key(Key::Digit1);
    p.click(id("kind:7"));
    let (a, b) = (p.land(-0.1, 0.0), p.land(0.1, 0.05));
    p.drag(MouseButton::Left, a, b);
    let painted = count(&p, Layer::Ground, |v| v == snow);
    assert!(painted > 20, "{painted} points of snow, {:?}", p.texts());
    assert!(!p.desk.is_saved());
    let after = p.desk.doc().clone();
    p.ctrl(Key::KeyZ);
    assert_eq!(p.desk.doc().layer(Layer::Ground), before.layer(Layer::Ground));
    p.ctrl(Key::KeyY);
    assert_eq!(p.desk.doc().layer(Layer::Ground), after.layer(Layer::Ground));
    // the buttons do the same
    p.click(id("undo"));
    assert_eq!(count(&p, Layer::Ground, |v| v == snow), 0);
}

#[test]
fn hills_and_trees() {
    for game in Game::ALL {
        let mut p = mouse(&format!("hills-{}", game.prefix()), game);
        p.key(Key::Digit2);
        let at = p.land(0.0, 0.0);
        let sum = |p: &Person| p.desk.doc().layer(Layer::Height).iter().map(|h| u64::from(*h)).sum::<u64>();
        let flat = sum(&p);
        p.point(at.0, at.1);
        p.button(MouseButton::Left, true);
        p.wait(1.0);
        p.button(MouseButton::Left, false);
        let high = sum(&p);
        assert!(high > flat, "{game:?}");
        against(&mut p, at, at);
        assert!(sum(&p) < high, "{game:?}: the opposite lowers");
        p.key(Key::Digit3);
        let at = p.land(0.1, 0.1);
        p.drag(MouseButton::Left, at, (at.0 + 60.0, at.1));
        let trees = count(&p, Layer::Object, |v| v != 0);
        assert!(trees > 3, "{game:?}: {trees} trees");
        against(&mut p, at, (at.0 + 60.0, at.1));
        assert!(count(&p, Layer::Object, |v| v != 0) < trees, "{game:?}");
    }
}

#[test]
fn save_open_and_try() {
    let folder = folder("save");
    let mut p = Person::new("toybox", "en", screens()[1].1, island(Game::S4, 64), &folder);
    p.key(Key::Digit5);
    p.press(MouseButton::Left, p.land(0.0, 0.0));
    assert!(p.desk.doc().info().players[0].start.is_some());
    p.ctrl(Key::KeyS);
    p.until(|p| p.out.iter().any(|o| matches!(o, Out::Saved(_))));
    assert!(p.desk.is_saved());
    let path = folder.join("Island.wuselmap");
    let again = wusel_map::file::load(&path).unwrap();
    assert_eq!(again.layer(Layer::Ground), p.desk.doc().layer(Layer::Ground));
    assert_eq!(again.info(), p.desk.doc().info());
    // another map with the same name does not write over it
    p.desk.open(island(Game::S4, 96), None);
    // not without anybody
    p.key(Key::F5);
    p.wait(0.5);
    assert!(p.reads("nobody begins on this map") && !p.out.iter().any(|o| matches!(o, Out::Try(_))), "{:?}", p.texts());
    // whoever has nothing yet stays out
    p.key(Key::Digit5);
    p.click(id("kind:1"));
    p.press(MouseButton::Left, p.land(0.0, 0.0));
    p.key(Key::F5);
    p.until(|p| p.out.iter().any(|o| matches!(o, Out::Try(_))));
    let Some(Out::Try(t)) = p.out.iter().find(|o| matches!(o, Out::Try(_))) else { unreachable!() };
    assert_eq!((t.game, &*t.title, t.player), (Game::S4, "Island", 1));
    assert!(t.idle.contains(&0) && !t.idle.contains(&1), "{:?}", t.idle);
    let read = wusel_map::formats::read(t.file.clone()).unwrap();
    assert_eq!(read.size(), (96, 96));
    p.click(id("save"));
    p.until(|p| p.out.iter().filter(|o| matches!(o, Out::Saved(_))).count() == 2);
    assert_eq!(wusel_map::file::load(&path).unwrap().size(), (64, 64));
    assert_eq!(wusel_map::file::load(&folder.join("Island 2.wuselmap")).unwrap().size(), (96, 96));
}

fn walk(name: &str, game: Game, side: u16) -> Person {
    Person::new("storybook", "en", screens()[1].1, island(game, side), &folder(name))
}

/// A tool that can change nothing says why.
#[test]
fn refusals() {
    let mut p = walk("refusals", Game::S4, 96);
    let before = p.desk.doc().layer(Layer::Resource).to_vec();
    p.key(Key::Digit4);
    p.press(MouseButton::Left, p.land(0.0, 0.0));
    assert!(p.reads("ore lies in mountains"), "{:?}", p.texts());
    assert_eq!(p.desk.doc().layer(Layer::Resource), &before[..]);
}

/// The editor's menu, one of its tabs. (Escape first puts away what is in the hand.)
fn tab(p: &mut Person, name: &str) {
    for _ in 0..4 {
        if !p.has("tool-ground") {
            break;
        }
        p.key(Key::Escape);
        p.wait(0.3);
    }
    p.click_word(name);
}

fn ground(p: &Person, at: (f32, f32)) -> u16 {
    p.desk.doc().get(Layer::Ground, p.desk.point(at).unwrap())
}

#[test]
fn mixes() {
    let mut p = walk("mixes", Game::S4, 64);
    let grass = terrain(Game::S4, "grass");
    p.key(Key::Digit1);
    p.click(id("mixing"));
    p.click(id("kind:4"));
    let (a, b) = (p.land(-0.15, 0.0), p.land(0.15, 0.0));
    // an edge without holes
    let edge = p.place_of(id("edge")).unwrap();
    p.press(MouseButton::Left, (edge.right() - 20.0, edge.center().1));
    assert!(p.reads("Scattered") || p.reads("Clean"), "{:?}", p.texts());
    for _ in 0..4 {
        p.hold(Key::NumpadAdd, true);
        p.hold(Key::NumpadAdd, false);
    }
    p.drag(MouseButton::Left, a, b);
    let new = count(&p, Layer::Ground, |v| v != grass && v != 0);
    assert!(new > 30, "{new}: {:?}", p.texts());
    // one of the two goes out of the hand again, but never the last one
    p.click(id("kind:4"));
    let before = p.desk.doc().clone();
    p.drag(MouseButton::Left, a, b);
    assert!(count(&p, Layer::Ground, |v| v != grass && v != 0) < new);
    p.key(Key::Digit3);
    assert_ne!(before.layer(Layer::Ground), p.desk.doc().layer(Layer::Ground));
}

#[test]
fn both_sides_at_once() {
    for game in [Game::S1, Game::S2, Game::S4, Game::Widelands] {
        let mut p = walk(&format!("symmetry-{}", game.prefix()), game, 64);
        p.click(id("symmetry"));
        p.pick("symmetries", "Half turn");
        p.key(Key::Digit2);
        let at = p.land(0.2, 0.1);
        p.press(MouseButton::Left, at);
        let doc = p.desk.doc();
        let grid = doc.grid();
        let images = grid.symmetry(wusel_map::grid::Symmetry::HalfTurn).unwrap();
        let raised: Vec<usize> = (0..doc.cells()).filter(|i| doc.get(Layer::Height, *i) != island(game, 64).get(Layer::Height, *i)).collect();
        assert!(raised.len() >= 6, "{game:?}: {raised:?}");
        for i in &raised {
            for (other, _) in images.of(&grid, *i) {
                // the island is not quite in the middle, and the sea stays flat
                if game.has_rings() && doc.is_water(other) {
                    continue;
                }
                assert_eq!(doc.get(Layer::Height, *i), doc.get(Layer::Height, other), "{game:?}: {:?}", grid.xy(*i));
            }
        }
        p.click(id("symmetry"));
        // only what a map of this game can have
        assert_eq!((p.reads("Left and right"), p.reads("One diagonal")), (!game.is_slanted(), game.is_slanted()), "{game:?}");
    }
}

#[test]
fn equal_parts_and_larger_land() {
    for game in Game::ALL {
        let side = 64;
        let mut p = walk(&format!("parts-{}", game.prefix()), game, side);
        let before = p.desk.doc().clone();
        p.click(id("symmetry"));
        // three do not fit into 64: the nearest size that can be divided is offered
        // (it begins with 2 × 2)
        p.choose(id("tiles-across"), 0);
        assert!(p.reads("3 × 2"), "{game:?}: {:?}", p.texts());
        assert!(p.has("tiles-fit") && !p.reads("The same 3 × 2 times"), "{game:?}: {:?}", p.texts());
        p.click(id("tiles-fit"));
        let (w, h) = p.desk.doc().size();
        assert!(w % 3 == 0 && h % 2 == 0 && w.abs_diff(side) < 24, "{game:?}: {w} × {h}");
        // some would need another size
        if game.is_slanted() && w != h {
            p.click(id("symmetry"));
            p.pick("symmetries", "One diagonal");
            assert!(p.has("symmetries") && p.reads("as wide as it is high"), "{game:?}: {:?}", p.texts());
            p.key(Key::Escape);
        }
        // and what is painted now appears in each part
        p.key(Key::Digit2);
        let clean = p.desk.doc().clone();
        let at = p.land(0.02, 0.02);
        p.press(MouseButton::Left, at);
        let doc = p.desk.doc();
        let raised = (0..doc.cells()).filter(|i| doc.get(Layer::Height, *i) != clean.get(Layer::Height, *i)).count();
        assert!(raised > 0, "{game:?}: nothing was painted");
        for _ in 0..8 {
            p.ctrl(Key::KeyZ);
        }
        assert_eq!(p.desk.doc().size(), before.size(), "{game:?}");

        // the whole map again and again, with players of their own; one step back
        p.click(id("symmetry"));
        p.click(id("enlarge"));
        let doc = p.desk.doc();
        let (w, h) = doc.size();
        if !game.has_rings() {
            assert_eq!((w, h), (side * 3, side * 2), "{game:?}");
        } else {
            // (the sea at the edge is narrower between two of them)
            let fits = |n: u16, times: u16| (side * times - side / 2..=side * times).contains(&n);
            assert!(fits(w, 3) && fits(h, 2), "{game:?}: {w} × {h}");
        }
        let (one, all) = (before.info().players.len(), doc.info().players.len());
        assert_eq!(all, one * 6, "{game:?}");
        p.ctrl(Key::KeyZ);
        assert_eq!((p.desk.doc().size(), p.desk.doc().info().players.len()), (before.size(), one), "{game:?}");
    }
}

#[test]
fn pick_copy_turn_and_paste() {
    let mut p = walk("paste", Game::S4, 96);
    let (snow, grass) = (terrain(Game::S4, "snow"), terrain(Game::S4, "grass"));
    p.key(Key::Digit1);
    p.click(id("kind:7"));
    let at = p.land(-0.2, 0.0);
    p.press(MouseButton::Left, at);
    assert_eq!(ground(&p, at), snow);
    let blob = count(&p, Layer::Ground, |v| v == snow);
    // the picker takes grass, and then snow again
    let free = p.land(0.25, 0.1);
    p.point(free.0, free.1);
    p.key(Key::KeyI);
    p.press(MouseButton::Left, at);
    assert_eq!(count(&p, Layer::Ground, |v| v == snow), 0);
    p.ctrl(Key::KeyZ);
    p.point(at.0, at.1);
    p.key(Key::KeyI);
    let there = p.land(0.0, -0.12);
    p.press(MouseButton::Left, there);
    assert_eq!(ground(&p, there), snow);
    p.ctrl(Key::KeyZ);

    p.key(Key::Digit8);
    p.drag(MouseButton::Left, (at.0 - 60.0, at.1 - 60.0), (at.0 + 60.0, at.1 + 60.0));
    p.ctrl(Key::KeyC);
    p.ctrl(Key::KeyV);
    assert_eq!(ground(&p, free), grass);
    // the wheel with Shift turns what is to be put down
    p.hold(Key::ShiftLeft, true);
    p.wheel(1.0);
    p.hold(Key::ShiftLeft, false);
    p.press(MouseButton::Left, free);
    assert_ne!(ground(&p, free), grass);
    let two = count(&p, Layer::Ground, |v| v == snow);
    assert!((blob * 3 / 2..=blob * 5 / 2).contains(&two), "{blob} and {two}");
    // Esc ends the putting down, then forgets the selection
    p.key(Key::Escape);
    p.press(MouseButton::Left, p.land(0.2, -0.2));
    assert_eq!(count(&p, Layer::Ground, |v| v == snow), two);
    p.drag(MouseButton::Left, (at.0 - 60.0, at.1 - 60.0), (at.0 + 60.0, at.1 + 60.0));
    p.ctrl(Key::KeyX);
    assert!(count(&p, Layer::Ground, |v| v == snow) <= two);
    p.key(Key::Delete);
}

#[test]
fn players_with_tribe_and_team() {
    let mut p = walk("players", Game::S4, 96);
    tab(&mut p, "Players");
    let players = p.desk.doc().info().players.len();
    p.click(id("add-player"));
    assert_eq!(p.desk.doc().info().players.len(), players + 1);
    p.click(id("tribe:0"));
    p.click_word("Mayans");
    assert_eq!(p.desk.doc().info().players[0].tribe, "s4:maya");
    p.click(id("team:0"));
    p.click(id("who:1"));
    let places = p.desk.doc().info().setups[0].places.clone();
    assert_eq!((places[0].0, places[1]), (1, (1, 1)), "{places:?}");
    // two in the second team of the file, which is how the game counts them
    assert_eq!(p.texts().iter().filter(|t| t.contains("Team 2")).count(), 2, "{:?}", p.texts());
    p.click(id("start:1"));
    let at = p.land(0.1, 0.1);
    p.press(MouseButton::Left, at);
    let start = p.desk.doc().info().players[1].start.unwrap();
    assert_eq!(p.desk.doc().grid().index(start.0, start.1), p.desk.point(at));
    // the start is taken along
    let to = p.land(-0.1, 0.0);
    p.drag(MouseButton::Left, at, to);
    let start = p.desk.doc().info().players[1].start.unwrap();
    assert_eq!(p.desk.doc().grid().index(start.0, start.1), p.desk.point(to));
    tab(&mut p, "Players");
    p.click(id("remove-player"));
    assert_eq!(p.desk.doc().info().players.len(), players);
}

#[test]
fn layers_and_checks() {
    let mut p = walk("checks", Game::S4, 96);
    p.key(Key::KeyL);
    for key in ["resources", "blocked", "sites", "slopes", "lands", "reach", "owners"] {
        p.click(id(&format!("show-{key}")));
    }
    p.key(Key::Escape);
    p.key(Key::Digit5);
    p.press(MouseButton::Left, p.land(0.0, 0.0));
    // a building on a hill, and one that belongs to nobody who plays
    tab(&mut p, "Check");
    p.until(|p| !p.reads("Looking at the map"));
    p.wait(0.2);
    assert!(!p.reads("Looking at the map"), "{:?}", p.texts());
    assert!(p.reads("No trees") && p.reads("Player 2 has no start"), "{:?}", p.texts());
    p.click_word("No stones");
    assert!(!p.reads("Put it down with the tool"), "{:?}", p.texts());
    p.click_word("Fairness");
    p.until(|p| !p.reads("Looking at the map"));
    p.wait(0.2);
    assert!(!p.reads("Looking at the map"), "{:?}", p.texts());
}

/// What the editor can repair it does, and it shows where the trouble is.
#[test]
fn repairs() {
    let mut doc = Editor::new(island(Game::S4, 96));
    let water = doc.grid().index(1, 1).unwrap();
    let middle = doc.grid().index(48, 48).unwrap();
    doc.begin("test");
    let tree = doc.name("s4:tree01a").unwrap();
    doc.set(Layer::Object, water, tree);
    doc.set(Layer::Height, middle, 200);
    doc.commit();
    let mut p = Person::new("living", "en", screens()[1].1, doc.doc().clone(), &folder("repairs"));
    tab(&mut p, "Check");
    p.until(|p| !p.reads("Looking at the map"));
    p.wait(0.3);
    p.click_word("Too steep");
    assert!(p.has("repair") && p.has("show-place"), "{:?}", p.texts());
    p.click(id("repair"));
    p.until(|p| !p.reads("Too steep"));
    assert!(p.desk.doc().get(Layer::Height, middle) < 200);
    p.click_word("Plants where they cannot stand");
    p.click(id("show-place"));
    assert!(p.has("tool-ground"), "back over the land: {:?}", p.texts());
}

#[test]
fn the_whole_map() {
    for game in [Game::S1, Game::S2, Game::S4, Game::Widelands] {
        let mut p = walk(&format!("whole-{}", game.prefix()), game, 64);
        p.key(Key::Digit2);
        p.press(MouseButton::Left, p.land(0.2, 0.1));
        let hill = p.desk.doc().clone();
        tab(&mut p, "Size");
        p.click_word("By half a turn");
        assert_ne!(hill.layer(Layer::Height), p.desk.doc().layer(Layer::Height), "{game:?}");
        p.ctrl(Key::KeyZ);
        assert_eq!(hill.layer(Layer::Height), p.desk.doc().layer(Layer::Height));
        tab(&mut p, "Size");
        p.desk.interface().focus(0, id("width"), 0);
        (0..4).for_each(|_| p.key(Key::ArrowRight));
        p.click(id("resize"));
        let (w, h) = p.desk.doc().size();
        assert!(w > 64 && h == 64, "{w} × {h}");
        p.ctrl(Key::KeyZ);
        assert_eq!(p.desk.doc().size(), (64, 64));
        assert_eq!(hill.layer(Layer::Height), p.desk.doc().layer(Layer::Height));
    }
}

#[test]
fn a_random_map() {
    let mut p = walk("random", Game::S4, 64);
    tab(&mut p, "File");
    p.click(id("random"));
    p.until(|p| !p.reads("The land is being made"));
    p.click(id("take-map"));
    p.until(|p| p.desk.doc().size().0 > 64);
    p.wait(0.3);
    assert!(p.has("tool-ground"), "back over the land: {:?}", p.texts());
    assert!(p.desk.doc().info().players.iter().all(|p| p.start.is_some()));
    p.ctrl(Key::KeyZ);
    assert_eq!(p.desk.doc().size(), (64, 64));
}

#[test]
fn names_and_texts() {
    let mut p = walk("texts", Game::S4, 64);
    tab(&mut p, "Map");
    p.click(id("title"));
    (0..6).for_each(|_| p.key(Key::Backspace));
    p.write("Two rivers");
    p.key(Key::Enter);
    assert_eq!(p.desk.doc().info().title, "Two rivers");
    // a text of several lines stays one, and can get more of them
    assert!(p.texts().iter().any(|t| t.starts_with("A quiet island") && t.ends_with('…')), "{:?}", p.texts());
    p.click(id("description"));
    p.key(Key::End);
    p.write("¶Cross the ford.");
    p.click(id("author"));
    let info = p.desk.doc().info().clone();
    let [text] = &info.texts[..] else { panic!("{:?}", info.texts) };
    assert_eq!((&*text.language, text.text.lines().count()), ("*", 4), "{text:?}");
    assert!(text.text.ends_with("first?\nCross the ford."), "{text:?}");
    p.key(Key::Escape);
    p.key(Key::Escape);
    assert!(p.has("tool-ground"), "{:?}", p.texts());
}

#[test]
fn a_crash_loses_a_minute_at_most() {
    let folder = folder("crash");
    let mut p = Person::new("living", "en", screens()[1].1, island(Game::S4, 64), &folder);
    p.key(Key::Digit2);
    p.press(MouseButton::Left, p.land(0.0, 0.0));
    let doc = p.desk.doc().clone();
    let kept = || std::fs::read_dir(folder.join("autosave")).map(|d| d.flatten().map(|e| e.path()).collect::<Vec<_>>()).unwrap_or_default();
    for _ in 0..60 {
        assert!(p.now < 62.0, "no copy after a minute");
        p.wait(1.0);
        std::thread::sleep(std::time::Duration::from_millis(5));
        if !kept().is_empty() {
            break;
        }
    }
    let all = kept();
    assert_eq!(all.len(), 1, "{all:?}");
    p.until(|_| wusel_map::file::load(&all[0]).is_ok_and(|d| d.layer(Layer::Height) == doc.layer(Layer::Height)));
    assert!(!p.desk.is_saved(), "that is not the player's file");
}

// ---- fingers ----

fn heights(p: &Person) -> u64 {
    p.desk.doc().layer(Layer::Height).iter().map(|h| u64::from(*h)).sum()
}

#[test]
fn fingers_on_a_phone() {
    for look in ["living", "storybook", "toybox", "village", "oak", "stone"] {
        let mut p = Person::new(look, "en", screens()[2].1, island(Game::S4, 96), &folder(&format!("fingers-{look}")));
        let grass = terrain(Game::S4, "grass");
        let of_grass = |p: &Person| count(p, Layer::Ground, |v| v == grass);
        // the tools are in a drawer, the settings of the chosen one follow
        p.tap_on(id("tools"));
        p.tap_on(id("tool-ground"));
        assert!(p.has("kind:4"), "{look}: {:?}", p.texts());
        p.tap_on(id("kind:4"));
        let before = of_grass(&p);
        // the first touch beside the drawer paints at once, and the drawer goes away
        p.finger(1, TouchPhase::Down, p.land(0.2, -0.1));
        for n in 1..=10 {
            p.finger(1, TouchPhase::Move, p.land(0.2 + 0.02 * n as f32, -0.1));
        }
        p.finger(1, TouchPhase::Up, p.land(0.4, -0.1));
        p.wait(0.3);
        let painted = of_grass(&p);
        assert!(painted < before, "{look}: {before} {painted}");
        assert!(!p.has("kind:4"), "{look}: the drawer is still open");

        // two fingers move and zoom, and paint nothing
        let (a, b) = (p.land(0.1, 0.0), p.land(0.3, 0.0));
        let middle = p.desk.point(p.land(0.0, 0.0));
        p.finger(1, TouchPhase::Down, a);
        p.finger(2, TouchPhase::Down, b);
        for n in 1..=10 {
            p.finger(1, TouchPhase::Move, (a.0 - 20.0 * n as f32, a.1 + 6.0 * n as f32));
            p.finger(2, TouchPhase::Move, (b.0 + 20.0 * n as f32, b.1 + 6.0 * n as f32));
        }
        p.finger(1, TouchPhase::Up, a);
        p.finger(2, TouchPhase::Up, b);
        p.wait(0.3);
        assert_eq!(of_grass(&p), painted, "{look}");
        assert_ne!(p.desk.point(p.land(0.0, 0.0)), middle, "{look}");

        // two fingers for a moment undo, three do it again
        for n in 1..=2 {
            p.finger(n, TouchPhase::Down, p.land(0.1 * n as f32, 0.0));
        }
        for n in 1..=2 {
            p.finger(n, TouchPhase::Up, p.land(0.1 * n as f32, 0.0));
        }
        p.wait(0.2);
        assert_eq!(of_grass(&p), before, "{look}");

        // the rubber: hills go down
        p.tap_on(id("tools"));
        p.tap_on(id("tool-height"));
        p.tap(p.land(0.2, 0.1));
        let high = heights(&p);
        p.tap(p.land(0.2, 0.1));
        assert!(heights(&p) > high, "{look}");
        let high = heights(&p);
        p.tap_on(id("eraser"));
        p.tap(p.land(0.2, 0.1));
        assert!(heights(&p) < high, "{look}");
        // everything else is behind one button
        p.tap_on(id("menu"));
        p.wait(0.5);
        assert!(p.reads("Fairness") || p.reads("File"), "{look}: {:?}", p.texts());
    }
}

#[test]
fn a_long_press_takes_from_the_map() {
    let mut p = Person::new("toybox", "en", screens()[2].1, island(Game::S4, 96), &folder("long"));
    let rock = terrain(Game::S4, "mountain");
    p.tap_on(id("tools"));
    p.tap_on(id("tool-ground"));
    p.tap_on(id("more"));
    p.wait(0.5);
    let at = p.desk.interface().texts().iter().find(|t| &*t.text == "Mountain").map(|t| t.at.center());
    let texts = p.texts();
    p.tap(at.unwrap_or_else(|| panic!("{texts:?}")));
    let (here, there) = (p.land(0.0, 0.0), p.land(0.25, 0.0));
    p.tap(here);
    assert!(count(&p, Layer::Ground, |v| v == rock) > 0, "{:?}", p.texts());
    // away from the rock the grass
    p.finger(1, TouchPhase::Down, there);
    p.wait(0.8);
    p.finger(1, TouchPhase::Up, there);
    p.wait(0.2);
    p.tap(here);
    assert_eq!(count(&p, Layer::Ground, |v| v == rock), 0);
}

// ---- a controller ----

#[test]
fn a_controller_alone() {
    for look in ["living", "toybox", "stone"] {
        let mut p = Person::new(look, "en", screens()[1].1, island(Game::S4, 96), &folder(&format!("pad-{look}")));
        assert!(!p.reads("Tools"), "{look}: hints without a controller");
        p.plug_pad();
        p.push(PadButton::Right);
        p.wait(0.3);
        assert!(p.reads("Tools"), "{look}: {:?}", p.texts());
        // the wheel of the tools: up is choosing what is there, then to the right the ground
        let tool = |p: &mut Person, x: f32, y: f32| {
            p.stick(PadAxis::RightTrigger, 1.0);
            p.wait(0.2);
            p.stick(PadAxis::LeftX, x);
            p.stick(PadAxis::LeftY, y);
            p.wait(0.3);
            p.stick(PadAxis::RightTrigger, 0.0);
            p.stick(PadAxis::LeftX, 0.0);
            p.stick(PadAxis::LeftY, 0.0);
            p.wait(0.3);
        };
        tool(&mut p, 0.7, -0.7);
        // the ground from its wheel
        p.stick(PadAxis::LeftTrigger, 1.0);
        p.stick(PadAxis::RightTrigger, 1.0);
        p.wait(0.2);
        p.stick(PadAxis::LeftX, -0.9);
        p.wait(0.3);
        p.stick(PadAxis::LeftX, 0.0);
        p.stick(PadAxis::RightTrigger, 0.0);
        p.stick(PadAxis::LeftTrigger, 0.0);
        p.wait(0.3);
        // paint while the cursor moves
        let before = p.desk.doc().clone();
        p.pad(PadButton::South, true);
        p.stick(PadAxis::LeftX, 0.7);
        p.wait(0.2);
        p.stick(PadAxis::LeftX, 0.0);
        p.pad(PadButton::South, false);
        p.wait(0.2);
        assert_ne!(before.layer(Layer::Ground), p.desk.doc().layer(Layer::Ground), "{look}");
        tool(&mut p, 0.9, 0.0);
        assert!(p.reads("Hills"), "{look}: {:?}", p.texts());
        // away from what was painted, that may be water
        p.stick(PadAxis::LeftY, 0.8);
        p.wait(0.3);
        p.stick(PadAxis::LeftY, 0.0);
        let flat = heights(&p);
        p.push(PadButton::South);
        assert!(heights(&p) > flat, "{look}: {flat}");
        // the menu and back
        p.push(PadButton::Menu);
        p.wait(0.5);
        assert!(p.reads("Fairness"), "{look}: {:?}", p.texts());
        p.push(PadButton::East);
        p.wait(0.5);
        assert!(!p.reads("Fairness"), "{look}: {:?}", p.texts());
        // whoever takes the mouse again sees no buttons of a controller
        p.point(900.0, 500.0);
        p.point(910.0, 510.0);
        p.wait(0.3);
        assert!(!p.reads("Tools"), "{look}: {:?}", p.texts());
    }
}

/// Without a tool nobody changes anything by pressing somewhere.
#[test]
fn looking_changes_nothing() {
    for game in Game::ALL {
        let mut p = walk(&format!("looking-{}", game.prefix()), game, 96);
        let (a, b) = (p.land(-0.1, 0.0), p.land(0.1, 0.1));
        p.press(MouseButton::Left, a);
        assert!(p.has("its-ground") && p.has("its-height"), "{game:?}: {:?}", p.texts());
        p.drag(MouseButton::Left, a, b);
        assert!(p.has("copy") && !p.has("its-ground"), "{game:?}: a box: {:?}", p.texts());
        // the right button moves the view, or takes the land along for whoever likes that
        let there = p.desk.point(b);
        p.drag(MouseButton::Right, a, b);
        assert_eq!(p.desk.point(a), there, "{game:?}");
        p.desk.set_drag(Drag { pulls: true, hides_pointer: false });
        p.drag(MouseButton::Right, a, b);
        assert_eq!(p.desk.point(b), there, "{game:?}");
        assert!(p.desk.is_saved(), "{game:?}");
        // and ends whatever is in the hand
        for key in [Key::Digit1, Key::Digit2, Key::Digit3, Key::Digit4, Key::Digit5] {
            p.key(key);
            p.wait(0.3);
            assert!(!p.has("copy"), "{game:?} {key:?}: {:?}", p.texts());
            let away = p.land(0.2, -0.1);
            if key == Key::Digit3 { p.key(Key::Escape) } else { p.press(MouseButton::Right, away) }
            p.press(MouseButton::Left, away);
            assert!(p.has("its-ground"), "{game:?} {key:?}: {:?}", p.texts());
        }
        assert!(p.desk.is_saved(), "{game:?}");
        // the keys of a tool are said, too
        assert!(p.reads("Move the map") || p.reads("Move map"), "{game:?}: {:?}", p.texts());
    }
}

/// The small things that end something.
#[test]
fn ways_out() {
    let mut p = walk("out", Game::S4, 96);
    p.click(id("layers"));
    assert!(p.has("show-sites"), "{:?}", p.texts());
    // beside a sheet
    p.press(MouseButton::Left, p.land(0.8, 0.4));
    p.wait(0.4);
    assert!(!p.has("show-sites"), "{:?}", p.texts());
    assert!(p.desk.is_saved(), "that click painted something");
    p.click(id("layers"));
    p.key(Key::Escape);
    p.wait(0.4);
    // Esc in the middle of a stroke takes it back
    let before = p.desk.doc().clone();
    p.key(Key::Digit2);
    p.point(960.0, 540.0);
    p.button(MouseButton::Left, true);
    p.wait(0.5);
    p.key(Key::Escape);
    p.button(MouseButton::Left, false);
    assert_eq!(before.full_layer(Layer::Height), p.desk.doc().full_layer(Layer::Height));
    // leaving asks when there is something to lose
    p.press(MouseButton::Left, p.land(0.0, 0.0));
    assert!(!p.desk.is_saved(), "{:?}", p.texts());
    tab(&mut p, "File");
    p.click(id("leave"));
    assert!(!p.out.iter().any(|o| matches!(o, Out::Leave)));
    p.click(id("save-and-leave"));
    p.until(|p| p.out.iter().any(|o| matches!(o, Out::Leave)));
    assert!(p.out.iter().any(|o| matches!(o, Out::Saved(_))) && p.desk.is_saved());
}

fn source(p: &Person) -> String {
    p.desk.doc().info().script.as_ref().map(|s| s.source.clone()).unwrap_or_default()
}

/// A rule without a word of code, and what becomes of it in the text.
#[test]
fn a_rule_for_the_map() {
    let mut p = walk("rules", Game::S4, 64);
    tab(&mut p, "Script");
    p.choose(id("script-rules"), 0);
    p.click(id("script-new-rule"));
    assert!(p.has("sentence:0:0") && p.has("sentence:1:0"), "{:?}", p.texts());
    // another sentence
    p.choose(id("script-more-does"), 0);
    p.click(id("script-take"));
    assert!(p.has("sentence:1:1"), "{:?}", p.texts());
    p.key(Key::Escape);
    p.wait(0.3);
    assert!(p.has("rule:0"), "{:?}", p.texts());
    p.key(Key::Escape);
    p.wait(0.3);
    let text = source(&p);
    assert!(text.starts_with("rule{") && text.matches("\"say\", players, \"Hello!\"").count() == 2, "{text}");
    assert!(wusel_match::script::check::check(&text, &[]).is_empty(), "{text}");
    // one step takes all of it away, and nothing is left in the map
    p.key(Key::Escape);
    p.wait(0.3);
    p.ctrl(Key::KeyZ);
    assert_eq!(source(&p), "");
}

/// Writing with the keyboard: letters, words from the list, a mistake, steps back, and another map.
#[test]
fn a_script_is_written() {
    let mut p = walk("script", Game::S4, 64);
    tab(&mut p, "Script");
    p.choose(id("script-text"), 0);
    p.write("-- one");
    p.key(Key::Enter);
    // the keys of the tools are letters here
    p.key(Key::Digit2);
    p.write("play");
    p.wait(0.2);
    p.key(Key::Enter);
    p.write(":say(\"hi\"");
    p.wait(1.0);
    assert!(p.reads("Line 2"), "no mistake is told: {:?}", p.texts());
    p.write(")");
    p.wait(1.0);
    assert!(!p.reads("Line 2"), "{:?}", p.texts());
    assert!(!p.desk.is_saved());
    // what is written is there before the page is closed
    p.ctrl(Key::KeyS);
    p.until(|p| p.out.iter().any(|o| matches!(o, Out::Saved(_))));
    let text = source(&p);
    assert!(text.starts_with("-- one\nplay") && text.ends_with(":say(\"hi\")"), "{text}");
    assert!(p.desk.is_saved());
    p.ctrl(Key::KeyA);
    p.ctrl(Key::KeyC);
    assert!(p.out.iter().any(|o| matches!(o, Out::Copy(t) if *t == text)));
    p.key(Key::Delete);
    p.ctrl(Key::KeyZ);
    // another map does not get the script of this one
    p.write("x");
    p.desk.open(island(Game::S3, 64), None);
    p.wait(0.5);
    assert!(p.desk.doc().info().script.is_none());
}

/// What the script says gets another language, and nothing else in it changes.
#[test]
fn a_script_is_translated() {
    let mut p = walk("translated", Game::S4, 64);
    p.desk.set_script("-- mine\nplayers:say(text{ en = \"Hello\" })\nplayers:say(\"Go\")\n");
    tab(&mut p, "Script");
    p.choose(id("script-texts"), 0);
    assert!(p.has("text:0") && p.has("text:1") && !p.has("text:2"), "{:?}", p.texts());
    // every language, English, German
    p.choose(id("text-language"), 0);
    p.choose(id("text-language"), 0);
    for (line, text) in [("text:0", "Hallo"), ("text:1", "Los")] {
        p.click(id(line));
        p.write(text);
        p.key(Key::Enter);
    }
    (0..3).for_each(|_| p.key(Key::Escape));
    p.wait(0.3);
    let own = "-- mine\nplayers:say(text{ en = \"Hello\", de = \"Hallo\" })\nplayers:say(text{ en = \"Go\", de = \"Los\" })\n";
    assert_eq!(source(&p), own);
}

/// Areas for the script: put down, pulled, called something, made larger and taken away again.
#[test]
fn areas_with_a_name() {
    for game in Game::ALL {
        let mut p = walk(&format!("named-{}", game.prefix()), game, 64);
        p.click(id("tool-areas"));
        // (where there is nothing else the tool does only this)
        if p.has("areas-named") {
            p.click(id("areas-named"));
        }
        let all = |p: &Person| p.desk.doc().info().places.clone();
        let (a, b) = (p.land(-0.1, 0.0), p.land(0.2, 0.1));
        p.press(MouseButton::Left, a);
        let first = all(&p);
        assert_eq!((first.len(), &*first[0].name, first[0].radius), (1, "area 1", 8), "{game:?}");
        // pulled at a point beside its middle, it does not jump
        p.drag(MouseButton::Left, (a.0 + 20.0, a.1), (b.0 + 20.0, b.1));
        let moved = all(&p);
        let there = p.desk.point(b).unwrap();
        let grid = p.desk.doc().grid();
        let far = grid.distance(there, grid.index(moved[0].x, moved[0].y).unwrap());
        assert!(moved.len() == 1 && far <= 1, "{game:?}: {far} from there, {moved:?}");
        p.ctrl(Key::KeyZ);
        assert_eq!(all(&p), first, "{game:?}");
        // a second one inside the first
        p.click(id("kind:1"));
        p.press(MouseButton::Left, a);
        assert_eq!(all(&p).iter().map(|x| &*x.name).collect::<Vec<_>>(), ["area 1", "area 2"], "{game:?}");
        p.click(id("area-name"));
        (0..8).for_each(|_| p.key(Key::Backspace));
        p.write("the mill");
        p.key(Key::Enter);
        assert_eq!(all(&p)[1].name, "the mill", "{game:?}");
        // the opposite of the tool takes the chosen one away
        against(&mut p, a, a);
        assert_eq!(all(&p), first, "{game:?}: {:?}", p.texts());
        // whatever becomes of the map, the file has them
        let file = wusel_map::file::write(p.desk.doc());
        assert_eq!(wusel_map::file::read(&file).unwrap().info().places, first);
    }
}
