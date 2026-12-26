// Ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
// Copyright (c) 2015 - 2018
// The original is under the MIT License, see NOTICE.md.

//! The page of a selected building.

use super::{CHOSEN, Ctx, Mode, Page, goods::{counted, target_row}};
use crate::{
    game::{Action, Garrison, Good, HouseInfo, Inside, Place, Product, Selection, Setting, Settler, Shipyard, Trade, UNLIMITED, Why, Work},
    geom::{Rect, rect},
    item::{Act, Item, Kind, button, text, title, words},
    kinds::{Arm, GOODS, House, machine},
    layout::{PAGE, Sheet},
    look::{Pic, Thing},
    paint::{RED, WHITE, YELLOW},
    words::{Word, good_name},
};
use wusel_formats_s3::contents::{Building, PictureRef, ui};

/// The building as it stands on the map, in the player's colour.
fn picture(cx: &Ctx, h: &HouseInfo) -> Kind {
    let color = cx.color();
    let usual: Vec<_> = h.house.pictures(h.people).into_iter().map(|p| Pic::Colored(p, color)).collect();
    let thing = Thing::House(h.house.0, h.people, color);
    let look = match cx.game.lent(thing) {
        Some(look) => look,
        // The people of the game itself never had it, but it stands on the map.
        None if usual.is_empty() => 0,
        None => return Kind::House { pics: usual },
    };
    if usual.is_empty() {
        return Kind::House { pics: vec![Pic::Lent { look, thing, w: 130, h: 112 }] };
    }
    // As large as the usual picture.
    let all = usual.iter().fold(Rect::default(), |all, pic| {
        let s = cx.look.size(*pic);
        all.around(rect(s.ox, s.oy, s.w, s.h))
    });
    let [w, h] = [all.w, all.h].map(|v| v.clamp(1, 512) as u16);
    Kind::House { pics: vec![Pic::Lent { look, thing, w, h }] }
}

pub fn page(cx: &Ctx, h: &HouseInfo) -> Sheet {
    let mut s = Sheet::new("");
    let name = cx.house_name(h.house, h.people, h.guest);
    // (above the buttons beside it; in a window the head is there)
    let head = rect(27, if cx.small { 0 } else { -7 }, 104, 24);
    match &h.inside {
        Inside::Trade(t) => {
            buttons(cx, &mut s, h);
            if let Some(g) = s.groups.last_mut() {
                g.add(title(rect(27, 0, 104, 24), cx.t(if t.by_sea { 264 } else { 263 })));
            }
            trade(cx, &mut s, h, t);
        }
        Inside::Soldiers(garrison) => {
            buttons(cx, &mut s, h);
            if let Some(g) = s.groups.last_mut() {
                g.add(title(head, name));
            }
            soldiers(cx, &mut s, h, garrison);
        }
        Inside::Store { takes } => {
            buttons(cx, &mut s, h);
            store(cx, &mut s, h, name, takes);
        }
        inside => {
            buttons(cx, &mut s, h);
            plain(cx, &mut s, h, name, inside);
        }
    }
    s
}

