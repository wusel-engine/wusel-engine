// SPDX-License-Identifier: GPL-3.0-or-later
//! All pages of the menu in this skin, with a lot of data, with nearly none,
//! in a room with guests and with a hundred players, on every screen: nothing is cut or forgotten,
//! everything can be reached.

use crate::{desk, worked::worked};
use desk::{Desk, screens};
use std::{
    rc::Rc,
    time::Duration,
};
use wusel_input::device::PadButton as B;
use wusel_menu::{
    KINDS, sample, usual,
    world::{Installing, Settled, World},
};
use wusel_ui::{
    node::id,
    screen::Screen,
    skin::Plain,
    ui::{Event, Grip, What},
};

/// Built without optimization: it is slow then, and the tests make allowances for it.
const SLOW: bool = cfg!(debug_assertions) && option_env!("WUSEL_OPTIMISED").is_none();

const WORLDS: [(&str, fn() -> World); 7] = [("plain", sample::plain), ("plain-new", sample::plain_new), ("lessons", sample::learning), ("full", sample::full), ("empty", sample::empty), ("room", sample::room_world), ("crowd", sample::crowd_world)];
const LANGUAGES: [&str; 6] = ["en", "de", "es", "fr", "ru", "zh-Hans"];

fn kinds(world: &str) -> Vec<&'static str> {
    let some = |k: &&str| match world {
        "lessons" => ["start"].contains(k),
        "room" => ["free", "people"].contains(k),
        "crowd" => ["free", "repeat", "modes", "result", "people"].contains(k),
        _ => *k != "mind",
    };
    if world.starts_with("plain") {
        return vec!["start", "single", "extras"];
    }
    KINDS.into_iter().filter(some).collect()
}

/// One thread per size, one page after the other.
fn everywhere(worlds: &[&str], languages: &[&str], check: impl Fn(&mut Desk, &str) -> Vec<String> + Sync) {
    let wrong: Vec<String> = std::thread::scope(|s| {
        let check = &check;
        let one = |(size, screen): (&'static str, Screen)| {
            s.spawn(move || {
                let mut out = Vec::new();
                for (world, make) in WORLDS.iter().filter(|w| worlds.contains(&w.0)) {
                    for language in languages {
                        let mut d = Desk::new(false, language, screen, make());
                        d.plug_pad(1);
                        for kind in kinds(world) {
                            d.show(kind);
                            out.extend(check(&mut d, kind).into_iter().map(|p| format!("{kind} {world} {size} {language}: {p}")));
                        }
                    }
                }
                out
            })
        };
        let all: Vec<_> = screens().into_iter().map(one).collect();
        all.into_iter().flat_map(|t| t.join().unwrap()).collect()
    });
    assert!(wrong.is_empty(), "{} mistakes:\n{}", wrong.len(), wrong.iter().take(4000).cloned().collect::<Vec<_>>().join("\n"));
}

/// A page is whole, a stick gets everywhere on it, and every part of it is there or behind a
/// button: it is built once for all of that, which takes longer than looking.
fn all_of_it(d: &mut Desk, kind: &str) -> Vec<String> {
    let mut out = Vec::new();
    let language = d.ui.language.clone();
    if ["de", "zh-Hans"].contains(&language.as_str()) {
        out.extend(d.ui.unreachable(0).into_iter().map(|(a, b)| format!("no way from {a:?} to {b:?}")));
    }
    // (only the first page and those of the setup are arranged by the look itself)
    if language == "de" {
        let all = d.menu.shown();
        let own = d.skin.arrange(&all, &d.ui.room());
        out.extend(own.iter().flat_map(|n| usual::forgotten(&all, n)).map(|s| format!("forgets {s}")));
        if own.is_some() && !["start", "setup", "update"].contains(&kind) {
            out.push("not arranged as in the menus of the games".into());
        }
    }
    out.extend(whole(d));
    out
}

fn whole(d: &mut Desk) -> Vec<String> {
    let mut out = d.ui.problems();
    if d.ui.rect(id("all of it")).is_some() {
        out.push("higher than the screen".into());
    }
    d.push(1, B::Down);
    d.wait(0.5);
    out.extend(d.ui.problems());
    let screen = d.ui.screen();
    let least = screen.least();
    out.extend(d.ui.texts().iter().filter(|t| t.size + 0.5 < least).map(|t| format!("small text: {:?} {}", t.text, t.size)));
    out.dedup();
    out
}

