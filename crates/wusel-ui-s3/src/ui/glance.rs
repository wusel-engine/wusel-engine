// SPDX-License-Identifier: GPL-3.0-or-later

//! The bar in the upper right corner of the land: settlers without work, the stocks the player
//! has chosen and the time. Pressing it opens a list with everything that can be counted and with
//! ready sets; the right button leads to what is counted. Numbers can be pulled to another place.

use super::Ui;
use crate::{
    game::{Action, Counted, Counter, Game, Good, Settler},
    geom::{Rect, rect},
    item::{Act, Button, Item, Kind, title},
    look::{Font, Pic},
    pages::{Ctx, Page},
    paint::{Painter, WHITE},
    words::Word,
};
use wusel_gpu::rows;
use wusel_players::glance::{self, Area, Room, Sizes};

/// What there is of it in one picture.
pub(super) struct Glance {
    pub bar: Rect,
    sign: Area,
    pub list: Option<Rect>,
    pub items: Vec<Item>,
    /// Where the numbers are, those of the list, too: first those of the bar.
    counted: Vec<(Rect, Counted)>,
    in_bar: usize,
    /// All that is chosen, in its order, whether there is room for it or not.
    pub shown: Vec<Counted>,
}

fn place([x, y, w, h]: Area) -> Rect {
    rect(x, y, w, h)
}

/// Hours, minutes and seconds.
pub(super) fn time(seconds: u32) -> String {
    format!("{:02}:{:02}:{:02}", seconds / 3600, seconds / 60 % 60, seconds % 60)
}

fn name(cx: &Ctx, what: Counted) -> String {
    match what {
        Counted::Carriers => cx.word(Word::IdleCarriers).to_string(),
        Counted::Diggers => cx.word(Word::IdleDiggers).to_string(),
        Counted::Builders => cx.word(Word::IdleBuilders).to_string(),
        Counted::Workers => cx.word(Word::IdleWorkers).to_string(),
        Counted::Soldiers => cx.word(Word::Soldiers).to_string(),
        Counted::Strength => cx.word(Word::StrengthAbroad).to_string(),
        Counted::Good(good) => cx.good_name(good).to_string(),
    }
}

fn picture(cx: &Ctx, c: &Counter, on: Option<bool>) -> Kind {
    let figure = |kind| cx.settler_pic(kind, cx.game.people());
    let pic = match c.what {
        Counted::Carriers => figure(Settler::Bearer),
        Counted::Diggers => figure(Settler::Digger),
        Counted::Builders => figure(Settler::Bricklayer),
        Counted::Workers => figure(Settler::Smith),
        Counted::Soldiers => figure(Settler::SwordsmanL1),
        Counted::Strength => cx.good_pic(Good::Sword),
        Counted::Good(good) => cx.good_pic(good),
    };
    Kind::Count { pic, n: c.n, on }
}

impl Glance {
    pub fn covers(&self, x: i32, y: i32) -> bool {
        self.bar.contains(x, y) || self.list.is_some_and(|l| l.contains(x, y))
    }

    /// What the number at a point counts.
    pub fn at(&self, x: i32, y: i32) -> Option<Counted> {
        self.counted.iter().rev().find(|c| c.0.contains(x, y)).map(|c| c.1)
    }

    /// Which number of the bar is at a point.
    pub fn number(&self, x: i32, y: i32) -> Option<usize> {
        let of_list = self.list.is_some_and(|l| l.contains(x, y));
        self.counted[..self.in_bar].iter().position(|c| !of_list && c.0.contains(x, y))
    }

    /// Over the items, while one is pulled: which one, and where it would go.
    pub fn paint_pull(&self, p: &mut Painter, from: usize, at: (i32, i32)) {
        let to = self.number(at.0, at.1).filter(|to| *to != from);
        for (i, shade) in [(Some(from), super::GOLD), (to, WHITE)] {
            if let Some((cell, _)) = i.and_then(|i| self.counted[..self.in_bar].get(i)) {
                p.frame(cell.inset(1), 1, shade);
            }
        }
    }

    /// Under the items.
    pub fn paint(&self, p: &mut Painter) {
        // (as a window that comes from the corner)
        p.tiled(Pic::Cloth, self.bar, [255; 4]);
        p.frame(rect(self.bar.x, self.bar.y - 2, self.bar.w + 2, self.bar.h + 2), 1, super::GOLD);
        for line in glance::sign(self.sign) {
            p.fill(place(line), [WHITE[0], WHITE[1], WHITE[2], 255]);
        }
        if let Some(list) = self.list {
            super::paint_window(p, list);
        }
    }
}

