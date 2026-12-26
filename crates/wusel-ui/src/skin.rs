//! A skin: how pages look, how they are arranged and how they change.
//!
//! It **has to** define a [`Theme`] (which may be read from a text file).
//! Everything else has a default: the arrangement of each kind of page, what
//! is behind it, transitions, fonts and pictures of its own.
//!
//! ```
//! use wusel_ui::{node::*, page::*, screen::Room, skin::*, theme::*};
//!
//! struct Shelf(Theme);
//! impl Skin for Shelf {
//!     fn theme(&self) -> &Theme {
//!         &self.0
//!     }
//!     /// Only the start page is different.
//!     fn arrange(&self, page: &Page, room: &Room) -> Option<Node> {
//!         let Some(Body::Items(l)) = page.part("main") else { return None };
//!         (&*page.kind == "start").then(|| {
//!             column(vec![title(&page.title), row(l.items.iter().map(|i| item_button(i, room)).collect())])
//!         })
//!     }
//! }
//! ```

use crate::{
    draw::{List, Pic, State},
    files::Bytes,
    geom::Rect,
    node::*,
    packed::{self, Picture},
    page::*,
    scene::Scene,
    screen::Room,
    theme::{Plate, Role, Theme},
};
use std::{borrow::Cow, rc::Rc};
use wusel_input::{action::Action, draw::Image};

/// How one page follows another.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Go {
    Cut,
    Fade,
    /// The new page comes from the right, on the way back from the left.
    Slide,
    /// It comes from below.
    Rise,
    /// Pages fade while whatever is behind them moves (`Ui::flight`).
    Flight,
    /// The skin's own, by number: see `Skin::motion`.
    Own(u8),
}

impl Go {
    pub fn from_name(s: &str) -> Go {
        match s {
            "cut" => Go::Cut,
            "fade" => Go::Fade,
            "rise" => Go::Rise,
            "flight" => Go::Flight,
            _ => Go::Slide,
        }
    }
}

/// What is behind a page.
#[derive(Clone, Debug, PartialEq)]
pub enum Backdrop {
    /// What the application draws there: a running match, a map.
    Live,
    /// The same, but it is what the page is about: neither veil nor ground of the skin over it.
    Clear,
    /// A picture of the skin, or of the application.
    Picture(String),
    /// A picture with places on it. Pages in the same one keep it.
    Scene(Rc<Scene>),
}

pub trait Skin {
    fn theme(&self) -> &Theme;

    /// Another theme for as long as a page of this kind is open, with all that lies over it: for a
    /// page that is no part of this look, such as the one on which somebody chooses between them.
    fn theme_of(&self, _kind: &str) -> Option<&Theme> {
        None
    }

    /// Its own arrangement of a page; `None`: the usual one ([`standard`]).
    fn arrange(&self, _page: &Page, _room: &Room) -> Option<Node> {
        None
    }

    /// Something in the picture behind a page of the usual arrangement, below everything that is on
    /// the page.
    fn below(&self, _page: &Page, _room: &Room) -> Option<Node> {
        None
    }

    fn backdrop(&self, _page: &Page) -> Backdrop {
        let b = &self.theme().backdrop;
        if b.is_empty() { Backdrop::Live } else { Backdrop::Picture(b.clone()) }
    }

    /// What lies behind the help at the lower edge (see [`Page::told`]), `high` units high, for looks
    /// whose pages stand on a ground. `room`: that of the page above it.
    fn ground(&self, _room: &Room, _high: f32) -> Option<Node> {
        None
    }

    /// From one kind of page to another.
    fn go(&self, _from: &str, _to: &str) -> Go {
        Go::from_name(&self.theme().go)
    }

    /// Where a page is during a change. `t` 0 to 1; `leaving`: the old page;
    /// `back`: on the way back.
    fn motion(&self, go: Go, t: f32, leaving: bool, back: bool, screen: Rect) -> State {
        motion(go, t, leaving, back, screen)
    }

    /// What moves by itself on this look: called with the list `Ui::paint` has
    /// made, on a copy of it. `calm`: as `Ui::calm`, nothing moves. The answer:
    /// seconds until this has to be done again even if nobody does anything.
    fn alive(&self, _list: &mut List, _now: f64, _calm: bool) -> f64 {
        f64::INFINITY
    }

    /// Where whatever goes on behind the pages is seen best, as parts of the screen, such as
    /// the way through a gate: what is worth seeing goes there. `None`: the middle.
    fn window(&self) -> Option<(f32, f32)> {
        None
    }

    /// How much of a match behind the pages is to be seen now, 0 (there is none, or it is dark)
    /// to 1: told before each [`Skin::alive`]. A look can hang a picture there for as long.
    fn behind(&self, _seen: f32) {}

    /// Its own drawing for something on a page, such as a game (`folder:s1`).
    /// `there`: not something that is still missing.
    fn emblem(&self, _of: Id, _there: bool) -> Option<Pic> {
        None
    }

