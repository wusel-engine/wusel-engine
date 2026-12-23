// SPDX-License-Identifier: GPL-3.0-or-later

//! Widelands' own translations: gettext's `.po` files in `i18n/translations`,
//! a folder for each group of texts and a file for each language.

use crate::Files;
use crate::lua::Message;
use std::collections::HashMap;

/// The groups that a match needs: the interface, and what the units are called.
const DOMAINS: [&str; 5] = ["widelands", "tribes", "tribes_encyclopedia", "world", "win_conditions"];

/// All texts of one language. English texts are the keys.
#[derive(Debug, Clone, Default)]
pub struct Texts {
    /// By context (mostly empty) and English text: the forms for numbers.
    all: HashMap<(String, String), Vec<String>>,
    /// Which form a number takes.
    plural: Plural,
}

impl Texts {
    /// `language` as this engine and most systems call it: `de`, `zh-Hans`,
    /// `pt_BR`. Empty if there is no such translation, so English stays.
    pub fn read(files: &Files, language: &str) -> Texts {
        Texts::read_with(files, language, &[])
    }

    /// The same with groups of a scenario before the others.
    pub fn read_with(files: &Files, language: &str, own: &[&str]) -> Texts {
        let all: Vec<&str> = own.iter().copied().chain(DOMAINS).collect();
        Texts::of(files, language, &all)
    }

    /// Only these groups; where they differ the first one counts.
    pub fn of(files: &Files, language: &str, groups: &[&str]) -> Texts {
        let mut texts = Texts::default();
        if language.is_empty() || language == "en" {
            return texts;
        }
        let name = match language {
            "zh-Hans" | "zh" => "zh_CN".to_string(),
            "zh-Hant" => "zh_TW".to_string(),
            other => other.replace('-', "_"),
        };
        let short = name.split('_').next().unwrap_or_default().to_string();
        for domain in groups {
            let of = |name: &str| files.read_text(&format!("i18n/translations/{domain}/{name}.po")).ok();
            if let Some(file) = of(&name).or_else(|| of(&short)) {
                texts.add(&file);
            }
        }
        texts
    }

    /// The texts of a file. What nobody has checked (`fuzzy`) is left out.
    pub fn add(&mut self, file: &str) {
        let mut entry = Entry::default();
        for line in file.lines().chain([""]) {
            let line = line.trim();
            if line.is_empty() || line.starts_with("#~") {
                self.close(std::mem::take(&mut entry));
            } else if let Some(flags) = line.strip_prefix("#,") {
                entry.fuzzy |= flags.contains("fuzzy");
            } else if !line.starts_with('#') {
                entry.line(line);
            }
        }
    }

    fn close(&mut self, entry: Entry) {
        let Entry { context, id, forms, fuzzy, .. } = entry;
        if id.is_empty() {
            let plural = forms.first().and_then(|head| head.split("plural=").nth(1)).and_then(|p| p.split([';', '\n']).next());
            if let Some(plural) = plural.and_then(Plural::read) {
                self.plural = plural;
            }
        } else if !fuzzy && forms.first().is_some_and(|f| !f.is_empty()) {
            self.all.entry((context, id)).or_insert(forms);
        }
    }

    pub fn is_empty(&self) -> bool {
        self.all.is_empty()
    }

    fn forms(&self, context: &str, english: &str) -> Option<&Vec<String>> {
        self.all.get(&(context.to_string(), english.to_string()))
    }

    /// The text, in English if nobody has translated it.
    pub fn get(&self, english: &str) -> String {
        self.forms("", english).map_or_else(|| english.to_string(), |f| f[0].clone())
    }

    /// The same English text can stand for several things.
    pub fn in_context(&self, context: &str, english: &str) -> String {
        self.forms(context, english).map_or_else(|| english.to_string(), |f| f[0].clone())
    }

    /// For a number of things. The number itself is not put in.
    pub fn count(&self, one: &str, many: &str, n: u32) -> String {
        let form = self.forms("", one).and_then(|f| f.get(self.plural.form(n)).filter(|t| !t.is_empty()));
        form.cloned().unwrap_or_else(|| if n == 1 { one } else { many }.to_string())
    }

