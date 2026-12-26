// SPDX-License-Identifier: GPL-3.0-or-later
//! What lies on the boards: planks with names, cards, lines, framed pictures.
//! All sizes are units.

use crate::{
    color::{CREAM, GOLD, GREEN},
    measure::*,
};
use wusel_ui::{
    draw::Pic,
    node::*,
    page::*,
    screen::Room,
    skin,
    theme::{Plate, Role},
};

/// A picture that fills its place.
pub fn full(pic: impl Into<Pic>) -> Node {
    picture(pic, 1.0, 1.0).fill()
}

/// All of a picture, never cut.
pub fn whole(pic: impl Into<Pic>, w: f32, h: f32) -> Node {
    let mut n = picture(pic, w, h);
    if let Kind::Picture { fit, .. } = &mut n.kind {
        *fit = Fit::Whole;
    }
    n
}

/// All of a picture; what it leaves of its place is dark wood.
pub fn on_planks(pic: Pic) -> Node {
    stack(vec![full("village.plain"), whole(pic, 1.0, 1.0).fill()]).fill()
}

/// A picture in a wooden frame. `cut`: fill the place, else show all of it.
pub fn mounted(pic: Pic, cut: bool) -> Node {
    let p = if cut { full(pic) } else { on_planks(pic) };
    let frame = space().plate(Plate::Field).chosen(true);
    stack(vec![column(vec![p]).pad(9.0, 9.0).fill(), frame])
}

/// A few letters or a sign on a round piece of dark wood.
fn on_seal(inside: Node, size: f32) -> Node {
    let inside = row(vec![inside]).align(Align::Center, Align::Center).fill();
    stack(vec![whole("village.seal", size, size), inside]).width(Len::Units(size)).height(Len::Units(size))
}

/// The number of a game.
pub fn badge(text: &str, size: f32) -> Node {
    on_seal(label(text).role(Role::Note).tone(Tone::Is(GOLD)).centered().wide(), size)
}

/// The sign of an item: locked, or its own.
fn sign_of(i: &Item) -> Option<Sign> {
    if i.locked { Some(Sign::Lock) } else { i.sign }
}

/// What a plank `w` wide has for its words, and the size of its name.
fn plank_room(i: &Item, w: f32) -> (f32, f32) {
    let main = i.rank == Rank::Main;
    let mut room = w - if main { 60.0 } else { 48.0 };
    room -= if i.pic.is_some() { 110.0 } else { 0.0 };
    room -= if sign_of(i).is_some() { if main { 58.0 } else { 44.0 } } else { 0.0 };
    room -= if i.key.is_some() { 62.0 } else { 0.0 };
    (room.max(60.0), if main { 40.0 } else { 29.5 })
}

/// How high a plank has to be for its words.
pub fn plank_h(i: &Item, w: f32) -> f32 {
    let (room, size) = plank_room(i, w);
    let name = lines_of(&i.name, size, room).min(2) as f32 * size * 1.2;
    let note = if i.note.is_empty() { 0.0 } else { lines_of(&i.note, 27.0, room).min(2) as f32 * 34.0 };
    let pic = if i.pic.is_some() { 64.0 } else { 0.0 };
    (name + note).max(pic) + 18.0
}

/// An item as a plank `w` wide with its name; signs stand before it.
pub fn plank(i: &Item, w: f32) -> Node {
    let (room, size) = plank_room(i, w);
    let main = i.rank == Rank::Main;
    let mut kids = Vec::new();
    if let Some(p) = i.pic {
        kids.push(picture(p, 96.0, 64.0));
    }
    if let Some(s) = sign_of(i) {
        kids.push(sign(s, if main { 44.0 } else { 30.0 }));
    }
    let name = short(&i.name, size, room, 2);
    let mut names = vec![label(&name).lines(2).role(if main { Role::Head } else { Role::Label })];
    if !i.note.is_empty() {
        names.push(note(&short(&i.note, 27.0, room, 2)).lines(2));
    }
    kids.push(column(names).gap(0.0).wide());
    let mut n = press(i.id, row(kids)).plate(if main { Plate::Main } else { Plate::Button });
    (n.key, n.hold, n.first, n.off) = (i.key, i.hold, i.first, i.locked);
    n.help(if i.help.is_empty() && *name != *i.name { &i.name } else { &i.help })
}

