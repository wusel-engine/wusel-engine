// SPDX-License-Identifier: GPL-3.0-or-later

//! The first page of all, about the games: in every look, on every screen and
//! in every language it is whole, large enough to read on a phone, and every
//! button of it does something for a stick, a mouse and a finger.

use crate::{desk, looks};
use desk::{Desk, screens};
use looks::{LANGUAGES, LOOKS, wear};
use wusel_input::device::PadButton as B;
use wusel_match::GameId;
use wusel_menu::{
    Menu, sample, words,
    world::{Anew, Fetch, Getting, Grounds, Installing, Named, OddFiles, Opt, OptKind, Settled, Settles, Update, World},
};
use wusel_ui::{
    node::Id,
    page::{Body, Rank},
    screen::Screen,
    ui::What,
};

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

// ---- the pages before the main menu ----

/// A page in a state: what its world is like, and what somebody does there first.
type State = (&'static str, &'static str, fn(&mut World), fn(&mut Desk));

fn nothing(_: &mut Desk) {}

fn installing(w: &mut World, change: impl Fn(&mut Installing)) {
    change(w.installing.get_or_insert_default());
}

/// Nothing is copied yet, and nobody has said that they have bought the games.
fn asked_about(w: &mut World) {
    w.to_confirm = vec![GameId::S2, GameId::S3, GameId::S4];
    w.getting = Getting { finer: Some(Fetch::Away), finer_bytes: 2_159_913_124, ..Getting::default() };
}

fn damaged(w: &mut World, tag: &str, broken: bool) {
    for g in w.games.iter_mut().filter(|g| g.tag == tag) {
        (g.problem, g.broken, g.made) = (Some("Files are missing: gfx/2.gfx, gfx/3.gfx and 12 more.".into()), broken, broken);
    }
}

fn says_yes(d: &mut Desk) {
    d.say("bought-all", What::Switch(true));
    d.say("bought-ok", What::Press);
    d.wait(0.4);
}

/// Settlers IV, or another game, is opened for the first time.
fn new_game(w: &mut World, g: GameId, grounds: bool) {
    let t = wusel_menu::world::tag(g);
    *w = World { only: Some(g), unsettled: vec![t.into()], preset: 2, can: w.can.clone(), ..sample::original(g) };
    w.getting = Getting { done: vec![t.into()], finer: Some(Fetch::Here), finer_bytes: 2_159_913_124, ..Getting::default() };
    let all = |of: &[&str]| OptKind::Choice(of.iter().map(|n| Named::is(n, n)).collect());
    let numbers = || all(&["0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10"]);
    let percent = || OptKind::Amount { from: 0, to: 100, step: 5, unit: "%".into() };
    let mut new = vec![("drag_land", OptKind::Switch, 0), ("zoom_to_pointer", OptKind::Switch, 0), ("hd_graphics", numbers(), 2), ("sharpen", numbers(), 4)];
    new.extend([("music_volume", percent(), 70), ("fx_volume", percent(), 0), ("fullscreen", OptKind::Switch, 1)]);
    (w.ground_is_open, w.grounds) = (grounds, if grounds { Grounds::There } else { Grounds::Never });
    if grounds {
        new.push(("ground_set", all(&["map", "first", "new-world", "snow"]), 0));
    }
    let any = w.options[0].clone();
    w.options.retain(|o| new.iter().all(|n| n.0 != o.key));
    w.options.extend(new.into_iter().map(|(key, kind, value)| Opt { key: key.into(), kind, presets: None, value, rule: false, off: None, ..any.clone() }));
}

