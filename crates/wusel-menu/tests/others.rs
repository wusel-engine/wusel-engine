// SPDX-License-Identifier: GPL-3.0-or-later

//! The pages beside those that lead into a match: settings, campaigns, maps to download, what became of reports.

use crate::desk::Desk;
use wusel_match::GameId;
use wusel_menu::{Out, sample, world::*};
use wusel_ui::{
    page::{Body, Entry, Value},
    screen::Screen,
    ui::What,
};

const HD: Screen = Screen { w: 1920.0, h: 1080.0, safe: wusel_ui::geom::Sides { left: 0.0, top: 0.0, right: 0.0, bottom: 0.0 }, mm: 0.0, touch: false, zoom: 1.0, near: false, desk: 0.0 };

fn desk(w: World) -> Desk {
    let mut d = Desk::new("paper", "en", HD, w);
    d.wait(0.5);
    d
}

fn entries(d: &Desk) -> Vec<Entry> {
    let page = d.menu.shown();
    if let Some(Body::Options(all)) = page.part("main") { all.to_vec() } else { Vec::new() }
}

fn names(d: &Desk) -> Vec<String> {
    entries(d).iter().map(|e| d.menu.name_of(e.id).to_string()).collect()
}

fn line(d: &Desk, name: &str) -> Entry {
    entries(d).into_iter().find(|e| *d.menu.name_of(e.id) == *name).unwrap_or_else(|| panic!("no {name}: {:?}", names(d)))
}

fn option(key: &str, games: &[GameId], kind: OptKind, presets: Option<[i32; 3]>, value: i32) -> Opt {
    let like = sample::full().options.iter().find(|o| !o.rule).cloned().unwrap();
    Opt { key: key.into(), games: games.to_vec(), kind, presets, value, rule: false, lobby: false, off: None, lacks: None, peoples: Vec::new(), row: Vec::new(), ..like }
}

fn words(all: &[&str]) -> OptKind {
    OptKind::Choice(all.iter().map(|n| Named::is(n, n)).collect())
}

/// The options that the line about the pictures of Settlers IV and the control for sounds are made of.
fn settings() -> World {
    let mut w = sample::full();
    let s4 = [GameId::S4];
    w.options.extend([
        option("hd_graphics", &[], words(&["off", "small", "full"]), None, 0),
        option("hd_ground", &s4, OptKind::Switch, None, 0),
        option("sharpen", &s4, words(&["off", "light", "strong", "hd", "hd-strong"]), Some([0, 3, 4]), 0),
        option("soft_pictures", &s4, OptKind::Switch, Some([0, 0, 1]), 0),
        option("overview", &s4, words(&["classic", "modern", "folded"]), Some([0, 1, 1]), 0),
        option("zoom_to_pointer", &[], OptKind::Switch, Some([0, 0, 0]), 0),
        option("fx_volume", &[], OptKind::Amount { from: 0, to: 100, step: 5, unit: "%".into() }, None, 65),
    ]);
    let of = |name: &str, keys: &[&str]| OptTab { name: name.into(), first: vec![(String::new(), keys.iter().map(|k| k.to_string()).collect())], more: Vec::new() };
    w.groups = vec![of("general", &["language"]), of("sound", &["fx_volume"]), of("steering", &["zoom_to_pointer"]), of("s4", &["overview", "hd_graphics"])];
    w
}

fn open(w: World, group: usize) -> Desk {
    let mut d = desk(w);
    d.show("options");
    d.say("category", What::Choose(group));
    d
}

fn at(e: &Entry) -> usize {
    if let Value::Choice { at, .. } = &e.value { *at } else { panic!("no choice") }
}

/// A sound is turned off beside its control, and is as loud as before when it is turned on again.
#[test]
fn a_sound_is_turned_off_and_on() {
    let mut d = open(settings(), 1);
    let now = |d: &Desk| d.menu.world.options.iter().find(|o| o.key == "fx_volume").unwrap().value;
    assert!(line(&d, "opt:fx_volume").mute.is_some());
    d.say("mute:fx_volume", What::Press);
    assert_eq!(now(&d), 0);
    d.say("mute:fx_volume", What::Press);
    assert_eq!(now(&d), 65);
    d.say("opt:fx_volume", What::Slide(72.0));
    assert_eq!(now(&d), 72, "any number can be typed");
    // (it was off when the program began)
    let mut w = settings();
    w.options.iter_mut().filter(|o| o.key == "fx_volume").for_each(|o| o.value = 0);
    let mut d = open(w, 1);
    d.say("mute:fx_volume", What::Press);
    assert!(now(&d) > 0);
}

/// One line has the pictures of Settlers IV. What it sets has no line beside it, and the search leads to it.
#[test]
fn the_pictures_of_settlers_iv_in_one_line() {
    let mut d = open(settings(), 3);
    assert_eq!((names(&d)[..2].to_vec(), at(&line(&d, "graphic-steps"))), (vec!["opt:overview".to_string(), "graphic-steps".into()], 0));
    let all = |d: &Desk| {
        let w = &d.menu.world;
        ["hd_graphics", "hd_ground", "sharpen", "soft_pictures"].map(|k| w.options.iter().find(|o| o.key == k).map(|o| if o.presets.is_some() { w.presets[w.preset].value(o) } else { o.value }).unwrap())
    };
    for (step, values) in [(2, [2, 1, 4, 1]), (1, [2, 1, 3, 1]), (0, [0, 0, 0, 0])] {
        d.say("graphic-steps", What::Choose(step));
        assert_eq!((all(&d), at(&line(&d, "graphic-steps"))), (values, step));
    }
    d.say("search", What::Text("opt-sharpen".into()));
    assert_eq!(names(&d), ["head:count", "graphic-steps"]);
}

/// Without the pictures in HD the line says how large they are, asks, and the browser loads them.
#[test]
fn pictures_in_hd_are_offered_where_they_are_chosen() {
    let mut w = settings();
    let fine = w.sources.iter().find(|s| s.browser.is_some()).unwrap().id.clone();
    w.sources.iter_mut().for_each(|s| (s.waits, s.busy) = (None, None));
    w.options.iter_mut().filter(|o| o.key == "hd_graphics").for_each(|o| (o.lacks, o.value) = (Some(fine.clone()), 2));
    let mut d = open(w, 3);
    let l = line(&d, "graphic-steps");
    assert!(at(&l) == 0 && l.note.contains("2.2"), "{}", l.note);
    d.say("graphic-steps", What::Choose(2));
    d.wait(0.3);
    assert!(d.asked(|o| matches!(o, Out::Browser(_))) == 0 && d.at("answer:1").is_some());
    d.click("answer:1");
    assert_eq!(d.asked(|o| matches!(o, Out::Browser(id) if *id == fine)), 1);
}

/// What the wheel does is asked for Settlers IV, and the interface of a match is a list that begins with ours.
#[test]
fn the_wheel_and_the_interface_of_a_match() {
    for (only, there) in [(None, true), (Some(GameId::S4), true), (Some(GameId::S2), false)] {
        let mut w = settings();
        w.only = only;
        let mut d = desk(w);
        d.show("options");
        d.say("category", What::Choose(2));
        assert_eq!(names(&d).contains(&"opt:zoom_to_pointer".to_string()), there, "{only:?}");
    }
    let d = open(settings(), 3);
    let Value::Choice { names, .. } = line(&d, "opt:overview").value else { panic!("no list") };
    assert!(&*names[0] == "modern" && names.last().unwrap().starts_with("classic"), "{names:?}");
}
