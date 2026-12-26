// SPDX-License-Identifier: GPL-3.0-or-later

//! What has to do with the match itself (option `save_page`): the two small buttons above the panel
//! are for saving at once and for the menu, a short list in words. Leaving asks one question, on a
//! page of its own; the large page with the savegames opens only for whoever wants it. Without the
//! option all of it is as in the game.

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

const MENU: &str = "GUI_MAIN_OPT_TT";
const SAVE: &str = "GUI_MAIN_LOSA_TT";
/// The game's tab for savegames: the list has them.
const SAVES_TAB: &str = "GUI_SUB_SAVE_TT";
/// That for leaving is the one of the list.
pub(super) const TAB: &str = "GUI_SUB_QUIT_TT";

/// Whoever holds the button for saving so long wants to see the savegames.
const LONG: Duration = Duration::from_millis(500);

/// Where the lines of the list begin, how far they are apart, and how high they are.
const LIST: (f32, f32, f32) = (46.0, 38.0, 28.0);
/// The answers below the question: where they begin, the first one's height and that of the others.
const ANSWERS: (f32, f32, f32) = (176.0, 36.0, 26.0);
const GAP: f32 = 8.0;
/// For fingers they fill the page instead, from its upper to its lower rim: on a phone each is then
/// about as high as a finger is wide. Between them there is only this.
const ROOM: (f32, f32) = (8.0, 338.0);
const CLOSE: f32 = 4.0;
/// So high is what giving up says below itself.
const ABOUT: f32 = 36.0;
/// How high the way to trying things out is, the last and least of the list.
const LEAST: (f32, f32) = (22.0, 28.0);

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

impl Ui {
    /// The menu of the match, in the panel.
    pub(super) fn open_menu(&mut self) {
        self.show_main_tab((MENU, BAR, PAGE));
    }

