// SPDX-License-Identifier: GPL-3.0-or-later

//! The pages before the main menu: putting the program on a computer, the games it finds, which of them is opened and how it
//! begins. They look the same whatever the menus look like, for no game is open yet: below the town with our name lies a dark
//! panel with lines at the left, and at its right what there is to say and the buttons. Everything has its place in a frame of
//! 1280 × 720, said here in its pixels; where there is no room for that frame (a phone, very large letters) the same things
//! stand in columns as wide as the screen.
//!
//! A page of the kind [`KIND`] has these slots, all of them optional: `rows` (Items: a line with its state in `note`, a tick for
//! `Sign::Check`, a word that warns for `Sign::Cross`; `Rank::Small` belongs to the line above it), `ways` (Items: buttons in the
//! line with the same `badge`; `note` stands before the first of them), `set` and `rules` (Options: lines to set something in),
//! `story`, `sure` (Options: what has to be confirmed, above the buttons) and `act` (Items: the one the page is about is a bar
//! while it has `progress`). [`Page::note`] stands at the right of the heading.

use crate::{
    choice::{self, NAME, SHAPE, TOWN},
    usual::{
        front::{Stage, acts, wide},
        held,
    },
};
use std::{rc::Rc, sync::LazyLock};
use wusel_input::action::Action;
use wusel_ui::{
    geom::Sides,
    node::*,
    page::*,
    screen::Room,
    skin,
    theme::{MEASURES, Plate, Role, Theme},
};

/// The kind of a page with lines and a column beside them.
pub const KIND: &str = "before";
/// A question over one of these pages, and a list of names.
pub const ASKING: &str = "asking";
pub const NAMES: &str = "names";

/// Whether a kind of page is arranged and coloured here.
pub fn is(kind: &str) -> bool {
    [KIND, ASKING, NAMES, choice::KIND, crate::pages::which_ground::KIND].contains(&kind)
}

pub fn theme() -> &'static Theme {
    static THEME: LazyLock<Theme> = LazyLock::new(|| {
        let mut t = Theme::default();
        // our own files belong to the program: a mistake shows in the tests
        for file in [MEASURES, include_str!("before.theme")] {
            if let Err(e) = t.read(file) {
                log::error!("the theme of the pages before the menu, {e}");
            }
        }
        t
    });
    &THEME
}

/// The frame is this large, and everything in it is said in its pixels.
const FRAME: (f32, f32) = (1280.0, 720.0);
/// So many units are one of its pixels where letters have exactly the size that is said here.
const LETTERS: f32 = 1.25;
/// No frame is smaller or larger, in units for a pixel.
const SCALE: (f32, f32) = (1.1, 1.6);
/// The panel, and its two columns: where they begin and how wide they are.
const PANEL: (f32, f32, f32, f32) = (16.0, 372.0, 1248.0, 332.0);
const LEFT: (f32, f32) = (41.0, 800.0);
const RIGHT: (f32, f32) = (861.0, 378.0);
/// A line and the way to the next one; where there are more than four of them, and the first line of each.
const ROWS: (f32, f32, f32) = (48.0, 60.0, 440.0);
const MANY: (f32, f32, f32) = (39.0, 43.0, 432.0);
/// Where the lines end, and the lower edge of the last button.
const ENDS: f32 = 692.0;
/// What is set in a line has this width.
const SET: f32 = 300.0;
/// How much what belongs to another line is moved in.
const IN: f32 = 46.0;

/// How large everything is here.
#[derive(Clone, Copy)]
pub(crate) struct Size {
    /// Units for a pixel of the frame.
    pub k: f32,
    /// What the sizes of letters are multiplied with.
    t: f32,
    /// Where the frame begins.
    x: f32,
    y: f32,
    /// There is room for the frame.
    pub framed: bool,
    finger: f32,
    /// No letters are smaller than this, in units: on a screen in the hands about two and a half millimetres.
    small: f32,
}

impl Size {
    /// `least`: how high the lowest thing is that a finger has to hit, in pixels of the frame.
    pub fn of(room: &Room, least: f32) -> Size {
        let k = (room.w / FRAME.0).min(room.h / FRAME.1).min(SCALE.1);
        // (a finger needs nine millimetres)
        let small = room.least.max(room.finger * 0.28);
        if k < SCALE.0 || room.finger > (least + 2.0) * k {
            return Size { k: LETTERS, t: 1.0, x: 0.0, y: 0.0, framed: false, finger: room.finger, small };
        }
        Size { k, t: k / LETTERS, x: ((room.w - FRAME.0 * k) / 2.0).floor(), y: ((room.h - FRAME.1 * k) * 0.6).floor(), framed: true, finger: room.finger, small }
    }

    pub fn px(&self, n: f32) -> f32 {
        (n * self.k).round()
    }

