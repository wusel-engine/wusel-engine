// SPDX-License-Identifier: GPL-3.0-or-later

//! An arrangement for every page of this crate that works on every screen, and
//! the check that a skin has not forgotten anything.
//!
//! Where there is room the things stand in the middle, what is known about
//! them and what can be done beside them. Where there is not, only the middle
//! and the most important button stay; everything else is behind one button
//! ([`behind`]`("*")`).

pub mod begin;
pub(crate) mod blocks;
pub mod front;
mod journey;
mod newest;
mod others;

use crate::{
    before, choice,
    menu::behind,
    pages::saving::{BESIDE, MAP_LIST},
};
use std::{borrow::Cow, collections::HashSet, rc::Rc};
use wusel_input::{action::Action, draw::Image};
use wusel_ui::{
    draw::{List, Pic, State},
    geom::{Rect, Sides},
    node::*,
    packed::Picture,
    page::*,
    party,
    screen::Room,
    skin::{self, Backdrop, Go, Skin},
    theme::{Plate, Role, Theme},
};

/// A skin that does not have to arrange everything: pages it leaves out, and
/// those it leaves something out of, stand as this module says.
///
/// The second: where its pictures come from, if somebody keeps them.
pub struct Usual(pub Rc<dyn Skin>, pub Option<Pictures>);

pub type Pictures = Box<dyn Fn() -> Vec<(Pic, Picture)>>;

impl Skin for Usual {
    fn theme(&self) -> &Theme {
        self.0.theme()
    }

    fn theme_of(&self, kind: &str) -> Option<&Theme> {
        match kind {
            // (no game is open yet: they look the same whatever the menus look like)
            _ if before::is(kind) => Some(before::theme()),
            STANDING => Some(self.0.theme_of(kind).unwrap_or(standing_theme())),
            TIMELINE => Some(self.0.theme_of(kind).unwrap_or(timeline_theme())),
            _ => self.0.theme_of(kind),
        }
    }

    fn arrange(&self, page: &Page, room: &Room) -> Option<Node> {
        // (beside a window of the match every look has only its sheet and its buttons)
        match &*page.kind {
            crate::menu::BESIDE => return Some(space()),
            // (they belong to none of them)
            choice::KIND => return Some(before::games(page, room)),
            before::KIND => return Some(before::arrange(page, room)),
            before::ASKING => return Some(before::ask(page, room)),
            crate::pages::which_ground::KIND => return before::settling(page, room),
            before::NAMES => return Some(sheet(&Page { kind: "choose".into(), ..page.clone() }, room)),
            "house" => return Some(house(page, room)),
            "saving" => return Some(saving(page, room)),
            STANDING => return Some(standing(page, room)),
            AFTER_IT => return Some(after_window(page, room, self.0.theme_of(&page.kind).unwrap_or(self.theme()))),
            TYPING => return Some(typing(page, room)),
            VOTING => return Some(voting(page, room)),
            CIRCLING => return Some(circling(page, room)),
            TIMELINE => return Some(crate::land::arrange(page, room, self.0.theme_of(TIMELINE).unwrap_or(timeline_theme()))),
            // (a look may have a place for it among its other pages)
            "help" if self.0.builds(page) => {}
            "help" | HELPING => return Some(helping(page, room, self.0.theme_of(&page.kind).unwrap_or(self.theme()))),
            _ => {}
        }
        // (much to read, and a bar: that is the same in every look that has not built it itself)
        let newer = page.id == id("update") && !self.0.builds(page);
        if newer && !self.0.frames() {
            return Some(newest::arrange(page, room, self.0.theme_of(&page.kind).unwrap_or(self.theme())));
        }
        let own = newer.then(|| newest::page(page, self.theme()));
        let page = own.as_ref().unwrap_or(page);
        // (with the largest letters a long help leaves so little that no look has room for its own frame)
        let bare = page.told.is_some() && room.h < 400.0;
        if !bare && let Some(n) = self.0.arrange(page, room) {
            let lost = forgotten(page, &n);
            if lost.is_empty() {
                return Some(n);
            }
            log::warn!("the skin forgets {} on the page {}", lost.join(", "), page.kind);
        }
        Some(match &*page.kind {
            "files" => crate::first::arrange(page, room, &*self.0),
            _ => {
                let n = arrange(page, room, self.theme());
                match self.0.below(page, room) {
                    Some(below) => stack(vec![below, n]).fill(),
                    None => n,
                }
            }
        })
    }

    fn backdrop(&self, page: &Page) -> Backdrop {
        if ["land", TIMELINE, "choosing", "saving", STANDING, AFTER_IT, HELPING, TYPING, VOTING, crate::menu::BESIDE].contains(&&*page.kind) {
            return Backdrop::Clear;
        }
        if before::is(&page.kind) {
            return Backdrop::Picture(choice::ground().into());
        }
        self.0.backdrop(page)
    }

    fn ground(&self, room: &Room, high: f32) -> Option<Node> {
        self.0.ground(room, high)
    }

    fn dark(&self) -> [u8; 3] {
        self.0.dark()
    }

    fn builds(&self, page: &Page) -> bool {
        self.0.builds(page)
    }

    fn frames(&self) -> bool {
        self.0.frames()
    }

    fn go(&self, from: &str, to: &str) -> Go {
        self.0.go(from, to)
    }

    fn motion(&self, go: Go, t: f32, leaving: bool, back: bool, screen: Rect) -> State {
        self.0.motion(go, t, leaving, back, screen)
    }

    fn alive(&self, list: &mut List, now: f64, calm: bool) -> f64 {
        self.0.alive(list, now, calm)
    }

    fn window(&self) -> Option<(f32, f32)> {
        self.0.window()
    }

    fn behind(&self, seen: f32) {
        self.0.behind(seen);
    }

    fn emblem(&self, of: Id, there: bool) -> Option<Pic> {
        self.0.emblem(of, there)
    }

    fn fonts(&self) -> Vec<(String, Cow<'static, [u8]>)> {
        self.0.fonts().into_iter().chain(choice::fonts()).collect()
    }

    fn pictures(&self) -> Vec<(String, Image)> {
        self.0.pictures()
    }

    fn packed(&self) -> Vec<(Pic, Picture)> {
        self.1.as_ref().map_or_else(|| self.0.packed(), |kept| kept())
    }

    fn files(&self) -> Vec<(String, wusel_ui::files::Bytes)> {
        self.0.files().into_iter().chain(choice::files()).collect()
    }

    fn first(&self, page: &Page, room: &Room) -> Vec<String> {
        if before::is(&page.kind) {
            return choice::first(page);
        }
        self.0.first(page, room)
    }
}

// ---- nothing may be lost ----

#[derive(Default)]
struct Seen {
    ids: HashSet<Id>,
    texts: HashSet<Rc<str>>,
}

fn walk(n: &Node, seen: &mut Seen) {
    seen.ids.insert(n.id);
    seen.ids.extend(n.picks.map(|p| p.id));
    match &n.kind {
        Kind::Text(t) => _ = seen.texts.insert(t.text.clone()),
        Kind::Rows(r) if r.ids.is_empty() => (0..r.count.min(300)).for_each(|i| walk(&(r.row)(i), seen)),
        Kind::Rows(r) => seen.ids.extend(r.ids.iter()),
        _ => {}
    }
    n.kids.iter().for_each(|k| walk(k, seen));
}

/// Slots of a page that neither stand in this arrangement nor have a button
/// that opens them, and `back` if the way back is missing.
pub fn forgotten(page: &Page, all: &Node) -> Vec<&'static str> {
    let mut seen = Seen::default();
    walk(all, &mut seen);
    let there = |id: Id| seen.ids.contains(&id);
    let centre = ["list", "main", "people", "tabs"];
    let part = |p: &Part| {
        if there(behind(p.slot)) || (there(behind("*")) && !centre.contains(&p.slot)) {
            return true;
        }
        match &p.body {
            // the list itself: it is shown as something of its own, such as a road
            // (a bar with its words is nothing to press, so it may have no name; nor is a line that says how it is with something)
            // (what cannot be done now is there only to keep its place beside a list)
            Body::Items(l) => {
                let held = |i: &Item| i.locked && p.slot == "act" && i.rank != Rank::Main && i.help.is_empty() && page.is_steady();
                there(l.id) || l.items.iter().all(|i| there(i.id) || held(i) || (i.progress.is_some() || p.slot == "rows") && seen.texts.contains(&i.name))
            }
            // (the maps stand beside their savegames, or here)
            Body::Pick(k) => there(k.id) || p.slot == "map" && there(MAP_LIST.into()),
            Body::Options(o) => o.iter().all(|e| matches!(e.value, Value::Head) || there(e.id)),
            Body::Search { id, .. } => there(*id),
            Body::Party(p) => there(p.id),
            Body::People(p) => p.rows.iter().flat_map(|r| &r.cells).all(|c| if let Cell::Press { id, .. } = c { there(*id) } else { true }),
            Body::Story { title, text, .. } => {
                let shown = |t: &Rc<str>| t.is_empty() || seen.texts.iter().any(|s| s.contains(&**t) || (s.len() > 20 && t.contains(&**s)));
                // (what one of the campaigns is about stands on its own page, too)
                let packs = || matches!(page.part("packs"), Some(Body::Pick(k)) if there(k.id));
                shown(title) || shown(text) || &*page.kind == "campaigns" && packs()
            }
            // help also appears next to what it is about
            Body::Explain(_) | Body::Own(_) => true,
        }
    };
    let mut lost: Vec<&str> = page.parts.iter().filter(|p| !part(p)).map(|p| p.slot).collect();
    if page.back.is_some() && !there(BACK) && !["choose", "seat", "message", "behind", before::ASKING, before::NAMES].contains(&&*page.kind) {
        lost.push("back");
    }
    lost
}

// ---- pieces, for skins as well ----

/// An item as one line, with its sign and how far it is.
pub fn line(i: &Item, chosen: bool) -> Node {
    turning_line(i, chosen, 1, &[])
}

/// The same with a name that may go on below, for lists whose lines can be of different heights.
fn turning_line(i: &Item, chosen: bool, most: u16, columns: &[Head]) -> Node {
    let mut kids = Vec::new();
    if !i.badge.is_empty() {
        // on the plate of what is chosen the accent cannot be read
        kids.push(label(&i.badge).tone(if chosen { Tone::Ink } else { Tone::Accent }).least(44.0, 0.0));
    }
    if let Some(p) = i.pic {
        kids.push(skin::thumb(i, p, 78.0, 48.0).spare());
    }
    // beside a badge there is less room: a long name goes on below
    let turns = if i.name.chars().count() > if i.badge.is_empty() { 22 } else { 12 } { most } else { 1 };
    let name = label(&i.name).lines(turns);
    // (that something is still being tried out has to be read in a narrow list, too)
    let below = most > 1 && i.sign == Some(Sign::Trial) && i.progress.is_none() && !i.note.is_empty();
    kids.push(if below { column(vec![name, note(&i.note).lines(2)]).gap(0.0) } else { name }.width(Len::Fill(1.6)));
    if let (false, Some(n)) = (columns.is_empty(), kids.last_mut()) {
        n.brief = true;
    }
    let cells = skin::cells(i, columns);
    match i.progress {
        _ if below => {}
        Some(p) => kids.push(progress(p).width(Len::Units(150.0)).spare()),
        None if cells.is_some() => {}
        None if !i.note.is_empty() => kids.push(note(&i.note).right().width(Len::Fill(1.0)).spare()),
        None => {}
    }
    kids.extend(mark(i).map(|s| sign(s, 32.0)));
    // (behind the sign, which would push them aside)
    kids.extend(cells.filter(|_| i.progress.is_none()));
    skin::trimmed(i, held(i, press(i.id, row(kids)).plate(Plate::Row).chosen(chosen))).help(&i.help)
}

/// Something with a picture that is on (then it has its check mark) or off.
fn tile(i: &Item) -> Node {
    let on = i.sign == Some(Sign::Check);
    let words = [Some(label(&i.name).lines(2)), (!i.note.is_empty()).then(|| note(&i.note).lines(2))];
    let mut kids: Vec<Node> = i.pic.map(|p| skin::thumb(i, p, 56.0, 56.0).own(Align::Center)).into_iter().collect();
    kids.push(column(words.into_iter().flatten().collect()).gap(0.0).wide().own(Align::Center));
    kids.extend(mark(i).map(|s| sign(s, 28.0).own(Align::Center)));
    held(i, press(i.id, row(kids).gap(10.0))).plate(Plate::Row).chosen(on).help(&i.help)
}

fn mark(i: &Item) -> Option<Sign> {
    if i.locked { Some(Sign::Lock) } else { i.sign }
}

