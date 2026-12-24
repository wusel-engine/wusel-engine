//! The engine settings screen (main menu → Options → Engine settings) and
//! the first-launch screen, owner-drawn in the menu's 800×600 design space.
//!
//! Settings: the preset row (choose, copy, rename, delete), a search box,
//! the categories on the left, the options of the category (or the search
//! hits) on the right, and the description of the option or preset under
//! the pointer or selected. Typing goes into the search box (or the name
//! being typed); arrows move and change, Enter changes, Esc steps back.
//! Only what does something in one of the installed games is shown.

use crate::options::{self, CATEGORIES, Category, Opt, Preset, Scope, Store, title};
use crate::painter::{Painter, inside};
use crate::text::Align;
use wusel_match::GameId;
use wusel_options::Game;

/// What the menu has to apply after a change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    /// Leave the screen.
    Back,
    /// The language changed: texts again.
    Language,
    /// The window's resizing (the preset) changed.
    Display,
    /// Fullscreen was switched on or off.
    Fullscreen(bool),
    /// A volume changed.
    Audio,
    None,
}

/// Keys besides text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Up,
    Down,
    Left,
    Right,
    PageUp,
    PageDown,
    Home,
    End,
    Tab,
}

const PANEL: [f32; 4] = [20.0, 12.0, 760.0, 576.0];
const PRESET_BOX: [f32; 4] = [115.0, 54.0, 290.0, 28.0];
const PREV: [f32; 4] = [115.0, 54.0, 32.0, 28.0];
const NEXT: [f32; 4] = [373.0, 54.0, 32.0, 28.0];
const COPY: [f32; 4] = [413.0, 54.0, 112.0, 28.0];
const RENAME: [f32; 4] = [531.0, 54.0, 112.0, 28.0];
const DELETE: [f32; 4] = [649.0, 54.0, 116.0, 28.0];
const SEARCH: [f32; 4] = [115.0, 92.0, 650.0, 26.0];
const CATS: [f32; 4] = [35.0, 130.0, 170.0, 273.0];
const CAT_ROW: f32 = 32.0;
const LIST: [f32; 4] = [215.0, 130.0, 550.0, 273.0];
const ROW: f32 = 27.0;
const VALUE_X: f32 = 560.0;
const DESC: [f32; 4] = [35.0, 411.0, 730.0, 129.0];
/// The text in it, below the title: six lines (see the test).
const DESC_TEXT: [f32; 4] = [DESC[0] + 10.0, DESC[1] + 30.0, DESC[2] - 20.0, DESC[3] - 32.0];
const BACK: [f32; 4] = [610.0, 548.0, 155.0, 30.0];

/// What the pointer is over (the description panel follows it).
#[derive(Clone, Copy, PartialEq)]
enum Hover {
    Preset,
    Row(usize),
    Cat(usize),
    None,
}

pub struct SettingsScreen {
    /// Those at hand; all of them are in the menu.
    presets: Vec<Preset>,
    /// The categories that have options here.
    cats: Vec<Category>,
    cat: usize,
    /// Selected row of the list.
    sel: usize,
    scroll: usize,
    search: String,
    /// The search box was tapped (on-screen keyboards).
    search_focus: bool,
    /// The preset's new name while typing it.
    renaming: Option<String>,
    /// Delete was pressed once: the second press deletes.
    confirm_delete: bool,
    pointer: (f32, f32),
    pub status: String,
    store: Store,
    /// The installed games: only their options are shown.
    games: Vec<Game>,
}

impl Default for SettingsScreen {
    fn default() -> Self {
        Self::new()
    }
}

impl SettingsScreen {
    pub fn new() -> Self {
        let store = options::store();
        let games: Vec<Game> = wusel_match::files::installed().into_iter().map(Game::from).collect();
        let has_options = |c: &Category| wusel_options::list(&games, Some(*c)).any(options::offered);
        SettingsScreen {
            presets: options::at_hand(),
            cats: CATEGORIES.into_iter().filter(has_options).collect(),
            cat: 1,
            sel: 0,
            scroll: 0,
            search: String::new(),
            search_focus: false,
            renaming: None,
            confirm_delete: false,
            pointer: (0.0, 0.0),
            status: String::new(),
            store,
            games,
        }
    }

