// SPDX-License-Identifier: GPL-3.0-or-later
//! The start page: a frame of beams on the grass before the running match.
//! The last game hangs in it on chains, a toy stands on the shelf for each
//! way into a game, and everything else is on a signpost beside it. Phones
//! and small windows have a layout of their own.

use crate::{hall::Maker, party::Crowd, pieces::{picture, piece}, wares::*};
use wusel_ui::{
    node::*,
    page::*,
    theme::{Plate, Role},
};

/// A stack in which everything has its place, in units from the upper left
/// corner.
pub struct Canvas {
    pub w: f32,
    pub h: f32,
    pub kids: Vec<Node>,
}

impl Canvas {
    pub fn new(w: f32, h: f32) -> Canvas {
        Canvas { w, h, kids: Vec::new() }
    }

    pub fn put(&mut self, n: Node, x: f32, y: f32, w: f32, h: f32) {
        let part = |at: f32, size: f32, all: f32| if all - size > 0.5 { (at / (all - size)).clamp(0.0, 1.0) } else { 0.0 };
        let (w, h) = (w.min(self.w), h.min(self.h));
        let (ax, ay) = (part(x, w, self.w), part(y, h, self.h));
        self.kids.push(n.width(Len::Units(w)).height(Len::Units(h)).anchor(ax, ay));
    }

    /// A piece `z` times as large as it is, its upper left corner at a place.
    pub fn piece(&mut self, name: &str, x: f32, y: f32, z: f32) {
        let Some(p) = piece(name) else { return };
        let (w, h) = p.outer();
        self.put(full(&*picture(name)), x - p.room * z, y - (p.room + p.high) * z, w * z, h * z);
    }

    /// The same, as large as it can be in this rectangle.
    pub fn piece_in(&mut self, name: &str, x: f32, y: f32, w: f32, h: f32) {
        let Some(p) = piece(name) else { return };
        let z = (w / p.w).min(h / p.h);
        self.piece(name, x + (w - p.w * z) / 2.0, y + (h - p.h * z) / 2.0, z);
    }

    /// An endless piece, so long, `z` times as thick as it is.
    pub fn long(&mut self, name: &str, x: f32, y: f32, long: f32, z: f32) {
        let Some(p) = piece(name) else { return };
        let (w, h) = p.outer();
        // (over the rim of a phone where it begins or ends there)
        let n = full(&*picture(name)).bleed();
        if p.endless == Some('y') {
            self.put(n, x - p.room * z, y, w * z, long);
        } else {
            self.put(n, x, y - p.room * z, long, h * z);
        }
    }

    /// Grass along the lower edge, so high, in as many lengths as it takes.
    pub fn grass(&mut self, high: f32) {
        let Some(p) = piece("ground") else { return };
        let (w, h) = p.outer();
        let (long, mut x) = (w * high / h, 0.0);
        while x < self.w {
            // (blades of the next one lie over the end)
            let seen = long.min(self.w - x);
            self.put(full("oak.ground").part(0.0, 0.0, seen / long, 1.0).bleed(), x, self.h - high, seen, high);
            x += long - 1.0;
        }
    }

    /// A board or sign of this width and height; `life` cuts it there.
    pub fn board(&mut self, name: &str, x: f32, y: f32, w: f32, h: f32) {
        let Some(p) = piece(name) else { return };
        let z = h / p.h;
        let room = p.room * z;
        self.put(full(&*picture(name)), x - room, y - room, w + 2.0 * room, h + 2.0 * room);
    }

    pub fn done(self) -> Node {
        stack(self.kids).fill()
    }
}

/// What the page has.
struct Things<'a> {
    /// The last game, or the way to the first.
    going: Option<Item>,
    /// The ways into a game: at most three on the large boards.
    ways: Vec<Item>,
    news: Option<Item>,
    /// Everything else, for the signpost.
    more: Vec<Item>,
    party: Option<Crowd<'a>>,
}

