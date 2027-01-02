// Copyright (C) 2005 - 2026 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! The windows of buildings and construction sites.

use crate::{
    game::{
        Action, Building, Garrison, Good, House, Inside, Job, Kept, Material, Point, Setting, Store, StoreCommand,
        StoreOrder, Troops, Wish, Work,
    },
    geom::rect,
    item::{Act, Item, Kind, Show, State, button, fill, icon, pic, text},
    layout::{Layout, WINDOW},
    look::{Font, Pic},
    paint::{GREEN, ORANGE, RED, ink},
    window::{Ctx, Topic, Window, game, help},
    windows::{
        lines,
        stock::{cells, page_items, wider},
    },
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
    use wusel_formats_s2::content::Building::*;
    let Some(b) = b.own() else { return (None, None) };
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
        Charburner => (Job::CharBurner, Some(Good::Coal)),
        Vineyard => (Job::Winegrower, Some(Good::Grapes)),
        Winery => (Job::Vintner, Some(Good::Wine)),
        Temple => (Job::TempleServant, Some(Good::Gold)),
        Skinner => (Job::Skinner, Some(Good::Skins)),
        Tannery => (Job::Tanner, Some(Good::Leather)),
        LeatherWorks => (Job::LeatherWorker, Some(Good::Armor)),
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
        // The next pages are those of the match.
        Inside::Work(_) | Inside::Soldiers(_) | Inside::Materials(_) if state.tab > 0 => {
            let more = cx.game.more(at);
            let pages = more.len() + 1;
            match (state.tab % pages).checked_sub(1).and_then(|n| more.into_iter().nth(n)) {
                Some(page) => lines::house(cx, &h, page, (state.tab + 1) % pages, state),
                None => house(cx, at, &State { tab: 0, ..state.clone() }),
            }
        }
        Inside::Site { boards, stones } => site(cx, &h, name, &[(Good::Boards, *boards), (Good::Stones, *stones)]),
        Inside::Materials(goods) => site(cx, &h, name, goods),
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
    let stays = !cx.game.may_demolish(h.at);
    l.foot(50, 147, 34, 32).add(icon(place(34), Grey, io::DEMOLISH, cx.t(503), demolish).off_if(stays));
    if cx.opt.chains {
        // (soldiers can be sent home from the place above the other)
        let y = if matches!(h.inside, Inside::Soldiers(_)) { 83 } else { 115 };
        let act = game(Action::Chains(Some(h.kind)));
        l.foot(16, y, 30, 32).add(icon(place(30), Grey, super::GOODS, cx.own(Word::Chains), act));
    }
    let go = game(Action::GoTo(h.at));
    l.foot(179, 147, 30, 32).add(icon(place(30), Grey, io::GO_TO_PLACE, cx.t(460), go));
    if h.kind.own().is_none() && !cx.game.more(h.at).is_empty() {
        l.foot(126, 147, 32, 32).add(icon(place(32), Grey, io::NEXT_PAGE, cx.t(502), Act::Tab(1)));
    }
    if cx.opt.next_building && !matches!(h.inside, Inside::Site { .. } | Inside::Materials(_)) {
        let next = cx.game.next_house(h.at).filter(|p| *p != h.at);
        let act = next.map_or(Act::Nothing, |p| {
            Act::All(vec![Act::Close, Act::Open(Window::House(p)), game(Action::GoTo(p))])
        });
        let tip = cx.own(Word::NextBuilding);
        l.foot(179, 115, 30, 32).add(icon(rect(0, 0, 30, 32), Grey, io::NEXT, tip, act).off_if(next.is_none()));
    }
}

