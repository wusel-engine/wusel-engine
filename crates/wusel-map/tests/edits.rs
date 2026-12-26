// SPDX-License-Identifier: GPL-3.0-or-later

//! Thousands of random edits: the map stays valid, undo gives back the very
//! same bytes.

use wusel_map::brush::{Brush, Edge, Random, Shape};
use wusel_map::doc::*;
use wusel_map::edit::Editor;
use wusel_map::grid::Symmetry;
use wusel_map::rings::{Grow, misfits};
use wusel_map::select::{Paste, copy};
use wusel_map::terrain::Table;
use wusel_map::tools::{Amount, Tool};
use wusel_map::{file, heights, whole};

fn random_tool(r: &mut Random, ground: Game) -> Tool {
    let terrain = |r: &mut Random| match Table::of(ground) {
        Some(t) => t.terrains[r.below(t.terrains.len() as u32) as usize].id,
        None => r.below(16) as u16,
    };
    let object = |r: &mut Random| {
        let own: &[&str] = match ground {
            Game::S1 => &["s1:tree_1", "s1:stone_4", "s1:cactus_1", "s1:water_tree_1"],
            Game::Widelands => &["wl:oak_summer_old", "wl:greenland_rocks3", "wl:ashes", "wl:addon_thing"],
            _ => &[],
        };
        if r.below(3) > 0 && !own.is_empty() {
            return (own[r.below(own.len() as u32) as usize].to_owned(), 1 + r.below(3));
        }
        let names = ["s4:tree01a", "s4:stonemine1_12", "s2:tree_2.3", "s3:reed_1", "s4:reeve1", "s2:granite_1.6"];
        (names[r.below(names.len() as u32) as usize].to_owned(), 1 + r.below(3))
    };
    match r.below(16) {
        0..=4 => {
            let mix = (0..1 + r.below(3)).map(|_| (terrain(r), 1 + r.below(5))).collect();
            Tool::Ground { mix, grow: [Grow::Auto, Grow::Inside, Grow::Outside][r.below(3) as usize] }
        }
        5 => Tool::Raise(r.below(60) as i32 - 25),
        6 => Tool::Level(r.below(120) as i32),
        7 => [Tool::Flatten, Tool::Smooth][r.below(2) as usize].clone(),
        8 => Tool::Rough(-(r.below(9) as i32), r.below(9) as i32),
        9 => Tool::Site(r.below(5) as u8),
        10 => Tool::Objects {
            mix: (0..1 + r.below(3)).map(|_| object(r)).collect(),
            spacing: r.below(4) as u8,
            fitting: r.below(2) == 0,
            replace: r.below(2) == 0,
        },
        11 => Tool::EraseObjects,
        12 | 13 => {
            let n = r.below(20) as i32 - 5;
            let amount = if r.below(2) == 0 { Amount::Set(n) } else { Amount::Add(n) };
            let kind = Resource::ALL.get(r.below(9) as usize).copied();
            Tool::Resource(kind, amount)
        }
        14 => Tool::Owner(r.below(3) as u8),
        _ => [Tool::Dark(true), Tool::Harbour(true), Tool::Animal(3)][r.below(3) as usize].clone(),
    }
}

fn random_brush(r: &mut Random) -> Brush {
    Brush {
        shape: [Shape::Circle, Shape::Hexagon, Shape::Square][r.below(3) as usize],
        radius: r.below(7) as u16,
        edge: [Edge::Sharp, Edge::Ragged, Edge::Fuzzy][r.below(3) as usize],
        density: [100, 100, 40][r.below(3) as usize],
    }
}

fn valid(e: &Editor) {
    let doc = e.doc();
    if let Some(table) = Table::of(doc.ground()) {
        assert!(misfits(e.grid(), table, doc.layer(Layer::Ground)).is_empty());
        assert!((0..doc.cells()).all(|i| !e.grid().on_border(i) || doc.get(Layer::Ground, i) == 7));
    }
    assert!(heights::too_steep(doc).is_empty());
}

