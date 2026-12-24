// SPDX-License-Identifier: GPL-3.0-or-later

//! Every page of the editor in all looks, languages and sizes: nothing is cut off, covered or
//! too small for a finger, and nobody has forgotten a text.

#[allow(dead_code)]
#[path = "../examples/pictures/person.rs"]
mod person;
#[path = "../examples/pictures/scenes.rs"]
mod scenes;

use person::{LANGUAGES, Person, island, screens, skin};
use scenes::{SCENES, walk};
use std::{cell::RefCell, collections::HashMap, rc::Rc, sync::Mutex};
use wusel_input::key::Key;
use wusel_map::doc::Game;
use wusel_mapgen::Recipe;
use wusel_menu::usual::Usual;
use wusel_ui::{draw::Pic, node::id, packed::Picture, screen::Screen, skin::Skin};

/// A look whose pictures nobody sees: only how large they are counts, and they are painted once.
fn blind(name: &'static str, (size, screen): (&'static str, Screen)) -> Rc<dyn Skin> {
    type Known = HashMap<(&'static str, &'static str), Vec<(Pic, u32, u32)>>;
    static KNOWN: Mutex<Option<Known>> = Mutex::new(None);
    let real = skin(name, screen);
    // (two of them paint for the size of the screen)
    let key = (name, if ["storybook", "toybox"].contains(&name) { size } else { "" });
    let known = KNOWN.lock().unwrap().get_or_insert_default().get(&key).cloned();
    let known = known.unwrap_or_else(|| {
        let made: Vec<_> = real.pictures().into_iter().map(|(name, i)| (id(&name), i.w, i.h)).collect();
        KNOWN.lock().unwrap().get_or_insert_default().insert(key, made.clone());
        made
    });
    let sizes = move || known.iter().map(|(pic, w, h)| (*pic, Picture::kept(*w, *h, Vec::new()).expect("a size"))).collect();
    Rc::new(Usual(real, Some(Box::new(sizes))))
}

fn look(name: &'static str, languages: std::ops::Range<usize>) {
    let folder = std::env::temp_dir().join(format!("wusel-map-ui-{}-pages-{name}-{}", std::process::id(), languages.start));
    let mut bad = Vec::new();
    let drawn: Rc<RefCell<Vec<Recipe>>> = Rc::default();
    let skins: Vec<_> = screens().into_iter().map(|s| blind(name, s)).collect();
    for language in &LANGUAGES[languages] {
        for ((size, screen), skin) in screens().into_iter().zip(&skins) {
            // a window of its own for every page would take most of the time
            let mut p = Person::with(skin.clone(), language, screen, island(Game::S4, 64), &folder);
            p.step = 0.05;
            // (of the random maps only the pages are looked at)
            p.drawn = Some(drawn.clone());
            for scene in SCENES {
                // each game has pages of its own; which one is tried where changes
                let games = [Game::S4, Game::S4, Game::S2, Game::S3];
                let game = games[(scene.len() + language.len() + size.len()) % 4];
                p.desk.open(island(game, 64), None);
                // the tool, the layers, the drawers and the controller of the page before
                p.rest_pad();
                p.point(p.screen.w / 2.0, p.screen.h / 2.0);
                p.key(Key::Digit1);
                walk(&mut p, scene);
                let mut found = p.desk.interface().problems();
                if p.desk.interface().rect(id("all of it")).is_some() {
                    found.push("all of it scrolls".into());
                }
                let key = |t: &String| t.split([' ', '\n', '(']).any(|w| w.starts_with("map-") || w.starts_with("gen-"));
                found.extend(p.texts().into_iter().filter(key).map(|t| format!("a text is missing: {t}")));
                bad.extend(found.into_iter().map(|f| format!("{scene} {size} {language} {game:?}: {f}")));
            }
        }
    }
    _ = std::fs::remove_dir_all(&folder);
    let all = bad.len();
    bad.truncate(400);
    assert!(bad.is_empty(), "{name}: {all} problems\n{}", bad.join("\n"));
}

#[test]
fn living_west() {
    look("living", 0..3);
}

#[test]
fn living_east() {
    look("living", 3..6);
}

#[test]
fn storybook_west() {
    look("storybook", 0..3);
}

#[test]
fn storybook_east() {
    look("storybook", 3..6);
}

#[test]
fn toybox_west() {
    look("toybox", 0..3);
}

#[test]
fn toybox_east() {
    look("toybox", 3..6);
}

#[test]
fn village_west() {
    look("village", 0..3);
}

#[test]
fn village_east() {
    look("village", 3..6);
}

#[test]
fn oak_west() {
    look("oak", 0..3);
}

#[test]
fn oak_east() {
    look("oak", 3..6);
}

#[test]
fn stone_west() {
    look("stone", 0..3);
}

#[test]
fn stone_east() {
    look("stone", 3..6);
}
