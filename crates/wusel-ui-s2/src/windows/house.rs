// Copyright (C) 2005 - 2026 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! The windows of buildings and construction sites.

use crate::{
    game::{
        Action, Building, Garrison, Good, House, Inside, Job, Kept, Material, Point, Setting, Store, StoreCommand,
        StoreOrder, Work,
    },
    geom::rect,
    item::{Act, Item, Kind, Show, State, button, fill, icon, pic, text},
    layout::{Layout, WINDOW},
    look::{Font, Pic},
    paint::{RED, ink},
    window::{Ctx, Topic, Window, game, help},
    windows::stock::{cells, page_items},
    words::Word,
};
use wusel_formats_s2::content::{
    io::{
        self,
        ButtonColor::{Green, Grey, LightGreen, Red},
    },
    map,
};

/// Who works in a building and what comes out of it.
fn trade(b: Building) -> (Option<Job>, Option<Good>) {
    use Building::*;
    let (job, good) = match b {
        Woodcutter => (Job::Woodcutter, Some(Good::Wood)),
        Forester => (Job::Forester, None),
        Quarry => (Job::Stonemason, Some(Good::Stones)),
        Fishery => (Job::Fisher, Some(Good::Fish)),
        Hunter => (Job::Hunter, Some(Good::Meat)),
        Sawmill => (Job::Carpenter, Some(Good::Boards)),
        Farm => (Job::Farmer, Some(Good::Grain)),
        PigFarm => (Job::PigBreeder, Some(Good::Ham)),
        DonkeyBreeding => (Job::DonkeyBreeder, None),
        Slaughterhouse => (Job::Butcher, Some(Good::Meat)),
        Mill => (Job::Miller, Some(Good::Flour)),
        Bakery => (Job::Baker, Some(Good::Bread)),
        IronSmelter => (Job::IronFounder, Some(Good::Iron)),
        Metalworks => (Job::Metalworker, Some(Good::Tongs)),
        Armory => (Job::Armorer, Some(Good::Sword)),
        Mint => (Job::Minter, Some(Good::Coins)),
        Shipyard => (Job::Shipwright, Some(Good::Boat)),
        Brewery => (Job::Brewer, Some(Good::Beer)),
        Well => (Job::Helper, Some(Good::Water)),
        GoldMine => (Job::Miner, Some(Good::Gold)),
        IronMine => (Job::Miner, Some(Good::IronOre)),
        CoalMine => (Job::Miner, Some(Good::Coal)),
        GraniteMine => (Job::Miner, Some(Good::Stones)),
        LookoutTower => (Job::Scout, None),
        Catapult => (Job::Helper, None),
        _ => return (None, None),
    };
    (Some(job), good)
}

const SMALL_BUTTON_H: i32 = 32;

pub fn house(cx: &Ctx, at: Point, state: &State) -> Layout {
    let Some(h) = cx.game.house(at) else {
        // Burnt down or lost: the interface closes the window.
        return Layout::new("", (226, 194), WINDOW);
    };
    let name = cx.texts().building(h.kind);
    match &h.inside {
        Inside::Site { boards, stones } => site(cx, &h, name, [*boards, *stones]),
        Inside::Work(w) => work(cx, &h, name, w),
        Inside::Soldiers(g) => soldiers(cx, &h, name, g),
        Inside::Store(s) => store(cx, &h, name, s, state),
    }
}

