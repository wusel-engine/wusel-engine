//! What a page offers, without a word about where it stands or how it looks:
//! that is the skin's part (`skin`). Written once and shared by all skins.
//!
//! The ids are the behaviour: whatever a skin makes of an [`Item`] or an
//! [`Entry`], the event that comes back names it.

use crate::{
    draw::Pic,
    node::{Column, Id, Node, Sign},
    screen::Room,
};
pub use crate::party::{Guest, House, Party, Stand};
use std::rc::Rc;
use wusel_input::{action::Action, icon::Icon, kind::PadKind};

/// The kind of a page without anything, in every look: only what is behind it is to be seen, and
/// a sheet over it.
pub const EMPTY: &str = "empty";

#[derive(Clone, Default)]
pub struct Page {
    pub id: Id,
    /// What a skin knows it by: `start`, `campaigns`, `options` …
    pub kind: Rc<str>,
    pub title: Rc<str>,
    pub note: Rc<str>,
    /// The most important first.
    pub parts: Vec<Part>,
    /// Word for "back" if there is a way back (the button has the id `BACK`).
    pub back: Option<Rc<str>>,
    /// What buttons of a controller do here.
    pub hints: Vec<(Action, Rc<str>)>,
    /// Where the focus begins, if no item says so.
    pub first: Id,
    /// The game and tribe somebody played last, such as `s4-1` for the Vikings;
    /// empty: nothing yet. For skins that show it.
    pub folk: Rc<str>,
    /// Choices with so much behind them that their arrows only go through a few: pressing the name
    /// between them is a `What::Press`, and the page opens a list of all. Tabs do so only where there
    /// is no room for them side by side. No skin has to care.
    pub opens: Vec<Id>,
    /// Those of them that open a list of their names and nothing else: there are more than one goes
    /// through with arrows. (Also short ones that a look may draw as buttons, where it has little room.)
    pub lists: Vec<Id>,
    /// The same for rows of [`People`]: the tribe each of them plays with, by the id of the row.
    pub folks: Vec<(Id, Rc<str>)>,
    /// Places worth a look on the sliders with these names, in their own numbers. No skin has to care.
    pub marks: Vec<(Id, Rc<[(f32, crate::draw::Color)]>)>,
    /// Fields for codes, numbers and names of files: the keyboard of a phone suggests nothing there
    /// and corrects nothing. No skin has to care.
    pub codes: Vec<Id>,
    /// Help has a strip of its own at the lower edge of the screen, the same in every look, and never
    /// lies over anything. No skin has to care: it gets a page that is a little lower.
    pub told: Option<Told>,
    /// Ways to go that stand one page further as well, for looks whose scenery has a place for them. No
    /// skin has to care.
    pub aside: Vec<Item>,
    /// What all of the page is about, for looks that have room for it above the rest: a few words
    /// and a picture. Nothing is lost where it is left out.
    pub about: Option<About>,
    /// A sheet that only its own buttons and the way back close: a press beside it does nothing. No skin
    /// has to care.
    pub stays: bool,
    /// A page that is a window: how far to the right and down in what is free it stands, 0 to 1.
    /// `None`: in the middle.
    pub spot: Option<(f32, f32)>,
    /// So much of the height below that window is somebody else's, 0 to 1.
    pub clear: f32,
    /// The page that takes the place of this one when somebody goes on or back: what both are about, their entries, has
    /// the same place and the same width on them, or another button is under the pointer than one meant to press.
    pub alike: Option<Alike>,
}

/// See [`Page::alike`].
#[derive(Clone)]
pub struct Alike {
    pub page: Rc<Page>,
    /// That one says where the entries stand, and this one follows.
    pub leads: bool,
}

/// See [`Page::about`].
#[derive(Clone, Debug, Default)]
pub struct About {
    pub text: Rc<str>,
    pub pic: Option<Pic>,
}

/// See [`Page::told`].
#[derive(Clone, Debug, Default)]
pub struct Told {
    /// While nobody is at anything.
    pub idle: Rc<str>,
    /// What has more to say (`What::More`) …
    pub more: Rc<[Id]>,
    /// … and how people hear that: a word beside the picture of the button, for a controller and keys; for
    /// a mouse; for a finger.
    pub word: Rc<str>,
    pub mouse: Rc<str>,
    pub touch: Rc<str>,
}