/// Notes longer than this stand below the name.
fn below(i: &Item) -> bool {
    i.note.chars().count() > 16
}

/// What a line of a list has for its words, of a list `w` wide.
fn words_room(i: &Item, w: f32) -> f32 {
    let mut room = w - 78.0;
    room -= if i.badge.is_empty() { 0.0 } else { 56.0 };
    room -= if i.progress.is_some() { 124.0 } else { 0.0 };
    room -= if sign_of(i).is_some() { 44.0 } else { 0.0 };
    room -= if !below(i) && !i.note.is_empty() { wide(&i.note, 28.0) + 20.0 } else { 0.0 };
    // the picture goes before the words do
    if i.pic.is_some() && room > 330.0 { room - 90.0 } else { room }.max(80.0)
}

/// One line of a long list, `w` wide. What is too long ends early: the page
/// tells all about the chosen one, and the help has the whole name.
pub fn line(i: &Item, chosen: bool, w: f32) -> Node {
    let room = words_room(i, w);
    let mut kids = Vec::new();
    if !i.badge.is_empty() {
        kids.push(badge(&i.badge, 42.0));
    }
    if let Some(p) = i.pic {
        kids.push(picture(p, 72.0, 46.0).spare());
    }
    let name = short(&i.name, 28.0, room, if below(i) { 1 } else { 2 });
    let mut names = vec![label(&name).lines(2)];
    if below(i) {
        names.push(note(&short(&i.note, 27.0, room, 1)));
    }
    kids.push(column(names).gap(0.0).wide());
    if let Some(p) = i.progress {
        kids.push(progress(p).width(Len::Units(110.0)).spare());
    }
    if !below(i) && !i.note.is_empty() {
        kids.push(note(&i.note).right());
    }
    if let Some(s) = sign_of(i) {
        kids.push(sign(s, 30.0));
    }
    let mut n = press(i.id, row(kids)).plate(Plate::Row).chosen(chosen);
    (n.hold, n.off) = (i.hold, i.locked);
    n.help(if i.help.is_empty() && *name != *i.name { &i.name } else { &i.help })
}

/// A card of the shelf: a picture with its name below. `told`: what there is
/// to know stands elsewhere.
pub fn card(i: &Item, chosen: bool, told: bool, w: f32) -> Node {
    let shut = i.sign == Some(Sign::Lock) || i.locked;
    let mut over = Vec::new();
    match i.pic {
        // what is not open yet is hardly to be seen
        Some(p) if shut => over.push(full(p).tone(Tone::Is([120, 104, 88, 255]))),
        Some(p) => over.push(full(p)),
        None => over.push(full("village.plain")),
    }
    if !i.badge.is_empty() {
        over.push(badge(&i.badge, 42.0).anchor(0.03, 0.04));
    }
    let mark = |s: Sign, tone, size: f32| on_seal(sign(s, size * 0.55).tone(Tone::Is(tone)), size);
    match sign_of(i) {
        Some(Sign::Lock) => over.push(mark(Sign::Lock, CREAM, 64.0).anchor(0.5, 0.5)),
        Some(Sign::Check) => over.push(mark(Sign::Check, GREEN, 48.0).anchor(0.98, 0.03)),
        Some(s) => over.push(mark(s, CREAM, 48.0).anchor(0.98, 0.03)),
        None => {}
    }
    if let Some(p) = i.progress.filter(|p| *p > 0.0) {
        over.push(column(vec![progress(p)]).pad(10.0, 8.0).wide().anchor(0.0, 1.0));
    }
    let name = short(&i.name, 28.0, w - 20.0, 2);
    let mut n = press(i.id, column(vec![stack(over).fill(), label(&name).lines(2).centered().height(Len::Units(66.0))]).gap(2.0)).plate(Plate::Card).chosen(chosen).fill();
    (n.hold, n.first, n.off) = (i.hold, i.first, i.locked);
    n.help(match () {
        _ if !i.help.is_empty() => &i.help,
        _ if !told && !i.note.is_empty() => &i.note,
        _ if !told && *name != *i.name => &i.name,
        _ => "",
    })
}

