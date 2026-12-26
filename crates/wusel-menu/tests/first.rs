// SPDX-License-Identifier: GPL-3.0-or-later

//! The first page of all, about the games: in every look, on every screen and
//! in every language it is whole, large enough to read on a phone, and every
//! button of it does something for a stick, a mouse and a finger.

use crate::{desk, looks};
use desk::{Desk, screens};
use looks::{LANGUAGES, LOOKS, wear};
use wusel_input::device::PadButton as B;
use wusel_menu::{
    Menu, sample, words,
    world::{Installing, Settled, Update, World},
};
use wusel_ui::{node::Id, page::Body, screen::Screen, ui::What};

fn sit(look: &str, language: &str, screen: Screen, state: &str, root: bool) -> Desk {
    let mut d = Desk::new(if look == "paper" { look } else { "night" }, "en", screen, sample::first(state));
    wear(&mut d, look, language);
    let say = words::OTHERS.iter().find(|o| o.0 == language).map_or_else(|| sample::say(language), |o| words::of_file(o.1));
    if root {
        d.menu = Menu::new(sample::first(state), say);
        d.ui.forget_below();
        d.menu.open(&mut d.ui, "files");
        d.ui.forget_below();
    } else {
        d.menu.speak(&mut d.ui, say);
        d.menu.open(&mut d.ui, "files");
    }
    d.plug_pad(1);
    d.wait(1.0);
    d
}

/// One thread per screen.
fn everywhere(languages: &[&str], check: impl Fn(&mut Desk) -> Vec<String> + Sync) {
    let wrong: Vec<String> = std::thread::scope(|s| {
        let check = &check;
        let one = |(size, screen): (&'static str, Screen)| {
            s.spawn(move || {
                let mut out = Vec::new();
                for look in LOOKS {
                    for language in languages {
                        for state in sample::FIRST {
                            let mut d = sit(look, language, screen, state, true);
                            out.extend(check(&mut d).into_iter().map(|p| format!("{state} {look} {size} {language}: {p}")));
                        }
                    }
                }
                out
            })
        };
        let all: Vec<_> = more_screens().into_iter().map(one).collect();
        all.into_iter().flat_map(|t| t.join().unwrap()).collect()
    });
    assert!(wrong.is_empty(), "{} mistakes:\n{}", wrong.len(), wrong.iter().take(80).cloned().collect::<Vec<_>>().join("\n"));
}

/// Also phones with a coarser and a finer screen than the usual one.
fn more_screens() -> Vec<(&'static str, Screen)> {
    let mut all = screens();
    all.push(("cheap-phone", Screen::new(1600.0, 720.0).touched(10.6)));
    all.push(("fine-phone", Screen::new(2992.0, 1344.0).touched(19.3)));
    all.push(("tablet", Screen::new(2560.0, 1600.0).touched(10.4)));
    all
}

/// What is wrong with the page as it stands.
fn mistakes(d: &mut Desk) -> Vec<String> {
    let mut out = d.ui.problems();
    let s = d.ui.screen();
    if s.touch {
        out.extend(d.ui.texts().iter().filter(|t| t.size / s.mm < 2.45).map(|t| format!("{:.2} mm: {:?}", t.size / s.mm, t.text)));
    }
    if d.ui.rect(Id::from("all of it")).is_some() {
        out.push("there is too much of it".into());
    }
    out.extend(d.ui.unreachable(0).into_iter().map(|(a, b)| format!("no way from {} to {}", d.menu.name_of(a), d.menu.name_of(b))));
    out
}

fn whole(languages: &[&str]) {
    everywhere(languages, |d| {
        let mut out = mistakes(d);
        // each of the games, and the explanation
        for name in ["folder:s1", "folder:s4", "folder:wl", "how"] {
            d.say(name, What::Press);
            d.wait(0.4);
            out.extend(mistakes(d).into_iter().map(|p| format!("{name}: {p}")));
        }
        out
    });
}

#[test]
fn it_is_whole_and_large() {
    whole(&LANGUAGES[..2]);
}

#[test]
fn also_in_spanish_and_french() {
    whole(&LANGUAGES[2..4]);
}

#[test]
fn also_in_other_letters() {
    whole(&LANGUAGES[4..]);
}