    pub fn put(&self, stage: &mut Stage, n: Node, x: f32, y: f32, w: f32, h: f32) {
        stage.put(n, self.x + self.px(x), self.y + self.px(y), self.px(w), self.px(h));
    }

    /// How high a button is.
    pub fn high(&self) -> f32 {
        if self.framed { self.px(ROWS.0) } else { self.finger.max(62.0) }
    }

    /// Letters of this part of their usual size: only in the frame, for a phone needs all of it.
    pub fn times(&self, n: Node, much: f32) -> Node {
        if self.framed { n.times(much * self.t) } else { n }
    }

    /// How large the words on something so wide inside are, and in how many lines they stand: a little smaller where they
    /// are long, and then in two.
    pub fn fits(&self, s: &str, much: f32, inside: f32) -> (f32, u16) {
        let usual = if self.framed { much * self.t } else { 1.0 };
        let least = (usual * 0.74).max(self.small / theme().texts[Role::Label as usize].size).min(usual);
        // (letters are drawn in whole pixels, in a small window up to that much wider)
        let fits = 0.97 * inside / wide(s, Role::Label, theme()).max(1.0);
        (usual.min(fits.max(least)), if fits < least { 2 } else { 1 })
    }

    pub fn fitting(&self, s: &str, much: f32, inside: f32) -> Node {
        let (times, lines) = self.fits(s, much, inside);
        label(s).times(times).lines(lines).centered()
    }

    /// A button, `w` units wide.
    pub fn button(&self, i: &Item, w: f32) -> Node {
        let mut kids: Vec<Node> = i.sign.filter(|_| i.rank == Rank::Main).map(|s| sign(s, 26.0 * self.t)).into_iter().collect();
        let taken = 28.0 + if kids.is_empty() { 0.0 } else { 40.0 };
        kids.push(self.fitting(&i.name, 0.95, w - taken));
        let n = press(i.id, row(kids).gap(12.0).align(Align::Center, Align::Center));
        let n = match (i.rank, i.sign) {
            (Rank::Main, Some(Sign::Cross)) => n.look("warn"),
            (Rank::Main, _) => n.plate(Plate::Main),
            _ => n.plate(Plate::Button),
        };
        acts(i, n).rim(Sides::of(14.0, 2.0)).width(Len::Units(w)).height(Len::Units(self.high()))
    }

    /// The button a page is about while the program works on that: it fills, and says what goes on.
    pub fn bar(&self, i: &Item, part: f32, w: f32) -> Node {
        let filled = space().look("filled").width(Len::Part(part.clamp(0.0, 1.0))).tall().anchor(0.0, 0.0);
        let says = column(vec![self.fitting(&i.name, 0.95, w - 28.0).wide()]).align(Align::Stretch, Align::Center).fill();
        stack(vec![filled, says]).look("bar").width(Len::Units(w)).height(Len::Units(self.high()))
    }
}

/// The town with our name as wide as the screen; it goes over into the ground at `until`, in units of the room.
pub(crate) fn town(room: &Room, until: f32) -> Node {
    let (w, h) = (room.screen.w, until - room.screen.y);
    let high = w * SHAPE;
    let part = match h < high {
        // (what is too much goes at the top, but never the name)
        true => {
            let cut = ((high - h) / high).min(NAME.0 - 0.04);
            picture(TOWN, 100.0, (1.0 - cut) * high).part(0.0, cut, 1.0, 1.0 - cut)
        }
        false => {
            let much = high / h;
            picture(TOWN, 100.0, h).part((1.0 - much) / 2.0, 0.0, much, 1.0)
        }
    };
    part.wide().bleed().anchor(0.0, 0.0)
}

pub(crate) fn back_button(page: &Page, size: &Size) -> Option<Node> {
    let word = page.back.as_ref()?;
    let n = press(BACK, row(vec![sign(Sign::Left, 30.0 * size.t)]).align(Align::Center, Align::Center)).plate(Plate::Button);
    Some(n.rim(Sides::default()).help(word).key(Action::Back).hint_over().width(Len::Units(if size.framed { size.px(62.0) } else { size.high().max(70.0) })).height(Len::Units(size.high())))
}

fn items<'a>(page: &'a Page, slot: &str) -> &'a [Item] {
    if let Some(Body::Items(l)) = page.part(slot) { &l.items } else { &[] }
}

/// What a line of a page is.
enum Line<'a> {
    Says(&'a Item),
    Sets(&'a Entry),
}

struct Lines<'a> {
    page: &'a Page,
    size: Size,
    /// Of a line, in units.
    w: f32,
    h: f32,
}

