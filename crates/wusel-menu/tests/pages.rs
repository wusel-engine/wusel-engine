// SPDX-License-Identifier: GPL-3.0-or-later

//! Every page in every size, skin and language, with a lot of data and with
//! nearly none: nothing is cut, everything can be reached, back leads back.

use crate::desk;
use desk::{Desk, LANGUAGES, SKINS, screens};
use std::collections::BTreeMap;
use wusel_input::{device::PadButton as B, key::Key};
use wusel_menu::{KINDS, Solid, sample, world::{GameFiles, World}};
use wusel_ui::{
    draw::Cmd,
    geom::Sides,
    node::{Id, id},
    page::{Body, Cell, Value},
    screen::Screen,
    ui::{Grip, What},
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

/// Only frames within a page move, never the page with everything on it: two bars beside each other
/// are one too many, above all under a finger (a tester's phone). Where the letters are the largest there
/// are, a few pages have no other way.
#[test]
fn no_page_moves_as_a_whole() {
    let phone = |d: f32| Screen { safe: Sides { left: 96.0, bottom: 40.0, ..Default::default() }, ..Screen::new(2400.0, 1080.0) }.touched(d);
    let all = [
        ("small phone", phone(19.0), &["briefing", "files", "free", "result"][..]),
        ("phone", phone(17.0), &[]),
        ("phone of the report", phone(15.7), &[]),
        ("the same, small letters", phone(15.7).zoomed(0.8), &[]),
        ("large phone", phone(13.0), &[]),
        ("few dots", phone(11.0), &[]),
        ("wide phone", Screen::new(1600.0, 720.0).touched(10.6), &[]),
        ("tablet", Screen::new(1920.0, 1200.0).touched(8.8), &[]),
        ("hand", Screen::new(1280.0, 800.0).touched(8.5), &[]),
        ("handheld", Screen::new(1280.0, 720.0), &[]),
        ("desk", Screen::new(1920.0, 1080.0), &[]),
    ];
    let bad = std::sync::Mutex::new(Vec::new());
    std::thread::scope(|s| {
        for (size, screen, known) in all {
            let bad = &bad;
            s.spawn(move || {
                for (world, make) in WORLDS {
                    for skin in SKINS {
                        for kind in kinds(world).into_iter().filter(|k| !known.contains(k)) {
                            let mut d = Desk::new(skin, "de", screen, make());
                            d.show(kind);
                            d.wait(0.3);
                            if d.ui.moves_as_a_whole() {
                                let r = d.ui.room();
                                bad.lock().unwrap().push(format!("{size} ({:.0}x{:.0}): {kind}, {world}, {skin}", r.w, r.h));
                            }
                        }
                    }
                }
            });
        }
    });
    let bad = bad.into_inner().unwrap();
    assert!(bad.is_empty(), "these pages move as a whole:\n{}", bad.join("\n"));
}

/// One thread per size.
fn everywhere(worlds: &[&str], check: impl Fn(&mut Desk, &str) -> Vec<String> + Sync) {
    on_pages(worlds, &SKINS, &|_, _| true, check);
}

/// `those`: the pages and languages that are built at all.
fn on_pages(worlds: &[&str], skins: &[&'static str], those: &(dyn Fn(&str, &str) -> bool + Sync), check: impl Fn(&mut Desk, &str) -> Vec<String> + Sync) {
    let wrong: Vec<String> = std::thread::scope(|s| {
        let check = &check;
        let one = |(size, screen): (&'static str, Screen)| {
            s.spawn(move || {
                let mut out = Vec::new();
                for (world, make) in WORLDS.iter().filter(|w| worlds.contains(&w.0)) {
                    for (skin, language) in skins.iter().flat_map(|s| LANGUAGES.map(|l| (*s, l))) {
                        for kind in kinds(world).into_iter().filter(|k| those(k, language)) {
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
    // (the same mistake of a page on many screens is said three times, or the others would not be seen)
    let mut kinds: BTreeMap<String, usize> = BTreeMap::new();
    let said: Vec<&String> = wrong.iter().filter(|w| {
        let (at, what) = w.split_once(": ").unwrap_or(("", w));
        let what: String = what.split(" at Rect").next().unwrap_or_default().chars().filter(|c| !c.is_ascii_digit()).collect();
        let n = kinds.entry(format!("{} {what}", at.split(' ').next().unwrap_or_default())).or_default();
        *n += 1;
        *n < 4
    }).collect();
    assert!(wrong.is_empty(), "{} mistakes of {} kinds:\n{}", wrong.len(), kinds.len(), said.iter().map(|w| w.as_str()).collect::<Vec<_>>().join("\n"));
}

fn small(d: &Desk, screen: Screen) -> Vec<String> {
    let least = screen.least();
    // (a person's number stands on a disc and is a sign rather than a text)
    let least = |t: &str| if t.len() < 3 && t.parse::<u8>().is_ok() { least * 0.85 } else { least };
    d.ui.texts().iter().filter(|t| t.size + 0.5 < least(&t.text)).map(|t| format!("small text: {:?} {}", t.text, t.size)).collect()
}

/// Everything about a page as it stands, what can lie over it, and that B leads back to the start
/// page from it. A page is built once for all of that: building takes longer than looking.
fn whole(world: &str) {
    everywhere(&[world], |d, kind| {
        assert_eq!(d.menu.page(), kind);
        let mut out = d.ui.problems();
        out.extend(d.ui.unreachable(0).into_iter().map(|(a, b)| format!("no way from {a:?} ({}) to {b:?} ({})", d.menu.name_of(a), d.menu.name_of(b))));
        // every part is there or behind a button
        let all = d.menu.shown();
        match d.skin.arrange(&all, &d.ui.room()) {
            Some(n) => out.extend(wusel_menu::usual::forgotten(&all, &n).into_iter().map(|s| format!("{kind} forgets {s}"))),
            None => out.push("not arranged".into()),
        }
        d.push(1, B::Down);
        d.wait(0.5);
        out.extend(d.ui.problems());
        out.extend(small(d, d.ui.screen()));
        out.dedup();
        out.extend(sheets(d, kind));
        out.extend(back(d, kind));
        out
    });
}

/// What lies over a page is whole as well, and can be left.
fn sheets(d: &mut Desk, kind: &str) -> Vec<String> {
    let mut out = Vec::new();
    let more: &[&str] = match kind {
        "free" => &["who:1", "who:2", "tribe:1", "tribe:2"],
        "saves" | "minds" => &["delete", "copy", "rename"],
        "presets" => &["other", "filters"],
        "numbers" => &["other", "tribe", "filter:show"],
        "compare" => &["about:s0.cost.boards", "about:1/s0.cost.boards", "filter:show"],
        "preset" => &["filter:group"],
        "report" => &["report-parts"],
        "options" => &["category", "changes"],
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
}

/// B leads back to the start page from everywhere.
fn back(d: &mut Desk, kind: &str) -> Option<String> {
    if ["start", "welcome", "setup"].contains(&kind) {
        return None;
    }
    for _ in 0..6 {
        if d.menu.page() == "start" {
            return None;
        }
        // this one is over when it is over
        if d.menu.page() == "loading" && !d.menu.world.loading.can_stop {
            return None;
        }
        d.push(1, B::East);
        d.wait(0.3);
        // the question whether to leave a room
        if d.ui.is_open("message") {
            d.click("answer:1");
        }
    }
    if kind == "loading" && d.asked(|o| *o == wusel_menu::Out::StopLoading) > 0 {
        return None;
    }
    // (the program goes on without the newer version, and says where)
    if kind == "update" && d.asked(|o| *o == wusel_menu::Out::PlayOld) > 0 {
        return None;
    }
    // (no is an answer, and the match closes it then)
    if kind == "vote" && d.asked(|o| *o == wusel_menu::Out::Vote(false)) > 0 {
        return None;
    }
    Some(format!("back ends at {}", d.menu.page()))
}

#[test]
fn whole_where_there_is_much() {
    whole("full");
}

#[test]
fn whole_where_there_is_nothing() {
    whole("empty");
}

#[test]
fn whole_in_a_room() {
    whole("room");
}

#[test]
fn whole_with_a_hundred_players() {
    whole("crowd");
}

#[test]
fn whole_with_thousands_of_presets() {
    whole("many");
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
            d.wait(0.5);
            let mut out = d.ui.problems();
            if d.at("give-up:1").is_none() || !d.reads(word) {
                out.push("no way to give up".into());
            }
            wrong.extend(out.into_iter().map(|p| format!("{skin} {size} {language}, {players} players: {p}")));
        }
    }
    assert!(wrong.is_empty(), "{} mistakes:\n{}", wrong.len(), wrong.join("\n"));
}

/// Whatever is pressed, nothing breaks: a walk by chance on every page, in one of the languages (it
/// is the same in both).
fn monkey(worlds: &[&str], skin: usize) {
    on_pages(worlds, &SKINS[skin..=skin], &|k, l| (k.len() % 2 == 0) == (l == LANGUAGES[0]), |d, kind| {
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
    // (cheats are allowed in one of them, the page of players needs it)
    let cheats = || World { players: sample::somebodies(), ..sample::full() };
    for (world, make) in WORLDS.into_iter().chain([("cheats", cheats as fn() -> World)]) {
        for kind in if world == "cheats" { vec!["players"] } else { kinds(world) } {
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
    // slots that no page has, except those that need a button, a step or a search first, or the menu of one
    // original game
    let asked = [
        ("sources", "game"),
        ("generator", "locks"),
        ("maps", "tabs"),
        ("maps", "kind"),
        ("generator", "folders"),
        ("map-key", "folders"),
        // (behind other tabs)
        ("help", "category"),
        ("help", "device"),
        ("help", "main"),
        // (over a match there are only the chapters about its games)
        ("book", "game"),
        // (at the first start)
        ("games", "rules"),
        // (while it goes on, and once it is there)
        ("setup", "rows"),
        // (with games that somebody has not said yet that they have bought)
        ("bought", "sure"),
        ("saves", "more"),
        // (at another step)
        ("balance", "list"),
        ("balance", "story"),
        ("balance", "filter"),
        // (with a second person)
        ("start", "people"),
        // (only if there is something experimental)
        ("options", "tries"),
        // (only if there are many)
        ("match-rules", "search"),
        // (only in the menu of Settlers IV)
        ("profile", "friends"),
        ("profile", "code"),
        ("profile", "honours"),
    ];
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
                        let events = if finger { d.tap_at(at, 0.0) } else { d.click_at(at, 0.0) };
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
    on_pages(&["full"], &SKINS, &|k, _| k == "result", |d, _| {
        // (where there is no room for them beside the numbers)
        d.say("view", What::Choose(1));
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

/// The second views of the numbers have room wherever the numbers have.
#[test]
fn second_views_of_the_numbers() {
    for more in 0..4 {
        on_pages(&["full", "crowd"], &["paper"], &|k, _| k == "result", |d, _| {
            // (another group, the teams, and the curves where they have no room beside the numbers)
            d.say("group", What::Choose(more));
            d.say("sides", What::Choose(more % 2));
            d.say("view", What::Choose(more / 2));
            d.wait(0.5);
            d.ui.problems()
        });
    }
}

/// The window with the statistics over a match, while it goes on and after it, fits on every screen.
#[test]
fn the_statistics_over_a_match_fit() {
    use wusel_menu::world::{Ended, Window};
    let mut wrong = Vec::new();
    for (size, screen) in sizes() {
        let said = "The land is ours. ".repeat(40);
        for (language, ended, course, text) in [("en", false, false, ""), ("de", true, false, ""), ("ru", true, true, ""), ("fr", false, true, ""), ("de", true, false, "Our people have won."), ("ru", true, true, said.as_str())] {
            let mut world = sample::full();
            world.over = Some(wusel_match::GameId::S4);
            world.window = Window { spot: Some((1.0, 0.0)), always: Some(true), ..Window::default() };
            if let Some(r) = &mut world.result {
                (r.won, r.running, r.secret, r.rewatch) = (ended.then_some(false), !ended, !ended, ended);
                r.text = text.into();
                (0..4).for_each(|n| r.players[n].team = n as u8 / 2 + 1);
            }
            world.ended = ended.then(|| Ended { mission: false });
            let mut d = Desk::new(SKINS[0], language, screen, world);
            d.show("result");
            if course {
                d.say("view", What::Choose(1));
            }
            d.wait(0.7);
            let mut out = d.ui.problems();
            if d.at("back").is_none() || d.menu.statistics_window(&d.ui).is_none() {
                out.push(format!("no window: {:?}", d.texts()));
            }
            // (what the mission tells is there, and the numbers are, too)
            if !text.is_empty() && !d.ui.texts().iter().any(|t| t.text.contains(&text[..12])) || d.at("figure:soldiers").is_none() && d.at("moment").is_none() {
                out.push(format!("something is missing: {:?}", d.texts()));
            }
            wrong.extend(out.into_iter().map(|p| format!("{size} {language} {ended} {course} {}: {p}", text.len())));
        }
    }
    assert!(wrong.is_empty(), "{} mistakes:\n{}", wrong.len(), wrong.join("\n"));
}

/// The page of players and cheats, its list of cheats and the question before the first one fit
/// everywhere.
#[test]
fn the_page_of_players_fits() {
    let mut wrong = Vec::new();
    for ((size, screen), language) in sizes().into_iter().flat_map(|s| ["en", "de", "fr", "ru"].map(|l| (s, l))) {
        for skin in SKINS.iter() {
            let mut world = sample::full();
            world.players = sample::somebodies();
            let mut d = Desk::new(skin, language, screen, world);
            d.show("players");
            d.wait(0.7);
            let mut out = d.ui.problems();
            if !d.reads("Anna") {
                out.push(format!("no players: {:?}", d.texts()));
            }
            if d.at("tricks").is_some() {
                d.click("tricks");
                d.wait(0.7);
                out.extend(d.ui.problems());
                if d.at("win").is_none() {
                    out.push(format!("no cheats: {:?}", d.texts()));
                }
                d.key(Key::Escape);
                d.wait(0.5);
            }
            d.menu.ask_cheats(&mut d.ui);
            d.wait(0.7);
            out.extend(d.ui.problems());
            if d.at("answer:1").is_none() {
                out.push("no question".into());
            }
            for needs in [Solid::Buy("s2-10th"), Solid::Buy("s4"), Solid::Load(35), Solid::Renew(35), Solid::Ready] {
                d.key(Key::Escape);
                // (the longest: both games are missing)
                d.menu.world.games.iter_mut().filter(|g| g.tag == "s4").for_each(|g| g.folder = g.folder.take().filter(|_| !matches!(needs, Solid::Buy(_))));
                d.menu.ask_solid(&mut d.ui, needs);
                d.wait(0.7);
                out.extend(d.ui.problems());
                if d.at("answer:1").is_none() {
                    out.push(format!("no question about 3D: {needs:?}"));
                }
            }
            wrong.extend(out.into_iter().map(|p| format!("{skin} {size} {language}: {p}")));
        }
    }
    assert!(wrong.is_empty(), "{} mistakes:\n{}", wrong.len(), wrong.join("\n"));
}

/// Whoever points at a curve reads what everybody had then, in a box that comes and goes: nothing
/// moves for it, and the page still has room for all of itself.
#[test]
fn nothing_moves_for_who_reads_a_curve() {
    on_pages(&["full", "crowd"], &["paper"], &|k, _| k == "result", |d, _| {
        if let Some(r) = &mut d.menu.world.result {
            r.text.clear();
        }
        d.menu.refresh(&mut d.ui);
        d.say("view", What::Choose(1));
        d.wait(1.0);
        let before = d.ui.rect(id("moment"));
        d.say("moment", What::Point { at: (0.37, 0.5), grip: Grip::Over });
        d.wait(0.5);
        let (mut out, after) = (d.ui.problems(), d.ui.rect(id("moment")));
        if before.is_none() || before != after {
            out.push(format!("the curves were at {before:?}, and are at {after:?}"));
        }
        if let Some(chart) = after {
            let cut = |t: &&wusel_ui::paint::Painted| t.at.overlaps(&chart, 2.0) && !chart.holds(&t.at, 2.0);
            out.extend(d.ui.texts().iter().filter(cut).map(|t| format!("sticks out of the curves: {:?}", t.text)));
        }
        if !d.reads("44:00") {
            out.push("no time".into());
        }
        if d.ui.rect(id("all of it")).is_some() {
            out.push("higher than the screen".into());
        }
        out
    });
}

/// A world in which nobody has asked for Widelands ([`World::offers`]).
fn without_widelands(mut w: World) -> World {
    w.options.iter_mut().filter(|o| o.key == "widelands").for_each(|o| o.value = 0);
    w
}

fn with_its_files(mut w: World) -> World {
    w.games.retain(|g| g.tag != "wl");
    w.games.push(GameFiles { tag: "wl".into(), folder: Some("/games/widelands".into()), ..GameFiles::default() });
    w
}

/// Whoever has not switched Widelands on reads of it nowhere: on no page, neither in a text nor as the
/// sign of a game, but in the option itself, in the economy that a match of Settlers II can have, and in
/// the thanks. What is on such a page is whole.
#[test]
fn widelands_is_an_add_on() {
    let desktop = || Screen::new(1920.0, 1080.0);
    let mut wrong = Vec::new();
    for (world, make) in WORLDS {
        for kind in kinds(world).into_iter().filter(|k| *k != "credits") {
            let mut d = Desk::new("night", "en", desktop(), without_widelands(make()));
            d.show(kind);
            d.wait(0.5);
            wrong.extend(d.ui.problems().into_iter().map(|p| format!("{kind} {world}: {p}")));
            let page = d.menu.shown();
            let its_option = |text: &str| match kind {
                "options" => ["Widelands", "The free game in the style"].iter().any(|t| text.starts_with(t)),
                "match-rules" => ["Complex (Widelands)", "As in the original: tribes"].iter().any(|t| text.starts_with(t)),
                _ => false,
            };
            for part in &page.parts {
                // (also what is further down in a list, and what is not unfolded)
                let texts: Vec<String> = match &part.body {
                    Body::Items(l) => l.items.iter().flat_map(|i| [&*i.name, &*i.note, &*i.help].map(String::from).into_iter().chain((&*i.badge == "W").then(|| "badge of Widelands".into()))).collect(),
                    Body::Options(l) => l.iter().flat_map(|e| [&*e.name, &*e.help].map(String::from)).collect(),
                    Body::Story { title, text, .. } => vec![title.to_string(), text.to_string()],
                    _ => Vec::new(),
                };
                wrong.extend(texts.iter().filter(|t| t.contains("Widelands") && !its_option(t)).map(|t| format!("{kind} {world}: {} says {t:?}", part.slot)));
            }
            let seen = d.ui.texts().into_iter().map(|t| t.text.to_string()).filter(|t| (t == "W" || t.contains("Widelands")) && !its_option(t));
            wrong.extend(seen.map(|t| format!("{kind} {world}: {t:?}")));
        }
    }
    wrong.sort();
    wrong.dedup();
    assert!(wrong.is_empty(), "{} mistakes:\n{}", wrong.len(), wrong.join("\n"));
}

/// The switch brings it and takes it away again, also for whoever is at home there, and what somebody
/// has of it opens as before. Among the games that one chooses from it is never.
#[test]
fn widelands_comes_and_goes() {
    use wusel_match::GameId;
    use wusel_menu::Out;
    let screen = Screen::new(1920.0, 1080.0);
    // its files alone are no game yet
    let alone = without_widelands(sample::first("free"));
    assert!(alone.have().is_empty() && alone.can_play() == [GameId::Wl]);
    assert_eq!((alone.questions(), alone.only_one()), ("welcome", None));
    assert_eq!(sample::first("free").only_one(), Some(GameId::Wl));
    // beside another one it is no question
    assert_eq!(without_widelands(sample::first("both")).only_one(), Some(GameId::S4));
    assert_eq!(sample::first("both").only_one(), Some(GameId::S4));
    // the page with the games: four, whether it is switched on or not
    let games = |d: &Desk| {
        let page = d.menu.shown();
        let main = page.parts.iter().find(|p| p.slot == "main").expect("the games");
        let Body::Items(l) = &main.body else { panic!("a list") };
        l.items.len()
    };
    let full = || with_its_files(World { originals: GameId::ALL.to_vec(), ..sample::full() });
    let mut d = Desk::new("night", "en", screen, without_widelands(full()));
    d.show("games");
    assert_eq!(games(&d), 4);
    d.menu.show_source(&mut d.ui, "wl");
    d.wait(0.5);
    let on = Out::Set { key: "widelands".into(), value: 1 };
    assert_eq!(d.asked(|o| *o == on), 1, "whoever wants its files gets it");
    d.show("games");
    assert_eq!(games(&d), 4);
    // its own menu opens where its files are
    d.menu.show_source(&mut d.ui, "wl");
    d.wait(0.5);
    d.say("own-menu", What::Press);
    d.wait(0.5);
    assert_eq!((d.menu.page(), d.menu.world.only), ("start", Some(GameId::Wl)));
    // over a match of it everything is there
    assert!(World { over: Some(GameId::Wl), ..without_widelands(full()) }.offers("wl"));
    // switched off in its own menu: another game is at home, and the way back leads there
    let mut d = Desk::new("night", "en", screen, World { only: Some(GameId::Wl), home: Some(GameId::Wl), ..full() });
    d.show("options");
    d.say("opt:widelands", What::Switch(false));
    d.wait(0.5);
    assert_eq!(d.asked(|o| *o == Out::Set { key: "widelands".into(), value: 0 }), 1);
    assert!(d.menu.world.only.is_some_and(|g| g != GameId::Wl), "{:?}", d.menu.world.only);
    assert!(d.ui.problems().is_empty());
    d.key(Key::Escape);
    d.wait(0.5);
    assert_eq!(d.menu.page(), "start");
    assert!(!d.ui.texts().iter().any(|t| t.text.contains("Widelands")));
}

/// Every match on a map of Settlers II can have the economy of Widelands, whether that is switched on or
/// not, and no other match.
#[test]
fn economy_of_a_match() {
    use wusel_match::GameId;
    let screen = || Screen::new(1920.0, 1080.0);
    let choice = |d: &Desk| {
        let page = d.menu.shown();
        let main = page.parts.iter().find(|p| p.slot == "main").expect("the rules");
        let Body::Options(l) = &main.body else { panic!("options") };
        let e = l.iter().find(|e| &*d.menu.name_of(e.id) == "economy")?;
        let Value::Choice { names, at } = &e.value else { panic!("a choice") };
        Some((names.iter().map(|n| n.to_string()).collect::<Vec<_>>(), *at, e.mark.is_some()))
    };
    for on in [false, true] {
        for game in [GameId::S2, GameId::S3, GameId::S4] {
            let mut w = with_its_files(sample::full());
            let map = w.maps.iter().find(|m| m.game == game).expect("a map").clone();
            w.setup = Some(sample::setup(&map));
            let mut d = Desk::new("night", "en", screen(), if on { w } else { without_widelands(w) });
            d.show("match-rules");
            d.wait(0.5);
            let Some((names, at, trial)) = choice(&d) else {
                assert_ne!(game, GameId::S2, "no choice");
                continue;
            };
            assert_eq!((game, at, trial), (GameId::S2, 0, true));
            assert_eq!(names, ["As in the original", "Complex (Widelands)"]);
            d.say("economy", What::Choose(1));
            d.wait(0.5);
            assert_eq!(d.menu.world.setup.as_ref().map(|s| s.rules()), Some(GameId::Wl));
            assert!(d.ui.problems().is_empty());
        }
    }
}
