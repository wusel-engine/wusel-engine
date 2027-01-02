// SPDX-License-Identifier: GPL-3.0-or-later
//! How the book stands on the screen, and how any page is put into it: the
//! left leaf has the colour of its area and says what is looked at, the right
//! one is cream and holds what the page is about. A page nobody has thought
//! of yet is laid out by the same rules.

use crate::{
    color::Rgb,
    pieces::*,
    world,
};
use std::collections::HashMap;
use wusel_input::action::Action;
use wusel_ui::{node::*, page::*, screen::Room, skin, theme::Plate};

/// An area of the menu: its colour, the plate its index tab is on, and a
/// drawing for a leaf that would be empty.
#[derive(Clone, Copy)]
pub struct Area {
    pub color: Rgb,
    tab: Plate,
    emblem: &'static str,
}

const AREAS: [(Plate, usize); 6] = [(Plate::Page, 0), (Plate::Groove, 1), (Plate::Level, 2), (Plate::Rail, 3), (Plate::Grip, 4), (Plate::Knob, 5)];

pub fn area(kind: &str) -> Area {
    let (n, emblem) = match kind {
        "campaigns" | "campaign" | "briefing" => (0, "ship"),
        "start" | "news" | "welcome" => (0, "castle"),
        "free" | "people" | "maps" => (1, "castle"),
        "library" | "sources" | "chains" => (1, "chest"),
        "help" | "book" => (5, "lighthouse"),
        "generator" | "map-key" => (1, "treehouse"),
        "ranked" | "seasons" => (2, "colosseum"),
        "online" => (2, "pagoda"),
        "honours" => (2, "temple"),
        "result" => (2, "gate"),
        "editor" | "new-map" => (3, "mushroom"),
        "options" | "topic" | "first-day" | "account" | "preset" | "presets" | "numbers" | "balance" | "controls" | "files" => (4, "lighthouse"),
        "saves" | "replays" => (5, "chest"),
        _ => (5, "longship"),
    };
    let (tab, c) = AREAS[n];
    Area { color: crate::frames::AREAS[c].1, tab, emblem }
}

/// Where the book stands, in units.
#[derive(Clone, Copy, Debug)]
pub struct Stand {
    /// Left, right: what is left free beside the pages.
    pub left: f32,
    pub right: f32,
    pub top: f32,
    pub bottom: f32,
    /// Size of the pages together.
    pub w: f32,
    pub h: f32,
    /// The index is at the side: a phone is wide, not high.
    pub side: bool,
    /// Two leaves, else one.
    pub spread: bool,
    /// Height of what is pressed.
    pub t: f32,
}

impl Stand {
    pub fn of(room: &Room) -> Stand {
        let t = room.finger.max(64.0);
        let side = room.h < 830.0 && room.w >= 1400.0;
        let small = room.w < 1100.0 || room.h < 600.0;
        let (left, right, top, bottom) = if side {
            (224.0, 48.0, 34.0, 40.0)
        } else if small {
            (16.0, 16.0, t + 18.0, 16.0)
        } else {
            let x = 50.0 + (room.w.min(1920.0) - 1600.0).max(0.0) * 0.31 + (room.w - 1920.0).max(0.0) * 0.1;
            // less of the match where there is less room
            let low = room.h < 800.0;
            (x, x, t.max(66.0) + if low { 20.0 } else { 28.0 }, if low { 16.0 } else { 48.0 } + (room.h - 900.0).clamp(0.0, 180.0) * 0.36)
        };
        let (w, h) = (room.w - left - right, room.h - top - bottom);
        Stand { left, right, top, bottom, w, h, side, spread: w >= 1080.0 && h >= 440.0, t }
    }

    /// What there is inside one of two equal leaves.
    pub fn inner_leaf(&self) -> f32 {
        self.inner(if self.spread { self.w / 2.0 } else { self.w })
    }

    /// What there is inside a leaf of this width.
    fn inner(&self, w: f32) -> f32 {
        w - 68.0
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Leaf {
    Left,
    Right,
    /// Without a fold.
    One,
}

/// A leaf with its paper under the frame.
pub fn leaf(kind: Leaf, area: &Area, inside: Node) -> Node {
    let (plate, dark, under) = match kind {
        Leaf::Left => (Plate::Bar, true, full("book.ground").tone(solid(area.color))),
        Leaf::Right => (Plate::Bar, false, full("book.paper")),
        Leaf::One => (Plate::Panel, false, full("book.paper")),
    };
    let front = Node { plate: Some(plate), chosen: dark, ..column(vec![inside.fill()]).fill() };
    stack(vec![under, front])
}

/// The pages in the room, and the index on them. The index lies in front.
pub fn standing(s: &Stand, pages: Node, index: Node) -> Node {
    let book = column(vec![pages.fill()]).fill();
    let book = Node { pad: wusel_ui::geom::Sides { left: s.left, right: s.right, top: s.top, bottom: s.bottom }, ..book };
    stack(vec![book, index]).fill()
}

pub struct Maker<'a> {
    pub page: &'a Page,
    pub room: &'a Room,
    pub marks: &'a HashMap<Id, &'static str>,
    pub stand: Stand,
    pub area: Area,
}

/// Something that wants a place on a leaf.
struct Piece<'a> {
    slot: &'a str,
    body: Option<&'a Body>,
    /// Made as soon as its height is known.
    make: Box<dyn FnOnce(f32) -> Node + 'a>,
    /// Height it needs at least.
    least: f32,
    /// It takes what is left.
    grows: f32,
    /// Lower ones get their place first.
    rank: i32,
}

