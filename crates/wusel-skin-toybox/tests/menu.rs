//! The real pages in this skin, with their made-up world: every page and what
//! opens over it, in every size and language, checked by what the toolkit
//! knows about them.

use crate::real;
use real::{Desk, LANGUAGES, Watched, fonts, scenes, sizes};
use std::rc::Rc;
use wusel_input::device::PadButton as B;
use wusel_ui::{node::id, screen::Screen, text::Fonts};

thread_local! {
    /// Nobody looks at the pictures here.
    static KEPT: (Rc<Watched>, Fonts) = (Rc::new(Watched::blind(0.06)), fonts());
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

/// Also what had no room on a page: it is behind one of its buttons.
#[test]
fn every_page_with_a_controller() {
    everywhere(|language, screen, scene| {
        let mut d = desk(language, screen, scene, true);
        let mut out = d.wrong();
        // over some of them lies a sheet already
        if !["en", "ru"].contains(&language) || scene.contains('-') || ["seat", "tribe", "delete", "rename"].contains(&scene) {
            return out;
        }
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

#[test]
fn every_page_with_a_mouse() {
    everywhere(|language, screen, scene| if language == "de" { desk(language, screen, scene, false).wrong() } else { Vec::new() });
}
