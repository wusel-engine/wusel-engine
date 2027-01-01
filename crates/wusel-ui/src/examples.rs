// SPDX-License-Identifier: GPL-3.0-or-later

//! One example of every building block there is, with a line on what it is for: the catalogue of the
//! interface is made of them (`cargo run --release -p wusel-skin-original --example catalog`).
//!
//! No list has to be kept: a new [`Kind`], [`Body`] or [`Value`] without an example here does not
//! compile. What stands in an example is made up; [`PICTURE`] is a picture of whoever draws them.

use crate::{
    draw::Pic,
    node::*,
    page::*,
    party::{Guest, House, Party, Stand},
    scene::Scene,
    theme::Plate,
};
use std::rc::Rc;
use wusel_input::{action::Action, icon::Icon, key::Key, kind::PadKind};

/// Stands for any picture.
pub const PICTURE: Pic = id("example picture");

/// The part of an example that somebody can use, where that is not all of it.
pub const USED: Id = id("example");

pub struct Example<T> {
    pattern: &'static str,
    /// What it is for.
    pub says: &'static str,
    pub make: fn() -> T,
    /// It is one of this kind.
    pub fits: fn(&T) -> bool,
}

impl<T> Example<T> {
    /// As it is called in the code: `Slider`.
    pub fn name(&self) -> &'static str {
        let name = self.pattern.split("::").nth(1).unwrap_or(self.pattern).trim_start();
        &name[..name.find(|c: char| !c.is_alphanumeric()).unwrap_or(name.len())]
    }
}