const SETUP: [State; 15] = [
    ("setup", "new", |_| {}, nothing),
    ("setup", "from the downloads", |w| installing(w, |s| s.passing = true), nothing),
    ("setup", "a newer one", |w| installing(w, |s| s.newest = Some(("0.5.9999".into(), 128 << 20))), nothing),
    ("setup", "what comes along", |w| installing(w, sample::comes_along), nothing),
    ("setup", "begun", |w| installing(w, |s| s.part = Some(0.0)), nothing),
    ("setup", "under way", |w| installing(w, |s| s.part = Some(0.55)), nothing),
    ("setup", "done", |w| installing(w, |s| s.done = Some(Settled::There)), nothing),
    (
        "setup",
        "done, afresh",
        |w| {
            installing(w, |s| {
                sample::comes_along(s);
                (s.done, s.aside) = (Some(Settled::There), Some("/home/anna/.local/share/wusel-engine-old-2026-12-26".into()));
            })
        },
        nothing,
    ),
    ("setup", "failed", |w| installing(w, |s| s.failed = Some("Nothing can be written to C:\\Program Files\\Wusel Engine. Choose another folder.".into())), nothing),
    ("setup", "no room", |w| installing(w, |s| (s.failed, s.full) = (Some("The disk is full.".into()), Some(31 << 20))), nothing),
    ("setup", "there", |w| installing(w, |s| s.installed = Some("0.2.900".into())), nothing),
    ("setup", "a newer one is there", |w| installing(w, |s| s.installed = Some("99.5.900".into())), nothing),
    (
        "setup",
        "shall go",
        |w| installing(w, |s| (s.installed, s.program, s.copies, s.only) = (Some("0.2.900".into()), 131 << 20, 3 << 30, vec!["The Settlers III".into(), "The Settlers IV".into()])),
        |d| d.say("setup-remove", What::Press),
    ),
    ("setup", "goes", |w| installing(w, |s| (s.removing, s.part) = (true, Some(0.4))), nothing),
    ("setup", "gone", |w| installing(w, |s| (s.removing, s.copies, s.drops_copies, s.done) = (true, 3 << 30, true, Some(Settled::Gone))), nothing),
];

const BOUGHT: [State; 15] = [
    ("bought", "asks", asked_about, nothing),
    (
        "bought",
        "asks at the first start",
        |w| {
            asked_about(w);
            w.first = true;
        },
        |d| d.say("bought-all", What::Switch(true)),
    ),
    (
        "bought",
        "no room",
        |w| {
            asked_about(w);
            w.own_copies.iter_mut().for_each(|c| c.free = Some(300 << 20));
        },
        nothing,
    ),
    ("bought", "the finer pictures", asked_about, says_yes),
    (
        "bought",
        "without the finer pictures",
        asked_about,
        |d| {
            says_yes(d);
            d.say_on("message", "answer:0", What::Press);
        },
    ),
    (
        "bought",
        "under way",
        |w| {
            w.getting = Getting { done: vec!["s2".into()], waits: vec!["s3".into(), "s4".into()], finer: Some(Fetch::Coming(0.4)), ..w.getting.clone() };
            w.own_copies.iter_mut().for_each(|c| c.now = Some(("s3".into(), 0.33)));
        },
        nothing,
    ),
    (
        "bought",
        "somebody else is at it",
        |w| {
            w.getting = Getting { done: vec!["s2".into()], waits: vec!["s3".into(), "s4".into()], ..w.getting.clone() };
            w.own_copies.iter_mut().for_each(|c| c.waits = true);
        },
        nothing,
    ),
    (
        "bought",
        "stopped",
        |w| {
            w.getting.done = vec!["s2".into()];
            w.own_copies.iter_mut().for_each(|c| c.failed = Some("The folder /home/anna/Wusel Engine/games cannot be written to.".into()));
        },
        nothing,
    ),
    ("bought", "the finer pictures do not load", |w| w.getting.finer = Some(Fetch::Failed("There is no connection.".into())), nothing),
    ("bought", "all is there", |w| (w.getting.finer, w.getting.tenth) = (Some(Fetch::Here), true), nothing),
    (
        "bought",
        "changed files",
        |w| {
            w.getting.done.retain(|t| t != "s3");
            w.odd = Some(OddFiles { tag: "s3".into(), folder: "/games/III".into(), changed: vec!["gfx/1.gfx".into()], may_go_on: true, ..OddFiles::default() });
        },
        nothing,
    ),
    ("bought", "a damaged copy", |w| damaged(w, "s4", true), nothing),
    ("bought", "a game lacks something", |w| damaged(w, "s3", false), nothing),
    ("bought", "no games", |w| w.games.clear(), nothing),
    (
        "bought",
        "no games at the first start",
        |w| {
            w.games.clear();
            w.first = true;
        },
        nothing,
    ),
];

