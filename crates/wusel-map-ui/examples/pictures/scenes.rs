// SPDX-License-Identifier: GPL-3.0-or-later

//! The ways to every page of the editor, for the pictures and for the tests that look at each.

use crate::person::Person;
use wusel_input::{
    device::{MouseButton, PadAxis, PadButton},
    key::Key,
};
use wusel_ui::node::id;

pub const SCENES: [&str; 26] = [
    "ground", "height", "nature", "resources", "starts", "things", "areas", "select", "paste", "wheel", "pad", "layer", "more", "layers",
    "symmetry", "leave", "map", "players", "check", "fair", "whole", "file", "random", "tribe", "drawer", "mirrored",
];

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
        for _ in 0..(n + 1) % 6 {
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
            p.click_text("map-symmetry-half-turn");
            let at = p.land(0.1, 0.05);
            p.point(at.0, at.1);
        }
        "leave" => {
            let (a, b) = (p.land(0.05, 0.0), p.land(0.25, 0.1));
            p.drag(MouseButton::Left, a, b);
            tab(p, 5);
            p.choose(id("leave"), 0);
        }
        "map" => tab(p, 0),
        "players" => tab(p, 1),
        "check" => tab(p, 2),
        "fair" => tab(p, 3),
        "whole" => tab(p, 4),
        "file" => tab(p, 5),
        "tribe" => {
            tab(p, 1);
            p.choose(id("tribe:0"), 0);
        }
        "random" => {
            tab(p, 5);
            p.choose(id("random"), 0);
            ready(p);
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
