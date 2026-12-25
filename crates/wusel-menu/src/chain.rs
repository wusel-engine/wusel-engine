// SPDX-License-Identifier: GPL-3.0-or-later

//! What the page `chains` looks like inside: houses as cards from left to right, with what each
//! hands to the next one between them, and all about one of them beside it. Which skin is worn
//! does not matter: it is made of the parts of the toolkit.

use std::rc::Rc;
use wusel_ui::{
    draw::Pic,
    geom::Sides,
    node::*,
    screen::Room,
    theme::{Plate, Role},
};

/// The part of the page that says all about one thing: whoever chooses something while this
/// cannot be seen needs it as a sheet.
pub(crate) const TALE: Id = id("chains-tale");

/// Something as a small picture.
#[derive(Clone, Default)]
pub(crate) struct Mini {
    pub pic: Option<Pic>,
    /// Where nobody has a picture of it.
    pub sign: Option<Sign>,
    pub name: Rc<str>,
    pub count: u32,
    /// People and houses need more room than goods to be known.
    pub tall: bool,
}

impl Mini {
    /// It and about how wide it is; `high`: a good's picture.
    fn node(&self, high: f32) -> (Node, f32) {
        let high = if self.tall { high * 1.4 } else { high };
        let (shown, w) = match (self.pic, self.sign) {
            // (what is seen stands in the middle of the picture)
            (Some(p), _) => (picture(p, high * 1.15, high), high * 1.15),
            (None, Some(s)) => (sign(s, high * 0.8), high * 0.8),
            (None, None) => (note(&self.name), self.name.chars().count() as f32 * 13.0),
        };
        if self.count < 2 {
            return (shown, w);
        }
        (row(vec![label(&format!("{}×", self.count)).role(Role::Note), shown]).gap(1.0).align(Align::Start, Align::Center), w + 33.0)
    }
}

/// All of it, in the shape pictures of things have.
fn whole(p: Pic, w: f32) -> Node {
    let mut n = picture(p, w, w / 1.5);
    if let Kind::Picture { fit, .. } = &mut n.kind {
        *fit = Fit::Whole;
    }
    n
}

/// A house in a chain.
#[derive(Clone, Default)]
pub(crate) struct Card {
    pub id: Id,
    /// What the page knows it by.
    pub of: Rc<str>,
    pub pic: Option<Pic>,
    pub name: Rc<str>,
    /// Its recipe in words.
    pub help: Rc<str>,
    /// Each with whatever does as well.
    pub needs: Vec<Vec<Mini>>,
    pub makes: Vec<Mini>,
    /// It has been shown before.
    pub short: bool,
    pub chosen: bool,
}

/// What a house hands to the next one.
#[derive(Clone, Default)]
pub(crate) struct Hand {
    pub id: Id,
    pub what: Mini,
    pub chosen: bool,
}

#[derive(Clone, Default)]
pub(crate) struct Cell {
    pub card: Card,
    pub hand: Option<Hand>,
}

#[derive(Default)]
pub(crate) struct Section {
    pub title: Rc<str>,
    /// Each begins at the left.
    pub strands: Vec<Vec<Cell>>,
    /// Those that neither get anything from others here nor give them anything.
    pub alone: Vec<Card>,
}

/// Things beside each other, as many as have room in `w`: the others are in the tale.
fn few(all: Vec<(Node, f32)>, w: f32) -> (Vec<Node>, f32) {
    let whole: f32 = all.iter().map(|n| n.1 + GAP).sum();
    if whole <= w {
        return (all.into_iter().map(|n| n.0).collect(), whole);
    }
    let mut taken = 20.0;
    let fits = |n: &(Node, f32)| {
        taken += n.1 + GAP;
        taken <= w
    };
    let mut some: Vec<Node> = all.into_iter().take_while(fits).map(|n| n.0).collect();
    some.push(note("…"));
    (some, w)
}

/// "coal bread / fish → 2× iron", in a card of this width.
fn recipe(c: &Card, w: f32) -> Node {
    let mut needs = Vec::new();
    for any in &c.needs {
        for (i, m) in any.iter().enumerate() {
            needs.extend((i > 0).then(|| (note("/"), 9.0)));
            needs.push(m.node(THING));
        }
    }
    let mut makes = Vec::new();
    if !c.makes.is_empty() {
        makes.push((sign(Sign::Right, 20.0).tone(Tone::Accent), 20.0));
        makes.extend(c.makes.iter().map(|m| m.node(THING)));
    }
    let line = |all: Vec<Node>| row(all).gap(GAP).align(Align::Center, Align::Center);
    let ((mut needs, a), (makes, b)) = (few(needs, w), few(makes, w));
    if a + b <= w || needs.is_empty() || makes.is_empty() {
        needs.extend(makes);
        return line(needs);
    }
    column(vec![line(needs), line(makes)]).gap(2.0)
}

