//! The example pages in every language, size and skin, checked by what the
//! toolkit itself knows about them; and their behaviour, played with
//! simulated controllers, mice and fingers.

use crate::{app, desk, words, worked::worked};
use app::KINDS;
use desk::{Desk, SKINS, screens, skin};
use wusel_input::{
    device::{EventKind, PadAxis, PadButton as B, TOUCH, TouchPhase},
    key::Key,
};
use wusel_ui::{
    node::{Id, Len, column, id, label, press, rich, row, scroll, slider, space, tabs, title},
    page::{Body, Page},
    screen::Screen,
    ui::{Event, Grip, Place, What},
};

/// Built without optimization: it is slow then, and the tests make allowances for it.
const SLOW: bool = cfg!(debug_assertions) && option_env!("WUSEL_OPTIMISED").is_none();

const HD: Screen = Screen { w: 1920.0, h: 1080.0, safe: wusel_ui::geom::Sides { left: 0.0, top: 0.0, right: 0.0, bottom: 0.0 }, mm: 0.0, touch: false, zoom: 1.0, near: false, desk: 0.0 };

/// One size per thread: every page, skin and language.
fn everywhere(check: impl Fn(&str, &str, &str, Screen) -> Vec<String> + Sync) {
    let wrong: Vec<String> = std::thread::scope(|s| {
        let check = &check;
        let all: Vec<_> = screens()
            .into_iter()
            .map(|(name, screen)| {
                s.spawn(move || {
                    let mut out = Vec::new();
                    for skin in SKINS {
                        for language in words::LANGUAGES {
                            for kind in KINDS {
                                let found = check(skin, language, kind, screen);
                                out.extend(found.into_iter().map(|p| format!("{kind} {skin} {name} {language}: {p}")));
                            }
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

/// No text is cut or on top of another, nothing sticks out, everything is
/// large enough, with and without button pictures.
#[test]
fn nothing_is_cut_or_covered() {
    everywhere(|skin, language, kind, screen| {
        let mut d = Desk::new(skin, language, screen);
        d.plug_pad(1, 0x045e, 0x0b13);
        d.show(kind);
        let mut out = d.ui.problems();
        d.push(1, B::Down);
        d.wait(0.5);
        out.extend(d.ui.problems());
        for t in d.ui.texts() {
            let least = screen.least();
            if t.size + 0.5 < least {
                out.push(format!("small text: {:?} {}", t.text, t.size));
            }
        }
        if kind == "options" {
            d.push(1, B::North);
            d.wait(0.3);
            out.extend(d.ui.problems().into_iter().map(|p| format!("dialog: {p}")));
            d.push(1, B::East);
            d.push(1, B::LeftStick);
            d.wait(0.3);
            assert!(d.ui.is_open(id("keyboard").at(0)));
            out.extend(d.ui.problems().into_iter().map(|p| format!("keyboard: {p}")));
        }
        out
    });
}

/// Who presses "save" ten times does not want to read it ten times.
#[test]
fn messages_do_not_pile_up() {
    let mut d = Desk::new(SKINS[0], "en", HD);
    d.show(KINDS[0]);
    let shown = |d: &Desk| d.ui.floating().iter().filter(|t| t.text.starts_with("Told")).count();
    for _ in 0..10 {
        d.ui.notify("Told once", 4.0);
    }
    d.wait(0.5);
    assert_eq!(shown(&d), 1);
    for n in 0..10 {
        d.ui.notify(&format!("Told {n}"), 4.0);
    }
    d.wait(0.5);
    assert_eq!(shown(&d), 4);
}

/// What a page has no line for is told beside it after a while.
#[test]
fn help_comes_by_itself() {
    let mut d = Desk::new(SKINS[0], "en", HD);
    d.plug_pad(1, 0x045e, 0x0b13);
    d.show(KINDS[0]);
    d.ui.open_sheet("asked", column(vec![press(id("thing"), label("Thing")).help("Told at length")]), None, Place::Center);
    d.wait(0.5);
    d.push(1, B::Down);
    d.ui.focus(0, id("thing"), 0);
    d.wait(0.2);
    d.now += 1.0;
    d.wait(0.05);
    assert!(d.ui.explained("Told at length"));
}

/// A page begins at something, but with the mouse only what the pointer is at is explained.
#[test]
fn help_is_about_what_the_mouse_is_at() {
    let mut d = Desk::new(SKINS[0], "en", HD);
    d.show(KINDS[0]);
    d.ui.open_sheet("one", column(vec![press(id("only"), label("Only"))]), None, Place::Center);
    d.wait(0.5);
    let (x, y) = d.at("only");
    d.click(x, y);
    // the next one opens with nothing where the pointer rests
    d.ui.close("one");
    let button = |name: &str, about: &str| press(id(name), label(name)).help(about);
    let kids = vec![label("Words").height(Len::Units(400.0)), button("first", "About the first").first(), button("second", "About the second")];
    d.ui.open_sheet("two", column(kids), None, Place::Center);
    d.wait(3.0);
    assert!(!d.ui.explained("About the first") && !d.ui.explained("About the second"));
    let (x, y) = d.at("second");
    d.cursor(x, y);
    d.wait(3.0);
    assert!(d.ui.explained("About the second"));
}

/// Whoever clicks on the rim of a tab means that one, not the next one after the open one.
#[test]
fn the_rim_of_a_tab_belongs_to_it() {
    for skin in SKINS {
        let mut d = Desk::new(skin, "en", HD);
        d.show(KINDS[0]);
        d.ui.open_sheet("asked", column(vec![tabs("sides", &["Aaaa", "Bbbb", "Cccc"], 0).width(Len::Units(900.0))]), None, Place::Center);
        d.wait(0.5);
        let r = d.ui.rect(id("sides")).unwrap();
        for y in [r.y + 1.0, r.y + r.h / 2.0, r.bottom() - 1.0] {
            let chosen: Vec<_> = d.click(r.x + r.w * 0.75, y).into_iter().filter(|e| matches!(e.what, What::Choose(_))).map(|e| e.what).collect();
            assert_eq!(chosen, [What::Choose(2)], "{skin}: {y} of {r:?}");
        }
    }
}

/// A page may be as high as the window. Shown as a sheet, it goes without the paper above and
/// below it instead of moving as a whole.
#[test]
fn a_page_as_high_as_the_window_can_be_a_sheet() {
    for name in SKINS {
        let mut d = Desk::new(name, "en", HD);
        d.show(KINDS[0]);
        let high = d.ui.room().h;
        for (extra, moves) in [(0.0, false), (40.0, true)] {
            let page = column(vec![label("High")]).height(Len::Units(high + extra)).width(Len::Units(500.0));
            d.ui.open_sheet("high", page, None, Place::Center);
            d.wait(0.5);
            assert_eq!(d.ui.rect(id("all of it")).is_some(), moves, "{name}: {extra} higher than the window");
            d.ui.close("high");
            d.wait(0.5);
        }
    }
}

/// With the first thing of a window one sees what stands above it, though nobody can go there.
#[test]
fn a_title_is_seen_with_the_first_thing_below_it() {
    let mut d = Desk::new("paper", "en", HD);
    d.plug_pad(1, 0x045e, 0x0b13);
    d.show(KINDS[0]);
    let button = |n: usize| press(Id::from("line").at(n), label("Line")).height(Len::Units(60.0));
    let mut kids = vec![label("Title"), space().height(Len::Units(120.0))];
    kids.extend((0..12).map(button));
    let page = column(vec![scroll("window", column(kids).gap(8.0)).height(Len::Units(300.0))]).width(Len::Units(500.0));
    d.ui.open_sheet("titled", page, None, Place::Center);
    d.wait(0.5);
    let title = |d: &Desk| d.ui.texts().iter().any(|t| &*t.text == "Title");
    for _ in 0..3 {
        d.push(1, B::Down);
    }
    d.wait(1.0);
    assert!(!title(&d), "further down there is no room for it");
    for _ in 0..4 {
        d.push(1, B::Up);
    }
    d.wait(1.0);
    assert_eq!(d.ui.focused(0).unwrap().id, Id::from("line").at(0));
    assert!(title(&d));
}

/// A long text leads on at its end, far out of sight: a push towards the text goes there.
#[test]
fn a_long_text_that_leads_on_is_entered_from_beside_it() {
    let mut d = Desk::new("paper", "en", HD);
    d.plug_pad(1, 0x045e, 0x0b13);
    d.show(KINDS[0]);
    let story = column(vec![rich(&"Read on. ".repeat(300)), press("on", label("Further"))]);
    let story = scroll("story", story).width(Len::Units(500.0)).height(Len::Units(300.0));
    let page = row(vec![press("beside", label("Beside")).width(Len::Units(200.0)), story]).gap(20.0);
    d.ui.open_sheet("long", page, None, Place::Center);
    d.wait(0.5);
    let on = |d: &Desk| d.ui.texts().iter().any(|t| &*t.text == "Further");
    assert!(!on(&d) && d.ui.unreachable(0).is_empty());
    d.push(1, B::Down);
    d.ui.focus(0, "beside", 0);
    d.push(1, B::Right);
    d.wait(1.0);
    assert_eq!(d.ui.focused(0).unwrap().id, Id::from("on"));
    assert!(on(&d));
    d.push(1, B::Left);
    assert_eq!(d.ui.focused(0).unwrap().id, Id::from("beside"));
}

/// A text in a place with room for more begins at its upper edge, whether it has one line or many.
#[test]
fn a_short_text_begins_at_the_top() {
    for name in SKINS {
        let mut d = Desk::new(name, "en", HD);
        d.show(KINDS[0]);
        for text in ["Vanilla", "Vanilla\n\nand more"] {
            let page = column(vec![scroll("words", rich(text)).height(Len::Units(400.0))]).width(Len::Units(500.0));
            d.ui.open_sheet("words of a sheet", page, None, Place::Center);
            d.wait(0.5);
            let all = d.ui.rect(id("words")).unwrap();
            let it = d.ui.texts().iter().find(|t| t.text.starts_with("Vanilla")).unwrap().at;
            assert!(it.y >= all.y - 1.0 && it.y < all.y + 40.0, "{name}: {it:?} in {all:?}");
            d.ui.close("words of a sheet");
            d.wait(0.5);
        }
    }
}

/// The help of every option, in every part of the settings.
#[test]
fn every_help_fits() {
    everywhere(|skin, language, kind, screen| {
        let mut out = Vec::new();
        if kind != "options" {
            return out;
        }
        for tab in 0..7 {
            let mut d = Desk::new(skin, language, screen);
            d.plug_pad(1, 0x045e, 0x0b13);
            d.app.tab = tab;
            d.show(kind);
            d.push(1, B::Down);
            let page = d.app.page(kind);
            let Some(wusel_ui::page::Body::Options(all)) = page.part("main") else { continue };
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

#[test]
fn everything_can_be_reached_with_a_stick() {
    everywhere(|skin, language, kind, screen| {
        if !["de", "zh-Hans"].contains(&language) {
            return Vec::new();
        }
        let mut d = Desk::new(skin, language, screen);
        d.show(kind);
        d.ui.unreachable(0).into_iter().map(|(a, b)| format!("no way from {a:?} to {b:?}")).collect()
    });
}

/// Button pictures come and go with the device; nothing moves.
#[test]
fn hints_do_not_move_anything() {
    everywhere(|skin, language, kind, screen| {
        if language != "de" {
            return Vec::new();
        }
        let mut d = Desk::new(skin, language, screen);
        d.plug_pad(1, 0x045e, 0x0b13);
        d.show(kind);
        let places = |d: &Desk| d.ui.texts().iter().map(|t| (t.text.clone(), t.at)).collect::<Vec<_>>();
        let (before, laid) = (places(&d), d.ui.work.laid);
        // the first push only shows where they are
        d.push(1, B::Down);
        d.wait(0.3);
        let with = places(&d);
        let moved = before.iter().filter(|b| !with.contains(b)).map(|b| format!("moved: {b:?}"));
        let mut out: Vec<String> = moved.collect();
        if d.ui.work.laid > laid {
            out.push(format!("laid out {} times for it", d.ui.work.laid - laid));
        }
        out
    });
}

/// What each event was, without where the focus went.
fn did(events: &[Event]) -> Vec<(usize, Id, What)> {
    events.iter().filter(|e| e.what != What::Focus).map(|e| (e.seat, e.id, e.what.clone())).collect()
}

#[test]
fn a_controller_goes_through_the_pages() {
    let mut d = Desk::new("night", "en", HD);
    d.plug_pad(1, 0x045e, 0x0b13);
    d.wait(0.2);
    assert_eq!(d.ui.focused(0).unwrap().id, id("go-on"));
    // the first push only shows where one is
    d.push(1, B::Down);
    assert_eq!(d.ui.focused(0).unwrap().id, id("go-on"));
    d.push(1, B::Down);
    assert_eq!(d.ui.focused(0).unwrap().id, id("campaigns"));
    d.push(1, B::South);
    assert_eq!(d.ui.page(), id("campaigns"));
    assert_eq!(d.ui.flight().unwrap().to.as_ref(), "campaigns");
    d.wait(1.0);
    assert!(d.ui.flight().is_none());
    // the page begins at the campaign that was played last
    let s = d.ui.focused(0).unwrap();
    assert_eq!((s.id, s.index), (id("campaign list"), 12));
    // next game: the campaign is not there any more, somebody stays in the list
    d.push(1, B::RightBumper);
    assert_eq!(d.app.game, 1);
    assert_eq!(d.ui.focused(0).unwrap().id, id("campaign list"));
    d.push(1, B::East);
    d.wait(1.0);
    // back where they came from
    assert_eq!((d.ui.page(), d.ui.focused(0).unwrap().id), (id("start"), id("campaigns")));
}

#[test]
fn settings_change_with_every_device() {
    let mut d = Desk::new("paper", "en", HD);
    d.plug_pad(1, 0x045e, 0x0b13);
    d.show("options");
    // a mouse: the switch, the arrow of a choice, the slider
    let (x, y) = d.at("opt-fullscreen");
    assert_eq!(did(&d.click(x, y)), [(0, id("opt-fullscreen"), What::Switch(false))]);
    let (x, y) = d.at("opt-music-volume");
    d.cursor(x + 200.0, y);
    let slid = did(&d.button(true));
    assert!(matches!(slid[..], [(0, _, What::Slide(_))]), "{slid:?}");
    d.button(false);
    // a controller, left and right
    d.push(1, B::Up);
    d.ui.focus(0, "opt-fx-volume", 0);
    assert_eq!(did(&d.push(1, B::Right)), [(0, id("opt-fx-volume"), What::Slide(75.0))]);
    d.push(1, B::Up);
    d.push(1, B::Up);
    assert_eq!(d.ui.focused(0).unwrap().id, id("opt-language"));
    assert_eq!(did(&d.push(1, B::Right)), [(0, id("opt-language"), What::Choose(1))]);
    // the choice of parts is bookmarks here, "next tab" still works
    d.push(1, B::RightBumper);
    assert_eq!(d.app.tab, 1);
    let (x, y) = d.at(id("tabs").at(3));
    d.click(x, y);
    assert_eq!(d.app.tab, 3);
    // the preset, from everywhere
    d.push(1, B::West);
    assert_eq!(d.app.preset, 0);
    // and the keyboard
    d.key(Key::ArrowDown);
    d.key(Key::Escape);
    d.wait(1.0);
    assert_eq!(d.ui.page(), id("start"));
}

/// Left and right on a value stop at its ends: the value does not begin again at the other end, and
/// nobody is suddenly somewhere else.
#[test]
fn a_value_stops_at_its_ends() {
    let mut d = Desk::new("paper", "en", HD);
    d.plug_pad(1, 0x045e, 0x0b13);
    d.show("options");
    d.push(1, B::Up);
    for name in ["opt-language", "opt-fx-volume", "preset"] {
        for way in [B::Left, B::Right] {
            d.ui.focus(0, name, 0);
            let steps = (0..60).take_while(|_| !did(&d.push(1, way)).is_empty()).count();
            assert!(steps < 60, "{name} goes round and round");
            for _ in 0..3 {
                assert_eq!(did(&d.push(1, way)), [], "{name}");
                assert_eq!(d.ui.focused(0).unwrap().id, id(name), "{name}");
            }
        }
    }
    assert!(d.ui.unreachable(0).is_empty());
}

/// What only stands beside a value is still reached: a new push at the end goes there.
#[test]
fn beside_a_value_and_nowhere_else() {
    let mut d = Desk::new("paper", "en", HD);
    d.plug_pad(1, 0x045e, 0x0b13);
    d.show(KINDS[0]);
    let value = || slider(2.0, 0.0, 2.0, 1.0).id("value").width(Len::Units(300.0));
    let beside = || press("beside", label("Beside")).width(Len::Units(200.0));
    d.ui.open_sheet("two", row(vec![value(), beside()]).gap(20.0), None, Place::Center);
    d.wait(0.5);
    d.push(1, B::Up);
    d.ui.focus(0, "value", 0);
    assert_eq!(did(&d.push(1, B::Left)), [(0, id("value"), What::Slide(1.0))]);
    assert_eq!(d.ui.focused(0).unwrap().id, Id::from("value"));
    d.push(1, B::Right);
    assert_eq!(d.ui.focused(0).unwrap().id, Id::from("beside"));
    assert!(d.ui.unreachable(0).is_empty());
}

/// A choice with so much behind it that its name opens a list: the arrows still go through a few,
/// and a skin that would show all of them side by side shows one.
#[test]
fn a_name_that_opens_something() {
    for skin in SKINS {
        let mut d = Desk::new(skin, "en", HD);
        d.plug_pad(1, 0x045e, 0x0b13);
        d.app.opens = true;
        d.show("options");
        let pressed = [(0, id("preset"), What::Press)];
        let r = d.ui.rect(id("preset")).unwrap();
        let (x, y) = r.center();
        assert_eq!(did(&d.click(x, y)), pressed, "{skin}");
        assert_eq!(d.app.preset, 2);
        assert_eq!(did(&d.push(1, B::West)), pressed, "{skin}");
        d.ui.focus(0, "preset", 0);
        assert_eq!(did(&d.push(1, B::Left)), [(0, id("preset"), What::Choose(1))], "{skin}");
        assert_eq!(did(&d.push(1, B::South)), pressed, "{skin}");
        assert_eq!(d.app.preset, 1);
        let problems = d.ui.problems();
        assert!(problems.is_empty(), "{skin}: {problems:?}");
    }
}

#[test]
fn twelve_people_at_one_page() {
    let mut d = Desk::new("night", "de", HD);
    (d.input.seats.single, d.input.seats.open) = (false, true);
    for n in 0..12 {
        d.plug_pad(n, 0x045e, 0x0b13);
    }
    d.frame();
    for n in 0..12 {
        d.push(n, B::South);
    }
    assert_eq!(d.ui.joined().count(), 12);
    d.show("people");
    // everybody begins at their own place; the first push shows it
    for n in 0..12u64 {
        for _ in 0..n % 3 + 1 {
            d.push(n, B::Down);
        }
        if n % 2 == 1 {
            d.push(n, B::Right);
        }
    }
    // nobody moved anybody else
    let mut all: Vec<Id> = (0..12).map(|s| d.ui.focused(s).unwrap().id).collect();
    let column = |s: usize| if s % 2 == 1 { "team" } else { "tribe" };
    for (s, x) in all.iter().enumerate() {
        assert_eq!(*x, id(column(s)).at(s + s % 3), "seat {s}");
    }
    // two press in the same frame
    d.pad(2, B::South, true);
    d.pad(4, B::South, true);
    let events = did(&d.frame());
    assert_eq!(events, [(2, id("tribe").at(4), What::Press), (4, id("tribe").at(5), What::Press)]);
    assert_eq!(d.app.tribes[..6], [0, 1, 2, 3, 0, 1]);
    // one leaves, the others stay
    d.ui.leave(3);
    all.remove(3);
    assert_eq!((0..12).filter(|s| *s != 3).map(|s| d.ui.focused(s).unwrap().id).collect::<Vec<_>>(), all);
}

#[test]
fn holding_starts_and_letting_go_does_not() {
    let mut d = Desk::new("paper", "en", HD);
    d.plug_pad(1, 0x045e, 0x0b13);
    d.show("people");
    let pressed = |e: &[Event]| did(e).iter().any(|e| e.1 == id("begin") && e.2 == What::Press);
    d.pad(1, B::West, true);
    let mut e = d.wait(0.5);
    d.pad(1, B::West, false);
    e.extend(d.wait(1.0));
    assert!(!pressed(&e));
    d.pad(1, B::West, true);
    let e = d.wait(1.0);
    assert_eq!(did(&e).len(), 1, "once: {e:?}");
    assert!(pressed(&e));
    d.pad(1, B::West, false);
    assert!(did(&d.wait(1.0)).is_empty(), "it has been held long enough");
}

/// Who lets go too early hears that it has to be held. A click, a tap and a key mean it.
#[test]
fn only_a_controller_has_to_hold() {
    let mut d = Desk::new("paper", "en", HD);
    d.plug_pad(1, 0x045e, 0x0b13);
    d.show("people");
    let what = |e: &[Event]| did(e).iter().filter(|e| e.1 == id("begin")).map(|e| e.2.clone()).collect::<Vec<_>>();
    // (the first push only shows where they are)
    d.push(1, B::Up);
    d.ui.focus(0, "begin", 0);
    // on the button itself or with the button that is written on it
    for button in [B::West, B::South] {
        d.pad(1, button, true);
        let mut e = d.wait(0.1);
        d.pad(1, button, false);
        e.extend(d.wait(1.0));
        assert_eq!(what(&e), [What::Short], "{button:?}");
    }
    let (x, y) = d.at("begin");
    let mut e = d.click(x, y);
    e.extend(d.wait(0.1));
    assert_eq!(what(&e), [What::Press], "a mouse");
    let mut e = d.finger(TouchPhase::Down, x, y);
    e.extend(d.finger(TouchPhase::Up, x, y));
    e.extend(d.wait(0.1));
    assert_eq!(what(&e), [What::Press], "a finger");
    d.key(Key::ArrowUp);
    d.ui.focus(0, "begin", 0);
    let mut e = d.key(Key::Enter);
    e.extend(d.wait(0.1));
    assert_eq!(what(&e), [What::Press], "a key");
}

#[test]
fn typing_with_a_controller_and_with_keys() {
    let mut d = Desk::new("night", "de", HD);
    d.plug_pad(1, 0x045e, 0x0b13);
    d.show("options");
    d.push(1, B::LeftStick);
    assert_eq!(d.ui.typing(0).as_deref(), Some(""));
    let board = id("keyboard").at(0);
    assert!(d.ui.is_open(board));
    // begins at "g"; the first letter is a capital
    d.push(1, B::South);
    d.push(1, B::Left);
    d.push(1, B::Left);
    d.push(1, B::South);
    assert_eq!(d.app.search, "Gd");
    d.push(1, B::West);
    d.push(1, B::West);
    assert_eq!(d.app.search, "");
    // keys at the same time
    d.key(Key::KeyH);
    d.key(Key::KeyD);
    assert_eq!(d.app.search, "hd");
    assert!(d.ui.rect(id("opt-hd-graphics")).is_some(), "the hits are there while typing");
    d.push(1, B::Menu);
    assert!(!d.ui.is_open(board) && d.ui.typing(0).is_none());
    assert_eq!(d.app.search, "hd");
    // "cancel" brings back what was there
    d.push(1, B::LeftStick);
    d.push(1, B::South);
    assert_eq!(d.app.search, "hdg");
    d.push(1, B::East);
    assert_eq!(d.app.search, "hd");
}

#[test]
fn the_number_of_a_slider_is_typed() {
    let mut d = Desk::new("paper", "en", HD);
    d.plug_pad(1, 0x045e, 0x0b13);
    d.show("options");
    let volume = id("opt-music-volume");
    let number = |d: &mut Desk| {
        let r = d.ui.rect(volume).unwrap();
        (r.right() - 40.0, r.center().1)
    };
    let (x, y) = number(&mut d);
    assert_eq!(did(&d.click(x, y)), []);
    // the first digit takes the place of the old number, and the page hears of the last one
    assert_eq!(d.ui.typing(0).as_deref(), Some("70"));
    assert_eq!(did(&d.key(Key::Digit8)), []);
    assert_eq!(did(&d.key(Key::KeyX)), [], "no letters");
    d.key(Key::Digit5);
    assert_eq!(d.ui.typing(0).as_deref(), Some("85"));
    assert_eq!(did(&d.key(Key::Enter)), [(0, volume, What::Slide(85.0))]);
    assert!(d.ui.typing(0).is_none());
    // up and down, and the way back
    d.click(x, y);
    d.key(Key::ArrowUp);
    d.key(Key::ArrowUp);
    d.key(Key::ArrowDown);
    assert_eq!(d.ui.typing(0).as_deref(), Some("90"));
    assert_eq!(did(&d.key(Key::Escape)), []);
    assert!(d.ui.typing(0).is_none());
    // what is too much stays until it is right, and is nothing for whoever goes away
    d.click(x, y);
    for k in [Key::Digit2, Key::Digit0, Key::Digit0] {
        d.key(k);
    }
    assert_eq!(did(&d.key(Key::Enter)), []);
    assert_eq!(d.ui.typing(0).as_deref(), Some("200"));
    let (sx, sy) = d.at("opt-fullscreen");
    assert_eq!(did(&d.click(sx, sy)), [(0, id("opt-fullscreen"), What::Switch(false))]);
    assert!(d.ui.typing(0).is_none());
    // a controller has keys for it on the screen; they begin at the five
    d.push(1, B::Up);
    d.ui.focus(0, volume, 0);
    d.push(1, B::South);
    let board = id("keyboard").at(0);
    assert!(d.ui.is_open(board));
    d.push(1, B::South);
    assert_eq!(d.ui.typing(0).as_deref(), Some("5"));
    assert_eq!(did(&d.push(1, B::Menu)), [(0, volume, What::Slide(5.0))]);
    assert!(!d.ui.is_open(board));
}

#[test]
fn a_finger_scrolls_flicks_and_holds() {
    let phone = screens().into_iter().find(|s| s.0 == "phone").unwrap().1;
    let mut d = Desk::new("night", "de", phone);
    d.show("campaigns");
    let (x, y) = (1200.0, 800.0);
    let top = |d: &Desk| d.ui.texts().iter().find(|t| &*t.text == "Bonusmission").map_or(1e9, |t| t.at.y);
    d.finger(TouchPhase::Down, x, y);
    for i in 1..8 {
        d.finger(TouchPhase::Move, x, y - 40.0 * i as f32);
    }
    let lifted = {
        d.finger(TouchPhase::Up, x, y - 280.0);
        top(&d)
    };
    assert_eq!(d.ui.page(), id("campaigns"), "a drag presses nothing");
    let e = d.wait(1.5);
    assert!(did(&e).is_empty());
    assert!(top(&d) < lifted || lifted == 1e9, "it goes on moving");
    // a tap presses, a long touch asks for more
    d.ui.back();
    d.wait(1.0);
    let (x, y) = d.at("campaigns");
    d.finger(TouchPhase::Down, x, y);
    let mut e = d.wait(0.8);
    e.extend(d.finger(TouchPhase::Up, x, y));
    e.extend(d.wait(0.2));
    assert!(did(&e).iter().any(|e| e.2 == What::More), "{e:?}");
    d.ui.close("more");
    d.finger(TouchPhase::Down, x, y);
    d.frame();
    d.finger(TouchPhase::Up, x, y);
    d.wait(1.0);
    assert_eq!(d.ui.page(), id("campaigns"));
}

/// The help about something is there while a finger rests on it: beside or below it, and never
/// over a heading. A tap leaves none behind.
#[test]
fn a_finger_sees_help_only_while_it_rests() {
    let help = "An empty land of the size you want.";
    // (as wide as the page, under its name and above another heading)
    let nodes = move || {
        let button = |name: &str| press(name, row(vec![label("New map")]).width(Len::Units(1800.0)));
        vec![title("Map editor").id(id("title")), button("first").help(help), title("More").id(id("more")), button("second").help(help)]
    };
    let mut d = Desk::new("night", "en", Screen { touch: true, ..HD });
    d.ui.open(Page::new("tips", "own", "").with("main", Body::Own(std::rc::Rc::new(move |_| column(nodes())))));
    d.wait(1.0);
    let tip = |d: &Desk| d.ui.floating().iter().find(|t| &*t.text == help).map(|t| t.at);
    for name in ["first", "second"] {
        let (x, y) = d.at(name);
        // a tap, also one that is over before anybody looks
        for frames in [0, 1, 5] {
            d.input.devices.window(TOUCH, EventKind::Touch { finger: 1, phase: TouchPhase::Down, x, y });
            (0..frames).for_each(|_| _ = d.frame());
            d.finger(TouchPhase::Up, x, y);
            for _ in 0..20 {
                assert!(tip(&d).is_none(), "{name}, tapped for {frames} pictures");
                d.wait(0.1);
            }
        }
        d.finger(TouchPhase::Down, x, y);
        d.wait(0.8);
        let at = tip(&d).expect("the help is shown");
        for other in ["title", "more", name] {
            assert_eq!(at.cut(&d.ui.rect(id(other)).unwrap()).area(), 0.0, "{name}: over {other}");
        }
        assert!(at.bottom() > d.ui.rect(id(name)).unwrap().y, "above {name}, under the hand");
        d.finger(TouchPhase::Move, x, y - 200.0);
        d.wait(0.2);
        assert!(tip(&d).is_none(), "it goes when the finger does something else");
        d.finger(TouchPhase::Up, x, y - 200.0);
        d.wait(0.2);
    }
}

/// Help beside a map goes where it covers nothing of it: people look at that while they change something.
#[test]
fn help_leaves_the_map_open() {
    use wusel_ui::node::Fit;
    let help = "Another map with the same settings, as often as you like, until there is one that you want to play on.";
    for fit in [Fit::Land, Fit::Whole] {
        let nodes = move || {
            let die = press("die", row(vec![label("Die")]).width(Len::Units(60.0))).help(help);
            let map = wusel_ui::node::picture("map", 700.0, 420.0).fitted(fit).id(id("land"));
            vec![column(vec![space().height(Len::Units(300.0)), row(vec![space().width(Len::Units(700.0)), die, map]).gap(8.0)])]
        };
        let mut d = Desk::new("night", "en", HD);
        d.ui.open(Page::new("tips", "own", "").with("main", Body::Own(std::rc::Rc::new(move |_| column(nodes())))));
        d.wait(1.0);
        let (x, y) = d.at("die");
        d.cursor(x, y);
        d.wait(3.0);
        let at = d.ui.floating().iter().find(|t| &*t.text == help).map(|t| t.at).expect("the help is shown");
        assert_eq!(at.cut(&d.ui.rect(id("land")).unwrap()).area(), 0.0);
    }
}

/// 3000 rows: letters, pages, the end, and the strip.
#[test]
fn a_long_list() {
    let mut d = Desk::new("night", "en", HD);
    d.plug_pad(1, 0x045e, 0x0b13);
    d.show("maps");
    d.push(1, B::Up);
    d.ui.focus(0, "map list", 0);
    d.push(1, B::RightTrigger);
    // from "Amazon" and "Asian" to "Bonus"
    assert_eq!(d.ui.focused(0).unwrap().index, 300);
    d.push(1, B::LeftTrigger);
    assert_eq!(d.ui.focused(0).unwrap().index, 0);
    d.key(Key::End);
    assert_eq!(d.ui.focused(0).unwrap().index, 2999);
    d.wait(1.0);
    let last = |d: &Desk| d.ui.texts().iter().any(|t| t.text.ends_with(" 150"));
    assert!(last(&d));
    // held down it stops at the end and does not leave the list
    d.pad(1, B::Down, true);
    d.wait(1.0);
    d.pad(1, B::Down, false);
    assert_eq!(d.ui.focused(0).unwrap().id, id("map list"));
    // a mouse on the strip, at its top
    let r = d.ui.rect(id("map list")).unwrap();
    d.click(r.right() - 10.0, r.y + 8.0);
    d.wait(1.0);
    assert!(d.ui.texts().iter().any(|t| &*t.text == "Amazon campaign 1"));
    // and the wheel
    d.cursor(r.x + 60.0, r.y + 60.0);
    d.input.devices.window(wusel_input::device::MOUSE, wusel_input::device::EventKind::Wheel { dx: 0.0, dy: -3.0 });
    d.wait(1.0);
    assert!(!d.ui.texts().iter().any(|t| &*t.text == "Amazon campaign 1"));
}

/// Whoever searches on a sheet over the page sees what is found from its beginning, although they were
/// far down in the list before; whoever is in the list itself stays there.
#[test]
fn what_is_found_begins_at_the_top() {
    let mut d = Desk::new("night", "en", HD);
    d.show("maps");
    d.ui.focus(0, "map list", 0);
    d.key(Key::End);
    let first = |d: &Desk| d.ui.texts().iter().any(|t| &*t.text == "Amazon campaign 1");
    d.ui.to_top();
    d.wait(1.0);
    assert!(!first(&d));
    d.ui.open_sheet("searching", column(vec![label("Search")]).width(Len::Units(300.0)), None, Place::Center);
    d.wait(0.5);
    d.ui.to_top();
    d.ui.close("searching");
    d.wait(1.0);
    assert!(first(&d));
}

#[test]
fn another_skin_at_any_time() {
    let mut d = Desk::new("paper", "en", HD);
    d.plug_pad(1, 0x045e, 0x0b13);
    d.show("options");
    d.push(1, B::Down);
    d.ui.focus(0, "opt-auto-updates", 0);
    d.wait(0.3);
    let before = d.at("opt-auto-updates");
    for name in ["night", "paper", "night"] {
        d.ui.wear(skin(name));
        d.wait(0.3);
        assert_eq!(d.ui.theme().name, name);
        // the same page, the same place, and it still works
        assert_eq!((d.ui.page(), d.ui.focused(0).unwrap().id), (id("options"), id("opt-auto-updates")));
        assert_eq!(did(&d.push(1, B::South)).len(), 1);
        assert!(d.ui.problems().is_empty(), "{:?}", d.ui.problems());
    }
    assert_ne!(before, d.at("opt-auto-updates"), "it is arranged differently");
    // in the middle of typing and of a change of pages
    d.push(1, B::LeftStick);
    d.push(1, B::South);
    d.ui.wear(skin("paper"));
    d.frame();
    assert_eq!(d.ui.typing(0).as_deref(), Some("G"));
    d.push(1, B::Menu);
    d.push(1, B::East);
    d.ui.wear(skin("night"));
    d.wait(1.0);
    assert_eq!(d.ui.page(), id("start"));
}

/// Nothing happens: nothing is arranged, laid out or painted again.
#[test]
fn a_page_at_rest_costs_nothing() {
    for name in SKINS {
        for kind in KINDS {
            let mut d = Desk::new(name, "en", HD);
            d.plug_pad(1, 0x045e, 0x0b13);
            d.show(kind);
            d.push(1, B::Down);
            d.wait(2.0);
            let before = d.ui.work;
            for _ in 0..60 {
                d.frame();
            }
            assert_eq!(d.ui.work, before, "{name} {kind}");
            // a push paints but does not lay out; the campaigns show another
            // story then
            d.push(1, B::Down);
            assert!(d.ui.work.painted > before.painted);
            assert!(d.ui.work.laid == before.laid || kind == "campaigns", "{name} {kind}");
        }
    }
}

/// The stick for lists moves the page; the focus follows with the next push.
#[test]
fn the_other_stick_scrolls() {
    let mut d = Desk::new("night", "en", HD);
    d.plug_pad(1, 0x045e, 0x0b13);
    d.show("campaigns");
    d.push(1, B::Up);
    for _ in 0..4 {
        d.push(1, B::Up);
    }
    d.wait(0.5);
    let before = d.ui.focused(0).unwrap();
    d.axis(1, PadAxis::RightY, -1.0);
    d.wait(1.5);
    d.axis(1, PadAxis::RightY, 0.0);
    d.wait(0.5);
    assert_eq!(d.ui.focused(0), Some(before));
    d.push(1, B::Down);
    let after = d.ui.focused(0).unwrap();
    assert!(after.index != before.index, "{before:?} {after:?}");
}

/// Everything new, laid out and painted: what the first frame of a page and
/// a change of its content cost. The fastest of many runs counts, because
/// other programs only ever make it slower.
#[test]
fn a_new_page_is_quick() {
    for name in SKINS {
        for kind in ["people", "options", "campaigns", "maps"] {
            let mut d = Desk::new(name, "en", HD);
            d.plug_pad(1, 0x045e, 0x0b13);
            d.show(kind);
            d.push(1, B::Down);
            d.wait(1.0);
            let page = d.app.page(kind);
            let work = d.ui.work;
            let mut times: Vec<f64> = (0..200)
                .map(|_| {
                    let page = page.clone();
                    d.now += 1.0 / 60.0;
                    let begin = worked();
                    d.ui.set(kind, page);
                    d.ui.tick(d.now);
                    d.ui.paint(d.now);
                    (worked() - begin).as_secs_f64() * 1000.0
                })
                .collect();
            assert!(d.ui.work.laid >= work.laid + 200 && d.ui.work.painted >= work.painted + 200, "{name} {kind}: nothing measured");
            times.sort_by(f64::total_cmp);
            println!("{name} {kind}: {} texts, fastest {:.3} ms, middle {:.3} ms", d.ui.texts().len(), times[0], times[100]);
            assert!(SLOW || times[0] < 1.0, "{name} {kind}: {:.2} ms", times[0]);
        }
    }
}

/// Without movement a page is there at once, and nothing asks for more
/// frames.
#[test]
fn calm_means_no_movement() {
    for name in SKINS {
        let mut d = Desk::new(name, "en", HD);
        d.plug_pad(1, 0x045e, 0x0b13);
        d.wait(0.5);
        let page = d.app.page("options");
        d.ui.open(page.clone());
        assert!(d.ui.flight().is_some());
        d.wait(1.0);
        d.ui.back();
        d.wait(1.0);
        assert!(d.ui.flight().is_none());
        d.ui.calm = true;
        d.ui.open(page);
        d.frame();
        assert!(d.ui.flight().is_none(), "{name}");
        assert!(!d.ui.paint(d.now + 1.0 / 60.0).again, "{name}");
    }
}

/// Options as a big program has them, all in one list.
#[test]
fn a_hundred_and_fifty_options() {
    use wusel_ui::page::{Body, Entry, Value};
    for name in SKINS {
        for screen in [HD, Screen::new(1280.0, 720.0)] {
            let mut d = Desk::new(name, "de", screen);
            d.plug_pad(1, 0x045e, 0x0b13);
            d.show("options");
            let mut page = d.app.page("options");
            let make = |n: usize| {
                let value = match n % 4 {
                    0 => Value::Switch(n % 8 == 0),
                    1 => Value::Choice { names: vec!["Niedrig".into(), "Mittel".into(), "Hoch".into()], at: n % 3 },
                    2 => Value::Slider { v: n as f32 % 100.0, from: 0.0, to: 100.0, step: 5.0, unit: " %".into() },
                    _ => Value::Press("Ändern".into()),
                };
                Entry::new(id("many").at(n), &format!("Einstellung mit Namen {n}"), "Was sie bewirkt.", value)
            };
            let all: Vec<Entry> = (0..150).map(make).collect();
            for p in &mut page.parts {
                if p.slot == "main" {
                    p.body = Body::Options(all.clone().into());
                }
            }
            d.ui.set("options", page.clone());
            d.wait(0.5);
            assert_eq!(d.ui.problems(), Vec::<String>::new(), "{name}");
            // one after the other with the stick
            d.ui.focus(0, id("many").at(0), 0);
            d.push(1, B::Down);
            for _ in 0..200 {
                d.push(1, B::Down);
            }
            assert_eq!(d.ui.focused(0).map(|s| s.id), Some(id("many").at(149)), "{name}");
            d.wait(1.0);
            assert_eq!(d.ui.problems(), Vec::<String>::new(), "{name}");
            let mut times: Vec<f64> = (0..100)
                .map(|_| {
                    let page = page.clone();
                    d.now += 1.0 / 60.0;
                    let begin = worked();
                    d.ui.set("options", page);
                    d.ui.tick(d.now);
                    d.ui.paint(d.now);
                    (worked() - begin).as_secs_f64() * 1000.0
                })
                .collect();
            times.sort_by(f64::total_cmp);
            println!("{name}: 150 options, fastest {:.3} ms, middle {:.3} ms", times[0], times[50]);
            assert!(SLOW || times[0] < 2.0, "{name}: {:.2} ms", times[0]);
        }
    }
}

/// The fonts have every character of the example pages.
#[test]
fn no_character_is_missing() {
    for language in words::LANGUAGES {
        for kind in KINDS {
            for tab in 0..if kind == "options" { 7 } else { 1 } {
                let mut d = Desk::new("paper", language, HD);
                d.app.tab = tab;
                d.show(kind);
                for t in d.ui.texts() {
                    for c in t.text.chars().filter(|c| !c.is_whitespace() && !c.is_control()) {
                        let found = (0..4).any(|f| d.ui.fonts().font(f).is_some_and(|f| f.lookup_glyph_index(c) != 0));
                        assert!(found, "{language} {kind}: {c:?} in {:?}", t.text);
                    }
                }
            }
        }
    }
}

// ---- a picture to point at ----

fn with_plot(screen: Screen) -> Desk {
    use wusel_ui::{node::{Plot, plot}, page::{Body, Page}};
    let mut d = Desk::new("night", "en", screen);
    d.plug_pad(1, 0x045e, 0x0b13);
    let land = |_: &wusel_ui::screen::Room| plot("land", Plot { ratio: 2.0, ..Plot::default() }).fill();
    d.ui.open(Page::new("with a plot", "plot", "A picture").with("main", Body::Own(std::rc::Rc::new(land))));
    d.wait(1.0);
    d
}

/// What was done on the picture, places in hundredths.
fn pointed(events: &[Event]) -> Vec<(i32, i32, Grip)> {
    let of = |e: &Event| {
        let What::Point { at, grip } = e.what else { return None };
        assert_eq!(e.id, id("land"));
        Some(((at.0 * 100.0).round() as i32, (at.1 * 100.0).round() as i32, grip))
    };
    events.iter().filter_map(of).collect()
}

#[test]
fn a_mouse_points_at_a_picture() {
    let mut d = with_plot(HD);
    let r = d.ui.sheets()[0];
    assert!((r.w / r.h - 2.0).abs() < 0.02 && r.h > 300.0, "{r:?}");
    let at = |x: f32, y: f32| (r.x + r.w * x, r.y + r.h * y);
    let (x, y) = at(0.25, 0.5);
    assert_eq!(pointed(&d.cursor(x, y)), [(25, 50, Grip::Over)]);
    assert_eq!(pointed(&d.button(true)), [(25, 50, Grip::Down)]);
    let (x, y) = at(0.5, 0.75);
    assert_eq!(pointed(&d.cursor(x, y)), [(50, 75, Grip::Move)]);
    // it is held also beside the picture
    let (x, y) = at(1.1, -0.1);
    assert_eq!(pointed(&d.cursor(x, y)), [(100, 0, Grip::Move)]);
    assert_eq!(pointed(&d.button(false)), [(100, 0, Grip::Up)]);
    assert!(pointed(&d.frame()).is_empty());
    let (x, y) = at(0.1, 0.1);
    assert_eq!(pointed(&d.cursor(x, y)), [(10, 10, Grip::Over)]);
}

#[test]
fn a_finger_points_at_a_picture() {
    let phone = screens().into_iter().find(|s| s.0 == "phone").unwrap().1;
    let mut d = with_plot(phone);
    let r = d.ui.sheets()[0];
    let at = |x: f32, y: f32| (r.x + r.w * x, r.y + r.h * y);
    let mut all = Vec::new();
    for (phase, x) in [(TouchPhase::Down, 0.2), (TouchPhase::Move, 0.4), (TouchPhase::Move, 0.6), (TouchPhase::Up, 0.6)] {
        let (x, y) = at(x, 0.5);
        all.extend(pointed(&d.finger(phase, x, y)));
    }
    let grips: Vec<Grip> = all.iter().map(|p| p.2).filter(|g| *g != Grip::Over).collect();
    assert_eq!((grips.first(), grips.last()), (Some(&Grip::Down), Some(&Grip::Up)), "{all:?}");
    assert!(all.iter().any(|p| p.0 == 20 && p.2 == Grip::Down) && all.last().unwrap().0 == 60, "{all:?}");
}

#[test]
fn a_controller_points_at_a_picture() {
    let mut d = with_plot(HD);
    d.push(1, B::Down);
    d.ui.focus(0, "land", 0);
    // first onto the picture, into its middle
    assert_eq!(pointed(&d.push(1, B::South)), [(50, 50, Grip::Over)]);
    let moved = pointed(&d.push(1, B::Right));
    assert!(matches!(moved[..], [(51, 50, Grip::Over)]), "{moved:?}");
    assert_eq!(pointed(&d.push(1, B::South)).iter().map(|p| p.2).collect::<Vec<_>>(), [Grip::Down, Grip::Up]);
    // the stick: held and moved, then given up
    d.pad(1, B::South, true);
    d.frame();
    d.axis(1, PadAxis::LeftX, 1.0);
    // (picture by picture: how far it goes in how many steps is what counts here)
    let all = pointed(&(0..36).flat_map(|_| d.frame()).collect::<Vec<_>>());
    assert!(all.len() > 5 && all.iter().all(|p| p.2 == Grip::Move) && all.last().unwrap().0 > 55, "{all:?}");
    d.axis(1, PadAxis::LeftX, 0.0);
    d.frame();
    assert_eq!(pointed(&d.push(1, B::East)).iter().map(|p| p.2).collect::<Vec<_>>(), [Grip::Cancel]);
    d.pad(1, B::South, false);
    d.frame();
    // off the picture, and only then off the page
    d.push(1, B::East);
    assert_eq!(d.ui.page(), id("with a plot"));
    d.push(1, B::East);
    d.wait(1.0);
    assert_eq!(d.ui.page(), id("start"));
}

// ---- a chart to read ----

const TIMES: [f32; 5] = [0.0, 0.25, 0.5, 0.75, 1.0];

fn with_chart(screen: Screen, names: bool) -> Desk {
    use wusel_ui::{node::{Chart, Curve, Kind, Node}, page::{Body, Page}};
    let mut d = Desk::new("night", "en", screen);
    d.plug_pad(1, 0x045e, 0x0b13);
    let curve = |n: usize| Curve {
        color: [200, 40 * n as u8, 40, 255],
        text: n.to_string().into(),
        name: if names { format!("Player {n}").into() } else { "".into() },
        points: TIMES.iter().map(|x| (*x, x * n as f32 / 3.0)).collect(),
        strong: n == 1,
    };
    let chart = Chart { curves: (1..4).map(curve).collect(), up: vec![(0.0, "0".into()), (1.0, "1200".into())], reads: true, ..Chart::default() };
    let chart = std::rc::Rc::new(chart);
    let main = move |_: &wusel_ui::screen::Room| column(vec![press("above", label("Above")), Node::new(Kind::Chart(chart.clone())).id("land").fill()]).fill();
    d.ui.open(Page::new("with a chart", "plot", "A chart").with("main", Body::Own(std::rc::Rc::new(main))));
    d.wait(1.0);
    d
}

/// The numbers at the left and the names at the right are not a part of the time.
#[test]
fn a_mouse_reads_a_chart() {
    for names in [false, true] {
        let mut d = with_chart(HD, names);
        let r = d.ui.sheets()[0];
        let mut places = Vec::new();
        for n in 0..=100 {
            let x = r.x + r.w * n as f32 / 100.0;
            places.extend(pointed(&d.cursor(x.min(r.right() - 1.0), r.y + r.h / 2.0)));
        }
        let first = places.iter().filter(|p| p.0 == 0).count();
        let last = places.iter().filter(|p| p.0 == 100).count();
        assert!((2..20).contains(&first) && (2..35).contains(&last), "{names}: {first} {last}");
        assert!(places.windows(2).all(|w| w[0].0 <= w[1].0) && places.iter().all(|p| p.2 == Grip::Over), "{places:?}");
        // (and when it goes elsewhere, that is said once)
        let gone = pointed(&d.cursor(1.0, 1.0));
        assert!(gone.len() == 1 && gone[0].2 == Grip::Cancel && pointed(&d.cursor(2.0, 2.0)).is_empty(), "{gone:?}");
    }
}

/// What everybody had then stands to the right of that moment, and only where it has no room there to the left: over it
/// nobody sees which one it is, and at the other end nobody looks for it.
#[test]
fn numbers_stand_beside_the_moment() {
    use wusel_ui::{node::{Chart, Kind, Node, stack}, page::{Body, Page}, theme::Plate};
    for screen in [HD, Screen { w: 1280.0, h: 720.0, ..HD }] {
        for x in [0.0, 0.2, 0.49, 0.51, 0.8, 1.0] {
            let mut d = Desk::new("night", "en", screen);
            let main = move |_: &wusel_ui::screen::Room| {
                let chart = std::rc::Rc::new(Chart { at: Some(x), up: vec![(0.0, "0".into())], ..Chart::default() });
                let says = column(vec![label("12:00"), label("Anna 1200")]).plate(Plate::Bubble).anchor(0.0, 0.12).id("says");
                stack(vec![Node::new(Kind::Chart(chart)).id("land").fill(), says]).fill()
            };
            d.ui.open(Page::new("with a chart", "plot", "A chart").with("main", Body::Own(std::rc::Rc::new(main))));
            d.wait(1.0);
            let (chart, says) = (d.ui.rect(id("land")).unwrap(), d.ui.rect(id("says")).unwrap());
            // (the field begins a little to the right, after the numbers of the lines)
            let moment = chart.x + chart.w * x;
            let off = if x < 0.9 { says.x - moment } else { moment - says.right() };
            assert!((-chart.w * 0.03..chart.w * 0.08).contains(&off), "{x}: {says:?} in {chart:?}");
            assert!(chart.holds(&says, 1.0), "{x}: {says:?} in {chart:?}");
        }
    }
}

/// The numbers of a moment lie over the curves: a name or a time that would look out from below them is left out, the
/// others stay. And the numbers on the discs are as large as other small texts, also those of two digits.
#[test]
fn no_text_of_a_chart_looks_out_from_below_the_numbers() {
    use wusel_ui::{node::{Chart, Curve, Kind, Node, stack}, page::{Body, Page}, screen::Room, theme::Plate};
    let far = |t: usize| std::rc::Rc::<str>::from(format!("{} min", t * 10));
    let of = |first: usize, screen: Screen, wide: usize| {
        let curve = |n: usize| Curve {
            color: [200, 40, 25 * (n - first) as u8, 255],
            text: n.to_string().into(),
            name: format!("Player {n}").into(),
            points: TIMES.iter().map(|x| (*x, x * (n - first) as f32 / 8.0)).collect(),
            strong: false,
        };
        let chart = std::rc::Rc::new(Chart {
            curves: (first..first + 8).map(curve).collect(),
            up: vec![(0.0, "0".into()), (0.5, "600".into()), (1.0, "1200".into())],
            along: (0..=6).map(|t| (t as f32 / 6.0, far(t))).collect(),
            marks: vec![(1.0, "Decided".into())],
            at: Some(0.6),
            ..Chart::default()
        });
        let mut d = Desk::new("night", "en", screen);
        let main = move |_: &Room| {
            let says = (0..wide).map(|_| label("12:00 Anna 1200")).collect();
            stack(vec![Node::new(Kind::Chart(chart.clone())).fill(), column(says).plate(Plate::Bubble).anchor(0.0, 0.12)]).fill()
        };
        d.ui.open(Page::new("with a chart", "plot", "A chart").with("main", Body::Own(std::rc::Rc::new(main))));
        d.wait(1.0);
        d
    };
    for screen in [HD, Screen { w: 1280.0, h: 720.0, ..HD }, Screen::new(3840.0, 2160.0).tv()] {
        for first in [1, 41] {
            for lines in [1, 6, 14] {
                let d = of(first, screen, lines);
                assert_eq!(d.ui.problems(), Vec::<String>::new(), "{first} {lines}");
                let reads = |t: &str| d.ui.texts().iter().any(|x| &*x.text == t);
                // (the box stands to the right of that moment and ends before all of these)
                assert!(reads("60 min") && reads("Decided") && reads(&format!("{first}")), "{first} {lines}");
                let small: Vec<_> = d.ui.texts().iter().filter(|t| t.size + 0.5 < screen.least()).collect();
                assert!(small.is_empty(), "{first}: {small:?}");
            }
        }
    }
}

/// Left and right read it number by number; up, down and "back" need no way out of it first.
#[test]
fn a_controller_reads_a_chart() {
    let mut d = with_chart(HD, true);
    d.push(1, B::Down);
    d.ui.focus(0, "land", 0);
    let places = |e: Vec<Event>| pointed(&e).iter().map(|p| p.0).collect::<Vec<_>>();
    // (from the end, where a match is now)
    assert_eq!(places(d.push(1, B::Left)).last(), Some(&75));
    assert_eq!(places(d.push(1, B::Left)), [50]);
    assert_eq!(places(d.push(1, B::Right)), [75]);
    // (and that moment can be chosen)
    let chosen = pointed(&d.push(1, B::South));
    assert_eq!(chosen, [(75, 50, Grip::Down), (75, 50, Grip::Up)]);
    assert_eq!(places(d.push(1, B::Up)), [0; 0]);
    let pressed = d.push(1, B::South);
    assert!(pressed.iter().any(|e| e.id == id("above") && e.what == What::Press), "{pressed:?}");
    d.ui.focus(0, "land", 0);
    d.push(1, B::Left);
    d.push(1, B::East);
    d.wait(1.0);
    assert_eq!(d.ui.page(), id("start"));
}

/// Shares of a whole are read like curves; a chart that nobody can read takes no pointer.
#[test]
fn shares_are_read_like_curves() {
    use wusel_ui::{node::{Chart, Curve, chart}, page::{Body, Page}};
    let curve = |n: usize| Curve { color: [200, 40 * n as u8, 40, 255], text: n.to_string().into(), points: TIMES.iter().map(|x| (*x, n as f32 / 3.0)).collect(), ..Curve::default() };
    for (filled, reads) in [(false, true), (true, true), (true, false)] {
        let c = Chart { curves: (1..4).map(curve).collect(), up: vec![(0.0, "0 %".into()), (1.0, "100 %".into())], at: Some(0.5), filled, reads, ..Chart::default() };
        let mut d = Desk::new("night", "en", HD);
        d.ui.open(Page::new("with a chart", "plot", "A chart").with("main", Body::Own(std::rc::Rc::new(move |_| chart(c.clone()).id("land").fill()))));
        d.wait(1.0);
        assert_eq!(d.ui.problems(), Vec::<String>::new());
        let sheets = d.ui.sheets();
        assert_eq!(sheets.len(), usize::from(reads));
        if let Some(r) = sheets.first() {
            assert_eq!(pointed(&d.cursor(r.x + 1.0, r.y + r.h / 2.0)).first().map(|p| p.0), Some(0));
        }
    }
}

/// Of several boxes with the numbers of a moment the first one that has room over the chart is shown.
#[test]
fn a_box_over_a_chart_has_room_there() {
    use wusel_ui::{node::{Chart, Curve, chart, label, stack}, page::{Body, Page}, theme::Plate};
    let curve = Curve { color: [200, 40, 40, 255], text: "1".into(), points: vec![(0.0, 0.2), (1.0, 0.8)], ..Curve::default() };
    // (the names of the times and of the heights are left out below the box, not the other way round)
    let along = (0..=10).map(|n| (n as f32 / 10.0, format!("{n} min").into())).collect();
    let field = Chart { curves: vec![curve], up: vec![(0.0, "0".into()), (0.5, "50".into()), (1.0, "100".into())], along, at: Some(0.5), reads: true, ..Chart::default() };
    let shown = |high: f32| {
        let field = field.clone();
        let mut d = Desk::new("night", "en", HD);
        let says = |n: usize| column((0..n).map(|i| label(&format!("{i} of {n}"))).collect()).plate(Plate::Bubble);
        let all = move |_: &wusel_ui::screen::Room| {
            let over = stack([chart(field.clone()).id("land").fill()].into_iter().chain([12, 4, 1].map(says)).collect());
            column(vec![over.fill().height(Len::Units(high)), space()]).fill()
        };
        d.ui.open(Page::new("with a box", "plot", "A chart").with("main", Body::Own(std::rc::Rc::new(all))));
        d.wait(1.0);
        assert_eq!(d.ui.problems(), Vec::<String>::new(), "{high}");
        let texts: Vec<String> = d.ui.texts().iter().filter(|t| t.text.contains(" of ")).map(|t| t.text.to_string()).collect();
        texts.first().map(|t| t.rsplit(' ').next().unwrap().parse::<usize>().unwrap()).filter(|n| *n == texts.len())
    };
    assert_eq!([700.0, 300.0, 110.0].map(shown), [Some(12), Some(4), Some(1)]);
}

/// The name of what is chosen takes two lines if it is too long for one and they have room.
#[test]
fn a_long_name_takes_two_lines() {
    use wusel_ui::{node::choice, page::{Body, Page}, screen::Room};
    let long = "The Long Way from the Old Harbour";
    let mut d = Desk::new("night", "en", HD);
    let pick = move |_: &Room| {
        let one = choice(&["Short", long], 1).id("pick").width(Len::Units(400.0)).height(Len::Units(84.0));
        column(vec![one, space()]).fill()
    };
    d.ui.open(Page::new("long names", "plot", "Names").with("main", Body::Own(std::rc::Rc::new(pick))));
    d.wait(1.0);
    let t = d.ui.texts().iter().find(|t| &*t.text == long).expect("the name is not there");
    assert!(t.fits && t.at.h > 1.5 * t.size, "{:?}, size {}: {:?}", t.at, t.size, d.ui.problems());
}

/// The button before the filters names those that are set, or else what there is.
#[test]
fn the_button_of_the_filters() {
    use wusel_ui::page::{Entry, Value, filters};
    let of = |name: &str, names: [&str; 2], at: usize| {
        let names = names.iter().map(|n| std::rc::Rc::from(*n)).collect();
        Entry { changed: at > 0, ..Entry::new(id(name), name, "", Value::Choice { names, at }) }
    };
    let (players, size) = (["Any number", "4 players"], ["Any size", "Small"]);
    assert_eq!(filters(&[of("Players", players, 0), of("Size", size, 0)]), "Players, Size");
    assert_eq!(filters(&[of("Players", players, 1), of("Size", size, 0)]), "4 players");
    assert_eq!(filters(&[of("Players", players, 1), of("Size", size, 1)]), "4 players, Small");
}
