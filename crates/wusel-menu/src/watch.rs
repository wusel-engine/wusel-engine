// SPDX-License-Identifier: GPL-3.0-or-later

//! The bar of whoever watches a replay or a running match: at the upper edge of the page over the
//! land ([`crate::land`]), as small as it can be.
//!
//! Slots: `play` (buttons with signs, or with words while people choose), `whose` (people to look
//! at: each a number in their colour, or a sign), `more` (signs apart from those), `state` (the time
//! that has passed, and how long all of it is and how fast it goes) around `time` (the line of time),
//! `seats` (a list to choose from) under the page's title, `news` (what others have just done).
//! `fold`: only a small handle that opens the rest.

use crate::land::{bar_plate, button_side, holds, line, named, sign_button, under_lines};
use wusel_ui::{
    node::*,
    page::*,
    screen::Room,
    theme::{Plate, Theme},
};

/// Between two buttons, and between two groups of them.
const NEAR: f32 = 4.0;
const APART: f32 = 22.0;

/// Its number in its colour, who has it, and below that how it is doing.
fn settlement(r: &Person) -> Node {
    let (mut plate, mut words) = (Vec::new(), Vec::new());
    for c in &r.cells {
        match c {
            Cell::Place { number, color } => plate.push(disc(*color, *number)),
            Cell::Name(n) => words.push(label(n).lines(2)),
            Cell::Note(n) => words.push(note(n).lines(2)),
            _ => {}
        }
    }
    plate.push(column(words).gap(0.0).wide());
    press(r.id, row(plate).gap(12.0).align(Align::Center, Align::Start)).plate(Plate::Row).chosen(r.seat.is_some())
}

/// Only the number in its colour, or a sign: the rest is its help.
pub(crate) fn face(r: &Person, room: &Room) -> Node {
    let (mut kids, mut words) = (Vec::new(), Vec::new());
    for c in &r.cells {
        match c {
            Cell::Place { number, color } => kids.push(disc(*color, *number)),
            Cell::Sign(s) => kids.push(sign(*s, 38.0)),
            Cell::Name(n) | Cell::Note(n) if !n.is_empty() => words.push(n.to_string()),
            _ => {}
        }
    }
    let (w, h) = button_side(room);
    let n = press(r.id, row(kids).align(Align::Center, Align::Center)).plate(Plate::Tab).least(w, h).pad(-4.0, 0.0);
    n.chosen(r.seat.is_some()).help(&words.join(" · "))
}

/// The buttons of a slot.
fn items<'a>(page: &'a Page, slot: &str) -> &'a [Item] {
    if let Some(Body::Items(l)) = page.part(slot) { &l.items } else { &[] }
}

/// About how wide they are in one line. (Some have words and no sign.)
fn width(all: &[Item], room: &Room) -> f32 {
    let words = |s: &str| s.chars().map(|c| if c > '\u{2e7f}' { 27.0 } else { 14.0 }).sum::<f32>();
    let one = |i: &Item| {
        let shown = if i.pic.is_none() && i.sign.is_none() { words(&i.name) } else { 38.0 };
        let badge = if i.badge.is_empty() { 0.0 } else { words(&i.badge) + 6.0 };
        (shown + badge + 36.0).max(button_side(room).0) + NEAR
    };
    all.iter().map(one).sum()
}

/// Who has a button: everybody, but where the screen is low (or its letters are very large) only as
/// many as one line has room for, and always those who are looked at. The button for the next view
/// leads to the others.
fn shown<'a>(people: &'a People, room: &Room, per_line: usize) -> Vec<&'a Person> {
    let most = if room.h < 600.0 { per_line } else { usize::MAX };
    if people.rows.len() <= most {
        return people.rows.iter().collect();
    }
    let mut others = most.saturating_sub(people.rows.iter().filter(|r| r.seat.is_some()).count());
    let mut fits = || {
        let one = others > 0;
        others = others.saturating_sub(1);
        one
    };
    people.rows.iter().filter(|r| r.seat.is_some() || fits()).collect()
}

