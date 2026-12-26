// SPDX-License-Identifier: GPL-3.0-or-later

//! What an option does stands at the lower edge of the screen: in every look
//! and on every screen at the same place, whole, and never over anything.

use crate::{desk, looks};
use desk::{Desk, screens};
use looks::{LANGUAGES, LOOKS, wear};
use std::rc::Rc;
use wusel_input::device::PadButton as B;
use wusel_menu::sample;
use wusel_ui::{node::Id, page::Body, ui::What};

/// The help of everything on the page, with what it belongs to.
fn helps(d: &Desk) -> Vec<(Id, Rc<str>)> {
    let mut all = Vec::new();
    for p in &d.menu.shown().parts {
        match &p.body {
            Body::Options(o) => all.extend(o.iter().map(|e| (e.id, e.help.clone()))),
            Body::Pick(k) => all.push((k.id, k.help.clone())),
            _ => {}
        }
    }
    all.retain(|h| !h.1.is_empty());
    all
}

/// What is wrong with the help of everything in view, and where the help began.
fn check(d: &mut Desk, top: &mut Option<f32>) -> Vec<String> {
    let mut out = Vec::new();
    let helps = helps(d);
    let places: Vec<_> = d.ui.places().into_iter().filter_map(|(id, r)| Some((r, helps.iter().find(|h| h.0 == id)?.1.clone()))).collect();
    if places.is_empty() {
        out.push("nothing in view has help".into());
    }
    for (r, help) in places {
        let (x, y) = r.center();
        d.cursor(x, y);
        d.wait(1.5);
        out.extend(d.ui.problems());
        out.extend(d.ui.floating().iter().map(|t| format!("over the page: {:?}", t.text)));
        // (a wide list tells it beside the name as well)
        let Some(at) = d.ui.texts().iter().filter(|t| t.text == help).map(|t| t.at).max_by(|a, b| a.y.total_cmp(&b.y)) else {
            out.push(format!("nowhere: {help:?}"));
            continue;
        };
        // (centered between the edges of the strip: the start is where the longest begins)
        let highest = top.get_or_insert(at.y).min(at.y);
        *top = Some(highest);
        let screen = d.ui.screen();
        if at.y < screen.h * 0.6 {
            out.push(format!("not at the lower edge: {help:?} at {at:?}"));
        }
        // (of a row at the end of a list only the upper part may be in view: its middle counts)
        let under = |r: &wusel_ui::geom::Rect| r.overlaps(&at, 1.0) && r.center().1 >= at.y;
        out.extend(d.ui.places().iter().filter(|(_, r)| under(r)).map(|(id, r)| format!("{help:?} at {at:?} covers {id:?} at {r:?}")));
    }
    out
}

fn everywhere(languages: &[&str], long: Option<&'static str>) {
    let wrong: Vec<String> = std::thread::scope(|s| {
        let one = |(size, screen)| {
            s.spawn(move || {
                let mut out = Vec::new();
                for (look, language) in LOOKS.iter().flat_map(|l| languages.iter().map(move |s| (*l, *s))) {
                    let mut d = Desk::new(if look == "paper" { look } else { "night" }, "en", screen, sample::full());
                    wear(&mut d, look, language);
                    if let Some(long) = long {
                        let say = sample::say(language);
                        d.menu.speak(&mut d.ui, Rc::new(move |key, with| if key.ends_with("-desc") { Some(long.into()) } else { say(key, with) }));
                    }
                    for kind in ["options", "topic", "controls"] {
                        d.show(kind);
                        let mut top = None;
                        let mut all = check(&mut d, &mut top);
                        // further down
                        d.plug_pad(1);
                        d.ui.focus(0, helps(&d).last().unwrap().0, 0);
                        d.wait(0.5);
                        all.extend(check(&mut d, &mut top));
                        d.push(1, B::Down);
                        all.extend(d.ui.problems());
                        all.dedup();
                        out.extend(all.into_iter().map(|p| format!("{kind} {look} {size} {language}: {p}")));
                    }
                }
                out
            })
        };
        let all: Vec<_> = screens().into_iter().map(one).collect();
        all.into_iter().flat_map(|t| t.join().unwrap()).collect()
    });
    assert!(wrong.is_empty(), "{} mistakes:\n{}", wrong.len(), wrong.iter().take(80).cloned().collect::<Vec<_>>().join("\n"));
}

#[test]
fn it_covers_nothing_in_any_look() {
    everywhere(&LANGUAGES[..2], None);
}

/// As long as the help of an option may be.
#[test]
fn long_help_is_whole() {
    let long = "Zeigt beim Platzieren, wie weit ein Gebäude reicht, auch bei denen, die schon stehen, und dunkelt alles ab, was außerhalb liegt. Gilt in Die Siedler III und IV; in den übrigen Spielen ist es immer zu sehen.";
    everywhere(&LANGUAGES[1..2], Some(long));
}