/// About as wide as a small sign: spaces that stay with their word.
pub(crate) const SIGN_ROOM: &str = "\u{a0}\u{a0}\u{a0}\u{a0}\u{a0}";

/// The id of the button that leads back.
pub const BACK: Id = crate::node::id("back");

#[derive(Clone)]
pub struct Part {
    /// What a skin knows it by: `main`, `more`, `rules`, `story` …
    pub slot: &'static str,
    pub body: Body,
}

impl Part {
    /// A list has no columns where it is not wide enough for them.
    pub fn within(&self, wide: f32) -> Part {
        match &self.body {
            Body::Items(l) => {
                let columns = l.columns(wide);
                let first = l.titles.first().filter(|_| !columns.is_empty());
                Part { slot: self.slot, body: Body::Items(Items { titles: first.cloned().into_iter().chain(columns).collect(), ..l.clone() }) }
            }
            _ => self.clone(),
        }
    }

    /// All about what is chosen, ready made: where there is no room for it the page opens it
    /// when somebody chooses something, so a skin leaves it out without a button for it.
    pub fn opens_itself(&self) -> bool {
        self.slot == "story" && matches!(self.body, Body::Own(_))
    }
}

#[derive(Clone)]
pub enum Body {
    Items(Items),
    Pick(Pick),
    Options(Rc<[Entry]>),
    Search { id: Id, text: Rc<str>, hint: Rc<str> },
    People(People),
    /// Everybody who plays together, as an area that opens the page with them.
    Party(Party),
    Story { title: Rc<str>, text: Rc<str>, pic: Option<Pic> },
    /// Room for the help of what somebody is at, in lines.
    Explain(u16),
    /// Anything else, ready made. In the slot `story` it tells all about what is chosen and
    /// belongs where a story stands; it moves by itself if it is higher than its room.
    Own(Rc<dyn Fn(&Room) -> Node>),
}

/// Things to choose from: areas of the menu, campaigns, missions, maps.
#[derive(Clone)]
pub struct Items {
    /// Of the list as a whole.
    pub id: Id,
    pub items: Rc<[Item]>,
    pub chosen: Option<usize>,
    /// They are sorted by name.
    pub sorted: bool,
    /// What stands over [`Item::cells`], and first of all over the names.
    pub titles: Rc<[Head]>,
    /// Headings between them: the number of the item each stands before, in their order. Nothing to
    /// press and nowhere to stop. For short lists; a look draws them as it likes, see [`Items::parted`].
    pub heads: Rc<[(usize, Rc<str>)]>,
}

/// The name over a column of a list. Pressing it is a `What::Press`.
#[derive(Clone, Debug)]
pub struct Head {
    pub id: Id,
    pub name: Rc<str>,
    /// Units. The names have what the others leave.
    pub wide: f32,
    /// Of what does not fit only the beginning is told, because all of it stands beside the list; where
    /// there is little room it gets narrower.
    pub short: bool,
    /// The list is sorted by it.
    pub sorts: bool,
    /// … and the largest is at the top, or the end of the alphabet.
    pub falls: bool,
}

impl Head {
    /// Its own name has to be read.
    fn least(&self) -> f32 {
        about(&self.name, LETTERS) + 16.0
    }