    /// Open on the given category (`WUSEL_MENU_SCREEN=settings:<n>`).
    pub fn open_category(&mut self, c: usize) {
        self.cat = c.min(self.cats.len() - 1);
        self.sel = 0;
        self.scroll = 0;
    }

    /// Type into the search box (screenshots, tests).
    pub fn set_search(&mut self, s: &str) {
        self.search = s.into();
        self.sel = 0;
        self.scroll = 0;
    }

    /// A text field takes the keys (on-screen keyboards show up). On
    /// computers typing always goes into the search box.
    pub fn wants_text(&self) -> bool {
        self.renaming.is_some() || self.search_focus || !cfg!(target_os = "android")
    }

    fn rows(&self) -> Vec<&'static Opt> {
        if !self.search.trim().is_empty() {
            let mut hits = wusel_options::search(&self.search, &self.games, |k| tr!(k));
            hits.retain(|o| options::offered(o));
            return hits;
        }
        let c = self.cats[self.cat];
        wusel_options::list(&self.games, Some(c)).filter(|o| options::offered(o)).collect()
    }

    fn list_top(&self) -> f32 {
        // the general settings carry a note that presets leave them alone
        if self.search.trim().is_empty() && self.cats[self.cat] == Category::General {
            LIST[1] + 26.0
        } else {
            LIST[1]
        }
    }

    fn visible(&self) -> usize {
        ((LIST[1] + LIST[3] - self.list_top()) / ROW) as usize
    }

    fn value(o: &Opt) -> i32 {
        if o.scope == Scope::Global {
            options::global_value(o, &crate::settings::get())
        } else {
            // in a network game the host's value of a shared option
            options::value(o.key)
        }
    }

    /// The name of an option, and for which games it is unless it is for all.
    fn heading(&self, o: &Opt) -> String {
        let name = tr!(&o.name_key());
        if self.games.len() == 1 || o.games.len() == Game::ALL.len() {
            return name;
        }
        let games = GameId::ALL.into_iter().filter(|&g| o.games.contains(&g.into())).map(GameId::title);
        format!("{name} · {}", games.collect::<Vec<_>>().join(", "))
    }

    /// The description of an option, with whether every player of a
    /// network game shares it. `tr` has the texts.
    fn describe(o: &Opt, tr: impl Fn(&str) -> String) -> String {
        let mut text = tr(&o.desc_key());
        // a match keeps the rules it began with
        if o.scope == Scope::Rule && !matches!(o.cat, Category::Multiplayer | Category::Advanced) {
            text = format!("{text} {}", tr("opt-next-game"));
        }
        match o.scope {
            Scope::Global => text,
            Scope::Local => format!("{text}\n{}", tr("opt-scope-local")),
            Scope::Rule => format!("{text}\n{}", tr("opt-scope-rule")),
        }
    }

    /// Step option `o` forward (1) or back (−1), wrapping around.
    fn step(&mut self, o: &Opt, dir: i32) -> Effect {
        if o.scope != Scope::Global && options::forced_vanilla() {
            self.status = tr!("settings-forced-vanilla");
            return Effect::None;
        }
        if o.scope == Scope::Rule && options::host_rules() {
            self.status = tr!("settings-host-rules");
            return Effect::None;
        }
        let was = options::active().id;
        let v = options::step(o, Self::value(o), dir);
        if let Err(e) = options::set(o.key, v) {
            self.status = tr!("settings-save-failed", error = e.to_string().as_str());
            return Effect::None;
        }
        let now = options::active();
        if now.id != was {
            // a built-in preset was edited: its copy is active now
            self.status = tr!("settings-copied", name = title(&now).as_str());
            self.presets = options::at_hand();
        }
        match o.key {
            "language" => Effect::Language,
            "fullscreen" => Effect::Fullscreen(v != 0),
            "resizable_window" => Effect::Display,
            "fx_volume" | "music_volume" => Effect::Audio,
            _ => Effect::None,
        }
    }

    fn preset_index(&self) -> usize {
        let id = options::active().id;
        self.presets.iter().position(|p| p.id == id).unwrap_or(0)
    }

    fn choose_preset(&mut self, dir: i32) -> Effect {
        if options::forced_vanilla() {
            self.status = tr!("settings-forced-vanilla");
            return Effect::None;
        }
        self.renaming = None;
        self.confirm_delete = false;
        let n = self.presets.len() as i32;
        let i = (self.preset_index() as i32 + dir).rem_euclid(n.max(1)) as usize;
        if let Some(p) = self.presets.get(i).cloned() {
            self.status = tr!("settings-preset-chosen", name = title(&p).as_str());
            options::set_active(p);
        }
        Effect::Display
    }

    fn copy_preset(&mut self) {
        let cur = options::active();
        match self.store.copy(&cur, &tr!("preset-copy-name", name = title(&cur).as_str())) {
            Ok(p) => {
                self.status = tr!("settings-copied", name = title(&p).as_str());
                options::set_active(p);
                self.presets = options::at_hand();
            }
            Err(e) => self.status = tr!("settings-save-failed", error = e.to_string().as_str()),
        }
    }

    fn start_rename(&mut self) {
        let cur = options::active();
        if !cur.custom {
            self.status = tr!("settings-builtin-fixed");
            return;
        }
        self.confirm_delete = false;
        self.renaming = Some(cur.name.clone());
    }

    fn finish_rename(&mut self) {
        let Some(name) = self.renaming.take() else { return };
        if options::clean_name(&name).is_empty() {
            return;
        }
        match self.store.rename(&options::active().id, &name) {
            Ok(p) => {
                options::set_active(p);
                self.presets = options::at_hand();
                self.status.clear();
            }
            Err(e) => self.status = tr!("settings-save-failed", error = e.to_string().as_str()),
        }
    }

    fn delete_preset(&mut self) -> Effect {
        let cur = options::active();
        if !cur.custom {
            self.status = tr!("settings-builtin-fixed");
            return Effect::None;
        }
        // (what was only changed goes back to the built-in one, and can be brought back in the menu)
        if !self.confirm_delete && wusel_options::working(&cur.id).is_none() {
            self.confirm_delete = true;
            self.status = tr!("settings-delete-confirm", name = cur.name.as_str());
            return Effect::None;
        }
        self.confirm_delete = false;
        if let Err(e) = self.store.delete(&cur.id) {
            self.status = tr!("settings-save-failed", error = e.to_string().as_str());
            return Effect::None;
        }
        // back to the built-in preset it came from
        let base = Preset::builtin(cur.base);
        self.status = tr!("settings-deleted", name = title(&cur).as_str(), base = title(&base).as_str());
        options::set_active(base);
        self.presets = options::at_hand();
        Effect::Display
    }

    pub fn mouse_move(&mut self, x: f32, y: f32) {
        self.pointer = (x, y);
    }

    fn hover(&self) -> Hover {
        let (x, y) = self.pointer;
        if inside(PRESET_BOX, x, y) {
            return Hover::Preset;
        }
        if inside(CATS, x, y) {
            let i = ((y - CATS[1]) / CAT_ROW) as usize;
            if i < self.cats.len() {
                return Hover::Cat(i);
            }
        }
        let top = self.list_top();
        if inside([LIST[0], top, LIST[2], LIST[1] + LIST[3] - top], x, y) {
            let i = self.scroll + ((y - top) / ROW) as usize;
            if i < self.rows().len() {
                return Hover::Row(i);
            }
        }
        Hover::None
    }

    /// A click (design pixels); `right`: the right button (steps back).
    pub fn click(&mut self, x: f32, y: f32, right: bool) -> Effect {
        self.pointer = (x, y);
        if self.renaming.is_some() {
            if inside(COPY, x, y) {
                self.finish_rename();
            } else if inside(RENAME, x, y) {
                self.renaming = None;
            }
            return Effect::None;
        }
        if !inside(DELETE, x, y) {
            self.confirm_delete = false;
        }
        self.search_focus = inside(SEARCH, x, y);
        if inside(BACK, x, y) {
            return Effect::Back;
        }
        if inside(PREV, x, y) {
            return self.choose_preset(-1);
        }
        if inside(NEXT, x, y) || inside(PRESET_BOX, x, y) {
            return self.choose_preset(if right { -1 } else { 1 });
        }
        if inside(COPY, x, y) {
            self.copy_preset();
            return Effect::None;
        }
        if inside(RENAME, x, y) {
            self.start_rename();
            return Effect::None;
        }
        if inside(DELETE, x, y) {
            return self.delete_preset();
        }
        match self.hover() {
            Hover::Cat(i) => {
                self.search.clear();
                self.open_category(i);
                Effect::None
            }
            Hover::Row(i) => {
                self.sel = i;
                let o = self.rows()[i];
                self.step(o, if right { -1 } else { 1 })
            }
            _ => Effect::None,
        }
    }

    pub fn scroll(&mut self, lines: i32) {
        let max = self.rows().len().saturating_sub(self.visible());
        self.scroll = (self.scroll as i32 - lines).clamp(0, max as i32) as usize;
    }

    fn keep_visible(&mut self) {
        let n = self.visible();
        if self.sel < self.scroll {
            self.scroll = self.sel;
        } else if self.sel >= self.scroll + n {
            self.scroll = self.sel + 1 - n;
        }
    }

    pub fn key(&mut self, k: Key) -> Effect {
        if self.renaming.is_some() {
            return Effect::None;
        }
        let n = self.rows().len();
        match k {
            Key::Up => self.sel = self.sel.saturating_sub(1),
            Key::Down => self.sel = (self.sel + 1).min(n.saturating_sub(1)),
            Key::Home => self.sel = 0,
            Key::End => self.sel = n.saturating_sub(1),
            Key::PageUp | Key::PageDown | Key::Tab => {
                let d = if k == Key::PageUp { self.cats.len() - 1 } else { 1 };
                self.search.clear();
                self.open_category((self.cat + d) % self.cats.len());
            }
            Key::Left | Key::Right => {
                if let Some(o) = self.rows().get(self.sel).copied() {
                    return self.step(o, if k == Key::Left { -1 } else { 1 });
                }
            }
        }
        self.keep_visible();
        Effect::None
    }

    /// A typed character; Enter is `'\n'`.
    pub fn type_char(&mut self, c: char) -> Effect {
        if let Some(name) = self.renaming.as_mut() {
            if c == '\n' || c == '\r' {
                self.finish_rename();
            } else if !c.is_control() && name.chars().count() < 32 {
                name.push(c);
            }
            return Effect::None;
        }
        if c == '\n' || c == '\r' {
            self.search_focus = false;
            if let Some(o) = self.rows().get(self.sel).copied() {
                return self.step(o, 1);
            }
            return Effect::None;
        }
        if !c.is_control() && self.search.chars().count() < 40 {
            self.search.push(c);
            self.sel = 0;
            self.scroll = 0;
        }
        Effect::None
    }

    pub fn backspace(&mut self) {
        if let Some(name) = self.renaming.as_mut() {
            name.pop();
        } else if self.search.pop().is_some() {
            self.sel = 0;
            self.scroll = 0;
        }
    }

    /// Escape: ends typing a name, clears the search; false = leave.
    pub fn escape(&mut self) -> bool {
        if self.renaming.take().is_some() {
            return true;
        }
        if self.confirm_delete {
            self.confirm_delete = false;
            self.status.clear();
            return true;
        }
        if !self.search.is_empty() {
            self.search.clear();
            self.search_focus = false;
            self.sel = 0;
            self.scroll = 0;
            return true;
        }
        false
    }

    fn button(p: &mut Painter, r: [f32; 4], label: &str, hot: bool, enabled: bool) {
        p.rect(r, if hot && enabled { [120, 95, 45, 240] } else { [70, 55, 30, 230] });
        p.rect([r[0], r[1] + r[3] - 2.0, r[2], 2.0], [200, 160, 80, 200]);
        p.text_fmt_dim(label, 9, [r[0] + 4.0, r[1], r[2] - 8.0, r[3]], 4, 0, !enabled);
    }

    pub fn render(&mut self, p: &mut Painter) {
        let (px, py) = self.pointer;
        let forced = options::forced_vanilla();
        let host_rules = options::host_rules();
        let active = options::effective();
        p.rect(PANEL, [0, 0, 0, 238]);
        p.rect([PANEL[0], PANEL[1], PANEL[2], 3.0], [200, 160, 80, 255]);
        p.line(&tr!("settings-title"), 1, [35.0, 18.0, 500.0, 30.0], Align::Left, true);

        // presets
        p.text_fmt(&tr!("settings-preset"), 9, [35.0, PRESET_BOX[1], 78.0, PRESET_BOX[3]], 3, 0);
        p.rect(PRESET_BOX, [30, 24, 14, 240]);
        let name = match &self.renaming {
            Some(n) => format!("{n}_"),
            None if forced => tr!("settings-preset-launcher", name = title(&active).as_str()),
            None => title(&active),
        };
        let r = [PREV[0] + PREV[2], PRESET_BOX[1], NEXT[0] - PREV[0] - PREV[2], PRESET_BOX[3]];
        p.text_fmt_dim(&name, 3, r, 4, 0, forced);
        if self.renaming.is_none() {
            for (b, s) in [(PREV, "<"), (NEXT, ">")] {
                if inside(b, px, py) {
                    p.rect(b, [255, 240, 200, 40]);
                }
                p.text_fmt_dim(s, 1, b, 4, 0, forced);
            }
        }
        let custom = active.custom && !forced;
        if self.renaming.is_some() {
            Self::button(p, COPY, &tr!("settings-ok"), inside(COPY, px, py), true);
            Self::button(p, RENAME, &tr!("settings-cancel"), inside(RENAME, px, py), true);
        } else {
            Self::button(p, COPY, &tr!("settings-copy"), inside(COPY, px, py), !forced);
            Self::button(p, RENAME, &tr!("settings-rename"), inside(RENAME, px, py), custom);
            let del = match () {
                _ if self.confirm_delete => tr!("settings-delete-really"),
                _ if wusel_options::working(&active.id).is_some() => tr!("page-reset"),
                _ => tr!("settings-delete"),
            };
            Self::button(p, DELETE, &del, inside(DELETE, px, py), custom);
        }

        // search
        p.text_fmt(&tr!("settings-search"), 9, [35.0, SEARCH[1], 78.0, SEARCH[3]], 3, 0);
        p.rect(SEARCH, [30, 24, 14, 240]);
        let typing = self.renaming.is_none() && (self.search_focus || !cfg!(target_os = "android"));
        if self.search.is_empty() && !self.search_focus {
            p.text_fmt_dim(&tr!("settings-search-hint"), 9, [SEARCH[0] + 8.0, SEARCH[1], SEARCH[2] - 16.0, SEARCH[3]], 3, 0, true);
        } else {
            let s = if typing { format!("{}_", self.search) } else { self.search.clone() };
            p.text_fmt(&s, 9, [SEARCH[0] + 8.0, SEARCH[1], SEARCH[2] - 16.0, SEARCH[3]], 3, 0);
        }

        // categories
        let searching = !self.search.trim().is_empty();
        let hover = self.hover();
        p.rect([CATS[0] - 5.0, CATS[1] - 4.0, CATS[2] + 5.0, CATS[3] + 4.0], [20, 16, 10, 200]);
        for (i, c) in self.cats.iter().enumerate() {
            let r = [CATS[0], CATS[1] + i as f32 * CAT_ROW, CATS[2] - 5.0, CAT_ROW - 4.0];
            let on = !searching && i == self.cat;
            if on {
                p.rect(r, [140, 105, 45, 230]);
            } else if hover == Hover::Cat(i) {
                p.rect(r, [255, 240, 200, 35]);
            }
            p.text_fmt(&tr!(c.key()), if on { 3 } else { 9 }, [r[0] + 8.0, r[1], r[2] - 12.0, r[3]], 3, 0);
        }

        // options
        let rows = self.rows();
        p.rect([LIST[0] - 5.0, LIST[1] - 4.0, LIST[2] + 5.0, LIST[3] + 4.0], [20, 16, 10, 200]);
        if !searching && self.cats[self.cat] == Category::General {
            p.text_fmt(&tr!("settings-general-note"), 12, [LIST[0] + 6.0, LIST[1], LIST[2] - 12.0, 22.0], 3, 0);
        }
        if searching && rows.is_empty() {
            p.text_fmt_dim(&tr!("settings-no-hits"), 9, [LIST[0] + 10.0, LIST[1], LIST[2] - 20.0, ROW], 3, 0, true);
        }
        let top = self.list_top();
        for (n, (i, o)) in rows.iter().enumerate().skip(self.scroll).take(self.visible()).enumerate() {
            let y = top + n as f32 * ROW;
            let r = [LIST[0], y, LIST[2] - 5.0, ROW - 2.0];
            if i == self.sel {
                p.rect(r, [140, 105, 45, 200]);
            } else if hover == Hover::Row(i) {
                p.rect(r, [255, 240, 200, 35]);
            }
            let mut label = tr!(&o.name_key());
            if searching {
                label = format!("{label} · {}", tr!(o.cat.key()));
            }
            let fixed = (o.scope != Scope::Global && forced) || (o.scope == Scope::Rule && host_rules);
            if o.scope == Scope::Rule {
                label = format!("{label} {}", tr!("opt-scope-rule-tag"));
            }
            p.text_fmt_dim(&label, 9, [r[0] + 10.0, y, VALUE_X - r[0] - 20.0, ROW - 2.0], 3, 0, fixed);
            let v = Self::value(o);
            let val = [VALUE_X, y, LIST[0] + LIST[2] - VALUE_X - 10.0, ROW - 2.0];
            p.text_fmt_dim(&format!("‹ {} ›", options::label(o, v)), 3, val, 4, 0, fixed);
        }
        let total = rows.len();
        if total > self.visible() {
            // scroll position
            let h = LIST[1] + LIST[3] - top;
            let bar = h * self.visible() as f32 / total as f32;
            let y = top + (h - bar) * self.scroll as f32 / (total - self.visible()) as f32;
            p.rect([LIST[0] + LIST[2] - 4.0, y, 3.0, bar], [200, 160, 80, 200]);
        }

        // description
        p.rect(DESC, [30, 24, 14, 230]);
        let (title, text) = match hover {
            Hover::Preset => (title(&active), options::description(&active)),
            Hover::Row(i) => (self.heading(rows[i]), Self::describe(rows[i], |k| tr!(k))),
            Hover::Cat(i) => (tr!(self.cats[i].key()), tr!(&format!("{}-desc", self.cats[i].key()))),
            Hover::None => match rows.get(self.sel) {
                Some(o) if !searching || !rows.is_empty() => (self.heading(o), Self::describe(o, |k| tr!(k))),
                _ => (title(&active), options::description(&active)),
            },
        };
        p.text_fmt(&title, 3, [DESC[0] + 10.0, DESC[1] + 4.0, DESC[2] - 20.0, 24.0], 3, 0);
        p.text_fmt(&text, 9, DESC_TEXT, 0, 0);

        // status and back
        let status = if self.status.is_empty() { tr!("settings-keys") } else { self.status.clone() };
        p.text_fmt(&status, 12, [35.0, BACK[1], BACK[0] - 45.0, BACK[3]], 3, 0);
        Self::button(p, BACK, &tr!("menu-back"), inside(BACK, px, py), true);
    }
}