    /// For [`crate::Options::translate`].
    pub fn message(&self, m: &Message) -> Option<String> {
        let context = m.context.unwrap_or_default();
        let forms = self.forms(context, m.text)?;
        let form = m.plural.as_ref().map_or(0, |(_, n)| self.plural.form(u32::try_from(*n).unwrap_or(0)));
        forms.get(form).filter(|t| !t.is_empty()).cloned()
    }
}

#[derive(Default)]
struct Entry {
    context: String,
    id: String,
    forms: Vec<String>,
    fuzzy: bool,
    /// Where a line that only goes on belongs to.
    at: At,
}

#[derive(Default, Clone, Copy)]
enum At {
    #[default]
    Nowhere,
    Context,
    Id,
    Form,
}

impl Entry {
    fn line(&mut self, line: &str) {
        let rest = if let Some(rest) = line.strip_prefix("msgctxt") {
            self.at = At::Context;
            rest
        } else if let Some(rest) = line.strip_prefix("msgid_plural") {
            self.at = At::Nowhere;
            rest
        } else if let Some(rest) = line.strip_prefix("msgid") {
            self.at = At::Id;
            rest
        } else if let Some(rest) = line.strip_prefix("msgstr") {
            self.at = At::Form;
            self.forms.push(String::new());
            rest
        } else {
            line
        };
        let Some(text) = rest.find('"').and_then(|a| Some(&rest[a + 1..rest.rfind('"').filter(|b| *b > a)?])) else { return };
        let to = match self.at {
            At::Nowhere => return,
            At::Context => &mut self.context,
            At::Id => &mut self.id,
            At::Form => self.forms.last_mut().expect("pushed above"),
        };
        let mut letters = text.chars();
        while let Some(c) = letters.next() {
            match c {
                '\\' => match letters.next() {
                    Some('n') => to.push('\n'),
                    Some('t') => to.push('\t'),
                    Some('r') => {}
                    Some(other) => to.push(other),
                    None => {}
                },
                c => to.push(c),
            }
        }
    }
}

/// The formula of a language in the head of its file, as in C.
#[derive(Debug, Clone, PartialEq)]
enum Plural {
    N,
    Number(u32),
    Both(&'static str, Box<Plural>, Box<Plural>),
    Not(Box<Plural>),
    If(Box<[Plural; 3]>),
}

impl Default for Plural {
    fn default() -> Plural {
        Plural::Both("!=", Box::new(Plural::N), Box::new(Plural::Number(1)))
    }
}

/// From the loosest to the tightest.
const SIGNS: [&[&str]; 6] = [&["||"], &["&&"], &["==", "!="], &["<=", ">=", "<", ">"], &["+", "-"], &["*", "/", "%"]];

impl Plural {
    fn read(text: &str) -> Option<Plural> {
        let text: String = text.chars().filter(|c| !c.is_whitespace()).collect();
        let mut rest = text.as_str();
        let plural = Plural::choice(&mut rest, 0)?;
        rest.is_empty().then_some(plural)
    }

    fn choice(rest: &mut &str, depth: u32) -> Option<Plural> {
        // (nobody nests deeper)
        if depth > 20 {
            return None;
        }
        let first = Plural::level(rest, 0, depth)?;
        let Some(more) = rest.strip_prefix('?') else { return Some(first) };
        *rest = more;
        let yes = Plural::choice(rest, depth + 1)?;
        *rest = rest.strip_prefix(':')?;
        let no = Plural::choice(rest, depth + 1)?;
        Some(Plural::If(Box::new([first, yes, no])))
    }

    fn level(rest: &mut &str, level: usize, depth: u32) -> Option<Plural> {
        let Some(signs) = SIGNS.get(level) else { return Plural::single(rest, depth) };
        let mut left = Plural::level(rest, level + 1, depth)?;
        while let Some(sign) = signs.iter().find(|s| rest.starts_with(**s)) {
            *rest = &rest[sign.len()..];
            left = Plural::Both(sign, Box::new(left), Box::new(Plural::level(rest, level + 1, depth)?));
        }
        Some(left)
    }

