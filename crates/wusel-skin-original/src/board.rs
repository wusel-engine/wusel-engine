// SPDX-License-Identifier: GPL-3.0-or-later

//! What the looks of all games need: pieces by name, and a page on which
//! everything has its place.

use crate::art::{self, Cut};
use wusel_input::{action::Action, draw::Image};
use wusel_menu::{behind, usual};
use wusel_ui::{geom::Dir, node::*, page::*, screen::Room, theme::{Plate, Role, TextLook, Theme}};

/// Pictures by name, each made larger once.
#[derive(Default)]
pub struct Pieces {
    small: Vec<(String, Image)>,
    /// These are large enough.
    large: Vec<(String, Image)>,
    /// So is everything that comes.
    fine: bool,
}

impl Pieces {
    /// `fine`: what is added has two pixels for each one of the game already.
    pub fn new(fine: bool) -> Pieces {
        Pieces { fine, ..Pieces::default() }
    }

    pub fn add(&mut self, name: &str, i: Image) {
        let to = if self.fine { &mut self.large } else { &mut self.small };
        to.push((name.into(), i));
    }

    /// Something whose middle is repeated between its edges: left, top, right, below.
    pub fn add_frame(&mut self, name: &str, i: Image, edges: (u32, u32, u32, u32)) {
        self.large.push((name.into(), art::twice_framed(&i, edges)));
    }

    /// Made for screens of today: it stays as it is.
    pub fn add_large(&mut self, name: &str, i: Image) {
        self.large.push((name.into(), i));
    }

    /// Something with two ends: so many pixels of the game's are the first and the last.
    pub fn add_in_three(&mut self, name: &str, i: &Image, (first, last): (u32, u32)) {
        let k = if self.fine { 2 } else { 1 };
        let (first, last) = (first * k, last * k);
        let part = |x: u32, w: u32| art::crop(i, Cut(x as i32, 0, w, i.h));
        self.add(&format!("{name}-first"), part(0, first));
        self.add(&format!("{name}-mid"), part(first, i.w - first - last));
        self.add(&format!("{name}-last"), part(i.w - last, last));
    }

    /// They are enlarged on a few processors: somebody waits.
    pub fn done(self) -> Vec<(String, Image)> {
        let next = std::sync::atomic::AtomicUsize::new(0);
        let all = &self.small;
        let some = || {
            let mut out = Vec::new();
            while let Some((name, i)) = all.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                out.push((name.clone(), art::twice(i)));
            }
            out
        };
        std::thread::scope(|s| {
            let others: Vec<_> = (0..3).map(|_| s.spawn(some)).collect();
            let mut out = self.large;
            out.extend(some());
            out.extend(others.into_iter().filter_map(|t| t.join().ok()).flatten());
            out
        })
    }
}

/// A page: ornaments lie below, what can be read or pressed above them. All places are in units
/// from the upper left corner of the area nothing cuts off.
pub struct Stage {
    pub w: f32,
    pub h: f32,
    kids: Vec<Node>,
}

impl Stage {
    pub fn new(room: &Room) -> Stage {
        Stage { w: room.w, h: room.h, kids: Vec::new() }
    }

    /// It may stick out, and go on behind the camera of a phone.
    pub fn ornament(&mut self, n: Node, x: f32, y: f32, w: f32, h: f32) {
        self.kids.push(n.width(Len::Units(w)).height(Len::Units(h)).hangs((0.0, 0.0), (0.0, 0.0), (x, y)));
    }

    pub fn piece(&mut self, name: &str, x: f32, y: f32, w: f32, h: f32) {
        self.ornament(picture(id(name), w, h), x, y, w, h);
    }