/// The picture of the building behind everything.
fn portrait(cx: &Ctx, l: &mut Layout, h: &House, x: i32, y: i32) {
    // The original's own buildings fit below the title, the highest temples do not.
    let above = cx.look.size(Pic::House(h.nation, h.kind)).oy - (y - 18);
    let y = if h.kind == Building::Temple { y + above.max(0) } else { y };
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

fn site(cx: &Ctx, h: &House, name: &str, material: &[(Good, Material)]) -> Layout {
    let mut l = Layout::new(name, (226, 194), WINDOW);
    portrait(cx, &mut l, h, 113, 130);
    l.group(13, 42, 200, 13).add(text(rect(0, 0, 200, 13), cx.t(505), Font::Medium).center());
    let mut y = 60;
    let mut lower = 0;
    for &(good, m) in material {
        // The original does not tell what is there.
        if m.needed == 0 || !cx.opt.building_counts {
            continue;
        }
        let tip = cx.texts().good(good);
        let count = Some(format!("{}/{}", m.stored + m.used, m.needed));
        let step = step(m.needed);
        row(&mut l, cx.good(good), tip, 113, y, step, m.stored + m.used, m.needed, count);
        // What is already built in has a hammer over it.
        if let Some(g) = l.groups.last_mut() {
            for i in 0..m.used.min(m.needed) {
                g.add(pic(rect(i as i32 * step, 0, step, 24), Pic::good(Good::Hammer)));
            }
        }
        y += 29;
        // (there is room for two)
        lower = (y - 118).max(0);
    }
    feet(&mut l, cx, h);
    taller(&mut l, lower);
    l
}

/// How far the goods in a row are from each other: so that all of them fit into the window.
fn step(room: u8) -> i32 {
    (200 / i32::from(room.max(1))).min(24)
}

fn work(cx: &Ctx, h: &House, name: &str, w: &Work) -> Layout {
    let mut l = Layout::new(name, (226, 194), WINDOW);
    portrait(cx, &mut l, h, 119, 111);
    let (job, product) = if h.kind.own().is_some() { trade(h.kind) } else { (w.worker, w.makes) };
    if let Some(job) = job {
        framed(&mut l, 28, 39, Pic::job(job), cx.texts().job(job));
    }
    if let Some(wish) = w.temple {
        let (pic, name) = wish_of(cx, wish);
        framed(&mut l, 196, 39, pic, &name);
    } else if let Some(good) = product {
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
        row(&mut l, cx.good(n.good), cx.texts().good(n.good), place.0, place.1, step(n.room), n.stored, n.room, count);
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
    if let Some(wish) = w.temple {
        let next = Wish::ALL[(wish as usize + 1) % Wish::ALL.len()];
        let act = game(Action::Temple { at: h.at, wish: next });
        let (pic, name) = wish_of(cx, wish);
        let tip = format!("{}: {name}", cx.own(Word::TempleWish));
        l.foot(130, 147, 34, 32).add(button(rect(0, 0, 34, 32), Grey, Show::Pic(pic), &tip, act));
    }
    // The original has no building with more than two kinds of goods, apart from the mines.
    let more = if mine { 0 } else { 29 * w.needs.len().saturating_sub(2) as i32 };
    taller(&mut l, more);
    l
}

/// The window grows and its buttons stay at the lower edge.
fn taller(l: &mut Layout, more: i32) {
    l.size.1 += more;
    l.groups.iter_mut().filter(|g| g.foot).for_each(|g| g.at.y += more);
}

/// What a temple asks for: picture and name.
fn wish_of(cx: &Ctx, wish: Wish) -> (Pic, String) {
    let good = |g: Good| (cx.good(g), cx.texts().good(g).to_string());
    match wish {
        // (the question mark)
        Wish::Anything => (Pic::io(io::HELP), cx.own(Word::Anything).to_string()),
        Wish::IronOre => good(Good::IronOre),
        Wish::Coal => good(Good::Coal),
        Wish::Stones => good(Good::Stones),
    }
}

fn soldiers(cx: &Ctx, h: &House, name: &str, garrison: &Garrison) -> Layout {
    let troops = cx.game.rules().troops;
    // The original's window grows with what addons put into it.
    let mut more = 0;
    let mut l = Layout::new(name, (226, 194), WINDOW);
    portrait(cx, &mut l, h, 119, 111);
    framed(&mut l, 28, 39, Pic::good(Good::Sword), cx.texts().good(Good::Sword));
    framed(&mut l, 196, 39, cx.good(Good::ShieldRomans), cx.texts().good(Good::ShieldRomans));
    let coins = garrison.coins;
    let own = h.kind.own().is_some();
    if own {
        row(&mut l, Pic::good(Good::Coins), cx.texts().good(Good::Coins), 113, 60, 22, coins, garrison.coin_room, None);
        if let Some(g) = l.groups.last_mut() {
            g.under = false;
        }
    }
    if let Some(armor) = garrison.armor {
        more += 27;
        let tip = cx.texts().good(Good::Armor);
        row(&mut l, Pic::good(Good::Armor), tip, 113, 87, 22, armor.stored, armor.room, None);
    }
    // Nine in a row: the houses of The Settlers II have no more.
    let (rows, w) = (i32::from(garrison.room.div_ceil(9).max(1)), 22 * garrison.room.min(9) as i32);
    let health = if cx.opt.soldier_health { 13 } else { 0 };
    // (they stand closer than they are wide: the last one reaches over the black)
    let g = l.group(113 - w / 2, 91 + more, w + 2, rows * (24 + health));
    g.under = true;
    g.add(fill(rect(0, 0, w, rows * (24 + health)), [0, 0, 0, 150]));
    let mut soldiers = garrison.soldiers.clone();
    soldiers.sort_unstable_by_key(|s| (s.rank, s.health));
    soldiers.truncate(garrison.room as usize);
    for (i, s) in soldiers.into_iter().enumerate() {
        let job = SOLDIERS[s.rank.min(4) as usize];
        let (x, y) = (22 * (i as i32 % 9), i as i32 / 9 * (24 + health));
        let mut tip = cx.texts().job(job).to_string();
        if health > 0 {
            tip += &format!(" {}/{}", s.health, s.full_health);
            let color = match s.health {
                n if n >= s.full_health => GREEN,
                n if n * 2 > s.full_health => ORANGE,
                _ => RED,
            };
            let line = format!("{}{}", s.health, if s.armor { "+" } else { "" });
            g.add(text(rect(x, y + 1, 24, 12), line, Font::Medium).center().ink(ink(color)));
        }
        if s.armor {
            tip += &format!(", {}", cx.texts().good(Good::Armor));
            let back = Kind::Pic { pic: Pic::good(Good::Armor), tint: [0xA0; 3] };
            g.add(Item::new(rect(x, y + health, 24, 24), back));
        }
        g.add(pic(rect(x, y + health, 24, 24), Pic::job(job)).tip(tip));
    }
    more += health + (rows - 1) * (24 + health);
    if troops == Troops::Ranks {
        for (rank, job) in SOLDIERS.into_iter().enumerate() {
            let g = l.group(52, 120 + more + 26 * rank as i32, 122, 26);
            g.add(pic(rect(0, 0, 26, 26), Pic::Map(map::ICON_BACKGROUND as u16)));
            g.add(pic(rect(0, 0, 26, 26), Pic::job(job)).tip(cx.texts().job(job)));
            let setting = Setting::Troops(h.at, rank as u8);
            let limit = cx.now(setting, garrison.limits[rank]);
            let set = |n: u8| game(Action::Set(setting, n));
            let less = Show::Pic(Pic::io(io::LESS));
            g.add(button(rect(33, 1, 24, 24), Red, less, cx.t(500), set(limit.saturating_sub(1))).off_if(limit == 0));
            g.add(text(rect(57, 1, 40, 24), limit.to_string(), Font::Medium).center());
            let most = Show::Pic(Pic::io(io::MORE));
            let b = button(rect(97, 1, 24, 24), LightGreen, most, cx.t(501), set(limit.saturating_add(1)));
            g.add(b.off_if(limit >= garrison.room));
        }
        more += 5 * 26;
    }
    feet(&mut l, cx, h);
    let act = game(Action::GoldDelivery { at: h.at, on: !garrison.gold });
    let pic = if garrison.gold { 227 } else { 226 };
    if own {
        l.foot(90, 147, 32, 32).add(icon(rect(0, 0, 32, 32), Grey, pic, cx.t(273), act));
    }
    if let Some(armor) = garrison.armor {
        let act = game(Action::ArmorDelivery { at: h.at, on: !armor.wanted });
        // As with the coins the picture says what the button does.
        let pic = if armor.wanted { Pic::NoArmor } else { Pic::good(Good::Armor) };
        let b = button(rect(0, 0, 32, 32), Grey, Show::Pic(pic), cx.own(Word::ArmorDelivery), act);
        l.foot(126, 147, 32, 32).add(b);
    }
    let home = match troops {
        Troops::Nothing => None,
        Troops::Strongest => Some((Word::StrongestHome, Action::StrongestHome(h.at))),
        Troops::Ranks => Some((Word::SoldiersHome, Action::SoldiersHome(h.at))),
    };
    if let Some((tip, action)) = home {
        let b = icon(rect(0, 0, 30, 32), Grey, io::HOME, cx.own(tip), game(action));
        l.foot(16, 115, 30, 32).add(b.off_if(garrison.soldiers.len() < 2));
    }
    taller(&mut l, more);
    l
}

const SOLDIERS: [Job; 5] =
    [Job::Private, Job::PrivateFirstClass, Job::Sergeant, Job::Officer, Job::General];

fn store(cx: &Ctx, h: &House, name: &str, s: &Store, state: &State) -> Layout {
    let wide = wider(cx);
    let mut l = Layout::new(name, (167 + wide, 416), WINDOW);
    l.names_at = Some(317);
    // In the original an expedition begins with a button beside those for the goods.
    let beside = s.expedition.filter(|_| !cx.opt.collect_goods && !cx.opt.exploration);
    let own = 2 + s.reserve.is_some() as usize + (s.expedition.is_some() && beside.is_none()) as usize;
    let more = cx.game.more(h.at);
    let pages = own + more.len();
    let page = state.tab % pages;
    if let Some(more) = page.checked_sub(own).and_then(|n| more.into_iter().nth(n)) {
        return lines::house(cx, h, more, (page + 1) % pages, state);
    }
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
            let items = page_items(cx, page == 1);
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
    let home = h.kind == Building::Headquarters || !cx.game.may_demolish(h.at);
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
        l.size.0 += if cx.is_small() { 0 } else { (30 - wide).max(0) };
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
    portrait(cx, &mut l, &h, 104, 109);
    l.group(10, 123, 180, 14).add(text(rect(0, 0, 180, 14), cx.texts().building(h.kind), Font::Medium).center());
    let yes = Act::All(vec![Act::Close, game(Action::Demolish(at))]);
    l.foot(14, 140, 66, 40).add(icon(rect(0, 0, 66, 40), Red, io::YES, cx.t(216), yes));
    l.foot(82, 140, 66, 40).add(icon(rect(0, 0, 66, 40), Grey, io::NO, cx.t(217), Act::Close));
    l.foot(150, 140, 36, 40).add(icon(rect(0, 0, 36, 40), Grey, io::GO_TO_PLACE, cx.t(460), game(Action::GoTo(at))));
    l
}