/// The row at the top: stop, prefer, work area or the smiths' orders, pull
/// down.
fn buttons(cx: &Ctx, s: &mut Sheet, h: &HouseInfo) {
    let g = s.group(0, 4, 157, 24);
    let at = |x| rect(x, 0, 24, 24);
    let site = matches!(h.inside, Inside::Site { .. });
    let work = |work| Act::Game(Action::SetWork { building: h.id, work });
    if let Inside::Trade(_) = h.inside {
        // One button for all three.
        let (pic, tip, next) = match h.work {
            Work::Normal => (195, 148, Work::Urgent),
            Work::Urgent => (378, 147, Work::Stopped),
            Work::Stopped => (192, 147, Work::Normal),
        };
        g.add(button(at(3), cx.gui(pic), cx.t(tip), work(next)));
    } else if h.can_stop {
        let stopped = h.work == Work::Stopped;
        let tip = if site { 83 } else { 85 } + stopped as u16;
        let next = if stopped { Work::Normal } else { Work::Stopped };
        g.add(button(at(3), cx.gui(if stopped { 192 } else { 393 }), cx.t(tip), work(next)));
        if site {
            let urgent = h.work == Work::Urgent;
            let next = if urgent { Work::Normal } else { Work::Urgent };
            let pic = cx.gui(if urgent { 378 } else { 195 });
            g.add(button(at(31), pic, cx.t(95 + urgent as u16), work(next)));
        }
    }
    let smith = match h.house {
        House(Building::Toolsmith) => Some(Good::Hammer),
        House(Building::Weaponsmith) => Some(Good::Sword),
        _ => None,
    };
    if h.has_area {
        let mode = Mode::WorkArea(h.id);
        let chosen = cx.state.mode == Some(mode);
        let act = if chosen { Act::NoMode } else { Act::Mode(mode) };
        g.add(button(at(67), cx.gui(201), cx.t(89), act).dark_if(chosen));
    } else if let (Some(good), false) = (smith, site) {
        g.add(button(at(67), cx.good_pic(good), cx.t(181), Act::Show(Page::Tools)));
    } else if matches!(h.inside, Inside::Shipyard(_)) {
        let mode = Mode::Dock(h.id);
        let chosen = cx.state.mode == Some(mode);
        let act = if chosen { Act::NoMode } else { Act::Mode(mode) };
        g.add(button(at(67), cx.gui(390), cx.t(166), act).dark_if(chosen));
    }
    let narrow = matches!(h.inside, Inside::Trade(_) | Inside::Soldiers(_));
    if cx.options.next_building && !narrow {
        let act = Act::Game(Action::NextBuilding(h.id));
        g.add(button(at(103), cx.gui(222), cx.word(Word::NextBuilding), act));
    }
    let chains = |at| words(at, "?", Act::Game(Action::Chains(Some(h.id)))).tip(cx.word(crate::words::Word::Chains));
    if cx.options.chains {
        // (trade has no room, soldiers have the name in the middle)
        match h.inside {
            Inside::Trade(_) => {}
            Inside::Site { .. } if h.has_area => {}
            Inside::Site { .. } => _ = g.add(chains(at(67))),
            Inside::Soldiers(_) => _ = g.add(chains(at(3))),
            _ => _ = g.add(chains(at(31))),
        }
    }
    g.add(button(at(131), cx.gui(198), cx.t(if site { 87 } else { 88 }), Act::Show(Page::Crush)));
}

/// Workshops, mines, houses and building sites.
fn plain(cx: &Ctx, s: &mut Sheet, h: &HouseInfo, name: &str, inside: &Inside) {
    let row = |y| rect(0, y, 157, 20);
    let picture = Item::new(Rect::default(), picture(cx, h));
    if let Inside::Site { levelled } = inside {
        let g = s.group(0, 35, 157, 40);
        g.add(title(row(0), cx.t(229)));
        g.add(title(row(20), name));
        let g = s.group(0, 78, 157, if cx.small { 98 } else { 140 });
        g.add(Item { at: rect(0, 0, 157, g.at.h), ..picture });
        if let Some(percent) = levelled {
            g.add(title(row(17), cx.filled(340, *percent as u32)));
        }
        s.group(0, 215, 157, 20).add(title(row(0), cx.t(233)));
    } else {
        let shift = matches!(inside, Inside::Shipyard(_) | Inside::Machines { .. });
        s.group(0, if shift { 34 } else { 60 }, 157, 20).add(title(row(0), name));
        let g = s.group(0, 78, 157, if cx.small { 110 } else { 150 });
        g.add(Item { at: rect(0, 0, 157, g.at.h), ..picture });
        match inside {
            Inside::Mine { findings } => {
                s.group(0, 215, 157, 20).add(title(row(0), cx.filled(261, *findings as u32)));
            }
            Inside::Shipyard(yard) => shipyard(cx, s, h, yard),
            Inside::Machines { machine: makes, ammo } => {
                let ([machine, ammunition], tip) = machine(h.people);
                let pics = [machine.normal, machine.active].map(|pic| cx.machine_pic(pic, h.people, h.guest));
                let tip = h.guest.map_or(cx.t(tip), |g| g.machine(cx.look.language));
                let first = (pics, *makes, tip, Product::Machine);
                let pics = [false, true].map(|on| cx.ammunition_pic(ammunition, h.people, h.guest, on));
                let second = (pics, *ammo, cx.t(165), Product::Ammunition);
                let loads = h.guest.is_none_or(|g| g.has_ammunition());
                products(cx, s, h, &[first, second][..1 + loads as usize], true);
            }
            _ => {}
        }
        if cx.options.reasons && (h.why.is_some() || h.runs.is_some()) {
            let at = if shift { rect(0, 204, 157, 32) } else { rect(0, 28, 157, 32) };
            let g = s.group(at.x, at.y, at.w, at.h);
            let note = note(cx, h);
            // (mines have the original's own bar)
            let runs = h.runs.filter(|r| r[0] + r[1] > 0 && !matches!(inside, Inside::Mine { .. }));
            if let Some([made, nothing]) = runs {
                let percent = u32::from(made) * 100 / (u32::from(made) + u32::from(nothing));
                let said = |word: Word, a: u32, b: u32| cx.word(word).replace("{a}", &a.to_string()).replace("{b}", &b.to_string());
                let color = match percent {
                    0..30 => RED,
                    30..70 => YELLOW,
                    _ => WHITE,
                };
                let more = format!("{} {}", said(Word::LastRuns, made.into(), nothing.into()), note.clone().unwrap_or_default());
                g.add(text(rect(2, 0, at.w - 4, 16), said(Word::Efficiency, percent, 0)).color(color).tip(more.trim()));
                g.items.extend(note.map(|note| text(rect(2, 16, at.w - 4, 16), note)));
            } else if let Some(note) = note {
                g.add(text(rect(2, 0, at.w - 4, at.h), note).wrap());
            }
        }
        // (only what is set is said here: the page about goods is the place to set it)
        let is_set = |good: &Good| cx.game.target(Some(h.id), *good).is_some_and(|t| t != 0);
        if let Some(good) = h.makes.as_ref().map(|m| m.0).filter(is_set) {
            let y = if matches!(inside, Inside::Mine { .. }) { 189 } else { 213 };
            target_row(cx, s, y, Some(h.id), good);
        }
    }
    if h.goods.is_empty() {
        return;
    }
    // More kinds than fit are not needed anywhere at once.
    let goods = &h.goods[..h.goods.len().min(5)];
    let step = if goods.len() > 4 { 30 } else { 36 };
    let first = 79 - (step * goods.len() as i32 - (step - 24)) / 2;
    let g = s.group(0, 238, 157, 40);
    for (i, &(good, amount)) in goods.iter().enumerate() {
        counted(cx, good, amount, first + step * i as i32).into_iter().for_each(|item| {
            g.add(item);
        });
    }
}

