// SPDX-License-Identifier: GPL-3.0-or-later
//! What the carpenter puts on a board: buttons, planks of a list, cards,
//! framed pictures. All sizes are units.

use std::rc::Rc;
use wusel_ui::{
    draw::Pic,
    node::*,
    page::*,
    screen::Room,
    skin,
    text,
    theme::{Plate, Role},
};

/// Burnt into light wood.
pub const BURNT: Tone = Tone::Is([0x26, 0x12, 0x08, 255]);

/// Gold on painted wood.
pub const GILDED: Tone = Tone::Is([0xff, 0xdc, 0x8c, 255]);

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

/// The same for the smaller letters of texts and notes.
const TEXT: [u8; 95] = [
    15, 26, 35, 55, 45, 85, 71, 20, 30, 30, 38, 48, 23, 30, 23, 28,
    52, 37, 50, 44, 50, 44, 48, 43, 49, 48, 23, 23, 48, 48, 48, 34,
    84, 60, 58, 52, 66, 51, 46, 60, 70, 30, 34, 58, 43, 80, 70, 64,
    55, 65, 59, 50, 50, 64, 59, 90, 62, 56, 55, 30, 28, 30, 44, 44,
    39, 48, 52, 38, 53, 47, 33, 50, 53, 26, 28, 50, 26, 81, 53, 49,
    52, 52, 35, 38, 34, 52, 44, 70, 46, 45, 42, 30, 31, 30, 48,
];
const TEXT_CYRILLIC: [u8; 64] = [
    60, 60, 59, 46, 69, 54, 88, 53, 71, 71, 61, 62, 82, 71, 67, 67,
    57, 55, 50, 59, 79, 62, 70, 61, 95, 97, 66, 80, 57, 58, 90, 60,
    47, 51, 49, 37, 54, 47, 71, 41, 55, 55, 50, 50, 63, 55, 49, 54,
    52, 40, 39, 45, 66, 47, 56, 49, 74, 77, 51, 69, 46, 44, 71, 48,
];

/// The letters a text is written with.
#[derive(Clone, Copy)]
pub enum Hand {
    /// Names, titles, everything that is cut or burnt into wood.
    Cut,
    /// Texts and notes.
    Told,
}

impl Hand {
    /// About how wide a text is.
    pub fn wide(self, s: &str, size: f32) -> f32 {
        let (latin, cyrillic, more) = match self {
            Hand::Cut => (&LATIN, &CYRILLIC, [40, 76, 64]),
            Hand::Told => (&TEXT, &TEXT_CYRILLIC, [32, 62, 53]),
        };
        let one = |c: char| match c as u32 {
            n @ 0x20..0x7f => latin[n as usize - 0x20],
            n @ 0x410..0x450 => cyrillic[n as usize - 0x410],
            0..0x20 => 0,
            // dots and dashes
            0xa0..0xc0 | 0x2010..0x2020 => more[0],
            n if n < 0x1100 => if c.is_uppercase() { more[1] } else { more[2] },
            _ => 100,
        };
        s.chars().map(|c| one(c) as f32).sum::<f32>() * size / 100.0
    }

    /// The widest piece of a text that cannot be put on two lines.
    fn word(self, s: &str, size: f32) -> f32 {
        let han = |w: &str| w.chars().any(|c| c as u32 > 0x2e80);
        s.split([' ', '-', '–', '/']).map(|w| if han(w) { self.wide(w, size).min(3.0 * size) } else { self.wide(w, size) }).fold(0.0, f32::max) + 0.4 * size
    }

    /// Breaks a text as the toolkit will: how many lines, and where so many of
    /// them end.
    fn wrap(self, s: &str, size: f32, w: f32, most: u16) -> (u16, usize) {
        let w = w / 1.05;
        let (mut lines, mut x, mut end) = (1, 0.0, s.len());
        let mut from = 0;
        for (at, c) in s.char_indices() {
            let next = at + c.len_utf8();
            if !(matches!(c, ' ' | '-' | '–' | '/') || c as u32 > 0x2e80 || next == s.len()) {
                continue;
            }
            let piece = &s[from..next];
            if x > 0.0 && x + self.wide(piece.trim_end(), size) > w {
                lines += 1;
                x = 0.0;
                if lines == most + 1 {
                    end = from;
                }
            }
            x += self.wide(piece, size);
            from = next;
        }
        (lines, end)
    }

    /// How many lines a text needs in this width.
    pub fn lines_of(self, s: &str, size: f32, w: f32) -> u16 {
        self.wrap(s, size, w, u16::MAX - 1).0
    }

