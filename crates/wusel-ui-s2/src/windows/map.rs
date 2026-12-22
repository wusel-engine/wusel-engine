// Copyright (C) 2005 - 2026 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Outline map and observation windows.

use crate::{
    game::{Action, Layers},
    geom::rect,
    item::{Act, Item, Kind, State, icon},
    layout::{Layout, WINDOW},
    window::{Ctx, game},
    words::Word,
};
use wusel_formats_s2::content::io::{
    self,
    ButtonColor::{Grey, Red},
};

/// Bits of [`State::flags`].
const TERRITORY: u8 = 0;
const HOUSES: u8 = 1;
const ROADS: u8 = 2;
pub const LARGE: u8 = 3;

/// Largest size with the map's proportions in `room`.
fn fitted(width: u16, height: u16, room: (i32, i32)) -> (i32, i32) {
    let (w, h) = (width.max(1) as i32, height.max(1) as i32);
    if w * room.1 > h * room.0 { (room.0, (room.0 * h / w).max(1)) } else { ((room.1 * w / h).max(1), room.1) }
}

pub fn map(cx: &Ctx, state: &State) -> Layout {
    let layers =
        Layers { territory: state.flag(TERRITORY), houses: state.flag(HOUSES), roads: state.flag(ROADS) };
    let outline = cx.game.outline(layers);
    let large = state.flag(LARGE);
    // In a small view the map gets the height there is, with the buttons
    // beside it.
    let side = match cx.small {
        Some(s) => (s.1 - 40).min(s.0 - 80),
        None if large => 345,
        None => 145,
    };
    let (w, h) = fitted(outline.width, outline.height, (side, side));
    let width = w.max(145);
    let mut l = Layout::new(cx.t(157), (width + 36, h + 86), WINDOW);
    let g = l.group(18 + (width - w) / 2, 28, w, h);
    g.add(Item::new(rect(0, 0, w, h), Kind::Map { outline }).tip(""));
    let buttons = [
        (85, Word::Territory, TERRITORY),
        (86, Word::Buildings, HOUSES),
        (87, Word::Roads, ROADS),
    ];
    let small = cx.is_small();
    let g = if small { l.group(0, 0, 36, 3 * 38) } else { l.group(18, h + 34, 108, 36) };
    for (i, (pic, tip, bit)) in buttons.into_iter().enumerate() {
        let i = i as i32;
        let at = if small { rect(0, 38 * i, 36, 36) } else { rect(36 * i, 0, 36, 36) };
        let color = if state.flag(bit) { Red } else { Grey };
        g.add(icon(at, color, pic, cx.own(tip), Act::Flip(bit)));
    }
    if !small {
        let (pic, tip) = if large { (108, Word::Smaller) } else { (109, Word::Larger) };
        let b = icon(rect(0, 0, 36, 36), Grey, pic, cx.own(tip), Act::Flip(LARGE));
        l.group(18 + width - 36, h + 34, 36, 36).add(b);
    }
    l
}

const SIZES: [(i32, i32); 3] = [(260, 190), (300, 250), (340, 310)];

pub fn world(cx: &Ctx, window: u32, state: &State) -> Layout {
    let size = match cx.small {
        Some(s) => (s.0.min(400), s.1 - 10),
        None => SIZES[state.tab % 3],
    };
    let mut l = Layout::new(cx.t(158), size, WINDOW);
    let (w, h) = (size.0 - 40, size.1 - 20 - 11 - 8 - 44);
    l.group(20, 28, w, h).add(Item::new(rect(0, 0, w, h), Kind::World { window }));
    let mut buttons = vec![
        (io::OBSERVE, cx.t(206), game(Action::ZoomWorld { window })),
        (io::FOLLOW, cx.t(207), game(Action::FollowInWorld { window })),
        (io::GO_TO_PLACE, cx.t(460), game(Action::GoToWorld { window })),
    ];
    if cx.small.is_none() {
        let (pic, tip) = if state.tab % 3 == 2 { (108, Word::Smaller) } else { (109, Word::Larger) };
        buttons.push((pic, cx.own(tip), Act::Tab((state.tab + 1) % 3)));
    }
    let n = buttons.len() as i32;
    let g = l.foot((size.0 - 36 * n) / 2, size.1 - 50, 36 * n, 36);
    for (i, (pic, tip, act)) in buttons.into_iter().enumerate() {
        g.add(icon(rect(36 * i as i32, 0, 36, 36), Grey, pic, tip, act));
    }
    l
}
