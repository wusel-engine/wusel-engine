// SPDX-License-Identifier: GPL-3.0-or-later

//! The ways to every page of the editor, for the pictures and for the tests that look at each.

use crate::person::Person;
use wusel_input::{
    device::{MouseButton, PadAxis, PadButton, TouchPhase},
    key::Key,
};
use wusel_mapgen::Recipe;
use wusel_ui::node::id;

pub const SCENES: [&str; 44] = [
    "ground", "height", "nature", "resources", "starts", "things", "areas", "select", "paste", "wheel", "pad", "layer", "more", "layers",
    "symmetry", "leave", "map", "players", "check", "fair", "whole", "file", "random", "tribe", "drawer", "mirrored",
    "sheet", "sketch", "sketch-starts", "sketch-tools", "sketch-wheel", "sketch-mirror", "four",
    "script", "rules-none", "rules", "rule", "sentence", "script-words", "script-events", "script-text", "script-line", "named",
    "script-texts",
];

/// Only for pictures: somebody is just drawing, and what comes of it.
#[allow(dead_code)]
pub const MORE: [&str; 2] = ["drawing", "drawn"];

/// Where these tabs are on the page of the map.
const SCRIPT: usize = 5;
const FILE: usize = 6;

/// A script with rules, some lines by hand and a mistake.
pub const TEXT: &str = r#"-- The mill gives wood to whoever holds it.
local paid = 0

rule{
  name = "Hold the mill",
  when = {
    { "soldiers", player(1), ">=", 5 },
    { "time", ">", 10 },
  },
  does = {
    { "give", player(1), "board", 20 },
    { "say", players, text{ en = "The mill is ours!", de = "Die Mühle ist unser!" } },
  },
  times = 3,
}

rule{
  on = "building_lost",
  does = { { "give", "player", "stone", 5 } },
}

every(60, function()
  if paid < 5 then
    paid = payd + 1
    players:say("Minute " .. paid)
  end
end)
"#;