fn named(mut n: Node, l: &Items) -> Node {
    if let Kind::Rows(r) = &mut n.kind {
        r.ids = l.items.iter().map(|i| i.id).collect();
        r.chosen = l.chosen;
        if l.sorted {
            r.letters = letters(l.items.iter().map(|i| &*i.name));
        }
    }
    n
}

/// Pictures enough for a shelf?
pub fn has_pictures(l: &Items) -> bool {
    l.items.iter().take(12).filter(|i| i.pic.is_some()).count() * 2 >= l.items.len().clamp(1, 12)
}

/// The first letters beside a sorted list stand on a plank of their own.
fn with_letters(n: Node, l: &Items, finger: f32) -> Node {
    if !l.sorted || l.items.len() < 2 {
        return n;
    }
    let strip = space().plate(Plate::Row).width(Len::Units(finger.max(48.0))).tall().anchor(1.0, 0.0);
    stack(vec![strip, n]).fill()
}

/// How many cards stand beside each other on a shelf `w` wide, and how wide
/// each of them is.
fn shelved(l: &Items, w: f32, finger: f32) -> (f32, f32) {
    // beside the bar and the letters
    let w = w + 12.0 - 20.0 - if l.sorted { finger.max(48.0) } else { 0.0 };
    let n = (w / 212.0).floor().max(1.0);
    (n, w / n - 12.0)
}

/// How high a shelf with all its cards is.
pub fn shelf_h(l: &Items, w: f32, finger: f32) -> f32 {
    let (n, one) = shelved(l, w, finger);
    (l.items.len() as f32 / n).ceil() * ((one - 1.0) * 0.92 + 12.0) + 14.0
}

/// Cards beside each other, `w` wide.
pub fn shelf(l: &Items, w: f32, told: bool, finger: f32) -> Node {
    let (items, chosen) = (l.items.clone(), l.chosen);
    let one = shelved(l, w, finger).1;
    let least = one - 1.0;
    let n = cards(l.id, items.len(), least, least * 0.92, move |i| card(&items[i], chosen == Some(i), told, one));
    with_letters(named(n.gap(12.0), l), l, finger)
}

/// What a line of a list `w` wide has for itself, and how high it is.
fn line_size(l: &Items, w: f32, finger: f32) -> (f32, f32) {
    // two lines of text need more room
    let w = if l.sorted { w - finger.max(48.0) } else { w } - 28.0;
    let high = l.items.iter().take(200).any(|i| below(i) || lines_of(&i.name, 28.0, words_room(i, w)) > 1);
    (w, if high { 82.0 } else { 62.0 })
}

/// How high a list with all its lines is.
pub fn lines_h(l: &Items, w: f32, finger: f32) -> f32 {
    l.items.len() as f32 * (line_size(l, w, finger).1.max(finger) + 6.0) + 14.0
}

/// A list `w` wide.
pub fn lines(l: &Items, w: f32, finger: f32) -> Node {
    let (items, chosen) = (l.items.clone(), l.chosen);
    let (w, high) = line_size(l, w, finger);
    with_letters(named(rows(l.id, items.len(), high, move |i| line(&items[i], chosen == Some(i), w)).gap(6.0), l), l, finger)
}

/// The same for lines that stand alone: letters are rounded up on some screens, and nothing beside them hides that.
fn answer_size(l: &Items, w: f32, finger: f32) -> (f32, f32) {
    let (room, high) = line_size(l, w, finger);
    (room, if high > 62.0 { high + 5.0 } else { high }.max(finger))
}

