// Ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
// Copyright (c) 2015 - 2018
// The original is under the MIT License, see NOTICE.md.

//! Pages about goods: stock, tools and weapons, distribution, transport and
//! production over time.

use super::{CHOSEN, Ctx, Page};
use crate::{
    game::{Action, Good, Id, Setting},
    geom::rect,
    item::{Act, Button, Item, Kind, button, text, title},
    kinds::{GOODS, House, SHARED, TOOLS, WEAPONS, is_made_by, select_text},
    layout::Sheet,
    look::Font,
    words::Word,
};
use wusel_formats_s3::contents::Building;

/// The text for all building sites together.
const BUILDING_SITE: u16 = 0;

pub fn stock(cx: &Ctx) -> Sheet {
    let mut s = Sheet::new(cx.t(254));
    let chosen = cx.state.good(Page::Stock).unwrap_or(GOODS[0]);
    for (r, row) in GOODS.chunks(6).enumerate() {
        let g = s.group(7, 39 + 36 * r as i32, 144, 36);
        for (i, &good) in row.iter().enumerate() {
            let at = rect(24 * i as i32, 0, 24, 24);
            let there = cx.game.stock(good);
            // What nobody of the people makes or needs is dark and has no number.
            if !is_known(cx, good) {
                g.add(button(at, cx.good_pic(good), cx.good_tip(good), Act::Nothing).dark_if(true));
                continue;
            }
            // The number begins on the picture's edge, but below what can be pressed, with the
            // same middle.
            let (y, high) = if cx.options.standing || cx.game.target(None, good).is_some() { (24, 9) } else { (22, 13) };
            match cx.game.target(None, good) {
                // (how much of it was made is one press away)
                None if cx.options.standing => {
                    let history = Act::All(vec![Act::Show(Page::Output), Act::Good(good)]);
                    g.add(button(at, cx.good_pic(good), cx.good_tip(good), history).plain())
                }
                None => g.add(Item::new(at, Kind::Pic { pic: cx.good_pic(good) }).tip(cx.good_tip(good))),
                Some(target) => {
                    let target = cx.now(Setting::Target(None, good), target);
                    let b = button(at, cx.good_pic(good), &target_tip(cx, good, target), Act::Good(good));
                    let dot = if target == 0 { None } else { cx.dot(there >= target.into()) };
                    g.add(b.plain().mark_if(good == chosen, cx.gui(CHOSEN)).dot(dot))
                }
            };
            g.add(text(rect(at.x, y, 24, high), there.to_string()));
        }
    }
    target_row(cx, &mut s, 258, None, chosen);
    s
}

/// Whether the people makes or needs a good, or there is some of it.
fn is_known(cx: &Ctx, good: Good) -> bool {
    is_made_by(good, cx.game.people(), cx.game.guest()) || cx.game.stock(good) > 0
}

fn target_tip(cx: &Ctx, good: Good, target: u16) -> String {
    let name = cx.good_tip(good);
    match target {
        0 => name.to_string(),
        n if name.is_empty() => format!("{}: {n}", cx.word(Word::Target)),
        n => format!("{name} – {}: {n}", cx.word(Word::Target)),
    }
}

/// How much of a good shall lie in stock: a line that says it. Pressing it opens arrows to change
/// the number, and a button for no matter how much.
pub(super) fn target_row(cx: &Ctx, s: &mut Sheet, y: i32, building: Option<Id>, good: Good) {
    let Some(target) = cx.game.target(building, good) else { return };
    let setting = Setting::Target(building, good);
    let target = cx.now(setting, target);
    // (in some languages the words need two lines, and there is room below the goods)
    let high = if cx.state.targets || building.is_some() { 24 } else { 34 };
    let g = s.group(3, y, 154, high);
    let help = target_help(cx, building, good, target);
    if !cx.state.targets {
        let amount = if target == 0 { cx.word(Word::AnyAmount).to_string() } else { target.to_string() };
        let line = Button { label: format!("{}: {amount}", cx.word(Word::KeepInStock)), plain: true, ..Button::default() };
        g.add(Item::new(rect(0, 2, 154, high - 4), Kind::Button(line)).tip(help).act(Act::Targets));
        return;
    }
    g.add(button(rect(0, 0, 24, 24), cx.good_pic(good), &help, Act::Targets).plain());
    let number = if target == 0 { "–".to_string() } else { target.to_string() };
    g.add(text(rect(40, 4, 40, 16), number).number(setting, target).tip(&help));
    cx.arrows(&mut g.items, (92, 0), &help, setting, target, 1);
    if !cx.small {
        g.add(cx.set(rect(126, 0, 24, 24), 192, 0, setting, target, 0).tip(cx.word(Word::NoTarget)));
    }
}

