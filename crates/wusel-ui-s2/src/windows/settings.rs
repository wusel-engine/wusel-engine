// Copyright (C) 2005 - 2026 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Settings for the whole country: distribution, transport, tools, military.

use crate::{
    game::{Action, Building, Cargo, Good, MILITARY_MOST, Military, Setting, TOOLS},
    geom::{Rect, rect},
    item::{Act, Item, Kind, Show, State, button, icon, text},
    layout::{Group, Layout},
    look::{Font, Pic},
    window::{Ctx, Topic, help},
    words::Word,
};
use wusel_formats_s2::content::io::{
    self,
    ButtonColor::Grey,
};

/// Pictures for less and more, tips for both.
type Ends<'a> = (u16, u16, &'a str, &'a str);

pub fn slider(cx: &Ctx, at: Rect, gap: i32, ends: Ends, setting: Setting, value: u8, max: u8) -> Item {
    let (less, more, tip, more_tip) = ends;
    let number = cx.opt.percentages;
    let value = cx.now(setting, value);
    let more_tip = more_tip.replace('\n', " ");
    Item::new(at, Kind::Slider { value, max, less, more, more_tip, gap, label: None, setting, number }).tip(tip)
}

/// Size of a slider: larger in small views.
fn bar(cx: &Ctx) -> (i32, i32) {
    if cx.is_small() { (224, 30) } else { (137, 26) }
}

/// The help button at the left and the one for default values at the right.
fn feet(l: &mut Layout, cx: &Ctx, topic: u16, left: i32, right: i32, y: i32, act: Act) {
    l.foot(left, y, 30, 32).add(help(cx, 0, 0, 30, 32, Topic::Number(topic)));
    l.foot(right - 30, y, 30, 32).add(icon(rect(0, 0, 30, 32), Grey, io::DEFAULTS, cx.t(543), act));
}

fn set_all(settings: impl Iterator<Item = (Setting, u8)>) -> Act {
    Act::All(settings.map(|(s, v)| Act::Game(Action::Set(s, v))).collect())
}

/// Name of a group of goods, and its picture.
fn group_of(cx: &Ctx, good: Good) -> (String, Pic) {
    let named = |n, pic| (cx.t(n).to_string(), Pic::Io(pic));
    match good {
        Good::Fish => named(300, 80),
        Good::Grain => named(303, 90),
        Good::Iron => named(301, 81),
        Good::Coal => named(304, 91),
        Good::Boards => named(302, 82),
        Good::Water => named(305, 92),
        other => (cx.texts().good(other).to_string(), cx.good(other)),
    }
}

pub fn distribution(cx: &Ctx, state: &State) -> Layout {
    let shares = cx.game.settings().distribution;
    let mut goods: Vec<Good> = Vec::new();
    for s in &shares {
        if !goods.contains(&s.good) {
            goods.push(s.good);
        }
    }
    let tab = state.tab.min(goods.len().saturating_sub(1));
    let most = goods.iter().map(|g| shares.iter().filter(|s| s.good == *g).count()).max();
    let more = most.unwrap_or(4).max(4) as i32 - 4;
    let mut l = Layout::new(cx.t(174), (226, 256 + 34 * more), Pic::Io(5));
    let small = cx.is_small();
    // In a small view nothing else fits beside it.
    let row = l.group(11, 21, cx.small.map_or(204, |s| s.0 - 20), 34);
    let n = goods.len() as i32;
    for (i, g) in goods.iter().enumerate() {
        let (name, pic) = group_of(cx, *g);
        let x = |i: i32| i * 204 / n;
        let at = rect(x(i as i32), 0, x(i as i32 + 1) - x(i as i32), 34);
        // The original does not mark the chosen one; the headline has its
        // name. Small views have no room for the headline.
        row.add(button(at, Grey, Show::Pic(pic), &name, Act::Tab(i)).on_if(small && i == tab));
    }
    let Some(good) = goods.get(tab) else {
        return l;
    };
    let (name, _) = group_of(cx, *good);
    if small {
        l.title = name.clone();
    }
    let (w, h) = if small { (224, 34) } else { (177, 26) };
    l.decor(14, 57, 200, 13).add(text(rect(0, 0, 200, 13), name, Font::Medium).center());
    for (i, s) in shares.iter().filter(|s| s.good == *good).enumerate() {
        let name = match s.to {
            Building::Headquarters => cx.t(306),
            b => cx.texts().building(b),
        };
        let ends = (io::LESS as u16, io::MORE as u16, "", "");
        let at = rect(0, 0, w, h);
        let mut bar = slider(cx, at, if small { 9 } else { 5 }, ends, Setting::Share(s.good, s.to), s.value, 10);
        if let Kind::Slider { label, .. } = &mut bar.kind {
            *label = Some((name.to_string(), cx.fine()));
        }
        l.group(25, 78 + 34 * i as i32, w, h).add(bar);
    }
    let usual = cx.game.default_settings().distribution;
    let act = set_all(usual.iter().map(|s| (Setting::Share(s.good, s.to), s.value)));
    let y = l.size.1 - 46;
    feet(&mut l, cx, 1006, 15, 213, y, act);
    l
}