/// The buttons: in one line, or the people to look at in lines of their own.
fn buttons(page: &Page, room: &Room, most: f32) -> Vec<Node> {
    let nodes = |slot: &str| items(page, slot).iter().map(|i| sign_button(i, false, room)).collect::<Vec<_>>();
    let (mut play, more) = (nodes("play"), nodes("more"));
    let (play_wide, more_wide) = (width(items(page, "play"), room), width(items(page, "more"), room));
    // (a number in its colour, and the plate around it)
    let one = button_side(room).0.max(80.0) + NEAR;
    // (where somebody touches it, a line has as many as fit)
    let per_line = ((most / one) as usize).max(1);
    let whose: Vec<Node> = match page.part("whose") {
        Some(Body::People(p)) => shown(p, room, per_line).into_iter().map(|r| face(r, room)).collect(),
        _ => Vec::new(),
    };
    let wide = |n: usize| n as f32 * one;
    let group = |kids: Vec<Node>| row(kids).gap(NEAR);
    let mut first = Vec::new();
    let mut lines = Vec::new();
    let fits = play_wide + wide(whose.len()) + more_wide + 2.0 * APART < most;
    let mut below = Vec::new();
    let mut last = play_wide;
    if play_wide > most {
        let rest = play.split_off(play.len().div_ceil(2));
        lines.push(group(std::mem::replace(&mut play, rest)).align(Align::Center, Align::Center));
        last /= 2.0;
    }
    if last + APART + more_wide > most && !play.is_empty() && !more.is_empty() {
        lines.push(group(std::mem::take(&mut play)).align(Align::Center, Align::Center));
    }
    if !play.is_empty() {
        first.push(group(play));
    }
    if !whose.is_empty() {
        if fits { first.push(group(whose)) } else { below = whose }
    }
    if !more.is_empty() {
        first.push(group(more));
    }
    if !first.is_empty() {
        lines.push(row(first).gap(APART).align(Align::Center, Align::Center));
    }
    while !below.is_empty() {
        let rest = below.split_off(per_line.min(below.len()));
        lines.push(group(std::mem::replace(&mut below, rest)).align(Align::Center, Align::Center));
    }
    lines
}

/// The line of time between the time that has passed and what else there is to say.
fn time(page: &Page) -> Option<Node> {
    let (passed, rest) = match page.part("state") {
        Some(Body::Story { title, text, .. }) => (label(title), note(text)),
        _ => return None,
    };
    let Some(Body::Options(all)) = page.part("time") else {
        return Some(row(vec![passed, rest]).gap(14.0).align(Align::Center, Align::Center));
    };
    let e = all.first()?;
    if let Value::Head = e.value {
        return Some(line(e).wide());
    }
    let mut control = wusel_ui::skin::control(&e.value).id(e.id).wide();
    if let Some((_, marks)) = page.marks.iter().find(|(id, _)| *id == e.id) {
        control.marks = marks.clone();
    }
    Some(holds(row(vec![passed, control, rest]).gap(14.0).align(Align::Center, Align::Start), e))
}

pub(crate) fn bar(page: &Page, room: &Room, theme: &Theme, high: f32) -> Option<Node> {
    if let Some(Body::Items(l)) = page.part("fold") {
        let all = l.items.iter().map(|i| {
            let mut kids: Vec<Node> = i.sign.map(|s| sign(s, 26.0)).into_iter().collect();
            kids.push(label(&i.name));
            press(i.id, row(kids).gap(8.0).align(Align::Center, Align::Center)).plate(Plate::Tab).help(&i.help)
        });
        return Some(Node { id: l.id, ..row(all.collect()) }.plate(bar_plate(theme)).anchor(0.5, 0.0));
    }
    let far = room.w - 40.0;
    let usual: f32 = match page.part("seats") {
        Some(_) => 860.0,
        // (buttons for fingers are large: rather a wide bar than a high one)
        None if room.finger > 90.0 => far,
        None => 1240.0,
    };
    // (one line of buttons is worth a wider bar)
    let line = width(items(page, "play"), room) + APART + width(items(page, "more"), room) + 40.0;
    let most = if line <= far { usual.max(line) } else { usual }.min(far);
    let mut kids = Vec::new();
    let list = match page.part("seats") {
        Some(Body::Items(l)) => Some((l.id, l.items.iter().enumerate().map(|(n, i)| named(i, l.chosen == Some(n))).collect())),
        Some(Body::People(p)) => Some((p.id, p.rows.iter().map(settlement).collect())),
        _ => None,
    };
    let lines = buttons(page, room, most - 40.0);
    let few = lines.is_empty();
    let chooses = page.part("whose").is_none();
    // (while people choose, what they are done with stands below the list)
    let (above, below) = if chooses { (Vec::new(), lines) } else { (lines, Vec::new()) };
    kids.extend(above);
    kids.extend(time(page));
    if let Some((id, all)) = list {
        kids.push(label(&page.title).own(Align::Center));
        let all = Node { id, ..column(all) }.gap(4.0);
        // (the list moves, what is above and below it stays)
        kids.push(scroll(page.id.at(3), all).height(Len::Fit));
    }
    kids.extend(below);
    if let Some(Body::Story { text, .. }) = page.part("news") {
        kids.push(note(text).own(Align::Center));
    }
    if kids.is_empty() {
        return None;
    }
    let least = if few { 0.0 } else { most.min(640.0) };
    Some(column(kids).gap(4.0).align(Align::Stretch, Align::Start).plate(under_lines(theme)).least(least, 0.0).most(most, high).anchor(0.5, 0.0))
}
