//! The toolkit's example pages in this skin, in every language and size,
//! checked by what the toolkit itself knows about them.

#[path = "../../wusel-ui/examples/pages/app.rs"]
#[allow(dead_code)]
mod app;
#[path = "../../wusel-ui/examples/pages/desk.rs"]
#[allow(dead_code)]
mod desk;
#[path = "../../wusel-ui/examples/pages/paper.rs"]
#[allow(dead_code)]
mod paper;
#[path = "../../wusel-ui/examples/pages/pictures.rs"]
#[allow(dead_code)]
mod pictures;
#[path = "../../wusel-ui/examples/pages/words.rs"]
#[allow(dead_code)]
mod words;

use app::KINDS;
use desk::Desk;
use std::{collections::HashSet, rc::Rc, time::Instant};
use wusel_input::{device::PadButton as B, key::Key};
use wusel_skin_toybox::Toybox;
use wusel_ui::{
    draw::{Cmd, List},
    node::{Sign, id},
    page::*,
    screen::Screen,
    skin::Skin,
};

/// Built without optimization: it is slow then, and the tests make allowances for it.
const SLOW: bool = cfg!(debug_assertions) && option_env!("WUSEL_OPTIMISED").is_none();

thread_local! {
    /// Tiny pictures: nobody looks at them here.
    static SKIN: Rc<Toybox> = Rc::new(Toybox::new("Wusel Engine", 0.06));
}

fn sizes() -> Vec<(&'static str, Screen)> {
    let mut all = desk::screens();
    all.push(("wqhd", Screen::new(2560.0, 1440.0)));
    all.push(("uhd", Screen::new(3840.0, 2160.0)));
    all
}

fn hd() -> Screen {
    Screen::new(1920.0, 1080.0)
}

fn desk(language: &str, screen: Screen) -> Desk {
    let mut d = Desk::new("paper", language, screen);
    d.ui.wear(SKIN.with(|s| s.clone()));
    d
}

/// The real pages of the menu are tried in every language and size (`menu.rs`); of the example pages
/// the longest words, other letters and the narrowest screens are enough. `WUSEL_DEEP=1`: all.
fn languages_and_sizes() -> (&'static [&'static str], Vec<(&'static str, Screen)>) {
    let mut all = sizes();
    if std::env::var_os("WUSEL_DEEP").is_some() {
        return (&words::LANGUAGES, all);
    }
    all.retain(|s| ["deck", "phone", "square", "largest-text"].contains(&s.0));
    (&["de", "zh-Hans"], all)
}

/// One size per thread: every page and language.
fn everywhere(check: impl Fn(&str, &str, Screen) -> Vec<String> + Sync) {
    let (languages, sizes) = languages_and_sizes();
    let wrong: Vec<String> = std::thread::scope(|s| {
        let check = &check;
        let work = |(name, screen): (&'static str, Screen)| {
            s.spawn(move || {
                let mut out = Vec::new();
                for language in languages {
                    for kind in KINDS {
                        let found = check(language, kind, screen);
                        out.extend(found.into_iter().map(|p| format!("{kind} {name} {language}: {p}")));
                    }
                }
                out
            })
        };
        let all: Vec<_> = sizes.into_iter().map(work).collect();
        all.into_iter().flat_map(|t| t.join().unwrap()).collect()
    });
    assert!(wrong.is_empty(), "{} mistakes:\n{}", wrong.len(), wrong.iter().take(40).cloned().collect::<Vec<_>>().join("\n"));
}