/// Toy, and how large it is, for a way into a game.
/// Toys stand this far above the lower end of their picture.
const FOOT: f32 = 26.0;

fn toy(i: &Item) -> &'static str {
    match i.id {
        n if n == id("campaigns") => "toy-ship",
        n if n == id("ranked") => "toy-arms",
        _ => "toy-house",
    }
}

/// The colour of the tip of a sign: play, make, everything else.
fn tip(i: &Item) -> Option<Tone> {
    let is = |names: &[&str]| names.iter().any(|n| id(n) == i.id);
    match () {
        _ if is(&["online", "saves", "replays"]) => Some(Tone::Is([0xb4, 0x30, 0x26, 255])),
        _ if is(&["editor", "sources", "minds"]) => Some(Tone::Is([0x4c, 0x7c, 0x4a, 255])),
        _ if is(&["quit", "behind:more"]) => None,
        _ => Some(Tone::Is([0x3c, 0x6c, 0x98, 255])),
    }
}

/// The picture on a sign of the post.
fn icon(i: &Item) -> Option<&'static str> {
    const ALL: [(&str, &str); 17] = [
        ("online", "join"), ("saves", "load"), ("replays", "replays"), ("editor", "editor"), ("sources", "maps"), ("minds", "minds"), ("options", "options"),
        ("honours", "honours"), ("files", "library"), ("credits", "thanks"), ("quit", "quit"), ("news", "news"), ("generator", "generator"), ("ranked", "ranked"),
        ("extra", "library"), ("chains", "library"), ("book", "library"),
    ];
    ALL.iter().find(|a| id(a.0) == i.id).map(|a| a.1)
}

/// On the board of a game that has no picture.
const OWN: &str = "raising-5";

/// Which of the signs may go behind a door first.
const SELDOM: [&str; 12] = ["credits", "extra", "honours", "chains", "book", "minds", "replays", "sources", "quit", "editor", "saves", "online"];

impl<'a> Maker<'a> {
    /// `None`: there is no room for it, or something on it is unknown.
    pub fn start(&self) -> Option<Node> {
        let t = self.things()?;
        let (w, h) = (self.room.w, self.room.h);
        if w >= 1400.0 && h >= 800.0 && self.room.finger < 100.0 {
            Some(self.yard(t))
        } else if w >= 1100.0 && h >= 600.0 {
            Some(self.porch(t))
        } else {
            None
        }
    }

