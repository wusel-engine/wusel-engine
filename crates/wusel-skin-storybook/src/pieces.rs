// SPDX-License-Identifier: GPL-3.0-or-later
//! What stands on the leaves: slips, cards, lines, pictures under a mount.
//! All sizes are units.

use crate::color::{self, Rgb};
use wusel_ui::{
    draw::{Color, Pic},
    node::*,
    page::*,
    screen::Room,
    skin,
    theme::{Plate, Role},
};

pub const fn solid(c: Rgb) -> Tone {
    Tone::Is([c[0], c[1], c[2], 255])
}

const WHITE: Color = [255; 4];

/// Widths of our letters in hundredths of their size: from the space on, and
/// from the Cyrillic А on.
const LATIN: [u8; 95] = [
    20, 41, 41, 64, 56, 86, 81, 25, 35, 35, 51, 56, 32, 42, 33, 41,
    65, 42, 52, 52, 63, 50, 59, 49, 56, 59, 33, 33, 56, 56, 56, 54,
    100, 72, 71, 65, 75, 65, 62, 71, 81, 41, 44, 77, 64, 100, 75, 76,
    69, 76, 72, 57, 72, 73, 72, 102, 73, 66, 61, 32, 41, 32, 56, 55,
    36, 59, 65, 49, 65, 54, 44, 58, 70, 40, 34, 66, 38, 104, 72, 61,
    68, 65, 53, 49, 40, 65, 59, 82, 61, 58, 52, 42, 27, 42, 56,
];
const CYRILLIC: [u8; 64] = [
    72, 71, 71, 61, 79, 65, 111, 60, 81, 81, 78, 74, 100, 81, 76, 81,
    69, 65, 72, 71, 92, 73, 85, 77, 112, 116, 84, 103, 71, 66, 110, 71,
    59, 60, 64, 52, 66, 54, 95, 54, 68, 68, 66, 62, 80, 69, 61, 70,
    68, 49, 59, 58, 87, 61, 74, 64, 95, 98, 68, 95, 64, 50, 89, 61,
];

/// About how wide a text is.
pub fn wide(s: &str, size: f32) -> f32 {
    let one = |c: char| match c as u32 {
        n @ 0x20..0x7f => LATIN[n as usize - 0x20],
        n @ 0x410..0x450 => CYRILLIC[n as usize - 0x410],
        0..0x20 => 0,
        // dots and dashes
        0xa0..0xc0 | 0x2010..0x2020 => 40,
        n if n < 0x1100 => if c.is_uppercase() { 76 } else { 64 },
        _ => 100,
    };
    s.chars().map(|c| one(c) as f32).sum::<f32>() * size / 100.0
}

/// The widest piece of a text that cannot be put on two lines.
pub fn word(s: &str, size: f32) -> f32 {
    s.split([' ', '-', '–', '/']).map(|w| if w.chars().any(|c| c as u32 > 0x2e80) { wide(w, size).min(3.0 * size) } else { wide(w, size) }).fold(0.0, f32::max) + 0.4 * size
}

/// Breaks a text as the toolkit will: how many lines, and where so many of
/// them end.
fn wrap(s: &str, size: f32, w: f32, most: u16) -> (u16, usize) {
    let w = w / 1.05;
    let (mut lines, mut x, mut end) = (1, 0.0, s.len());
    let mut from = 0;
    for (at, c) in s.char_indices() {
        let next = at + c.len_utf8();
        if !(matches!(c, ' ' | '-' | '–' | '/') || c as u32 > 0x2e80 || next == s.len()) {
            continue;
        }
        let piece = &s[from..next];
        if x > 0.0 && x + wide(piece.trim_end(), size) > w {
            lines += 1;
            x = 0.0;
            if lines == most + 1 {
                end = from;
            }
        }
        x += wide(piece, size);
        from = next;
    }
    (lines, end)
}

