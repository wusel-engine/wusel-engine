// SPDX-License-Identifier: GPL-3.0-or-later

//! Everybody who plays along: wooden figures on a shelf, and those at other
//! machines in toy wagons.

use super::*;
use crate::pieces::WAGON;
use wusel_ui::{
    page::Party,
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
        let wagon = |x: &House, h: f32| layers("toy.wagon", color(PAINTS[(x.id.0 % 4) as usize]), WAGON.0 * h / WAGON.1, h);
        // the plate of a button has a rim and a lip
        let kit = Kit { figure: &figure, free: &free, house: &wagon, rim: 14.0, under: 12.0, ..Kit::default() };
        party::arrange(p, w, h, &kit)
    }
}