    /// A text that is too long for so many lines, up to where they end. Only
    /// for what can be read in full elsewhere.
    pub fn short(self, s: &str, size: f32, w: f32, lines: u16) -> String {
        // (dots are as wide as two letters)
        if s.chars().count() < 3 || self.lines_of(s, size, w) <= lines && (self.word(s, size) - 0.4 * size) * 1.06 <= w {
            return s.into();
        }
        let w = (w - size).max(size);
        let mut out = s[..self.wrap(s, size, w, lines).1].to_string();
        // up to the end of the first very long word, and that shorter
        let last = |s: &str| self.wide(s.rsplit([' ', '-', '–', '/']).next().unwrap_or(s), size) * 1.06;
        if !s.chars().any(|c| c as u32 > 0x2e80) {
            let ends = out.match_indices([' ', '-', '–', '/']).map(|m| m.0).chain([out.len()]).find(|e| last(&out[..*e]) > w);
            out.truncate(ends.unwrap_or(out.len()));
            while last(out.trim_end()) > w && out.pop().is_some() {}
        }
        format!("{}…", out.trim_end_matches([' ', ':', ',', '-', '.', '·']))
    }
}

/// The same for names.
pub fn wide(s: &str, size: f32) -> f32 {
    Hand::Cut.wide(s, size)
}

pub fn word(s: &str, size: f32) -> f32 {
    Hand::Cut.word(s, size)
}

pub fn lines_of(s: &str, size: f32, w: f32) -> u16 {
    Hand::Cut.lines_of(s, size, w)
}

pub fn short(s: &str, size: f32, w: f32, lines: u16) -> String {
    Hand::Cut.short(s, size, w, lines)
}

/// A name on one line. If it is too long it ends early, but what stands in brackets behind it stays:
/// "Anna of the… (hard, cheats)". That somebody cheats is said last there and goes last.
pub fn short_name(s: &str, size: f32, w: f32) -> String {
    let cut = short(s, size, w, 1);
    let Some(at) = s.rfind(" (").filter(|_| s.ends_with(')') && cut != s) else { return cut };
    let (name, mark) = s.split_at(at);
    let last = mark.rfind(", ").map(|at| format!(" ({}", &mark[at + 2..]));
    let with = |mark: &str| {
        let room = w - wide(mark, size) * 1.06;
        (room > size * 3.0).then(|| format!("{}{mark}", short(name, size, room, 1)))
    };
    with(mark).or_else(|| last.and_then(|l| with(&l))).unwrap_or(cut)
}

/// A picture that fills its place.
pub fn full(pic: impl Into<Pic>) -> Node {
    picture(pic, 1.0, 1.0).fill()
}

/// A thin timber across a board, from one side to the other.
pub fn batten() -> Node {
    full("oak.shelf").height(Len::Units(26.0)).wide()
}

/// All of a picture, never cut.
pub fn whole(pic: impl Into<Pic>, w: f32, h: f32) -> Node {
    let mut n = picture(pic, w, h);
    if let Kind::Picture { fit, .. } = &mut n.kind {
        *fit = Fit::Whole;
    }
    n
}

/// One of our own small signs, burnt into the wood.
pub fn burnt(name: &str, size: f32) -> Node {
    whole(&*format!("oak.icon-{name}"), size, size).tone(BURNT)
}

/// Something that is only there to be looked at, on a chosen frame.
fn decor(p: Plate) -> Node {
    space().plate(p).chosen(true)
}

/// A picture in a dark frame. `cut`: fill the place, else show all of it on
/// dark wood.
pub fn mounted(pic: Pic, cut: bool) -> Node {
    let mut under = vec![column(vec![full("oak.dark")]).pad(3.0, 3.0).fill()];
    let p = if cut { full(pic) } else { picture(pic, 1.0, 1.0).fitted(Fit::Land).fill() };
    under.push(column(vec![p]).pad(4.0, 4.0).fill());
    under.push(decor(Plate::Field));
    stack(under)
}

/// The number of a game, burnt into a small turned disc.
pub fn coin(text: &str, size: f32) -> Node {
    let word = label(text).role(Role::Note).tone(BURNT).centered().width(Len::Units(size));
    stack(vec![whole("oak.coin", size, size), word.anchor(0.5, 0.5)]).width(Len::Units(size)).height(Len::Units(size))
}

/// The same with a sign on it.
pub fn marked(s: Sign, size: f32) -> Node {
    let mark = row(vec![sign(s, (size * 0.56).round()).tone(BURNT)]).align(Align::Center, Align::Center).fill();
    stack(vec![whole("oak.coin", size, size), mark]).width(Len::Units(size)).height(Len::Units(size))
}

/// The sign of an item: locked, or its own.
pub fn sign_of(i: &Item) -> Option<Sign> {
    if i.locked { Some(Sign::Lock) } else { i.sign }
}

