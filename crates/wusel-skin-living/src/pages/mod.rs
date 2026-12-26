// SPDX-License-Identifier: GPL-3.0-or-later

//! Where everything stands. This file: the pieces all pages are made of, and
//! which page is arranged by whom.

mod campaign;
mod campaigns;
mod free;
mod general;
mod party;
mod sheets;
mod start;

use general::Also;
use crate::figures::{CREAM, INK};
use wusel_input::action::Action;
use wusel_ui::{
    draw::Color,
    geom::Sides,
    node::*,
    page::*,
    screen::Room,
    skin::{cells, headed, thumb, trimmed},
    theme::{Plate, Role, Theme},
};

/// Light text, for the calm sea only.
pub(crate) const LIGHT: Tone = Tone::Is([CREAM[0], CREAM[1], CREAM[2], 255]);
/// Notes on the red cloth.
const PALE: Tone = Tone::Is([255, 244, 218, 255]);
pub(crate) const FOAM: Tone = Tone::Is([226, 240, 246, 255]);
pub(crate) const SUNNY: Tone = Tone::Is([255, 228, 160, 255]);
pub(crate) const DARK: Tone = Tone::Is([INK[0], INK[1], INK[2], 255]);

pub fn arrange(page: &Page, room: &Room, theme: &Theme) -> Node {
    let roomy = room.w >= 1250.0 && room.h >= 640.0;
    let own = match &*page.kind {
        "choose" | "seat" | "message" | "behind" => Some(sheets::sheet(page, room)),
        "start" => Some(start::start(page, room, theme)),
        "campaigns" => campaigns::campaigns(page, room),
        "campaign" if roomy => campaign::campaign(page, room),
        "free" if roomy => free::free(page, room),
        _ => None,
    };
    tidy(own.unwrap_or_else(|| general::general(page, room)), false)
}

/// The id of a button that opens what there is no room for.
pub(crate) fn behind(slot: &str) -> Id {
    id(&format!("behind:{slot}"))
}

/// Controls show that somebody is there by a frame around them, so each has
/// to stand in one; what can be pressed has at least the plain one.
fn tidy(mut n: Node, held: bool) -> Node {
    let holds = held || n.holds;
    n.kids = std::mem::take(&mut n.kids).into_iter().map(|k| tidy(k, holds)).collect();
    if n.press && n.plate.is_none() {
        // it keeps the size it was made for
        (n.plate, n.pad) = (Some(Plate::Quiet), Sides::of(-14.0, -6.0));
    }
    let control = matches!(
        n.kind,
        Kind::Choice { .. } | Kind::Field { .. } | Kind::Slider { .. } | Kind::Switch(_) | Kind::Keys { .. }
    );
    if !control || held {
        return n;
    }
    let mut frame = row(Vec::new()).plate(Plate::Strip).pad(2.0, 0.0);
    (frame.w, frame.h, frame.holds) = (n.w, n.h, true);
    (frame.least_w, frame.least_h, frame.most_w, frame.most_h) = (n.least_w, n.least_h, n.most_w, n.most_h);
    (frame.own, frame.anchor, frame.spare, frame.off) = (n.own, n.anchor, n.spare, n.off);
    // (a field for several lines says so by its height)
    let lines = if matches!(n.kind, Kind::Field { .. }) && n.least_h >= MANY_LINES { n.least_h } else { 0.0 };
    (n.least_w, n.least_h, n.most_w, n.most_h) = (0.0, lines, 0.0, 0.0);
    (n.w, n.h, n.own, n.spare) = (if frame.w == Len::Fit { Len::Fit } else { Len::Fill(1.0) }, Len::Fit, None, false);
    frame.kids = vec![n];
    frame
}

/// A patch of mist for a few words over the map.
fn patch(n: Node) -> Node {
    n.plate(Plate::Panel)
}

/// Mist that lies at the lower edge of the screen, or on all of it.
fn bank(n: Node) -> Node {
    n.plate(Plate::Sheet).bleed()
}

/// Between a bank and what is above it: its mist reaches so far.
const ABOVE: f32 = 38.0;

fn back(page: &Page) -> Option<Node> {
    let word = page.back.as_ref()?;
    let arrow = row(vec![own_picture("arrow", 44.0, 36.0).tone(Tone::Ink)]).align(Align::Center, Align::Center);
    Some(press(BACK, arrow.least(64.0, 0.0)).plate(Plate::Quiet).key(Action::Back).help(word))
}