    /// It stays where everybody can see and reach it.
    pub fn put(&mut self, n: Node, x: f32, y: f32, w: f32, h: f32) {
        let part = |at: f32, size: f32, all: f32| if all - size > 0.5 { (at / (all - size)).clamp(0.0, 1.0) } else { 0.0 };
        let (w, h) = (w.min(self.w), h.min(self.h));
        let (ax, ay) = (part(x, w, self.w), part(y, h, self.h));
        self.kids.push(n.width(Len::Units(w)).height(Len::Units(h)).anchor(ax, ay));
    }

    pub fn done(self) -> Node {
        stack(self.kids).fill()
    }
}

/// A page of the original on a screen: places are its pixels from the upper left.
pub struct Ground {
    pub stage: Stage,
    /// Units per pixel of the original.
    pub z: f32,
    /// How large the screen is in those pixels.
    pub w: f32,
    pub h: f32,
    /// Where it begins, in units.
    pub x: f32,
    pub y: f32,
    /// A screen on which every line counts.
    pub low: bool,
}

impl Ground {
    /// 600 pixels high. `cut`: so many of them above and below may leave a low screen.
    pub fn new(room: &Room, cut: (f32, f32)) -> Ground {
        Ground::of((560.0, 600.0), room, cut)
    }

    /// The page is so high, and needs so much of its width.
    pub fn of((broad, high): (f32, f32), room: &Room, cut: (f32, f32)) -> Ground {
        let low = room.h < 820.0;
        let cut = if low { cut } else { (0.0, 0.0) };
        // (upright the page is stretched: it has to be wide enough for words)
        let z = (room.screen.h / (high - cut.0 - cut.1)).min(room.screen.w / broad);
        let h = (room.screen.h / z + cut.0 + cut.1).max(high);
        Ground { stage: Stage::new(room), z, w: room.screen.w / z, h, x: room.screen.x, y: room.screen.y - cut.0 * z, low }
    }

    pub fn piece(&mut self, name: &str, x: f32, y: f32, w: f32, h: f32) {
        self.ornament(picture(id(name), 1.0, 1.0), x, y, w, h);
    }

    /// One of the pieces that may be stretched.
    pub fn stretched(&mut self, name: &str, x: f32, y: f32, w: f32, h: f32) {
        self.ornament(space().look(name), x, y, w, h);
    }

    /// The same side by side, so wide each.
    pub fn repeated(&mut self, name: &str, (from, to): (f32, f32), wide: f32, y: f32, h: f32) {
        let mut x = from;
        while x < to {
            self.stretched(name, x, y, wide + 1.0, h);
            x += wide;
        }
    }

    pub fn ornament(&mut self, n: Node, x: f32, y: f32, w: f32, h: f32) {
        let z = self.z;
        self.stage.ornament(n, self.x + x * z, self.y + y * z, w * z, h * z);
    }

    pub fn put(&mut self, n: Node, x: f32, y: f32, w: f32, h: f32) {
        let z = self.z;
        self.stage.put(n, self.x + x * z, self.y + y * z, w * z, h * z);
    }

    /// Something with two ends, so wide; `small`: of its size in the original.
    #[allow(clippy::too_many_arguments)]
    pub fn in_three(&mut self, name: &str, (first, last): (u32, u32), x: f32, y: f32, w: f32, h: f32, small: f32) {
        let (a, c) = (first as f32 * small, last as f32 * small);
        // (the middle lies a little under both ends)
        self.stretched(&format!("{name}-mid"), x + a - 0.4, y, w - a - c + 0.8, h);
        self.piece(&format!("{name}-first"), x, y, a, h);
        self.piece(&format!("{name}-last"), x + w - c, y, c, h);
    }
}

