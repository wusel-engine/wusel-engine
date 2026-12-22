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

/// What is on the first and on the second page.
pub fn page_items(people: bool) -> Vec<Kept> {
    if people {
        let mut all: Vec<Kept> = JOBS.into_iter().map(Kept::Job).collect();
        // The donkeys are before the soldiers.
        all.insert(24, Kept::Donkey);
        all
    } else {
        GOODS.into_iter().map(Kept::Good).collect()
    }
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
    order: impl Fn(Kept) -> StoreOrder,
    act: impl Fn(Kept) -> Act,
) {
    let small = cx.is_small();
    let (mut row, mut col) = (0, 0);
    let mut group = Group::default();
    let per_row = cx.small.map_or(0, |s| (s.0 - 20) / 42);
    for (i, k) in items.iter().enumerate() {
        let (x, y) = if small {
            (i as i32 % per_row * 42, i as i32 / per_row * 46)
        } else {
            if col == 4 + row % 2 {
                (row, col) = (row + 1, 0);
            }
            col += 1;
            (if row % 2 == 0 { 27 } else { 13 } + (col - 1) * 28, 21 + row * 42)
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
        group.add(pic(at, show));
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
        let room = if small { rect(cell.x, below.y, cell.w - 2, 13) } else { rect(at.x - 2, below.y, 28, 13) };
        group.add(text(room, count, Font::Medium).right().ink(ink(color)));
        group.at = group.at.around(rect(x, y, cell.w.max(26), if small { 43 } else { 39 }));
    }
    // The rows begin at the group's own corner.
    let (dx, dy) = (group.at.x, group.at.y);
    group.items.iter_mut().for_each(|i| i.at = i.at.moved(-dx, -dy));
    l.groups.push(group);
}

pub fn stock(cx: &Ctx, state: &State) -> Layout {
    let mut l = Layout::new(cx.t(148), (167, 376), Pic::Io(5));
    let items = page_items(state.tab % 2 == 1);
    cells(&mut l, cx, &items, &cx.game.stock(), |_| StoreOrder::default(), |_| Act::Nothing);
    let y = 376 - 47;
    l.foot(16, y, 32, 32).add(help(cx, 0, 0, 32, 32, Topic::Number(1010)));
    let next = Act::Tab((state.tab + 1) % 2);
    l.foot(52, y, 66, 32).add(icon(rect(0, 0, 66, 32), Grey, io::NEXT_PAGE, cx.t(502), next));
    l
}

const BUILDINGS: [Building; 31] = [
    Building::Barracks,
    Building::Guardhouse,
    Building::Watchtower,
    Building::Fortress,
    Building::GraniteMine,
    Building::CoalMine,
    Building::IronMine,
    Building::GoldMine,
    Building::LookoutTower,
    Building::Catapult,
    Building::Woodcutter,
    Building::Fishery,
    Building::Quarry,
    Building::Forester,
    Building::Slaughterhouse,
    Building::Hunter,
    Building::Brewery,
    Building::Armory,
    Building::Metalworks,
    Building::IronSmelter,
    Building::PigFarm,
    Building::Storehouse,
    Building::Mill,
    Building::Bakery,
    Building::Sawmill,
    Building::Mint,
    Building::Well,
    Building::Shipyard,
    Building::Farm,
    Building::DonkeyBreeding,
    Building::Harbor,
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
    let mut l = Layout::new(cx.t(142), (190, 472), WINDOW);
    let nation = cx.game.nation();
    let small = cx.is_small();
    let (cols, w, h) = if small { (cx.small.map_or(1, |s| (s.0 - 20) / 50), 50, 48) } else { (4, 40, 48) };
    let g = l.group(10, 24, 0, 0);
    for (i, b) in BUILDINGS.into_iter().enumerate() {
        let (x, y) = (i as i32 % cols * w, i as i32 / cols * h);
        let (built, sites) = cx.game.buildings(b);
        let at = rect(x + (w - 32) / 2, y, 32, 32);
        let act = find(cx, b);
        let mut i = button(at, Grey, Show::Pic(Pic::Icon(nation, b)), cx.texts().building(b), act);
        i.kind = match i.act {
            Act::Nothing => Kind::Pic { pic: Pic::Icon(nation, b), tint: [255; 3] },
            _ => Kind::Button { face: Face::Hidden, show: Show::Pic(Pic::Icon(nation, b)), on: false },
        };
        g.add(i);
        g.add(text(rect(x, y + 33, w, 12), format!("{built}/{sites}"), Font::Medium).center());
        g.at.w = g.at.w.max(x + w);
        g.at.h = y + h;
    }
    l.foot(146, 420, 30, 32).add(help(cx, 0, 0, 30, 32, Topic::Number(1008)));
    l
}

const PRODUCERS: [[Option<Building>; 2]; 12] = [
    [Some(Building::Woodcutter), Some(Building::Slaughterhouse)],
    [Some(Building::Forester), Some(Building::Metalworks)],
    [Some(Building::Quarry), Some(Building::Armory)],
    [Some(Building::Fishery), Some(Building::IronSmelter)],
    [Some(Building::Hunter), Some(Building::Mint)],
    [Some(Building::Sawmill), Some(Building::Brewery)],
    [Some(Building::Mill), Some(Building::Shipyard)],
    [Some(Building::Bakery), Some(Building::GoldMine)],
    [Some(Building::Well), Some(Building::IronMine)],
    [Some(Building::Farm), Some(Building::CoalMine)],
    [Some(Building::PigFarm), Some(Building::GraniteMine)],
    [Some(Building::DonkeyBreeding), None],
];

pub fn productivity(cx: &Ctx) -> Layout {
    let mut l = Layout::new(cx.t(147), (400, 466), WINDOW);
    let nation = cx.game.nation();
    let small = cx.is_small();
    for (row, pair) in PRODUCERS.iter().enumerate() {
        for (col, b) in pair.iter().enumerate() {
            let Some(b) = *b else { continue };
            let w = if small { 220 } else { 151 };
            let g = l.group(34 + 175 * col as i32, 23 + 35 * row as i32, w, 32);
            let tip = cx.texts().building(b);
            let value = cx.game.productivity(b);
            let act = find(cx, b);
            let show = if value.is_some() { Pic::Icon(nation, b) } else { Pic::Io(188) };
            let at = rect(0, 0, 32, 32);
            g.add(if act == Act::Nothing {
                pic(at, show).tip(tip)
            } else {
                button(at, Grey, Show::Pic(show), tip, act).face(Face::Hidden)
            });
            if let Some(percent) = value {
                let at = if small { rect(38, 6, w - 38, 21) } else { rect(51, 7, 100, 18) };
                g.add(Item::new(at, Kind::Bar { percent, number: cx.opt.percentages }).tip(tip));
            } else if small {
                g.add(text(rect(38, 6, w - 38, 21), tip, Font::Medium));
            }
        }
    }
    l
}
