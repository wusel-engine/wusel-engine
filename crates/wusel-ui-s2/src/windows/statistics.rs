// Copyright (C) 2005 - 2026 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! General statistics and merchandise statistics.

use crate::{
    game::{Color, Good, Merchandise, Period, Statistic},
    geom::{Rect, rect},
    item::{Act, Chart, Item, Kind, Show, State, button, icon, pic, text, words},
    layout::{Layout, WINDOW},
    look::{Font, Pic},
    window::{Ctx, Topic, help},
    words::Word,
};
use wusel_formats_s2::content::io::{self, ButtonColor::Grey};

/// The large scroll.
pub const SCROLL: u16 = 228;

/// The scroll in the middle of a window, with its size.
pub fn scroll(l: &mut Layout, cx: &Ctx, x: i32, y: i32) -> Rect {
    let s = cx.look.size(Pic::Io(SCROLL));
    let at = rect(x - s.w / 2, y - s.h / 2, s.w, s.h);
    l.group(at.x, at.y, at.w, at.h).add(pic(rect(0, 0, s.w, s.h), Pic::Io(SCROLL)));
    at
}

fn labels(period: Period) -> Vec<String> {
    let steps = match period {
        Period::Quarter => 5,
        Period::Hour => 6,
        Period::FourHours => 4,
        Period::SixteenHours => 4,
    };
    let all = period.minutes() as i32;
    (0..=steps).map(|i| (all * i / steps - all).to_string()).collect()
}

fn period_of(state: &State) -> Period {
    Period::ALL[state.sub % 4]
}

fn periods(l: &mut Layout, cx: &Ctx, x: i32, y: i32, w: i32, step: i32, chosen: usize) {
    let g = l.foot(x, y, 3 * step + w, 28);
    for i in 0..4 {
        let at = rect(i as i32 * step, 0, w, 28);
        g.add(words(at, Grey, cx.t(310 + i), Font::Medium, Act::Sub(i)).on_if(i == chosen));
    }
}

/// Curves with headline and scale on the scroll at `on`.
fn diagram(l: &mut Layout, on: Rect, title: &str, curves: Vec<(Color, Vec<u32>)>, period: Period, from_lowest: bool) {
    let values = || curves.iter().flat_map(|c| c.1.iter().copied());
    let max = values().max().unwrap_or(0).max(1);
    let min = if from_lowest { values().min().unwrap_or(0).min(max - 1) } else { 0 };
    let Some(g) = l.groups.last_mut() else { return };
    // The scroll in Return to the Roots' statistics is at (126, 165) and the
    // diagram at (37, 124); the same distance everywhere.
    let at = rect(on.w / 2 - 89, on.h / 2 - 41, 180, 80);
    g.add(text(rect(at.x, at.y - 19, 186, 13), title, Font::Medium).center().brown());
    let chart = Chart { curves, min, max, labels: labels(period), font: Font::Medium };
    g.add(Item::new(at, Kind::Chart(Box::new(chart))));
    g.add(text(rect(at.right() - 64, at.y - 3, 59, 11), max.to_string(), Font::Medium).right().brown());
    if min > 0 {
        g.add(text(rect(at.right() - 64, at.bottom() - 13, 58, 11), min.to_string(), Font::Medium).right().brown());
    }
}