fn many_edits(ground: Game, symmetry: Symmetry, seed: u64) {
    let mut r = Random::new(seed);
    let start = Document::new(ground, 0, 40, 40).unwrap();
    let mut e = Editor::new(start);
    e.set_symmetry(symmetry).unwrap();
    // what the map looked like before each step, as file
    let mut states: Vec<Vec<u8>> = vec![file::write(e.doc())];
    for n in 0..400 {
        let len = e.grid().len() as u32;
        let steps = e.undo_label().is_some();
        let before = e.state();
        match r.below(20) {
            0 => {
                e.place_start(r.below(4) as usize, r.below(len) as usize).unwrap();
            }
            1 => {
                let thing = Thing {
                    kind: ThingKind::Building, name: 0, x: r.below(40) as u16, y: r.below(40) as u16,
                    owner: r.below(3) as u8, amount: 0, garrison: vec![], marks: 0,
                };
                e.place_thing("s2:bakery", thing).unwrap();
            }
            2 => e.erase_things(None, r.below(len) as usize, 6, ThingKind::Building),
            3 => {
                let from = r.below(len) as usize;
                let clip = copy(e.doc(), &e.grid().around(from, 5), from);
                let how = Paste { turns: r.below(6) as u8, mirrored: r.below(2) == 0, ..Paste::default() };
                e.paste(&clip, r.below(len) as usize, &how).unwrap();
            }
            4 => e.edit_info("title", |i| i.title = format!("Map {n}")),
            5 if n % 5 == 0 => {
                let turned = whole::transform(e.doc(), Symmetry::HalfTurn).unwrap();
                e.replace("turn", turned);
            }
            _ => {
                // a stroke of several dabs is one step
                let (tool, brush) = (random_tool(&mut r, ground), random_brush(&mut r));
                e.begin("stroke");
                let mut at = r.below(len) as usize;
                for _ in 0..1 + r.below(4) {
                    let near = e.grid().around(at, 6);
                    let to = near[r.below(near.len() as u32) as usize];
                    e.stroke(&tool, &brush, at, to, n).unwrap();
                    at = to;
                }
                if r.below(10) == 0 {
                    e.abort();
                } else {
                    e.commit();
                }
            }
        }
        valid(&e);
        assert!(steps || e.undo_label().is_some() || e.state() == before);
        if e.state() != before {
            states.push(file::write(e.doc()));
        } else {
            assert_eq!(file::write(e.doc()), *states.last().unwrap());
        }
        // sometimes a few steps back and forth
        if r.below(12) == 0 {
            let back = r.below(5) as usize;
            let mut done = 0;
            while done < back && e.undo() {
                done += 1;
                assert_eq!(file::write(e.doc()), states[states.len() - 1 - done]);
            }
            if r.below(2) == 0 {
                for k in (0..done).rev() {
                    assert!(e.redo());
                    assert_eq!(file::write(e.doc()), states[states.len() - 1 - k]);
                }
            } else {
                states.truncate(states.len() - done);
            }
        }
    }
    // a new step makes redo forget
    e.edit_info("title", |i| i.title = "The end".into());
    states.push(file::write(e.doc()));
    // all the way back and forth
    for want in states.iter().rev().skip(1) {
        assert!(e.undo());
        assert!(file::write(e.doc()) == *want);
    }
    assert!(!e.undo());
    for want in &states[1..] {
        assert!(e.redo());
        assert!(file::write(e.doc()) == *want);
    }
    assert!(!e.redo());
}

#[test]
fn s4() {
    many_edits(Game::S4, Symmetry::None, 1);
}

#[test]
fn s4_mirrored() {
    many_edits(Game::S4, Symmetry::BothDiagonals, 2);
}

#[test]
fn s3() {
    many_edits(Game::S3, Symmetry::HalfTurn, 3);
}

#[test]
fn s2() {
    many_edits(Game::S2, Symmetry::None, 4);
}

#[test]
fn s2_mirrored() {
    many_edits(Game::S2, Symmetry::Eight, 5);
}

#[test]
fn s1() {
    many_edits(Game::S1, Symmetry::None, 6);
}

#[test]
fn s1_mirrored() {
    many_edits(Game::S1, Symmetry::HalfTurn, 7);
}

#[test]
fn widelands() {
    many_edits(Game::Widelands, Symmetry::None, 8);
}

#[test]
fn widelands_mirrored() {
    many_edits(Game::Widelands, Symmetry::Eight, 9);
}

