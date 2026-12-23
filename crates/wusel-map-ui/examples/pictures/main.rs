// SPDX-License-Identifier: GPL-3.0-or-later

//! Pictures of the map editor without a window:
//!
//! `cargo run --release -p wusel-map-ui --example pictures -- <folder> [map=<file>] [game=s2|s3|s4]
//! [language=de] [plain] [filter …]`
//!
//! The land is drawn with the pictures of the game if `WUSEL_DATA_S2` or `WUSEL_DATA_S3` names its
//! folder, unless `plain` is given.
//!
//! Without a file it makes a random map. Names are `<scene>-<look>-<size>`; only pictures whose
//! name contains every filter are drawn. Scenes are listed in `scenes`.

#[allow(dead_code)]
mod person;
mod scenes;

use person::{FORMAT, Person, SKINS, data, screens, skin};
use scenes::{MORE, SCENES, walk};
use std::{error::Error, path::PathBuf};
use wusel_gpu::{gpu::Gpu, shot::render_to_png};
use wusel_map::doc::{Document, Game};
use wusel_map_ui::canvas;
use wusel_mapgen::{Generator, Recipe};

fn made(game: Game) -> Result<Document, Box<dyn Error>> {
    let mut r = Recipe::new(game, "amber falcon");
    r.set("players", wusel_mapgen::settings::Value::Number(4))?;
    let mut g = Generator::new(&r)?;
    while g.step() {}
    Ok(g.finish()?.doc)
}

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args().skip(1);
    let out = PathBuf::from(args.next().ok_or("where to?")?);
    std::fs::create_dir_all(&out)?;
    let (mut map, mut game, mut language, mut filter) = (None, Game::S4, "en".to_string(), Vec::new());
    let mut plain = false;
    for a in args {
        match a.split_once('=') {
            Some(("map", f)) => map = Some(wusel_map::formats::open(f.as_ref())?),
            Some(("game", g)) => game = Game::from_prefix(g).ok_or("which game?")?,
            Some(("language", l)) => language = l.into(),
            _ if a == "plain" => plain = true,
            _ => filter.push(a),
        }
    }
    let doc = match map {
        Some(d) => d,
        None => made(game)?,
    };
    let gpu = Gpu::new(None, Gpu::instance(None))?;
    let folder = out.join("maps");
    for (size, screen) in screens() {
        for look in SKINS {
            for scene in SCENES.into_iter().chain(MORE) {
                let name = format!("{scene}-{look}-{size}");
                if !filter.iter().all(|f| name.contains(f.as_str())) {
                    continue;
                }
                let mut p = Person::over(
                    move |d| canvas::open(FORMAT, d, data(d.ground()).filter(|_| !plain).as_deref()),
                    skin(look, screen),
                    &language,
                    screen,
                    doc.clone(),
                    &folder,
                );
                walk(&mut p, scene);
                if scene == "four" || scene == "drawn" {
                    // not every look says that they are still being made
                    let begun = std::time::Instant::now();
                    p.until(|_| begun.elapsed().as_secs() >= 3);
                }
                let (w, h) = p.size();
                // small pictures are made when a page first wants them
                for _ in 0..2 {
                    render_to_png(&gpu, FORMAT, (w, h), &out.join(format!("{name}.png")), |view, w, h| p.desk.render(&gpu, view, (w, h)))?;
                    p.wait(0.5);
                }
                println!("{name}");
                p.desk.interface().problems().iter().for_each(|x| println!("    {x}"));
            }
        }
    }
    Ok(())
}
