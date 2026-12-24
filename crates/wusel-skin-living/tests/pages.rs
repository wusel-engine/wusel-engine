// SPDX-License-Identifier: GPL-3.0-or-later

//! The real pages in this skin, in every size and language, for one person
//! and for twelve, checked by what the toolkit knows about them.

#[path = "../../wusel-menu/tests/desk/mod.rs"]
#[allow(dead_code)]
mod desk;
#[path = "../examples/pages/scene.rs"]
#[allow(dead_code)]
mod scene;
#[path = "../examples/pages/watched.rs"]
mod watched;

use desk::Desk;
use scene::{Look, SKIN, kinds, sit};
use std::collections::HashSet;
use wusel_input::device::PadButton as B;
use wusel_menu::{Out, sample};
use wusel_ui::{
    node::id,
    screen::Screen,
    skin::Skin,
    theme::Theme,
    ui::What,
};

fn hd() -> Screen {
    Screen::new(1920.0, 1080.0)
}

/// Those of the toolkit, and two sharper ones.
fn screens() -> Vec<(&'static str, Screen)> {
    let mut all = desk::screens();
    all.push(("wqhd", Screen::new(2560.0, 1440.0)));
    all.push(("uhd", Screen::new(3840.0, 2160.0)));
    all
}

/// One thread per size: every page, one after the other.
fn everywhere(languages: &[&'static str], looks: &[Look], check: impl Fn(&mut Desk, &str) -> Vec<String> + Sync) {
    let wrong: Vec<String> = std::thread::scope(|s| {
        let check = &check;
        let one = |(size, screen): (&'static str, Screen)| {
            s.spawn(move || {
                let mut out = Vec::new();
                for (look, language) in looks.iter().flat_map(|l| languages.iter().map(move |g| (l, *g))) {
                    for kind in kinds().filter(|k| !look.empty || !["room", "world"].contains(k) && !k.starts_with("crowd")) {
                        let mut d = sit(kind, language, screen, *look);
                        let name = format!("{kind} {size} {language} {}{}", look.people, if look.empty { " empty" } else { "" });
                        out.extend(check(&mut d, kind).into_iter().map(|p| format!("{name}: {p}")));
                    }
                }
                out
            })
        };
        let all: Vec<_> = screens().into_iter().map(one).collect();
        all.into_iter().flat_map(|t| t.join().unwrap()).collect()
    });
    assert!(wrong.is_empty(), "{} mistakes:\n{}", wrong.len(), wrong.iter().take(400).cloned().collect::<Vec<_>>().join("\n"));
}

/// No text is cut or on top of another, nothing sticks out, everything is
/// large enough, and every part of the page is there or behind a button.
fn whole(d: &mut Desk, _: &str) -> Vec<String> {
    let mut out: Vec<String> = SKIN.with(|s| s.lost.take());
    out.extend(d.ui.problems());
    d.push(1, B::Down);
    d.wait(0.5);
    out.extend(d.ui.problems());
    let s = d.ui.screen();
    let least = 18.0 * (s.h / 720.0).min(s.w / 1280.0).max(1.0);
    // (a person's number stands on a disc or a banner and is a sign rather than a text)
    let least = |t: &str| if t.len() < 3 && t.parse::<u8>().is_ok() { least * 0.8 } else { least };
    out.extend(d.ui.texts().iter().filter(|t| t.size + 0.5 < least(&t.text)).map(|t| format!("small text: {:?} {}", t.text, t.size)));
    // the last way out of the toolkit: all of a page as one window
    if d.ui.rect(id("all of it")).is_some() {
        out.push("there is too much of it".into());
    }
    out.dedup();
    out
}

#[test]
fn nothing_is_cut_covered_or_forgotten() {
    everywhere(&["en", "de"], &[Look::default()], whole);
}

#[test]
fn nor_in_other_letters() {
    everywhere(&["ru", "zh-Hans"], &[Look::default()], whole);
}

#[test]
fn nor_in_french_or_spanish() {
    everywhere(&["es", "fr"], &[Look::default()], whole);
}

/// Random maps that follow a sketch have more buttons.
#[test]
fn nor_with_a_sketch() {
    let wrong: Vec<String> = std::thread::scope(|s| {
        let one = |language: &'static str| {
            s.spawn(move || {
                let mut out = Vec::new();
                for (size, screen) in screens() {
                    let mut d = sit("generator", language, screen, Look::default());
                    d.say("group", What::Choose(1));
                    d.say("sketch", What::Press);
                    d.say("reseed", What::Press);
                    d.wait(0.5);
                    assert_eq!(d.asked(|o| matches!(o, Out::Sketch(_))), 1, "{size}");
                    // with all settings, and with the basics
                    for group in [1, 0] {
                        d.say("group", What::Choose(group));
                        d.wait(0.5);
                        out.extend(whole(&mut d, "generator").into_iter().map(|p| format!("{size} {language} {group}: {p}")));
                    }
                }
                out
            })
        };
        let all: Vec<_> = ["en", "de", "es", "fr", "ru", "zh-Hans"].into_iter().map(one).collect();
        all.into_iter().flat_map(|t| t.join().unwrap()).collect()
    });
    assert!(wrong.is_empty(), "{} mistakes:\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn nor_where_there_is_nothing() {
    everywhere(&["en", "de"], &[Look { empty: true, ..Look::default() }], whole);
}

fn with_people(people: usize) {
    everywhere(&["de"], &[Look { people, ..Look::default() }], whole);
}

#[test]
fn nor_with_two_people() {
    with_people(2);
}

#[test]
fn nor_with_four_people() {
    with_people(4);
}

#[test]
fn nor_with_twelve_people() {
    with_people(12);
}

#[test]
fn everything_can_be_reached_with_a_stick() {
    everywhere(&["en", "zh-Hans"], &[Look::default()], |d, _| {
        d.ui.unreachable(0).into_iter().map(|(a, b)| format!("no way from {a:?} to {b:?}")).collect()
    });
}

/// Button pictures come and go with the device; nothing moves.
#[test]
fn hints_do_not_move_anything() {
    everywhere(&["de"], &[Look::default()], |d, kind| {
        // those that were opened by a mouse on the way have moved already
        if ["choose", "colors", "seat", "message", "behind", "crowd-all"].contains(&kind) {
            return Vec::new();
        }
        let places = |d: &Desk| d.ui.texts().iter().map(|t| (t.text.clone(), t.at)).collect::<Vec<_>>();
        let before = places(d);
        // the first push only shows where they are
        d.push(1, B::Down);
        d.wait(0.3);
        let with = places(d);
        before.iter().filter(|b| !with.contains(b)).map(|b| format!("moved: {b:?}")).collect()
    });
}

/// Without movement a page is there at once.
#[test]
fn a_calm_menu_does_not_travel() {
    for (from, to) in [("start", "campaigns"), ("campaigns", "campaign"), ("start", "options")] {
        let mut d = sit(from, "en", hd(), Look::default());
        d.ui.calm = true;
        if to == "campaign" { d.menu.open_campaign(&mut d.ui, "s4:dark") } else { d.menu.open(&mut d.ui, to) }
        d.frame();
        d.frame();
        assert!(d.ui.flight().is_none(), "{from} to {to}");
        // a help may still come, but whatever is there stays where it is
        let texts = |d: &Desk| d.ui.texts().iter().map(|t| (t.text.clone(), t.at)).collect::<Vec<_>>();
        let first = texts(&d);
        assert!(first.len() > 5, "{from} to {to}");
        d.wait(0.7);
        let later = texts(&d);
        assert!(first.iter().all(|t| later.contains(t)), "{from} to {to}: {first:?} {later:?}");
    }
}

/// The boat sails out and ashore; everything else flies over the map.
#[test]
fn ways_between_pages() {
    let mut d = sit("start", "en", hd(), Look::default());
    assert!(d.ui.live(), "the match is seen behind the first page");
    d.menu.open(&mut d.ui, "campaigns");
    d.wait(0.1);
    assert!(d.ui.flight().is_some());
    d.wait(1.0);
    assert!(!d.ui.live(), "the sea is a picture");
    d.menu.open_campaign(&mut d.ui, "s4:dark");
    d.wait(1.0);
    assert!(d.ui.live());
}

/// Everything the theme and the arrangements draw exists, and every sound
/// has a name of its own kind.
#[test]
fn all_pictures_are_there() {
    let have: HashSet<_> = SKIN.with(|s| s.pictures().iter().map(|p| id(&p.0)).collect());
    let file = include_str!("../src/living.theme");
    let named = file.lines().filter(|l| !l.starts_with("sound."));
    let named = named.flat_map(|l| l.split(|c: char| !(c.is_alphanumeric() || c == '.'))).filter(|w| w.starts_with("living."));
    let missing: Vec<&str> = named.filter(|w| !have.contains(&id(w))).collect();
    assert!(missing.is_empty(), "{missing:?}");
    let colors: Vec<_> = scene::colors().into_iter().map(|c| c.0).collect();
    for kind in kinds() {
        let d = sit(kind, "en", hd(), Look::default());
        for pic in SKIN.with(|s| s.asked.take()) {
            let known = have.contains(&pic) || d.menu.picture(pic).is_some() || colors.contains(&pic);
            assert!(known, "{kind} asks for {pic:?}");
        }
    }
}

/// A row for everybody, a frame for each, and nobody moves anybody else.
#[test]
fn twelve_people_at_one_page() {
    let mut d = sit("people", "de", hd(), Look { people: 12, ..Look::default() });
    assert_eq!(d.ui.joined().count(), 12);
    for n in 0..12u64 {
        for _ in 0..n % 3 + 1 {
            d.push(n + 1, B::Down);
        }
    }
    d.wait(0.5);
    assert!(d.ui.problems().is_empty(), "{:?}", d.ui.problems());
    let all: Vec<_> = (0..12).map(|s| d.ui.focused(s)).collect();
    d.push(1, B::Down);
    let now: Vec<_> = (0..12).map(|s| d.ui.focused(s)).collect();
    assert_eq!(all[1..], now[1..]);
}

#[test]
fn the_theme_is_read_without_a_mistake() {
    let mut t = Theme::default();
    assert_eq!(t.read(include_str!("../src/living.theme")), Ok(()));
}

/// While somebody turns the settings of a new map all of it is seen.
#[test]
fn a_new_map_stays_in_sight() {
    let mut wrong = Vec::new();
    for (w, h) in [(1600.0, 900.0), (1920.0, 1080.0), (2560.0, 1440.0)] {
        for language in ["en", "de"] {
            // (before the page asks for a map: a new world has none yet)
            let mut d = sit("start", language, Screen::new(w, h), Look::default());
            d.menu.world.generator = sample::maps_world().generator;
            for page in sample::MAP_PAGES {
                sample::open_maps(&mut d.menu, &mut d.ui, page);
                d.wait(1.0);
                let seen = sample::map_seen(&d.menu, d.ui.paint(d.now).list);
                if !seen.is_some_and(|(part, at)| part > 0.98 && at.h > h * 0.09) {
                    wrong.push(format!("{page:?} {w} × {h} {language}: {seen:?}"));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