impl Lines<'_> {
    fn name(&self, s: &str) -> Node {
        self.size.times(label(s), 0.92).lines(1).brief().wide()
    }

    fn state(&self, s: &str) -> Node {
        self.size.times(note(s), 0.95).lines(1)
    }

    fn letters(&self) -> f32 {
        if self.size.framed { self.size.t } else { 1.0 }
    }

    /// The buttons of a line: those after the first one that has a `note` stand behind these words.
    fn buttons(&self, ways: &[&Item], words: bool) -> (Vec<Node>, f32) {
        let (t, mut kids, mut all) = (self.letters(), Vec::new(), 0.0);
        let mut said = "";
        for i in ways {
            if words && !i.note.is_empty() && *i.note != *said {
                said = &i.note;
                kids.push(self.state(said));
                all += wide(said, Role::Note, theme()) * 0.95 * t + 10.0;
            }
            let much = if self.size.framed { 0.86 * t } else { 1.0 };
            let w = (wide(&i.name, Role::Label, theme()) * much + 28.0).max(self.size.px(70.0));
            let n = press(i.id, row(vec![self.size.fitting(&i.name, 0.86, w - 20.0)]).align(Align::Center, Align::Center)).plate(Plate::Button);
            let help = if i.help.is_empty() { &i.note } else { &i.help };
            kids.push(held(i, n).help(help).rim(Sides::of(8.0, 0.0)).width(Len::Units(w)).height(Len::Units(self.h)));
            all += w + 10.0;
        }
        (kids, all)
    }

    /// A line that says how it is with something.
    fn says(&self, i: &Item) -> Node {
        let ways: Vec<&Item> = items(self.page, "ways").iter().filter(|w| !i.badge.is_empty() && w.badge == i.badge).collect();
        let t = self.letters();
        let moved = if i.rank == Rank::Small { self.size.px(IN) } else { 0.0 };
        let inside = self.w - moved - 2.0 * self.size.px(18.0);
        let mut first = vec![self.name(&i.name)];
        let state = || match i.sign {
            Some(Sign::Cross) => self.state(&i.note).tone(Tone::Warn),
            _ => self.state(&i.note),
        };
        let ticked = i.sign == Some(Sign::Check);
        let named = wide(&i.name, Role::Label, theme()) * 0.92 * t + 14.0;
        let said = if i.note.is_empty() { 0.0 } else { wide(&i.note, Role::Note, theme()) * 0.95 * t + 14.0 };
        // (where not everything has room the words before the shops go first, then the state: the buttons say it, too)
        let (with, without) = (self.buttons(&ways, true), self.buttons(&ways, false));
        let mut below = None;
        match () {
            _ if ways.is_empty() => first.extend((!i.note.is_empty()).then(state)),
            _ if named + said + with.1 <= inside => first.extend([state()].into_iter().chain(with.0)),
            _ if named + said + without.1 <= inside => first.extend([state()].into_iter().chain(without.0)),
            _ if self.size.framed => first.extend(without.0),
            _ => {
                first.push(state());
                below = Some(turning(if with.1 <= inside { with.0 } else { without.0 }).gap(10.0).wide());
            }
        }
        if ticked {
            first.push(sign(Sign::Check, self.size.px(24.0)).tone(Tone::Good));
        }
        let right = if ways.is_empty() || below.is_some() { self.size.px(if ticked { 16.0 } else { 18.0 }) } else { 0.0 };
        let line = row(first).gap(10.0).align(Align::Center, Align::Start).wide().height(Len::Units(self.h));
        let n = match below {
            Some(b) => column(vec![line, b]).gap(4.0).rim(Sides { left: self.size.px(18.0), top: 0.0, right, bottom: 10.0 }),
            None => line.rim(Sides { left: self.size.px(18.0), top: 0.0, right, bottom: 0.0 }),
        };
        let n = n.look("line").help(&i.help).wide();
        if moved == 0.0 {
            return n;
        }
        // (a thin line leads here from the one it belongs to)
        let thin = (1.5 * self.size.k).round().max(1.0);
        let down = space().look("thin-line").width(Len::Units(thin)).height(Len::Units(self.h / 2.0)).anchor(0.5, 0.0);
        let along = space().look("thin-line").width(Len::Units(moved / 2.0)).height(Len::Units(thin)).anchor(1.0, 0.5);
        row(vec![stack(vec![down, along]).width(Len::Units(moved)).height(Len::Units(self.h)), n]).gap(0.0).align(Align::Start, Align::Start).wide()
    }

    /// A line in which something is set: what can be changed stands at its right end, in all lines at the same place.
    fn sets(&self, e: &Entry) -> Node {
        if let Value::Head = e.value {
            return skin::entry_alone(e);
        }
        let set = if self.size.framed { self.size.px(SET) } else { (self.w * 0.45).min(470.0) };
        let (high, wide_set) = (Len::Units(self.h), Len::Units(set));
        let mut kids = vec![self.name(&e.name)];
        kids.extend(e.mark.as_ref().map(|(s, word)| skin::mark(*s, word)));
        if !e.note.is_empty() {
            kids.push(self.state(&e.note).brief());
        }
        let holds = !matches!(e.value, Value::Press(_));
        kids.push(match &e.value {
            Value::Press(says) => {
                let words = self.size.fitting(says, 0.92, set - 28.0);
                press(e.id, row(vec![words]).align(Align::Center, Align::Center)).plate(Plate::Button).rim(Sides::of(14.0, 0.0)).off(e.off).help(&e.help).width(wide_set).height(high)
            }
            Value::Switch(_) => row(vec![space().height(Len::Fit).wide(), skin::control_of(e)]).align(Align::Center, Align::Start).plate(Plate::Field).rim(Sides::of(14.0, 0.0)).width(wide_set).height(high),
            _ => skin::control_of(e).width(wide_set).height(high),
        });
        let n = row(kids).gap(10.0).align(Align::Center, Align::Start).look("line");
        let n = n.rim(Sides { left: self.size.px(18.0), top: 0.0, right: 0.0, bottom: 0.0 }).height(high).wide().off(e.off);
        if holds { Node { holds: true, ..n }.help(&e.help) } else { n }
    }

    fn all(&self, lines: &[Line], gap: f32) -> Node {
        let one = |l: &Line| match l {
            Line::Says(i) => self.says(i),
            Line::Sets(e) => self.sets(e),
        };
        column(lines.iter().map(one).collect()).gap(gap).wide()
    }
}

