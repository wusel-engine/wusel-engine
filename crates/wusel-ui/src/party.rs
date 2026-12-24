//! Everybody who plays together: at this screen, and at other machines.
//!
//! On the first page this is one area with a size of its own that never
//! grows: a press on it opens the page with everybody. [`arrange`] is the
//! usual one, in three sizes. A skin that draws its own takes from it what it
//! needs ([`Party::free`], [`Party::afar_shown`], [`Guest::color`]) and gives
//! the whole area, or some button on it, the id of the party.

use crate::{
    draw::Color,
    geom::Sides,
    node::*,
    page::{Cell, Person, Who},
    theme::{Plate, Role, Theme},
};
use std::rc::Rc;

#[derive(Clone)]
pub struct Party {
    /// Of the area: whatever has it opens the page with everybody.
    pub id: Id,
    /// At this screen, in the order of their places. The first is the one to
    /// name if there is room for one.
    pub here: Vec<Guest>,
    /// So many can be at this screen.
    pub places: usize,
    /// The other machines.
    pub afar: Vec<House>,
    /// "Join".
    pub join: Rc<str>,
    /// "Press a button to join".
    pub press: Rc<str>,
    /// "5 from afar"; empty if nobody is.
    pub count: Rc<str>,
    /// "+7 more", for so many machines there is no room for.
    pub more: Rc<dyn Fn(usize) -> Rc<str>>,
    /// A line for everybody, such as "Anna chooses a map"; often empty.
    pub says: Rc<str>,
    pub help: Rc<str>,
}

/// Somebody at this screen.
#[derive(Clone, Debug, PartialEq)]
pub struct Guest {
    pub id: Id,
    /// From 0; people read one more.
    pub seat: usize,
    pub name: Rc<str>,
    /// What they play with.
    pub sign: Sign,
    /// The colour they have chosen for the match: its number and itself. Else
    /// it is that of their place.
    pub chosen: Option<(u8, Color)>,
}

impl Guest {
    pub fn color(&self, theme: &Theme) -> Color {
        self.chosen.map_or(theme.seats[self.seat % 12], |c| c.1)
    }
}

/// Another machine, and who is at it.
#[derive(Clone, Debug, PartialEq)]
pub struct House {
    pub id: Id,
    /// The first of them, or the machine if nobody is there yet.
    pub name: Rc<str>,
    pub people: Vec<Rc<str>>,
    pub stand: Stand,
}

impl House {
    /// "Ben +2".
    pub fn label(&self) -> String {
        plus(&self.name, self.people.len().saturating_sub(1))
    }
}

/// How it is with another machine.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Stand {
    #[default]
    There,
    /// Ready for the match.
    Ready,
    Loading,
    /// Nobody has been at it for a while.
    Away,
    /// Nothing is heard of it.
    Lost,
}

impl Stand {
    pub fn sign(self) -> Option<Sign> {
        match self {
            Stand::There => None,
            Stand::Ready => Some(Sign::Check),
            Stand::Loading => Some(Sign::Wait),
            Stand::Away => Some(Sign::Moon),
            Stand::Lost => Some(Sign::Cross),
        }
    }

    pub fn tone(self) -> Tone {
        match self {
            Stand::There | Stand::Ready => Tone::Good,
            Stand::Loading | Stand::Away => Tone::Note,
            Stand::Lost => Tone::Warn,
        }
    }
}

/// A name, and how many more: "Ben +2".
pub fn plus(name: &str, more: usize) -> String {
    if more == 0 { name.to_string() } else { format!("{name} +{more}") }
}

/// So many machines are shown one by one; the rest is a number.
pub const SHOWN: usize = 4;

impl Party {
    /// The first at this screen and how many more: "Anna +11".
    pub fn first(&self) -> String {
        self.here.first().map_or_else(|| self.join.to_string(), |g| plus(&g.name, self.here.len() - 1))
    }

