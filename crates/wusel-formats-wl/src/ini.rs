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
}

impl Section {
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
