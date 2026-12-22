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

use person::{FORMAT, Person, SKINS, data, screens, skin};
use std::{error::Error, path::PathBuf};
use wusel_gpu::{gpu::Gpu, shot::render_to_png};
use wusel_input::{
    device::{MouseButton, PadAxis, PadButton},
    key::Key,
};
use wusel_map::doc::{Document, Game};
use wusel_map_ui::canvas;
use wusel_mapgen::{Generator, Recipe};
use wusel_ui::node::id;

const SCENES: [&str; 26] = [
    "ground", "height", "nature", "resources", "starts", "things", "areas", "select", "paste", "wheel", "pad", "layer", "more", "layers",
    "symmetry", "leave", "map", "players", "check", "fair", "whole", "file", "random", "tribe", "drawer", "mirrored",
];

fn made(game: Game) -> Result<Document, Box<dyn Error>> {
    let mut r = Recipe::new(game, "amber falcon");
    r.set("players", wusel_mapgen::settings::Value::Number(4))?;
    let mut g = Generator::new(&r)?;
    while g.step() {}
    Ok(g.finish()?.doc)
}

/// Brings the editor to where the picture is taken.
fn walk(p: &mut Person, scene: &str) {
    let small = p.has("tools");
    let kits = ["ground", "height", "nature", "resources", "starts", "things", "areas", "select"];
    p.wait(0.3);
    // closer to the land
    p.point(p.screen.w / 2.0, p.screen.h / 2.0);
    for _ in 0..8 {
        p.wheel(1.0);
    }
    let kit = |p: &mut Person, name: &str| {
        if small {
            p.click(id("tools"));
        }
        // the tool that is in the hand would close its settings
        if p.has(&format!("tool-{name}")) && (small || name != "ground") {
            p.click(id(&format!("tool-{name}")));
        }
    };
    let tab = |p: &mut Person, n: &str| {
        p.click(id("menu"));
        p.click_word(n);
        p.wait(0.3);
        for _ in 0..200 {
            p.frame();
            std::thread::sleep(std::time::Duration::from_millis(3));
        }
    };
    match scene {
        s if kits.contains(&s) && s != "select" => {
            kit(p, s);
            if s == "height" || s == "nature" {
                let (a, b) = (p.land(0.05, 0.0), p.land(0.25, 0.1));
                p.drag(MouseButton::Left, a, b);
            }
            if small {
                p.click(id("settings"));
            }
            let at = p.land(0.1, 0.05);
            p.point(at.0, at.1);
        }
        "select" | "paste" => {
            kit(p, "select");
            let (a, b) = (p.land(-0.05, -0.1), p.land(0.2, 0.1));
            p.drag(MouseButton::Left, a, b);
            if scene == "paste" {
                p.ctrl(Key::KeyC);
                p.ctrl(Key::KeyV);
                let at = p.land(0.35, 0.25);
                p.point(at.0, at.1);
            }
        }
        "wheel" | "pad" => {
            p.plug_pad();
            p.push(PadButton::Right);
            if scene == "wheel" {
                p.stick(PadAxis::RightTrigger, 1.0);
                p.wait(0.3);
                p.stick(PadAxis::LeftX, 0.8);
                p.wait(0.3);
            }
        }
        "layer" => {
            p.key(Key::KeyL);
            p.click(id("show-sites"));
            p.key(Key::Escape);
        }
        "more" => {
            kit(p, "nature");
            p.ctrl(Key::KeyF);
        }
        "layers" => p.key(Key::KeyL),
        "symmetry" => {
            if small {
                p.click(id("tools"));
            }
            p.click(id("symmetry"));
        }
        "mirrored" => {
            if small {
                p.click(id("tools"));
            }
            p.click(id("symmetry"));
            p.click_word("Half turn");
            let at = p.land(0.1, 0.05);
            p.point(at.0, at.1);
        }
        "leave" => {
            let (a, b) = (p.land(0.05, 0.0), p.land(0.25, 0.1));
            p.drag(MouseButton::Left, a, b);
            tab(p, "File");
            p.click_word("Leave the editor");
        }
        "map" => tab(p, "Map"),
        "players" => tab(p, "Players"),
        "check" => tab(p, "Check"),
        "fair" => tab(p, "Fairness"),
        "whole" => tab(p, "Size"),
        "file" => tab(p, "File"),
        "tribe" => {
            tab(p, "Players");
            p.click_word("Free choice");
        }
        "random" => {
            tab(p, "File");
            p.click_word("Random map");
            for _ in 0..400 {
                p.frame();
                std::thread::sleep(std::time::Duration::from_millis(3));
            }
        }
        "drawer" => {
            if small {
                p.click(id("tools"));
            }
        }
        _ => {}
    }
    p.wait(0.5);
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
            for scene in SCENES {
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
