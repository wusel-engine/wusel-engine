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
    party::{SHOWN, plus},
    theme::{Plate, Role, Theme, ink_on},
};

/// The party, and whose colours they have.
#[derive(Clone, Copy)]
pub struct Crowd<'a> {
    pub party: &'a Party,
    pub theme: &'a Theme,
}

/// "Ben +2" with as much of the name as there is room for.
fn fitting(hand: Hand, name: &str, more: usize, w: f32, size: f32) -> String {
    let tail = plus("", more);
    plus(&hand.short(name, size, (w - hand.wide(&tail, size)).max(size), 1), more)
}

impl Crowd<'_> {
    /// Rows the rack has room for. It does not grow when somebody comes.
    pub fn rows(&self) -> usize {
        if self.party.places > 4 { 2 } else { 1 }
    }

    /// What everybody waits for, or how many are elsewhere.
    fn says(&self) -> &str {
        if self.party.says.is_empty() { &self.party.count } else { &self.party.says }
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

impl Crowd<'_> {
    /// The rack: `w` wide, `h` high, with one or two rows. One press opens the
    /// page about all of them.
    pub fn rack(&self, w: f32, h: f32) -> Node {
        let n = if self.party.here.len() <= 4 { self.few(w, h) } else { self.many(w, h) };
        press(self.party.id, n).help(&self.party.help).width(Len::Units(w)).height(Len::Units(h))
    }

    /// Up to four, each with the whole name on a board of the own.
    fn few(&self, w: f32, h: f32) -> Node {
        let gap = 14.0;
        let size = (h - 10.0).min(112.0);
        let board_h = (size * 0.68).min(76.0);
        let n = self.party.here.len().max(1) as f32;
        let mut kids = Vec::new();
        // as wide as the names need; the rest is for whoever joins
        let most = (w - gap * (n - 1.0)) / n - 1.0;
        let mut left = w;
        for p in &self.party.here {
            let around = size + 34.0;
            let sign_w = if most > around + 120.0 { 38.0 } else { 0.0 };
            let one = (around + wide(&p.name, 28.0) * 1.1 + sign_w).clamp(200.0f32.min(most), most);
            let name = short(&p.name, 28.0, one - around - sign_w, 1);
            let mut words = vec![label(&name).lines(1).wide()];
            words.extend((sign_w > 0.0).then(|| sign(p.sign, 30.0)));
            kids.push(stack(vec![board_of(words, one, board_h, size), shield(p.seat, p.color(self.theme), size).anchor(0.0, 0.5)]).width(Len::Units(one)).height(Len::Units(h)));
            left -= one + gap;
        }
        let need = Hand::Told.wide(&self.party.press, 26.0) * 1.05 + 92.0;
        if !self.party.press.is_empty() && self.party.here.len() < self.party.places && need <= left {
            let words = row(vec![sign(Sign::Plus, 24.0), note(&self.party.press).tone(BURNT).lines(1).wide()]).gap(10.0).plate(Plate::Button).pad(-4.0, -6.0);
            kids.push(words.width(Len::Units(need)).height(Len::Units(board_h)));
        }
        row(kids).gap(gap).align(Align::Center, Align::Start).fill()
    }

    /// Fixed places in two rows: colour, number, what each plays with, and the
    /// name where all of it has room.
    fn many(&self, w: f32, h: f32) -> Node {
        let (gap, across) = (10.0, self.party.places.clamp(2, 12).div_ceil(2));
        let row_h = (h - gap) / 2.0;
        let one = (w - gap * (across as f32 - 1.0)) / across as f32;
        let size = (row_h - 4.0).min(60.0);
        let words_w = one - size - 26.0;
        let place = |seat: usize| {
            let Some(p) = self.party.here.iter().find(|p| p.seat == seat) else {
                // a place nobody has: its board, and what to do
                let mut words = Vec::new();
                if self.party.here.iter().all(|p| p.seat < seat) && seat == self.party.here.len() && Hand::Told.wide(&self.party.press, 26.0) * 1.03 < words_w + 14.0 {
                    words.push(note(&self.party.press).tone(BURNT).lines(1).wide());
                } else {
                    words.push(space());
                }
                let mut b = board_of(words, one, row_h * 0.72, size);
                b.off = true;
                return stack(vec![b, whole("oak.peg", 26.0, 26.0).anchor(0.12, 0.5)]).wide().height(Len::Units(row_h));
            };
            let need = Hand::Told.wide(&p.name, 26.0) * 1.05;
            let named = need <= words_w;
            let mut words = Vec::new();
            if named {
                words.push(label(&p.name).role(Role::Note).tone(BURNT).lines(1).wide());
            }
            let rest = if named { words_w - need } else { words_w };
            words.extend((rest > 30.0).then(|| sign(p.sign, 24.0).tone(BURNT)));
            if words.is_empty() {
                words.push(space());
            }
            stack(vec![board_of(words, one, row_h * 0.72, size), shield(seat, p.color(self.theme), size).anchor(0.0, 0.5)]).wide().height(Len::Units(row_h))
        };
        let rows = (0..2).map(|r| row((0..across).map(|c| place(r * across + c)).collect()).gap(gap).height(Len::Units(row_h))).collect();
        column(rows).gap(gap).fill()
    }

    /// The trunks of those from afar in this place, and labels above them.
    pub fn trunks(&self, on: &mut Canvas, x: f32, y: f32, w: f32, h: f32) {
        let p = self.party;
        let (houses, more) = p.afar_shown(SHOWN);
        let Some(first) = houses.first().filter(|_| h >= 100.0) else { return };
        let title_h = 42.0;
        let row_h = ((h - title_h - 4.0) / 2.0).min(72.0);
        let one = ((w - 8.0) / 2.0).min(row_h * 3.4);
        let from = x + (w - 2.0 * one - 8.0) / 2.0;
        let rows = houses.len().div_ceil(2) as f32;
        let top = y + h - rows * row_h - title_h - 2.0;
        let mut words = Vec::new();
        for (n, a) in houses.iter().enumerate() {
            // the lower ones stand on the ground, the others on them
            let (tx, ty) = (from + (n % 2) as f32 * (one + 8.0), y + h - (n / 2 + 1) as f32 * row_h);
            let k = row_h / 96.0;
            let room = one - 118.0 * k;
            let state = a.stand.sign().filter(|_| room > 90.0);
            let left = room - if state.is_some() { 28.0 } else { 0.0 };
            let mut line = vec![note(&fitting(Hand::Told, &a.name, a.people.len().saturating_sub(1), left, 26.0)).tone(BURNT).lines(1).wide()];
            line.extend(state.map(|s| sign(s, 24.0).tone(a.stand.tone())));
            on.piece_in("trunk", tx, ty, one, row_h);
            words.push((row(line).gap(4.0), tx + (one - room) / 2.0 - x, ty + row_h * 0.16 - top, room, row_h * 0.72));
        }
        // all of them are one thing to press
        let mut all = Canvas::new(w, y + h - top);
        words.into_iter().for_each(|(n, x, y, w, h)| all.put(n, x, y, w, h));
        let more = more.unwrap_or_default();
        let tag_w = if more.is_empty() { 0.0 } else { Hand::Told.wide(&more, 26.0) * 1.05 + 46.0 };
        let says = Hand::Told.short(self.says(), 26.0, w - tag_w - 54.0, 1);
        let count_w = Hand::Told.wide(&says, 26.0) * 1.05 + 50.0;
        let mut x_ = (w - count_w - tag_w) / 2.0;
        for (words, w) in [(&*says, count_w), (&*more, tag_w)] {
            if w > 0.0 {
                all.put(row(vec![note(words).tone(BURNT).lines(1).centered().wide()]).plate(Plate::Bubble).pad(-14.0, -6.0), x_, 0.0, w, title_h);
            }
            x_ += w;
        }
        on.put(press(first.id, all.done()).help(&p.help), x, top, w, y + h - top);
    }

    /// Everybody in one board: the first with the shield, how many more, and
    /// below it those from afar.
    pub fn board(&self, w: f32, h: f32) -> Node {
        let size = (h - 22.0).min(80.0);
        let mut line = Vec::new();
        let room = w - size - 86.0;
        let name = match self.party.here.first() {
            Some(p) => {
                line.push(shield(p.seat, p.color(self.theme), size));
                fitting(Hand::Cut, &p.name, self.party.here.len() - 1, room, 28.0)
            }
            None => self.party.join.to_string(),
        };
        let mut words = vec![label(&name).lines(1)];
        if !self.says().is_empty() && h > 84.0 {
            words.push(note(self.says()).lines(1));
        }
        line.push(column(words).gap(0.0).wide());
        press(self.party.id, row(line).gap(12.0)).plate(Plate::Button).pad(-8.0, -8.0).help(&self.party.help).width(Len::Units(w)).height(Len::Units(h))
    }
}