    /// Names as in `TextLook::fonts`, and the files.
    fn fonts(&self) -> Vec<(String, Cow<'static, [u8]>)> {
        Vec::new()
    }

    /// Frames, signs and backgrounds by name.
    fn pictures(&self) -> Vec<(String, Image)> {
        Vec::new()
    }

    /// The same as the interface takes them. Only for whoever keeps them somewhere.
    fn packed(&self) -> Vec<(Pic, Picture)> {
        packed::all(&self.pictures(), 4)
    }

    /// Large pictures by name, as WebP files. Each is read in another thread
    /// when a page shows it, and freed when none does; see [`crate::files`].
    fn files(&self) -> Vec<(String, Bytes)> {
        Vec::new()
    }

    /// Names of `files` a page needs at once besides its backdrop, such as walls the skin
    /// arranges itself. For the first page of the program: they are read before there is a
    /// window.
    fn first(&self, _page: &Page, _room: &Room) -> Vec<String> {
        Vec::new()
    }
}

/// A skin that is only data: a theme and pictures.
#[derive(Default)]
pub struct Plain {
    pub theme: Theme,
    pub pictures: Vec<(String, Image)>,
}

impl Plain {
    /// From a theme file. What it does not name stays as in `Theme::default`.
    pub fn read(file: &str, pictures: Vec<(String, Image)>) -> Result<Plain, String> {
        let mut theme = Theme::default();
        theme.read(file)?;
        Ok(Plain { theme, pictures })
    }
}

impl Skin for Plain {
    fn theme(&self) -> &Theme {
        &self.theme
    }

    fn pictures(&self) -> Vec<(String, Image)> {
        self.pictures.clone()
    }
}

/// The movements every skin can use.
pub fn motion(go: Go, t: f32, leaving: bool, back: bool, screen: Rect) -> State {
    let s = State::default();
    // fast at first: the new page is there at once and comes to rest softly
    let e = 1.0 - (1.0 - t).powi(3);
    let side = if back { -1.0 } else { 1.0 };
    match (go, leaving) {
        (Go::Cut, _) => State { alpha: if leaving { 0.0 } else { 1.0 }, ..s },
        (Go::Fade | Go::Own(_), true) => State { alpha: 1.0 - e, ..s },
        (Go::Fade | Go::Own(_), false) => State { alpha: e, ..s },
        (Go::Slide, true) => State { dx: -side * screen.w * 0.25 * e, alpha: 1.0 - e, ..s },
        (Go::Slide, false) => State { dx: side * screen.w * (1.0 - e), ..s },
        (Go::Rise, true) if back => State { dy: screen.h * e, ..s },
        (Go::Rise, true) => State { alpha: 1.0 - e, ..s },
        (Go::Rise, false) if back => State { alpha: e, ..s },
        (Go::Rise, false) => State { dy: screen.h * (1.0 - e), ..s },
        // first one is gone, then the other comes
        (Go::Flight, true) => State { alpha: (1.0 - t * 2.5).max(0.0), ..s },
        (Go::Flight, false) => State { alpha: (t * 2.0 - 1.0).max(0.0), ..s },
    }
}

// ---- the usual arrangement, in parts that skins can use as well ----

/// Any page: a head, what it is about, and a foot.
pub fn standard(page: &Page, room: &Room, theme: &Theme) -> Node {
    let mut top = Vec::new();
    let mut body = Vec::new();
    let mut foot = Vec::new();
    let mut under = Vec::new();
    let low = room.h < 820.0;
    let mut large = 0;
    let mut story = None;
    for p in &page.parts {
        match &p.body {
            // without it the help appears next to what it is about
            Body::Explain(_) if low => {}
            Body::Explain(n) => foot.push(explain(*n).wide()),
            Body::Pick(k) if k.tabs => body.push(pick(k)),
            Body::Pick(k) => top.push(pick(k)),
            Body::Story { .. } => story = Some(part(&p.body, room)),
            Body::Search { .. } => top.push(part(&p.body, room)),
            // buttons under what they belong to
            Body::Items(l) if l.items.iter().all(|i| i.rank != Rank::Normal) => {
                let all = l.items.iter().map(|i| item_button(i, room).least(300.0, 0.0)).collect();
                // or above, where every line counts
                (if low { &mut top } else { &mut under }).push(turning(all).align(Align::Center, Align::End));
            }
            b => {
                large += matches!(b, Body::Items(_)) as i32;
                body.push(part(b, room));
            }
        }
    }
    // a page of buttons only is a menu at the side
    if large == 0 && page.parts.iter().all(|p| matches!(p.body, Body::Items(_) | Body::Explain(_))) {
        return menu(page, room, theme);
    }
    let head = heading(page, top);
    foot.extend(hints(page));
    // beside the rest, or only on a page of its own
    if let Some(s) = story {
        if room.w >= 1250.0 || body.is_empty() {
            let side = scroll("story", s).width(Len::Fill(1.0));
            body = vec![row(vec![column(body).width(Len::Fill(2.2)).tall(), side.tall()]).gap(36.0).fill()];
        }
    }
    body.extend(under);
    let mut kids = vec![head, column(body).fill()];
    if !foot.is_empty() {
        kids.push(turning(foot).gap(32.0));
    }
    let all = column(kids).fill();
    let all = if theme.panels { all.plate(Plate::Panel) } else { all };
    column(vec![all.most(theme.page_width * room.fine, 0.0)]).align(Align::Center, Align::Start).fill().pad(24.0, 20.0)
}