    fn things(&self) -> Option<Things<'a>> {
        let page = self.page;
        let known = |p: &Part| matches!((p.slot, &p.body), ("main" | "news" | "more", Body::Items(_)) | ("people", Body::Party(_)) | ("help", Body::Explain(_)));
        if !page.parts.iter().all(known) {
            return None;
        }
        let items = |slot: &str| match page.part(slot) {
            Some(Body::Items(l)) => l.items.to_vec(),
            _ => Vec::new(),
        };
        let (main, mut more): (Vec<Item>, Vec<Item>) = items("main").into_iter().partition(|i| i.rank != Rank::Small);
        more.extend(items("more"));
        let (mut going, mut ways): (Vec<Item>, Vec<Item>) = main.into_iter().partition(|i| ["continue", "go-on", "files"].iter().any(|n| i.id == id(n)));
        if ways.is_empty() {
            return None;
        }
        if ways.len() > 3 {
            more.splice(0..0, ways.split_off(3));
        }
        if going.len() > 1 {
            more.splice(0..0, going.split_off(1));
        }
        let mut news = items("news");
        more.splice(0..0, news.drain(1.min(news.len())..));
        Some(Things { going: going.pop(), ways, news: news.pop(), more, party: self.crowd() })
    }

    /// Who is here, if that is on this page.
    pub fn crowd(&self) -> Option<Crowd<'a>> {
        match self.page.part("people")? {
            Body::Party(party) => Some(Crowd { party, theme: self.theme }),
            _ => None,
        }
    }

    /// The door to signs that have no room.
    fn choose_signs(more: &mut Vec<Item>, most: usize) {
        if more.len() <= most {
            return;
        }
        let mut left_out = more.len() + 1 - most.max(1);
        for seldom in SELDOM {
            if left_out > 0 && let Some(n) = more.iter().position(|i| i.id == id(seldom)) {
                more.remove(n);
                left_out -= 1;
            }
        }
        more.truncate(most.max(1) - 1);
        more.push(Item::new("behind:more", "…"));
    }

    /// The signs of the post, one below the other: all as long as the longest
    /// one needs, their tips in the colour of what they are about; `apart`: so
    /// much more room between two colours.
    fn signs(on: &mut Canvas, all: &[Item], pole: f32, mut y: f32, (h, step, apart): (f32, f32, f32), most: f32) {
        let z = h / 60.0;
        let need = |i: &Item| wide(&i.name, 30.0) * 1.05 + if icon(i).is_some() || i.sign.is_some() { 118.0 } else { 80.0 } + 28.0 * z;
        let w = all.iter().map(need).fold(most * 0.76, f32::max).min(most);
        let x = pole - w * 0.48;
        for (n, i) in all.iter().enumerate() {
            if n > 0 && tip(i) != tip(&all[n - 1]) {
                y += apart;
            }
            let ty = y + n as f32 * step;
            on.board(&format!("sign-{}", 1 + n * 2 % 3), x, ty, w, h);
            if let (Some(tone), Some(p)) = (tip(i), piece("tip")) {
                let (tw, th) = p.outer();
                on.put(full("oak.tip").tone(tone), x + w - (tw - p.room) * z, ty - p.room * z, tw * z, th * z);
            }
            // two nails hold it at the post, above and below the words (or one,
            // where letters might touch it)
            let words = x + 26.0 + if icon(i).is_some() || i.sign.is_some() { 44.0 } else { 0.0 } + wide(&i.name, 28.0) * 1.05;
            if let Some(p) = piece("nail") {
                let size = 11.0 * z.min(1.5);
                on.piece("nail", pole - size / 2.0, ty + 5.0 * z, size / p.w);
                if words < pole - size {
                    on.piece("nail", pole - size / 2.0, ty + h - 5.0 * z - size, size / p.w);
                }
            }
            on.put(Self::sign_words(i, w, z), x, ty, w, h);
        }
    }

    /// What is written on a sign.
    fn sign_words(i: &Item, w: f32, z: f32) -> Node {
        let mut words = Vec::new();
        if i.id == id("behind:more") {
            // the door to everything that has no sign here
            return press(i.id, row(vec![head("…").tone(BURNT).centered().wide()])).look("burnt").pad(30.0, 0.0);
        }
        let own = icon(i).map(|n| burnt(n, 32.0)).or_else(|| i.sign.map(|s| sign(s, 30.0).tone(BURNT)));
        let room = w - if own.is_some() { 114.0 } else { 78.0 };
        words.extend(own);
        words.push(label(&short(&i.name, 28.0, room, 2)).lines(2).tone(BURNT).wide());
        let mut n = press(i.id, row(words).gap(12.0)).look("burnt").help(&i.help);
        (n.pad.left, n.pad.right) = (26.0, 44.0 * z);
        (n.key, n.hold, n.first, n.off) = (i.key, i.hold, i.first, i.locked);
        n
    }

    /// The board with the last game.
    fn hanging(&self, i: &Item, w: f32, h: f32) -> Node {
        // as many planks as keep about their own height, no two alike beside each other
        let kind = |n: usize| if n % 2 == 0 { Plate::Row } else { Plate::Bubble };
        let planks = (0..(h / 68.0).round().max(1.0) as usize).map(|n| space().plate(kind(n)).wide().tall()).collect();
        let mut kids = vec![column(planks).gap(0.0).fill()];
        let pic_h = h - 44.0;
        // (the picture is smaller if the name needs the room)
        let need = (wide(&i.name, 44.0) * 1.06).max(Hand::Told.wide(&i.note, 28.0) * 0.55) + 8.0;
        let pic_w = (pic_h * 2.1).min(w * 0.38).min((w - 182.0 - need).max(w * 0.24));
        // (without a picture of the game: there is still something to build)
        let own = || mounted((&*picture(OWN)).into(), false).width(Len::Units(pic_w)).height(Len::Units(pic_h));
        let mut inside = vec![i.pic.map_or_else(own, |p| framed(p, pic_w, pic_h))];
        let words = w - 152.0 - pic_w - 30.0;
        // (the toolkit makes a title smaller, down to 40.) Another kind of letters where that is
        // not enough, or where two lines stand below it
        let below = if i.note.is_empty() { 0 } else { Hand::Told.lines_of(&i.note, 28.0, words).min(2) };
        let large = wide(&i.name, 44.0) * 1.05 <= words && 80.0 + f32::from(below) * 35.0 + 34.0 <= h;
        let mut names = vec![title(&i.name).role(if large { Role::Title } else { Role::Head }).tone(BURNT).lines(1)];
        if !i.note.is_empty() {
            names.push(text(&Hand::Told.short(&i.note, 28.0, words, 2)).tone(BURNT).lines(2));
        }
        inside.push(column(names).gap(2.0).wide());
        kids.push(row(inside).gap(30.0).pad(76.0, 16.0).fill());
        let mut n = press(i.id, stack(kids)).look("burnt").help(&i.help);
        (n.key, n.first, n.off) = (i.key, i.first, i.locked);
        n
    }

    /// The large boards, from `x` on.
    #[allow(clippy::too_many_arguments)]
    fn ways(on: &mut Canvas, ways: &[Item], widths: &[f32], mut x: f32, y: f32, h: f32, gap: f32) {
        for (n, (i, w)) in ways.iter().zip(widths).enumerate() {
            let paint = match i.id {
                x if x == id("campaigns") => "blue",
                x if x == id("free") => "green",
                x if x == id("ranked") => "red",
                _ => ["blue", "green", "red"][n % 3],
            };
            on.board(&format!("painted-{paint}"), x, y, *w, h);
            let name = label(&i.name).role(Role::Head).tone(GILDED).centered().lines(2).wide();
            let mut b = press(i.id, row(vec![name])).look("gilded").pad(18.0, 4.0).help(&i.help);
            (b.key, b.first, b.off) = (i.key, i.first, i.locked);
            on.put(b, x, y, *w, h);
            x += w + gap;
        }
    }

    /// How wide each of the ways is: as their names need.
    fn ways_w(ways: &[Item], room: f32, gap: f32) -> Vec<f32> {
        let need: Vec<f32> = ways.iter().map(|i| wide(&i.name, 44.0) * 1.06 + 96.0).collect();
        let (all, room) = (need.iter().sum::<f32>(), room - gap * (ways.len() as f32 - 1.0));
        let k = (room / all).min(1.25);
        need.iter().map(|w| w * k).collect()
    }

    fn name(&self, on: &mut Canvas, x: f32, y: f32, w: f32, h: f32) {
        // the name of the engine is a work of its own
        if *self.page.title == *"Wusel Engine" && piece("name").is_some() {
            return on.piece_in("name", x, y, w, h);
        }
        on.put(title(&self.page.title).centered().tone(GILDED), x, y, w, h);
    }

    /// Room for everything.
    fn yard(&self, mut t: Things<'a>) -> Node {
        let (w, h) = (self.room.w, self.room.h);
        let mut on = Canvas::new(w, h);
        // art is a little smaller in a low window
        let z = ((h - 400.0) / 680.0).clamp(0.72, 1.0);
        // on a very wide screen everything stays together
        let wide_ = w.min(2060.0);
        let x0 = (w - wide_) / 2.0;
        // (the longest name has room on its sign)
        let longest = t.more.iter().map(|i| wide(&i.name, 28.0) * 1.06 + 130.0).fold(0.0, f32::max);
        let post_w = longest.clamp(440.0, 560.0).min(wide_ * 0.29);
        let right = x0 + wide_ - post_w - 34.0;
        let (p, inner) = (84.0 * z, 20.0);
        let (pl, pr) = (x0 + 50.0 * z, right - 34.0 * z - p);
        let grass = 190.0 * z;
        on.grass(grass);
        // from the lower edge up
        let rows = t.party.as_ref().map_or(0, |c| c.rows());
        let rack_h = match rows {
            0 => 0.0,
            1 => 88.0f32.max(self.room.finger),
            _ => (130.0 * z.max(0.9)).max(self.room.finger),
        };
        let rack_y = h - 12.0 - rack_h;
        let help_h = 44.0;
        let help_y = rack_y - 12.0 - help_h;
        let way_h = (90.0 * z).max(74.0).max(self.room.finger);
        let way_y = help_y - 12.0 - way_h;
        let shelf_y = way_y - 14.0 * z - 70.0 * z;
        let beam_y = 72.0 * z;
        let beam_h = 118.0 * z;
        // the sawyers have room as long as somebody is alone
        if t.party.as_ref().is_none_or(|c| c.party.here.len() < 2) {
            on.piece("saw", right - 330.0 * z - p, h - 190.0 * z, z);
        }
        // people cross the yard behind everything, unless it is full of shields
        if t.party.as_ref().is_none_or(|c| c.party.here.len() < 4) {
            on.piece("fetch", x0 + 180.0, help_y + help_h + 2.0, 1.0);
            on.piece("carry", right - 120.0, help_y + help_h + 12.0, 1.0);
        }
        for x in [pl, pr] {
            on.long("post", x, beam_y + 20.0, h - 34.0 * z - beam_y - 20.0, z);
        }
        on.piece("stones-1", pl - 40.0 * z, h - 62.0 * z, z);
        on.piece("stones-2", pr - 30.0 * z, h - 62.0 * z, z);
        let brace = 170.0 * z / 200.0;
        on.piece("brace", pl + p - 8.0, beam_y + beam_h - 14.0, brace);
        on.piece("brace-left", pr - 200.0 * brace + 8.0, beam_y + beam_h - 14.0, brace);
        // the shelf and what stands on it
        on.long("shelf", pl - 24.0, shelf_y, pr + p + 24.0 - (pl - 24.0), z);
        on.piece("shoe-shelf", pl - 26.0, shelf_y, z);
        on.piece("shoe-shelf", pr + p + 26.0 - 28.0 * z, shelf_y, z);
        let (from, to) = (pl + p + inner, pr - inner);
        let widths = Self::ways_w(&t.ways, to - from + 2.0 * p * 0.7, 26.0);
        let total = widths.iter().sum::<f32>() + 26.0 * (widths.len() as f32 - 1.0);
        let mut x = (from + to - total) / 2.0;
        // what hangs in the middle
        let top = beam_y + beam_h + 34.0 * z;
        let hang_h = if t.going.is_some() { (h * 0.182).clamp(140.0, 200.0) } else { 0.0 };
        let sky = shelf_y + 14.0 * z - (top + hang_h + if hang_h > 0.0 { 18.0 } else { 0.0 });
        let toy_z = (sky / 272.0).min((to - from - 30.0) / 1040.0).min(1.05);
        for (n, i) in t.ways.iter().enumerate() {
            let mid = x + widths[n] / 2.0;
            let name = toy(i);
            if let Some(p) = piece(name).filter(|_| toy_z > 0.4) {
                let tx = (mid - p.w * toy_z / 2.0).clamp(from - 10.0, to + 10.0 - p.w * toy_z);
                on.piece(name, tx, shelf_y + 14.0 * z - (p.h - FOOT) * toy_z, toy_z);
            }
            x += widths[n] + 26.0;
        }
        for (cx, link) in [(pl + p * 0.35, "peg"), (pr + p * 0.35, "peg")] {
            on.piece(link, cx, shelf_y + 30.0 * z, z);
        }
        if let Some(i) = &t.going {
            let hw = ((to - from) * 0.78).clamp((to - from - 70.0).clamp(560.0, 700.0), 900.0);
            let hx = (from + to - hw) / 2.0;
            for cx in [hx + 48.0, hx + hw - 48.0] {
                on.long("chain", cx - 13.0, beam_y + beam_h - 40.0, top - (beam_y + beam_h - 40.0) + 8.0, 1.0);
            }
            on.put(self.hanging(i, hw, hang_h), hx, top, hw, hang_h);
            for cx in [hx + 48.0, hx + hw - 48.0] {
                on.piece("strap-top", cx - 17.0, top - 10.0, 0.9);
                on.piece("strap-bottom", cx - 17.0, top + hang_h - 66.0, 0.9);
            }
        }
        // the beam lies before the chains
        on.long("beam", 0.0, beam_y, right, z);
        on.piece("shoe", right + 2.0 - 38.0 * z, beam_y, z);
        for x in [pl, pr] {
            on.piece("post-top", x - 8.0 * z, beam_y - 22.0 * z, z);
            on.piece("peg", x + 24.0 * z, beam_y + 46.0 * z, z);
            on.piece("peg", x + 58.0 * z, beam_y + 74.0 * z, z);
        }
        let name_w = ((pr - pl - p) * 0.62).min(700.0 * z);
        let name_x = (pl + p + pr - name_w) / 2.0;
        self.name(&mut on, name_x, beam_y + 8.0 * z, name_w, beam_h - 14.0 * z);
        // somebody still gilds the last letter, and does not stand before it
        if t.going.is_some() {
            let gz = z * 1.05;
            let gx = name_x + name_w - 26.0 * z;
            on.piece("gild", gx, top + 2.0 - 114.0 * gz, gz);
            on.piece("pot", gx + 92.0 * z, top + 2.0 - 30.0 * z, z);
        }
        on.piece("sit-1", pl + p + 60.0 * z, beam_y - 46.0 * z, z);
        on.piece("sit-2", pr - 160.0 * z, beam_y - 46.0 * z, z);
        // the ways into a game hang below the shelf
        let mut x = (from + to - total) / 2.0;
        for n in 0..t.ways.len() {
            for cx in [x + 34.0, x + widths[n] - 34.0 - 26.0] {
                on.long("chain", cx, shelf_y + 56.0 * z, way_y - shelf_y - 56.0 * z + 10.0, 0.8);
            }
            x += widths[n] + 26.0;
        }
        Self::ways(&mut on, &t.ways, &widths, (from + to - total) / 2.0, way_y, way_h, 26.0);
        // what it is about: a plank as long as the longest of these texts
        let told = t.going.iter().chain(&t.ways).chain(&t.news).chain(&t.more).map(|i| Hand::Told.wide(&i.help, 28.0)).fold(0.0, f32::max);
        let most = to - from + p * 1.2;
        let help_w = (told * 1.08 + 80.0).clamp(620.0f32.min(most), most);
        on.put(row(vec![explain(1).wide()]).plate(Plate::Bubble).pad(4.0, -4.0), (from + to - help_w) / 2.0, help_y, help_w, help_h);
        if let Some(crowd) = &t.party {
            // (beside the foot of the post, not before it)
            let x = pl + p + 12.0;
            let w = right - 30.0 - x;
            on.put(crowd.rack(w, rack_h), x, rack_y, w, rack_h);
        }
        self.signpost(&mut on, &mut t, x0 + wide_ - post_w - 6.0, post_w, h, z);
        on.done()
    }

    /// Everything else, and at its foot the luggage of those from afar.
    fn signpost(&self, on: &mut Canvas, t: &mut Things<'a>, x: f32, w: f32, h: f32, z: f32) {
        let pole = x + w / 2.0;
        // (their place is kept: no sign moves when somebody comes)
        let guests = t.party.take();
        let afar = if guests.is_none() { 0.0 } else { 196.0f32.min(h * 0.2) };
        let foot = h - 40.0 * z;
        on.long("post", pole - 34.0 * z, 40.0, foot - 40.0, 0.8 * z);
        on.piece("cap", pole - 34.0 * z, 4.0, 0.9 * z);
        on.piece("stones-1", pole - 70.0 * z, h - 60.0 * z, z);
        let mut y = 58.0;
        // (a long name takes two lines, and they need their height)
        let long = t.more.iter().any(|i| wide(&i.name, 28.0) * 1.05 > w - 16.0 - 114.0);
        let sign_h = (58.0 * z).max(if long { 74.0 } else { 50.0 }).max(self.room.finger);
        if let Some(n) = &t.news {
            let mut line: Vec<Node> = n.sign.map(|s| sign(s, 26.0).tone(Tone::Good)).into_iter().collect();
            line.push(note(&Hand::Told.short(&n.name, 26.0, w - 152.0, 1)).tone(BURNT).wide());
            let mut b = press(n.id, row(line).gap(10.0)).plate(Plate::Bubble).pad(2.0, -4.0).help(&n.help);
            (b.first, b.off) = (n.first, n.locked);
            let nh = 48.0f32.max(self.room.finger);
            on.put(b, x + 24.0, y, w - 48.0, nh);
            on.piece("dove", x + 40.0, y - 34.0, 1.0);
            y += nh + 12.0;
        }
        let end = h - if afar > 0.0 { afar + 20.0 } else { 70.0 * z };
        let step = (sign_h + 5.0).max(((end - y) / t.more.len().max(1) as f32).min(sign_h + 14.0));
        Self::choose_signs(&mut t.more, ((end - y) / step) as usize);
        // what belongs together stands together, if there is room for that
        let (n, groups) = (t.more.len().max(1) as f32, t.more.windows(2).filter(|w| tip(&w[0]) != tip(&w[1])).count() as f32);
        let step = step.min((end - y - groups * 26.0) / n).max(sign_h + 5.0);
        let apart = if groups > 0.0 { ((end - y - n * step) / groups).clamp(0.0, 26.0) } else { 0.0 };
        Self::signs(on, &t.more, pole, y, (sign_h, step, apart), w - 16.0);
        match guests {
            Some(p) if !p.party.afar.is_empty() => p.trunks(on, x + 4.0, h - afar - 8.0, w - 8.0, afar),
            Some(_) => {
                let z = afar / 196.0;
                on.piece("pile", pole - 190.0 * z, h - 146.0 * z, z);
                on.piece("logs", pole + 34.0 * z, h - 112.0 * z, 0.9 * z);
            }
            None => {}
        }
    }

    /// A phone, or a small window: less art, and boards for thumbs.
    fn porch(&self, mut t: Things<'a>) -> Node {
        let (w, h) = (self.room.w, self.room.h);
        let mut on = Canvas::new(w, h);
        let f = self.room.finger.max(72.0);
        let col = (w * 0.31).clamp(360.0, 560.0);
        let right = w - col - 26.0;
        let grass = 120.0;
        on.grass(grass);
        let (beam_y, beam_h) = (0.0, 100.0f32.min(h * 0.13));
        let bz = beam_h / 118.0;
        let p = 70.0;
        for x in [16.0, right - p - 10.0] {
            on.long("post", x, 40.0, h - 60.0, p / 84.0);
        }
        // from the lower edge up
        let way_h = (h * 0.165).clamp(f, 140.0);
        // (the shadow of a board needs its place as well, or the board moves up)
        let way_y = h - (way_h * 0.18 + 2.0) - way_h;
        let shelf_y = way_y - 62.0;
        let top = beam_y + beam_h + 22.0;
        let hang_h = if t.going.is_some() { ((shelf_y - top) * 0.56).clamp(130.0, 270.0) } else { 0.0 };
        on.long("shelf", 0.0, shelf_y, right, 0.72);
        on.piece("shoe-shelf", right + 2.0 - 28.0 * 0.72, shelf_y, 0.72);
        let (from, to) = (16.0 + p + 14.0, right - p - 24.0);
        let widths = Self::ways_w(&t.ways, right - 40.0, 16.0);
        let total = widths.iter().sum::<f32>() + 16.0 * (widths.len() as f32 - 1.0);
        let sky = shelf_y + 18.0 - (top + hang_h + 10.0);
        let toy_z = (sky / 272.0).min((to - from - 20.0) / 1040.0).min(1.0);
        let mut x = (right - total) / 2.0;
        for (n, i) in t.ways.iter().enumerate() {
            let mid = x + widths[n] / 2.0;
            let name = toy(i);
            if let Some(p) = piece(name).filter(|_| toy_z > 0.32) {
                on.piece(name, (mid - p.w * toy_z / 2.0).clamp(from, to - p.w * toy_z), shelf_y + 14.0 * 0.72 - (p.h - FOOT) * toy_z, toy_z);
            }
            x += widths[n] + 16.0;
        }
        if let Some(i) = &t.going {
            let hw = (to - from).min(1120.0);
            let hx = (from + to - hw) / 2.0;
            for cx in [hx + 48.0, hx + hw - 48.0] {
                on.long("chain", cx - 13.0, beam_y + beam_h - 30.0, top - (beam_y + beam_h - 30.0) + 8.0, 1.0);
            }
            on.put(self.hanging(i, hw, hang_h), hx, top, hw, hang_h);
            for cx in [hx + 48.0, hx + hw - 48.0] {
                on.piece("strap-top", cx - 17.0, top - 10.0, 0.9);
                on.piece("strap-bottom", cx - 17.0, top + hang_h - 66.0, 0.9);
            }
        }
        on.long("beam", 0.0, beam_y, right, bz);
        on.piece("shoe", right + 2.0 - 38.0 * bz, beam_y, bz);
        self.name(&mut on, right * 0.18, beam_y + 6.0, right * 0.64, beam_h - 10.0);
        Self::ways(&mut on, &t.ways, &widths, (right - total) / 2.0, way_y, way_h, 16.0);
        // the signpost
        let x = w - col - 6.0;
        let pole = x + col / 2.0;
        on.long("post", pole - 34.0, 30.0, h - 50.0, 0.8);
        let mut y = 6.0;
        if let Some(p) = &t.party {
            let ph = (f + 8.0).min(118.0);
            on.put(p.board(col, ph), x, y, col, ph);
            y += ph + 10.0;
        }
        t.more.splice(0..0, t.news.take());
        let sign_h = f.min(116.0);
        let end = h - sign_h * 0.27 - 1.0;
        let most = ((end - y + 6.0) / (sign_h + 6.0)) as usize;
        Self::choose_signs(&mut t.more, most);
        let step = ((end - y) / t.more.len().max(1) as f32).clamp(sign_h + 5.0, sign_h + 24.0);
        Self::signs(&mut on, &t.more, pole, y, (sign_h, step, 0.0), col);
        on.done()
    }
}

/// A picture in its frame of dark wood.
fn framed(pic: wusel_ui::draw::Pic, w: f32, h: f32) -> Node {
    mounted(pic, true).width(Len::Units(w)).height(Len::Units(h))
}