/// Brings the editor to where the picture is taken.
pub fn walk(p: &mut Person, scene: &str) {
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
    // what a thread finds out takes some time
    let ready = |p: &mut Person| {
        let waits = ["map-check-waits", "map-random-waits"].map(|k| p.words.say(k));
        p.until(|p| !waits.iter().any(|w| p.reads(w)));
    };
    let tab = |p: &mut Person, n: usize| {
        p.click(id("menu"));
        // the last one comes first; a row of tabs may be longer than the screen
        for _ in 0..(n + 1) % 7 {
            p.key(Key::Tab);
            p.wait(0.3);
        }
        ready(p);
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
            let word = p.words.say("map-symmetry-half-turn");
            p.pick("symmetries", &word);
            let at = p.land(0.1, 0.05);
            p.point(at.0, at.1);
        }
        "leave" => {
            let (a, b) = (p.land(0.05, 0.0), p.land(0.25, 0.1));
            p.drag(MouseButton::Left, a, b);
            tab(p, FILE);
            p.choose(id("leave"), 0);
        }
        "map" => tab(p, 0),
        "players" => tab(p, 1),
        "check" => tab(p, 2),
        "fair" => tab(p, 3),
        "whole" => tab(p, 4),
        "file" => tab(p, FILE),
        "script" => tab(p, SCRIPT),
        "tribe" => {
            tab(p, 1);
            // (nobody chooses where there is only one)
            if p.has("tribe:0") {
                p.choose(id("tribe:0"), 0);
            }
        }
        "random" => {
            if p.drawn.is_some() {
                let small = recipe(p);
                p.desk.set_recipe(small);
            }
            tab(p, FILE);
            p.choose(id("random"), 0);
            ready(p);
            assert!(p.has("presets") || p.has("take-map"), "no page for random maps: {:?}", p.texts());
        }
        "sheet" => {
            tab(p, FILE);
            p.choose(id("sketch"), 0);
            assert!(p.place_of(id("sketch-make").at(1)).is_some(), "no sheet: {:?}", p.texts());
        }
        "drawing" | "drawn" => {
            tab(p, FILE);
            p.choose(id("sketch"), 0);
            draw_a_land(p, small);
            if scene == "drawn" {
                let_go(p, small);
                p.click(id("sketch-make").at(1));
            }
            ready(p);
        }
        s if s.starts_with("sketch") || s == "four" => {
            // small maps: five are made on the way to the last page
            let game = p.desk.doc().ground();
            let known = p.drawn.as_ref().and_then(|d| d.borrow().iter().find(|r| r.game() == game).cloned());
            let draws = known.is_none() || s == "sketch";
            let first = known.filter(|_| !draws).unwrap_or_else(|| recipe(p));
            p.desk.begin_sketch(first, false);
            p.wait(0.5);
            if draws {
                scribble(p, small);
                if let (Some(d), Some(r)) = (&p.drawn, p.desk.recipe()) {
                    d.borrow_mut().push(r.clone());
                }
            }
            match s {
                "sketch-starts" => {
                    if small {
                        p.click(id("tools"));
                        p.click(id("pen-start"));
                    } else {
                        p.key(Key::Digit4);
                    }
                    for at in [(0.15, -0.12), (0.4, 0.1), (0.62, 0.42)] {
                        let at = p.land(at.0, at.1);
                        p.press(MouseButton::Left, at);
                    }
                }
                "sketch-tools" => {
                    p.key(Key::Digit2);
                    if small {
                        p.click(id("tools"));
                    }
                }
                "sketch-wheel" => {
                    p.plug_pad();
                    p.push(PadButton::Right);
                    p.stick(PadAxis::LeftTrigger, 1.0);
                    p.stick(PadAxis::RightTrigger, 1.0);
                    p.wait(0.3);
                    p.stick(PadAxis::LeftX, 0.8);
                    p.wait(0.3);
                }
                "sketch-mirror" => {
                    if small {
                        p.click(id("settings"));
                    }
                    p.click(id("sketch-mirror"));
                }
                "four" => {
                    p.click(id("sketch-make").at(1));
                    ready(p);
                }
                _ if small => p.click(id("settings")),
                _ => {}
            }
            ready(p);
        }
        "drawer" => {
            if small {
                p.click(id("tools"));
            }
        }
        "named" => {
            kit(p, "areas");
            if p.has("areas-named") {
                p.click(id("areas-named"));
            }
            for at in [(-0.1, 0.05), (0.25, -0.15), (0.3, 0.25)] {
                let at = p.land(at.0, at.1);
                p.press(MouseButton::Left, at);
            }
            if small {
                p.click(id("settings"));
            }
        }
        "rules-none" => {
            tab(p, SCRIPT);
            p.choose(id("script-rules"), 0);
        }
        "rules" | "rule" | "sentence" | "script-words" | "script-events" | "script-text" | "script-line" | "script-texts" => {
            p.desk.set_script(TEXT);
            tab(p, SCRIPT);
            if scene == "script-texts" {
                p.choose(id("script-texts"), 0);
                return p.wait(0.5);
            }
            if scene == "script-text" || scene == "script-line" {
                p.choose(id("script-text"), 0);
                if scene == "script-line" {
                    // (whoever has a keyboard needs no field for one line)
                    if p.has("script-line") {
                        p.choose(id("script-line"), 0);
                    }
                    p.wait(0.5);
                    return;
                }
                // to the end of a word, for the list of words
                p.ctrl(Key::End);
                p.write("pla");
                p.wait(1.0);
                return;
            }
            p.choose(id("script-rules"), 0);
            if scene == "rules" {
                return p.wait(0.5);
            }
            p.choose(id("rule:0"), 0);
            match scene {
                "script-events" => p.choose(id("script-on"), 0),
                "sentence" | "script-words" => {
                    p.choose(id("sentence:0:0"), 0);
                    if scene == "script-words" {
                        p.choose(id("script-what"), 0);
                    }
                }
                _ => {}
            }
        }
        _ => {}
    }
    p.wait(0.5);
}

/// For a small random map of the game that is open.
fn recipe(p: &Person) -> Recipe {
    let game = p.desk.doc().ground();
    let mut r = Recipe::new(game, "first");
    let side = match (game.has_rings(), p.drawn.is_some()) {
        (false, false) => 96,
        (false, true) => 64,
        (true, false) => 256,
        (true, true) => 128,
    };
    r.set("size", side).unwrap();
    r
}