/// All lines of a page, in the order of its slots.
fn lines(page: &Page) -> Vec<Line<'_>> {
    let mut all = Vec::new();
    for p in &page.parts {
        match (&p.body, p.slot) {
            (Body::Items(l), "rows") => all.extend(l.items.iter().map(Line::Says)),
            (Body::Options(o), "set" | "rules") => all.extend(o.iter().map(Line::Sets)),
            _ => {}
        }
    }
    all
}

/// The column beside the lines: what there is to say, what has to be confirmed, and the buttons at its lower end.
fn beside(page: &Page, size: &Size, w: f32, says: bool) -> Node {
    let mut kids = Vec::new();
    if says {
        kids.push(story(page, size).unwrap_or_else(space));
    }
    if let Some(Body::Options(all)) = page.part("sure") {
        for e in all.iter() {
            let high = size.high();
            let name = label(&e.name).times((((w - 130.0) / wide(&e.name, Role::Label, theme()).max(1.0)).max(0.62)).min(if size.framed { 0.92 * size.t } else { 1.0 }));
            let n = row(vec![name.lines(1).wide(), skin::control_of(e)]).gap(8.0).align(Align::Center, Align::Start).plate(Plate::Field);
            kids.push(Node { holds: true, ..n }.rim(Sides::of(14.0, 0.0)).height(Len::Units(high)).wide().off(e.off).help(&e.help));
        }
    }
    let (main, small): (Vec<&Item>, Vec<&Item>) = items(page, "act").iter().partition(|i| i.rank == Rank::Main);
    // (two beside each other where their names have room there)
    let half = (w - 10.0) / 2.0;
    let pairs = small.len() > 1 && small.iter().all(|i| wide(&i.name, Role::Label, theme()) * if size.framed { 0.72 * size.t } else { 0.8 } <= half - 28.0);
    // (where something has to be confirmed there is little room for what there is to say: both buttons in one line)
    let (first, last) = match (&small[..], &main[..]) {
        ([a], [b]) if page.part("sure").is_some() && b.progress.is_none() => {
            let w_of = |i: &Item| wide(&i.name, Role::Label, theme()) * if size.framed { 0.95 * size.t } else { 1.0 } + 32.0;
            let (x, y) = (w_of(a).max(size.px(100.0)), w_of(b));
            if x + y + 10.0 <= w { (Some((*a, x)), Some((*b, w - x - 10.0))) } else { (None, None) }
        }
        _ => (None, None),
    };
    if let (Some((a, x)), Some((b, y))) = (first, last) {
        kids.push(row(vec![size.button(a, x), size.button(b, y)]).gap(10.0));
        return column(kids).gap(if size.framed { size.px(10.0) } else { 10.0 }).width(Len::Units(w));
    }
    match pairs {
        true => small.chunks(2).for_each(|two| {
            let each = if two.len() == 2 { half } else { w };
            kids.push(row(two.iter().map(|i| size.button(i, each)).collect()).gap(10.0));
        }),
        false => kids.extend(small.iter().map(|i| size.button(i, w))),
    }
    for i in main {
        kids.push(match i.progress {
            Some(part) => size.bar(i, part, w),
            None => size.button(i, w),
        });
    }
    column(kids).gap(if size.framed { size.px(10.0) } else { 10.0 }).width(Len::Units(w))
}

