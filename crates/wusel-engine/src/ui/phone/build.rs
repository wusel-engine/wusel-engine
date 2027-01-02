// SPDX-License-Identifier: GPL-3.0-or-later

//! The window with the houses one can build, and the way to the building sites.

use super::deeds::{Deed, HOUSES, ORNAMENTS, Order, Screen};
use super::make::{Make, leads};
use crate::keys::Own;
use crate::ui::short::MATERIAL;
use std::collections::HashMap;
use wusel_game::dark::set;
use wusel_game::entity::Kind;
use wusel_game::ids::building;
use wusel_input::action::Action;
use wusel_phone::icon::Icon;
use wusel_phone::page::{Bit, Block, Button, Window};

/// The page whose houses have the ornaments beside them.
const TOWN: u8 = 3;

impl Make<'_> {
    /// The houses of a page that the player's people can build.
    fn houses(&self, tab: u8) -> Vec<u16> {
        let mut all = HOUSES.get(usize::from(tab)).map(|p| self.ui.houses_on(*p)).unwrap_or_default();
        if self.ui.dark {
            all.retain(|b| set::house(*b).is_some());
        }
        all
    }

    fn tiles(&mut self, tab: u8) -> Vec<Button<Deed>> {
        let me = self.ui.player;
        let mut counts = HashMap::<u16, [u32; 2]>::new();
        for e in self.g.entities.of(me).filter(|e| e.alive && e.owner == me) {
            if let Kind::Building(b) = &e.kind {
                counts.entry(building::plain(b.btype)).or_default()[usize::from(b.site.is_some())] += 1;
            }
        }
        let mana = self.g.players.get(usize::from(me.saturating_sub(1))).map_or(0, |p| p.mana);
        let mut all = Vec::new();
        for btype in self.houses(tab) {
            let picture = self.house(btype).unwrap_or(Icon::Build.into());
            let number = match counts.get(&btype) {
                None => String::new(),
                Some([0, sites]) => format!("+{sites}"),
                Some([there, 0]) => there.to_string(),
                Some([there, sites]) => format!("{there} +{sites}"),
            };
            let dear = set::house(btype).is_some_and(|h| self.ui.dark && h.mana > mana);
            let tile = Button::new(Deed::House(btype), self.ui.building_name(btype), picture);
            all.push(tile.number(number).on(self.ui.selected_building == Some(btype)).dim(dear));
        }
        all
    }

    /// What the one in hand costs.
    fn costs(&mut self) -> Vec<Bit> {
        let words = |t: String| Bit::Words(t.into());
        let Some(btype) = self.ui.selected_building else { return vec![words(tr!("phone-build-which"))] };
        let name = self.ui.building_name(btype);
        let mut all = vec![words(tr!("phone-costs", house = &name))];
        if let Some(h) = set::house(btype).filter(|_| self.ui.dark) {
            all.extend([Bit::Picture(Icon::Spell.into()), words(h.mana.to_string())]);
        } else {
            // (a shipyard and a port are there once for each direction)
            let one = match btype {
                31 => 58,
                32 => 52,
                b => b,
            };
            let costs = self.g.building_info(self.ui.tribe, one).map_or([0; 3], |i| [i.boards, i.stone, i.gold]);
            for (good, n) in MATERIAL.into_iter().zip(costs).filter(|c| c.1 > 0) {
                all.extend([Bit::Picture(self.good(good)), words(n.to_string())]);
            }
        }
        all.push(words(format!("·  {}", tr!("phone-build-tap"))));
        all
    }

    pub fn build(&mut self, tab: u8) -> Option<Window<Deed>> {
        if self.about.watches {
            return None;
        }
        let names = [
            (tr!("phone-tab-basic"), Icon::Tool),
            (tr!("phone-tab-metal"), Icon::Ammo),
            (tr!("phone-tab-food"), Icon::Goods),
            (tr!("phone-tab-town"), Icon::Home),
            (tr!("phone-tab-army"), Icon::Sword),
        ];
        let there: Vec<u8> = (0..ORNAMENTS).filter(|t| !self.houses(*t).is_empty()).collect();
        let tab = if there.contains(&tab) { tab } else { *there.first()? };
        self.state.tab = tab;
        let mut w = self.window(Screen::Build(tab), if there.len() > 1 { String::new() } else { tr!("phone-build") });
        if there.len() > 1 {
            let those = (0u8..).zip(names).filter(|t| there.contains(&t.0));
            w.tabs = those.map(|(n, (text, icon))| Button::new(Deed::Tab(Screen::Build(n)), text, icon).on(n == tab)).collect();
        }
        let mut tiles = self.tiles(tab);
        if tab == TOWN && !self.houses(ORNAMENTS).is_empty() {
            tiles.push(leads(Screen::Build(ORNAMENTS), tr!("phone-ornaments"), Icon::Flag));
        }
        w.blocks.push(Block::Tiles(tiles));
        let own = |own: Own, text: String, icon: Icon| Button::new(Deed::Order(Order::Own(own)), text, icon);
        w.blocks.push(Block::Title(tr!("phone-sites").into()));
        w.blocks.push(Block::Tiles(vec![
            Button::new(Deed::Order(Order::Act(Action::RepeatBuilding)), tr!("phone-build-again"), Icon::Again),
            own(Own::TakeBack, tr!("phone-undo"), Icon::Undo),
            own(Own::GiveAgain, tr!("phone-redo"), Icon::Redo),
            own(Own::AllSites, tr!("phone-all-sites"), Icon::Choose),
            own(Own::Site { back: true }, tr!("phone-site-previous"), Icon::Previous),
            own(Own::Site { back: false }, tr!("phone-site-next"), Icon::Next),
            own(Own::Needy, tr!("phone-needy"), Icon::Find),
        ]));
        w.foot = self.costs();
        Some(w)
    }

    /// The page beside the town's.
    pub fn ornaments(&mut self) -> Option<Window<Deed>> {
        let tiles = self.tiles(ORNAMENTS);
        if tiles.is_empty() || self.about.watches {
            return None;
        }
        let mut w = self.window(Screen::Build(ORNAMENTS), tr!("phone-ornaments"));
        w.blocks.push(Block::Tiles(tiles));
        w.foot = self.costs();
        Some(w)
    }
}
