// SPDX-License-Identifier: GPL-3.0-or-later

//! "Report a bug": somebody tells the makers of the program something, and what helps
//! to understand it goes along if they like: a picture, the match, the last notes of the program, the
//! machine, the settings. The page is `wusel_menu`'s; here is everything behind it.
//!
//! [`parts::Raw`] is taken when somebody presses, before the page is there, and made ready beside
//! the match. What they choose of it becomes a [`Letter`] with its files, a folder in `reports/`
//! beside the savegames ([`queue`]), and is sent from there in the background, now or as soon as
//! there is a connection.
//!
//! Who gets it: the platform if it wants to ([`crate::platform::Platform::send_report`]), else the
//! server this build knows (`WUSEL_REPORT_URL` when it is compiled, the address of a Warpzone
//! server's interface, see [`post`]). A build without one writes a file that people can pass on.

pub mod became;
pub mod crashed;
pub mod measured;
pub mod notes;
pub mod parts;
pub mod post;
mod private;
pub mod queue;
pub mod rings;
mod system;

pub(crate) use system::set_addons;
pub use parts::{Part, Parts, Playing, Raw};
pub use post::{Receipt, Refused};
pub(crate) use private::without_names;

use serde::{Deserialize, Serialize};

/// Where reports go: `https://…/api/v1`. The build says it; empty: nowhere.
pub const URL: &str = match option_env!("WUSEL_REPORT_URL") {
    Some(u) => u,
    None => "",
};

/// `https://example.org/api/v1` is at `example.org`.
pub fn host_of(url: &str) -> &str {
    let rest = url.split_once("://").map_or(url, |u| u.1);
    rest.split(['/', '?']).next().unwrap_or(rest)
}

/// Bytes of a title and of what stands below it, as the server takes them.
const TITLE: usize = 150;
const DETAIL: usize = 15 << 10;
/// Of that at most for the end of the log.
const END_OF_LOG: usize = 5 << 10;

/// What somebody has to say. Everything in it may leave this machine.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Letter {
    /// A wish, not a problem.
    pub idea: bool,
    /// One line.
    pub title: String,
    /// The words, and what can be read of the parts. At most 16 KiB.
    pub detail: String,
    pub version: String,
    /// The program, its version and the system.
    pub client: String,
    /// The files that go along, by name.
    #[serde(skip)]
    pub files: Vec<(String, Vec<u8>)>,
    /// It was taken already, with this number, and only the files are missing.
    pub number: Option<String>,
}

/// When the program begins: what the last time has left, and what still waits to be sent.
pub fn begin() {
    crashed::begin();
    queue::begin();
}

/// Reports can be sent from here.
pub fn can_send() -> bool {
    crate::platform::get().sends_reports()
}

/// What somebody has written on the page and chosen there.
#[derive(Clone, Debug, Default)]
pub struct Words {
    pub idea: bool,
    pub text: String,
    /// Where they want an answer.
    pub answer: String,
    /// The names of the parts that go along.
    pub parts: Vec<&'static str>,
    /// What is circled on the picture.
    pub rings: Vec<rings::Ring>,
}

/// The letter for these words, with the parts that were chosen and nothing of the others.
pub fn letter(words: &Words, all: &[Part]) -> Letter {
    let along: Vec<&Part> = all.iter().filter(|p| words.parts.contains(&p.name)).collect();
    let part = |name: &str| along.iter().find(|p| p.name == name);
    let text = private::own_words(words.text.trim());
    let mut detail = format!("wusel-report: 1\nkind: {}\nversion: {}\n", if words.idea { "idea" } else { "problem" }, env!("CARGO_PKG_VERSION"));
    let files: Vec<&str> = along.iter().filter_map(|p| Some(p.file.as_ref()?.0)).collect();
    if !files.is_empty() {
        detail += &format!("files: {}\n", files.join(" "));
    }
    if let Some(places) = rings::places(&words.rings).filter(|_| part("picture").is_some()) {
        detail += &format!("circled: {places}\n");
    }
    detail += &format!("\n{}\n", clip(&text, 8 << 10));
    if !words.answer.trim().is_empty() {
        detail += &format!("\nAnswer to: {}\n", words.answer.trim());
    }
    for name in ["match", "system", "setup", "measured"] {
        if let Some(p) = part(name).filter(|p| !p.text.is_empty()) {
            detail += &format!("\n== {name} ==\n{}\n", clip(p.text.trim_end(), 2 << 10));
        }
    }
    if let Some(p) = part("log").filter(|p| !p.text.is_empty()) {
        let head = "\n== end of the log ==\n";
        let room = DETAIL.saturating_sub(detail.len() + head.len()).min(END_OF_LOG);
        detail += &format!("{head}{}", end(&p.text, room));
    }
    Letter {
        idea: words.idea,
        title: clip(text.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("(nothing)"), TITLE),
        detail: clip(&detail, DETAIL),
        version: env!("CARGO_PKG_VERSION").into(),
        client: format!("wusel-engine {} ({})", env!("CARGO_PKG_VERSION"), crate::crash::platform()),
        files: along.iter().filter_map(|p| p.file.as_ref()).map(|(name, data)| ((*name).into(), data.to_vec())).collect(),
        number: None,
    }
}

