// SPDX-License-Identifier: GPL-3.0-or-later

//! Texts by key. The client has its own way to translate; this crate has the
//! texts of its pages (`i18n/*.ftl`, simple Fluent: one line per text, `{ $name }` for what is filled in; all keys begin with `page-`)
//! and asks the client first.
//!
//! Other texts it asks the client for: `opt-<key>`, `opt-<key>-desc` and the
//! categories of [`Opt`](crate::world::Opt), names of choices, the groups of
//! controls, and whatever the generator's settings name. They live with what
//! they describe.

use std::{cell::RefCell, collections::HashMap, rc::Rc};
use wusel_catalog::Language;

/// Key, and what to fill in: name and value. `None`: no such text.
pub type Say = Rc<dyn Fn(&str, &[(&str, &str)]) -> Option<String>>;

pub const ENGLISH: &str = include_str!("../i18n/en.ftl");
pub const GERMAN: &str = include_str!("../i18n/de.ftl");

pub const OTHERS: [(&str, &str); 5] = [
    ("es", include_str!("../i18n/es.ftl")),
    ("fr", include_str!("../i18n/fr.ftl")),
    ("ru", include_str!("../i18n/ru.ftl")),
    ("zh-Hans", include_str!("../i18n/zh-Hans.ftl")),
    ("pl", include_str!("../i18n/pl.ftl")),
];

/// All texts of a file.
pub fn lines(file: &str) -> impl Iterator<Item = (&str, &str)> {
    file.lines().filter(|l| !l.starts_with(['#', ' '])).filter_map(|l| l.split_once(" = "))
}

/// The keys every language needs.
pub fn keys() -> Vec<&'static str> {
    lines(ENGLISH).map(|l| l.0).filter(|k| base(k).is_none()).collect()
}

/// The texts of such a file by their keys. It is read through once: a page asks for a hundred.
pub fn index(file: &'static str) -> Rc<HashMap<&'static str, &'static str>> {
    type Index = Rc<HashMap<&'static str, &'static str>>;
    thread_local! {
        static KNOWN: RefCell<Vec<(&'static str, Index)>> = const { RefCell::new(Vec::new()) };
    }
    KNOWN.with_borrow_mut(|all| {
        if let Some(known) = all.iter().find(|k| std::ptr::eq(k.0, file)) {
            return known.1.clone();
        }
        let new: Index = Rc::new(lines(file).collect());
        all.push((file, new.clone()));
        new
    })
}

/// A text of such a file, filled in.
pub fn find(file: &'static str, key: &str, with: &[(&str, &str)]) -> Option<String> {
    Some(fill(index(file).get(key)?, with))
}

pub fn fill(text: &str, with: &[(&str, &str)]) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    // in one go: what was filled in is not looked at again
    while let Some((before, after)) = rest.split_once("{ $") {
        out.push_str(before);
        let Some((name, after)) = after.split_once(" }") else {
            out.push_str("{ $");
            rest = after;
            continue;
        };
        out.push_str(with.iter().find(|w| w.0 == name).map_or("", |w| w.1));
        rest = after;
    }
    out.push_str(rest);
    out
}

/// A text function made from the files of this crate, for tests and examples.
pub fn of_file(file: &'static str) -> Say {
    let all = index(file);
    let language = if file == GERMAN { "de" } else { "en" };
    Rc::new(move |key, with| {
        let one = numbered(language, key, with);
        one.and_then(|k| all.get(k.as_str())).or_else(|| all.get(key)).map(|t| fill(t, with))
    })
}

/// Whether a language writes one and a half as `1,5`.
pub fn has_comma(language: Language) -> bool {
    use Language::*;
    !matches!(language, English | Korean | Chinese | Japanese | Hebrew | Thai)
}

/// A number like `1.5` as this language writes it.
pub fn decimal(language: Language, number: &str) -> String {
    if has_comma(language) { number.replace('.', ",") } else { number.into() }
}

