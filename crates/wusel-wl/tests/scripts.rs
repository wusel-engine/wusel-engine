// SPDX-License-Identifier: GPL-3.0-or-later

//! The win conditions of the data folder, with the game's own scripts.

use crate::common;
use common::{begin, minutes, root};
use wusel_formats_wl::Files;
use wusel_wl::script::{self, Main};
use wusel_wl::player::News;
use wusel_wl::{Order, State};

const ALL: [&str; 8] = ["artifacts", "collectors", "defeat_all", "endless_game", "hq_hunter", "territorial_lord", "territorial_time", "wood_gnome"];

fn with(name: &str, map: &str, time: u32) -> Option<State> {
    let mut files = Files::new();
    files.mount("", &root()?).unwrap();
    let mut s = begin(map, &["barbarians", "empire"], 7)?;
    let path = format!("scripting/win_conditions/{name}.lua");
    s.begin_script(script::sources(&files, None, &path), &Main::Win { path, minutes: time }).unwrap();
    Some(s)
}

fn no_trouble(s: &State, name: &str) {
    let script = s.script.as_ref().unwrap();
    assert!(script.trouble.is_empty(), "{name}: {:?}", script.trouble);
}

#[test]
fn every_win_condition_begins_and_goes_on() {
    for name in ALL {
        let Some(mut s) = with(name, "Crater.wmf", 60) else { return };
        minutes(&mut s, 20);
        no_trouble(&s, name);
        let script = s.script.as_ref().unwrap();
        assert!(!script.win_condition.is_empty(), "{name}");
        let told = s.players[1].messages.iter().filter(|m| matches!(m.news, News::Text { .. })).count();
        println!("{name}: {:?}, {told} messages, {} objectives, points {:?}, ends {:?}", script.win_condition, script.objectives.len(), script.points, script.endings);
    }
}

#[test]
fn who_gives_up_loses() {
    for name in ["defeat_all", "territorial_lord", "collectors"] {
        let Some(mut s) = with(name, "Crater.wmf", 60) else { return };
        minutes(&mut s, 1);
        s.obey(2, &Order::GiveUp);
        minutes(&mut s, 1);
        no_trouble(&s, name);
        let script = s.script.as_ref().unwrap();
        println!("{name}: {:?}", script.endings);
        assert_eq!(script.ending(1).map(|e| e.won), Some(true), "{name}");
        assert_eq!(script.ending(2).map(|e| e.won), Some(false), "{name}");
    }
}

/// Wood gnome ends when its time is over.
#[test]
fn time_runs_out() {
    let Some(mut s) = with("wood_gnome", "Crater.wmf", 30) else { return };
    minutes(&mut s, 29);
    assert!(!s.script.as_ref().unwrap().over());
    minutes(&mut s, 2);
    no_trouble(&s, "wood_gnome");
    let script = s.script.as_ref().unwrap();
    println!("{:?}", script.endings);
    assert_eq!(script.endings.len(), 2);
}

/// A running script is part of a saved game.
#[test]
fn a_saved_script_goes_on() {
    for name in ["territorial_time", "wood_gnome", "collectors"] {
        let Some(mut s) = with(name, "Crater.wmf", 30) else { return };
        minutes(&mut s, 12);
        let mut other = State::load(&s.save(), s.data.clone()).unwrap();
        assert_eq!(s.hash(), other.hash(), "{name}: loaded");
        minutes(&mut s, 25);
        minutes(&mut other, 25);
        no_trouble(&s, name);
        assert_eq!(s.hash(), other.hash(), "{name}: went on");
        assert_eq!(s.script.as_ref().unwrap().endings, other.script.as_ref().unwrap().endings, "{name}");
        assert!(s.script.as_ref().unwrap().over(), "{name}");
    }
}
