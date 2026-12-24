// SPDX-License-Identifier: GPL-3.0-or-later

//! The start page: a gate with the last match in its arch, a hall with three
//! reliefs beside it, courses of stones below. On its roof the masons lift the
//! news, and the cloths of everybody who is there hang on their poles.
//!
//! Places are given as on a drawing of 1920 x 1080 units (as in
//! `art/menu/stone/`); [`Plan`] says where that is on the screen.

use super::{usual::*, *};

type Box4 = (f32, f32, f32, f32);

/// Where a building stands: a point of the drawing is at `x + s * px`.
#[derive(Clone, Copy)]
struct Plan {
    x: f32,
    y: f32,
    s: f32,
}

impl Plan {
    /// From corner to corner.
    fn of(&self, x0: f32, y0: f32, x1: f32, y1: f32) -> Box4 {
        (self.x + x0 * self.s, self.y + y0 * self.s, (x1 - x0) * self.s, (y1 - y0) * self.s)
    }
}

/// On the drawing: the pictures of gate and hall.
const GATE: Box4 = (18.0, 18.0, 636.0, 792.0);
const HALL: Box4 = (606.0, 214.0, 1920.0, 772.0);
/// The roof somebody can stand on, and where the courses begin.
const ROOF: f32 = 234.0;
const BASE: f32 = 766.0;
/// Between two stones.
const JOINT: f32 = 4.0;
/// Letters on the small stones, and on the large ones.
const SMALL: f32 = 31.0;
const LARGE: f32 = 41.0;

/// What is where.
struct Parts<'a> {
    gate: &'a Item,
    /// With the name of its relief.
    bays: Vec<(&'a Item, &'static str)>,
    big: Vec<&'a Item>,
    few: Vec<&'a Item>,
    news: Option<&'a Item>,
    people: Option<&'a Items>,
    /// Where all of `few` can be opened.
    more: Option<&'a Part>,
}

