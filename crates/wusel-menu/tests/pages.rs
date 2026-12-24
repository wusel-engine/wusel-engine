// SPDX-License-Identifier: GPL-3.0-or-later

//! Every page in every size, skin and language, with a lot of data and with
//! nearly none: nothing is cut, everything can be reached, back leads back.

mod desk;

use desk::{Desk, LANGUAGES, SKINS, screens};
use wusel_input::{device::PadButton as B, key::Key};
use wusel_menu::{KINDS, sample, world::World};
use wusel_ui::{
    draw::Cmd,
    node::Id,
    page::{Body, Cell, Value},
    screen::Screen,
    ui::What,
};

const WORLDS: [(&str, fn() -> World); 5] =
    [("full", sample::full), ("empty", sample::empty), ("room", sample::room_world), ("crowd", sample::crowd_world), ("many", sample::many)];

/// Kinds that a world has something to say about.
fn kinds(world: &str) -> Vec<&'static str> {
    let some: &[&str] = match world {
        "room" => &["free", "people", "starts", "repeat", "modes"],
        "crowd" => &["free", "starts", "repeat", "result"],
        "many" => &["options", "preset", "presets", "numbers"],
        _ => &KINDS,
    };
    KINDS.into_iter().filter(|k| *k != "mind" && some.contains(k)).collect()
}

/// The sizes to try; `WUSEL_SIZES=phone,deck` for some of them.
fn sizes() -> Vec<(&'static str, Screen)> {
    let some = std::env::var("WUSEL_SIZES").unwrap_or_default();
    screens().into_iter().filter(|s| some.is_empty() || some.split(',').any(|x| x == s.0)).collect()
}

/// One thread per size.
fn everywhere(worlds: &[&str], check: impl Fn(&mut Desk, &str) -> Vec<String> + Sync) {
    everywhere_in(worlds, &SKINS, check);
}

