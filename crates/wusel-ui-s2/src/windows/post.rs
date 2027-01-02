// Copyright (C) 2005 - 2026 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Post office and ship register: both show one thing at a time on a scroll.

use crate::{
    game::{Action, Building, Kept, Message, MessageKind, News, Ship},
    geom::{Rect, rect},
    item::{Act, Item, Kind, State, icon, pic, text},
    layout::{Layout, WINDOW},
    look::{Font, Pic},
    paint::ink,
    window::{Ctx, Topic, Window, game, help},
    windows::statistics::scroll,
    words::Word,
};
use wusel_formats_s2::{
    content::{
        io::{
            self,
            ButtonColor::{Green, Grey, Red},
        },
        map as pictures,
    },
    map::Resource,
};

/// First, previous, next, last.
pub(super) fn turn_page(l: &mut Layout, cx: &Ctx, (x, y, step): (i32, i32, i32), page: usize, count: usize, tips: Option<usize>) {
    let g = l.foot(x, y, 3 * step + 26, 26);
    let last = count.saturating_sub(1);
    let to = [0, page.saturating_sub(1), (page + 1).min(last), last];
    for (i, to) in to.into_iter().enumerate() {
        let at = rect(step * i as i32, 0, 26, 26);
        let act = Act::Page(to);
        g.add(icon(at, Grey, io::FIRST + i, tips.map_or("", |t| cx.t(t + i)), act).off_if(to == page && cx.opt.grey_idle));
    }
}

/// What is written in a letter.
pub fn words_of(cx: &Ctx, news: &News) -> String {
    let t = |n| cx.t(n).to_string();
    let with = |n: usize, b: &Building| format!("{}\n{}", cx.t(n), cx.texts().building(*b));
    match news {
        News::Occupied(_) => t(462),
        News::LookoutOccupied => t(492),
        News::Found(what) => {
            let what = match what {
                Some(Resource::Iron) => t(464),
                Some(Resource::Gold) => t(465),
                Some(Resource::Coal) => t(466),
                Some(Resource::Granite) => t(467),
                _ => t(468),
            };
            cx.t(463).replacen("%s", &what, 1)
        }
        News::Attacked => t(470),
        News::Captured(_) => t(486),
        News::Lost(_) => t(487),
        News::LandLost(_) => t(494),
        News::Bombarded => t(495),
        News::StoreReady(_) => t(480),
        News::MineExhausted(_) => t(481),
        News::WellDry => t(482),
        News::NoFish => t(488),
        News::NoStone => t(489),
        News::NoRoomForShip => t(483),
        News::ShipReady => t(484),
        News::ExpeditionReady => t(490),
        News::ExpeditionLanded => t(491),
        News::Emergency(true) => t(478),
        News::Emergency(false) => t(479),
        News::NewBuilding(b) => with(477, b),
        News::NotSaved(1) => t(473),
        News::NotSaved(_) => t(474),
        News::Offer { from, alliance } => {
            let name = cx.game.players().get(*from).map_or(String::new(), |p| p.name.clone());
            let what = if *alliance { Word::OffersAlliance } else { Word::OffersPeace };
            format!("{name} {}", cx.own(what))
        }
        News::Text(s) => s.clone(),
    }
}

/// The picture on a letter.
fn picture_of(cx: &Ctx, news: &News) -> Option<Pic> {
    let house = |b: Building| Some(Pic::House(cx.game.nation(), b));
    match news {
        News::Occupied(b)
        | News::Captured(b)
        | News::Lost(b)
        | News::LandLost(b)
        | News::StoreReady(b)
        | News::MineExhausted(b)
        | News::NewBuilding(b) => house(*b),
        News::LookoutOccupied => house(Building::LookoutTower),
        News::Bombarded => house(Building::Catapult),
        News::WellDry => house(Building::Well),
        News::NoFish => house(Building::Fishery),
        News::NoStone => house(Building::Quarry),
        News::NoRoomForShip => house(Building::Shipyard),
        News::Found(what) => {
            let sign = pictures::resource_sign(what.map(|w| (w, 7)));
            Some(Pic::Map(sign.picture as u16))
        }
        News::ShipReady | News::ExpeditionReady | News::ExpeditionLanded => Some(Pic::Ship(12)),
        _ => None,
    }
}

/// The messages of the chosen kind, oldest first.
pub fn chosen(state: &State, all: Vec<Message>) -> Vec<Message> {
    let kind = state.tab.checked_sub(1).and_then(|k| MessageKind::ALL.get(k).copied());
    all.into_iter().filter(|m| kind.is_none_or(|k| m.kind == k)).collect()
}

