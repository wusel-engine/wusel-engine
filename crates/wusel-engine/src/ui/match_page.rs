// SPDX-License-Identifier: GPL-3.0-or-later

//! What has to do with the match itself (option `save_page`): the lower one of the two small buttons
//! above the panel opens the menu, a short list in words, beside the goals and the players; the upper
//! one is for the settings, as in the game. Leaving asks one question, on a page of its own; the large
//! page with the savegames opens only for whoever wants it. Without the option all of it is as in the
//! game.

use super::{Extra, Local, Ui, UiEvent, tables};
use crate::painter::own_control;
use std::time::{Duration, Instant};
use wusel_game::screen::News;
use wusel_formats::guidat::{Container, GuiDat};

/// The page with the list: a number that the game's files do not have.
pub(super) const PAGE: usize = 91;
/// The game's question whether to leave, whose ground the list has.
const LEAVING: usize = 34;
/// The tabs beside the list: goals and players.
const BAR: usize = 8;
const TITLE: u16 = 60_070;

pub(super) const MENU: &str = "GUI_MAIN_LOSA_TT";
/// The game's tab for savegames: the list has them.
const SAVES_TAB: &str = "GUI_SUB_SAVE_TT";
/// That for the task: only where there is one. And the one beside it: who plays.
const TASK_TAB: &str = "GUI_SUB_BRIEF_TT";
const PLAYERS_TAB: &str = "GUI_SUB_CHAT_TT";
/// That for leaving is the one of the list.
pub(super) const TAB: &str = "GUI_SUB_QUIT_TT";

/// Those that are left stand at the beginning, in the middle and at the end of the row, as wide as the
/// page below it.
const ENDS: (u16, u16) = (13, 197);

/// The answers are where the list was: a second press that comes so soon was meant for that, and must
/// not throw the match away.
const SOON: Duration = Duration::from_millis(400);

/// Where the lines of the list begin, how far they are apart, and how high they are.
const LIST: (f32, f32, f32) = (46.0, 38.0, 28.0);
/// The answers below the question: where they begin, the first one's height and that of the others.
const ANSWERS: (f32, f32, f32) = (176.0, 36.0, 26.0);
const GAP: f32 = 8.0;
/// For fingers they fill the page instead, from its upper to its lower rim: on a phone each is then
/// about as high as a finger is wide. Between them there is only this.
const ROOM: (f32, f32) = (8.0, 334.0);
const CLOSE: f32 = 4.0;
/// So high is the line below the list that says that the match is saved.
const SAVED: f32 = 24.0;
/// For fingers only below so many buttons: more of them need the room.
const FEW: usize = 5;
/// So high is what giving up says below itself.
const ABOUT: f32 = 36.0;

pub(super) fn on() -> bool {
    crate::home::saving::has_page()
}

pub(super) fn add(dat: &mut GuiDat) {
    let Some(like) = dat.containers.get(LEAVING).and_then(Option::as_ref) else { return };
    let title = own_control(TITLE, [13, 12, 180, 20], 4, (0, 0));
    let page = Container { index: PAGE, controls: vec![wusel_formats::guidat::Control { font: 1, ..title }], ..like.clone() };
    if dat.containers.len() <= PAGE {
        dat.containers.resize_with(PAGE + 1, || None);
    }
    dat.containers[PAGE] = Some(page);
}

/// Where things so wide begin that have the same room between each other from one end to the other.
fn spread(wide: &[u16]) -> Vec<u16> {
    let room = (ENDS.1 - ENDS.0).saturating_sub(wide.iter().sum());
    let gaps = (wide.len() as u16).saturating_sub(1).max(1);
    let before = |n: usize| wide[..n].iter().sum::<u16>() + room * n as u16 / gaps;
    (0..wide.len()).map(|n| ENDS.0 + before(n)).collect()
}