fn cargo_pic(cx: &Ctx, c: Cargo) -> (Pic, String) {
    let t = cx.texts();
    let good = |g: Good| (cx.good(g), t.good(g).to_string());
    match c {
        Cargo::Coins => good(Good::Coins),
        Cargo::Weapons => (Pic::Io(111), t.name(192).to_string()),
        Cargo::Beer => good(Good::Beer),
        Cargo::Iron => good(Good::Iron),
        Cargo::Gold => good(Good::Gold),
        Cargo::IronOre => good(Good::IronOre),
        Cargo::Coal => good(Good::Coal),
        Cargo::Leather => good(Good::Leather),
        Cargo::Boards => good(Good::Boards),
        Cargo::Stones => good(Good::Stones),
        Cargo::Wood => good(Good::Wood),
        Cargo::Water => good(Good::Water),
        Cargo::Food => (Pic::Io(80), cx.t(300).to_string()),
        Cargo::Tools => (cx.good(Good::Hammer), cx.t(184).to_string()),
        Cargo::Boats => good(Good::Boat),
    }
}

pub fn transport(cx: &Ctx, state: &State) -> Layout {
    let order = cx.pending_order.map_or_else(|| cx.game.settings().transport, <[Cargo]>::to_vec);
    // One more turn of the path for what an addon brings.
    let more = 17 * order.len().saturating_sub(14) as i32;
    let mut l = Layout::new(cx.t(189), (166, 333 + more), Pic::Io(5));
    let pick = state.pick.unwrap_or(0).min(order.len().saturating_sub(1));
    // The goods lie on a winding path.
    const X: [i32; 15] = [20, 52, 84, 116, 84, 52, 20, 52, 84, 116, 84, 52, 20, 52, 84];
    let row = if cx.is_small() { Some(cx.small.map_or(1, |s| ((s.0 - 40) / 40).min(7))) } else { None };
    let mut goods = Group::default();
    for (i, c) in order.iter().enumerate() {
        let (show, tip) = cargo_pic(cx, *c);
        let at = match row {
            Some(n) => rect(i as i32 % n * 40, i as i32 / n * 40, 36, 36),
            None => rect(X[i % 15] - 20, i as i32 % 15 * 17, 30, 30),
        };
        goods.at = goods.at.around(at);
        goods.add(button(at, Grey, Show::Pic(show), &tip, Act::Pick(i)).on_if(i == pick));
    }
    goods.at = goods.at.moved(20, 25);
    l.groups.push(goods);
    let step = |to: Option<usize>| match to {
        Some(to) if to != pick => {
            let mut new = order.clone();
            let c = new.remove(pick);
            new.insert(to, c);
            Act::All(vec![Act::Game(Action::SetTransport(new)), Act::Pick(to)])
        }
        _ => Act::Nothing,
    };
    let last = order.len().saturating_sub(1);
    let moves = [
        (235, 215, 261, step(Some(0))),
        (255, io::UP, 262, step(pick.checked_sub(1))),
        (275, io::DOWN, 263, step(Some((pick + 1).min(last)))),
        (295, 216, 264, step(Some(last))),
    ];
    let small = cx.is_small();
    let g = l.group(118, 235 + more, 30, 80);
    if small {
        g.at.w = 4 * 40;
        g.at.h = 32;
    }
    for (i, (y, pic, tip, act)) in moves.into_iter().enumerate() {
        let at = if small { rect(i as i32 * 40, 0, 38, 32) } else { rect(0, y - 235, 30, 20) };
        g.add(icon(at, Grey, pic, cx.t(tip), act.clone()).off_if(act == Act::Nothing && cx.opt.grey_idle));
    }
    l.foot(18, 285 + more, 30, 30).add(help(cx, 0, 0, 30, 30, Topic::Number(1009)));
    let usual = Act::Game(Action::SetTransport(cx.game.default_settings().transport));
    l.foot(60, 285 + more, 48, 30).add(icon(rect(0, 0, 48, 30), Grey, io::DEFAULTS, cx.t(543), usual));
    l
}

