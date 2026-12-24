// SPDX-License-Identifier: GPL-3.0-or-later

//! Everybody who plays along: a banner on the map for each at this screen,
//! and the tents of those who are farther away.

use super::*;
use crate::figures::{BANNER, TENT};
use wusel_ui::{party::{self, Guest, House, Kit}, theme::ink_on};

/// The area, so many units large. It lies in the mist without a frame.
pub fn area(p: &Party, w: f32, h: f32, theme: &Theme) -> Node {
    let banner = |g: &Guest, h: f32| {
        // so small that no number can be read on the cloth
        if h < 42.0 {
            return party::token(g, h);
        }
        let h = h.min(84.0);
        let k = h / BANNER.1;
        let w = BANNER.0 * k;
        let color = g.chosen.map_or(theme.seats[g.seat % 12], |c| c.1);
        let number = label(&(g.seat + 1).to_string()).role(Role::Note).centered().tone(Tone::Is(ink_on(color)));
        // the cloth without its pole and its tail
        let (cw, ch) = (0.66 * w, 0.62 * h);
        let number = number.width(Len::Units(cw)).height(Len::Units(ch)).anchor(0.42, 0.18);
        let own = own_picture("banner.own", w, h).tone(Tone::Is(color));
        stack(vec![own, own_picture("banner", w, h), number]).width(Len::Units(w)).height(Len::Units(h))
    };
    // a bare pole: somebody can take it
    let free = |_: usize, h: f32| {
        let h = h.min(84.0);
        own_picture("banner.free", BANNER.0 * h / BANNER.1, h)
    };
    let house = |_: &House, h: f32| tent(h);
    let kit = Kit { figure: &banner, free: &free, house: &house, rim: 4.0, under: 0.0, ..Kit::default() };
    party::arrange(p, w, h, &kit).plate(Plate::Quiet)
}

pub fn tent(h: f32) -> Node {
    own_picture("tent", TENT.0 * h / TENT.1, h)
}