    /// Whose place this is.
    pub fn at(&self, seat: usize) -> Option<&Guest> {
        self.here.iter().find(|g| g.seat == seat)
    }

    /// Places at this screen nobody has.
    pub fn free(&self) -> impl Iterator<Item = usize> + '_ {
        (0..self.places).filter(|s| self.at(*s).is_none())
    }

    /// The machines to show, and the words for those there is no room for.
    pub fn afar_shown(&self, most: usize) -> (&[House], Option<Rc<str>>) {
        let n = self.afar.len();
        let shown = if n <= most { n } else { most };
        (&self.afar[..shown], (n > shown).then(|| (self.more)(n - shown)))
    }

    /// What a line below the names says: what the host does, or how many are
    /// elsewhere.
    fn line(&self) -> &Rc<str> {
        if self.says.is_empty() { &self.count } else { &self.says }
    }
}

/// How much of it there is room for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Size {
    /// Everybody with a name, or twelve places; and the other machines.
    All,
    /// The places without names, and how many are elsewhere.
    Some,
    /// One button: "Anna +11", "5 from afar".
    One,
}

impl Size {
    /// For so many units.
    pub fn of(p: &Party, w: f32, h: f32) -> Size {
        let need = if p.afar.is_empty() { 480.0 } else { 660.0 };
        match () {
            _ if w >= need && h >= 100.0 => Size::All,
            _ if w >= 440.0 && h >= 84.0 && p.places > 1 && p.here.len() > 1 => Size::Some,
            _ => Size::One,
        }
    }
}

/// What a skin draws in its own way; [`Kit::default`] has discs and signs. All
/// get the height there is, in units, and make something no higher.
pub struct Kit<'a> {
    /// Somebody at this screen: their colour and number can be seen.
    pub figure: &'a dyn Fn(&Guest, f32) -> Node,
    /// A place nobody has.
    pub free: &'a dyn Fn(usize, f32) -> Node,
    /// Another machine, without its name.
    pub house: &'a dyn Fn(&House, f32) -> Node,
    /// Put under all of the other machines: clearly another kind of thing.
    pub afar: &'a dyn Fn(Node) -> Node,
    /// Of the words about them, where they do not lie on the button itself.
    pub afar_ink: Option<Tone>,
    /// Room between the rim of the button and what is in it.
    pub rim: f32,
    /// How thick its plate is (`Look::depth`).
    pub under: f32,
}

impl Default for Kit<'static> {
    fn default() -> Self {
        Kit { figure: &|g, h| token(g, h.min(46.0)), free: &empty, house: &|_, h| sign(Sign::Globe, h.min(26.0)).tone(Tone::Note), afar: &|n| n, afar_ink: None, rim: 10.0, under: 8.0 }
    }
}

/// The area as one button, `w` by `h` units large whoever is there. A skin
/// may give it another plate.
pub fn arrange(p: &Party, w: f32, h: f32, kit: &Kit) -> Node {
    // (a plate may be a little thicker below)
    let (iw, ih) = (w - 2.0 * kit.rim - 8.0, h - 2.0 * kit.rim - kit.under);
    let inside = match Size::of(p, w, h) {
        Size::All => all(p, iw, ih, kit),
        Size::Some => some(p, ih, kit),
        Size::One => one(p, ih, kit),
    };
    let names: Vec<String> = p.here.iter().map(|g| g.name.to_string()).chain(p.afar.iter().map(House::label)).collect();
    // for whoever hears the page or cannot read a long name
    let help = if names.len() > 1 || p.places == 1 { format!("{}. {}", names.join(", "), p.help) } else { p.help.to_string() };
    let rim = Sides { left: kit.rim + 4.0, right: kit.rim + 4.0, top: kit.rim, bottom: kit.rim };
    press(p.id, inside).plate(Plate::Button).help(&help).height(Len::Units(h)).wide().rim(rim)
}

