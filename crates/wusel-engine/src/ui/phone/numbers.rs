// SPDX-License-Identifier: GPL-3.0-or-later

//! The window of the statistics: soldiers, land, settlers and goods over the whole match.

use super::deeds::{Deed, Screen};
use super::make::Make;
use crate::ui::{Local, script};
use wusel_match::chronicle::Number;
use wusel_phone::icon::Icon;
use wusel_phone::page::{Block, Button, Curve, Window};

const ALL: [Number; 4] = [Number::Soldiers, Number::Land, Number::Settlers, Number::Goods];

impl Make<'_> {
    pub fn numbers(&mut self, which: u8) -> Option<Window<Deed>> {
        let mut w = self.window(Screen::Numbers(which), "");
        let tabs = [
            (tr!("phone-tab-soldiers"), Icon::Sword),
            (tr!("phone-tab-land"), Icon::Flag),
            (tr!("phone-tab-settlers"), Icon::Settler),
            (tr!("phone-tab-goods"), Icon::Goods),
        ];
        w.tabs = (0u8..).zip(tabs).map(|(n, (text, icon))| Button::new(Deed::Tab(Screen::Numbers(n)), text, icon).on(n == which)).collect();
        let number = ALL.get(usize::from(which)).copied()?;
        let chronicle = self.about.running.chronicle();
        let mut curves = Vec::new();
        for line in self.ui.compared.iter().filter(|l| l.team.is_some() || self.ui.may_see(self.g, l.at)) {
            let mut points: Vec<u32> = Vec::new();
            for p in &line.players {
                for (n, (_, value)) in chronicle.curve(*p as u8 + 1, number).enumerate() {
                    match points.get_mut(n) {
                        Some(sum) => *sum += value,
                        None => points.push(value),
                    }
                }
            }
            let name = match line.team {
                Some(team) => tr!("lobby-team", team = team),
                None => self.ui.player_name(self.g, line.at as u8 + 1),
            };
            let [r, g, b] = self.ui.worn.rgb(line.at as u8);
            curves.push(Curve {
                color: [r, g, b, 255],
                name: format!("{name}  {}", points.last().copied().unwrap_or(0)).into(),
                points: points.into_iter().map(|n| n as f32).collect(),
            });
        }
        if curves.iter().all(|c| c.points.len() < 2) {
            w.blocks.push(Block::Text(tr!("phone-numbers-soon").into()));
        } else {
            let most = curves.iter().flat_map(|c| &c.points).fold(0.0f32, |a, b| a.max(*b));
            let now = script::hms(script::game_seconds(self.ui.script.tick));
            w.blocks.push(Block::Graph { curves, most: (most as u32).to_string().into(), ends: [script::hms(0).into(), now.into()] });
        }
        if crate::options::may_compare() {
            w.keys = vec![Button::new(Deed::Local(Local::Standing), tr!("phone-standing"), Icon::Chart)];
        }
        Some(w)
    }
}