    /// So narrow it may get.
    fn narrow(&self) -> f32 {
        if self.short { self.least().max(140.0).min(self.wide) } else { self.wide }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Rank {
    /// One of the few things the page is there for.
    Main,
    #[default]
    Normal,
    /// Also there.
    Small,
}

#[derive(Clone, Debug, Default)]
pub struct Item {
    pub id: Id,
    pub name: Rc<str>,
    pub note: Rc<str>,
    pub help: Rc<str>,
    pub pic: Option<Pic>,
    pub sign: Option<Sign>,
    /// Something more it has, such as a film: a small sign on it. It is the same in all looks, and
    /// none of them has to care; one that knows a better place for it puts it there ([`besides`](crate::node::besides)).
    pub mark: Option<Sign>,
    /// A few letters in a corner, such as the number of the game.
    pub badge: Rc<str>,
    pub progress: Option<f32>,
    /// The same as a number of a few: done, and all of them.
    pub steps: Option<(u16, u16)>,
    /// On a map or picture, 0 to 1.
    pub place: Option<(f32, f32)>,
    /// What belongs to it there, corner by corner: a press on any of that is one on it.
    pub outline: Rc<[(f32, f32)]>,
    pub locked: bool,
    pub first: bool,
    pub key: Option<Action>,
    /// Seconds to hold "confirm" on a controller, see [`Node::hold`].
    pub hold: f32,
    pub rank: Rank,
    /// The same as `note` in columns, for lists that have [`Items::titles`].
    pub cells: Rc<[Rc<str>]>,
    /// Its picture is a map: all of it is shown, without the empty corners around it.
    pub map: bool,
}

/// One of a few: parts of the page, a preset, a difficulty.
#[derive(Clone)]
pub struct Pick {
    pub id: Id,
    pub name: Rc<str>,
    pub names: Vec<Rc<str>>,
    pub at: usize,
    pub help: Rc<str>,
    /// Decides what the rest of the page shows ("next tab").
    pub tabs: bool,
    pub key: Option<Action>,
    /// More about each of them, where there is room for that; empty: nothing.
    pub notes: Vec<Rc<str>>,
    /// What stands over some of them where they stand below each other: before which, and the words.
    pub heads: Vec<(usize, Rc<str>)>,
}

/// A line of the options.
#[derive(Clone)]
pub struct Entry {
    pub id: Id,
    pub name: Rc<str>,
    /// Of what was looked for: where it has its place among the settings, and the words it was found by. Else empty.
    pub place: Rc<str>,
    pub sought: Rc<str>,
    pub help: Rc<str>,
    pub value: Value,
    /// Not as the preset says.
    pub changed: bool,
    /// Visible, but nobody can change it now.
    pub off: bool,
    /// Of a choice: a bit for each of its names that cannot be had now ([`Node::shut`](crate::node::Node::shut)).
    pub shut: u16,
    /// Of a slider: how finely its number can be typed, where that is finer than its steps (else 0).
    pub fine: f32,
    /// Takes the change back, and what this one says. The button is there while it is `changed`; lines
    /// that could have one keep room for it.
    pub undo: Option<(Id, Rc<str>)>,
    /// It stands for all of them where there is only room for one line, see [`leading`].
    pub leads: bool,
    /// What stands beside its name: a sign and a word, such as [`Sign::Trial`] for what is still
    /// being tried out.
    pub mark: Option<(Sign, Rc<str>)>,
    /// Stands below it, whoever looks at it or not: what is chosen there means, or what is behind it.
    pub note: Rc<str>,
    /// Of a slider for something that is heard: what turns it off and on again, and what that says.
    pub mute: Option<(Id, Rc<str>)>,
    /// More lines are behind this one, which is a [`Value::Press`], and whether they stand after it now.
    pub folds: Option<bool>,
}

#[derive(Clone)]
pub enum Value {
    Switch(bool),
    Choice { names: Vec<Rc<str>>, at: usize },
    /// The same for a few short names: all of them lie side by side where there is room.
    Few { names: Vec<Rc<str>>, at: usize },
    Slider { v: f32, from: f32, to: f32, step: f32, unit: Rc<str> },
    /// Keys and buttons that do something; `waiting`: "press a key".
    Keys { chords: Vec<Vec<Icon>>, pad: PadKind, waiting: Option<Rc<str>> },
    Text { text: Rc<str>, hint: Rc<str>, most: usize },
    /// Something to press, with what is written on it.
    Press(Rc<str>),
    /// Not a setting but the heading of those below.
    Head,
}

#[derive(Clone)]
pub struct People {
    pub id: Id,
    pub columns: Vec<Column>,
    pub rows: Vec<Person>,
}

#[derive(Clone)]
pub struct Person {
    pub id: Id,
    /// Whose place at this screen it is.
    pub seat: Option<usize>,
    pub who: Who,
    pub cells: Vec<Cell>,
    pub under: Option<Under>,
}

/// A few small words that belong to what stands in one cell of a row, below it.
#[derive(Clone, Debug, PartialEq)]
pub struct Under {
    pub cell: usize,
    pub text: Rc<str>,
    /// Before them, such as [`Sign::Trial`].
    pub sign: Option<Sign>,
}

/// What a row of people is about.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Who {
    /// Somebody at this screen, or a place of the match.
    #[default]
    Here,
    /// A place at this screen nobody has.
    Free,
    /// Another machine: those at it follow.
    House(Stand),
    /// Somebody there.
    Afar,
    /// Nobody at all: a line about a thing, such as a number, or a computer player. Its words may take
    /// more than one line.
    Nobody,
}

#[derive(Clone)]
pub enum Cell {
    Empty,
    Name(Rc<str>),
    Note(Rc<str>),
    Number(Rc<str>),
    Sign(Sign),
    /// A coloured plate with a number, the seat's or another colour.
    Place { number: usize, color: crate::draw::Color },
    /// Opens a list or goes to the next: the application decides.
    Press { id: Id, name: Rc<str>, help: Rc<str> },
}

/// The slot of the button that shows what is experimental, or hides it: [`Items`] with nothing but that one, chosen
/// while it is shown.
pub const TRIES: &str = "tries";

impl Page {
    pub fn new(id: impl Into<Id>, kind: &str, title: &str) -> Page {
        Page { id: id.into(), kind: kind.into(), title: title.into(), ..Page::default() }
    }