/// The number of somebody, in their colour.
pub fn token(g: &Guest, size: f32) -> Node {
    let n = g.chosen.map_or_else(|| seat(g.seat), |c| disc(c.1, g.seat + 1));
    n.width(Len::Units(size)).height(Len::Units(size))
}

/// A place nobody has.
pub fn empty(seat: usize, size: f32) -> Node {
    let size = size.min(46.0);
    let n = note(&(seat + 1).to_string()).centered().whole();
    row(vec![n.wide()]).align(Align::Center, Align::Center).width(Len::Units(size)).height(Len::Units(size))
}

/// "Anna +11" on one line. A long name moves past.
fn named(name: &str, more: usize, role: Role) -> Node {
    let mut kids = vec![label(name).role(role).lines(1).brief().wide()];
    if more > 0 {
        kids.push(label(&format!("+{more}")).role(role).lines(1));
    }
    row(kids).gap(8.0).align(Align::Start, Align::Center)
}

fn words(p: &Party) -> Node {
    let name = p.here.first().map_or(&p.join, |g| &g.name);
    let mut words = vec![named(name, p.here.len().saturating_sub(1), Role::Label)];
    if !p.line().is_empty() {
        words.push(note(p.line()).lines(1).brief().wide());
    }
    column(words).gap(0.0).align(Align::Stretch, Align::Center).wide()
}

fn one(p: &Party, h: f32, kit: &Kit) -> Node {
    let mut kids: Vec<Node> = p.here.first().map(|g| (kit.figure)(g, h)).into_iter().collect();
    kids.push(words(p));
    if p.here.len() < p.places {
        kids.push(sign(Sign::Plus, 24.0).tone(Tone::Note));
    }
    row(kids).gap(12.0)
}

fn some(p: &Party, h: f32, kit: &Kit) -> Node {
    let (half, high) = (p.places.div_ceil(2).max(1), (h - 6.0) / 2.0);
    let places = grid(high.min(46.0), half, places(p, |g| (kit.figure)(g, high), |s| (kit.free)(s, high)));
    row(vec![places.gap(6.0).width(Len::Units(half as f32 * (high.min(46.0) + 6.0))), words(p)]).gap(18.0)
}

fn places(p: &Party, has: impl Fn(&Guest) -> Node, free: impl Fn(usize) -> Node) -> Vec<Node> {
    (0..p.places).map(|s| p.at(s).map_or_else(|| free(s), &has)).collect()
}

fn all(p: &Party, w: f32, h: f32, kit: &Kit) -> Node {
    let here = if p.here.len() <= 4 { few } else { many };
    if p.afar.is_empty() {
        return here(p, w, h, kit);
    }
    let gap = 20.0;
    let part = ((w - gap) * 0.36).clamp(210.0, 320.0);
    let far = (kit.afar)(afar(p, part, h, kit)).width(Len::Units(part)).tall();
    row(vec![here(p, w - gap - part, h, kit).wide(), far]).gap(gap).align(Align::Start, Align::Stretch)
}

/// Everybody with a whole name, then "Join".
fn few(p: &Party, w: f32, h: f32, kit: &Kit) -> Node {
    let n = p.here.len();
    let joins = n < p.places;
    let cols = if w < 330.0 { 1 } else { 2 };
    // with four there is no room for a line of its own
    let cells = n + usize::from(joins && (n < 4 || h >= 150.0));
    let rows = cells.div_ceil(cols).max(1);
    let high = ((h - 6.0 * (rows - 1) as f32) / rows as f32).min(96.0);
    let person = |g: &Guest| {
        let mut kids = vec![(kit.figure)(g, high), label(&g.name).lines(2).wide()];
        if w / cols as f32 > 230.0 {
            kids.push(sign(g.sign, 24.0).tone(Tone::Note));
        }
        row(kids).gap(10.0).height(Len::Units(high)).align(Align::Start, Align::Center)
    };
    let mut kids: Vec<Node> = p.here.iter().map(person).collect();
    if cells > n {
        let words = if h >= 100.0 { &p.press } else { &p.join };
        kids.push(row(vec![sign(Sign::Plus, 26.0).tone(Tone::Note), note(words).lines(2).wide()]).gap(10.0).height(Len::Units(high)).align(Align::Start, Align::Center));
    }
    grid(w / cols as f32 - 20.0, cols, kids).gap(6.0).own(Align::Center)
}

