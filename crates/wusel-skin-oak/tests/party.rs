// SPDX-License-Identifier: GPL-3.0-or-later
//! Who plays together, on the start page and on the page about them: one to
//! twelve people at this screen, none to thirty machines elsewhere, with names
//! of one letter and of twenty, in all languages and on every screen.

#[path = "../../wusel-ui/examples/pages/app.rs"]
#[allow(dead_code)]
mod app;
#[path = "../examples/pictures/desk.rs"]
#[allow(dead_code)]
mod desk;
#[path = "../examples/pictures/real.rs"]
#[allow(dead_code)]
mod real;
#[path = "../../wusel-ui/examples/pages/words.rs"]
#[allow(dead_code)]
mod words;

use desk::screens;
use real::Desk;
use wusel_input::device::PadButton as B;
use wusel_menu::sample::{self, PARTIES};
use wusel_ui::{node::id, screen::Screen};

const LANGUAGES: [&str; 6] = ["en", "de", "fr", "es", "ru", "zh-Hans"];

/// One letter, or twenty.
fn name(n: usize, long: bool) -> String {
    let c = char::from(b'A' + (n % 26) as u8);
    if long { format!("{c}ntoinette Winterberg") } else { c.to_string() }
}

/// One thread per size.
fn everybody(languages: &[&str], check: impl Fn(&mut Desk, &str) -> Vec<String> + Sync) {
    let wrong: Vec<String> = std::thread::scope(|s| {
        let check = &check;
        let one = |(size, screen): (&'static str, Screen)| {
            s.spawn(move || {
                let mut out = Vec::new();
                for language in languages {
                    for (here, houses, long) in PARTIES.0.iter().flat_map(|p| PARTIES.1.iter().flat_map(move |h| [(*p, *h, false), (*p, *h, true)])) {
                        let mut d = Desk::new(None, language, screen, sample::party(here, houses, |n| name(n, long)));
                        for kind in ["start", "people"] {
                            d.show(kind);
                            let of = if long { "long names" } else { "short names" };
                            out.extend(check(&mut d, kind).into_iter().map(|p| format!("{kind} {size} {language}, {here} here, {houses} elsewhere, {of}: {p}")));
                        }
                    }
                }
                out
            })
        };
        let all: Vec<_> = screens().into_iter().map(one).collect();
        all.into_iter().flat_map(|t| t.join().unwrap()).collect()
    });
    assert!(wrong.is_empty(), "{} mistakes:\n{}", wrong.len(), wrong.iter().take(if std::env::var_os("ALL").is_some() { usize::MAX } else { 60 }).cloned().collect::<Vec<_>>().join("\n"));
}

#[test]
fn nothing_is_cut_whoever_is_there() {
    everybody(&LANGUAGES, |d, _| d.ui.problems());
}

#[test]
fn everything_can_be_reached() {
    everybody(&["de"], |d, _| d.ui.unreachable(0).into_iter().map(|(a, b)| format!("no way from {a:?} to {b:?}")).collect());
}

/// The area has its size: the ways into a game stay where they are, whoever
/// comes.
#[test]
fn nobody_pushes_anything_aside() {
    for (size, screen) in screens() {
        let at = |here: usize, houses: u32| {
            let mut d = Desk::new(None, "en", screen, sample::party(here, houses, |n| name(n, true)));
            d.show("start");
            (d.ui.rect(id("campaigns")), d.ui.rect(id("people")))
        };
        let (ways, area) = at(1, 0);
        assert!(ways.is_some() && area.is_some(), "{size}");
        for (here, houses) in [(4, 0), (5, 0), (12, 30), (1, 1)] {
            assert_eq!(at(here, houses), (ways, area), "{size}, {here} here, {houses} elsewhere");
        }
    }
}

/// A press on the area opens the page with everybody.
#[test]
fn one_press_opens_the_page_about_them() {
    for (size, screen) in screens() {
        let mut d = Desk::new(None, "de", screen, sample::party(5, 3, |n| name(n, false)));
        d.plug_pad(1);
        d.show("start");
        d.ui.focus(0, id("people"), 0);
        d.wait(0.2);
        d.push(1, B::South);
        d.wait(1.0);
        assert_eq!(d.menu.page(), "people", "{size}");
    }
}