pub fn post(cx: &Ctx, state: &State) -> Layout {
    let mut l = Layout::new(cx.t(179), (252, 284), WINDOW);
    let messages = chosen(state, cx.game.messages());
    let page = state.page.min(messages.len().saturating_sub(1));
    let small = cx.is_small();
    let filters = [
        (16, 190, cx.t(450)),
        (56, 30, cx.t(451)),
        (92, 20, cx.t(452)),
        (129, 28, cx.t(453)),
        (165, 189, cx.t(454)),
    ];
    let g = if small { l.group(0, 0, 35, 192) } else { l.group(16, 25, 222, 36) };
    for (i, (x, pic, tip)) in filters.into_iter().enumerate() {
        let at = if small { rect(0, i as i32 * 32, 35, 32) } else { rect(x - 16, 0, 35, 36) };
        g.add(icon(at, Grey, pic, tip, Act::Tab(i)).on_if(state.tab == i));
    }
    if cx.game.mission().is_some() {
        let b = icon(rect(187, 0, 35, 35), Grey, io::NOTE, cx.t(493), Act::Open(Window::Mission));
        g.add(if small { Item { at: rect(0, 160, 35, 32), ..b } } else { b });
    }
    let on = scroll(&mut l, cx, 126, 151);
    if let Some(g) = l.groups.last_mut() {
        letter(g, cx, on, messages.get(page), page, messages.len());
    }
    l.foot(18, 237, 30, 31).add(help(cx, 0, 0, 30, 31, Topic::Number(1007)));
    turn_page(&mut l, cx, (51, 239, 29), page, messages.len(), Some(456));
    if let Some(m) = messages.get(page) {
        let g = l.foot(191, 239, 46, 26);
        let act = m.at.map_or(Act::Nothing, |p| game(Action::GoTo(p)));
        g.add(icon(rect(0, 0, 23, 26), Grey, io::GO_TO_PLACE, cx.t(460), act).off_if(m.at.is_none()));
        g.add(icon(rect(23, 0, 23, 26), Grey, 106, cx.t(461), game(Action::DeleteMessage(m.id))));
    }
    l
}

fn letter(g: &mut crate::layout::Group, cx: &Ctx, on: Rect, m: Option<&Message>, page: usize, count: usize) {
    let (w, h) = (on.w, on.h);
    let Some(m) = m else {
        g.add(text(rect(16, h / 2 - 7, w - 32, 13), cx.t(469), Font::Medium).center().brown());
        return;
    };
    let lines = words_of(cx, &m.news);
    let picture = picture_of(cx, &m.news);
    let room = w - 36;
    let shown = cx.look.wrap(Font::Medium, &lines, room).len() as i32;
    // Text above, picture below it, as on the original's letters.
    let text_h = shown * (cx.look.height(Font::Medium) + 2);
    let top = if picture.is_some() { 24 } else { ((h - text_h) / 2 - 8).max(24) };
    if let Some(p) = picture {
        let s = cx.look.size(p);
        let free = rect(18, top + text_h, room, h - 26 - top - text_h);
        // A building higher than the room left stands behind the text.
        let y = (free.y + (free.h - s.h) / 2).max(16);
        let at = rect(18, y, room, s.h.min(h - 24 - y));
        if let Pic::House(nation, b) = p {
            let (x, y) = (at.x + (room - s.w).div_euclid(2) + s.ox, at.y + (at.h - s.h).div_euclid(2) + s.oy);
            let shadow = Kind::Anchored { pic: Pic::HouseShadow(nation, b), tint: [0; 3] };
            g.add(Item::new(rect(x, y, 0, 0), shadow));
        }
        g.add(pic(at, p));
    }
    g.add(text(rect(18, top, room, text_h), lines, Font::Medium).center().brown().wrap());
    if let News::Offer { from, alliance } = m.news {
        for (x, color, pic, word, accept) in
            [(-32, Green, io::YES, Word::Accept, true), (2, Red, io::NO, Word::Decline, false)]
        {
            let answer = game(Action::Treaty { player: from, alliance, accept });
            let act = Act::All(vec![answer, game(Action::DeleteMessage(m.id))]);
            g.add(icon(rect(w / 2 + x, h - 66, 30, 26), color, pic, cx.own(word), act));
        }
    }
    if cx.opt.find_ships && matches!(m.news, News::ExpeditionReady | News::ExpeditionLanded) {
        let there = |s: &Ship| s.expedition.is_some() && Some(s.at) == m.at;
        if let Some(ship) = cx.game.ships().iter().position(there) {
            let act = Act::Open(Window::Ships(ship));
            g.add(icon(rect(w - 64, h - 58, 40, 32), Grey, 175, cx.t(187), act));
        }
    }
    let line = cx.t(476);
    let (hours, minutes, seconds) = (m.time / 3600, m.time / 60 % 60, m.time % 60);
    let line = fill_numbers(line, &[page as u32 + 1, count as u32, hours, minutes, seconds]);
    // On the lower roll of the scroll.
    let line = text(rect(16, h - 14, w - 32, 12), line, cx.fine()).center();
    g.add(if cx.is_small() { line.brown() } else { line.ink(ink([188, 100, 88])) });
}

