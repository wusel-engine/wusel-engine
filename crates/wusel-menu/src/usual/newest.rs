// SPDX-License-Identifier: GPL-3.0-or-later

//! While a newer version is loaded: what it brings, as much of it as the page has room for, and
//! below that how much of it is here.

use std::rc::Rc;
use wusel_ui::{
    geom::Sides,
    node::*,
    page::*,
    points::{self, Letters, Points},
    screen::Room,
    theme::{Plate, Role, Theme},
};

/// How high the bar is.
const BAR: f32 = 22.0;
const GAP: f32 = 14.0;

/// What the page says: the name of the version, what it brings, and how much of it is here.
struct Told {
    title: Rc<str>,
    text: Rc<str>,
    bar: Option<Item>,
}

/// That, and what is left of the page.
fn told(page: &Page) -> (Told, Vec<Part>) {
    let mut t = Told { title: "".into(), text: "".into(), bar: None };
    let mut parts = Vec::new();
    for part in &page.parts {
        match &part.body {
            Body::Story { title, text, .. } => (t.title, t.text) = (title.clone(), text.clone()),
            Body::Items(l) => {
                let (bars, rest): (Vec<Item>, Vec<Item>) = l.items.iter().cloned().partition(|i| i.progress.is_some());
                t.bar = t.bar.or(bars.into_iter().next());
                parts.push(Part { slot: part.slot, body: Body::Items(Items { items: rest.into(), ..l.clone() }) });
            }
            _ => parts.push(part.clone()),
        }
    }
    (t, parts)
}

/// For a look with a frame of its own around it: the page with all of that as its middle.
pub fn page(page: &Page, theme: &Theme) -> Page {
    let (told, parts) = told(page);
    let mut p = Page { parts, ..page.clone() };
    let letters = Letters::new(theme);
    let middle = move |room: &Room| {
        let place = if room.h < 520.0 { Align::Start } else { Align::Center };
        column(vec![board(&told, &letters, (room.w, room.h))]).align(Align::Center, place).fill()
    };
    p.parts.insert(0, Part { slot: "people", body: Body::Own(Rc::new(middle)) });
    p
}

/// For all others the whole page: the looks take different amounts of it for their frames, and here
/// every unit counts.
pub fn arrange(page: &Page, room: &Room, theme: &Theme) -> Node {
    let (told, parts) = told(page);
    let low = room.h < 820.0;
    let panel = theme.look(Plate::Panel);
    let full = theme.panels && low;
    let (x, y) = if full { (0.0, 0.0) } else { (24.0, 16.0) };
    let pad = match () {
        _ if !theme.panels => (0.0, 0.0),
        _ if full => (panel.pad_x.min(14.0), panel.pad_y.min(12.0)),
        _ => (panel.pad_x, panel.pad_y),
    };
    let most = theme.page_width * room.fine;
    let (w, h) = ((room.w - 2.0 * x).min(most) - 2.0 * pad.0, room.h - 2.0 * (y + pad.1));
    let gap = if low { 8.0 } else { 16.0 };
    // the button, as high as its look and a finger want it
    let (letters, plate) = (&theme.texts[Role::Label as usize], theme.look(Plate::Button));
    let below = room.finger.max(letters.size * letters.line + 2.0 * plate.pad_y).max(if low { 50.0 } else { 60.0 }) + 6.0;
    let mut kids = Vec::new();
    let mut above = 0.0;
    // (over a picture without a panel nobody could read it, and the ground says what this is)
    if theme.panels && !low {
        kids.push(title(&page.title));
        let t = &theme.texts[Role::Title as usize];
        above = t.size * t.line + 6.0 + gap;
    }
    kids.push(column(vec![board(&told, &Letters::new(theme), (w, h - above - below - gap))]).align(Align::Center, Align::Center).fill());
    for p in &parts {
        if let Body::Items(l) = &p.body {
            kids.push(turning(l.items.iter().map(|i| super::button(i, true).least(280.0, 0.0)).collect()).align(Align::Center, Align::Center));
        }
    }
    let mut all = column(kids).gap(gap).fill();
    if theme.panels {
        all = all.plate(Plate::Panel);
        all.pad = Sides::of(pad.0 - panel.pad_x, pad.1 - panel.pad_y);
    }
    column(vec![all.most(most, 0.0)]).align(Align::Center, Align::Start).fill().pad(x, y)
}

/// All of it on one calm ground, in so much room.
fn board(told: &Told, l: &Letters, (w, h): (f32, f32)) -> Node {
    let rim = points::rim(l);
    // (the sentence can need a second line, and the name of the version too)
    let lines = |s: &str, w: f32| (s.chars().map(|c| if c >= '\u{2e80}' { 32.0 } else { 17.0 }).sum::<f32>() / w).ceil().clamp(1.0, 2.0);
    let inner = w - rim.0;
    let said_h = told.bar.as_ref().map_or(0.0, |i| 40.0 * lines(&i.name, inner - 110.0) + BAR + 8.0 + GAP);
    let head_h = 46.0 * lines(&told.title, inner * 0.8) + 10.0;
    let room = h - said_h - rim.1;
    let points = Points::of(&told.text, (inner, room - head_h), l);
    let mut news = vec![head(&told.title).lines(2).wide()];
    if !points.is_empty() {
        news.push(points.node());
    }
    // (should some letters be wider than was thought, it can be moved)
    let mut kids = vec![scroll("update-news", column(news).gap(10.0)).height(Len::Fit).most(0.0, room.max(60.0))];
    if let Some(i) = &told.bar {
        let words = row(vec![label(&i.name).lines(2).wide(), label(&i.note)]);
        kids.push(column(vec![words, progress(i.progress.unwrap_or(0.0)).wide().height(Len::Units(BAR))]).gap(8.0).wide());
    }
    points::on_ground(column(kids).gap(GAP)).width(Len::Units((points.wide + rim.0).min(w)))
}
