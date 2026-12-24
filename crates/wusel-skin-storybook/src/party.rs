// SPDX-License-Identifier: GPL-3.0-or-later
//! Everybody who plays along: paper figures with a small flag each, and those
//! at other machines in paper boats on the sea.

use crate::{
    color::*,
    cut::{Path, Sheet},
    pieces::{full, solid, whole},
};
use wusel_input::draw::Image;
use wusel_ui::{node::*, page::Party, party::{self, Kit}, theme::ink_on};

/// A figure in units, and the middle of the number on its flag.
const FIGURE: (f32, f32) = (66.0, 62.0);
const NUMBER: (f32, f32) = (50.0, 17.0);
const BOAT: (f32, f32) = (44.0, 38.0);

fn cut(s: &mut Sheet, path: &str, c: Rgb, depth: usize) {
    if let Some(p) = Path::read(path) {
        s.cut(&p, c, depth);
    }
}

const COAT: &str = "M5 58L11 33Q19 25 27 33L33 58Q19 62 5 58Z";
const CAP: &str = "M8 17Q10 3 21 1Q30 4 30 17Q19 12 8 17Z";
const FLAG: &str = "M37 5L65 5L59 17L65 29L37 29Z";

/// What has the colour of a person, in white.
pub fn figure_own(k: f32) -> Image {
    let mut s = Sheet::new(FIGURE.0, FIGURE.1, k * 1.5);
    for p in [COAT, FLAG, CAP] {
        cut(&mut s, p, WHITE, 1);
    }
    s.image()
}

/// Everything else, laid over it.
pub fn figure(k: f32) -> Image {
    let mut s = Sheet::new(FIGURE.0, FIGURE.1, k * 1.5);
    cut(&mut s, "M35 2L38 2L38 60L35 60Z", ROCK[2], 1);
    s.cut(&Path::disc(36.5, 2.8, 2.6), GOLD[0], 0);
    // a face between cap and beard
    cut(&mut s, "M10 16Q19 11 28 16L28 25Q19 34 10 25Z", [0xf0, 0xc3, 0x9a], 0);
    cut(&mut s, "M9 20Q19 25 29 20Q30 36 19 42Q8 36 9 20Z", CREAM, 1);
    s.cut(&Path::disc(19.0, 21.0, 2.6), CORAL, 0);
    for x in [14.0, 24.0] {
        s.cut(&Path::disc(x, 17.5, 1.3), INK, 0);
    }
    // the hand at the pole
    s.cut(&Path::disc(33.5, 42.0, 3.4), [0xf0, 0xc3, 0x9a], 0);
    s.image()
}

/// A place nobody has: the figure is still in the sheet of paper.
pub fn figure_free(k: f32) -> Image {
    let mut s = Sheet::new(FIGURE.0, FIGURE.1, k * 1.5);
    for p in [COAT, "M9 17Q10 3 21 1Q30 4 29 24Q19 38 9 24Z"] {
        cut(&mut s, p, SLIP, 0);
    }
    cut(&mut s, "M17 40L21 40L21 45L26 45L26 49L21 49L21 54L17 54L17 49L12 49L12 45L17 45Z", CREAM, 0);
    s.image()
}

pub fn boat(k: f32) -> Image {
    let mut s = Sheet::new(BOAT.0, BOAT.1, k * 1.5);
    cut(&mut s, "M22 3L22 24L7 24Z", CREAM, 1);
    cut(&mut s, "M23 3L36 24L23 24Z", RED[0], 1);
    cut(&mut s, "M2 23L42 23L34 34L10 34Z", PAPER, 1);
    cut(&mut s, "M2 23L42 23L38 28L22 25L6 28Z", SLIP, 0);
    cut(&mut s, "M0 35Q5 31 11 35Q17 38 22 35Q28 31 33 35Q39 38 44 35L44 38L0 38Z", SEA[3], 0);
    s.image()
}

/// The area as a slip of paper, so many units large.
pub fn area(p: &Party, w: f32, h: f32) -> Node {
    let person = |g: &party::Guest, h: f32| {
        // so small that a number has no room on a flag
        if h < 42.0 {
            return party::token(g, h);
        }
        let h = h.min(92.0);
        let k = h / FIGURE.1;
        let w = FIGURE.0 * k;
        let color = g.chosen.map_or(wusel_ui::theme::SEATS[g.seat % 12], |c| c.1);
        let (nw, nh) = (30.0 * k, 28.0 * k);
        let number = label(&(g.seat + 1).to_string()).role(wusel_ui::theme::Role::Note).centered().tone(Tone::Is(ink_on(color)));
        let at = |x: f32, size: f32, all: f32| ((x - size / 2.0) / (all - size)).clamp(0.0, 1.0);
        let number = number.width(Len::Units(nw)).height(Len::Units(nh)).anchor(at(NUMBER.0 * k, nw, w), at(NUMBER.1 * k, nh, h));
        stack(vec![whole("book.person.own", w, h).tone(Tone::Is(color)), whole("book.person", w, h), number]).width(Len::Units(w)).height(Len::Units(h))
    };
    let free = |_: usize, h: f32| {
        let h = h.min(92.0);
        whole("book.person.free", FIGURE.0 * h / FIGURE.1, h)
    };
    let house = |_: &party::House, h: f32| sails(h);
    // on the sea, beside the paper
    let sea = |n: Node| stack(vec![full("book.deep"), column(vec![n.wide()]).pad(12.0, 2.0).align(Align::Stretch, Align::Center).fill()]);
    let kit = Kit { figure: &person, free: &free, house: &house, afar: &sea, afar_ink: Some(solid(CREAM)), rim: 9.0, under: 2.0, line: 34.0, shore: 12.0 };
    party::arrange(p, w, h, &kit)
}

pub fn sails(h: f32) -> Node {
    whole("book.boat", BOAT.0 * h / BOAT.1, h)
}