    /// A first page that is a list of entries as in the menu of one game, with what is seldom needed
    /// (and has a sign) among them, or the way back: not one whose ways are places of a picture.
    pub fn is_plain(&self) -> bool {
        let Some(Body::Items(l)) = self.part("main").filter(|_| &*self.kind == "start") else { return false };
        l.items.iter().any(|i| i.id == BACK || i.rank == Rank::Small && i.sign.is_some())
    }

    pub fn with(mut self, slot: &'static str, body: Body) -> Page {
        self.parts.push(Part { slot, body });
        self
    }

    /// Its middle is ready made and as wide as the page, such as the numbers of everybody in a match:
    /// what can be done belongs below it, not beside it.
    pub fn is_broad(&self) -> bool {
        self.parts.iter().any(|p| p.slot == "people" && matches!(p.body, Body::Own(_))) && self.part("story").is_none()
    }

    /// Somebody goes through a list, and beside it stands what there is to say about each: every part of
    /// that has the same place and size, however much it is.
    pub fn is_steady(&self) -> bool {
        let list = |slot| matches!(self.part(slot), Some(Body::Items(l)) if !l.items.is_empty());
        let of_campaigns = matches!(&*self.kind, "campaign" | "campaigns");
        matches!(self.part("story"), Some(Body::Story { .. })) && (list("list") && !matches!(self.part("main"), Some(Body::Options(_))) || of_campaigns && list("main"))
    }

    /// … and some of them have a picture: the place of one stays empty beside the others.
    pub fn is_pictured(&self) -> bool {
        let of = |slot| matches!(self.part(slot), Some(Body::Items(l)) if l.items.iter().any(|i| i.pic.is_some()));
        self.is_steady() && (of("list") || of("main"))
    }

    pub fn note(mut self, s: &str) -> Page {
        self.note = s.into();
        self
    }

    pub fn back(mut self, word: &str) -> Page {
        self.back = Some(word.into());
        self
    }

    pub fn hint(mut self, a: Action, word: &str) -> Page {
        self.hints.push((a, word.into()));
        self
    }