/// What a board `w` wide has for its words, and the size of its name.
fn board_room(i: &Item, w: f32) -> (f32, f32) {
    let main = i.rank == Rank::Main;
    let mut room = w - if main { 68.0 } else { 60.0 };
    room -= if i.pic.is_some() { 110.0 } else { 0.0 };
    room -= if sign_of(i).is_some() { if main { 58.0 } else { 44.0 } } else { 0.0 };
    room -= if i.key.is_some() { 62.0 } else { 0.0 };
    (room.max(60.0), if main { 40.0 } else { 28.0 })
}

/// Whether the whole name stands on a board `w` wide, on two lines at most.
pub fn has_room(i: &Item, w: f32) -> bool {
    let (room, size) = board_room(i, w);
    short(&i.name, size, room, 2) == *i.name
}

/// How high a board has to be for its words.
pub fn board_h(i: &Item, w: f32) -> f32 {
    let (room, size) = board_room(i, w);
    let name = lines_of(&i.name, size, room * 0.96).min(2) as f32 * size * 1.14;
    let note = if i.note.is_empty() { 0.0 } else { Hand::Told.lines_of(&i.note, 27.0, room * 0.96).min(2) as f32 * 34.0 };
    let pic = if i.pic.is_some() { 64.0 } else { 0.0 };
    (name + note).max(pic) + 18.0
}

/// An item as a board `w` wide with its name; signs stand before it.
pub fn board(i: &Item, w: f32) -> Node {
    let (room, size) = board_room(i, w);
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
        names.push(note(&Hand::Told.short(&i.note, 27.0, room, 2)).lines(2));
    }
    kids.push(column(names).gap(0.0).wide());
    let mut n = press(i.id, row(kids)).plate(if main { Plate::Main } else { Plate::Button });
    (n.key, n.hold, n.first, n.off) = (i.key, i.hold, i.first, i.locked);
    n.help(if i.help.is_empty() && *name != *i.name { &i.name } else { &i.help })
}

/// A long note stands below the name, and one that would cost the name its end.
fn below(i: &Item, w: f32) -> bool {
    let signs = if i.badge.is_empty() { 0.0 } else { 56.0 } + if sign_of(i).is_some() { 44.0 } else { 0.0 } + if i.pic.is_some() { 90.0 } else { 0.0 };
    let signs = if bar(i, w) { signs + 124.0 } else { signs };
    let beside = w - 98.0 - signs - Hand::Told.wide(&i.note, 28.0);
    i.note.chars().count() > 16 || !i.note.is_empty() && wide(&i.name, 28.0) * 1.08 > beside
}

/// What a line of a list has for its words, of a list `w` wide.
fn words_room(i: &Item, w: f32) -> f32 {
    let mut room = w - 78.0;
    room -= if i.badge.is_empty() { 0.0 } else { 56.0 };
    room -= if sign_of(i).is_some() { 44.0 } else { 0.0 };
    room -= if !below(i, w) && !i.note.is_empty() { Hand::Told.wide(&i.note, 28.0) + 20.0 } else { 0.0 };
    // the bar goes before the words do, and before it the picture
    room -= if bar(i, w) { 124.0 } else { 0.0 };
    if pictured(i, w) { room - 90.0 } else { room }.max(80.0)
}

/// Whether a line of a list has room for how far it is (its note says it, too).
fn bar(i: &Item, w: f32) -> bool {
    i.progress.is_some() && w > if i.note.is_empty() { 520.0 } else { 640.0 }
}

fn pictured(i: &Item, w: f32) -> bool {
    i.pic.is_some() && w - if bar(i, w) { 124.0 } else { 0.0 } > 440.0
}