pub(crate) fn held(i: &Item, mut n: Node) -> Node {
    (n.key, n.hold, n.first, n.off) = (i.key, i.hold, i.first, i.locked);
    n
}

/// A long list as lines, about so `wide`, made when they come into view.
pub fn lines(l: &Items, wide: f32) -> Node {
    let (items, chosen, columns) = (l.items.clone(), l.chosen, l.columns(wide));
    let mut n = rows(l.id, items.len(), 64.0, move |i| turning_line(&items[i], chosen == Some(i), 1, &columns)).gap(6.0);
    if let Kind::Rows(r) = &mut n.kind {
        r.ids = l.items.iter().map(|i| i.id).collect();
        r.chosen = l.chosen;
        r.steady = !l.columns(wide).is_empty();
        if l.sorted {
            r.letters = letters(l.items.iter().map(|i| &*i.name));
        }
    }
    skin::headed(l, wide, 0.0, n)
}

/// How long the longest line below a name is.
fn longest_note(l: &Items) -> usize {
    l.items.iter().map(|i| i.note.chars().count()).max().unwrap_or(0)
}

/// Things with pictures that are worth looking at.
pub fn shelf(l: &Items, room: &Room) -> Node {
    let (items, chosen) = (l.items.clone(), l.chosen);
    let longest = items.iter().map(|i| i.name.chars().count()).max().unwrap_or(0);
    // (lines of the names, how high they are, and the whole card)
    let (most, names, high) = match longest {
        0..=24 => (3, 72.0, 268.0),
        25..=44 => (3, 104.0, 300.0),
        _ => (4, 138.0, 334.0),
    };
    let card = move |i: usize| {
        let mut n = skin::item_card(&items[i], chosen == Some(i));
        // names of campaigns can be long, and all pictures equally high
        if let Some(name) = n.kids.get_mut(1) {
            *name = label(&items[i].name).lines(most).centered().height(Len::Units(names));
        }
        // the card of the toolkit shows a lock only on what cannot be pressed
        if let (Some(s), false) = (items[i].sign, items[i].locked)
            && let Some(pic) = n.kids.first_mut()
        {
            pic.kids.push(row(vec![sign(s, 34.0)]).plate(Plate::Bubble).anchor(1.0, 0.0));
        }
        n
    };
    let w = match () {
        _ if room.w < 1000.0 => 220.0,
        _ if longest > 44 => 330.0,
        _ if longest_note(l) > 17 => 292.0,
        _ => 260.0,
    };
    let mut n = cards(l.id, l.items.len(), w, high, card);
    if let Kind::Rows(r) = &mut n.kind {
        r.ids = l.items.iter().map(|i| i.id).collect();
        r.chosen = l.chosen;
    }
    n
}

/// A name of more letters may take two lines of a button.
const TURNS: usize = 16;

/// A button; `low`: without more height than it needs.
pub(crate) fn button(i: &Item, low: bool) -> Node {
    let main = i.rank == Rank::Main && !low;
    let mut kids = Vec::new();
    if let Some(p) = i.pic {
        kids.push(picture(p, 96.0, 64.0).spare());
    }
    kids.extend(mark(i).map(|s| sign(s, if main { 44.0 } else { 30.0 })));
    // a short name gets smaller rather than turn at a space
    let turns = if i.name.chars().count() > TURNS { 2 } else { 1 };
    let mut names = vec![label(&i.name).role(if main { Role::Head } else { Role::Label }).lines(turns)];
    let hidden = low && i.rank == Rank::Main;
    if !i.note.is_empty() && !hidden {
        names.push(note(&i.note).lines(3));
    }
    if let Some(p) = i.progress {
        names.push(progress(p).wide());
    }
    kids.push(column(names).gap(0.0).wide());
    let n = press(i.id, row(kids)).plate(if i.rank == Rank::Main { Plate::Main } else { Plate::Button });
    let n = if main { n.least(0.0, 92.0) } else { n };
    // what is in the way of a match has to be said somewhere
    let help = if i.help.is_empty() || (hidden && !i.note.is_empty()) { &i.note } else { &i.help };
    held(i, n).help(help)
}

/// A name of two lines that gets the room both of them need: two such buttons have no room beside
/// each other in a narrow column.
fn with_room(mut n: Node) -> Node {
    n.roomy |= matches!(&n.kind, Kind::Text(t) if t.lines > 1);
    n.kids = n.kids.into_iter().map(with_room).collect();
    n
}

/// The first button over the others.
fn buttons(l: &Items, low: bool) -> Node {
    let (small, main): (Vec<&Item>, Vec<&Item>) = l.items.iter().partition(|i| i.rank == Rank::Small);
    let mut kids: Vec<Node> = main.into_iter().map(|i| button(i, low)).collect();
    if !small.is_empty() {
        kids.push(grid(200.0, 2, small.into_iter().map(|i| button(i, low)).collect()).gap(10.0));
    }
    column(kids).gap(10.0)
}

/// Side by side, none of them higher than its name.
fn in_a_line(l: &Items) -> Node {
    turning(l.items.iter().map(|i| button(i, true).least(200.0, 0.0)).collect()).gap(12.0)
}

fn story(title: &Rc<str>, text: &Rc<str>, pic: Option<wusel_ui::draw::Pic>, high: f32) -> Node {
    let mut kids: Vec<Node> = pic.map(|p| picture(p, 420.0, high).wide()).into_iter().collect();
    if !title.is_empty() {
        kids.push(head(title).lines(2));
    }
    if !text.is_empty() {
        kids.push(rich(text));
    }
    column(kids)
}

/// The same beside a list ([`Page::is_steady`]): whoever goes from one to the next finds everything
/// where it was. What there is to read moves in a window of its own, and begins at its top.
fn steady_story((title, text, pic): (&Rc<str>, &Rc<str>, Option<wusel_ui::draw::Pic>), page: &Page, room: &Room, many: bool) -> Node {
    // (with little room, or above `many` buttons, the picture moves with the words, or two lines of these would be left)
    let low = many || room.h < if room.finger > 64.0 { 1250.0 } else { 1040.0 } || is_held(room);
    let roomy = room.h >= 1200.0;
    let high = if many && room.h < 940.0 { 80.0 } else if low || roomy { story_high(room, room.h < 820.0) } else { 150.0 };
    let mut kids: Vec<Node> = Vec::new();
    match pic {
        Some(p) => kids.push(picture(p, 420.0, high).fitted(if ["maps", "library", "map-sources", "campaign", "plans"].contains(&&*page.kind) { Fit::Land } else { Fit::Cover }).wide()),
        // (an empty place would be all there is to see above many buttons)
        None if page.is_pictured() && (!many || is_held(room)) => kids.push(space().height(Len::Units(high))),
        None => {}
    }
    // (the list has the whole name as well)
    kids.push(if low || roomy { head(title).lines(2).steady() } else { head(title).lines(1).brief() });
    let own = page.id.at(5).at(wusel_ui::node::id(title).0 as usize);
    if low {
        kids.push(rich(text));
        return scroll(own, column(kids)).steady();
    }
    kids.push(scroll(own, rich(text)).steady());
    column(kids).fill()
}

/// A picture of which nothing is cut off.
fn whole(pic: wusel_ui::draw::Pic, w: f32, h: f32) -> Node {
    let mut n = picture(pic, w, h);
    if let Kind::Picture { fit, .. } = &mut n.kind {
        *fit = Fit::Whole;
    }
    n
}

/// The map that somebody is making while they turn its settings: nothing of it is missing, and what
/// is said about it stands beside it where `w` has room for both.
fn new_map(title: &Rc<str>, text: &Rc<str>, pic: wusel_ui::draw::Pic, w: f32, room: &Room) -> Node {
    let mut said = vec![head(title).lines(2)];
    if !text.is_empty() {
        said.push(rich(text));
    }
    if w < 560.0 {
        said.insert(0, whole(pic, w.min(420.0), (room.h * 0.32).clamp(140.0, 240.0)).wide());
        return column(said);
    }
    // (some maps are drawn slanted, and half as wide again)
    let wide = (w * 0.55).min(420.0).min(room.h * 0.48);
    row(vec![whole(pic, wide, wide / 1.5), column(said).wide()]).gap(18.0).align(Align::Start, Align::Start)
}

/// A pick that also fits where there is little room: its name over it.
fn pick(k: &Pick) -> Node {
    if k.tabs {
        return skin::pick(k);
    }
    let control = Node::new(Kind::Choice { names: k.names.clone(), at: k.at, open: false, tabs: false });
    let mut control = control.id(k.id).help(&k.help).wide();
    control.key = k.key;
    if k.name.is_empty() { control } else { column(vec![note(&k.name), control]).gap(2.0) }
}

/// The same as one of the lines of settings: the name at the left, what is chosen at the right.
fn pick_line(k: &Pick) -> Node {
    let value = Value::Choice { names: k.names.clone(), at: k.at };
    let mut n = skin::entry(&Entry::new(k.id, &k.name, &k.help, value));
    if let Some(control) = n.kids.last_mut() {
        control.key = k.key;
    }
    n
}

/// What a button says that opens a part of the page: what is in there.
fn contents(b: &Body) -> String {
    let some = |names: Vec<Rc<str>>| {
        let more = if names.len() > 3 { " …" } else { "" };
        format!("{}{more}", names.iter().take(3).map(|n| &**n).collect::<Vec<_>>().join(", "))
    };
    match b {
        Body::Items(l) => some(l.items.iter().map(|i| i.name.clone()).collect()),
        Body::Pick(k) => k.names.get(k.at).map_or(String::new(), |n| if k.name.is_empty() { n.to_string() } else { format!("{}: {n}", k.name) }),
        Body::Options(o) => {
            let set = o.iter().filter(|e| e.changed && !e.leads).map(|e| e.value.chosen().map_or(e.name.clone(), |n| format!("{}: {n}", e.name).into()));
            let set: Vec<Rc<str>> = leading(o).map(Rc::from).into_iter().chain(set).collect();
            some(if set.is_empty() { o.iter().map(|e| e.name.clone()).collect() } else { set })
        }
        Body::Search { hint, .. } => hint.to_string(),
        Body::Story { title, .. } => title.to_string(),
        Body::Party(p) => p.first(),
        _ => String::new(),
    }
}

/// How many lines a part needs, about.
fn count(b: &Body) -> usize {
    match b {
        Body::Items(l) => l.items.len(),
        Body::Options(o) => o.len(),
        _ => 1,
    }
}

/// A button for a slot there is no room for.
pub fn opens(slot: &str, b: &Body) -> Node {
    let text = contents(b);
    press(behind(slot), row(vec![label(&text).wide(), sign(Sign::Right, 26.0)])).plate(Plate::Button).help(&text)
}

/// … and one for all of them.
pub fn opens_all(parts: &[&Part]) -> Node {
    let help: Vec<String> = parts.iter().map(|p| contents(&p.body)).filter(|t| !t.is_empty()).collect();
    press(behind("*"), row(vec![label("…").centered().wide()])).plate(Plate::Button).least(70.0, 0.0).help(&help.join(" · "))
}

// ---- arranging ----

/// The parts that have no place yet.
struct Parts<'a>(Vec<&'a Part>);

impl<'a> Parts<'a> {
    fn take(&mut self, slot: &str) -> Option<&'a Part> {
        self.0.iter().position(|p| p.slot == slot).map(|n| self.0.remove(n))
    }

    fn take_if(&mut self, f: impl Fn(&Part) -> bool) -> Vec<&'a Part> {
        let (out, rest) = self.0.iter().partition(|p| f(p));
        self.0 = rest;
        out
    }
}

/// For a skin that shows the title, the way back and the first button of `act` on a frame of its
/// own: everything else of a page, as large as `room`. `corner`: so much of the lower right corner
/// is taken by that frame.
pub fn inside(page: &Page, room: &Room, theme: &Theme, corner: Option<(f32, f32)>) -> Node {
    arranged(&without_frame(page, corner), room, theme, None)
}

/// The same for a frame with room at its foot: the button for what has no room on the page
/// ([`opens_all`]) comes back as the second, if there is one.
pub fn inside_apart(page: &Page, room: &Room, theme: &Theme) -> (Node, Option<Node>) {
    let mut more = None;
    let all = arranged(&without_frame(page, None), room, theme, Some(&mut more));
    (all, more)
}

fn without_frame(page: &Page, corner: Option<(f32, f32)>) -> Page {
    let mut p = Page { title: "".into(), back: None, ..page.clone() };
    if let Some(at) = p.parts.iter().position(|x| x.slot == "act")
        && let Body::Items(l) = &p.parts[at].body
    {
        // the button itself shows its key
        let key = l.items.first().and_then(|i| i.key);
        p.hints.retain(|h| Some(h.0) != key);
        let rest = Items { items: l.items.iter().skip(1).cloned().collect(), chosen: None, ..l.clone() };
        match rest.items.is_empty() {
            true => _ = p.parts.remove(at),
            false => p.parts[at] = Part { slot: "acts", body: Body::Items(rest) },
        }
    }
    if let Some((w, h)) = corner {
        let free = move |_: &Room| space().width(Len::Units(w)).height(Len::Units(h)).own(Align::End);
        p.parts.push(Part { slot: "act", body: Body::Own(Rc::new(free)) });
    }
    p
}