/// Which form of a word a language uses with a number: `one`, `few`, or
/// nothing for the usual form. A text that changes with `{ $n }` has more
/// lines, `page-maps-count-one`, and only those that language needs.
pub fn form(language: &str, n: u64) -> Option<&'static str> {
    match (language, n % 10, n % 100) {
        ("ru", 1, h) if h != 11 => Some("one"),
        ("ru", 2..=4, h) if !(12..=14).contains(&h) => Some("few"),
        ("pl", 2..=4, h) if !(12..=14).contains(&h) => Some("few"),
        ("ru", ..) | ("zh-Hans", ..) => None,
        ("fr", ..) if n < 2 => Some("one"),
        _ if n == 1 => Some("one"),
        _ => None,
    }
}

/// The key of the form that fits the number in `with`.
pub fn numbered(language: &str, key: &str, with: &[(&str, &str)]) -> Option<String> {
    let n = with.iter().find(|w| w.0 == "n")?.1.parse().ok()?;
    Some(format!("{key}-{}", form(language, n)?))
}

/// The text of this key it is a form of.
fn base(key: &str) -> Option<&str> {
    let base = key.strip_suffix("-one").or_else(|| key.strip_suffix("-few"))?;
    lines(ENGLISH).any(|(k, t)| k == base && t.contains("{ $n }")).then_some(base)
}

/// Text for `node::rich` and `Body::Story` that shows exactly as it is.
pub fn plain(s: &str) -> String {
    s.replace('\\', "\\\\").replace('*', "\\*")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filling_in() {
        assert_eq!(fill("{ $a } of { $b }", &[("a", "{ $b }"), ("b", "2")]), "{ $b } of 2");
        assert_eq!(fill("{ $x", &[]), "{ $x");
        assert_eq!(plain("a*b\\"), "a\\*b\\\\");
    }

    #[test]
    fn a_comma_where_it_belongs() {
        assert_eq!(decimal(Language::English, "1.5"), "1.5");
        assert_eq!(decimal(Language::Chinese, "1.5"), "1.5");
        for l in [Language::German, Language::French, Language::Spanish, Language::Russian, Language::Polish] {
            assert_eq!(decimal(l, "1.5"), "1,5");
        }
    }

    #[test]
    fn one_map_and_two_maps() {
        let say = of_file(ENGLISH);
        assert_eq!(say("page-maps-count", &[("n", "1")]).unwrap(), "1 map");
        assert_eq!(say("page-maps-count", &[("n", "21")]).unwrap(), "21 maps");
        let forms = [1, 2, 5, 11, 12, 21, 22, 101, 112].map(|n| form("ru", n));
        let (one, few) = (Some("one"), Some("few"));
        assert_eq!(forms, [one, few, None, None, None, one, few, one, None]);
        let forms = [1, 2, 5, 12, 21, 22, 25, 101, 112].map(|n| form("pl", n));
        assert_eq!(forms, [one, few, None, None, None, few, None, None, None]);
    }

    #[test]
    fn both_languages_have_all_texts() {
        let of = |f| lines(f).map(|(k, t)| (k, t.matches("{ $").count())).collect::<Vec<_>>();
        assert_eq!(of(ENGLISH), of(GERMAN));
        let mut keys = keys();
        let n = keys.len();
        keys.sort();
        keys.dedup();
        assert_eq!(keys.len(), n, "a key twice");
        for (language, file) in OTHERS {
            let cheats = |f| lines(f).map(|l| l.0).filter(|k| k.starts_with("page-cheat")).collect::<Vec<_>>();
            assert_eq!(cheats(file), cheats(ENGLISH), "{language}");
            let have: std::collections::HashSet<&str> = lines(file).map(|l| l.0).collect();
            let missing: Vec<_> = keys.iter().filter(|k| !have.contains(*k)).collect();
            assert!(missing.is_empty(), "{language}: {missing:?}");
            assert!(have.iter().all(|k| keys.contains(&base(k).unwrap_or(k))), "{language}");
        }
    }
}
