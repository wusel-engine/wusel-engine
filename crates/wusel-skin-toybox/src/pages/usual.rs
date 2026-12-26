//! Everything without a page of its own: what it is about in a tray, words
//! and buttons beside it, the builder below. Nothing is left out: what has no
//! room gets a button that opens it over the page.

use super::*;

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
    // three of them, or as many as two lines of large letters have room for
    let some = |names: Vec<&str>| {
        let mut long = 0;
        let fits = |n: &&&str| {
            long += n.chars().count() + 2;
            long <= 38
        };
        let count = names.iter().take(3).take_while(fits).count().max(1).min(names.len());
        let more = if names.len() > count { " …" } else { "" };
        format!("{}{more}", names[..count].join(", "))
    };
    match b {
        Body::Items(l) => some(l.items.iter().map(|i| &*i.name).collect()),
        Body::Pick(k) => {
            let now = k.names.get(k.at).map_or("", |n| n);
            if k.name.is_empty() { now.into() } else { format!("{}: {now}", k.name) }
        }
        Body::Options(o) => {
            let heads: Vec<&str> = o.iter().filter(|e| matches!(e.value, Value::Head)).map(|e| &*e.name).collect();
            leading(o).unwrap_or_else(|| some(if heads.is_empty() { o.iter().map(|e| &*e.name).collect() } else { heads }))
        }
        Body::Search { hint, .. } => hint.to_string(),
        Body::Story { title, .. } => title.to_string(),
        Body::Party(p) => p.first(),
        Body::People(_) | Body::Explain(_) | Body::Own(_) => String::new(),
    }
}

pub(super) fn opens(p: &Part) -> Node {
    let text = contents(&p.body);
    let sign_of = match p.slot {
        "filter" => Mark::Usual(Sign::Search),
        "rules" => Mark::Own("shield"),
        "chat" => Mark::Own("feather"),
        _ => Mark::Own("dots"),
    };
    press(behind(p.slot), row(vec![sign_of.node(32.0), label(&text).lines(2).wide()]).gap(14.0)).plate(Plate::Button).help(&text)
}

