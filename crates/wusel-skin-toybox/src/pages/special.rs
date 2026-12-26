//! The pages that look like nothing else.

use super::{usual::*, *};
use crate::pieces::{BANNERS, LOGO_H, PODIUM, STONE, TABLE};

/// What stands on the foot of a toy.
#[derive(Clone, Copy, PartialEq)]
enum Toy {
    Banners,
    Table,
    Podium,
    Other,
}

fn toy_of(i: &Item) -> Toy {
    match i.id {
        x if x == id("campaigns") => Toy::Banners,
        x if x == id("free") => Toy::Table,
        x if x == id("ranked") || x == id("online") => Toy::Podium,
        _ => Toy::Other,
    }
}

/// How high and wide the things on a toy are; drawn as large as there is
/// room.
fn drawn(t: Toy) -> (f32, f32) {
    match t {
        Toy::Banners => (BANNERS.1 + 4.0, BANNERS.0),
        Toy::Podium => (444.0, PODIUM.0 + 20.0),
        // seven behind it are wider than the table
        _ => (416.0, TABLE.0.max(664.0)),
    }
}

/// Above the foot, and at the sides.
const TOY_AIR: (f32, f32) = (AIR + RIM + 14.0, 30.0);

fn toy_h(t: Toy, w: f32) -> f32 {
    let (high, wide) = drawn(t);
    FOOT_ALL + TOY_AIR.0 + high * ((w - TOY_AIR.1) / wide).min(1.15)
}

/// No button at the foot of the start page is wider.
const WIDEST: f32 = 380.0;

/// Somebody at the table: who they are and their colour.
type Guest = (Folk, Color);
use crate::folk::Folk;