/// The skin itself says what page this is ([`inside`]).
fn is_inside(page: &Page) -> bool {
    page.title.is_empty() && page.back.is_none()
}

/// Every page and sheet of this crate.
pub fn arrange(page: &Page, room: &Room, theme: &Theme) -> Node {
    arranged(page, room, theme, None)
}

/// `apart`: where the button for what has no room goes, if it is not to stand on the page.
fn arranged(page: &Page, room: &Room, theme: &Theme, apart: Option<&mut Option<Node>>) -> Node {
    let wide = room.w >= 1250.0 && room.h >= 640.0;
    let of_blocks = wide && theme.drops && blocks::has(page);
    // (a briefing in several fields, for a look that has them: here it is one text)
    let one = if of_blocks { None } else { in_one_text(page) };
    let page = one.as_ref().unwrap_or(page);
    match &*page.kind {
        "choose" | "seat" | "message" | "behind" => return sheet(page, room),
        "start" if page.is_plain() => return front::arrange(page, room, theme, None, None),
        "start" => return start(page, room, theme),
        "land" | "choosing" => return crate::land::arrange(page, room, theme),
        _ => {}
    }
    // (that one stands beside the name, see `heading`)
    let mut parts = Parts(page.parts.iter().filter(|p| p.slot != TRIES).collect());
    let quiet = !page.parts.iter().any(|p| ["list", "main", "people"].contains(&p.slot));
    // (these reckon with every unit: what the frame around a page takes is not theirs)
    let look = theme.look(Plate::Panel);
    let within = match is_inside(page) {
        false => {
            let (x, y) = margin(page, room, theme);
            let rim = if theme.panels { (look.pad_x, look.pad_y) } else { (0.0, 0.0) };
            let w = (room.w - 2.0 * x).min(theme.page_width * room.fine) - 2.0 * rim.0;
            Room { w, h: room.h - 2.0 * (y + rim.1), ..*room }
        }
        true => Room { w: room.w.min(theme.page_width * room.fine), ..*room },
    };
    // (so does the table of all numbers)
    let whole = *room;
    let room = if &*page.kind == "result" { &Room { w: within.w, ..whole } } else { room };
    let roomy = match &*page.kind {
        _ if of_blocks => None,
        "campaigns" if wide => journey::campaigns(page, &mut parts, &within, theme),
        "campaign" if wide => journey::campaign(page, &mut parts, &within, theme),
        "briefing" => journey::briefing(page, &mut parts, &within, theme),
        _ => None,
    };
    let mut body = match &*page.kind {
        _ if roomy.is_some() => roomy.unwrap_or_default(),
        _ if of_blocks => blocks::body(page, &mut parts, &within, theme),
        "profile" if wide && !page.aside.is_empty() => about_somebody(page, room),
        _ if quiet && &*page.kind != "free" => alone(page, &mut parts, room),
        // a table and all rules next to each other need more
        "free" if wide && room.w >= 1450.0 => lobby(page, &mut parts, room, within.w),
        _ if wide && SETTINGS.contains(&&*page.kind) && matches!(page.part("main"), Some(Body::Options(_))) => settings(page, &mut parts, &within),
        _ if wide && &*page.kind != "free" => broad(page, &mut parts, room, apart),
        _ => narrow(page, &mut parts, room, apart),
    };
    let gap = match () {
        _ if room.h < 640.0 => 8.0,
        _ if is_held(room) => 10.0,
        _ => 16.0,
    };
    // (what stands beside the name may fall below it: with the same distance as every other line)
    if theme.same_frame
        && let Some(mut n) = body.first_mut()
    {
        // (a sentence about the page is the first line below its name)
        if skin::says_below(n) {
            n.gap = Some(gap);
            n = &mut n.kids[0];
        }
        if matches!(n.kind, Kind::Row { turns: true }) {
            n.gap = Some(gap);
        }
    }
    let all = column(body).gap(gap).fill();
    let mut all = if theme.panels { all.plate(Plate::Panel) } else { all };
    if fills(page, &whole, theme) {
        // (what is behind the page is not to be seen, and its edge is that of the screen)
        all.pad = Sides::of(look.pad_x.min(14.0) - look.pad_x, look.pad_y.min(12.0) - look.pad_y);
    }
    let (x, y) = margin(page, &whole, theme);
    column(vec![all.most(theme.page_width * room.fine, 0.0)]).align(Align::Center, Align::Start).fill().pad(x, y)
}

/// The name of a mission, its task, its story and the tips as one story, if they stand apart from each other.
fn in_one_text(page: &Page) -> Option<Page> {
    let of = |slot: &str| if let Some(Body::Story { title, text, .. }) = page.part(slot) { Some((title.to_string(), text.to_string())) } else { None };
    let (name, task) = of("task")?;
    let mut all: Vec<String> = Vec::new();
    all.push(name.clone());
    all.extend(Some(task).filter(|t| !t.is_empty()).map(|t| format!("*{t}*")));
    all.extend(of("story").map(|s| s.1).filter(|t| !t.is_empty()));
    all.extend(of("tips").map(|(head, t)| format!("*{head}*\n{t}")));
    let mut p = page.clone();
    p.parts.retain(|x| !["task", "tips"].contains(&x.slot));
    for x in &mut p.parts {
        if let (Body::Story { text, .. }, "story") = (&mut x.body, x.slot) {
            *text = all.join("\n\n").into();
        }
    }
    Some(p)
}

/// On a small screen a page with a frame of its own takes all of it: every line counts there.
fn fills(page: &Page, room: &Room, theme: &Theme) -> bool {
    theme.panels && !is_inside(page) && (room.h < 820.0 || is_held(room))
}

/// A small screen in somebody's hands: there is room for much, but whatever is touched takes a lot
/// of it.
fn is_held(room: &Room) -> bool {
    // (also where the letters are small and the finger is not: eleven rows are few)
    room.touch && room.h < (12.0 * room.finger).max(1040.0)
}

/// Around a page.
fn margin(page: &Page, room: &Room, theme: &Theme) -> (f32, f32) {
    match () {
        _ if is_inside(page) || fills(page, room, theme) => (0.0, 0.0),
        _ if room.h < 640.0 => (10.0, 6.0),
        _ => (24.0, 16.0),
    }
}

/// The start page: a column of buttons over whatever is behind.
fn start(page: &Page, room: &Room, theme: &Theme) -> Node {
    let low = room.h < 820.0;
    let width = 860.0f32.min(room.w - 40.0);
    // (and the room a bar for scrolling may take)
    let side = 24.0 + if theme.panels { 2.0 * theme.look(Plate::Panel).pad_x } else { 0.0 };
    let mut kids: Vec<Node> = heading(page, Vec::new()).into_iter().collect();
    let mut foot: Vec<Node> = Vec::new();
    for p in &page.parts {
        match &p.body {
            Body::Items(l) if l.items.iter().any(|i| i.rank != Rank::Small) => {
                kids.extend(l.items.iter().map(|i| button(i, low && i.note.is_empty())));
            }
            Body::Items(l) => kids.push(grid(210.0, 3, l.items.iter().map(|i| with_room(button(i, true))).collect()).gap(10.0)),
            Body::Explain(n) => foot.push(explain(*n)),
            Body::Party(p) => kids.push(party::arrange(p, width - side, if low { 84.0 } else { 148.0 }, &Default::default())),
            b => kids.push(skin::part(b, room)),
        }
    }
    let rim = if theme.panels { 2.0 * theme.look(Plate::Panel).pad_y } else { 0.0 };
    let list = scroll(page.id.at(1), column(kids).gap(12.0)).height(Len::Fit).most(0.0, room.h - 36.0 - rim);
    let list = column(vec![list]).width(Len::Units(width));
    let list = if theme.panels { list.plate(Plate::Panel) } else { list };
    foot.extend(skin::hints(page));
    let mut layers = vec![list.anchor(0.0, 0.5)];
    // beside it, or next to what it is about
    let beside = room.w - width - 120.0;
    if beside > 300.0 {
        layers.push(column(foot).plate(Plate::Bubble).most(beside, 0.0).anchor(1.0, 1.0));
    }
    stack(layers).fill().pad(if low { 20.0 } else { 40.0 }, 16.0)
}

/// So much of the width what there is to say about something has beside a long list.
fn aside_part(room: &Room) -> f32 {
    // (a square window is just wide enough for both)
    if room.w < 1500.0 { 0.47 } else { 0.4 }
}

/// The things in the middle of a page.
fn centre(p: &Part, page: &Page, room: &Room) -> Node {
    match &p.body {
        Body::Items(l) if ["campaigns", "campaign", "pictures"].contains(&&*page.kind) && room.h >= 640.0 => shelf(l, room),
        Body::Items(l) if l.items.iter().all(|i| i.rank != Rank::Normal) => {
            let all = grid(300.0, 3, l.items.iter().map(|i| button(i, room.h < 820.0).wide()).collect());
            // (with very large letters so many are higher than the screen: the name of the page stays above them)
            if room.h < 640.0 && l.items.len() > 6 { scroll(page.id.at(2), all) } else { all }
        }
        // (with very large letters every line counts: no heads)
        Body::Items(l) if room.h < 640.0 => lines(l, 0.0),
        Body::Items(l) => lines(l, if page.part("story").is_some() && room.w >= 1250.0 { room.w * (1.0 - aside_part(room)) } else { room.w } - 40.0),
        Body::People(t) => scroll(page.id.at(3), skin::people(t).height(Len::Fit)),
        Body::Own(f) if page.is_broad() => {
            // without the name of the page above it, and the buttons below
            let low = room.h < 820.0;
            let line = room.finger.max(if low { 50.0 } else { 60.0 });
            let head = if is_inside(page) { 48.0 } else { line + if low { 36.0 } else { 110.0 } };
            let foot = if page.part("act").is_some() { line + if low { 12.0 } else { 24.0 } } else { 0.0 };
            f(&Room { h: room.h - head - foot, ..*room })
        }
        b => skin::part(b, room),
    }
}

/// Parts beside the middle or in a sheet, one under the other.
fn aside(p: &Part, room: &Room, low: bool) -> Node {
    match &p.body {
        Body::Items(l) if l.items.len() == 1 && l.items[0].pic.is_some() => if low { button(&l.items[0], true) } else { card_button(&l.items[0]) },
        Body::Items(l) if l.items.iter().any(|i| i.rank == Rank::Normal) => {
            column(l.items.iter().enumerate().map(|(n, i)| line(i, l.chosen == Some(n))).collect()).gap(6.0)
        }
        Body::Items(l) => buttons(l, low),
        // (who may join stands above the rules, and looks like them)
        Body::Pick(k) if p.slot == "open" && !k.name.is_empty() => pick_line(k),
        Body::Pick(k) => pick(&Pick { tabs: false, ..k.clone() }),
        Body::Options(o) => column(o.iter().map(skin::entry).collect()).gap(6.0),
        // (the first line about it stays in sight below it)
        Body::Story { title, text, pic } => story(title, text, *pic, story_high(room, low)),
        Body::Search { id, text, hint } => field(text, hint, 60).id(*id).key(Action::Search),
        b => skin::part(b, room),
    }
}

/// How high the picture of a story beside something is.
fn story_high(room: &Room, low: bool) -> f32 {
    if low { 140.0 } else { (room.h * 0.24).clamp(140.0, 220.0) }
}

/// A button with a large picture, such as the map of a match.
fn card_button(i: &Item) -> Node {
    let mut names = vec![label(&i.name).lines(2)];
    if !i.note.is_empty() {
        names.push(skin::note_of(i, 2));
    }
    let mut kids: Vec<Node> = i.pic.map(|p| whole(p, 400.0, 190.0).wide()).into_iter().collect();
    let mut under: Vec<Node> = Vec::new();
    if !i.badge.is_empty() {
        under.push(label(&i.badge).tone(Tone::Accent));
    }
    under.push(column(names).gap(0.0).wide());
    kids.push(row(under));
    held(i, press(i.id, column(kids).gap(8.0)).plate(Plate::Card)).help(&i.help)
}

/// Nothing if the skin shows the title itself and there is nothing beside it.
fn heading(page: &Page, mut right: Vec<Node>) -> Option<Node> {
    if !is_inside(page) {
        return Some(skin::heading(page, right));
    }
    right.splice(0..0, skin::tried_of(page));
    let mut kids: Vec<Node> = (!page.note.is_empty()).then(|| note(&page.note).lines(2).wide()).into_iter().collect();
    if !right.is_empty() {
        kids.push(turning(right).gap(20.0).align(Align::End, Align::Center));
    }
    (!kids.is_empty()).then(|| turning(kids).gap(24.0))
}

