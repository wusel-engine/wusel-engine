// SPDX-License-Identifier: GPL-3.0-or-later

//! The game's texts: files with one `NAME="TEXT"` per line. They use only
//! capital letters and write Ä as AE.

use crate::{Error, Result, invalid};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Texts {
    pub by_name: BTreeMap<String, String>,
}

impl Texts {
    pub fn parse(data: &[u8]) -> Result<Self> {
        let text = std::str::from_utf8(data)
            .map_err(|e| Error::Invalid(format!("text file: {e}")))?;
        let mut by_name = BTreeMap::new();
        for (i, line) in text.lines().enumerate() {
            if line.trim().is_empty() {
                continue;
            }
            // a few lines have a comma after the text
            let parts = line.split_once("=\"").and_then(|(name, value)| {
                Some((name, value.rsplit_once('"')?.0))
            });
            let Some((name, value)) = parts else {
                return invalid(format!("text file: line {} is not NAME=\"TEXT\"", i + 1));
            };
            by_name.insert(name.trim().to_owned(), value.to_owned());
        }
        Ok(Self { by_name })
    }

    pub fn get(&self, name: &str) -> Option<&str> {
        self.by_name.get(name).map(String::as_str)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines() {
        let t = Texts::parse(b"TEXT1=\"A = B\"\r\n\r\nTEXT2=\"  \"\nTEXT3=\"\",").unwrap();
        assert_eq!(t.get("TEXT1"), Some("A = B"));
        assert_eq!(t.get("TEXT2"), Some("  "));
        assert_eq!(t.get("TEXT3"), Some(""));
        assert_eq!(t.get("TEXT4"), None);
        for bad in [&b"TEXT1"[..], b"TEXT1=A", b"TEXT1=\"", b"TEXT1=\"A", b"T=\"\xFF\""] {
            assert!(Texts::parse(bad).is_err());
        }
    }
}
