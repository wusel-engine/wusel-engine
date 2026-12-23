//! The load/save page (container 33): the save slots under the user
//! directory with name and date, a name field, save, load (click a
//! selected slot again) and delete; plus the autosave line of the game
//! settings page (container 38).

use super::{Ui, UiEvent};
use crate::spmenu::SaveEntry;
use wusel_formats::guidat::Control;

/// Visible rows (controls 915..924).
const ROWS: usize = 10;
const ROW0: u16 = 915;
const EDIT: u16 = 914;
const SAVE: u16 = 912;
const DELETE: u16 = 913;
const UP: u16 = 925;
const DOWN: u16 = 926;
const BAR: u16 = 927;

#[derive(Default)]
pub struct SavePage {
    pub list: Vec<SaveEntry>,
    pub scroll: usize,
    pub sel: Option<usize>,
    /// Name in the edit field.
    pub name: String,
    /// The edit field has the keyboard.
    pub editing: bool,
    /// `name` is the ready-made one (cleared when the field is tapped).
    auto_name: bool,
    loaded: bool,
}

/// Autosave intervals offered (minutes, 0 = off).
const AUTOSAVE: [u32; 6] = [0, 5, 10, 15, 30, 60];

impl Ui {
    /// Re-read the save directory (after saving/deleting, on opening).
    pub fn refresh_saves(&mut self) {
        self.saves.list = crate::spmenu::list_saves();
        // and those of matches with another game
        for (path, head, date) in crate::savegame::list_matches() {
            if head.has(wusel_match::GameId::S4) {
                let modified = std::fs::metadata(&path).and_then(|m| m.modified()).unwrap_or(std::time::UNIX_EPOCH);
                let name = crate::savegame::display_name(&path);
                self.saves.list.push(crate::spmenu::SaveEntry { cloud: None, name, date, path, modified });
            }
        }
        self.saves.list.sort_by_key(|s| std::cmp::Reverse(s.modified));
        self.saves.loaded = true;
        if self.saves.sel.is_some_and(|i| i >= self.saves.list.len()) {
            self.saves.sel = None;
        }
        let max = self.saves.list.len().saturating_sub(ROWS);
        self.saves.scroll = self.saves.scroll.min(max);
    }

    pub(super) fn fill_saves(&mut self) {
        if !self.saves.loaded {
            self.refresh_saves();
        }
        for row in 0..ROWS {
            let id = ROW0 + row as u16;
            let i = self.saves.scroll + row;
            match self.saves.list.get(i) {
                Some(s) => {
                    // the name alone: the list is newest first, and a long
                    // name plus date ran over the side bar
                    let t = s.name.clone();
                    self.set_text(33, id, t);
                    self.set_hidden(33, id, false);
                    let sel = self.saves.sel == Some(i);
                    self.set_pressed(33, id, sel);
                    if let Some(k) = self.ctl(33, id) {
                        // the selected slot in yellow
                        k.font = sel.then_some(12);
                    }
                }
                None => {
                    self.set_text(33, id, String::new());
                    self.set_pressed(33, id, false);
                    self.set_hidden(33, id, true);
                }
            }
        }
        if crate::options::on("save_name") && self.saves.name.trim().is_empty() && !self.saves.editing {
            // a ready name for a new save (a phone has no keyboard at hand):
            // "Game 11-03 14.52" — tap the field to change it
            let now = crate::spmenu::format_time(std::time::SystemTime::now());
            self.saves.name = tr!("ui-save-default-name", time = &now.get(5..).unwrap_or(&now).replace(':', "."));
            self.saves.auto_name = true;
        }
        let caret = if self.saves.editing { "_" } else { "" };
        let t = format!("{}{caret}", self.saves.name);
        self.set_text(33, EDIT, t);
        // as in the original: the progress bar
        // only shows while saving, the scroll buttons need more than 10
        // saves, "save" needs a name, delete only for a chosen save
        let n = self.saves.list.len();
        self.set_hidden(33, BAR, true);
        self.set_disabled(33, UP, n <= ROWS);
        self.set_disabled(33, DOWN, n <= ROWS);
        self.set_disabled(33, SAVE, self.saves.name.trim().is_empty());
        self.set_hidden(33, DELETE, self.saves.sel.is_none());
    }

