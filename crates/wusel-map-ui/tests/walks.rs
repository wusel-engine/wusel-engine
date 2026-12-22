// SPDX-License-Identifier: GPL-3.0-or-later

//! People at work: with a mouse, with fingers and with a controller, on a small island.

#[path = "../examples/pictures/person.rs"]
#[allow(dead_code)]
mod person;

use person::{Person, island, screens, terrain};
use std::path::PathBuf;
use wusel_input::{device::MouseButton, key::Key};
use wusel_map::doc::{Game, Layer};
use wusel_map_ui::Out;
use wusel_ui::node::id;

/// A folder of its own for each test, empty at first.
fn folder(name: &str) -> PathBuf {
    let f = std::env::temp_dir().join(format!("wusel-map-ui-{}-{name}", std::process::id()));
    _ = std::fs::remove_dir_all(&f);
    std::fs::create_dir_all(&f).unwrap();
    f
}

fn mouse(name: &str, game: Game) -> Person {
    Person::new("living", "en", screens()[1].1, island(game, 64), &folder(name))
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
    for game in [Game::S2, Game::S3, Game::S4] {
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
        p.press(MouseButton::Right, at);
        assert!(sum(&p) < high, "{game:?}: the other button lowers");
        p.key(Key::Digit3);
        let at = p.land(0.1, 0.1);
        p.drag(MouseButton::Left, at, (at.0 + 60.0, at.1));
        let trees = count(&p, Layer::Object, |v| v != 0);
        assert!(trees > 3, "{game:?}: {trees} trees");
        p.drag(MouseButton::Right, at, (at.0 + 60.0, at.1));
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
    p.key(Key::F5);
    p.until(|p| p.out.iter().any(|o| matches!(o, Out::Try(_))));
    let Some(Out::Try(t)) = p.out.iter().find(|o| matches!(o, Out::Try(_))) else { unreachable!() };
    assert_eq!((t.game, &*t.title), (Game::S4, "Island"));
    let read = wusel_map::formats::read(t.file.clone()).unwrap();
    assert_eq!(read.size(), (96, 96));
    p.click(id("save"));
    p.until(|p| p.out.iter().filter(|o| matches!(o, Out::Saved(_))).count() == 2);
    assert_eq!(wusel_map::file::load(&path).unwrap().size(), (64, 64));
    assert_eq!(wusel_map::file::load(&folder.join("Island 2.wuselmap")).unwrap().size(), (96, 96));
}
