//! The real pages in this skin, with their made-up world: every page and what
//! opens over it, in every size and language, checked by what the toolkit
//! knows about them.

mod real;

use real::{Desk, LANGUAGES, Watched, fonts, scenes, sizes};
use std::rc::Rc;
use wusel_input::device::PadButton as B;
use wusel_menu::sample;
use wusel_ui::{node::id, screen::Screen, text::Fonts};

thread_local! {
    /// Tiny pictures: nobody looks at them here.
    static KEPT: (Rc<Watched>, Fonts) = (Rc::new(Watched::new(0.06)), fonts());
}

fn desk(language: &str, screen: Screen, scene: &str, pad: bool) -> Desk {
    let (skin, fonts) = KEPT.with(|k| k.clone());
    Desk::scene(skin, fonts, language, screen, scene, pad)
}

/// One thread per size. `WUSEL_SIZES=phone,tv` and `WUSEL_SCENES=start,free`
/// for some of them.
fn everywhere(check: impl Fn(&str, Screen, &str) -> Vec<String> + Sync) {
    let some = |name: &str, what: &str| std::env::var(name).is_ok_and(|v| !v.split(',').any(|x| x == what));
    let wrong: Vec<String> = std::thread::scope(|s| {
        let check = &check;
        let work = |(name, screen): (&'static str, Screen)| {
            s.spawn(move || {
                let mut out = Vec::new();
                for language in LANGUAGES {
                    for (scene, ..) in scenes().iter().filter(|s| !some("WUSEL_SCENES", &s.0)) {
                        out.extend(check(language, screen, scene).into_iter().map(|p| format!("{scene} {name} {language}: {p}")));
                    }
                }
                out
            })
        };
        let all: Vec<_> = sizes().into_iter().filter(|s| !some("WUSEL_SIZES", s.0)).map(work).collect();
        all.into_iter().flat_map(|t| t.join().unwrap()).collect()
    });
    assert!(wrong.is_empty(), "{} mistakes:\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn every_page_with_a_controller() {
    everywhere(|language, screen, scene| desk(language, screen, scene, true).wrong());
}

#[test]
fn every_page_with_a_mouse() {
    everywhere(|language, screen, scene| if language == "de" { desk(language, screen, scene, false).wrong() } else { Vec::new() });
}

/// What had no room on a page is behind one of its buttons.
#[test]
fn what_has_no_room_is_behind_a_button() {
    everywhere(|language, screen, scene| {
        let mut out = Vec::new();
        // over some of them lies a sheet already
        if !["en", "ru"].contains(&language) || scene.contains('-') || ["seat", "tribe", "delete", "rename"].contains(&scene) {
            return out;
        }
        let d = desk(language, screen, scene, true);
        let there = ["behind:*", "behind:rules", "behind:list", "behind:filter"].into_iter().filter(|n| d.ui.rect(id(n)).is_some());
        for name in there {
            let mut d = desk(language, screen, scene, true);
            d.ui.focus(0, id(name), 0);
            d.wait(0.1);
            d.push(1, B::South);
            d.wait(0.6);
            if !d.ui.is_open(id("behind")) {
                out.push(format!("{name} opens nothing"));
            }
            out.extend(d.wrong().into_iter().map(|p| format!("{name}: {p}")));
        }
        out
    });
}

/// While somebody turns the settings of a new map all of it is seen.
#[test]
fn a_new_map_stays_in_sight() {
    let mut wrong = Vec::new();
    for (w, h) in [(1600.0, 900.0), (1920.0, 1080.0), (2560.0, 1440.0)] {
        for language in ["en", "de"] {
            let (skin, fonts) = KEPT.with(|k| k.clone());
            let mut d = Desk::new(skin, fonts, language, Screen::new(w, h), sample::maps_world());
            for page in sample::MAP_PAGES {
                sample::open_maps(&mut d.menu, &mut d.ui, page);
                d.wait(0.5);
                // what the client would draw
                for pic in d.ui.take_wanted() {
                    if d.menu.picture(pic).is_some() {
                        d.ui.picture(pic, 640.0, 400.0);
                    }
                }
                d.wait(0.5);
                let seen = sample::map_seen(&d.menu, d.ui.paint(d.now).list);
                if !seen.is_some_and(|(part, at)| part > 0.98 && at.h > h * 0.09) {
                    wrong.push(format!("{page:?} {w} × {h} {language}: {seen:?}"));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
