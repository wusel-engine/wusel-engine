// SPDX-License-Identifier: GPL-3.0-or-later

//! The fields of all pages on a phone that has its own keyboard, in every look: it is what a finger
//! gets, and it covers none of them.

use crate::{
    desk::Desk,
    looks::{LOOKS, wear},
};
use wusel_input::{
    device::{EventKind, KEYBOARD, PadButton as B},
    entry::{Entry, Kind},
};
use wusel_menu::{KINDS, sample, world::World};
use wusel_ui::{geom::Sides, node::Id, screen::Screen, ui::What};

/// Lying and upright.
fn phones() -> [Screen; 2] {
    let safe = Sides { left: 96.0, bottom: 40.0, ..Default::default() };
    [Screen { safe, ..Screen::new(2400.0, 1080.0) }.touched(15.7), Screen::new(1080.0, 2400.0).touched(15.7)]
}

fn desk(look: &str, screen: Screen, world: World) -> Desk {
    let mut d = Desk::new(if look == "paper" { look } else { "night" }, "de", screen, world);
    wear(&mut d, look, "de");
    d.ui.system_keyboard = true;
    d
}

/// Somebody taps a field and the keyboard comes in: what is wrong then.
fn write_in(d: &mut Desk, field: Id) -> Option<String> {
    let screen = d.ui.screen();
    let name = d.menu.name_of(field);
    // (further down a finger would scroll there first)
    d.ui.focus(0, field, 0);
    d.wait(0.5);
    let Some(at) = d.at(field) else { return Some(format!("{name} is nowhere")) };
    d.tap_at(at, 0.0);
    d.wait(0.3);
    if d.ui.wanted_entry().is_none() || d.ui.is_open(Id::from("keyboard").at(0)) {
        return Some(format!("{name} at {at:?} does not ask for the keyboard of the system"));
    }
    let mut wrong = None;
    // half of the screen, or what the usual one leaves of a phone that lies; and whatever is written,
    // the field stays in view
    for (part, letter) in [(0.5, ""), (0.36, ""), (0.36, "ä")] {
        let free = screen.h * part;
        d.ui.covered(screen.h - free);
        if !letter.is_empty() {
            d.input.devices.window(KEYBOARD, EventKind::Text(letter.into()));
        }
        d.wait(0.6);
        let r = d.ui.rect(field)?;
        // (the one for a report is as high as all the room there is)
        if r.y < -5.0 || r.y + r.h.min(free * 0.6) > free {
            wrong = wrong.or(Some(format!("{name} is covered with {part} of the screen left, {letter:?}: {r:?}")));
        }
    }
    d.input.devices.window(KEYBOARD, EventKind::Entry(Entry::Closed));
    d.frame();
    d.ui.covered(0.0);
    d.wait(0.5);
    if d.ui.wanted_entry().is_some() {
        return Some(format!("{name} does not let go"));
    }
    wrong
}

#[test]
fn no_field_is_covered() {
    let worlds: [(&str, fn() -> World); 2] = [("full", sample::full), ("room", sample::room_world)];
    let worlds = &worlds;
    let found: Vec<(usize, Vec<String>)> = std::thread::scope(|s| {
        let one = |look: &'static str, screen: Screen| {
            s.spawn(move || {
                let (mut n, mut out) = (0, Vec::new());
                for (world, make) in worlds {
                    for kind in KINDS.into_iter().filter(|k| *k != "mind" && (*world == "full" || ["free", "people"].contains(k))) {
                        let mut d = desk(look, screen, make());
                        d.show(kind);
                        for field in d.ui.fields() {
                            n += 1;
                            let on = format!("{look} {} x {} {world} {kind}", screen.w, screen.h);
                            out.extend(write_in(&mut d, field).map(|w| format!("{on}: {w}")));
                            if d.menu.page() != kind {
                                out.push(format!("{on}: writing leads to {}", d.menu.page()));
                                break;
                            }
                        }
                    }
                }
                (n, out)
            })
        };
        let all: Vec<_> = LOOKS.into_iter().flat_map(|l| phones().map(|p| (l, p))).map(|(l, p)| one(l, p)).collect();
        all.into_iter().map(|t| t.join().unwrap()).collect()
    });
    let wrong: Vec<&String> = found.iter().flat_map(|f| &f.1).collect();
    assert!(wrong.is_empty(), "{} mistakes:\n{}", wrong.len(), wrong.iter().take(60).map(|s| s.as_str()).collect::<Vec<_>>().join("\n"));
    assert!(found.iter().all(|f| f.0 >= 5), "there are fields on the pages: {:?}", found.iter().map(|f| f.0).collect::<Vec<_>>());
}