    /// One of the two small buttons, if they are ours. `None`: it does what it does in the game.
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
            SAVE => {
                let long = self.saving_since.take().is_some_and(|t| t.elapsed() >= LONG);
                Some(self.save_match(long))
            }
            _ => None,
        }
    }

    /// Whether that button waits until it is let go: held for long it does something else.
    pub(super) fn waits_for_long(&mut self, c: usize, name: &str) -> bool {
        let waits = c == 0 && name == SAVE && on();
        self.saving_since = waits.then(Instant::now);
        waits
    }

    /// Saves at once, or opens the page with the savegames.
    pub(super) fn save_match(&self, page: bool) -> UiEvent {
        if page || !self.ways.save { UiEvent::Saves { load: false } } else { UiEvent::SaveNow }
    }

    /// What those buttons say.
    pub(super) fn name_match_buttons(&mut self) {
        let ours = on();
        let names = [
            (0, MENU, tr!("ui-menu"), tr!("ui-menu-about")),
            (0, SAVE, tr!("ui-save-now"), tr!("ui-save-now-about")),
            (BAR, TAB, tr!("ui-menu"), tr!("ui-menu-about")),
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
        // (whoever has just turned the option off)
        if !ours && self.is_open(PAGE) {
            self.show_main_tab(tables::MAIN_TABS[0]);
        }
    }

    fn line(&mut self, c: usize, [y, h]: [f32; 2], font: u8, text: String, what: Local) {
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

    /// The list.
    pub(super) fn fill_menu(&mut self) {
        // (what is pressed there needs the place of the title)
        self.set_text(PAGE, TITLE, if self.touch { String::new() } else { tr!("ui-menu") });
        let help = match self.help_key().filter(|_| !self.touch) {
            None => tr!("ui-menu-help"),
            Some(key) => tr!("ui-menu-help-key", key = key.as_str()),
        };
        let lines = [
            (self.ways.save, tr!("ui-save-now"), Local::SaveNow),
            (true, tr!("ui-menu-saves"), Local::Saves { load: false }),
            (true, tr!("ui-menu-settings"), Local::Options),
            (crate::options::may_ask_for_help(), help, Local::HelpLine),
            (true, tr!("ui-menu-leave"), Local::AskToLeave),
        ];
        let lines: Vec<_> = lines.into_iter().filter(|l| l.0).collect();
        let least = if self.tries { LEAST.1 + CLOSE } else { 0.0 };
        let (first, step, high, font) = match self.touch {
            false => (LIST.0, LIST.1, LIST.2, 11),
            true => {
                let step = (ROOM.1 - ROOM.0 - least + CLOSE) / lines.len() as f32;
                (ROOM.0, step, step - CLOSE, 3)
            }
        };
        let end = first + lines.len() as f32 * step;
        for (i, (_, text, what)) in lines.into_iter().enumerate() {
            self.line(PAGE, [first + i as f32 * step, high], font, text, what);
        }
        if self.tries {
            let place = if self.touch { [end, LEAST.1] } else { [ROOM.1 - LEAST.0, LEAST.0] };
            self.line(PAGE, place, 7, tr!("ui-simulation"), Local::TryThings);
        }
    }

    /// The question, where the page itself says what has not been saved.
    pub(super) fn ask_above(&mut self) {
        if let Some((x, top)) = self.container(LEAVING).map(|k| (f32::from(k.x), f32::from(k.y))) {
            self.extras.push(Extra { wrap: true, ..Extra::label([x + 13.0, top + 36.0, 184.0, 40.0], tr!("ui-leave-question")) });
        }
    }

    /// The answers to the question whether to leave, in words, below what the page says.
    pub(super) fn fill_answers(&mut self, gives_up: bool) {
        let gives_up = gives_up && self.ways.shared;
        let (mut y, mut large, mut usual) = ANSWERS;
        let gap = if self.touch { CLOSE } else { GAP };
        if self.touch {
            // (giving up says below itself what it means)
            let under = if gives_up { ABOUT } else { 0.0 };
            let each = (ROOM.1 - y - under - 2.0 * gap) / 3.0;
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
        for (high, text, what) in answers {
            self.line(LEAVING, [y, high], 11, text, what);
            y += high + gap;
        }
        // (alone against the computer it is the same as leaving)
        if gives_up {
            self.line(LEAVING, [y, usual], 11, tr!("ui-give-up"), Local::GiveUp);
            if let Some((x, top)) = self.container(LEAVING).map(|k| (f32::from(k.x), f32::from(k.y))) {
                self.extras.push(Extra { wrap: true, font: 7, ..Extra::label([x + 13.0, top + y + usual + 2.0, 184.0, ABOUT - 2.0], tr!("ui-give-up-about")) });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
            let press = |ui: &mut Ui, name: &str| {
                let k = ui.by_tip(0, name).unwrap();
                ui.action(0, &k)
            };
            crate::options::EVERY.set(Some(1));
            assert!(matches!(press(&mut ui, SAVE), Some(UiEvent::SaveNow)) && ui.is_open(9), "tribe {tribe}");
            ui.saving_since = Instant::now().checked_sub(LONG);
            assert!(matches!(press(&mut ui, SAVE), Some(UiEvent::Saves { load: false })) && !ui.is_open(LEAVING), "tribe {tribe}");
            press(&mut ui, MENU);
            assert!(ui.is_open(PAGE) && !ui.is_open(LEAVING), "tribe {tribe}");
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
            // the settings are still in the panel
            ui.open_tab(4, 1);
            assert!(ui.is_open(37), "tribe {tribe}");
            // what cannot be saved has the page
            ui.ways.save = false;
            assert!(matches!(press(&mut ui, SAVE), Some(UiEvent::Saves { load: false })), "tribe {tribe}");
            crate::options::EVERY.set(Some(0));
            press(&mut ui, SAVE);
            assert!(ui.is_open(33), "tribe {tribe}");
            press(&mut ui, MENU);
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
            for (tries, save, shared) in [(true, true, false), (false, false, true), (false, true, false), (true, false, false)] {
                ui.ways = crate::home::saving::Ways { save: true, load: true, shared };
                (ui.touch, ui.tries, ui.leaving.save) = (true, tries, save);
                for (list, least) in [(true, if tries { 54.0 } else { 60.0 }), (false, if shared { 38.0 } else { 50.0 })] {
                    ui.extras.clear();
                    if list { ui.fill_menu() } else { ui.fill_answers(true) }
                    let mut end = top;
                    for e in &ui.extras {
                        let small = !e.clickable() || matches!(e.local, Some(Local::TryThings));
                        assert!(small || e.rect[3] >= least, "tribe {tribe}: {} is {} high", e.text, e.rect[3]);
                        assert!(e.rect[1] >= end && e.rect[1] + e.rect[3] <= top + ROOM.1 + 0.5, "tribe {tribe}: {} at {:?}", e.text, e.rect);
                        end = e.rect[1] + e.rect[3];
                    }
                }
            }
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
        crate::options::EVERY.set(None);
    }
}