/// A page that only says something: in the middle, with its buttons below.
fn alone(page: &Page, parts: &mut Parts, room: &Room) -> Vec<Node> {
    let low = room.h < 820.0;
    let act = parts.take("act");
    let help = parts.take("help");
    let mut kids = Vec::new();
    let tabs: Vec<Node> = parts.take_if(|p| matches!(&p.body, Body::Pick(k) if k.tabs)).iter().map(|p| skin::part(&p.body, room)).collect();
    if let Some(s) = parts.take("story")
        && let Body::Story { title, text, pic } = &s.body
    {
        kids.push(story(title, text, *pic, if low { 240.0 } else { 420.0 }));
    }
    for p in parts.0.drain(..) {
        match (&p.body, p.slot) {
            // how far the loading is
            (Body::Items(l), "bar") => kids.extend(l.items.iter().map(|i| Node { id: i.id, ..progress(i.progress.unwrap_or(0.0)).wide() })),
            _ => kids.push(aside(p, room, low)),
        }
    }
    let mut out: Vec<Node> = heading(page, Vec::new()).into_iter().collect();
    out.extend(tabs);
    // (what there is to know at the left, what can be done at the right)
    if ["online", "minds"].contains(&&*page.kind) && room.w >= 1250.0 && !low && kids.len() > 1 && page.part("story").is_some() {
        let about = kids.remove(0);
        if let Some(Part { body: Body::Items(l), .. }) = act {
            kids.splice(0..0, l.items.iter().map(|i| button(i, low)));
        }
        let what = scroll(page.id.at(2), column(kids).gap(14.0));
        out.push(row(vec![column(vec![about]).plate(Plate::Row).width(Len::Fill(1.0)), what.width(Len::Fill(1.0))]).gap(28.0).align(Align::Start, Align::Start).fill());
        out.extend(help.map(|h| skin::part(&h.body, room)));
        return out;
    }
    let middle = column(kids).gap(16.0);
    out.push(column(vec![scroll(page.id.at(2), middle)]).fill().most(1000.0, 0.0).own(Align::Center));
    let mut foot = Vec::new();
    if let (Some(h), false) = (help, low) {
        foot.push(skin::part(&h.body, room));
    }
    match act {
        Some(Part { body: Body::Items(l), .. }) => {
            let all = l.items.iter().map(|i| button(i, low).least(280.0, 0.0)).collect();
            out.push(turning(all).align(Align::Center, Align::Center));
        }
        // a corner that is taken: beside the help
        Some(p) => {
            let help = foot.pop().unwrap_or_else(space).wide();
            foot.push(row(vec![help, skin::part(&p.body, room)]).gap(20.0));
        }
        None => {}
    }
    out.extend(foot);
    out
}

/// Who plays, and what can be done about that, at the left; the last matches and the friends at the right, each with its name
/// and a sentence while there is nothing of it.
fn about_somebody(page: &Page, room: &Room) -> Vec<Node> {
    let items = |slot: &str| if let Some(Body::Items(l)) = page.part(slot) { l.items.to_vec() } else { Vec::new() };
    let mut left = Vec::new();
    if let Some(Body::Story { title, text, pic }) = page.part("story") {
        left.push(story(title, text, *pic, 240.0));
    }
    let honours = items("honours");
    if !honours.is_empty() {
        left.push(column(honours.iter().map(|i| line(i, false)).collect()).gap(6.0));
    }
    left.push(column(items("more").iter().map(|i| button(i, true)).collect()).gap(10.0));
    let mut right = Vec::new();
    for (n, slot) in ["list", "friends"].into_iter().enumerate() {
        let Some(over) = page.aside.get(n) else { continue };
        let all = items(slot);
        right.push(head(&over.name).lines(1));
        if let Some(p) = page.parts.iter().find(|p| slot == "friends" && p.slot == "code") {
            right.push(skin::part(&p.body, room));
        }
        match all.is_empty() {
            true => right.push(column(vec![note(&over.help).lines(3)]).plate(Plate::Row).wide()),
            false => right.push(column(all.iter().map(|i| line(i, false)).collect()).gap(6.0)),
        }
    }
    let mut out: Vec<Node> = heading(page, Vec::new()).into_iter().collect();
    let side = |at: u16, kids: Vec<Node>| scroll(page.id.at(at.into()), column(kids).gap(14.0));
    out.push(row(vec![side(2, left).width(Len::Fill(1.0)).tall(), side(5, right).width(Len::Fill(1.6)).tall()]).gap(36.0).fill());
    if let Some(p) = page.parts.iter().find(|p| p.slot == "help" && room.h >= 820.0) {
        out.push(skin::part(&p.body, room));
    }
    out
}

/// About as many units as a small button or tab with this name takes.
fn broad_as(name: &str) -> f32 {
    name.chars().map(|c| if c as u32 >= 0x2e80 { 26.0 } else { 14.0 }).sum::<f32>() + 40.0
}

/// What the list of all versions needs: number, a word, the day, and what is around them.
fn versions_w(page: &Page) -> f32 {
    let Some(Body::Items(l)) = page.part("list") else { return 0.0 };
    let long = |s: &str, k: f32| s.chars().map(|c| if c as u32 >= 0x2e80 { 28.0 } else { k }).sum::<f32>();
    l.items.iter().map(|i| long(&i.name, 14.0) + long(&i.note, 13.0)).fold(0.0, f32::max) + 80.0
}