/// A few lines that are all seen, `gap` between two of them, and how high they are.
pub fn answers(l: &Items, w: f32, finger: f32, gap: f32) -> (Node, f32) {
    let (room, high) = answer_size(l, w, finger);
    let line = |(n, i): (usize, &Item)| line(i, l.chosen == Some(n), room).wide().height(Len::Units(high));
    (column(l.items.iter().enumerate().map(line).collect()).gap(gap), answers_h(l, w, finger, gap))
}

pub fn answers_h(l: &Items, w: f32, finger: f32, gap: f32) -> f32 {
    l.items.len() as f32 * (answer_size(l, w, finger).1 + gap) - gap + uneven(l.items.len())
}

/// Every line and every space is rounded to whole pixels: so much higher can `n` lines be.
pub fn uneven(n: usize) -> f32 {
    (2 * n).saturating_sub(1) as f32 * 0.7
}

/// One of a few, with its name before it, or `above` it.
pub fn pick(k: &Pick, above: bool) -> Node {
    let names: Vec<&str> = k.names.iter().map(|n| &**n).collect();
    let mut control = if k.tabs { tabs(k.id, &names, k.at) } else { options(&names, k.at).id(k.id) };
    control.key = k.key;
    let mut kids = Vec::new();
    if !k.name.is_empty() {
        kids.push(label(&k.name));
    }
    kids.push(control.wide());
    Node { holds: true, ..if above { column(kids) } else { turning(kids) } }.plate(Plate::Quiet).gap(8.0).help(&k.help)
}

/// The same in a row of tools, which is only one line high: rather with smaller words than on two.
pub fn tool(k: &Pick) -> Node {
    Node { kind: Kind::Row { turns: false }, ..pick(k, false) }
}

/// What the control of a pick needs at least, and with its name beside it.
pub fn pick_w(k: &Pick, room: &Room) -> (f32, f32) {
    let finger = room.finger.max(44.0);
    let hints = if k.tabs { 2.0 } else if k.key.is_some() { 1.0 } else { 0.0 } * 56.0;
    let names = || k.names.iter().map(|n| wide(n, 28.0) * 1.03);
    let beside = names().map(|n| (n + 40.0).max(finger)).sum::<f32>();
    let one = names().fold(0.0, f32::max) * 0.98 + 2.0 * finger;
    // the plate around both
    let control = beside.min(one) + hints + 28.0;
    (control, control + if k.name.is_empty() { 0.0 } else { wide(&k.name, 28.0) * 1.02 + 9.0 })
}

/// Whether the name of a pick goes above it in this width, and how high it is.
pub fn pick_h(k: &Pick, w: f32, room: &Room) -> (bool, f32) {
    let above = pick_w(k, room).1 > w;
    (above, room.finger.max(64.0) + 12.0 + if above { 46.0 } else { 0.0 })
}

/// How high a setting is in this width: its name goes on two lines where there
/// is hardly room beside its control, and above it where there is none.
pub fn entry_h(e: &Entry, w: f32, room: &Room) -> f32 {
    alone_h(e, w, room) + skin::note_h(e, w, lines_of)
}

/// The same without what stands below it.
fn alone_h(e: &Entry, w: f32, room: &Room) -> f32 {
    let t = room.finger.max(64.0);
    // what the control needs, and what it likes
    let (least, likes) = match &e.value {
        Value::Head => return 52.0,
        Value::Press(_) => return t,
        Value::Switch(_) => (84.0f32.max(room.finger), 84.0f32.max(room.finger)),
        Value::Choice { names, .. } => {
            let widest = names.iter().map(|n| wide(n, 28.0) * 1.1).fold(0.0, f32::max) + 2.0 * room.finger.max(44.0);
            (widest.max(400.0), (widest + 24.0).max(400.0))
        }
        Value::Few { names, .. } => {
            let beside = names.iter().map(|n| (wide(n, 28.0) * 1.1 + 44.0).max(room.finger)).sum::<f32>().max(400.0);
            (beside, beside)
        }
        Value::Slider { unit, .. } => if unit.is_empty() { (170.0, 300.0) } else { (280.0, 410.0) },
        Value::Keys { .. } => (200.0, 380.0),
        Value::Text { .. } => (200.0, 440.0),
    };
    let star = if e.changed { 46.0 } else { 0.0 };
    let name = wide(&e.name, 28.0) * 1.1 + 20.0 + star;
    if name + likes <= w - 36.0 {
        t
    } else if name + least <= w - 36.0 {
        t.max(88.0)
    } else {
        // (a long name takes two lines there, too)
        t + 58.0 + if wide(&e.name, 28.0) * 1.05 + star > w - 36.0 { 36.0 } else { 0.0 }
    }
}

