// SPDX-License-Identifier: GPL-3.0-or-later

//! The script of a map ([`wusel_match::script`]): as a text with help for every word, and as
//! rules for those who do not want to write.

mod blocks;
pub(crate) mod sheet;
mod texts;
mod write;

use crate::{
    acts::Do,
    desk::{Desk, Out},
    pages::Sheet,
};
use sheet::Sheet as Text;
use wusel_map::doc::{Document, Game, Script};
use wusel_match::{
    GameId,
    script::{blocks::Side, check::Found, hints::Hints},
};
use wusel_ui::{
    node::Sign,
    page::{Body, Entry, Item, Page, Rank, Value},
};

/// What of it is on the page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum View {
    Text,
    /// One line of it in a field, for those without a keyboard.
    Line,
    /// All rules.
    Rules,
    /// One rule.
    Rule(usize),
    /// One sentence of it; `None`: a new one.
    Sentence {
        rule: usize,
        side: Side,
        n: Option<usize>,
    },
    /// The words it can be about.
    Words {
        rule: usize,
        side: Side,
        n: Option<usize>,
    },
    /// What a rule can wait for.
    Events(usize),
    /// Everything it says, by language.
    Texts,
}

impl View {
    /// Of its page.
    pub fn name(self) -> &'static str {
        match self {
            View::Text => "script",
            View::Line => "script line",
            View::Rules => "rules",
            View::Rule(_) => "rule",
            View::Sentence { .. } => "sentence",
            View::Words { .. } => "script words",
            View::Events(_) => "script events",
            View::Texts => "script texts",
        }
    }
}

/// Somebody works on the script. It is a part of the map again when the page is left.
#[derive(Default)]
pub(crate) struct Writing {
    pub text: Text,
    /// Of the text, when it was the same as in the map.
    kept: u64,
    /// When something was typed last, and of which text the mistakes are.
    typed_at: f64,
    checked: Option<u64>,
    found: Vec<Found>,
    /// What may stand at the caret, which one is chosen, and the first that is seen.
    hints: Hints,
    chosen: usize,
    first: usize,
    /// What the pointer pressed last, for two presses in one place.
    pressed: (f64, usize, u8),
    /// It is held and marks.
    marks: bool,
    search: String,
    /// The sentence somebody makes, see `blocks`.
    pub draft: blocks::Draft,
}

pub(crate) fn game_id(g: Game) -> GameId {
    match g {
        Game::S1 => GameId::S1,
        Game::S2 => GameId::S2,
        Game::S3 => GameId::S3,
        Game::S4 => GameId::S4,
        Game::Widelands => GameId::Wl,
    }
}

/// The script of the map that can be changed here.
pub(crate) fn own_script(doc: &Document) -> Option<&Script> {
    doc.info().script.as_ref().filter(|s| s.is_own())
}

impl Writing {
    fn new(text: &str) -> Writing {
        Writing { text: Text::new(text), ..Writing::default() }
    }

    /// There is something the map does not have yet.
    pub fn is_newer(&self) -> bool {
        self.kept != self.text.turn()
    }

    /// The mistakes, if they are those of this text.
    fn mistakes(&self) -> &[Found] {
        if self.checked == Some(self.text.turn()) { &self.found } else { &[] }
    }
}

impl Desk {
    pub(crate) fn script_games(&self) -> [GameId; 1] {
        [game_id(self.ed.doc().ground())]
    }

    fn script_areas(&self) -> Vec<String> {
        self.ed.doc().info().places.iter().map(|p| p.name.clone()).collect()
    }

    /// The text is open, and what is typed goes into it.
    pub(crate) fn writes(&self) -> bool {
        matches!(self.sheets.last(), Some(Sheet::Script(View::Text))) && !self.is_typing()
    }

    /// Opens the script as it is in the map, or goes to another view of it.
    pub(crate) fn open_script(&mut self, view: View) {
        if self.writing.is_none() {
            let text = own_script(self.ed.doc()).map(|s| s.source.clone()).unwrap_or_default();
            self.writing = Some(Writing::new(&text));
        }
        self.show(Sheet::Script(view));
    }

    /// What was written becomes part of the map, as one step.
    pub(crate) fn keep_script(&mut self) {
        let Some(w) = &mut self.writing else { return };
        if !w.is_newer() {
            return;
        }
        w.kept = w.text.turn();
        let source = w.text.text().to_string();
        self.set_script(&source);
    }

