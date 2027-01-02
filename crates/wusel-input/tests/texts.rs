// SPDX-License-Identifier: GPL-3.0-or-later

//! The names of all actions, in all languages (`i18n/`).

use std::collections::{BTreeMap, BTreeSet};
use wusel_input::TEXTS;
use wusel_input::action::Actions;

/// What only a match of The Settlers II can do: `wusel-play-s2` adds these.
const S2: [&str; 12] =
    ["last_place", "main_menu", "names", "productivity", "speed", "keyboard", "music", "quit", "bar", "settings",
     "read_me", "skip_minute"];

/// The same of The Settlers III, from `wusel-play-s3`.
const S3: [&str; 28] = [
    "select_kind", "select_near", "straight", "patrol", "wounded", "keep_group",
    "last_place", "next_place", "bar", "louder", "quieter", "skip_minute", "settings", "panel_small",
    "panel_medium", "panel_large", "build_resources", "build_food", "build_military", "build_others",
    "stock", "tools", "shares", "transport", "population", "professions",
    "soldiers", "production",
];
const S4: [&str; 104] = [
    "alike", "all_alike", "straight", "patrol", "wounded", "healthy", "group_0", "make_group_0", "add_group_0",
    "add_group_1", "add_group_2", "add_group_3", "add_group_4", "add_group_5", "add_group_6", "add_group_7",
    "add_group_8", "add_group_9", "last_place", "next_place", "clock", "players", "settings", "manual", "report", "debug_build",
    "build_basic", "build_metal", "build_food", "build_others", "build_military", "population", "professions",
    "specialists", "find", "stock", "shares", "transport", "players_back", "players_next", "skip_minute",
    "build_like", "copy_house", "paste_house", "take_back", "give_again", "build_again", "ask_crush", "best", "lowest", "patrolling",
    "idle", "next_site", "previous_site", "all_sites", "only_land", "next_same", "previous_same", "priority",
    "priority_kind", "no_priority", "fill_tower", "empty_tower", "unload", "clear_chat", "copy_way", "paste_way",
    "hurt", "level_1", "level_2", "level_3", "swords", "bows", "specials", "next_needy",
    "stop_next", "priority_next", "go_toolsmith", "go_weaponsmith", "go_vehicles", "go_barracks", "go_shipyard",
    "less_5", "less_1", "more_1", "more_5", "no_end", "nothing", "ornaments", "next_ornament", "previous_ornament",
    "nth_1", "nth_2", "nth_3", "nth_4", "nth_5", "nth_6", "nth_7", "nth_8", "nth_9", "nth_10", "statistics_land",
    "statistics_goods", "task",
];
const WL: [&str; 14] = [
    "last_place", "main_menu", "names", "status", "levels", "wares", "buildings", "soldiers", "objectives", "players",
    "help", "news_place", "quit", "skip_minute",
];

/// What is called differently in other languages, by the names of keys in the player's file.
const KEYS: [&str; 30] = [
    "shift", "ctrl", "alt", "escape", "enter", "space", "tab", "backspace", "insert", "delete", "home", "end",
    "page-up", "page-down", "arrow-up", "arrow-down", "arrow-left", "arrow-right", "print-screen", "pause",
    "numpad-enter", "browser-back", "mouse-left", "mouse-right", "mouse-middle", "drag-left", "drag-right",
    "drag-middle", "wheel-up", "wheel-down",
];

/// Letters a name may have beside its keys. A Chinese one is as wide as two.
const NAME: usize = 28;

/// One line per text, as in all our files.
fn lines(file: &str) -> Vec<(&str, &str)> {
    let texts = file.lines().filter(|l| !l.is_empty() && !l.starts_with('#'));
    texts.map(|l| l.split_once(" = ").unwrap_or_else(|| panic!("not a text: {l:?}"))).collect()
}

/// All keys, each with the list its name stands in: the menu shows what counts
/// on its pages as one list.
fn wanted() -> BTreeMap<String, String> {
    let actions = Actions::new();
    let mut out = BTreeMap::new();
    for i in actions.list() {
        let context = i.id.split('.').next().unwrap();
        let list = if ["global", "menu", "text"].contains(&context) { "pages" } else { context };
        // two actions with one key would show the same text
        assert!(out.insert(i.text_key(), list.to_string()).is_none(), "{} stands for two things", i.text_key());
    }
    for (game, ids) in [("s2", &S2[..]), ("s3", &S3[..]), ("s4", &S4[..]), ("wl", &WL[..])] {
        for id in ids {
            let key = format!("action-match-{game}-{}", id.replace('_', "-"));
            // each game has a list of its own
            assert!(out.insert(key, format!("match {game}")).is_none(), "{id}");
        }
    }
    out.extend(KEYS.map(|k| (format!("key-{k}"), "keys".to_string())));
    out
}

