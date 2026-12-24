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
use wusel_input::key::Key;
use wusel_map::doc::Game;
use wusel_ui::node::id;

fn look(name: &str, languages: std::ops::Range<usize>) {
    let folder = std::env::temp_dir().join(format!("wusel-map-ui-{}-pages-{name}-{}", std::process::id(), languages.start));
    let mut bad = Vec::new();
    // making one takes longer than looking at ten pages
    let skins: Vec<_> = screens().iter().map(|s| skin(name, s.1)).collect();
    for language in &LANGUAGES[languages] {
        for ((size, screen), skin) in screens().into_iter().zip(&skins) {
            // a window of its own for every page would take most of the time
            let mut p = Person::with(skin.clone(), language, screen, island(Game::S4, 64), &folder);
            p.step = 0.05;
            for scene in SCENES {
                // each game has pages of its own; which one is tried where changes
                let games = [Game::S4, Game::Widelands, Game::S2, Game::S3, Game::S1];
                let game = games[(scene.len() + language.len() + size.len()) % 5];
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
