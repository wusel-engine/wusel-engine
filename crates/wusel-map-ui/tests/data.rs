// SPDX-License-Identifier: GPL-3.0-or-later

//! The canvases with the files of the games: `WUSEL_DATA_S1`, `WUSEL_DATA_S2`, `WUSEL_DATA_S3`
//! and `WUSEL_DATA_WL` name their folders; without them there is nothing to test.

#[allow(dead_code)]
#[path = "../examples/pictures/person.rs"]
mod person;

use person::{FORMAT, data, island};
use wusel_gpu::{gpu::Gpu, shot::render_to_png};
use wusel_map::{
    doc::{Game, Layer},
    edit::{Changed, Editor},
};
use wusel_map_ui::{
    canvas::{self, Canvas, Moment},
    eye::Eye,
};

const SIZE: (u32, u32) = (320, 240);

fn picture(gpu: &Gpu, canvas: &mut dyn Canvas, now: &Moment, name: &str) -> Vec<[u8; 3]> {
    let path = std::env::temp_dir().join(format!("wusel-map-ui-{}-{name}.png", std::process::id()));
    // the first time the view gets its pictures ready, some of them beside this
    let begun = std::time::Instant::now();
    let mut drawn = 0;
    while drawn < 2 || canvas.is_waiting() {
        assert!(begun.elapsed().as_secs() < 120, "{name}: the pictures do not come");
        render_to_png(gpu, FORMAT, SIZE, &path, |view, _, _| canvas.draw(gpu, view, now)).unwrap();
        drawn += 1;
    }
    render_to_png(gpu, FORMAT, SIZE, &path, |view, _, _| canvas.draw(gpu, view, now)).unwrap();
    let file = std::io::BufReader::new(std::fs::File::open(&path).unwrap());
    let mut reader = png::Decoder::new(file).read_info().unwrap();
    let mut data = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut data).unwrap();
    std::fs::remove_file(&path).unwrap();
    let step = info.color_type.samples();
    data[..info.buffer_size()].chunks_exact(step).map(|p| [p[0], p[1], p[2]]).collect()
}

/// The land is there, and after a change it looks as if it had always been so.
fn draws(game: Game, landscapes: std::ops::Range<u8>) {
    let Some(root) = data(game) else { return eprintln!("{game:?}: no data, not tested") };
    let gpu = Gpu::new(None, Gpu::instance(None)).unwrap();
    for landscape in landscapes {
        let mut doc = island(game, 64);
        if landscape > 0 {
            doc = wusel_map::doc::Document::new(game, landscape, 64, 64).unwrap();
        }
        let whole = Changed { whole: true, ..Changed::default() };
        let mut canvas = canvas::open(FORMAT, &doc, Some(&root));
        assert!(canvas.picture("no name").is_none());
        canvas.show(&doc, &whole);
        let at = doc.grid().hex(30 + 30 * 64);
        let eye = Eye { middle: canvas.measure().flat(at), zoom: 1.0, size: SIZE };
        let name = format!("{game:?}-{landscape}");
        let before = picture(&gpu, &mut *canvas, &Moment { doc: &doc, eye, time: 1.0 }, &name);
        let dark = before.iter().filter(|p| p.iter().all(|c| *c < 8)).count();
        assert!(dark < before.len() / 20, "{name}: {dark} dark pixels");

        let mut ed = Editor::new(doc);
        ed.take_changes();
        ed.begin("test");
        let tree = match game {
            Game::S1 => "s1:tree_3",
            Game::S2 => "s2:tree_3.2",
            Game::Widelands => "wl:alder_summer_old",
            _ => "s3:tree_5",
        };
        let tree = ed.name(tree).unwrap();
        for y in 26..34 {
            for x in 26..34 {
                let i = ed.grid().index(x, y).unwrap();
                ed.set(Layer::Height, i, 12 + x % 5);
                ed.set(Layer::Object, i, if (x + y) % 5 == 0 { tree } else { 0 });
            }
        }
        ed.commit();
        let changed = ed.take_changes();
        assert!(!changed.whole);
        canvas.show(ed.doc(), &changed);
        let now = Moment { doc: ed.doc(), eye, time: 1.0 };
        let after = picture(&gpu, &mut *canvas, &now, &name);
        assert_ne!(before, after, "{name}");
        let mut other = canvas::open(FORMAT, ed.doc(), Some(&root));
        other.show(ed.doc(), &whole);
        assert!(after == picture(&gpu, &mut *other, &now, &name), "{name}: another picture after opening again");
    }
}

#[test]
fn settlers_1() {
    draws(Game::S1, 0..1);
}

#[test]
fn settlers_2() {
    draws(Game::S2, 0..3);
}

#[test]
fn settlers_3() {
    draws(Game::S3, 0..1);
}

#[test]
fn widelands() {
    draws(Game::Widelands, 0..4);
}

/// Small pictures for all plants of the lists.
#[test]
fn pictures_for_the_lists() {
    for (game, few) in [(Game::S1, 20), (Game::S2, 60), (Game::S3, 30), (Game::Widelands, 60)] {
        let Some(root) = data(game) else { continue };
        let doc = island(game, 64);
        let mut canvas = canvas::open(FORMAT, &doc, Some(&root));
        let mut names: Vec<String> = Vec::new();
        for s in (0..if game == Game::Widelands { 4 } else { 1 }).flat_map(|l| wusel_map_ui::look::stocks(game, l)) {
            names.extend(s.mix.iter().map(|m| m.0.clone()));
        }
        names.sort();
        names.dedup();
        let without: Vec<_> = names.iter().filter(|n| canvas.picture(n).is_none()).collect();
        println!("{game:?}: {} names, without a picture: {without:?}", names.len());
        assert!(names.len() - without.len() >= few && without.len() * 10 < names.len(), "{game:?}: {without:?}");
    }
}