fn broad(page: &Page, parts: &mut Parts, room: &Room, apart: Option<&mut Option<Node>>) -> Vec<Node> {
    let low = room.h < 820.0;
    let mut right = Vec::new();
    // beside a list of maps there is only what belongs to the chosen one: what the list shows is
    // chosen above it, in a line of its own
    let mut shows = Vec::new();
    let of_maps = &*page.kind == "maps" && page.part("list").is_some();
    if of_maps && !low && room.w >= 1400.0 {
        for p in parts.take_if(|p| ["kind", "filter"].contains(&p.slot)) {
            shows.push(match &p.body {
                Body::Pick(k) => skin::pick(&Pick { name: "".into(), ..k.clone() }).least(240.0, 0.0),
                b => opens(p.slot, b).least(240.0, 0.0),
            });
        }
        shows.extend(parts.take("search").map(|p| skin::part(&p.body, room).wide()));
        // (one button has room there, too)
        for p in parts.take_if(|p| p.slot == "more" && count(&p.body) == 1) {
            if let Body::Items(l) = &p.body {
                shows.extend(l.items.iter().map(|i| button(i, true)));
            }
        }
    }
    for slot in ["search", "code"] {
        if let Some(p) = parts.take(slot) {
            right.push(skin::part(&p.body, room));
        }
    }
    let of_tabs = parts.take_if(|p| matches!(&p.body, Body::Pick(k) if k.tabs));
    let mut tabs: Vec<Node> = of_tabs.iter().map(|p| skin::part(&p.body, room)).collect();
    // where every line counts nothing stands beside a list that has room beside its tabs, and these
    // stand beside the name of the page if they can
    let beside_tabs = low && !tabs.is_empty() && parts.0.iter().all(|p| ["list", "main", "people", "help", "more"].contains(&p.slot));
    let few = parts.0.iter().position(|p| beside_tabs && p.slot == "more").map(|n| parts.0.remove(n));
    if beside_tabs {
        let long = |b: &Body| if let Body::Pick(k) = b { k.names.iter().map(|n| broad_as(n)).sum() } else { 0.0 };
        // (what is found gets a tab of its own, which must not move the others)
        let of_tabs = of_tabs.iter().map(|p| long(&p.body)).sum::<f32>() + 260.0;
        let names = page.title.chars().count() as f32 * 28.0 + 90.0;
        let buttons = few.and_then(|p| if let Body::Items(l) = &p.body { Some(&l.items) } else { None });
        if !is_inside(page) && names + of_tabs + right.len() as f32 * 420.0 + 70.0 <= room.w {
            right.splice(0..0, tabs.drain(..));
            right.extend(few.map(|p| opens_all(&[p])));
        } else if let Some(all) = buttons.filter(|all| of_tabs + all.iter().map(|i| broad_as(&i.name) + 30.0).sum::<f32>() <= room.w) {
            tabs.push(space().wide());
            tabs.extend(all.iter().map(|i| button(i, true)));
        } else {
            // (help is what somebody looks for: it stands there itself, as long as there is room)
            let ask = buttons.and_then(|all| all.iter().find(|i| i.sign == Some(Sign::Ask)));
            right.extend(ask.filter(|i| !is_inside(page) && names + 420.0 * right.len() as f32 + broad_as(&i.name) + 200.0 <= room.w).map(|i| button(i, true)));
            right.extend(few.map(|p| opens_all(&[p])));
        }
    }
    let mut out: Vec<Node> = heading(page, right).into_iter().collect();
    if !shows.is_empty() {
        // (the field for searching gives way first)
        out.push(Node { late: true, ..turning(shows).gap(20.0) });
    }
    let over_list = if of_maps && tabs.len() == 1 { tabs.pop().map(Node::wide) } else { None };
    if !tabs.is_empty() {
        out.push(turning(tabs).gap(if beside_tabs { 10.0 } else { 24.0 }));
    }
    let middle = parts.take_if(|p| ["list", "main", "people"].contains(&p.slot));
    let wide_table = middle.iter().any(|p| p.slot == "people");
    let of_buttons = |p: &Part| matches!(&p.body, Body::Items(l) if l.items.iter().all(|i| i.rank != Rank::Normal));
    let stacked = middle.iter().any(|p| of_buttons(p));
    let mut kids: Vec<Node> = Vec::new();
    for p in &middle {
        let n = centre(p, page, room);
        // what is chosen from is narrower than what belongs to it
        kids.push(if stacked { n } else { n.width(Len::Fill(if p.slot == "list" { 1.0 } else { 1.35 })) });
    }
    let two = !stacked && kids.len() > 1;
    if two && middle[0].slot != "list" {
        // the list first, as in a book
        kids.reverse();
    }
    let mut middle = if stacked { column(kids) } else { row(kids).gap(20.0) };
    if let Some(tabs) = over_list {
        middle = column(vec![tabs, middle.fill()]).gap(8.0);
    }

    let mut act = parts.take("act");
    let mut more = parts.take("more");
    // (whoever has a controller reads in the story what the hint would say)
    let help = parts.take("help").filter(|_| room.is_fine() || &*page.kind != "chains");
    let making = page.parts.iter().any(|p| p.slot == "main" && matches!(p.body, Body::Options(_)));
    let many = act.is_some_and(|p| matches!(&p.body, Body::Items(l) if l.items.len() > 5)) && room.h < 1200.0;
    let tale = parts.take("story").map(|p| match &p.body {
        Body::Story { title, text, pic: Some(pic) } if making => {
            let taken = act.map_or(0.0, |p| if let Body::Own(f) = &p.body && let Len::Units(w) = f(room).w { w } else { 0.0 });
            new_map(title, text, *pic, ((room.w - 28.0) / 3.1).max(taken), room)
        }
        Body::Story { title, text, pic } if page.is_steady() => steady_story((title, text, *pic), page, room, many),
        // (a map with nothing cut off)
        _ if ["maps", "library", "map-sources", "campaign"].contains(&&*page.kind) => {
            let mut n = aside(p, room, low);
            if let Some(Kind::Picture { fit, .. }) = n.kids.first_mut().map(|k| &mut k.kind) {
                *fit = Fit::Whole;
            }
            n
        }
        _ => aside(p, room, low),
    });
    let mut side = Vec::new();
    let mut foot = Vec::new();
    let mut controls: Vec<&Part> = parts.take("filter").into_iter().chain(parts.0.drain(..)).collect();
    // on a phone and with large text there is no room for a story and many
    // controls: the button of the page stays, the rest is behind another
    let mut only = None;
    // (buttons that are all of the same weight move with the rest: they may need a line each)
    if low && tale.is_none() {
        controls.extend(act.take_if(|a| matches!(&a.body, Body::Items(l) if l.items.len() > 2 && l.items.iter().all(|i| i.rank == Rank::Small))));
    }
    let all = controls.iter().chain(&more).chain(&act).map(|p| count(&p.body)).sum::<usize>();
    if room.h < 800.0 && tale.is_some() && all > 2 {
        controls.extend(more.take());
        controls.extend(act.take_if(|a| count(&a.body) > 1));
        let first = controls.last().filter(|p| p.slot == "act").or(act.as_ref());
        let first = first.and_then(|p| if let Body::Items(l) = &p.body { l.items.first() } else { None });
        let mut kids: Vec<Node> = first.map(|i| button(i, true).wide()).into_iter().collect();
        match apart.filter(|_| kids.is_empty()) {
            Some(a) => *a = Some(opens_all(&controls)),
            None => {
                kids.push(opens_all(&controls));
                only = Some(row(kids));
            }
        }
        // (a corner that is taken stays so)
        act = act.filter(|p| matches!(p.body, Body::Own(_)));
        controls.clear();
    }
    // a table with few buttons and not much room, such as beside a list: they stand above it
    let few = wide_table && tale.is_none() && (two || room.w < 1560.0);
    let mut above: Vec<Node> = Vec::new();
    for p in controls {
        if few {
            match &p.body {
                Body::Items(l) => above.extend(l.items.iter().map(|i| button(i, true))),
                _ => above.push(aside(p, room, low)),
            }
            continue;
        }
        // a long filter would push the story away
        side.push(match &p.body {
            Body::Options(o) if p.slot == "filter" && o.len() > 2 => opens("filter", &p.body),
            _ => aside(p, room, low),
        });
    }
    if !above.is_empty() {
        out.push(turning(above).gap(12.0));
    }
    let more = more.map(|p| if let Body::Items(l) = &p.body { l.items.iter().map(|i| button(i, true)).collect() } else { vec![aside(p, room, low)] });
    let acts = act.is_some_and(|p| !matches!(p.body, Body::Own(_)));
    let has_side = !side.is_empty() || only.is_some() || tale.is_some() || (acts && !wide_table);
    if let (Some(all), true) = (&more, low || (has_side && !wide_table && !of_maps)) {
        side.push(grid(190.0, 2, all.iter().cloned().map(with_room).collect()).gap(10.0));
    } else if let Some(all) = more {
        foot.push(turning(all).gap(10.0));
    }
    // (the column beside is as wide as a corner that is taken)
    let corner = act.and_then(|p| if let Body::Own(f) = &p.body { Some(f(room).w) } else { None });
    let explains = help.map(|h| if let Body::Explain(n) = h.body { n } else { 2 });
    let mut beside = Vec::new();
    // each moves for itself: controls below a long story could not be reached
    // with a controller
    let both = tale.is_some();
    // (between a story and several rows of buttons there is no room for it on a small screen: it
    // floats beside what somebody is at)
    let buttons = act.map_or(0, |p| if let Body::Items(l) = &p.body { l.items.len() } else { 0 });
    let tight = both && (buttons > 1 && !side.is_empty() && (room.h < 940.0 || is_held(room)) || buttons > 2 && is_held(room) || buttons > 5 && room.h < 1200.0);
    let explains = explains.filter(|_| !tight);
    // (and of those buttons only the one of the page stays where they take the most)
    let mut stays = None;
    if let Some(Part { body: Body::Items(l), .. }) = act.filter(|_| tight && (room.finger > 0.0 || act.is_some_and(|p| count(&p.body) > 2))) {
        let main = l.items.iter().position(|i| i.rank == Rank::Main).unwrap_or(0);
        side.extend(l.items.iter().enumerate().filter(|(n, _)| *n != main).map(|(_, i)| button(i, true)));
        stays = Some(button(&l.items[main], low));
    }
    let with_side = !side.is_empty();
    if both && with_side && is_held(room) {
        // (two windows above each other would be two slits there: one for both, and what the page is for
        // stays below it)
        // (one that begins at its top for whatever is chosen has a name of its own, see `steady_story`)
        let own = tale.as_ref().filter(|t| matches!(t.kind, Kind::Scroll { .. })).map(|t| t.id);
        let tale = tale.map(|mut t| if own.is_some() { t.kids.pop().unwrap_or_else(space) } else { t });
        side.splice(0..0, tale);
        let all = scroll(own.unwrap_or(page.id.at(5)), column(side).gap(8.0));
        beside.push(if own.is_some() { all.steady() } else { all });
    } else {
        beside.extend(tale.map(|t| if page.is_steady() { t } else { scroll(page.id.at(5), t) }));
        if !side.is_empty() {
            let side = scroll(page.id.at(2), column(side).gap(if is_held(room) { 8.0 } else { 14.0 }));
            beside.push(if both { side.height(Len::Fit).most(0.0, room.h * if many && room.h < 940.0 { 0.28 } else { 0.34 }) } else { side });
        }
    }
    if let (Some(n), false, true) = (explains, low, has_side) {
        // (beside a story and a corner that is taken every line counts)
        let full = both && (corner.is_some() || with_side && room.h < 1100.0);
        beside.push(explain(if full || is_held(room) { 2 } else { n.max(3) }).wide());
    } else if let (Some(n), false) = (explains, low) {
        foot.push(explain(n).wide());
    }
    beside.extend(only);
    let beside_taken = beside.is_empty() && act.is_some_and(|p| matches!(p.body, Body::Own(_)));
    if let Some(a) = act {
        // (four buttons as high as they like would push the page out of its window)
        let mut all = stays.unwrap_or_else(|| aside(a, room, low || buttons > 3 && room.h < 1100.0));
        let below = beside.is_empty() && (wide_table || matches!(a.body, Body::Own(_)));
        // the line about the buttons lies beside the corner, not under it
        if let (Some(_), Len::Units(h), false) = (corner, all.h, below || low || page.hints.is_empty()) {
            all.h = Len::Units((h - 54.0).max(0.0));
        }
        match &a.body {
            // (what is as wide as the page needs its height)
            // (beside the button of the page the one for all else)
            Body::Items(l) if of_maps && !low && l.items.len() == 2 => beside.push(row(vec![button(&l.items[0], low).wide(), button(&l.items[1], low)])),
            Body::Items(l) if below && page.is_broad() => foot.push(in_a_line(l)),
            // (one line for all of them: the table is what matters)
            Body::Items(l) if below && low && l.items.len() > 1 => foot.push(turning(l.items.iter().map(|i| button(i, true)).collect()).gap(10.0).wide()),
            _ if below => foot.push(all),
            _ => beside.push(all),
        }
    }
    if beside.is_empty() {
        out.push(column(vec![middle.fill()]).fill());
    } else {
        let (one, other) = match corner {
            // (what a version brought is long, its number is short)
            _ if &*page.kind == "news" => (Len::Units(versions_w(page).min(room.w * 0.36)), Len::Fill(1.0)),
            // (of a picture of everything as much as possible, and of a list no wider lines than needed)
            _ if room.is_fine() && &*page.kind == "chains" => (Len::Fill(1.0), Len::Units(540.0)),
            // (a short list, and much to read)
            _ if &*page.kind == "book" => (Len::Fill(1.0), Len::Fill(1.8)),
            _ if room.is_fine() => (Len::Fill(1.0), Len::Fill(1.0)),
            Some(Len::Units(w)) if w > (room.w - 28.0) / 3.1 => (Len::Fill(1.0), Len::Units(w)),
            _ => (Len::Fill(2.1), Len::Fill(1.0)),
        };
        // (beside a list always the same, however much there is to read about the one or the other)
        let other = match (one, other) {
            (Len::Fill(a), Len::Fill(b)) if page.is_steady() => Len::Part(if a > 2.0 { aside_part(room) } else { b / (a + b) - 0.008 }),
            _ => other,
        };
        let mut beside = column(beside).width(other).tall();
        if &*page.kind == "news" {
            // (longer lines are hard to read)
            beside = beside.most(1480.0, 0.0);
        }
        if is_held(room) {
            beside = beside.gap(8.0);
        }
        out.push(row(vec![middle.width(one).tall(), beside]).gap(28.0).fill());
    }
    if !low {
        let hints = skin::hints(page);
        // (what lies in the corner stays there)
        let at = foot.len() - usize::from(beside_taken);
        foot.splice(at..at, hints);
    }
    if beside_taken && foot.len() == 1 {
        foot.insert(0, space().wide());
    }
    if !foot.is_empty() {
        let foot = if beside_taken { row(foot) } else { turning(foot) };
        out.push(foot.gap(28.0));
    }
    out
}

/// The pages of settings.
const SETTINGS: [&str; 3] = ["options", "topic", "match-rules"];

/// All settings: at the left the places they stand in, and below them what else is behind this page; beside them the lines
/// of the one that is open.
fn settings(page: &Page, parts: &mut Parts, room: &Room) -> Vec<Node> {
    let search = parts.take("search").map(|p| skin::part(&p.body, room).least(420.0, 0.0));
    let mut out: Vec<Node> = heading(page, search.into_iter().collect()).into_iter().collect();
    let high = room.finger.max(if room.h < 820.0 { 46.0 } else { 54.0 });
    let gap = if room.h < 820.0 { 6.0 } else { 10.0 };
    let more: Vec<Node> = parts.take("more").map_or(Vec::new(), |p| if let Body::Items(l) = &p.body { l.items.iter().map(|i| button(i, true).wide()).collect() } else { vec![skin::part(&p.body, room)] });
    // (on a phone four of them would leave no room for the places: there all of it moves together)
    let (mut under, mut below) = (Vec::new(), more);
    if below.len() as f32 * (high + gap) > room.h * 0.4 {
        std::mem::swap(&mut under, &mut below);
    }
    let mut left = Vec::new();
    if let Some(Part { body: Body::Pick(k), .. }) = parts.take("tabs") {
        let mut all = Vec::new();
        for (n, name) in k.names.iter().enumerate() {
            if let Some((_, head)) = k.heads.iter().find(|h| h.0 == n) {
                all.push(note(head).lines(2).tone(Tone::Accent).pad(8.0, if n == 0 { 0.0 } else { 6.0 }));
            }
            let on = n == k.at;
            let line = press(k.id.at(n), row(vec![label(name).lines(1).brief().wide()])).picks(k.id, n, true).plate(if on { Plate::Tab } else { Plate::Quiet });
            all.push(line.chosen(on).help(name).height(Len::Units(high)).wide());
        }
        if !under.is_empty() {
            all.push(space().height(Len::Units(gap)));
            all.push(column(std::mem::take(&mut under)).gap(gap));
        }
        left.push(scroll(page.id.at(6), column(all).gap(2.0)).fill());
    }
    below.append(&mut under);
    if !below.is_empty() {
        left.push(column(below).gap(gap));
    }
    let side = (room.w * 0.22).clamp(300.0, 380.0);
    let beside = !left.is_empty();
    let w = if beside { room.w - side - 28.0 } else { room.w } - BAR;
    let list = parts.take("main").map(|p| if let Body::Options(all) = &p.body { with_mutes(skin::settings(all, w, room), all).0 } else { skin::part(&p.body, room) });
    let mut list = scroll("options", list.unwrap_or_else(space)).fill();
    // (a frame with something in its lower right corner: the list ends above it)
    if let Some(Part { body: Body::Own(corner), .. }) = parts.0.iter().position(|p| p.slot == "act" && matches!(p.body, Body::Own(_))).map(|n| parts.0.remove(n)) {
        list = column(vec![list, corner(room)]).gap(0.0).fill();
    }
    if beside {
        out.push(row(vec![column(left).gap(10.0).width(Len::Units(side)).tall(), list]).gap(28.0).fill());
    } else {
        out.push(list);
    }
    // (nothing of a page is lost)
    let rest: Vec<Node> = parts.0.drain(..).map(|p| aside(p, room, true)).collect();
    if !rest.is_empty() {
        out.push(turning(rest).gap(12.0));
    }
    out
}

/// How wide the list of the players is, compared with what stands beside it.
const LIST: f32 = 1.1;

/// What a bar for scrolling takes: where one appears, no name goes below its line for it.
const BAR: f32 = 24.0;

