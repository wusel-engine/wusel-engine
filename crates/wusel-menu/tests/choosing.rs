// SPDX-License-Identifier: GPL-3.0-or-later

//! The page over the land while people choose where they begin.

use crate::desk;
use desk::{SKINS, over_land, screens};
use wusel_menu::{
    choosing::{self, Choosing, Note, clock},
    sample,
    words::{self, Say},
};
use wusel_ui::{node::Id, screen::Screen, ui::Ui};

/// All languages the page has texts in.
fn languages() -> Vec<(&'static str, Say)> {
    let own = [("en", words::ENGLISH), ("de", words::GERMAN)];
    own.into_iter().chain(words::OTHERS).map(|(name, texts)| (name, words::of_file(texts))).collect()
}

/// Whole screens, and views of several people at one.
fn views() -> Vec<(&'static str, Screen)> {
    let mut all = screens();
    all.push(("one of two", Screen::new(960.0, 1080.0)));
    all.push(("one of four", Screen::new(960.0, 540.0)));
    all.push(("one of four at a handheld", Screen::new(640.0, 360.0)));
    all.push(("one of twelve", Screen::new(480.0, 360.0)));
    all
}

/// What the page can look like.
fn all() -> Vec<(&'static str, Choosing)> {
    let c = sample::choosing;
    let long = Note::Why("Too close to Someone with a long name".into());
    vec![
        ("much", c()),
        ("typing", Choosing { writing: Some("Me too".into()), host: true, note: long.clone(), ..c() }),
        ("a controller", Choosing { pad: true, note: long, ..c() }),
        ("alone", Choosing { left: None, people: c().people[..2].to_vec(), ready: (0, 1), chat: None, host: true, ..c() }),
        ("somebody watches", Choosing { me: None, chat: None, ..c() }),
    ]
}

#[test]
fn nothing_is_cut_or_covered() {
    let mut wrong = Vec::new();
    for (name, screen) in views() {
        for (language, say) in languages() {
            for skin in SKINS {
                for (what, c) in all() {
                    let ui = over_land(skin, language, screen, &c, &say);
                    wrong.extend(ui.problems().into_iter().map(|p| format!("{what}, {name}, {skin}, {language}: {p}")));
                }
            }
        }
    }
    // (one of each kind: the same mistake is there in every language)
    let kind = |w: &String| w.chars().filter(|c| !c.is_ascii_digit()).collect::<String>().replace(|c: char| ",.: ".contains(c), "");
    let kinds: std::collections::BTreeMap<String, &String> = wrong.iter().rev().map(|w| (kind(w), w)).collect();
    assert!(wrong.is_empty(), "{} mistakes:\n{}", wrong.len(), kinds.values().step_by(kinds.len().div_ceil(60)).map(|w| w.as_str()).collect::<Vec<_>>().join("\n"));
}

fn covers(ui: &Ui) -> f32 {
    let s = ui.screen();
    ui.panels().iter().map(|p| p.w * p.h).sum::<f32>() / (s.w * s.h)
}

/// The land is what people came for.
#[test]
fn most_of_the_land_is_free() {
    let say = sample::say("en");
    for (name, screen) in views() {
        for (what, c) in all() {
            let ui = over_land("night", "en", screen, &c, &say);
            let part = covers(&ui);
            let most = if screen.h < 600.0 || screen.zoom > 1.0 || screen.touch { 0.6 } else { 0.4 };
            assert!(part > 0.02 && part < most, "{what}, {name}: {part}");
            let (x, y) = (screen.w / 2.0, screen.h / 2.0);
            assert!(!ui.panels().iter().any(|p| p.contains(x, y)), "{what}, {name}: something is in the middle");
        }
    }
}

#[test]
fn only_who_plays_can_be_ready() {
    let say = sample::say("en");
    let has = |c: &Choosing, id: Id| over_land("night", "en", Screen::new(1920.0, 1080.0), c, &say).rect(id).is_some();
    let c = sample::choosing();
    assert!(has(&c, choosing::READY) && has(&c, choosing::HOME) && has(&c, choosing::CHAT) && has(&c, choosing::BACK) && has(&c, choosing::MINI));
    assert!(!has(&c, choosing::SAY) && has(&Choosing { writing: Some(String::new()), ..c.clone() }, choosing::SAY));
    let watches = Choosing { me: None, chat: None, ..c };
    assert!(!has(&watches, choosing::READY) && !has(&watches, choosing::HOME) && !has(&watches, choosing::CHAT) && has(&watches, choosing::BACK));
}

#[test]
fn time() {
    assert_eq!([0, 9, 60, 125, 600].map(clock), ["0:00", "0:09", "1:00", "2:05", "10:00"]);
}

#[test]
fn names_that_are_too_long() {
    let of = |s: &str| choosing::short(s);
    assert_eq!(of("Anna"), "Anna");
    assert_eq!(of("JSettlers (easy)"), "JSettlers (easy)");
    assert_eq!(of("Return to the Roots (easy)"), "Return to the Roots");
    assert_eq!(of("Computer (normal, cheats)"), "Computer");
    assert_eq!(of("Somebody with a name without an end"), "Somebody with a nam…");
    assert_eq!(of("(all of it stands in brackets)"), "(all of it stands i…");
    assert_eq!(of("一二三四五六七八九十一二"), "一二三四五六七八九…");
}