    pub(super) fn saves_action(&mut self, k: &Control) -> Option<UiEvent> {
        match k.id {
            SAVE => {
                self.saves.editing = false;
                let name = self.take_name();
                (!name.is_empty()).then_some(UiEvent::SaveAs(name))
            }
            DELETE => {
                let s = self.saves.list.get(self.saves.sel?)?;
                let p = s.path.clone();
                self.saves.sel = None;
                Some(UiEvent::DeleteSave(p))
            }
            EDIT => {
                if self.saves.auto_name && !self.saves.editing {
                    self.saves.name.clear();
                }
                self.saves.auto_name = false;
                self.saves.editing = true;
                Some(UiEvent::Clicked)
            }
            UP => {
                self.saves.scroll = self.saves.scroll.saturating_sub(1);
                Some(UiEvent::Clicked)
            }
            DOWN => {
                let max = self.saves.list.len().saturating_sub(ROWS);
                self.saves.scroll = (self.saves.scroll + 1).min(max);
                Some(UiEvent::Clicked)
            }
            id if (ROW0..ROW0 + ROWS as u16).contains(&id) => {
                let i = self.saves.scroll + (id - ROW0) as usize;
                let s = self.saves.list.get(i)?.clone();
                if self.saves.sel == Some(i) {
                    return Some(UiEvent::LoadSave(s.path));
                }
                self.saves.sel = Some(i);
                self.saves.name = s.name;
                self.saves.auto_name = false;
                self.saves.editing = false;
                Some(UiEvent::Clicked)
            }
            _ => None,
        }
    }

    /// The name to save under; a ready-made name is used once (the next
    /// save gets a new one instead of overwriting this).
    fn take_name(&mut self) -> String {
        let name = self.saves.name.trim().to_string();
        if self.saves.auto_name {
            self.saves.name.clear();
            self.saves.auto_name = false;
        }
        name
    }

    /// Keyboard text while the name field has the focus; true if used.
    /// The save name field has the keyboard.
    pub fn editing_text(&self) -> bool {
        self.saves.editing && self.is_open(33)
    }

    pub fn type_text(&mut self, s: &str) -> bool {
        if !self.saves.editing || !self.is_open(33) {
            self.saves.editing = false;
            return false;
        }
        for c in s.chars() {
            if !c.is_control() && self.saves.name.chars().count() < 40 {
                self.saves.name.push(c);
            }
        }
        true
    }

    /// Backspace / Enter / Escape in the name field; `Some` if used.
    pub fn edit_key(&mut self, key: winit::keyboard::KeyCode) -> Option<Option<UiEvent>> {
        use winit::keyboard::KeyCode;
        if !self.saves.editing || !self.is_open(33) {
            return None;
        }
        Some(match key {
            KeyCode::Backspace => {
                self.saves.name.pop();
                None
            }
            KeyCode::Enter | KeyCode::NumpadEnter => {
                self.saves.editing = false;
                let name = self.take_name();
                (!name.is_empty()).then_some(UiEvent::SaveAs(name))
            }
            KeyCode::Escape => {
                self.saves.editing = false;
                None
            }
            _ => None,
        })
    }

    // ---- autosave line on the game settings page (38) ----

    /// Rectangle of the autosave line (window pixels), when page 38 is open.
    pub(super) fn autosave_rect(&self) -> Option<[f32; 4]> {
        if !self.is_open(38) {
            return None;
        }
        let c = self.container(38)?;
        Some([c.x as f32 + 16.0, c.y as f32 + 250.0, 180.0, 22.0])
    }

    pub(super) fn autosave_text(&self) -> String {
        match crate::settings::get().autosave_minutes {
            0 => tr!("ui-autosave-off"),
            m => tr!("ui-autosave-every", count = m),
        }
    }

    pub(super) fn autosave_click(&mut self) {
        crate::settings::update(|s| {
            let i = AUTOSAVE
                .iter()
                .position(|&v| v >= s.autosave_minutes)
                .unwrap_or(0);
            s.autosave_minutes = AUTOSAVE[(i + 1) % AUTOSAVE.len()];
        });
    }
}