/// Free play: the places of a match, and next to them the map and the button. `inner`: how wide all of it
/// is, without the frame of the page.
fn lobby(page: &Page, parts: &mut Parts, room: &Room, inner: f32) -> Vec<Node> {
    let low = room.h < 820.0;
    let mut out = Vec::new();
    let mut left = Vec::new();
    let mut right = Vec::new();
    // the code to tell others stands at the top
    let mut top = Vec::new();
    if let Some(Part { body: Body::Items(l), .. }) = parts.take("door") {
        top.extend(l.items.iter().map(|i| button(i, true)));
    }
    out.extend(heading(page, top));
    if let Some(p) = parts.take("people") {
        left.push(centre(p, page, room));
    }
    if let Some(p) = parts.take("story") {
        left.push(aside(p, room, low));
    }
    match (parts.take("chat"), parts.take("say")) {
        (Some(c), say) if !low => {
            left.push(scroll(page.id.at(4), aside(c, room, low)).at_end().height(Len::Units(170.0)));
            left.extend(say.map(|s| skin::part(&s.body, room)));
        }
        // what was said last, and all in a sheet
        (Some(c), say) => {
            left.extend(skin::said(&c.body, 2).map(|t| rich(&t).lines(2)));
            let mut kids = vec![opens("chat", &c.body).wide()];
            kids.extend(say.map(|s| skin::part(&s.body, room).wide()));
            left.push(row(kids));
        }
        (None, say) => left.extend(say.map(|s| skin::part(&s.body, room))),
    }
    let mut act = parts.take("act");
    let help = parts.take("help");
    let map = parts.take("map");
    // (everything about the match is in view at once: where there is little height, or more to say because
    // others may come, the map has no large picture)
    let tight = room.h < 1000.0;
    let small = tight || parts.0.iter().any(|p| p.slot == "open");
    if let (Some(p), true) = (&map, small) {
        right.push(aside(p, room, true));
    }
    // of the right column
    let width = (inner - 28.0) / (LIST + 1.0);
    let mut under = Vec::new();
    if let (Some(p), false) = (&map, small) {
        under.push(aside(p, room, low));
    }
    // (two beside each other where the lines would not all fit)
    if tight {
        let about: Vec<&Part> = ["level", "open", "rules"].iter().filter_map(|slot| parts.take(slot)).collect();
        under.extend(skin::tiles(&about, width - BAR));
    }
    // (whatever is chosen, all arrows stand below each other)
    let w = (width - BAR - 36.0) * 0.657;
    let mut lines = Vec::new();
    for slot in ["level", "open", "rules"] {
        // (how strong the computer players are is a line like the others)
        let line = |p: &Part| if let (Body::Pick(k), "level") = (&p.body, slot) { pick_line(k) } else { aside(p, room, true) };
        lines.extend(parts.take(slot).map(line).map(|n| skin::with_choices(n, w, w)));
    }
    if !lines.is_empty() {
        under.push(column(lines).gap(6.0));
    }
    under.extend(parts.take("more").map(|p| with_room(aside(p, room, true))));
    under.extend(parts.0.drain(..).map(|p| aside(p, room, low)));
    right.push(scroll(page.id.at(2), column(under).gap(12.0)));
    // (a corner that is taken is as low as the help)
    let taken = act.take_if(|p| !low && matches!(p.body, Body::Own(_)));
    right.extend(act.map(|p| aside(p, room, low)));
    let left = column(left).width(Len::Fill(LIST)).tall();
    out.push(row(vec![left, column(right).width(Len::Fill(1.0)).tall()]).gap(28.0).fill());
    if !low {
        let mut foot: Vec<Node> = help.map(|h| skin::part(&h.body, room).wide()).into_iter().collect();
        foot.extend(skin::hints(page));
        let foot = match taken {
            Some(p) => {
                if foot.is_empty() {
                    foot.push(space().wide());
                }
                foot.push(aside(p, room, low));
                row(foot)
            }
            None => turning(foot),
        };
        out.push(foot.gap(28.0));
    }
    out
}

fn narrow(page: &Page, parts: &mut Parts, room: &Room, apart: Option<&mut Option<Node>>) -> Vec<Node> {
    let low = room.h < 640.0;
    let help = parts.take("help");
    let mut middle = parts.take_if(|p| ["list", "main", "people"].contains(&p.slot));
    // (all versions are behind a button, what the chosen one brought is to be read)
    let versions = if &*page.kind == "news" { middle.pop() } else { None };
    let tabs = parts.take("tabs");
    // the map belongs to what a match is, so it stays in sight
    let map = parts.take("map");
    // nothing there yet: why
    let tale = if middle.is_empty() { parts.take("story") } else { None };
    let act = parts.take("act");
    let mut first = Vec::new();
    let mut rest: Vec<&Part> = parts.0.clone();
    if low && page.told.is_some() {
        // (no row for them where help has a strip: the list is what matters)
        rest.splice(0..0, act);
    } else if let Some(p @ Part { body: Body::Items(l), .. }) = act {
        first.extend(l.items.first().map(|i| button(i, true).wide()));
        if l.items.len() > 1 {
            rest.insert(0, p);
        }
    }
    let taken = act.filter(|p| matches!(p.body, Body::Own(_)));
    let mut kids = Vec::new();
    if let Some(word) = &page.back {
        kids.push(icon_button(BACK, Sign::Left, word).key(Action::Back));
    }
    let mut names = Vec::new();
    if !page.title.is_empty() {
        names.push(title(&page.title));
    }
    if !page.note.is_empty() && !low {
        names.push(note(&page.note).lines(2));
    }
    let named = !names.is_empty() || !kids.is_empty();
    if named {
        kids.push(column(names).gap(0.0).wide());
    }
    kids.extend(skin::tried_of(page));
    let mut out = Vec::new();
    // next to the button if there is one, else in the corner
    if first.is_empty() && taken.is_none() && !rest.is_empty() {
        match apart {
            Some(a) => *a = Some(opens_all(&rest)),
            None => kids.push(opens_all(&rest)),
        }
    } else if !rest.is_empty() {
        first.push(opens_all(&rest));
    }
    if !kids.is_empty() {
        out.push(row(kids).gap(16.0));
    }
    out.extend(tabs.map(|t| {
        let n = skin::part(&t.body, room);
        if &*page.kind == "maps" { n.wide() } else { n }
    }));
    if let Some(Part { body: Body::Items(l), .. }) = map {
        first.splice(0..0, l.items.iter().map(|i| with_room(button(i, true).wide())));
    }
    if let Some(p) = taken {
        if map.is_none() {
            first.push(space().wide());
        }
        first.push(skin::part(&p.body, room));
    }
    // both have to be seen: half and half, or the list as a button
    let list = middle.iter().any(|p| p.slot != "list" && !matches!(p.body, Body::Items(_)));
    for p in versions.iter().chain(&middle) {
        if (list || versions.is_some()) && p.slot == "list" {
            let chosen = if let Body::Items(l) = &p.body { l.chosen.and_then(|c| l.items.get(c)) } else { None };
            let name = chosen.map_or_else(|| contents(&p.body), |i| i.name.to_string());
            let n = press(behind("list"), row(vec![label(&name).wide(), sign(Sign::Down, 26.0)])).plate(Plate::Button).help(&name);
            out.insert(out.len().min(usize::from(named)), n);
        } else {
            out.push(match &p.body {
                Body::Options(all) if all.iter().any(|e| e.mute.is_some()) => with_mutes(centre(p, page, room), all).0,
                _ => centre(p, page, room),
            });
        }
    }
    if middle.is_empty() {
        out.push(tale.map_or_else(space, |t| scroll(page.id.at(2), aside(t, room, low))));
    }
    // (all of the chat is behind the button: at least what was said last is in sight)
    let said = rest.iter().find(|p| p.slot == "chat" && !low).and_then(|p| skin::said(&p.body, 2));
    out.extend(said.map(|t| rich(&t).lines(2)));
    if !first.is_empty() {
        out.push(row(first));
    }
    if let (Some(h), true) = (help, room.h > 1000.0) {
        out.push(skin::part(&h.body, room));
    }
    out
}

/// The lines of these settings, with what turns a sound off beside its control: each of the two is gone to by itself. And
/// whether there was one.
fn with_mutes(mut n: Node, all: &[Entry]) -> (Node, bool) {
    let of = |k: &Node| all.iter().find(|e| e.id == k.id).filter(|_| matches!(k.kind, Kind::Slider { .. })).and_then(skin::mute_of);
    let mut some = false;
    let one = |k: Node| match of(&k) {
        Some(off) => {
            some = true;
            let w = k.w;
            // (without a width of its own it is as wide as a slider is)
            row(vec![off, if matches!(w, Len::Fit) { k } else { k.wide() }]).gap(8.0).width(w)
        }
        None => {
            let (k, found) = with_mutes(k, all);
            some |= found;
            k
        }
    };
    n.kids = std::mem::take(&mut n.kids).into_iter().map(one).collect();
    n.holds &= !some;
    (n, some)
}

/// What a house needs and makes: small, beside its window in a match.
fn house(page: &Page, room: &Room) -> Node {
    let part = |slot: &str| page.part(slot).map(|b| skin::part(b, room));
    let close = icon_button(BACK, Sign::Cross, page.back.as_deref().unwrap_or_default()).key(Action::Back);
    let name = head(&page.title).lines(2).wide();
    let mut kids = vec![row(part("head").into_iter().chain([name, close]).collect()).gap(14.0)];
    // (what does not fit is moved, the way on is always there)
    kids.extend(part("story").map(|n| n.height(Len::Fit).most(0.0, (room.h - 330.0).max(160.0))));
    if let Some(Body::Items(l)) = page.part("act") {
        kids.push(turning(l.items.iter().map(|i| button(i, true).wide()).collect()).gap(14.0));
    }
    column(kids).gap(12.0).width(Len::Units((room.w - 60.0).min(700.0)))
}

/// A page over a match as a window no larger than it needs, with the match around it. `inside` makes
/// what is on it, one below the other, for the size the window can have at most; `true`: there every
/// line counts. `list`: only its list needs height, so a short one makes the window lower.
pub(crate) fn window(room: &Room, list: bool, inside: impl FnOnce(&Room, bool) -> Vec<Node>) -> Node {
    // (what a finger can press is so high that there would be hardly any line of a list below it)
    let low = room.h < if room.finger > 80.0 { 900.0 } else { 700.0 };
    // (whoever has a long list wants to see much of it)
    let w = (room.w - if low { 24.0 } else { 80.0 }).min(if low { 1800.0 } else { 1500.0 });
    let h = (room.h - if low { 16.0 } else { 60.0 }).min(1400.0);
    let kids = inside(&Room { w, h, ..*room }, low);
    // (then more of the match is to be seen)
    let needs = kids.iter().map(rows_high).fold(0.0, f32::max);
    let h = if low || !list { h } else { h.min((needs + 420.0).max(560.0)) };
    let window = column(kids).gap(if low { 10.0 } else { 16.0 }).plate(Plate::Panel).width(Len::Units(w)).height(Len::Units(h));
    column(vec![window]).align(Align::Center, Align::Center).fill()
}

/// The kind of the statistics over a match; in the menu they are "result".
pub(crate) const STANDING: &str = "standing";
/// The window itself …
pub(crate) const WINDOW: &str = "window";
/// … and the line with its name, by which it is moved.
pub(crate) const HANDLE: &str = "window-handle";
/// So much stays free above it, in units: there the time and the peace of the match are.
pub(crate) const CLOCK: f32 = 46.0;
/// How large the small one is.
const SMALL: (f32, f32) = (680.0, 400.0);

/// The kind of the bar of the time over a match (`watch.rs`).
pub const TIMELINE: &str = "timeline";

/// How it looks where the look of the pages says nothing else ([`worn`]): the same over every game, dark and thin
/// enough to see the match through it.
fn standing_theme() -> &'static Theme {
    static THEME: std::sync::LazyLock<Theme> = std::sync::LazyLock::new(|| over_a_match(&[include_str!("statistics.theme")]));
    &THEME
}

/// The same with what only the bar of the time has.
fn timeline_theme() -> &'static Theme {
    static THEME: std::sync::LazyLock<Theme> = std::sync::LazyLock::new(|| over_a_match(&[include_str!("statistics.theme"), include_str!("timeline.theme")]));
    &THEME
}

/// Both for a look that wants its own colours there, from its theme: first that of the statistics, then that of the
/// bar of the time. How large everything is stays as it is in the others.
pub fn worn(theme: &str) -> [Theme; 2] {
    let (standing, timeline) = (include_str!("statistics.theme"), include_str!("timeline.theme"));
    let sizes = |file: &str| file.lines().filter(|l| is_size(l)).fold(String::new(), |all, l| all + l + "\n");
    let [standing, timeline] = [standing, timeline].map(sizes);
    [over_a_match(&[theme, &standing]), over_a_match(&[theme, &standing, &timeline])]
}

/// This line of a theme is about a size, or about how something moves, and not about a colour or an edge. (The lines
/// of a table with many numbers lie close together: no frame around each.)
fn is_size(line: &str) -> bool {
    let key = line.split(['=', '#']).next().unwrap_or("").trim();
    let whole = ["panels", "go", "travel", "quick", "target", "gap", "lift", "off", "dark_hints", "knob_w", "knob_h", "row.radius", "quiet.radius"];
    let letters = key.starts_with("text.") && !key.contains(".drop");
    letters || key.ends_with(".pad_x") || key.ends_with(".pad_y") || whole.contains(&key)
}

fn over_a_match(files: &[&str]) -> Theme {
    let mut t = Theme::default();
    for file in files {
        // our own files belong to the program: a mistake shows in the tests
        if let Err(e) = t.read(file) {
            log::error!("a theme over a match, {e}");
        }
    }
    t
}