impl<'a> Maker<'a> {
    pub fn new(page: &'a Page, room: &'a Room, marks: &'a HashMap<Id, &'static str>) -> Maker<'a> {
        Maker { page, room, marks, stand: Stand::of(room), area: area(&page.kind) }
    }

    /// The tabs that decide what the page shows.
    fn tabs(&self) -> Option<(&'a str, &'a Pick)> {
        self.page.parts.iter().find_map(|p| match &p.body {
            Body::Pick(k) if k.tabs => Some((p.slot, k)),
            _ => None,
        })
    }

    /// The buttons of a page. On a page nobody told us about: those with the
    /// one it is about.
    fn act(&self) -> Option<(&'a str, &'a Items)> {
        let parts = || self.page.parts.iter().filter_map(|p| if let Body::Items(l) = &p.body { Some((p.slot, l)) } else { None });
        parts().find(|p| p.0 == "act").or_else(|| parts().find(|(s, l)| !["main", "list", "more", "news", "people"].contains(s) && l.items.first().is_some_and(|i| i.rank == Rank::Main)))
    }

    fn back(&self, small: bool) -> Option<Node> {
        let word = self.page.back.as_ref()?;
        let n = if small {
            row(vec![sign(Sign::Left, 30.0)]).align(Align::Center, Align::Center).least(self.stand.t, 0.0)
        } else {
            row(vec![sign(Sign::Left, 24.0), label(word).wide()]).gap(12.0)
        };
        Some(press(BACK, n).plate(Plate::Main).key(Action::Back).help(word))
    }

    /// An index tab of a pick: light paper, in front of all others if it is
    /// the chosen one.
    fn marks_of(&self, k: &Pick, side: bool) -> Vec<Node> {
        let make = |_: usize, name: &str| {
            let word = label(name).centered().wide();
            let n = row(vec![if side { word.lines(2) } else { word }]).fill();
            if side { n.pad(-10.0, 0.0) } else { n }
        };
        let tabs = skin::pick_items(k, make).into_iter().enumerate();
        tabs.map(|(n, tab)| {
            let chosen = n == k.at;
            let mut under = Vec::new();
            if !chosen {
                under.push(space().plate(if side { Plate::Tab } else { Plate::Strip }).chosen(!side));
            }
            under.push(tab.plate(if side { Plate::Tab } else { Plate::Quiet }).fill());
            stack(under)
        })
        .collect()
    }

    fn index_width(k: &Pick) -> f32 {
        k.names.iter().map(|n| (wide(n, 28.0) + 52.0).max(74.0)).sum::<f32>() + 180.0
    }

    /// The row of index tabs over the pages. `false`: the tabs have no room
    /// there.
    pub fn index(&self, extra: Vec<Node>) -> (Node, bool) {
        let s = &self.stand;
        if s.side {
            return self.index_beside();
        }
        // those behind the chosen one are a little lower
        let high = s.t.max(62.0) + 6.0;
        let mut kids = Vec::new();
        let tiny = self.room.w < 1100.0;
        if let Some(b) = self.back(tiny) {
            let w = if tiny { s.t + 10.0 } else { (wide(self.page.back.as_deref().unwrap_or(""), 28.0) + 150.0).clamp(150.0, 330.0) };
            kids.push(b.width(Len::Units(w)).height(Len::Units(high)));
        }
        let mut free = self.room.w - 2.0 * s.left - 44.0 - extra.len() as f32 * (s.t + 80.0) - if kids.is_empty() { 0.0 } else { 250.0 };
        let mut shown = true;
        // (a little more than its letters: [`short`] counts like that)
        let name = (wide(&self.page.title, 40.0) * 1.06 + 70.0).min(560.0);
        let tabs = self.tabs();
        if let Some((_, k)) = tabs {
            shown = Self::index_width(k) < free - name.min(360.0);
            if shown {
                free -= Self::index_width(k);
            }
        }
        if !self.page.title.is_empty() {
            let w = name.min(free).max(120.0);
            // (of a name that is too long, what is behind the colon, as on the map)
            let own = self.page.title.rsplit_once(": ").filter(|_| wide(&self.page.title, 40.0) + 56.0 > w).map_or(&*self.page.title, |x| x.1);
            let word = row(vec![head(&short(own, 40.0, w - 56.0, 1)).centered().wide()]).pad(26.0, 0.0);
            kids.push(word.plate(self.area.tab).chosen(true).width(Len::Units(w)).height(Len::Units(high + 8.0)));
        }
        if let (Some((_, k)), true) = (tabs, shown) {
            kids.push(hint(Action::PreviousTab, "").width(Len::Units(66.0)).height(Len::Units(high)));
            for (n, tab) in self.marks_of(k, false).into_iter().enumerate() {
                let w = (wide(&k.names[n], 28.0) + 52.0).max(74.0).max(self.room.finger);
                kids.push(tab.width(Len::Units(w)).height(Len::Units(if n == k.at { high + 2.0 } else { high - 6.0 })));
            }
            kids.push(hint(Action::NextTab, "").width(Len::Units(66.0)).height(Len::Units(high)));
        }
        if !extra.is_empty() {
            kids.push(space().height(Len::Fit));
            kids.extend(extra.into_iter().map(|n| n.height(Len::Units(high))));
        }
        let x = if self.room.w < 1100.0 { s.left + 4.0 } else { s.left + 26.0 };
        // a group: a stick goes along the tabs, not to what lies under them
        let all = row(kids).align(Align::End, Align::Start).gap(8.0).height(Len::Units(s.top + 9.0)).wide().pad(x, 0.0).group();
        (all.anchor(0.0, 0.0), shown)
    }

    /// On a phone: under each other at the left edge.
    fn index_beside(&self) -> (Node, bool) {
        let s = &self.stand;
        let w = s.left - 8.0;
        let mut kids = Vec::new();
        if let Some(b) = self.back(false) {
            kids.push(b.height(Len::Units(s.t)).pad(-10.0, 0.0));
        }
        let mut shown = true;
        if let Some((_, k)) = self.tabs() {
            shown = k.names.iter().all(|n| n.split(' ').all(|word| wide(word, 24.0) < w - 30.0));
            if shown {
                let marks = self.marks_of(k, true).into_iter().map(|n| n.height(Len::Units(s.t))).collect();
                kids.push(scroll("index", column(marks).gap(8.0).pad(5.0, 8.0)));
            }
        }
        (column(kids).gap(4.0).width(Len::Units(w)).tall().pad(0.0, 26.0).anchor(0.0, 0.0), shown)
    }

    /// Puts the pieces under each other. What has no room gets a button that
    /// opens it; such buttons stand together in rows.
    fn fill(&self, mut pieces: Vec<Piece<'a>>, room: f32, w: f32, end: Option<(Node, f32)>, bare: bool) -> Node {
        let gap = 14.0;
        // every size is rounded to whole pixels
        let room = room + gap - end.as_ref().map_or(0.0, |e| e.1 + gap) - 4.0;
        let mut out: Vec<bool> = vec![false; pieces.len()];
        let widest = (((w + 12.0) / 242.0) as usize).max(1);
        // where there is hardly room for the page itself there is one row of
        // doors, and the last one opens all that is missing
        let tiny = self.stand.h < 500.0;
        // what is taken, with the doors to what is left out
        let used = |out: &[bool]| {
            let doors = pieces.iter().zip(out).filter(|(p, out)| **out && p.body.is_some() && p.slot != "help").count();
            let rows = if tiny { doors.min(1) } else { doors.div_ceil(widest) } as f32;
            let doors = if doors > 0 { rows * (self.stand.t + 12.0) - 12.0 + gap } else { 0.0 };
            // without anything that grows there is a space
            let still = pieces.iter().zip(out).all(|(p, out)| *out || p.grows == 0.0);
            let doors = doors + if still { gap } else { 0.0 };
            pieces.iter().zip(out).filter(|(_, out)| !**out).map(|(p, _)| p.least + gap).sum::<f32>() + doors
        };
        // the least important goes first
        while used(&out) > room {
            let last = (0..pieces.len()).filter(|i| !out[*i] && pieces[*i].rank > 0).max_by_key(|i| pieces[*i].rank);
            let Some(i) = last else { break };
            out[i] = true;
        }
        // some of it may have room after all
        let mut order: Vec<usize> = (0..pieces.len()).filter(|i| out[*i]).collect();
        order.sort_by_key(|i| pieces[*i].rank);
        for i in order {
            out[i] = false;
            out[i] = used(&out) > room;
        }
        let free = (room - used(&out)).max(0.0);
        // what cannot go and still is too much: whatever can be moved in its
        // place gets less of it
        let soft: f32 = pieces.iter().zip(&out).filter(|(p, out)| !**out && p.grows > 0.0).map(|(p, _)| p.least).sum();
        let less = if soft > 0.0 { (1.0 - (used(&out) - room).max(0.0) / soft).max(0.2) } else { 1.0 };
        let grow: f32 = pieces.iter().zip(&out).filter(|(_, out)| !**out).map(|(p, _)| p.grows).sum();
        let mut gone: Vec<usize> = (0..pieces.len()).filter(|i| out[*i] && pieces[*i].body.is_some() && pieces[*i].slot != "help").collect();
        let many = gone.len().clamp(1, widest);
        let all = tiny && gone.len() > widest;
        if all {
            // the last door does not have these
            let own = |i: &usize| ["main", "list", "people", "tabs"].contains(&pieces[*i].slot);
            gone.sort_by_key(|i| (!own(i), pieces[*i].rank));
            gone.truncate(gone.iter().filter(|i| own(i)).count().max(widest.saturating_sub(1)));
        }
        let mut row_of = Vec::new();
        let mut kids: Vec<Node> = Vec::new();
        let mut grows = false;
        let (mut low, mut foot) = (false, usize::MAX);
        for (i, p) in pieces.drain(..).enumerate() {
            if out[i] {
                if let Some(b) = p.body
                    && gone.contains(&i)
                {
                    row_of.push(door(p.slot, b, w / many as f32 - 12.0, self.stand.t).height(Len::Units(self.stand.t)));
                }
                continue;
            }
            grows |= p.grows > 0.0;
            // help and the like stand at the lower end
            if matches!(p.slot, "help" | "hints") && !low {
                low = true;
                foot = kids.len();
            }
            let h = if p.grows > 0.0 { p.least * less + free * p.grows / grow } else { p.least };
            kids.push((p.make)(h).height(Len::Units(h)));
        }
        if all {
            row_of.push(press(id("behind:*"), row(vec![label("…").centered().wide(), sign(Sign::Down, 22.0)])).plate(Plate::Button).wide().height(Len::Units(self.stand.t)));
        }
        foot = foot.min(kids.len());
        if !row_of.is_empty() {
            kids.insert(foot, grid(100.0, many, row_of).gap(12.0));
            foot += 1;
        }
        if !grows {
            // an empty leaf has a picture
            let n = if free > 250.0 && w > 300.0 && end.is_none() && !bare {
                let name = format!("book.mark.{}", self.area.emblem);
                let z = ((w - 40.0) / world::MARK.0).min(free * 0.8 / world::MARK.1).min(1.8);
                column(vec![whole(&*name, world::MARK.0 * z, world::MARK.1 * z)]).align(Align::Center, Align::Center).fill()
            } else {
                space()
            };
            kids.insert(foot, n);
        }
        kids.extend(end.map(|e| e.0));
        column(kids).gap(gap).fill()
    }

    /// What a slip needs to have its name on one line.
    fn need(i: &Item) -> f32 {
        let size = if i.rank == Rank::Main { 40.0 } else { 28.0 };
        let signs = if i.sign.is_some() || i.locked { size * 1.5 } else { 0.0 } + if i.key.is_some() { 62.0 } else { 0.0 };
        (wide(&i.name, size) * 1.06).max((wide(&i.note, 27.0) * 1.06).min(260.0)) + 62.0 + signs + if i.pic.is_some() { 110.0 } else { 0.0 }
    }

    /// The buttons of a page: the first is the one it is about.
    fn acts(&self, l: &Items, w: f32) -> (Node, f32) {
        let t = self.stand.t;
        let Some((first, rest)) = l.items.split_first() else { return (space().height(Len::Fit), 0.0) };
        let n = rest.len();
        let names: f32 = l.items.iter().map(Self::need).sum();
        let room = w - 16.0 * n as f32;
        let beside = n > 0 && n <= 2 && names < room;
        let first_w = if beside { room - rest.iter().map(|i| Self::need(i) * room / names).sum::<f32>() } else { w };
        let high = t.max(84.0).max(slip_h(first, first_w));
        let first = slip(first, first_w).height(Len::Units(high));
        if n == 0 {
            return (first.wide(), high);
        }
        if beside {
            let mut kids = vec![first.wide()];
            for i in rest {
                let w = Self::need(i) * room / names;
                kids.push(slip(i, w).width(Len::Units(w)).height(Len::Units(high)));
            }
            return (row(kids).gap(16.0).height(Len::Units(high)), high);
        }
        let (grid, h) = self.slips(rest, None, w, 240.0);
        (column(vec![first.wide(), grid]).gap(12.0), high + 12.0 + h)
    }

    /// The same where a story stands above them: too many for both stand behind a door, and the button of the page stays.
    fn acts_below(&self, l: &Items, w: f32) -> (Node, f32) {
        let (all, h) = self.acts(l, w);
        if l.items.len() < 4 || h + 240.0 <= self.stand.h {
            return (all, h);
        }
        let (first, t) = (&l.items[0], self.stand.t);
        let high = t.max(84.0).max(slip_h(first, w));
        let more = Items::new("act-rest", l.items[1..].to_vec());
        let rest = door(self.act().map_or("act", |a| a.0), &Body::Items(more), w, t).height(Len::Units(t));
        (column(vec![slip(first, w).height(Len::Units(high)).wide(), rest.wide()]).gap(12.0), high + 12.0 + t)
    }

    /// Slips of the same size, as many beside each other as their names
    /// allow.
    fn slips(&self, l: &[Item], chosen: Option<usize>, w: f32, least: f32) -> (Node, f32) {
        let long = l.iter().map(Self::need).fold(least, f32::max).min(w);
        let mut most = (((w + 12.0) / (long + 12.0)) as usize).clamp(1, l.len().max(1));
        // several under each other: rather long names on two lines
        if most == 1 && l.len() > 2 && l.iter().all(|i| Self::need(i) - wide(&i.name, 28.0) * 1.06 + word(&i.name, 28.0) * 1.06 <= (w - 12.0) / 2.0) {
            most = 2;
        }
        let one = (w - 12.0 * (most as f32 - 1.0)) / most as f32;
        let h = l.iter().map(|i| slip_h(i, one)).fold(self.stand.t, f32::max);
        let all = l.iter().enumerate().map(|(n, i)| slip(i, one).chosen(chosen == Some(n)).height(Len::Units(h))).collect();
        (grid(100.0, most, all).gap(12.0), l.len().div_ceil(most) as f32 * (h + 12.0) - 12.0)
    }

    fn small(&self, l: &Items, w: f32) -> (Node, f32) {
        let t = self.stand.t;
        if !l.heads.is_empty() {
            let (mut all, mut high) = (Vec::new(), 0.0);
            for (head, part) in l.parted() {
                if !head.is_empty() {
                    all.push(note(&head).lines(1).height(Len::Units(40.0)));
                    high += 52.0;
                }
                let (n, h) = self.small(&part, w);
                all.push(n);
                high += h + 12.0;
            }
            return (column(all).gap(12.0), high - 12.0);
        }
        // plain colours to choose from
        if l.items.iter().all(|i| i.pic.is_some() && i.name.chars().count() < 3) {
            let one = |(n, i): (usize, &Item)| {
                let mut b = press(i.id, stack(vec![full(i.pic.unwrap_or_default())])).plate(Plate::Button).chosen(l.chosen == Some(n)).height(Len::Units(t)).help(&i.help).pad(-10.0, 0.0);
                (b.first, b.off) = (i.first, i.locked);
                b
            };
            let most = ((w / (t + 12.0)) as usize).max(1);
            let lines = l.items.len().div_ceil(most) as f32;
            return (grid(t, most, l.items.iter().enumerate().map(one).collect()).gap(12.0), lines * (t + 12.0) - 12.0);
        }
        // how something is going on is not a button
        if let [i] = &l.items[..]
            && i.progress.is_some()
        {
            let mut n = column(vec![label(&i.name).centered(), progress(i.progress.unwrap_or(0.0)).wide()]).gap(10.0).wide();
            n.id = i.id;
            return (n, 70.0);
        }
        self.slips(&l.items, l.chosen, w, 170.0)
    }

    /// The map of a match, or anything else that is one thing with a picture.
    fn portrait(&self, i: &Item, w: f32) -> Node {
        let room = w - 40.0 - if i.badge.is_empty() { 0.0 } else { 56.0 };
        let mut below = vec![label(&short(&i.name, 28.0, room, 1)).wide()];
        if i.sign == Some(Sign::Trial) && !i.note.is_empty() {
            // (what is still being tried out says so, however long the name is)
            let i = Item { note: short(&i.note, 27.0, room - 28.0, 1).into(), ..i.clone() };
            below = vec![column(vec![below.remove(0), skin::note_of(&i, 1)]).gap(0.0).wide()];
        } else if !i.note.is_empty() && wide(&i.name, 28.0) + wide(&i.note, 28.0) + 40.0 < room {
            below.push(note(&i.note).right());
        }
        if !i.badge.is_empty() {
            below.insert(0, shield(&i.badge, false, 42.0));
        }
        let pic = i.pic.map_or_else(|| full("book.deep"), |p| mounted(p, true).fill());
        let mut n = press(i.id, column(vec![pic, row(below)]).gap(8.0)).plate(Plate::Card).pad(4.0, 2.0).wide();
        (n.key, n.first, n.off) = (i.key, i.first, i.locked);
        n.help(&i.help)
    }

    /// Any page.
    pub fn compose(&self) -> Node {
        let s = self.stand;
        let parts = &self.page.parts;
        let buttons = |l: &Items| l.items.iter().all(|i| i.rank != Rank::Normal);
        let has = |f: &dyn Fn(&Part) -> bool| parts.iter().any(f);
        let table = has(&|p| matches!(p.body, Body::People(_)));
        let lists = has(&|p| matches!(&p.body, Body::Items(l) if !buttons(l)));
        let settings = has(&|p| p.slot == "main" && matches!(p.body, Body::Options(_)));
        let own = has(&|p| matches!(p.body, Body::Own(_)));
        let told = has(&|p| p.slot == "story");
        // a map that is seen while somebody turns its settings stays in sight
        let pictured = settings && has(&|p| p.slot == "story" && matches!(p.body, Body::Story { pic: Some(_), .. }));
        // what is told is told on the right, unless something large is there
        let story_right = !(table || settings || own);
        // a page of its own kind gets both leaves
        let alone = self.page.is_broad() || own && parts.iter().all(|p| matches!(p.body, Body::Own(_) | Body::Explain(_)));
        // a table that needs more than a leaf as well
        let right_w = s.inner(s.w * 0.6);
        let broad = parts.iter().any(|p| matches!(&p.body, Body::People(x) if table_w(x, right_w) > right_w));
        let one_leaf = !s.spread || alone || broad;
        // a large window shows the rules of a match, too
        let open = table && !one_leaf && self.room.w >= skin::TELLS;
        let list_left = (told && story_right) || settings || table;
        // here the numbers come first, then their picture
        let repeat = &*self.page.kind == "repeat";
        // a list and its conditions, and nothing else: a leaf for each
        let halves = !one_leaf
            && lists
            && has(&|p| p.slot == "rules")
            && parts.iter().all(|p| match &p.body {
                Body::Items(l) => !buttons(l),
                Body::Options(_) => p.slot == "rules",
                _ => false,
            });
        let fold: f32 = if one_leaf {
            1.0
        } else if halves {
            0.5
        } else if settings || own || (!told && lists) {
            if s.w > 1400.0 { 0.40 } else { 0.38 }
        } else if table {
            0.4
        } else {
            0.5
        };
        // a pick cannot be narrower than its longest name
        let least = parts.iter().filter_map(|p| if let Body::Pick(k) = &p.body { Some(pick_w(k, self.room).0) } else { None }).fold(0.0, f32::max);
        let fold = if one_leaf { fold } else { fold.max(((least + 68.0) / s.w).min(0.5)) };
        let (wl, wr) = (s.w * fold, s.w * (1.0 - fold));
        let (index, shown) = self.index(if s.spread { Vec::new() } else { self.corner() });
        let tiny = s.h < 500.0;
        let (mut left, mut right, mut act): (Vec<Piece>, Vec<Piece>, Option<(Node, f32)>) = Default::default();
        let line = s.t + 12.0;
        // what a list needs at least, where there is not much
        let low = |lines: f32| (lines * s.t).min(s.h * 0.42);
        // a list and a table under each other, on a phone
        let stacked = one_leaf && table && self.room.h < 830.0 && has(&|p| p.slot == "list" && matches!(p.body, Body::Items(_)));
        // something is only told: then the other leaf has the picture
        let quiet = s.spread && !one_leaf && told && parts.iter().all(|p| match &p.body {
            Body::Story { .. } => p.slot == "story",
            Body::Items(l) => l.items.is_empty() || p.slot == "bar" || self.act().is_some_and(|a| a.0 == p.slot),
            _ => false,
        });
        if s.side || !self.page.note.is_empty() {
            let mut names = Vec::new();
            if s.side && !self.page.title.is_empty() {
                names.push(head(&self.page.title).wide());
            }
            // what does not fit into the line gets lines of its own, where there is room
            let w = s.inner(if one_leaf { s.w } else { wl });
            let beside = if names.is_empty() { w } else { w - wide(&self.page.title, 40.0) * 1.05 - 20.0 };
            let words = if self.page.note.is_empty() { 0 } else { lines_of(&self.page.note, 26.0, w).min(4) };
            if words > 0 && wide(&self.page.note, 26.0) * 1.05 > beside {
                let least = f32::from(words) * 35.0;
                let rank = if repeat { 0 } else { 8 };
                let n = Piece { slot: "note", body: None, make: Box::new(move |_| note(&short(&self.page.note, 26.0, w, words)).lines(words).wide()), least, grows: 0.0, rank };
                left.push(n);
            } else if words > 0 {
                names.push(note(&self.page.note).width(if s.side { Len::Fit } else { Len::Fill(1.0) }).spare());
            }
            if !names.is_empty() {
                left.insert(0, Piece { slot: "", body: None, make: Box::new(|_| row(names).gap(20.0)), least: 46.0, grows: 0.0, rank: if tiny { 7 } else { 0 } });
            }
        }
        // (the numbers of the games are short: all of them in one row, and more room for a picture)
        let games = |p: &Part, k: &Pick| p.slot == "game" && pick_w(k, self.room).0 <= s.inner(wl);
        for p in parts {
            let iw = s.inner(if one_leaf { s.w } else if list_left && !matches!(p.body, Body::People(_)) { wl } else { wr });
            let piece = |node: Node, least, grows, rank| Piece { slot: p.slot, body: Some(&p.body), make: Box::new(|_| node), least, grows, rank };
            match &p.body {
                Body::Pick(k) if k.tabs && shown && self.tabs().is_some_and(|t| t.0 == p.slot) => {}
                Body::Pick(k) if k.tabs && s.spread && !s.side && k.names.len() > 3 && !games(p, k) && !lists => {
                    // many parts: a register down the leaf
                    let (n, most, least) = (k.names.len() as f32, s.t.min(58.0).max(self.room.finger), self.room.finger.max(44.0));
                    let make = move |h: f32| {
                        // (closer together, if all of them are in view then)
                        let close = ((h - 14.0) / n - 4.0).floor();
                        let (high, gap) = if n * (most + 7.0) + 9.0 > h && close >= least && close < most { (close, 4.0) } else { (most, 7.0) };
                        let marks: Vec<Node> = skin::pick_items(k, |_, n| row(vec![label(n).wide()])).into_iter().map(|n| n.height(Len::Units(high))).collect();
                        scroll(p.slot, column(marks).gap(gap).pad(9.0, 8.0))
                    };
                    left.push(Piece { make: Box::new(make), ..piece(space(), (n * (s.t + 1.0) + 16.0).min(if pictured { 3.0 } else { 4.5 } * s.t), 3.0, 1) });
                }
                Body::Pick(k) => {
                    // which parts there are can be seen without a name
                    let k = &Pick { name: if tiny && k.tabs { "".into() } else { k.name.clone() }, ..k.clone() };
                    let rank = if k.tabs { 0 } else { 3 };
                    let here = p.slot == "difficulty" && story_right && !one_leaf;
                    let room = s.inner(if one_leaf { s.w } else if here { wr } else { wl });
                    let k = &pick_says(k.clone(), room);
                    let (above, h) = pick_h(k, room, self.room);
                    let to = if here { &mut right } else { &mut left };
                    to.push(piece(if here || one_leaf { pick(k, above) } else { on_slip(pick(k, above)) }, h, 0.0, rank));
                }
                Body::Search { .. } => left.push(piece(search(&p.body).unwrap_or_else(space), line, 0.0, if p.slot == "search" { 2 } else { 3 })),
                Body::Party(x) => {
                    let h = if s.h < 460.0 { 84.0 } else { 104.0 };
                    left.push(piece(crate::party::area(x, iw, h), h, 0.0, 0));
                }
                Body::Explain(n) => {
                    // next to what it is about
                    let to = if settings && !one_leaf { &mut right } else { &mut left };
                    to.push(piece(explain(*n), *n as f32 * 37.0, 0.0, 8));
                }
                Body::People(x) => {
                    let all = x.rows.len() as f32 * (s.t + 6.0) + 46.0 + x.under_h();
                    let least = match () {
                        _ if s.h > 720.0 => all.min(s.h * 0.62).max(low(4.0)),
                        _ if stacked => (4.0 * s.t).min(s.h * 0.55),
                        _ => low(4.0),
                    };
                    // (what is left over is for the rules below them, if these are open)
                    let rules = open && has(&|p| p.slot == "rules" && matches!(p.body, Body::Options(_)));
                    right.push(piece(people(x, iw), least, if rules && least >= all { 0.01 } else { 5.0 }, 0));
                }
                // all about what is chosen on the other leaf
                Body::Own(f) if p.slot == "story" => {
                    let room = Room { w: s.inner(if one_leaf { s.w } else { wl }), ..*self.room };
                    let body = if p.opens_itself() { None } else { Some(&p.body) };
                    left.push(Piece { slot: p.slot, body, make: Box::new(move |h| f(&Room { h, ..room })), least: 300.0, grows: 5.0, rank: 5 });
                }
                Body::Own(f) => {
                    let room = Room { w: s.inner(if one_leaf { s.w } else { wr }), ..*self.room };
                    right.push(Piece { slot: p.slot, body: Some(&p.body), make: Box::new(move |h| f(&Room { h, ..room })), least: 420.0f32.min(s.h * if repeat && one_leaf { 0.3 } else { 0.72 }), grows: 5.0, rank: 0 });
                }
                Body::Options(o) if o.is_empty() => {}
                Body::Options(o) if p.slot == "main" => right.push(piece(skin::options_list(o, self.room, s.inner(if one_leaf { s.w } else { wr })), low(4.0), 5.0, 0)),
                Body::Options(o) => {
                    // a few conditions: each is a line of its own
                    let to_right = table || (p.slot == "rules" && !one_leaf && !halves && !repeat);
                    let w = s.inner(if one_leaf { s.w } else if to_right { wr } else { wl });
                    let h = o.iter().map(|e| entry_h(e, w, self.room) + 6.0).sum::<f32>() - 6.0;
                    if open {
                        // as many of them as there is room for below the places
                        let n = scroll(id(p.slot).at(1), column(skin::entries(o, self.room, w)).gap(6.0));
                        right.push(piece(n, h.min(s.h * 0.3), 3.0, 6));
                        continue;
                    }
                    let n = column(skin::even_entries(o, w)).gap(6.0);
                    if let Some(first) = unfolded(o) {
                        // (it stays where it was unfolded: there it can be moved)
                        let least = o[..first].iter().map(|e| entry_h(e, w - 60.0, self.room) + 6.0).sum::<f32>();
                        let to = if to_right { &mut right } else { &mut left };
                        to.push(piece(scroll(id(p.slot).at(1), n), least, 3.0, 6));
                        continue;
                    }
                    if halves || repeat {
                        // what the page is for: more than there is room for can be moved
                        // (rather too much room than a line that is cut)
                        let h = o.iter().map(|e| entry_h(e, w - 60.0, self.room) * 1.06 + 6.0).sum::<f32>();
                        let least = h.min(s.h * 0.55);
                        let n = scroll(id(p.slot).at(1), n);
                        left.push(piece(n, least, if least < h { 3.0 } else { 0.0 }, if repeat { 1 } else { 6 }));
                        continue;
                    }
                    let to = if to_right { &mut right } else { &mut left };
                    to.push(piece(n, h, 0.0, 6));
                }
                // what the others say stays in sight: two lines at least, and rather than the map's picture
                Body::Story { text, .. } if p.slot == "chat" => {
                    let w = s.inner(if one_leaf { s.w } else { wl });
                    let need = text_h(text, w);
                    let make = Box::new(move |h| story(p.slot, "", text, None, (w, h)));
                    left.push(Piece { slot: p.slot, body: Some(&p.body), make, least: need.min(2.0 * 37.0) + 14.0, grows: if need > 2.0 * 37.0 { 2.0 } else { 0.0 }, rank: 1 });
                }
                Body::Story { title, text, pic } => {
                    let main = p.slot == "story";
                    let right_here = main && story_right && !one_leaf;
                    let w = s.inner(if right_here { wr } else if one_leaf { s.w } else { wl });
                    let cut = matches!(&*self.page.kind, "campaign" | "campaigns" | "saves" | "replays" | "loading");
                    let mut pic = *pic;
                    if right_here && !quiet && self.page.is_steady() {
                        let (pic, pictured) = (pic.map(|x| mounted(x, cut)), self.page.is_pictured());
                        let finger = self.room.finger;
                        // (its window has room at least)
                        let least = 190.0f32.max(2.0 * finger + 6.0);
                        let make = Box::new(move |h| steady_story(p.slot, title, text, pic, pictured, (w, h), finger));
                        right.push(Piece { slot: p.slot, body: Some(&p.body), make, least, grows: 2.0, rank: 0 });
                        continue;
                    }
                    if let (Some(x), true) = (pic, quiet) {
                        left.push(Piece { slot: "picture", body: None, make: Box::new(move |h| column(vec![mounted(x, false).height(Len::Units(h.min(w * 0.72)))]).align(Align::Stretch, Align::Center)), least: 200.0, grows: 1.0, rank: 1 });
                        pic = None;
                    }
                    // a short text without a picture gets one of ours
                    let emblem = (right_here && !quiet && text.chars().count() < 260).then(|| id(&format!("book.mark.{}", self.area.emblem)).into());
                    let own = pic.is_none();
                    let pic = pic.or(emblem).map(|x| mounted(x, cut && !own));
                    let need = text_h(text, w);
                    // (a little more than the lines need, or a bar appears beside a text that is seen whole)
                    let words = title_h(title, w) + need.min(if right_here { 80.0 } else { 130.0 }) + 4.0;
                    // on the left the picture of the leaf stands below it
                    let grows = if pic.is_some() || need > 130.0 || right_here { 2.0 } else { 0.0 };
                    let least = words + if pic.is_some() && !right_here { 170.0 } else { 0.0 };
                    let rank = match () {
                        _ if right_here => 0,
                        // (before a mission it is what the page is about)
                        _ if &*self.page.kind == "briefing" => 1,
                        _ if pictured => 3,
                        _ => 5,
                    };
                    let make = Box::new(move |h| story(p.slot, title, text, pic, (w, h)));
                    let n = Piece { slot: p.slot, body: Some(&p.body), make, least, grows, rank };
                    if right_here { right.push(n) } else { left.push(n) }
                }
                Body::Items(l) if self.act().is_some_and(|a| a.0 == p.slot) => {
                    if one_leaf && s.h < 440.0 {
                        // it stands in the index row, and several are behind a door
                        if !self.on_top(l) {
                            left.push(piece(door(p.slot, &p.body, s.inner(s.w), s.t), s.t, 0.0, 4));
                        }
                        continue;
                    }
                    let w = s.inner(if one_leaf { s.w } else { wr });
                    act = Some(if one_leaf { (self.act_line(l), self.act_h(l)) } else if story_right { self.acts_below(l, w) } else { self.acts(l, w) });
                }
                Body::Items(l) if l.items.len() == 1 && !matches!(p.slot, "main" | "list") && l.items[0].pic.is_some() && l.items[0].progress.is_none() => {
                    left.push(piece(self.portrait(&l.items[0], s.inner(if one_leaf { s.w } else { wl })), if s.h < 720.0 { 160.0 } else { 230.0 }, 3.0, 2));
                }
                Body::Items(l) if !buttons(l) => {
                    let placed = if p.slot == "main" { self.on_picture() } else { None };
                    let w = if list_left { s.inner(wl) } else { iw };
                    // (where one is only chosen to set it there may be hundreds: lines, or two of them would be all there is)
                    let shelved = has_pictures(l) && w > 520.0 && s.h > 420.0 && !(settings && p.slot == "list");
                    // (in a large window, or with many of them, the filters wait behind their button rather than leave little of the list)
                    let much = skin::many_filters(self.page) || self.room.w >= skin::TELLS && has(&|p| p.slot == "filter");
                    let (cards, few) = if much { (460.0f32, 6.0) } else { (230.0, 2.5) };
                    let least = if shelved { cards.min(s.h * 0.42) } else { low(few) };
                    // (a card that is cut has no name: where there is no room for a whole one there are lines)
                    let finger = self.room.finger;
                    let make = Box::new(move |room| if shelved && room >= card_size(l, w, finger).1 { shelf(l, w, told, finger) } else { lines(l, w, finger) });
                    // a list and what belongs to the chosen one: the list can be opened
                    // (so can one above a table, of which two lines would be left)
                    let rank = if p.slot == "list" && (stacked || tiny && has(&|p| p.slot == "main")) { 1 } else { 0 };
                    let mut n = Piece { slot: p.slot, body: Some(&p.body), make, least, grows: 4.0, rank };
                    if let Some((placed, need)) = placed {
                        // (names that lie on each other can be neither read nor touched)
                        let list = n.make;
                        n.make = Box::new(move |room| if need < w * room { placed } else { list(room) });
                    }
                    if list_left || one_leaf { left.push(n) } else { right.push(n) }
                }
                Body::Items(l) if l.items.is_empty() => {}
                Body::Items(l) => {
                    let main = p.slot == "main" || p.slot == "bar";
                    let to_right = !one_leaf && ((p.slot == "more" && table) || (p.slot == "bar"));
                    let w = s.inner(if one_leaf { s.w } else if to_right { wr } else { wl });
                    let (n, h) = if p.slot == "main" { self.acts(l, w) } else { self.small(l, w) };
                    // more than there is room for can be moved
                    let least = if main { h.min(s.h * 0.55) } else { h };
                    let make = Box::new(move |room| if room + 1.0 < h { scroll(id(p.slot).at(1), n.pad(4.0, 4.0)) } else { n });
                    let n = Piece { slot: p.slot, body: Some(&p.body), make, least, grows: if least < h { 3.0 } else { 0.0 }, rank: if main { 0 } else { 4 } };
                    if to_right { right.push(n) } else { left.push(n) }
                }
            }
        }
        // what buttons do that stand nowhere else
        let known = |a: Action| {
            a == Action::Search || self.act().is_some_and(|l| l.1.items.iter().any(|i| i.key == Some(a)))
        };
        // as many beside each other as there is room for
        let mut hints: Vec<Vec<Node>> = Vec::new();
        let mut free = 0.0;
        for (a, word) in self.page.hints.iter().filter(|h| !known(h.0)) {
            let w = wide(word, 27.0) * 1.05 + 124.0;
            if hints.is_empty() || w > free {
                hints.push(Vec::new());
                free = s.inner(if one_leaf { s.w } else { wl });
            }
            free -= w;
            hints.last_mut().into_iter().for_each(|l| l.push(hint(*a, word)));
        }
        if !hints.is_empty() {
            let least = hints.len() as f32 * 50.0 - 6.0;
            let make = |_| column(hints.into_iter().map(|l| row(l).gap(24.0).height(Len::Units(44.0))).collect()).gap(6.0);
            left.push(Piece { slot: "hints", body: None, make: Box::new(make), least, grows: 0.0, rank: 9 });
        }
        // tools stand above the list they belong to, everything else below
        let place = |p: &Piece| match (p.slot, p.body) {
            ("" | "note", _) => 0,
            (_, Some(Body::Pick(k))) if k.tabs => 1,
            (_, Some(Body::Search { .. })) if p.slot != "say" => 2,
            (_, Some(Body::Pick(_))) if p.slot != "open" => 3,
            ("filter", _) => 4,
            ("help", _) => 9,
            ("hints", _) => 10,
            ("more", _) => 8,
            ("say", _) => 7,
            _ => 5,
        };
        left.sort_by_key(place);
        right.sort_by_key(|p| (p.grows == 0.0) as i32);
        let h = s.h - 60.0;
        if one_leaf {
            left.extend(right);
            left.sort_by_key(place);
            // here the main thing comes first
            let pages = leaf(Leaf::One, &self.area, self.single(left, h, act));
            return standing(&s, pages, index);
        }
        // nothing for the right leaf: what is on the left goes there
        if right.is_empty() && act.is_some() {
            let n = left.iter().position(|p| p.grows > 0.0);
            right.extend(n.map(|n| left.remove(n)));
        }
        // Parts, not shares: a wide list must not push the other leaf aside.
        // One picture is enough
        let empty = right.is_empty() && act.is_none();
        let l = leaf(Leaf::Left, &self.area, self.fill(left, h, s.inner(wl), None, empty)).width(Len::Part(fold)).tall();
        let r = leaf(Leaf::Right, &self.area, self.fill(right, h, s.inner(wr), act, false)).width(Len::Part(1.0 - fold)).tall();
        standing(&s, row(vec![l, r]).gap(0.0), index)
    }

    /// The first button of a page on a single leaf, and how wide and high it
    /// is. Where every line counts it is as small as the others.
    fn act_first(&self, l: &Items) -> Option<(Node, f32, f32)> {
        let i = l.items.first()?;
        let all = self.stand.inner(self.stand.w);
        let w = if l.items.len() > 1 { all * 0.6 } else { all };
        // (the one beside it may need more lines)
        let beside = if let [_, one] = &l.items[..] { slip_h(one, all - w - 14.0) } else { 0.0 };
        let h = slip_h(i, w).max(self.stand.t).max(beside);
        if h < 100.0 || self.stand.h >= 500.0 {
            return Some((slip(i, w), w, h));
        }
        let low = Item { rank: Rank::Small, note: "".into(), ..i.clone() };
        let h = slip_h(&low, w).max(self.stand.t).max(beside);
        Some((slip(&low, w).plate(Plate::Main), w, h))
    }

    fn act_h(&self, l: &Items) -> f32 {
        self.act_first(l).map_or(0.0, |a| a.2)
    }

    /// The main button and a door to the rest.
    fn act_line(&self, l: &Items) -> Node {
        let Some((first, w, h)) = self.act_first(l) else { return space().height(Len::Fit) };
        let rest = self.stand.inner(self.stand.w) - w - 14.0;
        let mut kids = vec![first.width(Len::Units(w)).height(Len::Units(h))];
        if let [_, one] = &l.items[..] {
            kids.push(slip(one, rest).wide().height(Len::Units(h)));
        } else if l.items.len() > 2 {
            let more = Items::new("act-rest", l.items[1..].to_vec());
            kids.push(door(self.act().map_or("act", |a| a.0), &Body::Items(more), rest, h).height(Len::Units(h)));
        }
        row(kids).gap(14.0)
    }

    /// There is one button that the page is about; else none of them is more than the others.
    fn on_top(&self, l: &Items) -> bool {
        l.items.len() < 2 || l.items.iter().any(|i| i.rank == Rank::Main)
    }

    /// On the smallest rooms the main button stands beside the title.
    fn corner(&self) -> Vec<Node> {
        if self.stand.h >= 440.0 {
            return Vec::new();
        }
        let act = self.act().filter(|a| self.on_top(a.1)).and_then(|a| a.1.items.first());
        act.map(|i| slip(i, 320.0).width(Len::Units((wide(&i.name, 40.0) + 100.0).min(320.0)))).into_iter().collect()
    }

    fn single(&self, pieces: Vec<Piece<'a>>, h: f32, act: Option<(Node, f32)>) -> Node {
        self.fill(pieces, h, self.stand.inner(self.stand.w), act, false)
    }
}

