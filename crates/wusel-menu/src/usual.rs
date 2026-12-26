// SPDX-License-Identifier: GPL-3.0-or-later

//! An arrangement for every page of this crate that works on every screen, and
//! the check that a skin has not forgotten anything.
//!
//! Where there is room the things stand in the middle, what is known about
//! them and what can be done beside them. Where there is not, only the middle
//! and the most important button stay; everything else is behind one button
//! ([`behind`]`("*")`).

mod journey;

use crate::{choice, menu::behind};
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
        if kind == choice::KIND { Some(choice::theme()) } else { self.0.theme_of(kind) }
    }

    fn arrange(&self, page: &Page, room: &Room) -> Option<Node> {
        // (beside a window of the match every look has only its sheet and its buttons)
        match &*page.kind {
            crate::menu::BESIDE => return Some(space()),
            // (it belongs to none of them)
            choice::KIND => return Some(choice::arrange(page, room)),
            "house" => return Some(house(page, room)),
            "saving" => return Some(saving(page, room)),
            _ => {}
        }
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
            _ => arrange(page, room, self.theme()),
        })
    }

    fn backdrop(&self, page: &Page) -> Backdrop {
        if ["land", "choosing", "saving", crate::menu::BESIDE].contains(&&*page.kind) {
            return Backdrop::Clear;
        }
        if &*page.kind == choice::KIND {
            return Backdrop::Picture(choice::theme().backdrop.clone());
        }
        self.0.backdrop(page)
    }

    fn ground(&self, room: &Room, high: f32) -> Option<Node> {
        self.0.ground(room, high)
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
        self.0.files()
    }

    fn first(&self, page: &Page, room: &Room) -> Vec<String> {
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
            Body::Items(l) => there(l.id) || l.items.iter().all(|i| there(i.id)),
            Body::Pick(k) => there(k.id),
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
    if page.back.is_some() && !there(BACK) && !["choose", "seat", "message", "behind"].contains(&&*page.kind) {
        lost.push("back");
    }
    lost
}

// ---- pieces, for skins as well ----

/// An item as one line, with its sign and how far it is.
pub fn line(i: &Item, chosen: bool) -> Node {
    turning_line(i, chosen, 1)
}

/// The same with a name that may go on below, for lists whose lines can be of different heights.
fn turning_line(i: &Item, chosen: bool, most: u16) -> Node {
    // (that something is still being tried out has to be read in a narrow list, too)
    let below = most > 1 && i.sign == Some(Sign::Trial) && i.progress.is_none() && !i.note.is_empty();
    made_line(i, chosen, most, below)
}

/// `below`: its note stands below the name.
fn made_line(i: &Item, chosen: bool, most: u16, below: bool) -> Node {
    let mut kids = Vec::new();
    if !i.badge.is_empty() {
        // on the plate of what is chosen the accent cannot be read
        kids.push(label(&i.badge).tone(if chosen { Tone::Ink } else { Tone::Accent }).least(44.0, 0.0));
    }
    if let Some(p) = i.pic {
        kids.push(picture(p, 78.0, 48.0).spare());
    }
    // beside a badge there is less room: a long name goes on below
    let turns = if i.name.chars().count() > if i.badge.is_empty() { 22 } else { 12 } { most } else { 1 };
    let name = label(&i.name).lines(turns);
    kids.push(if below { column(vec![name, note(&i.note).lines(most.max(1))]).gap(0.0) } else { name }.width(Len::Fill(1.6)));
    match i.progress {
        _ if below => {}
        Some(p) => kids.push(progress(p).width(Len::Units(150.0)).spare()),
        None if !i.note.is_empty() => kids.push(note(&i.note).right().width(Len::Fill(1.0)).spare()),
        None => {}
    }
    kids.extend(mark(i).map(|s| sign(s, 32.0)));
    held(i, press(i.id, row(kids)).plate(Plate::Row).chosen(chosen)).help(&i.help)
}

fn mark(i: &Item) -> Option<Sign> {
    if i.locked { Some(Sign::Lock) } else { i.sign }
}

pub(crate) fn held(i: &Item, mut n: Node) -> Node {
    (n.key, n.hold, n.first, n.off) = (i.key, i.hold, i.first, i.locked);
    n
}

