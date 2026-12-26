// SPDX-License-Identifier: GPL-3.0-or-later

//! Everything without a page of its own: what it is about on a plate of
//! marble, words and stones beside it, the help in the plinth. Nothing is
//! left out: what has no room gets a stone that opens it over the page.

use super::*;

/// The first sentence of a text: what an option does. What follows are
/// details.
fn in_short(help: &str) -> &str {
    let mut from = 0;
    while let Some(n) = help[from..].find(['.', '。', '!', '?', '！', '？']) {
        let end = from + n;
        let sign = help[end..].chars().next().map_or(1, char::len_utf8);
        from = end + sign;
        // (no sentence ends after "z. B." or "2.5")
        let word = help[..end].rsplit([' ', '(']).next().map_or(0, |w| w.chars().count());
        let mut next = help[from..].chars();
        let begins = sign > 1 || next.next() == Some(' ') && next.next().is_some_and(|c| !c.is_lowercase());
        if begins && word > 2 {
            return &help[..from];
        }
    }
    help
}

/// The id of a button that opens this slot of the page as a sheet, `*`: all
/// that is not in the middle.
fn behind(slot: &str) -> Id {
    id(&format!("behind:{slot}"))
}

/// Parts that have no place yet.
pub(super) struct Rest<'a>(pub Vec<&'a Part>);

impl<'a> Rest<'a> {
    pub fn of(page: &'a Page) -> Rest<'a> {
        Rest(page.parts.iter().filter(|p| !matches!(p.body, Body::Explain(_)) && !empty(&p.body)).collect())
    }

    pub fn take(&mut self, f: impl Fn(&Part) -> bool) -> Vec<&'a Part> {
        let (out, rest) = self.0.iter().partition(|p| f(p));
        self.0 = rest;
        out
    }

    pub fn slot(&mut self, slot: &str) -> Option<&'a Part> {
        self.0.iter().position(|p| p.slot == slot).map(|n| self.0.remove(n))
    }
}

/// One choice, or a few settings that are nothing but choices: they can stand in a row.
fn choices(p: &Part) -> Option<Vec<Pick>> {
    let one = |e: &Entry| match &e.value {
        Value::Choice { names, at } if !e.off => Some(Pick { id: e.id, name: e.name.clone(), names: names.clone(), at: *at, help: e.help.clone(), tabs: false, key: None, notes: Vec::new() }),
        _ => None,
    };
    match &p.body {
        Body::Pick(k) => Some(vec![k.clone()]),
        Body::Options(o) if o.len() <= 3 => o.iter().map(one).collect(),
        _ => None,
    }
}

/// A list without anything is shown (it may fill later), buttons that are not
/// there are not.
fn empty(b: &Body) -> bool {
    matches!(b, Body::Items(l) if l.items.is_empty() && !l.sorted && l.chosen.is_none())
}

pub(super) fn only_buttons(l: &Items) -> bool {
    l.items.iter().all(|i| i.rank != Rank::Normal)
}

fn is_tabs(p: &Part) -> bool {
    matches!(&p.body, Body::Pick(k) if k.tabs)
}

/// What a button says that opens a part: what is in there.
fn contents(b: &Body) -> String {
    some_of(&names_in(b), 3)
}

/// So many of the names at most.
fn some_of(names: &[String], most: usize) -> String {
    let more = if names.len() > most { " …" } else { "" };
    format!("{}{more}", names[..names.len().min(most)].join(", "))
}

fn names_in(b: &Body) -> Vec<String> {
    match b {
        Body::Items(l) => l.items.iter().map(|i| i.name.to_string()).collect(),
        Body::Pick(k) => {
            let now = k.names.get(k.at).map_or("", |n| n);
            vec![if k.name.is_empty() { now.into() } else { format!("{}: {now}", k.name) }]
        }
        Body::Options(o) => {
            let heads: Vec<String> = o.iter().filter(|e| matches!(e.value, Value::Head)).map(|e| e.name.to_string()).collect();
            let all = || if heads.is_empty() { o.iter().map(|e| e.name.to_string()).collect() } else { heads };
            leading(o).map_or_else(all, |l| vec![l])
        }
        Body::Search { hint, .. } => vec![hint.to_string()],
        Body::Story { title, .. } => vec![title.to_string()],
        Body::Party(p) => vec![p.first()],
        Body::People(_) | Body::Explain(_) | Body::Own(_) => Vec::new(),
    }
}

pub(super) fn opens(p: &Part) -> Node {
    opens_with(p, &contents(&p.body))
}

fn opens_with(p: &Part, text: &str) -> Node {
    let sign_ = match p.slot {
        "filter" => Mark::Usual(Sign::Search),
        "rules" => Mark::Own("anvil"),
        "chat" => Mark::Own("feather"),
        _ => Mark::Own("dots"),
    };
    press(behind(p.slot), row(vec![sign_.node(30.0), label(text).lines(2).wide()]).gap(14.0)).plate(Plate::Button).help(&contents(&p.body))
}

/// Buttons of known widths, which get all of it: what stands beside them has
/// to do with the rest.
pub(super) fn in_a_row(buttons: Vec<Node>) -> Node {
    let w: f32 = buttons.iter().map(|n| if let Len::Units(w) = n.w { w + 8.0 } else { 0.0 }).sum();
    // (three more: each of them is rounded to whole pixels)
    row(buttons).gap(8.0).width(Len::Units(w - 5.0)).least(w - 5.0, 0.0)
}

/// One button for all of them.
pub(super) fn opens_all(parts: &[&Part]) -> Option<Node> {
    if parts.is_empty() {
        return None;
    }
    let help: Vec<String> = parts.iter().map(|p| contents(&p.body)).filter(|t| !t.is_empty()).collect();
    let dots = row(vec![Mark::Own("dots").node(40.0)]).align(Align::Center, Align::Center);
    let n = press(behind("*"), dots).plate(Plate::Button).width(Len::Units(110.0)).help(&help.join(" · "));
    Some(n)
}

