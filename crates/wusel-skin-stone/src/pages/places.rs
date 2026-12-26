// SPDX-License-Identifier: GPL-3.0-or-later

//! The places of a match, or the people at this screen.

use super::{usual::*, *};

impl Build<'_> {
    pub(super) fn places(&self) -> Option<Node> {
        let (slot, table) = self.page.parts.iter().find_map(|p| if let Body::People(x) = &p.body { Some((p.slot, x)) } else { None })?;
        if self.small() {
            return None;
        }
        let low = self.low();
        let mut rest = Rest::of(self.page);
        rest.slot(slot);
        let mut top = Vec::new();
        let mut left: Vec<Node> = Vec::new();
        let mut foot: Vec<Node> = Vec::new();
        let mut dropped: Vec<&Part> = Vec::new();
        // who may come in, and how
        let mut free = self.inner() - self.head_w() - 124.0;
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
        // the buttons in the plinth, beside the help
        let mut foot_h = BLOCK.max(self.finger);
        if let Some(Part { body: Body::Items(l), .. }) = act {
            foot_h = l.items.iter().map(|i| self.button_h(i, self.stands_w(i))).fold(foot_h, f32::max);
        }
        let body_h = self.body_h(foot_h);
        let side = if map.is_none() { (self.inner() * 0.3).min(540.0) } else { (self.inner() * 0.32).clamp(500.0f32.min(self.inner() * 0.38), 600.0) };
        let mut spare = body_h;
        // below the places, if there are only a few
        let mut rules = None;
        let high = BLOCK.max(self.finger) + 8.0;
        // the most important first
        let talks = |slot: &str| rest.0.iter().any(|p| p.slot == slot) && !low;
        if let Some(Part { body: Body::Items(l), .. }) = map {
            // a small picture beside the names, where the others talk below it
            let small = talks("chat") && body_h < 270.0 + 270.0 + high;
            left.extend(l.items.iter().map(|i| self.map_card(i, small)));
            spare -= if small { MAP_LOW + 8.0 } else { 270.0 };
        }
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
                    let n = self.story(p.slot, title, text, *pic, (side, if p.slot == "chat" && spare > 0.0 { 330.0 } else { 260.0 }));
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
                // (rows as high as a finger need more: else two of them would be seen, and a button says it better)
                Body::Options(o) if spare > f32::max(330.0, 4.5 * self.finger) => {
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
        if let Some(p @ Part { body: Body::Items(l), .. }) = act {
            // as many as stand beside the help
            let mut acts: Vec<&Item> = l.items.iter().collect();
            let room = self.inner() - if self.explains() { 330.0 } else { 0.0 };
            let taken: f32 = foot.iter().map(|n| if let Len::Units(w) = n.w { w + 8.0 } else { 0.0 }).sum();
            let wide = |acts: &[&Item], more: bool| taken + acts.iter().map(|i| self.stands_w(i) + 8.0).sum::<f32>() + if more { 118.0 } else { 0.0 };
            while wide(&acts, !dropped.is_empty()) > room
                && let Some(n) = acts.iter().rposition(|i| i.rank != Rank::Main)
            {
                acts.remove(n);
                if !dropped.iter().any(|d| std::ptr::eq(*d, p)) {
                    dropped.push(p);
                }
            }
            foot.extend(self.opens_rest(&dropped, room - 190.0 - wide(&acts, false)));
            foot.extend(acts.into_iter().map(|i| self.stands(i)));
        } else {
            foot.extend(self.opens_rest(&dropped, self.inner() - 700.0));
        }
        let room = self.inner() - if left.is_empty() { 0.0 } else { side + 20.0 };
        // wide enough for the longest name
        let name = |p: &Person| Seated::of(p, &table.columns).and_then(|s| if let Some(Cell::Press { name, .. } | Cell::Name(name) | Cell::Note(name)) = s.who { Some(name.clone()) } else { None });
        // whoever plays elsewhere stands below, one plate for each machine
        let first = table.rows.iter().position(|p| matches!(p.who, Who::House(_) | Who::Afar)).unwrap_or(table.rows.len());
        let (here, afar) = table.rows.split_at(first);
        let names: Vec<Rc<str>> = here.iter().filter_map(name).collect();
        let most = |cols: usize| {
            let w = room / cols as f32 - SEAT_REST;
            names.iter().map(|n| self.lines_of(n, 28.6, w)).max().unwrap_or(1)
        };
        // and for tribe, colour and team beside each other
        let pair = |some: &[(&Cell, f32, Option<&Under>)]| some.iter().map(|(c, ..)| match c {
            Cell::Press { name, .. } => self.skin.wide(name) * 29.0 + 54.0,
            Cell::Name(t) | Cell::Note(t) | Cell::Number(t) => self.skin.wide(t) * 27.0 + 32.0,
            _ => 0.0,
        }).sum::<f32>();
        let strips_w = here.iter().filter_map(|p| Seated::of(p, &table.columns)).map(|s| s.below.chunks(2).map(pair).fold(0.0, f32::max)).fold(258.0, f32::max);
        let mut cols = ((room / (strips_w + 34.0)) as usize).max(1);
        // a word of a name is never cut
        let word = names.iter().flat_map(|n| n.split([' ', '\u{ad}'])).map(|t| self.skin.wide(t) * 27.5).fold(0.0, f32::max);
        // no last row of one or two if fewer beside each other are not more rows
        while cols > 3 && here.len() > cols && here.len().div_ceil(cols - 1) == here.len().div_ceil(cols) {
            cols -= 1;
        }
        let whole = |cols: usize| cols == 1 || word <= room / cols as f32 - SEAT_REST;
        let widest = cols;
        while cols > 2 && most(cols) > 2 || !whole(cols) {
            cols -= 1;
        }
        // what stands on the chairs nobody has taken needs its room too
        let least = |cols: usize| {
            let w = (room / cols as f32 - 34.0) * FREE_NAME - 30.0;
            let words = |c: &Cell| match c {
                Cell::Name(t) => 38.0 * self.lines_of(t, 30.0, w).min(2) as f32 + 8.0,
                Cell::Note(t) => 34.0 * self.lines_of(t, 27.0, w).min(5) as f32 + 8.0,
                Cell::Number(_) => 54.0,
                Cell::Sign(_) => 46.0,
                _ => 0.0,
            };
            let free = here.iter().filter(|p| Seated::of(p, &table.columns).is_none());
            free.map(|p| p.cells.iter().map(words).sum::<f32>() + 30.0).fold(0.0, f32::max)
        };
        let strips = |some: &[Person]| some.iter().filter_map(|p| Seated::of(p, &table.columns)).map(|s| s.below.len().div_ceil(2)).max();
        // rows in which nobody sits yet, or only somebody who watches, are lower: all twelve places on one screen
        let sizes = |cols: usize, less: (f32, f32)| -> Vec<(SeatSize, f32)> {
            // (four in a narrow window, for a computer player that cheats and has a handicap)
            let (lines, least) = (most(cols).clamp(1, 4), least(cols));
            let under = if here.iter().any(|p| p.under.is_some()) { UNDER } else { 0.0 };
            let size = |strips: usize| SeatSize { lines, strips, under, less, head: 0.0 };
            here.chunks(cols).map(|r| strips(r).map_or((size(0), least), |n| (size(n), self.seat_h(size(n)).max(least)))).collect()
        };
        let all = |s: &[(SeatSize, f32)]| s.iter().map(|s| s.1 + 4.0).sum::<f32>() + 14.0;
        let none = (0.0, 0.0);
        // names on three lines are better than places out of sight
        if all(&sizes(cols, none)) > body_h
            && let Some(more) = (cols + 1..=widest).find(|c| whole(*c) && most(*c) <= 3 && all(&sizes(*c, none)) <= body_h)
        {
            cols = more;
        }
        // a little less air if all of them can be seen at once then
        let keys = here.iter().filter_map(|p| Seated::of(p, &table.columns)).any(|s| matches!(s.who, Some(Cell::Press { .. })));
        let close = sizes(cols, (if keys || most(cols) > 1 { 0.0 } else { 22.0 }, 12.0));
        let mut sizes = sizes(cols, none);
        if all(&sizes) > body_h && all(&close) <= body_h {
            sizes = close;
        }
        // a few places fill the room there is, with more cloth
        if rules.is_none() && afar.is_empty() && here.len() > 1 && sizes.iter().all(|s| s.0.strips > 0 && s.0.less == none) {
            let more = ((body_h - all(&sizes) - 2.0) / sizes.len() as f32).clamp(0.0, 90.0);
            // a larger head only where the names have room beside it
            let w = room / cols as f32 - SEAT_REST;
            let head = (more * 0.6).min(28.0);
            let head = if names.iter().all(|n| self.lines_of(n, 28.6, w - head) <= most(cols)) { head } else { 0.0 };
            for (size, high) in &mut sizes {
                (size.less.0, size.head) = (-more, head);
                *high += more;
            }
        }
        let taken = all(&sizes);
        let below = rules.filter(|_| afar.is_empty() && body_h - taken > 330.0).map(|n| left.remove(n));
        // (all rows of one grid are equally high)
        let mut inside = Vec::new();
        let mut from = 0;
        while from < sizes.len() {
            let (size, high) = sizes[from];
            let to = from + sizes[from..].iter().take_while(|s| s.1 == high).count();
            let seats = here.chunks(cols).skip(from).take(to - from).flatten();
            let mut cards: Vec<Node> = seats.map(|p| self.seat(p, &table.columns, size, high)).collect();
            // as wide as those above, also if there are fewer of them
            while here.len() > cols && cards.len() < cols {
                cards.push(space().height(Len::Units(high)));
            }
            inside.push(grid(270.0, cols, cards).gap(4.0));
            from = to;
        }
        if !afar.is_empty() {
            inside.push(row(vec![Mark::Own("ship").node(44.0)]).align(Align::Center, Align::Center).height(Len::Units(60.0)));
            let houses = afar.chunk_by(|_, b| !matches!(b.who, Who::House(_))).map(|h| self.house(h)).collect();
            inside.push(grid(380.0, 3, houses).gap(6.0));
        }
        let mut inside = column(inside).gap(4.0);
        inside.pad = Sides { right: 8.0, bottom: 10.0, ..Sides::default() };
        let seats = match self.page.part(slot) {
            // a crowd stands in a list, not on chairs
            Some(b) if here.len() > CROWD && room > LINE => self.part(slot, b),
            _ => scroll(table.id, inside),
        }.width(Len::Fill(1.0));
        let mut body = vec![match below {
            Some(rules) => column(vec![seats.height(Len::Units(taken)), rules]).gap(8.0).width(Len::Fill(1.0)).tall(),
            None => seats.tall(),
        }];
        if !left.is_empty() {
            // (a map alone is not higher than it is wide)
            let left = if left.len() == 1 && map.is_some() { left.into_iter().map(|n| n.most(0.0, side * 0.94)).collect() } else { left };
            body.insert(0, column(left).gap(8.0).width(Len::Units(side)).tall());
        }
        let body = row(body).align(Align::Stretch, Align::Start).gap(20.0).fill();
        let mut all = self.whole(top, vec![body], foot, foot_h);
        all.kids.splice(0..0, self.reads(&["medals"]));
        Some(all)
    }

    /// The map, and what is played on it. `small`: with the names beside it.
    fn map_card(&self, i: &Item, small: bool) -> Node {
        let mut over = match i.pic {
            Some(p) => land(p, &i.badge, 1.0, 1.0).fill(),
            None => column(vec![Mark::Own("maps").node(90.0)]).align(Align::Center, Align::Center).fill(),
        };
        let mut names: Vec<Node> = Vec::new();
        if small {
            over = stack(vec![over, at_corner(row(coins_of(i, 48.0)).gap(2.0), 0.0)]).fill();
        } else {
            names = coins_of(i, 56.0);
        }
        let mut words = vec![head(&i.name).lines(2)];
        if !i.note.is_empty() {
            words.push(note(&i.note).lines(2));
        }
        names.push(column(words).gap(0.0).wide());
        names.push(sign(Sign::Down, 30.0));
        let names = row(names).gap(14.0).pad(8.0, 2.0);
        let n = if small {
            let inside = row(vec![over.width(Len::Units(150.0)), names.wide()]).gap(6.0).align(Align::Stretch, Align::Start).fill();
            press(i.id, inside).height(Len::Units(MAP_LOW))
        } else {
            press(i.id, column(vec![over, names]).gap(6.0).fill()).height(Len::Fill(1.4)).least(0.0, 260.0)
        };
        let mut n = n.plate(Plate::Card).width(Len::Fill(1.0));
        (n.first, n.off) = (i.first, i.locked);
        n.help(&i.help)
    }

    /// Another machine on a clay token, below it who is there.
    fn house(&self, rows: &[Person]) -> Node {
        let mut kids = Vec::new();
        for p in rows {
            let mut line: Vec<Node> = Vec::new();
            let mut told: Vec<&str> = Vec::new();
            let mut press_ = None;
            for (at, c) in p.cells.iter().enumerate() {
                match c {
                    Cell::Place { number, color } => line.push(coin(&number.to_string(), *color, 40.0)),
                    Cell::Sign(Sign::Globe) => line.insert(0, Mark::Own("ship").node(32.0)),
                    Cell::Sign(s) => line.push(sign_of(*s).node(28.0)),
                    Cell::Press { id, name, help } => {
                        press_ = Some((*id, help));
                        line.push(label(name).lines(2).wide());
                    }
                    Cell::Name(t) => line.push(label(t).lines(2).wide()),
                    Cell::Note(t) | Cell::Number(t) => told.push(t),
                    Cell::Empty => {}
                }
                told.extend(p.under(at).map(|u| &*u.text));
            }
            let head = matches!(p.who, Who::House(_));
            if let Who::House(stand) = p.who {
                line.extend(stand.sign().map(|s| sign_of(s).node(28.0)));
            }
            let mut words = vec![row(line).gap(10.0).align(Align::Start, Align::Center)];
            if !told.is_empty() {
                words.push(note(&told.join(" · ")).lines(2));
            }
            let words = column(words).gap(0.0).pad(if head { 6.0 } else { 18.0 }, 4.0);
            kids.push(match press_ {
                Some((id, help)) => stack(vec![piece("token"), press(id, words).plate(Plate::Quiet).help(help).wide()]).wide(),
                None => words,
            });
        }
        column(kids).gap(2.0).plate(Plate::Card).wide()
    }

    fn seat_h(&self, size: SeatSize) -> f32 {
        let line_h = 64.0f32.max(self.finger);
        self.cloth_h(size) + size.strips as f32 * (line_h + 2.0) + size.under + 40.0 - size.less.1
    }

    fn cloth_h(&self, size: SeatSize) -> f32 {
        (size.lines as f32 * 36.0 + 26.0).max(64.0f32.max(self.finger)) + 62.0 - size.less.0
    }

    /// One place of a match as a plate with a cloth in the colour of whoever
    /// has it.
    fn seat(&self, p: &Person, columns: &[Column], size: SeatSize, high: f32) -> Node {
        let line_h = 64.0f32.max(self.finger);
        let cloth_h = self.cloth_h(size);
        let high = Len::Units(high);
        let Some(s) = Seated::of(p, columns) else {
            // nobody yet, or somebody who only watches
            let free = !p.cells.iter().any(|c| matches!(c, Cell::Name(_)));
            let mut words = Vec::new();
            for c in &p.cells {
                match c {
                    Cell::Number(n) if free => words.push(coin(n, [0x8a, 0x7a, 0x66, 255], 46.0)),
                    Cell::Name(t) => words.push(label(t).lines(2).centered()),
                    Cell::Note(t) | Cell::Number(t) => words.push(note(t).lines(5).centered()),
                    Cell::Sign(x) => words.push(sign_of(*x).node(38.0)),
                    _ => {}
                }
            }
            let words = column(words).gap(8.0).align(Align::Center, Align::Center).fill();
            return column(vec![words]).plate(Plate::Card).height(high);
        };
        let ink = ink_of(s.color);
        let tone = if s.taken { Tone::Is(ink) } else { Tone::Ink };
        let mut mine = p.seat;
        let mut begins = |n: Node| if n.press { n.begins(mine.take()) } else { n };
        // the head of a settler and the number, beside it the name, below that the signs
        // (with a die if that is left to chance)
        let head = match self.page.folks.iter().find(|f| f.0 == p.id) {
            Some((_, tag)) => Some(looks::of_tribe(tag)),
            None if s.below.len() > 1 => None,
            None => Some(crate::chisel::HEADS[p.seat.unwrap_or(s.number.max(1) - 1) % crate::chisel::HEADS.len()]),
        };
        // (long names need the room more)
        let d = (cloth_h - 8.0).min(if size.lines > 1 { 110.0 } else { 124.0 } + size.head);
        let mut face = Vec::new();
        if s.taken {
            face.push(match head {
                Some(head) => sized(&format!("medal.{head}.lit"), d, d),
                None => die(d * 0.84),
            }.anchor(0.5, 0.5));
        } else if matches!(s.who, Some(Cell::Press { .. })) {
            // a place for somebody
            let disc = tinted(sized("coin", d * 0.8, d * 0.8), [0xd6, 0xc4, 0x9a, 255]).anchor(0.5, 0.5);
            face.extend([disc, sign(Sign::Plus, d * 0.4).tone(Tone::Note).anchor(0.5, 0.5)]);
        }
        // (its number at the shoulder, not over the face; on a cloth of its colour light and dark
        // are what one sees)
        let of = if s.taken { [0xf0, 0xe4, 0xc8, 255] } else { s.color };
        face.push(coin(&s.number.to_string(), of, 48.0).anchor(0.0, 1.0));
        let face = stack(face).width(Len::Units(d + 14.0)).tall();
        let mut right: Vec<Node> = Vec::new();
        match s.who {
            Some(Cell::Press { id, name, help }) => {
                let n = press(*id, row(vec![label(name).lines(size.lines as u16).tone(Tone::Ink).wide()])).plate(Plate::Key).help(help);
                right.push(begins(n));
            }
            Some(Cell::Name(t) | Cell::Note(t) | Cell::Number(t)) => right.push(label(t).lines(size.lines as u16).tone(tone)),
            _ => {}
        }
        let mut signs: Vec<Node> = s.signs.iter().map(|x| if *x == Sign::Check { seal(Sign::Check, [0x3a, 0x7a, 0x28, 255]) } else { sign_of(*x).node(36.0).tone(tone) }).collect();
        signs.extend(s.states.iter().map(|t| note(t).tone(tone)));
        right.push(row(signs).align(Align::Center, Align::Start).gap(10.0).pad(14.0, 0.0));
        let right = column(right).gap(4.0).align(Align::Stretch, Align::Center).fill();
        let mut banner = Vec::new();
        if s.taken {
            banner.push(tinted(piece("cloth.wide"), s.color));
        }
        banner.push(row(vec![face, right]).align(Align::Stretch, Align::Start).gap(6.0).pad(8.0, 0.0).fill());
        let banner = stack(banner).width(Len::Fill(1.0)).height(Len::Units(cloth_h));
        let below: Vec<Node> = s.below.iter().map(|(c, share, under)| {
            let n = match c {
                Cell::Press { id, name, help } => {
                    let n = press(*id, row(vec![skin::with_under(label(name), *under).wide(), sign(Sign::Down, 18.0).spare()]).gap(4.0)).plate(Plate::Quiet).help(help);
                    begins(n)
                }
                Cell::Name(t) | Cell::Note(t) | Cell::Number(t) => row(vec![skin::with_under(note(t).tone(Tone::Ink), *under)]).pad(14.0, 0.0).least(0.0, line_h),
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
        let mut inside = vec![banner];
        if size.strips > 0 && (s.taken || !lines.is_empty()) {
            inside.push(column(lines).gap(2.0).height(Len::Units(size.strips as f32 * (line_h + 2.0) + size.under)));
        }
        let mut n = column(inside).gap(6.0).plate(Plate::Card).height(high);
        n.pad = Sides::of(-4.0, -4.0);
        n
    }
}

/// A map with its names beside it.
const MAP_LOW: f32 = 180.0;
/// Units of a place's card that are not for the name: the head, and what is around both.
const SEAT_REST: f32 = 244.0;
/// More places than anybody looks at one by one.
const CROWD: usize = 20;
/// Units one line of that list needs.
const LINE: f32 = 800.0;
const FREE_NAME: f32 = 0.62;

/// The same for all cards of a row.
#[derive(Clone, Copy)]
struct SeatSize {
    /// Lines of the longest name.
    lines: usize,
    /// Lines of tribe, team and so on.
    strips: usize,
    /// Units for the small words below a tribe.
    under: f32,
    /// How much lower the cloth and what is around it are than usual.
    less: (f32, f32),
    /// How much larger the heads are than usual.
    head: f32,
}

/// What the cells of a place say.
struct Seated<'a> {
    number: usize,
    color: Color,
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
                let new = Seated { number: *number, color: *color, taken: false, who: None, signs: vec![], states: vec![], below: vec![] };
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