/// The beginning of a text, no longer than `most` bytes.
fn clip(text: &str, most: usize) -> String {
    if text.len() <= most {
        return text.into();
    }
    let end = (0..=most.saturating_sub('…'.len_utf8())).rev().find(|n| text.is_char_boundary(*n)).unwrap_or(0);
    format!("{}…", &text[..end])
}

/// The last lines of it.
fn end(text: &str, most: usize) -> &str {
    if text.len() <= most {
        return text;
    }
    let from = (text.len() - most..text.len()).find(|n| text.is_char_boundary(*n)).unwrap_or(text.len());
    text[from..].split_once('\n').map_or(&text[from..], |t| t.1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    /// Every part with a word of its own that is nowhere else.
    fn all() -> Vec<Part> {
        ["picture", "match", "log", "system", "setup", "measured"]
            .into_iter()
            .map(|name| {
                let word = format!("secret of {name}");
                let file = match name {
                    "picture" => Some(("picture.png", Arc::new(word.clone().into_bytes()))),
                    "match" => Some(("match.replay", Arc::new(word.clone().into_bytes()))),
                    "log" => Some(("log.txt", Arc::new(word.clone().into_bytes()))),
                    _ => None,
                };
                Part { name, file, text: if name == "picture" { "".into() } else { word.into() } }
            })
            .collect()
    }

    fn says(l: &Letter, part: &str) -> bool {
        let word = format!("secret of {part}");
        let in_files = l.files.iter().any(|f| String::from_utf8_lossy(&f.1).contains(&word));
        [&l.title, &l.detail, &l.client].iter().any(|t| t.contains(&word)) || in_files
    }

    #[test]
    fn what_is_left_out_is_nowhere() {
        const PARTS: [&str; 6] = ["picture", "match", "log", "system", "setup", "measured"];
        for out in PARTS {
            let words = Words { text: "It stopped".into(), parts: PARTS.into_iter().filter(|p| *p != out).collect(), ..Words::default() };
            let l = letter(&words, &all());
            for part in PARTS {
                assert_eq!(says(&l, part), part != out, "without {out}: {part} in {l:?}");
            }
        }
        // what is circled is part of the picture
        let ring = vec![vec![(0.25, 0.5), (0.5, 0.75)]];
        for (parts, said) in [(vec!["picture"], true), (vec!["log"], false)] {
            let l = letter(&Words { text: "Here".into(), parts, rings: ring.clone(), ..Words::default() }, &all());
            assert_eq!(l.detail.contains("circled: 25 50 50 75\n"), said, "{}", l.detail);
        }
        // nothing but the words
        let l = letter(&Words { text: "\n A bridge \nover the river".into(), idea: true, ..Words::default() }, &all());
        assert!(PARTS.iter().all(|p| !says(&l, p)) && l.files.is_empty());
        assert_eq!((l.title.as_str(), l.idea), ("A bridge", true));
        assert_eq!(l.detail, format!("wusel-report: 1\nkind: idea\nversion: {}\n\nA bridge \nover the river\n", env!("CARGO_PKG_VERSION")));
    }

    #[test]
    fn long_letters_are_cut_where_it_hurts_least() {
        let log: String = (0..5000).map(|n| format!("{n:05} ä note\n")).collect();
        let long = Part { name: "log", file: None, text: log.into() };
        let words = |text: String| Words { text, parts: vec!["log"], ..Words::default() };
        let l = letter(&words("ü".repeat(30_000)), std::slice::from_ref(&long));
        assert!(l.title.len() <= TITLE && l.detail.len() <= DETAIL, "{} {}", l.title.len(), l.detail.len());
        assert!(l.detail.contains("04999 ä note"), "the end of the log is what counts");
        let l = letter(&words("Short".into()), &[long]);
        let of_log = l.detail.split_once("== end of the log ==\n").unwrap().1;
        assert!(of_log.len() <= END_OF_LOG && of_log.lines().all(|n| n.len() == "04999 ä note".len()), "whole lines");
    }
}
