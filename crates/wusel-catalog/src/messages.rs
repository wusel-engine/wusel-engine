// SPDX-License-Identifier: GPL-3.0-or-later

//! Our own texts, for what the games have no words for, and what the menu
//! shows while a game's files are missing. The files are Fluent catalogs with
//! the same keys, so the client can add [`CATALOGS`] to its own.

use crate::Language;
use serde::{Deserialize, Serialize};

/// Language tag and catalog.
pub const CATALOGS: [(&str, &str); 7] = [
    ("en", include_str!("../i18n/en.ftl")),
    ("de", include_str!("../i18n/de.ftl")),
    ("fr", include_str!("../i18n/fr.ftl")),
    ("es", include_str!("../i18n/es.ftl")),
    ("ru", include_str!("../i18n/ru.ftl")),
    ("zh-Hans", include_str!("../i18n/zh-Hans.ftl")),
    ("pl", include_str!("../i18n/pl.ftl")),
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Text {
    /// From the game's own files, in the player's language if they have it.
    Game(String),
    /// A key of [`CATALOGS`]; `number` stands for `{ $number }`.
    Own { key: String, number: Option<u32> },
}

impl Text {
    pub fn own(key: impl Into<String>) -> Self {
        Text::Own { key: key.into(), number: None }
    }

    pub fn numbered(key: impl Into<String>, number: u32) -> Self {
        Text::Own { key: key.into(), number: Some(number) }
    }

    /// The words, without the client's own translation machinery.
    pub fn show(&self, language: Language) -> String {
        match self {
            Text::Game(s) => s.clone(),
            Text::Own { key, number } => {
                let text = message(language, key).or_else(|| message(Language::English, key)).unwrap_or(key);
                match number {
                    Some(n) => text.replace("{ $number }", &n.to_string()),
                    None => text.to_string(),
                }
            }
        }
    }
}

/// One message of a catalog, with its placeholder.
pub fn message(language: Language, key: &str) -> Option<&'static str> {
    find(&CATALOGS, language, key)
}

pub(crate) fn find(catalogs: &[(&str, &'static str)], language: Language, key: &str) -> Option<&'static str> {
    let same = |tag: &str| tag.split('-').next() == Some(language.tag());
    let (_, catalog) = catalogs.iter().find(|(tag, _)| same(tag))?;
    lines(catalog).find(|(k, _)| *k == key).map(|(_, v)| v)
}

pub(crate) fn lines(catalog: &'static str) -> impl Iterator<Item = (&'static str, &'static str)> {
    catalog.lines().filter(|l| !l.starts_with('#')).filter_map(|l| l.split_once(" = "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_language_has_every_message() {
        let keys = |c| lines(c).map(|(k, v)| (k, v.contains("{ $number }"))).collect::<Vec<_>>();
        let english = keys(CATALOGS[0].1);
        assert!(english.len() > 60);
        for (tag, catalog) in CATALOGS {
            assert_eq!(keys(catalog), english, "{tag}");
            assert!(lines(catalog).all(|(_, v)| !v.trim().is_empty()), "{tag}");
        }
    }

    #[test]
    fn numbers_and_fallback() {
        assert_eq!(Text::numbered("catalog-mission", 7).show(Language::German), "Mission 7");
        assert_eq!(Text::own("catalog-random-map").show(Language::Thai), "Random map");
        assert_eq!(Text::own("no-such-key").show(Language::German), "no-such-key");
    }
}