pub fn search(b: &Body) -> Option<Node> {
    let Body::Search { id, text, hint } = b else { return None };
    let mut n = field(text, hint, 60).id(*id).plate(Plate::Quiet).wide();
    if *id == wusel_ui::node::id("search") {
        n.key = Some(wusel_input::action::Action::Search);
    }
    Some(n)
}

/// How high a text is that may have paragraphs, in this width.
pub fn text_h(text: &str, w: f32) -> f32 {
    text.split('\n').map(|l| lines_of(l, 26.0, w)).sum::<u16>() as f32 * 37.0
}

/// How high a title is.
pub fn title_h(title: &str, w: f32) -> f32 {
    if title.is_empty() { 0.0 } else { lines_of(title, 40.0, w).min(2) as f32 * 48.0 + 8.0 }
}

/// Title and text in this size; the text can be longer than its place. The
/// picture takes what they leave, or goes if that is not enough for one.
pub fn story(slot: &str, title: &str, text: &str, pic: Option<Node>, (w, h): (f32, f32)) -> Node {
    let text = text.trim();
    let mut kids = Vec::new();
    let mut left = h - title_h(title, w) - 3.0;
    let need = text_h(text, w) + 8.0;
    // of a long text at least some lines
    let room = left - need.min((left * 0.42).max(120.0)) - 8.0;
    if let Some(n) = pic.filter(|_| room > 130.0) {
        let high = (left - need - 8.0).clamp((w * 0.44).min(room), (w * 0.6).min(room));
        kids.push(n.wide().height(Len::Units(high)));
        left -= high + 8.0;
    }
    if !title.is_empty() {
        kids.push(head(title).lines(2).height(Len::Units(title_h(title, w) - 8.0)));
    }
    if !text.is_empty() {
        kids.push(scroll(id(slot).at(1), rich(text)).height(Len::Units(left.max(37.0))));
    }
    column(kids).gap(8.0).wide()
}

/// Our letters are wider than those the columns were measured with.
fn column_w(w: Len) -> Len {
    match w {
        Len::Units(w) if w > 80.0 => Len::Units(w * 1.22),
        w => w,
    }
}

/// The least width of a column: as its application wants it, but a column with
/// short words gives some of it to the names.
fn least_w(p: &People, n: usize) -> f32 {
    let words = |c: &Cell| match c {
        Cell::Name(s) => wide(s, 30.0) + 8.0,
        Cell::Press { name, .. } => wide(name, 30.0) + 30.0,
        Cell::Note(s) | Cell::Number(s) => wide(s, LEAN) + 8.0,
        _ => 0.0,
    };
    let c = &p.columns[n];
    let most = p.rows.iter().take(40).filter_map(|r| r.cells.get(n)).map(words).fold(wide(&c.title, 28.0) + 8.0, f32::max);
    c.least.min(most.max(c.least * 0.7))
}

/// What a table needs beside its columns and the gaps after them: the pads of
/// a row and the scroll bar, without the last gap.
const RIM: f32 = 44.0;
const NEXT: f32 = 16.0;
/// Notes are 27 high, but of leaner letters than those that are measured.
const LEAN: f32 = 24.0;
/// The rims of what can be pressed in a row.
const PRESS: f32 = 28.0;

