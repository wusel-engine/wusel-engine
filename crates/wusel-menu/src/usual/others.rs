// SPDX-License-Identifier: GPL-3.0-or-later

//! Pages of our own menus that are none of the four kinds in [`blocks`](super::blocks), made of the same pieces: the campaigns,
//! what a mission is about, who plays at this screen, somebody's profile, and what there is only to read.

use super::{blocks::Blocks, *};

/// The tab that is open on a page; 0 without any.
pub(super) fn tab(page: &Page) -> usize {
    page.parts.iter().find_map(|p| if let (Body::Pick(k), "tabs") = (&p.body, p.slot) { Some(k.at) } else { None }).unwrap_or(0)
}

/// The missions of this campaign are chosen on a map of the world.
pub(super) fn is_world(page: &Page) -> bool {
    matches!(page.part("main"), Some(Body::Items(l)) if l.items.iter().any(|i| i.place.is_some()))
}

pub(super) fn has(page: &Page) -> bool {
    match &*page.kind {
        "campaigns" => matches!(page.part("main"), Some(Body::Items(l)) if !l.items.is_empty()),
        "briefing" => page.part("main").is_some() || page.part("task").is_some(),
        "people" => matches!(page.part("people"), Some(Body::People(_))),
        "book" | "credits" => page.part("list").is_some(),
        "profile" => tab(page) == 0 && page.part("tabs").is_some(),
        _ => false,
    }
}

pub(super) fn body(b: &Blocks, parts: &mut Parts) -> Vec<Node> {
    let mut out: Vec<Node> = heading(b.page, Vec::new()).into_iter().collect();
    match &*b.page.kind {
        "campaigns" => campaigns(b, parts, &mut out),
        "briefing" => briefing(b, parts, &mut out),
        "people" => people(b, parts, &mut out),
        "profile" => profile(b, parts, &mut out),
        _ => reading(b, parts, &mut out),
    }
    out
}

/// All of them as tiles in three columns, each with how far somebody is.
fn campaigns(b: &Blocks, parts: &mut Parts, out: &mut Vec<Node>) {
    b.top(parts, out);
    // (what the one is about that somebody is at is told to whoever is at it)
    let about = parts.take("story").map(|p| &p.body);
    if let Some(Body::Items(l)) = parts.take("main").map(|p| &p.body) {
        let tiles = l.items.iter().enumerate().map(|(n, i)| campaign(b, i, l.chosen == Some(n))).collect();
        let mut kids = vec![grid(360.0, 3, tiles).gap(20.0)];
        if let Some(Body::Story { title, text, .. }) = about
            && !text.is_empty()
        {
            kids.push(column(vec![head(title).lines(2), rich(text)]).gap(6.0).plate(Plate::Card).wide());
        }
        out.push(scroll(b.page.id.at(2), column(kids).gap(25.0)));
    }
    let mut foot = Vec::new();
    for p in parts.take_if(|p| matches!(p.body, Body::Pick(_))) {
        if let Body::Pick(k) = &p.body {
            foot.push(b.choice(k).width(Len::Units(300.0)));
        }
    }
    if let Some(Body::Items(l)) = parts.take("more").map(|p| &p.body) {
        foot.extend(l.items.iter().map(|i| b.button(i).own(Align::End)));
    }
    if !foot.is_empty() {
        out.push(turning(foot).gap(12.0).wide());
    }
}

fn campaign(b: &Blocks, i: &Item, chosen: bool) -> Node {
    let mut kids: Vec<Node> = i.pic.map(|p| picture(p, 84.0, 84.0)).into_iter().collect();
    let mut words = vec![label(&i.name).lines(2)];
    if !i.note.is_empty() {
        words.push(note(&i.note).lines(2));
    }
    words.extend(i.progress.map(|n| progress(n).wide()));
    kids.push(column(words).gap(4.0).wide());
    kids.extend(i.sign.map(|s| sign(s, 26.0)));
    let help = if i.help.is_empty() { &i.note } else { &i.help };
    held(i, press(i.id, row(kids).gap(16.0)).plate(Plate::Button)).chosen(chosen).help(help).least(0.0, 2.0 * b.high + 12.0).wide()
}

/// What is to do, large; what happened and the tips below it; at the right the land and what begins.
fn briefing(b: &Blocks, parts: &mut Parts, out: &mut Vec<Node>) {
    let mut left = Vec::new();
    for slot in ["task", "story", "tips"] {
        let Some(Body::Story { title, text, .. }) = parts.take(slot).map(|p| &p.body) else { continue };
        let mut kids: Vec<Node> = (!title.is_empty()).then(|| head(title).lines(2)).into_iter().collect();
        if !text.is_empty() {
            kids.push(rich(text).times(if slot == "task" { 1.3 } else { 1.1 }));
        }
        let n = column(kids).gap(8.0).wide();
        left.push(if slot == "tips" { n.plate(Plate::Card) } else { n });
    }
    let left = scroll(b.page.id.at(5), column(left).gap(20.0));
    let more = parts.take("more").and_then(|p| if let Body::Items(l) = &p.body { Some(turning(l.items.iter().map(|i| b.button(i)).collect()).gap(10.0)) } else { None });
    let mut right = Vec::new();
    let mut high = b.below(out);
    if let Some(p) = parts.take("main") {
        // (lower where the buttons below it leave less)
        let (w, h) = b.land_size();
        let h = h.min((high - b.stays(parts) - 28.0).max(120.0));
        high -= h + 12.0;
        let land = match &p.body {
            Body::Own(f) => f(&Room { w, h, ..*b.room }),
            body => skin::part(body, b.room),
        };
        right.push(land.width(Len::Units(w)).height(Len::Units(h)));
    }
    right.push(b.beside(parts, false, false, high).tall());
    let right = column(right).gap(12.0).width(Len::Units(b.side)).tall();
    out.push(b.two(column([left].into_iter().chain(more).collect()).gap(12.0), right));
}