/// A page as a scene: every item that has a place there as a `board`, each part
/// whose slot has a box in this box. More boxes: `head` (title, way back),
/// `hints`, and `rest` for all other parts. `None`: no layout suits this window.
///
/// What finds neither place nor box is missing; the menu notices this
/// (`usual::forgotten`) and takes the usual arrangement.
pub fn scene(s: &Rc<Scene>, page: &Page, room: &Room, theme: &Theme, board: impl Fn(&Item) -> Node) -> Option<Node> {
    scene_with(s, page, room, theme, board, |_, _| None)
}

/// The same with parts of the skin's own: `own` gets each part that has a box
/// and the size of that box in units; `None`: the usual one.
pub fn scene_with(s: &Rc<Scene>, page: &Page, room: &Room, theme: &Theme, board: impl Fn(&Item) -> Node, own: impl Fn(&Part, &Room) -> Option<Node>) -> Option<Node> {
    let n = s.choose(room)?;
    let l = &s.layouts[n];
    let k = l.cover(room.screen).k;
    let within = |r: Rect| Room { w: r.w * k, h: r.h * k, ..*room };
    let mut kids = Vec::new();
    let mut rest = Page { parts: Vec::new(), hints: Vec::new(), ..page.clone() };
    for p in &page.parts {
        if let Some(r) = l.room_for(id(p.slot)) {
            let of = within(r);
            let n = own(p, &of).unwrap_or_else(|| match &p.body {
                Body::Party(x) => crate::party::arrange(x, of.w, of.h, &Default::default()),
                b => part(b, &of),
            });
            kids.push((id(p.slot), n));
            continue;
        }
        let Body::Items(all) = &p.body else {
            rest.parts.push(p.clone());
            continue;
        };
        let (here, others): (Vec<&Item>, Vec<&Item>) = all.items.iter().partition(|i| l.place(i.id).is_some_and(|p| p.at.is_some()));
        for i in here {
            kids.push((i.id, led(board(i), l)));
            if let (Some(pic), Some(_)) = (i.pic, l.place(i.id).and_then(|p| p.shows)) {
                kids.push((i.id.at(1), picture(pic, 1.0, 1.0).fill()));
            }
        }
        if !others.is_empty() {
            let items = others.into_iter().cloned().collect();
            rest.parts.push(Part { slot: p.slot, body: Body::Items(Items { items, ..all.clone() }) });
        }
    }
    if l.room_for(id("head")).is_some() {
        kids.push((id("head"), heading(page, Vec::new())));
    }
    if let (Some(_), Some(h)) = (l.room_for(id("hints")), hints(page)) {
        kids.push((id("hints"), h));
    }
    if let (Some(r), false) = (l.room_for(id("rest")), rest.parts.is_empty()) {
        let room = within(r);
        let all = rest.parts.iter().map(|p| part(&p.body, &room)).collect();
        kids.push((id("rest"), column(all).fill()));
    }
    let kids = kids.into_iter().map(|(at, n)| (at, if theme.panels && l.room_for(at).is_some() { n.plate(Plate::Panel) } else { n }));
    Some(on_scene(s, n, kids.collect()))
}

/// A node with the ways its place in a layout names.
pub fn led(mut n: Node, l: &crate::scene::Layout) -> Node {
    if let Some(p) = l.place(n.id) {
        for (way, to) in n.ways.iter_mut().zip(&p.ways).filter(|w| !w.1.is_empty()) {
            *way = id(to);
        }
    }
    n
}

/// Title, note and the way back on the left, and what is set for the whole
/// page on the right.
pub fn heading(page: &Page, right: Vec<Node>) -> Node {
    let mut kids = Vec::new();
    if let Some(word) = &page.back {
        kids.push(icon_button(BACK, Sign::Left, word).key(Action::Back));
    }
    let mut names = vec![title(&page.title)];
    if !page.note.is_empty() {
        names.push(note(&page.note));
    }
    kids.push(column(names).gap(0.0).wide());
    let left = row(kids).gap(20.0).wide();
    if right.is_empty() {
        return left;
    }
    turning(vec![left, turning(right).gap(20.0)]).gap(24.0)
}

/// The button pictures at the foot of a page.
pub fn hints(page: &Page) -> Option<Node> {
    if page.hints.is_empty() {
        return None;
    }
    Some(row(page.hints.iter().map(|(a, w)| hint(*a, w)).collect()).gap(28.0))
}

