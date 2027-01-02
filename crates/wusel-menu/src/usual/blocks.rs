// SPDX-License-Identifier: GPL-3.0-or-later

//! What the pages of our own menus for the games are made of: every piece once, with one size, so that a tab, a list and the
//! button a page is about stand at the same place on all of them. There are four kinds of pages: a list with what there
//! is to say about the chosen thing, fields with a map beside them, lines of settings, and tiles; the page of a match has its
//! fields above the table of its players. A page gets one of these shapes by a line in [`shape`].
//!
//! Only for looks whose choices are fields that open a list ([`Theme::drops`](wusel_ui::theme::Theme::drops)), and where there
//! is room for two columns: a screen held upright has what stands one below the other.

use super::*;
use wusel_ui::node::id;

/// How a page is arranged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shape {
    /// A list, and beside it the picture, the name, the words and the buttons of what is chosen.
    List,
    /// What is set, and beside it what comes of it.
    Fields,
    /// One line for each setting.
    Lines,
    /// A few large fields with a sign, in columns with a heading.
    Tiles,
    /// What is agreed for a match, its players, and the map beside them.
    Match,
    /// Arranged by itself, of the same pieces: see [`others`].
    Other,
}

fn shape(page: &Page) -> Option<Shape> {
    Some(match &*page.kind {
        "maps" | "editor" | super::AFTER | super::AFTER_IT => Shape::List,
        "generator" | "map-key" | "new-map" => Shape::Fields,
        "extras" => Shape::Tiles,
        "free" => Shape::Match,
        "saves" | "replays" | "library" | "map-sources" | "plans" | "minds" | "online" | "ranked" | "honours" | "report" | "my-reports" | "seasons" => Shape::List,
        // (one whose missions are places of a world keeps its map to choose from)
        "campaign" if !others::is_world(page) => Shape::List,
        "duel" => Shape::Fields,
        "options" | "topic" | "controls" => Shape::Lines,
        _ if page.id == id("match-rules") || page.id == id("account") => Shape::Lines,
        "profile" if others::tab(page) > 0 => if page.part("main").is_some() { Shape::Lines } else { Shape::List },
        _ if others::has(page) => Shape::Other,
        _ => return None,
    })
}

/// Whether a page is made of these.
pub(crate) fn has(page: &Page) -> bool {
    shape(page).is_some()
}

/// So wide is a tab at least, whatever it says: all of a page are equally wide, and none of them ever moves.
const TAB: f32 = 187.0;
/// Between two tabs, and between two things of a line.
const TABS: f32 = 2.5;
const BESIDE_IT: f32 = 12.0;
/// A field of a line of settings.
const SET: f32 = 488.0;
/// The place of a map is so much as high as it is wide, on every page.
const LAND: f32 = 203.0 / 352.0;

/// Between the lines of two buttons.
const ACTS: f32 = 10.0;
/// What the sign of a button takes of its width, and the picture of the key that presses it.
const SIGNED: f32 = 44.0;
const KEYED: f32 = 46.0;
/// "More …" is at least so wide.
const MORE: f32 = 135.0;

/// How small buttons stand in the column at the right.
#[derive(Clone, Copy, PartialEq)]
enum Halves {
    /// Two in a line.
    Signs,
    /// The same without their signs, which would leave too little room for the names.
    Names,
    /// Each in a line of its own.
    None,
}

/// The pieces, for a page with so much room inside its frame.
pub(crate) struct Blocks<'a> {
    pub(super) page: &'a Page,
    pub(super) room: &'a Room,
    theme: &'a Theme,
    /// Of every button, tab, field and line.
    pub high: f32,
    pub gap: f32,
    /// How wide the column at the right is, and what is left beside it.
    pub side: f32,
    pub left: f32,
}