/// Over a sheet as well: the choice of a part leaves the strip alone.
#[test]
fn a_sheet_leaves_it_alone() {
    for look in LOOKS {
        for (size, screen) in screens() {
            let mut d = Desk::new(if look == "paper" { look } else { "night" }, "en", screen, sample::full());
            wear(&mut d, look, "de");
            d.show("options");
            let idle = d.menu.shown().told.expect("a strip").idle;
            d.cursor(1.0, 1.0);
            d.wait(1.0);
            let strip = d.ui.texts().iter().find(|t| t.text == idle).map(|t| t.at).unwrap_or_else(|| panic!("{look} {size}: {:?}", d.ui.texts()));
            d.say("category", What::Press);
            d.wait(1.0);
            // (a row at the end of its list may be cut off there: its middle counts, as above)
            let over: Vec<_> = d.ui.places().into_iter().map(|p| p.1).filter(|r| r.center().1 >= strip.y).collect();
            assert!(over.is_empty(), "{look} {size}: the sheet reaches into the strip {strip:?}: {over:?}");
        }
    }
}

/// A large window at a desk shows more, not the same larger: what an option does stands beside its
/// name, in all rows at the same place.
#[test]
fn a_large_window_says_more() {
    let size = |name: &str| screens().into_iter().find(|s| s.0 == name).unwrap().1;
    for look in LOOKS {
        let mut d = Desk::new(if look == "paper" { look } else { "night" }, "en", size("uhd"), sample::full());
        wear(&mut d, look, "en");
        d.show("options");
        d.cursor(1.0, 1.0);
        d.wait(0.5);
        let helps = helps(&d);
        let told: Vec<_> = d.ui.texts().iter().filter(|t| helps.iter().any(|h| h.1 == t.text)).collect();
        assert!(told.len() > 1, "{look}: nothing is told in the rows");
        assert!(told.iter().all(|t| (t.at.x - told[0].at.x).abs() < 2.0 && t.fits), "{look}: {told:?}");
        assert!(d.ui.screen().unit() < size("tv").unit());
    }
}

/// The first page has room for the way to the lessons in every look.
#[test]
fn the_lessons_in_every_look() {
    let mut wrong = Vec::new();
    for look in LOOKS {
        for (size, screen) in screens() {
            for language in ["en", "de", "ru"] {
                let mut d = Desk::new(if look == "paper" { look } else { "night" }, "en", screen, sample::learning());
                wear(&mut d, look, language);
                d.show("start");
                d.plug_pad(1);
                d.wait(0.5);
                let all = d.menu.shown();
                let mut out = d.ui.problems();
                match d.skin.arrange(&all, &d.ui.room()) {
                    Some(n) => out.extend(wusel_menu::usual::forgotten(&all, &n).into_iter().map(|s| format!("forgets {s}"))),
                    None => out.push("not arranged".into()),
                }
                out.dedup();
                wrong.extend(out.into_iter().map(|p| format!("{look} {size} {language}: {p}")));
            }
        }
    }
    assert!(wrong.is_empty(), "{} mistakes:\n{}", wrong.len(), wrong.iter().take(80).cloned().collect::<Vec<_>>().join("\n"));
}

/// The few presets most people choose from, and the way to all of them.
#[test]
fn the_few_presets_in_every_look() {
    let mut wrong = Vec::new();
    for look in LOOKS {
        for (size, screen) in screens() {
            for language in ["en", "de"] {
                let mut d = Desk::new(if look == "paper" { look } else { "night" }, "en", screen, sample::full());
                wear(&mut d, look, language);
                d.show("numbers");
                d.say("preset", What::Press);
                d.wait(0.5);
                assert_eq!(d.menu.page(), "preset");
                let all = d.menu.shown();
                let mut out = d.ui.problems();
                match d.skin.arrange(&all, &d.ui.room()) {
                    Some(n) => out.extend(wusel_menu::usual::forgotten(&all, &n).into_iter().map(|s| format!("forgets {s}"))),
                    None => out.push("not arranged".into()),
                }
                d.plug_pad(1);
                d.push(1, B::Down);
                d.wait(0.5);
                out.extend(d.ui.problems());
                out.extend(d.ui.unreachable(0).into_iter().map(|(a, b)| format!("no way from {:?} to {:?}", d.menu.name_of(a), d.menu.name_of(b))));
                out.dedup();
                wrong.extend(out.into_iter().map(|p| format!("{look} {size} {language}: {p}")));
            }
        }
    }
    assert!(wrong.is_empty(), "{} mistakes:\n{}", wrong.len(), wrong.iter().take(80).cloned().collect::<Vec<_>>().join("\n"));
}