/// Fixed places in two rows; a name where all of it has room.
fn many(p: &Party, w: f32, h: f32, kit: &Kit) -> Node {
    let half = p.places.div_ceil(2).max(1);
    let high = (h - 6.0) / 2.0;
    let names = high >= 62.0;
    let tall = if names { high - 26.0 } else { high };
    let person = |g: &Guest| {
        let mut top = vec![(kit.figure)(g, tall)];
        if w / half as f32 > tall.min(46.0) + 40.0 {
            top.push(sign(g.sign, 20.0).tone(Tone::Note));
        }
        let mut kids = vec![row(top).gap(4.0).align(Align::Center, Align::Center).height(Len::Units(tall))];
        if names {
            kids.push(note(&g.name).lines(1).centered().whole().wide().height(Len::Units(26.0)));
        }
        column(kids).gap(0.0).height(Len::Units(high))
    };
    let free = |s: usize| column(vec![row(vec![(kit.free)(s, tall)]).align(Align::Center, Align::Center).height(Len::Units(tall))]).gap(0.0).height(Len::Units(high));
    grid(w / half as f32 - 8.0, half, places(p, person, free)).gap(6.0).own(Align::Center)
}

/// A line for each machine, up to four, and how many more.
fn afar(p: &Party, w: f32, h: f32, kit: &Kit) -> Node {
    let line = 30.0;
    let lines = ((h / line) as usize).clamp(1, 5);
    let most = if p.afar.len() <= lines.min(SHOWN) { SHOWN } else { (lines - 1).min(SHOWN) };
    let (houses, more) = p.afar_shown(most);
    let inked = |mut n: Node| {
        if let Some(t) = kit.afar_ink {
            n = n.tone(t);
            n.kids = n.kids.into_iter().map(|k| k.tone(t)).collect();
        }
        n
    };
    let one = |x: &House| {
        let mut kids = vec![(kit.house)(x, line - 2.0), inked(named(&x.name, x.people.len().saturating_sub(1), Role::Note)).wide()];
        kids.extend(x.stand.sign().filter(|_| w > 150.0).map(|s| sign(s, 20.0).tone(kit.afar_ink.unwrap_or(x.stand.tone()))));
        row(kids).gap(8.0).height(Len::Units(line)).align(Align::Start, Align::Center)
    };
    let mut kids: Vec<Node> = houses.iter().map(one).collect();
    let words = |s: &Rc<str>| inked(note(s).lines(1).brief()).wide().height(Len::Units(line));
    match more {
        Some(m) => kids.push(words(&m)),
        None if kids.len() < lines => kids.insert(0, words(p.line())),
        None => {}
    }
    column(kids).gap(0.0).align(Align::Stretch, Align::Center)
}

/// For [`skin::people_with`](crate::skin::people_with): a household's picture in the first column
/// of its row, with colour and number of whoever is alone there.
pub fn house_cell(p: &Person, picture: Node) -> Option<Node> {
    let Who::House(_) = p.who else { return None };
    let alone = p.cells.iter().find_map(|c| if let Cell::Place { number, color } = c { Some(disc(*color, *number)) } else { None });
    let small = alone.map(|d| d.width(Len::Units(28.0)).height(Len::Units(28.0)).anchor(1.0, 1.0));
    Some(stack(std::iter::once(picture).chain(small).collect()).width(Len::Units(54.0)).height(Len::Units(42.0)))
}
