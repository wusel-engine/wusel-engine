// SPDX-License-Identifier: GPL-3.0-or-later
//! Who is here, and who has come from afar. Everybody at this screen has a
//! round shield in the own colour on the rack below the start page: up to four
//! with their whole names, up to twelve in two rows of six that never move. A
//! household somewhere else is a trunk at the foot of the signpost, four at
//! most, and a label with how many more there are. Where there is no room for
//! either, one board tells how many there are. A press on the rack opens the
//! page about the players.

use crate::{start::Canvas, wares::*};
use wusel_ui::{
    draw::Color,
    node::*,
    page::*,
    theme::{Plate, Role, SEATS, ink_on},
};

/// Somebody at this screen.
#[derive(Clone, Debug, PartialEq)]
pub struct Person {
    /// From 0.
    pub seat: usize,
    pub color: Color,
    pub name: String,
    /// What this person plays with.
    pub device: Option<Sign>,
}

/// People at another screen who play with us.
#[derive(Clone, Debug, PartialEq)]
pub struct Household {
    /// "Ben +2" is a name and how many more there are.
    pub name: String,
    pub more: usize,
    /// Ready, still loading, away.
    pub state: Option<(Sign, Tone)>,
}

#[derive(Clone, Debug, Default)]
pub struct Crowd {
    /// Of what opens the page about the players.
    pub id: Id,
    /// The list they were in.
    pub list: Id,
    pub here: Vec<Person>,
    pub places: usize,
    pub afar: Vec<Household>,
    /// "Press a button to join", or "Join".
    pub join: String,
    /// "5 from afar".
    pub count: String,
    pub help: String,
}

/// Trunks at most: two beside each other, two above each other.
const TRUNKS: usize = 4;

impl Crowd {
    pub fn of(page: &Page) -> Option<Crowd> {
        let Body::Items(l) = page.part("people")? else { return None };
        let mut c = Crowd { list: l.id, places: 12, ..Crowd::default() };
        for i in l.items.iter() {
            match i.badge.parse::<usize>() {
                Ok(n) if n > 0 => c.here.push(Person { seat: n - 1, color: SEATS[(n - 1) % SEATS.len()], name: i.name.to_string(), device: i.sign }),
                _ => (c.id, c.join, c.help) = (i.id, i.name.to_string(), i.help.to_string()),
            }
        }
        if c.id.is_none() {
            c.id = l.items.first()?.id;
        }
        Some(c)
    }

    /// Rows of the rack.
    pub fn rows(&self) -> usize {
        if self.here.len() > 4 { 2 } else { 1 }
    }

    /// So many people of their own at other places.
    fn plus(name: &str, more: usize, w: f32, size: f32) -> String {
        let tail = if more > 0 { format!(" +{more}") } else { String::new() };
        format!("{}{tail}", short(name, size, (w - wide(&tail, size)).max(size), 1))
    }
}

/// A round shield in somebody's colour with the number.
pub fn shield(seat: usize, color: Color, size: f32) -> Node {
    // (with the room for its shadow)
    let all = size * 120.0 / 104.0;
    let number = label(&(seat + 1).to_string()).role(if size > 58.0 { Role::Head } else { Role::Label }).tone(Tone::Is(ink_on(color))).centered().wide().anchor(0.5, 0.5);
    stack(vec![full("oak.shield-paint").tone(Tone::Is(color)), full("oak.shield-iron"), number]).width(Len::Units(all)).height(Len::Units(all))
}

/// The board behind a shield: words that begin where the shield ends.
fn board_of(words: Vec<Node>, w: f32, h: f32, size: f32) -> Node {
    let mut n = row(words).gap(8.0).plate(Plate::Button).pad(-8.0, -6.0);
    n.pad.left = size * 0.5 - 10.0;
    n.width(Len::Units(w - size * 0.56)).height(Len::Units(h)).anchor(1.0, 0.5)
}

impl Crowd {
    /// The rack: `w` wide, `h` high, with one or two rows. One press opens the
    /// page about all of them.
    pub fn rack(&self, w: f32, h: f32) -> Node {
        let n = if self.rows() < 2 { self.few(w, h) } else { self.many(w, h) };
        let n = press(self.id, n).help(&self.help).fill();
        stack(vec![n]).id(self.list).width(Len::Units(w)).height(Len::Units(h))
    }

    /// Up to four, each with the whole name on a board of the own.
    fn few(&self, w: f32, h: f32) -> Node {
        let gap = 14.0;
        let size = (h - 16.0).min(80.0);
        let board_h = size * 0.68;
        let n = self.here.len().max(1) as f32;
        let mut kids = Vec::new();
        // as wide as the names need; the rest is for whoever joins
        let most = (w - gap * (n - 1.0)) / n;
        let mut left = w;
        for p in &self.here {
            let around = size + 34.0;
            let sign_w = if p.device.is_some() && most > around + 120.0 { 38.0 } else { 0.0 };
            let one = (around + wide(&p.name, 28.0) * 1.06 + sign_w).clamp(200.0f32.min(most), most);
            let name = short(&p.name, 28.0, one - around - sign_w, 1);
            let mut words = vec![label(&name).lines(1).wide()];
            words.extend(p.device.filter(|_| sign_w > 0.0).map(|s| sign(s, 30.0)));
            kids.push(stack(vec![board_of(words, one, board_h, size), shield(p.seat, p.color, size).anchor(0.0, 0.5)]).width(Len::Units(one)).height(Len::Units(h)));
            left -= one + gap;
        }
        let need = wide(&self.join, 26.0) * 1.05 + 74.0;
        if !self.join.is_empty() && self.here.len() < self.places && need <= left {
            let words = row(vec![sign(Sign::Plus, 24.0), note(&self.join).tone(BURNT).lines(1).wide()]).gap(10.0).plate(Plate::Button).pad(-4.0, -6.0);
            kids.push(words.width(Len::Units(need)).height(Len::Units(board_h)));
        }
        row(kids).gap(gap).align(Align::Center, Align::Start).fill()
    }