/// About how wide a text will be. Only the toolkit knows it exactly, but only
/// while it lays things out: this is for choosing between arrangements.
fn about(text: &str, size: f32) -> f32 {
    let one = |c: char| match c {
        'i' | 'j' | 'l' | 't' | 'f' | 'r' | 'I' | ' ' | '.' | ',' | ':' | '\'' => 0.32,
        'm' | 'w' | 'M' | 'W' => 0.88,
        '\u{2e80}'.. => 1.0,
        '\u{400}'..='\u{4ff}' => 0.62,
        c if c.is_uppercase() => 0.68,
        _ => 0.56,
    };
    text.chars().map(one).sum::<f32>() * size
}

/// The way back, the name of the page, and what there is to say about it, in
/// about so much room. `flat`: both together are no higher than the name alone.
fn heading(page: &Page, wide: f32, flat: bool) -> Node {
    let name = if flat && !page.note.is_empty() { head(&page.title) } else { title(&page.title) };
    let mut names = vec![name];
    if !page.note.is_empty() {
        let long = about(&page.note, 25.0) > wide - 130.0;
        names.push(note(&page.note).lines(if long { 2 } else { 1 }));
    }
    let mut kids: Vec<Node> = back(page).into_iter().collect();
    kids.push(column(names).gap(0.0).wide());
    row(kids).gap(16.0)
}

fn hints(page: &Page) -> Option<Node> {
    wusel_ui::skin::hints(page)
}

/// Item as a word at the foot of a page.
fn word(i: &Item) -> Node {
    word_in(i, 1)
}

/// The same with its name in up to so many lines.
fn word_in(i: &Item, lines: u16) -> Node {
    let mut kids = Vec::new();
    if let Some(p) = i.pic {
        kids.push(picture(p, 56.0, 40.0));
    }
    if let Some(s) = mark(i) {
        kids.push(sign(s, 28.0));
    }
    let mut names = vec![label(&i.name).lines(lines)];
    if !i.note.is_empty() {
        names.push(note(&i.note));
    }
    kids.push(column(names).gap(0.0).wide());
    held(i, press(i.id, row(kids).gap(12.0)).plate(Plate::Quiet))
}

/// Something that is done here: a peg, and what it is.
fn peg(i: &Item) -> Node {
    held(i, word(i).plate(Plate::Button))
}

/// The same where it may have little room: a name too long for one line takes two.
fn narrow_peg(i: &Item) -> Node {
    held(i, word_in(i, 2).plate(Plate::Button))
}

/// Too long for a flag about so wide.
fn note_is_long(i: &Item, wide: f32) -> bool {
    about(&i.note, 25.0) > wide - 130.0
}

/// The one thing a page is there for: a flag with its name on it, about so
/// `wide`.
fn flag(i: &Item, wide: f32) -> Node {
    // light on the cloth, also in the sun
    let mut names = vec![label(&i.name).role(Role::Head).tone(LIGHT)];
    // a longer note, such as what is in the way, stands over it
    let long = note_is_long(i, wide);
    if !i.note.is_empty() && !long {
        names.push(note(&i.note).tone(PALE));
    }
    let mut n = press(i.id, row(vec![column(names).gap(0.0).align(Align::Stretch, Align::Center).wide()])).plate(Plate::Main);
    n.pad.right = 14.0;
    n = held(i, n.least(300.0, 92.0));
    let mut all = Vec::new();
    if long {
        all.push(note(&i.note).lines(4).most(560.0, 0.0));
    }
    all.push(n);
    // its pole is higher than the cloth, and stands lower
    column(all).gap(36.0).also(|n| (n.pad.top, n.pad.bottom) = (16.0, 14.0))
}

/// The same with nothing but its name, where there is no room for more: the
/// rest is its help.
fn brief(i: &Item) -> Item {
    let all: Vec<&str> = [&*i.note, &*i.help].into_iter().filter(|s| !s.is_empty()).collect();
    Item { help: all.join(". ").into(), note: "".into(), ..i.clone() }
}

/// What an item says about how it is used, on whatever it has become.
fn held(i: &Item, mut n: Node) -> Node {
    (n.key, n.hold, n.first, n.off) = (i.key, i.hold, i.first, i.locked);
    let help = if i.help.is_empty() { &i.note } else { &i.help };
    n.help(help)
}

fn mark(i: &Item) -> Option<Sign> {
    if i.locked { Some(Sign::Lock) } else { i.sign }
}

/// How the lines of a list look: the same for all of them, so that its columns
/// stand in line.
#[derive(Clone, Copy)]
struct Look {
    /// Room for the badge.
    badge: f32,
    /// Some have a picture: the others leave room for one.
    pictures: bool,
    /// The note is below the name, because there is no room beside it.
    below: bool,
    /// Its note can be read in the line, and need not be the help as well.
    roomy: bool,
    high: f32,
    /// So wide are its columns; 0: there are none.
    cells: f32,
}