/// Why nobody works here.
fn note(cx: &Ctx, h: &HouseInfo) -> Option<String> {
    let why = h.why.as_ref()?;
    let list = |word: Word, goods: &[Good]| {
        let names: Vec<_> = goods.iter().map(|&g| good_name(g, cx.look.language)).collect();
        format!("{}: {}", cx.word(word), names.join(", "))
    };
    let word = match why {
        Why::NoTool(tool) => return Some(list(Word::NoTool, &[*tool])),
        Why::NoGoods(goods) => return Some(list(Word::Missing, goods)),
        Why::Stopped => Word::Stopped,
        Why::NoWorker => Word::NoWorker,
        Why::NoCarrier => Word::NoCarrier,
        Why::Hungry => Word::NoFood,
        Why::NoRoom => Word::StoreFull,
        Why::Enough => Word::TargetReached,
        Why::NothingFound => Word::NothingInArea,
        Why::Empty => Word::NothingLeft,
        Why::NoOrders => Word::NoOrders,
        Why::Growing => Word::AnimalsGrow,
        Why::NoPatients => Word::NobodyHurt,
    };
    Some(cx.word(word).to_string())
}

/// Buttons for off and on, whether it is on, the hint.
type Choice<'a> = ([Pic; 2], bool, &'a str, Product);

fn products(cx: &Ctx, s: &mut Sheet, h: &HouseInfo, choices: &[Choice], can: bool) {
    let g = s.group(3, 58, if cx.small { 100 } else { 48 }, if cx.small { 32 } else { 66 });
    for (i, &(pics, on, tip, product)) in choices.iter().enumerate() {
        let i = i as i32;
        let at = if cx.small { rect(50 * i, 0, 48, 32) } else { rect(0, 34 * i, 48, 32) };
        let act = Act::Game(Action::Make { building: h.id, product, on: !on });
        g.add(button(at, pics[on as usize], if on { cx.t(161) } else { tip }, act).off_if(!can));
    }
}

fn shipyard(cx: &Ctx, s: &mut Sheet, h: &HouseInfo, yard: &Shipyard) {
    let ship = |kind, product, tip| {
        let nothing = ui::Button { normal: ui::PLACE_DOCK, active: ui::PLACE_DOCK };
        let pics = ui::ship_icon(h.people, kind).unwrap_or(nothing);
        ([cx.pic(pics.normal), cx.pic(pics.active)], yard.making == Some(product), cx.t(tip), product)
    };
    let two = [
        ship(Settler::Ferry, Product::TransportShip, 168),
        ship(Settler::CargoShip, Product::TradeShip, 167),
    ];
    products(cx, s, h, &two, yard.has_dock);
}

