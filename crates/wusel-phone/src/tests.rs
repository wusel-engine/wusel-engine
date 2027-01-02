// SPDX-License-Identifier: GPL-3.0-or-later

use crate::arrange::{Part, lay};
use crate::check::{faults, glasses};
use crate::hand::{Out, Phone};
use crate::icon::Icon;
use crate::page::{Bit, Block, Button, Card, Curve, Page, Row, Window};
use crate::size::{Glass, is_phone};
use wusel_ui::node::id;
use wusel_ui::text::Fonts;

pub(crate) fn fonts() -> Fonts {
    let mut f = Fonts::default();
    f.add("regular", &include_bytes!("../../../assets/fonts/LiberationSans-Regular.ttf")[..]);
    f.add("bold", &include_bytes!("../../../assets/fonts/LiberationSans-Bold.ttf")[..]);
    f
}

fn button(n: u32, text: &str) -> Button<u32> {
    Button::new(n, text, Icon::Build)
}

fn frame() -> Page<u32> {
    Page {
        counts: ["1204", "318", "2456"].map(|n| (Icon::Goods.into(), n.into())).to_vec(),
        groups: (0..9).map(|n| Button::new(100 + n, "24", Icon::Sword).number(n.to_string())).collect(),
        all_groups: Some(Button::new(99, "9", Icon::More)),
        corner: vec![button(1, ""), button(2, "")],
        thumbs: ["Statistik", "Waren", "Siedler", "Bauen"].iter().zip(3..).map(|(t, n)| button(n, t)).collect(),
        news: vec![button(7, "Wir werden angegriffen").on(true)],
        ..Page::default()
    }
}

fn soldiers() -> Card<u32> {
    let all = ["Kämpfen", "Nur gehen", "Patrouille", "Halt", "Auswahl", "Fertig"];
    Card {
        title: "36 Soldaten · tippe ins Land, dann gehen sie los".into(),
        health: Some(0.8),
        buttons: all.iter().zip(20..).map(|(t, n)| button(n, t)).collect(),
    }
}

fn goods() -> Window<u32> {
    let row = |n: u32| Row {
        picture: Some(Icon::Goods.into()),
        value: "1204".into(),
        less: Some(200 + n * 4),
        more: Some(201 + n * 4),
        wanted: "1000".into(),
        exact: Some(202 + n * 4),
        deed: Some(203 + n * 4),
        ..Row::new("Goldbarren")
    };
    Window {
        tabs: ["Bestand", "Verteilung", "Reihenfolge"].iter().zip(40..).map(|(t, n)| button(n, t)).collect(),
        blocks: vec![Block::Title("Nahrung".into()), Block::Rows((0..30).map(row).collect())],
        foot: vec![Bit::Words("Ziel erreicht? Dann machen die Gebäude Pause.".into()), Bit::Picture(Icon::Pause.into())],
        ..Window::new(id("goods"))
    }
}

fn build() -> Window<u32> {
    let tile = |n: u32| button(300 + n, "Eisenschmelze").number("3");
    Window {
        tabs: ["Grund", "Metall", "Nahrung", "Siedlung", "Militär"].iter().zip(50..).map(|(t, n)| Button::plain(n, *t)).collect(),
        blocks: vec![Block::Tiles((0..11).map(tile).collect())],
        foot: vec![Bit::Words("Sägewerk kostet".into()), Bit::Picture(Icon::Goods.into()), Bit::Words("3 · tippe ins Land".into())],
        ..Window::new(id("build"))
    }
}

fn graph() -> Window<u32> {
    let curve = |n: usize| Curve {
        color: [200, 40 * n as u8, 30, 255],
        name: "Spieler mit Namen".into(),
        points: (0..50).map(|i| (i * n) as f32).collect(),
    };
    Window {
        title: "Statistik".into(),
        back: Some(1),
        tabs: vec![button(60, "Soldaten"), button(61, "Land")],
        blocks: vec![Block::Graph { curves: (1..5).map(curve).collect(), most: "196".into(), ends: ["0:00".into(), "1:24:05".into()] }],
        keys: vec![button(62, "Alle Zahlen"), button(63, "Zurück")],
        ..Window::new(id("graph"))
    }
}

fn pages() -> Vec<Page<u32>> {
    let window = |w| Page { window: Some(w), ..frame() };
    vec![frame(), Page { card: Some(soldiers()), ..frame() }, window(goods()), window(build()), window(graph())]
}

#[test]
fn nothing_lies_on_something_else_and_all_can_be_pressed_and_read() {
    let mut f = fonts();
    for g in glasses() {
        for p in pages() {
            let wrong = faults(&lay(&p, g, &mut f, &[], 0.0), g);
            assert!(wrong.is_empty(), "{g:?}: {wrong:#?}");
        }
    }
}

/// The land between the thumbs stays free: more than half of the glass while no window is open.
#[test]
fn the_land_is_seen() {
    let mut f = fonts();
    for g in glasses() {
        let l = lay(&frame(), g, &mut f, &[], 0.0);
        let hidden: f32 = l.parts.iter().map(|p| p.1.area()).sum();
        assert!(hidden < 0.45 * g.w * g.h, "{} in {g:?}", hidden / (g.w * g.h));
    }
}

