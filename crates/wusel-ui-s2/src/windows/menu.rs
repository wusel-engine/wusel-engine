// Copyright (C) 2005 - 2026 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Main selection.

use crate::{
    game::Action,
    geom::rect,
    item::{Act, icon},
    layout::Layout,
    look::Pic,
    window::{Ctx, Window, game},
    windows::GOODS,
    words::Word,
};
use wusel_formats_s2::content::io::{self, ButtonColor::Grey};

pub fn main(cx: &Ctx) -> Layout {
    let rules = cx.game.rules();
    // What the original does not have, in rows of three.
    // (the wheels are taken when it is about the economy)
    let wheels = if rules.economy { 173 } else { 196 };
    let tool = cx.simulation();
    let extra: Vec<(usize, &str, Act)> = [
        (rules.build_order, 24, Word::BuildingSequence, Act::Open(Window::BuildOrder)),
        (cx.opt.diplomacy, 61, Word::Diplomacy, Act::Open(Window::Diplomacy)),
        (rules.economy, 196, Word::Economy, Act::Open(Window::Economy)),
        (cx.opt.thoughts, io::OBSERVE, Word::Thoughts, Act::Open(Window::Thoughts)),
        (cx.opt.look_switch, io::MAP, Word::OtherPictures, game(Action::SwitchLook)),
        (cx.has_settings(), wheels, Word::Settings, game(Action::Settings)),
        (cx.opt.chains, GOODS, Word::Chains, game(Action::Chains(None))),
        // (people beside each other: the wreath is the original's own window)
        (cx.opt.standing, 169, Word::Standing, game(Action::Standing)),
        // (without this window in the picture)
        (cx.opt.report, io::NOTE, Word::Report, Act::All(vec![Act::Close, game(Action::Report)])),
        // (a tool: after everything that belongs to a match. Its question mark: what if)
        (rules.tries, io::BUILDING_HELP, Word::Simulation, Act::All(vec![Act::Close, game(Action::TryThings)])),
    ]
    .into_iter()
    .filter(|e| e.0)
    .map(|(_, pic, word, act)| (pic, if word == Word::Simulation { tool.as_str() } else { cx.own(word) }, act))
    .collect();
    let more = 48 * extra.len().div_ceil(3) as i32;
    let mut l = Layout::new(cx.t(175), (190, 238 + more), Pic::Io(5));
    l.names_at = Some(172 + more);
    let row = |l: &mut Layout, y: i32, w: i32, step: i32, buttons: &[(usize, &str, Act)]| {
        let g = l.group(12, y, 166, 44);
        for (i, (pic, tip, act)) in buttons.iter().enumerate() {
            let at = rect(i as i32 * step, 0, w, 44);
            g.add(icon(at, Grey, *pic, tip, act.clone()));
        }
    };
    let row_of = |l: &mut Layout, y, w, step, buttons: &[(usize, &str, Window)]| {
        let buttons: Vec<_> = buttons.iter().map(|&(pic, tip, window)| (pic, tip, Act::Open(window))).collect();
        row(l, y, w, step, &buttons);
    };
    // (a match with other settings has buttons of its own for them)
    let adjust = |i: usize, pic: usize, tip, window: Window| match cx.game.kinds().map(|k| &k.adjust[i]) {
        Some(own) => (own.pic, own.name.as_str(), window),
        None => (pic, tip, window),
    };
    row_of(
        &mut l,
        22,
        53,
        56,
        &[
            adjust(0, 134, cx.t(139), Window::Distribution),
            adjust(1, 198, cx.t(189), Window::Transport),
            adjust(2, io::TOOLS, cx.t(184), Window::Tools),
        ],
    );
    row_of(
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
    let waits = || cx.game.ships().iter().position(|s| s.expedition.is_some());
    let ship = if cx.opt.find_ships { waits().unwrap_or(0) } else { 0 };
    row_of(
        &mut l,
        118,
        53,
        56,
        &[
            (136, cx.t(147), Window::Productivity),
            adjust(3, 133, cx.t(140), Window::Military),
            (175, cx.t(187), Window::Ships(ship)),
        ],
    );
    for (i, buttons) in extra.chunks(3).enumerate() {
        row(&mut l, 166 + 48 * i as i32, 53, 56, buttons);
    }
    l.group(12, 184 + more, 166, 44).add(icon(rect(0, 0, 166, 32), Grey, 37, cx.t(155), Act::Open(Window::GameMenu)));
    l
}