/// A start page as a column of buttons over whatever is behind.
fn menu(page: &Page, room: &Room, theme: &Theme) -> Node {
    let mut kids = vec![heading(page, Vec::new())];
    let mut foot: Vec<Node> = Vec::new();
    for p in &page.parts {
        match &p.body {
            Body::Items(l) => {
                let (small, main): (Vec<&Item>, Vec<&Item>) = l.items.iter().partition(|i| i.rank == Rank::Small);
                kids.extend(main.into_iter().map(|i| item_button(i, room)));
                if !small.is_empty() {
                    kids.push(grid(230.0, 4, small.into_iter().map(|i| item_button(i, room)).collect()));
                }
            }
            Body::Explain(n) => foot.push(explain(*n)),
            _ => {}
        }
    }
    let rim = if theme.panels { 2.0 * theme.look(Plate::Panel).pad_y } else { 0.0 };
    let list = scroll(page.id.at(1), column(kids)).height(Len::Fit).most(0.0, room.h - 32.0 - rim);
    let list = column(vec![list]).width(Len::Units(760.0f32.min(room.w - 40.0)));
    let list = if theme.panels { list.plate(Plate::Panel) } else { list };
    foot.extend(hints(page));
    let mut layers = vec![list.anchor(0.0, 0.5)];
    if !foot.is_empty() && room.w > 1400.0 {
        layers.push(column(foot).plate(Plate::Bubble).anchor(1.0, 1.0));
    }
    stack(layers).fill().pad(40.0, 16.0)
}

/// The last `lines` lines of a chat, if anybody has said something: each begins with a name in bold.
pub fn said(b: &Body, lines: usize) -> Option<String> {
    let Body::Story { text, .. } = b else { return None };
    let mut last: Vec<&str> = text.lines().rev().take_while(|l| l.starts_with('*')).take(lines).collect();
    last.reverse();
    (!last.is_empty()).then(|| last.join("\n"))
}

pub fn part(b: &Body, room: &Room) -> Node {
    match b {
        Body::Items(l) => item_cards(l, room),
        Body::Pick(k) => pick(k),
        Body::Options(o) => options_list(o, room, room.w),
        Body::Search { id, text, hint } => field(text, hint, 40).id(*id).key(Action::Search).least(300.0, 0.0),
        Body::People(p) => people(p),
        Body::Party(p) => {
            let w = room.w.min(560.0);
            crate::party::arrange(p, w, if room.h < 820.0 || w < 480.0 { 84.0 } else { 190.0 }, &Default::default())
        }
        Body::Story { title: t, text: x, pic } => {
            let mut kids = Vec::new();
            kids.extend(pic.map(|p| picture(p, 420.0, 200.0).wide()));
            kids.push(head(t));
            kids.push(rich(x));
            column(kids)
        }
        Body::Explain(n) => explain(*n),
        Body::Own(f) => f(room),
    }
}

pub fn pick(k: &Pick) -> Node {
    let names: Vec<&str> = k.names.iter().map(|n| &**n).collect();
    if k.tabs {
        return tabs(k.id, &names, k.at).help(&k.help);
    }
    let mut control = options(&names, k.at).id(k.id).help(&k.help);
    control.key = k.key;
    if k.name.is_empty() {
        return control;
    }
    row(vec![label(&k.name), control]).gap(16.0)
}

/// A question over the page, for `Ui::open_sheet`. The first button is where
/// the focus begins: let it be the harmless one.
pub fn dialog(name: &str, says: &str, buttons: Vec<Node>) -> Node {
    let mut buttons: Vec<Node> = buttons.into_iter().map(|b| b.wide()).collect();
    if let Some(b) = buttons.first_mut() {
        b.first = true;
    }
    let text = scroll("dialog text", rich(says)).height(Len::Fit).most(0.0, 460.0);
    column(vec![head(name), text, turning(buttons).gap(16.0)]).gap(22.0).least(560.0, 0.0).most(820.0, 0.0)
}

/// The options of a pick as things of their own, for skins that show them as
/// bookmarks, signs, toys. The events are those of [`pick`].
pub fn pick_items(k: &Pick, make: impl Fn(usize, &str) -> Node) -> Vec<Node> {
    let one = |(n, name): (usize, &Rc<str>)| {
        let node = press(k.id.at(n), make(n, name)).plate(Plate::Tab).picks(k.id, n, k.tabs).chosen(n == k.at);
        node.help(&k.help)
    };
    k.names.iter().enumerate().map(one).collect()
}