/// The places at this screen as tiles in four columns; who sits at another machine has one, too.
fn people(b: &Blocks, parts: &mut Parts, out: &mut Vec<Node>) {
    if let Some(Body::Story { text, .. }) = parts.take("story").map(|p| &p.body) {
        out.push(rich(text).lines(3));
    }
    if let Some(Body::People(t)) = parts.take("people").map(|p| &p.body) {
        let all = grid(250.0, 4, t.rows.iter().map(|r| somebody(b, r)).collect()).gap(14.0);
        out.push(Node { id: t.id, ..scroll(b.page.id.at(3), all) });
    }
    let act = parts.take("act").and_then(|p| if let Body::Items(l) = &p.body { Some(b.acts(l).width(Len::Units(b.side))) } else { None });
    let rest = b.rest(parts).unwrap_or_else(|| space().height(Len::Fit));
    out.push(row([rest.wide()].into_iter().chain(act).collect()).gap(25.0).align(Align::End, Align::Start).wide());
}

fn somebody(b: &Blocks, r: &Person) -> Node {
    // (everybody begins at their own place)
    let mut mine = r.seat;
    let mut cells = r.cells.iter().enumerate().filter(|(_, c)| !matches!(c, Cell::Empty)).map(|(at, c)| {
        let n = skin::cell(c, 2, r.under(at));
        let wide = matches!(c, Cell::Name(_) | Cell::Note(_) | Cell::Press { .. });
        let n = if wide { n.wide() } else { n };
        (at, if n.press { n.plate(Plate::Field).begins(mine.take()) } else { n })
    });
    // who it is, and below that what has been chosen
    let (mut first, mut below) = (Vec::new(), Vec::new());
    for (at, n) in &mut cells {
        if at < 3 { first.push(n) } else { below.push(n) }
    }
    let mut kids = vec![row(first).gap(12.0).wide()];
    if !below.is_empty() {
        kids.push(grid(100.0, 2, below).gap(8.0).wide());
    }
    let n = column(kids).gap(10.0).plate(if r.who == Who::Free { Plate::Row } else { Plate::Card }).least(0.0, 2.0 * b.high);
    Node { id: r.id, ..n }.wide()
}

/// The last matches at the left, and at the right who it is and what can be done about that.
fn profile(b: &Blocks, parts: &mut Parts, out: &mut Vec<Node>) {
    b.top(parts, out);
    let over = b.page.aside.first();
    let list = match parts.take("list").map(|p| &p.body) {
        Some(Body::Items(l)) => lines(l, b.left - BAR),
        _ => b.empty(over.map_or("", |i| &i.name), over.map_or("", |i| &i.help)),
    };
    let left = over.map(|i| head(&i.name).lines(1)).into_iter().chain([list.fill()]).collect();
    let mut right = Vec::new();
    if let Some(Body::Story { title, text, .. }) = parts.take("story").map(|p| &p.body) {
        right.push(column(vec![head(title).lines(2), rich(text)]).gap(6.0).plate(Plate::Card).wide());
    }
    if let Some(Body::Items(l)) = parts.take("honours").map(|p| &p.body) {
        right.extend(l.items.iter().map(|i| line(i, false)));
    }
    let more: Vec<&Item> = parts.take("more").into_iter().flat_map(|p| if let Body::Items(l) = &p.body { l.items.iter() } else { [].iter() }).collect();
    let mut buttons = (!more.is_empty()).then(|| b.pairs(&more, |i| b.button(i)));
    // (so many that they leave no room for the words: they move with them)
    if b.pairs_high(&more) > b.below(out) * 0.6 {
        right.extend(buttons.take());
    }
    let right = scroll(b.page.id.at(5), column(right).gap(10.0));
    let right = column([right].into_iter().chain(buttons).collect()).gap(12.0).width(Len::Units(b.side)).tall();
    out.push(b.two(column(left).gap(10.0), right));
}

/// How wide the list beside something to read is.
const NAMES: f32 = 360.0;

/// What there is at the left, and all about one of it in the rest of the page.
fn reading(b: &Blocks, parts: &mut Parts, out: &mut Vec<Node>) {
    b.top(parts, out);
    let list = match parts.take("list").map(|p| &p.body) {
        Some(Body::Items(l)) => lines(l, NAMES - BAR),
        _ => space(),
    };
    let w = b.room.w - NAMES - 25.0;
    let mut words = match parts.take("story").map(|p| &p.body) {
        Some(Body::Story { title, text, .. }) => b.words(title, text),
        Some(Body::Own(f)) => vec![f(&Room { w, h: b.room.h - 2.0 * b.high, ..*b.room }).fill()],
        Some(body) => vec![skin::part(body, b.room)],
        None => vec![space()],
    };
    if let Some(Body::Items(l)) = parts.take("act").map(|p| &p.body) {
        words.push(row(vec![space().height(Len::Fit).wide(), b.acts(l).width(Len::Units(b.side))]).wide());
    }
    out.push(row(vec![list.width(Len::Units(NAMES)).tall(), column(words).gap(12.0).fill()]).gap(25.0).fill());
}