/// What there is to say: as much of it as has room, and the rest moves.
fn story(page: &Page, size: &Size) -> Option<Node> {
    let Some(Body::Story { title, text, .. }) = page.part("story") else { return None };
    let mut kids = Vec::new();
    if !title.is_empty() && *title != page.title {
        kids.push(size.times(head(title), 0.74).lines(2));
    }
    // (a whole empty line between two paragraphs is more than there is room for)
    kids.extend(text.split("\n\n").map(|s| size.times(rich(s), 0.8)));
    Some(scroll(page.id.at(5), column(kids).gap(size.px(8.0)).wide()).least(0.0, 60.0))
}

/// The heading: the way back if there is one, the name of the page, and how far this is.
fn heading(page: &Page, size: &Size) -> Node {
    let mut kids: Vec<Node> = back_button(page, size).into_iter().collect();
    kids.push(size.times(title(&page.title), 0.79).lines(if size.framed { 1 } else { 2 }).wide());
    if !page.note.is_empty() {
        kids.push(size.times(note(&page.note), 0.95).lines(1));
    }
    row(kids).gap(14.0).align(Align::Center, Align::Start).wide()
}

/// A page of the kind [`KIND`].
pub(crate) fn arrange(page: &Page, room: &Room) -> Node {
    let all = lines(page);
    let size = Size::of(room, ROWS.0);
    if !size.framed {
        return in_columns(page, room, &size, &all);
    }
    let many = all.len() > 4;
    let (h, step, y) = if many { MANY } else { ROWS };
    // (a finger needs more than the many have)
    let h = if many && room.finger > (h + 1.0) * size.k { ROWS.0 } else { h };
    let lines = Lines { page, size, w: size.px(LEFT.1), h: size.px(h) };
    let left = lines.all(&all, size.px(step.max(h + 4.0) - h));
    let fits = all.len() as f32 * step.max(h + 4.0) <= ENDS + 4.0 - y;
    let mut stage = Stage::new(room);
    let (x, y0, w, high) = PANEL;
    let mut put = |n: Node, x: f32, y: f32, w: f32, h: f32| size.put(&mut stage, n, x, y, w, h);
    put(space().plate(Plate::Panel), x, y0, w, high);
    put(heading(page, &size), if page.back.is_some() { 41.0 } else { 48.0 }, 382.0, if page.back.is_some() { 800.0 } else { 793.0 }, 48.0);
    let left = if fits { column(vec![left]).align(Align::Stretch, Align::Start) } else { column(vec![scroll(page.id.at(2), left)]) };
    put(left, LEFT.0, y, LEFT.1, ENDS - y);
    put(beside(page, &size, size.px(RIGHT.1), true).tall(), RIGHT.0, 392.0, RIGHT.1, 688.0 - 392.0);
    stack(vec![town(room, size.y + size.px(458.0)), stage.done()]).fill()
}

/// The same where the frame has no room: beside each other on a screen that is wide, else below each other.
fn in_columns(page: &Page, room: &Room, size: &Size, all: &[Line]) -> Node {
    let edge = if room.h < 700.0 || room.w < 1000.0 { 16.0 } else { 30.0 };
    let (w, high) = (room.w - 2.0 * edge, size.high());
    let gap = if room.h < 700.0 { 8.0 } else { 12.0 };
    let make = |w: f32| Lines { page, size: *size, w, h: high }.all(all, 6.0);
    let mut kids = vec![heading(page, size)];
    if room.w > room.h && w >= 980.0 {
        let right = (w * 0.36).clamp(360.0, 600.0);
        let left = scroll(page.id.at(2), make(w - right - 24.0));
        kids.push(row(vec![left.wide().tall(), beside(page, size, right, true).tall()]).gap(24.0).align(Align::Start, Align::Stretch).fill());
    } else {
        // (what there is to say moves together with the lines)
        let says = match page.part("story") {
            Some(Body::Story { title, text, .. }) => {
                let name = (!title.is_empty() && *title != page.title).then(|| head(title).lines(2));
                name.into_iter().chain(text.split("\n\n").map(rich)).collect()
            }
            _ => Vec::new(),
        };
        kids.push(scroll(page.id.at(2), column(says.into_iter().chain([make(w)]).collect()).gap(gap).wide()));
        kids.push(beside(page, size, w, false));
    }
    column(kids).gap(gap).pad(edge, edge * 0.7).fill()
}