/// A question, a short list, one part of a page: a loose leaf. Its title and
/// what it asks stay where they are, everything between can be moved.
pub fn sheet(page: &Page, room: &Room) -> Node {
    let marks = HashMap::new();
    let m = Maker::new(page, room, &marks);
    let t = m.stand.t;
    let chips = |l: &Items| l.items.iter().all(|i| i.pic.is_some() && i.name.chars().count() < 3);
    let long = |p: &Part| match &p.body {
        Body::Items(l) => (["main", "list"].contains(&p.slot) || l.items.iter().any(|i| i.rank == Rank::Normal)) && !chips(l),
        Body::People(_) | Body::Own(_) => true,
        _ => false,
    };
    let asks = |p: &Part| p.slot == "act" && matches!(p.body, Body::Items(_));
    // a list, and everything about the chosen one beside it
    let others = page.parts.iter().filter(|p| !long(p) && !asks(p) && !matches!(p.body, Body::Explain(_))).count();
    let two = others > 1 && room.w >= 1100.0 && page.parts.iter().any(long);
    // the paper goes on around it
    let most = room.w - 168.0;
    let names = page.parts.iter().filter_map(|p| if let Body::Items(l) = &p.body { l.items.iter().take(40).map(|i| wide(&i.name, 28.0)).reduce(f32::max) } else { None }).fold(0.0, f32::max);
    let w = match &*page.kind {
        // (its name stands beside the way back)
        "choose" => (names + 250.0).max(word(&page.title, 40.0) * 1.06 + wide(page.back.as_deref().unwrap_or(""), 28.0) + 190.0).clamp(460.0, 820.0),
        _ if two => 1300.0,
        _ if page.is_long() => 1180.0,
        _ => 760.0,
    }
    .min(most);
    let part = if two { (w - 24.0) / 2.0 } else { w };
    let mut last = Vec::new();
    let mut taken = 60.0;
    if let Some(p) = page.parts.iter().find(|p| asks(p))
        && let Body::Items(l) = &p.body
    {
        let (n, h) = m.acts(l, w);
        last.push(n);
        taken += h + 16.0;
    }
    if let Some(n) = page.parts.iter().find_map(|p| if let Body::Explain(n) = &p.body { Some(*n) } else { None }).filter(|_| room.h > 700.0) {
        last.insert(0, explain(n));
        taken += n as f32 * 37.0 + 16.0;
    }
    let mut top = Vec::new();
    if !page.title.is_empty() {
        top.push(head(&page.title).lines(2).wide());
    }
    if let Some(b) = m.back(false) {
        let word = wide(page.back.as_deref().unwrap_or(""), 28.0);
        top.push(b.width(if top.is_empty() { Len::Fill(1.0) } else { Len::Units((word + 154.0).min(w * 0.62)) }).height(Len::Units(t)));
    }
    let high = (room.h - 90.0 - taken - t.max(title_h(&page.title, w * 0.38))).max(120.0);
    let share = if others > 0 && !two { high * 0.5 } else { high };
    let (mut lists, mut rest) = (Vec::new(), Vec::new());
    for p in page.parts.iter().filter(|p| !asks(p)) {
        match &p.body {
            Body::Items(l) if long(p) && !l.heads.is_empty() => lists.push(parted(l, part, room.finger).most(0.0, share)),
            Body::Items(l) if long(p) => {
                let line = if l.items.iter().take(40).any(|i| i.note.chars().count() > 16) { 82.0f32 } else { 62.0 }.max(t) + 6.0;
                lists.push(lines(l, part, room.finger).height(Len::Units((l.items.len() as f32 * line).min(share).max(line))));
            }
            Body::People(x) => lists.push(people(x, part).height(Len::Units(share.min(x.rows.len() as f32 * (t + 6.0) + 60.0 + x.under_h())))),
            Body::Own(f) => lists.push(f(&Room { w: part, h: share, ..*room }).height(Len::Units(share))),
            Body::Items(l) => rest.push(m.small(l, part - 20.0).0),
            Body::Party(x) => rest.push(crate::party::area(x, part - 20.0, 84.0)),
            Body::Pick(k) => rest.push(pick(&Pick { notes: Vec::new(), ..k.clone() }, false)),
            Body::Search { .. } => rest.extend(search(&p.body)),
            Body::Options(o) => rest.push(column(o.iter().map(skin::entry).collect()).gap(6.0)),
            Body::Story { title, text, pic } => {
                if let Some(x) = pic.filter(|_| room.h > 700.0) {
                    rest.push(mounted(x, false).wide().height(Len::Units(240.0)));
                }
                if **title != *page.title && !title.is_empty() {
                    rest.push(label(title).lines(2));
                }
                if !text.is_empty() {
                    rest.push(rich(text));
                }
            }
            Body::Explain(_) => {}
        }
    }
    let rest = (!rest.is_empty()).then(|| scroll("sheet", column(rest).gap(14.0).pad(0.0, 8.0)).height(Len::Fit).most(0.0, if lists.is_empty() { high } else { share }));
    let mut kids = Vec::new();
    if !top.is_empty() {
        kids.push(row(top).gap(16.0));
    }
    if two {
        kids.push(row(vec![column(lists).gap(14.0).width(Len::Units(part)), column(rest.into_iter().collect()).width(Len::Units(part))]).gap(24.0).align(Align::Start, Align::Start));
    } else {
        kids.extend(lists);
        kids.extend(rest);
    }
    kids.extend(last);
    column(kids).gap(16.0).width(Len::Units(w + 68.0))
}