/// Help, demolish and go to, the same in all smaller windows.
fn feet(l: &mut Layout, cx: &Ctx, h: &House) {
    let place = |w| rect(0, 0, w, SMALL_BUTTON_H);
    let demolish = Act::Open(Window::Demolish(h.at));
    l.foot(16, 147, 30, 32).add(help(cx, 0, 0, 30, 32, Topic::Building(h.kind)));
    l.foot(50, 147, 34, 32).add(icon(place(34), Grey, io::DEMOLISH, cx.t(503), demolish));
    let go = game(Action::GoTo(h.at));
    l.foot(179, 147, 30, 32).add(icon(place(30), Grey, io::GO_TO_PLACE, cx.t(460), go));
    if cx.opt.next_building && !matches!(h.inside, Inside::Site { .. }) {
        let next = cx.game.next_house(h.at).filter(|p| *p != h.at);
        let act = next.map_or(Act::Nothing, |p| {
            Act::All(vec![Act::Close, Act::Open(Window::House(p)), game(Action::GoTo(p))])
        });
        let tip = cx.own(Word::NextBuilding);
        l.foot(179, 115, 30, 32).add(icon(rect(0, 0, 30, 32), Grey, io::NEXT, tip, act).off_if(next.is_none()));
    }
}

/// The picture of the building behind everything.
fn portrait(l: &mut Layout, h: &House, x: i32, y: i32) {
    let g = l.decor(x, y, 0, 0);
    for pic in [Pic::HouseShadow(h.nation, h.kind), Pic::House(h.nation, h.kind)] {
        let tint = if matches!(pic, Pic::HouseShadow(..)) { [0; 3] } else { [255; 3] };
        g.add(Item::new(rect(0, 0, 0, 0), Kind::Anchored { pic, tint }));
    }
}

/// A picture on the grey square for goods and people.
fn framed(l: &mut Layout, x: i32, y: i32, p: Pic, tip: &str) {
    let g = l.group(x - 13, y - 13, 26, 26);
    g.add(pic(rect(0, 0, 26, 26), Pic::Map(map::ICON_BACKGROUND as u16)));
    g.add(pic(rect(0, 0, 26, 26), p).tip(tip));
}

/// Goods on black: `there` of `room` are bright.
#[allow(clippy::too_many_arguments)]
fn row(l: &mut Layout, p: Pic, tip: &str, x: i32, y: i32, step: i32, there: u8, room: u8, count: Option<String>) {
    let w = step * room as i32;
    let h = if count.is_some() { 36 } else { 24 };
    let g = l.group(x - w / 2, y, w, h);
    g.under = true;
    g.add(fill(rect(0, 0, w, 24), [0, 0, 0, 128]).tip(tip));
    for i in 0..room {
        let tint = if i < there { [255; 3] } else { [64; 3] };
        g.add(Item::new(rect(i as i32 * step, 0, step, 24), Kind::Pic { pic: p, tint }));
    }
    if let Some(count) = count {
        g.add(text(rect(0, 7, w, 11), count, Font::Medium).center());
        g.at.h = 24;
    }
}

fn site(cx: &Ctx, h: &House, name: &str, material: [Material; 2]) -> Layout {
    let mut l = Layout::new(name, (226, 194), WINDOW);
    portrait(&mut l, h, 113, 130);
    l.group(13, 42, 200, 13).add(text(rect(0, 0, 200, 13), cx.t(505), Font::Medium).center());
    let mut y = 60;
    for (m, good) in material.into_iter().zip([Good::Boards, Good::Stones]) {
        // The original does not tell what is there.
        if m.needed == 0 || !cx.opt.building_counts {
            continue;
        }
        let tip = cx.texts().good(good);
        let count = Some(format!("{}/{}", m.stored + m.used, m.needed));
        row(&mut l, cx.good(good), tip, 113, y, 24, m.stored + m.used, m.needed, count);
        // What is already built in has a hammer over it.
        if let Some(g) = l.groups.last_mut() {
            for i in 0..m.used.min(m.needed) {
                g.add(pic(rect(i as i32 * 24, 0, 24, 24), Pic::good(Good::Hammer)));
            }
        }
        y += 29;
    }
    feet(&mut l, cx, h);
    l
}

