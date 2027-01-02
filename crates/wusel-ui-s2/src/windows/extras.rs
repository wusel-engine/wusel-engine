// Copyright (C) 2005 - 2026 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Windows that belong to addons: the order of building sites, trade with allies, the progress
//! in matches about goods, and what the computer players think.

use crate::{
    game::{Action, BuildOrder, Building, Kept, Point},
    geom::rect,
    item::{Act, Item, Kind, Show, State, button, fill, icon, pic, text, words},
    layout::{Layout, WINDOW},
    look::{Font, Pic},
    paint::{GREEN, ORANGE, RED, YELLOW, ink},
    window::{Ctx, game},
    windows::{node::exists, stock::kept, system::clock},
    words::Word,
};
use wusel_formats_s2::content::{
    io::{
        self,
        ButtonColor::{Green, Grey, LightGreen},
    },
    map,
};

pub fn build_order(cx: &Ctx, state: &State) -> Layout {
    let mut l = Layout::new(cx.own(Word::BuildingSequence), (320, 300), Pic::Io(5));
    let now = cx.pending_sites.cloned().unwrap_or_else(|| cx.game.build_order());
    let shown = |all: &[Building]| all.iter().copied().filter(|b| exists(cx, *b)).collect::<Vec<_>>();
    let order = shown(&now.order);
    let pick = state.pick.unwrap_or(0).min(order.len().saturating_sub(1));
    let set = |custom: bool, order: &[Building]| {
        game(Action::SetBuildOrder { custom, order: whole_order(order, &now) })
    };

    let small = cx.small;
    let w = small.map_or(290, |s| s.0 - 40);
    let g = l.group(15, 25, w, if small.is_some() { 32 } else { 24 });
    let h = g.at.h;
    for (i, (word, custom)) in [(Word::ByAge, false), (Word::ByList, true)].into_iter().enumerate() {
        let at = rect(i as i32 * w / 2, 0, w / 2 - 2, h);
        let b = words(at, Grey, cx.own(word), Font::Medium, set(custom, &now.order));
        g.add(b.on_if(now.custom == custom));
    }

    let (w, h) = small.map_or((170, 220), |s| ((s.0 - 40) / 2, s.1 - 130));
    let rows = order.iter().map(|b| vec![cx.texts().building(*b).to_string()]).collect();
    let list = Kind::List { head: Vec::new(), widths: Vec::new(), rows };
    l.group(15, 60, w, h).add(Item::new(rect(0, 0, w, h), list));

    if let Some(b) = order.get(pick) {
        let nation = cx.game.nation();
        let g = l.decor(240, 150, 0, 0);
        for (pic, tint) in [(Pic::HouseShadow(nation, *b), [0; 3]), (Pic::House(nation, *b), [255; 3])] {
            g.add(Item::new(rect(0, 0, 0, 0), Kind::Anchored { pic, tint }));
        }
    }
    let step = |to: Option<usize>| match to {
        Some(to) if to != pick && to < order.len() => {
            let mut new = order.clone();
            let b = new.remove(pick);
            new.insert(to, b);
            Act::All(vec![set(now.custom, &new), Act::Pick(to)])
        }
        _ => Act::Nothing,
    };
    let last = order.len().saturating_sub(1);
    let moves = [
        (215, 261, step(Some(0))),
        (io::UP, 262, step(pick.checked_sub(1))),
        (io::DOWN, 263, step(Some(pick + 1))),
        (216, 264, step(Some(last))),
    ];
    let is_small = small.is_some();
    let g = if is_small { l.group(250, 194, 4 * 40, 32) } else { l.group(250, 194, 48, 86) };
    for (i, (pic, tip, act)) in moves.into_iter().enumerate() {
        let at = if is_small { rect(i as i32 * 40, 0, 38, 32) } else { rect(0, 22 * i as i32, 48, 20) };
        g.add(icon(at, Grey, pic, cx.t(tip), act.clone()).off_if(act == Act::Nothing && cx.opt.grey_idle));
    }
    let usual = set(now.custom, &now.usual);
    l.foot(196, 250, 48, 30).add(icon(rect(0, 0, 48, 30), Grey, io::DEFAULTS, cx.t(543), usual));
    l
}

