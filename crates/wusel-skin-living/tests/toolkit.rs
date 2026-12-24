// SPDX-License-Identifier: GPL-3.0-or-later

//! The example pages of the toolkit in this skin: real texts in six
//! languages, and pages this skin was not made for.

#[path = "../../wusel-ui/examples/pages/app.rs"]
mod app;
#[path = "../../wusel-ui/examples/pages/desk.rs"]
#[allow(dead_code)]
mod desk;
#[path = "../../wusel-ui/examples/pages/paper.rs"]
mod paper;
#[path = "../../wusel-ui/examples/pages/pictures.rs"]
mod pictures;
#[path = "../examples/pages/watched.rs"]
#[allow(dead_code)]
mod watched;
#[path = "../../wusel-ui/examples/pages/words.rs"]
mod words;

use desk::Desk;
use std::rc::Rc;
use wusel_input::device::PadButton as B;
use wusel_ui::{node::id, page::Body, screen::Screen, skin::Skin};

thread_local! {
    static SKIN: Rc<dyn Skin> = Rc::new(watched::Watched::default());
}

fn sit(language: &str, screen: Screen, kind: &str) -> Desk {
    let mut d = Desk::new("night", language, screen);
    d.ui.wear(SKIN.with(|s| s.clone()));
    d.plug_pad(1, 0x045e, 0x0b13);
    d.show(kind);
    d
}

/// The real pages of the menu are tried in every language and size (`pages.rs`); of the example pages
/// the longest words, other letters and the narrowest screens are enough. `WUSEL_DEEP=1`: all.
fn languages_and_sizes() -> (&'static [&'static str], Vec<(&'static str, Screen)>) {
    let mut all = desk::screens();
    if std::env::var_os("WUSEL_DEEP").is_some() {
        return (&words::LANGUAGES, all);
    }
    all.retain(|s| ["deck", "phone", "square", "largest-text"].contains(&s.0));
    (&["de", "zh-Hans"], all)
}

/// One thread per size.
fn everywhere(check: impl Fn(&str, Screen, &str) -> Vec<String> + Sync) {
    let (languages, sizes) = languages_and_sizes();
    let wrong: Vec<String> = std::thread::scope(|s| {
        let check = &check;
        let one = |(size, screen): (&'static str, Screen)| {
            s.spawn(move || {
                let all = languages.iter().flat_map(|l| app::KINDS.map(|k| (*l, k)));
                all.flat_map(|(l, k)| check(l, screen, k).into_iter().map(move |p| format!("{k} {size} {l}: {p}"))).collect::<Vec<_>>()
            })
        };
        let all: Vec<_> = sizes.into_iter().map(one).collect();
        all.into_iter().flat_map(|t| t.join().unwrap()).collect()
    });
    assert!(wrong.is_empty(), "{} mistakes:\n{}", wrong.len(), wrong.iter().take(400).cloned().collect::<Vec<_>>().join("\n"));
}

#[test]
fn nothing_is_cut_or_covered() {
    everywhere(|language, screen, kind| {
        let mut d = sit(language, screen, kind);
        let mut out = d.ui.problems();
        d.push(1, B::Down);
        d.wait(0.5);
        out.extend(d.ui.problems());
        if kind == "options" {
            d.push(1, B::North);
            d.wait(0.3);
            out.extend(d.ui.problems().into_iter().map(|p| format!("dialog: {p}")));
            d.push(1, B::East);
            d.push(1, B::LeftStick);
            d.wait(0.3);
            if d.ui.is_open(id("keyboard").at(0)) {
                out.extend(d.ui.problems().into_iter().map(|p| format!("keyboard: {p}")));
            }
        }
        out
    });
}

/// The help of every option, in every part of the settings.
#[test]
fn every_help_fits() {
    everywhere(|language, screen, kind| {
        let mut out = Vec::new();
        if kind != "options" {
            return out;
        }
        for tab in 0..7 {
            let mut d = Desk::new("night", language, screen);
            d.ui.wear(SKIN.with(|s| s.clone()));
            d.plug_pad(1, 0x045e, 0x0b13);
            d.app.tab = tab;
            d.show(kind);
            d.push(1, B::Down);
            let page = d.app.page(kind);
            let Some(Body::Options(all)) = page.part("main") else { continue };
            for e in all.iter().filter(|e| !e.off) {
                d.ui.focus(0, e.id, 0);
                d.wait(0.2);
                out.extend(d.ui.problems());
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