/// A long list as lines, made when they come into view.
pub fn lines(l: &Items) -> Node {
    lines_in(l, false)
}

/// `below`: a note stands below its name, as beside it there would be room for only some of them.
fn lines_in(l: &Items, below: bool) -> Node {
    let (items, chosen) = (l.items.clone(), l.chosen);
    let make = move |i: usize| made_line(&items[i], chosen == Some(i), 1, below && items[i].progress.is_none() && !items[i].note.is_empty());
    let mut n = rows(l.id, l.items.len(), if below { 80.0 } else { 64.0 }, make).gap(6.0);
    if let Kind::Rows(r) = &mut n.kind {
        r.ids = l.items.iter().map(|i| i.id).collect();
        r.chosen = l.chosen;
        if l.sorted {
            r.letters = letters(l.items.iter().map(|i| &*i.name));
        }
    }
    n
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

/// A button; `low`: without more height than it needs.
pub(crate) fn button(i: &Item, low: bool) -> Node {
    let main = i.rank == Rank::Main && !low;
    let mut kids = Vec::new();
    if let Some(p) = i.pic {
        kids.push(picture(p, 96.0, 64.0).spare());
    }
    kids.extend(mark(i).map(|s| sign(s, if main { 44.0 } else { 30.0 })));
    // a short name gets smaller rather than turn at a space
    let turns = if i.name.chars().count() > 16 { 2 } else { 1 };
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

fn story(title: &Rc<str>, text: &Rc<str>, pic: Option<wusel_ui::draw::Pic>, high: f32) -> Node {
    let mut kids: Vec<Node> = pic.map(|p| picture(p, 420.0, high).wide()).into_iter().collect();
    kids.push(head(title).lines(2));
    if !text.is_empty() {
        kids.push(rich(text));
    }
    column(kids)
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

/// Lines of settings in a column that is not wide: a choice there takes less, so that it still
/// stands beside its name.
fn beside_names(mut n: Node) -> Node {
    if n.plate == Some(Plate::Row) && n.holds {
        n.kids.iter_mut().filter(|k| matches!(k.kind, Kind::Choice { .. })).for_each(|k| k.least_w = k.least_w.min(244.0));
        return n;
    }
    n.kids = n.kids.into_iter().map(beside_names).collect();
    n
}

/// Of somebody in a match: longer than most, such as that of a computer player with all it may do.
fn is_long(name: &str) -> bool {
    broad_as(name) > 340.0
}

/// The same table, where a long name goes on in a second line rather than push what stands beside the
/// table out of sight.
fn in_two_lines(mut n: Node) -> Node {
    if let Kind::Text(t) = &mut n.kind
        && t.lines == 1
        && is_long(&t.text)
    {
        t.lines = 2;
        n.roomy = true;
    }
    n.kids = n.kids.into_iter().map(in_two_lines).collect();
    n
}

/// How high the line of somebody in a match is there: a name and what is said below it.
fn person_h(room: &Room, theme: &Theme) -> f32 {
    let line = |r: Role| (theme.texts[r as usize].size * theme.texts[r as usize].line).ceil();
    // (where there is little room what is said below it goes on in a second line)
    let below = if is_held(room) || room.w < 1200.0 { 2.0 } else { 1.0 };
    (line(Role::Label) + below * line(Role::Note) + 10.0).max(theme.target).max(room.finger)
}

/// The tables in there with "Computer" and small below it "normal, cheats", all lines equally high,
/// so that nothing jumps when somebody else takes a place.
fn names_over(mut n: Node, high: f32) -> Node {
    if let Kind::Table(all) = &mut n.kind {
        // (none of them takes more than its words while another needs it)
        all.iter_mut().for_each(|c| c.least = c.least.min(100.0));
        for line in n.kids.iter_mut().skip(1) {
            line.least_h = high;
            // (the first words of a line are who it is)
            _ = line.kids.iter_mut().any(name_over);
        }
        return n;
    }
    n.kids = n.kids.into_iter().map(|k| names_over(k, high)).collect();
    n
}

/// Whether there is a name in it, which has what stands in brackets below it now.
fn name_over(n: &mut Node) -> bool {
    let Kind::Text(t) = &n.kind else { return n.kids.iter_mut().any(name_over) };
    let parts = t.text.strip_suffix(')').and_then(|s| s.split_once(" (")).map(|(a, b)| (a.to_string(), b.to_string()));
    if let Some((name, more)) = parts {
        *n = column(vec![label(&name).lines(1), note(&more).lines(2).roomy()]).gap(0.0).wide();
    }
    true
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
    match &*page.kind {
        "choose" | "seat" | "message" | "behind" => return sheet(page, room),
        "start" => return start(page, room, theme),
        "land" | "choosing" => return crate::land::arrange(page, room, theme),
        _ => {}
    }
    let mut parts = Parts(page.parts.iter().collect());
    // (some looks leave a part of a wide window free, for the room behind the page)
    let stand = if is_inside(page) || !theme.panels { None } else { theme.stand(room) };
    let of_board = stand.map(|(_, w)| Room { w, ..*room });
    let room = of_board.as_ref().unwrap_or(room);
    let wide = room.w >= 1250.0 && room.h >= 640.0;
    let quiet = !page.parts.iter().any(|p| ["list", "main", "people"].contains(&p.slot));
    // (these reckon with every unit: what the frame around a page takes is not theirs)
    let look = theme.look(Plate::Panel);
    let within = match is_inside(page) {
        false => {
            let (x, y) = if stand.is_some() { (0.0, STANDS) } else { margin(page, room, theme) };
            let rim = if theme.panels { (look.pad_x, look.pad_y) } else { (0.0, 0.0) };
            let w = (room.w - 2.0 * x).min(theme.page_width * room.fine) - 2.0 * rim.0;
            Room { w, h: room.h - 2.0 * (y + rim.1), ..*room }
        }
        true => Room { w: room.w.min(theme.page_width * room.fine), ..*room },
    };
    let roomy = match &*page.kind {
        "campaigns" if wide => journey::campaigns(page, &mut parts, &within, theme),
        "campaign" if wide => journey::campaign(page, &mut parts, &within, theme),
        "briefing" => journey::briefing(page, &mut parts, &within, theme),
        _ => None,
    };
    if let (Some(at), "free") = (stand, &*page.kind) {
        return standing(at, boards(page, &mut parts, room, theme));
    }
    let body = match &*page.kind {
        _ if roomy.is_some() => roomy.unwrap_or_default(),
        _ if quiet && stand.is_some() => {
            // (what is only told needs no board down to the floor)
            let all = column(alone(page, &mut parts, room, true)).gap(16.0).wide().plate(Plate::Panel);
            return standing(stand.unwrap_or_default(), all.most(0.0, room.h - 2.0 * STANDS));
        }
        _ if quiet && &*page.kind != "free" => alone(page, &mut parts, room, false),
        // a table and all rules next to each other need more
        "free" if wide && room.w >= 1450.0 => lobby(page, &mut parts, room),
        _ if wide && &*page.kind != "free" => broad(page, &mut parts, room, theme, apart, stand.map(|_| within.w)),
        _ => narrow(page, &mut parts, room, apart),
    };
    let body = match &*page.kind {
        "free" if theme.page_free > 0.0 => body.into_iter().map(|n| names_over(n, person_h(room, theme))).collect(),
        _ => body,
    };
    let gap = match () {
        _ if room.h < 640.0 => 8.0,
        _ if is_held(room) => 10.0,
        _ => 16.0,
    };
    let all = column(body).gap(gap).fill();
    let mut all = if theme.panels { all.plate(Plate::Panel) } else { all };
    if let Some(at) = stand {
        return standing(at, all);
    }
    if fills(page, room, theme) {
        // (what is behind the page is not to be seen, and its edge is that of the screen)
        all.pad = Sides::of(look.pad_x.min(14.0) - look.pad_x, look.pad_y.min(12.0) - look.pad_y);
    }
    let (x, y) = margin(page, room, theme);
    column(vec![all.most(theme.page_width * room.fine, 0.0)]).align(Align::Center, Align::Start).fill().pad(x, y)
}

/// Above and below a board that stands beside what is to be seen of the room.
const STANDS: f32 = 16.0;

/// A board there: so far from the left, and so wide.
pub(crate) fn standing((left, wide): (f32, f32), board: Node) -> Node {
    let mut n = column(vec![board.width(Len::Units(wide))]).align(Align::Start, Align::Start).fill();
    n.pad = Sides { left, top: STANDS, right: 0.0, bottom: STANDS };
    n
}

/// On a small screen a page with a frame of its own takes all of it: every line counts there.
fn fills(page: &Page, room: &Room, theme: &Theme) -> bool {
    // (a look that shows its rooms has large letters, so there is less room on a small screen)
    let least = if theme.page_free > 0.0 { 960.0 } else { 820.0 };
    theme.panels && !is_inside(page) && (room.h < least || is_held(room))
}

/// A small screen in somebody's hands: there is room for much, but whatever is touched takes a lot
/// of it.
fn is_held(room: &Room) -> bool {
    room.touch && room.h < 1040.0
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
            Body::Items(l) => kids.push(grid(210.0, 3, l.items.iter().map(|i| button(i, true)).collect()).gap(10.0)),
            Body::Explain(n) => foot.push(explain(*n)),
            Body::Party(p) => kids.push(party::arrange(p, width - side, if low { 84.0 } else { 148.0 }, &Default::default())),
            b => kids.push(skin::part(b, room)),
        }
    }
    let rim = if theme.panels { 2.0 * theme.look(Plate::Panel).pad_y } else { 0.0 };
    let list = scroll(page.id.at(1), column(kids).gap(12.0)).height(Len::Fit).most(0.0, room.h - 32.0 - rim);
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

/// The pages whose things stand on a shelf, as their pictures are what matters.
const SHELVES: [&str; 3] = ["campaigns", "campaign", "pictures"];

/// The things in the middle of a page.
fn centre(p: &Part, page: &Page, room: &Room) -> Node {
    match &p.body {
        Body::Items(l) if SHELVES.contains(&&*page.kind) && room.h >= 640.0 => shelf(l, room),
        Body::Items(l) if l.items.iter().all(|i| i.rank != Rank::Normal) => {
            let all = l.items.iter().map(|i| button(i, room.h < 820.0).wide()).collect();
            grid(300.0, 3, all)
        }
        Body::Items(l) => lines(l),
        Body::People(t) => scroll(page.id.at(3), skin::people(t).height(Len::Fit)),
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
        Body::Story { title, text, pic } => story(title, text, *pic, if low { 140.0 } else { (room.h * 0.24).clamp(140.0, 220.0) }),
        Body::Search { id, text, hint } => field(text, hint, 60).id(*id).key(Action::Search),
        b => skin::part(b, room),
    }
}

/// A button with a large picture, such as the map of a match.
fn card_button(i: &Item) -> Node {
    let mut names = vec![label(&i.name).lines(2)];
    if !i.note.is_empty() {
        names.push(note(&i.note).lines(2));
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
fn heading(page: &Page, right: Vec<Node>) -> Option<Node> {
    if !is_inside(page) {
        return Some(skin::heading(page, right));
    }
    let mut kids: Vec<Node> = (!page.note.is_empty()).then(|| note(&page.note).lines(2).wide()).into_iter().collect();
    if !right.is_empty() {
        kids.push(turning(right).gap(20.0).align(Align::End, Align::Center));
    }
    (!kids.is_empty()).then(|| turning(kids).gap(24.0))
}

/// A page that only says something: in the middle, with its buttons below.
/// `fit`: no higher than that needs.
fn alone(page: &Page, parts: &mut Parts, room: &Room, fit: bool) -> Vec<Node> {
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
    let middle = column(kids).gap(16.0);
    let mut out: Vec<Node> = heading(page, Vec::new()).into_iter().collect();
    out.extend(tabs);
    let body = scroll(page.id.at(2), middle);
    out.push(if fit { body.height(Len::Fit).wide().most(1000.0, 0.0) } else { column(vec![body]).fill().most(1000.0, 0.0).own(Align::Center) });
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

/// About as many units as a small button or tab with this name takes.
fn broad_as(name: &str) -> f32 {
    name.chars().map(|c| if c as u32 >= 0x2e80 { 26.0 } else { 14.0 }).sum::<f32>() + 40.0
}

/// How wide the lines of settings are at most on a board that stands in a room: from a name to what
/// is chosen there should not be far to look.
const LINE: f32 = 1060.0;

/// So wide is a board whose lines also say what they do: a name, two lines about it, and what is
/// chosen.
const TOLD: f32 = 1300.0;

/// `stands`: on a board that leaves a part of the window free, with so much room on it.
fn broad(page: &Page, parts: &mut Parts, room: &Room, theme: &Theme, apart: Option<&mut Option<Node>>, stands: Option<f32>) -> Vec<Node> {
    // (a large screen has room there for what each of the lines does)
    let tells = |w: &f32| *w >= TOLD && room.screen.w >= skin::TELLS;
    let large = stands.filter(tells).map(|_| Room { w: skin::TELLS, ..*room });
    let low = room.h < 820.0;
    let mut right = Vec::new();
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
            right.extend(few.map(|p| opens_all(&[p])));
        }
    }
    let mut out: Vec<Node> = heading(page, right).into_iter().collect();
    if !tabs.is_empty() {
        out.push(turning(tabs).gap(if beside_tabs { 10.0 } else { 24.0 }));
    }
    let middle = parts.take_if(|p| ["list", "main", "people"].contains(&p.slot));
    let wide_table = middle.iter().any(|p| p.slot == "people");
    let settings = stands.is_some() && middle.iter().all(|p| matches!(p.body, Body::Options(_)));
    let of_buttons = |p: &Part| matches!(&p.body, Body::Items(l) if l.items.iter().all(|i| i.rank != Rank::Normal));
    let stacked = middle.iter().any(|p| of_buttons(p));
    let mut kids: Vec<Node> = Vec::new();
    for p in &middle {
        let n = match &p.body {
            // (a map with its picture leaves no room for its size beside the name)
            Body::Items(l) if stands.is_some() && p.slot == "list" && l.items.iter().any(|i| i.pic.is_some() && !i.note.is_empty()) && !SHELVES.contains(&&*page.kind) => lines_in(l, true),
            _ => centre(p, page, large.as_ref().filter(|_| settings).unwrap_or(room)),
        };
        // what is chosen from is narrower than what belongs to it
        kids.push(if stacked { n } else { n.width(Len::Fill(if p.slot == "list" { 1.0 } else { 1.35 })) });
    }
    if !stacked && kids.len() > 1 {
        // the list first, as in a book
        kids.reverse();
    }
    let middle = if stacked { column(kids) } else { row(kids).gap(20.0) };

    let mut act = parts.take("act");
    let mut more = parts.take("more");
    // (whoever has a controller reads in the story what the hint would say)
    let help = parts.take("help").filter(|_| room.is_fine() || &*page.kind != "chains");
    let making = page.parts.iter().any(|p| p.slot == "main" && matches!(p.body, Body::Options(_)));
    let tale = parts.take("story").map(|p| match &p.body {
        Body::Story { title, text, pic: Some(pic) } if making => {
            let taken = act.map_or(0.0, |p| if let Body::Own(f) = &p.body && let Len::Units(w) = f(room).w { w } else { 0.0 });
            new_map(title, text, *pic, ((room.w - 28.0) / 3.1).max(taken), room)
        }
        // (a map with nothing cut off)
        _ if ["maps", "library", "campaign"].contains(&&*page.kind) => {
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
    // a table with few buttons and not much room: they stand above it
    let few = wide_table && tale.is_none() && room.w < 1560.0;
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
    if let (Some(all), true) = (&more, low || (has_side && !wide_table)) {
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
    // (where a finger needs its room and a look has large letters, there is none for a line of help
    // below a story, controls and several buttons)
    let explains = explains.filter(|_| theme.page_free <= 0.0 || !both || !is_held(room) || act.is_none_or(|a| count(&a.body) < 2));
    beside.extend(tale.map(|t| scroll(page.id.at(5), t)));
    if !side.is_empty() {
        let side = scroll(page.id.at(2), column(side).gap(if is_held(room) { 8.0 } else { 14.0 }));
        beside.push(if both { side.height(Len::Fit).most(0.0, room.h * 0.34) } else { side });
    }
    if let (Some(n), false, true) = (explains, low, has_side) {
        // (beside a story and a corner that is taken every line counts)
        beside.push(explain(if (both && corner.is_some()) || is_held(room) { 2 } else { n.max(3) }).wide());
    } else if let (Some(n), false) = (explains, low) {
        foot.push(explain(n).wide());
    }
    beside.extend(only);
    let beside_taken = beside.is_empty() && act.is_some_and(|p| matches!(p.body, Body::Own(_)));
    if let Some(a) = act {
        let mut all = aside(a, room, low);
        let below = beside.is_empty() && (wide_table || matches!(a.body, Body::Own(_)));
        // the line about the buttons lies beside the corner, not under it
        if let (Some(_), Len::Units(h), false) = (corner, all.h, below || low || page.hints.is_empty()) {
            all.h = Len::Units((h - 54.0).max(0.0));
        }
        match &a.body {
            // (one line for all of them: the table is what matters)
            Body::Items(l) if below && low && l.items.len() > 1 => foot.push(turning(l.items.iter().map(|i| button(i, true)).collect()).gap(10.0).wide()),
            _ if below => foot.push(all),
            _ => beside.push(all),
        }
    }
    if beside.is_empty() {
        let middle = middle.fill();
        out.push(column(vec![if settings && large.is_none() { middle.most(LINE * room.fine, 0.0).own(Align::Center) } else { middle }]).fill());
    } else {
        let (one, other) = match corner {
            // (of a picture of everything as much as possible, and of a list no wider lines than needed)
            _ if room.is_fine() && &*page.kind == "chains" => (Len::Fill(1.0), Len::Units(540.0)),
            // (a short list, and much to read)
            _ if &*page.kind == "book" => (Len::Fill(1.0), Len::Fill(1.8)),
            _ if room.is_fine() => (Len::Fill(1.0), Len::Fill(1.0)),
            Some(Len::Units(w)) if w > (room.w - 28.0) / 3.1 => (Len::Fill(1.0), Len::Units(w)),
            _ => (Len::Fill(2.1), Len::Fill(1.0)),
        };
        let mut beside = column(beside).width(other).tall();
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

/// Free play: the places of a match, and next to them the map and the button.
fn lobby(page: &Page, parts: &mut Parts, room: &Room) -> Vec<Node> {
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
            left.push(scroll(page.id.at(4), aside(c, room, low)).height(Len::Units(170.0)));
            left.extend(say.map(|s| skin::part(&s.body, room)));
        }
        // one line of it, and all in a sheet
        (Some(c), say) => {
            let mut kids = vec![opens("chat", &c.body).wide()];
            kids.extend(say.map(|s| skin::part(&s.body, room).wide()));
            left.push(row(kids));
        }
        (None, say) => left.extend(say.map(|s| skin::part(&s.body, room))),
    }
    let mut act = parts.take("act");
    let help = parts.take("help");
    let map = parts.take("map");
    if let (Some(p), true) = (&map, low) {
        right.push(aside(p, room, low));
    }
    let mut under = Vec::new();
    if let (Some(p), false) = (&map, low) {
        under.push(aside(p, room, low));
    }
    for slot in ["open", "rules", "more"] {
        under.extend(parts.take(slot).map(|p| aside(p, room, true)));
    }
    under.extend(parts.0.drain(..).map(|p| aside(p, room, low)));
    right.push(scroll(page.id.at(2), column(under).gap(12.0)));
    // (a corner that is taken is as low as the help)
    let taken = act.take_if(|p| !low && matches!(p.body, Body::Own(_)));
    right.extend(act.map(|p| aside(p, room, low)));
    let left = column(left).width(Len::Fill(2.0)).tall();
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

/// The same on two boards, for a look that leaves a part of the window free: who plays, and what is
/// played. Each is as high as what is on it, and below them one sees the room. (Help stands beside
/// what it is about: a line for it would be one more empty place.)
fn boards(page: &Page, parts: &mut Parts, room: &Room, theme: &Theme) -> Node {
    // (held upright one stands below the other)
    let over = room.w < 1200.0;
    let high = if over { (room.h - 2.0 * STANDS - 16.0) / 2.0 } else { room.h - 2.0 * STANDS };
    let rim = 2.0 * theme.look(Plate::Panel).pad_y;
    let door = parts.take("door").map(|p| if let Body::Items(l) = &p.body { l.items.iter().map(|i| button(i, true)).collect() } else { Vec::new() });
    parts.take("help");
    let mut left: Vec<Node> = heading(page, Vec::new()).into_iter().collect();
    let button_h = theme.target.max(room.finger) + 16.0;
    let mut taken = rim + 110.0;
    // (beside a long name there is no room for the code and the address, and these may need two lines)
    if let Some(all) = door {
        taken += button_h * all.len().clamp(1, 2) as f32;
        left.push(turning(all).gap(12.0));
    }
    let chat = parts.take("chat");
    let say = parts.take("say");
    let hints = skin::hints(page);
    taken += if chat.is_some() { CHAT + 16.0 } else { 0.0 } + if say.is_some() { button_h } else { 0.0 } + if hints.is_some() { 66.0 } else { 0.0 };
    let story = parts.take("story");
    taken += if story.is_some() { TOLD_THERE + 16.0 } else { 0.0 };
    if let Some(p) = parts.take("people") {
        left.push(match &p.body {
            // (all of them, or as many as there is room for: the rest is moved)
            Body::People(t) => {
                let each = person_h(room, theme);
                let lines = t.rows.len() as f32 * (each + 6.0) + 48.0;
                let lines = lines.min((high - taken).max(200.0));
                taken += lines;
                names_over(in_two_lines(skin::people(t)), each).height(Len::Units(lines))
            }
            _ => centre(p, page, room),
        });
    }
    left.extend(story.map(|p| scroll(page.id.at(3), aside(p, room, false)).height(Len::Fit).most(0.0, TOLD_THERE)));
    left.extend(chat.map(|c| scroll(page.id.at(4), aside(c, room, false)).height(Len::Units(CHAT))));
    left.extend(say.map(|s| skin::part(&s.body, room)));
    left.extend(hints);

    let act = parts.take("act");
    let map = parts.take("map");
    let mut under: Vec<Node> = map.map(|p| aside(p, room, false)).into_iter().collect();
    for slot in ["open", "rules", "more"] {
        under.extend(parts.take(slot).map(|p| aside(p, room, true)));
    }
    under.extend(parts.0.drain(..).map(|p| aside(p, room, false)));
    let mut right = vec![scroll(page.id.at(2), beside_names(column(under).gap(12.0))).height(Len::Fit)];
    right.extend(act.map(|p| aside(p, room, false)));

    let board = |kids: Vec<Node>, high: f32| column(kids).gap(16.0).plate(Plate::Panel).most(0.0, high);
    if over {
        // (what the first does not need is for the second)
        let rest = room.h - 2.0 * STANDS - 16.0 - taken.min(high);
        return column(vec![board(left, high).wide(), board(right, rest).wide()]).gap(16.0).wide();
    }
    // (the lines of the second have room for a name and what is chosen, and who plays for the teams)
    let beside = (room.w - 16.0 - PLAYERS).clamp(440.0, 660.0);
    let right = board(right, high).width(Len::Fill(1.0)).least(beside, 0.0).most(beside, high);
    row(vec![board(left, high).width(Len::Fill(1.0)), right]).gap(16.0).align(Align::Start, Align::Start).tall()
}

/// So high is what is said in a match, there, and what is told about it at most.
const CHAT: f32 = 170.0;
const TOLD_THERE: f32 = 200.0;

/// So wide is the board there with who plays at least.
const PLAYERS: f32 = 710.0;

fn narrow(page: &Page, parts: &mut Parts, room: &Room, apart: Option<&mut Option<Node>>) -> Vec<Node> {
    let low = room.h < 640.0;
    let help = parts.take("help");
    let middle = parts.take_if(|p| ["list", "main", "people"].contains(&p.slot));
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
    out.extend(tabs.map(|t| skin::part(&t.body, room)));
    if let Some(Part { body: Body::Items(l), .. }) = map {
        first.splice(0..0, l.items.iter().map(|i| button(i, true).wide()));
    }
    if let Some(p) = taken {
        if map.is_none() {
            first.push(space().wide());
        }
        first.push(skin::part(&p.body, room));
    }
    // both have to be seen: half and half, or the list as a button
    let list = middle.len() > 1 && middle.iter().any(|p| p.slot == "list") && middle.iter().any(|p| p.slot == "main");
    for p in &middle {
        if list && p.slot == "list" && !matches!(&middle[0].body, Body::Items(_)) {
            let chosen = if let Body::Items(l) = &p.body { l.chosen.and_then(|c| l.items.get(c)) } else { None };
            let name = chosen.map_or_else(|| contents(&p.body), |i| i.name.to_string());
            let n = press(behind("list"), row(vec![label(&name).wide(), sign(Sign::Down, 26.0)])).plate(Plate::Button).help(&name);
            out.insert(out.len().min(usize::from(named)), n);
        } else {
            out.push(centre(p, page, room));
        }
    }
    if middle.is_empty() {
        out.push(tale.map_or_else(space, |t| scroll(page.id.at(2), aside(t, room, low))));
    }
    if !first.is_empty() {
        out.push(row(first));
    }
    if let (Some(h), true) = (help, room.h > 1000.0) {
        out.push(skin::part(&h.body, room));
    }
    out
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

/// The savegames of a match, over it: a window as wide as they need, with the match around it.
fn saving(page: &Page, room: &Room) -> Node {
    // (what a finger can press is so high that there would be hardly any savegame below it)
    let low = room.h < if room.finger > 80.0 { 900.0 } else { 700.0 };
    let w = (room.w - if low { 24.0 } else { 80.0 }).min(1400.0);
    let h = (room.h - if low { 16.0 } else { 80.0 }).min(980.0);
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
        kids.push(row([head(&page.title).wide()].into_iter().chain(search).chain([close]).collect()).gap(14.0));
        if !save.is_empty() {
            kids.push(row(save).gap(14.0));
        }
    }
    let inner = Room { w: w - 60.0, h: h - if low { 200.0 } else { 300.0 }, ..*room };
    match (page.part("list"), page.part("story")) {
        (Some(list), _) => kids.push(skin::part(list, &inner).fill()),
        (None, Some(story)) => kids.push(column(vec![skin::part(story, &inner)]).fill()),
        _ => kids.push(space().fill()),
    }
    if let Some(Body::Items(l)) = page.part("act") {
        kids.push(row(l.items.iter().map(|i| button(i, true).wide()).collect()).gap(14.0));
    }
    let window = column(kids).gap(if low { 10.0 } else { 16.0 }).plate(Plate::Panel).width(Len::Units(w)).height(Len::Units(h));
    column(vec![window]).align(Align::Center, Align::Center).fill()
}

fn sheet(page: &Page, room: &Room) -> Node {
    let low = room.h < 700.0;
    // (the longest name decides how wide a short list is: a letter takes about 15 units, and its sign stands behind it)
    let names = page.parts.iter().filter_map(|p| if let Body::Items(l) = &p.body { l.items.iter().map(|i| i.name.chars().count()).max() } else { None }).max().unwrap_or(0);
    let width = (room.w - 60.0).min(if &*page.kind == "choose" { (names as f32 * 15.0 + 200.0).clamp(460.0, 620.0) } else { 820.0 });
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
            // a short list: all lines are there. A long one moves by itself
            (Body::Items(l), "main" | "tribe" | "list") if l.items.len() <= 60 => {
                kids.push(column(l.items.iter().enumerate().map(|(n, i)| turning_line(i, l.chosen == Some(n), 2)).collect()).gap(6.0));
            }
            (Body::Items(l), "main" | "list") => foot.insert(0, lines(l).height(Len::Units(high))),
            (Body::People(t), _) => kids.push(skin::people(t).height(Len::Fit)),
            (Body::Explain(_), _) if low => {}
            (Body::Explain(_), _) => foot.push(skin::part(&p.body, room)),
            // the question itself
            (Body::Story { title, text, pic }, "story") => kids.push(story(title, text, *pic, 200.0)),
            _ => kids.push(aside(p, room, low)),
        }
    }
    let mut out = Vec::new();
    match (&*page.kind, &page.back) {
        ("message", _) => {}
        // a list goes when something is chosen; the others say how they close
        ("choose", _) | (_, None) => out.push(head(&page.title)),
        (_, Some(word)) => {
            let close = icon_button(BACK, Sign::Cross, word).key(Action::Back);
            out.push(row(vec![head(&page.title).lines(2).wide(), close]));
        }
    }
    if !kids.is_empty() {
        out.push(scroll(page.id.at(2), column(kids).gap(14.0)).height(Len::Fit).most(0.0, high));
    }
    out.extend(foot);
    column(out).gap(if low { 10.0 } else { 18.0 }).width(Len::Units(width))
}