pub fn general(cx: &Ctx, state: &State) -> Layout {
    let mut l = Layout::new(cx.t(185), (252, 336), WINDOW);
    let players = cx.game.players();
    let kind = Statistic::ALL[state.tab % 8];
    let period = period_of(state);
    // Every player can be left out: the window remembers whom.
    let closed = |i: usize| !cx.game.shows_statistics(i);
    let hidden = |i: usize| state.hidden.contains(i) || closed(i);
    // A crowd is shown eight at a time, and oneself always.
    let (each, many) = (if players.len() > 10 { 8 } else { players.len().max(1) }, players.len() > 10);
    let page = state.page.min((players.len().max(1) - 1) / each);
    let here = page * each..((page + 1) * each).min(players.len());
    let curves = players
        .iter()
        .enumerate()
        .filter(|(i, _)| !hidden(*i) && (here.contains(i) || *i == cx.game.me()))
        .map(|(i, p)| (p.color, cx.game.statistics(i, kind, period)))
        .collect();
    let small = cx.is_small();
    let at = scroll(&mut l, cx, 126, 165);
    let from_lowest = cx.opt.statistics_from_lowest && state.count != 0;
    diagram(&mut l, at, cx.t(520 + state.tab % 8), curves, period, from_lowest);
    // Seven players and more need narrower portraits.
    let n = here.len().max(1) as i32;
    let w = if many { 25 } else { (232 / n).min(34) };
    if many {
        let last = (players.len() - 1) / each;
        for (x, pic, to) in [(10, 1, page.checked_sub(1)), (227, 2, Some(page + 1).filter(|p| *p <= last))] {
            let g = l.group(x, 22, 15, 47);
            g.under = false;
            g.add(icon(rect(0, 0, 15, 47), Grey, io::FIRST + pic, "", Act::Page(to.unwrap_or(page))).off_if(to.is_none()));
        }
    }
    let g = l.group(126 - n * w / 2, 22, n * w, 60);
    g.under = false;
    for (i, p) in players.iter().enumerate().filter(|(i, _)| here.contains(i)) {
        let x = (i - here.start) as i32 * w;
        let face = Pic::io(io::PORTRAITS + p.portrait as usize % 13);
        let act = if closed(i) { Act::Nothing } else { Act::Hide(i as u8) };
        let tip = if closed(i) { format!("{}: {}", p.name, cx.own(Word::Hidden)) } else { p.name.clone() };
        let mut b = button(rect(x, 0, w, 47), Grey, Show::Pic(face), &tip, act);
        if hidden(i) {
            b.kind = Kind::Button {
                face: crate::item::Face::Flat(Grey),
                show: Show::Tinted(face, [0x50; 3]),
                on: false,
            };
        } else {
            b = b.face(crate::item::Face::Flat(Grey));
        }
        g.add(b);
        for (n, ally) in players.iter().enumerate().filter(|(n, a)| *n != i && a.ally && p.ally).take(w as usize / 5).enumerate() {
            let c = ally.1.color;
            let at = rect(x + 1 + 5 * n as i32, 1, 4, 6);
            g.add(crate::item::fill(at, [c[0], c[1], c[2], 255]));
        }
        g.add(crate::item::fill(rect(x, 47, w, 12), [p.color[0], p.color[1], p.color[2], 255]));
        let name = if p.computer { "COMP".into() } else { format!("# {}", i + 1) };
        // (which computer player it is, where there is more than one page of them)
        let name = if many { (i + 1).to_string() } else { name };
        g.add(text(rect(x, 48, w, 10), name, Font::Small).center());
    }
    let (bw, bh, cols) = if small { (40, 34, 5) } else { (27, 30, 8) };
    let g = l.group(18, 250, cols * bw, if small { 2 * bh } else { bh });
    g.under = true;
    for (i, _) in Statistic::ALL.iter().enumerate() {
        let (x, y) = (i as i32 % cols * bw, i as i32 / cols * bh);
        let pic = if i == 7 { 217 } else { io::STATISTICS + i };
        let b = icon(rect(x, y, bw - 1, bh), Grey, pic, cx.t(520 + i), Act::Tab(i));
        g.add(b.on_if(i == state.tab % 8));
    }
    l.foot(18, 288, 30, 32).add(help(cx, 0, 0, 30, 32, Topic::Number(1003)));
    if small {
        periods(&mut l, cx, 0, 0, 48, 50, state.sub % 4);
    } else {
        periods(&mut l, cx, 51, 288, 43, 45, state.sub % 4);
    }
    if cx.opt.statistics_from_lowest {
        let tip = cx.own(Word::FromLowest);
        let b = icon(rect(0, 0, 18, 18), Grey, io::UP, tip, Act::Count(1 - state.count.signum()));
        l.group(222, 84, 18, 18).add(b.on_if(from_lowest));
        if let Some(g) = l.groups.last_mut() {
            g.under = true;
        }
    }
    l
}