/// One line of a long list, `w` wide. What is too long ends early: the page
/// tells all about the chosen one, and the help has the whole name.
pub fn line(i: &Item, chosen: bool, w: f32) -> Node {
    let room = words_room(i, w);
    let mut kids = Vec::new();
    if !i.badge.is_empty() {
        kids.push(coin(&i.badge, 42.0));
    }
    if let Some(p) = i.pic.filter(|_| pictured(i, w)) {
        kids.push(skin::thumb(i, p, 72.0, 46.0).spare());
    }
    let name = short(&i.name, 28.0, room, if below(i, w) { 1 } else { 2 });
    let mut names = vec![label(&name).lines(2)];
    if below(i, w) {
        names.push(note(&Hand::Told.short(&i.note, 27.0, room, 1)));
    }
    kids.push(column(names).gap(0.0).wide());
    if let Some(p) = i.progress.filter(|_| bar(i, w)) {
        kids.push(progress(p).width(Len::Units(110.0)).spare());
    }
    if !below(i, w) && !i.note.is_empty() {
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
/// to know stands elsewhere. `sign`: the emblem of the page, for those without
/// a picture.
pub fn card(i: &Item, chosen: bool, told: bool, w: f32, sign: &str) -> Node {
    let mut over = Vec::new();
    // (it ends below the timber of its frame)
    let inside = |n: Node| column(vec![n]).pad(5.0, 5.0).fill();
    // (a map can have corners where nothing is)
    over.push(inside(full("oak.dark")));
    if let Some(p) = i.pic {
        // what is not open yet is still dark
        let shut = i.sign == Some(Sign::Lock) || i.locked;
        over.push(inside(if shut { full(p).tone(Tone::Is([255, 255, 255, 90])) } else { full(p).fitted(if i.map { Fit::Land } else { Fit::Cover }) }));
    } else if sign_of(i) != Some(Sign::Lock) {
        let size = (w * 0.44).min(120.0);
        over.push(whole(&*format!("oak.emblem-{sign}"), size, size).anchor(0.5, 0.5));
    }
    // (no frame of its own: the board has one, and so has the large picture)
    if !i.badge.is_empty() {
        over.push(coin(&i.badge, 44.0).anchor(0.0, 0.0));
    }
    match sign_of(i) {
        Some(Sign::Lock) => over.push(marked(Sign::Lock, 64.0).anchor(0.5, 0.5)),
        Some(s) => over.push(marked(s, 48.0).anchor(1.0, 0.0)),
        None => {}
    }
    if let Some(p) = i.progress {
        over.push(column(vec![progress(p)]).pad(16.0, 14.0).wide().anchor(0.0, 1.0));
    }
    // (nor do letters lie on the nails)
    let name = short(&i.name, 28.0, w - 36.0, 2);
    let mut n = press(i.id, column(vec![stack(over).fill(), label(&name).lines(2).centered().pad(8.0, 0.0).height(Len::Units(66.0))]).gap(2.0)).plate(Plate::Card).chosen(chosen).fill();
    (n.hold, n.first, n.off) = (i.hold, i.first, i.locked);
    n.help(match () {
        _ if !i.help.is_empty() => &i.help,
        _ if !told && !i.note.is_empty() => &i.note,
        // (where it is told the whole name stands as well)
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

/// The first letters beside a sorted list stand on a board.
fn with_letters(n: Node, l: &Items, finger: f32) -> Node {
    if !l.sorted || l.items.len() < 2 {
        return n;
    }
    let strip = full("oak.wall").width(Len::Units(finger.max(48.0))).anchor(1.0, 0.0);
    stack(vec![strip, n]).fill()
}

/// So high that nothing is cut in two at the lower end of `h`, about as high as
/// they want to be; `all` of them, if that is not too many.
fn whole_rows(h: f32, want: f32, gap: f32, all: usize, less: f32) -> f32 {
    let n = ((h + gap) / (want + gap) + less).floor().max(1.0);
    let most = if all as f32 <= n { want * 1.12 } else { f32::MAX };
    (((h - 2.0 + gap) / n) - gap).clamp(want * (1.0 - less), most.max(want))
}

/// Cards beside each other on a board `w` wide, in a place `h` high.
pub fn shelf(l: &Items, (w, h): (f32, f32), told: bool, finger: f32, sign: &'static str) -> Node {
    let (items, chosen) = (l.items.clone(), l.chosen);
    // beside the bar and the letters
    let w = w + 12.0 - 20.0 - if l.sorted { finger.max(48.0) } else { 0.0 };
    let across = (w / 212.0).floor().max(1.0);
    let one = w / across - 12.0;
    let high = whole_rows(h, one * 0.92, 12.0, items.len().div_ceil(across as usize), 0.2);
    let n = cards(l.id, items.len(), one - 1.0, high, move |i| card(&items[i], chosen == Some(i), told, one, sign));
    with_letters(named(n.gap(12.0), l), l, finger)
}

/// How wide and how high the boards of a list are on a board `w` wide.
fn line_size(l: &Items, w: f32, finger: f32) -> (f32, f32) {
    // two lines of text need more room
    let w = if l.sorted { w - finger.max(48.0) } else { w } - 28.0;
    let high = l.items.iter().take(200).any(|i| below(i, w) || lines_of(&i.name, 28.0, words_room(i, w)) > 1);
    (w, if high { 82.0f32 } else { 62.0 }.max(finger))
}

/// How high all of a list is.
pub fn lines_h(l: &Items, w: f32, finger: f32) -> f32 {
    l.items.len() as f32 * (line_size(l, w, finger).1 * 1.08 + 6.0)
}

/// A short list with headings, `w` wide: all of it moves together.
pub fn parted(l: &Items, w: f32, finger: f32) -> Node {
    let w = w - 28.0;
    let mut all = Vec::new();
    for (head, part) in l.parted() {
        if !head.is_empty() {
            all.push(column(vec![batten(), note(&head).lines(2).pad(6.0, 0.0)]).gap(2.0));
        }
        all.extend(part.items.iter().enumerate().map(|(n, i)| line(i, part.chosen == Some(n), w).least(0.0, 62.0f32.max(finger))));
    }
    scroll(l.id, column(all).gap(6.0)).height(Len::Fit)
}

/// A list `w` wide, in a place `h` high.
pub fn lines(l: &Items, (w, h): (f32, f32), finger: f32) -> Node {
    let (items, chosen) = (l.items.clone(), l.chosen);
    let (w, want) = line_size(l, w, finger);
    with_letters(named(rows(l.id, items.len(), whole_rows(h, want, 6.0, items.len(), 0.0), move |i| line(&items[i], chosen == Some(i), w)).gap(6.0), l), l, finger)
}

/// One of a few, with its name before it, or `above` it. The gold rim goes
/// around both.
pub fn pick(k: &Pick, above: bool) -> Node {
    let names: Vec<&str> = k.names.iter().map(|n| &**n).collect();
    let mut control = if k.tabs { tabs(k.id, &names, k.at) } else { options(&names, k.at).id(k.id) };
    control.key = k.key;
    let mut kids = Vec::new();
    if !k.name.is_empty() {
        kids.push(label(&k.name));
    }
    kids.push(control.wide());
    Node { holds: true, ..if above { column(kids) } else { turning(kids) } }.plate(Plate::Bubble).pad(0.0, -4.0).gap(8.0).help(&k.help)
}

/// Long names end early on a board `w` wide between the arrows, and the help has the whole one.
pub fn whole_or_short(k: &Pick, w: f32, room: &Room) -> Pick {
    let mut k = k.clone();
    let hints = if k.tabs { 2.0 } else if k.key.is_some() { 1.0 } else { 0.0 } * 56.0;
    let between = w - 64.0 - hints - 2.0 * room.finger.max(44.0);
    if between < 60.0 || pick_w(&k, room).0 <= w {
        return k;
    }
    // (a little smaller than usual is still easy to read)
    let names: Vec<Rc<str>> = k.names.iter().map(|n| short(n, 20.0, between, 1).into()).collect();
    if let (Some(name), Some(cut)) = (k.names.get(k.at), names.get(k.at))
        && name != cut
    {
        k.help = if k.help.is_empty() { name.clone() } else { format!("{name}. {}", k.help).into() };
    }
    k.names = names;
    k
}

/// What the control of a pick needs at least, and with its name beside it.
pub fn pick_w(k: &Pick, room: &Room) -> (f32, f32) {
    let finger = room.finger.max(44.0);
    let hints = if k.tabs { 2.0 } else if k.key.is_some() { 1.0 } else { 0.0 } * 56.0;
    let names = || k.names.iter().map(|n| wide(n, 28.0) * 1.03);
    let beside = names().map(|n| (n + 40.0).max(finger)).sum::<f32>();
    let longest = names().fold(0.0, f32::max);
    // the plate around both; the arrows stand nearer to the word if they must
    let around = hints + 64.0;
    let (least, control) = (beside.min(longest * 0.95 + 2.0 * finger), beside.min(longest + 2.0 * finger + 26.0));
    (least + around, control + around + if k.name.is_empty() { 0.0 } else { wide(&k.name, 28.0) * 1.03 + 10.0 })
}

/// What a pick between short names needs to show all of them side by side.
pub fn beside_w(k: &Pick, room: &Room) -> f32 {
    let finger = room.finger.max(44.0);
    k.names.iter().map(|n| (wide(n, 28.0) * 1.05 + 44.0).max(finger)).sum::<f32>() + if k.tabs { 180.0 } else { 70.0 }
}

/// Whether the name of a pick goes above it in this width, and how high it is.
pub fn pick_h(k: &Pick, w: f32, room: &Room) -> (bool, f32) {
    let above = pick_w(k, room).1 > w;
    (above, room.finger.max(64.0) + 12.0 + if above { 46.0 } else { 0.0 })
}

/// How high a setting is in this width: its control goes below its name if
/// there is no room beside it.
pub fn entry_h(e: &Entry, w: f32, room: &Room) -> f32 {
    alone_h(e, w, room) + skin::note_h(e, w, lines_of)
}

/// The same without what stands below it.
fn alone_h(e: &Entry, w: f32, room: &Room) -> f32 {
    // (what is locked has no focus, and then its control is as high as a finger)
    let t = room.finger.max(64.0) + if e.off { 16.0 } else { 0.0 };
    // (a name that takes two lines needs more than its row has)
    let second = |room: f32| if lines_of(&e.name, 28.0, room * 0.97) > 1 { 34.0 } else { 0.0 };
    let control = match &e.value {
        Value::Head => return 52.0,
        Value::Press(value) => return t + second((w - 80.0 - wide(value, 28.0) * 1.03).max(60.0)),
        Value::Switch(_) => 84.0f32.max(room.finger),
        Value::Choice { .. } => control_w(e, room.finger),
        Value::Few { names, .. } => few_w(names, room.finger),
        // (with less than they like the name would take two lines)
        Value::Slider { unit, .. } => if unit.is_empty() { 300.0 } else { 410.0 },
        Value::Keys { .. } => 380.0,
        Value::Text { .. } => 440.0,
    };
    let star = if e.changed { 84.0 } else { 0.0 };
    if wide(&e.name, 28.0) * 1.03 + 20.0 + star + control <= w - 60.0 {
        return t;
    }
    t + 58.0 + second(w - 60.0 - star)
}

/// Room for the control of a setting, as wide as the longest of its words.
fn control_w(e: &Entry, finger: f32) -> f32 {
    let Value::Choice { names, .. } = &e.value else { return 0.0 };
    (names.iter().map(|n| wide(n, 28.0) * 1.05).fold(0.0, f32::max) + 2.0 * finger.max(44.0) + 24.0).max(CONTROL)
}

const CONTROL: f32 = 400.0;

/// The same for a few names that lie side by side.
fn few_w(names: &[Rc<str>], finger: f32) -> f32 {
    names.iter().map(|n| (wide(n, 28.0) * 1.05 + 44.0).max(finger)).sum::<f32>().max(CONTROL)
}

/// The settings as planks, each with what it does below its name where there
/// is room (`w`: of the board), and how high each of them is, if that is known.
/// Also how many lines are left to tell, at most.
pub fn settings(all: &[Entry], w: f32, roomy: bool, finger: f32) -> (Vec<(Node, f32)>, u16) {
    let least = if all.iter().all(|e| matches!(e.value, Value::Switch(_))) { 110.0 } else { CONTROL };
    let control = all.iter().map(|e| control_w(e, finger)).fold(least, f32::max).min(w * 0.5);
    let back = if all.iter().any(|e| e.undo.is_some()) { finger.max(56.0) + 20.0 } else { 0.0 };
    // all controls stand in line; only a few names side by side may need more than the others
    let wide_of = |e: &Entry| if let Value::Few { names, .. } = &e.value { few_w(names, finger).clamp(control, control.max(w * 0.6)) } else { control };
    let roomy = roomy && w - 52.0 - control - 24.0 - 46.0 - back > 420.0;
    let mut left = 0;
    let mut plank = |e: &Entry| {
        let control = wide_of(e);
        let words = w - 52.0 - control - 24.0 - 46.0 - back;
        let lines = |text: &str| Hand::Told.lines_of(text, 26.0, words);
        if !roomy || matches!(e.value, Value::Head) {
            left = left.max(if e.help.is_empty() { 0 } else { Hand::Told.lines_of(&e.help, 28.0, w * 0.7) });
            return (skin::entry(e), f32::MAX);
        }
        // what is in brackets at the end is told below, and so is the whole of
        // what does not fit: nothing stands on the board twice
        // (what is chosen says it in all its words)
        let noted = !e.note.is_empty();
        let (help, rest) = match e.help.rsplit_once(" (").filter(|b| b.1.ends_with(')')) {
            _ if noted => (e.note.to_string(), &*e.help),
            Some((says, more)) if lines(says) <= 2 => (says.to_string(), more.strip_suffix(')').unwrap_or(more)),
            _ if e.help.is_empty() || lines(&e.help) <= 2 => (e.help.to_string(), ""),
            _ => (text::begun(&e.help, |t| lines(t) <= 2).map_or_else(|| Hand::Told.short(&e.help, 26.0, words, 2), str::to_string), &*e.help),
        };
        left = left.max(if rest.is_empty() { 0 } else { Hand::Told.lines_of(rest, 28.0, w * 0.7) });
        let most = if noted { 4 } else { 2 };
        let told = if help.is_empty() { 0 } else { lines(&help).min(most) };
        // (a plank that is lower would be pressed)
        let high = if lines_of(&e.name, 28.0, words) > 1 { f32::MAX } else { (52.0 + 33.0 * f32::from(told)).max(76.0) };
        let mut names = vec![label(&e.name).lines(2)];
        names.extend((told > 0).then(|| note(&help).lines(most)));
        let mut kids = vec![column(names).gap(0.0).wide()];
        if e.changed && e.undo.is_none() {
            kids.push(sign(Sign::Star, 26.0).tone(Tone::Accent));
        }
        let n = if let Value::Press(_) = e.value {
            kids.push(skin::control(&e.value));
            press(e.id, row(kids))
        } else {
            kids.push(row(vec![skin::control_of(e).wide()]).align(Align::Center, Align::End).width(Len::Units(control)));
            kids.extend(skin::undo_of(e));
            Node { holds: true, ..row(kids) }
        };
        (n.plate(Plate::Row).gap(20.0).off(e.off).help(rest), high.max(finger + 20.0))
    };
    let planks = all.iter().map(&mut plank).collect();
    (planks, left)
}

/// These planks in a place `h` high, where none is cut in two at its lower end.
pub fn planks(all: Vec<(Node, f32)>, h: f32) -> Node {
    let (mut seen, mut used) = (0, 0.0);
    while seen < all.len() && used + all[seen].1 <= h {
        used += all[seen].1 + 2.0;
        seen += 1;
    }
    // what is left over goes to those that are seen (if all are: only a little)
    let more = if seen > 0 && (seen < all.len() || h + 2.0 - used < 14.0 * seen as f32) { ((h + 2.0 - used) / seen as f32).floor() } else { 0.0 };
    let known = all.iter().all(|p| p.1 < f32::MAX);
    let one = |(n, high): (Node, f32)| if known { n.height(Len::Units(high + more)) } else { n };
    scroll("options", column(all.into_iter().map(one).collect()).gap(2.0))
}

pub fn search(b: &Body) -> Option<Node> {
    let Body::Search { id, text, hint } = b else { return None };
    let mut n = field(text, hint, 60).id(*id).plate(Plate::Bubble).pad(-10.0, -4.0).wide();
    if *id == wusel_ui::node::id("search") {
        n.key = Some(wusel_input::action::Action::Search);
    }
    Some(n)
}

/// How high a text is that may have paragraphs, in this width.
pub fn text_h(text: &str, w: f32) -> f32 {
    text.split('\n').map(|l| Hand::Told.lines_of(l, 26.0, w).max(1)).sum::<u16>() as f32 * 37.0
}

/// The same for a text that is to be read without moving it: beside it there
/// is always a place for the bar.
pub fn read_h(text: &str, w: f32) -> f32 {
    text_h(text, w - 30.0)
}

/// How high a title is.
pub fn title_h(title: &str, w: f32) -> f32 {
    if title.is_empty() { 0.0 } else { lines_of(title, 40.0, w).min(2) as f32 * 48.0 + 8.0 }
}

/// Words that stand on the board itself do not touch its frame.
pub const INSET: f32 = 16.0;

/// How much of the width a picture has that stands beside its words.
const BESIDE: f32 = 0.42;

/// How high a story is with its picture beside the words, below
/// its title.
pub fn beside_h(title: &str, text: &str, w: f32) -> f32 {
    // (in a narrow column a word more or less counts)
    title_h(title, w) + text_h(text.trim(), (w * (1.0 - BESIDE) - 20.0) * 0.92).max(w * BESIDE * 0.6)
}

/// Title and text in this size; the text can be longer than its place. The
/// picture takes what they leave, or goes if that is not enough for one. `all`:
/// they leave only what they do not need.
pub fn story(slot: &str, title: &str, text: &str, pic: Option<Node>, all: bool, (w, h): (f32, f32)) -> Node {
    let w = w - 2.0 * INSET;
    let text = text.trim();
    let mut kids = Vec::new();
    let mut left = h - title_h(title, w) - 3.0;
    let need = if all { read_h(text, w) } else { text_h(text, w) } + 8.0;
    // of a long text at least some lines
    let room = left - if all { need } else { need.min((left * 0.42).max(120.0)) } - 8.0;
    if room <= 130.0
        && beside_h(title, text, w) <= h + 1.0
        && let Some(n) = pic
    {
        let (above, small) = (title_h(title, w), w * BESIDE);
        let both = row(vec![n.width(Len::Units(small)).height(Len::Units((small * 0.8).min(h - above))), rich(text).wide()]).gap(20.0);
        let name = head(title).lines(2).height(Len::Units((above - 8.0).max(0.0)));
        return column(if title.is_empty() { vec![both] } else { vec![name, both] }).gap(8.0).pad(INSET, 0.0).wide();
    }
    if let Some(n) = pic.filter(|_| room > 130.0) {
        let high = (left - need - 8.0).clamp((w * 0.44).min(room), (w * 0.6).min(room));
        kids.push(n.wide().height(Len::Units(high)));
        left -= high + 8.0;
    } else {
        // not right below the beam
        kids.push(space().height(Len::Units(4.0)));
        left -= 12.0;
    }
    if !title.is_empty() {
        kids.push(column(vec![head(title).lines(2)]).pad(INSET, 0.0).height(Len::Units(title_h(title, w) - 8.0)));
    }
    if !text.is_empty() {
        let mut window = scroll(id(slot).at(1), rich(text).pad(INSET, 0.0)).height(Len::Units(left.max(37.0)));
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
    kids.push(column(vec![head(title).lines(2)]).pad(INSET, 0.0).height(Len::Units(96.0)));
    let own = id(slot).at(id(title).0 as usize);
    kids.push(scroll(own, rich(text.trim()).pad(INSET, 0.0)).tall());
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
/// may have of a board with room for `w`.
fn table(p: &People, w: f32) -> (Vec<f32>, f32) {
    // names can end early, everything else cannot
    let name = |c: &Cell| match c {
        Cell::Name(s) => wide(s, 28.0),
        Cell::Press { name, .. } => wide(name, 28.0) + 42.0,
        _ => 0.0,
    };
    let fixed = |c: &Cell| if let Cell::Note(s) | Cell::Number(s) = c { Hand::Told.wide(s, 27.0) } else { 0.0 };
    let one = |(n, c): (usize, &Column)| {
        let most = |f: &dyn Fn(&Cell) -> f32| p.rows.iter().take(40).filter_map(|r| r.cells.get(n)).map(f).fold(0.0, f32::max) * 1.04 + 16.0;
        let least = c.least.max(Hand::Told.wide(&c.title, 27.0) * 1.04) + 16.0;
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

/// The least width of a table, of a board with room for `w`.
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
        // (since when another machine is known may end early: it has two lines, and brackets are long there)
        let short_name = |s: &str| match r.who {
            Who::House(_) => short(s, 28.0, most, 1),
            Who::Nobody => short(s, 28.0, most, 2),
            _ => short_name(s, 28.0, most),
        };
        for c in &mut r.cells {
            match c {
                Cell::Name(s) => *s = short_name(s).into(),
                Cell::Press { name, help, .. } if wide(name, 28.0) > most => {
                    if help.is_empty() {
                        *help = name.clone();
                    }
                    *name = short_name(name).into();
                }
                _ => {}
            }
        }
        r
    });
    skin::people(&People { id: p.id, columns: columns.collect(), rows: rows.collect() })
}

/// The button that opens a part that has no room: `behind:<slot>`. Its name
/// is taken from what is behind it, as much as it has room for.
pub fn door(slot: &str, b: &Body, (w, h): (f32, f32)) -> Node {
    let (s, name): (Sign, String) = match b {
        Body::Options(o) if slot == "filter" => (Sign::Gear, filters(o)),
        Body::Options(o) => {
            let first = o.iter().find_map(|e| e.value.chosen().map(|n| n.to_string()));
            (Sign::Gear, leading(o).or(first).or_else(|| o.first().map(|e| e.name.to_string())).unwrap_or_default())
        }
        // (what was said last tells more than that there is a chat)
        Body::Story { title, .. } => (Sign::Flag, wusel_ui::skin::said(b, 1).filter(|_| slot == "chat").map_or_else(|| title.to_string(), |t| t.replace('*', ""))),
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
    // (rather no sign than half a word)
    let bare = (word(&name, 28.0) - 0.4 * 28.0) * 1.06 > w - 116.0;
    let mut kids = if bare { Vec::new() } else { vec![sign(s, 28.0)] };
    if !name.is_empty() {
        let lines = if h < 76.0 { 1 } else { 2 };
        kids.push(label(&short(&name, 28.0, w - if bare { 78.0 } else { 116.0 }, lines)).lines(lines).wide());
    }
    kids.push(sign(Sign::Down, 22.0));
    press(id(&format!("behind:{slot}")), row(kids).gap(10.0)).plate(Plate::Button).wide().height(Len::Units(h))
}

#[cfg(test)]
mod tests {
    use super::{short_name, wide};

    #[test]
    fn a_long_name_keeps_what_stands_behind_it() {
        let all = "Queen Morgyn of the Rainy Isles (hard+, cheats)";
        assert_eq!(short_name(all, 28.0, 2000.0), all);
        let of = |w: f32| {
            let s = short_name(all, 28.0, w);
            assert!(wide(&s, 28.0) <= w * 1.02, "{s} in {w}");
            s
        };
        assert!(of(480.0).ends_with("… (hard+, cheats)"), "{}", of(480.0));
        assert!(of(280.0).ends_with("… (cheats)"), "{}", of(280.0));
        // (no room for both: better a name than none)
        assert!(of(150.0).starts_with("Que"), "{}", of(150.0));
        assert!(short_name("Queen Morgyn of the Rainy Isles", 28.0, 300.0).ends_with('…'));
    }
}