impl Build<'_> {
    pub(super) fn start(&self) -> Option<Node> {
        if self.small() || self.tiny() {
            return None;
        }
        let parts = self.sorted()?;
        if self.low() { self.camp(&parts) } else { self.works(&parts) }
    }

    fn sorted(&self) -> Option<Parts<'_>> {
        let mut main: Vec<&Item> = Vec::new();
        let mut small: Vec<&Item> = Vec::new();
        let (mut news, mut people, mut more) = (None, None, None);
        for p in &self.page.parts {
            match &p.body {
                Body::Explain(_) => {}
                Body::Items(l) if p.slot == "people" => people = Some(l),
                Body::Items(l) if p.slot == "news" && l.items.len() == 1 => news = l.items.first(),
                Body::Items(l) => {
                    for i in l.items.iter() {
                        if i.rank == Rank::Small {
                            more = Some(p);
                            small.push(i);
                        } else {
                            main.push(i);
                        }
                    }
                }
                _ => return None,
            }
        }
        let take = |main: &mut Vec<_>, name: &str| {
            let at = main.iter().position(|i: &&Item| i.id == id(name))?;
            Some(main.remove(at))
        };
        // the way back into the last match, or whatever has to be done first;
        // without either the arch shows the land
        let gate = ["files", "continue", "free", "campaigns"].iter().find_map(|n| take(&mut main, n))?;
        let mut bays = Vec::new();
        for (name, relief) in [("campaigns", "campaigns"), ("free", "free"), ("ranked", "ranked"), ("online", "ranked"), ("editor", "free"), ("library", "free"), ("saves", "campaigns")] {
            if bays.len() < 3 && !bays.iter().any(|b: &(&Item, &str)| b.1 == relief) {
                bays.extend(take(&mut main, name).or_else(|| take(&mut small, name)).map(|i| (i, relief)));
            }
        }
        if bays.len() < 3 {
            return None;
        }
        // in the order of the hall
        bays.sort_by_key(|b| crate::chisel::BAYS.iter().position(|n| *n == b.1));
        let mut big = main;
        for name in ["online", "saves", "options", "quit"] {
            big.extend(take(&mut small, name));
        }
        while big.len() < 3 && !small.is_empty() {
            big.push(small.remove(0));
        }
        Some(Parts { gate, bays, big, few: small, news, people, more })
    }

    // ---- the building in a window ----

    fn works(&self, p: &Parts) -> Option<Node> {
        let (w, h) = (self.w, self.h);
        let foot_least = if self.explains() { 84.0 } else { 60.0 };
        // as wide as the window, unless the courses need that height
        let mut s = (w / 1920.0).min(1.25);
        let fit = loop {
            let left = h - BASE * s - foot_least - 6.0;
            let wide = 1886.0 * s.max(w.min(2100.0) / 1920.0);
            if let Some(c) = self.courses(p, wide, left) {
                break (c, left, wide);
            }
            s -= 0.02;
            if s < 0.6 {
                return None;
            }
        };
        let ((courses, high), left, wide) = fit;
        // what is left: land above, then a higher plinth
        let mut spare = left - high;
        let sky = (spare * 0.72).min(170.0);
        spare -= sky;
        let foot = foot_least + spare.min(60.0);
        let sky = h - foot - high - 6.0 - BASE * s;
        let g = Plan { x: (w - 1936.0 * s) / 2.0, y: sky, s };
        let all = (w, h);
        let mut kids = self.reads(&["gate", "hall", "painted", "things", "crew", "room"]);
        kids.push(at(piece("foot"), (0.0, h - foot, w, foot), all));
        kids.extend(self.building(p, g, g, all, None));
        // the stones
        let top = g.y + BASE * s;
        kids.push(at(courses, ((w - wide) / 2.0, top, wide, high), all));
        kids.extend(self.grass(&[(top + high + 3.0, 7)], ((w - wide) / 2.0, wide), all));
        let line = g.of(640.0, 0.0, 1890.0, ROOF);
        kids.extend(self.roof(p, (line.0, 0.0, line.2, line.1 + line.3), s, all));
        // the plinth
        kids.push(at(at_walk(foot), (0.0, h - foot, w, foot), all));
        if self.explains() {
            let lines = if foot > 104.0 { 2 } else { 1 };
            let bw = (w * 0.5).clamp(760.0, 1040.0);
            let bh = foot.min(96.0) - 12.0;
            let mut plate = row(vec![explain(lines).wide()]).plate(Plate::Bubble).align(Align::Center, Align::Center);
            plate.pad = Sides::of(0.0, -12.0);
            kids.push(at(plate, ((w - bw) / 2.0, h - foot + (foot - bh) / 2.0, bw, bh), all));
        }
        Some(stack(kids).fill().plate(Plate::Page).bleed())
    }

    /// Gate and hall. `plates`: the names below the reliefs as large plates
    /// of this height, for a hall that ends below its reliefs.
    fn building(&self, p: &Parts, g: Plan, hall: Plan, all: (f32, f32), plates: Option<f32>) -> Vec<Node> {
        let mut kids = Vec::new();
        let end = if plates.is_some() { 652.0 } else { HALL.3 };
        kids.push(at(piece("hall"), hall.of(HALL.0, HALL.1, HALL.2, end), all));
        // the saved match, seen through the arch
        if let Some(pic) = p.gate.pic {
            kids.push(at(picture(pic, 1.0, 1.0).fill(), g.of(156.0, 252.0, 516.0, 662.0), all));
        }
        let name = format!("{}.gate", self.skin.folk.name);
        kids.push(at(picture(&*name, 1.0, 1.0).fill(), g.of(GATE.0, GATE.1, GATE.2, GATE.3), all));
        let title = title(&self.page.title).centered().tone(Tone::Is(GOLD));
        kids.push(at(column(vec![title]).align(Align::Stretch, Align::Center), g.of(112.0, 86.0, 560.0, 162.0), all));
        // the gate itself: arch and plate are one thing
        let a = g.of(62.0, 240.0, 612.0, 772.0);
        let plate = (a.0, g.y + 652.0 * g.s, a.2, 116.0 * g.s);
        let mut words = vec![label(&p.gate.name).role(Role::Head).centered().tone(Tone::Ink)];
        if !p.gate.note.is_empty() {
            words.push(note(&p.gate.note).centered().tone(Tone::Note));
        }
        let words = column(words).gap(0.0).align(Align::Stretch, Align::Center).fill().pad(26.0 * g.s, 0.0);
        let tablet = stack(vec![piece("board"), words]).width(Len::Fill(1.0)).height(Len::Units(plate.3)).anchor(0.0, 1.0);
        kids.push(at(painted(p.gate, stack(vec![tablet]).fill()), (a.0, a.1, a.2, plate.1 + plate.3 - a.1), all));
        // the reliefs
        for (n, (i, relief)) in p.bays.iter().enumerate() {
            let x = 686.0 + 395.4 * n as f32;
            let r = hall.of(x - 6.0, 350.0, x + 345.3, 656.0);
            let t = match plates {
                None => hall.of(x - 1.0, 658.0, x + 340.0, 752.0),
                // from the middle of one pillar to that of the next
                Some(high) => {
                    let f = hall.of(x - 28.0, 652.0, x + 367.0, 652.0);
                    (f.0 + 2.0, f.1 - 2.0, f.2 - 4.0, high)
                }
            };
            let of = (r.0.min(t.0), r.1, r.2.max(t.2), t.1 + t.3 - r.1);
            let within = |b: Box4| (b.0 - of.0, b.1 - of.1, b.2, b.3);
            let size = (of.2, of.3);
            let name = column(vec![label(&i.name).role(Role::Head).lines(if t.3 > 92.0 { 2 } else { 1 }).centered()]).align(Align::Stretch, Align::Center).fill().pad(18.0 * hall.s, 0.0);
            let inside = stack(vec![at(piece(&format!("bay.{relief}")), within(r), size), at(stack(vec![piece("board"), name]), within(t), size)]).fill();
            kids.push(at(painted(i, inside), of, all));
        }
        kids
    }

    /// The stones below the building, in this room; and how high they are.
    /// Nothing if that cannot be.
    fn courses(&self, p: &Parts, wide: f32, most: f32) -> Option<(Node, f32)> {
        let floor = 66.0f32.max(self.finger);
        let mut few: Vec<Stone> = p.few.iter().map(|i| Stone::of(i, SMALL)).collect();
        let big: Vec<Stone> = p.big.iter().map(|i| Stone::of(i, LARGE)).collect();
        for rows in 1..=3usize {
            // all in as few courses as possible; the last ones behind one stone,
            let found = self.split(&big, &few, wide, rows).or_else(|| {
                // but only if more courses do not fit either
                if floor * (rows + 2) as f32 + JOINT * (rows + 1) as f32 <= most && rows < few.len() {
                    return None;
                }
                let more = p.more?;
                while few.len() > 1 {
                    few.pop();
                    if few.last().is_some_and(|s| s.more.is_some()) {
                        few.pop();
                    }
                    few.push(Stone { item: None, more: Some(more), need: 130.0, two: 130.0 });
                    if let Some(c) = self.split(&big, &few, wide, rows) {
                        return Some(c);
                    }
                }
                None
            });
            let Some(found) = found else { continue };
            let two = |c: &[(Stone, f32)]| c.iter().any(|(s, w)| s.need > *w);
            let least: Vec<f32> = found.iter().enumerate().map(|(n, c)| floor + if two(c) { if n == 0 { 26.0 } else { 14.0 } } else { 0.0 }).collect();
            let sum: f32 = least.iter().sum::<f32>() + JOINT * (found.len() - 1) as f32;
            if sum > most {
                continue;
            }
            // what is left over makes them higher, the first course most
            let spare = (most - sum).min(38.0 + 12.0 * (found.len() - 1) as f32);
            let share = spare / (found.len() as f32 + 1.4);
            let mut y = 0.0;
            let mut lines = Vec::new();
            for (n, c) in found.into_iter().enumerate() {
                let high = least[n] + share * if n == 0 { 2.4 } else { 1.0 };
                let size = if n == 0 { Role::Head } else { Role::Label };
                let kids = c.into_iter().map(|(s, w)| self.block(&s, size).width(Len::Units(w)).height(Len::Units(high))).collect();
                lines.push(row(kids).gap(JOINT));
                y += high + if n > 0 { JOINT } else { 0.0 };
            }
            return Some((column(lines).gap(JOINT), y));
        }
        None
    }

    /// The large stones, then the others in so many courses.
    fn split<'a>(&self, big: &[Stone<'a>], few: &[Stone<'a>], wide: f32, rows: usize) -> Option<Vec<Vec<(Stone<'a>, f32)>>> {
        let mut all = vec![self.course(big, wide, 0)?];
        let per = few.len().div_ceil(rows);
        for (n, c) in few.chunks(per.max(1)).enumerate() {
            all.push(self.course(c, wide, n + 1)?);
        }
        Some(all)
    }

    /// How wide the stones of one course are, so that every name fits.
    fn course<'a>(&self, stones: &[Stone<'a>], wide: f32, n: usize) -> Option<Vec<(Stone<'a>, f32)>> {
        if stones.is_empty() {
            return Some(Vec::new());
        }
        let room = wide - JOINT * (stones.len() - 1) as f32 - 1.0;
        let need = |two: bool| -> Vec<f32> { stones.iter().map(|s| self.needs(s, two)).collect() };
        let one = need(false);
        let sum: f32 = one.iter().sum();
        let least = if sum <= room { one } else { need(true) };
        let sum: f32 = least.iter().sum();
        if sum > room {
            return None;
        }
        // no two of them alike, as masons find them
        const UNEVEN: [f32; 5] = [1.35, 0.8, 1.2, 0.7, 1.0];
        let shares: f32 = (0..stones.len()).map(|k| UNEVEN[(k + n) % 5]).sum();
        Some(stones.iter().zip(least).enumerate().map(|(k, (s, w))| (Stone { need: self.needs(s, false), ..*s }, w + (room - sum) * UNEVEN[(k + n) % 5] / shares)).collect())
    }

    /// Units a stone needs for its name, on one line or two.
    fn needs(&self, s: &Stone, two: bool) -> f32 {
        let Some(i) = s.item else { return s.need };
        let size = s.two;
        let whole = self.skin.wide(&i.name) * size;
        let word = i.name.split([' ', '\u{ad}']).map(|w| self.skin.wide(w)).fold(0.0, f32::max) * size;
        let signs = if mark_of(i).is_some() { size * 1.5 } else { 0.0 } + if i.key.is_some() { 60.0 } else { 0.0 };
        if two { whole.min(word.max(whole * 0.62)) } else { whole }.max(60.0) + signs + 52.0
    }

    /// A stone with a sign and a name in its middle.
    fn block(&self, s: &Stone, role: Role) -> Node {
        let Some(i) = s.item else {
            return s.more.map_or_else(space, |p| opens_all(&[p]).unwrap_or_else(space));
        };
        let size = if role == Role::Head { 38.0 } else { 30.0 };
        let mut kids: Vec<Node> = mark_of(i).map(|m| m.node(size)).into_iter().collect();
        kids.push(label(&i.name).role(role).lines(2));
        let inside = row(kids).gap(size * 0.42).align(Align::Center, Align::Center);
        let mut n = press(i.id, inside).plate(Plate::Button);
        n.pad = Sides::of(-6.0, -8.0);
        (n.key, n.hold, n.first, n.off) = (i.key, i.hold, i.first, i.locked);
        n.help(help_of(i))
    }

    /// Tufts along these lines, each with so many.
    fn grass(&self, lines: &[(f32, usize)], (x, w): (f32, f32), all: (f32, f32)) -> Vec<Node> {
        let mut kids = Vec::new();
        for (y, many) in lines {
            for n in 0..*many {
                // somewhere, but always there
                let t = (n as f32 + 0.5 + 0.36 * ((n * 7 + 3) as f32 * 1.7).sin()) / *many as f32;
                kids.push(at(piece(&format!("tuft.{}", n % 4)), (x + w * t - 38.0, y - 36.0, 76.0, 36.0), all));
            }
        }
        kids
    }

    // ---- on the roof ----

    /// Who is there, at the right; the news on the crane beside them.
    /// `area`: from the upper edge of the window to the roof.
    fn roof(&self, p: &Parts, area: Box4, s: f32, all: (f32, f32)) -> Vec<Node> {
        let (x, y, w, h) = area;
        let mut kids = Vec::new();
        let least = if p.news.is_some() { 236.0 } else { 0.0 };
        let mut left = w;
        if let Some(l) = p.people.filter(|l| !l.items.is_empty()) {
            let (crowd, wide) = self.crowd(l, w - least, h - 4.0);
            left -= wide + 18.0;
            kids.push(at(crowd, (x + w - wide, y + 4.0, wide, h - 4.0), all));
        }
        let man = (118.0 * s.max(0.86), 133.0 * s.max(0.86));
        let foot = y + h + 6.0 * s;
        let Some(i) = p.news else {
            // nothing new: somebody is on the way all the same
            if left > 380.0 {
                kids.push(at(piece("back"), (x + left * 0.5, foot - man.1, man.0, man.1), all));
                kids.push(at(piece("work"), (x + left * 0.16, foot - man.1, man.0, man.1), all));
            }
            return kids;
        };
        let words = self.skin.wide(&i.name) * SMALL;
        let whole = (words + 96.0).max(310.0 * s);
        // the crane and the stone it lifts, as on the drawing
        let k = (whole / 310.0).min((h - 6.0) / 236.0).min(1.15);
        let (stone, lines, high) = if 512.0 * k.max(0.7) + 60.0 <= left && whole <= 330.0 * k.max(0.7) + 60.0 {
            (whole, 1, 74.0f32.max(self.finger))
        } else {
            let word = i.name.split(' ').map(|w| self.skin.wide(w)).fold(0.0, f32::max) * SMALL;
            ((words * 0.6).max(word) + 84.0, 2, 96.0f32.max(self.finger))
        };
        let stone = stone.min(left - 8.0);
        let k = if lines == 1 { k.max(0.7) } else { 0.62f32.min((h - 6.0) / 236.0) };
        let right = x + left - 6.0;
        let hook = right - stone / 2.0;
        // its hook is at 408, 100 of 512 x 236
        let crane = (hook - 357.0 * k, foot - 236.0 * k, 512.0 * k, 236.0 * k);
        if crane.0 >= x - 20.0 {
            kids.push(at(piece("crane"), crane, all));
        }
        let top = (crane.1 + 118.0 * k).min(foot - high - 8.0).max(y + 4.0);
        let text = label(&i.name).centered().lines(lines).tone(Tone::Ink);
        let text = column(vec![text]).align(Align::Stretch, Align::Center).fill().pad(42.0, 6.0);
        kids.push(at(painted(i, stack(vec![piece("laid"), text]).fill()), (right - stone, top, stone, high), all));
        // whoever turns it, if there is room beside it
        let from = crane.0 + 30.0 * k;
        if from - man.0 * 0.7 > x {
            kids.push(at(piece("work"), (from - man.0 * 0.62, foot - man.1, man.0, man.1), all));
        }
        if from - man.0 * 2.0 > x {
            kids.push(at(piece("chief"), (from - man.0 * 2.0, foot - man.1, man.0, man.1), all));
        }
        kids
    }

    /// Everybody at this screen, in at most this much room; and how wide that
    /// is. One to four with their whole names, up to twelve in two rows, one
    /// cloth for all where there is no room.
    fn crowd(&self, l: &Items, most: f32, h: f32) -> (Node, f32) {
        let here: Vec<&Item> = l.items.iter().filter(|i| !i.badge.is_empty()).collect();
        let add = l.items.iter().find(|i| i.badge.is_empty());
        let gap = 16.0;
        if here.len() <= 4 {
            let high = (h - 30.0).min(116.0);
            let name = |i: &Item| self.skin.wide(&i.name) * 29.0;
            let wide = |i: &Item| (name(i) + 34.0).max(high * 1.4);
            let two = |i: &Item| {
                let word = i.name.split(' ').map(|w| self.skin.wide(w)).fold(0.0, f32::max) * 29.0;
                (word.max(name(i) * 0.56) + 40.0).max(high * 1.3)
            };
            let sum = here.iter().map(|i| wide(i) + gap).sum::<f32>() + add.map_or(0.0, |i| two(i) + gap);
            if high >= 84.0 && sum <= most {
                let mut kids: Vec<Node> = here.iter().map(|i| self.banner(i, (wide(i), high), h)).collect();
                kids.extend(add.map(|i| self.linen(i, (two(i), high), h)));
                return (row(kids).gap(gap).align(Align::Stretch, Align::End), sum);
            }
        }
        // two rows of six
        let (cw, ch) = (98.0, 82.0);
        let pitch = (cw + 8.0, ch + 16.0);
        if h >= 2.0 * pitch.1 + 6.0 && 6.0 * pitch.0 <= most && here.len() <= 12 {
            let all = (6.0 * pitch.0, h);
            let mut kids = Vec::new();
            let top = (h - 2.0 * pitch.1 - 14.0).max(4.0);
            let spot = |n: usize| ((n % 6) as f32 * pitch.0 + 4.0, top + (n / 6) as f32 * pitch.1);
            for n in 0..6 {
                kids.push(at(piece("pole"), (spot(n).0 + cw / 2.0 - 8.0, top, 16.0, h - top), all));
            }
            for n in 0..12 {
                let (x, y) = spot(n);
                kids.push(at(self.small_cloth(here.get(n).copied(), n, (cw, ch)), (x, y, cw, ch), all));
            }
            let help = here.first().map_or("", |i| &i.help);
            let open = add.or(here.first().copied());
            let node = press(open.map_or(Id::NONE, |i| i.id), stack(kids).fill()).plate(Plate::Page).help(help);
            return (node, all.0);
        }
        // one cloth for all of them
        let wide = most.min(360.0);
        (self.one_cloth(&here, add, (wide, h)), wide)
    }

    /// One cloth for everybody: who came first, how many there are, and that
    /// more can join.
    fn one_cloth(&self, here: &[&Item], add: Option<&Item>, (w, h): (f32, f32)) -> Node {
        let high = (h - 8.0).min(140.0).max(100.0);
        let strip = high * 60.0 / 146.0;
        let all = (w, h);
        let first = here.first();
        let seat = first.map_or(0, |i| seat_of(i));
        let (paint, ink) = self.paint(seat);
        let mut words = vec![label(first.map_or("", |i| &i.name)).role(Role::Head).tone(Tone::Is(ink))];
        if here.len() > 1 {
            words.push(label(&format!("+{}", here.len() - 1)).role(Role::Head).tone(Tone::Is(ink)).width(Len::Units(66.0)));
        }
        let words = row(words).gap(12.0).align(Align::Center, Align::Center).fill().pad(18.0, 4.0);
        let below = add.map_or("", |i| &i.name);
        let below = row(vec![Mark::Own("people").node(26.0), label(below)]).gap(10.0).align(Align::Center, Align::Center).fill().pad(12.0, 0.0);
        let y = h - high - 4.0;
        let kids = vec![
            at(piece("pole"), (6.0, y - 4.0, 18.0, h - y + 4.0), all),
            at(piece("pole"), (w - 24.0, y - 4.0, 18.0, h - y + 4.0), all),
            at(tinted(piece("cloth.wide"), paint), (0.0, y, w, high - strip + 6.0), all),
            at(piece("hang.wide"), (0.0, y, w, high), all),
            at(words, (0.0, y + 4.0, w, high - strip - 4.0), all),
            at(below, (0.0, y + high - strip, w, strip), all),
        ];
        let open = add.or(first.copied());
        press(open.map_or(Id::NONE, |i| i.id), stack(kids).fill()).plate(Plate::Page).help(first.map_or("", |i| &i.help))
    }

    /// The colour of a person, and letters on it.
    fn paint(&self, seat: usize) -> (Color, Color) {
        let t = &self.skin.theme;
        let n = seat % t.seats.len();
        (t.seats[n], if t.seat_inks[n] == WHITE { WHITE } else { DARK })
    }

    /// A cloth in somebody's colour, with number, device and the whole name.
    fn banner(&self, i: &Item, (w, high): (f32, f32), h: f32) -> Node {
        let y = (h - high - 34.0).max(4.0);
        let all = (w, h);
        let mut kids = vec![at(piece("pole"), (w / 2.0 - 9.0, y - 6.0, 18.0, h - y + 6.0), all)];
        kids.extend(self.cloth(Some(i), seat_of(i), (w, high)).into_iter().map(|(n, b)| at(n, (b.0, b.1 + y, b.2, b.3), all)));
        painted(i, stack(kids).fill()).width(Len::Units(w)).tall()
    }

    /// The parts of such a cloth and their places.
    fn cloth(&self, i: Option<&Item>, seat: usize, (w, high): (f32, f32)) -> Vec<(Node, Box4)> {
        let strip = (high * 38.0 / 92.0).max(32.0);
        let (paint, ink) = self.paint(seat);
        let mut kids = vec![(tinted(piece("cloth"), paint), (0.0, 0.0, w, high - strip + 5.0)), (piece("hang.name"), (0.0, 0.0, w, high))];
        let size = (high * 0.32).clamp(26.0, 38.0);
        let mut words = vec![label(&(seat + 1).to_string()).role(if high > 100.0 { Role::Head } else { Role::Label }).tone(Tone::Is(ink))];
        words.extend(i.and_then(|i| i.sign).map(|s| sign_of(s).node(size).tone(Tone::Is(ink))));
        kids.push((row(words).gap(size * 0.4).align(Align::Center, Align::Center), (0.0, 5.0, w, high - strip - 5.0)));
        if let Some(i) = i {
            kids.push((column(vec![label(&i.name).centered().role(if high > 100.0 { Role::Label } else { Role::Note })]).align(Align::Stretch, Align::Center).pad(4.0, 0.0), (0.0, high - strip, w, strip)));
        }
        kids
    }

    /// One of twelve: with a name only where that fits, bare if nobody is there.
    fn small_cloth(&self, i: Option<&Item>, seat: usize, (w, h): (f32, f32)) -> Node {
        let Some(i) = i else {
            let mut cloth = sized("linen", w, h - 10.0).anchor(0.5, 0.0);
            cloth.off = true;
            let number = note(&(seat + 1).to_string()).centered().tone(Tone::Note).width(Len::Units(w)).anchor(0.5, 0.45);
            return stack(vec![cloth, number]);
        };
        if self.skin.wide(&i.name) * 24.0 > w - 10.0 {
            let (paint, ink) = self.paint(seat_of(i));
            let words = column(vec![label(&(seat_of(i) + 1).to_string()).tone(Tone::Is(ink)), i.sign.map_or_else(space, |s| sign_of(s).node(28.0).tone(Tone::Is(ink)))]).gap(0.0).align(Align::Center, Align::Center);
            return stack(vec![tinted(piece("cloth"), paint), piece("hang"), words.fill()]);
        }
        stack(self.cloth(Some(i), seat_of(i), (w, h)).into_iter().map(|(n, b)| at(n, b, (w, h))).collect())
    }

    /// A cloth without a colour: there is room for one more.
    fn linen(&self, i: &Item, (w, high): (f32, f32), h: f32) -> Node {
        let y = (h - high - 34.0).max(4.0);
        let all = (w, h);
        let mut words: Vec<Node> = mark_of(i).map(|m| m.node(30.0)).into_iter().collect();
        words.push(label(&i.name).lines(2).centered());
        let words = column(words).gap(2.0).align(Align::Center, Align::Center).pad(10.0, 4.0);
        let kids = vec![at(piece("pole"), (w / 2.0 - 9.0, y - 6.0, 18.0, h - y + 6.0), all), at(piece("linen"), (0.0, y, w, high), all), at(words, (0.0, y + 4.0, w, high - 8.0), all)];
        painted(i, stack(kids).fill()).width(Len::Units(w)).tall()
    }

    // ---- a phone, and other low windows ----

    /// Gate and hall side by side as large as they can be, the names of the
    /// reliefs below them, one course of stones.
    fn camp(&self, p: &Parts) -> Option<Node> {
        let (w, h) = (self.w, self.h);
        let all = (w, h);
        let foot = 66.0;
        let plate = 88.0f32.max(self.finger);
        let floor = 72.0f32.max(self.finger);
        // room for the news and one cloth above the hall
        let above = 116.0;
        let edge = 20.0;
        let mut s = ((w - 2.0 * edge - 20.0) / 1900.0).min((h - foot - plate - floor - above - 10.0) / 424.0);
        if s < 0.62 {
            return None;
        }
        let gate = (1.06 * s).min((h - foot - 6.0) / 756.0);
        s = s.min((w - 2.0 * edge - 20.0 - 568.0 * gate) / 1290.0);
        let wide = 568.0 * gate + 14.0 + 1290.0 * s;
        let x = (w - wide) / 2.0;
        // from below: the foot, the stones, the plates, the reliefs, the roof
        let hall_x = x + 568.0 * gate + 14.0;
        let mut stones = Vec::new();
        for (n, i) in p.big.iter().enumerate() {
            if n < 3 {
                stones.push(Stone::of(i, LARGE));
            }
        }
        let others = p.big.len().saturating_sub(3) + p.few.len();
        if others > 0 {
            stones.push(Stone { item: None, more: p.more, need: 150.0, two: 150.0 });
        }
        let row_w = 1262.0 * s;
        let course = self.course(&stones, row_w, 0)?;
        let two = course.iter().any(|(s, w)| s.need > *w);
        let high = if two { floor.max(96.0) } else { floor };
        let spare = (h - foot - plate - high - above - 10.0 - 424.0 * s).max(0.0);
        let high = high + (spare * 0.4).min(30.0);
        let plate = plate + (spare * 0.2).min(14.0);
        let stones_y = h - foot - high;
        let hall = Plan { x: hall_x - 620.0 * s, y: stones_y - JOINT - plate + 2.0 - 652.0 * s, s };
        let g = Plan { x: x - 52.0 * gate, y: h - foot + 8.0 - 784.0 * gate, s: gate };
        let mut kids = self.reads(&["gate", "hall", "painted", "things", "crew", "room"]);
        kids.push(at(piece("foot"), (0.0, h - foot, w, foot), all));
        kids.extend(self.building(p, g, hall, all, Some(plate)));
        let blocks = course.iter().map(|(s, w)| self.block(s, Role::Head).width(Len::Units(*w)).height(Len::Units(high))).collect();
        kids.push(at(row(blocks).gap(JOINT), (hall_x, stones_y, row_w, high), all));
        // on the roof
        let roof = hall.y + ROOF * s;
        let area = (hall_x + 16.0, 0.0, row_w - 20.0, roof);
        kids.extend(self.phone_roof(p, area, all));
        kids.push(at(at_walk(foot + 12.0), (0.0, h - foot - 12.0, w, foot + 12.0), all));
        Some(stack(kids).fill().plate(Plate::Page).bleed())
    }

    /// The news as a stone that has arrived, one cloth for everybody.
    fn phone_roof(&self, p: &Parts, (x, y, w, h): Box4, all: (f32, f32)) -> Vec<Node> {
        let mut kids = Vec::new();
        let mut left = w;
        if let Some(l) = p.people.filter(|l| !l.items.is_empty()) {
            let here: Vec<&Item> = l.items.iter().filter(|i| !i.badge.is_empty()).collect();
            let add = l.items.iter().find(|i| i.badge.is_empty());
            let name = |i: &&Item| self.skin.wide(&i.name) * LARGE + 130.0;
            let wide = here.first().map_or(300.0, name).clamp(300.0, 420.0);
            left -= wide + 20.0;
            kids.push(at(self.one_cloth(&here, add, (wide, h - 2.0)), (x + w - wide, y + 2.0, wide, h - 2.0), all));
        }
        let man = (112.0, 126.0);
        if let Some(i) = p.news {
            let words = self.skin.wide(&i.name) * SMALL + 100.0;
            let stone = words.max(300.0).min(left - 10.0);
            let high = (h - 14.0).min(104.0).max(72.0);
            let text = label(&i.name).centered().lines(2).tone(Tone::Ink);
            let text = column(vec![text]).align(Align::Stretch, Align::Center).fill().pad(42.0, 6.0);
            let sx = x + left - stone - ((left - stone) * 0.3).min(60.0);
            kids.push(at(painted(i, stack(vec![piece("laid"), text]).fill()), (sx, y + h - high - 1.0, stone, high), all));
            if sx - man.0 > x - 10.0 {
                kids.push(at(piece("work"), (sx - man.0 + 6.0, y + h + 6.0 - man.1, man.0, man.1), all));
            }
            if sx - 2.0 * man.0 > x - 10.0 {
                kids.push(at(piece("chief"), (sx - 2.0 * man.0 + 10.0, y + h + 6.0 - man.1, man.0, man.1), all));
            }
        } else if left > 300.0 {
            kids.push(at(piece("work"), (x + left * 0.3, y + h + 6.0 - man.1, man.0, man.1), all));
            kids.push(at(piece("back"), (x + left * 0.6, y + h + 6.0 - man.1, man.0, man.1), all));
        }
        kids
    }
}

/// The seat of a person: its number says it.
fn seat_of(i: &Item) -> usize {
    i.badge.parse::<usize>().unwrap_or(1).max(1) - 1
}

/// One stone of a course: something that can be done, or the way to the rest.
#[derive(Clone, Copy)]
struct Stone<'a> {
    item: Option<&'a Item>,
    more: Option<&'a Part>,
    /// Units for all of it on one line, once that is known.
    need: f32,
    /// The size of its letters.
    two: f32,
}

impl<'a> Stone<'a> {
    fn of(item: &'a Item, size: f32) -> Stone<'a> {
        Stone { item: Some(item), more: None, need: 0.0, two: size }
    }
}