impl Ui {
    /// Not where a window has the whole view.
    pub(super) fn glance(&self, game: &dyn Game) -> Option<Glance> {
        if self.small && self.page.is_some() || self.page == Some(Page::End) {
            return None;
        }
        let all = game.counters()?;
        let (cx, free, size) = (self.ctx(game), self.free(), self.picture_size());
        // (in small views with room for a finger)
        let (pic, gap) = if self.small { (28, 6) } else { (size.px(24), 3) };
        let sizes = Sizes { pic, gap };
        let wide = |font, text: &str| self.look.width(font, size, text);
        let mut shown: Vec<&Counter> = all.iter().filter(|c| c.shown.is_some()).collect();
        shown.sort_by_key(|c| c.shown);
        let numbers: Vec<i32> = shown.iter().map(|c| wide(Font::Text, &c.n.to_string()).max(wide(Font::Text, "00"))).collect();
        let people = shown.iter().take_while(|c| c.what.is_person()).count();
        let in_order: Vec<Counted> = shown.iter().map(|c| c.what).collect();
        let clock = time(game.status().time);
        let room = Room { right: free.right(), top: free.y, width: free.w, height: free.h };
        // (letters differ in width: it is not to tremble)
        let bar = glance::bar(room, sizes, &numbers, people, wide(Font::Title, "00:00:00"));
        let press = |at: Area, label: String, tip: &str| {
            Item::new(place(at), Kind::Button(Button { label, plain: true, ..Button::default() })).tip(tip).act(Act::Counting)
        };
        let help = cx.word(Word::WhatToCount);
        let mut items = vec![press(bar.sign, String::new(), help)];
        let mut counted: Vec<(Rect, Counted)> = bar.cells.iter().map(|at| place(*at)).zip(shown.iter().map(|c| c.what)).collect();
        for (at, c) in bar.cells.iter().zip(shown) {
            items.push(Item::new(place(*at), picture(&cx, c, None)).tip(name(&cx, c.what)).act(Act::Counting));
        }
        let in_bar = counted.len();
        items.extend(bar.time.map(|at| press(at, clock, help)));
        let list = self.counting.then(|| {
            let (sets, keep) = game.counter_sets();
            let line = self.look.height(Font::Text, size);
            let words: Vec<(String, Action)> = (sets.into_iter().map(|s| (s.name, Action::CountAll(s.all))))
                .chain(keep.map(|label| (label, Action::KeepCounters)))
                .collect();
            let widths: Vec<i32> = words.iter().map(|w| wide(Font::Title, &w.0) + 12).collect();
            let high = if self.small { 24 } else { line + 6 };
            let foot = |width: i32| rows::flow((0, 0), width, &widths, high, 4);
            let least = foot(free.w.min(size.px(200)) - 20).1;
            let below = Room { top: free.y + bar.area[3] + 4, height: free.h - bar.area[3] - 8 - least, right: free.right() - 4, width: free.w - 8 };
            let (people, goods): (Vec<&Counter>, Vec<&Counter>) = all.iter().partition(|c| c.what.is_person());
            let cell = |pic: i32| (pic + size.px(12), pic + self.look.height(Font::Small, size) + 4);
            let edge = Sizes { gap: 5, ..sizes };
            let with = |pic: i32| glance::list(below, edge, cell(pic), line, people.len(), goods.len());
            // (in the smallest views smaller)
            let mut list = Some(with(pic)).filter(|l| l.area[3] <= below.height).unwrap_or_else(|| with(pic * 3 / 4));
            let (buttons, high) = foot(list.area[2] - 10);
            let end = list.area[1] + list.area[3];
            list.area[3] += if high > 0 { high + 5 } else { 0 };
            items.push(title(place(list.head), help).font(Font::Text));
            for (at, c) in list.cells.iter().zip(people.into_iter().chain(goods)) {
                let act = Act::Game(Action::Count { what: c.what, shown: c.shown.is_none() });
                items.push(Item::new(place(*at), picture(&cx, c, Some(c.shown.is_some()))).tip(name(&cx, c.what)).act(act));
                counted.push((place(*at), c.what));
            }
            for ([x, y, w, h], (label, action)) in buttons.into_iter().zip(words) {
                let at = rect(list.area[0] + 5 + x, end + y, w, h);
                items.push(Item::new(at, Kind::Button(Button { label, ..Button::default() })).act(Act::Game(action)));
            }
            place(list.area)
        });
        Some(Glance { bar: place(bar.area), sign: bar.sign, list, items, counted, in_bar, shown: in_order })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hours_too() {
        assert_eq!(time(0), "00:00:00");
        assert_eq!(time(3 * 3600 + 25 * 60 + 45), "03:25:45");
    }
}