/// The first-launch screen: what updates, what's new and crash reports
/// do, each with its switch, and Continue.
pub struct FirstLaunch {
    /// (setting key, on): `auto_updates` only where the engine updates itself.
    switches: Vec<(&'static str, bool)>,
    sel: usize,
    pointer: (f32, f32),
}

const FL_PANEL: [f32; 4] = [70.0, 30.0, 660.0, 540.0];
const FL_CONTINUE: [f32; 4] = [310.0, 515.0, 180.0, 36.0];
const FL_SWITCH_X: f32 = 590.0;

impl Default for FirstLaunch {
    fn default() -> Self {
        Self::new()
    }
}

impl FirstLaunch {
    pub fn new() -> Self {
        let s = crate::settings::get();
        let mut switches = Vec::new();
        if !crate::platform::get().manages_updates() {
            switches.push(("auto_updates", s.auto_updates));
        }
        switches.push(("show_changelog", s.show_changelog));
        switches.push(("crash_reports", s.crash_reports));
        FirstLaunch { switches, sel: 0, pointer: (0.0, 0.0) }
    }

    fn row_top(&self, i: usize) -> f32 {
        let start = if self.switches.len() == 3 { 150.0 } else { 185.0 };
        start + i as f32 * 115.0
    }

    fn switch_rect(&self, i: usize) -> [f32; 4] {
        [FL_SWITCH_X, self.row_top(i), 110.0, 30.0]
    }

