// Copyright (C) 2005 - 2026 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Lists of what the country has: goods, people, buildings.

use crate::{
    game::{Action, Building, Good, Job, Kept, Stock, StoreOrder},
    geom::rect,
    item::{Act, Face, Item, Kind, Show, State, button, icon, pic, text},
    layout::{Group, Layout, WINDOW},
    look::{Font, Pic},
    paint::{RED, YELLOW, ink},
    window::{Ctx, Topic, help},
    windows::node::exists,
};
use wusel_formats_s2::content::{
    io::{self, ButtonColor::Grey},
    map,
};

pub const GOODS: [Good; 31] = [
    Good::Wood,
    Good::Boards,
    Good::Stones,
    Good::Ham,
    Good::Grain,
    Good::Flour,
    Good::Fish,
    Good::Meat,
    Good::Bread,
    Good::Water,
    Good::Beer,
    Good::Coal,
    Good::IronOre,
    Good::Gold,
    Good::Iron,
    Good::Coins,
    Good::Tongs,
    Good::Axe,
    Good::Saw,
    Good::PickAxe,
    Good::Hammer,
    Good::Shovel,
    Good::Crucible,
    Good::RodAndLine,
    Good::Scythe,
    Good::Cleaver,
    Good::RollingPin,
    Good::Bow,
    Good::Sword,
    Good::ShieldRomans,
    Good::Boat,
];

const JOBS: [Job; 29] = [
    Job::Helper,
    Job::Builder,
    Job::Planer,
    Job::Woodcutter,
    Job::Forester,
    Job::Stonemason,
    Job::Fisher,
    Job::Hunter,
    Job::Carpenter,
    Job::Farmer,
    Job::PigBreeder,
    Job::DonkeyBreeder,
    Job::Miller,
    Job::Baker,
    Job::Butcher,
    Job::Brewer,
    Job::Miner,
    Job::IronFounder,
    Job::Armorer,
    Job::Minter,
    Job::Metalworker,
    Job::Shipwright,
    Job::Geologist,
    Job::Scout,
    Job::Private,
    Job::PrivateFirstClass,
    Job::Sergeant,
    Job::Officer,
    Job::General,
];

/// What is on the first and on the second page. The addons' are last.
pub fn page_items(cx: &Ctx, people: bool) -> Vec<Kept> {
    if let Some(own) = cx.game.kinds() {
        return if people { own.people.clone() } else { own.goods.iter().copied().map(Kept::Good).collect() };
    }
    let rules = cx.game.rules();
    if people {
        let mut all: Vec<Kept> = JOBS.into_iter().map(Kept::Job).collect();
        // The donkeys are before the soldiers.
        all.insert(24, Kept::Donkey);
        let there = |j: &Job| match *j {
            Job::CharBurner => rules.charburner,
            Job::Winegrower | Job::Vintner | Job::TempleServant => rules.wine,
            _ => rules.leather,
        };
        all.extend(Job::EXTRA.into_iter().filter(there).map(Kept::Job));
        all
    } else {
        let there = |g: &Good| if matches!(*g, Good::Grapes | Good::Wine) { rules.wine } else { rules.leather };
        GOODS.into_iter().chain(Good::EXTRA.into_iter().filter(there)).map(Kept::Good).collect()
    }
}

/// How much wider the original's windows have to be for the pages: they have room for rows of
/// four and five things in turn, seven rows of them.
pub fn wider(cx: &Ctx) -> i32 {
    let most = [false, true].map(|people| page_items(cx, people).len()).into_iter().max().unwrap_or(0);
    28 * most.saturating_sub(31).div_ceil(7) as i32
}

pub fn kept(cx: &Ctx, k: Kept) -> (Pic, String) {
    match k {
        Kept::Good(g) => (cx.good(g), cx.texts().good(g).to_string()),
        Kept::Job(j) => (Pic::job(j), cx.texts().job(j).to_string()),
        Kept::Donkey => (Pic::Map(2329), cx.texts().donkey().to_string()),
    }
}