/// Between words and the frame of the board they stand on: not every skin leaves room there.
const EDGE: f32 = 10.0;

/// Height of a thing on a card, and what is between two.
const THING: f32 = 34.0;
const GAP: f32 = 4.0;

/// `w`: at least so wide.
fn card(c: &Card, w: f32, high: f32) -> Node {
    let mut kids = Vec::new();
    if let Some(p) = c.pic {
        let high = if c.short { high * 0.7 } else { high };
        kids.push(whole(p, high * 1.5).height(Len::Units(high)).wide());
    }
    let name = note(&c.name).lines(2).centered();
    kids.push(if c.short { name } else { name.tone(Tone::Ink) });
    if !(c.needs.is_empty() && c.makes.is_empty()) {
        kids.push(recipe(c, w - 32.0));
    }
    let n = column(kids).gap(4.0).align(Align::Stretch, Align::Center);
    press(c.id, n).plate(if c.short { Plate::Quiet } else { Plate::Card }).chosen(c.chosen).help(&c.help)
}

fn hand(h: &Hand, w: f32) -> Node {
    let n = column(vec![h.what.node(40.0).0, sign(Sign::Right, 28.0).tone(Tone::Accent)]).gap(2.0).align(Align::Center, Align::Center);
    // so narrow that the room some plates leave at their ends would cut the picture
    press(h.id, n).plate(Plate::Quiet).rim(Sides::of(6.0, 6.0)).chosen(h.chosen).help(&h.what.name).width(Len::Units(w))
}

/// About how wide the longest word is, in the letters of notes.
fn longest(name: &str) -> f32 {
    let one = |c: char| if c >= '\u{2e80}' { 25.0 } else { 13.0 };
    // (Chinese goes on below after any letter)
    let word = |w: &str| w.chars().map(one).sum::<f32>().min(if w.chars().any(|c| c >= '\u{2e80}') { 100.0 } else { f32::MAX });
    name.split([' ', '-']).map(word).fold(0.0, f32::max)
}

/// Chains below each other, each of its strands from left to right and on below where the screen
/// ends.
pub(crate) fn sections(id: Id, all: &[Section], room: &Room) -> Node {
    let high = if room.h < 700.0 { 70.0 } else { 90.0 };
    // between two houses
    let w = 62.0f32.max(room.finger);
    let cards = || all.iter().flat_map(|s| s.strands.iter().flatten().map(|c| &c.card).chain(&s.alone));
    let least = (cards().map(|c| longest(&c.name)).fold(0.0, f32::max) + 34.0).clamp(150.0, 236.0);
    let cell = |c: &Cell| {
        let beside = c.hand.as_ref().map_or_else(|| space().width(Len::Units(w)).height(Len::Units(1.0)), |h| hand(h, w));
        row(vec![card(&c.card, least, high).wide(), beside]).gap(4.0).align(Align::Stretch, Align::Start)
    };
    let mut kids = Vec::new();
    for s in all {
        let strands = s.strands.iter().map(|s| even_grid(least + w + 4.0, 12, s.iter().map(cell).collect()).gap(10.0));
        let mut lines: Vec<Node> = strands.collect();
        if !s.alone.is_empty() {
            lines.push(even_grid(least, 12, s.alone.iter().map(|c| card(c, least, high)).collect()).gap(10.0));
        }
        kids.push(column(vec![head(&s.title), column(lines).gap(14.0)]).gap(8.0));
    }
    scroll(id, column(kids).gap(26.0).pad(EDGE, 0.0))
}

/// A line that leads to a house or a good.
#[derive(Clone, Default)]
pub(crate) struct Line {
    /// None: only to read.
    pub id: Id,
    pub what: Mini,
    /// Instead of its name.
    pub text: Rc<str>,
    pub note: Rc<str>,
}