fn soldiers(cx: &Ctx, s: &mut Sheet, h: &HouseInfo, garrison: &Garrison) {
    // In a window the picture is not as important.
    let g = s.group(0, 30, 157, if cx.small { 104 } else { 172 });
    g.add(Item::new(if cx.small { rect(0, 4, 157, 100) } else { rect(7, 29, 157, 168) }, picture(cx, h)));
    let mut row = |places: &[Place], x: i32, y: i32| {
        let width = |p: &Place| if matches!(p, Place::Taken(_)) { 32 } else { 24 };
        let all: i32 = places.iter().map(width).sum();
        let room = 155 - x;
        let mut used = 0;
        // (the original says nothing about places that nobody was called to)
        for place in places.iter().filter(|p| cx.options.reasons || !matches!(p, Place::Empty)) {
            let w = width(place);
            // Closer together if there are too many.
            let left = if all > room { used * (room - w) / (all - w).max(1) } else { used };
            let (pic, high) = match place {
                Place::Empty => (cx.pic(ui::SOLDIER_MISSING), 24),
                Place::Called => (cx.pic(ui::SOLDIER_COMING), 24),
                Place::Taken(kind) => (cx.settler_pic(*kind, h.people), 48),
            };
            g.add(Item::new(rect(x + left, y + (48 - high) / 2, w, high), Kind::Pic { pic }));
            used += w;
        }
    };
    row(&garrison.bowmen, 50, 0);
    row(&garrison.infantry, 2, if cx.small { 50 } else { 57 });
    let g = s.group(6, 207, 145, 73);
    let at = |x, y| rect(x, y, 24, 24);
    for (y, pic, tip, full) in [(0, 39, 113, true), (49, 42, 114, false)] {
        let act = Act::Game(Action::FillGarrison { building: h.id, full });
        g.add(button(at(0, y), cx.gui(pic), cx.t(tip), act));
    }
    for (i, arm) in Arm::ALL.into_iter().enumerate() {
        let x = 40 + 40 * i as i32;
        let setting = Setting::Garrison(h.id, arm);
        let now = cx.now(setting, garrison.count[i] as u16);
        let places = if arm == Arm::Bow { garrison.bowmen.len() } else { garrison.infantry.len() } as i32;
        // Swordsmen and spearmen share their places.
        let others = [garrison.count[2], 0, garrison.count[0]][i] as i32;
        let more = (now as i32 + 1).min((places - others).max(now as i32));
        let tip = 115 + 2 * i as u16;
        g.add(cx.set(at(x, 0), [27, 21, 24][i], tip, setting, now, more).tip(cx.arm_tip(arm, tip)).off_if(false));
        // those who could come, not those inside: their pictures are above
        g.add(text(rect(x - 6, 27, 36, 18), garrison.near[i].to_string()).number(setting, now));
        g.add(cx.set(at(x, 49), [36, 30, 33][i], tip + 1, setting, now, now as i32 - 1).tip(cx.arm_tip(arm, tip + 1)).off_if(false));
    }
}

fn store(cx: &Ctx, s: &mut Sheet, h: &HouseInfo, name: &str, takes: &[Good]) {
    s.group(0, 34, 157, 20).add(title(rect(0, 0, 157, 20), name));
    let everywhere = |s: &mut Sheet| {
        let every = Act::Game(Action::ShareStoreSettings(h.id));
        let g = s.group(6, 260, 144, 28);
        g.add(words(rect(0, 0, 144, 28), cx.t(94), every).tip(cx.t(94)));
    };
    if cx.small {
        // In the first column, where there is room.
        everywhere(s);
    } else {
        // Only the roof is seen above the goods.
        s.group(0, 54, 157, 60).add(Item::new(rect(0, 0, 157, 60), picture(cx, h)));
    }
    let chosen = cx.state.good(Page::Selected).unwrap_or(GOODS[0]);
    let g = s.group(7, 114, 144, 144);
    for (i, good) in GOODS.into_iter().enumerate() {
        let i = i as i32;
        let b = button(rect(24 * (i % 6), 24 * (i / 6), 24, 24), cx.good_pic(good), cx.good_tip(good), Act::Good(good));
        g.add(b.mark_if(good == chosen, cx.gui(CHOSEN)).dot(cx.dot(takes.contains(&good))));
    }
    // In the free places of the last row, as in JSettlers.
    for (x, pic, tip, on) in [(96, 213, 97, true), (120, 216, 98, false)] {
        let act = Act::Game(Action::SetStored { store: Some(h.id), good: chosen, on });
        let same = takes.contains(&chosen) == on;
        g.add(button(rect(x, 120, 24, 24), cx.gui(pic), cx.t(tip), act).off_if(same));
    }
    if !cx.small {
        everywhere(s);
    }
}

