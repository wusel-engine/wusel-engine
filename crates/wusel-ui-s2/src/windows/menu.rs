// Copyright (C) 2005 - 2026 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Main selection.

use crate::{
    geom::rect,
    item::{Act, icon},
    layout::Layout,
    look::Pic,
    window::{Ctx, Window},
    words::Word,
};
use wusel_formats_s2::content::io::{self, ButtonColor::Grey};

pub fn main(cx: &Ctx) -> Layout {
    let extra = cx.opt.diplomacy;
    let mut l = Layout::new(cx.t(175), (190, if extra { 286 } else { 238 }), Pic::Io(5));
    l.names_at = Some(if extra { 220 } else { 172 });
    let row = |l: &mut Layout, y: i32, w: i32, step: i32, buttons: &[(usize, &str, Window)]| {
        let g = l.group(12, y, 166, 44);
        for (i, (pic, tip, window)) in buttons.iter().enumerate() {
            let at = rect(i as i32 * step, 0, w, 44);
            g.add(icon(at, Grey, *pic, tip, Act::Open(*window)));
        }
    };
    row(
        &mut l,
        22,
        53,
        56,
        &[
            (134, cx.t(139), Window::Distribution),
            (198, cx.t(189), Window::Transport),
            (io::TOOLS, cx.t(184), Window::Tools),
        ],
    );
    row(
        &mut l,
        70,
        39,
        42,
        &[
            (166, cx.t(185), Window::Statistics),
            (135, cx.t(143), Window::Merchandise),
            (132, cx.t(142), Window::Buildings),
            (io::STOCK, cx.t(148), Window::Stock),
        ],
    );
    row(
        &mut l,
        118,
        53,
        56,
        &[
            (136, cx.t(147), Window::Productivity),
            (133, cx.t(140), Window::Military),
            (175, cx.t(187), Window::Ships(0)),
        ],
    );
    let mut y = 184;
    if extra {
        row(&mut l, 166, 53, 56, &[(61, cx.own(Word::Diplomacy), Window::Diplomacy)]);
        y += 48;
    }
    l.group(12, y, 166, 44).add(icon(rect(0, 0, 166, 32), Grey, 37, cx.t(155), Act::Open(Window::GameMenu)));
    l
}