/// An item as a button with its name, note and sign.
pub fn item_button(i: &Item, _room: &Room) -> Node {
    let mut kids = Vec::new();
    if let Some(p) = i.pic {
        kids.push(picture(p, 96.0, 64.0));
    }
    if let Some(s) = if i.locked { Some(Sign::Lock) } else { i.sign } {
        kids.push(sign(s, if i.rank == Rank::Small { 30.0 } else { 44.0 }));
    }
    let name = label(&i.name).role(if i.rank == Rank::Main { Role::Head } else { Role::Label });
    let mut names = vec![name];
    if !i.note.is_empty() {
        names.push(note(&i.note));
    }
    kids.push(column(names).gap(0.0).wide());
    let mut n = press(i.id, row(kids)).plate(if i.rank == Rank::Main { Plate::Main } else { Plate::Button });
    if i.rank == Rank::Main {
        n = n.least(0.0, 96.0);
    }
    (n.key, n.hold, n.first, n.off) = (i.key, i.hold, i.first, i.locked);
    n.help(&i.help)
}

/// An item as a card with a picture.
pub fn item_card(i: &Item, chosen: bool) -> Node {
    let mut over = Vec::new();
    match i.pic {
        Some(p) => over.push(picture(p, 1.0, 1.0).fill()),
        None => over.push(space()),
    }
    if !i.badge.is_empty() {
        over.push(row(vec![label(&i.badge).centered()]).plate(Plate::Bubble).anchor(0.0, 0.0));
    }
    if i.locked {
        over.push(sign(Sign::Lock, 56.0).tone(Tone::Is([255; 4])).anchor(0.5, 0.5));
    }
    // room for two lines, so that all pictures are equally high
    let mut kids = vec![stack(over).fill(), label(&i.name).lines(2).centered().height(Len::Units(72.0))];
    kids.push(match i.progress {
        Some(p) => progress(p).wide(),
        None => note(&i.note).centered(),
    });
    let mut n = press(i.id, column(kids).gap(6.0)).plate(Plate::Card).chosen(chosen).fill();
    (n.hold, n.first, n.off) = (i.hold, i.first, i.locked);
    n.help(if i.help.is_empty() { &i.note } else { &i.help })
}

pub fn item_cards(l: &Items, room: &Room) -> Node {
    let (items, chosen) = (l.items.clone(), l.chosen);
    let w = if room.w < 1000.0 { 220.0 } else { 260.0 };
    let n = cards(l.id, items.len(), w, 268.0, move |i| item_card(&items[i], chosen == Some(i)));
    named(n, l)
}

/// The names over the columns of a list, and the list below them. Those rows end with [`cells`]; `rim`: so
/// much further to the right than usual.
pub fn headed(l: &Items, wide: f32, rim: f32, list: Node) -> Node {
    let columns = l.columns(wide);
    if columns.is_empty() {
        return list;
    }
    let named = |h: &Head| note(&h.name).tone(if h.sorts { Tone::Ink } else { Tone::Note });
    let first = press(l.titles[0].id, row(vec![named(&l.titles[0])])).wide();
    let others = columns.iter().map(|h| press(h.id, row(vec![named(h).right().wide()])).width(Len::Units(h.wide)));
    let mut over = row([first].into_iter().chain(others).collect()).gap(GAP);
    over.heads = Some(l.sorted && letters(l.items.iter().map(|i| &*i.name)).len() > 1);
    over.pad.right = -rim;
    column(vec![over, list.tall()]).gap(4.0).fill()
}

/// Between the columns of a list.
const GAP: f32 = 16.0;

/// What stands in the columns of a list, at the end of a row; `None`: there are none.
pub fn cells(i: &Item, columns: &[Head]) -> Option<Node> {
    let one = |(h, s): (&Head, &Rc<str>)| note(s).right().width(Len::Units(h.wide));
    let all: Vec<Node> = columns.iter().zip(i.cells.iter()).map(one).collect();
    let wide = columns.iter().map(|h| h.wide).sum::<f32>() + GAP * columns.len().saturating_sub(1) as f32;
    (!all.is_empty()).then(|| row(all).gap(GAP).width(Len::Units(wide)))
}

/// The picture of an item in a row: of a map nothing is missing, and it has all the height.
pub fn thumb(i: &Item, p: Pic, w: f32, h: f32) -> Node {
    if i.map { picture(p, w, h + 8.0).fitted(Fit::Land) } else { picture(p, w, h) }
}

/// Rows with such pictures have so much less above and below them.
pub fn trimmed(i: &Item, mut n: Node) -> Node {
    if i.map && i.pic.is_some() {
        (n.pad.top, n.pad.bottom) = (n.pad.top - 4.0, n.pad.bottom - 4.0);
    }
    n
}

/// An item as one line, for long lists.
pub fn item_line(i: &Item, chosen: bool) -> Node {
    columned(i, chosen, &[])
}

fn columned(i: &Item, chosen: bool, columns: &[Head]) -> Node {
    let mut kids = Vec::new();
    if !i.badge.is_empty() {
        kids.push(label(&i.badge).tone(Tone::Accent).width(Len::Units(44.0)));
    }
    if let Some(p) = i.pic {
        kids.push(thumb(i, p, 78.0, 48.0).spare());
    }
    kids.push(label(&i.name).wide());
    let lock = i.locked.then(|| sign(Sign::Lock, 32.0));
    if let Some(n) = cells(i, columns) {
        // (no sign pushes the columns aside)
        kids.extend(lock.into_iter().chain([n]));
    } else {
        kids.extend((!i.note.is_empty()).then(|| note(&i.note).right().spare()));
        kids.extend(lock);
    }
    let mut n = press(i.id, row(kids)).plate(Plate::Row).chosen(chosen);
    (n.hold, n.off) = (i.hold, i.locked);
    trimmed(i, n).help(&i.help)
}