const COLORS: [Color; 14] = [
    [0x00, 0xD3, 0xF7],
    [0xFB, 0x9E, 0x49],
    [0xDF, 0x61, 0x61],
    [0x71, 0xB6, 0x3C],
    [0xAE, 0x71, 0xCB],
    [0x9A, 0x75, 0xBE],
    [0x9E, 0xA6, 0xAE],
    [0x10, 0x38, 0xA6],
    [0x71, 0x45, 0x20],
    [0xAE, 0x00, 0x00],
    [0x04, 0x55, 0x14],
    [0x61, 0x24, 0x5D],
    [0x5D, 0x41, 0x75],
    [0x20, 0x24, 0x20],
];

fn merchandise_pic(cx: &Ctx, m: Merchandise) -> Pic {
    match m {
        Merchandise::Wood => cx.good(Good::Wood),
        Merchandise::Boards => cx.good(Good::Boards),
        Merchandise::Stones => cx.good(Good::Stones),
        Merchandise::Food => Pic::Io(80),
        Merchandise::Water => cx.good(Good::Water),
        Merchandise::Beer => cx.good(Good::Beer),
        Merchandise::Coal => cx.good(Good::Coal),
        Merchandise::IronOre => cx.good(Good::IronOre),
        Merchandise::GoldOre => cx.good(Good::Gold),
        Merchandise::Iron => cx.good(Good::Iron),
        Merchandise::Coins => cx.good(Good::Coins),
        Merchandise::Tools => cx.good(Good::Hammer),
        Merchandise::Weapons => Pic::Io(111),
        Merchandise::Boats => cx.good(Good::Boat),
    }
}

/// [`State::pick`] has one bit for every kind that is shown.
pub fn merchandise(cx: &Ctx, state: &State) -> Layout {
    let mut l = Layout::new(cx.t(178), (252, 310), WINDOW);
    let period = period_of(state);
    let shown = state.pick.unwrap_or(1);
    let curves = Merchandise::ALL
        .iter()
        .enumerate()
        .filter(|(i, _)| shown & 1 << i != 0)
        .map(|(i, m)| (COLORS[i], cx.game.merchandise(*m, period)))
        .collect();
    let at = scroll(&mut l, cx, 125, 104);
    let mut names = Merchandise::ALL.iter().enumerate().filter(|(i, _)| shown & 1 << i != 0);
    let title = match (names.next(), names.next()) {
        (Some((i, _)), None) => cx.texts().name(180 + i),
        _ => "",
    };
    diagram(&mut l, at, title, curves, period, false);
    let small = cx.is_small();
    let (step, cols, rows, row_h) = if small { (40, 5, 3, 40) } else { (31, 7, 2, 35) };
    let g = l.group(17, 187, cols * step, rows * row_h);
    for (i, m) in Merchandise::ALL.iter().enumerate() {
        let (x, y) = (i as i32 % cols * step, i as i32 / cols * row_h);
        let [r, gr, b] = COLORS[i];
        g.add(crate::item::fill(rect(x, y, step - 1, 4), [r, gr, b, 255]));
        let at = rect(x, y + 5, step - 1, row_h - 5);
        let act = Act::Pick(shown ^ 1 << i);
        let b = button(at, Grey, Show::Pic(merchandise_pic(cx, *m)), cx.texts().name(180 + i), act);
        g.add(b.on_if(shown & 1 << i != 0));
    }
    l.foot(17, 261, 30, 32).add(help(cx, 0, 0, 30, 32, Topic::Number(1001)));
    l.foot(49, 263, 30, 28).add(icon(rect(0, 0, 30, 28), Grey, 106, cx.t(146), Act::Pick(0)));
    periods(&mut l, cx, 81, 263, if small { 48 } else { 36 }, if small { 50 } else { 37 }, state.sub % 4);
    l
}