/// What the rules get when a player moved the buildings the match has: those it does not have
/// stay where they were.
pub fn whole_order(new: &[Building], old: &BuildOrder) -> Vec<Building> {
    let mut next = new.iter().copied();
    old.order.iter().map(|b| if new.contains(b) { next.next().unwrap_or(*b) } else { *b }).collect()
}

pub fn trade(cx: &Ctx, at: Point, state: &State) -> Layout {
    let Some(t) = cx.game.trade(at) else {
        return Layout::new("", (400, 266), WINDOW);
    };
    let mut l = Layout::new(format!("{} {}", cx.own(Word::TradeWith), t.with), (400, 266), WINDOW);
    let g = l.decor(100, 180, 0, 0);
    for (pic, tint) in [(Pic::HouseShadow(t.nation, t.kind), [0; 3]), (Pic::House(t.nation, t.kind), [255; 3])] {
        g.add(Item::new(rect(0, 0, 0, 0), Kind::Anchored { pic, tint }));
    }
    let people = state.sub == 1;
    let small = cx.small;
    let w = small.map_or(190, |s| (s.0 - 32) / 2);
    let h = if small.is_some() { 32 } else { 24 };
    let g = l.group(195, 26, w, h);
    for (i, word) in [Word::Goods, Word::People].into_iter().enumerate() {
        let at = rect(i as i32 * w / 2, 0, w / 2 - 2, h);
        let act = Act::All(vec![Act::Sub(i), Act::Pick(0), Act::Count(1)]);
        g.add(words(at, Grey, cx.own(word), Font::Medium, act).on_if(people == (i == 1)));
    }
    let items: Vec<(Kept, u32)> =
        t.items.into_iter().filter(|(k, n)| *n > 0 && matches!(k, Kept::Good(_)) != people).collect();
    let rows = items.iter().map(|(k, n)| vec![kept(cx, *k).1, n.to_string()]).collect();
    let list = Kind::List { head: Vec::new(), widths: vec![w - 64], rows };
    let list_h = small.map_or(130, |s| (s.1 - 120).max(60));
    l.group(195, 56, w, list_h).add(Item::new(rect(0, 0, w, list_h), list));
    let chosen = items.get(state.pick.unwrap_or(0).min(items.len().saturating_sub(1)));
    let g = l.group(195, 192, w, 32);
    if let Some(&(item, most)) = chosen {
        let (show, name) = kept(cx, item);
        let most = most.min(i32::MAX as u32) as i32;
        let count = state.count.clamp(1, most);
        g.add(pic(rect(0, 3, 26, 26), Pic::Map(map::ICON_BACKGROUND as u16)));
        g.add(pic(rect(0, 3, 26, 26), show).tip(name));
        g.add(icon(rect(32, 1, 28, 30), Grey, io::LESS, cx.t(270), Act::Count((count - 1).max(1))));
        g.add(text(rect(60, 1, w - 90, 30), format!("{count}/{most}"), Font::Medium).center());
        g.add(icon(rect(w - 30, 1, 28, 30), Grey, io::MORE, cx.t(269), Act::Count((count + 1).min(most))));
        let act = Act::All(vec![Act::Close, game(Action::Trade { to: at, item, count: count as u32 })]);
        l.foot(195, 227, w, 24).add(words(rect(0, 0, w, 24), LightGreen, cx.own(Word::Send), Font::Medium, act));
    } else {
        g.add(text(rect(0, 0, w, 32), "-", Font::Medium).center());
    }
    l
}

