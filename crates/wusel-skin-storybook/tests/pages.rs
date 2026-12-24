// SPDX-License-Identifier: GPL-3.0-or-later
//! The toolkit's example pages in this skin, on every screen, checked by what
//! the toolkit knows about them.

#[path = "../../wusel-ui/examples/pages/app.rs"]
#[allow(dead_code)]
mod app;
#[path = "../examples/pictures/desk.rs"]
#[allow(dead_code)]
mod desk;
#[path = "../../wusel-ui/examples/pages/words.rs"]
#[allow(dead_code)]
mod words;

use desk::{Desk, Worn, screens};
use std::{
    rc::Rc,
    time::{Duration, Instant},
};
use wusel_input::device::PadButton as B;
use wusel_skin_storybook::{
    Storybook,
    land::{Ground, Look, relief},
};
use wusel_ui::{
    node::id,
    page::{Body, Item, Items, Page, Part, Rank},
    screen::Screen,
    skin::{Plain, Skin},
};

/// Built without optimization: it is slow then, and the tests make allowances for it.
const SLOW: bool = cfg!(debug_assertions) && option_env!("WUSEL_OPTIMISED").is_none();

/// The real pages of the menu are tried in every language and size (`menu.rs`); of the example pages
/// the longest words, other letters and the narrowest screens are enough. `WUSEL_DEEP=1`: all.
fn deep() -> bool {
    std::env::var_os("WUSEL_DEEP").is_some()
}

fn languages() -> &'static [&'static str] {
    if deep() { &["de", "en", "ru", "zh-Hans"] } else { &["de", "zh-Hans"] }
}

fn sizes() -> Vec<(&'static str, Screen)> {
    let mut all = screens();
    all.retain(|s| deep() || ["deck", "phone", "square", "largest-text"].contains(&s.0));
    all
}

fn desk(language: &str, screen: Screen) -> Desk {
    Desk::new(Worn::blind(screen.unit()), language, screen)
}

/// One size per thread: every page and language.
fn everywhere(check: impl Fn(&str, &str, Screen) -> Vec<String> + Sync) {
    let wrong: Vec<String> = std::thread::scope(|s| {
        let check = &check;
        let all: Vec<_> = sizes()
            .into_iter()
            .map(|(name, screen)| {
                s.spawn(move || {
                    let mut out = Vec::new();
                    for language in languages() {
                        for kind in app::KINDS {
                            out.extend(check(language, kind, screen).into_iter().map(|p| format!("{kind} {name} {language}: {p}")));
                        }
                    }
                    out
                })
            })
            .collect();
        all.into_iter().flat_map(|t| t.join().unwrap()).collect()
    });
    assert!(wrong.is_empty(), "{} mistakes:\n{}", wrong.len(), wrong.iter().take(60).cloned().collect::<Vec<_>>().join("\n"));
}

#[test]
fn nothing_is_cut_or_covered_and_a_stick_gets_everywhere() {
    everywhere(|language, kind, screen| {
        let mut d = desk(language, screen);
        d.plug_pad(1, 0x045e, 0x0b13);
        d.show(kind);
        let mut out = d.ui.problems();
        if d.ui.rect(id("all of it")).is_some() {
            out.push("higher than the screen".into());
        }
        out.extend(d.ui.unreachable(0).into_iter().map(|(a, b)| format!("no way from {a:?} to {b:?}")));
        d.push(1, B::Down);
        d.wait(0.5);
        out.extend(d.ui.problems());
        for t in d.ui.texts() {
            let least = 18.0 * (screen.h / 720.0).min(screen.w / 1280.0).max(1.0);
            if t.size + 0.5 < least {
                out.push(format!("small text: {:?} {}", t.text, t.size));
            }
        }
        out
    });
}

/// The help of every option, in every part of the settings.
#[test]
fn every_help_fits() {
    everywhere(|language, kind, screen| {
        let mut out = Vec::new();
        if kind != "options" {
            return out;
        }
        for tab in 0..7 {
            let mut d = desk(language, screen);
            d.plug_pad(1, 0x045e, 0x0b13);
            d.app.tab = tab;
            d.show(kind);
            d.push(1, B::Down);
            let page = d.app.page(kind);
            let Some(Body::Options(all)) = page.part("main") else { continue };
            for e in all.iter().filter(|e| !e.off) {
                d.ui.focus(0, e.id, 0);
                d.wait(0.2);
                d.now += 1.0;
                d.wait(0.05);
                out.extend(d.ui.problems());
                if !d.ui.explained(&e.help) {
                    out.push(format!("no help is shown for {}", e.name));
                }
            }
        }
        out.dedup();
        out
    });
}

/// Every numbers of people that can sit at one screen.
#[test]
fn up_to_twelve_people() {
    everywhere(|language, kind, screen| {
        let mut out = Vec::new();
        for people in [2, 5, 12] {
            if language != "de" && people != 12 {
                continue;
            }
            let mut d = desk(language, screen);
            (d.input.seats.single, d.input.seats.open) = (false, true);
            (0..people).for_each(|n| d.plug_pad(n, 0x045e, 0x0b13));
            d.frame();
            (0..people).for_each(|n| _ = d.push(n, B::South));
            d.show(kind);
            for n in 0..people {
                (0..n % 5).for_each(|_| _ = d.push(n, B::Down));
            }
            d.wait(0.5);
            out.extend(d.ui.problems().into_iter().map(|p| format!("{people} people: {p}")));
        }
        out
    });
}

