// SPDX-License-Identifier: GPL-3.0-or-later

//! The menu of a match and the windows it leads to: messages, task, players, signals, the view, and the way to
//! certain buildings.

use super::deeds::{Deed, Order, PLAYERS, Screen};
use super::make::{Make, leads};
use crate::keys::Own;
use crate::options;
use crate::ui::{Local, script};
use wusel_game::dark::set;
use wusel_game::entity::Kind;
use wusel_game::ids::building;
use wusel_input::action::Action;
use wusel_match::signals::Signal;
use wusel_phone::icon::Icon;
use wusel_phone::page::{Bit, Block, Button, Row, Window, Words};

/// So many of the newest lines are there. (More would only be scrolled past.)
const LINES: usize = 80;
/// The page with the goods of an economic contest.
const ECONOMY: usize = 77;
/// The picture of a message in the colour of the first player.
const COLOUR: u16 = 505;

/// The buildings one often needs: the name that a key calls them by, and their number.
const OFTEN: [(&str, u16); 6] = [
    ("BARRACKS", 24),
    ("WEAPONSMITH", building::WEAPONSMITH),
    ("TOOLSMITH", building::TOOLSMITH),
    ("VEHICLEHALL", building::VEHICLEHALL),
    ("SHIPYARDA", building::SHIPYARDA),
    ("BIGTEMPLE", 44),
];
const OFTEN_DARK: [(&str, u16); 3] = [("CASTLE", set::TEMPLE), ("GUARDTOWERBIG", set::FORTRESS), ("MANACOPTERHALL", set::HALL)];

fn act(action: Action, text: String, icon: Icon) -> Button<Deed> {
    Button::new(Deed::Order(Order::Act(action)), text, icon)
}

fn own(own: Own, text: String, icon: Icon) -> Button<Deed> {
    Button::new(Deed::Order(Order::Own(own)), text, icon)
}

fn local(local: Local, text: String, icon: Icon) -> Button<Deed> {
    Button::new(Deed::Local(local), text, icon)
}

