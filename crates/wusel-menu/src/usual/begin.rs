// SPDX-License-Identifier: GPL-3.0-or-later

//! The first page of our own menus for the games, and the one behind "Single player": both are the same frame. Every entry has
//! its place, which it keeps from one of them to the other and from one game to the next. Where there is no room for that (a
//! phone, very large letters) the page stands as in [`front`](super::front).

use super::front::{Stage, acts, wide};
use wusel_ui::{
    node::*,
    page::*,
    party,
    screen::Room,
    theme::{Plate, Role, Theme},
};

/// The frame is this large, and everything in it is said in its pixels.
const FRAME: (f32, f32) = (1280.0, 720.0);
/// The entries: where they begin, how wide they are, and how wide one of two beside each other.
const X: f32 = 48.0;
const W: f32 = 460.0;
const HALF: f32 = 225.0;
/// How high an entry is, and from one to the next.
const HIGH: f32 = 48.0;
const STEP: f32 = 58.0;
/// Where the first entry stands, and the line above the last one.
const FIRST: f32 = 292.0;
const RULE: f32 = 602.0;
/// The last match.
const CARD: (f32, f32, f32, f32) = (860.0, 32.0, 372.0, 346.0);
/// Letters have their size in a frame this much larger.
const LETTERS: f32 = 1.25;

/// How large the frame is here, or nothing if it has no room.
fn scale(room: &Room) -> Option<f32> {
    let k = (room.w / FRAME.0).min(room.h / FRAME.1).clamp(LETTERS, 1.6);
    (room.w >= (CARD.0 + CARD.2 - X).max(1000.0) * k && room.h >= 700.0 * k && room.finger <= (HIGH + 4.0) * k).then_some(k)
}