/// The name of a savegame, with the buttons below it: all of that is above the keyboard.
#[test]
fn a_question_with_a_field() {
    for (look, screen) in LOOKS.into_iter().flat_map(|l| phones().map(|p| (l, p))) {
        let mut d = desk(look, screen, sample::full());
        d.show("saves");
        d.say("rename", What::Press);
        d.wait(0.5);
        let at = d.at("text").expect("the field for the name");
        d.tap_at(at, 0.0);
        assert_eq!(d.ui.wanted_entry().map(|f| f.kind), Some(Kind::Words), "{look}");
        d.ui.covered(screen.h / 2.0);
        d.wait(0.6);
        let free = screen.h / 2.0;
        let (field, save) = (d.ui.rect("text".into()).unwrap(), d.ui.rect("answer:1".into()).unwrap());
        let on = format!("{look} {} x {}, the field: {field:?}, the button: {save:?}", screen.w, screen.h);
        assert!(field.y >= 0.0 && field.bottom() <= free, "{on}");
        assert!(save.bottom() <= free, "{on}");
        d.input.devices.window(KEYBOARD, EventKind::Text("ß".into()));
        d.input.devices.window(KEYBOARD, EventKind::Entry(Entry::Done));
        d.frame();
        let at = d.at("answer:1").unwrap();
        d.tap_at(at, 0.0);
        d.wait(0.3);
        assert_eq!(d.asked(|o| matches!(o, wusel_menu::Out::RenameSave { name, .. } if name.ends_with('ß'))), 1, "{look}");
    }
}

/// The name of a new savegame of the match below the page, with the button that saves it.
#[test]
fn the_name_of_a_match() {
    for (look, screen) in LOOKS.into_iter().flat_map(|l| phones().map(|p| (l, p))) {
        let mut d = desk(look, screen, World { bare: true, ..sample::full() });
        d.menu.open_saving(&mut d.ui, false);
        d.wait(0.5);
        let at = d.at("save-name").expect("the field for the name");
        d.tap_at(at, 0.0);
        let entry = d.ui.wanted_entry().expect("the keyboard of the system");
        assert_eq!((entry.kind, entry.most), (Kind::Words, 40), "{look}");
        let free = screen.h / 2.0;
        d.ui.covered(free);
        d.wait(0.6);
        for id in ["save-name", "save"] {
            let r = d.ui.rect(id.into()).unwrap();
            assert!(r.y >= 0.0 && r.bottom() <= free, "{look} {} x {}, {id}: {r:?}", screen.w, screen.h);
        }
        d.input.devices.window(KEYBOARD, EventKind::Text("ß".into()));
        d.input.devices.window(KEYBOARD, EventKind::Entry(Entry::Done));
        d.frame();
        let at = d.at("save").unwrap();
        d.tap_at(at, 0.0);
        d.wait(0.3);
        assert_eq!(d.asked(|o| matches!(o, wusel_menu::Out::SaveMatch(name) if name.ends_with('ß'))), 1, "{look}");
    }
}

/// Codes are not corrected and not spelled with a capital, and a controller gets our letters.
#[test]
fn codes_and_controllers() {
    let screen = phones()[0];
    let mut d = desk("living", screen, sample::full());
    d.show("generator");
    let seed = Id::from("seed");
    if d.ui.fields().contains(&seed) {
        d.ui.focus(0, seed, 0);
        d.wait(0.5);
        let at = d.at(seed).unwrap();
        d.tap_at(at, 0.0);
        assert_eq!(d.ui.wanted_entry().map(|f| f.kind), Some(Kind::Code));
    }
    let mut d = desk("living", screen, sample::full());
    d.plug_pad(1);
    d.show("saves");
    d.click("rename");
    d.ui.focus(0, "text", 0);
    d.push(1, B::South);
    d.push(1, B::South);
    assert!(d.ui.wanted_entry().is_none());
    assert!(d.ui.is_open(Id::from("keyboard").at(0)), "our letters for a controller");
}