/// `match` without `_`: whatever is missing in the list is a mistake for the compiler.
macro_rules! one_of_each {
    ($(#[$doc:meta])* $name:ident: $of:ty, $made:ty, $any:path; $($pattern:pat => $says:literal, $make:expr;)*) => {
        $(#[$doc])*
        pub const $name: &[Example<$made>] = &[$(Example {
            pattern: stringify!($pattern),
            says: $says,
            make: || $make,
            fits: |x| $any(x, &|x| matches!(x, $pattern)),
        }),*];
        const _: fn(&$of) = |x| match x { $($pattern => {})* };
    };
}

fn any_kind(n: &Node, is: &dyn Fn(&Kind) -> bool) -> bool {
    is(&n.kind) || n.kids.iter().any(|k| any_kind(k, is))
}

fn the_body(b: &Body, is: &dyn Fn(&Body) -> bool) -> bool {
    is(b)
}

fn the_value(e: &Entry, is: &dyn Fn(&Value) -> bool) -> bool {
    is(&e.value)
}

fn names(all: &[&str]) -> Vec<Rc<str>> {
    all.iter().map(|n| Rc::from(*n)).collect()
}

fn three() -> Vec<Node> {
    ["One", "Two", "Three"].map(|n| button(n, n)).into()
}

fn card(n: usize) -> Node {
    column(vec![label(&format!("Card {}", n + 1)), note("as wide as the others")]).plate(Plate::Card)
}

fn sized(n: Node, w: f32, h: f32) -> Node {
    n.width(Len::Units(w)).height(Len::Units(h))
}

fn keys(waiting: Option<&str>) -> (Vec<Vec<Icon>>, PadKind, Option<Rc<str>>) {
    let key = |k, s: &str| Icon::Key(k, s.into());
    (vec![vec![key(Key::ControlLeft, "Ctrl"), key(Key::KeyS, "S")]], PadKind::Generic, waiting.map(Rc::from))
}

one_of_each! {
    /// Single blocks, for looks and for pages of their own kind.
    BLOCKS: Kind, Node, any_kind;
    Kind::Row { .. } => "Things side by side; `turning` makes a column of it where it is too narrow.", row(three()).gap(12.0);
    Kind::Column => "Things below each other.", column(three()).gap(8.0);
    Kind::Stack => "Things on top of each other, each at its anchor.",
        sized(stack(vec![picture(PICTURE, 1.0, 1.0).fill(), label("on a picture").plate(Plate::Bubble).anchor(0.5, 0.9)]), 320.0, 180.0);
    Kind::Grid { .. } => "Cards of the same width, as many beside each other as there is room for.", grid(180.0, 3, (0..5).map(card).collect()).gap(12.0).width(Len::Units(680.0));
    Kind::Flow { .. } => "Columns as in a newspaper, for things of different heights.",
        flow(200.0, 2, (1..5).map(|n| column(vec![label(&format!("Part {n}")), text(&"Some words. ".repeat(n * 2))]).plate(Plate::Card)).collect()).gap(12.0).width(Len::Units(560.0));
    Kind::Scroll { .. } => "A window on something higher than its room.", sized(scroll(USED, column((1..12).map(|n| text(&format!("Line {n}"))).collect())), 420.0, 170.0).plate(Plate::Panel);
    Kind::Text(_) => "Words. What they are (title, name, note …) is their role; how that looks says the theme.",
        column(vec![title("Title"), head("Head"), label("Label"), text("Body, of any length, with several lines if there is no room."), note("Note"), number("1 234").width(Len::Units(90.0))]).gap(4.0);
    Kind::Picture { .. } => "A picture, cut to its room or seen whole.", picture(PICTURE, 240.0, 150.0);
    Kind::Sign(..) => "A small sign in the colour of the text beside it; looks may bring their own.", row([Sign::Flag, Sign::Gear, Sign::Lock, Sign::Star].map(|s| sign(s, 36.0)).into()).gap(16.0);
    Kind::Space => "Nothing: keeps others apart.", row(vec![label("left"), space().height(Len::Units(20.0)), label("right")]).width(Len::Units(420.0));
    Kind::Progress(_) => "How far something is.", sized(progress(0.6), 420.0, 22.0);
    Kind::Steps { .. } => "How many of a few are done, each with a mark of its own.", steps(3, 7).width(Len::Units(320.0));
    Kind::Chart(_) => "Curves over the same time; with `reads` somebody can point at a moment.", sized(chart(curves()).id(USED), 560.0, 260.0);
    Kind::Plot(_) => "A picture somebody points at, such as a map, with fields and marks on it.", sized(plot(USED, land()), 400.0, 300.0);
    Kind::Disc { .. } => "The number of a player on their colour; a ring if nobody is there.", row(vec![seat(0), seat(1), disc([60, 140, 60, 255], 3), hollow(4)]).gap(12.0);
    Kind::Switch(_) => "On or off.", setting(USED, "A switch", switch(true)).width(Len::Units(520.0));
    Kind::Slider { .. } => "A number between two others.", setting(USED, "A slider", slider_in("%", 70.0, 0.0, 100.0, 5.0)).width(Len::Units(620.0));
    Kind::Choice { .. } => "One of several: with arrows, side by side, or as the tabs of a page.",
        column(vec![setting(USED, "With arrows", choice(&["Easy", "Normal", "Hard"], 1)), options(&["Short", "Usual", "Long"], 1).id("side by side"), tabs("tabs", &["Maps", "Random", "Mine"], 0)]).gap(12.0).width(Len::Units(620.0));
    Kind::Field { .. } => "Where somebody types.", column(vec![field("Wusel", "Name", 20).id(USED), field("", "What to type here", 20).id("empty")]).gap(8.0).width(Len::Units(420.0));
    Kind::Rows(_) => "A list of any length: rows are made when they come into view.",
        sized(rows(USED, 30, 52.0, |n| press(id("row").at(n), row(vec![label(&format!("Row {}", n + 1)).wide(), note("beside it")])).plate(Plate::Row).chosen(n == 1)), 520.0, 230.0);
    Kind::Carousel { .. } => "A few large things one after the other, the chosen one in the middle.",
        sized(carousel(USED, ["First", "Second", "Third"].map(|t| Stop { pic: Some(PICTURE), title: t.into(), note: "a few words".into() }).into(), 1), 760.0, 300.0);
    Kind::Table(_) => "Rows with columns under their titles; the least important column goes first where there is no room.", sized(numbers(), 560.0, 200.0);
    Kind::Places(_) => "Things anywhere on a picture, pushed apart where they would cover each other.",
        sized(places("places", vec![((0.25, 0.3), button(USED, "Here")), ((0.7, 0.65), button("there", "And there"))]), 520.0, 220.0).plate(Plate::Panel);
    Kind::Scene(_) => "Entries at the places of a painted picture behind the page (`scene.rs`). Only for looks with such a picture.", sized(on_the_picture(), 520.0, 260.0);
    Kind::Explain { .. } => "The help of whatever somebody is at.", column(vec![button(USED, "Somebody is here").help("This is said about it, always in the same place."), explain(2)]).gap(12.0).width(Len::Units(520.0));
    Kind::Keys { .. } => "The keys or buttons something is bound to; it can wait for new ones.", {
        let of = |w| { let (chords, pad, waiting) = keys(w); Node::new(Kind::Keys { chords, pad, waiting }) };
        column(vec![setting(USED, "Save", of(None)), setting("waits", "Load", of(Some("Press a key")))]).gap(8.0).width(Len::Units(520.0))
    };
    Kind::Hint { .. } => "The button of a controller with what it does here; nothing while somebody uses the mouse.", row(vec![button(USED, "Somebody is here"), hint(Action::Confirm, "Choose"), hint(Action::Back, "Back")]).gap(24.0);
    Kind::More { .. } => "How to hear more about what somebody is at, where there is more (`Page::told`).",
        row(vec![button(USED, "Somebody is here").help("What is said about it."), Node::new(Kind::More { word: "More".into(), mouse: "Right click: more".into(), touch: "Hold: more".into() })]).gap(24.0);
}

one_of_each! {
    /// What a page can have. Pages say only this; every look arranges it.
    PARTS: Body, Body, the_body;
    Body::Items(_) => "Things to choose from: ways of a menu, campaigns, maps, saved games.", Body::Items(Items { chosen: Some(1), ..Items::new("list", things()) });
    Body::Pick(_) => "One of a few that decides about the page: tabs, a difficulty, a preset.",
        Body::Pick(Pick { id: id("pick"), name: "Difficulty".into(), names: names(&["Easy", "Normal", "Hard"]), at: 1, help: "How strong the others are.".into(), tabs: false, key: None, notes: names(&["for a quiet evening", "as it is meant", "for those who know it"]), heads: Vec::new() });
    Body::Options(_) => "Lines to set something, one below the other.", Body::Options(VALUES.iter().map(|v| (v.make)()).collect());
    Body::Search { .. } => "Looks for something in the list of the page.", Body::Search { id: id("search"), text: "".into(), hint: "Search".into() };
    Body::People(_) => "Who takes part, one row each, with columns.", Body::People(people());
    Body::Party(_) => "Everybody who plays together, in one area of the first page.", Body::Party(party());
    Body::Story { .. } => "A picture and a longer text.", Body::Story { title: "A story".into(), text: "Told beside a list, or alone on a page. *Some of it* can stand out, and it moves if it is longer than its room.".into(), pic: Some(PICTURE) };
    Body::Explain(_) => "Room for the help of whatever somebody is at.", Body::Explain(2);
    Body::Own(_) => "Anything else, made of single blocks. Only where none of the others will do.", Body::Own(Rc::new(|_| column(vec![label("Made by the page itself"), progress(0.4)])));
}

one_of_each! {
    /// What a line of the options can be.
    VALUES: Value, Entry, the_value;
    Value::Head => "The heading of the lines below.", Entry::new("v-head", "A heading", "", Value::Head);
    Value::Switch(_) => "On or off.", Entry::new("v-switch", "A switch", "On or off.", Value::Switch(true));
    Value::Choice { .. } => "One of several, with arrows.", Entry { changed: true, ..Entry::new("v-choice", "A choice", "One of several.", Value::Choice { names: names(&["Short", "Usual", "Long"]), at: 1 }) };
    Value::Few { .. } => "One of a few with short names, side by side.", Entry::new("v-few", "A few", "All of them can be seen.", Value::Few { names: names(&["1", "2", "3"]), at: 1 });
    Value::Slider { .. } => "A number.", Entry::new("v-slider", "A number", "Between two others.", Value::Slider { v: 70.0, from: 0.0, to: 100.0, step: 5.0, unit: "%".into() });
    Value::Keys { .. } => "Keys and buttons.", Entry::new("v-keys", "Keys", "What it is bound to.", { let (chords, pad, waiting) = keys(None); Value::Keys { chords, pad, waiting } });
    Value::Text { .. } => "A text of somebody.", Entry::new("v-text", "A text", "Somebody types it.", Value::Text { text: "Wusel".into(), hint: "Name".into(), most: 20 });
    Value::Press(_) => "Something to press: it opens or does something.", Entry::new("v-press", "A button", "It opens something.", Value::Press("Open …".into()));
}

fn things() -> Vec<Item> {
    let item = |n: &str, note: &str| Item { note: note.into(), help: format!("What {n} is.").into(), ..Item::new(n, n) };
    vec![
        Item { pic: Some(PICTURE), sign: Some(Sign::Flag), ..item("Usual", "with a picture and a sign") },
        Item { pic: Some(PICTURE), progress: Some(0.4), ..item("Chosen", "with how far it is") },
        Item { pic: Some(PICTURE), locked: true, sign: Some(Sign::Lock), ..item("Locked", "nobody can use it yet") },
        Item { pic: Some(PICTURE), mark: Some(Sign::Film), badge: "IV".into(), steps: Some((2, 5)), ..item("Marked", "with a mark, a badge and steps") },
    ]
}

fn titled(all: &[(&str, f32)]) -> Vec<Column> {
    let column = |(n, (title, align)): (usize, &(&str, f32))| Column { title: (*title).into(), w: if n == 0 { Len::Fill(1.0) } else { Len::Units(120.0) }, least: 80.0, align: *align, drop: n.saturating_sub(1) as u8, above: false };
    all.iter().enumerate().map(column).collect()
}

fn numbers() -> Node {
    let line = |name: &str, a: &str, b: &str| press(name, row(vec![label(name), number(a), number(b)])).plate(Plate::Row);
    table(USED, titled(&[("Player", 0.0), ("Soldiers", 1.0), ("Gold", 1.0)]), vec![line("Anna", "120", "34"), line("Ben", "96", "51"), line("Computer", "144", "8")])
}

fn people() -> People {
    let person = |n: usize, name: &str, who| Person {
        id: id("person").at(n),
        seat: (n == 0).then_some(0),
        who,
        cells: vec![Cell::Place { number: n + 1, color: [[200, 40, 40, 255], [50, 90, 200, 255], [60, 150, 60, 255]][n] }, Cell::Name(name.into()), Cell::Press { id: id("tribe").at(n), name: "Romans".into(), help: "Another tribe.".into() }, Cell::Number("3".into())],
        under: None,
    };
    People { id: id("people"), columns: titled(&[("", 0.5), ("Name", 0.0), ("Tribe", 0.0), ("Team", 1.0)]), rows: vec![person(0, "Anna", Who::Here), person(1, "Ben", Who::Afar), person(2, "Computer", Who::Nobody)] }
}

fn party() -> Party {
    let guest = |seat: usize, name: &str, sign| Guest { id: id("guest").at(seat), seat, name: name.into(), sign, chosen: None };
    let house = |n: usize, name: &str, stand| House { id: id("house").at(n), name: name.into(), people: names(&[name]), stand };
    Party {
        id: id("party"),
        here: vec![guest(0, "Anna", Sign::Mouse), guest(1, "Ben", Sign::Pad)],
        places: 4,
        afar: vec![house(0, "Carla", Stand::Ready), house(1, "Dirk", Stand::Loading)],
        join: "Join".into(),
        press: "Press a button to join".into(),
        count: "2 from afar".into(),
        more: Rc::new(|n| format!("+{n} more").into()),
        says: "Anna chooses a map".into(),
        help: "Everybody who plays together.".into(),
    }
}

fn curves() -> Chart {
    let curve = |color, name: &str, up: f32| Curve { color, text: name[..1].into(), name: name.into(), points: (0..11).map(|x| (x as f32 / 10.0, up * (x as f32 / 10.0).powf(1.0 + up))).collect(), strong: up > 0.8 };
    Chart {
        curves: vec![curve([200, 60, 50, 255], "Anna", 0.9), curve([70, 110, 220, 255], "Ben", 0.6)],
        up: vec![(0.0, "0".into()), (0.5, "50".into()), (1.0, "100".into())],
        along: vec![(0.0, "0:00".into()), (0.5, "0:30".into()), (1.0, "1:00".into())],
        marks: vec![(0.4, "Peace ends".into())],
        at: Some(0.7),
        reads: true,
        filled: false,
    }
}

fn land() -> Plot {
    let field = Field { corners: [(0.1, 0.1), (0.5, 0.1), (0.5, 0.45), (0.1, 0.45)], color: [220, 170, 40, 255], text: "Area".into(), chosen: true, handles: true, hollow: false };
    let mark = |at, text: &str, color, chosen| Mark { at, color, text: text.into(), chosen, wrong: false };
    Plot { pic: Some(PICTURE), ratio: 1.6, fields: vec![field], discs: vec![mark((0.3, 0.7), "1", [200, 60, 50, 255], false), mark((0.75, 0.4), "2", [70, 110, 220, 255], true)], ..Plot::default() }
}

fn on_the_picture() -> Node {
    let scene = Scene::read("example", "[layout wide]\npicture = example\nsize = 520 260\n[place here]\nat = 150 90\n[place there]\nat = 370 180\n").unwrap_or_default();
    on_scene(&Rc::new(scene), 0, vec![(id("here"), button("here", "Here")), (id("there"), button("there", "And there"))])
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each is what it is listed as, has a name and says what it is for, and none is there twice.
    #[test]
    fn examples_are_what_they_say() {
        fn check<T>(all: &[Example<T>]) {
            for (n, e) in all.iter().enumerate() {
                assert!((e.fits)(&(e.make)()), "{}", e.name());
                assert!(!e.name().is_empty() && e.says.ends_with(['.', ')']), "{}", e.name());
                assert!(all[..n].iter().all(|o| o.name() != e.name()), "{} twice", e.name());
            }
        }
        check(BLOCKS);
        check(PARTS);
        check(VALUES);
        assert!(BLOCKS.iter().any(|e| e.name() == "Slider") && PARTS.iter().any(|e| e.name() == "Own"));
    }
}