/// Land with a mountain, a wood and a river, as somebody draws it in a hurry.
fn scribble(p: &mut Person, small: bool) {
    let paint = |p: &mut Person, name: &str| {
        if small {
            p.click(id("tools"));
        }
        p.click(id(&format!("paint-{name}")));
    };
    let x = if small { -0.2 } else { 0.1 };
    let draw = |p: &mut Person, a: (f32, f32), b: (f32, f32)| {
        let (a, b) = (p.land(x + a.0, a.1), p.land(x + b.0, b.1));
        p.drag(MouseButton::Left, a, b);
    };
    paint(p, "land");
    for (a, b) in [((0.0, -0.2), (0.4, -0.15)), ((0.4, -0.15), (0.45, 0.2)), ((0.05, -0.08), (0.45, 0.05)), ((0.1, 0.2), (0.4, 0.2))] {
        draw(p, a, b);
    }
    paint(p, "mountain");
    draw(p, (0.12, -0.17), (0.25, -0.12));
    paint(p, "forest");
    draw(p, (0.4, 0.05), (0.42, 0.15));
    paint(p, "river");
    draw(p, (0.2, -0.1), (0.3, 0.3));
}

/// One stroke along some places; the button or the finger stays down.
fn stroke(p: &mut Person, small: bool, places: &[(f32, f32)]) {
    let mut last = places[0];
    if small { p.finger(1, TouchPhase::Down, last) } else { p.point(last.0, last.1) }
    if !small {
        p.button(MouseButton::Left, true);
    }
    for &to in &places[1..] {
        for n in 1..=12 {
            let part = n as f32 / 12.0;
            let at = (last.0 + (to.0 - last.0) * part, last.1 + (to.1 - last.1) * part);
            if small { p.finger(1, TouchPhase::Move, at) } else { p.point(at.0, at.1) }
        }
        last = to;
    }
}

fn let_go(p: &mut Person, small: bool) {
    if small { p.finger(1, TouchPhase::Up, (p.screen.w / 2.0, p.screen.h / 2.0)) } else { p.button(MouseButton::Left, false) }
    p.wait(0.3);
}

/// A land with a bay, hills, woods, a river and three homes; the last wood is being drawn.
fn draw_a_land(p: &mut Person, small: bool) {
    // where the sheet lies: its upper left corner, width, lean and height, in parts of the height
    let (x, y, w, lean, h) = match (p.desk.doc().ground().has_rings(), small) {
        (true, false) => (0.954, 0.145, 0.803, 0.394, 0.697),
        (true, true) => (0.889, 0.005, 1.12, 0.556, 0.972),
        (false, false) => (0.616, 0.026, 1.075, 0.0, 0.922),
        (false, true) => (0.594, 0.0, 1.145, 0.0, 0.977),
    };
    let side = p.screen.h;
    let at = |(u, v): (f32, f32)| ((x + u * w - v * lean) * side, (y + v * h) * side);
    let paint = |p: &mut Person, name: &str| {
        if small {
            p.tap_on(id("tools"));
            p.tap_on(id(&format!("paint-{name}")));
        } else {
            p.click(id(&format!("paint-{name}")));
        }
    };
    let draw = |p: &mut Person, places: &[(f32, f32)]| {
        stroke(p, small, &places.iter().map(|a| at(*a)).collect::<Vec<_>>());
        let_go(p, small);
    };
    (0..4).for_each(|_| p.key(Key::NumpadAdd));
    paint(p, "land");
    draw(p, &[(0.25, 0.2), (0.5, 0.16), (0.74, 0.22), (0.82, 0.4), (0.8, 0.62), (0.7, 0.8)]);
    draw(p, &[(0.2, 0.3), (0.45, 0.28), (0.7, 0.34), (0.72, 0.6)]);
    draw(p, &[(0.18, 0.42), (0.6, 0.4), (0.62, 0.52)]);
    draw(p, &[(0.2, 0.55), (0.24, 0.72), (0.4, 0.8), (0.36, 0.62), (0.3, 0.52)]);
    (0..2).for_each(|_| p.key(Key::NumpadSubtract));
    paint(p, "mountain");
    draw(p, &[(0.36, 0.24), (0.52, 0.27), (0.64, 0.38)]);
    paint(p, "desert");
    draw(p, &[(0.76, 0.66), (0.73, 0.76)]);
    paint(p, "river");
    draw(p, &[(0.46, 0.33), (0.42, 0.42), (0.49, 0.56)]);
    p.key(Key::Digit4);
    for a in [(0.25, 0.28), (0.76, 0.42), (0.29, 0.7)] {
        if small { p.tap(at(a)) } else { p.press(MouseButton::Left, at(a)) }
    }
    p.key(Key::Digit1);
    paint(p, "forest");
    draw(p, &[(0.66, 0.2), (0.74, 0.27)]);
    stroke(p, small, &[(0.19, 0.4), (0.23, 0.5), (0.31, 0.54)].map(at));
}