/// How a table with people is laid out in the width there is.
struct Plan {
    /// Least widths of the columns that always stay.
    least: Vec<f32>,
    /// What the words of a name may have, on so many lines.
    most: f32,
    lines: u16,
    /// Columns there is no room for.
    gone: Vec<usize>,
    /// The column with the names, the only one whose words may end early.
    first: Option<usize>,
    /// It gets all that is left.
    tight: bool,
}

fn name_of(c: &Cell) -> Option<&str> {
    if let Cell::Name(s) | Cell::Press { name: s, .. } = c { Some(s) } else { None }
}

fn plan(p: &People, w: f32) -> Plan {
    // names can end early, everything else cannot
    let name = |c: &Cell| match c {
        Cell::Name(s) => wide(s, 30.0),
        Cell::Press { name, .. } => wide(name, 30.0) + PRESS,
        _ => 0.0,
    };
    let fixed = |c: &Cell| if let Cell::Note(s) | Cell::Number(s) = c { wide(s, LEAN) } else { 0.0 };
    let one = |(n, c): (usize, &Column)| {
        let most = |f: &dyn Fn(&Cell) -> f32| p.rows.iter().take(40).filter_map(|r| r.cells.get(n)).map(f).fold(0.0, f32::max) * 1.03 + NEXT;
        let least = least_w(p, n).max(wide(&c.title, 28.0)) + NEXT;
        match column_w(c.w) {
            Len::Units(w) => (least.max(w + NEXT), 0.0),
            _ => (least.max(most(&fixed)), most(&name)),
        }
    };
    let columns = || p.columns.iter().enumerate();
    let kept: Vec<(usize, f32, f32)> = columns().filter(|(_, c)| c.drop == 0).map(|(n, c)| (n, one((n, c)))).map(|(n, (a, b))| (n, a, b)).collect();
    // who it is stands first
    let first = kept.iter().find(|c| c.2 > 0.0).map(|c| c.0);
    // (what is said in a row without a name is never cut)
    let (said, longest) = kept.iter().find(|c| Some(c.0) == first).map_or((0.0, 0.0), |c| (c.1, c.2));
    let others: f32 = kept.iter().map(|c| if Some(c.0) == first { 0.0 } else { c.1.max(c.2) }).sum();
    let all = (w - RIM - others).max(w * 0.35);
    let least = |most: f32| kept.iter().map(|c| c.1.max(c.2.min(most))).collect();
    let mut rest: Vec<(u8, usize, f32)> = columns().filter(|(_, c)| c.drop > 0).map(|(n, c)| (c.drop, n, one((n, c)))).map(|(d, n, c)| (d, n, c.0.max(c.1))).collect();
    rest.sort_by_key(|r| r.0);
    let sum = |r: &[(u8, usize, f32)]| r.iter().map(|r| r.2).sum::<f32>();
    let gone = |r: &[(u8, usize, f32)]| r.iter().map(|r| r.1).collect::<Vec<_>>();
    if longest.max(said) <= all - sum(&rest) {
        return Plan { least: least(all), most: all, lines: 1, gone: Vec::new(), first, tight: false };
    }
    // the names a little smaller, if only the least important columns have to
    // go for it
    for keep in (rest.len().min(1)..=rest.len()).rev() {
        let left = all - sum(&rest[..keep]);
        if (longest * 0.92).max(said) <= left {
            return Plan { least: least(left), most: longest, lines: 1, gone: gone(&rest[keep..]), first, tight: true };
        }
    }
    // rather a name on two lines than nothing about the teams; the other
    // columns only if every name still has room on two lines
    let names = columns().filter(|(_, c)| c.drop == 0).flat_map(|(n, _)| p.rows.iter().take(40).filter_map(move |r| name_of(r.cells.get(n)?))).collect::<Vec<_>>();
    let (mut left, mut keep) = (all, 0);
    for (i, (_, _, w)) in rest.iter().enumerate() {
        if left - w < said.max(200.0) || (i > 0 && names.iter().any(|s| lines_of(s, 30.0, left - w - NEXT - PRESS) > 2)) {
            break;
        }
        (left, keep) = (left - w, i + 1);
    }
    Plan { least: least(left), most: left - NEXT - PRESS, lines: 2, gone: gone(&rest[keep..]), first, tight: true }
}