/// Puts numbers into a text of the game: `%ld` as it is, `%2.2ld` with two
/// digits.
pub fn fill_numbers(text: &str, numbers: &[u32]) -> String {
    let mut out = String::new();
    let mut numbers = numbers.iter();
    let mut rest = text;
    while let Some(at) = rest.find('%') {
        out.push_str(&rest[..at]);
        let tail = &rest[at..];
        let Some(end) = tail.find('d') else {
            rest = tail;
            break;
        };
        if let Some(n) = numbers.next() {
            out.push_str(&if tail[..end].contains("2.2") { format!("{n:02}") } else { n.to_string() });
        }
        rest = &tail[end + 1..];
    }
    out + rest
}

/// Pictures of the ways a ship can take, beginning with north.
const WAYS: [(i32, i32, usize, usize); 6] = [
    (20, 0, 185, 536),
    (40, 9, 186, 538),
    (40, 29, 181, 539),
    (20, 40, 182, 541),
    (0, 29, 183, 540),
    (0, 9, 184, 537),
];

pub fn ships(cx: &Ctx, state: &State) -> Layout {
    let mut l = Layout::new(cx.t(187), (252, 238), WINDOW);
    let ships = cx.game.ships();
    let page = state.page.min(ships.len().saturating_sub(1));
    let on = scroll(&mut l, cx, 126, 102);
    let (w, h) = (on.w, on.h);
    if let Some(g) = l.groups.last_mut() {
        // Places on the scroll, whose corner is at (12, 26) or so.
        let (dx, dy) = (-(on.x), -(on.y));
        if let Some(s) = ships.get(page) {
            g.add(text(rect(42 + dx, 42 + dy, 120, 13), s.name.clone(), Font::Medium).brown());
            if cx.opt.ship_numbers {
                let n = format!("{}/{}", page + 1, ships.len());
                g.add(text(rect(168 + dx, 42 + dy, 40, 13), n, Font::Medium).right().brown());
            }
            let place = rect(138 + dx, 117 + dy, 0, 0);
            g.add(Item::new(place, Kind::Anchored { pic: Pic::Ship(12), tint: [255; 3] }));
            if let Some(e) = s.expedition {
                let at = rect(40 + dx, 61 + dy, 18, 18);
                for (i, (x, y, pic, tip)) in WAYS.into_iter().enumerate() {
                    if e.ways[i] {
                        let act = game(Action::ShipWay { ship: page, way: i as u8 });
                        g.add(icon(at.moved(x, y), Grey, pic, cx.t(tip), act));
                    }
                }
                if e.can_land {
                    let act = game(Action::ShipLand { ship: page });
                    g.add(icon(at.moved(20, 20), Grey, 187, cx.t(542), act));
                }
                let act = game(Action::ShipCancel { ship: page });
                g.add(icon(rect(w - 50, h - 52, 18, 18), Red, io::NO, cx.t(552), act));
            }
            let color = cx.game.players().get(cx.game.me()).map_or([255; 3], |p| p.color);
            let all = s.cargo.iter().flat_map(|(k, n)| (0..*n).map(move |_| *k));
            for (i, k) in all.take(51).enumerate() {
                let i = i as i32;
                let at = rect(40 + dx + i % 17 * 10, 130 + dy + i / 17 * 15, 0, 0);
                // People stand on the line on which the middle of goods lies.
                let y = if matches!(k, Kept::Job(_)) { 5 } else { 0 };
                let mut add = |pic, tint| _ = g.add(Item::new(at.moved(0, y), Kind::Anchored { pic, tint }));
                match k {
                    Kept::Good(good) => add(Pic::at_flag(good), [255; 3]),
                    Kept::Donkey => add(Pic::Map(2016), [255; 3]),
                    Kept::Job(job) => {
                        let person = |colored| Pic::Person { nation: cx.game.nation(), job, colored };
                        add(person(false), [255; 3]);
                        add(person(true), color);
                    }
                }
            }
        } else {
            g.add(text(rect(16, h / 2 - 7, w - 32, 13), cx.t(533), Font::Medium).center().brown());
        }
    }
    l.foot(18, 190, 30, 32).add(help(cx, 0, 0, 30, 32, Topic::Number(1004)));
    turn_page(&mut l, cx, (55, 193, 28), page, ships.len(), Some(528));
    let ship = ships.get(page);
    let g = l.foot(172, 193, 54, 26);
    let act = ship.map_or(Act::Nothing, |s| game(Action::GoTo(s.at)));
    let idle = ship.is_none() && cx.opt.grey_idle;
    g.add(icon(rect(0, 0, 27, 26), Grey, io::GO_TO_PLACE, cx.t(532), act).off_if(idle));
    if let Some(s) = ship {
        let act = s.target.map_or(Act::Nothing, |t| game(Action::GoTo(t)));
        g.add(icon(rect(27, 0, 27, 26), Grey, 178, cx.t(534), act).off_if(s.target.is_none()));
    }
    l
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_in_texts() {
        let line = "Letter: %ld/%ld - Time: %ld:%2.2ld:%2.2ld";
        assert_eq!(fill_numbers(line, &[3, 20, 1, 2, 59]), "Letter: 3/20 - Time: 1:02:59");
        assert_eq!(fill_numbers("100% sure", &[]), "100% sure");
        assert_eq!(fill_numbers("%d %d", &[1]), "1 ");
    }
}