impl<'a> Blocks<'a> {
    /// `room`: inside the frame of the page.
    pub fn new(page: &'a Page, room: &'a Room, theme: &'a Theme) -> Blocks<'a> {
        let high = room.finger.max(if room.h < 700.0 { 50.0 } else { 60.0 });
        let side = (room.w * 0.3155).clamp(430.0, 570.0);
        Blocks { page, room, theme, high, gap: if room.h < 700.0 { 10.0 } else { 16.0 }, side, left: room.w - side - 25.0 }
    }

    /// How wide all tabs of a choice are.
    fn tabs_w(&self, k: &Pick) -> f32 {
        let one = self.tab_least(k).max(TAB);
        k.names.len() as f32 * (one + TABS) - TABS
    }

    /// What the longest name among them needs.
    fn tab_least(&self, k: &Pick) -> f32 {
        let pad = 2.0 * self.theme.look(Plate::Tab).pad_x + 8.0;
        k.names.iter().map(|n| front::wide(n, Role::Label, self.theme) + pad).fold(0.0, f32::max)
    }

    /// Tabs: all of them as wide as the longest needs, at least [`TAB`]. Where they have no room in `w` they are as wide as
    /// each needs, and after that one field.
    pub fn tabs(&self, k: &Pick, w: f32) -> Node {
        let many = k.names.len().max(1) as f32;
        // (a few more than usual share the line, as long as each of them can be read)
        let one = ((self.tabs_w(k).min(w) + TABS) / many - TABS).floor();
        if one < self.tab_least(k) {
            return skin::pick(k).height(Len::Units(self.high));
        }
        let tab = |(n, name): (usize, &Rc<str>)| {
            let t = press(k.id.at(n), row(vec![label(name).lines(1).centered().wide()])).picks(k.id, n, true).plate(Plate::Tab);
            t.chosen(n == k.at).help(&k.help).width(Len::Units(one)).height(Len::Units(self.high))
        };
        row(k.names.iter().enumerate().map(tab).collect()).gap(TABS).id(k.id)
    }

    /// A field that opens its list, without its name: that is said to whoever is at it.
    pub fn drop(&self, k: &Pick) -> Node {
        let n = Node::new(Kind::Choice { names: k.names.clone(), at: k.at, open: false, tabs: false });
        let mut n = n.id(k.id).help(if k.help.is_empty() { &k.name } else { &k.help }).height(Len::Units(self.high));
        n.key = k.key;
        n
    }

    /// Where something is typed to look for it.
    pub fn search(&self, text: &str, hint: &str, of: Id) -> Node {
        field(text, hint, 40).id(of).key(Action::Search).height(Len::Units(self.high))
    }

    /// A button as high as a field. What stands below its name elsewhere is told.
    pub fn button(&self, i: &Item) -> Node {
        let help = if i.help.is_empty() { &i.note } else { &i.help };
        let plain = Item { help: help.clone(), note: "".into(), pic: None, ..i.clone() };
        button(&plain, true).least(0.0, self.high)
    }

    /// The button of what deletes something: the only red one.
    pub fn warning(&self, i: &Item) -> Node {
        self.button(i).look("warn")
    }

    /// The buttons of a page, as they stand in its lower right corner: the one it is about at the bottom, "More …" beside it,
    /// and all others above them in two columns.
    pub fn acts(&self, l: &Items) -> Node {
        let (more, rest): (Vec<&Item>, Vec<&Item>) = l.items.iter().partition(|i| i.name.ends_with('…') && i.rank == Rank::Small);
        let (main, small): (Vec<&Item>, Vec<&Item>) = rest.into_iter().partition(|i| i.rank == Rank::Main);
        let mut kids = Vec::new();
        if !small.is_empty() {
            let deletes = |i: &Item| ["remove", "delete", "report-drop"].iter().any(|n| i.id == id(n));
            kids.push(self.pairs(&small, |i| if deletes(i) { self.warning(i) } else { self.button(i) }));
        }
        let (how, _) = self.beside_more(&main, &more);
        let mut last: Vec<Node> = main.into_iter().map(|i| self.button(i).width(Len::Fill(1.0))).collect();
        // (several of a kind stand below each other)
        while last.len() > 1 {
            kids.push(last.remove(0));
        }
        if let (Halves::Names, Some(n)) = (how, last.last_mut()) {
            n.kids.retain(|k| !matches!(k.kind, Kind::Sign(..)));
        }
        // (the room is for its name: that it is locked can be seen without a sign)
        let more = more.into_iter().map(|i| {
            let mut n = self.button(i).least(MORE, self.high);
            n.kids.retain(|k| !i.locked || !matches!(k.kind, Kind::Sign(..)));
            n
        });
        if how == Halves::None {
            kids.extend(more.map(Node::wide));
            kids.extend(last);
            return column(kids).gap(ACTS).wide();
        }
        last.extend(more);
        if !last.is_empty() {
            kids.push(row(last).gap(BESIDE_IT).wide());
        }
        column(kids).gap(ACTS).wide()
    }

    /// How the button a page is about has room beside "More …", and what that takes of the line.
    fn beside_more(&self, main: &[&Item], more: &[&Item]) -> (Halves, f32) {
        let pad = 2.0 * self.theme.look(Plate::Button).pad_x;
        let w: f32 = more.iter().map(|i| (front::wide(&i.name, Role::Label, self.theme) + pad).max(MORE) + BESIDE_IT).sum();
        let how = main.last().map_or(Halves::Signs, |i| match () {
            _ if more.is_empty() || self.can_be(i, self.side - w, true) => Halves::Signs,
            _ if self.can_be(i, self.side - w, false) => Halves::Names,
            _ => Halves::None,
        });
        (how, w)
    }

    /// Whether the name of a button can be read in one of this width, in its smallest letters.
    fn can_be(&self, i: &Item, w: f32, signs: bool) -> bool {
        let look = &self.theme.texts[Role::Label as usize];
        let wide = |s: &str| front::wide(s, Role::Label, self.theme) * look.min / look.size;
        let word = i.name.split_whitespace().map(wide).fold(0.0, f32::max);
        // (the first of two lines is full up to the word that did not fit)
        let name = if i.name.chars().count() > TURNS { word.max((wide(&i.name) + word) / 2.0) } else { wide(&i.name) };
        name <= self.name_in(i, w, signs)
    }

    /// How high [`Self::acts`] are.
    fn acts_high(&self, l: &Items) -> f32 {
        let (more, rest): (Vec<&Item>, Vec<&Item>) = l.items.iter().partition(|i| i.name.ends_with('…') && i.rank == Rank::Small);
        let (main, small): (Vec<&Item>, Vec<&Item>) = rest.into_iter().partition(|i| i.rank == Rank::Main);
        let (how, beside) = self.beside_more(&main, &more);
        let alone = how == Halves::None;
        let last = main.len().saturating_sub(1);
        let w = |n: usize| self.side - if n == last && !alone { beside } else { 0.0 };
        let mut high: f32 = main.iter().enumerate().map(|(n, i)| self.button_high(i, w(n), n != last || how != Halves::Names) + ACTS).sum();
        if main.is_empty() && !more.is_empty() {
            high += self.pressed() + ACTS;
        }
        if alone {
            high += more.len() as f32 * (self.pressed() + ACTS);
        }
        high + self.pairs_high(&small)
    }

    /// How high a button with a name in one line is.
    fn pressed(&self) -> f32 {
        self.high.max(self.theme.target)
    }

    /// What is left of the height below these lines of a page.
    pub(super) fn below(&self, lines: &[Node]) -> f32 {
        // (a sentence below the name of the page)
        let look = &self.theme.texts[Role::Note as usize];
        let rows = (front::wide(&self.page.note, Role::Note, self.theme) / self.room.w).ceil().clamp(1.0, 2.0);
        let said = lines.iter().filter(|n| skin::says_below(n)).count() as f32 * (rows * look.size * look.line + 4.0);
        self.room.h - lines.len() as f32 * (self.pressed() + self.gap) - said
    }

    /// What the name of a button may take of `w`.
    fn name_in(&self, i: &Item, w: f32, signs: bool) -> f32 {
        let sign = if signs && (i.locked || i.sign.is_some()) { SIGNED } else { 0.0 };
        w - 2.0 * self.theme.look(Plate::Button).pad_x - sign - if i.key.is_some() { KEYED } else { 0.0 }
    }

    /// How high a button of this width is: a long name has two lines.
    fn button_high(&self, i: &Item, w: f32, signs: bool) -> f32 {
        let look = &self.theme.texts[Role::Label as usize];
        if i.name.chars().count() <= TURNS || front::wide(&i.name, Role::Label, self.theme) <= self.name_in(i, w, signs) {
            return self.pressed();
        }
        self.pressed().max(2.0 * (look.size * look.line + self.theme.look(Plate::Button).pad_y) + 2.0)
    }

    /// How these have room in the column at the right.
    fn halves(&self, all: &[&Item]) -> Halves {
        let fits = |i: &Item, signs: bool| self.can_be(i, (self.side - ACTS) / 2.0, signs);
        // (the last of an odd number has a line of its own)
        let two = &all[..all.len() / 2 * 2];
        match () {
            _ if two.iter().all(|i| fits(i, true)) => Halves::Signs,
            _ if two.iter().all(|i| fits(i, false)) => Halves::Names,
            _ => Halves::None,
        }
    }

    /// Small buttons in two columns, the last of an odd number as wide as both. Where the names are too long for that they
    /// stand one below the other.
    pub(super) fn pairs(&self, all: &[&Item], of: impl Fn(&Item) -> Node) -> Node {
        let how = self.halves(all);
        let mut nodes: Vec<Node> = all.iter().map(|i| of(i).wide()).collect();
        if how == Halves::None {
            return column(nodes).gap(ACTS).wide();
        }
        if how == Halves::Names {
            nodes.iter_mut().for_each(|n| n.kids.retain(|k| !matches!(k.kind, Kind::Sign(..))));
        }
        let last = if nodes.len() % 2 == 1 { nodes.pop() } else { None };
        let two = (!nodes.is_empty()).then(|| grid(180.0, 2, nodes).gap(ACTS).wide());
        column(two.into_iter().chain(last).collect()).gap(ACTS).wide()
    }

    /// How high [`Self::pairs`] are, with what is between them and the next.
    pub(super) fn pairs_high(&self, all: &[&Item]) -> f32 {
        let how = self.halves(all);
        let high = |line: &[&Item]| {
            let w = if line.len() > 1 { (self.side - ACTS) / 2.0 } else { self.side };
            line.iter().map(|i| self.button_high(i, w, how != Halves::Names)).fold(0.0, f32::max) + ACTS
        };
        all.chunks(if how == Halves::None { 1 } else { 2 }).map(high).sum()
    }

    /// One setting: its name, and below it what is set. All of them are equally high, whatever they are.
    pub fn field(&self, e: &Entry) -> Node {
        let high = Len::Units(self.high);
        let sign = e.mark.as_ref().map(|(s, _)| sign(*s, 22.0).tone(Tone::Accent));
        let star = (e.changed && e.undo.is_none()).then(|| wusel_ui::node::sign(Sign::Star, 18.0).tone(Tone::Accent));
        let name = |s: &str| row([note(s).lines(1).brief().wide()].into_iter().chain(sign.clone()).chain(star.clone()).collect()).gap(6.0).wide();
        let (over, what) = match &e.value {
            // (a switch has its name in its box, or that would be empty)
            Value::Switch(_) => {
                let line = Node { holds: true, ..row(vec![label(&e.name).lines(1).brief().wide(), skin::control_of(e)]) };
                (name("\u{a0}"), line.gap(10.0).plate(Plate::Field))
            }
            Value::Press(says) => {
                let mut kids = vec![label(&e.name).lines(1).wide()];
                if !says.is_empty() {
                    kids.push(note(says).lines(1));
                }
                (name("\u{a0}"), press(e.id, row(kids)).plate(Plate::Button))
            }
            _ => (name(&e.name), skin::control_of(e)),
        };
        let what = what.height(high).wide().off(e.off).help(&e.help);
        let what = match skin::undo_of(e) {
            Some(back) => row(vec![what, back]).gap(8.0).wide(),
            None => what,
        };
        let mut kids = vec![over, what];
        if !e.note.is_empty() {
            kids.push(note(&e.note).lines(2).begun());
        }
        column(kids).gap(3.0).wide()
    }

    /// A choice with its name above it.
    pub fn choice(&self, k: &Pick) -> Node {
        self.field(&Entry::new(k.id, &k.name, &k.help, Value::Choice { names: k.names.clone(), at: k.at }))
    }

    /// Settings in so many columns, `w` units wide in all: a heading begins anew.
    pub fn fields(&self, all: &[Entry], columns: usize, w: f32) -> Node {
        let least = ((w - 20.0 * columns as f32) / columns as f32).clamp(180.0, 260.0);
        let mut kids: Vec<Node> = Vec::new();
        let mut now: Vec<Node> = Vec::new();
        let full = |now: &mut Vec<Node>| (!now.is_empty()).then(|| grid(least, columns, std::mem::take(now)).gap(self.gap).wide());
        for e in all {
            match &e.value {
                Value::Head => {
                    kids.extend(full(&mut now));
                    kids.push(skin::entry_alone(e));
                }
                _ => now.push(self.field(e)),
            }
        }
        kids.extend(full(&mut now));
        column(kids).gap(self.gap).wide()
    }

    /// The same as a line: the name at the left, and what is set at the right, always at the same place.
    pub fn line(&self, e: &Entry) -> Node {
        if let Value::Head = e.value {
            return skin::entry_alone(e);
        }
        let mut kids = vec![label(&e.name).lines(2).wide()];
        kids.extend(e.mark.as_ref().map(|(s, word)| skin::mark(*s, word)));
        if e.changed && e.undo.is_none() {
            kids.push(sign(Sign::Star, 22.0).tone(Tone::Accent));
        }
        let set = Len::Units(SET.min(self.room.w * 0.42));
        let n = match &e.value {
            Value::Press(says) => {
                // (only to be read: it leads nowhere)
                let leads = (!e.off).then(|| sign(Sign::Right, 20.0));
                kids.push(row([label(says).lines(1).right().wide()].into_iter().chain(leads).collect()).gap(10.0).width(set));
                press(e.id, row(kids))
            }
            // (the switch stands at the right edge of the field it would be)
            Value::Switch(_) => {
                kids.push(row(vec![space().height(Len::Fit).wide(), skin::control_of(e)]).width(set));
                Node { holds: true, ..row(kids) }
            }
            // (it is turned off beside it: each of the two is gone to by itself)
            Value::Slider { .. } if e.mute.is_some() => {
                let high = Len::Units(self.high.min(56.0).max(self.room.finger));
                let off = skin::mute_of(e).map(|n| n.height(high));
                let all = off.into_iter().chain([skin::control_of(e).height(high).wide()]).collect();
                kids.push(row(all).gap(8.0).width(set));
                row(kids)
            }
            _ => {
                kids.push(skin::control_of(e).width(set).height(Len::Units(self.high.min(56.0).max(self.room.finger))));
                Node { holds: true, ..row(kids) }
            }
        };
        let n = match skin::undo_of(e) {
            Some(back) => Node { kids: n.kids.into_iter().chain([back]).collect(), ..n },
            None => n,
        };
        skin::noted(n.gap(20.0).look("line"), e).least(0.0, self.high + 5.0).off(e.off).help(&e.help).wide()
    }

    /// How large a map is in the column at the right.
    pub(super) fn land_size(&self) -> (f32, f32) {
        let h = (self.side * LAND).min(self.room.h * 0.37);
        (self.side, h)
    }

    /// The picture of a map: nothing of it is cut off. A press shows it as large as the screen, if the page has that.
    /// Without one its place is there, with a question mark if the map is to be a surprise.
    pub fn land(&self, pic: Option<Pic>, covered: bool) -> Node {
        self.land_of(pic, covered, self.land_size().1)
    }

    fn land_of(&self, pic: Option<Pic>, covered: bool, h: f32) -> Node {
        let w = self.side;
        let pic = match pic {
            Some(p) => picture(p, w, h).fitted(Fit::Land),
            None if covered => column(vec![title("?").times(2.0).centered()]).align(Align::Center, Align::Center).plate(Plate::Card).width(Len::Units(w)).height(Len::Units(h)),
            None => return space().width(Len::Units(w)).height(Len::Units(h)),
        };
        let Some(large) = self.page.aside.iter().find(|i| i.id == behind("land")).filter(|_| !covered) else { return pic };
        stack(vec![pic, press(large.id, space()).plate(Plate::Quiet).help(&large.name)]).width(Len::Units(w)).height(Len::Units(h))
    }

    /// What there is to say about a thing: it moves in a window of its own, and begins at its top.
    pub fn words(&self, title: &str, text: &str) -> Vec<Node> {
        let mut kids = Vec::new();
        if !title.is_empty() {
            kids.push(head(title).lines(2).steady());
        }
        let own = self.page.id.at(5).at(id(title).0 as usize);
        kids.push(if text.is_empty() { space() } else { scroll(own, rich(text)).steady() });
        kids
    }

    /// In the place of a list with nothing in it.
    pub fn empty(&self, title: &str, text: &str) -> Node {
        let says = column(vec![head(title).lines(2).centered(), rich(text).centered()]).gap(10.0).most(640.0, 0.0);
        column(vec![says]).align(Align::Center, Align::Center).plate(Plate::Row).fill()
    }

    /// A field with a sign, a name and a line about it.
    pub fn tile(&self, i: &Item) -> Node {
        let mark = i.sign.map(|s| row(vec![sign(s, 46.0)]).align(Align::Center, Align::Center).look("mark-quiet").width(Len::Units(76.0)).height(Len::Units(76.0)));
        let mut words = vec![label(&i.name).lines(2)];
        if !i.note.is_empty() {
            words.push(note(&i.note).lines(2));
        }
        let kids = mark.into_iter().chain([column(words).gap(2.0).wide()]).collect();
        held(i, press(i.id, row(kids).gap(16.0)).plate(Plate::Button)).help(&i.help).least(0.0, 112.0).wide()
    }

    // ---- pages ----

    /// The tabs, and beside them what chooses among the things of the page; in two lines where one is too short.
    pub(super) fn top(&self, parts: &mut Parts, l: &mut Vec<Node>) {
        let tabs = parts.take_if(|p| matches!(&p.body, Body::Pick(k) if k.tabs));
        let tabs: Vec<&Pick> = tabs.iter().filter_map(|p| if let Body::Pick(k) = &p.body { Some(k) } else { None }).collect();
        // (each with the width it needs)
        let mut first: Vec<(f32, Node)> = tabs.iter().map(|k| (self.tabs_w(k) + 25.0, self.tabs(k, self.room.w))).collect();
        // (short names, such as the numbers of the games, may be narrower than usual before they take a line of their own)
        if let [one, other] = tabs[..] {
            let (left, many) = (self.room.w - self.tabs_w(one) - 25.0, other.names.len() as f32);
            if self.tabs_w(other) > left && many * (self.tab_least(other) + TABS + 1.0) <= left {
                first[1] = (left, self.tabs(other, left));
            }
        }
        let mut others: Vec<(f32, Node)> = Vec::new();
        // (what the fields with a long name would like to have more, and which they are)
        let mut long: Vec<(usize, f32)> = Vec::new();
        let mut typed = 0.0;
        const SLOTS: [&str; 12] = ["tabs", "game", "packs", "group", "kind", "folders", "device", "filter", "search", "code", "join", "host"];
        let button = |i: &Item| (front::wide(&i.name, Role::Label, self.theme) + 70.0 + BESIDE_IT, self.button(i));
        for p in parts.take_if(|p| SLOTS.contains(&p.slot)) {
            if let Body::Items(l) = &p.body {
                others.extend(l.items.iter().map(button));
                continue;
            }
            let n = match &p.body {
                Body::Pick(k) => {
                    let name = k.names.get(k.at).map_or(0.0, |n| front::wide(n, Role::Label, self.theme));
                    long.extend((name + 64.0 > 250.0).then_some((others.len(), (name + 64.0 - 250.0).min(90.0))));
                    self.drop(k).width(Len::Units(250.0))
                }
                Body::Search { id, text, hint } => {
                    typed = 240.0;
                    self.search(text, hint, *id).least(240.0, 0.0).wide()
                }
                b => opens(p.slot, b).least(250.0, self.high),
            };
            others.push((250.0 + BESIDE_IT, n));
        }
        // (one or two buttons have room there, too: what brings more of these things)
        for p in parts.take_if(|p| p.slot == "more" && count(&p.body) < 3 && !others.is_empty()) {
            if let Body::Items(l) = &p.body {
                others.extend(l.items.iter().map(button));
            }
        }
        // (they get it where that needs no line more, and a field to type in likes to be about twice as wide as it has to be)
        let sum = |all: &[(f32, Node)]| all.iter().map(|n| n.0).sum::<f32>();
        let (own, all, more) = (sum(&others), sum(&others) + sum(&first), long.iter().map(|n| n.1).sum::<f32>());
        if (if all <= self.room.w { all } else { own }) + more + typed <= self.room.w {
            for (at, w) in long {
                let n = &mut others[at];
                *n = (n.0 + w, n.1.clone().width(Len::Units(250.0 + w)));
            }
        }
        if !first.is_empty() && !others.is_empty() && first.iter().chain(&others).map(|n| n.0).sum::<f32>() <= self.room.w {
            first.push((0.0, space().width(Len::Units(13.0)).height(Len::Fit)));
            first.append(&mut others);
            l.push(row(first.into_iter().map(|n| n.1).collect()).gap(BESIDE_IT).wide());
            return;
        }
        self.in_lines(first, 25.0, l);
        self.in_lines(others, BESIDE_IT, l);
    }

    /// As many of these beside each other as there is room for, and the next ones in a line below: each is a line of the page,
    /// so that it is known how much is left ([`Self::below`]).
    fn in_lines(&self, all: Vec<(f32, Node)>, gap: f32, l: &mut Vec<Node>) {
        let (mut line, mut took) = (Vec::new(), 0.0);
        for (w, n) in all {
            if took + w > self.room.w + gap && !line.is_empty() {
                l.push(row(std::mem::take(&mut line)).gap(gap).wide());
                took = 0.0;
            }
            took += w;
            line.push(n);
        }
        if !line.is_empty() {
            l.push(row(line).gap(gap).wide());
        }
    }

    /// What has no place of its own: small buttons below the rest, or one for all of it.
    pub(super) fn rest(&self, parts: &mut Parts) -> Option<Node> {
        let all: Vec<&Part> = parts.0.drain(..).filter(|p| !matches!(p.body, Body::Explain(_))).collect();
        if all.is_empty() {
            return None;
        }
        let few = all.iter().map(|p| if let Body::Items(l) = &p.body { l.items.len() } else { 9 }).sum::<usize>() <= 4;
        if !few {
            return Some(opens_all(&all).least(70.0, self.high));
        }
        let items = all.iter().filter_map(|p| if let Body::Items(l) = &p.body { Some(l.items.iter()) } else { None }).flatten();
        Some(turning(items.map(|i| self.button(i)).collect()).gap(10.0))
    }

    /// The same below the settings, with `h` units for both: one button opens all of it where several lines of buttons would
    /// leave the settings no room.
    fn rest_under(&self, parts: &mut Parts, h: f32) -> Option<Node> {
        let items = parts.0.iter().filter_map(|p| if let Body::Items(l) = &p.body { Some(l.items.iter()) } else { None }).flatten();
        let (mut lines, mut used) = (1.0, 0.0);
        for w in items.map(|i| front::wide(&i.name, Role::Label, self.theme) + 70.0) {
            if used > 0.0 && used + w > self.left {
                (lines, used) = (lines + 1.0, 0.0);
            }
            used += w + 10.0;
        }
        let some = 2.0 * self.room.finger.max(self.theme.target) + 12.0;
        if lines > 1.0 && some + lines * (self.high + 10.0) > h {
            let all: Vec<&Part> = parts.0.drain(..).filter(|p| !matches!(p.body, Body::Explain(_))).collect();
            return Some(opens_all(&all).least(70.0, self.high));
        }
        self.rest(parts)
    }

    /// The column at the right, `h` units high: the map, its name, what there is to say, and the buttons at its lower end.
    pub(super) fn beside(&self, parts: &mut Parts, pictured: bool, covered: bool, h: f32) -> Node {
        // (what is chosen for it stands right above the button that begins)
        let chosen = parts.take_if(|p| ["level", "difficulty", "preset"].contains(&p.slot) && matches!(p.body, Body::Pick(_)));
        let chosen: Vec<Node> = chosen.iter().filter_map(|p| if let Body::Pick(k) = &p.body { Some(self.choice(k)) } else { None }).collect();
        let act = parts.take("act").or_else(|| parts.take("main"));
        let mut buttons = if let Some(Body::Items(l)) = act.map(|p| &p.body) { Some(l.clone()) } else { None };
        // (so many that they leave no room for the words: the small ones move with them)
        let mut moved = None;
        let some = 2.0 * self.room.finger.max(self.theme.target) + 12.0;
        let choices = self.choices_high(chosen.len());
        if let Some(l) = buttons.as_mut().filter(|l| self.acts_high(l) > (h * 0.6).min(h - choices - some)) {
            let (stay, small): (Vec<Item>, Vec<Item>) = l.items.iter().cloned().partition(|i| i.rank == Rank::Main || i.name.ends_with('…'));
            if !stay.is_empty() && !small.is_empty() {
                moved = Some(Items { items: small.into(), ..l.clone() });
                l.items = stay.into();
            }
        }
        let acts = buttons.as_ref().map_or(0.0, |l| self.acts_high(l)) + choices;
        let mut kids = Vec::new();
        let mut words = vec![space()];
        if let Some(Body::Story { title, text, pic }) = parts.take("story").map(|p| &p.body) {
            // (two lines of a name, and a few of what is said)
            let says = if title.is_empty() { 0.0 } else { 2.0 * self.letters(Role::Head) + 12.0 } + if text.is_empty() { 12.0 } else { some };
            let land = if pictured { self.land_size().1 } else { 0.0 };
            let least = land + 16.0 + says + acts;
            // (with little room the picture is a little lower, and with less all of it moves, but for the buttons)
            let lower = if least - h <= land * 0.25 { (least - h).max(0.0) } else { 0.0 };
            if pictured {
                kids.push(self.land_of(*pic, covered && pic.is_none(), land - lower));
            }
            if least - lower > h || moved.is_some() {
                kids.extend((!title.is_empty()).then(|| head(title).lines(2)));
                kids.extend((!text.is_empty()).then(|| rich(text)));
                kids.extend(moved.take().map(|l| self.acts(&l)));
                let own = self.page.id.at(6).at(id(title).0 as usize);
                words = vec![scroll(own, column(std::mem::take(&mut kids)).gap(12.0))];
            } else {
                words = self.words(title, text);
            }
        }
        kids.extend(words);
        if !chosen.is_empty() {
            kids.push(if chosen.len() > 1 { grid(180.0, 2, chosen).gap(10.0).wide() } else { column(chosen).wide() });
        }
        // (there are no words that they could move with)
        kids.extend(moved.map(|l| self.acts(&l)));
        kids.extend(act.map(|p| buttons.as_ref().map_or_else(|| skin::part(&p.body, self.room), |l| self.acts(l))));
        column(kids).gap(12.0).width(Len::Units(self.side)).tall()
    }

    /// How high so many choices above the buttons are, with what is between them and the next.
    fn choices_high(&self, n: usize) -> f32 {
        n.div_ceil(2) as f32 * (self.high + self.letters(Role::Note) + 16.0)
    }

    /// What [`Self::beside`] needs of the height for what never moves.
    pub(super) fn stays(&self, parts: &Parts) -> f32 {
        let chosen = parts.0.iter().filter(|p| ["level", "difficulty", "preset"].contains(&p.slot) && matches!(p.body, Body::Pick(_))).count();
        let acts = parts.0.iter().find(|p| p.slot == "act").map_or(0.0, |p| if let Body::Items(l) = &p.body { self.acts_high(l) } else { 0.0 });
        self.choices_high(chosen) + acts
    }

    /// How high a line of such letters is.
    fn letters(&self, r: Role) -> f32 {
        let look = &self.theme.texts[r as usize];
        look.size * look.line
    }

    pub(super) fn two(&self, left: Node, right: Node) -> Node {
        row(vec![left.fill(), right]).gap(25.0).align(Align::Start, Align::Start).fill()
    }

    fn list(&self, parts: &mut Parts) -> Vec<Node> {
        let mut out: Vec<Node> = heading(self.page, Vec::new()).into_iter().collect();
        self.top(parts, &mut out);
        // (the button of a page whose list may be empty is none)
        let list = parts.take("list").or_else(|| if &*self.page.kind == "ranked" { None } else { parts.take("main") });
        let left = match list.map(|p| &p.body) {
            Some(Body::Items(l)) => lines(l, self.left - BAR),
            Some(b) => skin::part(b, &Room { w: self.left, h: self.room.h - 2.0 * self.high, ..*self.room }),
            // (the words stand in its place, and there is nothing beside them)
            None => match parts.take("story").map(|p| &p.body) {
                Some(Body::Story { title, text, .. }) => self.empty(title, text),
                _ => space(),
            },
        };
        // (of these nothing has a picture, or not everything)
        let shown = |p: &&Part| matches!(&p.body, Body::Story { pic: Some(_), .. });
        let pictured = list.is_some() && !["ranked", "minds", "my-reports"].contains(&&*self.page.kind) && (!["map-sources", super::AFTER, super::AFTER_IT].contains(&&*self.page.kind) || self.page.parts.iter().any(|p| shown(&p)));
        let right = self.beside(parts, pictured, false, self.below(&out));
        let rest = self.rest(parts);
        out.push(self.two(column([left].into_iter().chain(rest).collect()).gap(12.0), right));
        out
    }

    fn settings(&self, parts: &mut Parts) -> Vec<Node> {
        let mut out: Vec<Node> = heading(self.page, Vec::new()).into_iter().collect();
        self.top(parts, &mut out);
        let Some(main) = parts.take("main") else {
            // (nothing can be set here, and the words say why)
            if let Some(Body::Story { title, text, .. }) = parts.take("story").map(|p| &p.body) {
                out.push(self.empty(title, text));
            }
            return out;
        };
        // (what holds for all of them stands below them)
        let more = parts.take_if(|p| p.slot == "rules" && matches!((&p.body, &main.body), (Body::Options(_), Body::Options(_))));
        let more = more.iter().flat_map(|p| if let Body::Options(o) = &p.body { o.iter() } else { [].iter() });
        let left = match &main.body {
            Body::Options(all) => self.fields(&all.iter().chain(more).cloned().collect::<Vec<_>>(), if self.left > 1100.0 { 3 } else { 2 }, self.left - BAR),
            b => skin::part(b, self.room),
        };
        // (whoever wants to be surprised by the map sees none; one that is being made needs a moment)
        let preview = |e: &Entry| e.id == id("key-preview") && matches!(e.value, Value::Switch(false));
        let covered = matches!(&main.body, Body::Options(all) if all.iter().any(preview));
        // (an empty map looks like any other)
        let right = self.beside(parts, self.page.id != id("new-map") && !["new-map", "duel"].contains(&&*self.page.kind), covered, self.below(&out));
        let small = self.rest_under(parts, self.below(&out));
        let left = column([scroll(self.page.id.at(2), left)].into_iter().chain(small).collect());
        out.push(self.two(left.gap(12.0), right));
        out
    }

    fn all_lines(&self, parts: &mut Parts) -> Vec<Node> {
        let search = parts.take("search").and_then(|p| if let Body::Search { id, text, hint } = &p.body { Some(self.search(text, hint, *id).least(420.0, 0.0)) } else { None });
        let mut out: Vec<Node> = heading(self.page, search.into_iter().collect()).into_iter().collect();
        self.top(parts, &mut out);
        if let Some(p) = parts.take("main") {
            let all = match &p.body {
                Body::Options(all) => column(all.iter().map(|e| self.line(e)).collect()).gap(6.0).wide(),
                b => skin::part(b, self.room),
            };
            out.push(scroll("options", all));
        } else if let Some(Body::Story { title, text, .. }) = parts.take("story").map(|p| &p.body) {
            out.push(self.empty(title, text));
        }
        let act = parts.take("act").and_then(|p| if let Body::Items(l) = &p.body { Some(self.acts(l).width(Len::Units(self.side))) } else { None });
        let rest = self.rest(parts);
        if act.is_some() || rest.is_some() {
            out.push(row([rest.unwrap_or_else(|| space().height(Len::Fit)).wide()].into_iter().chain(act).collect()).gap(25.0).wide());
        }
        out
    }

    fn tiles(&self, parts: &mut Parts) -> Vec<Node> {
        let mut out: Vec<Node> = heading(self.page, Vec::new()).into_iter().collect();
        let mut kids = Vec::new();
        if let Some(Body::Items(l)) = parts.take("main").map(|p| &p.body) {
            let groups = l.parted();
            let of = |(name, all): &(Rc<str>, Items)| {
                let mut kids: Vec<Node> = (!name.is_empty()).then(|| head(name).lines(1)).into_iter().collect();
                kids.extend(all.items.iter().map(|i| self.tile(i)));
                column(kids).gap(15.0).width(Len::Fill(1.0))
            };
            kids.push(match groups.len() {
                0 | 1 => grid(360.0, 3, l.items.iter().map(|i| self.tile(i)).collect()).gap(20.0),
                _ => row(groups.iter().map(of).collect()).gap(25.0).align(Align::Start, Align::Start),
            });
        }
        // what is new, below all of them, and the way to the rest of it
        if let Some(Body::Story { title, text, .. }) = parts.take("story").map(|p| &p.body) {
            let mut line = vec![column(vec![head(title).lines(1), rich(text)]).gap(6.0).wide()];
            if let Some(Body::Items(l)) = parts.take("act").map(|p| &p.body) {
                line.extend(l.items.iter().map(|i| self.button(i).own(Align::End)));
            }
            kids.push(row(line).gap(25.0).plate(Plate::Card).wide());
        }
        kids.extend(self.rest(parts));
        out.push(scroll(self.page.id.at(2), column(kids).gap(25.0)));
        out
    }

    /// The table of the players, with each thing somebody can choose there as a field.
    fn players(&self, t: &People) -> Node {
        fn field(mut n: Node) -> Node {
            if n.press && n.plate == Some(Plate::Quiet) {
                n.kids.push(sign(Sign::Down, 16.0).tone(Tone::Note));
                return n.plate(Plate::Field);
            }
            n
        }
        // (with all of its rows: what is around it moves where there is no room for them)
        let mut all = skin::people(t).height(Len::Fit).most(0.0, 10_000.0);
        for row in &mut all.kids {
            row.kids = std::mem::take(&mut row.kids).into_iter().map(field).collect();
        }
        all
    }

    fn around_players(&self, parts: &mut Parts) -> Vec<Node> {
        // the code to tell others stands beside the name
        let door: Vec<Node> = match parts.take("door").map(|p| &p.body) {
            Some(Body::Items(l)) => l.items.iter().map(|i| self.button(i)).collect(),
            _ => Vec::new(),
        };
        let mut out: Vec<Node> = heading(self.page, door).into_iter().collect();
        // at the left what is agreed, and the players
        let (mut all, mut presses): (Vec<Entry>, Vec<Entry>) = (Vec::new(), Vec::new());
        for slot in ["rules", "level", "open"] {
            match parts.take(slot).map(|p| &p.body) {
                Some(Body::Options(o)) => o.iter().for_each(|e| if let Value::Press(_) = e.value { presses.push(e.clone()) } else { all.push(e.clone()) }),
                Some(Body::Pick(k)) => all.push(Entry::new(k.id, &k.name, &k.help, Value::Choice { names: k.names.clone(), at: k.at })),
                _ => {}
            }
        }
        let mut left = Vec::new();
        if !all.is_empty() {
            left.push(self.fields(&all, 3, self.left - BAR));
        }
        match parts.take("people").map(|p| &p.body) {
            Some(Body::People(t)) => left.push(self.players(t)),
            Some(b) => left.push(skin::part(b, self.room)),
            None => {}
        }
        if let Some(Body::Story { title, text, .. }) = parts.take("story").map(|p| &p.body) {
            left.push(column(vec![head(title).lines(2), rich(text)]));
        }
        let left = scroll(self.page.id.at(3), column(left).gap(self.gap));
        // at the right the map, and what is said
        let mut right = Vec::new();
        let mut ways: Vec<Item> = Vec::new();
        let mut said = 1.0;
        if let Some(Body::Items(l)) = parts.take("map").map(|p| &p.body)
            && let Some(i) = l.items.first()
        {
            right.push(self.land(i.pic, false).id(l.id));
            let mut words = vec![head(&i.name).lines(1).brief()];
            if !i.note.is_empty() {
                said = (front::wide(&i.note, Role::Note, self.theme) / self.side).ceil().clamp(1.0, 3.0);
                words.push(skin::note_of(i, said as u16));
            }
            right.push(column(words).gap(2.0).wide());
            ways.extend(self.page.aside.iter().filter(|a| a.id == i.id).map(|a| Item { help: i.help.clone(), ..a.clone() }));
        }
        ways.extend(presses.iter().map(|e| {
            let says = if let Value::Press(s) = &e.value { format!("{} {s}", e.help) } else { String::new() };
            Item { help: says.trim().into(), rank: Rank::Small, ..Item::new(e.id, &e.name) }
        }));
        if let Some(Body::Items(l)) = parts.take("more").map(|p| &p.body) {
            ways.extend(l.items.iter().cloned());
        }
        let ways: Vec<&Item> = ways.iter().collect();
        right.push(self.pairs(&ways, |i| self.button(i)));
        let (chat, say, act) = (parts.take("chat"), parts.take("say"), parts.take("act"));
        let rest = self.rest(parts);
        // (with little room all of it moves, but for the button of the page)
        let lines = usize::from(rest.is_some()) + usize::from(say.is_some());
        let acts = if let Some(Body::Items(l)) = act.map(|p| &p.body) { self.acts_high(l) } else { 0.0 };
        let least = self.land_size().1 + 60.0 + 31.0 * said + self.pairs_high(&ways) + lines as f32 * (self.high + ACTS) + if chat.is_some() { 2.0 * self.room.finger.max(64.0) + 20.0 } else { 0.0 } + acts;
        let low = self.room.h < 760.0 || least > self.below(&out);
        right.extend(rest);
        if let Some(Body::Story { text, .. }) = chat.map(|p| &p.body) {
            let said = scroll(self.page.id.at(4), rich(text)).at_end();
            right.push(column(vec![said]).plate(Plate::Row).wide().height(if low { Len::Units(150.0) } else { Len::Fill(1.0) }));
        } else if !low {
            right.push(space());
        }
        if let Some(Body::Search { id, text, hint }) = say.map(|p| &p.body) {
            right.push(field(text, hint, 120).id(*id).height(Len::Units(self.high)).wide());
        }
        let mut right = if low { vec![scroll(self.page.id.at(6), column(right).gap(10.0))] } else { right };
        right.extend(act.map(|p| if let Body::Items(l) = &p.body { self.acts(l) } else { skin::part(&p.body, self.room) }));
        out.push(self.two(left, column(right).gap(10.0).width(Len::Units(self.side)).tall()));
        out
    }
}

/// What stands on a page of these, from its name down. `room`: inside its frame.
pub(super) fn body(page: &Page, parts: &mut Parts, room: &Room, theme: &Theme) -> Vec<Node> {
    let b = Blocks::new(page, room, theme);
    // (what something does is told to whoever is at it)
    parts.take_if(|p| matches!(p.body, Body::Explain(_)));
    let mut out = match shape(page) {
        Some(Shape::List) => b.list(parts),
        Some(Shape::Fields) => b.settings(parts),
        Some(Shape::Tiles) => b.tiles(parts),
        Some(Shape::Match) => b.around_players(parts),
        Some(Shape::Other) => others::body(&b, parts),
        Some(Shape::Lines) | None => b.all_lines(parts),
    };
    // (nothing of a page is lost)
    out.extend(b.rest(parts));
    out
}