/// Everything on it does something where it is seen.
#[test]
fn a_mouse_and_a_finger_press_everything() {
    everywhere(&["de"], |d| {
        let mut out = Vec::new();
        d.quiet = true;
        let finger = d.screen.touch;
        for part in d.menu.shown().parts {
            let Body::Items(l) = &part.body else { continue };
            for (n, i) in l.items.iter().enumerate() {
                let name = d.menu.name_of(i.id);
                // what is further down in a list is scrolled to first
                d.ui.focus(0, i.id, 0);
                d.ui.focus(0, l.id, n);
                d.wait(0.4);
                // (a look may make a list of them: a row has only its place)
                let row = d.ui.places().iter().find(|p| p.0 == i.id).map(|p| p.1.center());
                let Some(at) = row.or_else(|| d.at(i.id)).filter(|at| *at != (0.0, 0.0)) else {
                    out.push(format!("{name} cannot be seen"));
                    continue;
                };
                let events = if finger { d.tap_at(at, 0.0) } else { d.click_at(at, 0.0) };
                if !events.iter().any(|e| (e.id == i.id || (e.id, e.index) == (l.id, n)) && e.what == What::Press) {
                    out.push(format!("{name} does nothing at {at:?}"));
                }
            }
        }
        out
    });
}

/// From the options there is a way back, and none to the menu.
#[test]
fn from_the_options() {
    let phone = screens().into_iter().find(|s| s.0 == "phone").unwrap().1;
    for look in LOOKS {
        let mut d = sit(look, "en", phone, "found", false);
        assert_eq!(mistakes(&mut d), Vec::<String>::new(), "{look}");
        let page = d.menu.shown();
        assert!(page.back.is_some() && page.item(Id::from("go-on")).is_none());
        d.push(1, B::East);
        d.wait(0.5);
        assert_eq!(d.menu.page(), "start");
        // the letters are as they were
        assert_eq!(d.ui.screen(), phone);
    }
}

/// The setup in every state. It wears the village itself, but the page is there in all looks.
#[test]
fn the_setup_in_every_look() {
    type Is = (&'static str, &'static str, fn(&mut Installing));
    let states: [Is; 12] = [
        ("new", "", |_| {}),
        ("more", "setup-more", |_| {}),
        ("what comes along", "setup-ok", sample::comes_along),
        ("games", "", |s| s.games.now = Some(("s3".into(), 0.4))),
        ("done, with games", "", |s| {
            sample::comes_along(s);
            s.games.rows.iter_mut().for_each(|r| (r.on, r.done) = (true, true));
            (s.done, s.aside) = (Some(Settled::There), Some("/home/anna/.local/share/wusel-engine-old-2026-12-26".into()));
        }),
        ("done, not all games", "", |s| {
            sample::comes_along(s);
            s.games.rows.iter_mut().for_each(|r| (r.on, r.done) = (true, r.tag != "hd"));
            s.games.failed = Some("There is no room left.".into());
            (s.done, s.aside) = (Some(Settled::There), Some("/home/anna/.local/share/wusel-engine-old-2026-12-26".into()));
        }),
        ("failed", "", |s| s.failed = Some("Nothing can be written to C:\\Program Files\\Wusel Engine. Choose another folder.".into())),
        ("there", "", |s| s.installed = Some("0.5.900".into())),
        ("there, more", "setup-more", |s| s.installed = Some("0.5.900".into())),
        ("under way", "", |s| s.part = Some(0.55)),
        ("done", "", |s| s.done = Some(Settled::There)),
        ("gone", "", |s| s.done = Some(Settled::Gone)),
    ];
    let one = |(size, screen): (&'static str, Screen)| {
        let mut out = Vec::new();
        for (look, language) in LOOKS.iter().flat_map(|l| LANGUAGES.map(|s| (*l, s))) {
            for (state, more, change) in states {
                let mut world = sample::full();
                change(world.installing.get_or_insert_default());
                let mut d = Desk::new(if look == "paper" { look } else { "night" }, "en", screen, world);
                wear(&mut d, look, language);
                d.plug_pad(1);
                d.show("setup");
                // (each of the ways has a text of its own)
                for way in 0..if d.menu.shown().part("main").is_some() { 3 } else { 1 } {
                    let ways: Vec<Id> = if let Some(Body::Items(l)) = d.menu.shown().part("main") { l.items.iter().map(|i| i.id).collect() } else { Vec::new() };
                    if let Some(id) = ways.get(way) {
                        d.say(&d.menu.name_of(*id).to_string(), What::Press);
                    }
                    if !more.is_empty() {
                        d.say(more, What::Press);
                    }
                    d.wait(0.5);
                    // (there is no setup on a phone, so nobody measures its letters)
                    let mut wrong = d.ui.problems();
                    // (a long folder goes on in the next line, wherever that is)
                    wrong.retain(|p| !(p.starts_with("text does not fit") && p.contains("AppData")));
                    wrong.extend(d.ui.rect(Id::from("all of it")).map(|r| format!("there is too much of it {r:?}")));
                    out.extend(wrong.into_iter().map(|p| (look, p, format!("{size}, {state} {way}, {language}"))));
                    if !more.is_empty() {
                        d.say("setup-more", What::Press);
                        d.wait(0.2);
                    }
                }
            }
        }
        out
    };
    let wrong: Vec<(&str, String, String)> = std::thread::scope(|s| {
        let all: Vec<_> = screens().into_iter().map(|a| s.spawn(move || one(a))).collect();
        all.into_iter().flat_map(|t| t.join().unwrap()).collect()
    });
    // (the same mistake is in many states)
    let mut by = std::collections::BTreeMap::<(&str, String), Vec<String>>::new();
    for (look, what, place) in &wrong {
        let (what, rest) = what.split_at(what.find([':', '{', '"']).unwrap_or(what.len()));
        by.entry((*look, what.into())).or_default().push(format!("{place}{rest}"));
    }
    let lines: Vec<String> = by.iter().map(|((look, what), at)| format!("{look}: {what}: {} times\n    {}", at.len(), at[..at.len().min(30)].join("\n    "))).collect();
    assert!(wrong.is_empty(), "{} mistakes:\n{}", wrong.len(), lines.join("\n"));
}

