// SPDX-License-Identifier: GPL-3.0-or-later

//! Everybody who plays along: wooden figures on a shelf, and those at other
//! machines in toy wagons.

use super::*;
use crate::pieces::WAGON;
use wusel_ui::{
    page::{Cell, Party, Person, Who},
    party::{self, Guest, House, Kit},
};

/// Colours of wagons.
const PAINTS: [u32; 4] = [0xff8a1f, 0x24a0f0, 0xff6faf, 0x5fc63a];

impl Build<'_> {
    /// The shelf, so many units large.
    pub(super) fn shelf(&self, p: &Party, w: f32, h: f32) -> Node {
        let figure = |g: &Guest, h: f32| {
            let color = g.chosen.map_or(self.skin.theme.seats[g.seat % 12], |c| c.1);
            if h < 34.0 {
                return party::token(g, h);
            }
            // all of somebody if there is room, else head and arms
            let h = h.min(104.0);
            let name = folk_name(person(g.seat));
            let (body, w) = if h >= 72.0 {
                let w = h * pieces::WHOLE.0 / pieces::WHOLE.1;
                (layers(&pieces::whole_name(name, "stand", 0), color, w, h), w)
            } else {
                (bust_in(name, color, h), h * pieces::BUST.0 / pieces::BUST.1)
            };
            let d = (h * 0.42).clamp(28.0, 34.0);
            // the number leans on them, so it takes no room of its own
            stack(vec![body, party::token(g, d).anchor(1.0, 1.0)]).width(Len::Units(w)).height(Len::Units(h))
        };
        let free = |_: usize, h: f32| {
            let h = h.min(104.0) * 0.86;
            picture("toy.seat", h * 130.0 / 190.0, h)
        };
        let wagon = |x: &House, h: f32| wagon(x.id, h);
        // the plate of a button has a rim and a lip
        let kit = Kit { figure: &figure, free: &free, house: &wagon, rim: 14.0, under: 12.0, ..Kit::default() };
        party::arrange(p, w, h, &kit)
    }

    /// Every other machine as a card: its wagon, what it is called and how it is doing, and below
    /// whoever sits in it.
    pub(super) fn train(&self, rows: &[Person]) -> Vec<Node> {
        let mut cards: Vec<(&Person, Vec<Node>)> = Vec::new();
        for p in rows {
            if matches!(p.who, Who::House(_)) {
                let mut name = None;
                let mut said = Vec::new();
                for (at, c) in p.cells.iter().enumerate() {
                    match c {
                        Cell::Press { id, name: n, help } => name = Some(press(*id, row(vec![label(n).lines(2).wide()])).plate(Plate::Quiet).help(help).wide()),
                        Cell::Note(t) => said.push(t.to_string()),
                        _ => {}
                    }
                    said.extend(p.under(at).map(|u| u.text.to_string()));
                }
                // somebody alone says it all in the first line
                let number = p.cells.iter().find_map(|c| if let Cell::Place { number, color } = c { Some(disc(*color, *number)) } else { None });
                let mut top = vec![wagon(house_of(p), 62.0)];
                top.extend(number);
                top.extend(name);
                let mut lines = vec![row(top).gap(10.0).align(Align::Center, Align::Start)];
                if !said.is_empty() {
                    lines.push(note(&said.join(" · ")).lines(2));
                }
                cards.push((p, lines));
            } else if let Some((_, lines)) = cards.last_mut() {
                let mut it = Vec::new();
                let mut said = Vec::new();
                for (at, c) in p.cells.iter().enumerate() {
                    match c {
                        Cell::Place { number, color } => it.push(disc(*color, *number)),
                        Cell::Sign(Sign::Person) => it.push(sign(Sign::Person, 34.0)),
                        Cell::Name(t) => it.push(label(t).lines(2).wide()),
                        Cell::Sign(x) => it.push(sign(*x, 30.0)),
                        Cell::Note(t) => said.push(t.to_string()),
                        _ => {}
                    }
                    said.extend(p.under(at).map(|u| u.text.to_string()));
                }
                lines.push(row(it).gap(10.0).align(Align::Center, Align::Start));
                if !said.is_empty() {
                    lines.push(note(&said.join(" · ")).lines(2));
                }
            }
        }
        let one = |(p, lines): (&Person, Vec<Node>)| {
            let mut n = card(p.id, None, column(lines).gap(6.0).pad(12.0, 10.0));
            n.press = false;
            n
        };
        cards.into_iter().map(one).collect()
    }
}

/// The household a row is about: the same paint as on the first page.
fn house_of(p: &Person) -> Id {
    p.cells.iter().find_map(|c| if let Cell::Press { id, .. } = c { Some(*id) } else { None }).unwrap_or(p.id)
}

fn wagon(of: Id, h: f32) -> Node {
    layers("toy.wagon", color(PAINTS[(of.0 % 4) as usize]), WAGON.0 * h / WAGON.1, h)
}