/// "Plank: 12 free. Keep in stock: any amount", and what that means.
fn target_help(cx: &Ctx, building: Option<Id>, good: Good, target: u16) -> String {
    let free = match cx.game.stock(good) {
        _ if building.is_some() => String::new(),
        0 => format!("{}: {}. ", cx.good_name(good), cx.word(Word::NoneFree)),
        n => format!("{}: {n} {}. ", cx.good_name(good), cx.word(Word::AreFree)),
    };
    let (amount, why) = match target {
        0 => (cx.word(Word::AnyAmount).to_string(), cx.word(Word::NoTarget)),
        n => (n.to_string(), cx.word(Word::TargetHelp)),
    };
    format!("{free}{}: {amount}. {why}", cx.word(Word::KeepInStock))
}

/// Tools and weapons: how many are wanted at once, and how often each is made
/// otherwise.
pub fn tools(cx: &Ctx) -> Sheet {
    let mut s = Sheet::new(cx.t(235));
    let row = |s: &mut Sheet, y: i32, good: Good| {
        let g = s.group(7, y, if cx.small { 180 } else { 144 }, 24);
        let (ordered, share) = cx.game.production(good);
        let ordered = cx.now(Setting::Ordered(good), ordered as u16);
        let share = cx.now(Setting::Production(good), share as u16);
        g.add(Item::new(rect(0, 0, 24, 24), Kind::Pic { pic: cx.good_pic(good) }).tip(cx.good_tip(good)));
        g.add(text(rect(23, 5, 24, 16), ordered.to_string()).number(Setting::Ordered(good), ordered));
        cx.arrows(&mut g.items, (48, 0), cx.good_tip(good), Setting::Ordered(good), ordered, 1);
        let bar = Kind::Bar { value: share as u8, setting: Setting::Production(good) };
        let at = rect(if cx.small { 106 } else { 72 }, 4, 72, 16);
        g.add(Item::new(at, bar).tip(cx.good_tip(good)));
    };
    for (i, good) in TOOLS.into_iter().enumerate() {
        row(&mut s, 23 + 24 * i as i32, good);
    }
    s.group(0, 191, 157, 20).add(title(rect(0, 0, 157, 20), cx.t(236)));
    for (i, good) in WEAPONS.into_iter().enumerate() {
        row(&mut s, 215 + 24 * i as i32, good);
    }
    s
}

/// Which buildings get how much of a good.
pub fn shares(cx: &Ctx) -> Sheet {
    let mut s = Sheet::new(cx.t(249));
    let goods: Vec<Good> = SHARED.into_iter().filter(|g| !cx.game.shares(*g).is_empty()).collect();
    let chosen = cx.state.good(Page::Shares).filter(|g| goods.contains(g));
    let count = goods.len().max(1) as i32;
    let step = (254 / count).min(28);
    let place = |i: i32| if cx.small { rect(28 * (i % 6), 28 * (i / 6), 24, 24) } else { rect(0, step * i, 24, 24) };
    let g = s.group(6, 31, if cx.small { 164 } else { 24 }, if cx.small { (count + 5) / 6 * 28 } else { 255 });
    for (i, &good) in goods.iter().enumerate() {
        let tip = select_text(good).map_or("", |n| cx.t(n));
        let b = button(place(i as i32), cx.good_pic(good), tip, Act::Good(good));
        g.add(b.mark_if(Some(good) == chosen, cx.gui(CHOSEN)));
    }
    let Some(good) = chosen else { return s };
    let now = |(house, share): (_, u8)| (house, cx.now(Setting::Share(good, house), share as u16) as u32);
    let shares: Vec<_> = cx.game.shares(good).into_iter().map(now).collect();
    let sum = shares.iter().map(|s| s.1).sum::<u32>().max(1);
    let step = (254 / shares.len().max(1) as i32).min(44);
    for (i, &(house, share)) in shares.iter().enumerate() {
        let g = s.group(38, 31 + step * i as i32, 121, 38);
        g.column = i == 0;
        // (the rules have the share of all building sites there)
        let for_sites = house == House(Building::LookoutTower);
        let name = if for_sites { cx.t(BUILDING_SITE) } else { cx.house_name(house, cx.game.people(), cx.game.guest()) };
        g.add(text(rect(0, 0, 121, 17), name).left());
        g.add(text(rect(3, 20, 37, 16), format!("{}%", (share * 100 + sum / 2) / sum)).left());
        let setting = Setting::Share(good, house);
        g.add(Item::new(rect(41, 20, 72, 16), Kind::Bar { value: share as u8, setting }).tip(name));
    }
    s
}