fn work(cx: &Ctx, h: &House, name: &str, w: &Work) -> Layout {
    let mut l = Layout::new(name, (226, 194), WINDOW);
    portrait(&mut l, h, 119, 111);
    let (job, product) = trade(h.kind);
    if let Some(job) = job {
        framed(&mut l, 28, 39, Pic::job(job), cx.texts().job(job));
    }
    if let Some(good) = product {
        framed(&mut l, 196, 39, cx.good(good), cx.texts().good(good));
    } else if h.kind == Building::DonkeyBreeding {
        framed(&mut l, 196, 39, Pic::Map(2329), cx.texts().donkey());
    }
    if let Some(percent) = w.productivity {
        let bar = Kind::Bar { percent: if w.occupied { percent } else { 0 }, number: cx.opt.percentages };
        l.group(59, 31, 106, 16).add(Item::new(rect(0, 0, 106, 16), bar).tip(cx.t(526)));
    }
    let state = match () {
        _ if !w.occupied => Some(text(rect(0, 0, 200, 13), cx.t(544), Font::Medium)),
        _ if w.stopped => Some(text(rect(0, 0, 200, 13), cx.t(546), Font::Medium).ink(ink(RED))),
        _ => None,
    };
    if let Some(line) = state {
        let g = l.group(13, 48, 200, 13);
        g.under = true;
        g.add(line.center());
    }
    let mine = matches!(
        h.kind,
        Building::GoldMine | Building::IronMine | Building::CoalMine | Building::GraniteMine
    );
    let mut place = (if mine { 64 } else { 113 }, 60);
    for (i, n) in w.needs.iter().enumerate() {
        let count = (cx.opt.building_counts && !mine).then(|| format!("{}/{}", n.stored, n.room));
        row(&mut l, cx.good(n.good), cx.texts().good(n.good), place.0, place.1, 24, n.stored, n.room, count);
        if mine {
            // Food is one strip: any kind of it will do.
            place.0 += 48;
            if let Some(g) = l.groups.last_mut() {
                g.under = false;
            }
        } else {
            place.1 += 29;
        }
        if let (true, Some(g)) = (i == 0, l.groups.last_mut()) {
            g.under = false;
        }
    }
    feet(&mut l, cx, h);
    if w.productivity.is_some() {
        let pic = if w.stopped { 197 } else { 196 };
        let act = game(Action::Production { at: h.at, stopped: !w.stopped });
        let (x, w) = if w.ships.is_some() { (143, 30) } else { (90, 32) };
        l.foot(x, 147, w, 32).add(icon(rect(0, 0, w, 32), Grey, pic, cx.t(545), act));
    }
    if let Some(ships) = w.ships {
        let pic = if ships { io::SHIP } else { io::BOAT };
        let act = game(Action::BuildShips { at: h.at, ships: !ships });
        l.foot(89, 147, 48, 32).add(icon(rect(0, 0, 48, 32), Grey, pic, cx.t(519), act));
    }
    l
}

fn soldiers(cx: &Ctx, h: &House, name: &str, garrison: &Garrison) -> Layout {
    let mut l = Layout::new(name, (226, 194), WINDOW);
    portrait(&mut l, h, 119, 111);
    framed(&mut l, 28, 39, Pic::good(Good::Sword), cx.texts().good(Good::Sword));
    framed(&mut l, 196, 39, cx.good(Good::ShieldRomans), cx.texts().good(Good::ShieldRomans));
    let coins = garrison.coins;
    row(&mut l, Pic::good(Good::Coins), cx.texts().good(Good::Coins), 113, 60, 22, coins, garrison.coin_room, None);
    if let Some(g) = l.groups.last_mut() {
        g.under = false;
    }
    let w = 22 * garrison.room as i32;
    let g = l.group(113 - w / 2, 91, w, 24);
    g.under = true;
    g.add(fill(rect(0, 0, w, 24), [0, 0, 0, 150]));
    let mut ranks = garrison.soldiers.clone();
    ranks.sort_unstable();
    ranks.truncate(garrison.room as usize);
    for (i, r) in ranks.into_iter().enumerate() {
        let job = SOLDIERS[r.min(4) as usize];
        g.add(pic(rect(22 * i as i32, 0, 24, 24), Pic::job(job)).tip(cx.texts().job(job)));
    }
    feet(&mut l, cx, h);
    let act = game(Action::GoldDelivery { at: h.at, on: !garrison.gold });
    let pic = if garrison.gold { 227 } else { 226 };
    l.foot(90, 147, 32, 32).add(icon(rect(0, 0, 32, 32), Grey, pic, cx.t(273), act));
    l
}

