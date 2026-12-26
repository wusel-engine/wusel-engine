// SPDX-License-Identifier: GPL-3.0-or-later

//! Everything the script says, one language at a time, for translating it.

use crate::{
    acts::Do,
    desk::Desk,
    pages::{NEW_LINE, text_language},
};
use wusel_match::{
    script::blocks::{Blocks, Worded},
    words::LANGUAGES,
};
use wusel_ui::page::{Body, Entry, Page, Value};

/// As much of a text as names a line.
fn short(text: &str) -> String {
    let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    match line.char_indices().nth(48) {
        Some((end, _)) => format!("{}…", line[..end].trim_end()),
        None => line,
    }
}

/// The language a text is looked at in, `*` for what is there for all. `own`: what a plain one is in.
fn seen_in<'a>(w: &'a Worded, language: &'a str, own: &str) -> &'a str {
    match language {
        "*" => w.main().map_or("", |m| &m.0),
        l if w.is_plain() && l == own => "",
        l => l,
    }
}

impl Desk {
    /// What somebody writes who sets no language.
    fn own_language(&self) -> &'static str {
        let mine = self.words.language();
        LANGUAGES.into_iter().find(|l| *l == mine).unwrap_or(LANGUAGES[0])
    }

    pub(super) fn texts_page(&mut self) -> Page {
        let p = Page::new("script texts", "script", &self.words.say("map-script-texts")).back(&self.words.say("map-back"));
        let Some(w) = &self.writing else { return p };
        let source = w.text.text().to_string();
        let texts = match Blocks::read(&source) {
            Ok(b) => b.texts(),
            Err((why, line)) => return self.unread(p, &why, line),
        };
        if texts.is_empty() {
            let text = self.words.say("map-script-no-texts");
            return p.with("story", Body::Story { title: "".into(), text: text.into(), pic: None });
        }
        let (language, own) = (text_language(self.texts_in), self.own_language());
        let mut lines = vec![self.language_line()];
        let (hint, forms) = (self.words.say("map-script-text-lacks"), self.words.say("map-script-text-forms"));
        for (n, w) in texts.iter().enumerate() {
            let there = seen_in(w, language, own);
            let term = w.all.iter().find(|t| t.0 == there).map(|t| &t.1);
            let name = w.main().and_then(|m| m.1.words()).map_or(forms.clone(), short);
            let place = self.words.fill("map-script-line-n", &[("n", &w.line.to_string())]);
            let id = self.does(&format!("text:{n}"), Do::ScriptSays(n));
            // (forms for one and many are written by hand)
            let is_code = term.is_some_and(|t| t.words().is_none());
            let text = term.and_then(|t| t.words()).unwrap_or_default().replace('\n', NEW_LINE);
            let hint = if is_code { &forms } else { &hint };
            let value = Value::Text { text: text.into(), hint: hint.as_str().into(), most: 900 };
            lines.push(Entry { off: is_code, ..Entry::new(id, &name, &place, value) });
        }
        p.with("main", Body::Options(lines.into())).with("help", Body::Explain(2))
    }

    /// Another text for the language that is looked at; nothing takes it out.
    pub(crate) fn say_in_script(&mut self, n: usize, new: &str) {
        let (language, own) = (text_language(self.texts_in), self.own_language());
        let new = self.writing.as_ref().and_then(|w| {
            let blocks = Blocks::read(w.text.text()).ok()?;
            let texts = blocks.texts();
            let w = texts.get(n)?;
            let there = seen_in(w, language, own);
            let is_same = w.text(there).unwrap_or_default() == new;
            (!is_same).then(|| blocks.with_text(w, there, (!new.is_empty()).then_some(new), own))
        });
        if let Some(new) = new {
            self.change_script(|t| t.become_text(&new));
        }
    }
}