/// The counted pictures of a store or of the whole country, in rows of four
/// and five. `act`: what pressing one does; nothing in the country's list.
pub fn cells(
    l: &mut Layout,
    cx: &Ctx,
    items: &[Kept],
    stock: &Stock,
    font: Font,
    order: impl Fn(Kept) -> StoreOrder,
    act: impl Fn(Kept) -> Act,
) {
    let small = cx.is_small();
    let (mut row, mut col) = (0, 0);
    let mut group = Group::default();
    let per_row = cx.small.map_or(0, |s| (s.0 - 20) / 42);
    // Every row of a small view is a group of its own: what is too much for one page, as the
    // many goods of other games are, goes on to the next.
    let full = 42 * per_row.min(items.len() as i32) - 2;
    let row_of = 4 + wider(cx) / 28;
    for (i, k) in items.iter().enumerate() {
        let (x, y) = if small {
            if i > 0 && i as i32 % per_row == 0 {
                l.groups.push(std::mem::take(&mut group));
            }
            (i as i32 % per_row * 42, 0)
        } else {
            if col == row_of + row % 2 {
                (row, col) = (row + 1, 0);
            }
            col += 1;
            (if row % 2 == 0 { 27 } else { 13 } + (col - 1) * 28, 21 + row * 40)
        };
        let n = stock.count(*k);
        let (show, tip) = kept(cx, *k);
        let at = rect(x + if small { 6 } else { 0 }, y, 26, 26);
        let cell = if small { rect(x, y, 40, 28) } else { at };
        let act = act(*k);
        if act == Act::Nothing {
            group.add(pic(at, Pic::Map(map::ICON_BACKGROUND as u16)).tip(tip));
        } else {
            let back = Show::Pic(Pic::Map(map::ICON_BACKGROUND as u16));
            group.add(button(cell, Grey, back, &tip, act).face(Face::Flat(Grey)));
        }
        group.add(pic(at.moved(0, if small { 0 } else { 1 }), show));
        let o = order(*k);
        if o.stop {
            group.add(pic(rect(at.x, at.y, 26, 18), Pic::Io(222)));
        }
        if o.take_out {
            group.add(pic(rect(at.x, at.y + 10, 26, 26), Pic::Io(221)));
        } else if o.collect {
            group.add(pic(rect(at.x, at.y + 10, 26, 26), Pic::Io(33)));
        }
        let below = rect(cell.x, y + if small { 30 } else { 26 }, cell.w, 13);
        if small {
            group.add(Item::new(below, Kind::Fill { color: [0, 0, 0, 160] }));
        } else {
            group.add(pic(below, Pic::Map(map::COUNT_BACKGROUND as u16)));
        }
        let color = if n == 0 { RED } else { YELLOW };
        let count = if n < 10_000 { n.to_string() } else { format!("{}k", n / 1000) };
        let room = if small { rect(cell.x, below.y, cell.w - 2, 13) } else { rect(at.x - 3, below.y, 28, 13) };
        group.add(text(room, count, if small { Font::Medium } else { font }).right().ink(ink(color)));
        let all = if small { rect(0, 0, full, 43) } else { rect(x, y, cell.w.max(26), 39) };
        group.at = group.at.around(all);
    }
    // The rows begin at the group's own corner.
    let (dx, dy) = (group.at.x, group.at.y);
    group.items.iter_mut().for_each(|i| i.at = i.at.moved(-dx, -dy));
    l.groups.push(group);
}

pub fn stock(cx: &Ctx, state: &State) -> Layout {
    let mut l = Layout::new(cx.t(148), (167, 370), WINDOW);
    let items = page_items(cx, state.tab % 2 == 1);
    l.size.0 += wider(cx);
    l.names_at = Some(311);
    cells(&mut l, cx, &items, &cx.game.stock(), Font::Small, |_| StoreOrder::default(), |_| Act::Nothing);
    let y = 323;
    l.foot(16, y, 30, 32).add(help(cx, 0, 0, 30, 32, Topic::Number(1010)));
    let next = Act::Tab((state.tab + 1) % 2);
    l.foot(50, y, 64, 32).add(icon(rect(0, 0, 64, 32), Grey, io::NEXT_PAGE, cx.t(502), next));
    l
}

/// Row by row; the last one begins with the help button.
const BUILDINGS: [Building; 31] = [
    Building::Well,
    Building::IronSmelter,
    Building::GraniteMine,
    Building::Fortress,
    Building::Hunter,
    Building::DonkeyBreeding,
    Building::CoalMine,
    Building::Catapult,
    Building::Fishery,
    Building::Brewery,
    Building::IronMine,
    Building::Watchtower,
    Building::Sawmill,
    Building::PigFarm,
    Building::GoldMine,
    Building::Guardhouse,
    Building::Quarry,
    Building::Slaughterhouse,
    Building::Shipyard,
    Building::Barracks,
    Building::Forester,
    Building::Farm,
    Building::Mint,
    Building::LookoutTower,
    Building::Woodcutter,
    Building::Mill,
    Building::Armory,
    Building::Harbor,
    Building::Bakery,
    Building::Metalworks,
    Building::Storehouse,
];

/// The first building of a kind on the map.
fn find(cx: &Ctx, b: Building) -> Act {
    if !cx.opt.find_buildings {
        return Act::Nothing;
    }
    match cx.game.first_house(b) {
        Some(at) => Act::Game(Action::GoTo(at)),
        None => Act::Nothing,
    }
}