/// What a start page has: its entries, and below or beside them who is here and what is new.
pub struct Start<'a> {
    pub all: Vec<&'a Item>,
    /// They stand below the others, side by side: as mere words, or with their signs as buttons.
    pub small: Vec<&'a Item>,
    /// What comes after those: the way out.
    pub last: Vec<&'a Item>,
    /// Few entries, and the seldom ones have signs.
    tidy: bool,
    /// The first of the seldom ones and the way out, if they stand among the others.
    apart: [Option<Id>; 2],
    /// The way to another game.
    pub switch: Option<&'a Item>,
    /// The entries have their signs in front of them.
    pub signs: bool,
    /// How large those are, and those of the small ones.
    pub size: (f32, f32),
    /// Pictures of the game in place of signs: name of the entry, name of the picture.
    pub pictures: &'static [(&'static str, &'static str)],
    /// How the names of the entries are written.
    pub letters: Role,
    pub news: Option<&'a Item>,
    pub party: Option<&'a Party>,
}

impl<'a> Start<'a> {
    pub fn of(page: &'a Page) -> Start<'a> {
        let mut s = Start {
            all: Vec::new(),
            small: Vec::new(),
            last: Vec::new(),
            tidy: false,
            apart: [None; 2],
            switch: None,
            signs: false,
            size: (SIGN, SMALL_SIGN),
            pictures: &[],
            letters: Role::Label,
            news: None,
            party: None,
        };
        for p in &page.parts {
            match &p.body {
                Body::Items(l) if p.slot == "news" => s.news = l.items.first(),
                Body::Items(l) if p.slot == "switch" => s.switch = l.items.first(),
                Body::Items(l) if p.slot == "main" => {
                    for i in l.items.iter() {
                        match i.rank {
                            Rank::Small => s.small.push(i),
                            _ if s.small.is_empty() => s.all.push(i),
                            _ => s.last.push(i),
                        }
                    }
                }
                Body::Party(p) => s.party = Some(p),
                _ => {}
            }
        }
        s.tidy = s.small.iter().any(|i| i.sign.is_some());
        if !s.tidy {
            // (mere words are the end of a list)
            s.all.append(&mut s.last);
        }
        s
    }

    /// Few entries, and the seldom ones have signs: below them side by side, or among them.
    pub fn is_tidy(&self) -> bool {
        self.tidy
    }

    /// There is room for all of them one below the other: each is a button like the others.
    pub fn as_one_list(&mut self) {
        self.apart = [&self.small, &self.last].map(|l| l.first().map(|i| i.id));
        self.all.append(&mut self.small);
        self.all.append(&mut self.last);
    }

    /// Some air above this one. Where the seldom entries have signs, those for playing stay together.
    fn starts_a_group(&self, i: &Item) -> bool {
        match self.is_tidy() {
            // going on with what somebody has played, with or without a last game
            _ if self.apart.contains(&Some(i.id)) => true,
            true => i.id == id("continue") || i.id == id("saves") && !self.all.iter().any(|i| i.id == id("continue")),
            false => starts_a_group(i),
        }
    }

    /// The picture or the sign of an entry, as high as this.
    fn mark(&self, i: &Item, size: f32) -> Option<Node> {
        if let Some((_, name)) = self.pictures.iter().find(|p| i.id == id(p.0)) {
            let mut n = picture(id(name), size, size);
            if let Kind::Picture { fit, .. } = &mut n.kind {
                *fit = Fit::Whole;
            }
            return Some(n);
        }
        i.sign.map(|s| sign(s, size))
    }

    /// How wide its buttons are: `least`, or as much as the longest name takes. `letters`: how wide
    /// those of the game are.
    pub fn broad(&self, least: f32, letters: f32, theme: &Theme) -> f32 {
        let size = theme.texts[self.letters as usize].size * letters;
        let of = |c: char| match c as u32 {
            0x2e80.. => 1.0,
            0x400..0x530 => 0.6,
            _ if c.is_uppercase() => 0.62,
            _ => 0.47,
        };
        let around = 2.0 * theme.look(Plate::Main).pad_x.max(theme.look(Plate::Button).pad_x) + 12.0;
        let name = |i: &Item| {
            let sign = if self.signs { self.size.0 + theme.gap } else { 0.0 };
            i.name.chars().map(of).sum::<f32>() * size + i.progress.map_or(0.0, |_| 80.0 + theme.gap) + sign + around
        };
        // (alone in its row a word stays in the middle: there is as much air behind it as its sign takes)
        let alone = if self.signs { self.size.0 + theme.gap } else { 0.0 };
        self.all.iter().chain(&self.last).map(|i| name(i) + alone).fold(least, f32::max)
    }

    /// How high the small entries are, if the others are so high.
    pub fn small_high(&self, high: f32, theme: &Theme) -> f32 {
        let t = &theme.texts[Role::Note as usize];
        if self.is_tidy() { (self.size.1 + t.size * t.line + 26.0).max(high).ceil() } else { high }
    }

    /// How wide the longest name of a small entry is, with the air around it.
    fn word(&self, theme: &Theme) -> f32 {
        let letters = if broader(Role::Note, theme) > 1.0 { 1.12 } else { 0.92 };
        self.small.iter().chain(&self.last).map(|i| self::wide(&i.name, Role::Note, theme) * letters).fold(0.0, f32::max)
    }

    /// How wide the small entries are side by side, if each has its name.
    pub fn small_wide(&self, theme: &Theme) -> f32 {
        (self.small.len() + self.last.len()) as f32 * (self.word(theme) + BETWEEN) - BETWEEN + 1.0
    }

    /// The small entries side by side, `wide` in all and so high. With signs each has its word below
    /// it, and where a word has no room the sign says it alone.
    pub fn below(&self, wide: f32, high: f32, theme: &Theme) -> Node {
        let all: Vec<&Item> = self.small.iter().chain(&self.last).copied().collect();
        if !self.is_tidy() {
            let of = |i: &&Item| acts(i, press(i.id, label(&i.name).lines(1).centered().wide()).look("version")).wide().height(Len::Units(high));
            return row(all.iter().map(of).collect()).gap(BETWEEN);
        }
        let free = (wide + BETWEEN) / all.len().max(1) as f32 - BETWEEN;
        let named = self.word(theme) <= free;
        let of = |i: &&Item| {
            let mut what = vec![self.mark(i, self.size.1).unwrap_or_else(space).own(Align::Center)];
            if named {
                what.push(note(&i.name).tone(Tone::Ink).lines(1).centered().wide());
            }
            let n = press(i.id, column(what).gap(2.0).align(Align::Stretch, Align::Center)).look("small");
            let n = acts(i, n).wide().height(Len::Units(high));
            if named { n } else { n.help(&i.name).hint_over() }
        };
        row(all.iter().map(of).collect()).gap(BETWEEN)
    }

    /// The entries one below the other, each so large, in `room`: with as many columns as it
    /// takes. `gap`: between them, and more of it between groups ([`starts_a_group`]). The answer: how large
    /// all of that is.
    pub fn entries(
        &self,
        id: Id,
        (broad, high): (f32, f32),
        gap: (f32, f32),
        room: (f32, f32),
        theme: &Theme,
        dress: impl Fn(&Item, Node) -> Node,
    ) -> (Node, f32, f32) {
        // (on the screen each of them becomes a whole number of pixels)
        let (high, gap) = (high.ceil(), (gap.0.ceil(), gap.1.ceil()));
        let each = high + gap.0 + 1.0;
        // the small ones a little apart from the others
        let (apart, small_high) = (2.0 * gap.0, self.small_high(high, theme));
        // (each of their signs is at least as wide as a finger needs it, and so is an entry high)
        let signs = if self.is_tidy() && !self.small.is_empty() { (self.small.len() + self.last.len()) as f32 * (high + 8.0) } else { 0.0 };
        let small = if self.small.is_empty() { 0.0 } else { small_high + apart };
        let all = &self.all;
        // the last ones stand below the small ones where that many lines have room, else among them
        let below = self.last.len() as f32 * each;
        let alone = !self.last.is_empty() && each * all.len() as f32 - gap.0 + small + below <= room.1;
        let last = if alone { below } else { 0.0 };
        let room = (room.0, room.1 - small - last);
        let tall = |group: f32| {
            let groups = all.iter().skip(1).filter(|i| self.starts_a_group(i)).count();
            each * all.len() as f32 - gap.0 + groups as f32 * group
        };
        // the gaps between groups are the first that go
        let group = if tall(gap.1) <= room.1 { gap.1 } else { 0.0 };
        let fit = (((room.1 + gap.0) / each).floor() as usize).max(1);
        let columns = if group > 0.0 { 1 } else { all.len().div_ceil(fit).max(1) };
        let columns = columns.min(((room.0 + gap.0) / (broad + gap.0)).floor().max(1.0) as usize);
        let rows = all.len().div_ceil(columns).max(1);
        // (a second line below a name, if the entries are high enough and wide enough for it)
        let pads = 2.0 * theme.look(Plate::Main).pad_x.max(theme.look(Plate::Button).pad_x) + 2.0 * (self.size.0 + theme.gap);
        let line = |r: Role| theme.texts[r as usize].size * theme.texts[r as usize].line;
        let two = high >= line(self.letters) + line(Role::Note) + 10.0;
        let entry = |i: &Item| {
            let word = label(&i.name).role(self.letters).lines(1).centered().wide();
            let word = match two && self.signs && !i.note.is_empty() && wide(&i.note, Role::Note, theme) + pads <= broad {
                true => column(vec![word, note(&i.note).lines(1).centered().wide()]).gap(0.0).wide(),
                false => word,
            };
            let mut name = vec![word];
            if let Some(m) = self.mark(i, self.size.0).filter(|_| self.signs) {
                name.insert(0, m);
                // (the word stays in the middle)
                name.push(space().width(Len::Units(self.size.0)));
            }
            name.extend(i.progress.map(|p| progress(p).width(Len::Units(80.0))));
            acts(i, dress(i, press(i.id, row(name)))).height(Len::Units(high))
        };
        let mut lines = Vec::new();
        for some in all.chunks(rows) {
            let mut kids = Vec::new();
            for (n, i) in some.iter().enumerate() {
                if n > 0 && group > 0.0 && self.starts_a_group(i) {
                    kids.push(space().height(Len::Units(group - gap.0)));
                }
                kids.push(entry(i));
            }
            lines.push(kids);
        }
        let n = columns as f32;
        let h = if columns == 1 { tall(group) } else { each * rows as f32 - gap.0 };
        // (a bar stands beside them if not all are in sight)
        let bar = if h > room.1 + 0.5 { theme.bar + 9.0 } else { 0.0 };
        let w = ((broad + gap.0) * n - gap.0 + bar).min(room.0).max(signs.min(room.0));
        // all of them are equally wide, whatever stands on them
        let one = Len::Units((w - bar + gap.0) / n - gap.0);
        let lines: Vec<Node> = lines.into_iter().map(|kids| column(kids).gap(gap.0).width(one)).collect();
        let list = row(lines).gap(gap.0).align(Align::Start, Align::Start);
        let list = if bar > 0.0 { scroll(id, list) } else { list };
        let h = h.min(room.1);
        if self.small.is_empty() {
            return (list, w, h);
        }
        let mut all = vec![list.height(Len::Units(h)), space().height(Len::Units(apart))];
        if alone {
            let few = Start { last: Vec::new(), small: self.small.clone(), all: Vec::new(), ..*self };
            all.push(few.below(w, small_high, theme));
            for i in &self.last {
                all.extend([space().height(Len::Units(gap.0 + 1.0)), entry(i)]);
            }
        } else {
            all.push(self.below(w, small_high, theme));
        }
        // (each of them begins on a whole pixel)
        (column(all).gap(0.0), w, h + small + last + 3.0)
    }
}

/// The way to another game is the name of this one: a button over it, with a small plate at its
/// lower edge that says so. (So it is where one looks first, and needs no place among the entries.)
/// `wide`: of all of it.
fn switch(i: &Item, wide: f32, theme: &Theme) -> Node {
    let mut what = vec![sign(i.sign.unwrap_or(Sign::Swap), 26.0)];
    let word = self::wide(&i.name, Role::Note, theme);
    if word + 26.0 + 8.0 + 2.0 * theme.look(Plate::Quiet).pad_x + 24.0 <= wide {
        what.push(note(&i.name).tone(Tone::Ink).lines(1));
    }
    let plate = row(what).gap(8.0).look("switch").width(Len::Fit).height(Len::Units(SWITCH)).anchor(0.5, 1.0);
    acts(i, press(i.id, stack(vec![space(), plate])).look("name"))
}

/// How high the plate at the name of the game is, and how much of it reaches below that.
const SWITCH: f32 = 40.0;
pub const SWITCH_BELOW: f32 = 26.0;

impl Stage {
    /// The way to another game, where the name of this one is drawn: left, top, width and height of
    /// that, in units. Without such a name it stands alone in the upper right corner.
    pub fn switch(&mut self, i: &Item, name: Option<(f32, f32, f32, f32)>, room: &Room, theme: &Theme) {
        if let Some((x, y, w, h)) = name {
            // (all of it is on the screen, also where the name begins above it)
            let top = y.max(0.0);
            return self.put(switch(i, w, theme), x, top, w, y + h - top + SWITCH_BELOW);
        }
        let what = row(vec![sign(i.sign.unwrap_or(Sign::Swap), 30.0), label(&i.name).lines(1).centered().wide()]).gap(10.0);
        let (w, h) = (wide(&i.name, Role::Label, theme) * 1.2 + 90.0, 50f32.max(room.finger));
        self.put(acts(i, press(i.id, what).look("switch")), room.w - w - 16.0, 14.0, w, h);
    }
}

/// How large the signs of entries are.
const SIGN: f32 = 30.0;
/// Those that stand above their word.
const SMALL_SIGN: f32 = 40.0;
/// Between the small entries.
const BETWEEN: f32 = 8.0;

/// The original menus have some air above these: playing with others, loading, all the rest, the
/// way out.
fn starts_a_group(i: &Item) -> bool {
    i.id == BACK || ["online", "saves", "options", "quit"].iter().any(|n| i.id == id(n))
}

/// Some letters are that much broader than those the widths here were measured with.
fn broader(role: Role, theme: &Theme) -> f32 {
    (theme.texts[role as usize].wide / TextLook::default().wide).max(1.0)
}

/// About as wide as this is in letters of that kind.
pub fn wide(s: &str, role: Role, theme: &Theme) -> f32 {
    let size = theme.texts[role as usize].size * broader(role, theme);
    let of = |c: char| match c as u32 {
        0x2e80.. => 1.02,
        _ if c.is_uppercase() => 0.72,
        // (Russian letters are broader)
        0x400..0x530 => 0.64,
        _ => 0.56,
    };
    s.chars().map(of).sum::<f32>() * size
}

/// A button for this word: with room for the picture of its key. `letters`: how much wider those
/// of the game are.
pub fn button_width(s: &str, letters: f32, theme: &Theme) -> f32 {
    wide(s, Role::Label, theme) * letters + 130.0
}

/// The first thing that can be done on a page: its own button.
pub fn main_act(page: &Page) -> Option<&Item> {
    match page.part("act")? {
        Body::Items(l) => l.items.first(),
        _ => None,
    }
}

/// What stands at the foot of a page, from left to right: the way back, the button for what has
/// no room on the page, and the first thing that can be done.
pub struct Foot<'a> {
    pub page: &'a Page,
    pub left: f32,
    pub right: f32,
    pub y: f32,
    pub high: f32,
    /// Buttons for words: at least so wide, and how much wider the letters of the game are.
    pub least: f32,
    pub letters: f32,
    /// The way back does not look like other buttons.
    pub back: Option<&'static str>,
}