    pub fn mouse_move(&mut self, x: f32, y: f32) {
        self.pointer = (x, y);
    }

    fn toggle(&mut self, i: usize) {
        if let Some(s) = self.switches.get_mut(i) {
            s.1 = !s.1;
            self.sel = i;
        }
    }

    /// Keep the choices: the screen is done.
    fn done(&self) -> Effect {
        let sw = self.switches.clone();
        crate::settings::update(|s| {
            for (k, on) in &sw {
                match *k {
                    "auto_updates" => s.auto_updates = *on,
                    "show_changelog" => s.show_changelog = *on,
                    _ => s.crash_reports = *on,
                }
            }
            s.first_launch_done = true;
            s.options_view = wusel_menu::world::VIEWS[0].into();
        });
        Effect::Back
    }

    pub fn click(&mut self, x: f32, y: f32) -> Effect {
        self.pointer = (x, y);
        if inside(FL_CONTINUE, x, y) {
            return self.done();
        }
        for i in 0..self.switches.len() {
            let t = self.row_top(i);
            if inside(self.switch_rect(i), x, y) || inside([FL_PANEL[0], t, FL_PANEL[2], 100.0], x, y) {
                self.toggle(i);
            }
        }
        Effect::None
    }

    pub fn key(&mut self, k: Key) -> Effect {
        let n = self.switches.len();
        match k {
            Key::Up => self.sel = self.sel.saturating_sub(1),
            Key::Down | Key::Tab => self.sel = (self.sel + 1).min(n),
            Key::Left | Key::Right if self.sel < n => self.toggle(self.sel),
            _ => {}
        }
        Effect::None
    }