/// A page that arranges itself, below the same heading: in the frame that stands where the lines of the others have their town.
pub(crate) fn settling(page: &Page, room: &Room) -> Option<Node> {
    let Some(Body::Own(own)) = page.part("people") else { return None };
    let size = Size::of(room, ROWS.0);
    if !size.framed {
        let edge = if room.h < 700.0 || room.w < 1000.0 { 16.0 } else { 30.0 };
        let gap = if room.h < 700.0 { 8.0 } else { 12.0 };
        let top = heading(page, &size);
        let taken = 1.4 * edge + gap + size.high().max(80.0);
        let inside = Room { w: room.w - 2.0 * edge, h: room.h - taken, ..room.clone() };
        return Some(column(vec![top.height(Len::Units(size.high().max(80.0))), own(&inside)]).gap(gap).pad(edge, edge * 0.7).fill());
    }
    let mut stage = Stage::new(room);
    if let Some(b) = back_button(page, &size) {
        size.put(&mut stage, b, 41.0, 31.0, 62.0, 48.0);
    }
    let name = column(vec![size.times(title(&page.title), 0.79).lines(1).wide()]).align(Align::Stretch, Align::Center);
    size.put(&mut stage, name, 117.0, 31.0, 900.0, 48.0);
    if !page.note.is_empty() {
        let says = column(vec![size.times(note(&page.note), 0.95).lines(1).right().wide()]).align(Align::Stretch, Align::Center);
        size.put(&mut stage, says, 1039.0, 31.0, 200.0, 48.0);
    }
    Some(stack(vec![stage.done(), own(room)]).fill())
}

/// A question: its heading, its words, and the buttons beside each other, the harmless one at the left.
pub(crate) fn ask(page: &Page, room: &Room) -> Node {
    let size = Size::of(room, ROWS.0);
    let w = if size.framed { size.px(if page.is_long() { 760.0 } else { 620.0 }) } else { (room.w - 90.0).min(820.0) };
    // (the sheet has an edge, and the buttons stand inside it)
    let sheet = theme().look(Plate::Sheet);
    let inside = w - 2.0 * sheet.pad_x;
    let all = items(page, "act");
    let each = (inside - 10.0 * (all.len().max(1) - 1) as f32) / all.len().max(1) as f32;
    let beside = all.iter().all(|i| wide(&i.name, Role::Label, theme()) * 0.74 * if size.framed { 0.95 * size.t } else { 1.0 } <= each - 28.0);
    let buttons = if beside { size.high() } else { all.len() as f32 * (size.high() + 8.0) };
    let field_h = if page.part("text").is_some() { size.high() + 16.0 } else { 0.0 };
    let mut kids = Vec::new();
    if let Some(Body::Story { title, text, .. }) = page.part("story") {
        kids.push(size.times(head(title), 0.86).lines(3).wide());
        let heads = (wide(title, Role::Head, theme()) * if size.framed { 0.86 * size.t } else { 1.0 } / inside).ceil().clamp(1.0, 3.0) * 42.0 * size.t;
        let left = room.h - 2.0 * sheet.pad_y - 60.0 - buttons - field_h - heads;
        kids.push(scroll(page.id.at(5), size.times(rich(text), 0.84)).height(Len::Fit).most(0.0, left.clamp(70.0, room.h * 0.62)));
    }
    if let Some(Body::Search { id, text, hint }) = page.part("text") {
        kids.push(field(text, hint, 300).id(*id).height(Len::Units(size.high())).wide());
    }
    let small = |i: &Item| if i.rank == Rank::Main { Item { sign: i.sign.filter(|s| *s == Sign::Cross), ..i.clone() } } else { i.clone() };
    kids.push(match beside {
        true => row(all.iter().map(|i| size.button(&small(i), each)).collect()).gap(10.0),
        false => column(all.iter().rev().map(|i| size.button(&small(i), inside)).collect()).gap(8.0),
    });
    column(kids).gap(16.0).width(Len::Units(w))
}

// ---- which game ----

/// The tiles: where they stand, how large each is, and from one to the next.
const TILES: (f32, f32, f32, f32, f32) = (41.0, 384.0, 286.0, 232.0, 304.0);

/// A game that is here: its name as it writes it itself, and a frame round the one that was played last.
fn here(i: &Item, last: bool, size: &Size, (w, h): (f32, f32)) -> Node {
    let logo = match i.pic {
        Some(p) => picture(p, w * 0.84, h * 0.62).fitted(Fit::Whole),
        None => title(&i.name).lines(2).centered().width(Len::Units(w * 0.9)),
    };
    let mut kids = vec![column(vec![logo]).align(Align::Center, Align::Center).fill()];
    if !i.note.is_empty() {
        let says = size.times(note(&i.note), 0.9).lines(1).centered().wide();
        kids.push(column(vec![says]).align(Align::Stretch, Align::End).fill().pad(0.0, h * 0.045));
    }
    let n = acts(i, press(i.id, stack(kids)));
    let of = match &*i.badge {
        "I" => "tile-s1",
        "II" => "tile-s2",
        "III" => "tile-s3",
        "IV" => "tile-s4",
        _ => "tile-wl",
    };
    n.look(if last { of } else { "tile" })
}

