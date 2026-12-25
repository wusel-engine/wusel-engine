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

/// From this width on the other machines have a place beside those who are
/// here, else below.
const BESIDE: f32 = 600.0;

impl Size {
    /// For so many units.
    pub fn of(p: &Party, w: f32, h: f32) -> Size {
        let roomy = if p.afar.is_empty() || w >= BESIDE { w >= 420.0 && h >= 96.0 } else { w >= 420.0 && h >= 176.0 };
        // everybody's name, or none
        let named = || {
            let (w, h) = here_of(p, w - 28.0, h - 28.0);
            p.here.len() > 4 || rows_of(p.here.len(), w, h).is_some_and(|x| w / x.1 as f32 >= NAMED)
        };
        match () {
            _ if roomy && named() => Size::All,
            _ if w >= 400.0 && h >= 84.0 && p.places > 1 && p.here.len() > 1 => Size::Some,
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
    /// How high the line of another machine is: not less than one of notes.
    pub line: f32,
    /// Room that `afar` keeps empty at its left and at its right.
    pub shore: f32,
}

impl Default for Kit<'static> {
    fn default() -> Self {
        Kit { figure: &|g, h| token(g, h.min(46.0)), free: &empty, house: &|_, h| sign(Sign::Globe, h.min(26.0)).tone(Tone::Note), afar: &|n| n, afar_ink: None, rim: 10.0, under: 8.0, line: 32.0, shore: 0.0 }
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
    hollow(seat + 1).width(Len::Units(size)).height(Len::Units(size))
}

/// "Anna +11" on one line. A long name moves past.
fn named(name: &str, more: usize, role: Role) -> Node {
    let mut kids = vec![label(name).role(role).lines(1).brief()];
    if more > 0 {
        kids.push(label(&format!("+{more}")).role(role).lines(1));
    }
    row(kids).gap(8.0).align(Align::Center, Align::Start)
}

/// Two lines in so many units.
fn words(p: &Party, h: f32) -> Node {
    let name = p.here.first().map_or(&p.join, |g| &g.name);
    let mut words = vec![named(name, p.here.len().saturating_sub(1), Role::Label)];
    if !p.line().is_empty() {
        let first = words.remove(0).height(Len::Units((h * 0.54).min(38.0)));
        words = vec![first, note(p.line()).lines(1).brief().wide().height(Len::Units((h * 0.46).min(34.0)))];
    }
    column(words).gap(0.0).align(Align::Stretch, Align::Center).wide()
}

/// The smallest of the three: whoever is first, "+11", and how many are elsewhere.
pub fn one(p: &Party, h: f32, kit: &Kit) -> Node {
    let mut kids: Vec<Node> = p.here.first().map(|g| (kit.figure)(g, h)).into_iter().collect();
    kids.push(words(p, h));
    if p.here.len() < p.places {
        kids.push(sign(Sign::Plus, 24.0).tone(Tone::Note));
    }
    row(kids).gap(12.0)
}

fn some(p: &Party, h: f32, kit: &Kit) -> Node {
    let (half, high) = (half(p), (h - 6.0) / 2.0);
    let one = high.min(46.0);
    let places = places(p, |g| (kit.figure)(g, one), |s| (kit.free)(s, one));
    let places = equal(places, half, high, (0.0, 6.0)).width(Len::Units(half as f32 * (one + 6.0)));
    row(vec![places, words(p, h)]).gap(18.0).align(Align::Center, Align::Start)
}

/// Fixed places stand in two rows.
fn half(p: &Party) -> usize {
    p.places.div_ceil(2).max(1)
}

/// Something for each place at this screen, for a skin that puts them somewhere
/// itself.
pub fn places(p: &Party, has: impl Fn(&Guest) -> Node, free: impl Fn(usize) -> Node) -> Vec<Node> {
    (0..p.places).map(|s| p.at(s).map_or_else(|| free(s), &has)).collect()
}

/// Always so many in a row, all of the same size whatever is in them.
fn equal(kids: Vec<Node>, cols: usize, high: f32, (across, gap): (f32, f32)) -> Node {
    let mut rows = Vec::new();
    let mut kids = kids.into_iter().peekable();
    while kids.peek().is_some() {
        let cell = |(i, n)| {
            let mut n = row(vec![n]).align(Align::Center, Align::Start).width(Len::Part(1.0 / cols as f32)).tall();
            n.pad.right = if i + 1 < cols { across } else { 0.0 };
            n
        };
        let some = kids.by_ref().take(cols).enumerate().map(cell);
        rows.push(row(some.collect()).gap(0.0).height(Len::Units(high)).align(Align::Stretch, Align::Start));
    }
    column(rows).gap(gap).align(Align::Stretch, Align::Center)
}

/// Room between those here and those from afar: beside each other, below.
const GAPS: (f32, f32) = (20.0, 8.0);

/// What those from afar leave of so much room for those at this screen.
fn here_of(p: &Party, w: f32, h: f32) -> (f32, f32) {
    match () {
        _ if p.afar.is_empty() => (w, h),
        _ if w + 28.0 < BESIDE => (w, h - (h * 0.42).clamp(60.0, 128.0) - GAPS.1),
        _ => (w - GAPS.0 - ((w - GAPS.0) * 0.36).clamp(200.0, 560.0), h),
    }
}

fn all(p: &Party, w: f32, h: f32, kit: &Kit) -> Node {
    let (hw, hh) = here_of(p, w, h);
    let here = if p.here.len() <= 4 { few } else { many }(p, hw, hh, kit);
    if p.afar.is_empty() {
        return here;
    }
    if hw == w {
        let far = h - hh - GAPS.1;
        let below = (kit.afar)(afar(p, w, far, kit)).height(Len::Units(far));
        return column(vec![here, below]).gap(GAPS.1).align(Align::Stretch, Align::Start);
    }
    let part = w - hw - GAPS.0;
    let far = (kit.afar)(afar(p, part - 2.0 * kit.shore, h, kit)).width(Len::Units(part)).tall();
    row(vec![here.wide().tall(), far]).gap(GAPS.0).align(Align::Stretch, Align::Start)
}

/// Least width of somebody with a name beside them.
const NAMED: f32 = 150.0;

/// How high one of so many rows is.
fn high_of(rows: usize, h: f32) -> f32 {
    ((h - 6.0 * (rows - 1) as f32) / rows as f32).min(96.0)
}

/// Rows and columns for so many with their names: as few rows as the names
/// allow, and none too low.
fn rows_of(cells: usize, w: f32, h: f32) -> Option<(usize, usize)> {
    let cells = cells.max(1);
    (1..=4).map(|rows| (rows, cells.div_ceil(rows))).find(|x| w / x.1 as f32 >= 210.0 || high_of(x.0 + 1, h) < 40.0)
}

/// Everybody with a whole name, then "Join".
fn few(p: &Party, w: f32, h: f32, kit: &Kit) -> Node {
    let n = p.here.len();
    let (rows, cols) = rows_of(n, w, h).unwrap_or((2, 2));
    let with = rows_of(n + 1, w, h).filter(|x| n < p.places && (n == 0 || high_of(x.0, h) >= 40.0) && w / x.1 as f32 >= NAMED);
    let (rows, cols, joins) = with.map_or((rows, cols, false), |x| (x.0, x.1, true));
    let (high, cell) = (high_of(rows, h), w / cols as f32);
    let words = |n: Node| if cell >= 280.0 && high >= 64.0 { n.lines(2).wide() } else { n.lines(1).brief().wide() };
    let person = |g: &Guest| {
        let mut kids = vec![(kit.figure)(g, high.min((cell - 14.0) * 0.36))];
        if cell >= 190.0 {
            kids.push(sign(g.sign, 22.0).tone(Tone::Note));
        }
        kids.push(words(label(&g.name)));
        row(kids).gap(8.0).align(Align::Center, Align::Start).wide()
    };
    let mut kids: Vec<Node> = p.here.iter().map(person).collect();
    if joins {
        let says = if cell >= 340.0 && high >= 64.0 || cell >= 460.0 { &p.press } else { &p.join };
        kids.push(row(vec![sign(Sign::Plus, 26.0).tone(Tone::Note), words(note(says))]).gap(10.0).align(Align::Center, Align::Start).wide());
    }
    equal(kids, cols, high, (14.0, 6.0))
}

/// How high the line with the sign of a device is.
const SIGN: f32 = 22.0;

/// Fixed places in two rows; a name where all of it has room.
fn many(p: &Party, w: f32, h: f32, kit: &Kit) -> Node {
    let (half, high) = (half(p), (h - 6.0) / 2.0);
    let cell = w / half as f32;
    let named = high >= 66.0 && cell >= 84.0;
    let signs = cell >= 58.0;
    // (a figure may be a quarter wider than high)
    let size = |tall: f32, free: f32| (tall - 2.0).min((cell - free) * 0.8);
    // in narrow places the sign of the device stands below, if somebody gets larger by that
    let beside = size(high, if signs { 28.0 } else { 4.0 });
    let below = !named && size(high - SIGN, 4.0) > beside * 1.2;
    let tall = match () {
        _ if named => high - 32.0,
        _ if below => high - SIGN,
        _ => high,
    };
    let size = size(tall, if signs && !below { 28.0 } else { 4.0 });
    let place = |top: Vec<Node>, under: Option<Node>| {
        let top = row(top).gap(4.0).align(Align::Center, Align::Center).height(Len::Units(tall));
        column(std::iter::once(top).chain(under).collect()).gap(0.0).align(Align::Stretch, Align::Start).wide().height(Len::Units(high))
    };
    let person = |g: &Guest| {
        let device = || sign(g.sign, 20.0).tone(Tone::Note);
        let mut top = vec![(kit.figure)(g, size)];
        if signs && !below {
            top.push(device());
        }
        let name = || note(&g.name).lines(1).centered().whole().height(Len::Units(30.0));
        place(top, if named { Some(name()) } else { below.then(|| row(vec![device()]).align(Align::Center, Align::Center).height(Len::Units(SIGN))) })
    };
    equal(places(p, person, |s| place(vec![(kit.free)(s, size)], None)), half, high, (0.0, 6.0))
}

/// Each machine with its name, up to four, and how many more, in so many units.
pub fn afar(p: &Party, w: f32, h: f32, kit: &Kit) -> Node {
    let line = kit.line;
    let cols = if w >= 380.0 { 2 } else { 1 };
    let lines = ((h / line) as usize).clamp(1, 5);
    let inked = |mut n: Node| {
        if let Some(t) = kit.afar_ink {
            n = n.tone(t);
            n.kids = n.kids.into_iter().map(|k| k.tone(t)).collect();
        }
        n
    };
    // what the host does comes first; how many there are only if there is room
    let needs = p.afar.len().min(SHOWN + 1).div_ceil(cols);
    let says = !p.line().is_empty() && (lines > needs || !p.says.is_empty() && lines > 1);
    let room = (lines - usize::from(says)) * cols;
    let most = if p.afar.len() <= room.min(SHOWN) { SHOWN } else { (room - 1).min(SHOWN) };
    let (houses, more) = p.afar_shown(most);
    let one = |x: &House| {
        let mut kids = vec![(kit.house)(x, line - 2.0), inked(named(&x.name, x.people.len().saturating_sub(1), Role::Note)).wide()];
        kids.extend(x.stand.sign().map(|s| sign(s, 20.0).tone(kit.afar_ink.unwrap_or(x.stand.tone()))));
        row(kids).gap(8.0).align(Align::Center, Align::Start).wide()
    };
    let words = |s: &Rc<str>| inked(note(s).lines(1).brief()).wide();
    let mut kids: Vec<Node> = houses.iter().map(one).collect();
    if let Some(m) = more {
        kids.push(words(if houses.is_empty() { &p.count } else { &m }));
    }
    let all = equal(kids, cols, line, (18.0, 0.0));
    if !says {
        return all;
    }
    let first = row(vec![words(p.line())]).align(Align::Center, Align::Start).height(Len::Units(line));
    column(vec![first, all]).gap(0.0).align(Align::Stretch, Align::Center)
}

/// For [`skin::people_with`](crate::skin::people_with): a household's picture in the first column
/// of its row, with colour and number of whoever is alone there.
pub fn house_cell(p: &Person, picture: Node) -> Option<Node> {
    let Who::House(_) = p.who else { return None };
    let alone = p.cells.iter().find_map(|c| if let Cell::Place { number, color } = c { Some(disc(*color, *number)) } else { None });
    // (its number is as large as the least of all letters)
    let small = alone.map(|d| d.width(Len::Units(36.0)).height(Len::Units(36.0)).anchor(1.0, 1.0));
    Some(stack(std::iter::once(picture.anchor(0.0, 0.0)).chain(small).collect()).width(Len::Units(54.0)).height(Len::Units(42.0)))
}