#[test]
fn every_language_has_all_names_once() {
    let wanted = wanted();
    for (language, file) in TEXTS {
        let mut there = BTreeSet::new();
        for (key, text) in lines(file) {
            assert!(there.insert(key), "{language}: {key} twice");
            assert!(!text.is_empty() && text.trim() == text, "{language}: {key}");
            assert!(!text.contains(['{', '}']), "{language}: {key} has something to fill in");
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
    let mut long = Vec::new();
    for (language, file) in TEXTS {
        let most = if language == "zh-Hans" { NAME / 2 } else { NAME };
        for (key, text) in lines(file) {
            let n = text.chars().count();
            if n > most {
                long.push(format!("{language}: {key} has {n}: {text}"));
            }
        }
    }
    assert!(long.is_empty(), "too long:\n{}", long.join("\n"));
}

/// Who looks for a key in a list has to know which line is meant.
#[test]
fn no_two_actions_of_a_list_have_the_same_name() {
    let wanted = wanted();
    let mut twice = Vec::new();
    for ((language, file), game) in TEXTS.iter().flat_map(|t| ["s2", "s3", "s4", "wl"].map(|g| (t, g))) {
        let mut names = BTreeMap::new();
        for (key, text) in lines(file) {
            let Some(list) = wanted.get(key) else { continue };
            let list = match list.split_once(' ') {
                Some((_, other)) if other != game => continue,
                Some((all, _)) => all,
                None => list,
            };
            if let Some(other) = names.insert((list, text.to_lowercase()), key) {
                twice.push(format!("{language}, {game}: {other} and {key}: {text}"));
            }
        }
    }
    assert!(twice.is_empty(), "the same name:\n{}", twice.join("\n"));
}

/// Characters a font file has, from its table `cmap` (formats 4 and 12).
fn characters(file: &str) -> BTreeSet<u32> {
    let path = format!("{}/../../assets/fonts/{file}", env!("CARGO_MANIFEST_DIR"));
    let b = std::fs::read(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let u16 = |at: usize| u16::from_be_bytes([b[at], b[at + 1]]) as usize;
    let u32 = |at: usize| u16(at) << 16 | u16(at + 2);
    let tables = (0..u16(4)).map(|i| 12 + 16 * i);
    let cmap = tables.into_iter().find(|&t| &b[t..t + 4] == b"cmap").map(|t| u32(t + 8)).expect("a cmap");
    let mut out = BTreeSet::new();
    for table in (0..u16(cmap + 2)).map(|i| cmap + u32(cmap + 8 + 8 * i)) {
        match u16(table) {
            4 => {
                let double = u16(table + 6);
                for segment in (table + 14..table + 14 + double).step_by(2) {
                    let first = segment + double + 2;
                    let (delta, range) = (u16(first + double), first + 2 * double);
                    for c in u16(first)..=u16(segment) {
                        let glyph = match u16(range) {
                            0 => c + delta,
                            // (the last segment may point nowhere)
                            _ if c == 0xffff => 0,
                            offset => match u16(range + offset + 2 * (c - u16(first))) {
                                0 => 0,
                                g => g + delta,
                            },
                        };
                        if glyph & 0xffff != 0 {
                            out.insert(c as u32);
                        }
                    }
                }
            }
            12 => {
                for group in (0..u32(table + 12)).map(|i| table + 16 + 12 * i) {
                    out.extend(u32(group) as u32..=u32(group + 4) as u32);
                }
            }
            _ => {}
        }
    }
    out
}

/// The engine draws with these fonts only; the Chinese one is a part of the whole.
#[test]
fn every_character_can_be_drawn() {
    let mut fonts = characters("LiberationSans-Regular.ttf");
    let bold = characters("LiberationSans-Bold.ttf");
    fonts.retain(|c| bold.contains(c));
    assert!(fonts.contains(&('é' as u32)) && !fonts.contains(&('中' as u32)), "the fonts are read wrongly");
    fonts.extend(characters("NotoSansSC-Subset.otf"));
    for (language, file) in TEXTS {
        for (key, text) in lines(file) {
            let missing: Vec<char> = text.chars().filter(|c| !c.is_whitespace() && !fonts.contains(&(*c as u32))).collect();
            assert!(missing.is_empty(), "{language}: {key} has {missing:?}, which no font has: {text}");
        }
    }
}