impl Look {
    /// For a list about so `wide`.
    fn of(l: &Items, wide: f32, room: &Room) -> Look {
        let all = &l.items;
        let cells = l.columns(wide).iter().map(|h| h.wide + 16.0).sum::<f32>();
        let badge = all.iter().map(|i| about(&i.badge, 28.0) + 8.0).fold(46.0, f32::max);
        let pictures = all.iter().any(|i| i.pic.is_some());
        let (mut below, mut lines, mut noted) = (false, 1.0f32, false);
        for i in all {
            let taken = 90.0
                + if i.badge.is_empty() { 0.0 } else { badge + 16.0 }
                + if pictures { 100.0 } else { 0.0 }
                + if i.progress.is_some() { 166.0 } else { 0.0 }
                + if mark(i).is_some() { 46.0 } else { 0.0 }
                + cells;
            let name = about(&i.name, 28.0);
            below |= cells == 0.0 && !i.note.is_empty() && name + about(&i.note, 25.0) + 16.0 > wide - taken;
            noted |= !i.note.is_empty();
            if name > wide - taken {
                lines = 2.0;
            }
        }
        let high = 30.0 + lines * 34.0 + if below && noted { 24.0 } else { 0.0 };
        Look { badge, pictures, below, roomy: room.w >= 1320.0, high, cells }
    }
}

/// An item of a long list: a stop along a trail.
fn line(i: &Item, chosen: bool, look: Look, columns: &[Head]) -> Node {
    let mut kids = Vec::new();
    if !i.badge.is_empty() {
        kids.push(badge(&i.badge).width(Len::Units(look.badge)));
    }
    if let Some(p) = i.pic {
        kids.push(rounded(thumb(i, p, 84.0, 48.0)).spare());
    } else if look.pictures {
        kids.push(space().width(Len::Units(84.0)).height(Len::Fit).spare());
    }
    let mut names = vec![label(&i.name).lines(2)];
    if look.below && !i.note.is_empty() {
        names.push(note(&i.note));
    }
    kids.push(column(names).gap(0.0).wide());
    if look.cells == 0.0 && !look.below && !i.note.is_empty() {
        kids.push(note(&i.note).right().spare());
    }
    if let Some(p) = i.progress {
        kids.push(progress(p).width(Len::Units(if look.roomy { 150.0 } else { 90.0 })).spare());
    }
    if let Some(s) = mark(i) {
        kids.push(sign(s, 30.0));
    }
    // (behind the sign, which would push them aside)
    kids.extend(cells(i, columns));
    let mut n = held(i, press(i.id, row(kids).gap(16.0)).plate(Plate::Row).chosen(chosen));
    if look.roomy {
        n = n.help(&i.help);
    }
    n.pad.right = -24.0;
    trimmed(i, n)
}

/// The number of a game, in the brown of old charts.
fn badge(s: &str) -> Node {
    label(s).tone(Tone::Accent)
}

fn pictured(p: wusel_ui::draw::Pic, w: f32, h: f32) -> Node {
    rounded(picture(p, w, h))
}

fn rounded(mut n: Node) -> Node {
    if let Kind::Picture { radius, .. } = &mut n.kind {
        *radius = 9.0;
    }
    n
}

fn own_picture(name: &str, w: f32, h: f32) -> Node {
    picture(&*format!("living.{name}"), w, h)
}

fn tinted(name: &str, w: Len, h: f32, color: Color) -> Node {
    own_picture(name, 1.0, h).width(w).tone(Tone::Is(color))
}

/// A list that may be thousands of lines long, about so `wide`.
fn lines(l: &Items, wide: f32, room: &Room) -> Node {
    if l.items.is_empty() {
        return asleep();
    }
    let (items, chosen, look, columns) = (l.items.clone(), l.chosen, Look::of(l, wide, room), l.columns(wide).to_vec());
    let mut n = rows(l.id, items.len(), look.high, move |i| line(&items[i], chosen == Some(i), look, &columns)).gap(4.0);
    named(&mut n, l);
    if let Kind::Rows(r) = &mut n.kind
        && l.sorted
    {
        r.letters = letters(l.items.iter().map(|i| &*i.name));
    }
    headed(l, wide, 24.0, n)
}

fn named(n: &mut Node, l: &Items) {
    if let Kind::Rows(r) = &mut n.kind {
        r.ids = l.items.iter().map(|i| i.id).collect();
        r.chosen = l.chosen;
        r.steady |= !l.titles.is_empty();
    }
}

/// Nothing here: he can as well take a nap.
fn asleep() -> Node {
    column(vec![own_picture("asleep", 210.0, 150.0).own(Align::Center)]).align(Align::Center, Align::Center).fill()
}

