// SPDX-License-Identifier: GPL-3.0-or-later

//! The bar in the upper right corner of the land: settlers without work, the stocks the player
//! has chosen and the time. Pressing it opens a list with everything that can be counted; the
//! right button leads to what is counted.

use super::Ui;
use crate::{
    game::{Action, Counted, Counter, Game, Settler},
    geom::{Rect, rect},
    item::{Act, Button, Item, Kind, title},
    look::Font,
    pages::{Ctx, Page},
    paint::{Painter, WHITE},
    words::Word,
};
use wusel_players::glance::{self, Area, Room, Sizes};

/// What there is of it in one picture.
pub(super) struct Glance {
    pub bar: Rect,
    sign: Area,
    pub list: Option<Rect>,
    pub items: Vec<Item>,
    /// Where the numbers are, those of the list, too.
    counted: Vec<(Rect, Counted)>,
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

    /// Under the items.
    pub fn paint(&self, p: &mut Painter) {
        p.fill(self.bar, [0, 0, 0, 120]);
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
        let shown: Vec<&Counter> = all.iter().filter(|c| c.shown).collect();
        let numbers: Vec<i32> = shown.iter().map(|c| wide(Font::Text, &c.n.to_string()).max(wide(Font::Text, "00"))).collect();
        let people = shown.iter().filter(|c| c.what.is_person()).count();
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
        items.extend(bar.time.map(|at| press(at, clock, help)));
        let list = self.counting.then(|| {
            let below = Room { top: free.y + bar.area[3] + 4, height: free.h - bar.area[3] - 8, right: free.right() - 4, width: free.w - 8 };
            let (people, goods): (Vec<&Counter>, Vec<&Counter>) = all.iter().partition(|c| c.what.is_person());
            let cell = |pic: i32| (pic + size.px(12), pic + self.look.height(Font::Small, size) + 4);
            let edge = Sizes { gap: 5, ..sizes };
            let line = self.look.height(Font::Text, size);
            let with = |pic: i32| glance::list(below, edge, cell(pic), line, people.len(), goods.len());
            // (in the smallest views smaller)
            let list = Some(with(pic)).filter(|l| l.area[3] <= below.height).unwrap_or_else(|| with(pic * 3 / 4));
            items.push(title(place(list.head), help).font(Font::Text));
            for (at, c) in list.cells.iter().zip(people.into_iter().chain(goods)) {
                let act = Act::Game(Action::Count { what: c.what, shown: !c.shown });
                items.push(Item::new(place(*at), picture(&cx, c, Some(c.shown))).tip(name(&cx, c.what)).act(act));
                counted.push((place(*at), c.what));
            }
            place(list.area)
        });
        Some(Glance { bar: place(bar.area), sign: bar.sign, list, items, counted })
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