const SOLDIERS: [Job; 5] =
    [Job::Private, Job::PrivateFirstClass, Job::Sergeant, Job::Officer, Job::General];

fn store(cx: &Ctx, h: &House, name: &str, s: &Store, state: &State) -> Layout {
    let mut l = Layout::new(name, (167, 416), WINDOW);
    l.names_at = Some(317);
    // In the original an expedition begins with a button beside those for the goods.
    let beside = s.expedition.filter(|_| !cx.opt.collect_goods && !cx.opt.exploration);
    let pages = 2 + s.reserve.is_some() as usize + (s.expedition.is_some() && beside.is_none()) as usize;
    let page = state.tab % pages;
    // What pressing a good or job orders.
    let mode = match state.sub {
        0 => StoreCommand::TakeOut,
        1 => StoreCommand::Stop,
        _ => StoreCommand::Collect,
    };
    let order = |k: Kept| s.orders.iter().find(|o| o.0 == k).map_or(StoreOrder::default(), |o| o.1);
    let is_on = |o: StoreOrder| match mode {
        StoreCommand::TakeOut => o.take_out,
        StoreCommand::Stop => o.stop,
        StoreCommand::Collect => o.collect,
    };
    let command = |k: Kept, on: bool| game(Action::Store { at: h.at, item: k, command: mode, on });
    match page {
        0 | 1 => {
            let items = page_items(page == 1);
            cells(&mut l, cx, &items, &s.stock, Font::Medium, order, |k| command(k, !is_on(order(k))));
            let four = cx.opt.collect_goods || beside.is_some();
            let (w, second) = if four { (34, 50) } else { (42, 62) };
            let mut modes = vec![(15, 211, cx.t(547), 0), (second, 212, cx.t(548), 1)];
            if cx.opt.collect_goods {
                modes.push((85, io::STOCK, cx.own(Word::CollectHere), 2));
            }
            for (x, pic, tip, n) in modes {
                let b = icon(rect(0, 0, w, 31), Grey, pic, tip, Act::Sub(n)).on_if(state.sub == n);
                l.foot(x, 336, w, 31).add(b);
            }
            let all_on = items.iter().all(|k| is_on(order(*k)));
            let others = items.iter().filter(|k| is_on(order(**k)) == all_on);
            let all = Act::All(others.map(|k| command(*k, !all_on)).collect());
            let (x, w) = match (cx.opt.collect_goods, beside) {
                (true, _) => (120, 32),
                (_, Some(_)) => (85, 34),
                _ => (110, 42),
            };
            l.foot(x, 336, w, 31).add(icon(rect(0, 0, w, 31), Grey, 223, cx.t(553), all));
            if let Some(on) = beside {
                let act = game(Action::Expedition { at: h.at, start: true });
                l.foot(120, 336, 32, 31).add(icon(rect(0, 0, 32, 31), Grey, 176, cx.t(535), act).off_if(on));
            }
        }
        2 if s.reserve.is_some() => reserve(&mut l, cx, h, s.reserve.unwrap_or_default()),
        _ => expedition(&mut l, cx, h, s),
    }
    l.foot(15, 370, 30, 32).add(help(cx, 0, 0, 30, 32, Topic::Building(h.kind)));
    let home = h.kind == Building::Headquarters;
    if !home {
        let act = Act::Open(Window::Demolish(h.at));
        l.foot(49, 370, 34, 32).add(icon(rect(0, 0, 34, 32), Grey, io::DEMOLISH, cx.t(503), act));
    }
    let (x, w) = if home { (49, 68) } else { (85, 32) };
    let next = Act::Tab((page + 1) % pages);
    l.foot(x, 370, w, 32).add(icon(rect(0, 0, w, 32), Grey, io::NEXT_PAGE, cx.t(502), next));
    let go = game(Action::GoTo(h.at));
    l.foot(119, 370, 31, 32).add(icon(rect(0, 0, 31, 32), Grey, io::GO_TO_PLACE, cx.t(460), go));
    if cx.opt.next_building
        && let Some(next) = cx.game.next_house(h.at).filter(|p| *p != h.at)
    {
        let act = Act::All(vec![Act::Close, Act::Open(Window::House(next)), game(Action::GoTo(next))]);
        l.size.0 += if cx.is_small() { 0 } else { 30 };
        l.foot(151, 370, 31, 32).add(icon(rect(0, 0, 31, 32), Grey, io::NEXT, cx.own(Word::NextBuilding), act));
    }
    l
}

