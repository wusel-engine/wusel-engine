// SPDX-License-Identifier: GPL-3.0-or-later

//! Everybody who plays together, on the start page and on the page `people`:
//! from one person alone to twelve at this screen and thirty other machines,
//! with short and long names, in every look, language and size.

use crate::{desk, looks};
use desk::{Desk, screens};
use looks::{LANGUAGES, LOOKS, wear};
use std::collections::BTreeMap;
use wusel_input::device::PadButton as B;
use wusel_menu::{sample, usual, world::World};
use wusel_ui::{geom::Rect, node::id, page::Body, screen::Screen, ui::What};

fn short(n: usize) -> String {
    char::from(b'A' + (n % 26) as u8).into()
}

/// Of twenty letters.
fn long(n: usize) -> String {
    format!("{}ntoinette Wintersber", short(n))
}

fn worlds() -> Vec<(String, World)> {
    let mut all = Vec::new();
    for here in sample::PARTIES.0 {
        for houses in sample::PARTIES.1 {
            all.push((format!("{here} here, {houses} machines"), sample::party(here, houses, short)));
            all.push((format!("{here} here, {houses} machines, long names"), sample::party(here, houses, long)));
        }
    }
    all
}

fn all_screens() -> Vec<(&'static str, Screen)> {
    let mut all = screens();
    all.push(("wide", Screen::new(2560.0, 1080.0)));
    all.push(("wqhd", Screen::new(2560.0, 1440.0).at_desk(1.0)));
    all.push(("uhd", Screen::new(3840.0, 2160.0).at_desk(1.0)));
    all.push(("tablet", Screen::new(2560.0, 1600.0).touched(10.4)));
    all
}

/// One thread per size; the pages stay open while people come and go.
fn everywhere(looks: &[&str], languages: &[&str], page: &str, check: impl Fn(&mut Desk) -> Vec<String> + Sync) {
    let wrong: Vec<String> = std::thread::scope(|s| {
        let check = &check;
        let one = |(size, screen): (&'static str, Screen)| {
            s.spawn(move || {
                let mut out = Vec::new();
                for look in looks {
                    for language in languages {
                        let mut d = Desk::new(if *look == "paper" { look } else { "night" }, "en", screen, sample::party(1, 0, short));
                        wear(&mut d, look, language);
                        d.plug_pad(1);
                        d.show(page);
                        for (who, world) in worlds() {
                            d.menu.world = world;
                            d.menu.refresh(&mut d.ui);
                            d.wait(0.4);
                            out.extend(check(&mut d).into_iter().map(|p| format!("{look} {size} {language}, {who}: {p}")));
                        }
                    }
                }
                out
            })
        };
        let all: Vec<_> = all_screens().into_iter().map(one).collect();
        all.into_iter().flat_map(|t| t.join().unwrap()).collect()
    });
    // one of each kind for every look and size, and how many like it
    let mut kinds: BTreeMap<String, (usize, &String)> = BTreeMap::new();
    for w in &wrong {
        let (at, what) = w.split_once(": ").unwrap_or((w, ""));
        let place: Vec<&str> = at.split(' ').take(2).collect();
        let kind: Vec<&str> = what.split(' ').take(3).collect();
        kinds.entry(format!("{} {}", place.join(" "), kind.join(" "))).or_insert((0, w)).0 += 1;
    }
    let lines: Vec<String> = kinds.values().map(|(n, w)| format!("{n} x {w}")).collect();
    assert!(wrong.is_empty(), "{} mistakes:\n{}", wrong.len(), lines[..lines.len().min(80)].join("\n"));
}

fn whole(d: &mut Desk) -> Vec<String> {
    let mut out = d.ui.problems();
    let all = d.menu.shown();
    match d.skin.arrange(&all, &d.ui.room()) {
        Some(n) => out.extend(usual::forgotten(&all, &n).into_iter().map(|s| format!("forgets {s}"))),
        None => out.push("not arranged".into()),
    }
    out
}

#[test]
fn the_start_page_is_whole() {
    everywhere(&LOOKS, &LANGUAGES, "start", whole);
}

#[test]
fn the_page_with_everybody_is_whole() {
    everywhere(&LOOKS[..2], &LANGUAGES, "people", whole);
}

#[test]
fn the_page_with_everybody_is_whole_in_our_looks() {
    everywhere(&LOOKS[2..], &LANGUAGES, "people", whole);
}

#[test]
fn everything_can_be_reached() {
    for page in ["start", "people"] {
        everywhere(&LOOKS, &["de"], page, |d| {
            d.ui.unreachable(0).into_iter().map(|(a, b)| format!("no way from {} to {}", d.menu.name_of(a), d.menu.name_of(b))).collect()
        });
    }
}

