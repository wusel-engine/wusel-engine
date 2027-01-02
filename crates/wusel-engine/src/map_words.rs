// SPDX-License-Identifier: GPL-3.0-or-later

//! What a map says of itself, in the match on it: one line of the news when it begins
//! ([`news`]), and the first page of the help. Savegames keep it ([`kept`]).

use std::path::Path;
use wusel_catalog::MapEntry;
use wusel_match::{GameId, files};

/// So wide may the beginning of a text be in the news, in letters; those of Chinese count twice.
const WIDTH: usize = 130;
/// A beginning that is shorter says too little: better part of the next sentence.
const LEAST: usize = 24;
/// Longer than this no text is kept in a savegame, in bytes: lists read the beginning of the file
/// only, and that has room for more.
const KEPT: usize = 4000;

/// The words of the map in this file, as the list of maps has them.
pub fn of(maps: &[MapEntry], path: &Path) -> String {
    let entry = maps.iter().find(|m| m.path().is_some_and(|p| *p == *path));
    let read = |m| wusel_catalog::describe(m, files::folder(GameId::S4).as_deref(), crate::home::gather::language());
    entry.and_then(read).map(|d| d.text.trim().to_owned()).unwrap_or_default()
}

/// As much of it as a savegame keeps.
pub fn kept(text: &str) -> String {
    let end = (0..=KEPT.min(text.len())).rev().find(|n| text.is_char_boundary(*n)).unwrap_or(0);
    text[..end].to_owned()
}

/// Where all of a longer text is.
enum Rest {
    Nowhere,
    /// In the help, by this key if they have one for it.
    Help(Option<String>),
    /// In the menu of the match, with its task.
    Task,
}

/// The line for the news, if the map says anything and they want to hear it. `four`: for the interface of Settlers
/// IV; ours has no help in words.
pub fn news(map: &str, text: &str, four: bool) -> Option<String> {
    if !crate::options::may_say_map_words() {
        return None;
    }
    let rest = match crate::options::may_open_help() {
        _ if four && crate::flat::is_ours() => Rest::Task,
        false => Rest::Nowhere,
        true => {
            // (also for the other games, whatever the interface of IV is)
            let rules = crate::keys::Rules { ours: false, ..crate::keys::Rules::now(true) };
            let keys = crate::keys::Keys::new(rules, &crate::home::controls::read());
            Rest::Help(keys.called(crate::keys::Own::Manual).filter(|_| !crate::touch::is_phone()))
        }
    };
    line(map, text, rest)
}

fn line(map: &str, text: &str, rest: Rest) -> Option<String> {
    let (text, whole) = beginning(text);
    if text.is_empty() {
        return None;
    }
    let said = if map.trim().is_empty() { text } else { tr!("ui-map-says", map = map.trim(), text = text.as_str()) };
    let more = match rest {
        _ if whole => return Some(said),
        Rest::Nowhere => return Some(said),
        Rest::Help(Some(key)) => tr!("ui-map-says-more", help = key.as_str()),
        Rest::Help(None) => tr!("ui-map-says-rest"),
        Rest::Task => tr!("ui-map-says-task"),
    };
    Some(format!("{said} {more}"))
}

/// Whole sentences if there are any that fit, otherwise whole words; and whether that is all.
fn beginning(text: &str) -> (String, bool) {
    // (a heading with nothing behind it is a sentence as well)
    let mut flat = String::new();
    for part in text.replace('\r', "").split("\n\n") {
        for word in part.split_whitespace() {
            flat.extend((!flat.is_empty()).then_some(' '));
            flat.push_str(word);
        }
        if flat.ends_with(char::is_alphanumeric) {
            flat.push('.');
        }
    }
    let mut width = 0;
    let fits = flat.char_indices().find(|(_, c)| {
        width += if *c >= '\u{2e80}' { 2 } else { 1 };
        width > WIDTH
    });
    let Some((end, _)) = fits else { return (flat, true) };
    // (behind "z. B. " and "1. " the sentence goes on)
    let word = |before: &str| before.chars().rev().take_while(|c| c.is_alphabetic()).count() > 2;
    let ends = |(at, c): (usize, char)| {
        let next = at + c.len_utf8();
        let over = match c {
            '。' | '！' | '？' => true,
            '!' | '?' => flat[next..].starts_with(' '),
            '.' => flat[next..].starts_with(' ') && word(&flat[..at]),
            _ => false,
        };
        (over && at >= LEAST).then_some(next)
    };
    if let Some(end) = flat[..end].char_indices().filter_map(ends).last() {
        return (flat[..end].to_owned(), false);
    }
    let end = flat[..end].rfind(' ').filter(|at| *at > end / 2).unwrap_or(end);
    // (the letters of some games have no "…")
    (format!("{}...", flat[..end].trim_end_matches([' ', ',', ';', ':', '.', '-'])), false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_of_the_news_is_no_page() {
        assert_eq!(beginning("  Collect 150 gold\r\nand 150 planks. "), ("Collect 150 gold and 150 planks.".into(), true));
        assert_eq!(beginning("The Bay\n\nFind gold").0, "The Bay. Find gold.");
        assert_eq!(beginning(" \n\n "), (String::new(), true));
        let long = "The valley has been quiet for years, z. B. in winter. Now the northern settlers are back! \
                    Whoever wants to stay needs a castle, soldiers, gold and a good deal of patience, and that is not all.";
        assert_eq!(beginning(long), ("The valley has been quiet for years, z. B. in winter. Now the northern settlers are back!".into(), false));
        // no sentence fits: whole words
        let (text, all) = beginning(&"many words, ".repeat(30));
        assert!(!all && text.ends_with("many...") && text.len() <= WIDTH + 3, "{text}");
        // nor any space
        let (text, all) = beginning(&"谷".repeat(300));
        assert!(!all && text.chars().count() == WIDTH / 2 + 3, "{text}");
        assert_eq!(beginning(&format!("{}。{}", "谷".repeat(40), "山".repeat(200))).0, format!("{}。", "谷".repeat(40)));
    }

    #[test]
    fn the_rest_is_in_the_help() {
        let long = "Drive the northern settlers out of the valley. ".repeat(9);
        let said = |text: &str, rest| line("The Bay", text, rest).unwrap_or_default();
        let ends = |line: String, with: String| assert!(line.ends_with(&with), "{line}");
        assert_eq!(line("The Bay", " \n", Rest::Help(None)), None);
        assert_eq!(said("Find gold.", Rest::Help(None)), tr!("ui-map-says", map = "The Bay", text = "Find gold."));
        ends(said(&long, Rest::Help(Some("F1".into()))), format!("valley. {}", tr!("ui-map-says-more", help = "F1")));
        ends(said(&long, Rest::Help(None)), format!("valley. {}", tr!("ui-map-says-rest")));
        ends(said(&long, Rest::Task), format!("valley. {}", tr!("ui-map-says-task")));
        ends(said(&long, Rest::Nowhere), "valley.".into());
        assert_eq!(line(" ", "Find gold.", Rest::Nowhere).as_deref(), Some("Find gold."));
    }

    #[test]
    fn a_savegame_keeps_no_book() {
        assert_eq!(kept("short"), "short");
        let long = kept(&"谷".repeat(3000));
        assert!(long.len() <= KEPT && long.len() > KEPT - 4);
    }
}
