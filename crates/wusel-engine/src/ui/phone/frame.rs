// SPDX-License-Identifier: GPL-3.0-or-later

//! What is always there: the numbers, the groups, the large buttons, and what cannot wait.

use super::deeds::{Deed, Mode, ORNAMENTS, Order, Screen};
use super::make::Make;
use super::pages;
use crate::keys::Own;
use crate::ui::{Context, crush, news, script};
use wusel_game::ids::good;
use wusel_input::action::Action;
use wusel_phone::icon::Icon;
use wusel_phone::page::{Block, Button, Page, Window};

/// So many groups have room at the left edge; the others are in their window.
const GROUPS: usize = 4;

impl Make<'_> {
    pub fn page(mut self) -> Page<Deed> {
        self.settle();
        let mut page = Page { counts: self.counts(), corner: self.corner(), thumbs: self.thumbs(), ..Page::default() };
        let bands = self.ui.banded(self.g);
        for b in bands.iter().take(GROUPS) {
            let picture = b.who.map_or(Icon::Group.into(), |who| self.member(who));
            page.groups.push(Button::new(Deed::Group(b.n), b.count.to_string(), picture).number(b.n.to_string()));
        }
        if bands.len() > GROUPS {
            page.all_groups = Some(Button::new(Deed::Thumb(Screen::Groups), format!("+{}", bands.len() - GROUPS), Icon::Group));
        }
        page.window = self.open_window();
        if page.window.is_none() {
            page.news = self.cannot_wait();
            page.card = self.card();
        }
        page
    }

    /// Others are selected now than a moment ago, or the panel has to show them again.
    fn settle(&mut self) {
        if self.state.chosen != self.ui.units {
            if self.ui.units.iter().any(|u| !self.state.chosen.contains(u)) {
                (self.state.mode, self.state.append) = (Mode::Do, false);
            }
            self.state.adding &= !self.ui.units.is_empty();
            self.state.chosen = self.ui.units.clone();
        }
        let free = self.state.window.is_none() && !self.ui.asks() && self.ui.question.is_none() && !self.ui.in_mode();
        if free && self.ui.context == Context::None && self.ui.selected_building.is_none() {
            self.ui.ahead_again(self.state);
        }
    }

    fn counts(&mut self) -> Vec<(wusel_phone::page::Picture, wusel_phone::page::Words)> {
        let me = self.ui.player;
        let people: u32 = self.stats.settlers.iter().filter(|(k, _)| k.0 == me).map(|(_, n)| n).sum();
        let mut all: Vec<_> = [good::BOARD, good::STONE].map(|g| (self.good(g), self.goods(g).to_string().into())).into();
        all.push((Icon::Settler.into(), people.to_string().into()));
        all
    }

    fn corner(&self) -> Vec<Button<Deed>> {
        let notes = self.ui.script.messages.iter().filter(|m| !m.done && !m.hidden && !m.passing).count();
        let news = notes + self.ui.news.chat.len().saturating_sub(self.ui.news.read);
        let number = if news > 0 { news.to_string() } else { String::new() };
        let on = |s: Screen| self.state.root() == Some(s);
        vec![
            Button::new(Deed::Thumb(Screen::Messages), "", Icon::Letter).number(number).on(on(Screen::Messages)),
            Button::new(Deed::Thumb(Screen::Menu), "", Icon::Menu).on(on(Screen::Menu)),
        ]
    }

    fn thumbs(&self) -> Vec<Button<Deed>> {
        let all = [
            (Screen::Numbers(0), tr!("phone-numbers"), Icon::Chart),
            (Screen::Stock, tr!("phone-goods"), Icon::Goods),
            (Screen::People, tr!("phone-people"), Icon::Settler),
            (Screen::Build(self.state.tab), tr!("phone-build"), Icon::Build),
        ];
        let root = self.state.root();
        let button = |(screen, text, icon)| {
            let build = matches!(screen, Screen::Build(_));
            let on = root.is_some_and(|r| super::same_thumb(r, screen)) || build && self.ui.selected_building.is_some();
            Button::new(Deed::Thumb(screen), text, icon).on(on).dim(build && self.about.watches)
        };
        all.map(button).into()
    }

    /// In the middle of the upper edge. An attack is red.
    fn cannot_wait(&self) -> Vec<Button<Deed>> {
        let mut all = Vec::new();
        let s = &self.ui.script;
        let told = |text: String, icon: Icon| Button { deed: None, ..Button::new(Deed::Close, text, icon) };
        if let Some(text) = &s.banner {
            all.push(Button::new(Deed::End, text.as_str(), Icon::Flag));
        }
        if s.asked.as_ref().is_some_and(|a| !a.done) {
            all.push(Button::new(Deed::Thumb(Screen::Asked), tr!("phone-question"), Icon::Chat));
        }
        let fight = |m: &&script::Msg| news::sort_of(m.kind) == news::FIGHT && m.kind != 0 && !m.done && !m.hidden;
        if let Some((n, m)) = s.messages.iter().enumerate().rev().find(|(_, m)| fight(m)) {
            all.push(Button::new(Deed::Message(n), m.text.as_str(), Icon::Fight).on(true));
        }
        if self.about.paused {
            all.push(Button::new(Deed::Order(Order::Act(Action::Pause)), tr!("phone-paused"), Icon::Play).dim(!self.about.may_speed));
        }
        if let Some((minutes, _)) = s.ahead {
            all.push(told(tr!("minutes-ahead", n = minutes), Icon::Faster));
        } else if let Some(speed) = &s.speed {
            all.push(told(speed.clone(), Icon::Faster));
        }
        if let Some(target) = s.clock {
            all.push(told(script::clock_text(target, s.tick).0, Icon::Clock));
        }
        all
    }

    fn open_window(&mut self) -> Option<Window<Deed>> {
        if self.ui.question.is_some() {
            return Some(self.crush_question());
        }
        if self.ui.asks() {
            return Some(self.panel_page(super::deeds::LEAVING));
        }
        let window = match self.state.window? {
            Screen::Build(ORNAMENTS) => self.ornaments(),
            Screen::Build(tab) => self.build(tab),
            Screen::Stock => self.stock(),
            Screen::Share => self.share(),
            Screen::Order => self.order(),
            Screen::People => self.people(),
            Screen::Numbers(n) => self.numbers(n),
            Screen::Menu => self.menu(),
            Screen::Messages => self.messages(),
            Screen::Task => self.task(),
            Screen::Signals => self.signals(),
            Screen::View => self.view(),
            Screen::Jump => self.jump(),
            Screen::Groups => self.groups(),
            Screen::Choose => self.choose(),
            Screen::Spells => self.spells(),
            Screen::Units | Screen::House => self.selected_page(),
            Screen::Page(super::deeds::FIND) => Some(self.find()),
            Screen::Page(super::deeds::PLAYERS) => Some(self.players()),
            Screen::Page(page) => Some(self.panel_page(page)),
            Screen::Amount(what) => self.amount(what),
            Screen::Asked => self.asked(),
            Screen::Sure => self.sure(),
        };
        if window.is_none() {
            // (what it was about is gone)
            self.state.window = None;
            self.state.back.clear();
        }
        window
    }

    fn crush_question(&mut self) -> Window<Deed> {
        let words = pages::words(self.ui, crush::PAGE);
        let mut w = Window { back: None, ..self.window(Screen::Sure, tr!("phone-demolish")) };
        w.blocks = words.into_iter().map(|t| Block::Text(t.into())).collect();
        w.blocks.push(Block::Choices(vec![Button::plain(Deed::Order(Order::Own(Own::AskCrush)), tr!("phone-ask-always")).on(crate::options::value("ask_crush") == 0)]));
        w.keys = vec![Button::new(Deed::Crushed(false), tr!("phone-no"), Icon::Cross), Button::new(Deed::Crushed(true), tr!("phone-demolish"), Icon::Crush)];
        w
    }

    /// Something of ours that the panel does not ask about.
    fn sure(&mut self) -> Option<Window<Deed>> {
        let question = self.state.sure.as_ref()?.0.clone();
        let mut w = Window { back: None, ..self.window(Screen::Sure, tr!("phone-destroy")) };
        w.blocks = vec![Block::Text(question.into())];
        w.keys = vec![Button::new(Deed::Back, tr!("phone-no"), Icon::Cross), Button::new(Deed::Yes, tr!("phone-destroy"), Icon::Crush)];
        Some(w)
    }

    /// What a script asks.
    fn asked(&mut self) -> Option<Window<Deed>> {
        let a = self.ui.script.asked.as_ref().filter(|a| !a.done)?.asked.clone();
        let mut w = self.window(Screen::Asked, a.who);
        w.blocks.push(Block::Text(a.text.into()));
        if let Some(left) = a.left {
            w.blocks.push(Block::Text(script::hms(left.into()).into()));
        }
        w.keys = (0u8..).zip(a.answers).map(|(n, text)| Button::plain(Deed::Answer(n), text)).collect();
        Some(w)
    }

    /// The groups: choose one, make one of those who are selected, or take one along.
    fn groups(&mut self) -> Option<Window<Deed>> {
        let mut w = self.window(Screen::Groups, tr!("ui-army-title"));
        let bands = self.ui.banded(self.g);
        let some = !self.ui.units.is_empty();
        let mut there = Vec::new();
        for b in &bands {
            let picture = b.who.map_or(Icon::Group.into(), |who| self.member(who));
            let text = tr!("ui-group-of", number = b.n, count = b.count);
            there.push(Button::new(Deed::Group(b.n), text, picture).number(format!("{} %", b.percent)));
        }
        if there.is_empty() {
            w.blocks.push(Block::Text(tr!("phone-no-groups").into()));
        } else {
            w.blocks.push(Block::Tiles(there));
        }
        if some && !self.about.watches {
            let has = |n: u8| bands.iter().any(|b| b.n == n);
            w.blocks.push(Block::Title(tr!("phone-group-make").into()));
            w.blocks.push(Block::Choices((1..=9).map(|n| Button::plain(Deed::MakeGroup(n), n.to_string()).on(has(n))).collect()));
            if !bands.is_empty() {
                w.blocks.push(Block::Title(tr!("phone-group-add").into()));
                w.blocks.push(Block::Choices(bands.iter().map(|b| Button::plain(Deed::AddGroup(b.n), b.n.to_string())).collect()));
            }
        }
        w.keys = vec![Button::new(Deed::Order(Order::Act(Action::SelectSoldiers)), tr!("phone-all-soldiers"), Icon::People).dim(self.about.watches)];
        Some(w)
    }
}
