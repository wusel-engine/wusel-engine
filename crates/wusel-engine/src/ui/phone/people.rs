// SPDX-License-Identifier: GPL-3.0-or-later

//! The window of the settlers: how many of whom there are and are to be, and where one of them is.

use super::deeds::{CROWD, Deed, FIND, Order, Screen, What};
use super::make::{Make, leads};
use super::pages::is_seen;
use crate::ui::finder::VEHICLES;
use crate::ui::sidebars::Member;
use crate::ui::{Extra, Local};
use wusel_game::ids::settler;
use wusel_phone::icon::Icon;
use wusel_phone::page::{Bit, Block, Button, Row, Window};

/// The page of the panel with the specialists, and the one with the carriers.
const SPECIALISTS: usize = 30;

impl Make<'_> {
    /// How many of a trade there are, where the numbers are from.
    fn there(&self, stype: u16) -> u32 {
        if self.ui.sel.local { self.stats.local.get(&stype).copied().unwrap_or(0) } else { self.count(stype) }
    }

    /// In the middle of the view is land of the player's: new ones are made from the carriers there.
    fn on_own_land(&self) -> bool {
        let w = &self.g.world;
        self.ui.view_center.is_some_and(|p| w.inside(p) && w.owner[w.idx(p)] == self.ui.player)
    }

    fn trade(&mut self, stype: u16, may: bool) -> Row<Deed> {
        let what = What::Trade(stype);
        let mut row = Row::new(self.person(stype));
        row.picture = Some(self.settler(stype));
        row.value = self.there(stype).to_string().into();
        row.wanted = format!("{:+}", self.wanted(stype)).into();
        if may {
            row.less = Some(Deed::Want(what, -1, None));
            row.more = Some(Deed::Want(what, 1, None));
            row.exact = Some(Deed::Open(Screen::Amount(what)));
        }
        row
    }

    pub fn people(&mut self) -> Option<Window<Deed>> {
        let there = self.ui.behind(self.state, SPECIALISTS);
        let mut w = self.window(Screen::People, tr!("phone-people"));
        if !there {
            return Some(w);
        }
        let own = self.on_own_land();
        let may = own && !self.about.watches;
        let mut first = vec![self.trade(settler::DIGGER, may), self.trade(settler::BUILDER, may)];
        let mut carriers = Row::new(tr!("phone-carriers-stay"));
        carriers.picture = Some(self.settler(settler::CARRIER));
        carriers.value = self.there(settler::CARRIER).to_string().into();
        carriers.wanted = self.ui.snap.min_carriers.to_string().into();
        if !self.about.watches {
            carriers.less = Some(Deed::Want(What::Carriers, -1, None));
            carriers.more = Some(Deed::Want(What::Carriers, 1, None));
            carriers.exact = Some(Deed::Open(Screen::Amount(What::Carriers)));
        }
        first.insert(0, carriers);
        w.blocks.push(Block::Rows(first));
        let mut buttons = self.ui.container(SPECIALISTS).map(|c| c.controls.clone()).unwrap_or_default();
        buttons.retain(|k| matches!(k.kind, 2 | 3) && is_seen(self.ui, SPECIALISTS, k));
        buttons.sort_by_key(|k| (k.y, k.x));
        let mut all: Vec<u16> = Vec::new();
        for k in buttons {
            all.extend(self.ui.tip_spec.get(&k.tooltip).copied().filter(|t| !all.contains(t)));
        }
        w.blocks.push(Block::Title(tr!("phone-specialists-title").into()));
        let rows = all.into_iter().map(|t| self.trade(t, may)).collect();
        w.blocks.push(Block::Rows(rows));
        let about = if own { tr!("phone-people-free", n = self.ui.snap.free) } else { tr!("phone-people-where") };
        w.foot = vec![Bit::Words(about.into())];
        w.keys = vec![
            leads(Screen::Page(CROWD), tr!("phone-all-trades"), Icon::People),
            leads(Screen::Page(FIND), tr!("phone-find"), Icon::Find).dim(self.about.watches),
            Button::new(Deed::Order(Order::Idle), tr!("phone-idle"), Icon::Next).dim(!self.about.idle),
            self.here_or_all(),
        ];
        Some(w)
    }

    /// Where is somebody of this trade, or a vehicle?
    pub fn find(&mut self) -> Window<Deed> {
        let there = self.ui.behind(self.state, FIND);
        let mut w = self.window(Screen::Page(FIND), tr!("phone-find"));
        if !there {
            return w;
        }
        let mut buttons = self.ui.container(FIND).map(|c| c.controls.clone()).unwrap_or_default();
        buttons.retain(|k| is_seen(self.ui, FIND, k));
        buttons.sort_by_key(|k| (k.y / 16, k.x));
        let chosen = self.ui.sel.find;
        let mut who = Vec::new();
        let mut ways: [String; 3] = std::array::from_fn(|_| String::new());
        for k in &buttons {
            if let Some(stype) = self.ui.sought(k.id) {
                let picture = self.settler(stype);
                who.push(Button::new(Deed::Press(FIND, k.id), self.called(FIND, k), picture).on(chosen == stype));
            } else if let Some(way) = usize::from(k.id).checked_sub(1245).and_then(|n| ways.get_mut(n)) {
                *way = self.called(FIND, k);
            }
        }
        let others: Vec<Extra> = self.ui.extras.iter().filter(|e| matches!(e.local, Some(Local::Find(_)))).cloned().collect();
        for e in others {
            let Some(Local::Find(what)) = e.local else { continue };
            let picture = self.member(what.checked_sub(VEHICLES).map_or(Member::Settler(what), |v| Member::Vehicle(v as u8)));
            who.push(Button::new(Deed::Local(Local::Find(what)), e.tip.unwrap_or_default(), picture).on(e.on));
        }
        w.blocks.push(Block::Tiles(who));
        let icons = [Icon::Find, Icon::Eye, Icon::People];
        w.keys = (0u8..).zip(ways).zip(icons).map(|((n, text), icon)| Button::new(Deed::Find(n), text, icon).dim(chosen == 0)).collect();
        w
    }
}
