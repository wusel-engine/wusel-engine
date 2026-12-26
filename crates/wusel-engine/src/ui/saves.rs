//! The load/save page (container 33): the save slots under the user
//! directory with name and date, a name field, save, load (click a
//! selected slot again) and delete; plus the autosave line of the game
//! settings page (container 38).

use super::{Ui, UiEvent};
use crate::savegame::SaveEntry;
use wusel_formats::guidat::Control;
use wusel_gpu::text::CHOSEN;

/// Visible rows (controls 915..924).
const ROWS: usize = 10;
const ROW0: u16 = 915;
const EDIT: u16 = 914;
const SAVE: u16 = 912;
const DELETE: u16 = 913;
const UP: u16 = 925;
const DOWN: u16 = 926;
const BAR: u16 = 927;
const NAME_LENGTH: usize = 40;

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
        self.saves.list = crate::savegame::list_s4();
        // and those of matches with another game
        for (path, head, date) in crate::savegame::list_matches() {
            if head.has(wusel_match::GameId::S4) {
                let modified = std::fs::metadata(&path).and_then(|m| m.modified()).unwrap_or(std::time::UNIX_EPOCH);
                let name = crate::savegame::display_name(&path);
                self.saves.list.push(SaveEntry { name, date, path, modified });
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
                    // name plus date ran over the side bar. All of it is told
                    // to whoever points at it.
                    let t = s.name.clone();
                    let whole = format!("{} · {}", s.name, s.date);
                    self.set_text(33, id, t);
                    self.set_hidden(33, id, false);
                    let sel = self.saves.sel == Some(i);
                    self.set_pressed(33, id, sel);
                    if let Some(k) = self.ctl(33, id) {
                        k.font = sel.then_some(CHOSEN);
                        k.tip = Some(whole);
                    }
                }
                None => {
                    self.set_text(33, id, String::new());
                    self.set_pressed(33, id, false);
                    self.set_hidden(33, id, true);
                    if let Some(k) = self.ctl(33, id) {
                        k.tip = None;
                    }
                }
            }
        }
        if crate::options::on("save_name") && self.saves.name.trim().is_empty() && !self.saves.editing {
            // a ready name for a new save (a phone has no keyboard at hand):
            // tap the field to change it
            self.saves.name = crate::savegame::suggest(&self.map_title);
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

    /// Its text, how many letters it may have, and from where to where it reaches down the screen,
    /// with the button that saves.
    pub fn name_field(&self) -> (&str, usize, Option<[f32; 2]>) {
        let at = |c: &wusel_formats::guidat::Container| {
            let all = c.controls.iter().filter(|k| [EDIT, SAVE].contains(&k.id));
            let all = all.map(|k| (c.y as f32 + k.y as f32, k.height as f32));
            all.map(|(y, h)| [y, y + h]).reduce(|a, b| [a[0].min(b[0]), a[1].max(b[1])])
        };
        (&self.saves.name, NAME_LENGTH, self.container(33).and_then(at))
    }

    pub fn type_text(&mut self, s: &str) -> bool {
        if !self.saves.editing || !self.is_open(33) {
            self.saves.editing = false;
            return false;
        }
        for c in s.chars() {
            if !c.is_control() && self.saves.name.chars().count() < NAME_LENGTH {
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
            // (letters come as text)
            _ => return None,
        })
    }

    // ---- autosave line on the game settings page (38) ----

    /// How often the match is saved by itself.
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

#[cfg(test)]
mod tests {
    use super::*;
    use winit::keyboard::KeyCode;

    /// The name of a save: whoever clicks the field writes in it, Enter saves under what is there, and
    /// Escape, or a click beside it, only ends the writing (with the installed game only).
    #[test]
    fn a_name_of_ones_own() {
        let Some(dir) = wusel_formats::install::find() else { return };
        let rules = wusel_game::rules::Rules::load(&dir, false).unwrap();
        for tribe in 0..5 {
            let mut ui = Ui::new(&dir, tribe, rules.names()).unwrap();
            ui.open_container(33);
            let middle = |ui: &Ui, id: u16| {
                let c = ui.container(33).unwrap();
                let k = c.controls.iter().find(|k| k.id == id).unwrap();
                (f32::from(c.x + k.x) + f32::from(k.width) / 2.0, f32::from(c.y + k.y) + f32::from(k.height) / 2.0)
            };
            let click = |ui: &mut Ui, id: u16| {
                let (x, y) = middle(ui, id);
                assert!(ui.covers(x, y));
                ui.click(x, y).into_iter().chain(ui.mouse_up(x, y)).last()
            };
            // (one that was made for the match goes, so that nobody has to delete it)
            (ui.saves.name, ui.saves.auto_name) = ("The Bay - 26 Dec".into(), true);
            assert!(!ui.editing_text() && !ui.type_text("x"));
            click(&mut ui, EDIT);
            assert!(ui.editing_text(), "tribe {tribe}: a click on the field and nobody writes");
            assert_eq!(ui.name_field().0, "");
            assert!(ui.edit_key(KeyCode::KeyH).is_none(), "letters are for `type_text`");
            assert!(ui.type_text("Hill"));
            assert!(matches!(ui.edit_key(KeyCode::Escape), Some(None)) && !ui.editing_text());
            // one's own stays, and is gone on with
            click(&mut ui, EDIT);
            assert!(ui.type_text("s") && ui.edit_key(KeyCode::Backspace).is_some() && ui.type_text("y"));
            assert_eq!(ui.name_field().0, "Hilly");
            assert!(matches!(ui.edit_key(KeyCode::Enter), Some(Some(UiEvent::SaveAs(n))) if n == "Hilly"));
            click(&mut ui, EDIT);
            assert!(matches!(click(&mut ui, SAVE), Some(UiEvent::SaveAs(n)) if n == "Hilly") && !ui.editing_text());
        }
    }
}