/// `logo`: the picture of the game's name, else it stands there in letters. `sign`: our own, beside the version.
pub fn arrange(page: &Page, room: &Room, theme: &Theme, logo: Option<Id>, own: Option<Id>) -> Option<Node> {
    let k = scale(room)?;
    let t = k / LETTERS;
    let Some(Body::Items(main)) = page.part("main") else { return None };
    let news: &[Item] = if let Some(Body::Items(l)) = page.part("news") { &l.items } else { &[] };
    let switch = if let Some(Body::Items(l)) = page.part("switch") { l.items.first() } else { None };
    let is = |i: &Item, name: &str| i.id == id(name);

    // what goes where: the ways to play below each other, what is seldom needed two beside each other, and the way out
    let (mut all, mut pairs): (Vec<Option<&Item>>, Vec<&Item>) = (Vec::new(), Vec::new());
    let (mut last, mut me, mut way_out) = (None, None, None);
    for i in main.items.iter() {
        match () {
            _ if is(i, "continue") => last = Some(i),
            _ if is(i, "people") => me = Some(i),
            _ if is(i, "quit") || i.id == BACK => way_out = Some(i),
            _ if is(i, "tutorial") => pairs.insert(0, i),
            _ if i.id.is_none() => all.push(None),
            _ if i.rank == Rank::Small => pairs.push(i),
            _ => all.push(Some(i)),
        }
    }
    // (beside the settings, which are the last of them)
    if let Some(s) = switch {
        pairs.insert(pairs.len().saturating_sub(1), s);
    }
    // (a match to go on with that has no picture is an entry like the others)
    let card = last.filter(|i| i.pic.is_some());
    all.extend(last.filter(|i| i.pic.is_none()).map(Some));
    // (the places that stay empty are at the top, where the first page has its lessons: here they stand elsewhere)
    while all.first().is_some_and(Option::is_none) {
        all.remove(0);
    }

    let mut stage = Stage::new(room);
    let mut put = |n: Node, (x, y, w, h): (f32, f32, f32, f32)| stage.put(n, (x * k).round(), (y * k).round(), (w * k).round(), (h * k).round());
    let high = |n: f32| Len::Units((n * k).round());
    let mark = |i: &Item, look: &str| {
        let s = if switch.is_some_and(|s| s.id == i.id) { Sign::Swap } else { i.sign.unwrap_or(Sign::Right) };
        row(vec![sign(s, 26.0 * k)]).align(Align::Center, Align::Center).look(look).width(high(HIGH)).height(high(HIGH))
    };
    // (the sign fills the left end of its entry, whose plate has no edge inside then)
    let entry = |i: &Item, half: bool| {
        let mut what = vec![mark(i, if half { "mark-quiet" } else { "mark" }), label(&i.name).times(if half { 0.94 * t } else { 1.06 * t }).lines(1).brief().wide()];
        if i.sign == Some(Sign::Trial) && !i.note.is_empty() {
            what.push(note(&i.note).times(0.86 * t).tone(Tone::Accent).lines(1));
        }
        if !i.badge.is_empty() {
            what.push(label(&i.badge).times(t).tone(Tone::Accent).lines(1));
        }
        if let Some(p) = i.progress {
            what.push(progress(p).width(high(70.0)));
        }
        what.push(space().width(Len::Units(4.0)).height(Len::Fit));
        let n = press(i.id, row(what).gap(12.0 * k));
        acts(i, Node { tight: true, ..n }.look(if half { "dark" } else { "start" }))
    };

    // the name of the game, which version this is, and who plays
    let name = match logo {
        Some(l) => picture(l, W * k, 126.0 * k).fitted(Fit::Whole),
        None => column(vec![title(&page.title).lines(1).centered().wide()]).align(Align::Stretch, Align::Center),
    };
    put(name, (X, 56.0, W, 126.0));
    let (version, new) = match news {
        [v, .., n] => (Some(v), Some(n)),
        [one] if is(one, "which-version") || one.rank != Rank::Main => (Some(one), None),
        [one] => (None, Some(one)),
        [] => (None, None),
    };
    if let Some(i) = version {
        let mut what: Vec<Node> = own.map(|p| picture(p, 20.0 * k, 20.0 * k)).into_iter().collect();
        what.push(note(&i.name).times(0.86 * t).lines(1));
        let n = acts(i, press(i.id, row(what).gap(8.0)).look("version"));
        // (only the words of it can be pressed)
        let w = (wide(&i.name, Role::Note, theme) * 0.86 * t / k + 50.0).min(W);
        put(n, (X + (W - w) / 2.0, 183.0, w, 30.0));
    }
    match me {
        Some(i) => {
            let mut what = vec![sign(i.sign.unwrap_or(Sign::Person), 24.0 * k)];
            // (the name somebody plays with, and where that leads)
            if !i.note.is_empty() {
                what.push(label(&i.note).times(0.94 * t).lines(1).brief().wide());
            }
            what.push(note(&i.name).times(0.94 * t).lines(1));
            if i.note.is_empty() {
                what.push(space().height(Len::Fit).wide());
            }
            if !i.badge.is_empty() {
                what.push(label(&i.badge).times(t).tone(Tone::Accent).lines(1));
            }
            put(acts(i, press(i.id, row(what).gap(12.0 * k)).look("dark")), (X, 226.0, W, HIGH));
        }
        // (the page behind "Single player" has its name there)
        None if page.part("switch").is_none() => put(column(vec![head(&page.title).times(t).lines(1).wide()]).align(Align::Stretch, Align::Center), (X, 226.0, W, HIGH)),
        None => {}
    }

    // the entries: where there are more than usual they move together
    let lines = pairs.len().div_ceil(2);
    let gap = if lines > 0 { 16.0 } else { 0.0 };
    let step = ((RULE - 4.0 - FIRST - gap) / (all.len() + lines).max(1) as f32).min(STEP);
    let tall = (step - 10.0).min(HIGH).max(step * 0.8);
    for (n, i) in all.iter().enumerate() {
        if let Some(i) = i {
            put(entry(i, false).height(high(tall)), (X, FIRST + n as f32 * step, W, tall));
        }
    }
    // (on the first page they end right above the line, however few entries there are)
    let from = if switch.is_some() { RULE - 4.0 - lines as f32 * step } else { FIRST + all.len() as f32 * step };
    for (n, i) in pairs.iter().enumerate() {
        let alone = n + 1 == pairs.len() && n % 2 == 0;
        let x = if n % 2 == 1 { X + W - HALF } else { X };
        put(entry(i, true).height(high(tall)), (x, from + (n / 2) as f32 * step, if alone { W } else { HALF }, tall));
    }
    if let Some(i) = way_out {
        put(space().look("rule"), (X, RULE, W, 1.0));
        put(entry(i, true), (X, 614.0, W, HIGH));
    }

    // the last match, with its picture
    let (x, y, w, h) = CARD;
    if let Some(i) = card {
        let pad = theme.look(Plate::Panel);
        let mut kids = vec![picture(i.pic.unwrap_or_default(), (w - 20.0) * k, 203.0 * k).fitted(if i.map { Fit::Land } else { Fit::Cover }).wide()];
        kids.push(column(vec![note(&i.note).times(t).lines(1).brief().centered().wide()]).align(Align::Stretch, Align::Center).wide().fill());
        let on = row(vec![sign(i.sign.unwrap_or(Sign::Play), 26.0 * k), label(&i.name).times(1.06 * t).lines(1).centered().wide()]);
        kids.push(acts(i, press(i.id, on).plate(Plate::Main)).height(high(HIGH)).wide());
        put(column(kids).gap(8.0).plate(Plate::Panel).pad(10.0 * k - pad.pad_x, 10.0 * k - pad.pad_y), CARD);
    }
    // what somebody has to read stands below it, or in its place
    let below = if card.is_some() { y + h + 12.0 } else { y };
    if let Some(i) = new {
        let what = vec![sign(i.sign.unwrap_or(Sign::Star), 22.0 * k).tone(Tone::Accent), label(&i.name).times(0.94 * t).lines(1).brief().wide()];
        put(acts(i, press(i.id, row(what).gap(10.0 * k)).look("dark")), (x, below, w, HIGH));
    }
    // and who is here at the lower edge
    if let Some(Body::Party(p)) = page.part("people") {
        put(column(vec![party::arrange(p, w * k, 84.0, &Default::default())]).align(Align::Stretch, Align::End), (x, 520.0, w, 142.0));
    }
    Some(stage.done())
}
