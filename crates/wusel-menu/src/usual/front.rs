// SPDX-License-Identifier: GPL-3.0-or-later

//! The first page with few entries: a column of buttons at the left, what is seldom needed quietly
//! below it, the last match and who is here at the right. Our menus for the games have it, and so has
//! Wusel where somebody wants its first page plain. The menus made of a game's own pictures use its
//! parts ([`Stage`], [`Start`]). Which pages these are: [`Page::is_plain`].

use wusel_ui::{
    node::*,
    page::*,
    party,
    screen::Room,
    theme::{Plate, Role, TextLook, Theme},
};

/// The name of the game and the entries below it at the left; the last match and who is here at the
/// right.
///
/// `logo`: the picture of the name; without one it stands there in letters, or it is part of what is
/// behind the page ([`Theme::painted_name`]).
pub fn arrange(page: &Page, room: &Room, theme: &Theme, logo: Option<Id>) -> Node {
    let mut s = Start::of(page);
    (s.signs, s.size, s.letters) = (true, (34.0, 34.0), Role::Head);
    // what is seldom needed, and the way out, stand quietly below the others
    let mut few = Vec::new();
    if s.is_tidy() {
        few.append(&mut s.small);
        few.append(&mut s.last);
    }
    let mut stage = Stage::new(room);
    let (low, slim) = (room.h < 760.0, room.w < 1000.0);
    // (a phone lying on its side, whose buttons are high for a finger)
    let flat = low || room.touch && room.h < 900.0;
    let edge = if low || slim { 16.0 } else { 44.0 };
    let gap = if low { 8.0 } else { 12.0 };

    let widest = few.iter().map(|i| wide(&i.name, Role::Label, theme)).fold(0.0, f32::max) + 30.0 + theme.gap + 34.0;
    // (two of them side by side are as wide as one of the others; where there is room every page of
    // this kind has the same width, so that nothing moves from one to the next)
    let least_broad = if slim { 440.0f32 } else { 600.0 };
    let broad = s.broad(least_broad.max(2.0 * widest + 8.0), 1.0, theme).min(room.w - 2.0 * edge).min(660.0);
    let x = if slim { (room.w - broad) / 2.0 } else { edge };
    let news = s.news.filter(|i| i.rank == Rank::Main);
    let top = edge * 0.6;
    // (a narrow page has what is new above the name)
    let above = if slim && s.news.is_some() { 60.0 + gap } else { 0.0 };
    let name = if low { 84.0 } else { 150.0 };
    let switch = if s.switch.is_some() { SWITCH_BELOW } else { 0.0 };
    let party_high = if s.party.is_some() { 176.0 } else { 0.0 };
    let from = top + above + name + switch + gap;
    let to = room.h - edge * 0.6 - if slim && party_high > 0.0 { party_high + gap } else { 0.0 };

    let least = 58f32.max(room.finger);
    let small = if s.small.is_empty() { 0.0 } else { s.small_high(least, theme) + 2.0 * gap };
    let few_high = 50f32.max(room.finger);
    let side = 500f32.min(room.w - 2.0 * edge);
    let right = room.w - edge - side;
    // (all of them in one line where the page is low, below everything else if need be: the others
    // need the height)
    let quiet = |broad: f32, most: f32| {
        let wide = if flat { most } else { broad.max(2.0 * widest + 8.0).min(most) };
        let half = if flat { few.len().div_ceil(2) } else { 2 };
        let columns = [few.len(), half, 2].into_iter().find(|n| *n > 0 && (widest + 8.0) * *n as f32 - 8.0 <= wide).unwrap_or(1);
        let lines = few.len().div_ceil(columns) as f32;
        (columns, if few.is_empty() { 0.0 } else { lines * (few_high + 8.0) + 2.0 * gap })
    };
    // the last match, with its picture where there is room for that: beside the others, which are
    // narrower then if they need two columns, and never over them
    let last = s.all.iter().position(|i| i.id == id("continue") && i.pic.is_some());
    let last = last.filter(|_| room.w >= 1240.0 && room.h >= 640.0).map(|n| (n, s.all.remove(n)));
    let beside = right - x - 24.0;
    let half = ((beside - gap) / 2.0).floor().min(broad);
    let one = (s.all.len() + s.last.len()) as f32 * (least + gap + 1.0) + small + 24.0 <= to - from - quiet(broad, beside).1;
    let (last, broad) = match last {
        Some((_, i)) if one && beside >= broad => (Some(i), broad),
        Some((_, i)) if !one && half >= s.broad(300.0, 1.0, theme) => (Some(i), half),
        Some((n, i)) => {
            s.all.insert(n, i);
            (None, broad)
        }
        None => (None, broad),
    };
    // (who is here takes the room of the last match, if there is none)
    let party = flat && !slim && last.is_none() && s.party.is_some() && half >= s.broad(300.0, 1.0, theme);
    let broad = if party { half } else { broad };
    let lines = (s.all.len() + s.last.len()) as f32;
    let most = match last {
        _ if slim => broad,
        Some(_) => beside,
        None if party => beside,
        None => room.w - 2.0 * edge,
    };
    let most = most.min(2.0 * broad + gap);
    let (columns, below) = quiet(broad, if last.is_some() { beside } else if flat && !slim { room.w - 2.0 * edge } else { most });
    let to = to - below;

    let title = if let Some(logo) = logo {
        let mut n = picture(logo, broad, name);
        if let Kind::Picture { fit, .. } = &mut n.kind {
            *fit = Fit::Whole;
        }
        n
    } else {
        column(vec![title(&page.title).lines(1).centered().wide()]).align(Align::Stretch, Align::Center)
    };
    if logo.is_some() || !theme.painted_name {
        stage.put(title, x, top + above, broad, name);
    }
    if let Some(i) = s.switch {
        stage.switch(i, Some((x, top + above, broad, name)), room, theme);
    }

    let high = ((to - from - small - 24.0) / lines.max(1.0) - gap - 1.0).clamp(least, least.max(82.0));
    let dress = |i: &Item, n: Node| n.plate(if i.rank == Rank::Main && i.id == id("continue") { Plate::Main } else { Plate::Button });
    let (list, wide, needed) = s.entries(page.id.at(1), (broad, high), (gap, 0.0), (most, to - from), theme, dress);
    let y = from + ((to - from - needed) * 0.3).max(0.0);
    stage.put(list, x, y, wide, needed);
    if !few.is_empty() {
        let of = |i: &&Item| {
            let word = label(&i.name).lines(1).wide();
            acts(i, press(i.id, row(vec![sign(i.sign.unwrap_or(Sign::Right), 30.0), word])).look("small")).height(Len::Units(few_high)).wide()
        };
        let lines = few.chunks(columns).map(|some| row(some.iter().map(of).collect()).gap(8.0)).collect();
        // (as wide as the others, if the names only nearly fit: there is some air in them)
        let need = (widest + 8.0) * columns as f32 - 8.0;
        let wide = if need <= wide.max(broad) * 1.08 { wide.max(broad) } else { need };
        stage.put(column(lines).gap(8.0), x, y + needed + 2.0 * gap, wide.min(if last.is_some() { beside } else { room.w }), below - 2.0 * gap);
    }

    let free = !slim && right >= x + wide + 24.0;
    // (who is here stands above such a line)
    let above = if flat && !slim && last.is_none() { below } else { 0.0 };
    if let Some(i) = last {
        let look = theme.look(Plate::Panel);
        let inner = side - 2.0 * look.pad_x;
        let line = |r: Role| theme.texts[r as usize].size * theme.texts[r as usize].line;
        let picture_high = (inner * 0.56).min(room.h - 470.0 - party_high).max(120.0);
        let mut kids = vec![picture(i.pic.unwrap_or_default(), inner, picture_high).wide()];
        if !i.note.is_empty() {
            kids.push(note(&i.note).lines(2).wide());
        }
        let on = row(vec![sign(i.sign.unwrap_or(Sign::Right), 34.0), label(&i.name).role(Role::Head).lines(1).centered().wide()]);
        kids.push(acts(i, press(i.id, on).plate(Plate::Main)).least(0.0, 76.0).wide());
        let h = picture_high + 76.0 + 2.0 * line(Role::Note) + 2.0 * look.pad_y + 34.0;
        let y = ((room.h - h) * 0.45).min(room.h - h - party_high - edge).max(90.0);
        stage.put(column(kids).gap(12.0).plate(Plate::Panel), right, y, side, h);
    }
    if let Some(p) = s.party {
        let (w, x) = if slim { (broad, x) } else { (side, right) };
        let n = column(vec![party::arrange(p, w, 84.0, &Default::default())]).align(Align::Stretch, Align::End);
        if free || slim {
            stage.put(n, x, room.h - party_high - edge * 0.6 - above, w, party_high);
        } else {
            // (beside the name of the game)
            stage.put(n, room.w - edge - w.min(room.w - broad - 3.0 * edge), 76.0, w.min(room.w - broad - 3.0 * edge), party_high);
        }
    }
    // what is new, and which version this is
    if let Some(i) = s.news {
        let w = (self::wide(&i.name, Role::Label, theme) * 1.1 + 110.0).min(room.w - 2.0 * edge);
        // (a star only where there is something to read)
        let star = i.sign.map(|s| sign(s, 28.0));
        let n = row(star.into_iter().chain([label(&i.name).lines(1).centered().wide()]).collect());
        let n = acts(i, press(i.id, n).plate(if news.is_some() { Plate::Main } else { Plate::Button }));
        let x = if slim { (room.w - w) / 2.0 } else { room.w - edge - w };
        stage.put(n, x, top, w, 58f32.max(room.finger));
    }
    stage.done()
}

/// What an item is besides its looks.
pub fn acts(i: &Item, mut n: Node) -> Node {
    (n.key, n.hold, n.first, n.off) = (i.key, i.hold, i.first, i.locked);
    n.help(if i.help.is_empty() { &i.note } else { &i.help })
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