#[test]
fn a_left_hander_has_all_at_the_other_side() {
    let (mut f, g) = (fonts(), Glass::new(2400.0, 1080.0, 15.5));
    let (right, left) = (lay(&frame(), g, &mut f, &[], 0.0), lay(&frame(), Glass { left_handed: true, ..g }, &mut f, &[], 0.0));
    let (a, b) = (right.part(Part::Map).expect("a map"), left.part(Part::Map).expect("a map"));
    assert!((a.x - (g.w - b.right())).abs() <= 1.0 && a.y == b.y);
    assert!(right.part(Part::Thumb).expect("buttons").x > g.w / 2.0 && left.part(Part::Thumb).expect("buttons").x < g.w / 2.0);
}

#[test]
fn a_tablet_is_none() {
    assert!(is_phone((2400, 1080), 15.5) && is_phone((720, 1600), 10.6));
    assert!(!is_phone((2560, 1600), 11.8) && !is_phone((1920, 1200), 8.8));
    assert!(!is_phone((1280, 720), 0.0));
}

fn shown(p: &Page<u32>) -> (Phone<u32>, Fonts) {
    let (mut phone, mut f) = (Phone::default(), fonts());
    phone.show(p, Glass::new(2400.0, 1080.0, 15.5), &mut f);
    (phone, f)
}

fn middle(phone: &Phone<u32>, deed: u32) -> (f32, f32) {
    phone.laid.spots.iter().find(|s| s.deed == deed).expect("a button").at.center()
}

#[test]
fn a_finger_presses_what_it_lifts_from() {
    let (mut phone, _) = shown(&frame());
    let (x, y) = middle(&phone, 6);
    assert!(phone.down(0, x, y, 0.0));
    assert_eq!(phone.up(0, x + 5.0, y, 0.1), [Out::Do(6)]);
    assert!(phone.down(0, x, y, 1.0));
    assert!(phone.up(0, x - 900.0, y, 1.1).is_empty(), "it went away from the button");
    assert!(!phone.down(0, 1200.0, 500.0, 2.0), "the land");
    assert!(!phone.has(0));
}

#[test]
fn held_it_goes_on_and_gets_faster() {
    let (mut phone, _) = shown(&Page { window: Some(goods()), ..frame() });
    let (x, y) = middle(&phone, 201);
    phone.down(0, x, y, 0.0);
    let mut times = Vec::new();
    for i in 0..200 {
        let now = f64::from(i) * 0.016;
        times.extend(phone.pass(now).iter().map(|_| now));
    }
    assert!(times[0] >= 0.4 && times.len() > 20, "{times:?}");
    assert!(times[1] - times[0] > 3.0 * (times[20] - times[19]));
    assert!(phone.up(0, x, y, 4.0).is_empty(), "it has done it already");
}

/// The other thumb closes the window: nothing goes on behind it.
#[test]
fn held_it_ends_with_its_button() {
    let (mut phone, mut f) = shown(&Page { window: Some(goods()), ..frame() });
    let (x, y) = middle(&phone, 201);
    phone.down(0, x, y, 0.0);
    assert_eq!(phone.pass(0.5), [Out::Do(201)]);
    phone.show(&frame(), Glass::new(2400.0, 1080.0, 15.5), &mut f);
    assert!(phone.pass(5.0).is_empty());
}

#[test]
fn a_window_scrolls_and_stops_at_its_end() {
    let page = Page { window: Some(goods()), ..frame() };
    let (mut phone, mut f) = shown(&page);
    let g = Glass::new(2400.0, 1080.0, 15.5);
    let (x, y) = middle(&phone, 207);
    let before = phone.laid.spots.iter().filter(|s| s.scrolls).map(|s| s.deed).max();
    phone.down(0, x, y, 0.0);
    for i in 1..40 {
        assert!(phone.moved(0, x, y - i as f32 * 200.0, f64::from(i) * 0.016).is_empty());
    }
    assert!(phone.up(0, x, y - 8000.0, 1.0).is_empty(), "it has scrolled");
    phone.show(&page, g, &mut f);
    let after = phone.laid.spots.iter().filter(|s| s.scrolls).map(|s| s.deed).max();
    assert!(after > before && after == Some(203 + 29 * 4), "{before:?} {after:?}");
    // a shorter one of the same name is not left empty
    let short = Window { blocks: vec![Block::Rows(vec![Row { deed: Some(5000), ..Row::new("Holz") }])], ..goods() };
    phone.show(&Page { window: Some(short), ..frame() }, g, &mut f);
    assert!(phone.laid.spots.iter().any(|s| s.deed == 5000));
}

#[test]
fn the_small_map_says_where() {
    let (mut phone, _) = shown(&frame());
    let m = phone.laid.map.expect("a map");
    assert!(phone.down(0, m.x + m.w / 2.0, m.y + 1.0, 0.0));
    let out = phone.moved(0, m.right() + 300.0, m.y + m.h / 2.0, 0.1);
    assert_eq!(out, [Out::Map(1.0, 0.5)]);
}

/// Idle buttons are there, but nobody can press them.
#[test]
fn what_is_not_possible_now() {
    let mut p = frame();
    p.thumbs[0] = p.thumbs[0].clone().dim(true);
    let (phone, _) = shown(&p);
    assert!(phone.laid.spots.iter().all(|s| s.deed != 3));
    assert_eq!(phone.laid.parts.iter().filter(|p| p.0 == Part::Thumb).count(), 4);
}
