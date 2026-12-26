// SPDX-License-Identifier: GPL-3.0-or-later

//! What a script says to people, text by text and language by language, for translating it.

use super::{Blocks, Is, Term, quote};
use std::ops::Range;

/// `text{ en = "Hello", de = "Hallo" }`, or a plain text that is said to people.
#[derive(Clone, Debug, PartialEq)]
pub struct Worded {
    pub at: Range<usize>,
    pub line: u32,
    /// By language; a plain text has none (`""`). [`Is::Code`]: something other than a plain text,
    /// such as forms for one and many.
    pub all: Vec<(String, Term)>,
    braces: Option<usize>,
}

impl Worded {
    pub fn is_plain(&self) -> bool {
        self.braces.is_none()
    }

    /// The text in a language, if it is a plain one there.
    pub fn text(&self, language: &str) -> Option<&str> {
        self.all.iter().find(|w| w.0 == language).and_then(|w| w.1.words())
    }

    /// What is there for others to translate: English, or the first.
    pub fn main(&self) -> Option<&(String, Term)> {
        self.all.iter().find(|w| w.0 == "en").or(self.all.first())
    }

    /// Nothing is there for people who read this language. (A plain text is for all.)
    pub fn lacks(&self, language: &str) -> bool {
        !self.is_plain() && !self.all.iter().any(|w| w.0 == language)
    }
}

impl Term {
    /// The words of a text.
    pub fn words(&self) -> Option<&str> {
        if let Is::Text(t) = &self.is { Some(t) } else { None }
    }
}

/// A language as a key in braces: `en`, `["zh-Hans"]`.
fn key(language: &str) -> String {
    let is_name = !language.is_empty() && language.chars().all(|c| c.is_ascii_alphabetic());
    if is_name { language.to_owned() } else { format!("[{}]", quote(language)) }
}

/// A text in languages, as Lua writes it.
pub fn in_languages<'a>(all: impl IntoIterator<Item = (&'a str, &'a str)>) -> String {
    let all: Vec<String> = all.into_iter().map(|(language, text)| format!("{} = {}", key(language), quote(text))).collect();
    format!("text{{ {} }}", all.join(", "))
}

