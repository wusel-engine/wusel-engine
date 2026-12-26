// SPDX-License-Identifier: GPL-3.0-or-later

//! The texts of the editor by key, in the language of whoever uses it.

use std::{collections::HashMap, rc::Rc};

/// All texts, by language: lines like `map-undo = Undo`. The files of the generator belong to it
/// as well, see [`wusel_mapgen::TEXTS`].
pub const TEXTS: [(&str, &str); 7] = [
    ("en", include_str!("../i18n/en.ftl")),
    ("de", include_str!("../i18n/de.ftl")),
    ("es", include_str!("../i18n/es.ftl")),
    ("fr", include_str!("../i18n/fr.ftl")),
    ("ru", include_str!("../i18n/ru.ftl")),
    ("zh-Hans", include_str!("../i18n/zh-Hans.ftl")),
    ("pl", include_str!("../i18n/pl.ftl")),
];

/// The lines of such a file.
pub fn lines(file: &'static str) -> impl Iterator<Item = (&'static str, &'static str)> {
    file.lines().filter(|l| !l.starts_with(['#', ' '])).filter_map(|l| l.split_once(" = "))
}

/// What the client knows and this crate does not: names of buildings, settlers and goods in the
/// player's language, asked for by names such as `s4:bakery`.
pub type Names = Rc<dyn Fn(&str) -> Option<String>>;

pub struct Words {
    language: String,
    texts: HashMap<&'static str, &'static str>,
    names: Names,
}

impl Words {
    pub fn new(language: &str, names: Names) -> Words {
        let file = |all: &[(&str, &'static str)], l: &str| all.iter().find(|t| t.0 == l).map(|t| t.1);
        let mut texts = HashMap::new();
        // English first: what a language does not have stays readable
        for l in ["en", language] {
            texts.extend([&TEXTS, &wusel_mapgen::TEXTS].into_iter().filter_map(|t| file(t, l)).flat_map(lines));
        }
        Words { language: language.into(), texts, names }
    }

    pub fn language(&self) -> &str {
        &self.language
    }

    /// The text itself, or the key if somebody forgot it.
    pub fn say(&self, key: &str) -> String {
        self.texts.get(key).map_or_else(|| key.to_string(), |t| t.to_string())
    }

    pub fn has(&self, key: &str) -> bool {
        self.texts.contains_key(key)
    }

    /// With something filled in for `{ $name }`.
    pub fn fill(&self, key: &str, with: &[(&str, &str)]) -> String {
        let mut out = String::new();
        let text = self.say(key);
        let mut rest = &*text;
        while let Some((before, (name, after))) = rest.split_once("{ $").and_then(|(b, a)| Some((b, a.split_once(" }")?))) {
            out.push_str(before);
            out.push_str(with.iter().find(|w| w.0 == name).map_or("", |w| w.1));
            rest = after;
        }
        out + rest
    }

    /// The name of anything on a map: a terrain, tree, building … such as `s4:tree01a`.
    pub fn name(&self, name: &str) -> String {
        if let Some(n) = (self.names)(name) {
            return n;
        }
        let bare = name.split_once(':').map_or(name, |n| n.1);
        let (word, number) = word_and_number(bare);
        let known = |w: &str| self.texts.get(&*format!("map-word-{}", w.replace(['_', ' '], "-"))).map(|t| t.to_string());
        // `ruin_b3`: kind B of the ruins
        let part = |w: &str| w.rsplit_once('_').filter(|p| p.1.len() == 1).and_then(|p| Some(format!("{} {}", known(p.0)?, p.1.to_uppercase())));
        let word = known(word).or_else(|| part(word)).unwrap_or_else(|| tidy(word));
        if number.is_empty() { word } else { format!("{word} {number}") }
    }
}

/// `tree01a` is the word `tree` with the number `1`: letters behind a number only tell apart
/// how things begin to move.
pub fn word_and_number(name: &str) -> (&str, String) {
    let name = name.split('.').next().unwrap_or(name);
    let Some(from) = name.find(|c: char| c.is_ascii_digit()) else { return (name, String::new()) };
    let digits: String = name[from..].chars().take_while(char::is_ascii_digit).collect();
    let number = digits.trim_start_matches('0');
    (name[..from].trim_end_matches(['_', ' ', '#']), if number.is_empty() { "0" } else { number }.to_string())
}

/// `small_livinghouse` as something to read.
fn tidy(word: &str) -> String {
    let mut out = word.replace('_', " ");
    if let Some(c) = out.get_mut(0..1) {
        c.make_ascii_uppercase();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn every_language_has_every_text() {
        let keys: Vec<&str> = lines(TEXTS[0].1).map(|l| l.0).collect();
        assert_eq!(keys.len(), keys.iter().collect::<HashSet<_>>().len(), "a key twice");
        for (language, file) in TEXTS {
            let there: Vec<(&str, &str)> = lines(file).collect();
            let names: Vec<&str> = there.iter().map(|l| l.0).collect();
            assert_eq!(names, keys, "{language}");
            for ((key, text), (_, english)) in there.iter().zip(lines(TEXTS[0].1)) {
                let filled = |t: &str| t.split("{ $").skip(1).map(|p| p.split_once(" }").unwrap().0.to_string()).collect::<HashSet<_>>();
                assert_eq!(filled(text), filled(english), "{language} {key}");
                assert!(!text.trim().is_empty(), "{language} {key}");
            }
        }
    }

    #[test]
    fn names_are_words() {
        assert_eq!(word_and_number("tree01a"), ("tree", "1".into()));
        assert_eq!(word_and_number("mountain 1"), ("mountain", "1".into()));
        assert_eq!(word_and_number("granite_2.4"), ("granite", "2".into()));
        assert_eq!(word_and_number("bakery"), ("bakery", String::new()));
        let w = Words::new("en", Rc::new(|n| (n == "s4:bakery").then(|| "Bäckerei".into())));
        assert_eq!(w.name("s4:bakery"), "Bäckerei");
        assert_eq!(w.name("s3:small_livinghouse"), "Small livinghouse");
        assert_eq!(w.name("s4:stonedarkish_b01"), "Dark stone B 1");
    }
}
