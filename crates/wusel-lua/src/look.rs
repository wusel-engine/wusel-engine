// SPDX-License-Identifier: GPL-3.0-or-later

//! Looking at a script without running it, for those who check it or show it.

use crate::compile::{Op, Proto, compile};
use crate::lexer::{Lexer, Tok};
use crate::value::Value;

/// A part of the text.
#[derive(Clone, Debug, PartialEq)]
pub enum Word {
    Name(String),
    /// What a string means, without its quotes.
    Text(String),
    Number(f64),
    /// A keyword or a sign.
    Sign(&'static str),
}

impl Word {
    pub fn is(&self, sign: &str) -> bool {
        matches!(self, Word::Sign(s) if *s == sign)
    }

    pub fn name(&self) -> Option<&str> {
        if let Word::Name(n) = self { Some(n) } else { None }
    }
}

/// All words with their lines, without remarks. The error has the line, too.
pub fn words(source: &[u8]) -> Result<Vec<(Word, u32)>, (String, u32)> {
    let mut lexer = Lexer::new(source);
    let mut all = Vec::new();
    loop {
        let word = match lexer.next().map_err(|e| (e, lexer.line))? {
            Tok::Name(n) => Word::Name(n.to_string()),
            Tok::Literal(Value::Text(t)) => Word::Text(t.to_string()),
            Tok::Literal(v) => Word::Number(v.number().unwrap_or_default()),
            Tok::Sign(s) => Word::Sign(s),
            Tok::End => return Ok(all),
        };
        all.push((word, lexer.line));
    }
}

/// The names a script uses that are no locals.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Globals {
    /// With the lines, in the order of the functions.
    pub read: Vec<(String, u32)>,
    pub set: Vec<String>,
}

/// Fails for the reason a script cannot run at all: `name:line: what`.
pub fn globals(name: &str, source: &[u8]) -> Result<Globals, String> {
    fn walk(p: &Proto, all: &mut Globals) {
        let text = |n: u32| p.consts[n as usize].text().map(|t| t.to_string()).unwrap_or_default();
        for (op, line) in p.ops.iter().zip(&p.lines) {
            match op {
                Op::Global(n) => all.read.push((text(*n), *line)),
                Op::SetGlobal(n) => all.set.push(text(*n)),
                _ => {}
            }
        }
        p.inner.iter().for_each(|p| walk(p, all));
    }
    let mut all = Globals::default();
    walk(&compile(name, source)?, &mut all);
    Ok(all)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_have_lines() {
        let all = words(b"a.b(\n'c', 2) -- d").unwrap();
        let lines: Vec<u32> = all.iter().map(|w| w.1).collect();
        assert_eq!(lines, [1, 1, 1, 1, 2, 2, 2, 2]);
        assert_eq!((all[0].0.name(), &all[4].0, &all[6].0), (Some("a"), &Word::Text("c".into()), &Word::Number(2.0)));
        assert!(all[3].0.is("("));
        assert_eq!(words(b"a\n'b").unwrap_err().1, 2);
    }

    #[test]
    fn only_globals() {
        let g = globals("x", b"local a = b\nfunction c(d)\n return a + d + e\nend\nf = 1").unwrap();
        assert_eq!(g.read, [("b".to_owned(), 1), ("e".to_owned(), 3)]);
        assert_eq!(g.set, ["c", "f"]);
        assert!(globals("x", b"\nend").unwrap_err().starts_with("x:2: "));
    }
}