impl Blocks<'_> {
    /// The braces of `text{ … }` if that stands at `i`.
    fn text_braces(&self, i: usize) -> Option<usize> {
        let is_other = i > 0 && [".", ":", "function"].iter().any(|s| self.is(i - 1, s));
        let braces = if self.is(i + 1, "(") { i + 2 } else { i + 1 };
        (!is_other && self.all.get(i)?.0.name() == Some("text") && self.is(braces, "{")).then_some(braces)
    }

    /// Languages and texts in the braces at `i`, each with its number among the parts.
    fn languages(&self, braces: usize) -> Vec<(usize, String, Term)> {
        let parts = self.parts(braces).0.into_iter().enumerate();
        let one = |(n, p): (usize, Range<usize>)| {
            if p.len() > 2 && self.is(p.start + 1, "=") {
                return Some((n, self.all[p.start].0.name()?.to_owned(), self.term(p.start + 2..p.end)));
            }
            let is_key = p.len() > 4 && self.is(p.start, "[") && self.is(p.start + 2, "]") && self.is(p.start + 3, "=");
            let name = is_key.then(|| self.term(p.start + 1..p.start + 2))?;
            Some((n, name.words()?.to_owned(), self.term(p.start + 4..p.end)))
        };
        parts.filter_map(one).collect()
    }

    /// The text that stands in these words, if they are one.
    pub(super) fn worded(&self, words: &Range<usize>) -> Option<Worded> {
        let at = self.place(words);
        let line = 1 + self.source[..at.start].matches('\n').count() as u32;
        if let Some(braces) = self.text_braces(words.start) {
            let all: Vec<(String, Term)> = self.languages(braces).into_iter().map(|(_, l, t)| (l, t)).collect();
            return (!all.is_empty()).then_some(Worded { at, line, all, braces: Some(braces) });
        }
        let term = self.term(words.clone());
        term.words()?;
        Some(Worded { at, line, all: vec![(String::new(), term)], braces: None })
    }

    /// The same if there is nothing but plain texts in it.
    pub(super) fn worded_term(&self, words: &Range<usize>) -> Option<Vec<(String, String)>> {
        let braces = self.text_braces(words.start)?;
        let end = self.parts(braces).1 + usize::from(braces > words.start + 1);
        let all = self.languages(braces);
        let texts: Option<Vec<(String, String)>> = all.into_iter().map(|(_, l, t)| Some((l, t.words()?.to_owned()))).collect();
        texts.filter(|t| !t.is_empty() && end + 1 == words.end && t.len() == self.parts(braces).0.len())
    }

    /// Everything the script says, from the first line to the last.
    pub fn texts(&self) -> Vec<Worded> {
        let mut out: Vec<Worded> = Vec::new();
        for i in 0..self.all.len() {
            let is_text = |i: usize| matches!(self.all.get(i), Some((super::Word::Text(_), _)));
            let words = if let Some(braces) = self.text_braces(i) {
                let end = self.parts(braces).1 + usize::from(braces > i + 1);
                Some(i..(end + 1).min(self.all.len()))
            } else if self.is(i, "{") && self.is(i + 2, ",") && self.term(i + 1..i + 2).words() == Some("say") {
                // `{ "say", players, "…" }`
                self.parts(i).0.get(2).filter(|p| p.len() == 1 && is_text(p.start)).cloned()
            } else if self.all[i].0.name() == Some("say") && i > 0 && self.is(i - 1, ":") && self.is(i + 1, "(") && is_text(i + 2) && self.is(i + 3, ")") {
                Some(i + 2..i + 3)
            } else if self.all[i].0.name() == Some("text") && self.is(i + 1, "=") && is_text(i + 2) && !self.is(i + 3, "..") {
                Some(i + 2..i + 3)
            } else {
                None
            };
            out.extend(words.and_then(|w| self.worded(&w)));
        }
        out
    }

    /// Another text in a language; `None` takes it out. A plain text of the language `own` gets a
    /// second one beside it.
    pub fn with_text(&self, w: &Worded, language: &str, text: Option<&str>, own: &str) -> String {
        let Some(braces) = w.braces else {
            return match (text, w.all[0].1.words()) {
                (Some(text), Some(old)) if !language.is_empty() && language != own => {
                    self.with(&w.at, &in_languages([(own, old), (language, text)]))
                }
                (Some(text), _) => self.with(&w.at, &quote(text)),
                (None, _) => self.source.to_owned(),
            };
        };
        let all = self.languages(braces);
        match (all.iter().find(|l| l.1 == language), text) {
            (Some(l), Some(text)) => self.with(&l.2.at, &quote(text)),
            // (one has to stay)
            (Some(l), None) if all.len() > 1 => self.without(braces, l.0),
            (None, Some(text)) => self.with_more(braces, &format!("{} = {}", key(language), quote(text))),
            _ => self.source.to_owned(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAYS: &str = r#"local hello = text{ en = "Hello {who}", ["zh-Hans"] = "你好" }
rule{ does = { { "say", players, "Go!" }, { "give", players, "board", 5 } } }
goal{ text = "Build", of = 1 }
goal{
  text = text{
    de = "Baue",  -- short
    en = { one = "Build {n}", other = "Build {n} houses" }
  },
}
players:say("minute " .. 3)
players:say("End")
print(text, "nobody reads this")
"#;

    fn read(source: &str) -> Blocks<'_> {
        Blocks::read(source).unwrap()
    }

    #[test]
    fn everything_that_is_said_is_found() {
        let b = read(SAYS);
        let all = b.texts();
        let told: Vec<(u32, Vec<(&str, Option<&str>)>)> = all.iter().map(|w| (w.line, w.all.iter().map(|(l, t)| (&**l, t.words())).collect())).collect();
        assert_eq!(
            told,
            [
                (1, vec![("en", Some("Hello {who}")), ("zh-Hans", Some("你好"))]),
                (2, vec![("", Some("Go!"))]),
                (3, vec![("", Some("Build"))]),
                (5, vec![("de", Some("Baue")), ("en", None)]),
                (11, vec![("", Some("End"))]),
            ]
        );
        assert!(all[0].lacks("de") && !all[0].lacks("en") && !all[1].lacks("de"));
        assert_eq!((all[0].main().unwrap().0.as_str(), &SAYS[all[0].at.clone()][..5]), ("en", "text{"));
    }

    #[test]
    fn one_language_more_and_one_less() {
        let b = read(SAYS);
        let all = b.texts();
        let new = b.with_text(&all[0], "de", Some("Hallo \"{who}\""), "en");
        assert!(new.starts_with(r#"local hello = text{ en = "Hello {who}", ["zh-Hans"] = "你好", de = "Hallo \"{who}\"" }"#), "{new}");
        let less = read(&new).with_text(&read(&new).texts()[0], "zh-Hans", None, "en");
        assert!(less.starts_with(r#"local hello = text{ en = "Hello {who}", de = "Hallo \"{who}\"" }"#), "{less}");
        // a plain one becomes one with languages, and stays plain in its own
        let new = b.with_text(&all[1], "zh-Hans", Some("走"), "de");
        assert!(new.contains(r#"{ "say", players, text{ de = "Go!", ["zh-Hans"] = "走" } }"#), "{new}");
        assert!(b.with_text(&all[1], "de", Some("Los!"), "de").contains(r#"{ "say", players, "Los!" }"#));
        let new = b.with_text(&all[3], "fr", Some("Bâtis"), "en");
        assert!(new.contains("other = \"Build {n} houses\" },\n    fr = \"Bâtis\"\n  },"), "{new}");
        // whatever is done, it is still a script
        for (n, w) in all.iter().enumerate() {
            for (language, text) in [("ru", Some("да\n\"")), ("en", Some("yes")), ("en", None), ("", None)] {
                let new = b.with_text(w, language, text, "en");
                assert_eq!(read(&new).texts().len(), all.len(), "{n} {language}: {new}");
            }
        }
        // the last language stays
        let one = "print(text{ en = \"a\" })";
        assert_eq!(read(one).with_text(&read(one).texts()[0], "en", None, "en"), one);
    }
}
