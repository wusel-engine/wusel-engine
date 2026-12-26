// SPDX-License-Identifier: GPL-3.0-or-later

//! What functions and events do, in the languages of the game. The English sentences stand beside
//! the functions themselves ([`Row::says`], [`EventKind::says`]), the others in `help/*.txt`: a line
//! for each, `player:give = …`.

use super::api::Row;
use super::events::EventKind;
use std::collections::HashMap;
use std::sync::OnceLock;

type Texts = HashMap<&'static str, &'static str>;

const FILES: [(&str, &str); 6] = [
    ("de", include_str!("../../help/de.txt")),
    ("es", include_str!("../../help/es.txt")),
    ("fr", include_str!("../../help/fr.txt")),
    ("ru", include_str!("../../help/ru.txt")),
    ("zh", include_str!("../../help/zh-Hans.txt")),
    ("pl", include_str!("../../help/pl.txt")),
];

fn texts(language: &str) -> Option<&'static Texts> {
    static ALL: OnceLock<Vec<Texts>> = OnceLock::new();
    let lines = |file: &'static str| file.lines().filter(|l| !l.starts_with('#')).filter_map(|l| l.split_once(" = ")).collect();
    let all = ALL.get_or_init(|| FILES.iter().map(|f| lines(f.1)).collect());
    let short = language.split(['-', '_']).next().unwrap_or("");
    FILES.iter().position(|f| f.0.eq_ignore_ascii_case(short)).map(|n| &all[n])
}

fn of(key: &str, language: &str) -> Option<&'static str> {
    texts(language)?.get(key).copied()
}

pub fn of_row(r: &Row, language: &str) -> &'static str {
    of(&format!("{}:{}", r.of.word(), r.name), language).unwrap_or(r.says)
}

pub fn of_event(e: EventKind, language: &str) -> &'static str {
    of(&format!("event:{}", e.name()), language).unwrap_or(e.says())
}

#[cfg(test)]
mod tests {
    use super::super::api;
    use super::*;

    /// Every language says something about everything, and about nothing else.
    #[test]
    fn every_language_has_everything() {
        let mut wanted: Vec<String> = api::rows().iter().map(|r| format!("{}:{}", r.of.word(), r.name)).collect();
        wanted.extend(EventKind::ALL.iter().map(|e| format!("event:{}", e.name())));
        for (language, _) in FILES {
            let there = texts(language).unwrap();
            let missing: Vec<&String> = wanted.iter().filter(|w| there.get(w.as_str()).is_none_or(|t| t.trim().is_empty())).collect();
            assert!(missing.is_empty(), "{language} has nothing about {missing:?}");
            let more: Vec<_> = there.keys().filter(|k| !wanted.iter().any(|w| w == **k)).collect();
            assert!(more.is_empty(), "{language} has {more:?}, which is not there any more");
        }
    }

    /// What stands in accents is code: it is the same in every language.
    #[test]
    fn code_stays_code() {
        let code = |t: &str| -> Vec<String> {
            let mut all: Vec<String> = t.split('`').skip(1).step_by(2).map(str::to_owned).collect();
            all.sort();
            all.dedup();
            all
        };
        for (language, _) in FILES {
            for r in api::rows() {
                assert_eq!(code(of_row(r, language)), code(r.says), "{language}: {}:{}", r.of.word(), r.name);
            }
            for e in EventKind::ALL {
                assert_eq!(code(of_event(*e, language)), code(e.says()), "{language}: {}", e.name());
            }
        }
    }
}