fn reserve(l: &mut Layout, cx: &Ctx, h: &House, soldiers: [(u8, u8); 5]) {
    l.group(13, 80, 141, 13).add(text(rect(0, 0, 141, 13), cx.t(272), Font::Medium).center());
    for (rank, (kept, most)) in soldiers.into_iter().enumerate() {
        let job = SOLDIERS[rank];
        let g = l.group(21, 111 + 30 * rank as i32, 122, 26);
        g.add(pic(rect(0, 0, 26, 26), Pic::Map(map::ICON_BACKGROUND as u16)));
        g.add(pic(rect(0, 0, 26, 26), Pic::job(job)).tip(cx.texts().job(job)));
        let setting = Setting::Reserve(h.at, rank as u8);
        let kept = cx.now(setting, kept);
        let set = |n: u8| game(Action::Set(setting, n));
        let less = set(kept.saturating_sub(1));
        g.add(button(rect(33, 1, 24, 24), Red, Show::Pic(Pic::io(io::LESS)), cx.t(500), less).off_if(kept == 0));
        g.add(text(rect(57, 1, 40, 24), format!("{kept}/{most}"), Font::Medium).center());
        let more = set(kept.saturating_add(1));
        let b = button(rect(97, 1, 24, 24), LightGreen, Show::Pic(Pic::io(io::MORE)), cx.t(501), more);
        g.add(b.off_if(kept >= most));
    }
}

fn expedition(l: &mut Layout, cx: &Ctx, h: &House, s: &Store) {
    let mut part = |y: i32, title: &str, on: bool, act: Act| {
        let g = l.group(13, y, 141, 50);
        g.add(text(rect(0, 0, 141, 13), title, Font::Medium).center());
        let tip = cx.t(if on { 552 } else { 535 });
        // Green while goods and people for it are collected.
        let b = icon(rect(50, 17, 40, 32), if on { Green } else { Grey }, 176, tip, act);
        g.add(b);
    };
    let on = s.expedition.unwrap_or(false);
    part(80, cx.own(Word::Expedition), on, game(Action::Expedition { at: h.at, start: !on }));
    if let (true, Some(on)) = (cx.opt.exploration, s.exploration) {
        part(150, cx.own(Word::Exploration), on, game(Action::Exploration { at: h.at, start: !on }));
    }
}

pub fn demolish(cx: &Ctx, at: Point) -> Layout {
    let mut l = Layout::new(cx.t(197), (200, 200), WINDOW);
    let Some(h) = cx.game.house(at) else {
        return l;
    };
    portrait(&mut l, &h, 104, 109);
    l.group(10, 123, 180, 14).add(text(rect(0, 0, 180, 14), cx.texts().building(h.kind), Font::Medium).center());
    let yes = Act::All(vec![Act::Close, game(Action::Demolish(at))]);
    l.foot(14, 140, 66, 40).add(icon(rect(0, 0, 66, 40), Red, io::YES, cx.t(216), yes));
    l.foot(82, 140, 66, 40).add(icon(rect(0, 0, 66, 40), Grey, io::NO, cx.t(217), Act::Close));
    l.foot(150, 140, 36, 40).add(icon(rect(0, 0, 36, 40), Grey, io::GO_TO_PLACE, cx.t(460), game(Action::GoTo(at))));
    l
}
