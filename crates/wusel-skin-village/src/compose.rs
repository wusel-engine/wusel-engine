// SPDX-License-Identifier: GPL-3.0-or-later
//! How any page is put into its room: the way back, its name and its parts
//! hang from the beam in front, what it is about stands on boards below, and
//! what is told lies on paper beside it. A page nobody has thought of yet is
//! laid out by the same rules.

use crate::{
    measure::*,
    pieces::*,
    rooms::{END, LOW, cover},
};
use std::rc::Rc;
use wusel_input::action::Action;
use wusel_ui::{node::*, page::*, screen::Room, skin, theme::Plate};

/// Where the boards stand, in units.
#[derive(Clone, Copy, Debug)]
pub struct Stand {
    /// What is left free around the boards.
    pub left: f32,
    pub right: f32,
    pub top: f32,
    pub bottom: f32,
    /// Size of all boards together.
    pub w: f32,
    pub h: f32,
    /// Everything that hangs from the beam is at the side: a phone is wide,
    /// not high.
    pub side: bool,
    /// The parts of the page hang under each other at the left, over what is
    /// going on in the room.
    pub rack: bool,
    /// Two boards, else one.
    pub spread: bool,
    /// Height of what is pressed.
    pub t: f32,
    /// Boards with little on them end here, above what stands on the floor of
    /// the room. The same for all of them, so that a page is calm.
    pub low: f32,
}

/// All boards together are never wider.
const WIDEST: f32 = 2200.0;
/// Between two boards.
const GAP: f32 = 26.0;
/// Above and below what is on a board.
const EDGE: f32 = 60.0;
/// Words without a box of their own keep this much from the frame of a board:
/// they begin where the names in a list begin.
const WORDS: f32 = 12.0;

/// Where the picture of a room has its beam, of 1080 lines.
const BEAM: (f32, f32) = (30.0, 136.0);

/// So many of them in this window. (The picture fills the whole screen, also below a page that ends higher.)
fn of_1080(room: &Room, n: f32) -> f32 {
    n * room.screen.h / 1080.0
}

impl Stand {
    pub fn of(room: &Room) -> Stand {
        let t = room.finger.max(64.0);
        let side = room.h < LOW && room.w >= 1400.0;
        let small = room.w < 1100.0 || room.h < 600.0;
        let rack = !side && !small && room.w >= 1680.0 && room.h >= 860.0;
        let (left, right, top, bottom) = if side {
            (224.0, 40.0, 26.0, 30.0)
        } else if small {
            (16.0, 16.0, t + 18.0, 16.0)
        } else if rack {
            let left = (room.w * 0.27).clamp(470.0, 560.0);
            // (nobody reads lines from one end of a very wide window to the other)
            let rest = (room.w - left - 36.0 - WIDEST).max(0.0) / 2.0;
            (left + rest, 36.0 + rest, of_1080(room, BEAM.1) + 18.0, 40.0)
        } else {
            let x = 36.0 + (room.w.min(1920.0) - 1600.0).max(0.0) * 0.31 + (room.w - 1920.0).max(0.0) * 0.1;
            (x, x, t.max(66.0) + 28.0, if room.h < 800.0 { 16.0 } else { 36.0 })
        };
        let (w, h) = (room.w - left - right, room.h - top - bottom);
        let low = if rack { (room.screen.h * 0.7 - top).min(h) } else { h };
        Stand { left, right, top, bottom, w, h, side, rack, spread: w >= 1080.0 && h >= 440.0, t, low }
    }

    /// What there is inside one of two equal boards.
    pub fn inner_half(&self) -> f32 {
        self.inner(if self.spread { self.w / 2.0 } else { self.w })
    }

    /// What there is inside a board of this width.
    fn inner(&self, w: f32) -> f32 {
        w - 68.0
    }
}

/// The boards in the room, and what hangs from the beam in front of them.
pub fn standing(s: &Stand, boards: Node, beam: Vec<Node>) -> Node {
    let all = column(vec![boards.fill()]).fill();
    let all = Node { pad: wusel_ui::geom::Sides { left: s.left, right: s.right, top: s.top, bottom: s.bottom }, ..all };
    stack(std::iter::once(all).chain(beam).collect()).fill()
}

/// A board with a frame, or paper for what is told, so high that it fits.
fn board(paper: bool, (inside, high): (Node, f32), w: f32, most: f32) -> Node {
    let n = column(vec![inside.fill()]).plate(if paper { Plate::Bar } else { Plate::Panel });
    // (sizes are rounded to whole pixels: one that takes all there is does not say how much)
    let n = n.width(Len::Units(w));
    if high >= most - 1.0 { n.tall() } else { n.height(Len::Units(high + EDGE)) }
}

pub struct Maker<'a> {
    pub page: &'a Page,
    pub room: &'a Room,
    pub stand: Stand,
}

/// Something that wants a place on a board.
struct Piece<'a> {
    slot: &'a str,
    body: Option<&'a Body>,
    /// Made as soon as its height is known.
    make: Box<dyn FnOnce(f32) -> Node + 'a>,
    /// Height it needs at least.
    least: f32,
    /// It takes what is left, but not more than this.
    grows: f32,
    most: f32,
    /// Lower ones get their place first.
    rank: i32,
}

impl Piece<'_> {
    fn most(self, most: f32) -> Self {
        Piece { most, ..self }
    }
}

