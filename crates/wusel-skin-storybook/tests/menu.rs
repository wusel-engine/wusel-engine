// SPDX-License-Identifier: GPL-3.0-or-later
//! All pages of the menu in this skin, with a lot of data, with nearly none,
//! and in a room with guests, on every screen: nothing is cut or forgotten,
//! everything can be reached.

use crate::{desk, real, worked::worked};
use desk::{screens, small_phones};
use real::Desk;
use std::{
    rc::Rc,
    time::Duration,
};
use wusel_input::device::PadButton as B;
use wusel_menu::{KINDS, sample, usual, world::World};
use wusel_ui::{node::id, page::Body, screen::Screen, skin::Plain};

/// Built without optimization: it is slow then, and the tests make allowances for it.
const SLOW: bool = cfg!(debug_assertions) && option_env!("WUSEL_OPTIMISED").is_none();

const WORLDS: [(&str, fn() -> World); 4] = [("full", sample::full), ("empty", sample::empty), ("room", sample::room_world), ("crowd", sample::crowd_world)];
const LANGUAGES: [&str; 4] = ["en", "de", "ru", "zh-Hans"];

fn kinds(world: &str) -> Vec<&'static str> {
    let some = |k: &&str| match world {
        "room" => ["free", "people"].contains(k),
        "crowd" => ["free", "repeat", "result"].contains(k),
        _ => *k != "mind",
    };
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
                        let mut d = Desk::new(None, language, screen, make());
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

#[test]
fn nothing_is_cut_with_a_hundred_players() {
    everywhere(&["crowd"], &LANGUAGES, all_of_it);
}

/// The landmark above the name of a campaign is a part of its button, and what a phone has
/// behind a button says its whole name if there is room for it.
#[test]
fn a_landmark_opens_its_campaign() {
    let phones: Vec<_> = screens().into_iter().chain(small_phones()).filter(|(n, _)| ["phone", "phone-low", "desktop"].contains(n)).collect();
    assert_eq!(phones.len(), 3);
    for (size, screen) in phones {
        let mut d = Desk::new(None, "en", screen, sample::full());
        d.show("campaigns");
        d.wait(0.5);
        for part in ["behind:story", "behind:preset"] {
            let Some(at) = d.ui.rect(id(part)) else { continue };
            let cut = d.ui.texts().iter().find(|t| at.contains(t.at.x, t.at.y) && t.text.ends_with('…'));
            assert!(cut.is_none(), "{size}: {:?}", cut.map(|t| t.text.clone()));
        }
        let name = d.ui.rect(id("campaign:s4:dark")).expect("on the page");
        d.click_at((name.center().0, name.y - 40.0 * screen.unit()));
        d.wait(0.5);
        assert_eq!(d.menu.page(), "campaign", "{size}");
    }
}

/// A phone without a controller does not keep a place for the buttons of one, and says what the
/// campaigns are called, however large its letters are.
#[test]
fn a_small_phone_names_the_campaigns() {
    for (size, screen) in small_phones() {
        let mut d = Desk::new(None, "en", screen, sample::full());
        d.show("campaigns");
        d.wait(0.5);
        let page = d.menu.shown();
        let Some(Body::Items(l)) = page.part("main") else { panic!("{size}: no campaigns") };
        let places = d.ui.places();
        let seen: Vec<_> = l.items.iter().filter_map(|i| Some((i, places.iter().find(|p| p.0 == i.id)?.1))).collect();
        assert!(!seen.is_empty(), "{size}: the first campaign is not there");
        for (n, (i, at)) in seen.into_iter().enumerate() {
            let texts: Vec<_> = d.ui.texts().iter().filter(|t| at.contains(t.at.x + 1.0, t.at.y + 1.0)).map(|t| t.text.to_string()).collect();
            let cut = texts.iter().find(|t| t.strip_suffix('…').is_some_and(|t| i.name.contains(t)));
            assert!(cut.is_none(), "{size}: {cut:?} for {:?}", i.name);
            // (the edge of the list may hide a line of the others)
            assert!(n > 0 || i.name.split(' ').all(|w| texts.iter().any(|t| t.contains(w))), "{size}: {texts:?} for {:?}", i.name);
        }
    }
}

/// Missions with places on a map: their names do not lie on each other, however small it is.
#[test]
fn the_places_of_missions_can_be_read() {
    for (size, screen) in screens().into_iter().chain(small_phones()) {
        for language in LANGUAGES {
            let mut d = Desk::new(None, language, screen, sample::full());
            d.menu.open_campaign(&mut d.ui, "s2:world");
            d.wait(0.5);
            let wrong = whole(&mut d);
            assert!(wrong.is_empty(), "{size} {language}: {wrong:?}");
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