/// One that is not: how to get it.
fn missing(i: &Item, ways: &[&Item], size: &Size, (w, h): (f32, f32)) -> Node {
    let pad = size.px(18.0).min(w * 0.06);
    // (whole pixels may be a little more, and then the tiles had no room beside each other)
    let inside = w - 2.0 * pad - 3.0;
    let (shops, other): (Vec<&Item>, Vec<&Item>) = ways.iter().copied().partition(|x| !x.note.is_empty());
    let mut kids = vec![
        size.times(title(&i.name), 0.65).lines(1).brief().centered().wide(),
        size.times(note(&i.note), 0.95).lines(1).centered().wide(),
        space().wide(),
    ];
    kids.extend(other.iter().map(|x| size.button(x, inside)));
    if let Some(first) = shops.first() {
        kids.push(size.times(note(&first.note), 0.9).lines(1).centered().wide());
        let each = (inside - 10.0 * (shops.len() - 1) as f32) / shops.len() as f32;
        // (the words before them say what they do)
        kids.push(row(shops.iter().map(|x| size.button(x, each)).collect()).gap(10.0));
    }
    column(kids).gap(if size.framed { size.px(3.0) } else { 5.0 }).align(Align::Center, Align::Start).plate(Plate::Panel).rim(Sides::of(pad, (h * 0.05).min(14.0))).id(i.id)
}

/// How high the tile of one that is not here has to be where there is no frame.
fn needs(size: &Size) -> f32 {
    2.0 * size.high() + 56.0 + 2.0 * 34.0 + 6.0 * 5.0 + 28.0
}

