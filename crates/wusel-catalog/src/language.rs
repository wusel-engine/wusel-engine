// SPDX-License-Identifier: GPL-3.0-or-later

//! The player's language and how each game numbers it.

use wusel_formats_s3::gfx::Language as S3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Language {
    #[default]
    English,
    German,
    French,
    Spanish,
    Italian,
    Polish,
    Korean,
    Chinese,
    Swedish,
    Danish,
    Norwegian,
    Hungarian,
    Hebrew,
    Czech,
    Finnish,
    Russian,
    Thai,
    Japanese,
}

use Language::*;

/// Language, tag, number in Settlers IV's text files.
const TABLE: [(Language, &str, u32); 18] = [
    (English, "en", 0),
    (German, "de", 1),
    (French, "fr", 2),
    (Spanish, "es", 3),
    (Italian, "it", 4),
    (Polish, "pl", 5),
    (Korean, "ko", 6),
    (Chinese, "zh", 7),
    (Swedish, "sv", 8),
    (Danish, "da", 9),
    (Norwegian, "no", 10),
    (Hungarian, "hu", 11),
    (Hebrew, "he", 12),
    (Czech, "cs", 13),
    (Finnish, "fi", 14),
    (Russian, "ru", 16),
    (Thai, "th", 17),
    (Japanese, "ja", 18),
];

impl Language {
    /// From a locale or language tag: `de`, `de_DE.UTF-8`, `zh-Hans`.
    pub fn from_tag(tag: &str) -> Option<Self> {
        let code = tag.split(['-', '_', '.']).next()?.to_ascii_lowercase();
        let code = if matches!(code.as_str(), "nb" | "nn") { "no" } else { code.as_str() };
        TABLE.iter().find(|t| t.1 == code).map(|t| t.0)
    }

    pub fn tag(self) -> &'static str {
        TABLE[self as usize].1
    }

    /// The number of Settlers IV's text file, which is also what this
    /// engine's `language` setting stores.
    pub fn from_number(n: u32) -> Option<Self> {
        TABLE.iter().find(|t| t.2 == n).map(|t| t.0)
    }

    pub fn number(self) -> u32 {
        TABLE[self as usize].2
    }

    /// Folder of Settlers II's texts.
    pub(crate) fn s2_folder(self) -> Option<&'static str> {
        match self {
            English => Some("ENG"),
            German => Some("GER"),
            French => Some("FRE"),
            _ => None,
        }
    }

    pub(crate) fn s3(self) -> Option<S3> {
        Some(match self {
            German => S3::German,
            English => S3::English,
            Italian => S3::Italian,
            French => S3::French,
            Polish => S3::Polish,
            Spanish => S3::Spanish,
            Korean => S3::Korean,
            Japanese => S3::Japanese,
            _ => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tags_and_numbers() {
        for (i, (l, tag, n)) in TABLE.into_iter().enumerate() {
            assert_eq!(l as usize, i, "the table is in the order of the names");
            assert_eq!((Language::from_tag(tag), Language::from_number(n)), (Some(l), Some(l)));
        }
        assert_eq!(Language::from_tag("de_DE.UTF-8"), Some(German));
        assert_eq!(Language::from_tag("nb-NO"), Some(Norwegian));
        assert_eq!(Language::from_tag("xx"), None);
    }
}