pub fn buildings(cx: &Ctx) -> Layout {
    let own = cx.game.kinds().map(|k| k.buildings.as_slice());
    let extra: Vec<Building> = Building::EXTRA.into_iter().filter(|b| exists(cx, *b)).collect();
    // The last row of the original has one place left.
    let more = 39 * extra.len().div_ceil(4) as i32;
    // (seven rows, and the help button below them)
    let wide = own.map_or(4, |all| all.len().div_ceil(7).max(4)) as i32;
    let mut l = Layout::new(cx.t(142), (187 + 40 * (wide - 4), 370 + more), WINDOW);
    l.names_at = Some(342 + more);
    let nation = cx.game.nation();
    let small = cx.is_small();
    let (cols, w, h) = if small { (cx.small.map_or(1, |s| (s.0 - 20) / 50), 50, 48) } else { (wide, 40, 39) };
    // In a small view the addons' are on a page of their own, elsewhere in the first rows.
    let gap = (4 - extra.len() % 4) % 4;
    let first = if small { 0 } else { extra.len() + gap };
    let place = |i: usize| if small || own.is_some() || i < 28 { first + i } else { first + i + 1 };
    // (the help button is where the last row begins)
    let all = own.unwrap_or(&BUILDINGS).iter().enumerate().map(|(i, b)| (place(i), *b)).collect();
    let pages: [Vec<(usize, Building)>; 2] = [all, extra.into_iter().enumerate().collect()];
    for (n, page) in pages.into_iter().enumerate().filter(|(_, p)| !p.is_empty()) {
        // (every row of a small view is a group: what is too much for one page goes on to the next)
        let full = if small { cols.min(page.len() as i32) * w } else { 0 };
        let mut g = l.group(14, 21, full, 0);
        g.page = small && n > 0;
        for (i, b) in page {
            let i = i as i32;
            if small && i > 0 && i % cols == 0 {
                g = l.group(14, 21, full, 0);
            }
            let (x, y) = (i % cols * w, if small { 0 } else { i / cols * h });
            let (built, sites) = cx.game.buildings(b);
            let at = rect(x + (w - 32) / 2, if small { y } else { y - 1 }, 32, 32);
            let act = find(cx, b);
            let mut i = button(at, Grey, Show::Pic(Pic::Icon(nation, b)), cx.texts().building(b), act);
            i.kind = match i.act {
                Act::Nothing => Kind::Pic { pic: Pic::Icon(nation, b), tint: [255; 3] },
                _ => Kind::Button { face: Face::Hidden, show: Show::Pic(Pic::Icon(nation, b)), on: false },
            };
            g.add(i);
            let (y, font) = if small { (y + 33, Font::Medium) } else { (y + 30, Font::Small) };
            g.add(text(rect(x, y, w, 12), format!("{built}/{sites}"), font).center());
            g.at.w = g.at.w.max(x + w);
            g.at.h = g.at.h.max(y + 12);
        }
    }
    l.foot(18, 302 + more, 30, 32).add(help(cx, 0, 0, 30, 32, Topic::Number(1008)));
    l
}

const PRODUCERS: [[Building; 2]; 10] = [
    [Building::Woodcutter, Building::Slaughterhouse],
    [Building::Quarry, Building::Metalworks],
    [Building::Fishery, Building::Armory],
    [Building::Hunter, Building::Mint],
    [Building::Sawmill, Building::Brewery],
    [Building::Mill, Building::Shipyard],
    [Building::Bakery, Building::GoldMine],
    [Building::Well, Building::IronMine],
    [Building::Farm, Building::CoalMine],
    [Building::PigFarm, Building::GraniteMine],
];

pub fn productivity(cx: &Ctx) -> Layout {
    let extra: Vec<Building> = Building::EXTRA.into_iter().filter(|b| exists(cx, *b)).collect();
    let rows: Vec<Vec<Building>> = match cx.game.kinds().map(|k| k.producers.as_slice()) {
        Some(own) => (0..own.len().min(10)).map(|row| own[row..].iter().step_by(10).copied().collect()).collect(),
        // (the addons' are a third column)
        None => (PRODUCERS.iter().enumerate())
            .map(|(row, pair)| pair.iter().chain(extra.get(row)).copied().collect())
            .collect(),
    };
    let more = 110 * (rows.first().map_or(0, Vec::len) as i32 - 2).max(0);
    let mut l = Layout::new(cx.t(147), (246 + more, 376), WINDOW);
    l.names_at = Some(348);
    let nation = cx.game.nation();
    let small = cx.is_small();
    for (row, all) in rows.iter().enumerate() {
        for (col, b) in all.iter().enumerate() {
            let w = if small { 220 } else { 104 };
            let g = l.group(14 + 110 * col as i32, 18 + 32 * row as i32, w, 32);
            let tip = cx.texts().building(*b);
            let act = find(cx, *b);
            let show = Pic::Icon(nation, *b);
            // (the middle of the picture is where the original has it)
            let at = rect(0, 2, 32, 28);
            g.add(if act == Act::Nothing {
                pic(at, show).tip(tip)
            } else {
                button(at, Grey, Show::Pic(show), tip, act).face(Face::Hidden)
            });
            // nothing for those that do not stand yet
            let percent = cx.game.productivity(*b).unwrap_or(0);
            let at = if small { rect(38, 6, w - 38, 21) } else { rect(34, 12, 70, 13) };
            g.add(Item::new(at, Kind::Bar { percent, number: cx.opt.percentages }).tip(tip));
        }
    }
    l
}
