// SPDX-License-Identifier: GPL-3.0-or-later

//! Runs the script of a map and shows what it prints, as Widelands does with
//! `--scenario`: the same script can measure both programs.
//!
//! `cargo run --release -p wusel-wl --example scenario -- <map> [minutes]`
//! (data: `WUSEL_DATA_WL`; `WL_SAVE`: a file for the match at the end, for
//! `wl-table`). Whatever a script tells is read at once; what it
//! asked for and did not find is listed at the end.

use std::path::Path;
use std::sync::Arc;
use wusel_formats_wl::map::Map;
use wusel_formats_wl::{Files, Options, load};
use wusel_wl::script::{self, Main};
use wusel_wl::start::NO_START;
use wusel_wl::{Note, Order, Seat, State};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [map, rest @ ..] = &args[..] else { panic!("<map> [minutes]") };
    let minutes: u32 = rest.first().map_or(24 * 60, |m| m.parse().expect("minutes"));
    let root = std::env::var("WUSEL_DATA_WL").expect("WUSEL_DATA_WL: the data folder");
    let mut files = Files::new();
    files.mount("", Path::new(&root)).expect("the data folder");
    files.mount("map", Path::new(map)).expect("the map");
    // a scenario among the data can bring units of its own
    let folder = std::fs::canonicalize(map).ok().zip(std::fs::canonicalize(&root).ok()).and_then(|(m, r)| Some(m.strip_prefix(r).ok()?.to_string_lossy().replace('\\', "/")));
    let data = Arc::new(load(&files, &[], &Options { scenario: folder.as_deref(), ..Default::default() }).expect("the data"));
    let map = Map::read(&files, "map").expect("the map");
    let tribe = |name: &str| data.tribes.iter().position(|t| t.name == name).unwrap_or(0) as u16;
    let seats: Vec<Option<Seat>> = map.info.players.iter().map(|p| Some(Seat { tribe: tribe(p.tribe.as_deref().unwrap_or("barbarians")), start: NO_START, team: 0 })).collect();
    let mut state = State::new(data, &map, &seats, 1).expect("the match");
    let alone = files.exists("map/scripting/init.lua");
    let path = if alone { "map:scripting/init.lua" } else { "map:scripting/multiplayer_init.lua" }.to_string();
    let sources = script::sources(&files, Some("map"), &path);
    let main = if alone { Main::Map { path, player: 1, difficulty: 1, kept: Default::default() } } else { Main::Shared { path } };
    state.begin_script(sources, &main).expect("the script");
    let mut shown = 0;
    while state.time < minutes * 60_000 {
        state.step();
        for n in state.take_notes() {
            if let Note::Wish(w) = n {
                println!("{:>7}: {w:?}", state.time);
            }
        }
        if let Some(t) = state.script.as_ref().and_then(|s| s.tale.clone()) {
            println!("{:>7}: tells {:?}: {:.150?}", state.time, t.title, t.text);
            state.obey(1, &Order::Read(t.number));
        }
        let Some(s) = state.script.as_mut() else { break };
        for line in s.said.drain(..) {
            println!("LUA: {line}");
        }
        for t in &s.trouble[shown..] {
            println!("ERROR: {t}");
        }
        shown = s.trouble.len();
        if s.left || shown > 0 {
            break;
        }
    }
    if let Ok(path) = std::env::var("WL_SAVE") {
        std::fs::write(path, state.save()).expect("a place for the saved match");
    }
    if let Some(s) = &state.script {
        for m in &s.missing {
            println!("MISSING: {m}");
        }
        for o in s.objectives.iter().filter(|o| !o.name.is_empty()) {
            println!("OBJECTIVE: {} ({}{})", o.name, if o.done { "done" } else { "open" }, if o.visible { "" } else { ", hidden" });
        }
    }
}
