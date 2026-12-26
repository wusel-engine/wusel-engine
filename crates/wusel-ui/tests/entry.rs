// SPDX-License-Identifier: GPL-3.0-or-later

//! Writing with the keyboard that a phone or tablet has itself: who gets it, what it says, and that
//! it covers nothing somebody needs.

use crate::desk::{Desk, SKINS, screens};
use wusel_input::{
    device::{EventKind, KEYBOARD, PadButton as B, TouchPhase},
    entry::{Entry, Kind},
};
use wusel_ui::{
    node::{Id, Len, Node, button, column, field, head, id, label, row, space},
    page,
    screen::Screen,
    theme::Plate,
    ui::{Event, Place, What},
};

fn phone() -> Screen {
    screens().into_iter().find(|s| s.0 == "phone").unwrap().1
}

/// The same phone, held upright.
fn upright() -> Screen {
    Screen::new(1080.0, 2400.0).touched(15.7)
}

fn desk(skin: &str, screen: Screen) -> Desk {
    let mut d = Desk::new(skin, "en", screen);
    d.ui.system_keyboard = true;
    d
}

fn tap(d: &mut Desk, what: impl Into<Id>) -> Vec<Event> {
    let (x, y) = d.at(what);
    let mut out = d.finger(TouchPhase::Down, x, y);
    out.extend(d.finger(TouchPhase::Up, x, y));
    out.extend(d.wait(0.4));
    out
}

/// What the system's keyboard writes.
fn write(d: &mut Desk, all: &str) -> Vec<Event> {
    for e in wusel_input::entry::pieces(all) {
        d.input.devices.window(KEYBOARD, e);
    }
    d.frame()
}

fn say(d: &mut Desk, what: Entry) -> Vec<Event> {
    d.input.devices.window(KEYBOARD, EventKind::Entry(what));
    d.frame()
}

fn whats(events: &[Event]) -> Vec<What> {
    events.iter().filter(|e| e.what != What::Focus).map(|e| e.what.clone()).collect()
}

fn board(d: &Desk) -> bool {
    d.ui.is_open(id("keyboard").at(0))
}

/// A dialog with a field, as high as it is wanted.
fn ask(above: f32) -> Node {
    let buttons = row(vec![button("no", "Cancel"), button("yes", "OK").plate(Plate::Main)]).gap(16.0);
    column(vec![head("A new name"), space().height(Len::Units(above)), label("Name"), field("Winter", "Name", 40).id("name").wide(), buttons]).gap(12.0)
}

#[test]
fn a_finger_gets_the_keyboard_of_the_system() {
    let mut d = desk("night", phone());
    d.show("options");
    tap(&mut d, "search");
    assert!(!board(&d));
    let f = d.ui.wanted_entry().expect("somebody writes");
    assert_eq!((&*f.text, f.kind), ("", Kind::Words));
    // words as they come, and a correction of what was written before
    write(&mut d, "Musk");
    let back = [Entry::End, Entry::Erase, Entry::Erase].map(Entry::mark);
    write(&mut d, &format!("{}ßik", back.iter().collect::<String>()));
    assert_eq!(d.ui.typing(0).as_deref(), Some("Mußik"));
    assert_eq!(d.app.search, "Mußik");
    assert_eq!(d.ui.wanted_entry().unwrap().text, "Mußik");
    // the same field all the time, for the keyboard, and another one the next time
    assert_eq!(d.ui.wanted_entry().unwrap().id, f.id);
    assert!(whats(&say(&mut d, Entry::Done)).contains(&What::Done));
    assert!(d.ui.wanted_entry().is_none() && d.ui.typing(0).is_none());
    tap(&mut d, "search");
    assert_ne!(d.ui.wanted_entry().unwrap().id, f.id);
}

#[test]
fn a_mouse_gets_it_as_well() {
    let mut d = desk("paper", phone());
    d.show("options");
    let (x, y) = d.at("search");
    d.click(x, y);
    assert!(d.ui.wanted_entry().is_some() && !board(&d));
}

/// Our digits are larger than those above its letters.
#[test]
fn a_number_has_our_digits() {
    let mut d = desk("night", phone());
    d.show("options");
    tap(&mut d, "search");
    d.ui.type_in(0, "opt-music-volume");
    d.wait(0.4);
    assert!(board(&d) && d.ui.wanted_entry().is_none());
    assert_eq!(d.ui.typing(0).as_deref(), Some("70"));
}