impl Foot<'_> {
    /// `most`: no more than this part of the foot.
    fn wide(&self, word: &str, most: f32, theme: &Theme) -> f32 {
        button_width(word, self.letters, theme).clamp(self.least, ((self.right - self.left) * most).max(self.least))
    }

    /// Puts it there. The answer: everything else of the page, as large as `room`.
    pub fn with(self, stage: &mut Stage, room: &Room, theme: &Theme) -> Node {
        const GAP: f32 = 14.0;
        const MORE: f32 = 96.0;
        let act = main_act(self.page);
        let back = self.page.back.as_ref().map(|word| (word, self.wide(word, 0.35, theme)));
        let from = self.left + back.map_or(0.0, |b| b.1 + GAP);
        let ready = |i: &Item| matches!(i.sign, Some(Sign::Ready | Sign::Unready));
        let act_wide = |i: &Item| self.wide(&i.name, 0.6, theme) + if ready(i) { 44.0 } else { 0.0 };
        let to = self.right - act.map_or(0.0, |i| act_wide(i) + GAP);
        let (what, more) = if to - from >= MORE { usual::inside_apart(self.page, room, theme) } else { (usual::inside(self.page, room, theme, None), None) };
        // a stick leads from each to the next, however far that is
        let button = |i: Id, name: &str| press(i, row(vec![label(name).lines(1).centered().wide()]));
        let between = more.as_ref().map(|_| behind("*"));
        if let Some((word, w)) = back {
            let n = button(BACK, word).key(Action::Back);
            let mut n = if let Some(look) = self.back { n.look(look) } else { n.plate(Plate::Button) };
            if let Some(next) = between.or(act.map(|i| i.id)) {
                n = n.way(Dir::Right, next);
            }
            stage.put(n, self.left, self.y, w, self.high);
        }
        if let Some(mut n) = more {
            if back.is_some() {
                n = n.way(Dir::Left, BACK);
            }
            if let Some(i) = act {
                n = n.way(Dir::Right, i.id);
            }
            stage.put(n, from, self.y, MORE, self.high);
        }
        if let Some(i) = act {
            // (whether somebody is ready is a field that is green or red)
            let what = match i.sign {
                Some(s) if ready(i) => press(i.id, row(vec![sign(s, 34.0), label(&i.name).lines(1).centered().wide()])),
                _ => button(i.id, &i.name),
            };
            let mut n = acts(i, what.plate(Plate::Main));
            if let Some(last) = between.or(back.map(|_| BACK)) {
                n = n.way(Dir::Left, last);
            }
            let w = act_wide(i);
            stage.put(n, self.right - w, self.y, w, self.high);
        }
        what
    }
}

/// What an item is besides its looks.
pub fn acts(i: &Item, mut n: Node) -> Node {
    (n.key, n.hold, n.first, n.off) = (i.key, i.hold, i.first, i.locked);
    n.help(if i.help.is_empty() { &i.note } else { &i.help })
}

/// Pages that are about nothing one chooses from.
pub fn is_quiet(page: &Page) -> bool {
    !page.parts.iter().any(|p| ["list", "main", "people"].contains(&p.slot))
}

/// The room of a page whose help has the lower edge for itself ([`Page::told`]): what frames the page
/// ends above that.
pub fn above_the_help(page: &Page, room: &Room) -> Room {
    let mut r = *room;
    if page.told.is_some() {
        r.screen.h = r.screen.h.min(r.h - r.screen.y);
    }
    r
}

/// Sheets lie over a page, and some pages over a land.
pub fn has_a_ground(page: &Page) -> bool {
    !matches!(&*page.kind, "choose" | "seat" | "message" | "behind" | "land" | "choosing")
}
