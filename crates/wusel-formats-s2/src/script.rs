// SPDX-License-Identifier: GPL-3.0-or-later

//! Mission scripts (`.RTX`): plain text with `[SECTION]` headings, commands
//! `!NAME arguments` and comments after `#`. The reader keeps every command
//! as it is; it does not know what the commands mean.

use crate::{Error, Result, text};
use std::path::Path;

/// Settings of the whole map: bobs, computer players, alliances.
pub const SECTION_SETTINGS: &str = "GLOBAL_MAP_SETTINGS";
/// Commands for the map: players, buildings, goods, events.
pub const SECTION_COMMANDS: &str = "MAPCOMMANDS";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Command {
    /// Line in the file, from 1.
    pub line: usize,
    /// The heading above the command, empty if there is none.
    pub section: String,
    /// Without the `!`, in capitals.
    pub name: String,
    /// All arguments of the original scripts are numbers.
    pub args: Vec<i32>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Script {
    pub commands: Vec<Command>,
}

impl Script {
    pub fn open(path: &Path) -> Result<Self> {
        Self::parse(&crate::read_file(path)?)
    }

    pub fn parse(data: &[u8]) -> Result<Self> {
        let mut commands = Vec::new();
        let mut section = String::new();
        for (i, line) in text::decode(data).lines().enumerate() {
            let line_no = i + 1;
            let bad = |what: &str| Error::Invalid(format!("line {line_no}: {what}"));
            let line = line.split('#').next().unwrap_or_default().trim();
            if line.is_empty() {
                continue;
            }
            if let Some(name) = line.strip_prefix('[') {
                let name = name.split(']').next().unwrap_or_default();
                section = name.trim().to_ascii_uppercase();
                continue;
            }
            let Some(command) = line.strip_prefix('!') else {
                return Err(bad("neither a command nor a section"));
            };
            let mut words = command
                .split(|c: char| c.is_whitespace() || c == ',')
                .filter(|w| !w.is_empty());
            let name = words.next().ok_or_else(|| bad("command without a name"))?;
            commands.push(Command {
                line: line_no,
                section: section.clone(),
                name: name.to_ascii_uppercase(),
                args: words
                    .map(|w| w.parse().map_err(|_| bad("argument is not a number")))
                    .collect::<Result<_>>()?,
            });
        }
        Ok(Self { commands })
    }

    /// All commands with this name.
    pub fn named<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Command> {
        self.commands.iter().filter(move |c| c.name == name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commands() {
        let s = b"# title\r\n[Abc]\r\n!DO_IT 1, -2\t3#4\r\n\r\n [DEF]\r\n!other,7\r\n\x1A";
        let s = Script::parse(s).unwrap();
        assert_eq!(s.commands.len(), 2);
        let c = s.named("DO_IT").next().unwrap();
        assert_eq!((c.line, c.section.as_str(), &c.args[..]), (3, "ABC", &[1, -2, 3][..]));
        assert_eq!(s.commands[1].name, "OTHER");
        assert_eq!(s.commands[1].section, "DEF");
        for bad in ["x", "!", "!A b", "!A 99999999999"] {
            assert!(Script::parse(bad.as_bytes()).is_err(), "{bad}");
        }
    }
}