/// A line of the options, on the same trail.
fn entry(e: &Entry) -> Node {
    on_trail(wusel_ui::skin::entry(e))
}

fn on_trail(mut n: Node) -> Node {
    if n.plate == Some(Plate::Row) {
        n.pad.right = -24.0;
    } else {
        n = n.pad(16.0, 4.0);
    }
    n
}

fn options(slot: Id, all: &[Entry]) -> Node {
    scroll(slot, column(all.iter().map(entry).collect()).gap(4.0))
}

/// The same as wide as the page, with what each of them does where there is room.
fn options_wide(slot: Id, all: &[Entry], room: &Room) -> Node {
    scroll(slot, column(wusel_ui::skin::entries_in(all, room, room.w * 0.8, on_trail)).gap(4.0))
}

/// People as a table without lines: what stands in a row belongs together.
fn table(p: &People) -> Node {
    let mut p = p.clone();
    // room for the longest word of every column, whatever the language
    let need = |n: usize| p.rows.iter().filter_map(|r| r.cells.get(n)).map(cell).fold(0.0, f32::max);
    let need: Vec<f32> = (0..p.columns.len()).map(need).collect();
    for (c, need) in p.columns.iter_mut().zip(need) {
        if let Len::Units(w) = &mut c.w {
            *w = w.max(need);
        }
    }
    let mut n = wusel_ui::skin::people_with(&p, &|p| wusel_ui::party::house_cell(p, party::tent(40.0)));
    for r in n.kids.iter_mut().skip(1) {
        (r.plate, r.pad) = (None, Sides::of(16.0, 0.0));
    }
    n
}

/// About how wide what stands in a table is.
fn cell(c: &Cell) -> f32 {
    match c {
        Cell::Empty => 0.0,
        Cell::Name(s) => about(s, 28.0),
        Cell::Note(s) | Cell::Number(s) => about(s, 25.0) + 8.0,
        Cell::Sign(_) | Cell::Place { .. } => 44.0,
        Cell::Press { name, .. } => about(name, 28.0) + 28.0,
    }
}

/// Words that say what is behind a button without a name.
fn behind_button(slot: &str, parts: &[&Part]) -> Node {
    let mut names: Vec<&str> = Vec::new();
    for p in parts {
        match &p.body {
            Body::Items(l) => names.extend(l.items.iter().take(3).map(|i| &*i.name)),
            Body::Pick(k) => names.push(&k.name),
            Body::Options(o) => names.extend(o.iter().filter(|e| e.leads).chain(o.iter().filter(|e| !e.leads)).take(2).map(|e| &*e.name)),
            Body::Search { hint, .. } => names.push(hint),
            Body::Story { title, .. } => names.push(title),
            _ => {}
        }
    }
    names.retain(|n| !n.is_empty());
    names.truncate(4);
    let dots = row(vec![label("…").centered().wide()]).least(76.0, 0.0);
    press(behind(slot), dots).plate(Plate::Quiet).help(&names.join(", "))
}

/// What is set in lines of options there is no room for, or else what can be set.
fn rules_words(all: &[Entry]) -> String {
    let set = |e: &Entry| e.changed.then(|| e.value.chosen().map_or_else(|| e.name.to_string(), |n| format!("{}: {n}", e.name)));
    let mut names: Vec<String> = leading(all).into_iter().chain(all.iter().filter(|e| !e.leads).filter_map(set)).collect();
    if names.is_empty() {
        names = all.iter().filter(|e| !matches!(e.value, Value::Head)).map(|e| e.name.to_string()).collect();
    }
    let more = if names.len() > 3 { " …" } else { "" };
    names.truncate(3);
    names.join(", ") + more
}

/// A button for lines of options there is no room for.
fn rules_button(slot: &str, all: &[Entry]) -> Node {
    let text = rules_words(all);
    press(behind(slot), row(vec![label(&text).lines(2).wide(), sign(Sign::Down, 24.0)]).gap(10.0)).plate(Plate::Quiet).help(&text)
}

/// The button for everything that has no room, if there is anything.
fn rest(hidden: &[&Part]) -> Option<Node> {
    match hidden {
        [] => None,
        [one] => Some(behind_button(one.slot, hidden)),
        _ => Some(behind_button("*", hidden)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The frame around a field takes over its size, but the field still knows that it has several lines.
    #[test]
    fn a_field_for_several_lines_stays_one() {
        let framed = |high| tidy(field("", "What happened?", 100).least(200.0, high), false);
        let n = framed(MANY_LINES + 50.0);
        assert_eq!((n.least_h, n.kids[0].least_h), (MANY_LINES + 50.0, MANY_LINES + 50.0));
        assert_eq!(framed(40.0).kids[0].least_h, 0.0);
    }
}
