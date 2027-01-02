// SPDX-License-Identifier: GPL-3.0-or-later

//! Words that players do not read any more, because there is another one for the same thing. What is named
//! "Wusel" was called Modern and UBO, a computer player is a computer player, and a building is no house.

use std::path::{Path, PathBuf};

/// For each language: whole words, and beginnings of words (in Chinese: pieces of the text).
const GONE: [(&str, &[&str], &[&str]); 7] = [
    ("en", &["AI", "AIs", "UBO", "house", "houses", "House", "Houses"], &["modern", "Modern"]),
    (
        "de",
        &[
            "KI", "UBO", "Haus", "Hauses", "Häuser", "Häusern", "Level", "Levels", "Rang", "Rangs", "Ränge", "Rängen", "Save", "Saves", "Savegame", "Savegames", "Replay",
            "Replays", "Match", "Matches", "Matchs", "Saison",
        ],
        &["modern", "Modern", "Lagerplatz", "Lagerplätz"],
    ),
    ("fr", &["IA", "UBO", "replay", "replays", "Replay", "Replays", "match", "matchs", "Match"], &["modern", "Modern"]),
    ("es", &["IA", "UBO", "replay", "replays", "match"], &["modern", "Modern"]),
    ("pl", &["SI", "AI", "UBO", "mecz", "Mecz", "mecze", "meczu", "meczów"], &["nowocze", "Nowocze"]),
    ("ru", &["ИИ", "UBO"], &["современн", "Современн", "реплей", "Реплей"]),
    ("zh-Hans", &["AI", "UBO", "Modern"], &["现代", "房屋"]),
];

/// Texts that may have such a word all the same: those that say what a balance was called before, those about the
/// ranks of The Settlers II, which are ranks, and a few that mean something else by it.
const ALL_THE_SAME: [(&str, &[&str]); 6] = [
    ("UBO", &["page-preset-ubo-desc", "page-preset-ubo-short", "page-preset-ubo-test-desc"]),
    (
        "Rang",
        &[
            "opt-highest-rank",
            "opt-battlefield-promotion-desc",
            "stat-unit-private",
            "stat-unit-privatefirstclass",
            "stat-unit-sergeant",
            "stat-unit-officer",
            "stat-unit-general",
        ],
    ),
    ("Rangs", &["opt-single-promotion-more", "opt-military-control-more"]),
    ("Ränge", &["opt-rank-strength"]),
    // "Slaughter-|house"
    ("house", &["short-butch"]),
    // the devices of today
    ("современн", &["page-credit-wusel"]),
];

/// The first of these words in a text. What stands in braces is filled in later and is no word.
fn found(language: &str, key: &str, text: &str) -> Option<&'static str> {
    let mut depth = 0;
    let text: String = text
        .chars()
        .map(|c| {
            depth += i32::from(c == '{');
            let inside = depth > 0;
            depth -= i32::from(c == '}');
            if inside { ' ' } else { c }
        })
        .collect();
    let (_, whole, begins) = GONE.iter().find(|g| g.0 == language)?;
    let chinese = language == "zh-Hans";
    // (Chinese has no spaces: there a Latin word ends where the Chinese signs begin)
    let words: Vec<&str> = text.split(|c: char| !c.is_alphanumeric() || chinese && !c.is_ascii()).collect();
    let allowed = |w: &str| ALL_THE_SAME.iter().any(|(word, keys)| *word == w && keys.contains(&key));
    let whole = whole.iter().filter(|w| words.contains(*w));
    let begins = begins.iter().filter(|b| if chinese { text.contains(**b) } else { words.iter().any(|w| w.starts_with(**b)) });
    whole.chain(begins).copied().find(|w| !allowed(w))
}

/// Every folder with texts of this repository.
fn folders() -> Vec<PathBuf> {
    fn look(dir: &Path, all: &mut Vec<PathBuf>) {
        if dir.join("de.ftl").exists() {
            all.push(dir.into());
        }
        for e in std::fs::read_dir(dir).unwrap().map(|e| e.unwrap()).filter(|e| e.file_type().unwrap().is_dir()) {
            look(&e.path(), all);
        }
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut all = Vec::new();
    for e in std::fs::read_dir(root.join("crates")).unwrap().map(|e| e.unwrap().path()).chain([root.join("warpzone")]) {
        let texts = e.join("i18n");
        if texts.is_dir() {
            look(&texts, &mut all);
        }
    }
    all
}

#[test]
fn old_words_stay_away() {
    let folders = folders();
    assert!(folders.len() > 5, "{folders:?}");
    let mut wrong = Vec::new();
    for dir in &folders {
        for (language, ..) in GONE {
            let Ok(all) = std::fs::read_to_string(dir.join(format!("{language}.ftl"))) else { continue };
            let mut key = "";
            for line in all.lines().filter(|l| !l.starts_with('#')) {
                let text = match line.split_once('=') {
                    Some((k, text)) if !line.starts_with(' ') => {
                        key = k.trim();
                        text
                    }
                    _ => line,
                };
                wrong.extend(found(language, key, text).map(|w| format!("{language}, {key}: \"{w}\" in: {}", text.trim())));
            }
        }
    }
    assert!(wrong.is_empty(), "{} texts with words that have another one now:\n{}", wrong.len(), wrong.join("\n"));
}

/// The test itself finds them, and only them.
#[test]
fn old_words_are_found() {
    for (language, key, text, word) in [
        ("de", "a", "Bei Modern immer an", Some("Modern")),
        ("de", "a", "Die moderne Übersicht", Some("modern")),
        ("de", "a", "KI-Test", Some("KI")),
        ("de", "a", "Wohnhaus, Lagerhaus und Rangliste", None),
        ("de", "a", "{ $KI } gewinnt", None),
        ("de", "opt-highest-rank", "Höchster Rang", None),
        ("en", "a", "The guardhouse", None),
        ("en", "a", "UBO 4.0.6", Some("UBO")),
        ("en", "page-preset-ubo-desc", "formerly UBO", None),
        ("ru", "a", "Современный", Some("Современн")),
        ("zh-Hans", "a", "观看AI游戏", Some("AI")),
        ("zh-Hans", "a", "现代界面", Some("现代")),
        ("zh-Hans", "a", "Wusel 界面", None),
    ] {
        assert_eq!(found(language, key, text), word, "{language}: {text}");
    }
}