const ANEW: [State; 5] = [
    ("anew", "asks", |_| {}, nothing),
    (
        "anew",
        "under way",
        |_| {},
        |d| {
            d.say("anew-ok", What::Press);
            (d.menu.world.anew.games, d.menu.world.anew.begun) = (vec!["s4".into()], true);
            d.menu.world.own_copies.iter_mut().for_each(|c| c.now = Some(("s4".into(), 0.4)));
            d.menu.refresh(&mut d.ui);
        },
    ),
    (
        "anew",
        "done",
        |_| {},
        |d| {
            d.say("anew-ok", What::Press);
            d.menu.world.anew = Anew::default();
            d.menu.refresh(&mut d.ui);
        },
    ),
    ("anew", "somebody else is at it", |w| w.own_copies.iter_mut().for_each(|c| c.waits = true), nothing),
    ("anew", "failed", |w| w.anew.failed = Some("The folder /home/anna/Wusel Engine/games cannot be written to.".into()), nothing),
];

const GAMES: [State; 8] = [
    ("games", "the first start", |w| *w = World { can: w.can.clone(), ..sample::first("found") }, nothing),
    ("games", "the last one", |w| w.home = Some(GameId::S3), nothing),
    ("games", "a damaged copy", |w| damaged(w, "s4", true), nothing),
    ("games", "one game", |w| *w = World { can: w.can.clone(), ..sample::first("one") }, nothing),
    ("games", "no games", |w| w.games.clear(), nothing),
    ("missing", "asks", |w| damaged(w, "s4", true), to_missing),
    (
        "missing",
        "somebody else's copy",
        |w| {
            damaged(w, "s2", true);
            w.games.iter_mut().for_each(|g| g.made = false);
        },
        |d| {
            d.menu.open(&mut d.ui, "games");
            d.say("look:s2", What::Press);
        },
    ),
    (
        "missing",
        "whole again",
        |w| damaged(w, "s4", true),
        |d| {
            to_missing(d);
            d.menu.world.games.iter_mut().for_each(|g| (g.problem, g.broken) = (None, false));
            d.menu.refresh(&mut d.ui);
        },
    ),
];

fn to_missing(d: &mut Desk) {
    d.menu.open(&mut d.ui, "games");
    d.say("look:s4", What::Press);
}

const SETTLING: [State; 8] = [
    ("landscape", "I", |w| new_game(w, GameId::S1, false), nothing),
    ("landscape", "II", |w| new_game(w, GameId::S2, false), nothing),
    ("landscape", "III", |w| new_game(w, GameId::S3, false), nothing),
    ("landscape", "IV", |w| new_game(w, GameId::S4, false), nothing),
    ("landscape", "IV with its grounds", |w| new_game(w, GameId::S4, true), |d| d.say("ground:3", What::Press)),
    (
        "landscape",
        "the copy is made",
        |w| {
            new_game(w, GameId::S4, true);
            (w.getting.done, w.settling) = (Vec::new(), Some(Settles { copy: Some(Fetch::Coming(0.4)) }));
        },
        nothing,
    ),
    (
        "landscape",
        "the finer pictures come",
        |w| {
            new_game(w, GameId::S4, true);
            w.getting.finer = Some(Fetch::Coming(0.7));
        },
        nothing,
    ),
    (
        "landscape",
        "no copy",
        |w| {
            new_game(w, GameId::S4, false);
            (w.getting.done, w.settling) = (Vec::new(), Some(Settles { copy: Some(Fetch::Failed("The disk is full.".into())) }));
        },
        nothing,
    ),
];

/// What the system gives the program for its first window: also on small screens, and with the system's larger scales.
fn windows() -> Vec<(&'static str, Screen)> {
    let window = |w: f32, h: f32, k: f32| Screen::new(w * k, h * k).at_desk(k);
    vec![
        ("window", window(1140.0, 760.0, 1.0)),
        ("low window", window(1140.0, 688.0, 1.0)),
        ("window on 1024", window(962.0, 660.0, 1.0)),
        ("window 125 %", window(1140.0, 743.0, 1.25)),
        ("window 200 %", window(902.0, 464.0, 2.0)),
        ("window 200 % of uhd", window(1140.0, 760.0, 2.0)),
        ("window 200 % of 1024", window(481.0, 330.0, 2.0)),
    ]
}

/// The one button a page is about, or the bar in its place, is seen without moving anything.
fn large_button(d: &Desk) -> Option<String> {
    if d.ui.is_open("message") {
        return None;
    }
    let page = d.menu.shown();
    let screen = d.ui.screen();
    let (name, id) = match (d.menu.page(), page.part("act")) {
        // (it arranges itself; the bar says how much is done)
        ("landscape", _) if d.reads(" %") => return None,
        ("landscape", _) => ("settle-ok".to_string(), Id::from("settle-ok")),
        (_, Some(Body::Items(l))) => {
            let main = l.items.iter().find(|i| i.rank == Rank::Main)?;
            if main.progress.is_some() {
                return (!d.reads(&main.name)).then(|| format!("the bar does not say {:?}", main.name));
            }
            (d.menu.name_of(main.id).to_string(), main.id)
        }
        _ => return None,
    };
    let seen = d.ui.rect(id).is_some_and(|r| r.h > 0.0 && r.y >= 0.0 && r.bottom() <= screen.h);
    (!seen).then(|| format!("no {name}"))
}