/// How many lines a text needs in this width.
pub fn lines_of(s: &str, size: f32, w: f32) -> u16 {
    wrap(s, size, w, u16::MAX - 1).0
}

/// A text that is too long for so many lines, up to where they end. Only for
/// what can be read in full elsewhere.
pub fn short(s: &str, size: f32, w: f32, lines: u16) -> String {
    if lines_of(s, size, w) <= lines && word(s, size) - 0.4 * size <= w {
        return s.into();
    }
    let w = (w - size).max(size);
    let mut out = s[..wrap(s, size, w, lines).1].to_string();
    // one very long word
    let last = |s: &str| wide(s.rsplit([' ', '-', '–', '/']).next().unwrap_or(s), size);
    if !s.chars().any(|c| c as u32 > 0x2e80) {
        while last(out.trim_end()) > w && out.pop().is_some() {}
    }
    format!("{}…", out.trim_end_matches([' ', ':', ',', '-', '.']))
}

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

/// Something that is only there to be looked at, on a chosen frame.
fn decor(p: Plate) -> Node {
    space().plate(p).chosen(true)
}

/// A picture under a white mount. `cut`: fill the place, else show all of it
/// on the sea.
pub fn mounted(pic: Pic, cut: bool) -> Node {
    let mut under = vec![column(vec![full("book.deep")]).pad(3.0, 3.0).fill()];
    let p = if cut { full(pic) } else { picture(pic, 1.0, 1.0).fitted(Fit::Land).fill() };
    under.push(column(vec![p]).pad(4.0, 4.0).fill());
    under.push(decor(Plate::Field));
    stack(under)
}

/// The number of a game on its shield.
pub fn shield(text: &str, light: bool, size: f32) -> Node {
    let (pic, ink) = if light { ("book.shield.light", color::INK) } else { ("book.shield", color::PAPER) };
    let word = label(text).role(Role::Note).tone(solid(ink)).centered().width(Len::Units(size));
    stack(vec![whole(pic, size, size * 1.08), word.anchor(0.5, 0.42)]).width(Len::Units(size)).height(Len::Units(size * 1.08))
}

/// The sign of an item: locked, or its own.
fn sign_of(i: &Item) -> Option<Sign> {
    if i.locked { Some(Sign::Lock) } else { i.sign }
}

/// What a slip `w` wide has for its words, and the size of its name.
fn slip_room(i: &Item, w: f32) -> (f32, f32) {
    let main = i.rank == Rank::Main;
    let mut room = w - if main { 60.0 } else { 48.0 };
    room -= if i.pic.is_some() { 110.0 } else { 0.0 };
    room -= if sign_of(i).is_some() { if main { 58.0 } else { 44.0 } } else { 0.0 };
    room -= if i.key.is_some() { 62.0 } else { 0.0 };
    (room.max(60.0), if main { 40.0 } else { 28.0 })
}

/// How high a slip has to be for its words.
pub fn slip_h(i: &Item, w: f32) -> f32 {
    let (room, size) = slip_room(i, w);
    let name = lines_of(&i.name, size, room).min(2) as f32 * size * 1.14;
    let note = if i.note.is_empty() { 0.0 } else { lines_of(&i.note, 27.0, room).min(2) as f32 * 34.0 };
    let pic = if i.pic.is_some() { 64.0 } else { 0.0 };
    (name + note).max(pic) + 18.0
}