/// What a marketplace or landing dock sends, how much and where to.
fn trade(cx: &Ctx, s: &mut Sheet, h: &HouseInfo, t: &Trade) {
    let g = s.group(if t.by_sea { 2 } else { 15 }, 28, if t.by_sea { 152 } else { 126 }, if cx.small { 26 } else { 16 });
    let down = if cx.small { 5 } else { 0 };
    let strip = PictureRef::gui(3, if t.by_sea { 375 } else { 372 });
    g.add(Item::new(rect(0, down, g.at.w, 16), Kind::Pic { pic: cx.pic(strip) }));
    let high = g.at.h;
    let mut part = |x, w, tip: u16, mode, set| {
        let chosen = cx.state.mode == Some(mode);
        let act = if chosen { Act::NoMode } else { Act::Mode(mode) };
        let b = words(rect(x, 0, w, high), "", act).plain().tip(cx.t(tip));
        g.add(b.dot(if set || chosen { cx.dot(!chosen) } else { None }));
    };
    let mut x = 0;
    if t.by_sea {
        part(0, 26, 149, Mode::Dock(h.id), t.has_dock);
        x = 26;
    }
    for number in 0..4 {
        let w = if number < 3 { 31 } else { 33 };
        let mode = Mode::TradePlace { building: h.id, number };
        part(x, w, 150 + number as u16, mode, t.places[number as usize]);
        x += w;
    }
    let chosen = cx.state.good(Page::Selected).unwrap_or(GOODS[0]);
    let amount = |good: Good| {
        let there = t.goods.iter().find(|(g, _)| *g == good).map_or(0, |(_, n)| *n);
        cx.now(Setting::Trade(h.id, good), there)
    };
    // In a window beside the other controls, with more goods in a row.
    let (wide, step) = if cx.small { (8, 34) } else { (6, 36) };
    let mut rows = Sheet::default();
    let g = rows.group(7, 47, 24 * wide, step * (GOODS.len() as i32 + wide - 1).div_euclid(wide));
    for (i, good) in GOODS.into_iter().enumerate() {
        let (x, y) = (24 * (i as i32 % wide), step * (i as i32 / wide));
        let tip = if cx.options.goods_names { cx.good_tip(good) } else { cx.t(160) };
        let b = button(rect(x, y, 24, 24), cx.good_pic(good), tip, Act::Good(good));
        g.add(b.mark_if(good == chosen, cx.gui(CHOSEN)));
        let shown = match amount(good) {
            UNLIMITED => "\u{221e}".to_string(),
            n => n.to_string(),
        };
        g.add(text(rect(x, y + 24, 24, step - 24), shown).number(Setting::Trade(h.id, good), amount(good)));
    }
    g.column();
    let g = s.group(1, 264, 154, 24);
    let setting = Setting::Trade(h.id, chosen);
    let now = amount(chosen);
    // From "for ever" the arrows go to the largest number and to nothing.
    let by = |n: i32| if now == UNLIMITED { if n > 0 { UNLIMITED as i32 } else { 0 } } else { now as i32 + n };
    let choices = [
        (0, 384, 155, UNLIMITED as i32),
        (25, 387, 154, 0),
        (57, 219, 156, by(8)),
        (81, 225, 157, by(1)),
        (105, 228, 158, by(-1)),
        (129, 222, 159, by(-8)),
    ];
    for (x, pic, tip, to) in choices {
        g.add(cx.set(rect(x, 0, 24, 24), pic, tip, setting, now, to));
    }
    s.groups.append(&mut rows.groups);
}

/// "Do you really want to crush this building?"
pub fn crush(cx: &Ctx) -> Sheet {
    let mut s = Sheet::new("");
    let Selection::House(h) = cx.game.selection() else { return s };
    if !cx.small {
        s.group(0, 10, 157, 130).add(Item::new(rect(0, 0, 157, 130), picture(cx, &h)));
    }
    question(cx, &mut s, [146, 218], cx.t(230), Act::All(vec![Act::Game(Action::Crush(h.id)), Act::Close]));
    s
}

/// A question with YES and NO below it; `rows`: where both begin.
pub fn question(cx: &Ctx, s: &mut Sheet, rows: [i32; 2], text: &str, yes: Act) {
    s.group(0, rows[0], 157, 66).add(title(rect(0, 0, 157, 66), text).wrap());
    let high = (PAGE.1 - rows[1]).min(32);
    let g = s.group(2, rows[1], 152, high);
    g.add(words(rect(0, 0, 72, high), cx.t(231), yes).plain());
    g.add(words(rect(80, 0, 72, high), cx.t(232), Act::Close).plain());
}