/// Which goods the carriers take first: a chain of goods, winding down the
/// page. A dot tells whether stores take the good.
pub fn transport(cx: &Ctx) -> Sheet {
    const COLUMNS: usize = 6;
    let mut s = Sheet::new(cx.t(237));
    let goods = match &cx.state.order {
        Some((order, _)) => order.clone(),
        None => cx.game.transport(),
    };
    // Those of other peoples keep their places among the others, but are not shown.
    let shown: Vec<Good> = goods.iter().copied().filter(|g| is_known(cx, *g)).collect();
    let at = cx.state.good(Page::Transport).and_then(|g| shown.iter().position(|o| *o == g));
    let rows = shown.len().div_ceil(COLUMNS).max(1) as i32;
    let high = (222 / rows).min(44);
    for (r, row) in shown.chunks(COLUMNS).enumerate() {
        let g = s.group(7, 23 + high * r as i32, 144, high);
        for (i, &good) in row.iter().enumerate() {
            let column = if r % 2 == 0 { i } else { COLUMNS - 1 - i } as i32;
            let y = i as i32 * (high - 24) / (COLUMNS as i32 - 1);
            let act = Act::Good(good);
            let b = button(rect(24 * column, y, 24, 24), cx.good_pic(good), cx.good_tip(good), act);
            let chosen = Some(r * COLUMNS + i) == at;
            g.add(b.mark_if(chosen, cx.gui(CHOSEN)).dot(cx.dot(cx.game.is_stored(good))));
        }
    }
    let g = s.group(3, 255, 152, 24);
    // As in the original the buttons are bright whether they change anything or not.
    let chosen = at.map(|at| (at, shown[at]));
    for (x, pic, tip, on) in [(0, 213, 97, true), (24, 216, 98, false)] {
        let act = chosen.map_or(Act::Nothing, |(_, good)| Act::Game(Action::SetStored { store: None, good, on }));
        g.add(button(rect(x, 0, 24, 24), cx.gui(pic), cx.t(tip), act));
    }
    let last = shown.len().saturating_sub(1);
    for (i, (pic, tip)) in [(219, 99), (225, 100), (228, 101), (222, 102)].into_iter().enumerate() {
        let order = |(at, good): (usize, Good)| {
            let to = [0, at.saturating_sub(1), (at + 1).min(last), last][i];
            Act::Order(moved(&goods, good, shown[to], to > at))
        };
        let act = chosen.map_or(Act::Nothing, order);
        g.add(button(rect(56 + 24 * i as i32, 0, 24, 24), cx.gui(pic), cx.t(tip), act));
    }
    s
}

/// The goods with one of them at the place of another, before or behind it.
fn moved(goods: &[Good], good: Good, to: Good, behind: bool) -> Vec<Good> {
    let mut order = goods.to_vec();
    if good != to {
        order.retain(|g| *g != good);
        let at = order.iter().position(|g| *g == to).map_or(order.len(), |i| i + behind as usize);
        order.insert(at, good);
    }
    order
}

/// How many of a good were made in the last hour.
pub fn output(cx: &Ctx) -> Sheet {
    let mut s = Sheet::new(cx.t(337));
    let chosen = cx.state.good(Page::Output);
    let numbers = if cx.options.statistics { cx.word(Word::MadeBefore) } else { "" };
    let chart = chosen.map(|good| Item::new(rect(0, 0, 133, 121), Kind::Chart { values: cx.game.produced(good) }).tip(numbers));
    s.group(13, 21, 133, 121).items.extend(chart);
    let g = s.group(7, 143, 144, 144);
    for (i, good) in GOODS.into_iter().enumerate() {
        let at = rect(24 * (i as i32 % 6), 24 * (i as i32 / 6), 24, 24);
        let b = button(at, cx.good_pic(good), cx.good_tip(good), Act::Good(good));
        g.add(b.mark_if(Some(good) == chosen, cx.gui(CHOSEN)).dark_if(!is_made_by(good, cx.game.people(), cx.game.guest())));
    }
    s
}

/// A good with a number below, in the middle of a row of `count`; for the
/// pages of buildings and ships.
pub(super) fn counted(cx: &Ctx, good: Good, amount: u32, x: i32) -> [Item; 2] {
    let pic = Item::new(rect(x, 0, 24, 24), Kind::Pic { pic: cx.good_pic(good) }).tip(cx.good_tip(good));
    [pic, text(rect(x - 3, 25, 30, 15), amount.to_string()).font(Font::Text)]
}
