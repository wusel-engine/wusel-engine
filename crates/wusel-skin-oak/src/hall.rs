// SPDX-License-Identifier: GPL-3.0-or-later
//! How the carpenter hangs a page: a beam across the window with the way
//! back, the name of the page and its parts, and below it one or two framed
//! boards on chains. What is chosen from lies on dark wood, what is told
//! about it on light planks. A page nobody has thought of yet is laid out by
//! the same rules.

use crate::{party::Crowd, start::Canvas, wares::*};
use wusel_input::action::Action;
use wusel_ui::{node::*, page::*, screen::Room, skin, theme::{Plate, Role, Theme}};

/// What belongs to a page: its disc on the beam and the toy on a board that
/// would be empty.
#[derive(Clone, Copy)]
pub struct Trade {
    pub emblem: &'static str,
    pub toy: (&'static str, f32, f32),
}

const SHIP: (&str, f32, f32) = ("oak.toy-ship", 408.0, 308.0);
const HOUSE: (&str, f32, f32) = ("oak.toy-house", 388.0, 268.0);
const ARMS: (&str, f32, f32) = ("oak.toy-arms", 308.0, 288.0);

pub fn trade(kind: &str) -> Trade {
    let (emblem, toy) = match kind {
        "campaigns" | "campaign" | "briefing" => ("campaigns", SHIP),
        "free" | "starts" | "modes" | "choosing" => ("free", HOUSE),
        "people" | "players" | "seat" | "tribe" => ("people", ARMS),
        "map" | "maps" => ("maps", HOUSE),
        "library" | "sources" | "chains" | "help" | "book" => ("library", HOUSE),
        "generator" | "map-key" => ("generator", HOUSE),
        "ranked" | "duel" | "seasons" => ("ranked", ARMS),
        "online" => ("online", SHIP),
        "honours" => ("honours", ARMS),
        "result" => ("result", ARMS),
        "editor" | "new-map" => ("editor", HOUSE),
        "options" | "topic" | "first-day" | "account" | "report" => ("options", HOUSE),
        "preset" | "presets" => ("presets", HOUSE),
        "numbers" | "balance" => ("numbers", HOUSE),
        "controls" => ("controls", HOUSE),
        "minds" | "mind" => ("minds", ARMS),
        "files" => ("files", HOUSE),
        "welcome" => ("thanks", HOUSE),
        "saves" => ("load", SHIP),
        "replays" => ("replays", SHIP),
        "credits" => ("thanks", HOUSE),
        "news" => ("news", SHIP),
        "loading" => ("loading", HOUSE),
        _ => ("people", SHIP),
    };
    Trade { emblem, toy }
}

/// Where the boards hang, in units.
#[derive(Clone, Copy, Debug)]
pub struct Stand {
    /// What is left free beside the boards.
    pub left: f32,
    pub right: f32,
    pub top: f32,
    pub bottom: f32,
    /// Size of the boards together.
    pub w: f32,
    pub h: f32,
    /// The beam: its upper edge and its height.
    pub beam: (f32, f32),
    /// The parts of the page hang at the side: a phone is wide, not high.
    pub side: bool,
    /// Two boards, else one.
    pub spread: bool,
    /// Height of what is pressed.
    pub t: f32,
    /// From the upper and lower edge of a board to what is on it.
    rim: f32,
    /// The whole window.
    all: (f32, f32),
    /// The posts go on below the page, and the grass is there.
    goes_on: bool,
}

/// What a board hangs from the beam on.
#[derive(Clone, Copy)]
struct Hang {
    /// Its middle.
    x: f32,
    rope: bool,
    /// How far down it goes.
    to: f32,
}

/// Between two boards.
const GAP: f32 = 22.0;
/// How thick the posts are at the edges, of the piece.
const POST: f32 = 0.86;
/// How high the grass is.
const GRASS: f32 = 96.0;
/// A board has two ends.
const LEAST: f32 = 104.0;
/// The size of a title on the beam, as in the theme.
const TITLE: f32 = 76.0;
/// From the edge of a board to what is on it.
const RIM: (f32, f32) = (46.0, 50.0);
/// The first one of a board in front of the page, as in the theme.
const SHEET: f32 = 40.0;
/// The second one where there is little height, and the shadow of the frame has
/// no place.
const LOW_RIM: f32 = 34.0;

impl Stand {
    pub fn of(room: &Room) -> Stand {
        let t = room.finger.max(64.0);
        let side = room.h < 830.0 && room.w >= 1400.0;
        let small = room.w < 1100.0 || room.h < 600.0;
        let (left, right, top, bottom, beam) = if side {
            (236.0, 14.0, 28.0, 8.0, (-70.0, 96.0))
        } else if small {
            (8.0, 8.0, t + 14.0, 8.0, (0.0, t + 6.0))
        } else {
            let x = 40.0 + (room.w.min(1920.0) - 1600.0).max(0.0) * 0.16 + (room.w - 1920.0).max(0.0) * 0.08;
            // (the less there is, the more of the beam lies above the screen)
            let low = room.h < 900.0;
            let beam = (if room.h < 780.0 { -14.0 } else if low { -4.0 } else { 44.0 }, t.max(72.0) + if low { 18.0 } else { 38.0 });
            (x, x, beam.0 + beam.1 + if low { 10.0 } else { 34.0 }, if low { 4.0 } else { 30.0 }, beam)
        };
        let (w, h) = (room.w - left - right, room.h - top - bottom);
        let rim = if room.h < 830.0 { LOW_RIM } else { RIM.1 };
        Stand { rim, left, right, top, bottom, w, h, beam, side, spread: w >= 1080.0 && h >= 440.0, t, all: (room.w, room.h), goes_on: false }
    }

