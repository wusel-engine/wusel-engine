// SPDX-License-Identifier: GPL-3.0-or-later

//! Single steps on a map that is there, as the editor runs them.

use wusel_map::check::{Fault, Severity, check};
use wusel_map::doc::{Document, Game, Layer};
use wusel_map::edit::Editor;
use wusel_map::grid::Symmetry;
use wusel_map::whole;
use wusel_mapgen::settings::GAMES;
use wusel_mapgen::{Error, Recipe, apply, generate, steps};

fn map(game: Game) -> (Document, Recipe) {
    let mut r = Recipe::new(game, "for the editor");
    r.set("size", if game.has_triangles() { 64 } else { 192 }).unwrap();
    r.set("players", 2).unwrap();
    (generate(&r).unwrap().doc, r)
}

fn fresh(doc: &Document) -> bool {
    let mut again = doc.clone();
    whole::refresh(&mut again);
    [Layer::Light, Layer::Blocked, Layer::Site, Layer::Object, Layer::Resource]
        .iter()
        .all(|&l| (0..doc.cells()).all(|i| doc.get(l, i) == again.get(l, i)))
}

#[test]
fn one_step_is_one_undo_step() {
    for game in GAMES {
        let (doc, mut r) = map(game);
        r.seed = "another".into();
        for step in steps::STEPS.iter().filter(|s| s.alone) {
            let mut e = Editor::new(doc.clone());
            apply(&mut e, &r, &[step.id], None).unwrap();
            let after = e.doc().clone();
            let bad: Vec<_> = check(&after).into_iter().filter(|p| p.severity == Severity::Error).collect();
            // a start can end up on another ground than before
            assert!(bad.iter().all(|p| matches!(p.fault, Fault::StartGround(_))), "{game:?} {}: {bad:?}", step.id);
            assert!(fresh(&after), "{game:?} {}", step.id);
            // these have nothing to do in this map
            let idle = matches!(
                (step.id, game),
                ("animals", Game::S1 | Game::S3 | Game::S4) | ("dark" | "treasures" | "beaches" | "harbours", _)
            );
            assert!(idle || after != doc, "{game:?} {} does nothing", step.id);
            if after != doc {
                assert!(e.undo());
                assert!(*e.doc() == doc, "{game:?} {}: undo leaves something behind", step.id);
                assert!(!e.undo());
            }
        }
    }
}

#[test]
fn only_a_part_of_the_map() {
    for game in GAMES {
        let (doc, mut r) = map(game);
        r.seed = "another".into();
        let grid = doc.grid();
        let area: Vec<usize> = (0..grid.len()).filter(|i| i % (grid.w as usize) < grid.w as usize / 2).collect();
        let mut e = Editor::new(doc.clone());
        apply(&mut e, &r, &["forest", "ores", "stones"], Some(&area)).unwrap();
        let after = e.doc();
        for i in 0..grid.len() {
            let inside = i % (grid.w as usize) < grid.w as usize / 2;
            for l in [Layer::Object, Layer::Resource] {
                let name = |d: &Document| if l == Layer::Object { d.object(i).to_owned() } else { d.get(l, i).to_string() };
                assert!(inside || name(&doc) == name(after), "{game:?} {l:?} changed outside");
            }
        }
        assert!(*after != doc);
    }
}

#[test]
fn an_empty_map_gets_a_forest() {
    let mut e = Editor::new(Document::new(Game::S2, 0, 64, 64).unwrap());
    e.set_symmetry(Symmetry::LeftRight).unwrap();
    let r = Recipe::new(Game::S4, "woods");
    apply(&mut e, &r, &["mountains", "forest"], None).unwrap();
    let doc = e.doc();
    let trees = (0..doc.cells()).filter(|&i| doc.object(i).starts_with("s2:tree")).count();
    assert!(trees > 100, "{trees}");
    let grid = doc.grid();
    for i in 0..grid.len() {
        for (j, _) in e.images().of(&grid, i) {
            assert_eq!((doc.object(i), doc.get(Layer::Height, i)), (doc.object(j), doc.get(Layer::Height, j)));
        }
    }
}

#[test]
fn what_cannot_be_done() {
    let (doc, r) = map(Game::S2);
    let mut e = Editor::new(doc);
    assert!(matches!(apply(&mut e, &r, &["land"], None), Err(Error::Step(_))));
    assert!(matches!(apply(&mut e, &r, &["moon"], None), Err(Error::Step(_))));
    let mut world = Recipe::new(Game::S1, "a");
    world.set("style", "world").unwrap();
    assert!(world.is_world() && matches!(generate(&world), Err(Error::World)));
}