#[test]
fn nothing_is_cut_where_there_is_much() {
    everywhere(&["full"], &LANGUAGES, all_of_it);
}

#[test]
fn nothing_is_cut_where_there_is_nothing() {
    everywhere(&["empty"], &LANGUAGES, all_of_it);
}

/// Whoever has games with lessons finds them on the first page, on a board of their own.
#[test]
fn the_lessons_have_a_board() {
    everywhere(&["lessons"], &LANGUAGES, |d, kind| {
        let mut out = all_of_it(d, kind);
        if d.ui.rect(id("tutorial")).is_none() {
            out.push("no board for the lessons".into());
        }
        // (no board lies over another one)
        let all = d.ui.places();
        let over = |a: &(wusel_ui::node::Id, wusel_ui::geom::Rect)| a.0 != id("tutorial") && all.iter().any(|b| b.0 == id("tutorial") && a.1.overlaps(&b.1, 2.0));
        out.extend(all.iter().filter(|a| over(a)).map(|a| format!("the lessons lie over {:?}", d.menu.name_of(a.0))));
        out
    });
}

/// The first page as a list of buttons, and what is behind "Single player".
#[test]
fn nothing_is_cut_on_a_plain_first_page() {
    everywhere(&["plain", "plain-new"], &LANGUAGES, |d, kind| {
        let mut out = all_of_it(d, kind);
        if kind != "start" {
            return out;
        }
        // all of it is in view, on every screen; with the largest letters two may have to be scrolled to
        let all = ["tutorial", "single", "online", "saves", "behind:support", "options", "editor", "extras"];
        let away: Vec<&str> = all.into_iter().filter(|n| !d.ui.places().iter().any(|p| p.0 == id(n))).collect();
        let lost = |n: &&str| away.len() > 2 || d.ui.rect(id(n)).is_none();
        out.extend(away.iter().copied().filter(|n| lost(n)).map(|n| format!("where is {n}?")));
        out
    });
}

#[test]
fn nothing_is_cut_in_a_room() {
    everywhere(&["room"], &LANGUAGES, all_of_it);
}

#[test]
fn nothing_is_cut_with_a_hundred_players() {
    everywhere(&["crowd"], &LANGUAGES, all_of_it);
}

/// Whoever reads the curves of a crowd sees the numbers of all of them, also where the button for all players stands
/// below the tabs and there is little room for the curves.
#[test]
fn the_numbers_of_a_moment_are_whole() {
    let look = |d: &mut Desk| {
        d.show("result");
        for (name, what) in [("table", What::Choose(1)), ("moment", What::Point { at: (0.1, 0.5), grip: Grip::Over })] {
            let page = d.ui.page();
            d.menu.event(&mut d.ui, &Event { seat: 0, page, id: id(name), index: 0, what });
            d.wait(0.5);
        }
        let mut out = d.ui.problems();
        let Some(chart) = d.ui.rect(id("moment")) else { return vec!["no curves".into()] };
        let cut = d.ui.texts().iter().filter(|t| t.at.overlaps(&chart, 2.0) && !chart.holds(&t.at, 2.0));
        out.extend(cut.map(|t| format!("sticks out of the curves: {:?}", t.text)));
        if !d.ui.texts().iter().any(|t| t.text.starts_with(|c: char| c.is_ascii_digit()) && t.text.contains(':') && t.at.overlaps(&chart, 2.0)) {
            out.push("no time".into());
        }
        out
    };
    let wrong: Vec<String> = std::thread::scope(|s| {
        let one = |(size, screen): (&'static str, Screen)| {
            s.spawn(move || {
                let of = |language: &'static str| {
                    let mut d = Desk::new(false, language, screen, sample::crowd_world());
                    d.plug_pad(1);
                    look(&mut d).into_iter().map(move |p| format!("{size} {language}: {p}")).collect::<Vec<_>>()
                };
                LANGUAGES.into_iter().flat_map(of).collect::<Vec<_>>()
            })
        };
        let all: Vec<_> = screens().into_iter().map(one).collect();
        all.into_iter().flat_map(|t| t.join().unwrap()).collect()
    });
    assert!(wrong.is_empty(), "{} mistakes:\n{}", wrong.len(), wrong.join("\n"));
}