    fn single(rest: &mut &str, depth: u32) -> Option<Plural> {
        if let Some(more) = rest.strip_prefix('(') {
            *rest = more;
            let inner = Plural::choice(rest, depth + 1)?;
            *rest = rest.strip_prefix(')')?;
            return Some(inner);
        }
        if let Some(more) = rest.strip_prefix('!') {
            *rest = more;
            return (depth < 20).then(|| Plural::single(rest, depth + 1))?.map(|p| Plural::Not(Box::new(p)));
        }
        if let Some(more) = rest.strip_prefix('n') {
            *rest = more;
            return Some(Plural::N);
        }
        let digits = rest.len() - rest.trim_start_matches(|c: char| c.is_ascii_digit()).len();
        let number = rest[..digits].parse().ok()?;
        *rest = &rest[digits..];
        Some(Plural::Number(number))
    }

    fn form(&self, n: u32) -> usize {
        self.value(n) as usize
    }

    fn value(&self, n: u32) -> u32 {
        match self {
            Plural::N => n,
            Plural::Number(k) => *k,
            Plural::Not(p) => (p.value(n) == 0).into(),
            Plural::If(p) => if p[0].value(n) != 0 { p[1].value(n) } else { p[2].value(n) },
            Plural::Both(sign, a, b) => {
                let (a, b) = (a.value(n), b.value(n));
                match *sign {
                    "||" => (a != 0 || b != 0).into(),
                    "&&" => (a != 0 && b != 0).into(),
                    "==" => (a == b).into(),
                    "!=" => (a != b).into(),
                    "<=" => (a <= b).into(),
                    ">=" => (a >= b).into(),
                    "<" => (a < b).into(),
                    ">" => (a > b).into(),
                    "+" => a.wrapping_add(b),
                    "-" => a.wrapping_sub(b),
                    "*" => a.wrapping_mul(b),
                    "/" => a.checked_div(b).unwrap_or(0),
                    _ => a.checked_rem(b).unwrap_or(0),
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE: &str = r#"
msgid ""
msgstr ""
"Language: ru\n"
"Plural-Forms: nplurals=3; plural=(n%10==1 && n%100!=11 ? 0 : n%10>=2 && n%10<=4 && (n%100<12 || n%100>14) ? 1 : 2);\n"

#: here
msgid "Log"
msgstr "Бревно"

msgctxt "verb"
msgid "Log"
msgstr "Записать"

#, fuzzy
msgid "Stone"
msgstr "Окно"

msgid "%d log"
msgid_plural "%d logs"
msgstr[0] "%d бревно"
msgstr[1] "%d бревна"
msgstr[2] "%d брёвен"

msgid ""
"First line\n"
"and \"second\""
msgstr "Eins"

msgid "Nobody"
msgstr ""

#~ msgid "Old"
#~ msgstr "Alt"
"#;

    #[test]
    fn texts_and_numbers() {
        let mut t = Texts::default();
        t.add(FILE);
        assert_eq!(t.get("Log"), "Бревно");
        assert_eq!(t.in_context("verb", "Log"), "Записать");
        assert_eq!((t.get("Stone"), t.get("Nobody"), t.get("Old")), ("Stone".into(), "Nobody".into(), "Old".into()));
        assert_eq!(t.get("First line\nand \"second\""), "Eins");
        let count = |n| t.count("%d log", "%d logs", n);
        assert_eq!([1, 3, 5, 11, 21, 112].map(count), ["%d бревно", "%d бревна", "%d брёвен", "%d брёвен", "%d бревно", "%d брёвен"]);
        assert_eq!([1, 2].map(|n| t.count("a hut", "huts", n)), ["a hut", "huts"]);
    }

    #[test]
    fn formulas() {
        let read = |s: &str| Plural::read(s).unwrap();
        assert_eq!([0, 1, 2].map(|n| Plural::default().form(n)), [1, 0, 1]);
        let french = read("(n == 0 || n == 1) ? 0 : n != 0 && n % 1000000 == 0 ? 1 : 2");
        assert_eq!([0, 1, 2, 3_000_000].map(|n| french.form(n)), [0, 0, 2, 1]);
        assert_eq!(read("0").form(7), 0);
        assert_eq!(Plural::read("n+"), None);
        assert_eq!(Plural::read(&"(".repeat(1000)), None);
        assert_eq!(Plural::read(&"!".repeat(100_000)), None);
    }
}