/// How a match stands or has ended, over it: a window that leaves the match around it free.
fn standing(page: &Page, room: &Room) -> Node {
    let items = |slot: &str| if let Some(Body::Items(l)) = page.part(slot) { &l.items[..] } else { &[] };
    // (what a finger can press is so high that there would be hardly any line of the table)
    let low = room.h < (8.0 * room.finger).max(700.0);
    let high = room.h - CLOCK;
    // (what makes it larger is only there while it is small)
    let small = items("size").iter().any(|i| i.sign == Some(Sign::Larger));
    let w = if small { SMALL.0.min(room.w - 16.0) } else if room.w < 1300.0 { room.w - 16.0 } else { (room.w * 0.92).min(1760.0) };
    let h = if small { SMALL.1.min(high - 10.0) } else if low { high - 10.0 } else { (high * 0.86).min(1150.0) };
    let close = icon_button(BACK, Sign::Cross, page.back.as_deref().unwrap_or_default()).key(Action::Back);
    let told = note(&page.note).lines(1).wide().spare();
    let line = row(vec![head(&page.title).lines(1).width(Len::Fit), told]).gap(20.0).wide().height(Len::Fill(1.0)).id(HANDLE);
    let size = items("size").iter().map(|i| icon_button(i.id, i.sign.unwrap_or(Sign::Smaller), &i.name));
    let back = items("put-back").iter().map(|i| icon_button(i.id, i.sign.unwrap_or(Sign::Undo), &i.name));
    let line = row([line].into_iter().chain(back).chain(size).chain([close]).collect()).gap(12.0).least(0.0, 62.0).align(Align::Stretch, Align::Start);
    let inner = Room { w: w - 48.0, h: h - if small { 1.0 } else { 2.0 } * room.finger.max(62.0) - 46.0, ..*room };
    let mut kids = vec![line];
    let said = page.part("said").map(|b| skin::part(b, &inner));
    // (the numbers have the rest)
    let rest = Room { h: inner.h - said.as_ref().map_or(0.0, |n| n.most_h + 8.0), ..inner };
    kids.extend(said);
    kids.extend(page.part("people").map(|b| skin::part(b, &rest).fill()));
    // the way back is at the left, the way on at the right (while the match goes on the cross above is enough)
    let act = items("act");
    let mut foot: Vec<Node> = act.iter().take(1).map(|i| button(i, true)).collect();
    foot.extend(page.part("always").map(|b| skin::part(b, &inner).spare()));
    foot.push(space().height(Len::Fit).wide());
    foot.extend(page.part("secret").map(|b| skin::part(b, &inner).spare()));
    foot.extend(act.iter().skip(1).map(|i| button(i, true)));
    if foot.len() > 1 {
        kids.push(row(foot).gap(12.0));
    }
    let (x, y) = page.spot.unwrap_or((0.5, 0.5));
    let y = if page.clear > 0.0 { (1.0 - page.clear * room.h / (room.h - CLOCK - h).max(1.0)).clamp(0.0, y) } else { y };
    let window = column(kids).gap(8.0).plate(Plate::Panel).width(Len::Units(w)).height(Len::Units(h)).id(WINDOW).anchor(x, y);
    column(vec![space().height(Len::Units(CLOCK)), stack(vec![window]).fill()]).gap(0.0).fill()
}

/// The kind of the page about a match that is over, in our own menus for a game …
pub(crate) const AFTER: &str = "after";
/// … and of the same as a window over that match.
pub(crate) const AFTER_IT: &str = "after-window";

/// That window: made of the pieces of our own menus, and moved by the line with its name.
fn after_window(page: &Page, room: &Room, theme: &Theme) -> Node {
    let high = room.h - CLOCK;
    // (what a finger can press is so high that there would be hardly any line of the table)
    let low = room.h < (8.0 * room.finger).max(760.0);
    let w = if room.w < 1400.0 { room.w - 16.0 } else { (room.w * 0.9).min(1700.0) };
    let h = if low { high - 10.0 } else { (high * 0.88).min(1000.0) };
    let look = theme.look(Plate::Panel);
    let top = room.finger.max(62.0);
    let inner = Room { w: w - 2.0 * look.pad_x, h: h - 2.0 * look.pad_y - top - 14.0, ..*room };
    let named = vec![head(&page.title).lines(1).width(Len::Fit), note(&page.note).lines(1).wide().spare()];
    let mut line = vec![row(named).gap(20.0).wide().height(Len::Fill(1.0)).id(HANDLE)];
    if let Some(Body::Items(l)) = page.part("put-back") {
        line.extend(l.items.iter().map(|i| icon_button(i.id, i.sign.unwrap_or(Sign::Undo), &i.name)));
    }
    line.push(icon_button(BACK, Sign::Cross, page.back.as_deref().unwrap_or_default()).key(Action::Back));
    let line = row(line).gap(12.0).least(0.0, top).align(Align::Stretch, Align::Start);
    // (its name and the way back are in that line already)
    let own = Page { title: "".into(), note: "".into(), back: None, parts: page.parts.iter().filter(|p| p.slot != "put-back").cloned().collect(), ..page.clone() };
    let mut parts = Parts(own.parts.iter().collect());
    let body = if theme.drops && inner.w >= 1150.0 && inner.h >= 480.0 { blocks::body(&own, &mut parts, &inner, theme) } else { narrow(&own, &mut parts, &inner, None) };
    let (x, y) = page.spot.unwrap_or((0.5, 0.5));
    let window = column(vec![line, column(body).gap(12.0).fill()]).gap(14.0).plate(Plate::Panel).width(Len::Units(w)).height(Len::Units(h)).id(WINDOW).anchor(x, y);
    column(vec![space().height(Len::Units(CLOCK)), stack(vec![window]).fill()]).gap(0.0).fill()
}

/// The kind of what can be typed into the chat of a match.
pub(crate) const TYPING: &str = "typing";

/// Two columns in a window over the match, as high as they need; the way back stands at the lower left.
fn typing(page: &Page, room: &Room) -> Node {
    let line = |i: &Item| {
        // (the wide letters of II need more lines)
        let mut words = vec![note(&i.note).lines(4).roomy()];
        if !i.badge.is_empty() {
            words.push(note(&i.badge));
        }
        let kids = vec![label(&i.name).tone(Tone::Accent).width(Len::Units(210.0)), column(words).gap(0.0).wide()];
        press(i.id, row(kids).gap(12.0).align(Align::Center, Align::Start)).plate(Plate::Row)
    };
    let group = |slot: &str, over: &str| {
        let Some(Body::Items(l)) = page.part(slot) else { return None };
        let title = if let Some(Body::Story { title, .. }) = page.part(over) { &title[..] } else { "" };
        let all = std::iter::once(note(title)).chain(l.items.iter().map(line)).collect();
        Some(Node { id: l.id, ..column(all) }.gap(4.0).wide())
    };
    let groups: Vec<Node> = [("main", "always"), ("cheats", "with-cheats")].into_iter().filter_map(|(s, o)| group(s, o)).collect();
    let wide = (room.w - 40.0).min(if groups.len() > 1 { 1400.0 } else { 760.0 });
    let columns = match <[Node; 2]>::try_from(groups) {
        // (both the same, whatever stands in them: long words of one would push the other out; with the
        // largest letters such a word needs more than half)
        Ok([main, cheats]) if room.w >= 1500.0 => {
            let half = Len::Part(0.485);
            row(vec![main.width(half), space().wide(), cheats.width(half)]).align(Align::Start, Align::Start)
        }
        Ok(both) => column(both.into()).gap(14.0),
        Err(groups) => column(groups).gap(14.0),
    };
    let back = button(&Item::new(BACK, page.back.as_deref().unwrap_or_default()), true).key(Action::Back).least(200.0, 0.0);
    let kids = vec![
        label(&page.title).role(Role::Head),
        note(&page.note).lines(4),
        scroll(page.id.at(1), columns).height(Len::Fit),
        row(vec![back, space().wide()]).wide(),
    ];
    let window = column(kids).gap(10.0).plate(Plate::Sheet).width(Len::Units(wide)).most(wide, room.h - 40.0);
    column(vec![window]).align(Align::Center, Align::Center).fill()
}

/// The kind of the question whether everybody wants cheats.
pub(crate) const VOTING: &str = "voting";

/// A small window: no at the left, yes at the right, and between them how long there is.
fn voting(page: &Page, room: &Room) -> Node {
    let mut kids = vec![label(&page.title).role(Role::Head).lines(3), note(&page.note).lines(4)];
    if let Some(Body::People(p)) = page.part("people") {
        let one = |r: &Person| {
            let cells = r.cells.iter().map(|c| match c {
                Cell::Name(n) => label(n).wide(),
                c => skin::cell(c, 1, None),
            });
            row(cells.collect()).gap(12.0).align(Align::Center, Align::Start)
        };
        kids.push(scroll(page.id.at(1), column(p.rows.iter().map(one).collect()).gap(4.0)).height(Len::Fit));
    }
    let items = if let Some(Body::Items(l)) = page.part("foot") { &l.items[..] } else { &[] };
    let left = if let Some(Body::Story { text, .. }) = page.part("news") { note(text).lines(2) } else { space() };
    if let [no, yes] = items {
        kids.push(row(vec![button(no, true).key(Action::Back).least(170.0, 0.0), left.centered().wide(), button(yes, true).least(170.0, 0.0)]).gap(12.0).align(Align::Center, Align::Start).wide());
    }
    let wide = (room.w - 40.0).min(720.0);
    let window = column(kids).gap(10.0).plate(Plate::Sheet).width(Len::Units(wide)).most(wide, room.h - 40.0);
    column(vec![window]).align(Align::Center, Align::Center).fill()
}

/// The savegames of a match, over it.
/// The picture of a report, to draw on.
pub(crate) const CIRCLING: &str = "circling";

/// As large as the window leaves it: whoever circles something has to see it. What can be done with it
/// stands beside its name.
fn circling(page: &Page, room: &Room) -> Node {
    let mut top = vec![head(&page.title).lines(2).wide()];
    for p in &page.parts {
        if let Body::Items(l) = &p.body {
            top.extend(l.items.iter().map(|i| held(i, icon_button(i.id, i.sign.unwrap_or(Sign::Undo), &i.name))));
        }
    }
    if let Some(word) = &page.back {
        top.push(icon_button(BACK, Sign::Cross, word).key(Action::Back));
    }
    let left = Room { w: room.w - 120.0, h: room.h - room.finger.max(60.0) - 130.0, ..*room };
    let mut kids = vec![row(top).gap(12.0).align(Align::Center, Align::Start).wide()];
    if let Some(Body::Own(f)) = page.part("main") {
        kids.push(f(&left));
    }
    column(kids).gap(12.0).align(Align::Start, Align::Center)
}

fn saving(page: &Page, room: &Room) -> Node {
    window(room, true, |room, low| savegames(page, room, low))
}

fn savegames(page: &Page, room: &Room, low: bool) -> Vec<Node> {
    let (w, h) = (room.w, room.h);
    let close = icon_button(BACK, Sign::Cross, page.back.as_deref().unwrap_or_default()).key(Action::Back);
    let search = page.part("search").map(|b| skin::part(b, room));
    let mut save = Vec::new();
    if let Some(Body::Search { id, text, hint }) = page.part("name") {
        save.push(field(text, hint, crate::pages::saving::LONGEST).id(*id).wide());
    }
    if let Some(Body::Items(l)) = page.part("save") {
        save.extend(l.items.iter().map(|i| button(i, true)));
    }
    let mut kids = Vec::new();
    // (on a phone every line counts: whoever has come knows what the page is)
    if low && !save.is_empty() {
        // (a name needs its room: with large letters there is none for both beside each other)
        let (beside, below) = if w < 1100.0 { (None, search) } else { (search.map(|s| s.width(Len::Units(320.0))), None) };
        kids.push(row(save.into_iter().chain(beside).chain([close]).collect()).gap(14.0));
        kids.extend(below);
    } else {
        kids.push(match h < 800.0 {
            // (its name, large, and the search beside it would take two lines)
            true => row([head(&page.title).wide()].into_iter().chain(search).chain([close]).collect()).gap(14.0),
            false => skin::heading(page, search.into_iter().collect()),
        });
        if !save.is_empty() {
            kids.push(row(save).gap(14.0));
        }
    }
    let inner = Room { w: w - 60.0, h: h - if low { 200.0 } else { 300.0 }, ..*room };
    // (with more room the list has them beside it)
    if let Some(one) = page.part("map").filter(|_| inner.w < BESIDE) {
        kids.push(skin::part(one, &inner));
    }
    kids.push(match (page.part("list"), page.part("story")) {
        (Some(list), _) => skin::part(list, &inner).fill(),
        (None, Some(story)) => column(vec![skin::part(story, &inner)]).fill(),
        _ => space().fill(),
    });
    if let Some(Body::Items(l)) = page.part("act") {
        kids.push(row(l.items.iter().map(|i| button(i, true).wide()).collect()).gap(14.0));
    }
    kids
}

