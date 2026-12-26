// SPDX-License-Identifier: GPL-3.0-or-later

//! What the pages `chains` and `help` look like inside: houses as cards from left to right, with what each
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
pub(crate) fn whole(p: Pic, w: f32) -> Node {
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
    /// Its picture says enough.
    pub icon: bool,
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

/// Things beside each other, and on below where `w` ends.
/// What stands before one goes with it. (There are hundreds on a page: no node more than needed.)
fn in_lines(all: Vec<(Option<Node>, Node, f32)>, w: f32) -> Node {
    let mut lines = vec![Vec::new()];
    let mut taken = 0.0;
    for (mark, n, wide) in all {
        if taken > 0.0 && taken + wide > w {
            lines.push(Vec::new());
            taken = 0.0;
        }
        taken += wide + GAP;
        lines.last_mut().expect("the first is there").extend(mark.into_iter().chain([n]));
    }
    let mut lines: Vec<Node> = lines.into_iter().map(|l| row(l).gap(GAP).align(Align::Center, Align::Center)).collect();
    if lines.len() == 1 { lines.remove(0) } else { column(lines).gap(2.0) }
}

/// "coal bread / fish → 2× iron", in a card of this width.
fn recipe(c: &Card, w: f32) -> Node {
    let after = |mark: Node, wide: f32, (n, w): (Node, f32)| (Some(mark), n, w + wide + GAP);
    let plain = |(n, w): (Node, f32)| (None, n, w);
    let mut all = Vec::new();
    for any in &c.needs {
        for (i, m) in any.iter().enumerate() {
            let n = m.node(THING);
            all.push(if i > 0 { after(note("/"), 9.0, n) } else { plain(n) });
        }
    }
    for (i, m) in c.makes.iter().enumerate() {
        let n = m.node(THING);
        all.push(if i > 0 { plain(n) } else { after(leads(20.0), 20.0, n) });
    }
    in_lines(all, w)
}

fn leads(size: f32) -> Node {
    sign(Sign::Leads, size).tone(Tone::Accent)
}

/// Between words and the frame of the board they stand on: not every skin leaves room there.
const EDGE: f32 = 10.0;

/// Height of a thing on a card, and what is between two.
const THING: f32 = 32.0;
const GAP: f32 = 4.0;

/// `w`: at least so wide.
fn card(c: &Card, w: f32, high: f32) -> Node {
    let mut kids = Vec::new();
    if let Some(p) = c.pic {
        let high = if c.short { high * 0.75 } else { high };
        kids.push(whole(p, high * 1.5).height(Len::Units(high)).wide());
    }
    let name = note(&c.name).lines(4).centered();
    kids.push(if c.short { name } else { name.tone(Tone::Ink) });
    if !(c.needs.is_empty() && c.makes.is_empty()) {
        kids.push(recipe(c, w - 32.0));
    }
    let n = column(kids).gap(2.0).align(Align::Stretch, Align::Center);
    press(c.id, n).plate(if c.short { Plate::Quiet } else { Plate::Card }).chosen(c.chosen).help(&c.help)
}

/// So wide.
fn icon(c: &Card, w: f32) -> Node {
    let look = c.pic.map_or_else(|| note(&c.name).lines(2).centered(), |p| whole(p, w - 12.0).height(Len::Units(w * 0.62)).wide());
    press(c.id, look).plate(Plate::Quiet).rim(Sides::of(6.0, 4.0)).chosen(c.chosen).help(&c.name)
}

fn hand(h: &Hand, w: f32) -> Node {
    let n = column(vec![h.what.node(34.0).0, leads(24.0)]).gap(2.0).align(Align::Center, Align::Center);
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

/// Chains in columns like those of a newspaper, each strand of theirs from left to right and on
/// below where the column ends. All places follow from the room and the tribe alone: they are the
/// same whatever is chosen or pointed at.
pub(crate) fn sections(id: Id, all: &[Section], room: &Room) -> Node {
    let high = match () {
        _ if room.is_fine() => 66.0,
        _ if room.h < 700.0 => 70.0,
        _ => 90.0,
    };
    // between two houses
    let w = (if room.is_fine() { 50.0f32 } else { 62.0 }).max(room.finger);
    let cards = || all.iter().flat_map(|s| s.strands.iter().flatten().map(|c| &c.card).chain(&s.alone)).filter(|c| !c.icon);
    // (near a large screen three columns fit: there a very long word may be a little smaller)
    let most = if room.is_fine() { 230.0 } else { 260.0 };
    let least = (cards().map(|c| longest(&c.name)).fold(0.0, f32::max) + 34.0).clamp(140.0, most);
    let cell = |c: &Cell| {
        let beside = c.hand.as_ref().map_or_else(|| space().width(Len::Units(w)).height(Len::Units(1.0)), |h| hand(h, w));
        row(vec![card(&c.card, least, high).wide(), beside]).gap(4.0).align(Align::Stretch, Align::Start)
    };
    let mut kids = Vec::new();
    for s in all {
        let strands = s.strands.iter().map(|s| even_grid(least + w + 4.0, 12, s.iter().map(cell).collect()).gap(BESIDE));
        let mut lines: Vec<Node> = strands.collect();
        let (icons, alone): (Vec<&Card>, Vec<&Card>) = s.alone.iter().partition(|c| c.icon);
        if !alone.is_empty() {
            lines.push(even_grid(least, 12, alone.into_iter().map(|c| card(c, least, high)).collect()).gap(BESIDE));
        }
        if !icons.is_empty() {
            let w = (if room.is_fine() { 64.0f32 } else { 76.0 }).max(room.finger);
            lines.push(even_grid(w, 60, icons.into_iter().map(|c| icon(c, w)).collect()).gap(4.0));
        }
        kids.push(column(vec![label(&s.title).lines(2).tone(Tone::Accent), column(lines).gap(8.0)]).gap(4.0));
    }
    // (most strands are three houses long: they are not to be broken for one more column)
    let long = all.iter().flat_map(|s| &s.strands).map(Vec::len).max().unwrap_or(3).clamp(1, 3) as f32;
    let least = long * (least + w + 4.0) + (long - 1.0) * BESIDE + 6.0;
    scroll(id, flow(least, 6, kids).gap(if room.is_fine() { 20.0 } else { 26.0 }).pad(EDGE, 0.0))
}

/// Between two cards.
const BESIDE: f32 = 8.0;

/// A line that leads to a house or a good.
#[derive(Clone, Default)]
pub(crate) struct Line {
    /// None: only to read.
    pub id: Id,
    pub what: Mini,
    /// Instead of its name.
    pub text: Rc<str>,
    pub note: Rc<str>,
    /// A number behind it, and in words what it means.
    pub count: Rc<str>,
    pub help: Rc<str>,
}

/// A piece of a tale.
pub(crate) enum Bit {
    Head(Rc<str>),
    Text(Rc<str>),
    /// One of several points.
    Point(Rc<str>),
    Lines(Vec<Line>),
    /// A name and what stands for it.
    Pair(Rc<str>, Rc<str>),
    /// A name and what is said about it, in as many words as it takes.
    About(Rc<str>, Rc<str>),
    /// Lines with long names that lead somewhere else.
    Ways(Vec<Line>),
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
fn line(l: &Line, w: f32, fine: bool) -> Node {
    let tight = fine || w < 1200.0;
    // (a tall figure is as wide as it is high: it would take the room of the words)
    let what = Mini { count: 0, tall: l.what.tall && !fine && w >= 1500.0, ..l.what.clone() };
    let mut names = vec![label(if l.text.is_empty() { &l.what.name } else { &l.text }).lines(3)];
    if !l.note.is_empty() {
        names.push(note(&l.note).lines(2));
    }
    // (two lines of a note such as "or · enough for 2" need this much)
    let least = if l.note.is_empty() { 0.0 } else { 110.0 };
    // (and two lines would stand on the edge of a small plate)
    let names = column(names).gap(0.0).pad(0.0, if tight && !l.note.is_empty() { 3.0 } else { 0.0 }).least(least, 0.0).wide();
    let has_look = what.pic.is_some() || what.sign.is_some();
    let (high, gap) = if tight { (32.0, 7.0) } else { (38.0, 10.0) };
    let mut kids = if has_look { vec![what.node(high).0, names] } else { vec![names] };
    if !l.count.is_empty() {
        kids.push(note(&l.count).lines(1));
    }
    let n = row(kids).gap(gap);
    if l.id.is_none() { n } else { press(l.id, n).plate(Plate::Row).help(&l.help) }
}

pub(crate) fn tale(t: &Tale, room: &Room) -> Node {
    let mut kids: Vec<Node> = Vec::new();
    let mut names = vec![head(&t.name).lines(3)];
    if !t.note.is_empty() {
        // (a house may belong to four chains)
        names.push(note(&t.note).lines(4));
    }
    let names = column(names).gap(0.0);
    let fine = room.is_fine();
    if t.name.is_empty() {
        // (both are on the sheet already)
    } else {
        // every line counts: the picture beside the name, not above it
        let high = if fine || room.h < 700.0 { 70.0 } else { 100.0 };
        let look = t.pic.map(|p| whole(p, high * 1.5).width(Len::Units(high * 1.5)).height(Len::Units(high))).or(t.sign.map(|s| sign(s, high * 0.8)));
        // (but above it where a long word has no room there)
        kids.push(turning(look.into_iter().chain([names.wide()]).collect()).late().gap(14.0).align(Align::Center, Align::Start));
    }
    // (a third of the page is all it has)
    let each = |all: &[Line]| all.iter().map(|l| line(l, room.w, fine)).collect::<Vec<_>>();
    let lines = |all: &[Line]| column(each(all)).gap(4.0);
    let beside = |all: &[Line]| grid(if fine { 200.0 } else { 230.0 }, 3, each(all)).gap(4.0);
    for b in &t.bits {
        kids.push(match b {
            Bit::Head(h) => note(h).lines(3).tone(Tone::Accent),
            Bit::Text(t) => text(t),
            Bit::Point(t) => row(vec![text("•").width(Len::Units(12.0)), text(t).wide()]).gap(4.0).align(Align::Start, Align::Start),
            Bit::Lines(all) => beside(all),
            Bit::Ways(all) => grid(if fine { 290.0 } else { 330.0 }, 3, each(all)).gap(4.0),
            Bit::About(name, said) => column(vec![label(name).lines(2), text(said)]).gap(0.0),
            Bit::Pair(name, value) => row(vec![note(name).lines(3).width(Len::Fill(1.2)), label(value).lines(4).right().width(Len::Fill(1.0))]).gap(14.0),
            Bit::Work { from, to, note: n } => {
                let mut sides = Vec::new();
                if !from.is_empty() {
                    sides.push(lines(from).wide());
                }
                if !to.is_empty() {
                    sides.push(row(vec![leads(26.0), lines(to).wide()]).gap(8.0).wide());
                }
                // (below each other where the words have no room beside each other)
                let work = turning(sides).late().gap(8.0);
                if n.is_empty() { work } else { column(vec![work, note(n).lines(3)]).gap(2.0) }
            }
        });
    }
    // a window of its own for each of them: the next one begins at its top
    scroll(id(&format!("chains-tale:{}", t.name)), column(kids).gap(if fine { 6.0 } else { 10.0 }).pad(EDGE, 0.0).id(TALE))
}
