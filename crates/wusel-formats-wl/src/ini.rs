// Copyright (C) 2002 - 2026 by the Widelands Development Team
//
// Ported from Widelands (https://github.com/widelands/widelands), commit 9746dcea8b5c
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! The `key=value` files of maps and add-ons.

/// Sections in the order of the file; a name can come more than once.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Ini {
    pub sections: Vec<Section>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Section {
    pub name: String,
    /// Key, value and whether it is marked for translation (`key=_"…"`).
    pub values: Vec<(String, String, bool)>,
}

fn is_quote(c: char) -> bool {
    c == '"' || c == '\''
}

/// Everything after a `#` is a comment, even within quotes.
fn without_comment(line: &str) -> &str {
    line.split('#').next().unwrap_or_default()
}

impl Ini {
    pub fn parse(text: &str) -> Result<Ini, String> {
        let mut ini = Ini::default();
        let mut lines = text.trim_start_matches('\u{feff}').lines().enumerate();
        while let Some((number, line)) = lines.next() {
            let error = |what: &str| Err(format!("line {}: {what}", number + 1));
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if let Some(rest) = line.strip_prefix('[') {
                let Some((name, _)) = rest.split_once(']') else {
                    return error("']' is missing");
                };
                ini.sections.push(Section {
                    name: name.into(),
                    ..Section::default()
                });
                continue;
            }
            let Some((key, value)) = line.split_once('=') else {
                return error("'=' is missing");
            };
            let translate = value.starts_with('_');
            let value = value.strip_prefix('_').unwrap_or(value).trim_start();
            let value = without_comment(value).trim_end();
            // Two quotes at both ends: a text over several lines, each of them
            // in quotes.
            let doubled = |s: &str| s.len() >= 2 && s.chars().take(2).all(is_quote);
            let text = if doubled(value) && value.len() > 2 {
                let ends = |s: &str| s.chars().rev().take(2).filter(|c| is_quote(*c)).count() == 2;
                let mut out = String::new();
                let mut part = value[2..].to_string();
                loop {
                    let done = ends(&part);
                    out.push_str(part.trim_end_matches(is_quote));
                    if done {
                        break;
                    }
                    let Some((_, next)) = lines.next() else {
                        return error("the text has no end");
                    };
                    // Before the quote may stand spaces and a `_`.
                    let Some(at) = next.find(is_quote) else {
                        return error("a line of the text has no quote");
                    };
                    part = next[at + 1..].trim_end().to_string();
                }
                out
            } else {
                let value = value.strip_prefix(is_quote).unwrap_or(value);
                value.strip_suffix(is_quote).unwrap_or(value).to_string()
            };
            if ini.sections.is_empty() {
                ini.sections.push(Section::default());
            }
            if let Some(section) = ini.sections.last_mut() {
                section
                    .values
                    .push((key.trim_end().into(), text, translate));
            }
        }
        Ok(ini)
    }

    pub fn section(&self, name: &str) -> Option<&Section> {
        self.sections.iter().find(|s| s.name == name)
    }

    /// The section with this name, made at the end if there is none.
    pub fn section_mut(&mut self, name: &str) -> &mut Section {
        let at = match self.sections.iter().position(|s| s.name == name) {
            Some(at) => at,
            None => {
                self.sections.push(Section {
                    name: name.into(),
                    ..Section::default()
                });
                self.sections.len() - 1
            }
        };
        &mut self.sections[at]
    }

    /// The text of the file. What the format cannot hold becomes something
    /// similar: line breaks are spaces, `#` and quotes other characters.
    pub fn write(&self) -> String {
        let mut out = String::new();
        for (i, section) in self.sections.iter().enumerate() {
            if i > 0 {
                out.push('\n');
            }
            out += &format!("[{}]\n", section.name);
            for (key, value, translate) in &section.values {
                let value = writable(value);
                match value.is_empty() {
                    true => out += &format!("{key}=\n"),
                    false => {
                        let mark = if *translate { "_" } else { "" };
                        out += &format!("{key}={mark}\"{value}\"\n");
                    }
                }
            }
        }
        out
    }
}

/// A value as it can stand between quotes in one line.
pub fn writable(value: &str) -> String {
    let mut open = false;
    let mut out = String::with_capacity(value.len());
    for c in value.trim().chars() {
        out.push(match c {
            '"' => {
                open = !open;
                if open { '\u{201C}' } else { '\u{201D}' }
            }
            // Everything behind it would be a comment.
            '#' => '\u{FF03}',
            c if c.is_control() => ' ',
            c => c,
        });
    }
    // At the ends they would be taken for the quotes around the text.
    if out.starts_with('\'') {
        out.replace_range(..1, "\u{2018}");
    }
    if out.ends_with('\'') {
        out.truncate(out.len() - 1);
        out.push('\u{2019}');
    }
    out
}

impl Section {
    /// Sets a value and keeps its place and its mark for translation.
    pub fn set(&mut self, key: &str, value: impl std::fmt::Display) {
        self.put(key, value.to_string(), false);
    }

    /// The same for a text that is translated in the game.
    pub fn set_translated(&mut self, key: &str, value: &str) {
        self.put(key, value.into(), true);
    }

    fn put(&mut self, key: &str, value: String, translate: bool) {
        match self.values.iter_mut().find(|v| v.0 == key) {
            Some(v) => v.1 = value,
            None => self.values.push((key.into(), value, translate)),
        }
    }

    pub fn remove(&mut self, key: &str) {
        self.values.retain(|v| v.0 != key);
    }

    pub fn get(&self, key: &str) -> Option<&str> {
        let value = self.values.iter().find(|v| v.0 == key);
        value.map(|v| &*v.1)
    }

    pub fn text(&self, key: &str) -> String {
        self.get(key).unwrap_or_default().into()
    }

    pub fn int(&self, key: &str) -> Option<i64> {
        self.get(key)?.trim().parse().ok()
    }

    pub fn flag(&self, key: &str) -> Option<bool> {
        match self.get(key)?.to_ascii_lowercase().as_str() {
            "1" | "true" | "yes" | "on" => Some(true),
            "0" | "false" | "no" | "off" => Some(false),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn written_texts_come_back() {
        let mut ini = Ini::default();
        let global = ini.section_mut("global");
        global.set("packet_version", 1);
        global.set_translated("name", "Two \"lakes\" & 1 'island'");
        global.set("author", "");
        global.set("descr", "First line\nsecond #2");
        ini.section_mut("teams00").set("team1", "0,1");
        ini.section_mut("global").set("name", "\"Lakes\"");
        let text = ini.write();
        let read = Ini::parse(&text).unwrap();
        let global = read.section("global").unwrap();
        assert_eq!(global.int("packet_version"), Some(1));
        assert_eq!(global.get("name"), Some("\u{201C}Lakes\u{201D}"));
        assert!(global.values[1].2);
        assert_eq!(global.get("author"), Some(""));
        assert_eq!(global.get("descr"), Some("First line second \u{FF03}2"));
        assert_eq!(read.section("teams00").unwrap().get("team1"), Some("0,1"));
        assert_eq!(Ini::parse(&read.write()).unwrap(), read);
        assert_eq!(writable("'tis the players'"), "\u{2018}tis the players\u{2019}");
    }
}