/// A list about so `wide`.
pub fn item_lines(l: &Items, wide: f32) -> Node {
    let (items, chosen, columns) = (l.items.clone(), l.chosen, l.columns(wide).to_vec());
    let mut n = rows(l.id, items.len(), 64.0, move |i| columned(&items[i], chosen == Some(i), &columns)).gap(6.0);
    if l.sorted
        && let Kind::Rows(r) = &mut n.kind
    {
        r.letters = letters(l.items.iter().map(|i| &*i.name));
    }
    headed(l, wide, 0.0, named(n, l))
}

fn named(mut n: Node, l: &Items) -> Node {
    if let Kind::Rows(r) = &mut n.kind {
        r.ids = l.items.iter().map(|i| i.id).collect();
        r.chosen = l.chosen;
        r.steady |= !l.titles.is_empty();
    }
    n
}

/// Items at their places on a map or picture. `size`: of the whole in units,
/// `None`: as large as there is room.
pub fn item_places(l: &Items, pic: Option<crate::draw::Pic>, size: Option<(f32, f32)>, make: impl Fn(&Item) -> Node) -> Node {
    let kids = l.items.iter().map(|i| (i.place.unwrap_or((0.5, 0.5)), make(i))).collect();
    let mut n = places(l.id, kids);
    if let Kind::Places(p) = &mut n.kind {
        (p.pic, p.size) = (pic, size);
    }
    n
}

/// The control of an entry.
pub fn control(v: &Value) -> Node {
    match v {
        Value::Switch(on) => switch(*on),
        Value::Choice { names, at } => Node::new(Kind::Choice { names: names.clone(), at: *at, open: false, tabs: false }),
        Value::Few { names, at } => Node::new(Kind::Choice { names: names.clone(), at: *at, open: true, tabs: false }),
        Value::Slider { v, from, to, step, unit } => slider_in(unit, *v, *from, *to, *step),
        Value::Keys { chords, pad, waiting } => {
            Node::new(Kind::Keys { chords: chords.clone(), pad: *pad, waiting: waiting.clone() })
        }
        Value::Text { text, hint, most } => field(text, hint, *most),
        Value::Press(name) => label(name).right(),
        Value::Head => space(),
    }
}

/// The control of an entry, with the entry's name for events.
pub fn control_of(e: &Entry) -> Node {
    Node { fine: e.fine, ..control(&e.value) }.id(e.id)
}

/// The button that takes the change of an entry back, or the room for it.
pub fn undo_of(e: &Entry) -> Option<Node> {
    const ROOM: Len = Len::Units(56.0);
    let (id, help) = e.undo.as_ref()?;
    if !e.changed || e.off {
        return Some(space().width(ROOM).height(Len::Fit).thumb());
    }
    let inside = row(vec![sign(Sign::Undo, 28.0).tone(Tone::Accent)]).align(Align::Center, Align::Center);
    Some(press(*id, inside).plate(Plate::Quiet).pad(-6.0, -6.0).width(ROOM).thumb().help(help))
}

/// A quiet word beside a name, with its sign: the same in every look.
pub fn mark(s: Sign, word: &str) -> Node {
    let sign = sign(s, 24.0).tone(Tone::Accent);
    if word.is_empty() { sign } else { row(vec![sign, note(word).lines(1)]).gap(6.0) }
}

/// A line of the options, with what stands below it. Under each other they all end at the same edge.
pub fn entry(e: &Entry) -> Node {
    noted(together(entry_alone(e)), e)
}

/// The signs of a line stay beside its name where what is set goes below it.
fn together(mut n: Node) -> Node {
    if matches!(n.kind, Kind::Row { turns: true }) && n.kids.len() > 2 {
        let set = n.kids.pop();
        n.kids = vec![row(std::mem::take(&mut n.kids)).gap(20.0).wide()];
        n.kids.extend(set);
    }
    n
}

/// How high what stands below a line is at most, and how wide its letters are: for looks that count before
/// they arrange. `w`: of the line.
pub fn note_h(e: &Entry, w: f32, lines_of: impl Fn(&str, f32, f32) -> u16) -> f32 {
    if e.note.is_empty() { 0.0 } else { f32::from(lines_of(&e.note, 26.0, (w - 36.0) * 0.96).clamp(1, NOTED)) * 34.0 + 6.0 }
}

/// Lines of a note below a line of the options, at most.
const NOTED: u16 = 4;

