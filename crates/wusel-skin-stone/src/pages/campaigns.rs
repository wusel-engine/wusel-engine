// SPDX-License-Identifier: GPL-3.0-or-later

//! All campaigns as medals, and the way through one of them.

use super::{usual::*, *};

/// A stone of the way, with its number.
const STONE: (f32, f32) = (124.0, 88.0);

/// How large the heads are.
const HEAD: f32 = 128.0;

impl Build<'_> {
    pub(super) fn campaigns(&self) -> Option<Node> {
        let Some(Body::Items(l)) = self.page.part("main") else { return None };
        let mut rest = Rest::of(self.page);
        rest.slot("main");
        let mut top = Vec::new();
        let mut tools = Vec::new();
        let mut dropped = Vec::new();
        let mut free = self.inner() - self.head_w() - 124.0;
        for p in rest.take(|p| matches!(p.body, Body::Pick(_))) {
            let Body::Pick(k) = &p.body else { continue };
            if k.tabs && self.pick_w(k, false) + 14.0 > free {
                tools.push(pick(k));
            } else {
                match self.fitting(k, &mut free) {
                    Some(n) => top.push(n),
                    None => dropped.push(p),
                }
            }
        }
        for p in rest.take(|p| matches!(p.body, Body::Search { .. })) {
            tools.extend(search(&p.body));
        }
        let mut tale = None;
        if self.w >= 1250.0
            && let Some(Part { body: Body::Story { title, text, pic }, .. }) = rest.slot("story")
        {
            tale = Some((title, text, *pic));
        }
        dropped.extend(rest.0);
        top.extend(self.opens_rest(&dropped, free + 110.0));
        let heads: Vec<&'static str> = l.items.iter().map(|i| self.skin.looks.of(i.id, &i.badge)).collect();
        // which one the large plate tells about: a second one in another colour would only confuse
        let told = tale.and_then(|(title, _, pic)| l.items.iter().position(|i| if i.pic.is_some() { i.pic == pic } else { i.name == *title }));
        let (items, chosen) = (l.items.clone(), told.or(l.chosen));
        // (no word of a name is cut, not even with the smallest letters)
        let word = l.items.iter().flat_map(|i| i.name.split([' ', '\u{ad}'])).map(|w| self.skin.wide(w)).fold(0.0, f32::max);
        let wide = if self.w < 1000.0 { 200.0f32 } else { 236.0 }.max(word * 24.0 + 44.0);
        let told = tale.is_some();
        let most = self.name_lines(l, wide - 40.0, told);
        let mut high = 172.0 + most.0 as f32 * LINE_H;
        let mut head = HEAD;
        // no row that is half in sight, if a little more or less makes them fit
        let room = self.body_h(0.0) + 8.0 - if tools.is_empty() { 0.0 } else { BLOCK.max(self.finger) + 24.0 };
        let rows = (room / (high + 8.0)).floor().max(1.0);
        let whole = |rows: f32| room / rows - 9.0;
        if let Some(fits) = [whole(rows + 1.0), whole(rows)].into_iter().find(|h| (high - 38.0..high * 1.2).contains(h)) {
            head = head.min(head + fits - high);
            high = fits;
        }
        let make = move |n: usize| tile(&items[n], chosen == Some(n), Some((heads[n], head)), told, most);
        let mut body = Vec::new();
        if !tools.is_empty() {
            body.push(turning(tools).gap(12.0));
        }
        body.push(with_ids(cards(l.id, l.items.len(), wide, high, make).gap(8.0), l));
        let mut main = column(body).fill();
        let mut reads = self.reads(&["medals"]);
        if let Some((title, text, pic)) = tale {
            let item = l.items.iter().find(|i| i.pic.is_some() && i.pic == pic);
            reads.extend(item.into_iter().flat_map(|i| self.reads(&[&format!("face.{}", self.skin.looks.of(i.id, &i.badge))])));
            let w = (self.inner() * 0.31).clamp(380.0, 540.0);
            let left = self.teller(title, text, pic, item, (w - 60.0, self.body_h(0.0))).width(Len::Units(w)).tall();
            main = row(vec![left, main]).align(Align::Stretch, Align::Start).gap(20.0).fill();
        }
        let mut all = self.whole(top, vec![main], Vec::new(), 0.0);
        all.kids.splice(0..0, reads);
        Some(all)
    }

    /// The large plate: a settler of this campaign, and what it is about.
    fn teller(&self, name: &str, text: &str, pic: Option<Pic>, item: Option<&Item>, (w, h): (f32, f32)) -> Node {
        let mut over = Vec::new();
        // few words leave more room for the settler
        let lines: usize = text.lines().map(|l| self.lines_of(l, 28.0, w).max(1)).sum();
        let above = 48.0 * self.lines_of(name, 41.0, w).min(2) as f32 + 38.0 + 34.0 + 40.0;
        // (a window for words is never lower than that)
        let words_h = (38.0 * lines as f32).max(150.0) + above;
        let few = !self.low() && words_h < h * 0.5 - 20.0;
        // many of them move, in a window of some lines
        let words_h = if few { words_h } else { words_h.min((h * 0.5).max(above + 150.0)) };
        match item {
            Some(i) => {
                let d = if few { (h - words_h - 70.0).min(w - 40.0).min(344.0) } else { (self.h * 0.28).min(300.0).min(if self.low() { f32::MAX } else { h - words_h - 60.0 }) };
                let head = self.skin.looks.of(i.id, &i.badge);
                over.push(sized(&format!("face.{head}"), d, d).anchor(0.5, 0.5));
                over.push(at_corner(row(coins(&i.badge, 60.0)).gap(2.0), 0.0));
            }
            None => over.extend(pic.map(|p| framed(p, 1.0, 1.0).fill())),
        }
        let mut words = vec![head(name).lines(2)];
        if let Some(i) = item {
            if !i.note.is_empty() {
                words.push(note(&i.note));
            }
            words.extend(i.progress.filter(|p| *p > 0.0).map(|p| progress(p).wide()));
        }
        let inside = if self.low() {
            // all of it moves: a text of its own would be too small, and hard to
            // get to with a stick
            words.push(rich(text));
            let words = column(words).gap(8.0).pad(10.0, 4.0);
            scroll("teller", column(vec![stack(over).width(Len::Fill(1.0)).height(Len::Units(self.h * 0.37)), words]).gap(10.0))
        } else {
            words.push(scroll("teller", column(vec![rich(text)])));
            let words = column(words).gap(8.0).pad(10.0, 4.0).fill();
            column(vec![stack(over).width(Len::Fill(1.0)).height(Len::Fill(1.0)), words.height(Len::Units(words_h))]).gap(10.0).fill()
        };
        tray(vec![inside])
    }

    // ---- the way through one campaign ----

    pub(super) fn campaign(&self) -> Option<Node> {
        let Some(Body::Items(l)) = self.page.part("main") else { return None };
        if self.low() || self.small() || l.items.is_empty() {
            return None;
        }
        let mut rest = Rest::of(self.page);
        rest.slot("main");
        let mut top = Vec::new();
        let mut foot = Vec::new();
        let mut acts = Vec::new();
        let mut dropped = Vec::new();
        let mut free = self.inner() - self.head_w() - 124.0;
        for p in rest.take(|p| matches!(p.body, Body::Pick(_))) {
            let Body::Pick(k) = &p.body else { continue };
            if let Some(n) = self.fitting(k, &mut free) {
                top.push(n);
            } else if p.slot == "difficulty" {
                foot.push(pick(k));
            } else {
                dropped.push(p);
            }
        }
        let tale = rest.slot("story").and_then(|p| if let Body::Story { title, text, pic } = &p.body { Some((title, text, *pic)) } else { None });
        let mut foot_h = BLOCK.max(self.finger);
        if let Some(Part { body: Body::Items(a), .. }) = rest.slot("act") {
            acts.extend(a.items.iter().map(|i| self.stands(i)));
            foot_h = a.items.iter().map(|i| self.button_h(i, self.stands_w(i))).fold(foot_h, f32::max);
        }
        dropped.extend(rest.0);
        top.extend(self.opens_rest(&dropped, free + 110.0));
        let on_map = l.items.iter().any(|i| i.place.is_some());
        let world = tale.as_ref().and_then(|t| t.2).filter(|_| on_map);
        let mut words = Vec::new();
        let mut pic = None;
        if let Some((t, text, p)) = tale {
            // without much room the title scrolls too
            let both = self.h < 1040.0 && world.is_none();
            words.extend((!both).then(|| head(t).lines(2)));
            words.push(scroll("mission", column(both.then(|| head(t).lines(2)).into_iter().chain([rich(text)]).collect())));
            pic = p;
        }
        let words = column(words).gap(6.0).pad(10.0, 2.0).fill();
        let higher = if foot.is_empty() { 0.0 } else { BLOCK.max(self.finger) + 12.0 };
        let body_h = self.body_h(foot_h) - higher;
        let body = match world {
            Some(p) => {
                // a map as large as there is room for, what it is about beside it
                let w = ((body_h - 40.0) * 4.0 / 3.0).min(self.inner() * 0.62);
                let places = item_stones(l, p, |i, n| self.stone(i, l.chosen == Some(n), 92.0));
                let map = tray(vec![places.fill()]).width(Len::Units(w)).height(Len::Units(w * 0.75)).own(Align::Start);
                row(vec![map, tray(vec![words]).fill()]).align(Align::Stretch, Align::Center).gap(16.0).fill()
            }
            None => {
                let card_h = if self.h >= 1040.0 { 256.0 } else { (2.0 * self.finger + 56.0).max(226.0) };
                let field = (self.inner(), body_h - card_h - 14.0);
                let mut below: Vec<Node> = pic.map(|p| framed(p, card_h * 1.4, 1.0).tall()).into_iter().collect();
                below.push(words);
                let below = row(below).align(Align::Stretch, Align::Start).gap(14.0).plate(Plate::Panel).height(Len::Units(card_h));
                column(vec![self.path(l, field).fill(), below]).gap(14.0).fill()
            }
        };
        let mut all = vec![body];
        if !foot.is_empty() {
            all.push(turning(foot).gap(12.0).align(Align::Center, Align::End));
        }
        Some(self.whole(top, all, acts, foot_h))
    }

    fn stone(&self, i: &Item, chosen: bool, size: f32) -> Node {
        let shut = i.locked || i.sign == Some(Sign::Lock);
        let h = STONE.1 * size / STONE.0;
        let role = if size > 100.0 { Role::Title } else { Role::Label };
        let mut kids = Vec::new();
        if shut {
            kids.push(sign(Sign::Lock, h * 0.34).anchor(0.92, 0.04));
        } else if i.sign == Some(Sign::Check) {
            kids.push(sign(Sign::Check, h * 0.4).anchor(0.94, 0.02));
        }
        kids.push(label(&i.badge).role(role).centered().width(Len::Units(size * 0.7)).anchor(0.5, 0.5));
        let mut n = press(i.id, stack(kids).fill()).plate(Plate::Button).chosen(chosen);
        n.pad = Sides::of(-20.0, -8.0);
        (n.first, n.hold) = (i.first, i.hold);
        // a stone that is still shut can be looked at, but says so
        n.off = i.locked;
        let help = if i.help.is_empty() { &i.note } else { &i.help };
        let help = if help.is_empty() { i.name.to_string() } else { format!("{}: {help}", i.name) };
        n.width(Len::Units(size)).height(Len::Units(h)).help(&help)
    }

    /// Stones with small ones between them, in turns if they are many.
    fn path(&self, l: &Items, (w, h): (f32, f32)) -> Node {
        let n = l.items.len();
        let most = ((w / 190.0) as usize).clamp(2, 12);
        let lanes = n.div_ceil(most);
        let cols = n.div_ceil(lanes).max(2);
        // room for whoever stands on the first row
        let above = 126.0;
        let wave = if lanes == 1 { ((h - above - STONE.1) / 2.0).clamp(0.0, 90.0) } else { 12.0 };
        let step_y = ((h - above - STONE.1 - 2.0 * wave) / (lanes.max(2) - 1) as f32).clamp(176.0, 230.0);
        let need = above + (lanes - 1) as f32 * step_y + STONE.1 + 2.0 * wave;
        let all = (w - 24.0, need.max(h - 8.0));
        let step_x = ((all.0 - STONE.0) / (cols - 1) as f32).min(330.0);
        let left = (all.0 - STONE.0 - step_x * (cols - 1) as f32) / 2.0;
        let spot = |i: usize| {
            let (lane, c) = (i / cols, i % cols);
            let c = if lane % 2 == 1 { cols - 1 - c } else { c };
            let x = left + STONE.0 / 2.0 + c as f32 * step_x;
            let y = above + wave + STONE.1 / 2.0 + lane as f32 * step_y;
            (x, y + wave * (c as f32 * 1.15 + 0.6).sin())
        };
        let mut kids = Vec::new();
        for i in 1..n {
            let (a, b) = (spot(i - 1), spot(i));
            let far = ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt();
            // small stones where the large ones leave room
            let edge = STONE.0 * 0.5 / far;
            let some = ((far - STONE.0) / 52.0).max(1.0) as usize;
            for k in 0..some {
                let t = edge + (1.0 - 2.0 * edge) * (k as f32 + 0.5) / some as f32;
                let (x, y) = (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
                kids.push(at(space().plate(Plate::Key), (x - 20.0, y - 14.0, 40.0, 28.0), all));
            }
        }
        let (sw, sh) = STONE;
        for (i, item) in l.items.iter().enumerate() {
            let (x, y) = spot(i);
            if item.sign == Some(Sign::Check) && l.chosen != Some(i) {
                kids.push(at(piece("flag"), (x - 6.0, y - sh / 2.0 - 84.0, 56.0, 96.0), all));
            }
            kids.push(at(self.stone(item, l.chosen == Some(i), sw), (x - sw / 2.0, y - sh / 2.0, sw, sh), all));
        }
        if let Some(i) = l.chosen.filter(|i| *i < n) {
            let (x, y) = spot(i);
            kids.push(at(piece("chief"), (x - 62.0, y - sh / 2.0 - 124.0, 124.0, 140.0), all));
        }
        scroll("path", stack(kids).width(Len::Units(all.0)).height(Len::Units(all.1)))
    }
}

/// Stones at their places on a picture of the world.
fn item_stones(l: &Items, pic: Pic, make: impl Fn(&Item, usize) -> Node) -> Node {
    let kids = l.items.iter().enumerate().map(|(n, i)| (i.place.unwrap_or((0.5, 0.5)), make(i, n))).collect();
    let mut n = places(l.id, kids);
    if let Kind::Places(p) = &mut n.kind {
        p.pic = Some(pic);
    }
    n
}