impl Ui {
    /// The menu of the match, in the panel.
    pub(super) fn open_menu(&mut self) {
        self.show_main_tab((MENU, BAR, PAGE));
    }

    /// The question whether to leave, instead of the list.
    pub(super) fn ask_to_leave(&mut self) {
        self.open_page(LEAVING);
        self.asked_since = Some(Instant::now());
    }

    /// Whether nobody can have read that question yet.
    pub(super) fn just_asked(&self) -> bool {
        self.asked_since.is_some_and(|t| t.elapsed() < SOON)
    }

    /// The button of the menu, if that is ours. `None`: it does what it does in the game.
    pub(super) fn match_button(&mut self, name: &str) -> Option<UiEvent> {
        match name {
            _ if !on() => None,
            MENU => {
                self.script.news.push(News::Button(0));
                self.context = super::Context::None;
                self.work_area = None;
                self.unchoose();
                self.open_menu();
                Some(UiEvent::PlaceBuilding(None))
            }
            _ => None,
        }
    }

    /// Saves at once, or opens the page with the savegames if that cannot be.
    pub(super) fn save_match(&self) -> UiEvent {
        if self.ways.save { UiEvent::SaveNow } else { UiEvent::Saves { load: false } }
    }

    /// What the button and its tab say.
    pub(super) fn name_match_buttons(&mut self) {
        let ours = on();
        let about = || if crate::flat::is_ours() { tr!("ui-menu-about-match") } else { tr!("ui-menu-about") };
        let names = [
            (0, MENU, tr!("ui-menu"), about()),
            (BAR, TAB, tr!("ui-menu"), about()),
        ];
        for (c, tip, name, about) in names {
            let Some(k) = self.by_tip(c, tip) else { continue };
            if let Some(s) = self.ctl(c, k.id) {
                (s.tip, s.about) = (ours.then_some(name), ours.then_some(about));
            }
        }
        if let Some(k) = self.by_tip(BAR, SAVES_TAB) {
            self.set_hidden(BAR, k.id, ours);
        }
        let task = self.has_task_tab();
        let both = self.is_modern() && !self.economy;
        for (tab, named) in [(TASK_TAB, both), (PLAYERS_TAB, true)] {
            let Some(k) = self.by_tip(BAR, tab) else { continue };
            self.set_hidden(BAR, k.id, tab == TASK_TAB && !task);
            if let Some(s) = self.ctl(BAR, k.id) {
                (s.tip, s.about) = (named.then(|| tr!("ui-match")), named.then(|| tr!("ui-match-about")));
            }
        }
        self.centre_tabs(ours, task);
        // (whoever has just turned the option off)
        if !ours && self.is_open(PAGE) {
            self.show_main_tab(tables::MAIN_TABS[0]);
        }
    }

    /// Where they are pressed and what the keys and a controller go by move with them: all of that asks
    /// for the place of the control.
    fn centre_tabs(&mut self, ours: bool, task: bool) {
        if self.centred == Some((ours, task)) {
            return;
        }
        let gone: Vec<u16> = [(SAVES_TAB, ours), (TASK_TAB, !task)].into_iter().filter(|t| t.1).filter_map(|t| self.by_tip(BAR, t.0)).map(|k| k.id).collect();
        let Some(bar) = self.dat.containers.get_mut(BAR).and_then(Option::as_mut) else { return };
        // (as they are in the game's files)
        if self.apart.is_empty() {
            self.apart = bar.controls.iter().map(|k| k.x).collect();
        }
        bar.controls.iter_mut().zip(&self.apart).for_each(|(k, x)| k.x = *x);
        if !gone.is_empty() {
            let mut left: Vec<_> = bar.controls.iter_mut().filter(|k| !gone.contains(&k.id)).collect();
            left.sort_by_key(|k| k.x);
            let at = spread(&left.iter().map(|k| k.width).collect::<Vec<_>>());
            left.iter_mut().zip(at).for_each(|(k, x)| k.x = x);
        }
        self.centred = Some((ours, task));
    }

