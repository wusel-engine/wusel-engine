// SPDX-License-Identifier: GPL-3.0-or-later
//! All pages of the menu in this skin, with a lot of data, with nearly none,
//! and in a room with guests, on every screen: nothing is cut or forgotten,
//! everything can be reached.

use crate::{desk, real, worked::worked};
use desk::screens;
use real::Desk;
use std::{
    rc::Rc,
    time::Duration,
};
use wusel_input::device::PadButton as B;
use wusel_match::GameId;
use wusel_menu::{KINDS, sample, usual, world::World};
use wusel_ui::{
    node::{Id, id},
    page::Body,
    screen::Screen,
    skin::Plain,
};

/// Built without optimization: it is slow then, and the tests make allowances for it.
const SLOW: bool = cfg!(debug_assertions) && option_env!("WUSEL_OPTIMISED").is_none();

const WORLDS: [(&str, fn() -> World); 4] =
    [("full", sample::full), ("empty", sample::empty), ("room", sample::room_world), ("crowd", sample::crowd_world)];
const LANGUAGES: [&str; 7] = ["en", "de", "es", "fr", "ru", "zh-Hans", "pl"];

/// Kinds that a world has something to say about.
fn kinds(world: &str) -> Vec<&'static str> {
    let some: &[&str] = match world {
        "room" => &["free", "people", "starts", "repeat", "modes"],
        "crowd" => &["free", "starts", "repeat", "result"],
        _ => &KINDS,
    };
    KINDS.into_iter().filter(|k| *k != "mind" && some.contains(k)).collect()
}

/// One thread per size, one page after the other.
fn everywhere(worlds: &[&str], languages: &[&str], check: impl Fn(&mut Desk, &str) -> Vec<String> + Sync) {
    on_pages(worlds, languages, &KINDS, check);
}