/// The kind of the help over a match; in the menu it is "help".
pub(crate) const HELPING: &str = "helping";

/// All help as a window. The way to a report is the largest button and stands at the top right,
/// whatever is shown below.
fn helping(page: &Page, room: &Room, theme: &Theme) -> Node {
    // (in the menu its frame is that of all other pages, where there is room for them as they are)
    if &*page.kind == "help" && theme.same_frame && room.h >= 900.0 && !is_inside(page) && !fills(page, room, theme) {
        let (x, y) = margin(page, room, theme);
        let (w, h) = ((room.w - 2.0 * x).min(theme.page_width * room.fine), room.h - 2.0 * y);
        let kids = all_help(page, &Room { w, h, ..*room }, theme, false);
        let all = column(kids).gap(16.0).fill().plate(Plate::Panel).most(theme.page_width * room.fine, 0.0);
        return column(vec![all]).align(Align::Center, Align::Start).fill().pad(x, y);
    }
    window(room, false, |room, low| all_help(page, room, theme, low))
}

fn all_help(page: &Page, room: &Room, theme: &Theme, low: bool) -> Vec<Node> {
    let (w, h) = (room.w, room.h);
    let items = |slot: &str| if let Some(Body::Items(l)) = page.part(slot) { &l.items[..] } else { &[] };
    let narrow = w < 1100.0;
    // (in a small window and on a phone every line counts: whoever has come knows what the page is, so
    // its sides stand there. What the keys are for has a line of its own if it has no room beside them)
    let word = |s: &str| s.chars().map(|c| if c as u32 >= 0x2e80 { 24.0 } else if c as u32 >= 0x400 { 16.0 } else { 11.0 }).sum::<f32>();
    // (inside the frame, which is much wider in some looks)
    let inside = w - 2.0 * theme.look(Plate::Panel).pad_x;
    // (each with the edges of its button, and at both ends the signs for a controller)
    let names = |b: &Body| if let Body::Pick(k) = b { k.names.iter().map(|n| word(n) + 40.0).sum::<f32>() + 60.0 } else { 0.0 };
    let sides: Vec<&Body> = ["tabs", "device"].iter().filter_map(|s| page.part(s)).collect();
    // (the button for a report, the one that closes the page, and what is between them)
    let others = items("report").iter().map(|i| (word(&i.name) * 1.2 + 90.0).max(if narrow { 0.0 } else { 300.0 })).sum::<f32>() + 70f32.max(room.finger) + 60.0;
    // (while somebody looks for something the page's name stands there)
    let tabs = sides.first().map_or(word(&page.title) * 2.0 + 20.0, |b| names(b)) + others;
    // (where the window is high the button for a report has large letters)
    let large = |i: &Item| word(&i.name) * 0.25 + 30.0 + 2.0 * (theme.look(Plate::Main).pad_x - 20.0).max(0.0);
    let larger = if low { 0.0 } else { items("report").iter().map(large).sum() };
    let over = &*page.kind == HELPING;
    let few = (low || over) && tabs + larger <= inside;
    let all = sides.iter().copied().map(names).sum::<f32>() + others;
    // (over a match they have a line of their own: with them beside it the first ones would get narrower
    // and move under the pointer of whoever has just pressed one)
    let beside = !few || !over && all <= w;
    let taken = if beside && !sides.is_empty() { all } else { tabs };
    let mut report = Vec::new();
    // (on a page of the menu it is no higher than the way back: the name stands where it does on every page)
    let flat = low || !over;
    for i in items("report") {
        // (its key stands on it, or beside it where it is only one line high)
        if !i.note.is_empty() && flat && if few { taken + 220.0 <= w } else { !narrow } {
            report.push(note(&i.note).width(Len::Fit));
        }
        report.push(button(i, flat).least(if narrow { 0.0 } else { 300.0 }, 0.0));
    }
    let mut picks: Vec<Node> = sides.iter().map(|b| skin::part(b, room)).collect();
    let search = page.part("search").map(|b| skin::part(b, room));
    let mut kids = vec![match over || low || h < 800.0 {
        // (as the savegames: a large name and the button beside it would take two lines. Over a match the
        // button for a report stays where it is while somebody looks for something)
        true => {
            let close = icon_button(BACK, Sign::Cross, page.back.as_deref().unwrap_or_default()).key(Action::Back);
            let first = if few && !picks.is_empty() {
                let here = if beside { picks.len() } else { 1 };
                // (what this window is, where there is room for its name)
                let name = (over && tabs + larger + word(&page.title) * 2.0 + 60.0 <= inside).then(|| head(&page.title).width(Len::Fit).pad(6.0, 0.0));
                name.into_iter().chain(picks.drain(..here)).chain([space().wide()]).collect()
            } else {
                vec![head(&page.title).wide()]
            };
            let line = first.into_iter().chain(report).chain([close]).collect();
            // (where it is tight the sides get narrower, not the buttons: these stay where they are)
            let line = if few { turning(line) } else { row(line) };
            line.gap(14.0)
        }
        false => skin::heading(page, report),
    }];
    // (what they look for is found on all sides at once)
    let ways: Vec<&Item> = items("act").iter().chain(items("more")).collect();
    // (with the field beside them)
    let long = ways.iter().map(|i| word(&i.name) + 100.0).sum::<f32>() + 340.0;
    let mut foot: Vec<Node> = ways.into_iter().map(|i| button(i, true)).collect();
    let mut below = None;
    if few && long > inside.min(w - 60.0) {
        // (all of them below each other would leave no room for the list)
        kids.extend((!picks.is_empty()).then(|| row(picks.into_iter().chain([space().wide()]).collect())));
        below = search;
    } else if few {
        if !picks.is_empty() {
            kids.push(row(picks.into_iter().chain([space().wide()]).collect()));
        }
        foot.push(space().wide());
        foot.extend(search);
    } else {
        let line = if picks.is_empty() { search.into_iter().collect() } else { picks.into_iter().chain([space().wide()]).chain(search).collect() };
        // (in one line they begin and end where the list does)
        kids.push(if narrow { turning(line) } else { row(line) }.gap(if low { 10.0 } else { 20.0 }));
    }
    let inner = Room { w: w - 60.0, h: h - if few || low { 200.0 } else { 300.0 } - if below.is_some() { 70.0 } else { 0.0 }, ..*room };
    let side = |slot| page.parts.iter().find(|p| p.slot == slot);
    let tale = |p: &Part| skin::part(&p.body, &inner);
    kids.push(match (side("main").or(side("list")), side("story")) {
        // (a row opens what it tells of where both have no room beside each other)
        (Some(list), Some(story)) if inner.w >= 1000.0 => {
            row(vec![centre(list, page, &inner).width(Len::Fill(1.0)), tale(story).width(Len::Fill(1.35))]).gap(20.0).fill()
        }
        (Some(list), _) => centre(list, page, &inner).fill(),
        (None, Some(story)) => column(vec![tale(story)]).fill(),
        _ => space().fill(),
    });
    if !foot.is_empty() {
        kids.push(if few && w >= 1500.0 { row(foot) } else if below.is_some() || !few { turning(foot).late() } else { turning(foot) }.gap(12.0));
    }
    kids.extend(below);
    kids
}

/// How high the longest list in it is with all its rows.
fn rows_high(n: &Node) -> f32 {
    let own = if let Kind::Rows(r) = &n.kind { r.count as f32 * (r.row_h + n.gap.unwrap_or(0.0)) } else { 0.0 };
    n.kids.iter().map(rows_high).fold(own, f32::max)
}

/// What explains the games: with a sign and a few words each, in two columns that are read downwards,
/// or in one where it is narrow. What is small stands below them, side by side.
fn ways(l: &Items, width: f32) -> Node {
    let (small, large): (Vec<&Item>, Vec<&Item>) = l.items.iter().partition(|i| i.rank == Rank::Small);
    let one = |i: &Item| {
        let words = column(vec![label(&i.name).lines(2), note(&i.note).lines(2)]).gap(0.0).wide();
        let kids = mark(i).map(|s| sign(s, 36.0).own(Align::Center)).into_iter().chain([words.own(Align::Center)]).collect();
        held(i, press(i.id, row(kids).gap(16.0))).plate(Plate::Button).help(&i.help)
    };
    let (columns, half) = if width < 640.0 { (1, large.len()) } else { (2, large.len().div_ceil(2)) };
    let beside = (0..half).flat_map(|n| [large.get(n), large.get(half + n)]).flatten().map(|i| one(i)).collect();
    let mut kids = vec![grid(100.0, columns, beside).gap(10.0)];
    if !small.is_empty() {
        kids.push(turning(small.into_iter().map(|i| button(i, true)).collect()).gap(10.0));
    }
    column(kids).gap(16.0)
}

fn sheet(page: &Page, room: &Room) -> Node {
    let low = room.h < 700.0;
    // (the longest name decides how wide a short list is: a letter takes about 15 units, and its sign stands behind it)
    let names = page.parts.iter().filter_map(|p| if let Body::Items(l) = &p.body { l.items.iter().map(|i| i.name.chars().count()).max() } else { None }).max().unwrap_or(0);
    let width = (room.w - 60.0).min(if &*page.kind == "choose" { (names as f32 * 15.0 + 200.0).clamp(460.0, 620.0) } else if page.is_long() { 1240.0 } else { 820.0 });
    let high = room.h - if low { 130.0 } else { 260.0 };
    let mut kids = Vec::new();
    let mut foot = Vec::new();
    for p in &page.parts {
        match (&p.body, p.slot) {
            (Body::Items(l), "act") if &*page.kind == "message" => {
                foot.push(turning(l.items.iter().map(|i| button(i, true).wide()).collect()).gap(14.0));
            }
            (Body::Items(l), "color") => {
                let swatch = |(n, i): (usize, &Item)| {
                    let mut kids: Vec<Node> = i.pic.map(|p| picture(p, 64.0, 40.0)).into_iter().collect();
                    kids.extend(mark(i).map(|s| sign(s, 24.0)));
                    held(i, press(i.id, row(kids)).plate(Plate::Row).chosen(l.chosen == Some(n))).help(&i.name)
                };
                kids.push(grid(96.0, 10, l.items.iter().enumerate().map(swatch).collect()).gap(6.0));
            }
            // each of them is on or off by itself
            (Body::Items(l), "tiles") => {
                for (head, part) in l.parted() {
                    if !head.is_empty() {
                        kids.push(note(&head).lines(2).pad(4.0, 0.0));
                    }
                    kids.push(even_grid(180.0, 4, part.items.iter().map(tile).collect()).gap(10.0));
                }
            }
            // a short list: all lines are there. A long one moves by itself
            (Body::Items(l), "main" | "tribe" | "list") if l.items.len() <= 60 => {
                let mut all = Vec::new();
                for (head, part) in l.parted() {
                    if !head.is_empty() {
                        all.push(note(&head).lines(2).pad(4.0, 6.0));
                    }
                    all.extend(part.items.iter().enumerate().map(|(n, i)| turning_line(i, part.chosen == Some(n), 2, &[])));
                }
                kids.push(column(all).gap(6.0));
            }
            (Body::Items(l), "main" | "list") => foot.insert(0, lines(l, 0.0).height(Len::Units(high))),
            (Body::People(t), _) => kids.push(skin::people(t).height(Len::Fit)),
            (Body::Items(l), "support") => kids.push(ways(l, width)),
            (Body::Explain(_), _) if low => {}
            (Body::Explain(_), _) => foot.push(skin::part(&p.body, room)),
            // the question itself
            // (whose name stands above it, beside the way out)
            (Body::Story { text, pic, .. }, "story") if &*page.kind == "message" && page.back.is_some() => kids.push(story(&"".into(), text, *pic, 200.0)),
            (Body::Story { title, text, pic }, "story") => kids.push(story(title, text, *pic, 200.0)),
            _ => kids.push(aside(p, room, low)),
        }
    }
    let mut out = Vec::new();
    match (&*page.kind, &page.back) {
        ("message", None) => {}
        // a list goes when something is chosen; the others say how they close
        ("choose", _) | (_, None) => out.push(head(&page.title)),
        (_, Some(word)) => {
            let close = icon_button(BACK, Sign::Cross, word).key(Action::Back);
            out.push(row(vec![head(&page.title).lines(2).wide(), close]));
        }
    }
    if !kids.is_empty() {
        let mut all = scroll(page.id.at(2), column(kids).gap(14.0)).height(Len::Fit).most(0.0, high);
        all.ends = page.part("chat").is_some();
        out.push(all);
    }
    out.extend(foot);
    column(out).gap(if low { 10.0 } else { 18.0 }).width(Len::Units(width))
}
