// SPDX-License-Identifier: GPL-3.0-or-later

//! A narrow strip in the middle of the upper edge of a match, for whoever looks for a fault: whose
//! view it is, and small buttons beside that. Below it, if somebody wants to read them, a few
//! groups of lines. Without `whom` it is only the small buttons `after`: something else says whose view it is.
//!
//! Slots of the page over the land ([`crate::land`]): `whom` (one person: number and colour, name,
//! and a note where there is room for it) between `before` and `after` (buttons with signs);
//! `said` (one for each group: its heading, and its lines); `also` (a button below them);
//! `room` (nothing to see: the `place` of its item says how wide all of this may be, and how high what
//! stands above it is, in units).

use crate::land::{button_side, sign_button, under_lines};
use wusel_ui::{
    node::*,
    page::*,
    screen::Room,
    theme::{Plate, Theme},
};

/// So wide are one column of lines and two of them.
const ONE: f32 = 560.0;
const TWO: f32 = 1040.0;

fn buttons(page: &Page, slot: &str, room: &Room) -> Vec<Node> {
    match page.part(slot) {
        Some(Body::Items(l)) => l.items.iter().map(|i| small(i, room)).collect(),
        _ => Vec::new(),
    }
}

/// For a mouse the buttons are as high as the line of words between them; for fingers as large as
/// everywhere else.
fn small(i: &Item, room: &Room) -> Node {
    let Some(s) = i.sign.filter(|_| !room.touch) else { return sign_button(i, false, room) };
    let mut kids = vec![sign(s, 26.0)];
    if !i.badge.is_empty() {
        kids.push(label(&i.badge));
    }
    press(i.id, row(kids).gap(4.0).align(Align::Center, Align::Center)).plate(Plate::Tab).least(46.0, 0.0).pad(-10.0, -6.0).height(Len::Units(42.0)).help(&i.help)
}

/// Whose view it is: nothing to press.
fn whom(page: &Page, far: f32) -> Vec<Node> {
    let Some(Body::People(p)) = page.part("whom") else { return Vec::new() };
    let one = |c: &Cell| match c {
        Cell::Place { number, color } => Some(disc(*color, *number)),
        Cell::Name(n) => Some(label(n).lines(2)),
        Cell::Note(n) if !n.is_empty() && far >= 900.0 => Some(note(n)),
        _ => None,
    };
    p.rows.iter().flat_map(|r| &r.cells).filter_map(one).collect()
}

fn group(title: &str, text: &str) -> Node {
    let mut kids = vec![label(title).tone(Tone::Accent)];
    kids.extend(text.lines().map(|l| note(l).lines(6).wide()));
    column(kids).gap(2.0)
}

pub(crate) fn strip(page: &Page, room: &Room, theme: &Theme, high: f32) -> Option<Node> {
    page.part("room")?;
    let given = if let Some(Body::Items(l)) = page.part("room") { l.items.first().and_then(|i| i.place) } else { None };
    let (far, above) = given.map_or((room.w - 40.0, 0.0), |(w, h)| (w.min(room.w - 40.0), h));
    let mut kids = buttons(page, "before", room);
    kids.extend(whom(page, far));
    kids.extend(buttons(page, "after", room));
    let line = row(kids).gap(10.0).align(Align::Center, Align::Center).plate(under_lines(theme)).most(far, 0.0).own(Align::Center);
    let mut all = Vec::new();
    if above > 0.0 {
        all.push(space().width(Len::Units(1.0)).height(Len::Units(above)));
    }
    all.push(line);
    let said = page.parts.iter().filter(|p| p.slot == "said");
    let mut groups: Vec<Node> = said.filter_map(|p| if let Body::Story { title, text, .. } = &p.body { Some(group(title, text)) } else { None }).collect();
    if !groups.is_empty() {
        let two = far >= TWO * 0.8 && groups.len() > 2;
        let body = if two {
            let right = groups.split_off(groups.len().div_ceil(2));
            row(vec![column(groups).gap(14.0).wide(), column(right).gap(14.0).wide()]).gap(28.0).align(Align::Stretch, Align::Start)
        } else {
            column(groups).gap(14.0)
        };
        let mut below = vec![scroll(page.id.at(5), body).height(Len::Fit)];
        if let Some(Body::Items(l)) = page.part("also") {
            let (w, h) = button_side(room);
            let one = |i: &Item| press(i.id, row(vec![label(&i.name)]).align(Align::Center, Align::Center)).plate(Plate::Tab).least(w, h).pad(10.0, 0.0).help(&i.help).own(Align::Start);
            below.extend(l.items.iter().map(one));
        }
        let wide = if two { TWO } else { ONE }.min(far);
        all.push(column(below).gap(8.0).plate(under_lines(theme)).width(Len::Units(wide)).most(wide, (high - above - 90.0).max(120.0) * 0.8).own(Align::Center));
    }
    Some(column(all).gap(4.0).align(Align::Center, Align::Start).anchor(0.5, 0.0))
}
