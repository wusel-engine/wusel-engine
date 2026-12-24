// SPDX-License-Identifier: GPL-3.0-or-later

//! Pictures of every page of the editor:
//!
//!     cargo run --release -p wusel-mind-ui --example pictures -- <folder> [language] [screen] [skin]
//!
//! Painted with the processor. With the files of Settlers IV (`WUSEL_DATA`) also one of a try.

#[allow(dead_code)]
mod desk;
mod painter;

use desk::{Desk, sample, screens};
use std::collections::HashMap;
use wusel_ui::{draw::Pic, files::Change};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let arg = |i: usize, usual: &str| args.get(i).cloned().unwrap_or(usual.into());
    let folder = std::path::PathBuf::from(arg(0, "pictures"));
    std::fs::create_dir_all(&folder).unwrap();
    let (language, name, skin) = (arg(1, "en"), arg(2, "handheld"), arg(3, "night"));
    let screen = screens().into_iter().find(|s| s.0 == name).expect("no such screen").1;
    for (page, tab, path) in desk_pages() {
        let mut d = Desk::new(&skin, &language, screen, sample());
        d.plug_pad();
        let mut pictures: HashMap<Pic, wusel_input::draw::Image> = HashMap::new();
        d.show(tab, path);
        d.push(wusel_input::device::PadButton::Down);
        d.wait(0.8);
        if page == "result" {
            let folder = wusel_match::files::folder(wusel_match::GameId::S4);
            let rules = folder.and_then(|f| wusel_game::rules::Rules::load(&f, false).ok());
            let Some(rules) = rules else { continue };
            d.editor.set_book(std::sync::Arc::new(rules).into());
            d.show(tab, &[]);
            d.click("against");
            d.click("begin");
            while !d.pictures.is_empty() || d.now < 20.0 {
                pictures.extend(std::mem::take(&mut d.pictures));
                std::thread::sleep(std::time::Duration::from_millis(16));
                d.frame();
            }
        }
        pictures.extend(d.ui.take_pictures());
        let mut canvas = painter::Canvas::new(screen.w as usize, screen.h as usize, if skin == "paper" { [214, 200, 170] } else { [24, 28, 34] });
        let fonts = d.ui.fonts().clone();
        d.now += 1.0;
        let now = d.now;
        let list = d.ui.paint(now).list.clone();
        for c in d.ui.take_large() {
            if let Change::Set(pic, mut l) = c {
                pictures.insert(pic, wusel_input::draw::Image { w: l.w, h: l.h, rgba: l.levels.swap_remove(0) });
            }
        }
        canvas.paint(&list, &fonts, &pictures);
        canvas.save(&folder.join(format!("{page}-{name}-{language}.png")));
        for p in d.ui.problems() {
            println!("{page}: {p}");
        }
    }
}

fn desk_pages() -> Vec<(&'static str, usize, &'static [(&'static str, usize)])> {
    wusel_mind_ui::PAGES.to_vec()
}