/// Puts what stands below a line under it, on the same plate.
pub fn noted(mut n: Node, e: &Entry) -> Node {
    if e.note.is_empty() {
        return n;
    }
    let kids = std::mem::take(&mut n.kids);
    let line = if let Value::Press(_) = e.value { row(kids) } else { turning(kids) };
    let words = note(&e.note).lines(NOTED).begun().wide();
    let both = column(vec![line.gap(20.0).wide(), words]).gap(2.0);
    (n.kind, n.kids, n.align, n.gap) = (both.kind, both.kids, both.align, both.gap);
    n
}

/// A line without that, for looks that add something to it.
pub fn entry_alone(e: &Entry) -> Node {
    if let Value::Head = e.value {
        return head(&e.name);
    }
    let mut kids = vec![label(&e.name).lines(2).wide()];
    if let Some((s, word)) = &e.mark {
        kids.push(mark(*s, word));
    }
    if e.changed && e.undo.is_none() {
        kids.push(sign(Sign::Star, 26.0).tone(Tone::Accent));
    }
    let n = if let Value::Press(_) = e.value {
        kids.push(control(&e.value));
        kids.extend(e.folds.map(|open| sign(if open { Sign::Up } else { Sign::Down }, 26.0)));
        press(e.id, row(kids))
    } else {
        let c = control_of(e);
        // choices are equally wide, so that their arrows stand in line
        let c = if let Value::Choice { .. } | Value::Few { .. } = e.value { c.least(400.0, 0.0) } else { c };
        // (the button that takes the change back stays beside it)
        kids.push(match undo_of(e) {
            Some(back) => row(vec![if let Value::Switch(_) = e.value { c } else { c.wide() }, back]).gap(20.0),
            None => c,
        });
        // under the name where there is no room beside it
        Node { holds: true, ..turning(kids) }
    };
    n.plate(Plate::Row).gap(20.0).off(e.off).help(&e.help)
}

/// From this width on a list of options has room for what each of them does.
pub const TELLS: f32 = 2100.0;

/// So wide is a list with room for that between a name and what is set, or for two columns.
const WIDE: f32 = 1120.0;

/// Whether a list of this width says beside every name what it does. Not where most say the same,
/// as the keys do: that is told once, below the list.
pub fn tells(all: &[Entry], room: &Room, w: f32) -> bool {
    let mut helps: Vec<&str> = all.iter().map(|e| &*e.help).filter(|h| !h.is_empty()).collect();
    let said = helps.len();
    helps.sort_unstable();
    helps.dedup();
    room.w >= TELLS && w >= WIDE && helps.len() * 2 > said
}

/// Whether a page has so many ways to narrow its list down that they would leave little of the list:
/// then they wait behind their button.
pub fn many_filters(page: &Page) -> bool {
    matches!(page.part("filter"), Some(Body::Options(o)) if o.len() > 4)
}

/// The lines of a list, with what each of them does between its name and what is set, where the
/// list, `w` units wide, has room for it.
pub fn entries(all: &[Entry], room: &Room, w: f32) -> Vec<Node> {
    entries_in(all, room, w, |n| n)
}

/// The same, each of them dressed by the look. A long list of names that need no more words has two
/// columns in a wide window.
pub fn entries_in(all: &[Entry], room: &Room, w: f32, dress: impl Fn(Node) -> Node) -> Vec<Node> {
    // (all of them or none)
    let tells = tells(all, room, w);
    let line = |e: &Entry| {
        let mut n = entry_alone(e);
        if tells && !e.help.is_empty() && !matches!(e.value, Value::Head) {
            // all of them begin at the same place, whatever there is to set, and none is left out
            // while those around it have room
            let least = if matches!(e.value, Value::Switch(_) | Value::Press(_)) { 660.0 } else { 360.0 };
            let name = n.kids.remove(0).lines(3).width(Len::Part(0.26));
            // (whoever is at it reads all of it below the list)
            let does = note(&e.help).lines(4).begun().wide().least(least, 0.0).spare();
            n.kids.splice(0..0, [name, does]);
        } else {
            n = together(n);
        }
        noted(dress(n), e)
    };
    if tells || room.w < TELLS || w < WIDE || all.len() < MANY {
        return all.iter().map(line).collect();
    }
    let mut out = Vec::new();
    for some in all.chunk_by(|_, b| !matches!(b.value, Value::Head)) {
        let head = some.first().filter(|e| matches!(e.value, Value::Head));
        out.extend(head.map(&line));
        let mut left: Vec<Node> = some.iter().skip(head.iter().count()).map(&line).collect();
        let right = left.split_off(left.len().div_ceil(2));
        if right.is_empty() {
            out.extend(left);
        } else {
            // (a few long names take two lines for it, most stay as they are)
            let half = |n: Vec<Node>| column(n.into_iter().map(Node::late).collect()).gap(4.0).wide().least(820.0, 0.0);
            out.push(turning(vec![half(left), half(right)]).late().align(Align::Stretch, Align::Start).gap(44.0));
        }
    }
    out
}