/// What a newer version brings, in every look: whole points, as many as there is room for (a few on a
/// phone, many on a large screen), and a bar with its words that is no locked button.
#[test]
fn the_newest_fills_its_page_in_every_look() {
    let one = |(size, screen): (&'static str, Screen)| {
        let mut out = Vec::new();
        for (look, language) in LOOKS.iter().flat_map(|l| ["en", "ru", "zh-Hans"].map(|s| (*l, s))) {
            for update in [Update::Loading("0.3.1".into(), 0.4), Update::Ready("0.3.1".into())] {
                let done = matches!(update, Update::Ready(_));
                let world = World { update, ..sample::full() };
                let mut d = Desk::new(if look == "paper" { look } else { "night" }, "en", screen, world);
                wear(&mut d, look, language);
                d.plug_pad(1);
                d.show("update");
                let mut wrong = mistakes(&mut d);
                let points = d.ui.texts().iter().filter(|t| &*t.text == "•").count();
                let least = if screen.touch || ["largest-text", "square", "large-text"].contains(&size) { 2 } else if ["handheld", "deck"].contains(&size) { 3 } else { 4 };
                if points < least {
                    wrong.push(format!("only {points} points"));
                }
                // the last line is there, so nothing is cut above it
                if !d.ui.texts().iter().any(|t| t.text.contains(&(36 - points).to_string())) {
                    wrong.push(format!("{points} points, and not how many more there are"));
                }
                if done && language == "en" && !d.reads("starts now") {
                    wrong.push("does not say that it starts".into());
                }
                out.extend(wrong.into_iter().map(|p| format!("{look} {size} {language}: {p}")));
            }
        }
        out
    };
    let wrong: Vec<String> = std::thread::scope(|s| {
        let all: Vec<_> = more_screens().into_iter().map(|a| s.spawn(move || one(a))).collect();
        all.into_iter().flat_map(|t| t.join().unwrap()).collect()
    });
    assert!(wrong.is_empty(), "{} mistakes:\n{}", wrong.len(), wrong.iter().take(100).cloned().collect::<Vec<_>>().join("\n"));
}