fn on_pages(worlds: &[&str], languages: &[&str], those: &[&str], check: impl Fn(&mut Desk, &str) -> Vec<String> + Sync) {
    let wrong: Vec<String> = std::thread::scope(|s| {
        let check = &check;
        let one = |(size, screen): (&'static str, Screen)| {
            s.spawn(move || {
                let mut out = Vec::new();
                for (world, make) in WORLDS.iter().filter(|w| worlds.contains(&w.0)) {
                    for language in languages {
                        let mut d = Desk::new(None, language, screen, make());
                        d.plug_pad(1);
                        for kind in kinds(world).into_iter().filter(|k| those.contains(k)) {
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
    assert!(wrong.is_empty(), "{} mistakes:\n{}", wrong.len(), wrong.iter().take(60).cloned().collect::<Vec<_>>().join("\n"));
}

/// A page is whole, a stick gets everywhere on it, and every part of it is there or behind a
/// button: it is built once for all of that, which takes longer than looking.
fn all_of_it(d: &mut Desk, kind: &str) -> Vec<String> {
    let mut out = Vec::new();
    let language = d.ui.language.clone();
    if ["de", "zh-Hans"].contains(&language.as_str()) {
        out.extend(d.ui.unreachable(0).into_iter().map(|(a, b)| format!("no way from {a:?} to {b:?}")));
    }
    // (these are the same in all looks, see `wusel_menu::first` and `wusel_menu::before`)
    let all = d.menu.shown();
    if language == "de" && kind != "files" && !wusel_menu::before::is(&all.kind) {
        match d.skin.arrange(&all, &d.ui.room()) {
            Some(n) => out.extend(usual::forgotten(&all, &n).into_iter().map(|s| format!("forgets {s}"))),
            None => out.push("not arranged".into()),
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

#[test]
fn nothing_is_cut_in_a_room() {
    everywhere(&["room"], &LANGUAGES, all_of_it);
}

/// The card of the map has room for the flask and its word below a name of two lines, also where it
/// is a low one because the others talk below it.
#[test]
fn a_game_on_trial_fits_on_the_card_of_the_map() {
    let mut wrong = Vec::new();
    for (size, screen) in screens() {
        for language in LANGUAGES {
            let mut world = sample::room_world();
            let map = &mut world.setup.as_mut().expect("a match").map;
            (map.game, map.name) = (GameId::Wl, "The green island beyond".into());
            let mut d = Desk::new(None, language, screen, world);
            d.show("free");
            let flask = d.menu.shown().parts.iter().any(|p| p.slot == "map" && matches!(&p.body, Body::Items(l) if l.items.iter().any(|i| i.sign.is_some())));
            assert!(flask, "{size} {language}: no flask at the map");
            wrong.extend(d.ui.problems().into_iter().map(|p| format!("{size} {language}: {p}")));
        }
    }
    assert!(wrong.is_empty(), "{} mistakes:\n{}", wrong.len(), wrong.join("\n"));
}

/// So many people at this screen and so many other machines, with names of one letter and of
/// twenty: all of them have a place on the start page, and nothing else moves for that. (The tests
/// of `wusel-menu` try more of them.)
#[test]
fn everybody_has_a_place() {
    let short = |n: usize| char::from(b'A' + (n % 26) as u8).to_string();
    let wrong: Vec<String> = std::thread::scope(|s| {
        let one = |(size, screen): (&'static str, Screen)| {
            s.spawn(move || {
                let mut out = Vec::new();
                for language in ["de", "ru"] {
                    let mut d = Desk::new(None, language, screen, sample::full());
                    let mut stones = None;
                    for (long, here, houses) in [(false, 1, 0), (true, 4, 0), (true, 4, 3), (false, 5, 1), (true, 8, 30), (false, 12, 30), (true, 12, 3)] {
                        let name = |n: usize| if long { format!("{}ntoinette Wintersber", short(n)) } else { short(n) };
                        let party = sample::party(here, houses, name);
                        let w = &mut d.menu.world;
                        (w.people, w.setup, w.lobby, w.machine, w.can.people) = (party.people, party.setup, party.lobby, party.machine, 12);
                        d.show("start");
                        d.menu.refresh(&mut d.ui);
                        d.wait(0.4);
                        let at = format!("{size} {language}, {here} here, {houses} machines{}", if long { ", long names" } else { "" });
                        out.extend(whole(&mut d).into_iter().map(|p| format!("{at}: {p}")));
                        // (somebody alone has no cloth at all)
                        if here == 1 && houses == 0 {
                            continue;
                        }
                        // the stones stay where they are, and the place of the cloths, too
                        // (a list has the names behind a button)
                        let place = |n: &str| d.ui.rect(id(n)).unwrap_or_default();
                        let (p, o) = (place("people"), place("options"));
                        let now = [p.x, p.y, p.w, p.h, o.x, o.y, o.w, o.h].map(f32::round);
                        if *stones.get_or_insert(now) != now {
                            out.push(format!("{at}: the page has moved"));
                        }
                    }
                }
                out
            })
        };
        let all: Vec<_> = screens().into_iter().map(one).collect();
        all.into_iter().flat_map(|t| t.join().unwrap()).collect()
    });
    assert!(wrong.is_empty(), "{} mistakes:\n{}", wrong.len(), wrong.iter().take(60).cloned().collect::<Vec<_>>().join("\n"));
}

/// Nobody has to look for an answer or a switch on the first page they see.
#[test]
fn the_first_question_is_seen_whole() {
    on_pages(&["full"], &LANGUAGES, &["welcome"], |d, _| {
        let page = d.menu.shown();
        let mut all: Vec<Id> = vec![id("ok")];
        for p in &page.parts {
            if let Body::Options(o) = &p.body {
                all.extend(o.iter().map(|e| e.id));
            }
        }
        assert!(all.len() > 1, "there are switches");
        // (one of the switches is locked here, so not by what can be pressed)
        let high = d.ui.screen().h;
        let whole = |i: &Id| d.ui.rect(*i).is_some_and(|r| r.y >= 0.0 && r.bottom() <= high);
        all.into_iter().filter(|i| !whole(i)).map(|i| format!("{i:?} is not in sight")).collect()
    });
}

/// Whose values they are is asked above them, not behind a button at the end.
#[test]
fn the_tribe_stands_above_its_values() {
    for language in LANGUAGES {
        let mut d = Desk::new(None, language, Screen::new(1920.0, 1080.0), sample::full());
        d.show("numbers");
        let first = id("subject:building:BUILDING_0");
        let list = d.ui.places().into_iter().find(|p| p.0 == first).expect("the list").1.y;
        // (long words leave no room for the preset, which has a button then)
        for name in ["tribe", "filter:show"].into_iter().chain((language == "en").then_some("preset")) {
            let r = d.ui.rect(id(name)).unwrap_or_else(|| panic!("{language}: {name} is not on the page"));
            assert!(r.bottom() <= list + 2.0, "{language}: {name} at {r:?}, the list begins at {list}");
        }
    }
}

/// The first push of a stick shows the gate, also where the games were only
/// found while the page was there; the next goes to its neighbour.
#[test]
fn people_begin_at_the_gate() {
    let screen = Screen::new(1920.0, 1080.0);
    for (make, gate, right) in [(sample::full as fn() -> World, "continue", "campaigns"), (sample::empty, "files", "campaigns")] {
        let mut d = Desk::new(None, "en", screen, make());
        d.plug_pad(1);
        d.wait(0.5);
        for (button, name) in [(B::Right, gate), (B::Right, right), (B::Left, gate)] {
            d.push(1, button);
            d.wait(0.3);
            assert_eq!(d.ui.focused(0).map(|s| s.id), Some(id(name)), "{button:?}");
        }
        if gate == "files" {
            // now they are there
            d.menu.world.games = sample::full().games;
            d.menu.refresh(&mut d.ui);
            d.wait(0.3);
            assert_eq!(d.ui.focused(0).map(|s| s.id), Some(id("free")), "the games are found");
        }
    }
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
        let mut both = [Desk::new(None, "en", screen, sample::full()), Desk::new(Some(Rc::new(Plain::default())), "en", screen, sample::full())];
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
            let mut d = Desk::new(None, language, Screen::new(w, h), sample::maps_world());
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