/// No text is cut or on top of another, nothing sticks out, everything is
/// large enough, with and without button pictures, and a stick gets everywhere.
#[test]
fn nothing_is_cut_or_covered() {
    everywhere(|language, kind, screen| {
        let mut d = desk(language, screen);
        d.plug_pad(1, 0x045e, 0x0b13);
        d.show(kind);
        let mut out = d.ui.problems();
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
        if kind == "options" {
            d.push(1, B::North);
            d.wait(0.3);
            out.extend(d.ui.problems().into_iter().map(|p| format!("dialog: {p}")));
            d.push(1, B::East);
            // the field to search in may be behind a button
            let there = d.ui.rect(id("search")).is_some();
            d.push(1, B::LeftStick);
            d.wait(0.3);
            assert_eq!(d.ui.is_open(id("keyboard").at(0)), there, "{language} {screen:?}");
            out.extend(d.ui.problems().into_iter().map(|p| format!("keyboard: {p}")));
        }
        out.dedup();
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
                // or next to it, after a while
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

/// Button pictures come and go with the device; nothing moves, only the piece
/// somebody is at rises a little.
#[test]
fn hints_do_not_move_anything() {
    everywhere(|language, kind, screen| {
        if language != "de" {
            return Vec::new();
        }
        let mut d = desk(language, screen);
        d.plug_pad(1, 0x045e, 0x0b13);
        d.show(kind);
        let places = |d: &Desk| d.ui.texts().iter().map(|t| (t.text.clone(), t.at)).collect::<Vec<_>>();
        let up = 6.0 * screen.unit();
        let before = places(&d);
        // the first push only shows where they are
        d.push(1, B::Down);
        d.wait(0.3);
        let with = places(&d);
        let same = |a: f32, b: f32, by: f32| (a - b).abs() <= by;
        let stays = |b: &(_, wusel_ui::geom::Rect)| with.iter().any(|w| w.0 == b.0 && same(w.1.x, b.1.x, 0.5) && same(w.1.y, b.1.y, up));
        before.iter().filter(|b| !stays(b)).map(|b| format!("moved: {b:?}")).collect()
    });
}

/// The languages of Europe are in the skin's own letters; Chinese comes from
/// the toolkit's.
#[test]
fn no_letter_is_missing() {
    for font in [&include_bytes!("../assets/Rubik-Bold.ttf")[..], include_bytes!("../assets/Rubik-Black.ttf")] {
        let f = ttf_parser::Face::parse(font, 0).unwrap();
        let all = "ABCxyz\u{c4}\u{d6}\u{dc}\u{df}\u{e4}\u{f6}\u{fc}\u{e9}\u{e8}\u{ea}\u{f1}\u{e7}\u{f8}\u{142}\u{151}\u{159}\u{119}\u{17c}АБВГДЕЁЖЗИЙКЛМНОПРСТУФХЦЧШЩЪЫЬЭЮЯабвгдеёжзийклмнопрстуфхцчшщъыьэюя0123456789.,:;!?()+-%/„“”«»…–·•×";
        let missing: String = all.chars().filter(|c| f.glyph_index(*c).is_none()).collect();
        assert_eq!(missing, "");
    }
}

/// Twelve people around one table: everybody has a focus of their own.
#[test]
fn twelve_people_at_one_page() {
    for (name, screen) in sizes() {
        let mut d = desk("de", screen);
        (d.input.seats.single, d.input.seats.open) = (false, true);
        for n in 0..12 {
            d.plug_pad(n, 0x045e, 0x0b13);
        }
        d.frame();
        for n in 0..12 {
            d.push(n, B::South);
        }
        assert_eq!(d.ui.joined().count(), 12);
        d.show("start");
        assert!(d.ui.problems().is_empty(), "{name}: {:?}", d.ui.problems());
        d.show("people");
        for n in 0..12u64 {
            for _ in 0..n % 5 {
                d.push(n, B::Down);
            }
            if n % 3 == 0 {
                d.push(n, B::Right);
            }
        }
        d.wait(0.5);
        assert!(d.ui.problems().is_empty(), "{name}: {:?}", d.ui.problems());
    }
}

/// Going through pages with a controller, a mouse and keys.
#[test]
fn it_can_be_used() {
    let mut d = desk("en", hd());
    d.plug_pad(1, 0x045e, 0x0b13);
    d.wait(0.2);
    d.push(1, B::Down);
    d.push(1, B::Down);
    let at = d.ui.focused(0).map(|s| s.id);
    assert!([id("campaigns"), id("free"), id("ranked")].map(Some).contains(&at), "a toy is below \"continue\"");
    let (x, y) = d.at("campaigns");
    d.click(x, y);
    d.wait(1.0);
    assert_eq!(d.ui.page(), id("campaigns"));
    d.key(Key::Escape);
    d.wait(1.0);
    assert_eq!(d.ui.page(), id("start"));
    let (x, y) = d.at("free");
    d.click(x, y);
    d.wait(1.0);
    assert_ne!(d.ui.page(), id("start"));
    // another skin and back, in the middle of a page
    d.ui.wear(desk::skin("night"));
    d.wait(0.3);
    d.ui.wear(SKIN.with(|s| s.clone()));
    d.wait(0.3);
    assert!(d.ui.problems().is_empty(), "{:?}", d.ui.problems());
}

/// A page is laid out and painted within a millisecond, and a page nobody
/// touches costs nothing.
#[test]
fn it_is_quick() {
    let mut worst = 0.0f64;
    for kind in KINDS {
        let mut d = desk("en", hd());
        d.show(kind);
        let painted = d.ui.work.painted;
        d.wait(1.0);
        assert_eq!(d.ui.work.painted, painted, "{kind} is painted without need");
        let time = |d: &mut Desk| {
            // as after a change of the window
            d.ui.set_screen(Screen::new(1918.0, 1080.0));
            d.ui.paint(d.now);
            let start = Instant::now();
            d.ui.set_screen(hd());
            d.ui.paint(d.now);
            start.elapsed().as_secs_f64() * 1000.0
        };
        let best = (0..20).map(|_| time(&mut d)).fold(f64::MAX, f64::min);
        println!("{kind}: {best:.2} ms");
        worst = worst.max(best);
    }
    // other programs may be busy, and tests are not built for speed
    let limit = if SLOW { 6.0 } else { 1.0 };
    assert!(worst < limit, "{worst} ms");
}

/// Pages, slots and signs that nobody has thought of yet.
#[test]
fn an_unknown_page_looks_right() {
    let items = |n: usize, rank: Rank, slot: &str| {
        let one = |i: usize| Item { rank, note: "a note".into(), sign: Some(Sign::Star), badge: "II".into(), ..Item::new(id(slot).at(i + 1), &format!("Thing number {i}")) };
        Body::Items(Items::new(slot, (0..n).map(one).collect()))
    };
    let entry = |i: usize| Entry::new(id("entry").at(i), &format!("Something to set {i}"), "What it does.", Value::Switch(i % 2 == 0));
    let page = Page::new("never", "never seen", "A page of the future")
        .back("Back")
        .note("with a note")
        .with("shelf", items(60, Rank::Normal, "shelf"))
        .with("knobs", Body::Options((0..30).map(entry).collect()))
        .with("words", Body::Story { title: "A tale".into(), text: "It was a dark and stormy night. ".repeat(20).into(), pic: None })
        .with("doors", items(5, Rank::Small, "doors"))
        .with("help", Body::Explain(2));
    for (name, screen) in sizes() {
        let mut d = desk("en", screen);
        d.ui.open(page.clone());
        d.wait(1.0);
        assert!(d.ui.problems().is_empty(), "{name}: {:?}", d.ui.problems());
        assert!(d.ui.unreachable(0).is_empty(), "{name}");
    }
}

/// With reduced motion the settlers stand still; otherwise they move, and
/// only they.
#[test]
fn only_the_settlers_move() {
    let mut d = desk("en", hd());
    d.wait(1.0);
    let skin = SKIN.with(|s| s.clone());
    let still = d.ui.paint(d.now).list.clone();
    let names: HashSet<_> = skin.pictures().into_iter().filter(|p| p.0.starts_with("toy.folk") || p.0.starts_with("toy.bust")).map(|p| id(&p.0)).collect();
    let mut moved = 0;
    for n in 0..240 {
        let mut calm = still.clone();
        assert_eq!(skin.alive(&mut calm, d.now, true), f64::INFINITY);
        assert_eq!(calm, still);
        let mut now: List = still.clone();
        skin.alive(&mut now, d.now + n as f64 / 30.0, false);
        assert_eq!(now.cmds.len(), still.cmds.len());
        for (a, b) in still.cmds.iter().zip(&now.cmds) {
            if a != b {
                moved += 1;
                let Cmd::Picture { pic, .. } = a else { panic!("{a:?} moved") };
                assert!(names.contains(pic));
            }
        }
    }
    assert!(moved > 100);
    assert!(["toy.folk.viking.wave", "toy.table", "toy.logo"].iter().all(|n| skin.pictures().iter().any(|p| p.0 == *n)));
}