/// From so many lines on they stand in two columns.
const MANY: usize = 12;

pub fn options_list(all: &Rc<[Entry]>, room: &Room, w: f32) -> Node {
    scroll("options", column(entries(all, room, w)).gap(6.0))
}

pub fn people(p: &People) -> Node {
    people_with(p, &|_| None)
}

/// The same with a picture of the skin's own in the first column of some rows: of another machine
/// ([`Who::House`](crate::page::Who)), or of whoever sits there. At most 44 units high.
pub fn people_with(p: &People, first: &dyn Fn(&Person) -> Option<Node>) -> Node {
    let rows = p.rows.iter().map(|r| {
        let mut mine = r.seat;
        let mut own = first(r);
        let cells = r.cells.iter().zip(&p.columns).enumerate().map(|(at, (c, column))| {
            if let Some(n) = own.take() {
                return n;
            }
            // (another machine can have more to say than its name, such as since when it is known; several
            // people at one place are too long for a line of a screen held upright; and the name of a
            // thing stands nowhere else: three, where many columns leave little of it)
            let long = matches!(c, Cell::Press { name, .. } if name.chars().count() > 30);
            let lines = match r.who {
                Who::House(_) => 2,
                Who::Nobody => 3,
                _ if long => 2,
                _ => 1,
            };
            let mut n = cell(c, lines, r.under(at));
            if let Kind::Text(t) = &mut n.kind {
                t.align = column.align;
            }
            // everybody begins at their own place
            if n.press { n.begins(mine.take()) } else { n }
        });
        // what can be pressed fills its row
        let mut n = row(cells.collect()).plate(Plate::Row).pad(0.0, -6.0);
        n.id = r.id;
        n
    });
    table(p.id, p.columns.clone(), rows.collect())
}

/// `lines`: so many a name that can be pressed may take where there is little room.
fn cell(c: &Cell, lines: u16, under: Option<&Under>) -> Node {
    match c {
        Cell::Empty => space().height(Len::Fit),
        Cell::Name(s) => with_under(label(s), under),
        Cell::Note(s) => with_under(note(s).lines(2).roomy(), under),
        Cell::Number(s) => number(s),
        Cell::Sign(s) => sign(*s, 34.0),
        Cell::Place { number, color } => disc(*color, *number),
        Cell::Press { id, name, help } => press(*id, row(vec![with_under(label(name).lines(lines).roomy(), under).wide()])).plate(Plate::Quiet).help(help),
    }
}

/// The note of an item, with the flask before it where something is still being tried out.
pub fn note_of(i: &Item, lines: u16) -> Node {
    let n = note(&i.note).lines(lines);
    match i.sign {
        Some(Sign::Trial) => row(vec![sign(Sign::Trial, 22.0), n]).gap(6.0),
        _ => n,
    }
}

/// A name with the small words that belong below it, if there are any.
pub fn with_under(name: Node, under: Option<&Under>) -> Node {
    let Some(u) = under else { return name };
    let mut said: Vec<Node> = u.sign.map(|s| sign(s, 22.0)).into_iter().collect();
    said.push(note(&u.text).lines(2).wide());
    column(vec![name, row(said).gap(6.0)]).gap(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wide_list_says_more_or_has_two_columns() {
        let room = |w: f32| Room { w, h: 1600.0, touch: false, finger: 0.0, fine: 1.0, screen: crate::geom::Rect::new(0.0, 0.0, w, 1600.0) };
        let some = |n: usize, help: &dyn Fn(usize) -> String| -> Vec<Entry> {
            (0..n).map(|i| Entry::new(id("line").at(i), "A name", &help(i), Value::Switch(true))).collect()
        };
        let words = |n: &Node| n.kids.iter().filter(|k| matches!(k.kind, Kind::Text(_))).count();
        // each of them says something else: it stands beside the name
        let told = some(14, &|i| format!("What number {i} does"));
        assert!(entries(&told, &room(3000.0), 3000.0).iter().all(|n| words(n) == 2));
        assert!(entries(&told, &room(1920.0), 1920.0).iter().all(|n| words(n) == 1));
        // none of them in a narrow one
        assert!(entries(&told, &room(3000.0), 900.0).iter().all(|n| words(n) == 1));
        // all say the same, which is told once below them: two columns, a head over both
        let mut same = some(15, &|_| "Press it, then the new key".into());
        same[0].value = Value::Head;
        let wide = entries(&same, &room(3000.0), 3000.0);
        assert_eq!(wide.len(), 2);
        assert_eq!(wide[1].kids.iter().map(|c| c.kids.len()).collect::<Vec<_>>(), [7, 7]);
        assert_eq!(entries(&same, &room(1920.0), 1920.0).len(), 15);
        assert_eq!(entries(&same, &room(3000.0), 900.0).len(), 15);
        // a few lines are seen at once anyway
        assert_eq!(entries(&same[..6], &room(3000.0), 3000.0).len(), 6);
    }
}