/// The page `games`.
pub(crate) fn games(page: &Page, room: &Room) -> Node {
    let size = Size::of(room, ROWS.0);
    let (all, ways) = (items(page, "main"), items(page, "shops"));
    let chosen = if let Some(Body::Items(l)) = page.part("main") { l.chosen } else { None };
    let (more, news) = (items(page, "more"), items(page, "news"));
    let n = all.len().max(1);
    let lacks = |i: &Item| i.sign == Some(Sign::Lock);
    let tile = |(at, i): (usize, &Item), w: f32, h: f32| {
        let of: Vec<&Item> = ways.iter().filter(|x| x.badge == i.badge).collect();
        if lacks(i) { missing(i, &of, &size, (w, h)) } else { here(i, chosen == Some(at), &size, (w, h)) }
    };
    let said = |i: &Item| wide(&i.name, Role::Note, theme()) * if size.framed { 0.82 * size.t } else { 1.0 } + 30.0;
    let quiet = |i: &Item| {
        // (which version this is can be read, and leads to what is new in it)
        let n = press(i.id, row(vec![size.times(note(&i.name), 0.82).lines(1)]).align(Align::Center, Align::End));
        acts(i, n).look(if i.rank == Rank::Main { "small" } else { "version" })
    };
    let has_town = choice::has_town(page);
    if size.framed {
        let mut stage = Stage::new(room);
        let (x, y, w, h, step) = TILES;
        // (more than four share the same place)
        let (w, step) = if n > 4 { let s = (1198.0 + 18.0) / n as f32; (s - 18.0, s) } else { (w, step) };
        let from = x + (1198.0 - (n as f32 * step - 18.0)).max(0.0) / 2.0;
        if let Some(b) = back_button(page, &size) {
            size.put(&mut stage, b, 41.0, 31.0, 62.0, 48.0);
        }
        if !has_town {
            size.put(&mut stage, column(vec![title(&page.title).lines(2).centered().wide()]).align(Align::Stretch, Align::Center), 140.0, 190.0, 1000.0, 130.0);
        }
        for (at, i) in all.iter().enumerate() {
            size.put(&mut stage, tile((at, i), size.px(w), size.px(h)), from + at as f32 * step, y, w, h);
        }
        // (a long name gets more room if the others leave it)
        let needs = |i: &Item, most: f32| ((wide(&i.name, Role::Label, theme()) * 0.95 * size.t + 32.0) / size.k).clamp(225.0, most);
        let beside = news.iter().map(|i| (said(i) + 14.0) / size.k).sum::<f32>();
        let fits = |most: &f32| more.iter().map(|i| needs(i, *most) + 10.0).sum::<f32>() + beside <= 1198.0;
        let most = [520.0, 340.0].into_iter().find(fits).unwrap_or(225.0);
        let mut taken = 41.0;
        for i in more {
            let w = needs(i, most);
            size.put(&mut stage, size.button(i, size.px(w)), taken, 640.0, w, 48.0);
            taken += w + 10.0;
        }
        let right = row([space().height(Len::Fit).wide()].into_iter().chain(news.iter().map(quiet)).collect()).gap(14.0).align(Align::Center, Align::End);
        size.put(&mut stage, right, taken, 640.0, 1239.0 - taken, 48.0);
        let town = has_town.then(|| town(room, size.y + size.px(458.0)));
        return stack(town.into_iter().chain([stage.done()]).collect()).fill();
    }
    let edge = if room.w < 1000.0 || room.h < 780.0 { 16.0 } else { 30.0 };
    let (w, gap) = (room.w - 2.0 * edge, 14.0);
    let columns = match ((w + gap) / (280.0 + gap)).floor() as usize {
        c if c >= n => n,
        c => c.clamp(1, 2),
    };
    let each = (w + gap) / columns as f32 - gap;
    let lowest = if all.iter().any(lacks) { needs(&size) } else { 150.0 };
    // the buttons beside each other, and the news behind them if there is room, else below: each line is counted, for the tiles
    // have what is left
    let per = (((w + gap) / (210.0 + gap)).floor() as usize).clamp(1, more.len().max(1));
    let wide_button = ((w + gap) / per as f32 - gap).min(330.0);
    // (two lines of the smallest letters there are have room in them)
    let high = size.high().max(2.4 * size.small + 4.0);
    let wide_one = |i: &Item| size.button(i, wide_button).height(Len::Units(high));
    let mut bar: Vec<Vec<Node>> = more.chunks(per).map(|l| l.iter().map(wide_one).collect()).collect();
    let mut free = w - bar.last().map_or(w, |l| l.len() as f32 * (wide_button + gap));
    for i in news {
        if said(i) > free {
            bar.push(Vec::new());
            free = w;
        }
        free -= said(i) + gap;
        bar.last_mut().expect("a line").push(quiet(i));
    }
    let bar_h = bar.len() as f32 * (high + gap);
    let bar: Vec<Node> = bar.into_iter().map(|l| row(l).gap(gap).align(Align::Center, Align::Start).height(Len::Units(high)).wide()).collect();
    let lines = n.div_ceil(columns) as f32;
    let tiles_h = lines * (lowest + gap) - gap;
    // (the town has what is left, but never less than the name needs)
    let name = room.screen.w * SHAPE * (NAME.1 - NAME.0);
    let left = room.h - tiles_h - bar_h - gap - 1.4 * edge - 4.0;
    let shown = if has_town && left > name { left.min(room.screen.w * SHAPE * 0.8) } else { 0.0 };
    let mut layers: Vec<Node> = (shown > 0.0).then(|| town(room, shown * 1.25)).into_iter().collect();
    let mut kids = Vec::new();
    match shown > 0.0 {
        true => kids.push(column(back_button(page, &size).into_iter().collect()).align(Align::Start, Align::Start).height(Len::Units(shown)).wide()),
        false => kids.push(heading(page, &size)),
    }
    let tiles = |h: f32| {
        let one = |(at, i): (usize, &Item)| tile((at, i), each, h).wide().height(Len::Units(h));
        let list = if let Some(Body::Items(l)) = page.part("main") { l.id } else { Id::NONE };
        grid(100.0, columns, all.iter().enumerate().map(one).collect()).gap(gap).id(list).wide()
    };
    kids.push(match shown > 0.0 {
        true => column(vec![tiles(lowest.max(((left - shown) / lines + lowest).min(each * 0.8)))]).align(Align::Stretch, Align::Center).fill(),
        false => scroll(page.id.at(1), tiles(lowest)),
    });
    kids.extend(bar);
    layers.push(column(kids).gap(gap).pad(edge, edge * 0.7).fill());
    stack(layers).fill()
}

/// What a control from 0 to 100 with its button is made of: silence at the left, the number at the right.
pub(crate) fn volume(e: &Entry, quiet: &Item, size: &Size, w: f32) -> Node {
    let Value::Slider { v, from, to, step, unit } = &e.value else { return skin::control_of(e) };
    let off = *v <= *from;
    let mute = press(quiet.id, row(vec![sign(if off { Sign::Cross } else { Sign::Play }, 20.0 * size.t)]).align(Align::Center, Align::Center)).plate(Plate::Quiet);
    let high = size.high();
    let says: Rc<str> = if off { quiet.note.clone() } else { format!("{v:.0}{unit}").into() };
    // (the longest of what can stand there has room)
    let words = (wide(&quiet.note, Role::Label, theme()) * if size.framed { 0.9 * size.t } else { 1.0 }).max(size.px(62.0)).min(w * 0.34);
    let kids = vec![
        mute.rim(Sides::default()).help(&quiet.name).width(Len::Units(high)).height(Len::Units(high)),
        slider(*v, *from, *to, *step).id(e.id).help(&e.help).wide(),
        size.times(label(&says), 0.9).lines(1).right().width(Len::Units(words)),
    ];
    row(kids).gap(8.0).align(Align::Center, Align::Start).plate(Plate::Field).rim(Sides { left: 2.0, top: 0.0, right: 14.0, bottom: 0.0 }).width(Len::Units(w)).height(Len::Units(high))
}