    /// Enter: Continue (or the switch that is selected); Space toggles.
    pub fn type_char(&mut self, c: char) -> Effect {
        match c {
            '\n' | '\r' if self.sel < self.switches.len() => {
                self.toggle(self.sel);
                Effect::None
            }
            '\n' | '\r' => self.done(),
            ' ' => {
                self.toggle(self.sel);
                Effect::None
            }
            _ => Effect::None,
        }
    }

    /// Escape keeps the switches as they are and continues.
    pub fn escape(&mut self) -> Effect {
        self.done()
    }

    pub fn render(&mut self, p: &mut Painter) {
        let (px, py) = self.pointer;
        p.rect([0.0, 0.0, 800.0, 600.0], [0, 0, 0, 150]);
        p.rect(FL_PANEL, [20, 16, 10, 240]);
        p.rect([FL_PANEL[0], FL_PANEL[1], FL_PANEL[2], 3.0], [200, 160, 80, 255]);
        let x = FL_PANEL[0] + 25.0;
        let w = FL_PANEL[2] - 50.0;
        p.line(&tr!("first-title"), 1, [x, FL_PANEL[1] + 14.0, w, 30.0], Align::Left, true);
        p.text_fmt(&tr!("first-intro"), 9, [x, FL_PANEL[1] + 54.0, w, 60.0], 0, 0);
        for (i, (k, on)) in self.switches.clone().into_iter().enumerate() {
            let t = self.row_top(i);
            if i == self.sel {
                p.rect([FL_PANEL[0] + 10.0, t - 6.0, FL_PANEL[2] - 20.0, 108.0], [140, 105, 45, 90]);
            }
            let name = format!("opt-{}", k.replace('_', "-"));
            p.text_fmt(&tr!(&name), 3, [x, t, FL_SWITCH_X - x - 15.0, 30.0], 3, 0);
            p.text_fmt(&tr!(&format!("first-{}", k.replace('_', "-"))), 9, [x, t + 32.0, w, 66.0], 0, 0);
            let r = self.switch_rect(i);
            p.rect(r, if on { [60, 130, 50, 240] } else { [90, 40, 30, 240] });
            if inside(r, px, py) {
                p.rect(r, [255, 240, 200, 40]);
            }
            p.text_fmt(&tr!(if on { "sp-on" } else { "sp-off" }), 3, r, 4, 0);
        }
        let hot = inside(FL_CONTINUE, px, py) || self.sel == self.switches.len();
        SettingsScreen::button(p, FL_CONTINUE, &tr!("first-continue"), hot, true);
        p.text_fmt_dim(&tr!("first-later"), 9, [x, FL_CONTINUE[1] - 30.0, w, 22.0], 4, 0, true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::TextRenderer;

    /// Text that does not fit is cut without a word, so all of it has to.
    #[test]
    fn descriptions_fit() {
        let font = |b: &[u8]| fontdue::Font::from_bytes(b, fontdue::FontSettings::default()).unwrap();
        let latin = font(include_bytes!("../../../assets/fonts/LiberationSans-Regular.ttf"));
        let cjk = font(include_bytes!("../../../assets/fonts/NotoSansSC-Subset.otf"));
        let size = TextRenderer::line_height(9);
        let rows = (DESC_TEXT[3] / (size + 1.0)) as usize;
        for (lang, ftl) in crate::tr::CATALOGS {
            let mut c = crate::tr::Catalogs::new(lang);
            c.add(lang, ftl).unwrap();
            let mut widths = std::collections::HashMap::new();
            let mut advance = |ch: char| {
                let f = if latin.lookup_glyph_index(ch) != 0 { &latin } else { &cjk };
                *widths.entry(ch).or_insert_with(|| f.metrics(ch, size).advance_width)
            };
            let options = options::OPTIONS.iter().map(|o| (o.key, SettingsScreen::describe(o, |k| c.text(k))));
            let presets = options::BUILTIN.iter().map(|&b| (b, c.text(&format!("preset-{b}-desc"))));
            for (key, text) in options.chain(presets) {
                let lines = crate::painter::wrap(&text, DESC_TEXT[2], |l| l.chars().map(&mut advance).sum());
                assert!(lines.len() <= rows, "{lang}: {key} takes {} of {rows} lines", lines.len());
            }
        }
    }
}