fn everywhere_in(worlds: &[&str], skins: &[&'static str], check: impl Fn(&mut Desk, &str) -> Vec<String> + Sync) {
    let wrong: Vec<String> = std::thread::scope(|s| {
        let check = &check;
        let one = |(size, screen): (&'static str, Screen)| {
            s.spawn(move || {
                let mut out = Vec::new();
                for (world, make) in WORLDS.iter().filter(|w| worlds.contains(&w.0)) {
                    for (skin, language) in skins.iter().flat_map(|s| LANGUAGES.map(|l| (*s, l))) {
                        for kind in kinds(world) {
                            let mut d = Desk::new(skin, language, screen, make());
                            d.plug_pad(1);
                            d.show(kind);
                            out.extend(check(&mut d, kind).into_iter().map(|p| format!("{kind} {world} {skin} {size} {language}: {p}")));
                        }
                    }
                }
                out
            })
        };
        let all: Vec<_> = sizes().into_iter().map(one).collect();
        all.into_iter().flat_map(|t| t.join().unwrap()).collect()
    });
    assert!(wrong.is_empty(), "{} mistakes:\n{}", wrong.len(), wrong.iter().take(80).cloned().collect::<Vec<_>>().join("\n"));
}

fn small(d: &Desk, screen: Screen) -> Vec<String> {
    let least = 18.0 * (screen.h / 720.0).min(screen.w / 1280.0).max(1.0);
    // (a person's number stands on a disc and is a sign rather than a text)
    let least = |t: &str| if t.len() < 3 && t.parse::<u8>().is_ok() { least * 0.85 } else { least };
    d.ui.texts().iter().filter(|t| t.size + 0.5 < least(&t.text)).map(|t| format!("small text: {:?} {}", t.text, t.size)).collect()
}

fn nothing_is_cut(world: &str) {
    everywhere(&[world], |d, kind| {
        assert_eq!(d.menu.page(), kind);
        let mut out = d.ui.problems();
        d.push(1, B::Down);
        d.wait(0.5);
        out.extend(d.ui.problems());
        out.extend(small(d, d.ui.screen()));
        out.dedup();
        out
    });
}

#[test]
fn nothing_is_cut_where_there_is_much() {
    nothing_is_cut("full");
}

#[test]
fn nothing_is_cut_where_there_is_nothing() {
    nothing_is_cut("empty");
}

#[test]
fn nothing_is_cut_in_a_room() {
    nothing_is_cut("room");
}

#[test]
fn nothing_is_cut_with_a_hundred_players() {
    nothing_is_cut("crowd");
}

#[test]
fn nothing_is_cut_with_thousands_of_presets() {
    nothing_is_cut("many");
}

/// Over a running match the way out of it can be read on every screen, not only behind a button
/// with another name; for one player and for four who share the screen.
#[test]
fn giving_up_is_seen_at_once() {
    let words = [("en", "Give up"), ("de", "Aufgeben"), ("fr", "Abandonner"), ("es", "Rendirse")];
    let mut wrong = Vec::new();
    for ((size, screen), (language, word)) in sizes().into_iter().flat_map(|s| words.map(|w| (s, w))) {
        for (skin, players) in SKINS.iter().flat_map(|s| [(*s, 1), (*s, 4)]) {
            let mut world = sample::full();
            world.may_give_up = (1..=players).map(|n| (n, format!("Player {n}"))).collect();
            let mut d = Desk::new(skin, language, screen, world);
            d.show("options");
            for view in 0..3 {
                d.say("view", What::Choose(view));
                d.wait(0.5);
                let mut out = d.ui.problems();
                if d.at("give-up:1").is_none() || !d.reads(word) {
                    out.push("no way to give up".into());
                }
                wrong.extend(out.into_iter().map(|p| format!("{skin} {size} {language}, {players} players, view {view}: {p}")));
            }
        }
    }
    assert!(wrong.is_empty(), "{} mistakes:\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn everything_can_be_reached_with_a_stick() {
    everywhere(&["full", "empty", "room", "crowd", "many"], |d, _| {
        d.ui.unreachable(0).into_iter().map(|(a, b)| format!("no way from {a:?} ({}) to {b:?} ({})", d.menu.name_of(a), d.menu.name_of(b))).collect()
    });
}

/// Every part of every page is there or behind a button, on every screen.
#[test]
fn nothing_is_forgotten() {
    everywhere(&["full", "room", "crowd", "many"], |d, kind| {
        let mut out = Vec::new();
        let all = d.menu.shown();
        match d.skin.arrange(&all, &d.ui.room()) {
            Some(n) => out.extend(wusel_menu::usual::forgotten(&all, &n).into_iter().map(|s| format!("{kind} forgets {s}"))),
            None => out.push("not arranged".into()),
        }
        out
    });
}

/// B leads back to the start page from everywhere, also over sheets.
#[test]
fn back_leads_back() {
    everywhere(&["full", "empty", "room"], |d, kind| {
        if ["start", "welcome"].contains(&kind) {
            return Vec::new();
        }
        for _ in 0..6 {
            if d.menu.page() == "start" {
                return Vec::new();
            }
            // this one is over when it is over
            if d.menu.page() == "loading" && !d.menu.world.loading.can_stop {
                return Vec::new();
            }
            d.push(1, B::East);
            d.wait(0.3);
            // the question whether to leave a room
            if d.ui.is_open("message") {
                d.click("answer:1");
            }
        }
        if kind == "loading" && d.asked(|o| *o == wusel_menu::Out::StopLoading) > 0 {
            return Vec::new();
        }
        vec![format!("ends at {}", d.menu.page())]
    });
}

/// Whatever is pressed, nothing breaks: a walk by chance on every page.
fn monkey(worlds: &[&str], skin: usize) {
    everywhere_in(worlds, &SKINS[skin..=skin], |d, kind| {
        let mut n = kind.len() as u64 * 7919;
        let mut out: Vec<String> = Vec::new();
        for _ in 0..60 {
            n = n.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let b = [B::Down, B::Right, B::Up, B::Left, B::South, B::South, B::Down, B::North, B::RightBumper, B::East][(n >> 33) as usize % 10];
            d.push(1, b);
        }
        d.wait(0.5);
        out.extend(d.ui.problems().into_iter().map(|p| format!("then on {}: {p}", d.menu.page())));
        out
    });
}

// in parts, for they take long and can run side by side
#[test]
fn a_monkey_with_a_controller() {
    monkey(&["full"], 0);
}

#[test]
fn a_monkey_in_another_skin() {
    monkey(&["full"], 1);
}

#[test]
fn a_monkey_where_there_is_nothing() {
    monkey(&["empty"], 0);
}

#[test]
fn a_monkey_where_there_is_nothing_in_another_skin() {
    monkey(&["empty"], 1);
}

#[test]
fn a_monkey_among_thousands_of_presets() {
    monkey(&["many"], 0);
}

#[test]
fn a_monkey_in_a_room() {
    monkey(&["room"], 0);
    monkey(&["room"], 1);
}

/// Names of everything in a part that can be pressed.
fn names(d: &Desk, body: &Body) -> Vec<String> {
    let ids: Vec<Id> = match body {
        Body::Items(i) => i.items.iter().map(|i| i.id).collect(),
        Body::Options(e) => e.iter().map(|e| e.id).collect(),
        Body::People(p) => p.rows.iter().flat_map(|r| {
            let cells = r.cells.iter().filter_map(|c| if let Cell::Press { id, .. } = c { Some(*id) } else { None });
            std::iter::once(r.id).chain(cells)
        }).collect(),
        _ => Vec::new(),
    };
    ids.into_iter().map(|i| d.menu.name_of(i).to_string()).collect()
}

/// The table in the docs is what skins are written from.
#[test]
fn the_table_says_all_slots_and_ids() {
    let docs = include_str!("../src/lib.rs");
    // (a slot may have the same name; the pages come after them)
    let row = |kind: &str| docs.lines().rfind(|l| l.starts_with(&format!("//! | `{kind}` | "))).unwrap_or_else(|| panic!("no row for {kind}"));
    let mut wrong = std::collections::BTreeSet::new();
    let mut seen = std::collections::BTreeSet::new();
    for (world, make) in WORLDS {
        for kind in kinds(world) {
            let mut d = Desk::new("paper", "en", Screen::new(1920.0, 1080.0), make());
            d.show(kind);
            for part in d.menu.shown().parts {
                seen.insert((kind, part.slot));
                if !row(kind).contains(&format!("`{}`", part.slot)) {
                    wrong.insert(format!("{kind}: slot {}", part.slot));
                }
                for name in names(&d, &part.body) {
                    let known = match name.split_once(':') {
                        Some((a, _)) => row(kind).contains(&format!("`{a}:<")) || row(kind).contains(&format!("`{name}`")),
                        None => row(kind).contains(&format!("`{name}`")),
                    };
                    if !known {
                        wrong.insert(format!("{kind}: {}: {name:?}", part.slot));
                    }
                }
            }
        }
    }
    // slots that no page has, except those that need a button or a search first
    let asked = [("generator", "locks"), ("options", "story")];
    for kind in KINDS.into_iter().filter(|k| *k != "mind") {
        let slots = row(kind).split('|').nth(2).unwrap();
        for slot in slots.split('`').skip(1).step_by(2).filter(|s| !s.contains(char::is_uppercase)) {
            if !seen.iter().any(|(k, s)| *k == kind && *s == slot) && !asked.contains(&(kind, slot)) {
                wrong.insert(format!("{kind}: no slot {slot}"));
            }
        }
    }
    assert!(wrong.is_empty(), "the table is wrong: {wrong:#?}");
}

/// The same with a mouse and with a finger: whatever stands on a page does
/// something where it is seen, and nothing lies over it.
fn all_can_be_pressed(those: &[&str], finger: bool) {
    let mut wrong = Vec::new();
    for (size, screen) in sizes().into_iter().filter(|s| those.contains(&s.0)) {
        for (world, make) in WORLDS {
            for kind in kinds(world) {
                let mut d = Desk::new("paper", "de", screen, make());
                // a list only opens, a field waits for letters, a slider has its track
                let does = |v: &Value| matches!(v, Value::Switch(_) | Value::Press(_) | Value::Keys { .. });
                d.show(kind);
                // only what is reported counts, the page stays as it is
                d.quiet = true;
                for part in d.menu.shown().parts {
                    let off: Vec<Id> = match &part.body {
                        Body::Items(i) => i.items.iter().filter(|i| i.locked).map(|i| i.id).collect(),
                        Body::Options(e) => e.iter().filter(|e| e.off || !does(&e.value)).map(|e| e.id).collect(),
                        Body::People(p) => p.rows.iter().map(|r| r.id).collect(),
                        _ => Vec::new(),
                    };
                    // one that has to be held is let go when something has happened
                    let held: Vec<Id> = match &part.body {
                        Body::Items(i) => i.items.iter().filter(|i| i.hold > 0.0).map(|i| i.id).collect(),
                        _ => Vec::new(),
                    };
                    if part.slot == "bar" {
                        continue;
                    }
                    let all = names(&d, &part.body);
                    let some = all.iter().take(6).chain(all.iter().skip(6).last());
                    for name in some.filter(|n| !off.contains(&wusel_ui::node::id(n))) {
                        d.ui.focus(0, name.as_str(), 0);
                        d.wait(0.5);
                        // behind a button
                        let Some(at) = d.at(name.as_str()) else { continue };
                        // a column there is no room for: the sheet of the place has it too
                        if at == (0.0, 0.0) && name.starts_with("team:") {
                            continue;
                        }
                        let id = wusel_ui::node::id(name);
                        let seconds = if held.contains(&id) { 1.0 } else { 0.0 };
                        let events = if finger { d.tap_at(at, seconds) } else { d.click_at(at, seconds) };
                        if !events.iter().any(|e| e.id == id && e.what != What::Focus) {
                            wrong.push(format!("{kind} {world} {size}: {name} at {at:?}"));
                        }
                        // out of a list that opened, or a field
                        d.key(Key::Escape);
                        d.wait(0.2);
                    }
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{} do nothing: {wrong:#?}", wrong.len());
}

#[test]
fn a_mouse_can_press_everything() {
    all_can_be_pressed(&["desktop", "square"], false);
}

#[test]
fn a_finger_can_press_everything() {
    all_can_be_pressed(&["phone", "deck"], true);
}

/// How everybody was doing, as curves. No node says that they are cut, so this looks for them.
#[test]
fn curves() {
    everywhere(&["full"], |d, kind| {
        if kind != "result" {
            return Vec::new();
        }
        d.say("table", What::Choose(3));
        d.wait(0.5);
        let (mut out, mut lines) = (d.ui.problems(), 0);
        let screen = d.ui.screen();
        let list = d.ui.paint(d.now).list;
        list.each(|c, _| {
            if let Cmd::Line { from, to, .. } = c {
                lines += 1;
                let inside = |p: (f32, f32)| (0.0..=screen.w).contains(&p.0) && (0.0..=screen.h).contains(&p.1);
                if !inside(*from) || !inside(*to) {
                    out.push(format!("{from:?} to {to:?} on {screen:?}"));
                }
            }
        });
        if lines < 4 * 88 {
            out.push(format!("only {lines} lines"));
        }
        out
    });
}

/// What lies over a page is whole as well, and can be left.
#[test]
fn sheets() {
    everywhere(&["full", "empty", "room", "many"], |d, kind| {
        let mut out = Vec::new();
        let more: &[&str] = match kind {
            "free" => &["who:1", "who:2", "tribe:1", "tribe:2"],
            "saves" | "minds" => &["delete", "copy", "rename"],
            "presets" => &["other", "filters"],
            "preset" => &["filter:group"],
            "options" => &["category"],
            _ => &[],
        };
        for name in ["behind:*", "behind:list", "behind:filter", "behind:chat"].iter().chain(more) {
            let page = d.menu.page();
            if d.at(*name).is_none_or(|at| at == (0.0, 0.0)) {
                continue;
            }
            d.click(name);
            let over = ["behind", "seat", "message"].iter().any(|s| d.ui.is_open(*s)) || d.ui.is_open(Id::from("choose").at(0));
            if !over && name.starts_with("behind") {
                out.push(format!("{name} opens nothing"));
            }
            if !over || d.menu.page() != page {
                // it did something else, such as copying a preset
                continue;
            }
            out.extend(d.ui.problems().into_iter().map(|p| format!("{name}: {p}")));
            out.extend(small(d, d.ui.screen()).into_iter().map(|p| format!("{name}: {p}")));
            let lost = d.ui.unreachable(0).into_iter();
            out.extend(lost.map(|(a, b)| format!("{name}: no way from {} to {}", d.menu.name_of(a), d.menu.name_of(b))));
            d.push(1, B::East);
            d.wait(0.3);
            let over = ["behind", "seat", "message"].iter().any(|s| d.ui.is_open(*s)) || d.ui.is_open(Id::from("choose").at(0));
            if over || d.menu.page() != page {
                out.push(format!("{name}: does not close"));
            }
        }
        out
    });
}