    /// What there is inside a board of this width.
    fn inner(&self, w: f32) -> f32 {
        w - 2.0 * RIM.0
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Ground {
    /// Dark wood, for what is chosen from.
    Dark,
    /// Light planks, for what is told.
    Light,
    /// No board at all: every thing on it has its own.
    None,
}

/// A framed board on its chains.
pub fn hung(ground: Ground, inside: Node, rim: f32) -> Node {
    let (wood, plate) = match ground {
        // (these two plates have no picture, only the colours of what is written)
        Ground::Dark => ("oak.dark", Plate::Page),
        Ground::Light => ("oak.wall", Plate::Strip),
        Ground::None => return column(vec![inside.fill()]).pad(0.0, 8.0).fill(),
    };
    let under = column(vec![full(wood)]).pad(RIM.0 - 28.0, (rim - 28.0).max(16.0)).fill();
    let mut frame = full("oak.frame");
    if let Kind::Picture { radius, .. } = &mut frame.kind {
        *radius = crate::life::UNITS;
    }
    let front = column(vec![inside.fill()]).plate(plate).pad(RIM.0, rim - 2.0).fill();
    let mut layers = vec![under, frame, front];
    if rim < RIM.1 {
        layers.insert(1, full(crate::life::LOW));
    }
    stack(layers)
}

impl Stand {
    /// Posts, ropes and chains: behind the boards.
    /// `works`: from here on, so wide and so high, there is room for the workshop
    /// on the grass.
    fn behind(&self, hangs: &[Hang], works: Option<(f32, f32, f32)>) -> Node {
        let mut on = Canvas::new(self.all.0, self.all.1);
        let (y, high) = self.beam;
        if !self.side && self.left >= 84.0 {
            for x in [0.0, self.all.0 - 84.0 * POST] {
                on.long("post", x, (y + 10.0).max(0.0), self.all.1 - y - 10.0, POST);
            }
        }
        for h in hangs {
            let (name, w) = if h.rope { ("rope", 20.0) } else { ("chain", 26.0) };
            let from = y + high - 30.0;
            on.long(name, h.x - w / 2.0, from, h.to - from, 1.0);
        }
        if self.grass() > 0.0 {
            on.grass(self.grass());
        }
        if let Some((x, w, h)) = works {
            let foot = self.all.1 - self.bottom + 4.0;
            let z = (h / 200.0).min(w / 850.0).min(1.35);
            let x = x + (w - 810.0 * z) / 2.0;
            on.piece("logs", x + 270.0 * z, foot - 112.0 * z, z);
            on.piece("saw", x, foot - 172.0 * z, z);
            on.piece("pile", x + 510.0 * z, foot - 132.0 * z, z);
        }
        on.done()
    }

    /// How high the grass is in which the posts stand: to be seen where there is
    /// something below the boards.
    fn grass(&self) -> f32 {
        if !self.side && self.left >= 84.0 && self.bottom >= 30.0 && !self.goes_on { GRASS } else { 0.0 }
    }

    /// The same posts below the page, behind the help there, and the grass they stand in.
    pub fn below(&self, high: f32) -> Option<Node> {
        if self.side || self.left < 84.0 {
            return None;
        }
        let mut on = Canvas::new(self.all.0, high);
        for x in [0.0, self.all.0 - 84.0 * POST] {
            on.long("post", x, 0.0, high, POST);
        }
        on.grass(GRASS.max(high));
        Some(on.done())
    }

    /// The beam itself, and who sits on it today, if there is room beside the title.
    fn wood(&self, (who, tabs): (usize, bool)) -> Node {
        let mut on = Canvas::new(self.all.0, self.all.1);
        let (y, high) = self.beam;
        let z = high / 118.0;
        on.long("beam", 0.0, y, self.all.0, z);
        if !self.side && self.all.0 >= 1100.0 {
            for x in [18.0, self.all.0 - 60.0] {
                on.piece("peg", x, y + 34.0 * z, z);
                on.piece("peg", x + 26.0, y + 70.0 * z, z);
            }
        }
        if y >= 40.0 && !tabs {
            let (z, x) = (0.78, 0.58 + 0.05 * (who % 3) as f32);
            on.piece(&format!("sit-{}", 1 + who % 8), self.all.0 * x, y - 47.0 * z, z);
        }
        on.done()
    }
}

/// The boards in the room and the beam above them, which lies in front.
fn standing(s: &Stand, who: (usize, bool), (hangs, works): (&[Hang], Option<(f32, f32, f32)>), boards: Node, beam: Node) -> Node {
    let all = column(vec![boards.fill()]).fill();
    let all = Node { pad: wusel_ui::geom::Sides { left: s.left, right: s.right, top: s.top, bottom: s.bottom }, ..all };
    let mut layers = vec![s.behind(hangs, works), all];
    if !s.side {
        layers.push(s.wood(who));
    }
    layers.push(beam);
    stack(layers).fill()
}

pub struct Maker<'a> {
    pub page: &'a Page,
    pub room: &'a Room,
    pub theme: &'a Theme,
    pub stand: Stand,
    pub trade: Trade,
}

/// The search on the beam of a page.
const SEARCH: f32 = 500.0;
/// How soon a story with a picture below a ladder goes behind a door: late.
const PICTURED: i32 = 2;

/// Something that wants a place on a board.
struct Piece<'a> {
    slot: &'a str,
    body: Option<&'a Body>,
    /// Made as soon as its height is known.
    make: Box<dyn FnOnce(f32) -> Node + 'a>,
    /// Height it needs at least.
    least: f32,
    /// It takes what is left.
    grows: f32,
    /// More than this it does not need, if that is known.
    most: f32,
    /// Lower ones get their place first.
    rank: i32,
}

impl Piece<'_> {
    /// It is a list of planks, which lie on dark wood.
    fn lines(&self) -> bool {
        match self.body {
            Some(Body::Items(l)) => l.items.iter().any(|i| i.rank == Rank::Normal),
            Some(Body::Options(_)) => self.slot == "main",
            Some(Body::People(_)) => true,
            _ => false,
        }
    }
}