/// The least width of a table where there is room for `w`.
pub fn table_w(p: &People, w: f32) -> f32 {
    plan(p, w).least.iter().sum::<f32>() + RIM
}

/// Whether a table `w` wide has all its columns.
pub fn all_columns(p: &People, w: f32) -> bool {
    plan(p, w).gone.is_empty()
}

/// How high a table `w` wide is, with rows at least `line` high.
pub fn table_h(p: &People, w: f32, line: f32) -> f32 {
    let Plan { most, lines, .. } = plan(p, w);
    let long = |r: &&Person| r.cells.iter().filter_map(name_of).any(|s| wide(s, 30.0) > most);
    let more = if lines > 1 { p.rows.iter().filter(long).count() as f32 * (92.0 - line).max(0.0) } else { 0.0 };
    p.rows.len() as f32 * line + more + 46.0
}

/// Everything about one of many people.
/// `w`: how wide the table will be.
pub fn people(p: &People, w: f32) -> Node {
    let Plan { most, lines, gone, first, tight, .. } = plan(p, w);
    let columns = p.columns.iter().enumerate().map(|(n, c)| {
        let w = match column_w(c.w) {
            // (the table leaves out what never fits)
            _ if gone.contains(&n) => Len::Units(9999.0),
            Len::Fill(_) if tight && first.is_some_and(|f| f != n) => Len::Fill(0.05),
            w => w,
        };
        Column { title: c.title.clone(), w, least: if let Len::Units(w) = w { w } else { least_w(p, n) }, ..*c }
    });
    // a very long name must not push the other columns out
    let rows = p.rows.iter().map(|r| {
        let mut r = r.clone();
        let short = |s: &str, size: f32, most: f32, lines: u16| match in_brackets(s).filter(|_| lines > 1 && wide(s, size) > most) {
            Some((who, what)) => format!("{} ({})", short(who, size, most, 1), short(what, 27.0, most * 1.21, 1)),
            None => short(s, size, most, lines),
        };
        if let Some(c) = first.and_then(|f| r.cells.get_mut(f)) {
            match c {
                Cell::Name(s) => *s = short(s, 30.0, most, lines).into(),
                Cell::Press { name, help, .. } if wide(name, 30.0) > most => {
                    let less = short(name, 30.0, most, lines);
                    if help.is_empty() && less != **name {
                        *help = name.clone();
                    }
                    *name = less.into();
                }
                _ => {}
            }
        }
        r
    });
    let mut n = skin::people(&People { id: p.id, columns: columns.collect(), rows: rows.collect() });
    if let Some(titles) = n.kids.first_mut() {
        for t in titles.kids.iter_mut().filter_map(|k| if let Kind::Text(t) = &mut k.kind { Some(t) } else { None }).filter(|t| !t.text.is_empty()) {
            (t.text, t.rich) = (format!("*{}*", t.text.replace('*', "\\*")).into(), true);
        }
    }
    if lines > 1 {
        n.kids.iter_mut().skip(1).flat_map(|r| &mut r.kids).for_each(|c| wrapped(c, most, lines));
    }
    n
}

/// A computer player's name and how it plays: "Name (hard)".
fn in_brackets(s: &str) -> Option<(&str, &str)> {
    s.strip_suffix(')')?.split_once(" (")
}

/// Words too long for `w` get more lines; what stands in brackets gets one of
/// its own.
fn wrapped(n: &mut Node, w: f32, lines: u16) {
    if let Kind::Text(t) = &mut n.kind
        && wide(&t.text, 30.0) > w
    {
        t.lines = lines;
        if let Some((who, what)) = in_brackets(&t.text) {
            *n = column(vec![label(who), note(what).lines(1)]).gap(0.0).wide();
        }
        return;
    }
    n.kids.iter_mut().for_each(|k| wrapped(k, w, lines));
}