impl<'a> Maker<'a> {
    pub fn new(page: &'a Page, room: &'a Room) -> Maker<'a> {
        let mut stand = Stand::of(room);
        if &*page.kind == "people" && stand.rack {
            // whoever is here is seen at the table below
            let end = (cover(room).point((0.0, crate::party::TABLE.top)).1 - 14.0).min(room.h - stand.bottom);
            (stand.h, stand.bottom) = (end - stand.top, room.h - end);
            stand.low = stand.low.min(stand.h);
        }
        Maker { page, room, stand }
    }

    /// Everybody at this screen, at the long table of the inn.
    fn guests(&self) -> Option<Node> {
        let shown = &*self.page.kind == "people" && self.stand.rack;
        let Some(Body::People(all)) = self.page.part("people").filter(|_| shown) else { return None };
        let of = |p: &Person| {
            let color = p.cells.iter().find_map(|c| if let Cell::Place { color, .. } = c { Some(*color) } else { None });
            Some((p.seat.filter(|_| p.who == Who::Here)?, color?))
        };
        Some(crate::party::table(&all.rows.iter().filter_map(of).collect::<Vec<_>>(), self.room, cover(self.room).k))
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

    /// A sign for each part of the page; the chosen one is painted red.
    fn signs_of(&self, k: &Pick, side: bool) -> Vec<Node> {
        let make = |_: usize, name: &str| {
            let word = label(name).centered().wide();
            row(vec![if side { word.lines(2) } else { word }]).fill()
        };
        skin::pick_items(k, make).into_iter().enumerate().map(|(n, tab)| tab.plate(Plate::Tab).chosen(n == k.at)).collect()
    }

    fn signs_width(k: &Pick) -> f32 {
        // (with the gap after each, and the two buttons that turn to the next)
        k.names.iter().map(|n| (wide(n, 30.0) + 52.0).max(74.0) + 14.0).sum::<f32>() + 2.0 * 80.0
    }

    /// What hangs from the beam: the way back, the name of the page and its
    /// parts. `false`: the parts have no room there.
    pub fn beam(&self, extra: Vec<Node>) -> (Vec<Node>, bool) {
        let s = &self.stand;
        if s.side {
            let (n, shown) = self.beam_beside();
            return (vec![n], shown);
        }
        let high = s.t.max(62.0) + 6.0;
        let mut kids = Vec::new();
        let tiny = self.room.w < 1100.0;
        if let Some(b) = self.back(tiny) {
            let w = if tiny { s.t + 10.0 } else { (wide(self.page.back.as_deref().unwrap_or(""), 30.0) + 156.0).clamp(150.0, 350.0) };
            kids.push(b.width(Len::Units(w)).height(Len::Units(high)));
        }
        let mut free = self.room.w - 2.0 * s.left.min(60.0) - 44.0 - extra.len() as f32 * (s.t + 80.0) - if kids.is_empty() { 0.0 } else { 286.0 };
        let mut shown = true;
        let name = (wide(&self.page.title, 40.0) + 80.0).min(620.0);
        let tabs = self.tabs();
        let racked = tabs.is_some_and(|(_, k)| self.racked(k));
        if let Some((_, k)) = tabs.filter(|_| !racked) {
            shown = !self.drawer() && Self::signs_width(k) < free - name.min(360.0);
            if shown {
                free -= Self::signs_width(k);
            }
        }
        if !self.page.title.is_empty() {
            let word = row(vec![head(&self.page.title).centered().wide()]);
            kids.push(word.plate(Plate::Bubble).width(Len::Units(name.min(free).max(120.0))).height(Len::Units(high)));
        }
        if let (Some((_, k)), true, false) = (tabs, shown, racked) {
            kids.push(hint(Action::PreviousTab, "").width(Len::Units(66.0)).height(Len::Units(high)));
            for (n, tab) in self.signs_of(k, false).into_iter().enumerate() {
                let w = (wide(&k.names[n], 30.0) + 52.0).max(74.0).max(self.room.finger);
                kids.push(tab.width(Len::Units(w)).height(Len::Units(high - 6.0)));
            }
            kids.push(hint(Action::NextTab, "").width(Len::Units(66.0)).height(Len::Units(high)));
        }
        if !extra.is_empty() {
            kids.push(space().height(Len::Fit));
            kids.extend(extra.into_iter().map(|n| n.height(Len::Units(high))));
        }
        let x = s.left.min(36.0);
        // over the timber itself, where the room shows it
        let (above, line) = if s.rack { (of_1080(self.room, BEAM.0), of_1080(self.room, BEAM.1 - BEAM.0)) } else { (0.0, s.top - 4.0) };
        // a group: a stick goes along the signs, not to what lies under them
        let all = row(kids).align(Align::Center, Align::Start).gap(14.0).height(Len::Units(line)).wide().group();
        let all = column(vec![all]).height(Len::Units(above + line)).wide();
        let mut out = vec![Node { pad: wusel_ui::geom::Sides { left: x, right: x, top: above, bottom: 0.0 }, ..all }.anchor(0.0, 0.0)];
        if let (Some((_, k)), true) = (tabs, racked) {
            let signs: Vec<Node> = self.signs_of(k, false).into_iter().map(|n| n.height(Len::Units(s.t))).collect();
            let signs = column(signs).gap(10.0).width(Len::Units(self.rack_width(k))).group();
            let all = column(vec![signs]).align(Align::Start, Align::Start).width(Len::Units(s.left - 20.0));
            out.push(Node { pad: wusel_ui::geom::Sides { left: 40.0, right: 0.0, top: s.top + 10.0, bottom: 0.0 }, ..all }.anchor(0.0, 0.0));
        }
        (out, shown)
    }

    fn rack_width(&self, k: &Pick) -> f32 {
        k.names.iter().map(|n| wide(n, 30.0) + 62.0).fold(220.0, f32::max)
    }

    /// Settings with nothing to choose from first: the left board is a contents
    /// page with all parts and other pages, the right one has everything that
    /// belongs to the settings themselves.
    fn drawer(&self) -> bool {
        let has = |slot: &str| self.page.part(slot).is_some();
        self.stand.rack && !has("list") && !has("story") && matches!(self.page.part("main"), Some(Body::Options(_))) && self.tabs().is_some_and(|(_, k)| k.names.len() > 2)
    }

    /// Whether the parts of the page hang at the left, over the people there.
    fn racked(&self, k: &Pick) -> bool {
        let s = &self.stand;
        s.rack && !self.drawer() && self.rack_width(k) <= s.left - 70.0 && k.names.len() as f32 * (s.t + 10.0) <= self.room.screen.h * 0.52
    }

    /// Whether something this wide has room on the beam, right of the name.
    fn above_all(&self, w: f32) -> bool {
        let names = 36.0 + 350.0 + (wide(&self.page.title, 40.0) + 80.0).min(620.0) + 28.0;
        self.stand.rack && !self.stand.side && (self.drawer() || self.tabs().is_none_or(|(_, k)| self.racked(k))) && names + w + 6.0 + self.bolts() < self.room.w
    }

    /// From the bolts of the beam to the right edge. (In a wide window it goes on beyond them and
    /// their like on the other side of the wall: they are in nobody's way there.)
    fn bolts(&self) -> f32 {
        let c = cover(self.room);
        let past = self.room.w - c.point((1836.0, 0.0)).0;
        if past > 2.0 * (END - 1836.0) * c.k + 60.0 { 84.0 } else { past.max(84.0) }
    }

    /// Words at the right end of the beam, light on the dark wood.
    fn on_beam(&self, mut l: Vec<Node>) -> Node {
        for n in &mut l {
            if let Kind::Hint { text, .. } = &mut n.kind {
                text.tone = Tone::Is([0xff, 0xf3, 0xd6, 0xff]);
            }
        }
        let line = row(l).gap(10.0).align(Align::Center, Align::End).height(Len::Units(of_1080(self.room, BEAM.1 - BEAM.0)));
        // (left of the bolts)
        Node { pad: wusel_ui::geom::Sides { left: 0.0, right: self.bolts(), top: of_1080(self.room, BEAM.0), bottom: 0.0 }, ..column(vec![line]) }.anchor(1.0, 0.0)
    }

    /// On a phone: under each other at the left edge.
    fn beam_beside(&self) -> (Node, bool) {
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
                let signs = self.signs_of(k, true).into_iter().map(|n| n.height(Len::Units(s.t))).collect();
                kids.push(scroll("beam", column(signs).gap(8.0).pad(5.0, 8.0)));
            }
        }
        (column(kids).gap(4.0).width(Len::Units(w)).tall().pad(0.0, 26.0).anchor(0.0, 0.0), shown)
    }

    /// Puts the pieces under each other. What has no room gets a button that
    /// opens it; such buttons stand together in rows. Also says how high all
    /// of it is.
    fn fill(&self, mut pieces: Vec<Piece<'a>>, room: f32, w: f32, end: Option<(Node, f32)>) -> (Node, f32) {
        let gap = 14.0;
        // every size is rounded to whole pixels
        let other = end.as_ref().map_or(0.0, |e| e.1 + gap) + 4.0 - gap;
        let room = room - other;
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
        // not higher than all of it is
        let more = |(p, out): (&Piece, &bool)| if *out || p.grows == 0.0 { 0.0 } else { (p.most - p.least).max(0.0) };
        let whole = used(&out) + pieces.iter().zip(&out).map(more).sum::<f32>();
        // (what is told or listed changes all the time: a board of some height
        // does not jump about with it)
        let calm = if pieces.iter().any(|p| p.grows > 0.0) { self.stand.low - EDGE - other } else { 0.0 };
        let room = room.min(whole.max(calm));
        let mut free = (room - used(&out)).max(0.0);
        // what cannot go and still is too much: whatever can be moved in its
        // place gets less of it
        let soft: f32 = pieces.iter().zip(&out).filter(|(p, out)| !**out && p.grows > 0.0).map(|(p, _)| p.least).sum();
        let less = if soft > 0.0 { (1.0 - (used(&out) - room).max(0.0) / soft).max(0.2) } else { 1.0 };
        let mut highs: Vec<f32> = pieces.iter().map(|p| if p.grows > 0.0 { p.least * less } else { p.least }).collect();
        // each gets its share until it has enough
        for _ in 0..pieces.len() {
            let wants: Vec<usize> = (0..pieces.len()).filter(|i| !out[*i] && pieces[*i].grows > 0.0 && highs[*i] + 0.5 < pieces[*i].most).collect();
            let all: f32 = wants.iter().map(|i| pieces[*i].grows).sum();
            let share = free;
            for i in wants {
                let more = (share * pieces[i].grows / all).min(pieces[i].most - highs[i]);
                highs[i] += more;
                free -= more;
            }
        }
        // too little for a space of its own
        let grown = |i: &usize| !out[*i] && pieces[*i].grows > 0.0;
        // (a text with nothing below it has all of it: its height is only estimated)
        let told = (0..pieces.len()).rfind(|i| !matches!(pieces[*i].slot, "help" | "hints")).filter(|i| pieces[*i].slot == "story" && grown(i) && !out.contains(&true));
        let rest = free > gap + 1.0 && told.is_none();
        if !rest && let Some(i) = told.or_else(|| (0..pieces.len()).rfind(grown)) {
            highs[i] += free;
        }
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
                    row_of.push(door(p.slot, b, w / many as f32 - 12.0, self.stand.t));
                }
                continue;
            }
            grows |= p.grows > 0.0;
            // help and the like stand at the lower end
            if matches!(p.slot, "help" | "hints") && !low {
                low = true;
                foot = kids.len();
            }
            let h = highs[i];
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
        if !grows || rest {
            kids.insert(foot, space());
        }
        kids.extend(end.map(|e| e.0));
        (column(kids).gap(gap).fill(), room + other)
    }

    /// What a plank needs to have its name on one line.
    fn need(i: &Item) -> f32 {
        let size = if i.rank == Rank::Main { 40.0 } else { 29.5 };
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
        let high = t.max(84.0).max(plank_h(first, first_w));
        // (those beside it have something to say below their names, too)
        let others = rest.iter().filter(|i| beside && !i.note.is_empty()).map(|i| plank_h(i, Self::need(i) * room / names));
        let high = others.fold(high, f32::max);
        let first = plank(first, first_w).height(Len::Units(high));
        if n == 0 {
            return (first.wide(), high);
        }
        if beside {
            let mut kids = vec![first.width(Len::Units(first_w))];
            for i in rest {
                let w = Self::need(i) * room / names;
                kids.push(plank(i, w).width(Len::Units(w)).height(Len::Units(high)));
            }
            return (row(kids).gap(16.0).height(Len::Units(high)), high);
        }
        let (grid, h) = self.planks(rest, None, w, 240.0);
        (column(vec![first.wide(), grid]).gap(12.0), high + 12.0 + h)
    }

    /// Planks of the same size, as many beside each other as their names
    /// allow.
    fn planks(&self, l: &[Item], chosen: Option<usize>, w: f32, least: f32) -> (Node, f32) {
        let long = l.iter().map(Self::need).fold(least, f32::max).min(w);
        let mut most = (((w + 12.0) / (long + 12.0)) as usize).clamp(1, l.len().max(1));
        // many under each other: rather long names on two lines
        if most == 1 && l.len() > 3 && l.iter().all(|i| Self::need(i) - wide(&i.name, 29.5) * 1.06 + word(&i.name, 29.5) * 1.06 <= (w - 12.0) / 2.0) {
            most = 2;
        }
        let one = (w - 12.0 * (most as f32 - 1.0)) / most as f32;
        let h = l.iter().map(|i| plank_h(i, one)).fold(self.stand.t, f32::max);
        let all = l.iter().enumerate().map(|(n, i)| plank(i, one).chosen(chosen == Some(n)).height(Len::Units(h))).collect();
        (grid(100.0, most, all).gap(12.0), l.len().div_ceil(most) as f32 * (h + 12.0) - 12.0)
    }

    fn small(&self, l: &Items, w: f32) -> (Node, f32) {
        let t = self.stand.t;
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
        self.planks(&l.items, l.chosen, w, 170.0)
    }

    /// How high a line of the contents page is: many parts are closer together, before the last ones
    /// are out of sight.
    fn contents_line(&self, n: f32) -> f32 {
        let ways = |p: &Part| if let (Body::Items(l), false) = (&p.body, ["main", "bar", "act"].contains(&p.slot)) { l.items.len() } else { 0 };
        let ways = self.page.parts.iter().map(ways).sum::<usize>() as f32;
        let words = if self.page.note.is_empty() { 0.0 } else { 60.0 };
        let room = self.stand.h - EDGE - words - ways * (self.way() + 4.0) - 14.0 - 32.0;
        (room / n - 7.0).min(self.stand.t).max(46.0).max(self.room.finger)
    }

    fn way(&self) -> f32 {
        52.0f32.max(self.room.finger)
    }

    /// Other pages below the parts of this one, without boards of their own.
    fn ways(&self, l: &Items) -> (Node, f32) {
        let h = self.way();
        let one = |(n, i): (usize, &Item)| {
            let kids = vec![label(&i.name).lines(1).wide(), sign(if i.locked { Sign::Lock } else { Sign::Right }, 22.0).tone(Tone::Note)];
            let mut b = press(i.id, row(kids)).plate(Plate::Quiet).chosen(l.chosen == Some(n)).height(Len::Units(h)).help(&i.help).pad(2.0, 0.0);
            (b.key, b.hold, b.first, b.off) = (i.key, i.hold, i.first, i.locked);
            b
        };
        let n = l.items.len() as f32;
        (column(l.items.iter().enumerate().map(one).collect()).gap(4.0), n * (h + 4.0) - 4.0)
    }

    /// The map of a match, or anything else that is one thing with a picture.
    fn portrait(&self, i: &Item, w: f32) -> Node {
        let room = w - 40.0 - if i.badge.is_empty() { 0.0 } else { 56.0 };
        let mut below = vec![label(&short(&i.name, 28.0, room, 1)).wide()];
        let beside = wide(&i.name, 28.0) + wide(&i.note, 28.0) + 40.0 < room;
        if !i.note.is_empty() && beside {
            below.push(note(&i.note).right());
        } else if !i.note.is_empty() && self.stand.h > 720.0 {
            below = vec![column(vec![below.remove(0), note(&i.note).lines(1).wide()]).gap(0.0).wide()];
        }
        if !i.badge.is_empty() {
            below.insert(0, badge(&i.badge, 42.0));
        }
        // (the card is its frame)
        let pic = i.pic.map_or_else(|| full("village.plain"), |p| column(vec![full(p)]).pad(8.0, 8.0).fill());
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
        let act_less = self.act().is_none();
        // what is told is told on the right, unless something large is there
        let story_right = !(table || settings || own);
        // a page of its own kind gets both leaves
        let alone = self.page.is_broad() || own && parts.iter().all(|p| matches!(p.body, Body::Own(_) | Body::Explain(_)));
        // a table that needs more than one of two boards as well
        let right_w = s.inner(s.w * 0.6);
        // (and rather all about a few people than all of many)
        let few = |x: &People| &*self.page.kind == "people" && x.rows.iter().filter(|r| r.who != Who::Free).count() <= 4;
        let broad = parts.iter().any(|p| matches!(&p.body, Body::People(x) if table_w(x, right_w) > right_w || few(x) && !all_columns(x, right_w)));
        let one_board = !s.spread || alone || broad;
        // a large window shows the rules of a match, too
        let open = table && !one_board && self.room.w >= skin::TELLS;
        let list_left = (told && story_right) || settings || table;
        // everybody on a large board, and what to do beside it
        let crowd = !one_board && s.rack && &*self.page.kind == "people";
        let drawer = settings && self.drawer();
        let fold: f32 = if one_board {
            1.0
        } else if drawer {
            0.31
        } else if settings && told {
            // (a picture, and what else can be done with it in two rows)
            0.44
        } else if settings || own || (!told && lists) {
            if s.w > 1400.0 { 0.40 } else { 0.38 }
        } else if crowd {
            0.69
        } else if table {
            // (a long name of a computer player on one line)
            if s.rack { 0.315 } else { 0.36 }
        } else if &*self.page.kind == "news" {
            // (a number and a day need little room, what is told about them needs much)
            (500.0 / s.w).clamp(0.3, 0.5)
        } else {
            0.5
        };
        // a pick cannot be narrower than its longest name
        let least = parts.iter().filter_map(|p| if let Body::Pick(k) = &p.body { Some(pick_w(k, self.room).0) } else { None }).fold(0.0, f32::max);
        let fold = if one_board || drawer { fold } else { fold.max(((least + 68.0) / s.w).min(0.5)) };
        let (wl, wr) = ((s.w - GAP) * fold, (s.w - GAP) * (1.0 - fold));
        let (mut beam, shown) = self.beam(if s.spread { Vec::new() } else { self.corner() });
        beam.extend(self.guests());
        let tiny = s.h < 500.0;
        let (mut left, mut right, mut act): (Vec<Piece>, Vec<Piece>, Option<(Node, f32)>) = Default::default();
        let line = s.t + 12.0;
        // what a list needs at least, where there is not much
        let low = |lines: f32| (lines * s.t).min(s.h * 0.42);
        // something is only told: then the other board has the picture
        let quiet = s.spread && !one_board && told && parts.iter().all(|p| match &p.body {
            Body::Story { .. } => p.slot == "story",
            Body::Items(l) => l.items.is_empty() || p.slot == "bar" || self.act().is_some_and(|a| a.0 == p.slot),
            _ => false,
        });
        // (the numbers of the games are short: all of them in one row, and more room for a picture)
        let games = |p: &Part, k: &Pick| p.slot == "game" && pick_w(k, self.room).0 <= s.inner(wl);
        let below = if one_board || table { None } else { self.below(s.inner(wl)) };
        // on paper, which has no frame, they need no distance from it
        let words = Rc::new(std::cell::Cell::new(WORDS));
        if s.side || !self.page.note.is_empty() {
            let mut names = Vec::new();
            if s.side && !self.page.title.is_empty() && below.is_none_or(|b| b.1) {
                names.push(head(&self.page.title).wide());
            }
            let mut high = 46.0;
            if !self.page.note.is_empty() {
                // more than a few words get as many lines as they need
                let w = s.inner(if one_board { s.w } else { wl }) - 2.0 * WORDS;
                let need = lines_of(&self.page.note, 27.0, w);
                let long = need > 1 && !s.side;
                if long {
                    high = f32::from(need.min(3)) * 37.0 + 4.0;
                }
                let n = if long { text(&self.page.note).lines(need.min(3)) } else { note(&self.page.note).spare() };
                names.push(n.width(if s.side { Len::Fit } else { Len::Fill(1.0) }));
            }
            if !names.is_empty() {
                let by = words.clone();
                let make = Box::new(move |_| row(names).gap(20.0).pad(by.get(), 0.0));
                left.push(Piece { slot: "", body: None, make, least: high, grows: 0.0, most: high, rank: if tiny { 7 } else { 0 } });
            }
        }
        let mut tools: Vec<(f32, Node)> = Vec::new();
        for p in parts {
            let iw = s.inner(if one_board { s.w } else if list_left && matches!(p.body, Body::People(_)) == crowd { wl } else { wr });
            let piece = |node: Node, least, grows, rank| Piece { slot: p.slot, body: Some(&p.body), make: Box::new(|_| node), least, grows, most: f32::MAX, rank };
            match &p.body {
                Body::Pick(k) if k.tabs && shown && self.tabs().is_some_and(|t| t.0 == p.slot) => {}
                Body::Pick(k) if k.tabs && s.spread && !s.side && (k.names.len() > 3 && !games(p, k) || drawer) && !lists => {
                    // many parts: signs under each other
                    let n = k.names.len() as f32;
                    let high = if drawer { self.contents_line(n) } else { s.t.min(58.0).max(self.room.finger) };
                    let signs: Vec<Node> = skin::pick_items(k, |_, n| row(vec![label(n).wide()])).into_iter().map(|n| n.height(Len::Units(high))).collect();
                    let all = n * (if drawer { high } else { s.t } + 7.0) + 24.0;
                    // a contents page with a few lines is as long as these
                    let (least, grows) = if drawer && n < 6.0 { (all, 0.0) } else { ((n * (s.t + 1.0) + 16.0).min(if pictured { 3.0 } else { 4.5 } * s.t), 3.0) };
                    left.push(piece(scroll(p.slot, column(signs).gap(7.0).pad(9.0, 8.0)), least, grows, 1).most(all));
                }
                Body::Pick(k) if drawer && pick_w(k, self.room).1 <= s.inner(wr) => tools.push((pick_w(k, self.room).1, tool(k))),
                Body::Search { .. } if drawer => tools.push((260.0, search(&p.body).unwrap_or_else(space))),
                Body::Pick(k) => {
                    // which parts there are can be seen without a name
                    let plain = Pick { name: if tiny && k.tabs { "".into() } else { k.name.clone() }, ..k.clone() };
                    let k = &plain;
                    let rank = if k.tabs { 0 } else { 3 };
                    let here = p.slot == "difficulty" && story_right && !one_board;
                    let (above, h) = pick_h(k, s.inner(if one_board { s.w } else if here { wr } else { wl }), self.room);
                    let to = if here { &mut right } else { &mut left };
                    to.push(piece(pick(k, above), h, 0.0, rank));
                }
                Body::Search { .. } => left.push(piece(search(&p.body).unwrap_or_else(space), line, 0.0, if p.slot == "search" { 2 } else { 3 })),
                // a list takes all there is: what is to be said about something
                // on this board stands beside it when somebody waits there
                Body::Explain(n) if lists && told && story_right && !one_board => {
                    // (or below what is told, if that is only a few words)
                    let w = s.inner(wr);
                    let few = |p: &Part| matches!(&p.body, Body::Story { title, text, pic: None } if title_h(title, w) + text_h(text, w) < s.h * 0.45);
                    if act_less && parts.iter().any(|p| p.slot == "story" && few(p)) {
                        right.push(piece(explain(*n), *n as f32 * 37.0, 0.0, 8));
                    }
                }
                Body::Explain(n) => {
                    // next to what it is about
                    let to = if settings && !one_board { &mut right } else { &mut left };
                    to.push(piece(explain(*n).pad(WORDS, 0.0), *n as f32 * 37.0, 0.0, 8));
                }
                Body::People(x) => {
                    let all = table_h(x, iw, s.t + 6.0);
                    let least = if s.h > 720.0 { all.min(s.h * 0.62).max(low(4.0)) } else { low(4.0) };
                    right.push(piece(people(x, iw), least, 5.0, 0).most(all + 20.0));
                }
                Body::Party(x) => left.push(piece(crate::party::area(x, iw, 104.0), 104.0, 0.0, 0)),
                // all about what is chosen on the other board
                Body::Own(f) if p.slot == "story" => {
                    let room = Room { w: s.inner(if one_board { s.w } else { wl }), ..*self.room };
                    let body = if p.opens_itself() { None } else { Some(&p.body) };
                    left.push(Piece { slot: p.slot, body, make: Box::new(move |h| f(&Room { h, ..room })), least: 300.0, grows: 5.0, most: f32::MAX, rank: 5 });
                }
                Body::Own(f) => {
                    let room = Room { w: s.inner(if one_board { s.w } else { wr }), ..*self.room };
                    right.push(Piece { slot: p.slot, body: Some(&p.body), make: Box::new(move |h| f(&Room { h, ..room })), least: 420.0f32.min(s.h * 0.72), grows: 5.0, most: f32::MAX, rank: 0 });
                }
                Body::Options(o) if p.slot == "main" => {
                    let w = s.inner(if one_board { s.w } else { wr });
                    let all = o.iter().map(|e| entry_h(e, w, self.room) + 10.0).sum::<f32>() + 24.0;
                    // (what they do may take more than one line)
                    let all = if skin::tells(o, self.room, w) { all * 1.25 } else { all };
                    right.push(piece(skin::options_list(o, self.room, w), low(4.0), 5.0, 0).most(all));
                }
                Body::Options(o) => {
                    // a few conditions: each is a line of its own
                    let gap = below.map_or(6.0, |b| b.0);
                    let to_right = table || (p.slot == "rules" && !one_board && below.is_none());
                    let w = s.inner(if one_board { s.w } else if to_right { wr } else { wl });
                    let h = o.iter().map(|e| entry_h(e, w, self.room) + gap).sum::<f32>() - gap + if below.is_some() { uneven(o.len()) } else { 0.0 };
                    if open {
                        // as many of them as there is room for below the places
                        let n = scroll(id(p.slot).at(1), column(skin::entries(o, self.room, w)).gap(gap));
                        right.push(piece(n, h.min(s.h * 0.3), 3.0, 6).most(h * 1.4));
                        continue;
                    }
                    let n = column(o.iter().map(skin::entry).collect()).gap(gap);
                    let to = if to_right { &mut right } else { &mut left };
                    if let Some(first) = unfolded(o) {
                        // (it stays where it was unfolded: there it can be moved)
                        let least = o[..first].iter().map(|e| entry_h(e, w, self.room) + gap).sum::<f32>();
                        to.push(piece(scroll(id(p.slot).at(1), n), least, 3.0, 6).most(h * 1.1));
                        continue;
                    }
                    to.push(piece(n, h, 0.0, 6));
                }
                Body::Story { title, text, pic } => {
                    let main = p.slot == "story";
                    let right_here = main && story_right && !one_board;
                    // paper has no frame
                    let by = if right_here { 0.0 } else { WORDS };
                    let w = s.inner(if right_here { wr } else if one_board { s.w } else { wl }) - 2.0 * by;
                    let cut = matches!(&*self.page.kind, "campaign" | "campaigns" | "saves" | "replays" | "loading");
                    let mut pic = *pic;
                    if let (Some(x), true) = (pic, quiet) {
                        left.push(Piece { slot: "picture", body: None, make: Box::new(move |h| column(vec![mounted(x, false).height(Len::Units(h.min(w * 0.72)))]).align(Align::Stretch, Align::Center)), least: 200.0, grows: 1.0, most: w * 0.72, rank: 1 });
                        pic = None;
                    }
                    let pic = pic.map(|x| mounted(x, cut));
                    let shown = pic.is_some();
                    let need = text_h(text, w);
                    let few = title_h(title, w) + need.min(if right_here { 80.0 } else { 130.0 });
                    // on the left something may stand below it
                    let all = title_h(title, w) + text_h(text, w * 0.94) + 24.0 + if pic.is_some() { w * 0.6 + 8.0 } else { 0.0 };
                    let least = few + if pic.is_some() && !right_here { 170.0 } else { 0.0 };
                    let make = Box::new(move |h| story(p.slot, title, text, pic, (w, h)).pad(by, 0.0));
                    let n = Piece { slot: p.slot, body: Some(&p.body), make, least, grows: 2.0, most: all, rank: if right_here { 0 } else if shown { 3 } else { 5 } };
                    if right_here { right.push(n) } else { left.push(n) }
                }
                Body::Items(l) if self.act().is_some_and(|a| a.0 == p.slot) => {
                    if one_board && s.h < 440.0 {
                        // it stands in the index row, and several are behind a door
                        if !self.on_top(l) {
                            left.push(piece(door(p.slot, &p.body, s.inner(s.w), s.t), s.t, 0.0, 4));
                        }
                        continue;
                    }
                    let w = s.inner(if one_board { s.w } else { wr });
                    act = Some(if one_board { (self.act_line(l), self.act_h(l)) } else { self.acts(l, w) });
                }
                Body::Items(l) if l.items.len() == 1 && !matches!(p.slot, "main" | "list") && l.items[0].pic.is_some() && l.items[0].progress.is_none() => {
                    left.push(piece(self.portrait(&l.items[0], s.inner(if one_board { s.w } else { wl })), if s.h < 720.0 { 160.0 } else { 230.0 }, 3.0, 2).most(wl * 0.84));
                }
                Body::Items(l) if p.slot == "main" && !buttons(l) && below.is_some() => {
                    let (n, h) = answers(l, s.inner(wl), self.room.finger, below.map_or(6.0, |b| b.0));
                    left.push(piece(n, h, 1.0, 0).most(h));
                }
                Body::Items(l) if !buttons(l) => {
                    let w = if list_left { s.inner(wl) } else { iw };
                    let shelved = has_pictures(l) && w > 520.0 && s.h > 420.0;
                    // (in a large window, or with many of them, the filters wait behind their button rather than leave little of the list)
                    let much = skin::many_filters(self.page) || self.room.w >= skin::TELLS && has(&|p| p.slot == "filter");
                    let (cards, few) = if much { (460.0f32, 6.0) } else { (230.0, 2.5) };
                    let least = if shelved { cards.min(s.h * 0.42) } else { low(few) };
                    let n = if shelved { shelf(l, w, told, self.room.finger) } else { lines(l, w, self.room.finger) };
                    // a list and what belongs to the chosen one: the list can be opened
                    let rank = if tiny && p.slot == "list" && has(&|p| p.slot == "main") { 1 } else { 0 };
                    let n = piece(n, least, 4.0, rank).most(if shelved { shelf_h(l, w, self.room.finger) } else { lines_h(l, w, self.room.finger) });
                    if list_left || one_board { left.push(n) } else { right.push(n) }
                }
                Body::Items(l) if l.items.is_empty() => {}
                Body::Items(l) => {
                    let main = p.slot == "main" || p.slot == "bar";
                    let to_right = !one_board && ((p.slot == "more" && table && has(&|p| p.slot == "chat")) || (p.slot == "bar"));
                    let w = s.inner(if one_board { s.w } else if to_right { wr } else { wl });
                    let (n, h) = if p.slot == "main" { self.acts(l, w) } else if drawer { self.ways(l) } else { self.small(l, w) };
                    // more than there is room for can be moved
                    let least = if main { h.min(s.h * 0.55) } else { h };
                    let soft = least < h || main && s.h < 500.0;
                    let make = Box::new(move |room| if room + 1.0 < h { scroll(id(p.slot).at(1), n.pad(4.0, 4.0)) } else { n });
                    let n = Piece { slot: p.slot, body: Some(&p.body), make, least, grows: if soft { 3.0 } else { 0.0 }, most: h + 8.0, rank: if main { 0 } else { 4 } };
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
        let hint_w = |word: &str| wide(word, 27.0) * 1.05 + 124.0;
        let wanted: Vec<_> = self.page.hints.iter().filter(|h| !known(h.0)).collect();
        // on the timber over the page: with a mouse there are none, and there
        // no place stays empty for them
        let above = !crowd && self.above_all(wanted.iter().map(|h| hint_w(&h.1) + 10.0).sum());
        if above && !wanted.is_empty() {
            beam.push(self.on_beam(wanted.iter().map(|h| hint(h.0, &h.1).width(Len::Units(hint_w(&h.1)))).collect()));
        }
        for (a, word) in wanted.into_iter().filter(|_| !above) {
            let w = hint_w(word);
            if hints.is_empty() || w > free {
                hints.push(Vec::new());
                free = s.inner(if one_board { s.w } else if crowd { wr } else { wl });
            }
            free -= w;
            hints.last_mut().into_iter().for_each(|l| l.push(hint(*a, word)));
        }
        if !hints.is_empty() {
            let least = hints.len() as f32 * 50.0 - 6.0;
            let make = |_| column(hints.into_iter().map(|l| row(l).gap(24.0).height(Len::Units(44.0))).collect()).gap(6.0);
            left.push(Piece { slot: "hints", body: None, make: Box::new(make), least, grows: 0.0, most: least, rank: 9 });
        }
        // tools stand above the list they belong to, everything else below
        let place = |p: &Piece| match (p.slot, p.body) {
            ("", _) => 0,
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
        if !tools.is_empty() {
            // as many beside each other as there is room for
            let w = s.inner(wr);
            let mut lines: Vec<Vec<(f32, Node)>> = Vec::new();
            for (need, n) in tools {
                match lines.last_mut() {
                    Some(l) if l.iter().map(|x| x.0 + 14.0).sum::<f32>() + need <= w => l.push((need, n)),
                    _ => lines.push(vec![(need, n)]),
                }
            }
            let high = lines.len() as f32 * (line + 6.0) - 6.0;
            let lines = lines.into_iter().map(|l| {
                let k = (w - 14.0 * (l.len() - 1) as f32) / l.iter().map(|x| x.0).sum::<f32>();
                row(l.into_iter().map(|(need, n)| n.width(Len::Units(need * k))).collect()).gap(14.0).height(Len::Units(line))
            });
            let all = column(lines.collect()).gap(6.0);
            right.insert(0, Piece { slot: "", body: None, make: Box::new(|_| all), least: high, grows: 0.0, most: high, rank: 0 });
        }
        let h = s.h - EDGE;
        if one_board {
            left.extend(right);
            left.sort_by_key(place);
            // here the main thing comes first
            let pages = board(false, self.fill(left, h, s.inner(s.w), act), s.w, h);
            return standing(&s, row(vec![pages]).align(Align::Start, Align::Start), beam);
        }
        if crowd {
            std::mem::swap(&mut left, &mut right);
        }
        // nothing for the right board: what is on the left goes there
        if right.is_empty() && act.is_some() {
            let n = left.iter().position(|p| p.grows > 0.0);
            right.extend(n.map(|n| left.remove(n)));
        }
        // hardly anything for the left one: a single board, and more of the room
        let bare = left.iter().all(|p| matches!(p.body, None | Some(Body::Explain(_))));
        if bare {
            left.append(&mut right);
            left.sort_by_key(place);
            std::mem::swap(&mut left, &mut right);
            if !settings && !own {
                words.set(0.0);
            }
        }
        let mut boards = Vec::new();
        if !bare {
            boards.push(board(false, self.fill(left, h, s.inner(wl), None), wl, h));
        }
        if !right.is_empty() || act.is_some() {
            boards.push(board(!settings && !own, self.fill(right, h, s.inner(wr), act), wr, h));
        }
        standing(&s, row(boards).gap(GAP).align(Align::Start, Align::Start), beam)
    }

    /// A few answers and a few switches that go with them, all of them on a board `w` wide: the
    /// space between their lines, and whether the name of the page has room above them. A page
    /// nobody goes back from, which greets with a title of its own, does without it.
    fn below(&self, w: f32) -> Option<(f32, bool)> {
        let parts = &self.page.parts;
        let l = parts.iter().find_map(|p| match &p.body {
            Body::Items(l) if p.slot == "main" && l.items.iter().any(|i| i.rank == Rank::Normal) && !has_pictures(l) => Some(l),
            _ => None,
        })?;
        let o = parts.iter().find_map(|p| if let (Body::Options(o), "rules") = (&p.body, p.slot) { Some(o) } else { None })?;
        let titled = parts.iter().any(|p| p.slot == "story" && matches!(&p.body, Body::Story { title, .. } if !title.is_empty()));
        // (`fill` keeps 14 between two pieces, and 4 for sizes that are rounded)
        let all = answers_h(l, w, self.room.finger, 0.0) + 14.0 + o.iter().map(|e| entry_h(e, w, self.room)).sum::<f32>() + uneven(o.len()) + 4.0;
        let hints = if self.page.hints.is_empty() { 0.0 } else { 58.0 };
        let name = if self.stand.side && !self.page.title.is_empty() || !self.page.note.is_empty() { 60.0 } else { 0.0 };
        let free = self.stand.h - EDGE - all - hints;
        let named = free >= name;
        let left = if named { free - name } else { free };
        let bare = titled && self.page.back.is_none() && self.page.note.is_empty();
        let gaps = (l.items.len() + o.len()).saturating_sub(2).max(1) as f32;
        (left >= 0.0 && (named || bare)).then(|| ((left / gaps).min(6.0), named))
    }

    /// The first button of a page on a single board, and how wide and high it
    /// is. Where every line counts it is as small as the others.
    fn act_first(&self, l: &Items) -> Option<(Node, f32, f32)> {
        let i = l.items.first()?;
        let all = self.stand.inner(self.stand.w);
        let w = if l.items.len() > 1 { all * 0.6 } else { all };
        let h = plank_h(i, w).max(self.stand.t);
        if h < 100.0 || self.stand.h >= 500.0 {
            return Some((plank(i, w), w, h));
        }
        let low = Item { rank: Rank::Small, note: "".into(), ..i.clone() };
        let h = plank_h(&low, w).max(self.stand.t);
        Some((plank(&low, w).plate(Plate::Main), w, h))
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
            kids.push(plank(one, rest).wide().height(Len::Units(h)));
        } else if l.items.len() > 2 {
            let more = Items::new("act-rest", l.items[1..].to_vec());
            kids.push(door(self.act().map_or("act", |a| a.0), &Body::Items(more), rest, h));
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
        act.map(|i| plank(i, 320.0).width(Len::Units((wide(&i.name, 40.0) + 100.0).min(320.0)))).into_iter().collect()
    }
}

/// A question, a short list, one part of a page: a sheet of paper. Its title and
/// what it asks stay where they are, everything between can be moved.
pub fn sheet(page: &Page, room: &Room) -> Node {
    let m = Maker::new(page, room);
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
    // what is chosen by its picture
    let drawn = &*page.kind == "symmetry";
    let two = (others > 1 || drawn) && room.w >= 1100.0 && page.parts.iter().any(long);
    // the paper goes on around it
    let most = room.w - 168.0;
    let names = page.parts.iter().filter_map(|p| if let Body::Items(l) = &p.body { l.items.iter().take(40).map(|i| wide(&i.name, 28.0)).reduce(f32::max) } else { None }).fold(0.0, f32::max);
    let w = match &*page.kind {
        "choose" => (names + 250.0).clamp(460.0, 820.0),
        _ if two => 1300.0,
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
            Body::Items(l) if long(p) && drawn => {
                lists.push(shelf(l, part, false, room.finger).height(Len::Units(shelf_h(l, part, room.finger).min(share))));
            }
            Body::Items(l) if long(p) => {
                let line = if l.items.iter().take(40).any(|i| i.note.chars().count() > 16) { 82.0f32 } else { 62.0 }.max(t) + 6.0;
                lists.push(lines(l, part, room.finger).height(Len::Units((l.items.len() as f32 * line).min(share).max(line))));
            }
            Body::People(x) => lists.push(people(x, part).height(Len::Units(share.min(x.rows.len() as f32 * (t + 6.0) + 60.0)))),
            Body::Own(f) => lists.push(f(&Room { w: part, h: share, ..*room }).height(Len::Units(share))),
            Body::Items(l) => rest.push(m.small(l, part - 20.0).0),
            Body::Party(x) => rest.push(crate::party::area(x, part - 20.0, 84.0)),
            Body::Pick(k) => rest.push(pick(k, false)),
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