impl<'a> Maker<'a> {
    pub fn new(page: &'a Page, room: &'a Room, theme: &'a Theme) -> Maker<'a> {
        let stand = Stand { goes_on: page.told.is_some(), ..Stand::of(room) };
        Maker { page, room, theme, stand, trade: trade(&page.kind) }
    }

    /// Another settler for every page, and whether there are tabs on the beam.
    fn who(&self) -> (usize, bool) {
        (self.page.kind.bytes().map(usize::from).sum(), self.tabs().is_some())
    }

    /// The chains of a board from `x` on.
    fn chains(&self, x: f32, w: f32) -> [Hang; 2] {
        let far = (w * 0.12).clamp(60.0, 150.0);
        [x + far, x + w - far].map(|x| Hang { x: x + self.stand.left, rope: false, to: self.stand.top + 16.0 })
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

    /// The way back, `w` wide: a sign that points there.
    fn back(&self, w: f32) -> Option<Node> {
        let word = self.page.back.as_ref()?;
        let small = w < self.stand.t + 40.0;
        let n = if small {
            row(vec![sign(Sign::Left, 30.0)]).align(Align::Center, Align::Center).least(self.stand.t, 0.0)
        } else if w < wide(word, 28.0) + 154.0 {
            row(vec![label(word).wide()])
        } else {
            row(vec![sign(Sign::Left, 24.0), label(word).wide()]).gap(12.0)
        };
        let n = press(BACK, n).key(Action::Back).help(word);
        // there it is a sign that points to the left
        Some(if small { n.plate(Plate::Tab) } else { n.look("sign") })
    }

    /// The parts of a page as boards of their own.
    fn boards_of(&self, k: &Pick, side: bool) -> Vec<Node> {
        let make = |_: usize, name: &str| {
            let word = label(name).centered().wide();
            let n = row(vec![if side { word.lines(2) } else { word }]).fill();
            if side { n.pad(-10.0, 0.0) } else { n }
        };
        skin::pick_items(k, make).into_iter().map(|n| n.plate(Plate::Tab)).collect()
    }

    fn boards_w(k: &Pick) -> f32 {
        k.names.iter().map(|n| (wide(n, 28.0) + 60.0).max(LEAST) + 18.0).sum::<f32>() + 148.0
    }

    /// What is on the beam. `false`: the parts of the page have no room there.
    pub fn beam(&self, extra: Vec<Node>, ladder: bool) -> (Node, bool) {
        let s = &self.stand;
        if s.side {
            return self.beside();
        }
        let tiny = self.room.w < 1100.0;
        let (y, high) = s.beam;
        let mut kids = Vec::new();
        let mut free = self.room.w - 2.0 * s.left - 40.0 - extra.iter().map(|n| if let Len::Units(w) = n.w { w.max(s.t + 80.0) } else { s.t + 80.0 }).sum::<f32>();
        let w = if tiny { s.t + 10.0 } else { (wide(self.page.back.as_deref().unwrap_or(""), 28.0) + 172.0).clamp(180.0, 360.0) };
        if let Some(b) = self.back(w) {
            kids.push(b.width(Len::Units(w)).height(Len::Units(s.t)));
            free -= w + 18.0;
        }
        let disc = if tiny || self.page.title.is_empty() { 0.0 } else { high.min(116.0) };
        if disc > 0.0 {
            kids.push(whole(&*format!("oak.emblem-{}", self.trade.emblem), disc, disc));
            free -= disc + 18.0;
        }
        let tabs = self.tabs().filter(|_| !ladder);
        // the name of the page is cut into the beam, as large as it has room
        let large = wide(&self.page.title, TITLE) * 1.05 + 20.0;
        let small = wide(&self.page.title, 40.0) * 1.05 + 20.0;
        let need = tabs.map_or(0.0, |(_, k)| Self::boards_w(k));
        // (letters that are a little smaller are no harm, a name that is cut is)
        let shown = need > 0.0 && need < free - small.min(340.0).max(small * 0.88);
        if shown {
            free -= need;
        }
        if !self.page.title.is_empty() {
            let role = if large <= free && !tiny { Role::Title } else { Role::Head };
            let w = if role == Role::Title { large } else { small.min(free).max(120.0) };
            kids.push(title(&self.page.title).role(role).tone(Tone::Ink).width(Len::Units(w)));
        }
        if let (Some((_, k)), true) = (tabs, shown) {
            kids.push(hint(Action::PreviousTab, "").width(Len::Units(62.0)));
            for (n, tab) in self.boards_of(k, false).into_iter().enumerate() {
                let w = (wide(&k.names[n], 28.0) + 60.0).max(LEAST).max(self.room.finger);
                kids.push(tab.width(Len::Units(w)).height(Len::Units(s.t)));
            }
            kids.push(hint(Action::NextTab, "").width(Len::Units(62.0)));
        }
        if !extra.is_empty() {
            kids.push(space().height(Len::Fit));
            kids.extend(extra.into_iter().map(|n| n.height(Len::Units(s.t))));
        }
        // a group: a stick goes along the beam, not to what hangs under it
        let all = row(kids).align(Align::Center, Align::Start).gap(if tiny { 8.0 } else { 18.0 }).height(Len::Units(high)).wide().pad(s.left + 20.0, 0.0).group();
        // boards stand out from it
        let all = column(vec![space().height(Len::Units(y.max(0.0))), all]).gap(0.0).wide().anchor(0.0, 0.0);
        (stack(vec![all]).plate(Plate::Page).fill(), shown)
    }

    /// On a phone: under each other at the left edge.
    fn beside(&self) -> (Node, bool) {
        let s = &self.stand;
        let w = s.left - 16.0;
        let mut kids = Vec::new();
        if let Some(b) = self.back(w) {
            kids.push(b.height(Len::Units(s.t)).pad(-10.0, 0.0));
        }
        let mut shown = true;
        if let Some((_, k)) = self.tabs() {
            shown = k.names.iter().all(|n| n.split(' ').all(|word| wide(word, 24.0) < w - 30.0));
            if shown {
                let boards = self.boards_of(k, true).into_iter().map(|n| n.height(Len::Units(s.t))).collect();
                kids.push(scroll("parts", column(boards).gap(8.0).pad(5.0, 8.0)));
            }
        }
        (column(kids).gap(4.0).width(Len::Units(w)).tall().pad(4.0, 40.0).anchor(0.0, 0.0), shown)
    }

    /// Puts the pieces under each other. What has no room gets a button that
    /// opens it; such buttons stand together in rows.
    fn fill(&self, mut pieces: Vec<Piece<'a>>, room: f32, w: f32, end: Option<(Node, f32)>, bare: bool) -> Node {
        let gap = 14.0;
        // every size is rounded to whole pixels, and the light boards have a rim
        let room = room + gap - end.as_ref().map_or(0.0, |e| e.1 + gap) - 9.0;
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
        let mut gone: Vec<usize> = (0..pieces.len()).filter(|i| out[*i] && pieces[*i].body.is_some() && pieces[*i].slot != "help").collect();
        let all = tiny && gone.len() > widest;
        // doors and small buttons share their rows, if that saves one
        let rows_h = |n: usize| n as f32 * (self.stand.t + 12.0) - 12.0 + gap;
        let shared = (0..pieces.len()).find_map(|i| {
            let p = &pieces[i];
            let Some(Body::Items(l)) = p.body.filter(|_| !out[i] && p.slot == "more" && !gone.is_empty() && !all) else { return None };
            let long = l.items.iter().map(Self::need).fold(170.0, f32::max);
            let across = (((w + 12.0) / (long + 12.0)) as usize).min(widest).max(1);
            let one = (w + 12.0) / across as f32 - 12.0;
            let plain = l.items.iter().all(|i| i.pic.is_none() && i.progress.is_none() && board_h(i, one) <= self.stand.t);
            let rows = (l.items.len() + gone.len()).div_ceil(across);
            let saved = p.least + gap + rows_h(gone.len().div_ceil(widest)) - rows_h(rows);
            (plain && saved > 0.5 * self.stand.t).then_some((i, l, across, one, saved))
        });
        let many = shared.map_or(gone.len().clamp(1, widest), |s| s.2);
        let taken = used(&out) - shared.map_or(0.0, |s| s.4);
        let free = (room - taken).max(0.0);
        // what cannot go and still is too much: whatever can be moved in its
        // place gets less of it, without such a thing the main one
        let still = pieces.iter().zip(&out).all(|(p, out)| *out || p.grows == 0.0);
        let bends = |p: &Piece| p.grows > 0.0 || still && p.slot == "main";
        let soft: f32 = pieces.iter().zip(&out).filter(|(p, out)| !**out && bends(p)).map(|(p, _)| p.least).sum();
        let less = if soft > 0.0 { (1.0 - (taken - room).max(0.0) / soft).max(0.2) } else { 1.0 };
        let grow: f32 = pieces.iter().zip(&out).filter(|(_, out)| !**out).map(|(p, _)| p.grows).sum();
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
                    row_of.push(door(p.slot, b, (w / many as f32 - 12.0, self.stand.t)));
                }
                continue;
            }
            if let Some((_, l, _, one, _)) = shared.filter(|s| s.0 == i) {
                let board = |(n, i): (usize, &Item)| board(i, one).chosen(l.chosen == Some(n)).height(Len::Units(self.stand.t));
                row_of.splice(0..0, l.items.iter().enumerate().map(board));
                continue;
            }
            grows |= p.grows > 0.0;
            // help and the like stand at the lower end
            if matches!(p.slot, "help" | "hints") && !low {
                low = true;
                foot = kids.len();
            }
            let h = if bends(&p) { p.least * less + if grow > 0.0 { free * p.grows / grow } else { 0.0 } } else { p.least };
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
            // an empty board has a toy
            let n = if free > 250.0 && w > 300.0 && end.is_none() && !bare {
                let (toy, tw, th) = self.trade.toy;
                let z = ((w - 40.0) / tw).min(free * 0.9 / th).min(1.5);
                column(vec![whole(toy, tw * z, th * z)]).align(Align::Center, Align::Center).fill()
            } else {
                space()
            };
            kids.insert(foot, n);
        }
        kids.extend(end.map(|e| e.0));
        column(kids).gap(gap).fill()
    }

    /// What a board needs to have its name on one line.
    fn need(i: &Item) -> f32 {
        let size = if i.rank == Rank::Main { 40.0 } else { 28.0 };
        let signs = if i.sign.is_some() || i.locked { size * 1.5 } else { 0.0 } + if i.key.is_some() { 62.0 } else { 0.0 };
        (wide(&i.name, size) * 1.06).max((Hand::Told.wide(&i.note, 27.0) * 1.06).min(260.0)) + 90.0 + signs + if i.pic.is_some() { 110.0 } else { 0.0 }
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
        let high = t.max(84.0).max(board_h(first, first_w));
        let first = board(first, first_w).height(Len::Units(high));
        if n == 0 {
            return (first.wide(), high);
        }
        if beside {
            let mut kids = vec![first.width(Len::Units(first_w))];
            for i in rest {
                let w = Self::need(i) * room / names;
                kids.push(board(i, w).width(Len::Units(w)).height(Len::Units(high)));
            }
            return (row(kids).gap(16.0).height(Len::Units(high)), high);
        }
        let (grid, h) = self.boards(rest, None, w, 240.0);
        (column(vec![first.wide(), grid]).gap(12.0), high + 12.0 + h)
    }

    /// The same where a story stands above them: too many for both stand behind a door, and the button of the page stays.
    fn acts_below(&self, l: &Items, w: f32) -> (Node, f32) {
        let (all, h) = self.acts(l, w);
        if l.items.len() < 4 || h + 240.0 <= self.stand.h {
            return (all, h);
        }
        let (first, t) = (&l.items[0], self.stand.t);
        let high = t.max(84.0).max(board_h(first, w));
        let more = Items::new("act-rest", l.items[1..].to_vec());
        let rest = door(self.act().map_or("act", |a| a.0), &Body::Items(more), (w, t)).height(Len::Units(t));
        (column(vec![board(first, w).height(Len::Units(high)).wide(), rest.wide()]).gap(12.0), high + 12.0 + t)
    }

    /// Boards of the same size, as many beside each other as their names
    /// allow.
    fn boards(&self, l: &[Item], chosen: Option<usize>, w: f32, least: f32) -> (Node, f32) {
        let long = l.iter().map(Self::need).fold(least, f32::max).min(w);
        let mut most = (((w + 12.0) / (long + 12.0)) as usize).clamp(1, l.len().max(1));
        // several under each other: rather long names on two lines
        if most == 1 && l.len() > 2 && l.iter().all(|i| has_room(i, (w - 12.0) / 2.0)) {
            most = 2;
        }
        let one = (w - 12.0 * (most as f32 - 1.0)) / most as f32;
        let h = l.iter().map(|i| board_h(i, one)).fold(self.stand.t, f32::max);
        let all = l.iter().enumerate().map(|(n, i)| board(i, one).chosen(chosen == Some(n)).height(Len::Units(h))).collect();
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
        self.boards(&l.items, l.chosen, w, 170.0)
    }

    /// The missions of a campaign on its map, if they have places there.
    fn on_picture(&self) -> Option<Node> {
        let (Some(Body::Items(l)), Some(Body::Story { pic: Some(pic), .. })) = (self.page.part("main"), self.page.part("story")) else { return None };
        if self.stand.inner(self.stand.w * 0.5) < 640.0 || self.stand.h < 560.0 || !l.items.iter().all(|i| i.place.is_some()) {
            return None;
        }
        let mut n = skin::item_places(l, Some(*pic), None, |i| {
            let mut kids: Vec<Node> = i.sign.map(|s| sign(s, 26.0)).into_iter().collect();
            kids.push(label(&i.name));
            let chosen = l.chosen.and_then(|n| l.items.get(n)).is_some_and(|c| c.id == i.id);
            let mut n = press(i.id, row(kids).gap(8.0)).plate(Plate::Button).chosen(chosen).help(&i.help);
            (n.first, n.off) = (i.first, i.locked);
            n
        });
        if let Kind::Places(p) = &mut n.kind {
            p.spread = true;
        }
        Some(n)
    }

    /// The map of a match, or anything else that is one thing with a picture.
    fn portrait(&self, i: &Item, w: f32) -> Node {
        let room = w - 40.0 - if i.badge.is_empty() { 0.0 } else { 56.0 };
        let mut below = vec![label(&short(&i.name, 28.0, room, 1)).wide()];
        if i.sign == Some(Sign::Trial) && !i.note.is_empty() {
            // (what is still being tried out says so, however long the name is)
            let i = Item { note: Hand::Told.short(&i.note, 27.0, room - 28.0, 1).into(), ..i.clone() };
            below = vec![column(vec![below.remove(0), skin::note_of(&i, 1)]).gap(0.0).wide()];
        } else if !i.note.is_empty() && wide(&i.name, 28.0) + Hand::Told.wide(&i.note, 28.0) + 40.0 < room {
            below.push(note(&i.note).right());
        }
        if !i.badge.is_empty() {
            below.insert(0, coin(&i.badge, 42.0));
        }
        let pic = i.pic.map_or_else(|| full("oak.dark"), |p| mounted(p, true).fill());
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
        let set = has(&|p| p.slot == "main" && matches!(p.body, Body::Options(_)));
        let own = has(&|p| matches!(p.body, Body::Own(_)));
        let told = has(&|p| p.slot == "story");
        // a map that is seen while somebody turns its settings stays in sight
        let pictured = set && has(&|p| p.slot == "story" && matches!(p.body, Body::Story { pic: Some(_), .. }));
        // what is told is told on the right, unless something large is there
        let story_right = !(table || set || own);
        // a page of its own kind gets both leaves
        let alone = self.page.is_broad() || own && parts.iter().all(|p| matches!(p.body, Body::Own(_) | Body::Explain(_)));
        // a table that needs more than a board as well
        let right_w = s.inner(s.w * 0.6);
        let broad = parts.iter().any(|p| matches!(&p.body, Body::People(x) if table_w(x, right_w) > right_w));
        let single = !s.spread || alone || broad;
        // a large window shows the rules of a match, too
        let open = table && !single && self.room.w >= skin::TELLS;
        let list_left = (told && story_right) || set || table;
        // many kinds of settings hang on two ropes at the side
        // a question with a few answers, and its story: all that can be changed
        // stands on one board, all that is told on the other
        let asks = told && !set && !own && has(&|p| p.slot == "main" && matches!(&p.body, Body::Items(l) if l.items.len() < 5 && l.chosen.is_some() && !has_pictures(l)));
        let ladder = set && !single && !s.side && self.tabs().is_some_and(|t| t.1.names.len() > 3);
        let fold: f32 = if single {
            1.0
        } else if ladder {
            (400.0 / s.w).max(0.24)
        } else if set && told && !s.side {
            // (what is asked needs more room than what is told)
            0.37
        } else if set || own || (!told && lists) {
            if s.w > 1400.0 { 0.40 } else { 0.38 }
        } else if table {
            0.4
        } else {
            0.5
        };
        // a pick cannot be narrower than its longest name
        let least = parts.iter().filter_map(|p| if let Body::Pick(k) = &p.body { Some(pick_w(k, self.room).0) } else { None }).fold(0.0, f32::max);
        let fold = if single { fold } else { fold.max(((least + 2.0 * RIM.0 + GAP) / s.w).min(0.5)) };
        let gap = if single { 0.0 } else { GAP };
        let (wl, wr) = ((s.w - gap) * fold, (s.w - gap) * (1.0 - fold));
        // beside such a ladder there is little room, but much on the beam
        let above = parts.iter().filter(|_| ladder && self.room.w >= 1400.0).find_map(|p| match &p.body {
            b @ Body::Search { .. } if p.slot == "search" => Some((p.slot, search(b)?.width(Len::Units(SEARCH.min(self.room.w * 0.28))))),
            // (a choice between games, say)
            Body::Pick(k) if k.tabs && self.tabs().is_some_and(|t| t.0 != p.slot) && pick_w(k, self.room).1 < self.room.w * 0.4 => {
                let all = beside_w(k, self.room);
                let w = if all < self.room.w * 0.4 { all } else { pick_w(k, self.room).1 };
                Some((p.slot, pick(k, false).width(Len::Units(w))))
            }
            _ => None,
        });
        let (above, extra) = match above {
            Some((slot, n)) => (Some(slot), vec![n]),
            None => (None, if s.spread { Vec::new() } else { self.corner() }),
        };
        let (beam, shown) = self.beam(extra, ladder);
        let tiny = s.h < 500.0;
        let (mut left, mut right, mut act): (Vec<Piece>, Vec<Piece>, Option<(Node, f32)>) = Default::default();
        let line = s.t + 12.0;
        let mut most_told = u16::MAX;
        let mut foot_of_all = None;
        // what a list needs at least, where there is not much
        let low = |lines: f32| (lines * s.t).min(s.h * 0.42);
        // a list and a table under each other, on a phone
        let stacked = single && table && self.room.h < 830.0 && has(&|p| p.slot == "list" && matches!(p.body, Body::Items(_)));
        // something is only told: then the other board has the picture
        let quiet = s.spread && !single && told && parts.iter().all(|p| match &p.body {
            Body::Story { .. } => p.slot == "story",
            Body::Items(l) => l.items.is_empty() || p.slot == "bar" || self.act().is_some_and(|a| a.0 == p.slot),
            _ => false,
        });
        if s.side || !self.page.note.is_empty() {
            let mut names = Vec::new();
            let w = s.inner(if single { s.w } else { wl }) - 2.0 * INSET - 4.0;
            let titled = s.side && !self.page.title.is_empty();
            if titled {
                names.push(head(&self.page.title).wide());
            }
            // beside a title there is only room for a short one; it does not
            // touch the timber above it
            let (mut high, down) = if titled { (54.0, 9.0) } else { (46.0, 0.0) };
            if titled {
                if wide(&self.page.title, 40.0) * 1.05 + 20.0 + Hand::Told.wide(&self.page.note, 27.0) * 1.04 < w && !self.page.note.is_empty() {
                    names.push(note(&self.page.note));
                }
            } else if !self.page.note.is_empty() {
                let lines = Hand::Told.lines_of(&self.page.note, 27.0, w).min(2);
                high = 12.0 + 34.0 * f32::from(lines);
                names.push(note(&Hand::Told.short(&self.page.note, 27.0, w, 2)).lines(2).wide());
            }
            if !names.is_empty() {
                left.push(Piece { slot: "", body: None, make: Box::new(move |_| {
                    let mut n = row(names).gap(20.0).pad(INSET, 0.0);
                    n.pad.top = down;
                    n
                }), least: high, grows: 0.0, rank: if tiny { 7 } else { 0 }, most: f32::MAX });
            }
        }
        // (the numbers of the games are short: all of them in one row, and more room for a picture)
        let games = |p: &Part, k: &Pick| p.slot == "game" && pick_w(k, self.room).0 <= s.inner(wl);
        for p in parts {
            let iw = s.inner(if single { s.w } else if list_left && !matches!(p.body, Body::People(_)) { wl } else { wr });
            let piece = |node: Node, least, grows, rank| Piece { slot: p.slot, body: Some(&p.body), make: Box::new(|_| node), least, grows, rank, most: f32::MAX };
            match &p.body {
                _ if above == Some(p.slot) => {}
                Body::Pick(k) if k.tabs && shown && self.tabs().is_some_and(|t| t.0 == p.slot) => {}
                Body::Pick(k) if k.tabs && s.spread && !s.side && k.names.len() > 3 && !games(p, k) && !lists => {
                    // many parts: a ladder of boards
                    let (n, t) = (k.names.len() as f32, s.t);
                    let least = self.room.finger.max(44.0);
                    let make = move |h: f32| {
                        let steps = |high: f32| skin::pick_items(k, |_, n| row(vec![label(n).wide()]).pad(8.0, 0.0)).into_iter().map(|n| n.height(Len::Units(high))).collect::<Vec<_>>();
                        // all of them are in view, if they can hang closer together
                        let close = ((h - 12.0) / n - 6.0).floor();
                        if n * (t + 14.0) + 2.0 > h && close >= least && close < t {
                            return scroll(p.slot, column(steps(close)).gap(6.0).pad(9.0, 8.0));
                        }
                        // none of them is cut in two at the lower end
                        let seen = ((h - 2.0) / (t + 14.0)).floor().max(1.0);
                        let high = if seen < n { ((h - 2.0) / seen - 14.0).floor().clamp(t, t * 1.25) } else { t };
                        let all = scroll(p.slot, column(steps(high)).gap(14.0).pad(9.0, 8.0));
                        if seen < n { column(vec![all.height(Len::Units(seen * (high + 14.0) + 2.0)), space()]).gap(0.0) } else { all }
                    };
                    left.push(Piece { make: Box::new(make), ..piece(space(), (n * (t + 14.0) + 16.0).min(4.5 * t), 3.0, 1) });
                }
                Body::Pick(k) => {
                    // which parts there are can be seen without a name
                    let plain = Pick { name: if tiny && k.tabs { "".into() } else { k.name.clone() }, ..k.clone() };
                    let k = &plain;
                    let rank = if k.tabs { 0 } else { 3 };
                    let here = p.slot == "difficulty" && story_right && !single;
                    let w = s.inner(if single { s.w } else if here { wr } else { wl });
                    let (above, h) = pick_h(k, w, self.room);
                    let to = if here { &mut right } else { &mut left };
                    to.push(piece(pick(&whole_or_short(k, w, self.room), above), h, 0.0, rank));
                }
                Body::Search { .. } => left.push(piece(search(&p.body).unwrap_or_else(space), line, 0.0, if p.slot == "search" { 2 } else { 3 })),
                Body::Explain(_) if most_told == 0 => {}
                Body::Explain(n) => {
                    // next to what it is about, or below what is told on the right
                    let to = if (set || told && story_right) && !single { &mut right } else { &mut left };
                    // a batten lies between the lines and what is told about one
                    if set && !single && s.h > 700.0 {
                        foot_of_all = Some((*n).min(most_told.max(2).into()));
                    } else {
                        to.push(piece(explain(*n).pad(INSET, 0.0), *n as f32 * 37.0, 0.0, 8));
                    }
                }
                Body::Party(party) => {
                    let w = s.inner(if single { s.w } else { wl });
                    let who = Crowd { party, theme: self.theme };
                    let h = s.t.clamp(76.0, 110.0);
                    left.push(piece(who.board(w.min(620.0), h), h, 0.0, 3));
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
                    right.push(Piece { most: all + 10.0, ..piece(people(x, iw), least, if rules && least >= all { 0.01 } else { 5.0 }, 0) });
                }
                // all about what is chosen on the other board
                Body::Own(f) if p.slot == "story" => {
                    let room = Room { w: s.inner(if single { s.w } else { wl }), ..*self.room };
                    let body = if p.opens_itself() { None } else { Some(&p.body) };
                    left.push(Piece { slot: p.slot, body, make: Box::new(move |h| f(&Room { h, ..room })), least: 300.0, grows: 5.0, rank: 5, most: f32::MAX });
                }
                Body::Own(f) => {
                    // (a land goes to the edge of its board, curves with numbers beside them do not)
                    let beside = if &*self.page.kind == "result" { INSET } else { 0.0 };
                    let room = Room { w: s.inner(if single { s.w } else { wr }) - 2.0 * beside, ..*self.room };
                    right.push(Piece { slot: p.slot, body: Some(&p.body), make: Box::new(move |h| f(&Room { h, ..room }).pad(beside, 0.0)), least: 420.0f32.min(s.h * 0.72), grows: 5.0, rank: 0, most: f32::MAX });
                }
                Body::Options(o) if o.is_empty() => {}
                Body::Options(o) if p.slot == "main" => {
                    let (mut all, told) = settings(o, s.inner(if single { s.w } else { wr }), s.h > 700.0 && (self.page.told.is_none() || skin::tells(o, self.room, self.room.w)), self.room.finger);
                    if self.page.told.is_some() {
                        // the strip below says it as well, with the way to more
                        o.iter().zip(&mut all).for_each(|(e, p)| p.0.help = e.help.clone());
                    }
                    most_told = told;
                    let high = all.iter().map(|p| p.1 + 2.0).sum();
                    right.push(Piece { make: Box::new(move |h| planks(all, h)), most: high, ..piece(space(), low(4.0), 5.0, 0) });
                }
                Body::Options(o) => {
                    // a few conditions: each is a line of its own
                    let to_right = table || (p.slot == "rules" && !single && !asks);
                    let w = s.inner(if single { s.w } else if to_right { wr } else { wl });
                    let h = o.iter().map(|e| entry_h(e, w, self.room) + 6.0).sum::<f32>() - 6.0;
                    if open {
                        // as many of them as there is room for below the places
                        let all = settings(o, w, true, self.room.finger).0;
                        let high = all.iter().map(|p| p.1 + 2.0).sum::<f32>();
                        right.push(Piece { make: Box::new(move |h| planks(all, h)), most: high, ..piece(space(), high.min(s.h * 0.3), 3.0, 6) });
                        continue;
                    }
                    let mut n = column(skin::even_entries(o, w)).gap(6.0);
                    if let Some(first) = unfolded(o) {
                        // (it stays where it was unfolded: there it can be moved)
                        let least = o[..first].iter().map(|e| entry_h(e, w, self.room) + 6.0).sum::<f32>();
                        let to = if to_right { &mut right } else { &mut left };
                        to.push(Piece { most: h * 1.1, ..piece(scroll(id(p.slot).at(1), n), least, 3.0, 6) });
                        continue;
                    }
                    let mut high = h;
                    if asks && !single && !s.side && s.h > 700.0 {
                        // (the height of a setting is a guess to the pixel: many of them need a little more)
                        high += 0.7 * o.len() as f32;
                        let (all, told) = settings(o, w, true, self.room.finger);
                        if all.iter().all(|p| p.1 < f32::MAX) {
                            most_told = told;
                            high = all.iter().map(|p| p.1 + 2.0).sum::<f32>() + 2.0;
                            // (some of it is left: every size is rounded)
                            n = planks(all, high - 3.0);
                        }
                        // (they are another question)
                        n = column(vec![batten(), n]).gap(4.0);
                        high += 30.0;
                    }
                    let to = if to_right { &mut right } else { &mut left };
                    to.push(piece(n, high, 0.0, if asks { 1 } else { 6 }));
                }
                // what the others say stays in sight: two lines at least, and rather than the map's picture
                Body::Story { text, .. } if p.slot == "chat" => {
                    let w = s.inner(if single { s.w } else { wl });
                    let need = text_h(text, w - 2.0 * INSET);
                    let make = Box::new(move |h| story(p.slot, "", text, None, false, (w, h)));
                    left.push(Piece { slot: p.slot, body: Some(&p.body), make, least: need.min(2.0 * 37.0) + 24.0, grows: if need > 2.0 * 37.0 { 2.0 } else { 0.0 }, rank: 1, most: f32::MAX });
                }
                Body::Story { title, text, pic } => {
                    let main = p.slot == "story";
                    let right_here = main && story_right && !single;
                    let w = s.inner(if right_here { wr } else if single { s.w } else { wl });
                    let cut = matches!(&*self.page.kind, "campaign" | "campaigns" | "saves" | "replays" | "loading");
                    let mut pic = *pic;
                    if right_here && !quiet && self.page.is_steady() {
                        let (pic, pictured) = (pic.map(|x| mounted(x, cut)), self.page.is_pictured());
                        let finger = self.room.finger;
                        // (its window has room at least)
                        let least = 190.0f32.max(2.0 * finger + 6.0);
                        let make = Box::new(move |h| steady_story(p.slot, title, text, pic, pictured, (w, h), finger));
                        right.push(Piece { slot: p.slot, body: Some(&p.body), make, least, grows: 2.0, rank: 0, most: f32::MAX });
                        continue;
                    }
                    if let (Some(x), true) = (pic, quiet) {
                        left.push(Piece { slot: "picture", body: None, make: Box::new(move |h| column(vec![mounted(x, false).height(Len::Units(h.min(w * 0.72)))]).align(Align::Stretch, Align::Center)), least: 200.0, grows: 1.0, rank: 1, most: f32::MAX });
                        pic = None;
                    }
                    // a short text without a picture gets one of ours
                    let emblem = (right_here && !quiet && text.chars().count() < 260).then(|| id(self.trade.toy.0).into());
                    let emblem = emblem.or_else(|| (right_here && asks && !quiet).then(|| id(self.trade.toy.0).into()));
                    let own = pic.is_none();
                    let pic = pic.or(emblem).map(|x| mounted(x, cut && !own));
                    // (what answers a question has to be seen without moving it)
                    let seen = right_here && asks && !quiet;
                    let need = if seen { read_h(text, w - 2.0 * INSET) } else { text_h(text, w - 2.0 * INSET) };
                    let words = title_h(title, w - 2.0 * INSET) + need.min(if right_here { 80.0 } else if pictured { 74.0 } else { 130.0 }) + 12.0;
                    // on the left the toy of the board stands below it
                    // (also below a longer text, if there is room for both)
                    let whole = words.max(title_h(title, w - 2.0 * INSET) + need + 28.0);
                    let short = pic.is_none() && !right_here && (need <= 130.0 || set && main && whole + 330.0 < s.h);
                    let grows = if short { 0.0 } else { 2.0 };
                    let least = if short { whole } else { words + if pic.is_some() && !right_here { if pictured { 150.0 } else { 170.0 } } else { 0.0 } };
                    // below a ladder there is hardly room: the picture beside the
                    // words, and buttons go first. It may still be in the making:
                    // nothing moves when it comes
                    let (least, rank) = match () {
                        _ if seen => (whole, 0),
                        _ if right_here => (least, 0),
                        // (before a mission it is what the page is about)
                        _ if &*self.page.kind == "briefing" => (least, 1),
                        _ if ladder => (beside_h(title, text, w - 2.0 * INSET).max(title_h(title, w - 2.0 * INSET) + 4.0 * 37.0), PICTURED),
                        _ if pictured => (least, 3),
                        _ => (least, 5),
                    };
                    // (one of ours takes no room from the words)
                    let make = Box::new(move |h| story(p.slot, title, text, pic.filter(|_| !own || h >= whole + 150.0), own, (w, h)));
                    let n = Piece { slot: p.slot, body: Some(&p.body), make, least, grows, rank, most: f32::MAX };
                    if right_here { right.push(n) } else { left.push(n) }
                }
                Body::Items(l) if self.act().is_some_and(|a| a.0 == p.slot) => {
                    if single && s.h < 440.0 {
                        // it is on the beam, and several are behind a door
                        if !self.on_top(l) {
                            left.push(piece(door(p.slot, &p.body, (s.inner(s.w), s.t)), s.t, 0.0, 4));
                        }
                        continue;
                    }
                    let w = s.inner(if single { s.w } else { wr });
                    act = Some(if single { (self.act_line(l), self.act_h(l)) } else if story_right { self.acts_below(l, w) } else { self.acts(l, w) });
                }
                Body::Items(l) if l.items.len() == 1 && !matches!(p.slot, "main" | "list") && l.items[0].pic.is_some() && l.items[0].progress.is_none() => {
                    // (the carved frame needs some height to look like one)
                    let least = match s.h {
                        ..560.0 => 160.0,
                        ..720.0 => 192.0,
                        _ => 230.0,
                    };
                    left.push(piece(self.portrait(&l.items[0], s.inner(if single { s.w } else { wl })), least, 3.0, 2));
                }
                Body::Items(l) if !buttons(l) => {
                    let placed = if p.slot == "main" { self.on_picture() } else { None };
                    let w = if list_left { s.inner(wl) } else { iw };
                    // (a card would be alone on a phone)
                    // (where one is only chosen to set it there may be hundreds: lines, or two of them would be all there is)
                    let shelved = has_pictures(l) && w > 520.0 && s.h > 420.0 && !s.side && !(set && p.slot == "list");
                    // (in a large window, or with many of them, the filters wait behind their button rather than leave little of the list)
                    let much = skin::many_filters(self.page) || self.room.w >= skin::TELLS && has(&|p| p.slot == "filter");
                    let (cards, few) = if much { (460.0f32, 6.0) } else { (230.0, 2.5) };
                    let least = if shelved { cards.min(s.h * 0.42) } else { low(few) };
                    // (boards on a map must not hide the whole land)
                    let boards: f32 = l.items.iter().map(|i| (wide(&i.name, 28.0) + 110.0) * (s.t + 8.0)).sum();
                    let (finger, sign) = (self.room.finger, self.trade.emblem);
                    let most = if shelved || l.sorted || placed.is_some() { f32::MAX } else { lines_h(l, w, finger) };
                    let n = move |h: f32| if shelved { shelf(l, (w, h), told, finger, sign) } else { lines(l, (w, h), finger) };
                    // a list and what belongs to the chosen one: the list can be opened
                    // (so can one above a table, of which two lines would be left)
                    let rank = if p.slot == "list" && (stacked || tiny && has(&|p| p.slot == "main")) { 1 } else { 0 };
                    let make = Box::new(move |h: f32| if boards < w * h * 0.42 { placed.unwrap_or_else(|| n(h)) } else { n(h) });
                    let n = Piece { slot: p.slot, body: Some(&p.body), make, least, grows: 4.0, rank, most };
                    if list_left || single { left.push(n) } else { right.push(n) }
                }
                Body::Items(l) if l.items.is_empty() => {}
                Body::Items(l) => {
                    let main = p.slot == "main" || p.slot == "bar";
                    let to_right = !single && ((p.slot == "more" && table) || (p.slot == "bar"));
                    let w = s.inner(if single { s.w } else if to_right { wr } else { wl });
                    let (n, h) = if p.slot == "main" { self.acts(l, w) } else { self.small(l, w) };
                    // more than there is room for can be moved
                    let least = if main { h.min(s.h * 0.55) } else { h };
                    let make = Box::new(move |room| if room + 1.0 < h { scroll(id(p.slot).at(1), n.pad(4.0, 4.0)) } else { n });
                    let n = Piece { slot: p.slot, body: Some(&p.body), make, least, grows: if least < h { 3.0 } else { 0.0 }, rank: if main { 0 } else { 4 }, most: h };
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
        let (mut free, mut taken) = (0.0, 0.0);
        for (a, word) in self.page.hints.iter().filter(|h| !known(h.0)) {
            let w = wide(word, 27.0) * 1.05 + 124.0;
            if hints.is_empty() || w > free {
                hints.push(Vec::new());
                free = s.inner(if single { s.w } else if ladder { wr } else { wl }) - 2.0 * INSET;
            }
            free -= w;
            taken += w;
            hints.last_mut().into_iter().for_each(|l| l.push(hint(*a, word)));
        }
        if let Some(n) = foot_of_all {
            // (what is told needs a line of some length)
            let beside = if hints.len() == 1 && s.inner(wr) - 2.0 * INSET - taken > 460.0 { hints.pop() } else { None };
            let mut kids = vec![explain(n).wide()];
            kids.extend(beside.map(|b| row(b).gap(24.0).height(Len::Units(44.0))));
            let all = row(kids).gap(24.0).align(Align::Center, Align::Start).pad(INSET, 0.0);
            right.push(Piece { slot: "help", body: None, make: Box::new(move |_| column(vec![batten(), all]).gap(4.0)), least: n as f32 * 37.0 + 30.0, grows: 0.0, rank: 8, most: f32::MAX });
        }
        if !hints.is_empty() {
            let least = hints.len() as f32 * 50.0 - 6.0;
            let make = |_| column(hints.into_iter().map(|l| row(l).gap(24.0).pad(INSET, 0.0).height(Len::Units(44.0))).collect()).gap(6.0);
            // (what hangs on ropes has no board behind it)
            if ladder { &mut right } else { &mut left }.push(Piece { slot: "hints", body: None, make: Box::new(make), least, grows: 0.0, rank: 9, most: f32::MAX });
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
        let h = s.h - 2.0 * (s.rim - 2.0);
        if single {
            left.extend(right);
            left.sort_by_key(place);
            // here the main thing comes first
            let ground = if left.iter().any(|p| p.lines()) { Ground::Dark } else { Ground::Light };
            let hangs = self.chains(0.0, s.w);
            return standing(&s, self.who(), (&hangs, None), hung(ground, self.alone(left, h, act), s.rim), beam);
        }
        // nothing for the right board: what is on the left goes there
        if right.is_empty() && act.is_some() {
            let n = left.iter().position(|p| p.grows > 0.0);
            right.extend(n.map(|n| left.remove(n)));
        }
        // what is told about a line stands on the other board if there is no
        // room beside it: a bubble would lie on something
        let need = |all: &[Piece]| all.iter().map(|p| p.least + 14.0).sum::<f32>() + 9.0;
        if s.side
            && need(&right) + act.as_ref().map_or(0.0, |a| a.1 + 14.0) > h
            && let Some(n) = right.iter().position(|p| p.slot == "help")
            && need(&left) + right[n].least + 14.0 <= h
        {
            left.push(right.remove(n));
        }
        // Parts, not shares: a wide list must not push the other board aside.
        // One picture is enough
        let empty = right.is_empty() && act.is_none();
        let of = |all: &[Piece]| if all.iter().any(Piece::lines) { Ground::Dark } else { Ground::Light };
        let (gl, gr) = (of(&left), of(&right));
        // a board is only as high as what is on it, if that can be said
        let shorter = |all: &[Piece], act: f32| {
            let need = all.iter().map(|p| if p.grows > 0.0 { p.most.max(p.least) } else { p.least } + 14.0).sum::<f32>() - 14.0 + act + 12.0;
            let grows = all.iter().any(|p| p.grows > 0.0);
            if grows && s.h > 700.0 && need < h * 0.9 { need.max(h * 0.4) } else { h }
        };
        let (hl, hr) = (shorter(&left, 0.0), shorter(&right, act.as_ref().map_or(0.0, |a| a.1 + 14.0)));
        let board = |n: Node, w: f32, high: f32| {
            let n = n.width(Len::Units(w));
            if high < h { column(vec![n.height(Len::Units(high + 2.0 * (s.rim - 2.0)))]).width(Len::Units(w)).tall() } else { n.tall() }
        };
        let mut foot = None;
        let l = if ladder {
            // the ladder on its ropes, and what does not belong to it on a board below
            let rail = self.tabs().map(|t| t.0);
            let (mut steps, rest): (Vec<_>, Vec<_>) = left.into_iter().partition(|p| Some(p.slot) == rail);
            // (`fill` keeps this much at the lower end)
            let (over, rims) = (26.0, 2.0 * (s.rim - 2.0));
            let whole = self.tabs().map_or(0, |t| t.1.names.len()) as f32 * (s.t + 14.0) + over;
            // what has no room below the whole ladder goes behind a door, the
            // least important first (as `fill` does it)
            let mut out = vec![false; rest.len()];
            // (a picture is worth more than a long ladder: that can be moved)
            let told = rest.iter().any(|p| p.slot == "story" && p.rank == PICTURED);
            let fair = if told { whole.min(4.0 * (s.t + 14.0) + over) } else { whole };
            let across = (((s.inner(wl) + 12.0) / 242.0) as usize).max(1);
            let doors = loop {
                let rows = out.iter().filter(|o| **o).count().div_ceil(across) as f32;
                let need = rest.iter().zip(&out).filter(|p| !p.1).map(|p| p.0.least + 14.0).sum::<f32>() + rows * (s.t + 12.0) + 11.0 + rims;
                match (0..rest.len()).filter(|i| !out[*i] && rest[*i].body.is_some() && rest[*i].rank > 0).max_by_key(|i| rest[*i].rank) {
                    Some(i) if fair + 14.0 + need > s.h => out[i] = true,
                    _ => break need,
                }
            };
            // where there is little of it the ladder gives way: it can be moved
            for p in &mut steps {
                (p.least, p.rank) = (p.least.min(s.h - doors - 14.0 - over).max(2.0 * (s.t + 14.0)), 0);
            }
            let least = steps.iter().map(|p| p.least).sum::<f32>() + over;
            let high = if rest.is_empty() { 0.0 } else { doors.min(s.h - least - 14.0) };
            // (two units less: every height is rounded to whole pixels, and one
            // pixel too much puts a scroll bar beside the whole page)
            let up = s.h - if high > 0.0 { high + 16.0 } else { 0.0 };
            let mut kids = vec![hung(Ground::None, self.fill(steps, up - 16.0, wl, None, true), s.rim).height(Len::Units(up))];
            if high > 0.0 {
                foot = Some(s.top + up + 14.0 + 20.0);
                kids.push(hung(Ground::Dark, self.fill(rest, high - 2.0 * (s.rim - 2.0), s.inner(wl), None, true), s.rim).height(Len::Units(high)));
            }
            column(kids).gap(14.0).width(Len::Units(wl)).tall()
        } else {
            board(hung(gl, self.fill(left, hl, s.inner(wl), None, empty), s.rim), wl, hl)
        };
        let r = board(hung(gr, self.fill(right, hr, s.inner(wr), act, false), s.rim), wr, hr);
        let mut hangs = self.chains(wl + GAP, wr).to_vec();
        if ladder {
            let steps = self.tabs().map_or(0, |t| t.1.names.len()) as f32;
            let to = foot.unwrap_or((s.top + 16.0 + steps * (s.t + 14.0) - 40.0).min(s.all.1 - s.bottom - 30.0));
            hangs.extend([36.0, wl - 36.0].map(|x| Hang { x: s.left + x, rope: true, to }));
        } else {
            hangs.extend(self.chains(0.0, wl));
        }
        // below a short board there is somebody at work
        let free = [(s.left + wl + GAP, wr, h - hr), (s.left, wl, if ladder { 0.0 } else { h - hl })];
        let works = free.into_iter().find(|f| s.grass() > 0.0 && f.1 > 700.0 && f.2 > 190.0);
        standing(&s, self.who(), (&hangs, works), row(vec![l, r]).gap(GAP), beam)
    }

    /// While a match is being loaded a house goes up on the grass, with the
    /// workshop beside it. `None`: there is no room, or something is unknown.
    pub fn loading(&self) -> Option<Node> {
        let s = self.stand;
        let (w, h) = s.all;
        if w < 1100.0 || h < 600.0 {
            return None;
        }
        let (mut told, mut bar, mut act) = (None, None, None);
        for p in &self.page.parts {
            match (p.slot, &p.body) {
                ("story", Body::Story { title, text, pic }) => told = Some((title, text, pic)),
                ("bar", Body::Items(l)) if l.items.len() == 1 => bar = l.items.first(),
                ("act", Body::Items(l)) => act = Some(l),
                (_, Body::Explain(_)) => {}
                _ => return None,
            }
        }
        // (without a bar nobody knows how far it is)
        let (title, text, pic) = told?;
        let part = bar.and_then(|b| b.progress).unwrap_or(0.0);
        let mut on = Canvas::new(w, h);
        let grass = 180.0f32.min(h * 0.2);
        on.grass(grass);
        let (top, foot) = (if s.side { 14.0 } else { s.top }, h - grass * 0.42);
        let z = ((foot - top) / 335.0).min(w * 0.47 / 460.0).min(1.75);
        on.piece(&format!("raising-{}", 1 + (part * 7.0).clamp(0.0, 6.0) as usize), w * 0.25 - 230.0 * z, foot - 330.0 * z, z);
        if part < 1.0 {
            on.piece("hammer", w * 0.25 + 170.0 * z, foot - 80.0 * z.min(1.3), z.min(1.3));
        }
        let (bx, bw) = (w * 0.51, w * 0.49 - s.right.max(20.0));
        let bh = (h - top - if h > 900.0 { 250.0 } else { 20.0 }).min(700.0);
        if h > 900.0 {
            on.piece("pile", bx + bw - 330.0, h - 170.0, 1.0);
            on.piece("logs", bx + 300.0, h - 150.0, 1.0);
            on.piece("saw", bx + 20.0, h - 196.0, 1.0);
        }
        let iw = s.inner(bw);
        let mut kids = Vec::new();
        let (last, last_h) = act.map(|l| self.acts(l, iw)).map_or((None, 0.0), |(n, h)| (Some(n), h + 14.0));
        let way = bar.map(|b| row(vec![progress(part).wide(), number(&format!("{:.0} %", part * 100.0)).right().width(Len::Units(110.0))]).gap(16.0).pad(INSET, 0.0).height(Len::Units(46.0)).id(b.id));
        let room = bh - 2.0 * (s.rim - 2.0) - if way.is_some() { 60.0 } else { 0.0 } - last_h;
        kids.push(story("story", title, text, pic.map(|p| mounted(p, true)), false, (iw, room)).height(Len::Units(room)));
        kids.extend(way);
        kids.extend(last);
        let mut front = Canvas::new(w, h);
        front.put(hung(Ground::Light, column(kids).gap(14.0), s.rim), bx, top, bw, bh);
        let hangs = [bx + 110.0, bx + bw - 110.0].map(|x| Hang { x, rope: false, to: top + 16.0 });
        let mut layers = vec![on.done()];
        if !s.side {
            layers.extend([s.behind(&hangs, None), s.wood(self.who())]);
        }
        layers.push(front.done());
        layers.push(self.beam(Vec::new(), false).0);
        Some(stack(layers).fill())
    }

    /// The first button of a page on a single board, and how wide and high it
    /// is. Where every line counts it is as small as the others.
    fn act_first(&self, l: &Items) -> Option<(Node, f32, f32)> {
        let i = l.items.first()?;
        let all = self.stand.inner(self.stand.w);
        let w = match &l.items[..] {
            [_] => all,
            // (the other one on one line, if that leaves enough)
            [_, one] => (all - 14.0 - Self::need(one)).clamp(all * 0.45, all * 0.6),
            _ => all * 0.6,
        };
        let h = board_h(i, w).max(self.stand.t);
        if h < 100.0 || self.stand.h >= 500.0 {
            return Some((board(i, w), w, h));
        }
        let low = Item { rank: Rank::Small, note: "".into(), ..i.clone() };
        let h = board_h(&low, w).max(self.stand.t);
        Some((board(&low, w).plate(Plate::Main), w, h))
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
            let name = short(&one.name, 28.0, rest - 90.0, if h < 80.0 { 1 } else { 2 });
            let help = if one.help.is_empty() { one.name.clone() } else { one.help.clone() };
            kids.push(board(&Item { name: name.into(), help, ..one.clone() }, rest).wide().height(Len::Units(h)));
        } else if l.items.len() > 2 {
            let more = Items::new("act-rest", l.items[1..].to_vec());
            kids.push(door(self.act().map_or("act", |a| a.0), &Body::Items(more), (rest, h)));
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
        act.map(|i| board(i, 320.0).width(Len::Units((wide(&i.name, 40.0) + 100.0).min(320.0)))).into_iter().collect()
    }

    fn alone(&self, pieces: Vec<Piece<'a>>, h: f32, act: Option<(Node, f32)>) -> Node {
        self.fill(pieces, h, self.stand.inner(self.stand.w), act, false)
    }
}

/// A question, a short list, one part of a page: a board in front of the page. Its title and
/// what it asks stay where they are, everything between can be moved.
pub fn sheet(page: &Page, room: &Room, theme: &Theme) -> Node {
    let m = Maker::new(page, room, theme);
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
    // the wood goes on around it
    let most = room.w - 192.0;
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
    let back_w = if top.is_empty() { w } else { (wide(page.back.as_deref().unwrap_or(""), 28.0) + 155.0).min(w * 0.62) };
    if let Some(b) = m.back(back_w) {
        top.push(b.width(Len::Units(back_w)).height(Len::Units(t)));
    }
    let high = (room.h - 90.0 - taken - t.max(title_h(&page.title, w * 0.38))).max(120.0);
    let share = if others > 0 && !two { high * 0.5 } else { high };
    let (mut lists, mut rest) = (Vec::new(), Vec::new());
    for p in page.parts.iter().filter(|p| !asks(p)) {
        match &p.body {
            Body::Items(l) if long(p) && !l.heads.is_empty() => lists.push(parted(l, part, room.finger).most(0.0, share)),
            Body::Items(l) if long(p) => {
                let line = if l.items.iter().take(40).any(|i| i.note.chars().count() > 16) { 82.0f32 } else { 62.0 }.max(t) + 6.0;
                let h = (l.items.len() as f32 * line).min(share).max(line);
                lists.push(lines(l, (part, h), room.finger).height(Len::Units(h)));
            }
            Body::People(x) => lists.push(people(x, part).height(Len::Units(share.min(x.rows.len() as f32 * (t + 6.0) + 60.0 + x.under_h())))),
            Body::Party(party) => rest.push(Crowd { party, theme }.board(part - 20.0, t.max(76.0))),
            Body::Own(f) => lists.push(f(&Room { w: part, h: share, ..*room }).height(Len::Units(share))),
            Body::Items(l) => rest.push(m.small(l, part - 20.0).0),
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
    column(kids).gap(16.0).width(Len::Units(w + 2.0 * SHEET))
}