/// Buttons of known widths, which get all of it: what stands beside them has
/// to do with the rest.
pub(super) fn in_a_row(buttons: Vec<Node>) -> Node {
    let w: f32 = buttons.iter().map(|n| if let Len::Units(w) = n.w { w + 8.0 } else { 0.0 }).sum();
    row(buttons).gap(8.0).width(Len::Units(w - 8.0)).least(w - 8.0, 0.0)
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
    /// Units for a text of one line in the letters of buttons.
    pub(super) fn text_w(&self, s: &str) -> f32 {
        self.skin.wide(s) * 30.0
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
            l.items.iter().map(|i| self.lines_of(&i.name[i.name.len() - name(i)..], 27.5, w)).max().unwrap_or(1)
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

    pub(super) fn stands_w(&self, i: &Item) -> f32 {
        let signs = if mark(i).is_some() { 54.0 } else { 0.0 } + if i.key.is_some() { 60.0 } else { 0.0 };
        if i.rank != Rank::Main {
            let words = self.text_w(&i.name) + 6.0;
            // on two lines if it is long, but no word is cut
            let least = i.name.split(' ').map(|w| self.text_w(w)).fold(0.0, f32::max) + 6.0;
            return words.min(least.max(words * 0.65).max(200.0)) + 64.0 + signs;
        }
        // a note has three lines, a short one only one
        let told = self.skin.wide(&i.note) * 27.0;
        let words = (self.skin.wide(&i.name) * 46.0).max(told / 2.0).max(told.min(230.0) + 10.0);
        (words + 64.0 + signs).clamp(260.0, 640.0)
    }

    /// Units a button needs, about.
    pub(super) fn button_h(&self, i: &Item, w: f32) -> f32 {
        let main = i.rank == Rank::Main;
        let (size, pads, signs) = if main { (38.0, 54.0, 54.0) } else { (30.0, 34.0, 48.0) };
        let mut x = w - if main { 64.0 } else { 56.0 };
        for (there, k) in [(mark(i).is_some(), signs), (i.key.is_some(), 60.0), (i.pic.is_some(), 110.0), (!i.badge.is_empty(), 58.0)] {
            x -= if there { k } else { 0.0 };
        }
        // rather too much than a name that is cut
        let x = (x - 10.0).max(40.0);
        let name = if self.lines_of(&i.name, size, x) > 1 { 2.46 } else { 1.18 } * size;
        let note = if i.note.is_empty() { 0.0 } else { self.lines_of(&i.note, 27.0, x).min(3) as f32 * 34.0 };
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

    /// How wide a name is on two lines, for a letter of one unit.
    fn halved(&self, name: &str) -> f32 {
        let at = |(n, c): (usize, char)| {
            let (a, b) = (&name[..n], &name[n + c.len_utf8()..]);
            matches!(c, ' ' | '\u{ad}').then(|| self.skin.wide(a).max(self.skin.wide(b)))
        };
        name.char_indices().filter_map(at).fold(self.skin.wide(name), f32::min)
    }

    /// Units that one of several buttons side by side needs, so that its name
    /// has room on two lines.
    fn half(&self, some: &[&Item], least: f32) -> f32 {
        let need = |i: &&Item| {
            self.halved(&i.name) * 28.0 + 65.0 + if mark(i).is_some() { 48.0 } else { 0.0 } + if i.key.is_some() { 60.0 } else { 0.0 }
        };
        some.iter().map(need).fold(least, f32::max)
    }

    /// Units the head of the page needs.
    pub(super) fn head_w(&self) -> f32 {
        self.skin.wide(&self.page.title) * 64.0 + 200.0
    }

    /// The buttons of a slot: the important ones wide, the others side by
    /// side.
    pub(super) fn buttons(&self, l: &Items, least: f32) -> Node {
        let (main, other): (Vec<&Item>, Vec<&Item>) = l.items.iter().partition(|i| i.rank == Rank::Main);
        let mut kids: Vec<Node> = main.into_iter().map(|i| button(i).wide()).collect();
        if !other.is_empty() {
            // one below the other only where the toolkit has no other way
            let least = if other.len() == 1 { 100.0 } else { self.half(&other, least) };
            kids.push(grid(least, 2.min(other.len()), other.into_iter().map(button).collect()).gap(6.0));
        }
        column(kids).gap(6.0)
    }

    /// Units for what stands below a line of the options.
    fn note_h(&self, e: &Entry) -> f32 {
        skin::note_h(e, self.w - 60.0, |s, size, w| self.lines_of(s, size, w) as u16)
    }

    /// Options, under each other.
    pub(super) fn entries(&self, slot: &str, all: &Rc<[Entry]>) -> Node {
        // (the narrowest wide list: that of a match, beside its map)
        let kids = skin::entries(all, self.room, self.w * 0.6);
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
        let (mx, my) = self.margin();
        let two = middle.len() > 1;
        // the row at the top: what counts for the whole page, while it fits
        let mut top = Vec::new();
        let mut free = self.w - 2.0 * mx - self.head_w() - 24.0;
        let mut tools = Vec::new();
        let mut blocks = None;
        for p in rest.take(is_tabs) {
            let Body::Pick(k) = &p.body else { continue };
            let long = k.names.iter().any(|n| n.chars().count() > 4);
            // (the buttons at the foot need a row of their own)
            let foot = if low && self.page.part("act").is_some() { BLOCK.max(self.finger) + 8.0 } else { 0.0 };
            // (lower where there are many of them beside options; if a name needs two lines all of them have no room)
            let most = BLOCK.max(self.finger);
            let (told, longest) = (self.page.told.is_some(), k.names.iter().map(|n| self.text_w(n)).fold(0.0, f32::max));
            let across = if told { (longest + 50.0).clamp(370.0, 460.0) } else { 370.0 };
            let least = if !told { most } else if longest > 410.0 { f32::MAX } else { most.min(self.finger.max(70.0)) };
            let each = ((self.h - foot - if low { 140.0 } else { 290.0 }) / k.names.len().max(1) as f32 - 4.0).min(most);
            if self.w >= 1500.0 && long && !two && blocks.is_none() && each >= least {
                blocks = Some(self.tab_blocks(k, (across, each)));
            } else if low && self.pick_w(k, false) + 14.0 < free {
                free -= self.pick_w(k, false) + 14.0;
                top.push(pick(k));
            } else {
                tools.push(pick(k));
            }
        }
        for p in rest.take(|p| matches!(p.body, Body::Search { .. })) {
            let least = if let Body::Search { hint, .. } = &p.body { self.text_w(hint) + 190.0 } else { 0.0 };
            let w = least.max(380.0);
            if low && free > w {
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
        let mut side: Vec<Node> = Vec::new();
        let mut foot: Vec<Node> = Vec::new();
        let explains = !low && self.page.parts.iter().any(|p| matches!(p.body, Body::Explain(_)));
        let noted = if self.page.note.is_empty() || low { 0.0 } else { 34.0 };
        // tabs for fingers are higher than the name of the page
        let head_h = (self.finger + 19.0).max(98.0) + 12.0;
        let body_h = self.h - 2.0 * my - head_h - noted - if explains { 130.0 } else { 0.0 };
        let high = BLOCK.max(self.finger) + 8.0;
        let side_w = (self.w - 2.0 * mx - if blocks.is_some() { 390.0 } else { 0.0 } - 20.0) / 2.9;
        // as much of it as there is room for, the rest behind the last button
        let mut acts = act.and_then(|p| if let Body::Items(l) = &p.body { Some(l.clone()) } else { None });
        if let (Some(p), Some(l), Some(_)) = (act, &mut acts, tale) {
            let mut some = l.items.to_vec();
            while self.buttons_h(l, side_w) + 8.0 + self.story_least() > body_h
                && let Some(n) = some.iter().rposition(|i| i.rank != Rank::Main)
            {
                some.remove(n);
                l.items = some.clone().into();
            }
            if let Body::Items(all) = &p.body && all.items.len() > some.len() {
                dropped.push(p);
            }
        }
        // the same in one row, where nothing stands beside the middle
        if let (Some(p), Some(l), None) = (act, &mut acts, tale) {
            let wide = |some: &[Item]| some.iter().map(|i| self.stands_w(i) + 8.0).sum::<f32>();
            let mut some = l.items.to_vec();
            while wide(&some) > self.w - 2.0 * mx
                && let Some(n) = some.iter().rposition(|i| i.rank != Rank::Main)
            {
                some.remove(n);
            }
            if some.len() < l.items.len() {
                l.items = some.into();
                dropped.push(p);
            }
        }
        let act_h = match &acts {
            Some(l) => self.buttons_h(l, side_w) + 8.0,
            None => act.map_or(0.0, |_| high),
        };
        let mut spare = body_h - act_h - self.story_least();
        let mut below: Vec<Node> = Vec::new();
        if tale.is_some() || two {
            for p in rest.take(|p| !matches!(p.body, Body::Story { .. })) {
                let (n, h) = match &p.body {
                    Body::Items(l) if only_buttons(l) => (self.buttons(l, 180.0), self.buttons_h(l, side_w) + 8.0),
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
            let mut room = self.w - 2.0 * mx - act.map_or(0.0, |p| self.row_w(p));
            for p in rest.take(|p| matches!(&p.body, Body::Items(l) if only_buttons(l))) {
                let w = self.row_w(p);
                if !low && w < room
                    && let Body::Items(l) = &p.body
                {
                    room -= w;
                    foot.extend(l.items.iter().map(|i| self.stands(i)));
                } else {
                    dropped.push(p);
                }
            }
        }
        dropped.extend(rest.0);
        dropped.retain(|p| !p.opens_itself());
        if let Some(Part { body: Body::Story { title, text, pic }, slot, .. }) = tale {
            side.push(self.story(slot, title, text, *pic, spare + self.story_least()).height(Len::Fill(1.0)));
        } else if let Some(Part { body: Body::Own(f), .. }) = tale {
            let inner = Room { w: side_w - 44.0, h: spare + self.story_least(), ..*self.room };
            side.push(tray(vec![f(&inner).fill()]).height(Len::Fill(1.0)));
        }
        side.extend(below);
        // one thing that leads on says where to, instead of a button that hides it
        let more = self.lone(&dropped, free + 124.0).map(|i| self.stands(i)).or_else(|| opens_all(&dropped));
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
        let left = self.w - 2.0 * mx - if side.is_empty() { 0.0 } else { side_w + 20.0 } - if blocks.is_some() { 390.0 } else { 0.0 };
        let middle: Vec<Part> = middle.into_iter().map(|p| p.within(left - 60.0)).collect();
        body.push(self.middle(middle.iter().collect()));
        let body = column(body).fill();
        let mut kids = vec![self.top(top)];
        if side.is_empty() {
            kids.push(self.beside(blocks, body));
        } else {
            let left = body.wide().tall();
            let right = column(side).gap(8.0).width(Len::Units(side_w)).tall();
            kids.push(self.beside(blocks, row(vec![left, right]).align(Align::Stretch, Align::Start).gap(20.0).fill()));
        }
        // the builder and the button that ends the page share a row
        let foot_w: f32 = act.map_or(0.0, |p| if let Body::Items(l) = &p.body { l.items.iter().map(|i| self.stands_w(i) + 8.0).sum() } else { 0.0 });
        let beside = self.w - 2.0 * mx - foot_w - 20.0;
        let few = foot.len() <= 2 && beside >= BESIDE;
        match (self.helper(if few && !foot.is_empty() { beside } else { self.w }), foot.is_empty()) {
            (h, true) => kids.extend(h),
            (Some(h), _) if few => kids.push(row(vec![h.wide(), in_a_row(foot)]).gap(20.0)),
            (h, _) => {
                kids.push(turning(foot).gap(8.0).align(Align::Center, Align::End));
                kids.extend(h);
            }
        }
        self.whole(kids)
    }

    /// The only button in what has no room below the middle, if there is some in the first row.
    fn lone<'a>(&self, dropped: &[&'a Part], free: f32) -> Option<&'a Item> {
        let &[p] = dropped else { return None };
        let Body::Items(l) = &p.body else { return None };
        let [i] = &l.items[..] else { return None };
        (only_buttons(l) && i.rank != Rank::Main && self.stands_w(i) + 14.0 < free).then_some(i)
    }

    /// Units for buttons in one row.
    pub(super) fn row_w(&self, p: &Part) -> f32 {
        let Body::Items(l) = &p.body else { return 0.0 };
        l.items.iter().map(|i| self.text_w(&i.name) * if i.rank == Rank::Main { 1.3 } else { 1.0 } + 130.0).sum()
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
        let middle: Vec<Part> = middle.into_iter().map(|p| p.within(self.w - 2.0 * self.margin().0 - 60.0)).collect();
        let middle: Vec<&Part> = middle.iter().collect();
        rest.0.retain(|p| !p.opens_itself());
        let mut kids = Vec::new();
        let mut foot = Vec::new();
        // with very large letters a row less, and no notes on buttons
        let tiny = self.tiny();
        let options = middle.iter().any(|m| matches!(m.body, Body::Options(_) | Body::People(_)));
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
        // a picture and what changes it: one above the other they have no room
        let beside = tiny && options && self.w > 800.0 && middle.len() == 2 && middle.iter().any(|p| matches!(p.body, Body::Own(_)));
        if beside {
            kids.push(row(middle.iter().map(|p| self.part(p.slot, &p.body).fill()).collect()).gap(10.0).fill());
        }
        for p in middle.iter().filter(|_| !beside) {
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
        let mut all = vec![self.top(top)];
        all.extend(kids);
        if !foot.is_empty() {
            all.push(row(foot).gap(8.0));
        }
        self.whole(all)
    }

    /// A page that only says something.
    fn words(&self, mut rest: Rest) -> Node {
        let act = rest.slot("act");
        let tale = rest.slot("story");
        let tabs = rest.take(is_tabs);
        let mut kids: Vec<Node> = Vec::new();
        for p in tabs {
            if let Body::Pick(k) = &p.body {
                kids.push(pick(k));
            }
        }
        let bar = rest.slot("bar");
        if let Some(Part { body: Body::Story { title, text, pic }, .. }) = tale {
            kids.push(self.speech(title, text, *pic));
        }
        if let Some(Part { body: Body::Items(l), .. }) = bar {
            for i in l.items.iter() {
                let mut words = vec![label(&i.name).wide()];
                if !i.note.is_empty() {
                    words.push(note(&i.note));
                }
                if self.tiny() {
                    words.clear();
                }
                let all = column(vec![row(words), progress(i.progress.unwrap_or(0.0)).id(i.id).wide()]).gap(8.0);
                kids.push(all.plate(Plate::Button));
            }
        }
        kids.extend(rest.0.iter().map(|p| match &p.body {
            Body::Items(l) => self.buttons(l, 220.0),
            _ => opens(p),
        }));
        if let Some(Part { body: Body::Items(l), .. }) = act {
            kids.push(turning(l.items.iter().map(|i| self.stands(i)).collect()).align(Align::Center, Align::Center));
        }
        let body = column(kids).gap(10.0).fill().most(1180.0, 0.0).own(Align::Center);
        let mut all = vec![self.top(Vec::new()), body];
        all.extend(self.helper(self.w));
        self.whole(all)
    }

    /// What is to be said, by somebody.
    fn speech(&self, name: &str, text: &str, pic: Option<Pic>) -> Node {
        let high = (self.h - 2.0 * self.margin().1 - 330.0 - if self.low() { 0.0 } else { 130.0 }).clamp(290.0, 460.0);
        let tight = self.tiny();
        let long = text.len() > 420 || tight;
        let words = if tight {
            vec![scroll("speech", column(vec![head(name).lines(3), rich(text)]))]
        } else {
            vec![title(name).lines(2), scroll("speech", column(vec![rich(text)]))]
        };
        let mut kids = vec![column(words).gap(10.0).pad(18.0, 10.0).fill()];
        if self.w > 1000.0 {
            let who = match pic {
                Some(p) => framed(p, 1.0, 1.0),
                None => picture("toy.large.builder", 1.0, 1.0),
            };
            let mut who = who.fill();
            if let (None, Kind::Picture { fit, .. }) = (pic, &mut who.kind) {
                *fit = Fit::Whole;
            }
            let who = stack(vec![solid(PLAIN.room, 18.0), who]);
            kids.insert(0, who.width(Len::Units(if pic.is_some() { high * 1.25 } else { high * 0.9 })).tall());
        }
        let n = row(kids).align(Align::Stretch, Align::Start).gap(8.0);
        let mut n = card(Id::NONE, None, n);
        n.press = false;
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
        let blocks = skin::pick_items(k, |_, name| row(vec![label(name).lines(2).wide()]));
        // (a lower one is that high, whatever `held` says)
        let whole = high >= BLOCK.max(self.finger);
        let one = |b: Node| if whole { b.least(0.0, high) } else { b.height(Len::Units(high)) };
        let blocks: Vec<Node> = blocks.into_iter().map(|b| one(b.plate(Plate::Button))).collect();
        column(blocks).gap(4.0).width(Len::Units(across)).id(k.id)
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
                if self.short(b) {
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
                let mut inner = Room { w: self.w - 2.0 * self.margin().0 - 44.0, ..*self.room };
                if self.page.is_broad() {
                    // (without the name of the page and the row with what can be done)
                    inner.h -= 2.0 * self.margin().1 + if self.low() { 200.0 } else { 270.0 };
                }
                tray(vec![f(&inner).fill()])
            }
            b => tray(vec![skin::part(b, self.room)]),
        }
    }

    /// A page of buttons only.
    fn menu(&self) -> Node {
        let wide = 860.0f32.min(self.w - 40.0);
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
                Body::Party(x) => kids.push(self.shelf(x, wide - 10.0, 104.0)),
                _ => kids.push(opens(p)),
            }
        }
        let mut list = column(kids).gap(6.0);
        list.pad = Sides { bottom: 10.0, right: 10.0, ..Sides::default() };
        let list = scroll(self.page.id.at(1), list).width(Len::Units(wide));
        let mut all = vec![self.crown(), list.tall()];
        all.extend(self.helper(self.w));
        self.whole(all).align(Align::Center, Align::Start)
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
                            kids.push(label(&head).lines(2).pad(8.0, 6.0));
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
                Body::Party(p) => kids.push(self.shelf(p, 520.0, 100.0)),
                b @ Body::Own(_) => long.push(skin::part(b, self.room)),
            }
        }
        // options are measured only once they stand somewhere: a width of its own
        let options = p.parts.iter().any(|x| matches!(x.body, Body::Options(_)));
        // (a picture beside the names, as tribes have it, needs room of its own)
        let drawn = p.parts.iter().any(|x| matches!(&x.body, Body::Items(l) if l.items.iter().any(|i| i.pic.is_some() && !i.badge.is_empty())));
        // (a short list is as wide as its longest name with the sign behind it)
        let names = p.parts.iter().filter_map(|x| if let Body::Items(l) = &x.body { l.items.iter().map(|i| self.text_w(&i.name)).reduce(f32::max) } else { None }).fold(0.0, f32::max);
        let (least, wide): (f32, f32) = if short { ((names + 190.0).clamp(if drawn { 560.0 } else { 420.0 }, 620.0), 620.0) } else { (if options { 860.0 } else { 560.0 }, 1000.0) };
        let look = self.skin.theme.look(Plate::Sheet);
        let mut taken = 2.0 * look.pad_y + look.depth + 24.0;
        let inner = least.min(self.w - 80.0) - 2.0 * look.pad_x;
        let mut all = Vec::new();
        if !p.title.is_empty() {
            all.push(head(&p.title).lines(2));
            taken += 48.0 * self.lines_of(&p.title, 44.0, inner).min(2) as f32 + 14.0;
        }
        if !p.note.is_empty() {
            // (how many can play, and that a large match may be slow: that takes three)
            let lines = if self.low() { 2 } else { 3 };
            all.push(note(&p.note).lines(lines));
            taken += 32.0 * self.lines_of(&p.note, 27.0, inner).min(lines.into()) as f32 + 14.0;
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
        let mut over = vec![solid(INK, 16.0)];
        let mut c = framed(i.pic.unwrap_or(Id::NONE), 1.0, 1.0);
        c.w = Len::Fill(1.0);
        c.h = Len::Fill(1.0);
        over.push(column(vec![c]).pad(4.0, 4.0).fill());
        if i.locked {
            over.push(round(WHITE, sign(Sign::Lock, 22.0).tone(Tone::Is(INK)), 36.0).anchor(0.5, 0.5));
        } else if chosen {
            over.push(round(color(pieces::GREEN), sign(Sign::Check, 24.0).tone(Tone::Is(INK)), 38.0).anchor(0.5, 0.5));
        }
        let mut n = press(i.id, stack(over)).plate(Plate::Quiet).height(Len::Units(84.0f32.max(self.finger)));
        (n.first, n.off) = (i.first, i.locked);
        n.help(&i.name)
    }

    /// One of a short list.
    fn choice(&self, i: &Item, chosen: bool, marks: bool) -> Node {
        // a long name beside the token of a game, such as a tribe with the economy of another
        let turns = !i.badge.is_empty() && i.name.chars().count() > 12;
        let mut n = line(i, chosen, marks, turns, &[]);
        n.least_h = 70.0;
        n
    }
}