/// The original's order of the tools: the hammer comes after the pickaxe.
const TOOL_ROWS: [usize; 12] = [0, 2, 3, 4, 1, 5, 6, 7, 8, 9, 10, 11];

pub fn tools(cx: &Ctx) -> Layout {
    let more = if cx.opt.order_tools { 56 } else { 0 };
    let mut l = Layout::new(cx.t(184), (166 + more, 432), Pic::Io(5));
    l.names_at = Some(376);
    let s = cx.game.settings();
    let (w, h) = bar(cx);
    let w = if cx.is_small() && more > 0 { 224 - 60 } else { w };
    for (row, i) in TOOL_ROWS.into_iter().enumerate() {
        let tool = &TOOLS[i];
        let name = cx.texts().good(*tool);
        let n = 2 * i as u16;
        let setting = Setting::Tool(i as u8);
        let g = l.group(15, 25 + 28 * row as i32, w + more, h);
        g.add(slider(cx, rect(0, 0, w, h), 5, (141 + n, 140 + n, name, name), setting, s.tools[i], 10));
        if more > 0 {
            let setting = Setting::ToolOrder(i as u8);
            let count = cx.now(setting, s.tool_orders[i]);
            let order = |by: i32| {
                let new = (count as i32 + by).clamp(0, 99) as u8;
                Act::Game(Action::Set(setting, new))
            };
            let y = (h - 20) / 2;
            g.add(icon(rect(w + 4, y, 14, 20), Grey, io::LESS, cx.own(Word::OrderLess), order(-1)).off_if(count == 0));
            g.add(text(rect(w + 19, 0, 18, h), count.to_string(), Font::Medium).center());
            g.add(icon(rect(w + 38, y, 14, 20), Grey, io::MORE, cx.own(Word::OrderMore), order(1)));
        }
    }
    let usual = cx.game.default_settings().tools;
    let act = set_all((0..12).map(|i| (Setting::Tool(i as u8), usual[i])));
    feet(&mut l, cx, 1005, 18, 148 + more, 384, act);
    l
}

pub fn military(cx: &Ctx) -> Layout {
    let fixed = cx.game.rules().fixed_defenders;
    let shown = |m: &Military| match m {
        Military::Harbors => cx.opt.harbor_soldiers,
        Military::Defenders => !fixed,
        _ => true,
    };
    let rows = Military::ALL.iter().filter(|m| shown(m)).count() as i32;
    let mut l = Layout::new(cx.t(176), (168, 74 + 32 * rows), Pic::Io(5));
    let s = cx.game.settings();
    let (w, h) = bar(cx);
    // Narrower than the tools' bars.
    let w = if cx.is_small() { w } else { w - 4 };
    for (i, m) in Military::ALL.into_iter().filter(shown).enumerate() {
        let ends = match m {
            Military::Recruits => (119, 120, cx.t(500), cx.t(501)),
            Military::Defence => (121, 122, cx.t(510), cx.t(511)),
            Military::Defenders => (123, 124, cx.t(512), cx.t(513)),
            Military::Attackers => (209, 210, cx.t(514), cx.t(515)),
            Military::Interior => (129, 130, cx.t(516), cx.t(516)),
            Military::Center => (127, 128, cx.t(517), cx.t(517)),
            Military::Harbors => (io::SHIP as u16, io::SHIP as u16, cx.own(Word::Harbors), cx.own(Word::Harbors)),
            Military::Border => (125, 126, cx.t(518), cx.t(518)),
        };
        let g = l.group(17, 25 + 32 * i as i32, w, h);
        let (value, most) = (s.military[m as usize], MILITARY_MOST[m as usize]);
        g.add(slider(cx, rect(0, 0, w, h), 5, ends, Setting::Military(m), value, most));
    }
    let usual = cx.game.default_settings().military;
    let act = set_all(Military::ALL.into_iter().filter(shown).map(|m| (Setting::Military(m), usual[m as usize])));
    let y = l.size.1 - 48;
    feet(&mut l, cx, 1002, 18, 150, y, act);
    l
}