/// Whoever comes or goes: nothing else on the start page moves, neither for somebody alone, who has
/// only a button with the own name (a longer one may take more room, but nobody's name changes while
/// they look at it), nor for any number of others; and one press opens the page with
/// everybody. (Where a low screen has room for a few stones only, the button of somebody alone is
/// behind the dots, with everything else that is seldom needed.)
#[test]
fn the_area_never_grows() {
    for look in LOOKS {
        for (size, screen) in all_screens() {
            let mut d = Desk::new(if look == "paper" { look } else { "night" }, "en", screen, sample::party(1, 0, short));
            wear(&mut d, look, "en");
            d.wait(1.0);
            let named = ["people", "campaigns", "free", "options"];
            let mut first = [None; 3];
            for (who, world) in worlds() {
                let alone = world.people.len() < 2 && !world.together();
                let company = if alone { usize::from(who.ends_with("long names")) } else { 2 };
                d.menu.world = world;
                d.menu.refresh(&mut d.ui);
                d.wait(0.4);
                let now = named.map(|n| d.ui.rect(id(n)));
                let dots = alone && look == "stone" && d.ui.rect(wusel_menu::behind("*")).is_some();
                assert!(now[0].is_some() || dots, "{look} {size}, {who}: no area");
                assert_eq!(now, *first[company].get_or_insert(now), "{look} {size}, {who}");
            }
            d.click("people");
            assert_eq!(d.menu.page(), "people", "{look} {size}");
            // the same with a controller
            d.plug_pad(1);
            for _ in 0..3 {
                if d.menu.page() != "start" {
                    d.push(1, B::East);
                    d.wait(0.5);
                }
            }
            d.ui.focus(0, id("people"), 0);
            // the first push only shows where somebody is
            d.push(1, B::Down);
            d.wait(0.2);
            d.ui.focus(0, id("people"), 0);
            d.push(1, B::South);
            d.wait(0.5);
            assert_eq!(d.menu.page(), "people", "{look} {size}: with a controller");
        }
    }
}

/// The page with everybody has them all: a row for each place here, and the others below.
#[test]
fn everybody_has_a_row() {
    let mut d = Desk::new("paper", "en", Screen::new(1920.0, 1080.0), sample::party(5, 3, short));
    d.show("people");
    let rows = |d: &Desk| {
        let page = d.menu.shown();
        let Some(Body::People(p)) = page.part("people") else { panic!("no table") };
        p.rows.iter().map(|r| d.menu.name_of(r.id).to_string()).collect::<Vec<_>>()
    };
    let all = rows(&d);
    // machines with two, three and one
    assert_eq!(all.len(), 12 + (1 + 2) + (1 + 3) + 1, "{all:?}");
    // one press folds the people of a machine away
    d.say("house:2", What::Press);
    assert_eq!(rows(&d).len(), all.len() - 3);
    d.say("house:2", What::Press);
    assert_eq!(rows(&d), all);
}

/// Twelve people, each with a controller of their own, all on the same button: a large one and the
/// smallest.
#[test]
fn twelve_people_on_one_button() {
    for look in LOOKS {
        for (size, screen) in all_screens() {
            let mut d = Desk::new(if look == "paper" { look } else { "night" }, "en", screen, sample::party(12, 3, short));
            wear(&mut d, look, "en");
            (d.input.seats.single, d.input.seats.open) = (false, true);
            for n in 1..=12 {
                d.plug_pad(n);
            }
            d.frame();
            for n in 1..=12 {
                d.push(n, B::South);
            }
            while d.menu.page() != "start" {
                d.push(1, B::East);
                d.wait(0.5);
            }
            // (with very large letters the options are behind a door)
            let large = ["options", "campaigns"].into_iter().find(|n| d.ui.rect(id(n)).is_some()).unwrap();
            for name in [large, "quit"] {
                if d.ui.rect(id(name)).is_none() {
                    continue;
                }
                for seat in 0..12 {
                    d.ui.focus(seat, name, 0);
                    // the first push only shows where somebody is
                    if name == large {
                        d.push(seat as u64 + 1, B::Down);
                    }
                }
                d.wait(1.0);
                let on = (0..12).filter(|s| d.ui.focused(*s).is_some_and(|f| f.id == id(name))).count();
                assert_eq!(on, 12, "{look} {size} {name}");
                assert!(d.ui.problems().is_empty(), "{look} {size} {name}: {:?}", d.ui.problems());
                // the help stands beside their tokens, not over them
                if ["desktop", "phone"].contains(&size) {
                    let (r, k, token) = (d.ui.rect(id(name)).unwrap(), screen.unit(), d.skin.theme().token.clone());
                    let entry = if token.rise >= 0.9 {
                        // both rows stand on its upper edge and stick out a third at the ends
                        let side = 0.5 * token.w * k;
                        Rect::new(r.x - side, r.y - 30.0 * k, r.w + 2.0 * side, r.h + 30.0 * k)
                    } else {
                        r.grow(30.0 * k)
                    };
                    let over: Vec<_> = d.ui.floating().iter().filter(|t| t.at.overlaps(&entry, 0.0)).collect();
                    assert!(over.is_empty(), "{look} {size} {name}: {entry:?} {over:?}");
                }
            }
        }
    }
}