    /// Another script for the map, as one step; without a word in it there is none.
    pub fn set_script(&mut self, source: &str) {
        let old = own_script(self.ed.doc()).map(|s| s.source.as_str()).unwrap_or_default();
        if old != source {
            let script = Script { game: self.ed.doc().ground(), language: Script::OWN.into(), source: source.into() };
            self.ed.edit_info("script", |i| i.script = (!source.trim().is_empty()).then_some(script));
        }
    }

    /// The pages of the script are closed.
    pub(crate) fn leave_script(&mut self) {
        if self.writing.is_some() && !self.sheets.iter().any(|s| matches!(s, Sheet::Script(_))) {
            self.keep_script();
            self.writing = None;
        }
    }

    /// Looks for mistakes once somebody has stopped writing for a moment.
    pub(crate) fn check_script(&mut self) {
        let (now, areas) = (self.now, self.script_areas());
        let Some(w) = self.writing.as_mut().filter(|w| w.checked != Some(w.text.turn()) && now > w.typed_at + 0.4) else { return };
        w.found = wusel_match::script::check::check(w.text.text(), &areas);
        w.checked = Some(w.text.turn());
        self.fresh = true;
    }

    pub(crate) fn script_page(&mut self, view: View) -> Page {
        match view {
            View::Text => self.text_page(),
            View::Line => self.line_page(),
            View::Rules => self.rules_page(),
            View::Rule(n) => self.rule_page(n),
            View::Sentence { rule, side, n } => self.sentence_page(rule, side, n),
            View::Words { .. } => self.words_page(),
            View::Events(n) => self.events_page(n),
            View::Texts => self.texts_page(),
        }
    }

    /// The tab of the page about the map.
    pub(crate) fn script_tab(&mut self, p: Page) -> Page {
        let info = self.ed.doc().info();
        let (has_own, has_other) = (own_script(self.ed.doc()).is_some(), info.script.as_ref().is_some_and(|s| !s.is_own()));
        let places = info.places.len();
        let mut lines = Vec::new();
        if has_other {
            // (it belongs to the original game, whose words are others)
            let e = Entry { off: true, ..self.press_line("script-other", Do::Close) };
            lines.push(e);
        } else {
            lines.push(self.press_line("script-rules", Do::Script(View::Rules)));
            lines.push(self.press_line("script-text", Do::Script(View::Text)));
            if has_own {
                lines.push(self.press_line("script-texts", Do::Script(View::Texts)));
                lines.push(self.press_line("script-try", Do::Try));
                lines.push(self.press_line("script-away", Do::ScriptAway));
            }
        }
        let places = self.words.fill("map-script-places", &[("n", &places.to_string())]);
        let text = format!("{}\n\n{places}", self.words.say(if has_own { "map-script-there" } else { "map-script-none" }));
        p.with("main", Body::Options(lines.into())).with("story", Body::Story { title: "".into(), text: text.into(), pic: None })
    }

    pub(crate) fn press_line(&mut self, key: &str, d: Do) -> Entry {
        self.entry(key, d, Value::Press("".into()))
    }

    /// A small button in the row under the page.
    fn small_item(&mut self, key: &str, sign: Sign, d: Do) -> Item {
        Item { rank: Rank::Small, ..self.item(key, Some(sign), d) }
    }

    /// The script is taken out of the map.
    pub(crate) fn drop_script(&mut self) {
        self.writing = None;
        if own_script(self.ed.doc()).is_some() {
            self.ed.edit_info("script", |i| i.script = None);
        }
        self.fresh = true;
    }

    fn change_script(&mut self, f: impl FnOnce(&mut Text)) {
        let now = self.now;
        if let Some(w) = &mut self.writing {
            let before = w.text.turn();
            f(&mut w.text);
            if w.text.turn() != before {
                w.typed_at = now;
            }
        }
        self.fresh = true;
    }

    /// What was asked for from the clipboard.
    pub fn paste(&mut self, text: &str) {
        if self.writes() {
            self.change_script(|t| t.insert(text));
            self.hint(false);
        }
    }

    fn copy_script(&mut self, cuts: bool) {
        let Some(w) = &mut self.writing else { return };
        // (with nothing marked it is the line)
        if w.text.marked().is_empty() {
            let line = w.text.spot(w.text.caret()).0;
            let caret = w.text.caret();
            w.text.choose_lines(line, line);
            self.out.push(Out::Copy(w.text.marked_text().to_string()));
            if !cuts {
                return w.text.put(caret, false);
            }
        } else {
            self.out.push(Out::Copy(w.text.marked_text().to_string()));
        }
        if cuts {
            self.change_script(|t| t.delete(false, false));
        }
    }
}