/// An item as a slip `w` wide with its name; signs stand before it.
pub fn slip(i: &Item, w: f32) -> Node {
    let (room, size) = slip_room(i, w);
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

/// The same with a drawing above the name, as on the start page.
pub fn tile(i: &Item, h: f32) -> Node {
    let mut kids = Vec::new();
    if let Some(p) = icon_of(i) {
        kids.push(row(vec![p]).align(Align::Center, Align::Center));
    }
    kids.push(label(&i.name).centered());
    let mut n = press(i.id, column(kids).gap(2.0).align(Align::Stretch, Align::Center)).plate(Plate::Button).height(Len::Units(h)).wide();
    (n.key, n.hold, n.first, n.off) = (i.key, i.hold, i.first, i.locked);
    n.help(&i.help)
}

/// Our own drawings for what every menu has, else the sign in a colour.
pub fn icon_of(i: &Item) -> Option<Node> {
    for (name, pic) in [("editor", "book.icon.editor"), ("options", "book.icon.options"), ("quit", "book.icon.quit")] {
        if i.id == id(name) && !i.locked {
            return Some(whole(pic, 44.0, 44.0));
        }
    }
    let colors = [color::SEA[2], color::RED[0], color::GRASS[3], color::PLUM[0], color::GOLD[1]];
    let s = sign_of(i)?;
    Some(sign(s, 36.0).tone(solid(colors[s as usize % colors.len()])))
}

/// Notes longer than this stand below the name.
fn below(i: &Item, w: f32, tall: bool) -> bool {
    // (or where the name would be cut because of it)
    let whole = |below| *short(&i.name, 28.0, words_room(i, w, below), name_lines(below, tall)) == *i.name;
    i.note.chars().count() > 16 || !i.note.is_empty() && !whole(false) && whole(true)
}

/// How many lines a name can have. `tall`: large letters or fingers, a line has room for three.
fn name_lines(below: bool, tall: bool) -> u16 {
    if below && !tall { 1 } else { 2 }
}

/// What a line of a list has for its words, of a list `w` wide.
fn words_room(i: &Item, w: f32, below: bool) -> f32 {
    let mut room = w - 78.0;
    room -= if i.badge.is_empty() { 0.0 } else { 56.0 };
    room -= if i.progress.is_some() { 124.0 } else { 0.0 };
    room -= if sign_of(i).is_some() { 44.0 } else { 0.0 };
    room -= if !below && !i.note.is_empty() { wide(&i.note, 28.0) + 20.0 } else { 0.0 };
    // the picture goes before the words do
    if i.pic.is_some() && room > 330.0 { room - 90.0 } else { room }.max(80.0)
}

/// One line of a long list, `w` wide. What is too long ends early: the page
/// tells all about the chosen one, and the help has the whole name.
pub fn line(i: &Item, chosen: bool, w: f32, tall: bool) -> Node {
    let below = below(i, w, tall);
    let room = words_room(i, w, below);
    let mut kids = Vec::new();
    if !i.badge.is_empty() {
        kids.push(shield(&i.badge, chosen, 42.0));
    }
    if let Some(p) = i.pic {
        kids.push(skin::thumb(i, p, 72.0, 46.0).spare());
    }
    let name = short(&i.name, 28.0, room, name_lines(below, tall));
    let mut names = vec![label(&name).lines(2)];
    if below {
        names.push(note(&short(&i.note, 27.0, room, 1)));
    }
    kids.push(column(names).gap(0.0).wide());
    if let Some(p) = i.progress {
        kids.push(progress(p).width(Len::Units(110.0)).spare());
    }
    if !below && !i.note.is_empty() {
        kids.push(note(&i.note).right());
    }
    if let Some(s) = sign_of(i) {
        kids.push(sign(s, 30.0));
    }
    let mut n = press(i.id, row(kids)).plate(Plate::Row).chosen(chosen);
    (n.hold, n.off) = (i.hold, i.locked);
    skin::trimmed(i, n).help(if i.help.is_empty() && *name != *i.name { &i.name } else { &i.help })
}

/// A card of the shelf: a picture with its name below. `told`: what there is
/// to know stands elsewhere.
pub fn card(i: &Item, chosen: bool, told: bool, w: f32) -> Node {
    let mut over = Vec::new();
    match i.pic {
        // what is not open yet lies there like blank paper
        Some(p) if i.sign == Some(Sign::Lock) || i.locked => {
            over.push(full("book.blank"));
            over.push(full(p).tone(Tone::Is([255, 255, 255, 90])));
        }
        Some(p) if i.map => over.extend([full("book.deep"), full(p).fitted(Fit::Land)]),
        Some(p) => over.push(full(p).tone(Tone::Is(WHITE))),
        None => over.push(full("book.deep")),
    }
    if !i.badge.is_empty() {
        over.push(shield(&i.badge, false, 42.0).anchor(0.03, 0.04));
    }
    match sign_of(i) {
        Some(Sign::Lock) => over.push(row(vec![sign(Sign::Lock, 40.0).tone(solid(color::INK))]).anchor(0.5, 0.5)),
        Some(Sign::Check) => over.push(whole("book.flag", 46.0, 62.0).anchor(0.97, 0.06)),
        Some(s) => {
            let mark = row(vec![sign(s, 26.0).tone(solid(color::PAPER))]).align(Align::Center, Align::Center).fill();
            over.push(stack(vec![whole("book.disc", 50.0, 50.0), mark]).width(Len::Units(48.0)).height(Len::Units(48.0)).anchor(0.98, 0.03));
        }
        None => {}
    }
    if let Some(p) = i.progress {
        over.push(column(vec![progress(p)]).pad(10.0, 8.0).wide().anchor(0.0, 1.0));
    }
    let name = short(&i.name, 28.0, w - 20.0, 2);
    let mut n = press(i.id, column(vec![stack(over).fill(), label(&name).lines(2).centered().height(Len::Units(66.0))]).gap(2.0)).plate(Plate::Card).chosen(chosen).fill();
    (n.hold, n.first, n.off) = (i.hold, i.first, i.locked);
    n.help(match () {
        _ if !i.help.is_empty() => &i.help,
        _ if !told && !i.note.is_empty() => &i.note,
        _ if *name != *i.name => &i.name,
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

/// The first letters beside a sorted list stand on a strip of paper.
fn with_letters(n: Node, l: &Items, finger: f32) -> Node {
    if !l.sorted || l.items.len() < 2 {
        return n;
    }
    let strip = space().plate(Plate::Row).width(Len::Units(finger.max(48.0))).tall().anchor(1.0, 0.0);
    stack(vec![strip, n]).fill()
}

/// Cards beside each other on a leaf `w` wide.
pub fn shelf(l: &Items, w: f32, told: bool, finger: f32) -> Node {
    let (items, chosen) = (l.items.clone(), l.chosen);
    let (one, high) = card_size(l, w, finger);
    let n = cards(l.id, items.len(), one - 1.0, high, move |i| card(&items[i], chosen == Some(i), told, one));
    with_letters(named(n.gap(12.0), l), l, finger)
}

/// How wide and high a card on a shelf is.
pub fn card_size(l: &Items, w: f32, finger: f32) -> (f32, f32) {
    // beside the bar and the letters
    let w = w + 12.0 - 20.0 - if l.sorted { finger.max(48.0) } else { 0.0 };
    let one = w / (w / 212.0).floor().max(1.0) - 12.0;
    (one, (one - 1.0) * 0.92)
}

/// A short list with headings, `w` wide: all of it moves together.
pub fn parted(l: &Items, w: f32, finger: f32) -> Node {
    let w = w - 28.0;
    let mut all = Vec::new();
    for (head, part) in l.parted() {
        if !head.is_empty() {
            all.push(label(&head).lines(2).pad(6.0, 6.0));
        }
        all.extend(part.items.iter().enumerate().map(|(n, i)| line(i, part.chosen == Some(n), w, finger >= 100.0).least(0.0, 62.0f32.max(finger))));
    }
    scroll(l.id, column(all).gap(6.0)).height(Len::Fit)
}

/// A list `w` wide.
pub fn lines(l: &Items, w: f32, finger: f32) -> Node {
    let (items, chosen) = (l.items.clone(), l.chosen);
    // two lines of text need more room
    let w = if l.sorted { w - finger.max(48.0) } else { w } - 28.0;
    let tall = finger >= 100.0;
    let high = l.items.iter().take(200).any(|i| below(i, w, tall) || lines_of(&i.name, 28.0, words_room(i, w, false)) > 1);
    with_letters(named(rows(l.id, items.len(), if high { 82.0 } else { 62.0 }, move |i| line(&items[i], chosen == Some(i), w, tall)).gap(6.0), l), l, finger)
}

/// One of a few, with its name before it, or `above` it. The gold sheet lies
/// under all of it.
pub fn pick(k: &Pick, above: bool) -> Node {
    let names: Vec<&str> = k.names.iter().map(|n| &**n).collect();
    let mut control = if k.tabs { tabs(k.id, &names, k.at) } else { options(&names, k.at).id(k.id) };
    control.key = k.key;
    let mut kids = Vec::new();
    let name = || label(&k.name);
    match k.notes.get(k.at).filter(|n| !n.is_empty()) {
        _ if k.name.is_empty() => {}
        // (behind the name; [`pick_says`] knows whether there is room)
        Some(more) if above => kids.push(row(vec![name().wide(), note(more)]).gap(12.0).wide()),
        Some(more) => kids.push(row(vec![name(), note(more)]).gap(12.0)),
        None => kids.push(name()),
    }
    kids.push(control.wide());
    Node { holds: true, ..if above { column(kids) } else { turning(kids) } }.plate(Plate::Quiet).gap(8.0).help(&k.help)
}

/// What the longest note about one of a pick needs behind its name.
fn pick_notes_w(k: &Pick) -> f32 {
    k.notes.iter().filter(|n| !n.is_empty()).map(|n| wide(n, 25.0) * 1.02 + 12.0).fold(0.0, f32::max)
}

/// The same pick, without what there is to say about each if that has no room in this width.
pub fn pick_says(k: Pick, w: f32) -> Pick {
    let fits = wide(&k.name, 28.0) * 1.02 + pick_notes_w(&k) + 28.0 <= w;
    if fits { k } else { Pick { notes: Vec::new(), ..k } }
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
    let above = pick_w(k, room).1 + pick_notes_w(k) > w;
    (above, room.finger.max(64.0) + 12.0 + if above { 46.0 } else { 0.0 })
}

/// Texts are only estimated here: a name that nearly fills its line may need two.
const SURE: f32 = 0.96;

/// How high a setting is in this width: its control goes below its name if
/// there is no room beside it.
pub fn entry_h(e: &Entry, w: f32, room: &Room) -> f32 {
    alone_h(e, w, room) + skin::note_h(e, w, lines_of)
}

/// The same without what stands below it.
fn alone_h(e: &Entry, w: f32, room: &Room) -> f32 {
    let t = room.finger.max(64.0);
    let control = match &e.value {
        Value::Head => return 52.0,
        // (what it says stands beside the name, which then may have two lines)
        Value::Press(says) => {
            let both = (wide(&e.name, 28.0) + wide(says, 28.0)) * 1.03 + 20.0;
            return if both <= (w - 36.0) * SURE { t } else { t.max(84.0) };
        }
        Value::Switch(_) => 84.0f32.max(room.finger),
        Value::Choice { names, .. } => names.iter().map(|n| wide(n, 28.0) * 1.03).fold(0.0, f32::max).max(400.0),
        Value::Few { names, .. } => names.iter().map(|n| (wide(n, 28.0) * 1.03 + 44.0).max(room.finger)).sum::<f32>().max(400.0),
        Value::Slider { unit, .. } => if unit.is_empty() { 170.0 } else { 280.0 },
        Value::Keys { .. } | Value::Text { .. } => 200.0,
    };
    let star = if e.changed { 84.0 } else { 0.0 };
    let need = wide(&e.name, 28.0) * 1.03 + 20.0 + star;
    if need + control <= w - 36.0 {
        // a control that would like to be wider leaves less for the name: then that has two lines
        let arrows = 2.0 * room.finger.max(44.0) + 52.0;
        let all = match &e.value {
            Value::Choice { names, .. } => names.iter().map(|n| wide(n, 28.0) * 1.03 + arrows).fold(control, f32::max),
            Value::Slider { unit, .. } => if unit.is_empty() { 300.0 } else { 410.0 },
            Value::Keys { .. } => 380.0,
            Value::Text { .. } => 440.0,
            _ => control,
        };
        // (a name of one word has no second line)
        let least = (word(&e.name, 28.0) - 0.4 * 28.0) * 1.03 + 20.0 + star;
        if matches!(e.value, Value::Choice { .. }) && least + all > (w - 36.0) * SURE {
            return t + 58.0 + if e.changed { 46.0 } else { 0.0 };
        }
        return if need + all <= (w - 36.0) * SURE { t } else { t.max(84.0) };
    }
    // (a long name takes two lines there, too)
    let more = if wide(&e.name, 28.0) * 1.03 + star > (w - 36.0) * SURE { 36.0 } else { 0.0 };
    t + 58.0 + more
}

/// Something with dark letters, on a dark leaf.
pub fn on_slip(n: Node) -> Node {
    stack(vec![space().plate(Plate::Bubble), n.wide()]).wide()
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
        let mut window = scroll(id(slot).at(1), rich(text)).height(Len::Units(left.max(37.0)));
        window.ends = slot == "chat";
        kids.push(window);
    }
    column(kids).gap(8.0).wide()
}

/// Beside a list: whoever goes from one to the next finds everything where it was, and only what
/// there is to read moves. `pictured`: some of them have a picture, so the others leave its place.
pub fn steady_story(slot: &str, title: &str, text: &str, pic: Option<Node>, pictured: bool, (w, h): (f32, f32)) -> Node {
    let left = h - 107.0;
    let high = (w * 0.5).min(left * 0.48);
    let mut kids = Vec::new();
    if pictured && high > 100.0 {
        kids.push(pic.unwrap_or_else(space).wide().height(Len::Units(high)));
    }
    kids.push(head(title).lines(2).height(Len::Units(96.0)));
    let own = id(slot).at(id(title).0 as usize);
    kids.push(scroll(own, rich(text.trim())).tall());
    column(kids).gap(8.0).wide().height(Len::Units(h - 2.0))
}

/// Our letters are wider than those the columns were measured with.
fn column_w(w: Len) -> Len {
    match w {
        Len::Units(w) if w > 80.0 => Len::Units(w * 1.22),
        w => w,
    }
}

/// Least widths of the columns that always stay, and what the longest names
/// may have of a leaf with room for `w`.
fn table(p: &People, w: f32) -> (Vec<f32>, f32) {
    // names can end early, everything else cannot
    let name = |c: &Cell| match c {
        Cell::Name(s) => wide(s, 28.0),
        Cell::Press { name, .. } => wide(name, 28.0) + 30.0,
        _ => 0.0,
    };
    let fixed = |c: &Cell| if let Cell::Note(s) | Cell::Number(s) = c { wide(s, 27.0) } else { 0.0 };
    let one = |(n, c): (usize, &Column)| {
        let most = |f: &dyn Fn(&Cell) -> f32| p.rows.iter().take(40).filter_map(|r| r.cells.get(n)).map(f).fold(0.0, f32::max) * 1.04 + 16.0;
        let least = c.least.max(wide(&c.title, 27.0) * 1.04) + 16.0;
        match column_w(c.w) {
            Len::Units(w) => (least.max(w + 16.0), 0.0),
            _ => (least.max(most(&fixed)), most(&name)),
        }
    };
    let kept: Vec<(f32, f32)> = p.columns.iter().enumerate().filter(|(_, c)| c.drop == 0).map(one).collect();
    let longest = kept.iter().map(|c| c.1).fold(0.0, f32::max);
    let others: f32 = kept.iter().map(|c| if c.1 == longest { 0.0 } else { c.0.max(c.1) }).sum();
    let most = (w - 70.0 - others).max(w * 0.35);
    (kept.iter().map(|c| c.0.max(c.1.min(most))).collect(), most - 50.0)
}

/// The least width of a table, of a leaf with room for `w`.
pub fn table_w(p: &People, w: f32) -> f32 {
    table(p, w).0.iter().sum::<f32>() + 70.0
}

/// Everything about one of many people.
/// `w`: how wide the table will be.
pub fn people(p: &People, w: f32) -> Node {
    let most = table(p, w).1;
    let columns = p.columns.iter().map(|c| {
        let w = column_w(c.w);
        Column { title: c.title.clone(), w, least: if let Len::Units(w) = w { w } else { c.least }, ..*c }
    });
    // a very long name must not push the other columns out
    let rows = p.rows.iter().map(|r| {
        let mut r = r.clone();
        let lines = if r.who == Who::Nobody { 2 } else { 1 };
        for c in &mut r.cells {
            match c {
                Cell::Name(s) => *s = short(s, 28.0, most, lines).into(),
                Cell::Press { name, help, .. } if wide(name, 28.0) > most => {
                    if help.is_empty() {
                        *help = name.clone();
                    }
                    *name = short(name, 28.0, most, lines).into();
                }
                _ => {}
            }
        }
        r
    });
    skin::people_with(&People { id: p.id, columns: columns.collect(), rows: rows.collect() }, &|p| wusel_ui::party::house_cell(p, crate::party::sails(38.0)))
}

/// The button that opens a part that has no room: `behind:<slot>`. Its name
/// is taken from what is behind it, as much as `w` and `h` have room for.
pub fn door(slot: &str, b: &Body, w: f32, h: f32) -> Node {
    let (s, name): (Sign, String) = match b {
        Body::Options(o) if slot == "filter" => (Sign::Gear, filters(o)),
        Body::Options(o) => {
            let first = o.iter().find_map(|e| e.value.chosen().map(|n| n.to_string()));
            // a page of its own that begins here is not found behind another word
            let page = o.first().filter(|e| first.is_none() || matches!(e.value, Value::Press(_))).map(|e| e.name.to_string());
            (Sign::Gear, page.into_iter().chain(leading(o).or(first)).collect::<Vec<_>>().join(", "))
        }
        // (what was said last tells more than that there is a chat)
        Body::Story { title, .. } => (Sign::Flag, wusel_ui::skin::said(b, 1).filter(|_| slot == "chat").map_or_else(|| title.to_string(), |t| t.replace('*', ""))),
        Body::Items(l) => {
            let first = l.chosen.and_then(|n| l.items.get(n)).or(l.items.first());
            // (not only that one)
            let more = if l.chosen.is_none() && l.items.len() > 1 { " …" } else { "" };
            (first.and_then(sign_of).unwrap_or(Sign::Plus), first.map(|i| format!("{}{more}", i.name)).unwrap_or_default())
        }
        Body::Pick(k) => (Sign::Gear, k.names.get(k.at).map(|n| n.to_string()).unwrap_or_default()),
        Body::Search { hint, .. } => (Sign::Search, hint.to_string()),
        Body::Party(p) => (Sign::Person, p.first()),
        Body::People(_) => (Sign::Person, String::new()),
        Body::Explain(_) | Body::Own(_) => (Sign::Star, String::new()),
    };
    let mut kids = vec![sign(s, 28.0)];
    // (in the smallest place the sign has to do)
    if !name.is_empty() && w > 160.0 {
        let lines = if h < 72.0 { 1 } else { 2 };
        kids.push(label(&short(&name, 28.0, w - 116.0, lines)).lines(lines).wide());
    }
    kids.push(sign(Sign::Down, 22.0));
    press(id(&format!("behind:{slot}")), row(kids).gap(10.0)).plate(Plate::Button).wide()
}