/// Everything painted with a symmetry is exactly symmetric.
#[test]
fn mirrored_strokes_stay_mirrored() {
    for (ground, symmetry) in [
        (Game::S4, Symmetry::BothDiagonals),
        (Game::S3, Symmetry::HalfTurn),
        (Game::S2, Symmetry::LeftRightUpDown),
        (Game::S2, Symmetry::RepeatBoth),
        (Game::S1, Symmetry::HalfTurn),
        (Game::S1, Symmetry::RepeatBoth),
        (Game::Widelands, Symmetry::LeftRightUpDown),
        (Game::Widelands, Symmetry::RepeatBoth),
    ] {
        let mut r = Random::new(8);
        let mut e = Editor::new(Document::new(ground, 0, 48, 48).unwrap());
        e.set_symmetry(symmetry).unwrap();
        let images = e.images().clone();
        for n in 0..400 {
            let (tool, brush) = (random_tool(&mut r, ground), random_brush(&mut r));
            // sites under a wide brush are levelled one after the other
            if matches!(tool, Tool::Site(_)) {
                continue;
            }
            let at = r.below(e.grid().len() as u32) as usize;
            e.stroke(&tool, &brush, at, at, n).unwrap();
            for l in Layer::ALL {
                // light comes from one side; triangles are looked at below;
                // what can be built depends on the door at the lower right
                let skip = [Layer::Light, Layer::Site, Layer::Area].contains(&l)
                    || (ground.has_triangles() && matches!(l, Layer::Ground | Layer::Ground2));
                // fish of Settlers I need water to the right of and below their point
                let of = |i| match e.doc().get(l, i) {
                    v if ground == Game::S1 && l == Layer::Resource && Resource::read(v).is_some_and(|r| r.0 == Resource::Fish) => 0,
                    v => v,
                };
                for i in (0..e.grid().len()).filter(|_| !skip) {
                    for (j, _) in images.of(e.grid(), i) {
                        assert_eq!(of(i), of(j), "{ground:?} {l:?} {tool:?}");
                    }
                }
            }
            if ground.has_triangles() {
                let at = |(i, second)| e.doc().get(if second { Layer::Ground2 } else { Layer::Ground }, i);
                for i in 0..e.grid().len() {
                    for second in [false, true] {
                        for t in images.of_triangle(e.grid(), i, second) {
                            assert_eq!(at(t), at((i, second)), "{tool:?}");
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn undo_forgets_the_oldest() {
    let mut e = Editor::new(Document::new(Game::S4, 0, 64, 64).unwrap());
    e.set_undo_limit(40_000);
    for n in 0..200usize {
        let tool = Tool::Ground { mix: vec![(if n % 2 == 0 { 16 } else { 3 }, 1)], grow: Grow::Auto };
        e.stroke(&tool, &Brush::round(6), 700 + n * 15, 700 + n * 15, 1).unwrap();
        assert!(e.undo_bytes() <= 40_000);
    }
    let mut n = 0;
    while e.undo() {
        n += 1;
    }
    assert!((2..200).contains(&n), "{n}");
    assert!(!e.is_saved(), "the first state is long gone");
    e.redo();
    e.mark_saved(e.state());
    e.undo();
    assert!(!e.is_saved());
    e.redo();
    assert!(e.is_saved());
    // a single huge step can still be undone
    e.set_undo_limit(10);
    let all: Vec<usize> = (0..e.grid().len()).collect();
    e.fill(&Tool::Ground { mix: vec![(16, 1)], grow: Grow::Auto }, &all, 100, 1).unwrap();
    assert!(e.undo());
}

#[test]
fn tells_what_to_draw() {
    let mut e = Editor::new(Document::new(Game::S4, 0, 64, 64).unwrap());
    assert!(e.take_changes().whole);
    assert!(e.take_changes().is_empty());
    e.stroke(&Tool::Ground { mix: vec![(48, 1)], grow: Grow::Auto }, &Brush::round(2), 2000, 2000, 1).unwrap();
    let c = e.take_changes();
    assert!(c.has(Layer::Ground) && !c.has(Layer::Object) && !c.whole);
    assert!(c.cells.contains(&2000) && c.cells.len() < 600);
    e.undo();
    assert_eq!(e.take_changes().cells, c.cells);
}

/// More points than any map of the games has, again and again: that takes a moment, not hours.
#[test]
fn much_at_once() {
    let mut e = Editor::new(Document::new(Game::S4, 0, 1088, 1088).unwrap());
    let all = e.grid().len();
    for height in 1..=3 {
        e.begin("all");
        (0..all).for_each(|i| e.set(Layer::Height, i, height));
        e.commit();
    }
    let changed = e.take_changes();
    assert!(changed.cells.iter().copied().eq(0..all as u32) && changed.has(Layer::Height));
}

#[test]
fn a_map_that_is_in_no_file_yet() {
    let mut e = Editor::new(Document::new(Game::S2, 0, 32, 32).unwrap());
    assert!(e.is_saved());
    e.set_unsaved();
    assert!(!e.is_saved());
    e.mark_saved(e.state());
    assert!(e.is_saved());
}