/// A page nobody told this skin about looks like the others.
#[test]
fn unknown_pages_have_a_place() {
    everywhere(|language, kind, screen| {
        if (language, kind) != ("de", "maps") {
            return Vec::new();
        }
        let mut d = desk("de", screen);
        let thing = |n: usize| Item { note: "Notiz".into(), ..Item::new(&*format!("thing-{n}"), &format!("Ding Nummer {n}")) };
        let l = Items::new("things", (0..23).map(thing).collect());
        let act = Items::new("doing", vec![Item { rank: Rank::Main, ..Item::new("go", "Los") }]);
        let page = Page {
            kind: "something-new".into(),
            parts: vec![Part { slot: "strange", body: Body::Items(l) }, Part { slot: "act", body: Body::Items(act) }],
            ..d.app.page("maps")
        };
        d.ui.open(page);
        d.wait(1.0);
        let mut out = d.ui.problems();
        for what in ["Los", "Ding Nummer 0"] {
            if !d.ui.texts().iter().any(|t| *t.text == *what) {
                out.push(format!("{what} is missing"));
            }
        }
        out
    });
}

/// With reduced motion a page is there at once, and whole.
#[test]
fn nothing_moves_if_nobody_wants_that() {
    let mut d = desk("de", Screen::new(1920.0, 1080.0));
    d.ui.calm = true;
    for kind in app::KINDS.into_iter().filter(|k| *k != "start") {
        let page = d.app.page(kind);
        d.ui.open(page);
        d.frame();
        d.frame();
        let seen = |d: &Desk| d.ui.texts().iter().map(|t| (t.text.clone(), t.at.x, t.at.y)).collect::<Vec<_>>();
        let before = seen(&d);
        d.wait(1.0);
        assert!(!before.is_empty() && before == seen(&d), "{kind}");
    }
}

/// Laid out and painted again, as after every change. What a page brings
/// itself (one has 3000 names) takes its time in every skin: that much more is
/// allowed.
#[test]
fn a_page_takes_less_than_a_millisecond() {
    if SLOW {
        return;
    }
    let time = |skin: Rc<dyn Skin>, kind: &str| {
        let mut d = Desk::new(skin, "en", Screen::new(1920.0, 1080.0));
        d.show(kind);
        let mut best = Duration::MAX;
        for _ in 0..60 {
            let page = d.app.page(kind);
            d.ui.set(id(kind), page);
            d.now += 1.0;
            let t = Instant::now();
            d.ui.tick(d.now);
            d.ui.paint(d.now);
            best = best.min(t.elapsed());
        }
        best
    };
    for kind in app::KINDS {
        let (plain, best) = (time(Rc::new(Plain::default()), kind), time(Worn::blind(1.0), kind));
        println!("{kind}: {best:.0?}, {plain:.0?} in a skin without anything");
        assert!(best < Duration::from_millis(1).max(plain * 3 / 2), "{kind}: {best:?}");
    }
}

/// Putting the skin on.
#[test]
#[ignore = "a measurement: --release, on a machine with nothing else to do"]
fn loading_is_quick() {
    let best = (0..4)
        .map(|_| {
            let t = Instant::now();
            let s = Storybook::new(1.0);
            let (n, bytes) = (s.pictures(), s.fonts().len());
            println!("{} pictures, {:.1} MB, {bytes} fonts: {:.0?}", n.len(), n.iter().map(|p| p.1.rgba.len()).sum::<usize>() as f32 / 1e6, t.elapsed());
            t.elapsed()
        })
        .min();
    assert!(best < Some(Duration::from_millis(300)), "{best:?}");
}

/// A map of 256 x 256 places as a paper picture, on one thread.
#[test]
#[ignore = "a measurement: --release, on a machine with nothing else to do"]
fn a_map_is_cut_quickly() {
    let n = 256usize;
    let (mut height, mut soil) = (vec![0u8; n * n], vec![0u8; n * n]);
    for i in 0..n * n {
        let (x, y) = ((i % n) as f32 / n as f32, (i / n) as f32 / n as f32);
        let z = 0.45 + 0.3 * (x * 17.0 + (y * 9.0).sin()).sin() + 0.3 * (y * 13.0 + (x * 21.0).cos()).cos();
        height[i] = (z.clamp(0.0, 1.0) * 255.0) as u8;
        // every kind of ground there is
        soil[i] = if z < 0.2 { 0 } else { 3 + ((x * 6.0) as u8 + (y * 5.0) as u8 * 2) % 12 };
    }
    let ground = Ground::new(n, n, &height, &soil).unwrap();
    for (w, h) in [(256, 256), (512, 400), (900, 700)] {
        let cut = || {
            let t = Instant::now();
            let r = relief(&ground, &Look::new(w, h));
            assert_eq!(r.image.rgba.len(), w * h * 4);
            t.elapsed()
        };
        let best = (0..6).map(|_| cut()).min().unwrap();
        println!("{w}x{h}: {best:.1?}");
        assert!(w > 256 || best < Duration::from_millis(50), "{best:?}");
    }
}

/// Every picture the pages ask for exists, and none is empty.
#[test]
fn all_pictures_are_there() {
    let s = Storybook::new(1.0);
    let made = s.pictures();
    for (name, i) in &made {
        assert_eq!(i.rgba.len(), (i.w * i.h * 4) as usize, "{name}");
        assert!(i.rgba.chunks(4).any(|p| p[3] > 0), "{name} is empty");
    }
    let have: Vec<_> = made.iter().map(|m| id(&m.0)).collect();
    let mut asked = Vec::new();
    for line in include_str!("../src/storybook.theme").lines() {
        let line = line.split('#').next().unwrap_or("");
        asked.extend(line.split(|c: char| !(c.is_alphanumeric() || c == '.' || c == '-')).filter(|w| w.starts_with("book.") && !w.ends_with("sign")));
    }
    assert!(asked.len() > 20);
    for a in asked {
        assert!(have.contains(&id(a)), "{a} is missing");
    }
}