    /// The tabs of a row as the game's files have them, from left to right, wherever they stand now.
    pub(super) fn in_order(&self, bar: usize, tabs: &mut [super::Control]) {
        let first = self.container(bar).filter(|_| bar == BAR).map_or(&[][..], |c| &c.controls);
        tabs.sort_by_key(|k| first.iter().zip(&self.apart).find(|(own, _)| own.id == k.id).map_or(k.x, |(_, x)| *x));
    }

    /// Whether there is a tab for the task, also while another row of tabs is open: an economic contest has its
    /// goods there, and with fewer pages the task and the players have one tab.
    pub(super) fn has_task_tab(&self) -> bool {
        let said = self.script.briefing.as_ref().is_some_and(|b| !b.1.trim().is_empty());
        self.is_modern() || self.economy || said || crate::flat::is_ours() && self.script.to_win.is_some()
    }

    /// The letters of the buttons of a page: those of the game's own pages, if all of them have room like that (a
    /// little less is not seen), and otherwise smaller ones for all.
    pub(super) fn letters_of<'a>(&mut self, words: impl IntoIterator<Item = &'a String>) -> u8 {
        const LARGE: u8 = 3;
        const SMALL: u8 = 11;
        const ROOM: f32 = 175.0;
        let fits = words.into_iter().all(|w| self.text.line_width(w, LARGE) <= ROOM);
        if fits { LARGE } else { SMALL }
    }

    /// A button as wide as the page.
    fn line(&mut self, c: usize, [y, h]: [f32; 2], text: String, what: Local, font: u8) {
        // (a long answer turns rather than get smaller than the others)
        let text = match self.touch {
            true => crate::painter::wrap(&text, 166.0, |s| self.text.line_width(s, font)).join("\n"),
            false => text,
        };
        if let Some((x, top)) = self.container(c).map(|k| (f32::from(k.x), f32::from(k.y))) {
            self.extras.push(Extra { font, ..Extra::local([x + 16.0, top + y, 176.0, h], text, what) });
        }
    }

    /// The key for the help, as this player has set it.
    fn help_key(&mut self) -> Option<String> {
        let version = crate::options::version();
        if self.help_key.as_ref().is_none_or(|k| k.0 != version) {
            let keys = crate::keys::Keys::new(crate::keys::Rules::now(true), &crate::home::controls::read());
            self.help_key = Some((version, keys.called(crate::keys::Own::Manual)));
        }
        self.help_key.as_ref()?.1.clone()
    }

    /// The list. With our interface it has only what belongs to the match, between the tabs for its task and its
    /// players: the settings have the other button beside the small map. Only the production chains, which the help
    /// of the original leads to, are there for fingers and controllers: both have no key for them.
    pub(super) fn fill_menu(&mut self) {
        // (what is pressed there needs the place of the title)
        self.set_text(PAGE, TITLE, if self.touch { String::new() } else { tr!("ui-menu") });
        let ours = crate::flat::is_ours();
        let help = match self.help_key().filter(|_| !self.touch) {
            None => tr!("ui-menu-help"),
            Some(key) => tr!("ui-menu-help-key", key = key.as_str()),
        };
        let lines = [
            (self.ways.save, tr!("ui-save-now"), Local::SaveNow),
            (true, tr!("ui-menu-saves"), Local::Saves { load: false }),
            (!ours, tr!("ui-menu-settings"), Local::Options),
            (crate::options::four_has_help(), help, Local::HelpLine),
            (ours && (self.touch || self.pad) && crate::options::may_open_chains(), tr!("ui-chains"), Local::Chains),
            (true, tr!("ui-menu-leave"), Local::AskToLeave),
            (self.tries, tr!("ui-simulation"), Local::TryThings),
        ];
        let lines: Vec<_> = lines.into_iter().filter(|l| l.0).collect();
        let saved = self.saved.filter(|_| !self.touch || lines.len() <= FEW);
        let (first, step, high) = match self.touch {
            false => LIST,
            true => {
                let room = ROOM.1 - if saved.is_some() { SAVED } else { 0.0 };
                let step = (room - ROOM.0 + CLOSE) / lines.len() as f32;
                (ROOM.0, step, step - CLOSE)
            }
        };
        let end = first + lines.len() as f32 * step;
        let font = if self.touch { 3 } else { self.letters_of(lines.iter().map(|l| &l.1)) };
        for (i, (_, text, what)) in lines.into_iter().enumerate() {
            self.line(PAGE, [first + i as f32 * step, high], text, what, font);
            if what == Local::TryThings && let Some(e) = self.extras.last_mut() {
                e.tip = Some(tr!("ui-simulation-tip"));
            }
        }
        // (it is so by itself, and nobody has to press anything for it)
        let at = self.container(PAGE).map(|k| (f32::from(k.x), f32::from(k.y)));
        if let Some(((x, top), seconds)) = at.zip(saved) {
            let text = tr!("ui-match-saved", time = crate::replay::clock(seconds).as_str());
            self.extras.push(Extra { center: true, ..Extra::label([x + 16.0, top + end, 176.0, SAVED - CLOSE], text) });
        }
    }

    /// The answers to the question whether to leave, in words, below what the page says.
    pub(super) fn fill_answers(&mut self, gives_up: bool) {
        let gives_up = gives_up && self.ways.shared;
        let (mut y, mut large, mut usual) = ANSWERS;
        let gap = if self.touch { CLOSE } else { GAP };
        let all = 2 + usize::from(self.leaving.save) + usize::from(gives_up);
        // (giving up says below itself what it means, but four answers for fingers need the room)
        let says = gives_up && !(self.touch && all > 3);
        if self.touch {
            let under = if says { ABOUT } else { 0.0 };
            let each = (ROOM.1 - y - under - (all.max(3) - 1) as f32 * gap) / all.max(3) as f32;
            (large, usual) = (each, each);
        }
        let mut answers = Vec::new();
        if self.leaving.save {
            answers.push((large, tr!("ui-save-and-leave"), Local::SaveAndLeave));
            answers.push((usual, tr!("ui-leave-unsaved"), Local::Leave));
        } else {
            answers.push((usual, tr!("ui-leave"), Local::Leave));
        }
        answers.push((usual, tr!("ui-back"), Local::Menu));
        let words: Vec<String> = answers.iter().map(|a| a.1.clone()).chain(gives_up.then(|| tr!("ui-give-up"))).collect();
        let font = if self.touch { 3 } else { self.letters_of(&words) };
        for (high, text, what) in answers {
            self.line(LEAVING, [y, high], text, what, font);
            y += high + gap;
        }
        // (alone against the computer it is the same as leaving)
        if gives_up {
            self.line(LEAVING, [y, usual], tr!("ui-give-up"), Local::GiveUp, font);
            if let Some((x, top)) = self.container(LEAVING).map(|k| (f32::from(k.x), f32::from(k.y))).filter(|_| says) {
                self.extras.push(Extra { wrap: true, font: 7, ..Extra::label([x + 13.0, top + y + usual + 2.0, 184.0, ABOUT - 2.0], tr!("ui-give-up-about")) });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::modern::TRIED;
    use super::*;

    const SETTINGS: &str = "GUI_MAIN_OPT_TT";

    /// One thing at a time: saving leaves the panel as it is, the page with the savegames never lies
    /// over the question whether to leave, and without the option the pages are the game's (with the
    /// installed game only).
    #[test]
    fn never_two_at_once() {
        let Some(dir) = wusel_formats::install::find() else { return };
        let rules = wusel_game::rules::Rules::load(&dir, false).unwrap();
        for tribe in [0, 1, 2, 4] {
            let mut ui = Ui::new(&dir, tribe, rules.names()).unwrap();
            ui.ways = crate::home::saving::Ways { save: true, load: true, shared: false };
            ui.script.briefing = Some((String::new(), "Hold the pass.".into()));
            let press = |ui: &mut Ui, name: &str| {
                let k = ui.by_tip(0, name).unwrap();
                ui.action(0, &k)
            };
            crate::options::EVERY.set(Some(1));
            assert!(!matches!(press(&mut ui, MENU), Some(UiEvent::SaveNow)), "tribe {tribe}: nothing is saved yet");
            assert!(ui.is_open(PAGE) && !ui.is_open(LEAVING), "tribe {tribe}");
            assert!(matches!(ui.save_match(), UiEvent::SaveNow), "tribe {tribe}");
            // the computer has the settings
            press(&mut ui, SETTINGS);
            assert!(ui.is_open(36) && !ui.is_open(PAGE), "tribe {tribe}");
            press(&mut ui, MENU);
            // Escape, while it asks
            assert!(ui.ask_to_quit().is_some() && ui.stay().is_some() && ui.is_open(PAGE) && !ui.is_open(LEAVING), "tribe {tribe}");
            assert!(ui.stay().is_none(), "tribe {tribe}: nothing asks");
            // the key for the savegames, while it asks
            assert!(ui.ask_to_quit().is_some() && ui.is_open(LEAVING) && ui.asks_to_leave(), "tribe {tribe}");
            assert!(matches!(ui.open_tab(5, 0), Some(UiEvent::Saves { load: false })) && !ui.is_open(LEAVING), "tribe {tribe}");
            // the tab for leaving has the list, that for savegames is gone
            press(&mut ui, MENU);
            let tab = ui.by_tip(BAR, TAB).unwrap();
            ui.ask_to_quit();
            ui.action(BAR, &tab);
            assert!(ui.is_open(PAGE), "tribe {tribe}");
            ui.name_match_buttons();
            let old = ui.by_tip(BAR, SAVES_TAB).unwrap();
            assert!(ui.ctl_ref(BAR, old.id).is_some_and(|k| k.hidden), "tribe {tribe}");
            // the others are in the middle of the row, and are pressed there
            let row = |ui: &Ui| {
                let bar = ui.container(BAR).unwrap();
                let all: Vec<_> = bar.controls.iter().filter(|k| k.id != old.id).map(|k| (i32::from(k.x), i32::from(k.x) + i32::from(k.width))).collect();
                (all.iter().map(|k| k.0).min().unwrap(), i32::from(bar.width) - all.iter().map(|k| k.1).max().unwrap())
            };
            let (left, right) = row(&ui);
            assert!((left - right).abs() <= 8, "tribe {tribe}: {left} and {right}");
            // the settings are still in the panel
            ui.open_tab(4, 1);
            assert!(ui.is_open(37), "tribe {tribe}");
            // what cannot be saved has the page
            ui.ways.save = false;
            assert!(matches!(ui.save_match(), UiEvent::Saves { load: false }), "tribe {tribe}");
            crate::options::EVERY.set(Some(0));
            ui.name_match_buttons();
            assert_eq!(row(&ui), (58, 15), "tribe {tribe}: as in the game");
            press(&mut ui, MENU);
            assert!(ui.is_open(33), "tribe {tribe}");
            press(&mut ui, SETTINGS);
            assert!(ui.is_open(36), "tribe {tribe}");
            crate::options::EVERY.set(None);
        }
    }

    /// For fingers everything is as high as a finger is wide, on a phone of 67 mm (600 pixels of the
    /// interface), and nothing lies on anything else or outside the page.
    #[test]
    fn large_enough_for_fingers() {
        let Some(dir) = wusel_formats::install::find() else { return };
        let rules = wusel_game::rules::Rules::load(&dir, false).unwrap();
        crate::options::EVERY.set(Some(1));
        for tribe in [0, 1, 2, 4] {
            let mut ui = Ui::new(&dir, tribe, rules.names()).unwrap();
            let top = f32::from(ui.container(LEAVING).unwrap().y);
            for (tries, save, shared) in [(true, true, false), (false, false, true), (false, true, true), (false, true, false), (true, false, false)] {
                ui.ways = crate::home::saving::Ways { save: true, load: true, shared };
                (ui.touch, ui.tries, ui.leaving.save) = (true, tries, save);
                for (list, least) in [(true, 50.0), (false, if shared && save { 36.0 } else if shared { 38.0 } else { 49.0 })] {
                    ui.extras.clear();
                    if list { ui.fill_menu() } else { ui.fill_answers(true) }
                    // (the tool comes after everything that belongs to a match, and says what it is for)
                    let last = ui.extras.last().is_some_and(|e| e.local == Some(Local::TryThings) && e.tip.is_some());
                    assert_eq!(last, list && tries, "tribe {tribe}");
                    let mut end = top;
                    for e in &ui.extras {
                        assert!(!e.clickable() || e.font == 3 && e.rect[3] >= least, "tribe {tribe}: {} is {} high", e.text, e.rect[3]);
                        assert!(e.rect[1] >= end && e.rect[1] + e.rect[3] <= top + ROOM.1 + 0.5, "tribe {tribe}: {} at {:?}", e.text, e.rect);
                        end = e.rect[1] + e.rect[3];
                    }
                }
            }
        }
        crate::options::EVERY.set(None);
    }

    /// Our interface has the settings at the one button and the match at the other, and no help in words; that of
    /// the original has all of it in the list.
    #[test]
    fn the_match_is_apart_from_the_settings() {
        let Some(dir) = wusel_formats::install::find() else { return };
        let rules = wusel_game::rules::Rules::load(&dir, false).unwrap();
        for touch in [false, true] {
            let mut ui = Ui::new(&dir, 0, rules.names()).unwrap();
            ui.ways = crate::home::saving::Ways { save: true, load: true, shared: false };
            ui.touch = touch;
            crate::options::EVERY.set(Some(1));
            ui.fill_menu();
            let listed: Vec<Local> = ui.extras.iter().filter_map(|e| e.local).collect();
            match touch {
                false => assert!(matches!(listed[..], [Local::SaveNow, Local::Saves { load: false }, Local::AskToLeave])),
                true => assert!(matches!(listed[..], [Local::SaveNow, Local::Saves { load: false }, Local::Chains, Local::AskToLeave])),
            }
            // (a controller has no key for the chains either)
            (ui.touch, ui.pad) = (false, true);
            ui.extras.clear();
            ui.fill_menu();
            assert!(ui.extras.iter().any(|e| e.local == Some(Local::Chains)));
            (ui.touch, ui.pad) = (touch, false);
            ui.extras.clear();
            ui.help_button();
            assert!(ui.extras.is_empty(), "no question mark");
            // what wins is told even if the map says nothing
            TRIED.set(false);
            assert!(!ui.has_task_tab());
            ui.script.to_win = Some("The last one left wins.".into());
            assert!(ui.has_task_tab() && ui.task_lines(7, 176.0).concat().contains("wins"));
            crate::options::EVERY.set(Some(0));
            assert!(!ui.has_task_tab() && ui.task_lines(7, 176.0).is_empty(), "the original's page is as it was");
        }
        crate::options::EVERY.set(None);
    }

    /// The list says that the match is saved, below everything that can be pressed, and with fingers only where that
    /// leaves the buttons as large as they have to be.
    #[test]
    fn it_says_that_the_match_is_saved() {
        let Some(dir) = wusel_formats::install::find() else { return };
        let rules = wusel_game::rules::Rules::load(&dir, false).unwrap();
        let mut ui = Ui::new(&dir, 0, rules.names()).unwrap();
        crate::options::EVERY.set(Some(1));
        ui.ways = crate::home::saving::Ways { save: true, load: true, shared: false };
        let top = f32::from(ui.container(PAGE).unwrap().y);
        for (touch, tries, saved) in [(false, false, Some(3725)), (false, true, Some(3725)), (false, false, None), (true, false, Some(3725)), (true, true, Some(3725))] {
            (ui.touch, ui.tries, ui.saved) = (touch, tries, saved);
            ui.extras.clear();
            ui.fill_menu();
            let (pressed, said): (Vec<&Extra>, Vec<&Extra>) = ui.extras.iter().partition(|e| e.clickable());
            let fits = !touch || pressed.len() <= FEW;
            assert_eq!(said.len(), usize::from(saved.is_some() && fits), "{touch} {tries}");
            let end = pressed.iter().map(|e| e.rect[1] + e.rect[3]).fold(0.0, f32::max);
            assert!(said.iter().all(|e| e.text.contains("1:02:05") && e.rect[1] >= end && e.rect[1] + e.rect[3] <= top + ROOM.1 + 0.5));
            assert!(!touch || pressed.iter().all(|e| e.rect[3] >= 50.0));
        }
        crate::options::EVERY.set(None);
    }

    /// Whoever leaves reads one question and only answers that fit.
    #[test]
    fn answers_to_one_question() {
        let Some(dir) = wusel_formats::install::find() else { return };
        let rules = wusel_game::rules::Rules::load(&dir, false).unwrap();
        let mut ui = Ui::new(&dir, 0, rules.names()).unwrap();
        crate::options::EVERY.set(Some(1));
        let mut answers = |save: bool, shared: bool| {
            ui.leaving.save = save;
            ui.ways.shared = shared;
            ui.extras.clear();
            ui.fill_answers(true);
            ui.extras.iter().filter_map(|e| e.local).collect::<Vec<_>>()
        };
        assert!(matches!(answers(true, false)[..], [Local::SaveAndLeave, Local::Leave, Local::Menu]));
        assert!(matches!(answers(false, false)[..], [Local::Leave, Local::Menu]));
        assert!(matches!(answers(false, true)[..], [Local::Leave, Local::Menu, Local::GiveUp]));
        // two quick presses on "leave" in the list only ask, though an answer lies in the same place
        ui.ways = crate::home::saving::Ways { save: true, load: true, shared: false };
        (ui.touch, ui.tries, ui.leaving.save) = (true, true, true);
        ui.open_menu();
        ui.extras.clear();
        ui.fill_menu();
        let e = ui.extras.iter().find(|e| matches!(e.local, Some(Local::AskToLeave))).unwrap().rect;
        let at = (e[0] + e[2] / 2.0, e[1] + e[3] / 2.0);
        assert!(!matches!(ui.click(at.0, at.1), Some(UiEvent::QuitToMenu)) && ui.is_open(LEAVING));
        ui.extras.clear();
        ui.fill_answers(true);
        assert!(!matches!(ui.click(at.0, at.1), Some(UiEvent::QuitToMenu | UiEvent::SaveAndQuit)) && ui.is_open(LEAVING));
        ui.asked_since = Instant::now().checked_sub(SOON);
        assert!(matches!(ui.click(at.0, at.1), Some(UiEvent::QuitToMenu)));
        // who only watches is not asked at all, and after the end its own window does that
        for free in [true, false] {
            (ui.free, ui.ended) = (free, !free);
            ui.open_menu();
            ui.extras.clear();
            ui.fill_menu();
            let e = ui.extras.iter().find(|e| matches!(e.local, Some(Local::AskToLeave))).unwrap().rect;
            let ev = ui.click(e[0] + e[2] / 2.0, e[1] + e[3] / 2.0);
            assert!(if free { matches!(ev, Some(UiEvent::QuitToMenu)) } else { matches!(ev, Some(UiEvent::EndGame)) });
            assert!(!ui.is_open(LEAVING));
        }
        crate::options::EVERY.set(None);
    }
}