    /// The same page with room for a sign behind the names of the choices that open something: whoever
    /// asks how wide a name is, a skin too, hears it with that.
    pub(crate) fn with_room_for_signs(mut self) -> Page {
        let wider = |names: &mut Vec<Rc<str>>| names.iter_mut().for_each(|n| *n = format!("{n}{SIGN_ROOM}").into());
        for p in &mut self.parts {
            match &mut p.body {
                Body::Pick(k) if self.opens.contains(&k.id) && !k.tabs => wider(&mut k.names),
                Body::Options(all) if all.iter().any(|e| self.opens.contains(&e.id)) => {
                    let mut new = all.to_vec();
                    for e in new.iter_mut().filter(|e| self.opens.contains(&e.id)) {
                        if let Value::Choice { names, .. } = &mut e.value {
                            wider(names);
                        }
                    }
                    *all = new.into();
                }
                _ => {}
            }
        }
        self
    }

    /// This choice opens something, see [`Page::opens`].
    pub fn opening(mut self, id: impl Into<Id>) -> Page {
        self.opens.push(id.into());
        self
    }

    /// See [`Page::codes`].
    pub fn code(mut self, field: impl Into<Id>) -> Page {
        self.codes.push(field.into());
        self
    }

    pub fn first(mut self, id: impl Into<Id>) -> Page {
        self.first = id.into();
        self
    }

    pub fn part(&self, slot: &str) -> Option<&Body> {
        self.parts.iter().find(|p| p.slot == slot).map(|p| &p.body)
    }

    /// A sheet with much to read (what is new): it is wider than one that asks something.
    pub fn is_long(&self) -> bool {
        matches!(self.part("story"), Some(Body::Story { text, .. }) if text.chars().count() > 400)
    }

    /// The item of this name.
    pub fn item(&self, id: Id) -> Option<&Item> {
        self.parts.iter().find_map(|p| match &p.body {
            Body::Items(l) => l.items.iter().find(|i| i.id == id),
            _ => None,
        })
    }
}

impl Item {
    pub fn new(id: impl Into<Id>, name: &str) -> Item {
        Item { id: id.into(), name: name.into(), ..Item::default() }
    }
}

impl Items {
    pub fn new(id: impl Into<Id>, items: Vec<Item>) -> Items {
        Items { id: id.into(), items: items.into(), chosen: None, sorted: false, titles: Rc::from([]), heads: Rc::new([]) }
    }

    /// The same without columns.
    pub fn bare(&self) -> Items {
        Items { titles: Rc::from([]), ..self.clone() }
    }

    /// The names over its columns: each of them gets room for its name and for what stands below it,
    /// one that may be shortened not more than [`SHORTENED`].
    pub fn titled(mut self, heads: impl IntoIterator<Item = Head>) -> Items {
        let fitted = |(n, h): (usize, Head)| {
            let Some(n) = n.checked_sub(1) else { return h };
            let below = self.items.iter().filter_map(|i| i.cells.get(n)).map(|s| about(s, LETTERS)).fold(0.0, f32::max);
            let below = if h.short { below.min(SHORTENED) } else { below };
            // (in steps: a number that grows pushes nothing)
            let need = (below.max(h.least()) / 20.0).ceil() * 20.0;
            Head { wide: h.wide.max(need), ..h }
        };
        self.titles = heads.into_iter().enumerate().map(fitted).collect();
        self
    }

    /// The columns beside the names, if a list about so `wide` has room for both.
    pub fn columns(&self, wide: f32) -> Vec<Head> {
        let columns = self.titles.get(1..).unwrap_or(&[]);
        if columns.is_empty() || wide < COLUMNS {
            return Vec::new();
        }
        // (most names are read as a whole; a very long one is, beside the list)
        let name = |i: &Item| i.name.chars().map(|c| if c as u32 >= 0x2e80 { 28.0 } else { 14.0 }).sum::<f32>();
        let names = self.items.iter().map(name).fold(0.0, f32::max).min(320.0);
        let there = |what: bool, w: f32| if what { w } else { 0.0 };
        let beside = there(self.sorted, 50.0) + there(self.items.iter().any(|i| !i.badge.is_empty()), 60.0) + there(self.items.iter().any(|i| i.pic.is_some()), 95.0)
            + there(self.items.iter().any(|i| i.locked || i.sign.is_some()), 48.0);
        let taken = columns.iter().map(|h| h.wide + 16.0).sum::<f32>() + beside + 40.0;
        let missing = (names + taken - wide).max(0.0);
        let less = columns.iter().map(|h| h.wide - h.narrow()).sum::<f32>();
        if missing > less {
            return Vec::new();
        }
        let part = if missing > 0.0 { missing / less } else { 0.0 };
        columns.iter().map(|h| Head { wide: h.wide - (h.wide - h.narrow()) * part, ..h.clone() }).collect()
    }