pub fn economy(cx: &Ctx) -> Layout {
    let Some(e) = cx.game.economy() else {
        return Layout::new(cx.own(Word::Economy), (226, 100), WINDOW);
    };
    let height = if cx.is_small() { 24 } else { 26 };
    let columns = 1 + e.teams.len() as i32;
    let cell = if cx.is_small() { 48 } else { 63 };
    let w = height + columns * cell;
    let rows = e.goods.len() as i32;
    let mut l = Layout::new(cx.own(Word::Economy), ((w + 22).max(240), 24 + 28 + rows * height + 42), WINDOW);
    let g = l.group(11, 24, w, 28 + rows * height);
    let place = |column: i32, y: i32, h: i32| rect(height + column * cell, y, cell - 1, h);
    g.add(text(place(0, 0, 24), cx.own(Word::Mine), Font::Medium).center().ink(ink(GREEN)));
    for (i, team) in e.teams.iter().enumerate() {
        let at = place(i as i32 + 1, 0, 24);
        // One stripe for everybody in the team.
        let n = team.colors.len().max(1) as i32;
        for (k, c) in team.colors.iter().enumerate() {
            let k = k as i32;
            let (top, bottom) = (at.h * k / n, at.h * (k + 1) / n);
            g.add(fill(rect(at.x, at.y + top, at.w, bottom - top), [c[0], c[1], c[2], 255]));
        }
    }
    for (row, good) in e.goods.iter().enumerate() {
        let y = 27 + row as i32 * height;
        g.add(pic(rect(0, y, height, height), Pic::Map(map::ICON_BACKGROUND as u16)));
        g.add(pic(rect(0, y, height, height), cx.good(*good)).tip(cx.texts().good(*good)));
        let mut number = |column: usize, line: String, color| {
            let at = place(column as i32, y, height - 1);
            g.add(Item::new(at, Kind::Field { color: Grey, raised: false }));
            g.add(text(at, line, Font::Medium).center().ink(ink(color)));
        };
        number(0, e.own.get(row).copied().unwrap_or(0).to_string(), GREEN);
        for (i, team) in e.teams.iter().enumerate() {
            let line = team.amounts.as_ref().map_or("???".into(), |a| a.get(row).copied().unwrap_or(0).to_string());
            let color = match i {
                _ if team.leads.get(row) == Some(&true) => [255; 3],
                0 => YELLOW,
                _ => RED,
            };
            number(i + 1, line, color);
        }
    }
    let y = l.size.1 - 42;
    let help = Act::Open(crate::window::Window::Help(crate::window::Topic::Economy));
    l.foot(11, y, 30, 30).add(icon(rect(0, 0, 30, 30), Grey, io::HELP, cx.t(554), help));
    if let Some(left) = e.left {
        let line = format!("{} {}", cx.own(Word::TimeLeft), clock(left));
        l.foot(46, y, 180, 30).add(text(rect(0, 0, 180, 30), line, Font::Medium).ink(ink(ORANGE)));
    }
    l
}

pub fn thoughts(cx: &Ctx, state: &State) -> Layout {
    let all = cx.game.thoughts();
    let (w, h) = cx.small.map_or((300, 260), |s| (s.0 - 20, s.1 - 90));
    let mut l = Layout::new(cx.own(Word::Thoughts), (w + 20, h + 80), WINDOW);
    let tab = state.tab.min(all.len().saturating_sub(1));
    let Some(chosen) = all.get(tab) else {
        l.group(10, 24, w, 40).add(text(rect(0, 0, w, 40), cx.own(Word::NoThoughts), Font::Medium).center().wrap());
        return l;
    };
    let room = w - 8 - crate::item::SCROLL_BAR;
    let lines = chosen.lines.iter().flat_map(|t| cx.look.wrap(Font::Medium, t, room)).collect();
    let g = l.group(10, 24, w, h);
    g.add(Item::new(rect(0, 0, w, h), Kind::Page { lines, font: Font::Medium, ink: ink(YELLOW), even: None }));
    let n = all.len() as i32;
    let y = l.size.1 - 46;
    let g = l.foot(10, y, w, 32);
    for (i, t) in all.iter().enumerate() {
        let at = rect(i as i32 * w / n, 0, w / n - 2, 32);
        let show = Show::Text(cx.look.shorten(cx.fine(), &t.name, at.w - 6), cx.fine());
        g.add(button(at, if i == tab { Green } else { Grey }, show, &t.name, Act::Tab(i)));
    }
    l
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hidden_buildings_keep_their_place() {
        let [well, temple, mill, farm] = [Building::Well, Building::Temple, Building::Mill, Building::Farm];
        let old = BuildOrder { custom: true, order: vec![well, temple, mill, farm], usual: Vec::new() };
        assert_eq!(whole_order(&[farm, well, mill], &old), [farm, temple, well, mill]);
        assert_eq!(whole_order(&[well, temple, mill, farm], &old), old.order);
    }
}
