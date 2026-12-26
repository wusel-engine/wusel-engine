// SPDX-License-Identifier: GPL-3.0-or-later
//! Two pages with an arrangement of their own: the start page, scenery that
//! rises from the open book, and the campaigns as one painted map.

use crate::{
    book::{Maker, standing},
    color,
    pieces::*,
    scene::{BOOK, DEEP, SCENE},
    world,
};
use wusel_ui::{node::*, page::*, skin, theme::{Plate, Role}};

/// A child of a stack of this size, with its upper left corner at a place.
fn put(n: Node, x: f32, y: f32, w: f32, h: f32, all: (f32, f32)) -> Node {
    let part = |at: f32, size: f32, all: f32| if all - size > 0.5 { (at / (all - size)).clamp(0.0, 1.0) } else { 0.0 };
    let (ax, ay) = (part(x, w, all.0), part(y, h, all.1));
    n.width(Len::Units(w)).height(Len::Units(h)).anchor(ax, ay)
}

impl Maker<'_> {
    /// `None`: there is no room for it, or something on it is unknown.
    pub fn start(&self) -> Option<Node> {
        let (page, room) = (self.page, self.room);
        let known = |p: &Part| matches!((p.slot, &p.body), ("main" | "news" | "more", Body::Items(_)) | ("people", Body::Party(_)) | ("help", Body::Explain(_)));
        if !page.parts.iter().all(known) {
            return None;
        }
        let items = |slot: &str| match page.part(slot) {
            Some(Body::Items(l)) => l.items.to_vec(),
            _ => Vec::new(),
        };
        // the ways into the game, and everything else that is there
        let (main, mut more): (Vec<Item>, Vec<Item>) = items("main").into_iter().partition(|i| i.rank != Rank::Small);
        more.extend(items("more"));
        let (going, mut areas): (Vec<Item>, Vec<Item>) = main.into_iter().partition(|i| i.id == id("continue") || i.id == id("go-on"));
        // what is new comes first of the small things
        more.splice(0..0, items("news"));
        let party = page.parts.iter().find_map(|p| if let Body::Party(x) = &p.body { Some(x) } else { None });
        if areas.len() > 4 {
            more.splice(0..0, areas.split_off(3));
        }
        if areas.is_empty() || room.w < 1240.0 {
            return None;
        }
        // a slip with two lines of text
        let t = self.stand.t.max(72.0);
        // (beside those who play there is no room for tiles with long names)
        let tiles = more.len() <= 4 && room.h > 900.0 && party.is_none();
        // more to show: a larger book
        let w = if tiles { BOOK.0.min(room.w - 40.0) } else { (room.w - 40.0).min(1800.0) };
        let inside = w * 0.875;
        let help = if room.h > 880.0 { 42.0 } else { 0.0 };
        let (gap, near) = (16.0, 58.0);
        // the page of the book ends 60 before its picture does
        let edge = if room.h > 880.0 { 40.0 } else { 16.0 };
        let main_h = t.max(92.0);
        let middle = !going.is_empty() || party.is_some() || tiles;
        // twelve figures in two rows, where the page is high enough
        let crowd = if party.is_some() && room.h >= 960.0 { 146.0 } else { 0.0 };
        let middle_h = if !middle { 0.0 } else if tiles || !going.is_empty() { t.max(104.0) } else { t.max(76.0) }.max(crowd);
        let fixed = main_h + gap + middle_h + if middle { gap } else { 0.0 } + help;
        let sky = |lines: usize| (room.h - fixed - lines as f32 * (t + 12.0) - near - edge - 10.0).min(SCENE.1);
        // rows of small things, with as many columns as their names allow; the
        // scenery needs room too: then the last one opens the rest
        let need = more.iter().map(|i| word(&i.name, 28.0).max(wide(&i.name, 28.0) * 0.62) + 92.0).fold(170.0, f32::max);
        let cols = ((inside / need) as usize).clamp(1, more.len().max(1));
        let all_lines = if tiles { 0 } else { more.len().div_ceil(cols) };
        // the scenery is worth more than what is hardly ever asked for
        let mut lines = all_lines.min(2);
        // how much of the book is needed
        let deep = w * DEEP / BOOK.0;
        let depth = |lines: usize| fixed + lines as f32 * (t + 12.0) + near + main_h * 0.12 + 20.0;
        while lines > 1 && (sky(lines) < 270.0 || depth(lines) > deep) {
            lines -= 1;
        }
        let scene_h = sky(lines);
        if scene_h < 170.0 {
            return None;
        }
        let mut more_door = false;
        if lines < all_lines && more.len() > cols * lines {
            let mut left_out = more.len() + 1 - cols * lines;
            for seldom in ["credits", "extra", "honours", "minds", "replays", "library", "editor", "sources", "quit"] {
                if left_out > 0 && let Some(n) = more.iter().position(|i| i.id == id(seldom)) {
                    more.remove(n);
                    left_out -= 1;
                }
            }
            more.truncate(cols * lines - 1);
            more_door = true;
        }
        let z = scene_h / SCENE.1;
        let sw = SCENE.0 * z;
        let low = fixed + lines as f32 * (t + 12.0);
        let all = (room.w, room.h);
        let top = room.h - edge - low - near - scene_h;
        let ground = top + scene_h;
        let left = (room.w - w) / 2.0;
        let mut layers = Vec::new();
        // the book: as deep as needed, or a little deeper behind the scenery
        let end = room.h - edge + main_h * 0.12;
        let least = depth(lines);
        let flat = w * BOOK.1 / BOOK.0;
        let (pic, h) = if flat >= least { ("book.lying", flat) } else { ("book.lying.deep", deep.max(least)) };
        layers.push(put(full(pic), left, end - h, w, h, all));
        layers.push(put(whole("book.scene", sw, scene_h), (room.w - sw) / 2.0, top + 6.0, sw, scene_h, all));
        let name = title(&page.title).centered().tone(solid(color::CREAM)).role(if z > 0.62 { Role::Title } else { Role::Head });
        let name_h = 124.0 * z.max(0.5);
        layers.push(put(name, (room.w - sw * 0.62) / 2.0, top + 62.0 * z, sw * 0.62, name_h, all));
        // the ways to go stand where scenery and page meet
        let mut y = ground - 4.0;
        let seen = (inside - 20.0).min((sw * 0.96).max(areas.len() as f32 * 300.0)).max(if z < 0.8 { inside * 0.94 } else { 0.0 });
        let ways: Vec<Node> = areas
            .iter()
            .map(|i| {
                let words = vec![label(&i.name).role(Role::Head).centered().wide()];
                let mut n = press(i.id, row(words)).plate(Plate::Button).wide().height(Len::Units(main_h)).help(&i.help);
                (n.key, n.first, n.off) = (i.key, i.first, i.locked);
                n
            })
            .collect();
        layers.push(put(row(ways).gap(20.0), (room.w - seen) / 2.0, y, seen, main_h, all));
        y += main_h + gap;
        let x = (room.w - inside) / 2.0;
        if middle {
            let mut half = Vec::new();
            // what those who play along get of the row
            let free = inside - 44.0 * going.len() as f32;
            // (where a game stopped is said on one line)
            let says = |i: &Item| wide(&i.note, 25.0).max(wide(&i.name, 40.0)) + 70.0 + if i.pic.is_some() { middle_h * 1.35 } else { 0.0 };
            let need: f32 = going.iter().map(says).sum();
            let part = (free * [1.0, 0.5, 0.4][going.len().min(2)]).min((free - need).max(400.0));
            for i in &going {
                half.push(self.going_on(i, middle_h).width(Len::Fill(1.0)));
            }
            let mut beside: Vec<Node> = Vec::new();
            if tiles {
                beside.extend(more.iter().map(|i| tile(i, middle_h)));
            }
            if let Some(p) = party {
                let w = part - beside.len() as f32 * 150.0;
                beside.push(crate::party::area(p, w, middle_h).width(Len::Units(w)));
            }
            if !beside.is_empty() {
                half.push(row(beside).gap(12.0).align(Align::Center, Align::Start).width(if party.is_some() { Len::Units(part) } else { Len::Fill(1.0) }));
            }
            layers.push(put(row(half).gap(44.0), x, y, inside, middle_h, all));
            y += middle_h + gap;
        }
        if lines > 0 {
            let one = |i: &Item| {
                let mut kids: Vec<Node> = icon_of(i).map(|n| n.width(Len::Units(32.0)).height(Len::Units(32.0))).into_iter().collect();
                kids.push(label(&i.name).lines(2).wide());
                let mut n = press(i.id, row(kids).gap(10.0)).plate(Plate::Button).height(Len::Units(t)).pad(-6.0, -6.0).help(&i.help);
                (n.key, n.hold, n.first, n.off) = (i.key, i.hold, i.first, i.locked);
                n
            };
            let mut slips: Vec<Node> = more.iter().map(one).collect();
            if more_door {
                let dots = row(vec![label("…").centered().wide(), sign(Sign::Down, 24.0)]);
                slips.push(press(id("behind:more"), dots).plate(Plate::Button).height(Len::Units(t)));
            }
            let h = lines as f32 * (t + 12.0) - 12.0;
            layers.push(put(grid(140.0, cols, slips).gap(12.0), x, y, inside, h, all));
            y += h + 10.0;
        }
        if help > 0.0 {
            layers.push(put(row(vec![explain(1).wide()]).plate(Plate::Page).pad(0.0, 0.0), x, y, inside, help, all));
        }
        Some(stack(layers).fill())
    }

    /// The last game: a wide slip with its picture.
    fn going_on(&self, i: &Item, h: f32) -> Node {
        let mut kids = Vec::new();
        if let Some(p) = i.pic {
            kids.push(mounted(p, true).width(Len::Units(h * 1.35)).height(Len::Units(h - 22.0)));
        }
        let mut names = vec![label(&i.name).role(Role::Head)];
        if !i.note.is_empty() {
            names.push(note(&i.note).lines(1).brief());
        }
        kids.push(column(names).gap(0.0).wide());
        let mut n = press(i.id, row(kids).gap(20.0)).plate(Plate::Button).height(Len::Units(h)).pad(-6.0, 0.0);
        (n.key, n.first, n.off) = (i.key, i.first, i.locked);
        n.help(&i.help)
    }

    /// One map for all campaigns, a landmark for each.
    pub fn campaigns(&self) -> Option<Node> {
        let page = self.page;
        let Some(Body::Items(l)) = page.part("main") else { return None };
        let s = self.stand;
        let leaves = if s.spread { 2 } else { 1 };
        let lw = s.w / leaves as f32;
        if lw < 600.0 || s.h < 400.0 || l.items.is_empty() {
            return None;
        }
        // the lower end: what the campaign is about on one leaf, the rules and the add-ons on the other
        let mut foot: Vec<Node> = Vec::new();
        let (mut told, mut behind) = (0.0f32, Vec::new());
        let wide_enough = leaves == 2 && s.h > 700.0;
        // what is seldom needed has a small button beside the story, each leaf keeps one bubble
        const DOOR: f32 = 116.0;
        let seldom = page.parts.iter().filter(|p| matches!(p.body, Body::Items(_)) && p.slot != "main").count() as f32 * (DOOR + 12.0);
        let (mut rules, mut rules_h) = (Vec::new(), 24.0);
        for p in &page.parts {
            match (&p.body, p.slot) {
                (_, "main") => {}
                (Body::Pick(k), _) if k.tabs => {}
                (Body::Story { title, text, .. }, "story") if wide_enough => {
                    // on a phone the map needs the height more
                    let high = if s.h < 760.0 { 77.0 } else { 114.0 };
                    let name = short(title, 40.0, lw - 100.0 - seldom, 1);
                    let words = column(vec![label(&name).role(Role::Head), scroll(id("story").at(1), rich(text)).height(Len::Units(high))]).gap(2.0);
                    foot.push(words.plate(Plate::Bubble).pad(8.0, 2.0).wide().tall());
                    told = told.max(high + 66.0);
                }
                (Body::Pick(k), _) if wide_enough => {
                    let (above, h) = pick_h(k, lw - 130.0, self.room);
                    rules.push(pick(k, above));
                    rules_h += h;
                }
                (Body::Explain(_), _) => {}
                (b, slot) => behind.push((slot, b)),
            }
        }
        if wide_enough && !foot.is_empty() {
            let mut first = vec![foot.remove(0)];
            first.extend(behind.drain(..).map(|(slot, b)| door(slot, b, DOOR, s.t).width(Len::Units(DOOR)).height(Len::Units(s.t))));
            foot.insert(0, row(first).gap(12.0).align(Align::Start, Align::Center).wide().tall());
        }
        if !rules.is_empty() {
            told = told.max(rules_h + 6.0 * (rules.len() - 1) as f32).max(143.0);
            let rules = column(rules).gap(6.0).plate(Plate::Bubble).align(Align::Stretch, Align::Center).tall();
            // (all of their leaf, however much there is to say on the other one)
            foot.push(if foot.is_empty() { rules.wide() } else { rules.width(Len::Units(lw - 54.0)) });
        }
        if !behind.is_empty() {
            // they share the width of the book
            let w = (s.w - 68.0 + 12.0) / behind.len() as f32 - 12.0;
            let doors = behind.into_iter().map(|(slot, b)| door(slot, b, w, 0.0)).collect();
            foot.push(row(doors).gap(12.0).align(Align::Center, Align::Center).wide());
            told = told.max(s.t);
        }
        let foot_h = if told > 0.0 { told + 46.0 } else { 30.0 };
        // three places across a leaf, or two if there are long words or names that would be cut
        let longest = l.items.iter().map(|i| word(&i.name, 28.0)).fold(0.0, f32::max);
        let slip = |across: usize| (lw / across as f32 - 16.0).min(300.0);
        let cut = |across: usize| {
            let w = slip(across) - 34.0;
            l.items.iter().filter(|i| lines_of(Self::mark_named(i, w), 28.0, w) > 2).count()
        };
        let across = if longest + 40.0 < lw / 3.0 && cut(3) <= cut(2) { 3 } else { 2 };
        let per = across * leaves;
        let slip_w = slip(across);
        // on the slip there is a shield if the words leave room for it
        let hangs = longest + 96.0 > slip_w || l.items.iter().any(|i| lines_of(&i.name, 28.0, slip_w - 90.0) > 2);
        let words_w = slip_w - if hangs { 34.0 } else { 90.0 };
        let deep = |i: &Item| lines_of(Self::mark_named(i, words_w), 28.0, words_w).min(2) as f32 * 34.0 + Self::mark_more(i, words_w).unwrap_or(0.0) + 26.0;
        let label_h = l.items.iter().map(deep).fold(s.t.max(68.0), f32::max);
        // the land is a little larger than the leaf
        let z = (lw / world::PAGE.0).max((label_h + 142.0) * 3.0 / world::PAGE.1);
        let band = world::PAGE.1 * z;
        let rows = l.items.len().div_ceil(per);
        // where a landmark stands: column on its leaf, x of the land, height
        let stands = |n: usize| {
            let (row, col) = (n / per, n % per);
            let (x, y) = world::place(col / across > 0, (row % 3) * 3 + col % across);
            (col % across, x, y * z + (row / 3) as f32 * band)
        };
        let end = (0..l.items.len()).map(|n| stands(n).2 + label_h).fold(0.0, f32::max) + 16.0;
        let high = (rows as f32 * band / 3.0 + 40.0).max(end).max(s.h - foot_h + 10.0);
        // a map that is higher than its window has a bar beside it
        let all = (if high > s.h - foot_h + 14.0 { s.w - 20.0 } else { s.w }, high);
        let mut layers = Vec::new();
        let mut y = 0.0;
        while y < high {
            for n in 0..leaves {
                let pic = if n == 0 { "book.world.left" } else { "book.world.right" };
                // the last piece is cut off below, not moved
                let h = band.min(high - y);
                let land = stack(vec![full(pic).height(Len::Units(band))]);
                layers.push(put(if h < band { land } else { full(pic) }, n as f32 * lw, y, lw.min(all.0 - n as f32 * lw), h, all));
            }
            y += band;
        }
        let mut names = Vec::new();
        for (n, i) in l.items.iter().enumerate() {
            let page_n = n % per / across;
            let (col, px, foot) = stands(n);
            let px = if across == 3 { px } else { world::PAGE.0 * (0.27 + 0.46 * col as f32) };
            // from the middle of the land to the middle of the leaf
            let x = page_n as f32 * lw + lw / 2.0 + (px - world::PAGE.0 / 2.0) * z.min(lw / world::PAGE.0);
            let mark = self.marks.get(&i.id).copied().unwrap_or_else(|| {
                let all: Vec<&str> = world::marks().collect();
                all[(i.id.0 % all.len() as u64) as usize]
            });
            let shut = i.locked || i.sign == Some(Sign::Lock);
            let pic = format!("book.mark.{mark}{}", if shut { ".pale" } else { "" });
            let (mw, mh) = world::MARK;
            let at = foot - (mh - 40.0) - 4.0;
            layers.push(put(whole(&*pic, mw, mh).means(i.id), x - mw / 2.0, at.max(0.0), mw, mh, all));
            if i.progress.is_some_and(|p| p >= 1.0) || i.sign == Some(Sign::Check) {
                layers.push(put(whole("book.flag", 56.0, 76.0), x + 56.0, foot - 72.0, 56.0, 76.0, all));
            }
            if shut {
                let d = 58.0;
                let lock = row(vec![sign(Sign::Lock, 30.0).tone(solid(color::PAPER))]).align(Align::Center, Align::Center);
                layers.push(put(stack(vec![whole("book.disc", d, d), lock.fill()]), x - d / 2.0, foot - 88.0, d, d, all));
            }
            let (w, h) = (slip_w, deep(i).max(s.t));
            let edge = 12.0;
            // not into the place of the next one
            let cell = page_n as f32 * lw + col as f32 * lw / across as f32;
            let from = cell + if col == 0 { edge } else { 3.0 };
            let to = (cell + lw / across as f32 - if col + 1 == across { edge } else { 3.0 }).min(all.0 - 8.0) - w;
            let lx = (x - w / 2.0).clamp(from.min(to), to.max(from));
            names.push(put(self.mark_name(i, shut, words_w, hangs, l.chosen == Some(n)), lx, foot + 4.0, w, h, all));
            if hangs && !i.badge.is_empty() {
                names.push(put(shield(&i.badge, false, 40.0), lx + 8.0, foot - 45.0, 40.0, 43.0, all));
            }
        }
        layers.extend(names);
        let map = scroll(l.id, stack(layers).height(Len::Units(high)));
        // on the land: the frame of the pages, and the water at their end
        let mut frame = vec![space().plate(Plate::Bar).chosen(true).fill()];
        if leaves == 2 {
            frame.push(space().plate(Plate::Bar).fill());
        } else {
            frame = vec![space().plate(Plate::Panel).chosen(true).fill()];
        }
        // beside the scroll bar one sees the sea
        let map = stack(vec![full("book.deep"), map]);
        let window = column(vec![map.wide().tall(), space().height(Len::Units(foot_h - 14.0))]).gap(0.0).pad(0.0, 0.0).fill();
        let water: Vec<Node> = (0..leaves).map(|_| full("book.shore").wide()).collect();
        let water = row(water).gap(0.0).wide().height(Len::Units(foot_h + 16.0)).anchor(0.0, 1.0);
        let below = row(foot).gap(76.0).align(Align::Center, Align::Start).wide().height(Len::Units(told)).anchor(0.0, 1.0);
        let below = column(vec![space(), below]).pad(34.0, 22.0).fill();
        let pages = stack(vec![window, water, row(frame).gap(0.0).fill(), below]);
        let (index, shown) = self.index(Vec::new());
        // the tabs must be somewhere
        shown.then(|| standing(&s, pages, index))
    }

    /// The name on a slip. Of one that is too long, what is behind the colon: what several have in
    /// common ("Mission CD: …") tells nobody which is which.
    fn mark_named(i: &Item, room: f32) -> &str {
        match i.name.rsplit_once(": ") {
            Some((_, own)) if lines_of(&i.name, 28.0, room) > 2 => own,
            _ => &i.name,
        }
    }

    /// How high the line below the name of a landmark is, if it has one.
    fn mark_more(i: &Item, room: f32) -> Option<f32> {
        let shut = i.locked || i.sign == Some(Sign::Lock);
        let noted = !i.note.is_empty();
        match i.progress {
            Some(p) if !shut && p < 1.0 => Some(if noted && wide(&i.note, 27.0) < room * 0.6 { 34.0 } else { 22.0 }),
            _ if noted && lines_of(Self::mark_named(i, room), 28.0, room) < 2 && wide(&i.note, 27.0) < room => Some(34.0),
            _ => None,
        }
    }

    /// The slip below a landmark, with so much room for its words.
    fn mark_name(&self, i: &Item, shut: bool, room: f32, hangs: bool, chosen: bool) -> Node {
        // all of a very long name stands in the story
        let name = Self::mark_named(i, room);
        let high = lines_of(name, 28.0, room).min(2) as f32 * 34.0;
        let mut words = vec![label(&short(name, 28.0, room, 2)).lines(2).height(Len::Units(high))];
        if let Some(h) = Self::mark_more(i, room) {
            let mut line = Vec::new();
            line.extend(i.progress.filter(|p| *p < 1.0 && !shut).map(|p| progress(p).wide()));
            if h > 30.0 {
                line.push(note(&i.note));
            }
            words.push(row(line).gap(8.0).height(Len::Units(h)));
        }
        let mut kids = Vec::new();
        if !i.badge.is_empty() && !hangs {
            kids.push(shield(&i.badge, chosen && !shut, 40.0));
        }
        kids.push(column(words).gap(0.0).wide());
        let inside = row(kids).gap(10.0);
        let mut n = if shut {
            press(i.id, inside).plate(Plate::Quiet).pad(-2.0, 0.0)
        } else {
            press(i.id, inside).plate(Plate::Button).chosen(chosen).pad(-8.0, -4.0)
        };
        (n.first, n.off) = (i.first, i.locked);
        let n = n.help(if i.help.is_empty() && lines_of(&i.name, 28.0, room) > 2 { &i.name } else { &i.help }).fill();
        if shut { stack(vec![space().plate(Plate::Bubble).chosen(true), n]) } else { stack(vec![n]) }
    }

    /// Missions on the picture of the campaign, if they have places there, and how much room
    /// it must have for their names, in square units.
    pub fn on_picture(&self) -> Option<(Node, f32)> {
        let (Some(Body::Items(l)), Some(Body::Story { pic: Some(pic), .. })) = (self.page.part("main"), self.page.part("story")) else { return None };
        if self.stand.inner_leaf() < 640.0 || self.stand.h < 560.0 || !l.items.iter().all(|i| i.place.is_some()) {
            return None;
        }
        let chosen = l.chosen;
        let at = |id: Id| l.items.iter().position(|i| i.id == id);
        let n = skin::item_places(l, Some(*pic), None, |i| {
            let mut kids = Vec::new();
            if let Some(s) = i.sign {
                kids.push(sign(s, 26.0));
            }
            kids.push(label(&i.name));
            let mut n = press(i.id, row(kids).gap(8.0)).plate(Plate::Button).chosen(chosen == at(i.id)).help(&i.help);
            (n.first, n.off) = (i.first, i.locked);
            n
        });
        let name = |i: &Item| wide(&i.name, 28.0) + if i.sign.is_some() { 78.0 } else { 44.0 };
        Some((n, l.items.iter().map(|i| (name(i) + 8.0) * (self.stand.t + 8.0)).sum::<f32>() * 2.0))
    }
}