/// A piece of a tale.
pub(crate) enum Bit {
    Head(Rc<str>),
    Text(Rc<str>),
    Lines(Vec<Line>),
    /// What goes in and what comes out.
    Work { from: Vec<Line>, to: Vec<Line>, note: Rc<str> },
}

/// All about one thing.
#[derive(Default)]
pub(crate) struct Tale {
    pub pic: Option<Pic>,
    pub sign: Option<Sign>,
    pub name: Rc<str>,
    pub note: Rc<str>,
    pub bits: Vec<Bit>,
}

impl Tale {
    /// The first line that leads on.
    pub fn first(&self) -> Option<Id> {
        let lines = |b: &Bit| match b {
            Bit::Lines(all) => all.iter().map(|l| l.id).collect(),
            Bit::Work { from, to, .. } => from.iter().chain(to).map(|l| l.id).collect(),
            _ => Vec::new(),
        };
        self.bits.iter().flat_map(lines).find(|i| !i.is_none())
    }
}

/// `w`: of the whole page.
fn line(l: &Line, w: f32) -> Node {
    // (a tall figure is as wide as it is high: it would take the room of the words)
    let what = Mini { count: 0, tall: l.what.tall && w >= 1500.0, ..l.what.clone() };
    let mut names = vec![label(if l.text.is_empty() { &l.what.name } else { &l.text }).lines(2)];
    if !l.note.is_empty() {
        names.push(note(&l.note).lines(2));
    }
    // (two lines of a note such as "or · enough for 2" need this much)
    let least = if l.note.is_empty() { 0.0 } else { 110.0 };
    let names = column(names).gap(0.0).least(least, 0.0).wide();
    let has_look = what.pic.is_some() || what.sign.is_some();
    let (high, gap) = if w < 1200.0 { (32.0, 7.0) } else { (38.0, 10.0) };
    let kids = if has_look { vec![what.node(high).0, names] } else { vec![names] };
    let n = row(kids).gap(gap);
    if l.id.is_none() { n } else { press(l.id, n).plate(Plate::Row).help(&l.what.name) }
}

pub(crate) fn tale(t: &Tale, room: &Room) -> Node {
    let high = if room.h < 820.0 { 110.0 } else { 190.0 };
    let mut kids: Vec<Node> = Vec::new();
    let mut names = vec![head(&t.name).lines(2)];
    if !t.note.is_empty() {
        // (a house may belong to four chains)
        names.push(note(&t.note).lines(4));
    }
    let names = column(names).gap(0.0);
    if room.h < 700.0 {
        // every line counts: the picture beside the name, not above it
        let look = t.pic.map(|p| whole(p, 105.0).width(Len::Units(105.0)).height(Len::Units(70.0))).or(t.sign.map(|s| sign(s, 56.0)));
        kids.push(row(look.into_iter().chain([names.wide()]).collect()).gap(14.0).align(Align::Center, Align::Start));
    } else {
        match (t.pic, t.sign) {
            (Some(p), _) => kids.push(whole(p, high * 1.5).height(Len::Units(high)).wide()),
            (None, Some(s)) => kids.push(sign(s, high * 0.6).own(Align::Center)),
            _ => {}
        }
        kids.push(names);
    }
    // (a third of the page is all it has)
    let each = |all: &[Line]| all.iter().map(|l| line(l, room.w)).collect::<Vec<_>>();
    let lines = |all: &[Line]| column(each(all)).gap(4.0);
    let beside = |all: &[Line]| grid(230.0, 3, each(all)).gap(6.0);
    for b in &t.bits {
        kids.push(match b {
            Bit::Head(h) => note(h).tone(Tone::Accent),
            Bit::Text(t) => text(t),
            Bit::Lines(all) => beside(all),
            Bit::Work { from, to, note: n } => {
                let mut sides = Vec::new();
                if !from.is_empty() {
                    sides.push(lines(from).wide());
                }
                if !to.is_empty() {
                    sides.push(row(vec![sign(Sign::Right, 30.0).tone(Tone::Accent), lines(to).wide()]).gap(8.0).wide());
                }
                // (below each other where the words have no room beside each other)
                let work = turning(sides).late().gap(8.0);
                if n.is_empty() { work } else { column(vec![work, note(n).lines(3)]).gap(2.0) }
            }
        });
    }
    // a window of its own for each of them: the next one begins at its top
    scroll(id(&format!("chains-tale:{}", t.name)), column(kids).gap(10.0).pad(EDGE, 0.0).id(TALE))
}