    /// Fixed places in two rows: colour, number, what each plays with, and the
    /// name where all of it has room.
    fn many(&self, w: f32, h: f32) -> Node {
        let (gap, across) = (10.0, self.places.clamp(2, 12).div_ceil(2));
        let row_h = (h - gap) / 2.0;
        let one = (w - gap * (across as f32 - 1.0)) / across as f32;
        let size = (row_h - 4.0).min(60.0);
        let words_w = one - size - 26.0;
        let place = |seat: usize| {
            let Some(p) = self.here.iter().find(|p| p.seat == seat) else {
                // a place nobody has: its board, and what to do
                let mut words = Vec::new();
                if self.here.iter().all(|p| p.seat < seat) && seat == self.here.len() && wide(&self.join, 24.0) < words_w + 20.0 {
                    words.push(note(&self.join).tone(BURNT).lines(1).wide());
                } else {
                    words.push(space());
                }
                let mut b = board_of(words, one, row_h * 0.72, size);
                b.off = true;
                return stack(vec![b, whole("oak.peg", 26.0, 26.0).anchor(0.12, 0.5)]).width(Len::Units(one)).height(Len::Units(row_h));
            };
            let need = wide(&p.name, 26.0) * 1.05;
            let named = need <= words_w;
            let mut words = Vec::new();
            if named {
                words.push(label(&p.name).role(Role::Note).tone(BURNT).lines(1).wide());
            }
            let rest = if named { words_w - need } else { words_w };
            words.extend(p.device.filter(|_| rest > 30.0).map(|s| sign(s, 24.0).tone(BURNT)));
            if words.is_empty() {
                words.push(space());
            }
            stack(vec![board_of(words, one, row_h * 0.72, size), shield(seat, p.color, size).anchor(0.0, 0.5)]).width(Len::Units(one)).height(Len::Units(row_h))
        };
        let rows = (0..2).map(|r| row((0..across).map(|c| place(r * across + c)).collect()).gap(gap).height(Len::Units(row_h))).collect();
        column(rows).gap(gap).fill()
    }

    /// The trunks of those from afar in this place, and a label above them.
    pub fn trunks(&self, on: &mut Canvas, x: f32, y: f32, w: f32, h: f32) {
        if self.afar.is_empty() || h < 100.0 {
            return;
        }
        let title_h = 42.0;
        let row_h = ((h - title_h - 4.0) / 2.0).min(72.0);
        let one = ((w - 8.0) / 2.0).min(row_h * 3.4);
        let from = x + (w - 2.0 * one - 8.0) / 2.0;
        let shown = self.afar.len().min(TRUNKS);
        for (n, a) in self.afar.iter().take(shown).enumerate() {
            // the lower ones stand on the ground, the others on them
            let (tx, ty) = (from + (n % 2) as f32 * (one + 8.0), y + h - (n / 2 + 1) as f32 * row_h);
            let k = row_h / 96.0;
            let room = one - 118.0 * k;
            let state = a.state.filter(|_| room > 90.0);
            let words = room - if state.is_some() { 28.0 } else { 0.0 };
            let mut line = vec![note(&Self::plus(&a.name, a.more, words, 26.0)).tone(BURNT).lines(1).wide()];
            line.extend(state.map(|(s, tone)| sign(s, 24.0).tone(tone)));
            on.piece_in("trunk", tx, ty, one, row_h);
            on.put(row(line).gap(4.0), tx + (one - room) / 2.0, ty + row_h * 0.16, room, row_h * 0.72);
        }
        let top = y + h - shown.div_ceil(2) as f32 * row_h - title_h - 2.0;
        let more = if self.afar.len() > shown { format!("+{}", self.afar.len() - shown) } else { String::new() };
        let tag_w = if more.is_empty() { 0.0 } else { wide(&more, 26.0) + 46.0 };
        let count_w = (wide(&self.count, 26.0) * 1.05 + 50.0).min(w - tag_w);
        let mut x = x + (w - count_w - tag_w) / 2.0;
        for (words, w) in [(&self.count, count_w), (&more, tag_w)] {
            if w > 0.0 {
                on.put(row(vec![note(words).tone(BURNT).lines(1).centered().wide()]).plate(Plate::Card).pad(4.0, -8.0), x, top, w, title_h);
            }
            x += w;
        }
    }

    /// Everybody in one board: the first with the shield, how many more, and
    /// below it those from afar.
    pub fn board(&self, w: f32, h: f32) -> Node {
        let size = (h - 22.0).min(80.0);
        let mut line = Vec::new();
        let room = w - size - 86.0;
        let name = match self.here.first() {
            Some(p) => {
                line.push(shield(p.seat, p.color, size));
                Self::plus(&p.name, self.here.len() - 1, room, 28.0)
            }
            None => self.join.clone(),
        };
        let mut words = vec![label(&name).lines(1)];
        if !self.count.is_empty() && h > 84.0 {
            words.push(note(&self.count).lines(1));
        }
        line.push(column(words).gap(0.0).wide());
        let n = press(self.id, row(line).gap(12.0)).plate(Plate::Button).pad(-8.0, -8.0).help(&self.help).fill();
        stack(vec![n]).id(self.list).width(Len::Units(w)).height(Len::Units(h))
    }
}