impl Make<'_> {
    pub fn menu(&mut self) -> Option<Window<Deed>> {
        let mut w = self.window(Screen::Menu, tr!("ui-menu"));
        if self.about.may_speed || self.about.may_skip {
            let (still, slow) = (!self.about.may_speed, !self.about.may_speed || self.about.paused);
            let pause = if self.about.paused { (tr!("phone-play"), Icon::Play) } else { (tr!("phone-pause"), Icon::Pause) };
            let mut pace = vec![
                act(Action::Pause, pause.0, pause.1).on(self.about.paused).dim(still),
                act(Action::Slower, tr!("phone-slower"), Icon::Slower).dim(slow).repeats(),
                act(Action::NormalSpeed, tr!("phone-normal"), Icon::Clock).dim(slow),
                act(Action::Faster, tr!("phone-faster"), Icon::Faster).dim(slow).repeats(),
            ];
            if self.about.may_skip {
                pace.push(own(Own::SkipMinute, tr!("phone-minute"), Icon::Next));
            }
            w.blocks.push(Block::Choices(pace));
        }
        let mut all = Vec::new();
        if self.ui.ways.save {
            all.push(local(Local::SaveNow, tr!("ui-save-now"), Icon::Save));
        }
        all.push(local(Local::Saves { load: false }, tr!("phone-saves"), Icon::Load));
        if self.has_task() {
            all.push(leads(Screen::Task, tr!("phone-task"), Icon::Task));
        }
        all.push(leads(Screen::Page(PLAYERS), tr!("phone-players"), Icon::People));
        all.push(leads(Screen::Groups, tr!("ui-army-title"), Icon::Group));
        all.push(leads(Screen::Jump, tr!("phone-jump"), Icon::Home));
        all.push(leads(Screen::View, tr!("phone-view"), Icon::Eye));
        if self.about.has_friends && !self.about.watches {
            all.push(leads(Screen::Signals, tr!("phone-signals"), Icon::Bell));
        }
        if options::may_open_chains() {
            all.push(local(Local::Chains, tr!("ui-chains"), Icon::Chain));
        }
        if options::four_has_help() {
            all.push(local(Local::HelpLine, tr!("keys-help"), Icon::Help));
        }
        if options::may_open_settings() {
            all.push(local(Local::Settings, tr!("phone-settings"), Icon::Gear));
        }
        if options::may_report() {
            all.push(local(Local::Report, tr!("ui-report"), Icon::Bug));
        }
        if self.ui.tries {
            all.push(local(Local::TryThings, tr!("lab-title"), Icon::Tool));
        }
        all.push(local(Local::AskToLeave, tr!("phone-leave"), Icon::Door));
        w.blocks.push(Block::Tiles(all));
        if let Some(seconds) = self.ui.saved {
            w.blocks.push(Block::Text(tr!("ui-match-saved", time = crate::replay::clock(seconds).as_str()).into()));
        }
        Some(w)
    }

    fn has_task(&self) -> bool {
        self.ui.has_task_tab() || !self.ui.script.goal.is_empty()
    }

    /// Who plays, in which colour, and with whom.
    pub fn players(&mut self) -> Window<Deed> {
        let mut w = self.window(Screen::Page(PLAYERS), tr!("phone-players"));
        let mut rows = Vec::new();
        for at in self.ui.seated.clone() {
            let p = at as u8 + 1;
            let mut row = Row::new(self.ui.player_name(self.g, p));
            row.picture = self.gui(COLOUR + self.ui.worn.drawn(at as u8) as u16);
            row.value = if self.g.defeated(p) { tr!("phone-out") } else { tr!("lobby-team", team = self.g.alliance(p)) }.into();
            row.on = p == self.ui.player && !self.about.watches;
            rows.push(row);
        }
        w.blocks.push(Block::Rows(rows));
        if options::may_compare() {
            w.keys.push(local(Local::Standing, tr!("phone-standing"), Icon::Chart));
        }
        w
    }

    /// What the game told and what people said, the newest first.
    pub fn messages(&mut self) -> Option<Window<Deed>> {
        let mut w = self.window(Screen::Messages, tr!("phone-messages"));
        let time = |tick: u32| script::hms(script::game_seconds(tick));
        let mut all: Vec<(u32, Block<Deed>)> = Vec::new();
        for (n, m) in self.ui.script.messages.iter().enumerate().rev().filter(|(_, m)| !m.hidden && !m.passing).take(LINES) {
            let icon = if m.done { Icon::Tick } else { Icon::Bell };
            let line = Button::new(Deed::Message(n), m.text.as_str(), icon).number(time(m.tick));
            all.push((m.tick, Block::Choices(vec![line.dim(m.done && m.pos.is_none())])));
        }
        let news = &mut self.ui.news;
        for s in news.chat.iter().skip(news.cleared).rev().take(LINES) {
            all.push((s.tick, Block::Text(format!("{}  {}: {}", time(s.tick), s.who, s.text).into())));
        }
        news.read = news.chat.len();
        all.sort_by_key(|l| std::cmp::Reverse(l.0));
        if let Some(text) = &self.about.typing {
            w.foot = vec![Bit::Words(format!("{text}|").into())];
        }
        if all.is_empty() {
            w.blocks.push(Block::Text(tr!("phone-no-messages").into()));
        }
        w.blocks.extend(all.into_iter().take(LINES).map(|l| l.1));
        if self.about.may_chat {
            w.keys.push(Button::new(Deed::Write, tr!("phone-write"), Icon::Chat).on(self.about.typing.is_some()));
            if let Some(to) = &self.about.hearers {
                w.keys.push(Button::new(Deed::Hearers, to.as_str(), Icon::People));
            }
        }
        w.keys.push(act(Action::LastMessage, tr!("phone-last-message"), Icon::Bell));
        Some(w)
    }

    /// What is to be done to win.
    pub fn task(&mut self) -> Option<Window<Deed>> {
        let script = &self.ui.script;
        let title = script.briefing.as_ref().map(|b| b.0.trim()).filter(|t| !t.is_empty());
        let mut w = self.window(Screen::Task, title.map_or_else(|| tr!("phone-task"), str::to_string));
        let said = script.briefing.as_ref().map(|b| b.1.trim());
        let to_win = script.to_win.as_deref().filter(|_| crate::flat::is_ours());
        let parts = said.into_iter().chain(to_win).chain(script.goal.iter().map(String::as_str));
        for part in parts.flat_map(|t| t.split("\n\n")).map(str::trim).filter(|t| !t.is_empty()) {
            w.blocks.push(Block::Text(part.into()));
        }
        if w.blocks.is_empty() {
            w.blocks.push(Block::Text(tr!("phone-no-task").into()));
        }
        if self.ui.economy {
            w.keys.push(leads(Screen::Page(ECONOMY), tr!("phone-contest"), Icon::Goods));
        }
        w.keys.push(leads(Screen::Page(PLAYERS), tr!("phone-players"), Icon::People));
        Some(w)
    }

    /// A signal is chosen here, and the next tap says where.
    pub fn signals(&mut self) -> Option<Window<Deed>> {
        let mut w = self.window(Screen::Signals, tr!("phone-signals"));
        let icon = |s: Signal| match s {
            Signal::Look => Icon::Eye,
            Signal::Attack => Icon::Fight,
            Signal::Help => Icon::Heart,
            Signal::Careful => Icon::Bell,
            Signal::Gather => Icon::Flag,
            Signal::Coming => Icon::Walk,
            Signal::Back => Icon::Undo,
        };
        let all = Signal::ALL.into_iter().map(|s| Button::new(Deed::Signal(s), crate::signals::name(s), icon(s)));
        w.blocks.push(Block::Tiles(all.collect()));
        w.foot = vec![Bit::Words(tr!("phone-signals-how").into())];
        Some(w)
    }

    pub fn view(&mut self) -> Option<Window<Deed>> {
        let mut w = self.window(Screen::View, tr!("phone-view"));
        let mut all = vec![
            act(Action::GoHome, tr!("phone-go-home"), Icon::Home),
            own(Own::LastPlace, tr!("phone-last-place"), Icon::Previous),
            own(Own::NextPlace, tr!("phone-next-place"), Icon::Next),
            act(Action::LastMessage, tr!("phone-last-message"), Icon::Bell),
            act(Action::ZoomIn, tr!("phone-zoom-in"), Icon::Plus).repeats(),
            act(Action::ZoomOut, tr!("phone-zoom-out"), Icon::Minus).repeats(),
            act(Action::ZoomReset, tr!("phone-zoom-normal"), Icon::Find),
        ];
        if options::on("large_map") {
            all.push(act(Action::LargeMap, tr!("phone-large-map"), Icon::Map));
        }
        if options::may_switch_four() {
            all.push(act(Action::SwitchLook, tr!("ui-other-pictures"), Icon::Picture));
        }
        all.push(own(Own::OnlyLand, tr!("phone-only-land"), Icon::Eye));
        if options::clock_may_go() {
            all.push(own(Own::Clock, tr!("phone-clock"), Icon::Clock));
        }
        all.push(act(Action::Screenshot, tr!("phone-screenshot"), Icon::Picture));
        all.push(act(Action::Fullscreen, tr!("phone-fullscreen"), Icon::Full));
        w.blocks.push(Block::Tiles(all));
        w.blocks.push(Block::Title(tr!("phone-map-shows").into()));
        let marks = [
            (1, tr!("phone-map-houses"), Icon::Home),
            (2, tr!("phone-map-soldiers"), Icon::Sword),
            (4, tr!("phone-map-settlers"), Icon::Settler),
            (8, tr!("phone-map-land"), Icon::Flag),
        ];
        let shown = self.ui.minimap_mask;
        w.blocks.push(Block::Choices(marks.map(|(bit, text, icon)| Button::new(Deed::Marks(bit), text, icon).on(shown & bit != 0)).into()));
        let left = options::on("left_handed");
        let turn = Local::Turn { key: "left_handed", to: i32::from(!left) };
        w.blocks.push(Block::Title(tr!("phone-hands").into()));
        w.blocks.push(Block::Choices(vec![Button::plain(Deed::Local(turn), tr!("opt-left-handed")).on(left)]));
        Some(w)
    }

    /// The buildings one needs again and again. Once more leads to the next one of the kind.
    pub fn jump(&mut self) -> Option<Window<Deed>> {
        let mut w = self.window(Screen::Jump, tr!("phone-jump"));
        let (me, tribe) = (self.ui.player, self.ui.tribe);
        let those: &[(&'static str, u16)] = if self.ui.dark { &OFTEN_DARK } else { &OFTEN };
        let mut all = Vec::new();
        for &(name, btype) in those {
            let Some(btype) = wusel_game::folk::own_building(tribe, btype) else { continue };
            let kind = building::plain(btype);
            let mine = self.g.entities.of(me).filter(|e| e.alive && e.owner == me);
            let n = mine.filter(|e| matches!(&e.kind, Kind::Building(b) if building::plain(b.btype) == kind)).count();
            let picture = self.house(kind).unwrap_or(Icon::Home.into());
            let number: Words = if n > 0 { n.to_string().into() } else { "".into() };
            all.push(Button { picture: Some(picture), ..own(Own::Workshop(name), self.ui.building_name(kind), Icon::Home) }.number(number).dim(n == 0));
        }
        w.blocks.push(Block::Tiles(all));
        Some(w)
    }
}