    /// The list in parts, each with the heading above it (empty: none).
    pub fn parted(&self) -> Vec<(Rc<str>, Items)> {
        let heads = self.heads.iter().filter(|h| h.0 < self.items.len());
        let mut starts: Vec<(usize, Rc<str>)> = heads.cloned().collect();
        if starts.first().is_none_or(|h| h.0 > 0) {
            starts.insert(0, (0, "".into()));
        }
        let ends = starts.iter().skip(1).map(|h| h.0).chain([self.items.len()]).collect::<Vec<_>>();
        let part = |(n, ((from, head), to)): (usize, ((usize, Rc<str>), usize))| {
            let chosen = self.chosen.filter(|c| (from..to).contains(c)).map(|c| c - from);
            let id = if n == 0 { self.id } else { self.id.at(n) };
            (head, Items { chosen, sorted: self.sorted, ..Items::new(id, self.items[from..to].to_vec()) })
        };
        starts.into_iter().zip(ends).enumerate().map(part).collect()
    }
}

impl People {
    /// About how much higher the rows are for what stands below names.
    pub fn under_h(&self) -> f32 {
        self.rows.iter().filter(|r| r.under.is_some()).count() as f32 * UNDER
    }
}

/// How high the small words below a name are, on one line.
pub const UNDER: f32 = 34.0;

impl Person {
    /// The small words below what stands in this cell.
    pub fn under(&self, cell: usize) -> Option<&Under> {
        self.under.as_ref().filter(|u| u.cell == cell)
    }
}

/// In a list narrower than this the columns are a line below or beside the name.
const COLUMNS: f32 = 720.0;

/// The largest letters in the columns of a list, in units.
const LETTERS: f32 = 28.0;

/// No column that may be shortened is wider.
const SHORTENED: f32 = 320.0;

/// About how wide a text of this size is. Rather too much than too little.
pub fn about(text: &str, size: f32) -> f32 {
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

impl Value {
    /// The name of what is chosen.
    pub fn chosen(&self) -> Option<&Rc<str>> {
        match self {
            Value::Choice { names, at } | Value::Few { names, at } => names.get(*at),
            _ => None,
        }
    }
}

impl Entry {
    pub fn new(id: impl Into<Id>, name: &str, help: &str, value: Value) -> Entry {
        Entry { id: id.into(), name: name.into(), help: help.into(), place: "".into(), sought: "".into(), value, changed: false, off: false, shut: 0, leads: false, fine: 0.0, undo: None, mark: None, note: "".into(), mute: None, folds: None }
    }
}

/// How many of these lines stand there before what somebody has unfolded; `None`: nothing is.
pub fn unfolded(all: &[Entry]) -> Option<usize> {
    all.iter().position(|e| e.folds == Some(true)).map(|n| n + 1)
}

/// What a button says that these are behind: the name and the value of the one that stands for them.
pub fn leading(all: &[Entry]) -> Option<String> {
    let e = all.iter().find(|e| e.leads)?;
    let says = if let Value::Press(text) = &e.value { Some(text) } else { e.value.chosen() };
    Some(says.filter(|n| !n.is_empty()).map_or_else(|| e.name.to_string(), |n| format!("{}: {}", e.name, n.trim_end())))
}

/// What a button says that the filters of a list are behind: those that are set, or else what one
/// can set there.
pub fn filters(all: &[Entry]) -> String {
    let set: Vec<&str> = all.iter().filter(|e| e.changed).filter_map(|e| e.value.chosen()).map(|n| n.trim_end()).collect();
    if set.is_empty() { all.iter().map(|e| &*e.name).collect::<Vec<_>>().join(", ") } else { set.join(", ") }
}
