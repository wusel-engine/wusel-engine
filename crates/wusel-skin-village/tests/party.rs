// SPDX-License-Identifier: GPL-3.0-or-later
//! The meeting place of the village: from one person alone to twelve at this
//! screen and thirty other machines, with short and long names, in every
//! language and size, on the start page and on the page `people`.

mod desk;

use desk::{Desk, screens};
use wusel_input::device::PadButton as B;
use wusel_menu::{sample, usual, world::World};
use wusel_ui::{node::id, screen::Screen};

const LANGUAGES: [&str; 6] = ["en", "de", "es", "fr", "ru", "zh-Hans"];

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

/// One thread per size; the pages stay open while people come and go.
fn everywhere(languages: &[&str], page: &str, check: impl Fn(&mut Desk) -> Vec<String> + Sync) {
    let wrong: Vec<String> = std::thread::scope(|s| {
        let check = &check;
        let one = |(size, screen): (&'static str, Screen)| {
            s.spawn(move || {
                let mut out = Vec::new();
                for language in languages {
                    let mut d = Desk::new(false, language, screen, sample::party(1, 0, short));
                    d.plug_pad(1);
                    d.show(page);
                    for (who, world) in worlds() {
                        d.menu.world = world;
                        d.menu.refresh(&mut d.ui);
                        d.wait(0.4);
                        let found = check(&mut d);
                        out.extend(found.into_iter().map(|p| format!("{} {size} {language}, {who}: {p}", d.menu.page())));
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
fn the_meeting_place_is_whole() {
    everywhere(&LANGUAGES, "start", whole);
}

#[test]
fn the_page_with_everybody_is_whole() {
    everywhere(&LANGUAGES, "people", whole);
}

#[test]
fn everything_can_be_reached() {
    for page in ["start", "people"] {
        everywhere(&["de"], page, |d| {
            d.ui.unreachable(0).into_iter().map(|(a, b)| format!("no way from {} to {}", d.menu.name_of(a), d.menu.name_of(b))).collect()
        });
    }
}

/// Whoever comes or goes: nothing else on the start page moves, and one press
/// opens the page with everybody.
#[test]
fn the_meeting_place_never_grows() {
    for (size, screen) in screens() {
        let mut d = Desk::new(false, "en", screen, sample::party(1, 0, short));
        d.wait(1.0);
        let named = ["people", "campaigns", "free", "options"];
        let first = named.map(|n| d.ui.rect(id(n)));
        assert!(first[0].is_some(), "{size}: no meeting place");
        for (who, world) in worlds() {
            d.menu.world = world;
            d.menu.refresh(&mut d.ui);
            d.wait(0.4);
            assert_eq!(named.map(|n| d.ui.rect(id(n))), first, "{size}, {who}");
        }
        d.click("people");
        assert_eq!(d.menu.page(), "people", "{size}");
    }
}

/// Twelve people, each with a controller of their own, all on the same board:
/// a large one and the smallest.
#[test]
fn twelve_people_on_one_board() {
    for (size, screen) in screens() {
        let mut d = Desk::new(false, "en", screen, sample::party(12, 3, short));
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
        for board in ["options", "campaigns", "quit"] {
            if d.ui.rect(id(board)).is_none() {
                continue;
            }
            for seat in 0..12 {
                d.ui.focus(seat, board, 0);
            }
            d.wait(1.0);
            let on = (0..12).filter(|s| d.ui.focused(*s).is_some_and(|f| f.id == id(board))).count();
            assert_eq!(on, 12, "{size} {board}");
            assert!(d.ui.problems().is_empty(), "{size} {board}: {:?}", d.ui.problems());
        }
    }
}
