// SPDX-License-Identifier: GPL-3.0-or-later

//! The bar over the land of whoever watches a replay or goes back in a match (`watch.rs`), as the client fills it.

use crate::desk::{SKINS, alone, screens};
use wusel_menu::usual::TIMELINE;
use wusel_ui::{
    geom::Rect,
    node::{Column, Id, Len, Sign, id},
    page::{Body, Cell, Entry, Item, Items, Page, People, Person, Value},
    screen::Screen,
};

const TIME: Id = id("time");
const BAR: Id = id("bar-plate");

/// Whole screens, and what is left of one for a small window. Whoever sits near one has a smaller bar.
fn views() -> Vec<(&'static str, Screen)> {
    let near = |(name, s): (&'static str, Screen)| (name, if s.touch || name == "tv" { s } else { s.zoomed(s.zoom * 0.75) });
    let mut all: Vec<_> = screens().into_iter().map(near).collect();
    all.push(("small window", Screen::new(960.0, 540.0).zoomed(0.75)));
    all.push(("with a controller", Screen::new(1920.0, 1080.0)));
    all
}

fn items(slot: &str, all: Vec<Item>) -> Body {
    Body::Items(Items::new(slot, all.into_iter().enumerate().map(|(n, i)| Item { id: id(slot).at(n), ..i }).collect()))
}

fn named(names: &[&str]) -> Vec<Item> {
    names.iter().map(|n| Item::new(Id::NONE, n)).collect()
}

fn step(name: &str, unit: &str, sign: Sign) -> Item {
    Item { note: unit.into(), sign: Some(sign), ..Item::new(Id::NONE, name) }
}

/// The settlements: whoever is seen, or everybody.
fn people(slot: &'static str, count: u8) -> Body {
    let person = |n: u8| Person {
        id: id(slot).at(n.into()),
        seat: (n == 2).then_some(0),
        who: Default::default(),
        cells: vec![
            if n == 0 { Cell::Sign(Sign::Globe) } else { Cell::Place { number: n.into(), color: [200, 20 * (n % 12), 60, 255] } },
            Cell::Name(format!("Player {n}: Return to the Roots (normal, cheats)").as_str().into()),
            Cell::Note("Africans of The Settlers II".into()),
        ],
        under: None,
    };
    let first = u8::from(slot == "seen");
    Body::People(People { id: id(slot).at(1000), columns: Vec::new(), rows: (first..=count).map(person).collect() })
}

fn page(title: &str) -> Page {
    Page::new(id("playback"), TIMELINE, title)
}

/// Of a game with a panel at the left edge, or without one.
fn placed(p: Page, screen: &Screen, panel: bool) -> Page {
    let room = screen.w / screen.unit();
    let (land, from) = if panel { (room * 0.109, room * 0.145) } else { (0.0, 0.0) };
    let middle = (land + room) / 2.0;
    let most = 2.0 * (middle - from - 8.0).min(room - middle - 8.0);
    p.with("above", items("above", [(land, 44.0), (most, 0.0)].map(|p| Item { place: Some(p), ..Item::default() }).into()))
}

/// The bar in all its states: words in the language with the longest ones.
fn bar(left: [&str; 2], state: &str, end: &str, now: bool) -> Page {
    let play = [("10", "min", Sign::Slower), ("1", "min", Sign::Earlier), ("", "", Sign::Pause), ("1", "min", Sign::Play), ("10", "min", Sign::Faster)];
    let slider = Value::Slider { v: 4000.0, from: 0.0, to: 9000.0, step: 1.0, unit: "".into() };
    let state = Item { note: "Spojrzenie wstecz".into(), help: if now { "" } else { "What is given now goes on from here" }.into(), ..Item::new(Id::NONE, state) };
    let mut page = page("")
        .with("left", items("left", named(&left)))
        .with("seen", people("seen", 1))
        .with("play", items("play", play.map(|(n, u, s)| step(n, u, s)).into()))
        .with("pace", items("pace", vec![Item::new(Id::NONE, "−"), Item { note: "Vitesse".into(), ..Item::new(Id::NONE, "0.5×") }, Item::new(Id::NONE, "+")]))
        .with("close", items("close", named(&[""])))
        .with("state", Body::Items(Items { chosen: (!now).then_some(0), ..Items::new("state", vec![Item { id: id("state-now"), ..state }]) }))
        .with("time", Body::Options([Entry::new(TIME, "", "", slider)].into()))
        .with("passed", items("passed", named(&["1:06:40"])))
        .with("end", items("end", vec![Item { locked: now, ..Item::new(Id::NONE, "Jouer d’ici") }, Item { locked: now, sign: Some(Sign::After), ..Item::new(Id::NONE, end) }]));
    page.marks.push((TIME, (0..40).map(|n| (n as f32 * 230.0, [220, 40, 40, 255])).collect()));
    page
}

fn running() -> Page {
    bar(["Cheats", "Statistik"], "Partie läuft", "Jetzt", true)
}

/// What it can look like, and whether the land is what people look at then.
fn all() -> Vec<(&'static str, bool, Page)> {
    let replay = || bar(["Weiterspielen", "Statistik"], "Aufzeichnung", "Ende", false);
    let news = || Body::Story { title: "".into(), text: "Someone with a long name has gone to 1:06:40".into(), pic: None };
    let signs = || items("more", vec![Item { sign: Some(Sign::Layers), badge: "12".into(), ..Item::default() }, Item { sign: Some(Sign::Frame), ..Item::default() }]);
    let ways = items("seats", vec![Item::new(Id::NONE, "As it went at first, up to 1:13:20"), Item { note: "this one is played".into(), ..Item::new(Id::NONE, "Another way from 1:03:12") }]);
    let hover = |at: f32| items("hover", vec![Item { place: Some((at, 0.0)), note: "cliquez pour y aller".into(), ..Item::new(Id::NONE, "2:06:40") }]);
    let live = page("").with("left", items("left", named(&["Statistik"]))).with("seen", people("seen", 1)).with("close", items("close", named(&[""])));
    vec![
        ("running", true, running()),
        ("back", true, bar(["Oszustwa", "Statystyki"], "Rétrospective", "Présent", false)),
        ("replay", true, replay()),
        ("in Spanish", true, bar(["Jugar aquí", "Estadísticas"], "En curso", "Ahora", true)),
        ("in French", true, bar(["Jouer d’ici", "Statistiques"], "Partie en cours", "Présent", true)),
        ("in English", true, bar(["Play on", "Statistics"], "Match is running", "Now", true)),
        ("in Polish", true, bar(["Oszustwa", "Statystyki"], "Spojrzenie wstecz", "Teraz", false)),
        ("in Chinese", true, bar(["作弊", "统计"], "对局进行中", "现在", true)),
        ("in Russian", true, bar(["Играть", "Статистика"], "Партия идёт", "Сейчас", true)),
        ("with signs", true, replay().with("more", signs())),
        ("the pointer at the beginning", true, running().with("hover", hover(0.0))),
        ("the pointer at the end", true, running().with("hover", hover(1.0))),
        ("somebody has gone somewhere", true, replay().with("more", signs()).with("news", news())),
        ("a running match", true, live.with("state", items("state", named(&["0:12 · 1×"]))).with("more", signs())),
        ("the ways of a match", false, Page { title: "The ways this match has gone. Which one goes on?".into(), ..running() }.with("more", signs()).with("seats", ways)),
        ("folded", true, page("").with("fold", items("fold", vec![Item { sign: Some(Sign::Down), ..Item::new(Id::NONE, "1:06:40") }]))),
    ]
}

/// What opens over it.
fn opened() -> Vec<(&'static str, Page)> {
    let whose = |n| running().with("whose", people("whose", n));
    vec![("two players", whose(2)), ("eight players", whose(8)), ("24 players", whose(24)), ("many players", whose(120))]
}

/// The panel beside the bar, for whoever tries things in a match of their own.
fn trying() -> Page {
    let signs = |slot: &str, chosen: usize| {
        let all = [("Fast forward", Sign::Faster), ("Change things by hand", Sign::Brush), ("Players", Sign::Person), ("Compare", Sign::Layers), ("Cheats", Sign::Star)];
        let one = |(n, (name, sign)): (usize, (&str, Sign))| Item { sign: Some(sign), ..Item::new(id(slot).at(n), name) };
        Body::Items(Items { chosen: Some(chosen), ..Items::new(slot, all.into_iter().enumerate().map(one).collect()) })
    };
    let slider = Value::Slider { v: 30.0, from: 1.0, to: 240.0, step: 1.0, unit: " min".into() };
    let set = Entry::new(id("far"), "How far around", "", slider);
    // (the longest in any language, too)
    let acts = items("act", named(&["Go on until 1:06:40", "Until a house is finished", "Jusqu’à ce qu’une ressource manque"]));
    let words = Body::Story { title: "Symulacja i oszustwa".into(), text: "Now click on the map: large residence".into(), pic: None };
    let page = running().with("drawer", signs("part", 1)).with("owner", people("owner", 8)).with("drawer", signs("what", 0));
    page.with("set", Body::Options([set].into())).with("act", acts).with("beside", words)
}

#[test]
fn nothing_is_cut_or_covered() {
    let mut wrong = Vec::new();
    for (name, screen) in views() {
        for panel in [false, true] {
            for (what, page) in all().into_iter().map(|(what, _, p)| (what, p)).chain([("trying things", trying())]) {
                let ui = alone("night", "en", screen, placed(page, &screen, panel));
                wrong.extend(ui.problems().into_iter().map(|p| format!("{what}, {name}, panel {panel}: {p}")));
            }
        }
    }
    assert!(wrong.is_empty(), "{} mistakes:\n{}", wrong.len(), wrong.join("\n"));
}

/// Somebody has put it away and there is not even a handle: the land is all there is.
#[test]
fn nothing_is_left_of_it() {
    for (name, screen) in views() {
        let ui = alone("night", "en", screen, placed(page(""), &screen, true));
        assert!(ui.panels().is_empty() && ui.rect(BAR).is_none(), "{name}: {:?}", ui.panels());
    }
}

/// No button moves, whatever is going on: the bar looks as if it were always the same one.
#[test]
fn nothing_moves() {
    for (name, screen) in views() {
        let of = |page: Page| {
            let ui = alone("night", "en", screen, placed(page, &screen, true));
            let places = ["left", "play", "pace", "close", "end"].into_iter().flat_map(|slot| (0..5).map(move |n| (slot, n)));
            let there: Vec<_> = places.filter_map(|(slot, n)| Some((slot, n, ui.rect(id(slot).at(n))?))).chain(ui.rect(BAR).map(|r| ("bar", 0, r))).collect();
            assert_eq!(there.len(), 2 + 5 + 3 + 1 + 2 + 1, "{name}");
            there
        };
        let usual = of(running());
        let states = all().into_iter().filter(|(what, ..)| !["a running match", "folded"].contains(what)).map(|(what, _, p)| (what, p));
        for (what, page) in states.chain(opened()) {
            assert_eq!(of(page), usual, "{what}, {name}");
        }
    }
}

/// What a panel of a game has at the left stays free, and the bar is in the middle of the land, below what stands there.
#[test]
fn the_land_is_free() {
    for (name, screen) in views() {
        for panel in [false, true] {
            for (what, looks, page) in all() {
                let ui = alone("night", "en", screen, placed(page, &screen, panel));
                let (p, s, k) = (ui.rect(BAR).unwrap(), ui.screen(), ui.screen().unit());
                assert!(p.y >= 44.0 * k && p.y < 0.2 * s.h && p.bottom() <= s.h, "{what}, {name}: {p:?}");
                let (land, from) = if panel { (s.w * 0.109, s.w * 0.145) } else { (0.0, 0.0) };
                assert!(p.x >= from, "{what}, {name}, panel {panel}: {p:?} covers what is before {from}");
                assert!((p.x + p.w / 2.0 - (land + s.w) / 2.0).abs() < 0.03 * s.w, "{what}, {name}, panel {panel}: {p:?}");
                let small = s.h < 800.0 || s.zoom > 1.0 || s.touch;
                assert!(!looks || p.h < s.h * if small { 0.42 } else { 0.21 }, "{what}, {name}: {p:?}");
            }
        }
    }
}

/// The panel of a game with its small map leaves little of a small window: the bar is no longer in the middle, but all its
/// buttons are on its plate, and the panel is free.
#[test]
fn a_small_window_has_all_of_it() {
    let screen = Screen::new(800.0, 600.0).zoomed(0.75);
    let k = screen.unit();
    // (Settlers III and IV, in pixels: where the land begins, and where the bar may)
    for (land, from) in [(176.0, 284.0), (207.0, 294.0)] {
        let most = 2.0 * ((land + screen.w) / 2.0 - from);
        let above = || items("above", [(land / k, 1.0), (most / k, 0.0)].map(|p| Item { place: Some(p), ..Item::default() }).into());
        for (what, _, page) in all().into_iter().filter(|(what, ..)| ["running", "back", "replay"].contains(what)) {
            let ui = alone("night", "en", screen, page.with("above", above()));
            assert_eq!(ui.problems(), Vec::<String>::new(), "{what}, {from}");
            let plate = ui.rect(BAR).unwrap();
            assert!(plate.x >= from - 1.0 && plate.right() <= screen.w, "{what}, {from}: {plate:?}");
            for (slot, count) in [("left", 2), ("seen", 1), ("play", 5), ("pace", 3), ("close", 1), ("end", 2)] {
                for n in 0..count {
                    let n = if slot == "seen" { n + 1 } else { n };
                    let r = ui.rect(id(slot).at(n)).unwrap_or_else(|| panic!("{what}, {from}: {slot} {n} is not there"));
                    assert!(r.x >= plate.x && r.right() <= plate.right(), "{what}, {from}: {slot} {n} at {r:?} of {plate:?}");
                }
            }
        }
    }
}

/// The lists open over the bar, on the screen, and everybody in them can be reached.
#[test]
fn everybody_can_be_chosen() {
    for (name, screen) in views() {
        for panel in [false, true] {
            for (what, page) in opened() {
                let ui = alone("night", "en", screen, placed(page, &screen, panel));
                let s = ui.screen();
                let inside = |r: Rect| r.x >= 0.0 && r.right() <= s.w && r.y >= 0.0 && r.bottom() <= s.h;
                for p in ui.panels() {
                    assert!(inside(p), "{what}, {name}, panel {panel}: {p:?}");
                }
                let count = match what { "two players" => 2, "eight players" => 8, "24 players" => 24, _ => continue };
                let roomy = !s.touch && s.h >= 700.0 && s.zoom <= 1.0;
                for n in 0..=count {
                    let r = ui.rect(id("whose").at(n)).unwrap_or_else(|| panic!("{what}, {name}: {n} is not there"));
                    assert!(r.w > 60.0 && (!roomy || inside(r)), "{what}, {name}, panel {panel}: {n} at {r:?}");
                }
                assert!(ui.problems().iter().all(|p| p.starts_with("texts cover each other") || p.contains("covers")), "{what}, {name}: {:?}", ui.problems());
            }
        }
    }
}

/// Who plays which settlement from here on.
fn resume(count: u8) -> Page {
    let column = |title: &str, w: Len, least: f32, align: f32, drop: u8| Column { title: title.into(), w, least, align, drop, above: false };
    let columns = vec![
        column("", Len::Units(56.0), 56.0, 0.0, 0),
        column("Settlement", Len::Fill(1.0), 200.0, 0.0, 0),
        column("People", Len::Units(150.0), 130.0, 0.0, 1),
        column("Settlers", Len::Units(110.0), 90.0, 1.0, 3),
        column("Soldiers", Len::Units(110.0), 90.0, 1.0, 2),
        column("Team", Len::Units(130.0), 110.0, 0.0, 0),
        column("Who plays", Len::Units(370.0), 270.0, 0.0, 0),
    ];
    let names = |all: &[&str]| all.iter().map(|n| (*n).into()).collect();
    let mut choices = Vec::new();
    let mut choice = |slot: &str, n: u8, all: &[&str]| {
        let id = id(slot).at(n.into());
        choices.push(Entry::new(id, "", "", Value::Choice { names: names(all), at: 0 }));
        Cell::Press { id, name: all[0].into(), help: "".into() }
    };
    let rows = (1..=count).map(|n| {
        let mut cells = vec![Cell::Place { number: n.into(), color: [200, 20 * (n % 12), 60, 255] }, Cell::Name("Someone with a long name".into()), Cell::Note("Africans".into())];
        cells.extend([Cell::Note("1234".into()), Cell::Note("567".into()), choice("team", n, &["1", "2"])]);
        cells.push(if n == 2 { Cell::Name("Anna".into()) } else { choice("keeper", n, &["Computer (normal)", "Nobody"]) });
        Person { id: id("seat").at(n.into()), seat: (n == 2).then_some(0), who: Default::default(), cells, under: None }
    });
    let people = Body::People(People { id: id("resume"), columns, rows: rows.collect() });
    let page = Page { note: "You play Someone with a long name. The replay stays as it is.".into(), ..page("Play on from 1:06:40") };
    page.with("resume", people).with("choices", Body::Options(choices.into())).with("foot", items("foot", named(&["Back", "Play"])))
}

/// Who plays on is a table with everybody in it, as far as the screen has room for them.
#[test]
fn all_settlements_can_be_chosen() {
    for (name, screen) in views() {
        for skin in SKINS {
            for count in [2, 8, 20] {
                let ui = alone(skin, "en", screen, resume(count));
                assert_eq!(ui.problems(), Vec::<String>::new(), "{count}, {name}, {skin}");
                if ["desktop", "tv", "uhd"].contains(&name) {
                    assert!(ui.texts().iter().any(|t| &*t.text == "Africans"), "{count}, {name}, {skin}: which tribe it is");
                }
                let (p, s) = (ui.panels()[0], ui.screen());
                let foot = ui.rect(id("foot").at(0)).unwrap();
                assert!(foot.bottom() <= p.bottom() && p.bottom() <= s.h, "{count}, {name}, {skin}: {foot:?} {p:?}");
                let last = ui.rect(id("seat").at(count.into())).unwrap();
                let all = last.bottom() <= foot.y;
                assert!(all || p.h > 0.8 * s.area().h, "{count}, {name}, {skin}: {last:?} {foot:?} {p:?}");
                assert!(all || count > 2 && !(count == 8 && ["desktop", "tv", "uhd"].contains(&name)), "{count}, {name}, {skin}: {last:?} {foot:?}");
            }
        }
    }
}