/// What is set in a line stands beside its name, both in the middle of the line.
fn beside_its_name(d: &Desk) -> Vec<String> {
    let mut out = Vec::new();
    if d.ui.is_open("message") {
        return out;
    }
    for part in d.menu.shown().parts {
        let Body::Options(all) = &part.body else { continue };
        for e in all.iter() {
            let name = d.ui.texts().iter().find(|t| *t.text == *e.name).map(|t| t.at.center().1);
            let (Some(r), Some(y)) = (d.ui.rect(e.id), name) else { continue };
            // (the same share of the screen on all of them)
            if (r.center().1 - y).abs() > 4.0 * d.ui.screen().unit().max(1.0) {
                out.push(format!("not in the middle: {:?} at {y}, and its value at {}", e.name, r.center().1));
            }
        }
    }
    out
}

/// Every state in every language, and once in every look: these pages are the same in all of them.
fn before_the_menu(states: &'static [State], phones: bool) {
    let one = |(size, screen): (&'static str, Screen)| {
        let mut out = Vec::new();
        let worn = LANGUAGES.map(|l| ("paper", l)).into_iter().chain(LOOKS.into_iter().filter(|l| *l != "paper").map(|l| (l, "de")));
        for (look, language) in worn {
            for (kind, state, change, first) in states {
                let mut world = sample::full();
                // (on a phone nobody has a wheel or a window)
                world.can.phone = phones && size.contains("phone");
                change(&mut world);
                let mut d = Desk::new(if look == "paper" { look } else { "night" }, "en", screen, world);
                wear(&mut d, look, language);
                d.plug_pad(1);
                d.show(kind);
                first(&mut d);
                d.wait(0.5);
                let mut wrong = mistakes(&mut d);
                if d.menu.page() != *kind {
                    wrong.push(format!("this is the page {}", d.menu.page()));
                }
                // (a long folder goes on in the next line, wherever that is)
                wrong.retain(|p| !(p.starts_with("text does not fit") && p.contains("AppData")));
                wrong.extend(large_button(&d));
                wrong.extend(beside_its_name(&d));
                wrong.extend(d.ui.texts().iter().filter(|t| t.text.contains("{$")).map(|t| format!("a gap in {:?}", t.text)));
                out.extend(wrong.into_iter().map(|p| (p, format!("{size}, {kind}, {state}, {look}, {language}"))));
            }
        }
        out
    };
    let screens = more_screens().into_iter().chain(windows()).filter(|s| phones || !s.0.contains("phone"));
    let wrong: Vec<(String, String)> = std::thread::scope(|s| {
        let all: Vec<_> = screens.map(|a| s.spawn(move || one(a))).collect();
        all.into_iter().flat_map(|t| t.join().unwrap()).collect()
    });
    // (the same mistake is in many states)
    let mut by = std::collections::BTreeMap::<&str, Vec<String>>::new();
    for (what, place) in &wrong {
        let (what, rest) = what.split_at(what.find([':', '{', '"']).unwrap_or(what.len()));
        by.entry(what).or_default().push(format!("{place}{rest}"));
    }
    let lines: Vec<String> = by.iter().map(|(what, at)| format!("{what}: {} times\n    {}", at.len(), at[..at.len().min(30)].join("\n    "))).collect();
    assert!(wrong.is_empty(), "{} mistakes:\n{}", wrong.len(), lines.join("\n"));
}

#[test]
fn the_setup_in_every_state() {
    before_the_menu(&SETUP, false);
}

#[test]
fn the_games_somebody_has_in_every_state() {
    before_the_menu(&BOUGHT, false);
}

#[test]
fn copies_made_anew_in_every_state() {
    before_the_menu(&ANEW, false);
}

#[test]
fn the_choice_of_a_game_in_every_state() {
    before_the_menu(&GAMES, true);
}

#[test]
fn how_each_game_begins_in_every_state() {
    before_the_menu(&SETTLING, true);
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
