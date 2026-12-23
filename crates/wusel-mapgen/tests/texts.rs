// SPDX-License-Identifier: GPL-3.0-or-later

//! The texts of the settings, their choices and the presets, in all languages.

use std::collections::{BTreeMap, BTreeSet};
use wusel_mapgen::TEXTS;
use wusel_mapgen::presets::presets;
use wusel_mapgen::settings::{GAMES, Kind, about};
use wusel_mapgen::sketch::Wrong;

/// Characters a name may have, where it stands beside a slider or a switch,
/// and where it is one of several choices.
const NAME: usize = 22;
const CHOICE: usize = 34;

/// Everything that can be wrong with a sketch.
const WRONG: [Wrong; 5] =
    [Wrong::NoLand, Wrong::TooFew { players: 2, room: 1 }, Wrong::InWater(0), Wrong::Narrow(0), Wrong::TooClose(0, 1)];

/// One line per text, as in all our files.
fn lines(file: &str) -> Vec<(&str, &str)> {
    let texts = file.lines().filter(|l| !l.is_empty() && !l.starts_with('#'));
    texts.map(|l| l.split_once(" = ").unwrap_or_else(|| panic!("not a text: {l:?}"))).collect()
}

/// All keys with the most characters their texts may have; help has no limit.
fn wanted() -> BTreeMap<String, Option<usize>> {
    let mut out = BTreeMap::new();
    let mut add = |id: String, most| {
        let key = format!("gen-{}", id.replace('_', "-"));
        // two things with one key would show the same text
        assert!(out.insert(key.clone(), most).is_none(), "{key} stands for two things");
    };
    let mut seen = BTreeSet::new();
    for s in GAMES.into_iter().flat_map(about) {
        if seen.insert(s.id.to_string()) {
            add(s.id.into(), Some(NAME));
            add(format!("{}-help", s.id), None);
        }
        if let Kind::Choice { options, .. } = s.kind {
            for (id, _) in options {
                let id = format!("{}-{id}", s.id);
                if seen.insert(id.clone()) {
                    add(id, Some(CHOICE));
                }
            }
        }
    }
    for p in presets() {
        add(format!("preset-{}", p.id), Some(NAME));
        add(format!("preset-{}-help", p.id), None);
    }
    for (key, _) in WRONG.map(Wrong::text) {
        add(key["gen-".len()..].into(), None);
    }
    out
}

#[test]
fn every_language_has_all_texts_once() {
    let wanted = wanted();
    for (language, file) in TEXTS {
        let mut there = BTreeSet::new();
        for (key, text) in lines(file) {
            assert!(there.insert(key), "{language}: {key} twice");
            assert!(!text.trim().is_empty() && text.trim() == text, "{language}: {key}");
            // what is wrong with a sketch names players, nothing else has anything to fill in
            let fill = WRONG.map(Wrong::text).into_iter().find(|w| w.0 == key).map_or_else(Vec::new, |w| w.1);
            let rest = fill.iter().fold(text.to_owned(), |t, (name, _)| {
                let name = format!("{{ ${name} }}");
                assert!(t.contains(&name), "{language}: {key} without {name}");
                t.replace(&name, "")
            });
            assert!(!rest.contains(['{', '}']), "{language}: {key} has something to fill in");
        }
        let missing: Vec<_> = wanted.keys().filter(|k| !there.contains(k.as_str())).collect();
        let unused: Vec<_> = there.iter().filter(|k| !wanted.contains_key(**k)).collect();
        assert!(missing.is_empty() && unused.is_empty(), "{language}: missing {missing:?}, never used {unused:?}");
    }
}

/// So that two files can be compared line by line.
#[test]
fn the_files_have_the_same_order() {
    let keys = |file| lines(file).into_iter().map(|l| l.0).collect::<Vec<_>>();
    for (language, file) in TEXTS {
        assert_eq!(keys(file), keys(TEXTS[0].1), "{language}");
    }
}

#[test]
fn names_are_short() {
    let wanted = wanted();
    let mut long = Vec::new();
    for (language, file) in TEXTS {
        for (key, text) in lines(file) {
            // a Chinese character is as wide as two letters
            let most = wanted.get(key).copied().flatten().map(|m| if language == "zh-Hans" { m / 2 } else { m });
            let n = text.chars().count();
            if most.is_some_and(|m| n > m) {
                long.push(format!("{language}: {key} has {n}: {text}"));
            }
        }
    }
    assert!(long.is_empty(), "too long:\n{}", long.join("\n"));
}

/// Choices share a key where they share an id: they have to mean the same.
#[test]
fn the_same_choice_means_the_same() {
    let mut all = BTreeMap::new();
    for s in GAMES.into_iter().flat_map(about) {
        if let Kind::Choice { options, .. } = s.kind {
            for (id, text) in options {
                assert_eq!(*all.entry((s.id, id)).or_insert(text), text, "{} {id}", s.id);
            }
        }
    }
}