impl Build<'_> {
    /// Such a button among blocks: as many names as it has room for.
    fn opens_block(&self, p: &Part) -> Node {
        let fits = |t: &String| self.lines_of(t, 31.0, 210.0) <= 2;
        let names = names_in(&p.body);
        let mut text = [3, 2, 1].into_iter().map(|n| some_of(&names, n));
        // (what it is without what is set)
        let name = if let Body::Pick(k) = &p.body { k.name.to_string() } else { String::new() };
        opens_with(p, &text.find(fits).unwrap_or(name))
    }

    /// The button for all of them, with as many names as this room has
    /// place for.
    pub(super) fn opens_rest(&self, parts: &[&Part], room: f32) -> Option<Node> {
        let mut n = opens_all(parts)?;
        // what leads on before what is only set there
        let (on, set): (Vec<&&Part>, Vec<&&Part>) = parts.iter().partition(|p| matches!(p.body, Body::Items(_)));
        let names: Vec<String> = on.into_iter().chain(set).flat_map(|p| names_in(&p.body)).filter(|t| !t.is_empty()).collect();
        let wide = |t: &str| self.text_w(t) + 120.0;
        let text = (1..=3).rev().map(|n| some_of(&names, n)).find(|t| !t.is_empty() && wide(t) <= room.min(620.0));
        if let Some(text) = text {
            n.kids = vec![Mark::Own("dots").node(30.0), label(&text).wide()];
            n = n.gap(14.0).align(Align::Center, Align::Start).width(Len::Units(wide(&text)));
        }
        Some(n)
    }

    /// Units for a text of one line in the letters of buttons.
    pub(super) fn text_w(&self, s: &str) -> f32 {
        self.skin.wide(s) * 31.0
    }

    /// How many lines a text needs in this width; `size` of its letters.
    pub(super) fn lines_of(&self, s: &str, size: f32, w: f32) -> usize {
        // (a window may be so narrow that nothing is left; a letter always gets a line)
        let w = w.max(size);
        let (mut n, mut x) = (1, 0.0f32);
        let gap = self.skin.wide(" ") * size;
        for word in s.split([' ', '\u{ad}']) {
            let k = self.skin.wide(word) * size;
            if x > 0.0 && x + gap + k > w {
                (n, x) = (n + 1, 0.0);
            }
            x += k + if x > 0.0 { gap } else { 0.0 };
            // Chinese ends a line anywhere
            n += (x / w) as usize;
            x %= w;
        }
        n
    }

    /// How many lines the names need below tiles with this much room, the
    /// longest one counts, never more than four; and whether long names are
    /// shown without what is before the colon. `told`: the whole name stands
    /// on the large card.
    pub(super) fn name_lines(&self, l: &Items, w: f32, told: bool) -> (usize, bool) {
        let most = |short: bool| {
            let name = |i: &Item| if short { i.name.rsplit(": ").next().unwrap_or("").len() } else { i.name.len() };
            l.items.iter().map(|i| self.lines_of(&i.name[i.name.len() - name(i)..], 30.5, w)).max().unwrap_or(1)
        };
        let whole = most(false);
        if whole > if told { 2 } else { 3 } { (most(true).clamp(2, if told { 3 } else { 4 }), true) } else { (whole.clamp(2, 3), false) }
    }

    /// Units a pill needs, folded (one name between arrows) or not.
    pub(super) fn pick_w(&self, k: &Pick, folded: bool) -> f32 {
        let names = k.names.iter().map(|n| if folded { self.text_w(n) + 50.0 } else { (self.text_w(n) + 50.0).max(self.finger) });
        let all = if folded { names.fold(0.0, f32::max) + 2.0 * self.finger.max(55.0) } else { names.sum() };
        let name = if k.name.is_empty() || k.tabs { 0.0 } else { self.text_w(&k.name) + 20.0 };
        all + name + 44.0 + if k.tabs { 120.0 } else if k.key.is_some() { 60.0 } else { 0.0 }
    }

    /// A pill if there is this much room, folded if it has to be.
    pub(super) fn fitting(&self, k: &Pick, free: &mut f32) -> Option<Node> {
        let folded = self.pick_w(k, false) + 12.0 > *free;
        let w = self.pick_w(k, folded);
        if w + 12.0 > *free {
            return None;
        }
        *free -= w + 12.0;
        let n = pick(k);
        Some(if folded { n.width(Len::Units(w)) } else { n })
    }

    /// A button in a row with others. Its width is said, not measured: a name
    /// that just fits could need another line after rounding.
    pub(super) fn stands(&self, i: &Item) -> Node {
        button(i).width(Len::Units(self.stands_w(i)))
    }

    /// The same with its name in one line.
    pub(super) fn line_w(&self, i: &Item) -> f32 {
        let signs = if mark_of(i).is_some() { 54.0 } else { 0.0 } + if i.key.is_some() { 60.0 } else { 0.0 };
        self.text_w(&i.name) + 70.0 + signs
    }

    pub(super) fn stands_w(&self, i: &Item) -> f32 {
        let signs = if mark_of(i).is_some() { 54.0 } else { 0.0 } + if i.key.is_some() { 60.0 } else { 0.0 };
        if i.rank != Rank::Main {
            let words = self.text_w(&i.name) + 6.0;
            // on two lines if it is long, but no word is cut
            let least = i.name.split(' ').map(|w| self.text_w(w)).fold(0.0, f32::max) + 6.0;
            // (a low lintel has no room for two)
            return if self.low() { words } else { words.min(least.max(words * 0.65).max(200.0)) } + 64.0 + signs;
        }
        // a note has three lines, a short one only one
        let told = self.skin.wide(&i.note) * 27.0;
        let words = (self.skin.wide(&i.name) * 43.0).max(told / 2.0).max(told.min(230.0) + 10.0);
        (words + 64.0 + signs).clamp(260.0, 640.0)
    }

    /// Units a button needs, about.
    pub(super) fn button_h(&self, i: &Item, w: f32) -> f32 {
        let main = i.rank == Rank::Main;
        let (size, pads, signs) = if main { (40.0, 34.0, 54.0) } else { (30.0, 30.0, 48.0) };
        let mut x = w - if main { 64.0 } else { 56.0 };
        for (there, k) in [(mark_of(i).is_some(), signs), (i.key.is_some(), 60.0), (i.pic.is_some(), 110.0), (!i.badge.is_empty(), 58.0)] {
            x -= if there { k } else { 0.0 };
        }
        // rather too much than a name that is cut
        let x = (x - 10.0).max(40.0);
        let name = if self.lines_of(&i.name, size, x) > 1 { 2.46 } else { 1.18 } * size;
        let note = if i.note.is_empty() { 0.0 } else { self.lines_of(&i.note, 27.0, x).min(4) as f32 * 34.0 };
        (pads + name + note).max(BLOCK).max(self.finger)
    }

    /// The same for what `buttons` makes in this width.
    pub(super) fn buttons_h(&self, l: &Items, w: f32) -> f32 {
        let (main, other): (Vec<&Item>, Vec<&Item>) = l.items.iter().partition(|i| i.rank == Rank::Main);
        // a little less: the toolkit measures, this only counts
        let pairs = other.len() > 1 && 2.0 * self.half(&other, 180.0) + 18.0 <= w;
        let half = if pairs { w / 2.0 - 3.0 } else { w };
        let high = |some: &[&Item], w: f32| some.iter().map(|i| self.button_h(i, w)).fold(0.0, f32::max) + 6.0;
        main.iter().map(|i| self.button_h(i, w) + 6.0).sum::<f32>() + other.chunks(1 + pairs as usize).map(|c| high(c, half)).sum::<f32>()
    }

    /// Units that one of several buttons side by side needs, so that no word
    /// is cut.
    fn half(&self, some: &[&Item], least: f32) -> f32 {
        let need = |i: &&Item| {
            let word = i.name.split([' ', '\u{ad}']).map(|w| self.skin.wide(w)).fold(0.0, f32::max) * 28.0;
            word.max(self.in_two_lines(&i.name) * 28.0) + 65.0 + if mark_of(i).is_some() { 48.0 } else { 0.0 } + if i.key.is_some() { 60.0 } else { 0.0 }
        };
        some.iter().map(need).fold(least, f32::max)
    }

    /// How wide a name is, in ems, when it is broken at its best place.
    fn in_two_lines(&self, name: &str) -> f32 {
        let whole = self.skin.wide(name);
        name.match_indices(' ').map(|(n, _)| self.skin.wide(&name[..n]).max(self.skin.wide(&name[n + 1..]))).fold(whole, f32::min)
    }

    /// The buttons of a slot: the important ones wide, the others side by
    /// side.
    pub(super) fn buttons(&self, l: &Items, least: f32) -> Node {
        let (main, mut other): (Vec<&Item>, Vec<&Item>) = l.items.iter().partition(|i| i.rank == Rank::Main);
        let mut kids: Vec<Node> = main.into_iter().map(|i| button(i).wide()).collect();
        if !other.is_empty() {
            // one below the other only where the toolkit has no other way
            let least = if other.len() == 1 { 100.0 } else { self.half(&other, least) };
            // no gap in a wall: what is left over is a long stone
            let last = if other.len() % 2 == 1 && other.len() > 1 { other.pop() } else { None };
            kids.push(grid(least, 2.min(other.len()), other.into_iter().map(button).collect()).gap(6.0));
            kids.extend(last.map(|i| button(i).wide()));
        }
        column(kids).gap(6.0)
    }

    /// Units for what stands below a line of the options.
    fn note_h(&self, e: &Entry) -> f32 {
        skin::note_h(e, self.inner(), |s, size, w| self.lines_of(s, size, w) as u16)
    }

    /// Options, under each other.
    pub(super) fn entries(&self, slot: &str, all: &Rc<[Entry]>) -> Node {
        let told = self.told(all);
        let line = |e: &Entry, more: f32| {
            let mut n = skin::entry_alone(e).pad(0.0, more - 2.0);
            let name = n.kids.remove(0);
            let words = column(vec![name, note(in_short(&e.help)).tone(Tone::Ink).lines(2)]).gap(1.0).wide();
            // (what can be set stays beside it)
            n.kids.insert(0, words.most(self.told_w(e), 0.0));
            // the plinth has the rest of it
            skin::noted(if in_short(&e.help) == &*e.help { n.help("") } else { n }, e)
        };
        let kids = match told {
            Some(more) => all.iter().map(|e| line(e, more)).collect(),
            // between the tabs and words of its own a list stays narrow
            None if self.page.part("tabs").is_some() && self.page.part("story").is_some() => skin::entries(all, self.room, 0.0),
            // (the narrowest wide list: that of a match, beside its map)
            None => skin::entries(all, self.room, (self.room.w * 0.5).clamp(1120.0, 1200.0)),
        };
        // room at the right for the sign of the button at the edge of a row
        let mut inside = column(kids).gap(4.0).pad(0.0, 2.0);
        inside.pad = Sides { left: 0.0, right: 10.0, top: 2.0, bottom: 10.0 };
        scroll(id(slot).at(77), inside)
    }

    pub(super) fn whole_entries(&self, slot: &str, all: &Rc<[Entry]>) -> Node {
        let mut n = tray(vec![self.entries(slot, all)]);
        n.pad.right -= 10.0;
        n
    }

    // ---- a page nobody has drawn ----

    pub(super) fn usual(&self) -> Node {
        if &*self.page.kind == "start" || self.page.parts.iter().all(|p| self.for_a_menu(p)) {
            return self.menu();
        }
        let mut rest = Rest::of(self.page);
        let mut middle = rest.take(|p| ["list", "main", "people"].contains(&p.slot) || matches!(p.body, Body::Own(_)) && p.slot != "story");
        if middle.is_empty() {
            // another application, or a page that only says something
            let large = |p: &Part| match &p.body {
                Body::Items(l) => !only_buttons(l) && p.slot != "bar",
                Body::Options(_) | Body::People(_) => true,
                _ => false,
            };
            if let Some(n) = rest.0.iter().position(|p| large(p)) {
                middle.push(rest.0.remove(n));
            }
        }
        if middle.is_empty() {
            return self.words(rest);
        }
        if self.small() || self.tiny() {
            return self.tight(middle, rest);
        }
        self.broad(middle, rest)
    }

    fn for_a_menu(&self, p: &Part) -> bool {
        match &p.body {
            Body::Items(l) => only_buttons(l) && p.slot != "bar",
            Body::Pick(_) | Body::Explain(_) => true,
            _ => false,
        }
    }

    fn broad(&self, middle: Vec<&Part>, mut rest: Rest) -> Node {
        let low = self.low();
        let two = middle.len() > 1;
        // on the lintel: what counts for the whole page, while it fits
        let mut top = Vec::new();
        let mut free = self.inner() - self.head_w() - 24.0;
        let mut tools = Vec::new();
        let (mut blocks, mut blocks_h) = (None, 0.0);
        for p in rest.take(is_tabs) {
            let Body::Pick(k) = &p.body else { continue };
            let long = k.names.iter().any(|n| n.chars().count() > 4);
            // (lower where there are many of them beside options; if a name needs two lines all of them have no room)
            let (most, told) = (BLOCK.max(self.finger), self.page.told.is_some());
            let longest = k.names.iter().map(|n| self.text_w(n)).fold(0.0, f32::max);
            let across = if told { (longest + 60.0).clamp(310.0, 420.0) } else { 310.0 };
            let least = if !told { most } else if longest > 360.0 { f32::MAX } else { most.min(self.finger.max(70.0)) };
            let below = rest.0.iter().filter_map(|p| if let Body::Items(l) = &p.body { Some(l) } else { None }).filter(|l| told && only_buttons(l));
            let foot = below.flat_map(|l| l.items.iter()).map(|i| self.button_h(i, self.stands_w(i)).max(most)).fold(0.0, f32::max);
            let each = (self.body_h(foot) / k.names.len().max(1) as f32 - 4.0).min(most);
            if self.w >= 1500.0 && long && !two && blocks.is_none() && each >= least {
                blocks = Some(self.tab_blocks(k, (across, each)));
                blocks_h = k.names.len() as f32 * (each + 4.0);
            } else if self.pick_w(k, false) + 14.0 < free {
                free -= self.pick_w(k, false) + 14.0;
                top.push(pick(k));
            } else {
                tools.push(pick(k));
            }
        }
        for p in rest.take(|p| matches!(p.body, Body::Search { .. })) {
            let least = if let Body::Search { hint, .. } = &p.body { self.text_w(hint) + 190.0 } else { 0.0 };
            let w = least.max(380.0);
            if free > w {
                free -= w + 14.0;
                top.extend(search(&p.body).map(|n| n.width(Len::Units(w))));
            } else {
                tools.extend(search(&p.body).map(|n| n.least(least, BLOCK)));
            }
        }
        // the button that is left at the end needs its room too
        let mut dropped: Vec<&Part> = Vec::new();
        free -= 124.0;
        for p in rest.take(|p| matches!(p.body, Body::Pick(_))) {
            let Body::Pick(k) = &p.body else { continue };
            match self.fitting(k, &mut free) {
                Some(n) => top.push(n),
                None => dropped.push(p),
            }
        }
        // beside the middle: words about what is chosen, what can be done
        let act = rest.slot("act");
        let tale = rest.slot("story");
        // two lists beside each other and no words: what decides about them has a row of its own above
        if two && !low && tale.is_none() && tools.is_empty() {
            let mut room = self.inner();
            // (what belongs to these lists only comes before what counts for more, if there is no room for both)
            for p in rest.take(|p| choices(p).is_some()).into_iter().chain(std::mem::take(&mut dropped)) {
                let all = choices(p).unwrap_or_default();
                let w = all.iter().map(|k| self.pick_w(k, true) + 12.0).sum::<f32>();
                if w < room {
                    room -= w;
                    let made = all.iter().map(|k| pick(k).width(Len::Units(self.pick_w(k, true))));
                    drop(tools.splice(..0, made));
                } else {
                    dropped.push(p);
                }
            }
        }
        let mut side: Vec<Node> = Vec::new();
        let mut foot: Vec<Node> = Vec::new();
        let high = BLOCK.max(self.finger) + 8.0;
        // (numbers of versions are short, what they brought is long)
        let side_w = (self.inner() - if blocks.is_some() { 330.0 } else { 0.0 } - 20.0) / if &*self.page.kind == "news" { 1.7 } else { 2.9 };
        // without words beside the middle the buttons are stones of the plinth
        let mut foot_h = match act {
            Some(Part { body: Body::Items(l), .. }) if tale.is_none() => l.items.iter().map(|i| self.button_h(i, self.stands_w(i))).fold(0.0, f32::max),
            _ => 0.0,
        };
        let body_h = self.body_h(foot_h) - if tools.is_empty() { 0.0 } else { high + 12.0 };
        // a picture gets more than the words need, if what goes for it has a block below the tabs
        let step = BLOCK.max(self.finger) + 24.0;
        let seen = matches!(tale, Some(Part { body: Body::Story { pic: Some(_), .. }, .. })) && blocks.is_some() && blocks_h + 2.0 * step + 26.0 < body_h;
        let least = self.story_least() + if seen { 190.0 } else { 0.0 };
        // as much of it as there is room for, the rest behind the last button
        let mut acts = act.and_then(|p| if let Body::Items(l) = &p.body { Some(l.clone()) } else { None });
        if let (Some(p), Some(l), Some(_)) = (act, &mut acts, tale) {
            // single buttons go with them, two beside each other: more room for the words
            let more = rest.take(|p| matches!(&p.body, Body::Items(l) if only_buttons(l) && l.items.len() <= 2));
            let mut some: Vec<(&Part, Item)> = Vec::new();
            for p in [p].into_iter().chain(more) {
                if let Body::Items(l) = &p.body {
                    some.extend(l.items.iter().map(|i| (p, i.clone())));
                }
            }
            loop {
                l.items = some.iter().map(|s| s.1.clone()).collect();
                if self.buttons_h(l, side_w) + 8.0 + least <= body_h {
                    break;
                }
                let Some(n) = some.iter().rposition(|s| s.1.rank != Rank::Main) else { break };
                let (p, _) = some.remove(n);
                if !dropped.iter().any(|d| std::ptr::eq(*d, p)) {
                    dropped.push(p);
                }
            }
        }
        let act_h = match &acts {
            Some(l) => self.buttons_h(l, side_w) + 8.0,
            None => act.map_or(0.0, |_| high),
        };
        let mut spare = body_h - act_h - least;
        let mut below: Vec<Node> = Vec::new();
        if tale.is_some() || two {
            for p in rest.take(|p| !matches!(p.body, Body::Story { .. })) {
                let (n, h) = match &p.body {
                    Body::Items(l) if only_buttons(l) => (self.buttons(l, 180.0), self.buttons_h(l, side_w) + 8.0),
                    // a single choice needs no way to it, where the words beside the middle have room
                    Body::Options(o) if o.len() == 1 && !low && tale.is_some_and(Part::opens_itself) && self.finger.max(60.0) + 60.0 < spare => {
                        let mut n = self.whole_entries(p.slot, o);
                        n.kids.iter_mut().for_each(|k| k.h = Len::Fit);
                        (n, self.finger.max(60.0) + 60.0)
                    }
                    _ => (opens(p), high),
                };
                if h < spare && tale.is_some() {
                    spare -= h;
                    below.push(n);
                } else {
                    dropped.push(p);
                }
            }
        } else {
            // nothing beside the middle: a row below it
            let mut room = self.inner() - act.map_or(0.0, |p| self.row_w(p)) - if self.explains() { 620.0 } else { 0.0 };
            for p in rest.take(|p| matches!(&p.body, Body::Items(l) if only_buttons(l))) {
                let w = self.row_w(p);
                if !low && w < room
                    && let Body::Items(l) = &p.body
                {
                    room -= w;
                    foot_h = l.items.iter().map(|i| self.button_h(i, self.stands_w(i))).fold(foot_h, f32::max);
                    foot.extend(l.items.iter().map(|i| self.stands(i)));
                } else {
                    dropped.push(p);
                }
            }
        }
        dropped.extend(rest.0);
        dropped.retain(|p| !p.opens_itself());
        if let Some(Part { body: Body::Story { title, text, pic }, slot, .. }) = tale {
            side.push(self.story(slot, title, text, *pic, (side_w, spare + least)).height(Len::Fill(1.0)));
        } else if let Some(Part { body: Body::Own(f), .. }) = tale {
            // all about what is chosen, ready made
            let inner = Room { w: side_w - 44.0, h: spare + least, ..*self.room };
            side.push(tray(vec![f(&inner).fill()]).height(Len::Fill(1.0)));
        }
        side.extend(below);
        // the way to the rest says what is there where a block has room for that
        // (with a name on two lines)
        let more = match &mut blocks {
            Some(b) if !dropped.is_empty() && blocks_h + step + 26.0 < body_h => {
                b.kids.push(space().height(Len::Units(18.0)));
                // the last of them opens all for which there is no block
                let room = ((body_h - blocks_h - 26.0) / step) as usize;
                let (one, many) = if dropped.len() <= room { (&dropped[..], &dropped[..0]) } else { dropped.split_at(room - 1) };
                b.kids.extend(one.iter().map(|p| self.opens_block(p)));
                b.kids.extend(opens_all(many).map(|n| n.width(Len::Fill(1.0))));
                None
            }
            _ => self.opens_rest(&dropped, free + 110.0),
        };
        match &acts {
            Some(l) if tale.is_some() => side.push(self.buttons(l, 180.0)),
            Some(l) => foot.extend(l.items.iter().map(|i| self.stands(i))),
            None => {}
        }
        top.extend(more);

        let mut body = Vec::new();
        if !tools.is_empty() {
            body.push(turning(tools).gap(12.0));
        }
        let left = self.inner() - side_w - 20.0 - if blocks.is_some() { 330.0 } else { 0.0 };
        let middle: Vec<Part> = middle.into_iter().map(|p| p.within(left - 60.0)).collect();
        let middle: Vec<&Part> = middle.iter().collect();
        body.push(match middle[..] {
            [Part { body: Body::Items(l), .. }] if tale.is_some() && self.atlas_of(l, (left, body_h)) => self.atlas(l, (left, body_h)),
            _ => self.middle(middle),
        });
        let body = column(body).gap(12.0).fill();
        let body = if side.is_empty() {
            self.beside(blocks, body)
        } else {
            let left = body.wide().tall();
            let right = column(side).gap(8.0).width(Len::Units(side_w)).tall();
            self.beside(blocks, row(vec![left, right]).align(Align::Stretch, Align::Start).gap(20.0).fill())
        };
        self.whole(top, vec![body], foot, foot_h)
    }

    /// Units for buttons in one row.
    pub(super) fn row_w(&self, p: &Part) -> f32 {
        let Body::Items(l) = &p.body else { return 0.0 };
        l.items.iter().map(|i| self.text_w(&i.name) * if i.rank == Rank::Main { 1.3 } else { 1.0 } + 130.0).sum()
    }

    /// Maps are told apart by their pictures: with enough room they get small plates in rows
    /// instead of lines.
    fn atlas_of(&self, l: &Items, (w, h): (f32, f32)) -> bool {
        let maps = matches!(&*self.page.kind, "maps" | "library");
        maps && !self.low() && w > 860.0 && h > 560.0 && l.items.iter().filter(|i| i.pic.is_some()).count() * 2 > l.items.len()
    }

    fn atlas(&self, l: &Items, (w, h): (f32, f32)) -> Node {
        // beside them the bar and the first letters
        let wide = w - 40.0 - 26.0 - if l.sorted { self.finger.max(48.0) } else { 0.0 };
        let long = l.items.iter().map(|i| self.skin.wide(&i.note)).fold(0.0, f32::max) * 26.0 + EDGE;
        let n = (wide / long.max(300.0)).floor().max(2.0);
        let card = wide / n - 8.0;
        // a name that is a little too long gets smaller before it needs another line
        let one: Rc<[bool]> = l.items.iter().map(|i| self.skin.wide(&i.name) * 28.0 < card - EDGE).collect();
        let most = if one.iter().all(|o| *o) { 1 } else { 2 };
        let rows = ((h - 10.0) / (180.0 + most as f32 * LINE_H)).floor().max(1.0);
        // (a little less, so that whole rows fill the window however they are rounded)
        let high = (h - 10.0) / rows - 12.5;
        let (items, chosen, drawn) = (l.items.clone(), l.chosen, &*self.page.kind == "maps");
        let make = move |n: usize| map_tile(&items[n], chosen == Some(n), (one[n], most), drawn);
        let mut all = cards(l.id, l.items.len(), card, high, make).gap(8.0);
        if let (true, Kind::Rows(r)) = (l.sorted, &mut all.kind) {
            r.letters = letters(l.items.iter().map(|i| &*i.name));
        }
        tray(vec![with_ids(all, l).tall()]).pad(-6.0, -6.0).tall()
    }

    /// The large things next to each other; a few buttons over a list.
    fn middle(&self, parts: Vec<&Part>) -> Node {
        let mut over = Vec::new();
        let mut large: Vec<Node> = Vec::new();
        let two = parts.len() > 1;
        // what is chosen from stands first, as in a book
        let mut parts = parts;
        if parts.iter().any(|p| matches!(p.body, Body::Options(_))) {
            parts.sort_by_key(|p| p.slot != "list");
        }
        for p in parts {
            match &p.body {
                Body::Items(l) if two && p.slot != "list" && l.items.len() <= 6 => {
                    // several: none of them is *the* button
                    let calm = |i: &Item| if l.items.len() > 1 { Node { plate: Some(Plate::Button), ..button(i) } } else { button(i) };
                    let all: Vec<Node> = l.items.iter().map(calm).collect();
                    over.push(grid(if l.items.len() == 1 { 400.0 } else { 260.0 }, 3, all).gap(8.0));
                }
                b => {
                    let share = if two && p.slot == "list" && !over.is_empty() { 1.0 } else if p.slot == "list" { 0.8 } else { 1.35 };
                    let n = self.part(p.slot, b).width(Len::Fill(share));
                    large.push(if self.short(b) { n.own(Align::Start) } else { n.tall() });
                }
            }
        }
        let row = row(large).align(Align::Stretch, Align::Start).gap(12.0).fill();
        if over.is_empty() {
            return row;
        }
        over.push(row);
        column(over).fill()
    }

    /// Little room: the middle, the button of the page, and one for the rest.
    fn tight(&self, middle: Vec<&Part>, mut rest: Rest) -> Node {
        let middle: Vec<Part> = middle.into_iter().map(|p| p.within(self.inner() - 60.0)).collect();
        let middle: Vec<&Part> = middle.iter().collect();
        rest.0.retain(|p| !p.opens_itself());
        let mut kids = Vec::new();
        let mut foot = Vec::new();
        // with very large letters a row less, and no notes on buttons
        let tiny = self.tiny();
        let options = middle.iter().any(|m| matches!(m.body, Body::Options(_)));
        if !(tiny && options && middle.len() > 1) {
            let mut tabs = rest.take(is_tabs);
            tabs.sort_by_key(|p| p.slot != "tabs");
            if tiny && tabs.len() > 1 {
                rest.0.extend(tabs.drain(1..));
            }
            for p in tabs {
                // the names are too many: arrows
                if let Body::Pick(k) = &p.body {
                    kids.push(pick(k));
                }
            }
        }
        // (no row for them where help has a strip: the list is what matters)
        if !(tiny && self.page.told.is_some())
            && let Some(p) = rest.slot("act")
        {
            if let Body::Items(l) = &p.body {
                let first = l.items.first().map(|i| if tiny { Item { note: "".into(), ..i.clone() } } else { i.clone() });
                foot.extend(first.map(|i| button(&i).wide()));
                if l.items.len() > 1 {
                    rest.0.insert(0, p);
                }
            } else {
                rest.0.insert(0, p);
            }
        }
        let list = middle.iter().find(|p| p.slot == "list").filter(|_| middle.len() > 1);
        // there is no height for a picture above what can be set: beside it
        let own = middle.iter().find(|p| matches!(p.body, Body::Own(_))).filter(|_| tiny && options && middle.len() == 2);
        if let (Some(l), Some(o)) = (list, own) {
            let part = |p: &Part, share: f32| self.part(p.slot, &p.body).width(Len::Fill(share)).tall();
            kids.push(row(vec![part(l, 1.6), part(o, 1.0)]).align(Align::Stretch, Align::Start).gap(8.0).fill());
        }
        for p in middle.iter().filter(|_| list.is_none() || own.is_none()) {
            match (&p.body, list) {
                // both have to be seen: the list becomes a button
                (Body::Items(l), Some(q)) if std::ptr::eq(*q, *p) && options => {
                    let now = l.chosen.and_then(|c| l.items.get(c));
                    let text = now.map_or_else(|| contents(&p.body), |i| i.name.to_string());
                    let words = row(vec![label(&text).wide(), sign(Sign::Down, 26.0)]);
                    kids.insert(0, press(behind(p.slot), words).plate(Plate::Button).help(&text));
                }
                (Body::Items(l), Some(q)) if !std::ptr::eq(*q, *p) && tiny && l.items.len() > 2 => kids.push(opens(p)),
                (Body::Items(l), Some(q)) if !std::ptr::eq(*q, *p) => kids.push(grid(260.0, 2, l.items.iter().map(button).collect())),
                (b, _) => kids.push(self.part(p.slot, b).fill()),
            }
        }
        let more = opens_all(&rest.0);
        let mut top = Vec::new();
        if foot.is_empty() { top.extend(more) } else { foot.extend(more) }
        if !foot.is_empty() {
            kids.push(row(foot).gap(8.0));
        }
        self.whole(top, kids, Vec::new(), 0.0)
    }

    /// A page that only says something: the words get the height that the rest
    /// leaves; what they need first goes behind one button.
    fn words(&self, mut rest: Rest) -> Node {
        const GAP: f32 = 10.0;
        let act = rest.slot("act");
        let tale = rest.slot("story");
        let tabs = rest.take(is_tabs);
        let bar = rest.slot("bar");
        let wide = self.inner().min(1180.0);
        let high = BLOCK.max(self.finger) + GAP;
        let mut left = self.body_h(0.0) - tabs.len() as f32 * high;
        if let Some(Part { body: Body::Items(l), .. }) = bar {
            left -= l.items.len() as f32 * (if self.tiny() { 76.0 } else { 118.0 } + GAP);
        }
        if let Some(Part { body: Body::Items(l), .. }) = act {
            let all: f32 = l.items.iter().map(|i| self.stands_w(i) + GAP).sum();
            let one = l.items.iter().map(|i| self.button_h(i, self.stands_w(i))).fold(0.0, f32::max);
            left -= (all / wide).ceil() * (one + GAP);
        }
        let mut kids: Vec<Node> = Vec::new();
        for p in tabs {
            if let Body::Pick(k) = &p.body {
                kids.push(pick(k));
            }
        }
        // whatever fits below the words, the rest in the lintel
        let mut below: Vec<Node> = Vec::new();
        let mut dropped: Vec<&Part> = Vec::new();
        for p in rest.0 {
            let (n, h) = match &p.body {
                Body::Items(l) => (self.buttons(l, 220.0), self.buttons_h(l, wide) + GAP),
                _ => (opens(p), high),
            };
            if tale.is_none() || left - h > 270.0 {
                left -= h;
                below.push(n);
            } else {
                dropped.push(p);
            }
        }
        if let Some(Part { body: Body::Story { title, text, pic }, .. }) = tale {
            kids.push(self.speech(title, text, *pic, (left - GAP).clamp(130.0, 460.0)));
        }
        if let Some(Part { body: Body::Items(l), .. }) = bar {
            for i in l.items.iter() {
                let mut words = vec![label(&i.name).wide()];
                if !i.note.is_empty() {
                    words.push(note(&i.note));
                }
                let mut all = vec![progress(i.progress.unwrap_or(0.0)).id(i.id).wide()];
                if !self.tiny() {
                    all.insert(0, row(words));
                }
                kids.push(column(all).gap(8.0).plate(Plate::Panel));
            }
        }
        kids.extend(below);
        if let Some(Part { body: Body::Items(l), .. }) = act {
            kids.push(turning(l.items.iter().map(|i| self.stands(i)).collect()).align(Align::Center, Align::Center));
        }
        let body = column(kids).gap(GAP).align(Align::Stretch, Align::Center).fill().most(1180.0, 0.0).own(Align::Center);
        self.whole(self.opens_rest(&dropped, self.inner() - self.head_w() - 24.0).into_iter().collect(), vec![body], Vec::new(), 0.0)
    }

    /// What is to be said, by somebody.
    fn speech(&self, name: &str, text: &str, pic: Option<Pic>, high: f32) -> Node {
        let tight = self.tiny() || high < 260.0;
        let long = text.len() > 420 || tight;
        let words = if tight {
            vec![scroll("speech", column(vec![head(name).lines(3), rich(text)]))]
        } else {
            vec![head(name).lines(2), scroll("speech", column(vec![rich(text)]))]
        };
        let mut kids = vec![column(words).gap(10.0).pad(14.0, 8.0).fill()];
        if self.w > 1000.0 {
            let who = match pic {
                Some(p) => framed(p, 1.0, 1.0).fill().width(Len::Units(high * 1.25)).tall(),
                None => {
                    let d = (high - 60.0).clamp(70.0, 300.0);
                    let mut face = self.reads(&["medals"]);
                    face.push(sized("medal.smith.lit", d, d));
                    column(vec![stack(face)]).align(Align::Center, Align::Center).width(Len::Units(d + 30.0)).tall()
                }
            };
            kids.insert(0, who);
        }
        let n = row(kids).align(Align::Stretch, Align::Start).gap(8.0).plate(Plate::Panel);
        if long { n.fill() } else { n.wide().height(Len::Units(high)) }
    }

    fn beside(&self, left: Option<Node>, body: Node) -> Node {
        match left {
            Some(l) => row(vec![l, body]).align(Align::Stretch, Align::Start).gap(20.0).fill(),
            None => body,
        }
    }

    /// Parts of a page as blocks under each other.
    fn tab_blocks(&self, k: &Pick, (across, high): (f32, f32)) -> Node {
        let blocks = skin::pick_items(k, |_, name| row(vec![label(name).lines(2).centered().wide()]));
        // (a lower one is that high, whatever `held` says)
        let whole = high >= BLOCK.max(self.finger);
        let one = |b: Node| if whole { b.least(0.0, high) } else { b.height(Len::Units(high)) };
        let blocks: Vec<Node> = blocks.into_iter().map(|b| one(b.plate(Plate::Button))).collect();
        column(blocks).gap(3.0).width(Len::Units(across)).id(k.id)
    }

    /// Whether a tray is only as high as what lies in it: with a few options
    /// the match stays in sight.
    fn short(&self, b: &Body) -> bool {
        let high = match b {
            Body::Options(o) => o.iter().map(|e| self.note_h(e) + if self.text_w(&e.name) > 600.0 { 120.0 } else { 80.0 }).sum::<f32>(),
            Body::Items(l) if l.items.iter().all(|i| i.pic.is_none() && i.progress.is_none()) => l.items.len() as f32 * 78.0,
            _ => return false,
        };
        high + 80.0 < self.h * 0.45
    }

    /// Whether so few options are there that each can say below its name what
    /// it does; then: how many units each may have more above and below.
    fn told(&self, all: &[Entry]) -> Option<f32> {
        self.spare(all).map(|s| (s / 2.0 / all.len() as f32).min(12.0))
    }

    /// The same: how many units are left.
    fn spare(&self, all: &[Entry]) -> Option<f32> {
        // (elsewhere there is more on the page than the options)
        if &*self.page.kind != "options" || self.low() || self.small() || !self.explains() {
            return None;
        }
        let lines = |e: &Entry| self.lines_of(in_short(&e.help), 27.0, self.told_w(e));
        let high = |e: &Entry| 50.0 + lines(e) as f32 * 33.0 + self.note_h(e);
        if all.iter().any(|e| self.told_w(e) < 480.0 || lines(e) > 2) || all.iter().any(|e| e.help.is_empty() || matches!(e.value, Value::Head | Value::Keys { .. })) {
            return None;
        }
        let spare = self.body_h(0.0) - 46.0 - all.iter().map(high).sum::<f32>();
        (spare >= 0.0).then_some(spare)
    }

    /// Units for the words of such an option: without the tabs beside the
    /// list, and what is set.
    fn told_w(&self, e: &Entry) -> f32 {
        let set = match &e.value {
            Value::Switch(_) => 120.0,
            Value::Choice { names, .. } => names.iter().map(|n| self.text_w(n) + 140.0).fold(400.0, f32::max),
            _ => 420.0,
        };
        self.inner() - 400.0 - set - 70.0
    }

    /// Something large.
    pub(super) fn part(&self, slot: &'static str, b: &Body) -> Node {
        match b {
            Body::Items(l) if slot == "list" || l.items.iter().all(|i| i.pic.is_none() && i.progress.is_none()) => {
                let n = lines(l);
                tray(vec![if self.short(b) { n.height(Len::Units(l.items.len() as f32 * 78.0)) } else { n }])
            }
            Body::Items(l) => {
                let w = if self.w < 1000.0 { 210.0 } else { 250.0 };
                let most = self.name_lines(l, w - 34.0, false);
                let (items, chosen) = (l.items.clone(), l.chosen);
                let make = move |n: usize| tile(&items[n], chosen == Some(n), None, false, most);
                with_ids(cards(l.id, l.items.len(), w, 170.0 + most.0 as f32 * LINE_H, make).gap(5.0), l)
            }
            Body::Options(o) => {
                let mut n = self.whole_entries(slot, o);
                // (all that they may have more, the gaps, and a little for what the letters really need)
                if self.spare(o).is_some_and(|s| s > 44.0 * o.len() as f32) || self.short(b) {
                    n.kids.iter_mut().for_each(|k| k.h = Len::Fit);
                }
                n
            }
            Body::People(p) => {
                let mut t = skin::people(p);
                // the titles stand on something of their own
                if let Some(h) = t.kids.first_mut() {
                    h.pad = Sides::of(0.0, 0.0);
                }
                tray(vec![t])
            }
            Body::Own(f) => {
                let mut inner = Room { w: self.inner() - 44.0, ..*self.room };
                if self.page.is_broad() {
                    // (what can be done stands on the plinth)
                    inner.h = self.body_h(BLOCK.max(self.finger)) - 30.0;
                }
                tray(vec![f(&inner).fill()])
            }
            b => tray(vec![skin::part(b, self.room)]),
        }
    }

    /// A page of buttons only.
    fn menu(&self) -> Node {
        let mut kids = Vec::new();
        for p in &self.page.parts {
            match &p.body {
                Body::Items(l) => {
                    let (small, main): (Vec<&Item>, Vec<&Item>) = l.items.iter().partition(|i| i.rank == Rank::Small);
                    // green is the one that goes on, not all that are important
                    let calm = |(n, i): (usize, &Item)| if n > 0 { Node { plate: Some(Plate::Button), ..button(i) } } else { button(i) };
                    kids.extend(main.into_iter().enumerate().map(calm));
                    if !small.is_empty() {
                        kids.push(grid(250.0, 3, small.into_iter().map(button).collect()).gap(6.0));
                    }
                }
                Body::Pick(k) => kids.push(pick(k)),
                Body::Explain(_) => {}
                Body::Party(p) => kids.push(self.party_row(p)),
                _ => kids.push(opens(p)),
            }
        }
        let mut list = column(kids).gap(5.0);
        list.pad = Sides { bottom: 10.0, right: 10.0, ..Sides::default() };
        let list = scroll(self.page.id.at(1), list).width(Len::Units(860.0f32.min(self.inner())));
        self.whole(Vec::new(), vec![column(vec![list.tall()]).align(Align::Center, Align::Start).fill()], Vec::new(), 0.0)
    }

    // ---- over a page ----

    pub(super) fn sheet(&self) -> Node {
        let p = self.page;
        let short = &*p.kind == "choose";
        let mut kids = Vec::new();
        // below what scrolls, with the units it needs
        let mut foot: Vec<(Node, f32)> = Vec::new();
        // something that scrolls by itself
        let mut long = Vec::new();
        for x in &p.parts {
            match &x.body {
                Body::Story { text, pic, title } => {
                    kids.extend(pic.map(|p| framed(p, 100.0, (self.h * 0.25).min(260.0)).wide()));
                    if !title.is_empty() && **title != *p.title {
                        kids.push(head(title).lines(2));
                    }
                    kids.push(rich(text));
                }
                // answers to a question, and what can be done
                Body::Items(l) if x.slot == "act" && only_buttons(l) => {
                    let all: f32 = l.items.iter().map(|i| self.stands_w(i)).sum();
                    let buttons = l.items.iter().map(|i| button(i).wide()).collect();
                    let one = all < if short { 540.0 } else { 560.0f32.min(self.w - 100.0) };
                    let high = l.items.iter().map(|i| self.button_h(i, 420.0) + 8.0);
                    let high = if one { high.fold(0.0, f32::max) } else { high.sum() };
                    foot.push((if one { row(buttons) } else { column(buttons) }.gap(8.0), high + 6.0));
                }
                Body::Items(l) if self.colours(l) => {
                    kids.push(grid(88.0, 6, l.items.iter().enumerate().map(|(n, i)| self.colour(i, l.chosen == Some(n))).collect()).gap(6.0));
                }
                Body::Items(l) if l.items.len() > 60 => long.push(lines(l)),
                Body::Items(l) if x.slot == "more" || x.slot == "map" => kids.push(self.buttons(l, 260.0)),
                Body::Items(l) => {
                    let long = l.items.iter().any(|i| self.text_w(&i.name) + self.text_w(&i.note) > 330.0);
                    let cols = if short || self.small() || long { 1 } else { 1 + (l.items.len() > 5) as usize };
                    for (head, part) in l.parted() {
                        if !head.is_empty() {
                            kids.push(label(&head).lines(2).centered().pad(8.0, 6.0));
                        }
                        let all = part.items.iter().enumerate().map(|(n, i)| self.choice(i, part.chosen == Some(n), l.chosen.is_some()));
                        kids.push(grid(270.0, cols, all.collect()).gap(5.0));
                    }
                }
                Body::Options(o) => kids.push(column(o.iter().map(skin::entry).collect()).gap(4.0)),
                Body::Explain(_) => {}
                // in a sheet the parts of a page are a choice as any other
                Body::Pick(k) if self.pick_w(k, false) > 900.0f32.min(self.w - 160.0) || k.tabs => {
                    let control = Node::new(Kind::Choice { names: k.names.clone(), at: k.at, open: false, tabs: false }).id(k.id).help(&k.help).wide();
                    let mut words = Vec::new();
                    if !k.name.is_empty() {
                        words.push(note(&k.name));
                    }
                    words.push(control);
                    kids.push(column(words).gap(2.0));
                }
                Body::Pick(k) => kids.push(Node { key: None, ..pick(k) }),
                b @ Body::Search { .. } => kids.push(search(b).unwrap_or_else(space).wide()),
                b @ Body::People(_) => kids.push(skin::part(b, self.room).height(Len::Fit)),
                b @ Body::Own(_) => long.push(skin::part(b, self.room)),
                Body::Party(p) => kids.push(self.party_row(p)),
            }
        }
        // options are measured only once they stand somewhere: a width of its own
        let options = p.parts.iter().any(|x| matches!(x.body, Body::Options(_)));
        // (a short list is as wide as its longest name with the sign behind it)
        let names = p.parts.iter().filter_map(|x| if let Body::Items(l) = &x.body { l.items.iter().map(|i| self.text_w(&i.name)).reduce(f32::max) } else { None }).fold(0.0, f32::max);
        let (least, wide): (f32, f32) = if short { ((names + 190.0).clamp(420.0, 620.0), 620.0) } else { (if options { 860.0 } else { 560.0 }, 1000.0) };
        let look = self.skin.theme.look(Plate::Sheet);
        let mut taken = 2.0 * look.pad_y + look.depth + 24.0;
        let inner = least.min(self.w - 80.0) - 2.0 * look.pad_x;
        let mut all = Vec::new();
        if !p.title.is_empty() {
            all.push(head(&p.title).lines(2));
            taken += 48.0 * self.lines_of(&p.title, 44.0, inner).min(2) as f32 + 14.0;
        }
        if !p.note.is_empty() {
            all.push(note(&p.note).lines(2));
            taken += 32.0 * self.lines_of(&p.note, 27.0, inner).min(2) as f32 + 14.0;
        }
        // rather buttons that scroll with the rest than a sheet that is too high
        let mut foot_h: f32 = foot.iter().map(|f| f.1).sum();
        if foot_h > 0.0 && self.h - taken - foot_h < 190.0 {
            kids.extend(foot.drain(..).map(|f| f.0));
            foot_h = 0.0;
        }
        let mut most = (self.h - taken - foot_h).min(self.h - if self.low() { 150.0 } else { 240.0 }).max(150.0);
        if !long.is_empty() && !kids.is_empty() {
            most *= 0.5;
        }
        if !kids.is_empty() {
            let mut inside = column(kids).gap(12.0);
            // for the sign of the button at the edge
            inside.pad = Sides { bottom: 10.0, right: 10.0, ..Sides::default() };
            all.push(scroll(id("sheet").at(p.parts.len()), inside).height(Len::Fit).most(0.0, most));
        }
        let each = most / long.len().max(1) as f32 - 14.0;
        all.extend(long.into_iter().map(|n| n.height(Len::Units(each))));
        all.extend(foot.into_iter().map(|f| f.0));
        column(all).gap(14.0).least(least.min(self.w - 80.0), 0.0).most(wide.min(self.w - 40.0), 0.0)
    }

    /// Whether these are colours to choose from: their pictures are plain.
    fn colours(&self, l: &Items) -> bool {
        l.items.len() > 1 && l.items.iter().enumerate().all(|(n, i)| i.pic == Some(id(&format!("color:{n}"))))
    }

    fn colour(&self, i: &Item, chosen: bool) -> Node {
        let mut over = vec![framed(i.pic.unwrap_or(Id::NONE), 1.0, 1.0).fill()];
        if i.locked {
            over.push(seal(Sign::Lock, [0x6a, 0x5a, 0x4a, 255]).anchor(0.5, 0.5));
        } else if chosen {
            over.push(seal(Sign::Check, [0x3a, 0x7a, 0x28, 255]).anchor(0.5, 0.5));
        }
        let mut n = press(i.id, stack(over)).plate(Plate::Quiet).height(Len::Units(84.0f32.max(self.finger)));
        (n.first, n.off) = (i.first, i.locked);
        n.help(&i.name)
    }

    /// One of a short list.
    fn choice(&self, i: &Item, chosen: bool, marks: bool) -> Node {
        // a long name beside the token of a game, such as a tribe with the economy of another
        let turns = i.name.chars().count() > if i.badge.is_empty() { 22 } else { 12 };
        let mut n = line(i, chosen, marks, false, turns, &[]);
        n.least_h = 70.0;
        n
    }
}