impl Build<'_> {
    // ---- the start page ----

    /// The button with somebody's own name, if that is too long for it: no more of it than fits.
    fn own_name(&self, i: &Item, w: f32) -> Option<Node> {
        let fits = |name: &str| self.skin.wide(name) * 27.5 <= w - 112.0;
        if i.id != id("people") || fits(&i.name) {
            return None;
        }
        let mut name: String = i.name.trim_end_matches('…').into();
        while name.pop().is_some() && !fits(&format!("{name}…")) {}
        Some(button(&Item { name: format!("{name}…").into(), ..i.clone() }))
    }

    /// Everything stands where it was put: `None` if there is no room for
    /// that, then it is a list of buttons.
    pub(super) fn start(&self) -> Option<Node> {
        let page = self.page;
        let (mx, my) = self.margin();
        // to the upper edge of the screen: somebody looks over a piece there
        let all = (self.w - 2.0 * mx, self.h - my);
        let mut toys = Vec::new();
        let mut on = Vec::new();
        let mut small = Vec::new();
        let mut party: Option<&Party> = None;
        for p in &page.parts {
            match &p.body {
                Body::Explain(_) => {}
                Body::Party(x) => party = Some(x),
                Body::Items(l) => {
                    for i in l.items.iter() {
                        match i.rank {
                            Rank::Small => small.push(i),
                            _ if toy_of(i) != Toy::Other => toys.push(i),
                            _ => on.push(i),
                        }
                    }
                }
                _ => return None,
            }
        }
        if self.w < 1250.0 || self.h < 700.0 || toys.is_empty() || toys.len() > 3 || on.len() > 1 {
            return None;
        }
        let gap = 8.0;
        let high = BLOCK.max(self.finger);
        // at the foot: everything else, and who is there
        // two rows of figures where there are three of buttons, else one button
        let crowd = self.h >= 1060.0 && small.len() > 6;
        let large = self.w >= skin::TELLS;
        let bench_w = match party {
            None => 0.0,
            Some(_) if crowd => (all.0 * 0.42).clamp(620.0, 780.0),
            Some(_) => (all.0 * 0.27).clamp(330.0, if large { 560.0 } else { 480.0 }),
        };
        let left = all.0 - if bench_w > 0.0 { bench_w + 24.0 } else { 0.0 };
        // no name on more than two lines, and no word cut (but somebody's own name: that is no
        // reason to hide another button)
        let fits = |cols: usize| {
            let x = ((left + gap) / cols as f32 - gap).min(WIDEST) - 112.0;
            small.iter().filter(|i| i.id != id("people")).all(|i| self.lines_of(&i.name, 27.5, x) <= 2 && i.name.split(' ').all(|w| self.skin.wide(w) * 27.5 <= x))
        };
        let cols = (1..=8usize).rev().find(|c| fits(*c)).unwrap_or(1).min(small.len().max(1));
        let rows = small.len().div_ceil(cols);
        let most = if self.h >= 1060.0 { 3 } else { 1 + (self.h >= 880.0) as usize };
        // the last place for one more button, if there are too many
        let (rows, cols, shown) = if rows > most { (most, cols, most * cols - 1) } else { (rows, small.len().div_ceil(rows.max(1)).max(1), small.len()) };
        let col_w = ((left + gap) / cols as f32 - gap).min(WIDEST);
        let high = small.iter().take(shown).map(|i| self.button_h(i, col_w)).fold(high, f32::max);
        let bench_h = match party {
            None => 0.0,
            Some(_) if crowd => 236.0,
            Some(_) => high.max(if large { 110.0 } else { 104.0 }),
        };
        let foot = (rows as f32 * (high + gap) - gap).max(bench_h);
        // at the head: the name of the game, and going on
        let tall = self.h >= 1000.0;
        let peek = my + if on.is_empty() || !tall { 0.0 } else { 52.0 };
        let head_h = if tall { 158.0 } else { 118.0f32.max(self.finger) };
        let toys_y = peek + head_h + if tall { 14.0 } else { 6.0 };
        let toys_h = all.1 - toys_y - foot - if tall { 22.0 } else { 12.0 };
        if toys_h < 2.0 * pieces::TOY_EDGE {
            return None;
        }
        let mut kids = Vec::new();
        let logo_k = head_h.min(150.0) / LOGO_H * if tall { 1.0 } else { 0.94 };
        let mut crown = self.crown();
        if let Kind::Picture { .. } = crown.kind {
            crown = crown.width(Len::Units(self.skin.logo * logo_k)).height(Len::Units(LOGO_H * logo_k));
        }
        kids.push(crown.anchor(0.0, (my + if tall { 12.0 } else { 0.0 }) / (all.1 - 150.0)));
        if let Some(i) = on.first() {
            let w = (all.0 * 0.47).min(880.0);
            let x = all.0 - w;
            if tall {
                for (name, c, dx) in [("builder", 0xff8a1f, 54.0), ("frisian", 0xff6faf, w - 74.0)] {
                    kids.push(settler(&pieces::whole_name(name, "cheer", 0), color(c), (x + dx, peek + 96.0, 176.0), all));
                }
            }
            kids.push(at(self.go_on(i, head_h), (x, peek, w, head_h), all));
        }
        // the toys, the one in the middle a little larger
        let shares: Vec<f32> = toys.iter().map(|i| if toys.len() == 3 && toy_of(i) == Toy::Table { 1.2 } else { 1.0 }).collect();
        let sum: f32 = shares.iter().sum();
        let mut x = 0.0;
        for (i, s) in toys.iter().zip(&shares) {
            let w = (all.0 - gap * (toys.len() - 1) as f32) * s / sum;
            // no higher than what stands on it
            let h = toys_h.min(toy_h(toy_of(i), w).max(2.0 * pieces::TOY_EDGE));
            kids.push(at(self.toy(i, party, (w, h)), (x, toys_y + toys_h - h, w, h), all));
            x += w + gap;
        }
        if !small.is_empty() {
            let mut below: Vec<Node> = small.iter().take(shown).map(|i| self.own_name(i, col_w).unwrap_or_else(|| button(i)).least(0.0, high)).collect();
            if shown < small.len() {
                let part = page.parts.iter().filter(|p| matches!(&p.body, Body::Items(l) if l.items.iter().any(|i| i.id == small[shown].id)));
                below.extend(opens_all(&part.collect::<Vec<_>>()).map(|n| n.width(Len::Fill(1.0)).least(0.0, high)));
            }
            let mut lines = Vec::new();
            let mut below = below.into_iter().peekable();
            while below.peek().is_some() {
                // whole pixels may be a little more than units
                let some = below.by_ref().take(cols).map(|n| n.width(Len::Units(col_w - 1.5)));
                lines.push(row(some.collect()).gap(gap));
            }
            let of = column(lines).gap(gap);
            let w = cols as f32 * (col_w + gap) - gap;
            kids.push(at(of, (0.0, all.1 - (rows as f32 * (high + gap) - gap), w, rows as f32 * (high + gap) - gap), all));
        }
        if let Some(p) = party {
            kids.push(at(self.shelf(p, bench_w, bench_h), (all.0 - bench_w, all.1 - bench_h, bench_w, bench_h), all));
        }
        let mut page = column(vec![stack(kids).fill()]).fill();
        page.pad = Sides { left: mx, right: mx, top: 0.0, bottom: my };
        Some(page)
    }

    /// The piece that goes on with the last match.
    fn go_on(&self, i: &Item, h: f32) -> Node {
        let mut kids = Vec::new();
        if let Some(p) = i.pic {
            let mut over = vec![framed(p, 1.0, 1.0).fill()];
            over.extend(token(&i.badge, 56.0).map(|t| at_corner(t, 0.0)));
            kids.push(stack(over).width(Len::Units((h - 40.0) * 1.7)).tall().spare());
        }
        let mut names = vec![title(&i.name).role(if h > 140.0 { Role::Title } else { Role::Head })];
        if !i.note.is_empty() {
            names.push(note(&i.note));
        }
        kids.push(column(names).gap(0.0).wide());
        kids.push(picture("toy.sign.play", 52.0, 52.0).tone(Tone::Good));
        let mut n = press(i.id, row(kids).gap(24.0)).plate(Plate::Button);
        (n.key, n.hold, n.first, n.off) = (i.key, i.hold, i.first, i.locked);
        n.pad = Sides { left: -10.0, right: 8.0, top: 0.0, bottom: 0.0 };
        n.help(if i.help == i.note { "" } else { &i.help })
    }

    fn toy(&self, i: &Item, party: Option<&Party>, (w, h): (f32, f32)) -> Node {
        let all = (w, h);
        let ground = h - FOOT_ALL;
        let mut kids: Vec<Node> = Vec::new();
        let (high, wide) = drawn(toy_of(i));
        let k = ((ground - TOY_AIR.0) / high).min((w - TOY_AIR.1) / wide).min(1.15);
        let mid = w / 2.0;
        match toy_of(i) {
            Toy::Banners => {
                let (pw, ph) = (BANNERS.0 * k, BANNERS.1 * k);
                kids.push(at(picture("toy.banners", 1.0, 1.0), (mid - pw / 2.0, ground - ph, pw, ph), all));
                for (name, act, c, x) in [("egypt", "hold", 0xf6f2e8, -171.0), ("viking", "hold", 0x2468f0, -3.0), ("roman", "stand", 0xe0322b, 165.0)] {
                    kids.push(settler(&pieces::whole_name(name, act, 0), color(c), (mid + x * k, ground + 9.0, 196.0 * k), all));
                }
            }
            Toy::Podium => {
                let (pw, ph) = (PODIUM.0 * k, PODIUM.1 * k);
                let (x0, y0) = (mid - pw / 2.0, ground - ph);
                kids.push(at(picture("toy.podium", 1.0, 1.0), (x0, y0, pw, ph), all));
                // on their steps
                for (name, act, c, x, y, high) in
                    [("maya", "wave", 0xff8a1f, 88.0, 108.0, 206.0), ("asia", "stand", 0x1b823c, 438.0, 148.0, 206.0), ("nubian", "hold", 0xff6faf, 264.0, 26.0, 226.0)]
                {
                    kids.push(settler(&pieces::whole_name(name, act, 0), color(c), (x0 + x * k, y0 + y * k, high * k), all));
                }
            }
            _ => kids.extend(self.round_table(&self.guests(party), true, (mid, ground), k, all)),
        }
        let mut names = vec![title(&i.name).centered()];
        if !i.note.is_empty() {
            names.push(note(&i.note).centered());
        }
        let names = column(names).gap(0.0).align(Align::Stretch, Align::Center).pad(26.0, 4.0);
        kids.push(at(names, (RIM, ground + RIM, w - 2.0 * RIM, pieces::FOOT), all));
        let mut n = press(i.id, stack(kids)).plate(Plate::Bar);
        (n.key, n.hold, n.first, n.off) = (i.key, i.hold, i.first, i.locked);
        n.help(&i.help)
    }

    /// Who is there; if the page does not say, a few who always are.
    fn guests(&self, party: Option<&Party>) -> Vec<Guest> {
        let seats = &self.skin.theme.seats;
        match party {
            Some(p) if !p.here.is_empty() => p.here.iter().map(|g| (person(g.seat), g.color(&self.skin.theme))).collect(),
            _ => (0..3).map(|n| (person(n), seats[n])).collect(),
        }
    }

    /// The round table with its middle at `x`, its foot hidden below `y`:
    /// the first seven stand behind it, the others sit on its edge.
    fn round_table(&self, guests: &[Guest], more: bool, (x, y): (f32, f32), k: f32, all: (f32, f32)) -> Vec<Node> {
        let mut kids = Vec::new();
        let far = guests.len().min(7);
        // one more place, for whoever comes next
        let places = far + (more && far < 7) as usize;
        let step = (560.0 / places.max(4) as f32).min(140.0);
        let top = y - TABLE.1 * k;
        // from the outside to the middle, where they stand farther back
        let mut order: Vec<usize> = (0..places).collect();
        order.sort_by_key(|n| ((*n as f32 - (places - 1) as f32 / 2.0).abs() * -10.0) as i32);
        order.reverse();
        for n in order {
            let dx = (n as f32 - (places - 1) as f32 / 2.0) * step;
            let dy = 52.0 + 44.0 * (dx / 250.0).powi(2);
            if n < far {
                let (f, c) = guests[n];
                let act = if n % 3 == 1 { "wave" } else { "stand" };
                kids.push(settler(&pieces::whole_name(folk_name(f), act, 0), c, (x + dx * k, top + dy * k, 222.0 * k), all));
            } else {
                let (w, h) = (118.0 * k, 172.0 * k);
                kids.push(at(picture("toy.seat", 1.0, 1.0), (x + dx * k - w / 2.0, top + (dy - 176.0) * k, w, h), all));
            }
        }
        kids.push(at(picture("toy.table", 1.0, 1.0), (x - TABLE.0 * k / 2.0, top, TABLE.0 * k, TABLE.1 * k), all));
        for (n, (f, c)) in guests.iter().skip(far).take(5).enumerate() {
            let near = guests.len().min(12) - far;
            let dx = (n as f32 - (near - 1) as f32 / 2.0) * 104.0;
            let edge = 232.0 - 40.0 * (dx / 284.0).powi(2);
            kids.push(settler(&pieces::whole_name(folk_name(*f), "sit", 0), *c, (x + dx * k, top + (edge + 36.0) * k, 196.0 * k), all));
        }
        kids
    }

    // ---- campaigns ----

    pub(super) fn campaigns(&self) -> Option<Node> {
        let Some(Body::Items(l)) = self.page.part("main") else { return None };
        let mut rest = Rest::of(self.page);
        rest.slot("main");
        let mut top = Vec::new();
        let mut tools = Vec::new();
        let mut dropped = Vec::new();
        let mut free = self.w - 2.0 * self.margin().0 - self.head_w() - 124.0;
        for p in rest.take(|p| matches!(p.body, Body::Pick(_))) {
            let Body::Pick(k) = &p.body else { continue };
            if k.tabs && (!self.low() || self.pick_w(k, false) + 14.0 > free) {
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
        top.extend(opens_all(&dropped));
        let known: Vec<Option<Dress>> = l.items.iter().map(|i| Some(self.skin.tellers.of(i.id, &i.badge))).collect();
        let (items, chosen) = (l.items.clone(), l.chosen);
        let wide = if self.w < 1000.0 { 200.0 } else if self.w < skin::TELLS { 250.0 } else { 285.0 };
        let told = tale.is_some();
        let most = self.name_lines(l, wide - 34.0, told);
        let make = move |n: usize| tile(&items[n], chosen == Some(n), known[n], told, most);
        let mut body = Vec::new();
        if !tools.is_empty() {
            body.push(turning(tools).gap(12.0));
        }
        body.push(with_ids(cards(l.id, l.items.len(), wide, 166.0 + most.0 as f32 * LINE_H, make).gap(4.0), l));
        let mut main = column(body).fill();
        if let Some((title, text, pic)) = tale {
            let item = l.items.iter().find(|i| i.pic.is_some() && i.pic == pic);
            let w = (self.w * 0.31).clamp(400.0, 560.0);
            let left = self.teller(title, text, pic, item).width(Len::Units(w)).tall();
            main = row(vec![left, main]).align(Align::Stretch, Align::Start).gap(20.0).fill();
        }
        Some(self.whole(vec![self.top(top), main]))
    }

    /// The large card: a settler of this campaign, and what it is about.
    fn teller(&self, name: &str, text: &str, pic: Option<Pic>, item: Option<&Item>) -> Node {
        let badge = item.map_or("", |i| &*i.badge);
        let g = ground(badge);
        let mut over = vec![solid(g.room, 18.0)];
        match item {
            Some(i) => {
                let d = self.skin.tellers.of(i.id, badge);
                let mut n = picture(&*format!("toy.large.{}", folk_name(d.folk)), 1.0, 1.0).fill();
                if let Kind::Picture { fit, .. } = &mut n.kind {
                    *fit = Fit::Whole;
                }
                over.push(n);
                over.extend(white_token(badge, 76.0).map(|t| at_corner(t, 0.0)));
            }
            None => over.extend(pic.map(|p| framed(p, 1.0, 1.0).fill())),
        }
        let mut words = vec![title(name).lines(2)];
        if let Some(i) = item {
            if !i.note.is_empty() {
                words.push(note(&i.note));
            }
            words.extend(i.progress.map(|p| progress(p).wide()));
        }
        let inside = if self.low() {
            // all of it moves: a text of its own would be too small, and hard to
            // get to with a stick
            words.push(rich(text));
            let words = column(words).gap(8.0).pad(16.0, 4.0);
            scroll("teller", column(vec![stack(over).width(Len::Fill(1.0)).height(Len::Units(self.h * 0.32)), words]).gap(10.0))
        } else {
            words.push(scroll("teller", column(vec![rich(text)])));
            let words = column(words).gap(8.0).pad(16.0, 4.0).fill();
            column(vec![stack(over).width(Len::Fill(1.0)).height(Len::Fill(1.1)), words.height(Len::Fill(1.0))]).gap(10.0)
        };
        let mut n = card(Id::NONE, g.lip, inside);
        n.press = false;
        n
    }

    // ---- the way through one campaign ----

    pub(super) fn campaign(&self) -> Option<Node> {
        let Some(Body::Items(l)) = self.page.part("main") else { return None };
        if self.low() || self.small() || l.items.is_empty() {
            return None;
        }
        let (mx, my) = self.margin();
        let mut rest = Rest::of(self.page);
        rest.slot("main");
        let mut top = Vec::new();
        let mut foot = Vec::new();
        let mut acts = Vec::new();
        let mut dropped = Vec::new();
        let mut free = self.w - 2.0 * mx - self.head_w() - 124.0;
        for p in rest.take(|p| matches!(p.body, Body::Pick(_))) {
            let Body::Pick(k) = &p.body else { continue };
            if p.slot == "difficulty" {
                foot.push(pick(k));
            } else if let Some(n) = self.fitting(k, &mut free) {
                top.push(n);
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
        let foot_h = foot_h + 16.0;
        dropped.extend(rest.0);
        top.extend(opens_all(&dropped));
        let on_map = l.items.iter().any(|i| i.place.is_some());
        let world = tale.as_ref().and_then(|t| t.2).filter(|_| on_map);
        let mut words = Vec::new();
        let mut pic = None;
        if let Some((t, text, p)) = tale {
            // without much room the title scrolls too
            let both = self.h < 1040.0 && world.is_none();
            words.extend((!both).then(|| title(t).lines(2)));
            words.push(scroll("mission", column(both.then(|| head(t).lines(2)).into_iter().chain([rich(text)]).collect())));
            pic = p;
        }
        let words = column(words).gap(6.0).pad(16.0, 4.0).fill();
        foot.extend(acts);
        let foot = turning(foot).gap(12.0).align(Align::Center, Align::End);
        let body = match world {
            Some(p) => {
                // a map as large as there is room for, what it is about beside it
                let high = self.h - 2.0 * my - 176.0 - foot_h;
                let w = (high * 4.0 / 3.0).min((self.w - 2.0 * mx) * 0.62);
                let places = item_stones(l, p, |i, n| self.stone(i, l.chosen == Some(n), 92.0));
                let map = card(Id::NONE, None, places.fill());
                let map = Node { press: false, ..map }.width(Len::Units(w)).height(Len::Units(w * 0.75)).own(Align::Start);
                let words = column(vec![words]).plate(Plate::Card).fill();
                row(vec![map, words]).align(Align::Stretch, Align::Center).gap(16.0).fill()
            }
            None => {
                let card_h = if self.h >= 1040.0 { 276.0 } else { (2.0 * self.finger + 56.0).max(236.0) };
                let field = (self.w - 2.0 * mx, self.h - 2.0 * my - 126.0 - card_h - foot_h - 90.0);
                let mut below: Vec<Node> = pic.map(|p| framed(p, card_h * 1.4, 1.0).tall()).into_iter().collect();
                below.push(words);
                let below = row(below).align(Align::Stretch, Align::Start).gap(14.0).plate(Plate::Card).height(Len::Units(card_h));
                column(vec![self.path(l, field).fill(), below]).fill()
            }
        };
        Some(self.whole(vec![self.top(top), body, foot]))
    }

    fn stone(&self, i: &Item, chosen: bool, size: f32) -> Node {
        let shut = i.locked || i.sign == Some(Sign::Lock);
        let done = i.sign == Some(Sign::Check);
        let (name, ink) = if shut {
            ("shut", WHITE)
        } else if done {
            ("done", INK)
        } else {
            ("open", INK)
        };
        let k = size / STONE.0;
        let h = STONE.1 * k;
        let mut kids = vec![picture(&*format!("toy.stone.{name}"), size, h)];
        let role = if size > 100.0 { Role::Title } else { Role::Label };
        kids.push(label(&i.badge).role(role).centered().tone(Tone::Is(ink)).width(Len::Units(size * 0.7)).anchor(0.5, 0.42));
        let mut n = press(i.id, stack(kids)).plate(Plate::Page).chosen(chosen);
        (n.first, n.hold) = (i.first, i.hold);
        // a stone that is still shut can be looked at, but says so
        n.off = i.locked;
        let help = if i.help.is_empty() { &i.note } else { &i.help };
        let help = if help.is_empty() { i.name.to_string() } else { format!("{}: {help}", i.name) };
        let n = n.width(Len::Units(size)).height(Len::Units(h)).help(&help);
        if i.locked {
            // pale would be hard to see on the match: one more below it
            return stack(vec![picture("toy.stone.shut", size, h), n]).width(Len::Units(size)).height(Len::Units(h));
        }
        n
    }

    /// Stones with small ones between them, in turns if they are many.
    fn path(&self, l: &Items, (w, h): (f32, f32)) -> Node {
        let n = l.items.len();
        let most = ((w / 172.0) as usize).clamp(2, 12);
        let lanes = n.div_ceil(most);
        let cols = n.div_ceil(lanes).max(2);
        // room for whoever stands on the first row
        let above = 86.0;
        let wave = if lanes == 1 { ((h - above - STONE.1) / 2.0).clamp(0.0, 110.0) } else { 14.0 };
        let step_y = ((h - above - STONE.1 - 2.0 * wave) / (lanes.max(2) - 1) as f32).clamp(172.0, 230.0);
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
            let some = ((far - STONE.0) / 56.0).max(1.0) as usize;
            for k in 0..some {
                let t = edge + (1.0 - 2.0 * edge) * (k as f32 + 0.5) / some as f32;
                let (x, y) = (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
                kids.push(at(picture("toy.pebble", 1.0, 1.0), (x - 20.0, y - 15.0, 40.0, 30.0), all));
            }
        }
        let (sw, sh) = STONE;
        let d = self.skin.tellers.known(self.page.id).unwrap_or(Dress { folk: Folk::Explorer, color: 0x2468f0 });
        for (i, item) in l.items.iter().enumerate() {
            let (x, y) = spot(i);
            kids.push(at(self.stone(item, l.chosen == Some(i), sw), (x - sw / 2.0, y - sh / 2.0, sw, sh), all));
            if item.sign == Some(Sign::Check) && l.chosen != Some(i) {
                kids.push(at(layers("toy.flag", color(d.color), 64.0, 80.0), (x, y - 104.0, 64.0, 80.0), all));
            }
        }
        if let Some(i) = l.chosen.filter(|i| *i < n) {
            let (x, y) = spot(i);
            kids.push(settler(&pieces::whole_name(folk_name(d.folk), "stand", 0), color(d.color), (x - 4.0, y - 30.0, 148.0), all));
        }
        scroll("path", stack(kids).width(Len::Units(all.0)).height(Len::Units(all.1)))
    }

    // ---- the places of a match ----

    pub(super) fn places(&self) -> Option<Node> {
        let (slot, all) = self.page.parts.iter().find_map(|p| if let Body::People(x) = &p.body { Some((p.slot, x)) } else { None })?;
        if self.small() {
            return None;
        }
        // those at other machines come below, in their wagons
        let (afar, own): (Vec<Person>, Vec<Person>) = all.rows.iter().cloned().partition(|p| matches!(p.who, Who::House(_) | Who::Afar));
        let table = &People { id: all.id, columns: all.columns.clone(), rows: own };
        let low = self.low();
        let (mx, my) = self.margin();
        let mut rest = Rest::of(self.page);
        rest.slot(slot);
        let mut top = Vec::new();
        let mut left: Vec<Node> = Vec::new();
        let mut foot: Vec<Node> = Vec::new();
        let mut dropped: Vec<&Part> = Vec::new();
        // who may come in, and how
        let mut free = self.w - 2.0 * mx - self.head_w() - 124.0;
        for p in rest.take(|p| matches!(p.body, Body::Pick(_)) || p.slot == "door") {
            match &p.body {
                Body::Pick(k) => match self.fitting(k, &mut free) {
                    Some(n) => top.push(n),
                    None => dropped.push(p),
                },
                Body::Items(l) if self.row_w(p) + 12.0 < free => {
                    free -= self.row_w(p) + 12.0;
                    top.extend(l.items.iter().map(button));
                }
                _ => dropped.push(p),
            }
        }
        let act = rest.slot("act");
        let map = rest.slot("map");
        let explains = !low && self.page.parts.iter().any(|p| matches!(p.body, Body::Explain(_)));
        // the buttons at the foot: beside the builder, or in a row of their own
        let (mut foot_w, mut foot_h) = (110.0, BLOCK.max(self.finger));
        if let Some(Part { body: Body::Items(l), .. }) = act {
            foot_w += l.items.iter().map(|i| self.stands_w(i) + 8.0).sum::<f32>();
            foot_h = l.items.iter().map(|i| self.button_h(i, self.stands_w(i))).fold(foot_h, f32::max);
        }
        let beside = self.w - 2.0 * mx - foot_w - 20.0;
        let foot_h = foot_h + 14.0;
        let below = match () {
            _ if !explains => foot_h,
            _ if beside >= BESIDE => foot_h.max(140.0),
            _ => foot_h + 140.0,
        };
        let noted = if self.page.note.is_empty() || low { 0.0 } else { 34.0 };
        let body_h = self.h - 2.0 * my - 120.0 - noted - below;
        let side = if map.is_none() { (self.w * 0.3).min(560.0) } else { (self.w * 0.32).clamp(420.0, 620.0) };
        let mut spare = body_h;
        // below the places, if there are only a few
        let mut rules = None;
        if let Some(Part { body: Body::Items(l), .. }) = map {
            left.extend(l.items.iter().map(|i| self.map_card(i)));
            spare -= 270.0;
        }
        let high = BLOCK.max(self.finger) + 8.0;
        // the most important first
        let talks = |slot: &str| rest.0.iter().any(|p| p.slot == slot) && !low;
        if talks("chat") {
            spare -= 330.0;
        }
        if talks("say") {
            spare -= high;
        }
        let mut others = std::mem::replace(&mut rest, Rest(Vec::new())).0;
        others.sort_by_key(|p| ["rules", "story", "more"].iter().position(|s| *s == p.slot).unwrap_or(9));
        let mut talk = Vec::new();
        for p in others {
            match &p.body {
                Body::Story { title, text, pic } if ["story", "chat"].contains(&p.slot) && !low => {
                    let n = self.story(p.slot, title, text, *pic, if p.slot == "chat" && spare > 0.0 { 330.0 } else { 260.0 });
                    if p.slot == "chat" {
                        talk.insert(0, n.tall());
                    } else if spare > 260.0 {
                        spare -= 260.0;
                        left.push(n.tall());
                    } else {
                        dropped.push(p);
                    }
                }
                // something to say, not to look for: without the glass
                Body::Search { .. } if !low => talk.extend(search(&p.body).map(|n| Node { key: None, ..n })),
                Body::Options(o) if spare > 330.0 => {
                    spare -= 300.0;
                    rules = Some(left.len());
                    left.push(self.whole_entries(p.slot, o).tall());
                }
                Body::Options(_) if spare > high + 40.0 => {
                    spare -= high;
                    left.push(opens(p));
                }
                Body::Items(l) if only_buttons(l) && l.items.iter().any(|i| i.rank == Rank::Main) => foot.extend(l.items.iter().map(|i| self.stands(i))),
                Body::Items(l) if only_buttons(l) && spare > self.buttons_h(l, side) + 10.0 && !low => {
                    spare -= self.buttons_h(l, side) + 10.0;
                    left.push(self.buttons(l, 180.0));
                }
                _ => dropped.push(p),
            }
        }
        left.extend(talk);
        foot.extend(opens_all(&dropped));
        if let Some(Part { body: Body::Items(l), .. }) = act {
            foot.extend(l.items.iter().map(|i| self.stands(i)));
        }
        // without a map there is the table everybody sits at
        let table_there = map.is_none() && left.is_empty() && !low;
        if table_there {
            left.push(self.meeting(table, side));
        }
        let room = self.w - 2.0 * mx - if left.is_empty() { 0.0 } else { side + 20.0 };
        // wide enough for the longest name
        let name = |p: &Person| Seated::of(p, &table.columns).and_then(|s| if let Some(Cell::Press { name, .. } | Cell::Name(name) | Cell::Note(name)) = s.who { Some(name.clone()) } else { None });
        let names: Vec<Rc<str>> = table.rows.iter().filter_map(name).collect();
        let name_w = |cols: usize| (room / cols as f32 - 34.0) * SEAT_NAME - 98.0;
        let most = |cols: usize| names.iter().map(|n| self.lines_of(n, 27.5, name_w(cols))).max().unwrap_or(1);
        let mut cols = ((room / 292.0) as usize).max(1);
        while cols > 2 && most(cols) > 2 {
            cols -= 1;
        }
        let strips = table.rows.iter().filter_map(|p| Seated::of(p, &table.columns)).map(|s| s.below.len().div_ceil(2)).max().unwrap_or(1);
        // what stands on the chairs nobody has taken needs its room too
        let w = (room / cols as f32 - 34.0) * FREE_NAME - 30.0;
        let words = |c: &Cell| match c {
            Cell::Name(t) => 38.0 * self.lines_of(t, 30.0, w).min(2) as f32,
            Cell::Note(t) if !table_there => 34.0 * self.lines_of(t, 27.0, w).min(5) as f32,
            _ => 0.0,
        };
        let free = table.rows.iter().filter(|p| Seated::of(p, &table.columns).is_none());
        let least = free.map(|p| p.cells.iter().map(words).sum::<f32>() + 60.0).fold(0.0, f32::max);
        // three lines are enough for nearly every name; one that would be cut even with the smallest
        // letters gets a fourth (the 98 units are generous, it has about 30 more)
        let cut = names.iter().any(|n| self.lines_of(n, 23.0, name_w(cols) + 30.0) > 3);
        let under = if table.rows.iter().any(|p| p.under.is_some()) { UNDER } else { 0.0 };
        let size = SeatSize { lines: if cut { 4 } else { most(cols).clamp(1, 3) }, strips, under, least };
        let cards = table.rows.iter().map(|p| self.seat(p, &table.columns, size, table_there)).collect();
        let mut inside = grid(270.0, cols, cards).gap(4.0);
        if !afar.is_empty() {
            let cols = ((room / 380.0) as usize).clamp(1, 4);
            inside = column(vec![inside, grid(370.0, cols, self.train(&afar)).gap(8.0)]).gap(14.0);
        }
        inside.pad = Sides { right: 8.0, bottom: 10.0, ..Sides::default() };
        let taken = table.rows.len().div_ceil(cols) as f32 * (self.seat_h(size) + 4.0) + 14.0;
        let below = rules.filter(|_| afar.is_empty() && body_h - taken > 330.0).map(|n| left.remove(n));
        let seats = scroll(table.id, inside).width(Len::Fill(1.0));
        let mut body = vec![match below {
            Some(rules) => column(vec![seats.height(Len::Units(taken)), rules]).gap(8.0).width(Len::Fill(1.0)).tall(),
            None => seats.tall(),
        }];
        if !left.is_empty() {
            // (a map alone is not higher than it is wide)
            let left = if left.len() == 1 && map.is_some() { left.into_iter().map(|n| n.most(0.0, side)).collect() } else { left };
            body.insert(0, column(left).gap(8.0).width(Len::Units(side)).tall());
        }
        let body = row(body).align(Align::Stretch, Align::Start).gap(20.0).fill();
        let mut kids = vec![self.top(top), body];
        match (self.helper(if foot.is_empty() || beside < BESIDE { self.w } else { beside }), foot.is_empty()) {
            (h, true) => kids.extend(h),
            (Some(h), _) if beside >= BESIDE => kids.push(row(vec![h.wide(), in_a_row(foot)]).gap(20.0)),
            (h, _) => {
                kids.extend(h);
                kids.push(turning(foot).gap(8.0).align(Align::Center, Align::End));
            }
        }
        Some(self.whole(kids))
    }

    fn map_card(&self, i: &Item) -> Node {
        let g = ground(&i.badge);
        // (in a large window the card is higher than most maps)
        let whole = |mut n: Node| {
            if let Kind::Picture { fit, .. } = &mut n.kind
                && self.w >= skin::TELLS
            {
                *fit = Fit::Whole;
            }
            n
        };
        let mut over = vec![match i.pic {
            Some(p) => whole(framed(p, 1.0, 1.0)).fill(),
            None => solid(PLAIN.room, 18.0),
        }];
        if i.pic.is_none() {
            over.push(picture("toy.sign.map", 90.0, 90.0).tone(Tone::Is(WHITE)).anchor(0.5, 0.5));
        }
        let mut names: Vec<Node> = token(&i.badge, 60.0).into_iter().collect();
        let mut words = vec![head(&i.name).lines(2)];
        if !i.note.is_empty() {
            words.push(note(&i.note).lines(2));
        }
        names.push(column(words).gap(0.0).wide());
        names.push(sign(Sign::Down, 30.0));
        let inside = column(vec![stack(over).fill(), row(names).gap(14.0).pad(12.0, 2.0)]).gap(6.0);
        let mut n = card(i.id, g.lip, inside).width(Len::Fill(1.0)).height(Len::Fill(1.4)).least(0.0, 260.0);
        (n.first, n.off) = (i.first, i.locked);
        n.help(&i.help)
    }

    /// Everybody of this match at the round table.
    fn meeting(&self, table: &People, w: f32) -> Node {
        let taken: Vec<Guest> = table.rows.iter().filter_map(|r| Seated::of(r, &table.columns).filter(|s| s.taken).map(|s| (s.folk, s.color))).collect();
        let more = table.rows.len() > taken.len();
        // whoever sits at the ends is wider than the table
        let k = w / 760.0;
        // what a free place says, for everybody
        let word = table.rows.iter().filter(|r| Seated::of(r, &table.columns).is_none()).find_map(|r| {
            r.cells.iter().find_map(|c| if let Cell::Note(t) = c { Some(t.clone()) } else { None })
        });
        let note = Some(self.page.note.clone()).filter(|n| !n.is_empty());
        let word = word.or(note).unwrap_or_else(|| self.page.title.clone());
        let foot = BLOCK + if self.lines_of(&word, 30.0, w - 70.0) > 1 { 36.0 } else { 0.0 };
        let high = 440.0 * k;
        let all = (w, high + foot);
        let mut kids = self.round_table(&taken, more, (w / 2.0, high), k, all);
        let slab = row(vec![label(&word).centered().lines(2).wide()]).plate(Plate::Button).align(Align::Center, Align::Center);
        kids.push(at(slab, (0.0, high, w, foot), all));
        column(vec![space(), stack(kids).width(Len::Units(w)).height(Len::Units(all.1)), space()]).tall()
    }

    /// How high the cards of the places are.
    fn seat_h(&self, size: SeatSize) -> f32 {
        let line_h = 64.0f32.max(self.finger);
        let room_h = 66.0 + (size.lines as f32 * 36.0 + 24.0).max(line_h);
        (room_h + size.strips as f32 * (line_h + 2.0) + size.under + 48.0).max(size.least)
    }

    /// One place of a match as a card. `said`: how to sit down stands at the
    /// table already.
    fn seat(&self, p: &Person, columns: &[Column], size: SeatSize, said: bool) -> Node {
        let line_h = 64.0f32.max(self.finger);
        let high = Len::Units(self.seat_h(size));
        let shield_of = |number: &str, ground: Tone, ink: Tone| {
            let number = note(number).centered().tone(ink).width(Len::Units(44.0)).anchor(0.5, 0.35);
            let shield = picture("toy.sign.shield", 44.0, 44.0).tone(ground);
            at_corner(stack(vec![shield, number]).width(Len::Units(44.0)).height(Len::Units(44.0)), 0.0)
        };
        let Some(s) = Seated::of(p, columns) else {
            // nobody yet, or somebody who only watches
            let mut over = vec![solid(PLAIN.room, 18.0)];
            let free = !p.cells.iter().any(|c| matches!(c, Cell::Name(_)));
            if free {
                over.push(picture("toy.seat", 101.0, 146.0).anchor(if said { 0.5 } else { 0.04 }, 1.0));
            }
            let mut words = Vec::new();
            for c in &p.cells {
                match c {
                    Cell::Number(n) if free => over.push(shield_of(n, Tone::Is(WHITE), Tone::Is(INK))),
                    Cell::Name(t) => words.push(label(t).lines(2)),
                    Cell::Note(_) if free && said => {}
                    Cell::Note(t) | Cell::Number(t) => words.push(note(t).lines(5)),
                    Cell::Sign(x) => words.push(sign(*x, 40.0)),
                    _ => {}
                }
            }
            let words = column(words).gap(4.0).align(Align::Stretch, Align::Center).pad(10.0, 8.0);
            over.push(words.width(Len::Part(if free { FREE_NAME } else { 1.0 })).height(Len::Fill(1.0)).anchor(1.0, 0.0));
            let mut n = card(p.id, None, stack(over).fill());
            n.press = false;
            return n.height(high);
        };
        let ink = ink_on(s.color);
        let ink = if ink == WHITE { WHITE } else { INK };
        let mut mine = p.seat;
        let mut begins = |n: Node| if n.press { n.begins(mine.take()) } else { n };
        let ground = if s.taken { s.color } else { PLAIN.room };
        let tone = Tone::Is(if s.taken { ink } else { WHITE });
        let mut over = vec![solid(ground, 18.0)];
        if s.taken {
            over.push(bust(Dress { folk: s.folk, color: u32::from_be_bytes([0, s.color[0], s.color[1], s.color[2]]) }, 112.0).anchor(0.0, 1.0));
        } else {
            over.push(picture("toy.seat", 84.0, 122.0).anchor(0.12, 1.0));
        }
        // the number on a shield, right names, below them the signs
        let (ground, on) = if s.taken { (tone, Tone::Is(s.color)) } else { (Tone::Is(s.color), Tone::Is(ink)) };
        over.push(shield_of(&s.number.to_string(), ground, on));
        let mut right: Vec<Node> = Vec::new();
        match s.who {
            Some(Cell::Press { id, name, help }) => {
                let n = press(*id, row(vec![label(name).right().lines(size.lines as u16).tone(Tone::Ink).wide()])).plate(Plate::Key).help(help);
                right.push(begins(n));
            }
            Some(Cell::Name(t) | Cell::Note(t) | Cell::Number(t)) => right.push(label(t).right().lines(size.lines as u16).tone(tone)),
            _ => {}
        }
        let mut signs: Vec<Node> = s.signs.iter().map(|x| if *x == Sign::Check {
            round(color(pieces::GREEN), sign(Sign::Check, 26.0).tone(Tone::Is(INK)), 42.0)
        } else {
            sign(*x, 38.0).tone(tone)
        }).collect();
        signs.extend(s.states.iter().map(|t| note(t).tone(tone)));
        right.push(row(signs).align(Align::Center, Align::End).gap(10.0));
        let right = column(right).gap(4.0).pad(10.0, 8.0).width(Len::Part(SEAT_NAME)).anchor(1.0, 0.0);
        over.push(right);
        let below: Vec<Node> = s.below.iter().map(|(c, share, under)| {
            let n = match c {
                Cell::Press { id, name, help } => {
                    let n = press(*id, row(vec![skin::with_under(label(name), *under).wide(), sign(Sign::Down, 18.0).spare()]).gap(4.0)).plate(Plate::Quiet).help(help);
                    begins(n)
                }
                Cell::Name(t) | Cell::Note(t) | Cell::Number(t) => row(vec![skin::with_under(note(t), *under)]).pad(14.0, 0.0).least(0.0, line_h),
                _ => space().height(Len::Fit),
            };
            n.width(Len::Fill(*share))
        }).collect();
        let per = if below.len() > 2 { 2 } else { below.len().max(1) };
        let mut lines: Vec<Node> = Vec::new();
        let mut below = below.into_iter().peekable();
        while below.peek().is_some() {
            let some: Vec<Node> = below.by_ref().take(per).collect();
            lines.push(row(some).gap(4.0));
        }
        let mut inside = vec![stack(over).fill()];
        if size.strips > 0 && (s.taken || !lines.is_empty()) {
            inside.push(column(lines).gap(2.0).height(Len::Units(size.strips as f32 * (line_h + 2.0) + size.under)));
        }
        let mut n = card(p.id, s.taken.then(|| shaded(s.color)), column(inside).gap(4.0));
        n.press = false;
        n.height(high)
    }
}

/// How much of a place's card the name may take.
const SEAT_NAME: f32 = 0.66;
const FREE_NAME: f32 = 0.62;

/// The same for all cards of a page.
#[derive(Clone, Copy)]
struct SeatSize {
    /// Lines of the longest name.
    lines: usize,
    /// Lines of tribe, team and so on.
    strips: usize,
    /// Units for the small words below a tribe.
    under: f32,
    /// Units for the words where nobody sits.
    least: f32,
}

/// What the cells of a place say.
struct Seated<'a> {
    number: usize,
    color: Color,
    folk: Folk,
    taken: bool,
    who: Option<&'a Cell>,
    signs: Vec<Sign>,
    states: Vec<Rc<str>>,
    /// Tribe, team and so on: how much of the line each takes, and the small words below it.
    below: Vec<(&'a Cell, f32, Option<&'a Under>)>,
}

impl Seated<'_> {
    fn of<'a>(p: &'a Person, columns: &[Column]) -> Option<Seated<'a>> {
        let mut out: Option<Seated> = None;
        for (at, (c, col)) in p.cells.iter().zip(columns).enumerate() {
            if let Cell::Place { number, color } = c {
                let folk = person(p.seat.unwrap_or(number.max(&1) - 1));
                let new = Seated { number: *number, color: *color, folk, taken: false, who: None, signs: vec![], states: vec![], below: vec![] };
                out.get_or_insert(new);
                continue;
            }
            let Some(s) = out.as_mut() else { continue };
            match c {
                Cell::Empty | Cell::Place { .. } => {}
                Cell::Sign(x) => {
                    s.taken |= matches!(x, Sign::Pad | Sign::Mouse | Sign::Touch | Sign::Keyboard | Sign::Person | Sign::Computer);
                    s.signs.push(*x);
                }
                _ if s.who.is_none() => s.who = Some(c),
                Cell::Name(t) | Cell::Note(t) | Cell::Number(t) if matches!(col.w, Len::Units(_)) => s.states.push(t.clone()),
                _ => {
                    let share = if let Len::Fill(f) = col.w { f } else { 1.0 };
                    s.taken = true;
                    s.below.push((c, share, p.under(at)));
                }
            }
        }
        out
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