/// The button that takes a change back is large enough for a finger, beside what it belongs to also
/// where that stands below its name, and its place is there before: nothing moves away under it.
#[test]
fn a_change_is_taken_back_with_a_finger() {
    for (skin, screen) in SKINS.into_iter().flat_map(|s| [(s, phone()), (s, upright())]) {
        let mut d = desk(skin, screen);
        d.show("options");
        let mut slider = |changed: bool| {
            let value = page::Value::Slider { v: 4.0, from: 0.0, to: 9.0, step: 1.0, unit: "%".into() };
            let mut e = page::Entry::new("speed", "How fast everybody is at their work", "", value);
            (e.changed, e.undo) = (changed, Some((id("back"), "It was 3".into())));
            d.ui.set("options", column(vec![wusel_ui::skin::entry(&e)]).wide());
            d.wait(0.5);
            assert_eq!(d.ui.problems(), Vec::<String>::new(), "{skin}");
            let words: Vec<_> = d.ui.texts().iter().map(|t| (t.text.clone(), t.at)).collect();
            (words, d.ui.rect(id("back")))
        };
        let (before, none) = slider(false);
        let (after, back) = slider(true);
        let on = format!("{skin} {} x {}", screen.w, screen.h);
        assert!(before.len() == 2 && none.is_none(), "{on}: {before:?}");
        assert_eq!(before, after, "{on}");
        let (back, number) = (back.unwrap(), after[1].1);
        assert!(back.w >= 9.0 * 15.7 && back.h >= 9.0 * 15.7, "{on}: {back:?}");
        assert!(back.x >= number.right() && back.y < number.y && back.bottom() > number.bottom(), "{on}: {back:?}, {number:?}");
        let below = number.y > after[0].1.bottom();
        assert_eq!(below, screen.w < screen.h, "{on}: {after:?}");
    }
}

#[test]
fn a_controller_gets_our_letters() {
    let mut d = desk("night", phone());
    d.plug_pad(1, 0x045e, 0x0b13);
    d.show("options");
    d.push(1, B::LeftStick);
    assert!(board(&d) && d.ui.wanted_entry().is_none());
    d.push(1, B::South);
    assert_eq!(d.app.search, "G");
    d.push(1, B::Menu);
    // and whoever puts it away and takes the finger gets the other one
    tap(&mut d, "search");
    assert!(!board(&d));
    assert_eq!(d.ui.wanted_entry().unwrap().text, "G");
}

/// On Windows and Linux.
#[test]
fn a_finger_gets_our_letters_where_the_system_has_none() {
    let mut d = desk("night", phone());
    d.ui.system_keyboard = false;
    d.show("options");
    tap(&mut d, "search");
    assert!(board(&d) && d.ui.wanted_entry().is_none());
}

/// Back puts the keyboard away, not the page, and nothing is lost or sent.
#[test]
fn who_puts_it_away_stays_where_they_are() {
    let mut d = desk("night", phone());
    d.show("options");
    tap(&mut d, "search");
    write(&mut d, "hd");
    let e = say(&mut d, Entry::Closed);
    assert_eq!(whats(&e), [What::Left]);
    d.wait(0.5);
    assert!(d.ui.wanted_entry().is_none());
    assert_eq!((d.ui.page(), d.app.search.as_str()), (id("options"), "hd"));
}

/// Wherever the field is, it is above the keyboard, with its name and the button that goes on; and
/// everything can be pressed where it is seen.
#[test]
fn a_dialog_goes_up() {
    for (skin, screen) in SKINS.into_iter().flat_map(|s| [(s, phone()), (s, upright())]) {
        for above in [0.0, 150.0, 300.0] {
            let mut d = desk(skin, screen);
            d.ui.open_sheet("ask", ask(above), None, Place::Center);
            d.wait(0.5);
            let was = d.ui.rect(id("name")).unwrap();
            tap(&mut d, "name");
            let free = screen.h / 2.0;
            d.ui.covered(screen.h - free);
            d.wait(0.6);
            let name = d.ui.rect(id("name")).unwrap();
            let on = format!("{skin} {} x {}, {above}: {name:?}", screen.w, screen.h);
            assert!(name.y >= 0.0 && name.bottom() <= free, "{on}");
            assert!(name.y <= was.y, "{on}: it never goes down");
            let yes = d.ui.rect(id("yes")).unwrap();
            assert!(yes.bottom() <= free, "{on}, OK at {yes:?}");
            // no further than it has to
            assert!(was.y == name.y || yes.bottom() > free - screen.h * 0.06, "{on}, OK at {yes:?}");
            let e = tap(&mut d, "yes");
            assert!(e.iter().any(|e| e.id == id("yes") && e.what == What::Press), "{on}: {e:?}");
            // and back, once the keyboard is gone
            say(&mut d, Entry::Closed);
            d.ui.covered(0.0);
            d.wait(0.6);
            assert_eq!(d.ui.rect(id("name")).map(|r| r.y), Some(was.y), "{on}");
        }
    }
}

/// A turned phone, or a keyboard of another height: the text is still there, and the field in view.
#[test]
fn the_screen_can_be_turned_meanwhile() {
    let mut d = desk("paper", phone());
    d.show("options");
    tap(&mut d, "search");
    write(&mut d, "gra");
    for (screen, part) in [(upright(), 0.4), (phone(), 0.55), (phone(), 0.3)] {
        d.ui.set_screen(screen);
        d.ui.covered(screen.h * part);
        d.wait(0.6);
        assert_eq!(d.ui.wanted_entry().unwrap().text, "gra");
        let r = d.ui.rect(id("search")).unwrap();
        assert!(r.y >= 0.0 && r.bottom() <= screen.h * (1.0 - part), "{r:?}");
    }
}
