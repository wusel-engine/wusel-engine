// SPDX-License-Identifier: GPL-3.0-or-later

//! The window of the goods: what there is and how much there is to be, who gets what, and what is carried first.

use super::deeds::{Deed, ORDER, SHARES, Screen, TOOLS, WEAPONS, What};
use super::make::{Make, leads};
use wusel_game::game::PriorityMove;
use wusel_game::ids::settler;
use wusel_phone::icon::Icon;
use wusel_phone::page::{Bit, Block, Button, Row, Window};

/// One step of a share.
const STEP: i32 = 5;

impl Make<'_> {
    fn goods_window(&self, screen: Screen) -> Window<Deed> {
        let tabs = [
            (Screen::Stock, tr!("phone-tab-stock"), Icon::Goods),
            (Screen::Share, tr!("phone-tab-share"), Icon::Cart),
            (Screen::Order, tr!("phone-tab-order"), Icon::First),
        ];
        let mut w = self.window(screen, "");
        w.tabs = tabs.into_iter().map(|(s, text, icon)| Button::new(Deed::Tab(s), text, icon).on(s == screen)).collect();
        w
    }

    /// Only the land that is connected with what one sees, or all of it.
    pub fn here_or_all(&self) -> Button<Deed> {
        Button::new(Deed::Here, tr!("phone-here"), Icon::Eye).on(self.ui.sel.local)
    }

    pub fn stock(&mut self) -> Option<Window<Deed>> {
        let mut w = self.goods_window(Screen::Stock);
        let targets = self.g.tweaks.stock_targets;
        let mut rows = Vec::new();
        for good in self.ui.counted_goods() {
            let mut row = Row::new(self.ui.name_of_good(good));
            row.picture = Some(self.good(good));
            row.value = tr!("phone-free", n = self.ui.free_here(self.g, good)).into();
            if targets {
                let now = self.ui.target_of(good);
                let what = What::Target(good);
                row.wanted = if now == 0 { "∞".into() } else { now.to_string().into() };
                if !self.about.watches {
                    row.less = Some(Deed::Want(what, -1, None));
                    row.more = Some(Deed::Want(what, 1, None));
                    row.exact = Some(Deed::Open(Screen::Amount(what)));
                }
            }
            rows.push(row);
        }
        w.blocks.push(Block::Rows(rows));
        if targets {
            w.foot = vec![Bit::Words(tr!("phone-target-about").into())];
        }
        w.keys = vec![
            leads(Screen::Page(TOOLS), tr!("phone-tools"), Icon::Tool).dim(self.about.watches),
            leads(Screen::Page(WEAPONS), tr!("phone-weapons"), Icon::Sword).dim(self.about.watches),
            self.here_or_all(),
        ];
        Some(w)
    }

    /// Which workshop gets how much of a good.
    pub fn share(&mut self) -> Option<Window<Deed>> {
        let there = self.ui.behind(self.state, SHARES);
        let mut w = self.goods_window(Screen::Share);
        if !there {
            return Some(w);
        }
        let buttons = self.ui.container(SHARES).map(|c| c.controls.clone()).unwrap_or_default();
        let mut goods = Vec::new();
        for k in buttons.iter().filter(|k| k.kind == 2 && k.width == 32) {
            let Some(&good) = self.ui.button_good.get(&k.image) else { continue };
            if self.ui.ctl_ref(SHARES, k.id).is_some_and(|s| s.disabled || s.hidden) {
                continue;
            }
            let picture = self.good(good);
            goods.push(Button::new(Deed::Press(SHARES, k.id), self.ui.name_of_good(good), picture).on(good == self.ui.sel.dist_good));
        }
        w.blocks.push(Block::Choices(goods));
        let mut rows = Vec::new();
        for (track, btype, part) in self.ui.snap.dist_rows.clone() {
            let mut row = Row::new(self.ui.building_name(btype));
            row.picture = self.house(btype);
            row.wanted = format!("{part} %").into();
            if !self.about.watches {
                row.less = Some(Deed::Slide(SHARES, track, i32::from(part) - STEP));
                row.more = Some(Deed::Slide(SHARES, track, i32::from(part) + STEP));
            }
            rows.push(row);
        }
        w.blocks.push(Block::Rows(rows));
        w.foot = vec![Bit::Words(tr!("phone-share-about").into())];
        Some(w)
    }

    /// What is carried first.
    pub fn order(&mut self) -> Option<Window<Deed>> {
        let there = self.ui.behind(self.state, ORDER);
        let mut w = self.goods_window(Screen::Order);
        if !there {
            return Some(w);
        }
        let chosen = self.ui.sel.trp_good;
        let mut rows = Vec::new();
        for (n, good) in self.ui.snap.trp_goods.clone().into_iter().filter(|g| *g != 0).enumerate() {
            let mut row = Row::new(format!("{}. {}", n + 1, self.ui.name_of_good(good)));
            (row.picture, row.deed, row.on) = (Some(self.good(good)), Some(Deed::RankGood(good)), good == chosen);
            rows.push(row);
        }
        w.blocks.push(Block::Rows(rows));
        let key = |to: PriorityMove, text: String, icon: Icon| Button::new(Deed::Rank(to), text, icon).dim(chosen == 0 || self.about.watches);
        w.keys = vec![
            key(PriorityMove::Top, tr!("phone-top"), Icon::First),
            key(PriorityMove::Up, tr!("phone-up"), Icon::Plus).repeats(),
            key(PriorityMove::Down, tr!("phone-down"), Icon::Minus).repeats(),
            key(PriorityMove::Bottom, tr!("phone-bottom"), Icon::Empty),
        ];
        Some(w)
    }

    /// More than one at a time, all, or none.
    pub fn amount(&mut self, what: What) -> Option<Window<Deed>> {
        let name = match what {
            What::Target(good) => self.ui.name_of_good(good),
            What::Trade(stype) => self.person(stype),
            What::Carriers => tr!("phone-carriers-stay"),
        };
        let (picture, now) = match what {
            What::Target(good) => (self.good(good), self.ui.target_of(good).to_string()),
            What::Trade(stype) => (self.settler(stype), self.wanted(stype).to_string()),
            What::Carriers => (self.settler(settler::CARRIER), self.ui.snap.min_carriers.to_string()),
        };
        let endless = matches!(what, What::Target(_)) && now == "0";
        let mut w = self.window(Screen::Amount(what), name.as_str());
        let row = Row { picture: Some(picture), wanted: if endless { "∞".into() } else { now.into() }, ..Row::new(name) };
        w.blocks.push(Block::Rows(vec![row]));
        let mut steps: Vec<(i32, Option<i32>, &str)> = vec![(0, Some(0), "0"), (-5, None, "-5"), (-1, None, "-1"), (1, None, "+1"), (5, None, "+5")];
        match what {
            // (there "none" means that whatever can be made is made)
            What::Target(_) => steps[0] = (0, Some(100), "∞"),
            What::Trade(_) => {}
            What::Carriers => steps.push((0, Some(100), "∞")),
        }
        w.keys = steps.into_iter().map(|(by, all, text)| Button::plain(Deed::Want(what, by, all), text).repeats()).collect();
        Some(w)
    }

    /// So many more of a trade are to come, those on their way counted.
    pub fn wanted(&self, stype: u16) -> i32 {
        let of = |all: &std::collections::HashMap<u16, i16>| i32::from(all.get(&stype).copied().unwrap_or(0));
        of(&self.ui.snap.want) + of(&self.ui.snap.converting)
    }
}