/// The first question: all answers, what the chosen one means and the switches are seen at once.
#[test]
fn the_first_question_is_seen_whole() {
    let mut all = screens();
    all.retain(|s| ["deck", "desktop", "tv", "phone", "tablet", "wqhd", "ultrawide"].contains(&s.0));
    all.push(("phone without a rim", Screen::new(2400.0, 1080.0).touched(15.7)));
    let mut wrong = Vec::new();
    for (size, screen) in all {
        for language in LANGUAGES {
            let world = World { preset: 2, welcome: ["updates", "crashes", "hints"].map(String::from).into(), ..sample::full() };
            let mut d = Desk::new(false, language, screen, world);
            d.show("welcome");
            // (lines of a list have names of their own; on a phone the switches are behind a button,
            // as in the menus of the games)
            let places = d.ui.places();
            let seen = |name: &str| places.iter().find(|p| p.0 == id(name)).map(|p| p.1).or_else(|| d.ui.rect(id(name)));
            let switches = ["opt:updates", "opt:crashes", "opt:hints"];
            for name in ["ok"].iter().chain(switches.iter().filter(|_| !size.starts_with("phone"))) {
                if !seen(name).is_some_and(|r| r.h > 0.0 && screen.h >= r.bottom()) {
                    wrong.push(format!("{size} {language}: no {name}"));
                }
            }
            // (a text that is longer than its window is cut at its end)
            let window = d.ui.rect(id("welcome").at(5));
            let whole = |w: wusel_ui::geom::Rect| {
                let longest = d.ui.texts().iter().filter(|t| t.at.overlaps(&w, 2.0)).max_by_key(|t| t.text.chars().count());
                longest.is_some_and(|t| w.holds(&t.at, 1.5) && t.at.bottom() < w.bottom() - 1.0)
            };
            if !window.is_some_and(whole) {
                wrong.push(format!("{size} {language}: the text has to be moved ({window:?})"));
            }
            wrong.extend(d.ui.problems().into_iter().map(|p| format!("{size} {language}: {p}")));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The setup in every state, also in its own window on small screens and with the system's largest
/// scale: all of it is there, and the large button is always seen.
#[test]
fn the_setup_is_seen_whole() {
    let window = |w: f32, h: f32, k: f32| Screen::new(w * k, h * k).at_desk(k);
    let mut all = screens();
    all.extend([("window", window(1140.0, 760.0, 1.0)), ("window on 1024", window(962.0, 660.0, 1.0)), ("window 125 %", window(1140.0, 743.0, 1.25))]);
    all.extend([("window 200 %", window(902.0, 464.0, 2.0)), ("window 200 % of uhd", window(1140.0, 760.0, 2.0)), ("window 200 % of 1024", window(481.0, 330.0, 2.0))]);
    type Is = (&'static str, &'static str, &'static str, fn(&mut Installing));
    let states: [Is; 13] = [
        ("what comes along", "setup-ok", "setup-ok", sample::comes_along),
        ("games", "", "setup-ok", |s| s.games.now = Some(("s3".into(), 0.4))),
        ("done, with games", "", "setup-play", |s| {
            sample::comes_along(s);
            s.games.rows.iter_mut().for_each(|r| (r.on, r.done) = (true, true));
            (s.done, s.aside) = (Some(Settled::There), Some(r"C:\Users\Anna\AppData\Roaming\wusel-engine-old-2026-12-26".into()));
        }),
        ("new", "", "setup-ok", |_| {}),
        ("from the downloads", "", "setup-ok", |s| s.passing = true),
        ("more", "setup-more", "setup-ok", |_| {}),
        ("failed", "", "setup-ok", |s| s.failed = Some("Nothing can be written to C:\\Program Files\\Wusel Engine. Choose another folder.".into())),
        ("there", "", "setup-ok", |s| s.installed = Some("0.5.900".into())),
        ("there, more", "setup-more", "setup-ok", |s| s.installed = Some("0.5.900".into())),
        ("begun", "", "setup-ok", |s| s.part = Some(0.0)),
        ("under way", "", "setup-ok", |s| s.part = Some(0.55)),
        ("done", "", "setup-play", |s| s.done = Some(Settled::There)),
        ("gone", "", "setup-close", |s| s.done = Some(Settled::Gone)),
    ];
    let one = |(size, screen): (&'static str, Screen)| {
        let mut wrong = Vec::new();
        for language in LANGUAGES {
            for make in [sample::full, sample::empty] {
                for (state, more, button, change) in states {
                    let mut world = make();
                    change(world.installing.get_or_insert_default());
                    let mut d = Desk::new(false, language, screen, world);
                    d.plug_pad(1);
                    d.show("setup");
                    if !more.is_empty() {
                        d.click(more);
                    }
                    let mut out = all_of_it(&mut d, "setup");
                    if !d.ui.rect(id(button)).is_some_and(|r| r.h > 0.0 && screen.h >= r.bottom() && r.y >= 0.0) {
                        out.push(format!("no {button}"));
                    }
                    // (the scene is above the ways to go)
                    if (size, state) == ("window 200 %", "new") && !d.ui.rect(id("setup-install")).is_some_and(|r| r.y > screen.h * 0.4) {
                        out.push("no scene".into());
                    }
                    out.extend(d.ui.texts().iter().filter(|t| t.text.contains("{$")).map(|t| format!("a gap in \"{}\"", t.text)));
                    wrong.extend(out.into_iter().map(|p| (p, format!("{size}, {state}, {language}"))));
                }
            }
        }
        wrong
    };
    let wrong: Vec<(String, String)> = std::thread::scope(|s| {
        let all: Vec<_> = all.into_iter().map(|a| s.spawn(move || one(a))).collect();
        all.into_iter().flat_map(|t| t.join().unwrap()).collect()
    });
    // (the same mistake is in many states)
    let mut by = std::collections::BTreeMap::<&str, Vec<&str>>::new();
    for (what, place) in &wrong {
        by.entry(what).or_default().push(place);
    }
    let lines: Vec<String> = by.iter().map(|(what, at)| format!("{what}: {} times, {}", at.len(), at[..at.len().min(4)].join("; "))).collect();
    assert!(wrong.is_empty(), "{} mistakes:\n{}", wrong.len(), lines.join("\n"));
}

/// Whatever is pressed, on pages and sheets.
#[test]
fn a_walk_by_chance() {
    everywhere(&["full", "room"], &["de"], |d, kind| {
        let mut n = kind.len() as u64 * 7919;
        let mut out: Vec<String> = Vec::new();
        for step in 0..60 {
            n = n.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let b = [B::Down, B::Right, B::Up, B::Left, B::South, B::South, B::Down, B::North, B::RightBumper, B::East][(n >> 33) as usize % 10];
            d.push(1, b);
            // (the menu of an original game never has this look)
            if d.menu.world.only.is_some() {
                break;
            }
            if step % 12 == 11 {
                d.wait(0.5);
                out.extend(d.ui.problems().into_iter().map(|p| format!("then on {}: {p}", d.menu.page())));
            }
        }
        out.dedup();
        out
    });
}

/// Laid out and painted again, as after every change. The same page in a skin without anything
/// takes its turns in the same moments: where much else runs both are slow, and then only a page
/// is too slow that takes much longer than that one.
#[test]
fn a_page_takes_less_than_a_millisecond() {
    if SLOW {
        return;
    }
    const ENOUGH: Duration = Duration::from_millis(1);
    let mut slow = Vec::new();
    for kind in kinds("full") {
        let screen = Screen::new(1920.0, 1080.0);
        let mut both = [Desk::new(false, "en", screen, sample::full()), Desk::with(Rc::new(Plain::default()), false, "en", screen, sample::full())];
        both.iter_mut().for_each(|d| d.show(kind));
        let pages = both.each_ref().map(|d| d.menu.shown());
        let mut best = [Duration::MAX; 2];
        for n in 0..300 {
            // (thirty tries may all meet a busy moment)
            if n >= 30 {
                if best[0] < ENOUGH {
                    break;
                }
                std::thread::sleep(Duration::from_millis(2));
            }
            for ((d, page), best) in both.iter_mut().zip(&pages).zip(&mut best) {
                d.ui.set(kind, page.clone());
                d.now += 1.0;
                let t = worked();
                d.ui.tick(d.now);
                d.ui.paint(d.now);
                *best = (worked() - t).min(*best);
            }
        }
        let [own, plain] = best;
        println!("{kind}: {own:.0?}, {plain:.0?} in a skin without anything");
        if own >= ENOUGH.max((plain * 3 / 2).min(ENOUGH * 3)) {
            slow.push(format!("{kind}: {own:.0?}, {plain:.0?} in a skin without anything"));
        }
    }
    assert!(slow.is_empty(), "{slow:?}");
}

/// While somebody turns the settings of a new map all of it is seen.
#[test]
fn a_new_map_stays_in_sight() {
    let mut wrong = Vec::new();
    for (w, h) in [(1600.0, 900.0), (1920.0, 1080.0), (2560.0, 1440.0)] {
        for language in ["en", "de"] {
            let mut d = Desk::new(false, language, Screen::new(w, h), sample::maps_world());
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
