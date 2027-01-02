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
/// behind the page ([`Theme::painted_name`]). `sign`: our own, for the line that says which version this is.
pub fn arrange(page: &Page, room: &Room, theme: &Theme, logo: Option<Id>, sign: Option<Id>) -> Node {
    let other = page.alike.as_ref();
    let of = |page, other, block| arrange_at(page, other, block, (room, theme), (logo, sign));
    let block = other.filter(|o| o.leads).map(|o| of(&o.page, Some(page), None).1);
    of(page, other.map(|o| &*o.page), block).0
}

/// Where the entries of a page stand: how wide each is and how high, and where the first begins.
#[derive(Clone, Copy)]
struct Block {
    broad: f32,
    high: f32,
    y: f32,
    /// How much of the page they take: another page with fewer of them has as many columns.
    tall: f32,
    /// And where the quiet ones begin.
    few: f32,
    small_name: bool,
}

/// `other`: [`Page::alike`]. `block`: where that one has its entries, if it leads.
fn arrange_at(page: &Page, other: Option<&Page>, block: Option<Block>, (room, theme): (&Room, &Theme), (logo, own): (Option<Id>, Option<Id>)) -> (Node, Block) {
    let mut s = Start::with(page, other);
    (s.signs, s.size, s.letters) = (true, (34.0, 34.0), Role::Head);
    let mut stage = Stage::new(room);
    let (low, slim) = (room.h < 760.0, room.w < 1000.0);
    // (a phone lying on its side, whose buttons are high for a finger)
    let flat = low || room.touch && room.h < 900.0;
    // what is seldom needed stands quietly below the others, two in a line, and at the lower edge the two ways that lead away from
    // here: to another game, or back, at the left, and out of the program at the right. Where the page is low all of it is one line.
    let mut few: Vec<&Item> = Vec::new();
    let (mut foot, mut trial) = ([None, None], None);
    if s.is_tidy() {
        few.append(&mut s.small);
        foot = s.foot();
        s.last.clear();
        // (what is still being tried out: small, above that edge, or beside the version)
        trial = few.iter().position(|i| i.sign == Some(Sign::Trial)).map(|n| few.remove(n));
        if flat {
            few.splice(0..0, foot.iter_mut().filter_map(Option::take));
        }
    }
    let edge = if low || slim { 16.0 } else { 44.0 };
    let gap = if low { 8.0 } else { 12.0 };

    let as_wide = |i: &Item| wide(&i.name, Role::Label, theme) + 30.0 + theme.gap + 34.0 + if i.badge.is_empty() { 0.0 } else { 30.0 };
    let its_few: Vec<&Item> = s.alike.iter().filter(|a| a.is_tidy() && !flat && !slim).flat_map(|a| a.small.iter().copied()).filter(|i| i.sign != Some(Sign::Trial)).collect();
    let widest = few.iter().chain(&its_few).map(|i| as_wide(i)).fold(30.0 + theme.gap + 34.0, f32::max);
    // (two of them side by side are as wide as one of the others; where there is room every page of
    // this kind has the same width, so that nothing moves from one to the next)
    let least_broad = if slim { 440.0f32 } else { 600.0 };
    let broad = s.broad(least_broad.max(2.0 * widest + 8.0), 1.0, theme).min(room.w - 2.0 * edge).min(760.0);
    let x = if slim { (room.w - block.map_or(broad, |b| b.broad)) / 2.0 } else { edge };
    let (version, news) = s.told();
    let top = edge * 0.6;
    // (a small screen has what is new above the name)
    let above = if slim && flat && (version.or(news).is_some() || s.alike.as_ref().is_some_and(|a| a.news.is_some())) { 60.0 + gap } else { 0.0 };
    let name = if low { 84.0 } else { 150.0 };
    let party_high = if s.party.is_some() { 176.0 } else { 0.0 };
    let from = top + above + name + gap;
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
        let columns = [few.len(), half, 2].into_iter().find(|n| *n > 0 && (widest + 8.0) * *n as f32 - 8.0 <= wide * AIR).unwrap_or(1);
        let lines = few.len().div_ceil(columns) as f32;
        (columns, if few.is_empty() { 0.0 } else { lines * (few_high + 8.0) + 2.0 * gap })
    };
    // (the lower edge: the ways away)
    let foot_high = 44f32.max(room.finger);
    let has_foot = !flat && s.is_tidy();
    // (a line above that edge has what is tried out and what is new; its room is always there, so that nothing moves, but on a
    // narrow page, where a painted name takes much of it, only if there is something in it)
    let line_above = trial.is_some() || version.and(news).is_some() || !slim || room.named.is_none();
    let lines = if line_above { 2.0 } else { 1.0 };
    let foot_room = if has_foot { lines * foot_high + 10.0 + CORNER } else { 0.0 };
    // the last match, with its picture where there is room for that: beside the others, which are
    // narrower then if they need two columns, and never over them
    let last = s.all.iter().position(|i| i.id == id("continue") && i.pic.is_some());
    let last = last.filter(|_| room.w >= 1240.0 && room.h >= 640.0).map(|n| (n, s.all.remove(n)));
    let beside = right - x - 24.0;
    let half = ((beside - gap) / 2.0).floor().min(broad);
    let one = (s.all.len() + s.last.len()) as f32 * (least + gap + 1.0) + small + 24.0 <= to - from - quiet(broad, beside).1 - foot_room;
    let (mut last, broad) = match last {
        Some(l) if one && beside >= broad => (Some(l), broad),
        Some(l) if !one && half >= s.broad(300.0, 1.0, theme) => (Some(l), half),
        Some((n, i)) => {
            s.all.insert(n, i);
            (None, broad)
        }
        None => (None, broad),
    };
    // (who is here takes the room of the last match, if there is none)
    let party = flat && !slim && last.is_none() && s.party.is_some() && half >= s.broad(300.0, 1.0, theme);
    let mut broad = block.map_or(if party { half } else { broad }, |b| b.broad);
    let mut lines = (s.all.len() + s.last.len()) as f32;
    let full = room.w - 2.0 * edge;
    let in_line = few.iter().map(|i| as_wide(i) + 8.0).sum::<f32>() - 8.0;
    // for so many entries of this width, and with the last match beside them or not: how wide they may
    // stand, the columns and the height of the quiet ones, and how high the entries are at least
    // (`tight`: the quiet ones all in one line, each only as wide as its name needs it)
    let stands = |broad: f32, lines: f32, aside: bool, tight: bool| {
        let most = if slim { broad } else if aside || party { beside } else { full };
        let most = most.min(2.0 * broad + gap);
        let wide = if aside { beside } else if flat && !slim { full } else { most };
        let (columns, below) = if tight && in_line <= wide { (few.len(), few_high + 2.0 * gap) } else { quiet(broad, wide) };
        let rows = (lines / ((most + gap) / (broad + gap) + 0.01).floor().max(1.0)).ceil();
        (most, columns, below + foot_room, rows * (least.ceil() + gap + 1.0) - gap + small)
    };
    // a painted name does not get smaller: nothing lies over it as long as all entries have room below it
    let named = room.named.filter(|_| logo.is_none()).map(|r| r.bottom() + above);
    let fits = |broad: f32, lines: f32, aside: bool, tight: bool| {
        let (_, _, below, tall) = stands(broad, lines, aside, tight);
        named.is_some_and(|n| to - below - n >= tall)
    };
    // (in two columns over all of the page if need be, the last match among them)
    let mut tight = false;
    if named.is_some() && block.is_none() && flat && !slim && !party && (last.is_none() || s.party.is_none()) && !fits(broad, lines, last.is_some(), false) {
        let half = ((full - gap) / 2.0).floor().min(660.0);
        if let Some((n, i)) = last {
            s.all.insert(n, i);
        }
        let all = (s.all.len() + s.last.len()) as f32;
        let way = [false, !few.is_empty()].into_iter().find(|t| half >= s.broad(300.0, 1.0, theme) && fits(half, all, false, *t));
        match (way, last) {
            (Some(t), _) => (broad, lines, last, tight) = (half, all, None, t),
            (None, Some((n, _))) => {
                s.all.remove(n);
            }
            _ => {}
        }
    }
    let named = named.filter(|_| fits(broad, lines, last.is_some(), tight));
    // (what is new stands at the upper edge, on a narrow page below a painted name)
    let news_at = named.filter(|_| slim).map_or(top, |n| n - above);
    let (most, columns, below, tall) = stands(broad, lines, last.is_some(), tight);
    let to = to - below;
    // (a phone whose entries need one more line than there is: the name makes room for it, and stays
    // large everywhere else)
    let smaller = 84.0;
    let small_name = block.map_or(flat && !low && to - from < tall, |b| b.small_name);
    let (name, from) = if small_name { (smaller, from - (name - smaller)) } else { (name, from) };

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
    let mut high = 0.0;
    let dress = |i: &Item, n: Node| n.plate(if i.rank == Rank::Main && i.id == id("continue") { Plate::Main } else { Plate::Button });
    let mut placed = |first: f32| {
        high = ((to - first - small - 24.0) / lines.max(1.0) - gap - 1.0).clamp(least, least.max(82.0));
        high = block.map_or(high, |b| high.min(b.high));
        let (list, wide, needed) = s.entries(page.id.at(1), (broad, high), (gap, 0.0), (most, block.map_or(to - first, |b| b.tall.min(to - first))), theme, dress);
        (list, wide, needed, (from + ((to - from - needed) * 0.3).max(0.0)).max(first))
    };
    // (they only make room for the painted name where they would lie over it)
    let (list, wide, needed, y) = match (placed(from), named) {
        (at, Some(n)) if at.3 < n => placed(n.max(from)),
        (at, _) => at,
    };
    let y = block.map_or(y, |b| b.y.min(to - needed).max(from.min(y)));
    stage.put(list, x, y, wide, needed);
    let step = high.ceil() + gap.ceil() + 1.0;
    // the quiet ones: below all there is, on this page and on the one that takes its place
    let few_room = below - foot_room;
    // (the way back is none of them, and they may stand in columns, too)
    let across = ((most + gap) / (broad + gap) + 0.01).floor().max(1.0);
    let its = s.alike.as_ref().map_or(0.0, |a| {
        let n = a.all.iter().filter(|i| i.id != BACK).count() as f32;
        let one = n * step - gap;
        if y + one <= to { one } else { (n / across).ceil() * step - gap }
    });
    let few_at = match block {
        Some(b) => b.few.max(y + needed + 2.0 * gap),
        None => y + needed.max(its.min(to - y)) + 2.0 * gap,
    };
    if !few.is_empty() {
        let need = (widest + 8.0) * columns as f32 - 8.0;
        let of = |i: &&Item| {
            let n = s.button(i).look("dark").height(Len::Units(few_high));
            // (as wide as each other, if that has room)
            if tight && need > full { n.width(Len::Fill(as_wide(i))) } else { n.wide() }
        };
        let line = |some: &[&Item]| {
            // (one alone is as wide as two)
            row(some.iter().map(of).collect()).gap(8.0)
        };
        let columns = if flat { columns } else { columns.clamp(1, 2) };
        let lines = few.chunks(columns).map(line).collect();
        // (as wide as the others, if the names only nearly fit: there is some air in them)
        let wide = if need <= wide.max(broad) * AIR { wide.max(broad) } else { need };
        stage.put(column(lines).gap(8.0), x, few_at, wide.min(if last.is_some() { beside } else if tight { full } else { room.w }), few_room - 2.0 * gap);
    }
    let foot_at = room.h - edge * 0.4 - foot_high - if has_foot { CORNER } else { 0.0 };
    let news_loud = 58f32.max(room.finger);
    // which version this is, with our sign, and what somebody has to read
    let high_told = if has_foot { foot_high } else { news_loud };
    let told = || {
        let on = |i: &Item, what: Vec<Node>| acts(i, press(i.id, row(what).gap(8.0)).look(if has_foot { "version" } else { "dark" })).height(Len::Units(high_told));
        let this = version.map(|i| {
            let mut what: Vec<Node> = own.filter(|_| i.id == id("which-version")).into_iter().map(|p| picture(p, 24.0, 24.0)).collect();
            what.push(note(&i.name).times(0.9).lines(1));
            (on(i, what), self::wide(&i.name, Role::Note, theme) * 0.9 + 60.0)
        });
        let new = news.map(|i| {
            let what = vec![label(&i.name).tone(Tone::Accent).lines(1), sign(i.sign.filter(|_| version.is_none()).unwrap_or(Sign::Right), 22.0)];
            (on(i, what), self::wide(&i.name, Role::Label, theme) + 60.0)
        });
        let tried = trial.map(|i| {
            let what = vec![note(&i.name).tone(Tone::Ink).lines(1), note(&i.note).times(0.86).tone(Tone::Accent).lines(1)];
            (on(i, what), self::wide(&i.name, Role::Note, theme) + self::wide(&i.note, Role::Note, theme) * 0.86 + 76.0)
        });
        (this, new, tried)
    };
    if has_foot {
        let across = wide.min(broad);
        stage.put(space().look("rule"), x, foot_at - 5.0, across, RULE);
        let way = |i: Option<&Item>, at: f32| match i {
            Some(i) => {
                let what = vec![sign(s.sign_of(i), 22.0), label(&i.name).role(s.letters).times(0.72).lines(1)];
                acts(i, press(i.id, row(what).gap(8.0)).look("version")).height(Len::Units(foot_high)).anchor(at, 0.5)
            }
            None => space().anchor(at, 0.5),
        };
        // (the version always stands in the corner)
        let (this, new, tried) = told();
        if let Some((n, w)) = this {
            stage.put(row(vec![n.height(Len::Units(CORNER)), space().wide()]), x, room.h - edge * 0.3 - CORNER, w.max(across), CORNER);
        }
        stage.put(stack(vec![way(foot[0], 0.0), way(foot[1], 1.0)]), x, foot_at, across, foot_high);
        let above: Vec<Node> = tried.into_iter().chain(new).map(|n| n.0).collect();
        if !above.is_empty() {
            stage.put(row(above).gap(18.0).align(Align::Center, Align::Center), x, foot_at - 6.0 - foot_high, across, foot_high);
        }
    }

    let free = !slim && right >= x + wide + 24.0;
    // (who is here stands above such a line)
    let above = if flat && !slim && last.is_none() { below } else { 0.0 };
    if let Some((_, i)) = last {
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
        // (as high as the name of the game)
        let y = top + if flat && version.or(news).is_some() { news_loud + gap } else { 0.0 };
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
    // (where there is no such edge both stand at the upper one)
    if !has_foot && version.or(news).or(trial).is_some() {
        let (this, new, tried) = told();
        // (the version has its place at the edge, whatever stands beside it)
        let mut all: Vec<(Node, f32)> = tried.into_iter().chain(new).chain(this).collect();
        if slim {
            all.reverse();
        }
        let w = (all.iter().map(|x| x.1 + 14.0).sum::<f32>()).min(room.w - 2.0 * edge);
        let mut kids: Vec<Node> = all.into_iter().map(|x| x.0).collect();
        kids.insert(if slim { kids.len() } else { 0 }, space().wide());
        stage.put(row(kids).gap(14.0).align(Align::Center, Align::Start), if slim { edge } else { room.w - edge - w }, news_at, w, news_loud);
    }
    (stage.done(), Block { broad, high, y, tall: needed, few: few_at, small_name })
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
    /// Which version this is, if that stands beside the news.
    version: Option<&'a Item>,
    pub party: Option<&'a Party>,
    /// What [`Page::alike`] has, to be as wide as that.
    pub alike: Option<Box<Start<'a>>>,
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
            version: None,
            party: None,
            alike: None,
        };
        for p in &page.parts {
            match &p.body {
                Body::Items(l) if p.slot == "news" => {
                    s.news = l.items.last();
                    s.version = l.items.first().filter(|_| l.items.len() > 1);
                }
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

    /// The same beside the page that takes its place.
    pub fn with(page: &'a Page, other: Option<&'a Page>) -> Start<'a> {
        let mut s = Start { alike: other.map(|o| Box::new(Start::of(o))), ..Start::of(page) };
        // (a page with nothing but its entries stands as the one it takes the place of)
        if !s.tidy && s.alike.as_ref().is_some_and(|a| a.tidy) {
            s.tidy = true;
            if let Some(n) = s.all.iter().position(|i| i.id == BACK) {
                s.last.push(s.all.remove(n));
            }
        }
        s
    }

    /// The same for a page as it is, with [`Page::alike`].
    pub fn both(page: &'a Page) -> Start<'a> {
        Start::with(page, page.alike.as_ref().map(|a| &*a.page))
    }

    /// The page that says where the entries of this one stand, if it is not this one itself.
    pub fn leader(&self, page: &Page) -> Option<&Start<'a>> {
        self.alike.as_deref().filter(|_| page.alike.as_ref().is_some_and(|a| a.leads))
    }

    /// The ways away from a page: to another game, or back, and out of the program.
    fn foot(&self) -> [Option<&'a Item>; 2] {
        let back = self.last.iter().copied().find(|i| i.id == BACK).or(self.switch);
        [back, self.last.iter().copied().find(|i| i.id != BACK)]
    }

    /// Which version this is, and what somebody has to read.
    fn told(&self) -> (Option<&'a Item>, Option<&'a Item>) {
        match (self.version, self.news) {
            (Some(v), n) => (Some(v), n),
            (None, Some(n)) if n.rank == Rank::Main => (None, Some(n)),
            (None, n) => (n, None),
        }
    }

    /// Its sign: what leads away has the arrow of the way back.
    fn sign_of(&self, i: &Item) -> Sign {
        if self.switch.is_some_and(|s| s.id == i.id) { Sign::Left } else { i.sign.unwrap_or(Sign::Right) }
    }

    /// An entry that stands for itself, as those in the list look.
    fn button(&self, i: &Item) -> Node {
        let mut what = vec![sign(self.sign_of(i), 30.0), label(&i.name).role(self.letters).times(0.84).lines(1).centered().wide()];
        // (what is still being tried out says so)
        if i.sign == Some(Sign::Trial) && !i.note.is_empty() {
            what.push(note(&i.note).tone(Tone::Accent).lines(1));
        }
        if !i.badge.is_empty() {
            what.push(label(&i.badge).tone(Tone::Accent).lines(1));
        }
        let what = row(what);
        acts(i, press(i.id, what).plate(Plate::Button))
    }

    /// What the way to another game takes below the name of this one, here or on the page that takes the place of this.
    pub fn below_the_name(&self) -> f32 {
        let there = |s: &Start| s.switch.is_some();
        if there(self) || self.alike.as_deref().is_some_and(there) { SWITCH_BELOW } else { 0.0 }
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
        // (what stands quietly below them is no button there)
        let its = self.alike.iter().flat_map(|a| a.all.iter().chain(a.last.iter().filter(|_| !a.is_tidy() || !self.last.is_empty())));
        self.all.iter().chain(&self.last).chain(its).map(|i| name(i) + alone).fold(least, f32::max)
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

    /// The same, and as much as the page needs that takes the place of this one.
    pub fn small_wide_of_both(&self, theme: &Theme) -> f32 {
        self.alike.iter().map(|a| a.small_wide(theme)).fold(self.small_wide(theme), f32::max)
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
        // (each of their signs is at least as wide as a finger needs it, and so is an entry high; its box
        // has room around it, too)
        let around = theme.box_of(&press(id.at(0), space()).look("small")).map_or(0.0, |l| 2.0 * l.pad_x);
        let signs = (self.small.len() + self.last.len()) as f32 * (high.max(self.size.1 + around) + BETWEEN);
        let signs = if self.is_tidy() && !self.small.is_empty() { signs } else { 0.0 };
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
            // (a place without an entry)
            if i.id.is_none() {
                return space().height(Len::Units(high));
            }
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
            let few = Start { last: Vec::new(), small: self.small.clone(), all: Vec::new(), alike: None, ..*self };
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

/// The way to another game is the name of this one: a button over it, with a small plate below it
/// that says so. (So it is where one looks first, and needs no place among the entries.)
/// `wide`: of all of it.
fn switch(i: &Item, wide: f32, theme: &Theme) -> Node {
    let mut what = vec![sign(i.sign.unwrap_or(Sign::Swap), 26.0)];
    let named = switch_wide(i, theme) <= wide;
    if named {
        what.push(note(&i.name).tone(Tone::Ink).lines(1));
    }
    let plate = row(what).gap(8.0).look("switch").width(Len::Fit).height(Len::Units(SWITCH)).anchor(0.5, 1.0);
    let n = acts(i, press(i.id, stack(vec![space(), plate])).look("name"));
    // (what stands there needs no words beside it)
    if named { n } else { n.help(&i.name) }
}

/// How wide the name of the game has to be for the word on the plate below it.
pub fn switch_wide(i: &Item, theme: &Theme) -> f32 {
    wide(&i.name, Role::Note, theme) + 26.0 + 8.0 + 2.0 * theme.look(Plate::Quiet).pad_x + 24.0
}

/// How high the plate below the name of the game is, and what it takes there with the air above it.
const SWITCH: f32 = 40.0;
pub const SWITCH_BELOW: f32 = SWITCH + 4.0;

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

/// Names that need a little more than there is still fit: there is some air in the buttons.
const AIR: f32 = 1.08;

/// How high the line in the lower corner is that says which version this is.
const CORNER: f32 = 34.0;
/// How thick the line above the lower edge is.
const RULE: f32 = 1.5;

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