/// The button that opens a part that has no room: `behind:<slot>`. Its name
/// is taken from what is behind it, as much as `w` and `h` have room for.
pub fn door(slot: &str, b: &Body, w: f32, h: f32) -> Node {
    let (s, name): (Sign, String) = match b {
        Body::Options(o) if slot == "filter" => (Sign::Gear, filters(o)),
        Body::Options(o) => {
            let first = o.iter().find_map(|e| e.value.chosen().map(|n| n.to_string()));
            (Sign::Gear, leading(o).or(first).or_else(|| o.first().map(|e| e.name.to_string())).unwrap_or_default())
        }
        Body::Story { title, .. } => (Sign::Flag, title.to_string()),
        Body::Items(l) => {
            let first = l.chosen.and_then(|n| l.items.get(n)).or(l.items.first());
            (first.and_then(sign_of).unwrap_or(Sign::Plus), first.map(|i| i.name.to_string()).unwrap_or_default())
        }
        Body::Pick(k) => (Sign::Gear, k.names.get(k.at).map(|n| n.to_string()).unwrap_or_default()),
        Body::Search { hint, .. } => (Sign::Search, hint.to_string()),
        Body::People(_) => (Sign::Person, String::new()),
        Body::Party(p) => (Sign::Person, p.first()),
        Body::Explain(_) | Body::Own(_) => (Sign::Star, String::new()),
    };
    let mut kids = vec![sign(s, 28.0)];
    if !name.is_empty() {
        let lines = if h < 72.0 { 1 } else { 2 };
        kids.push(label(&short(&name, 28.0, w - 116.0, lines)).lines(lines).wide());
    }
    kids.push(sign(Sign::Down, 22.0));
    press(id(&format!("behind:{slot}")), row(kids).gap(10.0)).plate(Plate::Button).wide().height(Len::Units(h))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(n: &Node, to: &mut Vec<String>) {
        if let Kind::Text(t) = &n.kind {
            to.push(t.text.to_string());
        }
        n.kids.iter().for_each(|k| words(k, to));
    }

    #[test]
    fn only_names_end_early() {
        let column = |title: &str, w, least, drop| Column { title: title.into(), w, least, align: 0.0, drop };
        let press = |name: &str| Cell::Press { id: id(name), name: name.into(), help: "".into() };
        let row = |n: usize, name: Cell| Person {
            id: id("row").at(n),
            seat: None,
            who: Who::Here,
            cells: vec![Cell::Place { number: n, color: [0; 4] }, name, press("By chance"), press("Team 12"), press("Ready?")],
        };
        let columns = || vec![column("", Len::Units(56.0), 56.0, 0), column("Player", Len::Fill(2.0), 170.0, 0), column("Tribe", Len::Fill(2.0), 160.0, 0), column("Team", Len::Fill(1.4), 130.0, 1), column("Ready", Len::Fill(1.2), 130.0, 0)];
        let long = "Computer (normal, cheats)";
        for names in [vec![Cell::Name("Jo".into()), Cell::Note("Press a button to join".into())], vec![Cell::Name("Jo".into()), press(long)]] {
            let p = People { id: id("all"), columns: columns(), rows: names.into_iter().enumerate().map(|(n, c)| row(n, c)).collect() };
            for w in (500..1500).step_by(20) {
                let mut all = Vec::new();
                words(&people(&p, w as f32), &mut all);
                for whole in ["Jo", "By chance", "Team 12", "Ready?"] {
                    assert!(all.iter().any(|t| t == whole), "{whole} at {w}: {all:?}");
                }
                // on two lines nothing is lost
                if w >= 700 && all.iter().any(|t| t.starts_with("Computer")) {
                    assert!(all.iter().any(|t| t == long || t == "normal, cheats"), "{w}: {all:?}");
                }
            }
        }
    }
}
